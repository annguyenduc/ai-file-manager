//! Chỉ mục nội dung toàn văn bằng SQLite FTS5 (BM25 + tiếng Việt gấp dấu chuẩn `đ -> d`).
//!
//! - Lưu cạnh `TIMCAY01` tại `%LOCALAPPDATA%\QuanLyTep\chi_muc\noi_dung_fts5.db`.
//! - Chặn mặc định các thư mục rác (`.git`, `.venv`, `node_modules`, `__pycache__`, `target`,
//!   `.pytest_cache`, `.playwright-cli`) và bỏ hoàn toàn ngưỡng cắt cứng 2.000 tệp.
//! - Hỗ trợ đồng bộ tăng dần theo thư mục cha từ sự kiện NTFS USN Journal (`SuKienNoiDung`).

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, UNIX_EPOCH};

use loi::bo_dau::gap;
use rusqlite::{params, Connection, OpenFlags};

use crate::cau_hinh::SuKienNoiDung;

/// Các thư mục rác mặc định bị loại bỏ khi lập chỉ mục và tìm kiếm nội dung.
pub const THU_MUC_RAC_MAC_DINH: &[&str] = &[
    ".git",
    ".venv",
    "node_modules",
    "__pycache__",
    "target",
    ".pytest_cache",
    ".playwright-cli",
];

/// Các vùng đệm thô được hạ nhẹ ưu tiên (tier = 1) nhưng vẫn lập chỉ mục 100%.
const VUNG_DEM_THO: &[&str] = &[
    "05_kho_nguyenlieu/vung_dem_tho",
    "05_kho_nguyenlieu/references",
    "10_stem/00_khoahoc_kdi_goc",
];

/// Đuôi tệp văn bản/mã nguồn đọc trực tiếp bằng UTF-8/UTF-16 (siêu nhanh).
const DUOI_VAN_BAN: &[&str] = &[
    "md", "markdown", "mdx", "txt", "rst", "org", "tex", "csv", "tsv", "json", "jsonl", "toml",
    "yaml", "yml", "xml", "html", "htm", "css", "scss", "js", "jsx", "ts", "tsx", "rs", "py",
    "go", "java", "kt", "c", "h", "cpp", "hpp", "cs", "php", "rb", "sh", "ps1", "bat", "cmd",
    "sql", "ini", "cfg", "conf", "slint", "log",
];

/// Đuôi Office Open XML / OpenDocument đọc qua `crate::noi_dung::doc_chu`.
const DUOI_OFFICE_XML: &[&str] = &[
    "docx", "docm", "dotx", "xlsx", "xlsm", "xltx", "pptx", "pptm", "ppsx", "odt", "ods", "odp",
];

/// Giới hạn dung lượng tệp văn bản thuần để tránh phình DB với file log/bundle khổng lồ (1 MB).
const TOI_DA_VAN_BAN_BYTES: u64 = 1024 * 1024;
/// Giới hạn dung lượng gói Office XML để tránh giải nén file nhúng hàng chục MB ảnh/MathType (1 MB).
const TOI_DA_OFFICE_BYTES: u64 = 1024 * 1024;
/// Giới hạn số ký tự lưu trong `raw_body` cho mỗi tệp (128 KB).
const TOI_DA_RAW_BODY_BYTES: usize = 128 * 1024;

/// Một kết quả tìm kiếm nội dung FTS5 kèm điểm BM25, phân tầng và đoạn trích có dấu.
#[derive(Clone, Debug)]
pub struct KetQuaFts5 {
    pub duong_dan: String,
    pub diem_bm25: f64,
    pub tang: i32,
    pub tieu_de: String,
    pub dong_dau: usize,
    pub snippet: String,
}

/// Thống kê tóm tắt của 1 lần đồng bộ FTS5.
#[derive(Clone, Debug, Default)]
pub struct ThongKeDongBo {
    pub da_xet: usize,
    pub da_cap_nhat: usize,
    pub da_xoa: usize,
    pub bo_qua_khong_doi: usize,
}

/// Kiểm tra đường dẫn có chứa bất kỳ thư mục rác mặc định nào không.
pub fn la_thu_muc_rac(path: &Path) -> bool {
    for comp in path.components() {
        if let Component::Normal(os_name) = comp {
            if let Some(name) = os_name.to_str() {
                if THU_MUC_RAC_MAC_DINH
                    .iter()
                    .any(|&rac| name.eq_ignore_ascii_case(rac))
                {
                    return true;
                }
            }
        }
    }
    false
}

/// Kiểm tra tên một thư mục đơn lẻ có thuộc danh sách rác mặc định không.
pub fn ten_la_thu_muc_rac(ten: &str) -> bool {
    THU_MUC_RAC_MAC_DINH
        .iter()
        .any(|&rac| ten.eq_ignore_ascii_case(rac))
}

/// Chuẩn hóa đường dẫn hiển thị: bỏ `\\?\`, thống nhất `\`, bỏ `\` cuối (trừ gốc ổ `C:\`).
pub fn chuan_hoa_duong_dan(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let trimmed = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    let mut s = trimmed.replace('/', "\\");
    while s.len() > 3 && s.ends_with('\\') {
        s.pop();
    }
    s
}

/// Xác định phân tầng ưu tiên: 0 = tài liệu tinh chế, 1 = vùng đệm thô.
pub fn xac_dinh_tang(path_norm: &str) -> i32 {
    let slash = path_norm.replace('\\', "/");
    for mau in VUNG_DEM_THO {
        if slash.contains(&format!("/{mau}/")) || slash.ends_with(&format!("/{mau}")) || slash == *mau {
            return 1;
        }
    }
    0
}

/// Khoảng prefix B-Tree `[start, end)` cho mọi tệp nằm trong thư mục `dir_norm`.
fn khoang_thu_muc(dir_norm: &str) -> (String, String) {
    let mut prefix = dir_norm.to_string();
    if !prefix.ends_with('\\') {
        prefix.push('\\');
    }
    // '\' là ASCII 0x5C (92), ký tự kế tiếp ']' là ASCII 0x5D (93)
    let mut end = dir_norm.trim_end_matches('\\').to_string();
    end.push(']');
    (prefix, end)
}

/// Kiểm tra tệp có thuộc diện lập chỉ mục nội dung FTS5 không.
fn la_tep_lap_chi_muc(path: &Path, size: u64) -> Option<bool> {
    let duoi = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if DUOI_VAN_BAN.contains(&duoi.as_str()) {
        return (size <= TOI_DA_VAN_BAN_BYTES).then_some(false);
    }
    if DUOI_OFFICE_XML.contains(&duoi.as_str()) {
        return (size <= TOI_DA_OFFICE_BYTES).then_some(true);
    }
    None
}

/// Đọc nội dung văn bản của tệp để lập chỉ mục FTS5.
fn doc_noi_dung_fts(path: &Path, la_office: bool) -> Option<String> {
    if la_office {
        return crate::noi_dung::doc_chu(path);
    }
    let bytes = std::fs::read(path).ok()?;
    let check_len = bytes.len().min(8192);
    if bytes.starts_with(&[0xFF, 0xFE]) && bytes.len() >= 2 {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return Some(String::from_utf16_lossy(&u16s));
    }
    if bytes.starts_with(&[0xFE, 0xFF]) && bytes.len() >= 2 {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return Some(String::from_utf16_lossy(&u16s));
    }
    if bytes[..check_len].contains(&0) {
        return None;
    }
    let slice = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
    Some(String::from_utf8_lossy(slice).into_owned())
}

/// Cắt chuỗi UTF-8 an toàn theo giới hạn byte.
fn cat_utf8(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

/// Rút tiêu đề tài liệu: ưu tiên tiêu đề Markdown `# ...` ở 25 dòng đầu, fallback tên tệp.
fn rut_tieu_de(path: &Path, body: &str) -> String {
    for line in body.lines().take(25) {
        let t = line.trim();
        if let Some(h) = t.strip_prefix("# ") {
            let clean = h.trim();
            if !clean.is_empty() {
                return cat_utf8(clean, 200);
            }
        }
    }
    path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_string()
}

/// Lấy `(mtime_ns, size)` từ metadata của tệp.
fn lay_meta(path: &Path) -> Option<(i64, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let mtime_ns = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos().min(i64::MAX as u128) as i64)
        .unwrap_or(0);
    Some((mtime_ns, meta.len()))
}

/// Chuyển truy vấn người dùng thành biểu thức FTS5 an toàn đã gấp dấu (`đ -> d`).
pub fn tao_truy_van_fts5(tu_khoa: &str) -> (String, Vec<String>) {
    let tokens: Vec<String> = tu_khoa
        .split_whitespace()
        .map(gap)
        .map(|t| {
            t.chars()
                .filter(|c| c.is_alphanumeric() || *c == '_')
                .collect::<String>()
        })
        .filter(|t| !t.is_empty())
        .collect();
    let fts_expr = tokens
        .iter()
        .map(|t| format!("\"{t}\""))
        .collect::<Vec<_>>()
        .join(" ");
    (fts_expr, tokens)
}

/// Trích đoạn ngữ cảnh ngắn có dấu và số dòng đầu tiên khớp từ khóa từ `raw_body`.
fn trich_snippet(raw_body: &str, tokens_fold: &[String]) -> (usize, String) {
    if raw_body.is_empty() || tokens_fold.is_empty() {
        return (1, String::new());
    }
    let mut best_line_idx: usize = 0;
    let mut best_score: usize = 0;
    let mut best_line_text: &str = "";

    for (idx, line) in raw_body.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let folded = gap(trimmed);
        let hits = tokens_fold
            .iter()
            .filter(|t| folded.contains(t.as_str()))
            .count();
        if hits > best_score {
            best_score = hits;
            best_line_idx = idx + 1;
            best_line_text = trimmed;
            if hits == tokens_fold.len() {
                break;
            }
        }
    }

    if best_score == 0 {
        let dau = raw_body
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("");
        return (1, cat_utf8(dau, 240));
    }

    // Cắt gọn quanh đoạn khớp nếu dòng quá dài
    let snippet = if best_line_text.len() <= 260 {
        best_line_text.to_string()
    } else {
        let mut s = cat_utf8(best_line_text, 240);
        s.push_str("...");
        s
    };
    (best_line_idx, snippet)
}

/// Mở kết nối SQLite ghi và khởi tạo schema FTS5.
pub fn mo_ket_noi_ghi(db_path: &Path) -> rusqlite::Result<Connection> {
    if let Some(parent) = db_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let conn = Connection::open(db_path)?;
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = NORMAL;
        PRAGMA temp_store = MEMORY;
        PRAGMA cache_size = -32000;

        CREATE TABLE IF NOT EXISTS files (
            id INTEGER PRIMARY KEY,
            path TEXT NOT NULL UNIQUE,
            path_norm TEXT NOT NULL,
            dir_norm TEXT NOT NULL,
            mtime_ns INTEGER NOT NULL,
            size INTEGER NOT NULL,
            tier INTEGER NOT NULL DEFAULT 0,
            title TEXT NOT NULL,
            raw_body TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_files_path_norm ON files(path_norm);
        CREATE INDEX IF NOT EXISTS idx_files_dir_norm ON files(dir_norm);

        CREATE VIRTUAL TABLE IF NOT EXISTS files_fts USING fts5(
            title_fold,
            body_fold,
            content='',
            contentless_delete=1,
            tokenize='unicode61'
        );
        ",
    )?;
    Ok(conn)
}

/// Mở kết nối SQLite chỉ đọc để tìm kiếm song song không chặn luồng ghi.
pub fn mo_ket_noi_doc(db_path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open_with_flags(
        db_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.busy_timeout(Duration::from_secs(3))?;
    Ok(conn)
}

/// Xóa 1 bản ghi khỏi cả `files_fts` và `files` theo `id`.
fn xoa_ban_ghi(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM files_fts WHERE rowid = ?1", params![id])?;
    conn.execute("DELETE FROM files WHERE id = ?1", params![id])?;
    Ok(())
}

/// Thêm mới hoặc cập nhật 1 tệp vào `files` và `files_fts`.
fn upsert_tep(
    conn: &Connection,
    path_clean: &str,
    path_norm: &str,
    dir_norm: &str,
    mtime_ns: i64,
    size: u64,
    tier: i32,
    title: &str,
    raw_body: &str,
    existing_id: Option<i64>,
) -> rusqlite::Result<()> {
    let raw_trimmed = cat_utf8(raw_body, TOI_DA_RAW_BODY_BYTES);
    let title_fold = gap(title);
    let body_fold = gap(&raw_trimmed);

    if let Some(id) = existing_id {
        conn.execute(
            "UPDATE files SET path = ?1, dir_norm = ?2, mtime_ns = ?3, size = ?4, tier = ?5, title = ?6, raw_body = ?7 WHERE id = ?8",
            params![path_clean, dir_norm, mtime_ns, size as i64, tier, title, raw_trimmed, id],
        )?;
        conn.execute("DELETE FROM files_fts WHERE rowid = ?1", params![id])?;
        conn.execute(
            "INSERT INTO files_fts(rowid, title_fold, body_fold) VALUES (?1, ?2, ?3)",
            params![id, title_fold, body_fold],
        )?;
    } else {
        conn.execute(
            "INSERT INTO files(path, path_norm, dir_norm, mtime_ns, size, tier, title, raw_body) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![path_clean, path_norm, dir_norm, mtime_ns, size as i64, tier, title, raw_trimmed],
        )?;
        let id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO files_fts(rowid, title_fold, body_fold) VALUES (?1, ?2, ?3)",
            params![id, title_fold, body_fold],
        )?;
    }
    Ok(())
}

/// Đồng bộ 1 cấp các tệp trực tiếp trong thư mục `dir` (được gọi khi NTFS USN Journal báo đổi).
/// Nếu `dir` không còn tồn tại trên đĩa, xóa sạch mọi tệp thuộc `dir` và thư mục con khỏi DB.
pub fn dong_bo_thu_muc_don(conn: &mut Connection, dir: &Path) -> rusqlite::Result<ThongKeDongBo> {
    let mut tk = ThongKeDongBo::default();
    if la_thu_muc_rac(dir) {
        return Ok(tk);
    }
    let dir_clean = chuan_hoa_duong_dan(dir);
    let dir_norm = dir_clean.to_lowercase();

    if !dir.is_dir() {
        // Thư mục đã bị xóa hoặc đổi tên: dọn toàn bộ cây con thuộc dir_norm
        let (prefix, end) = khoang_thu_muc(&dir_norm);
        let ids: Vec<i64> = {
            let mut stmt = conn.prepare(
                "SELECT id FROM files WHERE dir_norm = ?1 OR (path_norm >= ?2 AND path_norm < ?3)",
            )?;
            let ds = stmt
                .query_map(params![dir_norm, prefix, end], |row| row.get(0))?
                .filter_map(Result::ok)
                .collect();
            ds
        };
        if !ids.is_empty() {
            let tx = conn.transaction()?;
            for id in ids {
                xoa_ban_ghi(&tx, id)?;
                tk.da_xoa += 1;
            }
            tx.commit()?;
        }
        return Ok(tk);
    }

    // Lấy danh sách tệp hiện có trong DB thuộc đúng thư mục cha `dir_norm`
    let mut hien_co: HashMap<String, (i64, i64, i64)> = HashMap::new();
    {
        let mut stmt =
            conn.prepare("SELECT id, path_norm, mtime_ns, size FROM files WHERE dir_norm = ?1")?;
        let rows = stmt.query_map(params![dir_norm], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
            ))
        })?;
        for r in rows.flatten() {
            hien_co.insert(r.1, (r.0, r.2, r.3));
        }
    }

    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(tk);
    };

    let mut can_ghi: Vec<(String, String, i64, u64, i32, String, String, Option<i64>)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(ft) = entry.file_type() else { continue };
        if !ft.is_file() {
            continue;
        }
        let Some((mtime_ns, size)) = lay_meta(&path) else {
            continue;
        };
        let Some(la_office) = la_tep_lap_chi_muc(&path, size) else {
            continue;
        };
        tk.da_xet += 1;
        let path_clean = chuan_hoa_duong_dan(&path);
        let path_norm = path_clean.to_lowercase();

        if let Some((id, old_mtime, old_size)) = hien_co.remove(&path_norm) {
            if old_mtime == mtime_ns && old_size == size as i64 {
                tk.bo_qua_khong_doi += 1;
                continue;
            }
            if let Some(body) = doc_noi_dung_fts(&path, la_office) {
                let title = rut_tieu_de(&path, &body);
                let tier = xac_dinh_tang(&path_norm);
                can_ghi.push((path_clean, path_norm, mtime_ns, size, tier, title, body, Some(id)));
            }
        } else if let Some(body) = doc_noi_dung_fts(&path, la_office) {
            let title = rut_tieu_de(&path, &body);
            let tier = xac_dinh_tang(&path_norm);
            can_ghi.push((path_clean, path_norm, mtime_ns, size, tier, title, body, None));
        }
    }

    if !can_ghi.is_empty() || !hien_co.is_empty() {
        let tx = conn.transaction()?;
        for (path_clean, path_norm, mtime_ns, size, tier, title, body, existing_id) in can_ghi {
            upsert_tep(
                &tx,
                &path_clean,
                &path_norm,
                &dir_norm,
                mtime_ns,
                size,
                tier,
                &title,
                &body,
                existing_id,
            )?;
            tk.da_cap_nhat += 1;
        }
        for (_, (id, _, _)) in hien_co {
            xoa_ban_ghi(&tx, id)?;
            tk.da_xoa += 1;
        }
        tx.commit()?;
    }

    Ok(tk)
}

/// Đồng bộ toàn bộ cây thư mục `root` (bỏ thư mục rác, không cắt cứng 2.000 tệp).
/// Bỏ qua các tệp không đổi `(mtime_ns, size)` và xóa các tệp đã biến mất khỏi `root`.
pub fn dong_bo_cay(
    conn: &mut Connection,
    root: &Path,
    dung: Option<&AtomicBool>,
) -> rusqlite::Result<ThongKeDongBo> {
    let mut tk = ThongKeDongBo::default();
    if !root.is_dir() || la_thu_muc_rac(root) {
        return Ok(tk);
    }

    let root_clean = chuan_hoa_duong_dan(root);
    let root_norm = root_clean.to_lowercase();
    let (prefix, end) = khoang_thu_muc(&root_norm);

    // Nạp snapshot hiện có của toàn bộ `root`
    let mut hien_co: HashMap<String, (i64, i64, i64)> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, path_norm, mtime_ns, size FROM files WHERE path_norm >= ?1 AND path_norm < ?2",
        )?;
        let rows = stmt.query_map(params![prefix, end], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
            ))
        })?;
        for r in rows.flatten() {
            hien_co.insert(r.1, (r.0, r.2, r.3));
        }
    }

    let mut ngan_xep: Vec<PathBuf> = vec![root.to_path_buf()];
    let mut lo_ghi: Vec<(String, String, String, i64, u64, i32, String, String, Option<i64>)> =
        Vec::with_capacity(256);

    while let Some(dir) = ngan_xep.pop() {
        if dung.is_some_and(|d| d.load(Ordering::Relaxed)) {
            break;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let dir_norm = chuan_hoa_duong_dan(&dir).to_lowercase();

        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            let path = entry.path();
            if ft.is_dir() {
                let ten = entry.file_name();
                if ten.to_str().is_some_and(ten_la_thu_muc_rac) {
                    continue;
                }
                ngan_xep.push(path);
                continue;
            }
            if !ft.is_file() {
                continue;
            }
            let Some((mtime_ns, size)) = lay_meta(&path) else {
                continue;
            };
            let Some(la_office) = la_tep_lap_chi_muc(&path, size) else {
                continue;
            };
            tk.da_xet += 1;
            let path_clean = chuan_hoa_duong_dan(&path);
            let path_norm = path_clean.to_lowercase();

            if let Some((id, old_mtime, old_size)) = hien_co.remove(&path_norm) {
                if old_mtime == mtime_ns && old_size == size as i64 {
                    tk.bo_qua_khong_doi += 1;
                    continue;
                }
                if let Some(body) = doc_noi_dung_fts(&path, la_office) {
                    let title = rut_tieu_de(&path, &body);
                    let tier = xac_dinh_tang(&path_norm);
                    lo_ghi.push((
                        path_clean,
                        path_norm,
                        dir_norm.clone(),
                        mtime_ns,
                        size,
                        tier,
                        title,
                        body,
                        Some(id),
                    ));
                }
            } else if let Some(body) = doc_noi_dung_fts(&path, la_office) {
                let title = rut_tieu_de(&path, &body);
                let tier = xac_dinh_tang(&path_norm);
                lo_ghi.push((
                    path_clean,
                    path_norm,
                    dir_norm.clone(),
                    mtime_ns,
                    size,
                    tier,
                    title,
                    body,
                    None,
                ));
            }

            if lo_ghi.len() >= 250 {
                let tx = conn.transaction()?;
                for (pc, pn, dn, mt, sz, tr, ti, bd, eid) in lo_ghi.drain(..) {
                    upsert_tep(&tx, &pc, &pn, &dn, mt, sz, tr, &ti, &bd, eid)?;
                    tk.da_cap_nhat += 1;
                }
                tx.commit()?;
            }
        }
    }

    if !lo_ghi.is_empty() {
        let tx = conn.transaction()?;
        for (pc, pn, dn, mt, sz, tr, ti, bd, eid) in lo_ghi.drain(..) {
            upsert_tep(&tx, &pc, &pn, &dn, mt, sz, tr, &ti, &bd, eid)?;
            tk.da_cap_nhat += 1;
        }
        tx.commit()?;
    }

    // Chỉ xóa tệp dư nếu không bị dừng giữa chừng
    if !dung.is_some_and(|d| d.load(Ordering::Relaxed)) && !hien_co.is_empty() {
        let tx = conn.transaction()?;
        for (_, (id, _, _)) in hien_co {
            xoa_ban_ghi(&tx, id)?;
            tk.da_xoa += 1;
        }
        tx.commit()?;
    }

    Ok(tk)
}

/// Truy vấn FTS5 + BM25 + ưu tiên phân tầng nhẹ trong phạm vi `thu_muc`.
pub fn truy_van_fts5(
    conn: &Connection,
    thu_muc: &Path,
    tu_khoa: &str,
    gioi_han: usize,
) -> rusqlite::Result<(Vec<KetQuaFts5>, usize)> {
    let (fts_expr, tokens) = tao_truy_van_fts5(tu_khoa);
    if fts_expr.is_empty() {
        return Ok((Vec::new(), 0));
    }

    let dir_norm = chuan_hoa_duong_dan(thu_muc).to_lowercase();
    let (prefix, end) = khoang_thu_muc(&dir_norm);

    let tong_tep: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM files WHERE path_norm >= ?1 AND path_norm < ?2",
            params![prefix, end],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0) as usize;

    // Tách subquery `top` chỉ sort trên (id, score) rồi mới JOIN lấy raw_body cho đúng top-K
    // để tránh SQLite copy cột raw_body (tới 128 KB/dòng) vào bảng tạm sort.
    let mut stmt = conn.prepare(
        "
        SELECT
            f.path,
            top.score,
            f.tier,
            f.title,
            f.raw_body
        FROM (
            SELECT
                f.id AS id,
                bm25(files_fts, 3.0, 1.0) * (CASE WHEN f.tier = 0 THEN 1.25 ELSE 1.0 END) AS score
            FROM files_fts
            JOIN files f ON f.id = files_fts.rowid
            WHERE files_fts MATCH ?1
              AND f.path_norm >= ?2
              AND f.path_norm < ?3
            ORDER BY score ASC
            LIMIT ?4
        ) AS top
        JOIN files f ON f.id = top.id
        ORDER BY top.score ASC
        ",
    )?;

    let mut ket_qua = Vec::new();
    let rows = stmt.query_map(
        params![fts_expr, prefix, end, gioi_han as i64],
        |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, f64>(1)?,
                row.get::<_, i32>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        },
    )?;

    for r in rows.flatten() {
        let (duong_dan, diem_bm25, tang, tieu_de, raw_body) = r;
        let (dong_dau, snippet) = trich_snippet(&raw_body, &tokens);
        ket_qua.push(KetQuaFts5 {
            duong_dan,
            diem_bm25,
            tang,
            tieu_de,
            dong_dau,
            snippet,
        });
    }

    Ok((ket_qua, tong_tep))
}

/// Quản lý chỉ mục nội dung FTS5 chạy nền, nhận sự kiện tăng dần từ NTFS USN Journal.
pub struct ChiMucNoiDung {
    db_path: PathBuf,
    conn_doc: Mutex<Option<Connection>>,
    dung: Arc<AtomicBool>,
    san_sang: Arc<AtomicBool>,
    so_tep_da_lap: Arc<AtomicU64>,
    luong: Mutex<Option<JoinHandle<()>>>,
}

impl ChiMucNoiDung {
    /// Mở chỉ mục FTS5, trả về `(ChiMucNoiDung, Sender<SuKienNoiDung>)` để nối vào `tim::CauHinh`.
    pub fn mo(db_path: PathBuf, cac_goc: Vec<PathBuf>) -> (Self, Sender<SuKienNoiDung>) {
        let (tx, rx) = mpsc::channel::<SuKienNoiDung>();
        let dung = Arc::new(AtomicBool::new(false));
        let san_sang = Arc::new(AtomicBool::new(false));
        let so_tep_da_lap = Arc::new(AtomicU64::new(0));

        // Tạo DB & schema ngay trên luồng gọi để các lượt đọc đầu tiên không bao giờ gặp lỗi thiếu file
        if let Ok(conn) = mo_ket_noi_ghi(&db_path) {
            if let Ok(cnt) = conn.query_row("SELECT COUNT(*) FROM files", [], |r| r.get::<_, i64>(0)) {
                so_tep_da_lap.store(cnt.max(0) as u64, Ordering::Relaxed);
                if cnt > 0 {
                    san_sang.store(true, Ordering::Relaxed);
                }
            }
        }

        let db_bg = db_path.clone();
        let dung_bg = dung.clone();
        let san_sang_bg = san_sang.clone();
        let dem_bg = so_tep_da_lap.clone();

        let luong = std::thread::Builder::new()
            .name("tim-fts5".into())
            .spawn(move || {
                chay_nen_fts5(db_bg, cac_goc, rx, dung_bg, san_sang_bg, dem_bg);
            })
            .ok();

        (
            Self {
                db_path,
                conn_doc: Mutex::new(None),
                dung,
                san_sang,
                so_tep_da_lap,
                luong: Mutex::new(luong),
            },
            tx,
        )
    }

    /// Đường dẫn tệp cơ sở dữ liệu SQLite FTS5.
    pub fn duong_dan_db(&self) -> &Path {
        &self.db_path
    }

    /// Chỉ mục đã sẵn sàng phục vụ truy vấn chưa.
    pub fn da_san_sang(&self) -> bool {
        self.san_sang.load(Ordering::Relaxed)
    }

    /// Tổng số tệp hiện có trong chỉ mục FTS5.
    pub fn so_tep(&self) -> u64 {
        self.so_tep_da_lap.load(Ordering::Relaxed)
    }

    /// Tìm kiếm nội dung trong phạm vi `thu_muc` bằng SQLite FTS5 + BM25.
    pub fn tim(
        &self,
        thu_muc: &Path,
        tu_khoa: &str,
        gioi_han: usize,
    ) -> Result<(Vec<KetQuaFts5>, usize, Duration), String> {
        let t0 = Instant::now();
        let mut guard = self.conn_doc.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            let conn =
                mo_ket_noi_doc(&self.db_path).map_err(|e| format!("Không mở được FTS5 DB: {e}"))?;
            let _ = conn.execute_batch("PRAGMA temp_store = MEMORY; PRAGMA cache_size = -16000;");
            *guard = Some(conn);
        }
        let conn = guard.as_ref().unwrap();
        let (kq, tong) = truy_van_fts5(conn, thu_muc, tu_khoa, gioi_han)
            .map_err(|e| format!("Lỗi truy vấn FTS5: {e}"))?;
        Ok((kq, tong, t0.elapsed()))
    }

    /// Dừng luồng nền FTS5 một cách an toàn.
    pub fn dong(&self) {
        self.dung.store(true, Ordering::SeqCst);
        if let Some(h) = self.luong.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = h.join();
        }
    }
}

impl Drop for ChiMucNoiDung {
    fn drop(&mut self) {
        self.dong();
    }
}

fn chay_nen_fts5(
    db_path: PathBuf,
    cac_goc: Vec<PathBuf>,
    rx: Receiver<SuKienNoiDung>,
    dung: Arc<AtomicBool>,
    san_sang: Arc<AtomicBool>,
    so_tep_da_lap: Arc<AtomicU64>,
) {
    let Ok(mut conn) = mo_ket_noi_ghi(&db_path) else {
        return;
    };

    // 1. Đồng bộ khởi đầu cho tất cả các gốc được phép (tăng dần theo mtime_ns + size)
    for goc in &cac_goc {
        if dung.load(Ordering::Relaxed) {
            return;
        }
        let _ = dong_bo_cay(&mut conn, goc, Some(&dung));
    }
    if let Ok(cnt) = conn.query_row("SELECT COUNT(*) FROM files", [], |r| r.get::<_, i64>(0)) {
        so_tep_da_lap.store(cnt.max(0) as u64, Ordering::Relaxed);
    }
    san_sang.store(true, Ordering::Relaxed);

    // 2. Nghe sự kiện tăng dần từ NTFS USN Journal
    let mut thu_muc_cho: HashSet<PathBuf> = HashSet::new();
    let mut goc_cho: HashSet<PathBuf> = HashSet::new();

    while !dung.load(Ordering::Relaxed) {
        match rx.recv_timeout(Duration::from_millis(300)) {
            Ok(ev) => {
                match ev {
                    SuKienNoiDung::ThuMucDoi(ds) => thu_muc_cho.extend(ds),
                    SuKienNoiDung::DuyetLaiGoc(g) => {
                        goc_cho.insert(g);
                    }
                }
                // Gom thêm các sự kiện dồn trong queue để tránh ghi lặp nhiều lần
                while let Ok(ev2) = rx.try_recv() {
                    match ev2 {
                        SuKienNoiDung::ThuMucDoi(ds) => thu_muc_cho.extend(ds),
                        SuKienNoiDung::DuyetLaiGoc(g) => {
                            goc_cho.insert(g);
                        }
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }

        if !goc_cho.is_empty() {
            for g in goc_cho.drain() {
                if dung.load(Ordering::Relaxed) {
                    break;
                }
                let _ = dong_bo_cay(&mut conn, &g, Some(&dung));
            }
            thu_muc_cho.clear();
            if let Ok(cnt) = conn.query_row("SELECT COUNT(*) FROM files", [], |r| r.get::<_, i64>(0)) {
                so_tep_da_lap.store(cnt.max(0) as u64, Ordering::Relaxed);
            }
        } else if !thu_muc_cho.is_empty() {
            for dir in thu_muc_cho.drain() {
                if dung.load(Ordering::Relaxed) {
                    break;
                }
                let _ = dong_bo_thu_muc_don(&mut conn, &dir);
            }
            if let Ok(cnt) = conn.query_row("SELECT COUNT(*) FROM files", [], |r| r.get::<_, i64>(0)) {
                so_tep_da_lap.store(cnt.max(0) as u64, Ordering::Relaxed);
            }
        }
    }
}
