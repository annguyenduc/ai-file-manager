//! Past conversations of a project folder, read from what the two CLIs store themselves (read-only):
//! Claude Code `~/.claude/projects/<folder>/<id>.jsonl` (also the sessions of the VS Code /
//! Antigravity IDE extension); Antigravity: the CLI store `~/.gemini/antigravity-cli/` and the
//! store of the Antigravity app/IDE `~/.gemini/antigravity/`, same format
//! (`conversation_summaries.db`, whose `app_data_dir` column says which store holds a conversation,
//! and `brain/<id>/…/transcript.jsonl`). These formats are not documented: anything unreadable is skipped.
//! Hội thoại cũ của một thư mục dự án, đọc từ kho của chính hai CLI (chỉ đọc): Claude Code
//! `~/.claude/projects/<thư mục>/<mã>.jsonl` (gồm cả phiên của tiện ích VS Code / Antigravity IDE);
//! Antigravity: kho của CLI `~/.gemini/antigravity-cli/` và kho của app/IDE Antigravity
//! `~/.gemini/antigravity/`, cùng định dạng (`conversation_summaries.db`, cột `app_data_dir` cho
//! biết hội thoại nằm ở kho nào, và `brain/<mã>/…/transcript.jsonl`). Các định dạng này không có
//! tài liệu: chỗ nào không đọc được thì bỏ qua.

use crate::noi_chay::{NoiChay, KHO_AGY_NGOAI};
use crate::su_kien::mot_dong;
use serde_json::Value;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Marks where the user's own words start in a message the app added notes to.
/// Đánh dấu chỗ bắt đầu lời người dùng trong câu mà ứng dụng có thêm ghi chú.
pub const DAU_YEU_CAU: &str = "Yêu cầu của người dùng:\n";
const TOI_DA: usize = 200;
/// Session files reach hundreds of MB: only their two ends are read.
/// Tệp phiên có khi tới hàng trăm MB: chỉ đọc hai đầu.
const DOC_TEN: u64 = 96 * 1024;
const DOC_LAI: u64 = 2 * 1024 * 1024;
const SO_LOI_HIEN: usize = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoiThoai {
    pub noi: NoiChay,
    pub ma: String,
    pub ten: String,
    /// Last change, seconds since 1970.
    /// Lần đổi cuối, giây từ 1970.
    pub luc: i64,
    /// Antigravity: store of another Antigravity app holding it (`Some("antigravity")`: the
    /// Antigravity app/IDE; agy continues it with `--app_data_dir`); `None` the CLI's own store.
    /// Antigravity: kho của ứng dụng Antigravity khác đang giữ nó (`Some("antigravity")`: app/IDE
    /// Antigravity; agy nối tiếp bằng `--app_data_dir`); `None` là kho riêng của CLI.
    pub kho: Option<String>,
}

impl HoiThoai {
    /// Name of where it comes from, for the list: "Claude Code", "Antigravity", "Antigravity app".
    /// Tên nơi nó đến từ, cho danh sách: "Claude Code", "Antigravity", "Antigravity app".
    pub fn nguon(&self) -> &'static str {
        match (self.noi, self.kho.is_some()) {
            (NoiChay::Antigravity, true) => "Antigravity app",
            (n, _) => n.ten(),
        }
    }
}

/// One message of a past conversation.
/// Một lời trong hội thoại cũ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoiCu {
    pub nguoi: bool,
    pub chu: String,
}

fn khoa(p: &str) -> String {
    p.replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

/// Folder Claude Code keeps a project's sessions in: everything but ASCII letters and digits is "-".
/// Thư mục Claude Code giữ phiên của một dự án: mọi ký tự khác chữ số ASCII thành "-".
fn ten_thu_muc_claude(goc: &Path) -> String {
    goc.to_string_lossy().encode_utf16().map(|c| char::from_u32(c as u32).filter(char::is_ascii_alphanumeric).unwrap_or('-')).collect()
}

/// `file:///d%3A/A%20B` or `file:///C:/A B` → path key.
/// `file:///d%3A/A%20B` hay `file:///C:/A B` → khoá đường dẫn.
fn khoa_uri(uri: &str) -> String {
    let b = uri.strip_prefix("file:///").unwrap_or(uri).as_bytes();
    let mut ra = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        ra.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    khoa(&String::from_utf8_lossy(&ra))
}

/// JSON lines of the last (`cuoi`) or first `n` bytes of a file; a cut line is dropped.
/// Các dòng JSON của `n` byte cuối (`cuoi`) hay đầu tệp; dòng bị cắt thì bỏ.
fn dong_json(tep: &Path, n: u64, cuoi: bool) -> Vec<Value> {
    let doc = || -> std::io::Result<Vec<u8>> {
        let mut f = std::fs::File::open(tep)?;
        let dai = f.metadata()?.len();
        if cuoi && dai > n {
            f.seek(SeekFrom::Start(dai - n))?;
        }
        let mut v = Vec::new();
        f.take(n).read_to_end(&mut v)?;
        Ok(v)
    };
    doc().unwrap_or_default().split(|c| *c == b'\n').filter_map(|d| serde_json::from_slice(d).ok()).collect()
}

/// The user's own words in a stored message (without the notes added by the app or the CLI).
/// Lời của chính người dùng trong một câu đã lưu (bỏ ghi chú do ứng dụng hay CLI thêm).
fn loi_nguoi(chu: &str) -> String {
    let chu = chu.split_once("<USER_REQUEST>").map_or(chu, |(_, s)| s.split("</USER_REQUEST>").next().unwrap_or(s));
    chu.split_once(DAU_YEU_CAU).map_or(chu, |(_, s)| s).trim().to_string()
}

fn loi_claude(o: &Value) -> Option<LoiCu> {
    let nguoi = match o["type"].as_str()? {
        "user" => true,
        "assistant" => false,
        _ => return None,
    };
    if o["isSidechain"] == true || o["isMeta"] == true || o["isCompactSummary"] == true {
        return None;
    }
    let chu = match &o["message"]["content"] {
        Value::String(s) => s.clone(),
        // Content injected by the CLI and its extensions comes as blocks starting with a tag.
        // Phần do CLI và tiện ích của nó chèn là các khối mở đầu bằng thẻ.
        Value::Array(ds) => {
            let chu: Vec<&str> = ds.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).filter(|s| !nguoi || !s.trim_start().starts_with('<')).collect();
            chu.join("\n\n")
        }
        _ => return None,
    };
    let chu = if nguoi { loi_nguoi(&chu) } else { chu.trim().to_string() };
    (!chu.is_empty() && !(nguoi && chu.starts_with('<'))).then_some(LoiCu { nguoi, chu })
}

fn loi_agy(o: &Value) -> Option<LoiCu> {
    let nguoi = match o["type"].as_str()? {
        "USER_INPUT" => true,
        "PLANNER_RESPONSE" => false,
        _ => return None,
    };
    let chu = o["content"].as_str()?;
    let chu = if nguoi { loi_nguoi(chu) } else { chu.trim().to_string() };
    (!chu.is_empty()).then_some(LoiCu { nguoi, chu })
}

fn cua_claude(goc: &Path, nha: &Path) -> Vec<HoiThoai> {
    let d = nha.join(".claude").join("projects").join(ten_thu_muc_claude(goc));
    let mut tep: Vec<(i64, PathBuf)> = std::fs::read_dir(d)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|m| {
            let p = m.path();
            let ten = p.file_stem()?.to_str()?;
            if p.extension()? != "jsonl" || ten.starts_with("agent-") {
                return None;
            }
            Some((m.metadata().ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64, p))
        })
        .collect();
    tep.sort_by_key(|(luc, _)| std::cmp::Reverse(*luc));
    tep.truncate(TOI_DA);
    let goc_khoa = khoa(&goc.to_string_lossy());
    tep.into_iter()
        .filter_map(|(luc, p)| {
            let cuoi = dong_json(&p, DOC_TEN, true);
            // Two folders can share one encoded name ("a b" and "a-b"): the session says which it is.
            // Hai thư mục có thể trùng tên mã hoá ("a b" và "a-b"): phiên có ghi nó là thư mục nào.
            if cuoi.iter().rev().find_map(|o| o["cwd"].as_str()).is_some_and(|c| { let c = khoa(c); c != goc_khoa && ten_thu_muc_claude(Path::new(&c)) == ten_thu_muc_claude(Path::new(&goc_khoa)) }) {
                return None;
            }
            let lay = |loai: &str, k: &str| cuoi.iter().rev().filter(|o| o["type"] == loai).find_map(|o| o[k].as_str()).map(str::to_string);
            let ten = lay("custom-title", "customTitle")
                .or_else(|| lay("ai-title", "aiTitle"))
                .or_else(|| dong_json(&p, DOC_TEN, false).iter().filter_map(loi_claude).find(|l| l.nguoi).map(|l| l.chu))
                .or_else(|| lay("last-prompt", "lastPrompt").map(|s| loi_nguoi(&s)))?;
            Some(HoiThoai { noi: NoiChay::ClaudeCode, ma: p.file_stem()?.to_str()?.to_string(), ten: mot_dong(&ten, 120), luc, kho: None })
        })
        .collect()
}

/// Store of the Antigravity CLI itself.
/// Kho riêng của Antigravity CLI.
const KHO_CLI: &str = "antigravity-cli";

/// Folder of a store under `~/.gemini` (`None`: the CLI's own).
/// Thư mục của một kho dưới `~/.gemini` (`None`: kho riêng của CLI).
fn kho_agy(nha: &Path, kho: Option<&str>) -> PathBuf {
    nha.join(".gemini").join(kho.unwrap_or(KHO_CLI))
}

fn ban_ghi_agy(ma: &str, kho: Option<&str>, nha: &Path) -> PathBuf {
    kho_agy(nha, kho).join("brain").join(ma).join(".system_generated").join("logs").join("transcript.jsonl")
}

/// Which store holds a conversation: what the index says when it says it, else the store that has
/// its transcript (older indexes have no `app_data_dir`). `None` (the CLI's) or one of
/// [`KHO_AGY_NGOAI`]; an unknown store is not offered.
/// Kho nào giữ một hội thoại: theo chỉ mục khi chỉ mục có ghi, không thì kho có bản ghi của nó
/// (chỉ mục cũ chưa có `app_data_dir`). `None` (kho của CLI) hoặc một trong [`KHO_AGY_NGOAI`]; kho
/// lạ thì không đưa ra.
fn kho_cua(ma: &str, ghi: &str, nha: &Path) -> Option<Option<String>> {
    match ghi.trim() {
        "" => std::iter::once(None)
            .chain(KHO_AGY_NGOAI.iter().map(|k| Some(*k)))
            .find(|k| ban_ghi_agy(ma, *k, nha).is_file())
            .map(|k| k.map(str::to_string)),
        KHO_CLI => Some(None),
        k if KHO_AGY_NGOAI.contains(&k) => Some(Some(k.to_string())),
        _ => None,
    }
}

/// Conversations in `goc` from one index (the CLI's, or the app's which lists both stores),
/// skipping ids already in `ra`.
/// Hội thoại ở `goc` trong một chỉ mục (của CLI, hoặc của app vốn ghi cả hai kho), bỏ mã đã có
/// trong `ra`.
fn doc_chi_muc(tep: &Path, goc: &str, nha: &Path, ra: &mut Vec<HoiThoai>) -> rusqlite::Result<()> {
    if !tep.is_file() {
        return Ok(());
    }
    let kn = rusqlite::Connection::open_with_flags(tep, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    kn.busy_timeout(Duration::from_secs(2))?;
    let co_kho = kn.prepare("SELECT name FROM pragma_table_info('conversation_summaries')")?.query_map([], |r| r.get::<_, String>(0))?.flatten().any(|c| c == "app_data_dir");
    // Depth 0 only: deeper ones belong to sub-agents.
    // Chỉ lấy bậc 0: bậc sâu hơn là của tác tử phụ.
    let mut cau = kn.prepare(&format!(
        "SELECT conversation_id, title, preview, workspace_uris, CAST(strftime('%s', last_modified_time) AS INTEGER), {} \
         FROM conversation_summaries WHERE nesting_depth = 0 AND killed = 0 ORDER BY last_modified_time DESC",
        if co_kho { "IFNULL(app_data_dir, '')" } else { "''" }
    ))?;
    let hang = cau.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, Option<i64>>(4)?, r.get::<_, String>(5)?)))?;
    let mut so = 0;
    for (ma, ten, xem, uri, luc, ghi) in hang.flatten() {
        let uri: Vec<String> = serde_json::from_str(&uri).unwrap_or_default();
        if !uri.iter().any(|u| khoa_uri(u) == goc) || ra.iter().any(|h| h.noi == NoiChay::Antigravity && h.ma == ma) {
            continue;
        }
        let Some(kho) = kho_cua(&ma, &ghi, nha) else { continue };
        let ten = if !ten.trim().is_empty() && !ten.starts_with("Ghi chú của trình quản lý tệp") && !ten.starts_with("Bộ não bối cảnh") {
            ten
        } else {
            dong_json(&ban_ghi_agy(&ma, kho.as_deref(), nha), DOC_TEN, false).iter().filter_map(loi_agy).find(|l| l.nguoi).map(|l| l.chu).unwrap_or_else(|| loi_nguoi(&xem))
        };
        ra.push(HoiThoai { noi: NoiChay::Antigravity, ma, ten: mot_dong(&ten, 120), luc: luc.unwrap_or(0), kho });
        so += 1;
        if so >= TOI_DA {
            break;
        }
    }
    Ok(())
}

/// Antigravity conversations of the CLI and of the Antigravity app/IDE that ran in `goc`.
/// Hội thoại Antigravity của CLI và của app/IDE Antigravity đã chạy ở `goc`.
fn cua_agy(goc: &Path, nha: &Path) -> Vec<HoiThoai> {
    let goc = khoa(&goc.to_string_lossy());
    let mut ra = Vec::new();
    for kho in KHO_AGY_NGOAI.iter().map(|k| Some(*k)).chain(std::iter::once(None)) {
        let _ = doc_chi_muc(&kho_agy(nha, kho).join("conversation_summaries.db"), &goc, nha, &mut ra);
    }
    ra
}

/// Conversations of both CLIs that ran in `goc`, newest first. Reads the disk: call off the UI thread.
/// Hội thoại của cả hai CLI đã chạy ở `goc`, mới nhất trước. Có đọc đĩa: gọi ngoài luồng giao diện.
pub fn liet_ke(goc: &Path, nha: &Path) -> Vec<HoiThoai> {
    let mut ds = cua_claude(goc, nha);
    ds.extend(cua_agy(goc, nha));
    ds.sort_by_key(|h| std::cmp::Reverse(h.luc));
    ds.truncate(TOI_DA);
    ds
}

/// The last messages of a past conversation (tool calls left out).
/// Các lời cuối của một hội thoại cũ (bỏ phần gọi công cụ).
pub fn doc_lai(h: &HoiThoai, goc: &Path, nha: &Path) -> Vec<LoiCu> {
    let mut ds: Vec<LoiCu> = match h.noi {
        NoiChay::ClaudeCode => {
            let p = nha.join(".claude").join("projects").join(ten_thu_muc_claude(goc)).join(format!("{}.jsonl", h.ma));
            dong_json(&p, DOC_LAI, true).iter().filter_map(loi_claude).collect()
        }
        NoiChay::Antigravity => dong_json(&ban_ghi_agy(&h.ma, h.kho.as_deref(), nha), DOC_LAI, true).iter().filter_map(loi_agy).collect(),
    };
    ds.drain(..ds.len().saturating_sub(SO_LOI_HIEN));
    ds
}

/// Where a past conversation is open right now, outside this app.
/// Nơi một hội thoại cũ đang mở ngay lúc này, ngoài ứng dụng này.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DangMo {
    /// Claude Code lists it among its running sessions: how it was started (`claude-vscode` for the
    /// VS Code / Antigravity IDE extension, `cli` for a terminal, `sdk-…` for another app) and
    /// whether a turn is running in it.
    /// Claude Code ghi nó trong sổ phiên đang chạy: được mở bằng gì (`claude-vscode` là tiện ích
    /// VS Code / Antigravity IDE, `cli` là terminal, `sdk-…` là ứng dụng khác) và có đang chạy lượt.
    Claude { loi_vao: String, ban: bool },
    /// Another process (Antigravity app, IDE or another agy) holds its conversation file open.
    /// Tiến trình khác (app, IDE Antigravity hay một agy khác) đang giữ mở tệp hội thoại của nó.
    Agy,
}

/// FILETIME (100 ns since 1601) a process was created, `None` if it has exited or can't be read.
/// FILETIME (100 ns từ 1601) lúc một tiến trình được tạo, `None` nếu nó đã thoát hay không đọc được.
fn luc_tao_tien_trinh(pid: u32) -> Option<u64> {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    // SAFETY: the handle is opened and closed here; the out-parameters are plain structs.
    // SAFETY: tay nắm mở rồi đóng trong hàm; tham số ra là cấu trúc thường.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut ma = 0u32;
        let z = || FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut tao, mut thoat, mut nhan, mut dung) = (z(), z(), z(), z());
        let song = GetExitCodeProcess(h, &mut ma) != 0 && ma == STILL_ACTIVE as u32;
        let ok = GetProcessTimes(h, &mut tao, &mut thoat, &mut nhan, &mut dung) != 0;
        CloseHandle(h);
        (song && ok).then(|| (u64::from(tao.dwHighDateTime) << 32) | u64::from(tao.dwLowDateTime))
    }
}

/// Some other process holds `tep` open: an open that shares nothing fails with a sharing
/// violation. Nothing is read or written; the handle is closed at once.
/// Có tiến trình khác đang giữ mở `tep`: mở mà không chia sẻ gì thì bị lỗi chia sẻ. Không đọc,
/// không ghi gì; tay nắm đóng ngay.
fn dang_bi_giu(tep: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    const LOI_CHIA_SE: i32 = 32;
    match std::fs::OpenOptions::new().read(true).share_mode(0).open(tep) {
        Ok(_) => false,
        Err(e) => e.raw_os_error() == Some(LOI_CHIA_SE),
    }
}

/// Claude Code: the running session in `~/.claude/sessions/<pid>.json` that holds conversation
/// `ma`, skipping processes of this app (`cua_toi`); the pid must be alive and, when the file says
/// when it started, be that same process (pids are reused).
/// Claude Code: phiên đang chạy trong `~/.claude/sessions/<pid>.json` giữ hội thoại `ma`, bỏ qua
/// tiến trình của chính ứng dụng (`cua_toi`); pid phải còn sống và, khi tệp có ghi lúc khởi tạo,
/// đúng là tiến trình đó (pid có thể bị dùng lại).
fn claude_dang_mo(ma: &str, nha: &Path, cua_toi: &[u32]) -> Option<DangMo> {
    let doc = std::fs::read_dir(nha.join(".claude").join("sessions")).ok()?;
    doc.flatten().filter(|m| m.path().extension().is_some_and(|e| e == "json")).find_map(|m| {
        let v: Value = serde_json::from_slice(&std::fs::read(m.path()).ok()?).ok()?;
        if v["sessionId"].as_str()? != ma {
            return None;
        }
        let pid = u32::try_from(v["pid"].as_u64()?).ok()?;
        if cua_toi.contains(&pid) {
            return None;
        }
        let tao = luc_tao_tien_trinh(pid)?;
        let ghi = v["procStart"].as_str().and_then(|s| s.parse::<u64>().ok()).or_else(|| v["procStart"].as_u64());
        if ghi.is_some_and(|g| g != tao) {
            return None;
        }
        Some(DangMo::Claude { loi_vao: v["entrypoint"].as_str().unwrap_or_default().to_string(), ban: v["status"] == "busy" })
    })
}

/// Is conversation `h` open right now somewhere else (Claude Code in VS Code / Antigravity IDE /
/// a terminal; the Antigravity app, IDE or another agy)? Two writers would split it, so the caller
/// continues a copy (Claude) or only shows it (Antigravity). `cua_toi`: pids this app started.
/// Hội thoại `h` có đang mở ở nơi khác không (Claude Code trong VS Code / Antigravity IDE /
/// terminal; app, IDE Antigravity hay một agy khác)? Hai bên cùng ghi sẽ làm nó rẽ nhánh, nên nơi
/// gọi nối tiếp một bản sao (Claude) hoặc chỉ cho xem (Antigravity). `cua_toi`: pid do ứng dụng mở.
pub fn dang_mo(noi: NoiChay, ma: &str, kho: Option<&str>, nha: &Path, cua_toi: &[u32]) -> Option<DangMo> {
    match noi {
        NoiChay::ClaudeCode => claude_dang_mo(ma, nha, cua_toi),
        NoiChay::Antigravity => {
            let tep = kho_agy(nha, kho).join("conversations").join(format!("{ma}.db"));
            let dang = [tep.clone(), tep.with_extension("db-wal"), tep.with_extension("db-shm")].iter().any(|p| p.is_file() && dang_bi_giu(p));
            dang.then_some(DangMo::Agy)
        }
    }
}

/// Changed moments ago: probably still open in another window.
/// Vừa đổi ít phút trước: có thể đang mở ở cửa sổ khác.
pub fn vua_dung(h: &HoiThoai) -> bool {
    let gio = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    gio - h.luc < 180
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn khoa_va_ten() {
        assert_eq!(khoa_uri("file:///x%3A/Kho/PLUGIN%20-%20X"), r"x:\kho\plugin - x");
        assert_eq!(khoa_uri("file:///C:/Dự án/a%"), khoa(r"C:\Dự án\a%"));
        assert_eq!(ten_thu_muc_claude(Path::new(r"x:\Kho\APP - Ten du an")), "x--Kho-APP---Ten-du-an");
        assert_eq!(loi_nguoi(&format!("Ghi chú…\n\n{DAU_YEU_CAU}làm đi")), "làm đi");
        assert_eq!(loi_nguoi("<USER_REQUEST>\na\n</USER_REQUEST>\n<X>"), "a");
    }

    #[test]
    fn liet_ke_va_doc_lai() {
        let nha = std::env::temp_dir().join(format!("qlt_hoi_thoai_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&nha);
        let goc = Path::new(r"X:\Dự án");
        let d = nha.join(".claude").join("projects").join(ten_thu_muc_claude(goc));
        std::fs::create_dir_all(&d).unwrap();
        let dong = [
            r#"{"type":"user","cwd":"X:\\Dự án","message":{"content":"câu một"}}"#,
            r#"{"type":"user","isMeta":true,"message":{"content":"ẩn"}}"#,
            r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"kq"}]}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"…"},{"type":"text","text":"trả lời"}]}}"#,
            "hỏng",
        ];
        std::fs::write(d.join("a1.jsonl"), dong.join("\n")).unwrap();
        std::fs::write(d.join("a2.jsonl"), dong[0].replace("Dự án", "Dự-án")).unwrap();
        std::fs::write(d.join("agent-x.jsonl"), dong[0]).unwrap();

        let agy = kho_agy(&nha, None);
        std::fs::create_dir_all(ban_ghi_agy("b1", None, &nha).parent().unwrap()).unwrap();
        let kn = rusqlite::Connection::open(agy.join("conversation_summaries.db")).unwrap();
        kn.execute_batch(
            r#"CREATE TABLE conversation_summaries (conversation_id text, title text, preview text, workspace_uris text, last_modified_time datetime, nesting_depth integer, killed numeric);
               INSERT INTO conversation_summaries VALUES
               ('b1','','Ghi chú của trình','["file:///x%3A/D%E1%BB%B1%20%C3%A1n"]','2026-12-06 18:50:33.5753886+00:00',0,0),
               ('b2','con','','["file:///X:/Dự án"]','2026-12-06 18:50:34+00:00',1,0),
               ('b3','khác','','["file:///X:/Khác"]','2026-12-06 18:50:34+00:00',0,0);"#,
        )
        .unwrap();
        drop(kn);
        let ban = format!(
            "{}\n{}\n",
            serde_json::json!({"type": "USER_INPUT", "content": format!("<USER_REQUEST>\nGhi chú\n\n{DAU_YEU_CAU}hỏi agy\n</USER_REQUEST>\n<ADDITIONAL_METADATA>")}),
            serde_json::json!({"type": "PLANNER_RESPONSE", "content": "đáp"})
        );
        std::fs::write(ban_ghi_agy("b1", None, &nha), ban).unwrap();

        // The app's index lists both stores; app conversations are read from the app's store.
        // Chỉ mục của app ghi cả hai kho; hội thoại của app đọc từ kho của app.
        let app = kho_agy(&nha, Some("antigravity"));
        std::fs::create_dir_all(ban_ghi_agy("c1", Some("antigravity"), &nha).parent().unwrap()).unwrap();
        let kn = rusqlite::Connection::open(app.join("conversation_summaries.db")).unwrap();
        kn.execute_batch(
            r#"CREATE TABLE conversation_summaries (conversation_id text, title text, preview text, workspace_uris text, last_modified_time datetime, nesting_depth integer, killed numeric, app_data_dir text);
               INSERT INTO conversation_summaries VALUES
               ('b1','','Ghi chú của trình','["file:///x%3A/D%E1%BB%B1%20%C3%A1n"]','2026-12-06 18:50:33.5753886+00:00',0,0,'antigravity-cli'),
               ('c1','việc app','','["file:///X:/Dự án"]','2026-12-07 08:00:00+00:00',0,0,'antigravity'),
               ('c2','kho lạ','','["file:///X:/Dự án"]','2026-12-07 08:00:00+00:00',0,0,'khac');"#,
        )
        .unwrap();
        drop(kn);
        std::fs::write(ban_ghi_agy("c1", Some("antigravity"), &nha), format!("{}\n", serde_json::json!({"type": "USER_INPUT", "content": "từ app"}))).unwrap();

        let ds = liet_ke(goc, &nha);
        let ten: Vec<(&str, &str)> = ds.iter().map(|h| (h.ma.as_str(), h.ten.as_str())).collect();
        assert_eq!(ten.len(), 3, "{ten:?}");
        assert!(ten.contains(&("a1", "câu một")) && ten.contains(&("b1", "hỏi agy")) && ten.contains(&("c1", "việc app")), "{ten:?}");
        let c1 = ds.iter().find(|h| h.ma == "c1").unwrap();
        assert_eq!((c1.kho.as_deref(), c1.nguon()), (Some("antigravity"), "Antigravity app"));
        assert_eq!(doc_lai(c1, goc, &nha).iter().map(|x| x.chu.as_str()).collect::<Vec<_>>(), ["từ app"]);
        assert_eq!(ds.iter().find(|h| h.ma == "b1").unwrap().kho, None);

        // Open elsewhere: an Antigravity conversation file held by another handle; a Claude
        // session listed by a live process (this test process, started when it says).
        // Đang mở ở nơi khác: tệp hội thoại Antigravity bị tay nắm khác giữ; phiên Claude được ghi
        // bởi một tiến trình còn sống (chính tiến trình kiểm thử, khởi tạo đúng lúc ghi).
        let db = app.join("conversations").join("c1.db");
        std::fs::create_dir_all(db.parent().unwrap()).unwrap();
        std::fs::write(&db, b"x").unwrap();
        assert_eq!(dang_mo(NoiChay::Antigravity, "c1", Some("antigravity"), &nha, &[]), None);
        let giu = std::fs::File::open(&db).unwrap();
        assert_eq!(dang_mo(NoiChay::Antigravity, "c1", Some("antigravity"), &nha, &[]), Some(DangMo::Agy));
        assert_eq!(dang_mo(NoiChay::Antigravity, "c1", None, &nha, &[]), None);
        drop(giu);
        let pid = std::process::id();
        let tao = luc_tao_tien_trinh(pid).unwrap();
        let so = nha.join(".claude").join("sessions");
        std::fs::create_dir_all(&so).unwrap();
        std::fs::write(so.join(format!("{pid}.json")), serde_json::json!({"pid": pid, "sessionId": "a1", "procStart": tao.to_string(), "entrypoint": "claude-vscode", "status": "busy"}).to_string()).unwrap();
        assert_eq!(dang_mo(NoiChay::ClaudeCode, "a1", None, &nha, &[]), Some(DangMo::Claude { loi_vao: "claude-vscode".into(), ban: true }));
        assert_eq!(dang_mo(NoiChay::ClaudeCode, "a1", None, &nha, &[pid]), None);
        assert_eq!(dang_mo(NoiChay::ClaudeCode, "a2", None, &nha, &[]), None);
        std::fs::write(so.join(format!("{pid}.json")), serde_json::json!({"pid": pid, "sessionId": "a1", "procStart": (tao + 1).to_string()}).to_string()).unwrap();
        assert_eq!(dang_mo(NoiChay::ClaudeCode, "a1", None, &nha, &[]), None, "pid dùng lại cho tiến trình khác");
        for (ma, hai) in [("a1", ["câu một", "trả lời"]), ("b1", ["hỏi agy", "đáp"])] {
            let h = ds.iter().find(|h| h.ma == ma).unwrap();
            let l = doc_lai(h, goc, &nha);
            assert_eq!(l.iter().map(|x| x.chu.as_str()).collect::<Vec<_>>(), hai);
            assert!(l[0].nguoi && !l[1].nguoi);
        }
        assert_eq!(ds.iter().find(|h| h.ma == "b1").unwrap().luc, 1_796_583_033);
        let _ = std::fs::remove_dir_all(&nha);
    }
}
