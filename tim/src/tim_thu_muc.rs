//! Search by name in a folder and all its subfolders by walking directly
//! (the last-resort source for the "Folder" search box, when no index covers that
//! folder). Multi-threaded, splitting work the same way as `duyet.rs`:
//! - Does not follow junctions / symlinks (reparse points of the "alias" kind); still returns
//!   the entry itself if its name matches.
//! - Folders that cannot be opened (no permission...) are skipped, no error reported.
//! - If hidden entries are not shown, hidden folders are not entered either (like File Explorer).
//! - Results arrive in batches (every 100 ms by default) so the list grows gradually.
//! - Keeps at most `gioi_han` entries but still counts the total matches.
//! - Setting the `dung` flag (or the batch callback returning `false`) stops all threads at once.
//! Tìm theo tên trong một thư mục và mọi thư mục con bằng cách duyệt thẳng
//! (nguồn cuối cùng của ô tìm "Thư mục", khi không có chỉ mục nào phủ thư
//! mục đó). Nhiều luồng, cùng cách chia việc với `duyet.rs`:
//! - Không đi theo junction / symlink (điểm reparse loại "bí danh"); vẫn trả
//!   chính mục đó nếu tên khớp.
//! - Thư mục không mở được (thiếu quyền...) thì bỏ qua, không báo lỗi.
//! - Không hiện mục ẩn thì cũng không đi vào thư mục ẩn (như File Explorer).
//! - Kết quả về từng đợt (mặc định 100 ms một lần) để danh sách lớn dần.
//! - Giữ tối đa `gioi_han` mục nhưng vẫn đếm tổng số mục khớp.
//! - Bật cờ `dung` (hoặc hàm nhận đợt trả `false`) là mọi luồng thôi ngay.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use loi::bo_dau::{gap, khop_tu, tach_tu};
use loi::MucTep;

use crate::liet_ke::liet_ke_tay_day;
use crate::win::*;

const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
/// Number of 100 ns intervals from 1601 to 1970.
/// Số 100 ns từ 1601 tới 1970.
const LECH_1601: i64 = 116_444_736_000_000_000;

/// Options for one search.
/// Tuỳ chọn một lần tìm.
#[derive(Clone, Debug)]
pub struct TuyChonTim {
    pub hien_an: bool,
    /// Do not return entries directly in the root folder (the caller already has them).
    /// Không trả mục nằm ngay trong thư mục gốc (bên gọi đã có sẵn).
    pub bo_cap_dau: bool,
    /// Maximum entries kept; beyond that they are only counted.
    /// Số mục giữ tối đa; quá thì chỉ đếm.
    pub gioi_han: usize,
    pub so_luong: usize,
    /// Interval between two batch sends.
    /// Khoảng cách giữa hai đợt gửi.
    pub nhip: Duration,
    /// Query with filters (`ext:`, `kind:`, `size:`, `date:`...): if present it is used
    /// instead of the words of `truy_van`, filtering during the walk.
    /// Câu tìm có bộ lọc (`ext:`, `kind:`, `size:`, `date:`...): có thì dùng nó
    /// thay cho các từ của `truy_van`, lọc ngay lúc duyệt.
    pub loc: Option<std::sync::Arc<loi::TruyVan>>,
    /// Do not go into protected system folders (hidden + system, such as `$Recycle.Bin`) even when
    /// hidden entries are searched (Folder Options ▸ Search ▸ "Include system directories" off).
    /// Không đi vào thư mục hệ thống được bảo vệ (ẩn + hệ thống, như `$Recycle.Bin`) kể cả khi có
    /// tìm mục ẩn (Folder Options ▸ Search ▸ tắt "Include system directories").
    pub bo_thu_muc_he_thong: bool,
}

impl Default for TuyChonTim {
    fn default() -> Self {
        TuyChonTim {
            hien_an: false,
            bo_cap_dau: false,
            gioi_han: 5_000,
            so_luong: std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 8),
            nhip: Duration::from_millis(100),
            loc: None,
            bo_thu_muc_he_thong: false,
        }
    }
}

/// One batch of results.
/// Một đợt kết quả.
#[derive(Debug, Default)]
pub struct DotTim {
    /// New entries, with full path and "Location" text attached (containing folder, relative to the search root).
    /// Mục mới, đã gắn đường dẫn đầy đủ và chữ "Vị trí" (thư mục chứa, tính từ gốc tìm).
    pub muc: Vec<MucTep>,
    /// Total matches seen so far (including those over the cap).
    /// Tổng số mục khớp đã thấy tới giờ (kể cả phần quá trần).
    pub tong_so: usize,
    pub xong: bool,
}

struct Chung<'a> {
    hang_doi: Mutex<Vec<Vec<u16>>>,
    bao: Condvar,
    con_lai: AtomicUsize,
    dung: &'a AtomicBool,
    tu: Vec<String>,
    tc: &'a TuyChonTim,
    /// Root with the `\\?\` prefix added (UTF-16, no trailing `\`).
    /// Gốc đã thêm tiền tố `\\?\` (UTF-16, không có `\` cuối).
    goc_w: Vec<u16>,
    /// Root for display (no prefix, no trailing `\`).
    /// Gốc để hiện (không có tiền tố, không có `\` cuối).
    goc_hien: String,
    ra: Mutex<Vec<MucTep>>,
    tong: AtomicUsize,
    da_giu: AtomicUsize,
}

/// Long path: add `\\?\` (or `\\?\UNC\` for network drives).
/// Đường dẫn dài: thêm `\\?\` (hoặc `\\?\UNC\` cho ổ mạng).
fn tien_to(s: &str) -> String {
    if s.starts_with(r"\\?\") {
        s.to_string()
    } else if let Some(r) = s.strip_prefix(r"\\") {
        format!(r"\\?\UNC\{r}")
    } else {
        format!(r"\\?\{s}")
    }
}

fn ngay_tu_filetime(ft: i64) -> Option<i64> {
    (ft > LECH_1601).then(|| (ft - LECH_1601) / 10_000_000)
}

/// Handle one child entry: queue subfolders, keep matching entries.
/// Xử lý một mục con: ghi thư mục con vào hàng chờ, giữ mục khớp.
#[allow(clippy::too_many_arguments)]
fn mot_muc(c: &Chung, thu_muc: &[u16], la_goc: bool, ten: &[u16], attrs: u32, the: u32, co: u64, sua: i64, con: &mut Vec<Vec<u16>>, lo: &mut Vec<MucTep>) {
    let an = attrs & FILE_ATTRIBUTE_HIDDEN != 0;
    if an && !c.tc.hien_an {
        return;
    }
    let la_tm = attrs & FILE_ATTRIBUTE_DIRECTORY != 0;
    if la_tm && an && c.tc.bo_thu_muc_he_thong && attrs & FILE_ATTRIBUTE_SYSTEM != 0 {
        return;
    }
    if la_tm && !(attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0 && the & THE_BI_DANH != 0) {
        let mut p = Vec::with_capacity(thu_muc.len() + 1 + ten.len());
        p.extend_from_slice(thu_muc);
        p.push(b'\\' as u16);
        p.extend_from_slice(ten);
        con.push(p);
    }
    // "Names or contents" (`TruyVan::thay_ten`): a file whose name does not match may still match by its text.
    // "Tên hoặc nội dung" (`TruyVan::thay_ten`): tệp có tên không khớp vẫn có thể khớp nhờ chữ bên trong.
    let thay_ten = c.tc.loc.as_ref().map(|t| t.thay_ten.as_slice()).filter(|t| !la_tm && !t.is_empty());
    // Entries directly in the root are already shown by the caller, which only matched their names.
    // Mục ngay trong gốc thì bên gọi đã hiện sẵn, mà bên gọi chỉ so theo tên.
    let bo_goc = la_goc && c.tc.bo_cap_dau;
    if bo_goc && thay_ten.is_none() {
        return;
    }
    let ten_s = String::from_utf16_lossy(ten);
    let khoa = gap(&ten_s);
    let khop = match &c.tc.loc {
        Some(tv) => tv.khop_tho(&khoa, la_tm, if la_tm { 0 } else { co }, ngay_tu_filetime(sua)),
        None => khop_tu(&khoa, &c.tu),
    };
    if khop && bo_goc {
        return;
    }
    let doc_thay_ten = match (&c.tc.loc, thay_ten) {
        (Some(tv), Some(tu)) if !khop && tv.khop_bo_loc(&khoa, false, co, ngay_tu_filetime(sua)) => Some(tu),
        _ => None,
    };
    if !khop && doc_thay_ten.is_none() {
        return;
    }
    // Containing folder, relative to the search root ("" means directly in the root).
    // Thư mục chứa, tính từ gốc tìm ("" là ngay trong gốc).
    let vi_tri = if thu_muc.len() > c.goc_w.len() { String::from_utf16_lossy(&thu_muc[c.goc_w.len() + 1..]) } else { String::new() };
    let mut duong = c.goc_hien.clone();
    if !vi_tri.is_empty() {
        duong.push('\\');
        duong.push_str(&vi_tri);
    }
    duong.push('\\');
    duong.push_str(&ten_s);
    // `content:`: read the file (on this traversal thread) only after every other filter matched.
    // `content:`: đọc tệp (ngay trên luồng duyệt này) chỉ khi mọi bộ lọc khác đã khớp.
    if let Some(tv) = c.tc.loc.as_ref().filter(|t| !t.noi_dung.is_empty()) {
        if !crate::noi_dung::tep_chua(Path::new(&duong), &tv.noi_dung) {
            return;
        }
    }
    if let Some(tu) = doc_thay_ten {
        if !crate::noi_dung::tep_chua(Path::new(&duong), tu) {
            return;
        }
    }
    c.tong.fetch_add(1, Ordering::Relaxed);
    if c.da_giu.fetch_add(1, Ordering::Relaxed) >= c.tc.gioi_han {
        return;
    }
    lo.push(MucTep::moi(ten_s, la_tm, an, co, ngay_tu_filetime(sua)).voi_duong(PathBuf::from(duong), vi_tri));
}

/// List one folder; NTFS uses a handle, other drives (or when the info class
/// is not supported) use FindFirstFileExW.
/// Liệt kê một thư mục; NTFS dùng tay cầm, ổ khác (hoặc khi lớp thông tin
/// không được hỗ trợ) dùng FindFirstFileExW.
fn mot_thu_muc(c: &Chung, thu_muc: &[u16], dem: &mut [u64], mau: &mut Vec<u16>, con: &mut Vec<Vec<u16>>, lo: &mut Vec<MucTep>) {
    let la_goc = thu_muc.len() == c.goc_w.len();
    if let Ok(tay) = mo_thu_muc(thu_muc) {
        let r = liet_ke_tay_day(tay.0, dem, |ten, attrs, the, _, co, sua| {
            if !c.dung.load(Ordering::Relaxed) {
                mot_muc(c, thu_muc, la_goc, ten, attrs, the, co, sua, con, lo);
            }
        });
        if !matches!(r, Err((_, true))) {
            return;
        }
    } else {
        // Cannot be opened (no permission, already deleted): skip.
        // Không mở được (thiếu quyền, đã bị xoá): bỏ qua.
        return;
    }
    mau.clear();
    mau.extend_from_slice(thu_muc);
    mau.extend_from_slice(&[b'\\' as u16, b'*' as u16, 0]);
    let mut fd: FindData = unsafe { std::mem::zeroed() };
    let h = unsafe { FindFirstFileExW(mau.as_ptr(), FIND_EX_INFO_BASIC, &mut fd, 0, std::ptr::null_mut(), FIND_FIRST_EX_LARGE_FETCH) };
    if h == INVALID_HANDLE {
        return;
    }
    loop {
        let dai = fd.name.iter().position(|&x| x == 0).unwrap_or(260);
        let ten = &fd.name[..dai];
        if ten != [b'.' as u16] && ten != [b'.' as u16, b'.' as u16] && !c.dung.load(Ordering::Relaxed) {
            let co = ((fd.size_hi as u64) << 32) | fd.size_lo as u64;
            let sua = (((fd.ft[5] as u64) << 32) | fd.ft[4] as u64) as i64;
            mot_muc(c, thu_muc, la_goc, ten, fd.attrs, fd.reserved0, co, sua, con, lo);
        }
        if unsafe { FindNextFileW(h, &mut fd) } == 0 {
            break;
        }
    }
    unsafe { FindClose(h) };
}

fn tho(c: &Chung) {
    let mut dem = vec![0u64; 8192]; // 64 KB
    let mut mau: Vec<u16> = Vec::with_capacity(1024);
    let mut con: Vec<Vec<u16>> = Vec::new();
    let mut lo: Vec<MucTep> = Vec::new();
    loop {
        let mut hien_tai = {
            let mut q = c.hang_doi.lock().unwrap_or_else(|p| p.into_inner());
            loop {
                if let Some(d) = q.pop() {
                    break Some(d);
                }
                if c.con_lai.load(Ordering::SeqCst) == 0 {
                    break None;
                }
                q = c.bao.wait(q).unwrap_or_else(|p| p.into_inner());
            }
        };
        if hien_tai.is_none() {
            c.bao.notify_all();
            return;
        }
        while let Some(d) = hien_tai.take() {
            con.clear();
            if !c.dung.load(Ordering::Relaxed) {
                mot_thu_muc(c, &d, &mut dem, &mut mau, &mut con, &mut lo);
                if !lo.is_empty() {
                    c.ra.lock().unwrap_or_else(|p| p.into_inner()).append(&mut lo);
                }
            }
            if !con.is_empty() {
                c.con_lai.fetch_add(con.len(), Ordering::SeqCst);
                hien_tai = con.pop();
                if !con.is_empty() {
                    let n = con.len();
                    let mut q = c.hang_doi.lock().unwrap_or_else(|p| p.into_inner());
                    q.append(&mut con);
                    drop(q);
                    if n == 1 {
                        c.bao.notify_one();
                    } else {
                        c.bao.notify_all();
                    }
                }
            }
            if c.con_lai.fetch_sub(1, Ordering::SeqCst) == 1 {
                let _g = c.hang_doi.lock().unwrap_or_else(|p| p.into_inner());
                c.bao.notify_all();
            }
        }
    }
}

/// Find entries whose names contain every word of `truy_van` (ignoring case and
/// diacritics) in `thu_muc` and all subfolders. `gui` receives each batch and returns `false`
/// to stop. Returns `true` if the search completed (last batch has `xong`), `false` if stopped.
/// Tìm mục có tên chứa đủ mọi từ của `truy_van` (không phân biệt hoa thường,
/// dấu) trong `thu_muc` và mọi thư mục con. `gui` nhận từng đợt, trả `false`
/// để thôi tìm. Trả `true` nếu tìm hết (đợt cuối có `xong`), `false` nếu bị dừng.
pub fn tim_trong_thu_muc(thu_muc: &Path, truy_van: &str, tc: &TuyChonTim, dung: &AtomicBool, mut gui: impl FnMut(DotTim) -> bool) -> bool {
    let tu = tach_tu(truy_van);
    let s = thu_muc.to_string_lossy();
    let goc_hien = s.trim_end_matches(['\\', '/']).to_string();
    let co_loc = tc.loc.as_ref().is_some_and(|t| !t.rong());
    if (tu.is_empty() && !co_loc) || goc_hien.is_empty() {
        return gui(DotTim { xong: true, ..Default::default() });
    }
    let goc_w: Vec<u16> = tien_to(&goc_hien).encode_utf16().collect();
    let c = Chung {
        hang_doi: Mutex::new(vec![goc_w.clone()]),
        bao: Condvar::new(),
        con_lai: AtomicUsize::new(1),
        dung,
        tu,
        tc,
        goc_w,
        goc_hien,
        ra: Mutex::new(Vec::new()),
        tong: AtomicUsize::new(0),
        da_giu: AtomicUsize::new(0),
    };
    let lay = |c: &Chung| std::mem::take(&mut *c.ra.lock().unwrap_or_else(|p| p.into_inner()));
    std::thread::scope(|s| {
        let hs: Vec<_> = (0..tc.so_luong.max(1)).map(|_| s.spawn(|| tho(&c))).collect();
        let mut tong_da_bao = 0usize;
        let mut lan_gui = Instant::now();
        while !hs.iter().all(|h| h.is_finished()) {
            std::thread::sleep(Duration::from_millis(10));
            if dung.load(Ordering::Relaxed) || lan_gui.elapsed() < tc.nhip {
                continue;
            }
            lan_gui = Instant::now();
            let muc = lay(&c);
            let tong = c.tong.load(Ordering::Relaxed);
            if (!muc.is_empty() || tong != tong_da_bao) && !gui(DotTim { muc, tong_so: tong, xong: false }) {
                dung.store(true, Ordering::SeqCst);
                let _g = c.hang_doi.lock().unwrap_or_else(|p| p.into_inner());
                c.bao.notify_all();
            }
            tong_da_bao = tong;
        }
    });
    if dung.load(Ordering::SeqCst) {
        return false;
    }
    gui(DotTim { muc: lay(&c), tong_so: c.tong.load(Ordering::Relaxed), xong: true });
    true
}

#[cfg(test)]
mod kiem_thu {
    use super::*;
    use std::fs;

    struct ThuMucTam(PathBuf);
    impl Drop for ThuMucTam {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn dung_cay(ten: &str) -> ThuMucTam {
        let g = std::env::temp_dir().join(format!("qlt_tim_tm_{ten}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&g);
        fs::create_dir_all(g.join(r"a\b\c")).unwrap();
        fs::create_dir_all(g.join("Báo cáo")).unwrap();
        fs::write(g.join("bao cao goc.txt"), "x").unwrap();
        fs::write(g.join(r"a\bao_cao_1.txt"), "xy").unwrap();
        fs::write(g.join(r"a\b\BÁO CÁO 2.docx"), "xyz").unwrap();
        fs::write(g.join(r"a\b\c\khac.txt"), "x").unwrap();
        fs::write(g.join(r"Báo cáo\cao bao 3.pdf"), "x").unwrap();
        ThuMucTam(g)
    }

    fn chay(goc: &Path, q: &str, tc: &TuyChonTim) -> (Vec<MucTep>, usize, bool) {
        let dung = AtomicBool::new(false);
        let mut muc = Vec::new();
        let mut tong = 0;
        let mut xong = false;
        let het = tim_trong_thu_muc(goc, q, tc, &dung, |d| {
            muc.extend(d.muc);
            tong = d.tong_so;
            xong |= d.xong;
            true
        });
        assert_eq!(het, xong);
        (muc, tong, xong)
    }

    #[test]
    fn tim_moi_cap_va_bo_cap_dau() {
        let t = dung_cay("cap");
        let tc = TuyChonTim::default();
        let (muc, tong, xong) = chay(&t.0, "bao cao", &tc);
        assert!(xong);
        // "bao cao goc.txt", folder "Báo cáo", "bao_cao_1.txt", "BÁO CÁO 2.docx", "cao bao 3.pdf".
        // "bao cao goc.txt", thư mục "Báo cáo", "bao_cao_1.txt", "BÁO CÁO 2.docx", "cao bao 3.pdf".
        assert_eq!(tong, 5, "{:?}", muc.iter().map(|m| &m.ten).collect::<Vec<_>>());
        assert_eq!(muc.len(), 5);
        let sau = muc.iter().find(|m| m.ten == "BÁO CÁO 2.docx").unwrap();
        let phu = sau.phu.as_ref().unwrap();
        assert_eq!(phu.vi_tri, r"a\b");
        assert_eq!(phu.duong, t.0.join(r"a\b\BÁO CÁO 2.docx"));
        assert_eq!(sau.kich_thuoc, 3);
        assert!(sau.ngay_sua.is_some());
        assert!(muc.iter().any(|m| m.ten == "Báo cáo" && m.la_thu_muc));

        let (muc, tong, _) = chay(&t.0, "bao cao", &TuyChonTim { bo_cap_dau: true, ..tc.clone() });
        assert_eq!(tong, 3);
        assert!(muc.iter().all(|m| !m.phu.as_ref().unwrap().vi_tri.is_empty()));

        // Cap: keep 2 entries but still count them all.
        // Trần: giữ 2 mục nhưng vẫn đếm đủ.
        let (muc, tong, _) = chay(&t.0, "bao", &TuyChonTim { gioi_han: 2, ..tc.clone() });
        assert_eq!((muc.len(), tong), (2, 5));
        // Nothing matches.
        // Không khớp gì.
        let (muc, tong, xong) = chay(&t.0, "khong co dau", &tc);
        assert!(muc.is_empty() && tong == 0 && xong);
    }

    /// Filters (ext:, kind:, size:) apply during the walk, even when the query has no words.
    /// Bộ lọc (ext:, kind:, size:) lọc ngay lúc duyệt, kể cả khi câu không có từ nào.
    #[test]
    fn loc_khi_duyet() {
        let t = dung_cay("loc");
        let voi = |cau: &str| TuyChonTim { loc: Some(std::sync::Arc::new(loi::TruyVan::phan_tich(cau))), ..Default::default() };
        let ten = |muc: Vec<MucTep>| {
            let mut v: Vec<String> = muc.into_iter().map(|m| m.ten).collect();
            v.sort();
            v
        };
        let (muc, tong, xong) = chay(&t.0, "", &voi("ext:pdf,docx"));
        assert!(xong);
        assert_eq!(tong, 2);
        assert_eq!(ten(muc), ["BÁO CÁO 2.docx", "cao bao 3.pdf"]);
        let (muc, _, _) = chay(&t.0, "bao", &voi("bao kind:thu_muc"));
        assert_eq!(ten(muc), ["Báo cáo"]);
        let (muc, _, _) = chay(&t.0, "", &voi("size:>=2 ext:txt"));
        assert_eq!(ten(muc), ["bao_cao_1.txt"]);
        let (muc, _, _) = chay(&t.0, "cao", &voi("\"bao cao\""));
        assert_eq!(ten(muc), ["BÁO CÁO 2.docx", "Báo cáo", "bao cao goc.txt"]);
        // Query with no conditions left: no walk.
        // Câu không còn điều kiện nào: không duyệt.
        let (muc, tong, xong) = chay(&t.0, "", &voi("ext:"));
        assert!(muc.is_empty() && tong == 0 && xong);
        // content: reads each file (files whose text is "xy": only bao_cao_1.txt; folders never match).
        // content: đọc từng tệp (tệp có chữ "xy": chỉ bao_cao_1.txt; thư mục không bao giờ khớp).
        let (muc, tong, _) = chay(&t.0, "", &voi("content:xy"));
        assert_eq!((ten(muc), tong), (vec!["bao_cao_1.txt".to_string()], 1));
        let (muc, _, _) = chay(&t.0, "", &voi("content:x ext:txt"));
        assert_eq!(ten(muc), ["bao cao goc.txt", "bao_cao_1.txt", "khac.txt"]);
        // "Always search file names and contents": the name or the text has the words; each file once.
        // "Luôn tìm cả tên tệp và nội dung": tên hoặc chữ trong tệp có các từ; mỗi tệp một lần.
        let voi_ca = |cau: &str, bo_cap_dau: bool| {
            let mut tv = loi::TruyVan::phan_tich(cau);
            tv.tim_ca_noi_dung();
            TuyChonTim { loc: Some(std::sync::Arc::new(tv)), bo_cap_dau, ..Default::default() }
        };
        // "xy" is in no name; of the files only bao_cao_1.txt holds it as readable text (the .docx
        // here is not a real Word file, so its text cannot be read).
        // "xy" không có trong tên nào; trong các tệp chỉ bao_cao_1.txt có chữ đó đọc được (tệp .docx
        // ở đây không phải tệp Word thật nên không đọc được chữ).
        let (muc, tong, _) = chay(&t.0, "", &voi_ca("xy", false));
        assert_eq!((ten(muc), tong), (vec!["bao_cao_1.txt".to_string()], 1));
        let (muc, _, _) = chay(&t.0, "", &voi_ca("khac", false));
        assert_eq!(ten(muc), ["khac.txt"]);
        let (muc, _, _) = chay(&t.0, "", &voi_ca("x ext:txt", false));
        assert_eq!(ten(muc), ["bao cao goc.txt", "bao_cao_1.txt", "khac.txt"]);
        // The caller already shows root entries matched by name: only those matched by text come back.
        // Bên gọi đã hiện sẵn mục ở gốc khớp theo tên: chỉ mục ở gốc khớp theo chữ mới được trả.
        // ("bao cao goc.txt" sits at the root and has "x" in its name: left to the caller.)
        // ("bao cao goc.txt" nằm ở gốc và tên có chữ "x": để bên gọi hiện.)
        let (muc, _, _) = chay(&t.0, "", &voi_ca("x", true));
        assert_eq!(ten(muc), ["BÁO CÁO 2.docx", "bao_cao_1.txt", "khac.txt"]);
        let (muc, _, _) = chay(&t.0, "", &voi_ca("goc", true));
        assert!(muc.is_empty(), "mục ở gốc khớp theo tên không được trả lần nữa");
        fs::write(t.0.join("ghi.txt"), "mot hai").unwrap();
        let (muc, _, _) = chay(&t.0, "", &voi_ca("hai", true));
        assert_eq!(ten(muc), ["ghi.txt"], "mục ở gốc chỉ khớp theo chữ bên trong thì phải được trả");
        let (muc, _, _) = chay(&t.0, "", &voi_ca("ghi", true));
        assert!(muc.is_empty());
    }

    #[test]
    fn dung_giua_chung() {
        let t = dung_cay("dung");
        // Stop flag already set: no final batch sent, returns false.
        // Cờ dừng bật sẵn: không gửi đợt cuối, trả false.
        let dung = AtomicBool::new(true);
        let mut so_dot = 0;
        let r = tim_trong_thu_muc(&t.0, "bao", &TuyChonTim::default(), &dung, |_| {
            so_dot += 1;
            true
        });
        assert!(!r);
        assert_eq!(so_dot, 0);
        // Receiver rejects the first batch: stop searching, no "done" batch.
        // Bên nhận từ chối đợt đầu: thôi tìm, không có đợt "xong".
        let dung = AtomicBool::new(false);
        let mut thay_xong = false;
        let tc = TuyChonTim { nhip: Duration::ZERO, so_luong: 1, ..Default::default() };
        let bat_dau = Instant::now();
        let r = tim_trong_thu_muc(&t.0, "bao", &tc, &dung, |d| {
            thay_xong |= d.xong;
            false
        });
        assert!(bat_dau.elapsed() < Duration::from_secs(5));
        // A small tree may finish before the first batch; once stopped there is no final batch.
        // Cây nhỏ có thể xong trước đợt đầu; khi đã dừng thì không có đợt cuối.
        if !r {
            assert!(!thay_xong && dung.load(Ordering::SeqCst));
        }
    }

    #[test]
    fn khong_di_vao_lien_ket_va_thu_muc_an() {
        #[link(name = "kernel32")]
        extern "system" {
            fn SetFileAttributesW(ten: *const u16, thuoc_tinh: u32) -> i32;
        }
        let t = dung_cay("lk");
        let ngoai = std::env::temp_dir().join(format!("qlt_tim_tm_ngoai_{}", std::process::id()));
        let _ = fs::remove_dir_all(&ngoai);
        fs::create_dir_all(&ngoai).unwrap();
        fs::write(ngoai.join("bi_mat_ngoai.txt"), "x").unwrap();
        let _don = ThuMucTam(ngoai.clone());
        let lk = t.0.join("lien_ket");
        let ok = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&lk)
            .arg(&ngoai)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        let an = t.0.join(r"a\an");
        fs::create_dir_all(&an).unwrap();
        fs::write(an.join("bi_mat_an.txt"), "x").unwrap();
        let w = crate::win::w(&an.to_string_lossy());
        assert_ne!(unsafe { SetFileAttributesW(w.as_ptr(), 0x10 | FILE_ATTRIBUTE_HIDDEN) }, 0);

        let (muc, _, _) = chay(&t.0, "bi_mat", &TuyChonTim::default());
        assert!(muc.is_empty(), "{:?}", muc.iter().map(|m| &m.ten).collect::<Vec<_>>());
        let (muc, _, _) = chay(&t.0, "bi_mat", &TuyChonTim { hien_an: true, ..Default::default() });
        assert_eq!(muc.iter().map(|m| m.ten.as_str()).collect::<Vec<_>>(), ["bi_mat_an.txt"]);
        // "Include system directories" off: a hidden + system folder is not entered; a hidden one still is.
        // Tắt "Include system directories": không vào thư mục ẩn + hệ thống; thư mục chỉ ẩn thì vẫn vào.
        let he_thong = t.0.join(r"a\he_thong");
        fs::create_dir_all(&he_thong).unwrap();
        fs::write(he_thong.join("bi_mat_he_thong.txt"), "x").unwrap();
        let w = crate::win::w(&he_thong.to_string_lossy());
        assert_ne!(unsafe { SetFileAttributesW(w.as_ptr(), 0x10 | FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) }, 0);
        let ten_cua = |tc: &TuyChonTim| {
            let mut v: Vec<String> = chay(&t.0, "bi_mat", tc).0.into_iter().map(|m| m.ten).collect();
            v.sort();
            v
        };
        assert_eq!(ten_cua(&TuyChonTim { hien_an: true, ..Default::default() }), ["bi_mat_an.txt", "bi_mat_he_thong.txt"]);
        assert_eq!(ten_cua(&TuyChonTim { hien_an: true, bo_thu_muc_he_thong: true, ..Default::default() }), ["bi_mat_an.txt"]);
        if ok {
            // The link itself is still returned if its name matches.
            // Chính liên kết vẫn được trả nếu tên khớp.
            let (muc, _, _) = chay(&t.0, "lien_ket", &TuyChonTim::default());
            assert_eq!(muc.len(), 1);
            let _ = fs::remove_dir(&lk);
        }
    }
}
