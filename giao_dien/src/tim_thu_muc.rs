//! Search in folder (search box in "Folder" mode): searches by name in the pane's folder
//! and all subfolders, the results replace that pane's own list.
//!
//! The core (`loi::Ngan::dat_tim`) already shows the items directly inside the folder right away
//! (filtered from the existing list) and issues a search request; here we pick the source for
//! the deeper part, run it on a background thread, and send batches (`LoTim`) to the right pane:
//!
//! 1. Folder on drive C: and the fast index (elevated process) answers the
//!    "search in folder" command: use it. An old index build without this command, not ready,
//!    absent, or a folder path too long: silently skip.
//! 2. The normal-privilege index of "Whole PC" is open and covers that folder.
//! 3. Direct multi-threaded traversal (`tim::tim_thu_muc`), in 100 ms batches.
//!
//! Filters (`loi::truy_van`: `ext:`, `*.ext`, `kind:`, `size:`, `date:`,
//! `name:`, quoted phrases) are parsed once. Sources 1 and 2 only query by
//! text (or `.ext` when there is a single extension), then re-filter each item using info
//! read from disk (already read to show the columns); a query with only filters skips the index
//! and traverses directly. Source 3 filters while traversing.
//!
//! Each pane has a cancel flag: a new query, leaving the folder, clearing the search box or closing the tab
//! (the core rejects incoming batches) all stop the old search. When typing quickly, wait 150 ms before
//! starting; each keystroke cancels the previous search.
//! Tìm trong thư mục (ô tìm ở chế độ "Thư mục"): tìm theo tên trong thư mục
//! của ngăn và mọi thư mục con, kết quả thay danh sách của chính ngăn đó.
//!
//! Lõi (`loi::Ngan::dat_tim`) đã hiện ngay các mục nằm thẳng trong thư mục
//! (lọc từ danh sách sẵn có) và phát một yêu cầu tìm; ở đây chọn nguồn cho
//! phần sâu hơn, chạy ở luồng nền, gửi từng đợt (`LoTim`) về đúng ngăn:
//!
//! 1. Thư mục trên ổ C: và chỉ mục nhanh (tiến trình quyền cao) trả lời lệnh
//!    "tìm trong thư mục": dùng nó. Bản chỉ mục cũ chưa có lệnh này, chưa sẵn
//!    sàng, vắng mặt, hay thư mục quá dài: lặng lẽ bỏ qua.
//! 2. Chỉ mục quyền thường của "Cả máy" đang mở và phủ thư mục đó.
//! 3. Duyệt thẳng nhiều luồng (`tim::tim_thu_muc`), từng đợt 100 ms.
//!
//! Bộ lọc (`loi::truy_van`: `ext:`, `*.đuôi`, `kind:`, `size:`, `date:`,
//! `name:`, cụm trong ngoặc kép) phân tích một lần. Nguồn 1 và 2 chỉ hỏi theo
//! chữ (hoặc `.đuôi` khi chỉ có một đuôi), rồi lọc lại từng mục bằng thông tin
//! đọc trên đĩa (đã đọc sẵn để hiện cột); câu chỉ có bộ lọc thì bỏ qua chỉ mục
//! và duyệt thẳng. Nguồn 3 lọc ngay khi duyệt.
//!
//! Mỗi ngăn có một cờ huỷ: câu tìm mới, rời thư mục, xoá ô tìm hay đóng tab
//! (đợt về bị lõi từ chối) đều dừng lần tìm cũ. Gõ liền tay thì chờ 150 ms mới
//! bắt đầu, lần gõ sau huỷ lần trước.

use loi::{LoTim, MucTep, YeuCauLietKe, GIOI_HAN_KET_QUA};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Wait for the user to finish typing.
/// Chờ người dùng gõ xong.
const CHO_GO: Duration = Duration::from_millis(150);
/// Maximum items per batch sent to the UI (file info read from the index results).
/// Mỗi đợt gửi về giao diện tối đa bấy nhiêu mục (đọc thông tin tệp từ kết quả chỉ mục).
const CO_DOT: usize = 400;

thread_local! {
    /// Cancel flag of the running search per pane id (only the UI thread touches it).
    /// Cờ huỷ của lần tìm đang chạy theo mã ngăn (chỉ luồng giao diện đụng tới).
    static HUY: RefCell<HashMap<u64, Arc<AtomicBool>>> = RefCell::new(HashMap::new());
}

/// Stops the pane's running search (if any). Called before every new request of the pane.
/// Dừng lần tìm đang chạy của ngăn (nếu có). Gọi trước mọi yêu cầu mới của ngăn.
pub fn huy(ma_ngan: u64) {
    if let Some(c) = HUY.with(|h| h.borrow_mut().remove(&ma_ngan)) {
        c.store(true, Ordering::SeqCst);
    }
}

/// Stops all searches of panes no longer in `con_song` (closed tabs).
/// Dừng mọi lần tìm của các ngăn không còn trong `con_song` (tab đã đóng).
pub fn don(con_song: &[u64]) {
    HUY.with(|h| {
        h.borrow_mut().retain(|ma, c| {
            let giu = con_song.contains(ma);
            if !giu {
                c.store(true, Ordering::SeqCst);
            }
            giu
        })
    });
}

/// Runs a search request (with `tim`) on a background thread; each batch goes through `gui`
/// (called from the background thread), `gui` returns `false` when the batch is stale.
/// Chạy một yêu cầu tìm (có `tim`) ở luồng nền; từng đợt đi qua `gui`
/// (luồng nền gọi), `gui` trả `false` khi đợt đã cũ.
pub fn chay(yc: YeuCauLietKe, chi_muc: Option<Arc<tim::ChiMuc>>, gui: impl Fn(LoTim) + Send + 'static) {
    chay_voi(yc, chi_muc, None, gui)
}

/// Like `chay`; `hau_to` picks a different fast-index pipe (tests: a nonexistent pipe).
/// Như `chay`; `hau_to` chọn ống chỉ mục nhanh khác (kiểm thử: ống không có).
fn chay_voi(yc: YeuCauLietKe, chi_muc: Option<Arc<tim::ChiMuc>>, hau_to: Option<&'static str>, gui: impl Fn(LoTim) + Send + 'static) {
    let Some(tim) = yc.tim.clone() else { return };
    huy(yc.ma_ngan);
    let co = Arc::new(AtomicBool::new(false));
    HUY.with(|h| h.borrow_mut().insert(yc.ma_ngan, co.clone()));
    std::thread::spawn(move || {
        std::thread::sleep(CHO_GO);
        if co.load(Ordering::SeqCst) {
            return;
        }
        let lam = |muc: Vec<MucTep>, tong_so: usize, xong: bool, nguon: &'static str| LoTim {
            ma_ngan: yc.ma_ngan,
            the_he: yc.the_he,
            muc,
            tong_so,
            xong,
            nguon,
        };
        let thu_muc = yc.duong_dan.clone();
        // Parse the query once (filters ext:, kind:, size:, date:...). The index only
        // searches by words in the name: give it the words (or ".ext"), then re-filter the results
        // using info read from disk. With no words at all, only direct traversal works.
        // Phân tích câu một lần (bộ lọc ext:, kind:, size:, date:...). Chỉ mục chỉ
        // tìm theo từ trong tên: đưa nó các từ (hay ".đuôi"), rồi lọc lại kết quả
        // bằng thông tin đọc trên đĩa. Không có từ nào thì chỉ duyệt thẳng được.
        // Folder Options ▸ Search: names or contents, no index, system directories.
        // Folder Options ▸ Search: tên hoặc nội dung, không dùng chỉ mục, thư mục hệ thống.
        use crate::tuy_chon::{bat, TuyChon};
        let mut tv = loi::TruyVan::phan_tich(&tim.truy_van);
        if bat(TuyChon::TimNoiDung) {
            tv.tim_ca_noi_dung();
        }
        let tv = Arc::new(tv);
        let bo_thu_muc_he_thong = !bat(TuyChon::TimHeThong);
        // `content:` (or names-or-contents) needs every file read: the name indexes cannot help, walk
        // directly. The same when the user turned the index off for folder searches.
        // `content:` (hay tên-hoặc-nội-dung) phải đọc từng tệp: chỉ mục theo tên không giúp được, duyệt
        // thẳng. Cũng vậy khi người dùng đã tắt chỉ mục cho việc tìm trong thư mục.
        let dung_chi_muc = tv.noi_dung.is_empty() && tv.thay_ten.is_empty() && !bat(TuyChon::TimKhongChiMuc);
        let cau_ten = tv.cau_ten();
        let loc = tv.can_loc_them().then(|| tv.clone());
        // With extra filters, ask the index for more (most may be filtered out).
        // Có lọc thêm thì xin chỉ mục nhiều hơn (phần lớn có thể bị lọc bỏ).
        let tran = if loc.is_some() { GIOI_HAN_KET_QUA * 4 } else { GIOI_HAN_KET_QUA + 1000 };
        // A library: walk each of its folders in turn, totals added up; done after the last one.
        // Thư viện: duyệt lần lượt từng thư mục của nó, cộng dồn tổng; xong sau thư mục cuối.
        if loi::vi_tri_ao::la_thu_vien(&thu_muc) {
            let cac_goc = crate::thu_vien::thu_muc_cua(&thu_muc);
            let tc = tim::tim_thu_muc::TuyChonTim {
                hien_an: tim.hien_an,
                bo_cap_dau: tim.bo_cap_dau,
                gioi_han: GIOI_HAN_KET_QUA,
                loc: Some(tv.clone()),
                bo_thu_muc_he_thong,
                ..Default::default()
            };
            let mut truoc = 0usize;
            for (i, goc) in cac_goc.iter().enumerate() {
                let cuoi = i + 1 == cac_goc.len();
                let mut tong_goc = 0usize;
                tim::tim_thu_muc::tim_trong_thu_muc(goc, cau_ten.as_deref().unwrap_or(""), &tc, &co, |dot| {
                    if co.load(Ordering::SeqCst) {
                        return false;
                    }
                    tong_goc = dot.tong_so;
                    if dot.muc.is_empty() && dot.xong && !cuoi {
                        return true;
                    }
                    gui(lam(dot.muc, truoc + dot.tong_so, dot.xong && cuoi, "thư viện"));
                    true
                });
                if co.load(Ordering::SeqCst) {
                    return;
                }
                truoc += tong_goc;
            }
            if cac_goc.is_empty() {
                gui(lam(Vec::new(), 0, true, "thư viện"));
            }
            return;
        }
        let trong_c = thu_muc.to_str().is_some_and(|s| s.len() >= 2 && s[..2].eq_ignore_ascii_case("C:"));
        if let Some(cau) = cau_ten.as_ref().filter(|_| dung_chi_muc) {
            // 1. Fast index.
            // 1. Chỉ mục nhanh.
            if trong_c {
                let s = thu_muc.to_string_lossy();
                if let Ok(kq) = tim::ong_chi_muc::tim_trong_chi_tiet(cau, tran, &s, hau_to) {
                    gui_ket_qua_chi_muc(&thu_muc, kq, &tim, loc.as_deref(), &co, "chỉ mục nhanh", &|m, t, x, n| gui(lam(m, t, x, n)));
                    return;
                }
            }
            if co.load(Ordering::SeqCst) {
                return;
            }
            // 2. Normal-privilege index.
            // 2. Chỉ mục quyền thường.
            if let Some(cm) = chi_muc {
                if let Some(kq) = cm.tim_trong(cau, tran, &thu_muc, tim.bo_cap_dau) {
                    gui_ket_qua_chi_muc(&thu_muc, kq, &tim, loc.as_deref(), &co, "chỉ mục", &|m, t, x, n| gui(lam(m, t, x, n)));
                    return;
                }
            }
        }
        // 3. Direct traversal (filtering while traversing).
        // 3. Duyệt thẳng (lọc ngay lúc duyệt).
        let tc = tim::tim_thu_muc::TuyChonTim {
            hien_an: tim.hien_an,
            bo_cap_dau: tim.bo_cap_dau,
            gioi_han: GIOI_HAN_KET_QUA,
            loc: Some(tv.clone()),
            bo_thu_muc_he_thong,
            ..Default::default()
        };
        tim::tim_thu_muc::tim_trong_thu_muc(&thu_muc, cau_ten.as_deref().unwrap_or(""), &tc, &co, |dot| {
            if co.load(Ordering::SeqCst) {
                return false;
            }
            gui(lam(dot.muc, dot.tong_so, dot.xong, "duyệt thư mục"));
            true
        });
    });
}

/// "Location" text: the folder containing `duong`, relative to `goc` ("" when directly in the root).
/// Chữ "Vị trí": thư mục chứa `duong`, tính từ `goc` ("" khi nằm ngay trong gốc).
pub fn vi_tri_tu(goc: &Path, duong: &Path) -> String {
    let g = goc.to_string_lossy();
    let g = g.trim_end_matches('\\');
    let cha = duong.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let cha = cha.trim_end_matches('\\');
    match cha.get(..g.len()) {
        Some(dau) if dau.eq_ignore_ascii_case(g) || dau.to_lowercase() == g.to_lowercase() => cha[g.len()..].trim_start_matches('\\').to_string(),
        _ => cha.to_string(),
    }
}

/// Whether the item lies (through some intermediate folder) inside a hidden folder under `goc`.
/// Mục có nằm (qua thư mục trung gian nào đó) trong một thư mục ẩn dưới `goc` không.
fn trong_thu_muc_an(goc: &Path, duong: &Path, nho: &mut HashMap<PathBuf, bool>) -> bool {
    use std::os::windows::fs::MetadataExt;
    let mut p = duong.parent();
    while let Some(d) = p {
        if d.as_os_str().len() <= goc.as_os_str().len() {
            return false;
        }
        let an = *nho
            .entry(d.to_path_buf())
            .or_insert_with(|| std::fs::symlink_metadata(d).map(|m| m.file_attributes() & 0x2 != 0).unwrap_or(false));
        if an {
            return true;
        }
        p = d.parent();
    }
    false
}

/// Reads info for each index result (size, date, attributes) then
/// sends in batches. Items no longer on disk, hidden items (when hidden items are not shown), and items
/// directly in the folder (already shown) are dropped and subtracted from the total.
/// Đọc thông tin từng kết quả của chỉ mục (kích thước, ngày, thuộc tính) rồi
/// gửi theo đợt. Mục không còn trên đĩa, mục ẩn (khi không hiện mục ẩn), mục
/// nằm thẳng trong thư mục (khi đã hiện sẵn) bị bỏ và trừ khỏi tổng.
fn gui_ket_qua_chi_muc(
    goc: &Path,
    kq: tim::KetQuaTim,
    tim: &loi::YeuCauTim,
    loc: Option<&loi::TruyVan>,
    co: &AtomicBool,
    nguon: &'static str,
    gui: &dyn Fn(Vec<MucTep>, usize, bool, &'static str),
) {
    use std::os::windows::fs::MetadataExt;
    let mut tong = kq.tong_so;
    let mut dot: Vec<MucTep> = Vec::new();
    let mut da_gui = 0usize;
    let mut nho = HashMap::new();
    let mut lan_gui = Instant::now();
    let goc_gon = PathBuf::from(goc.to_string_lossy().trim_end_matches('\\'));
    for m in kq.muc {
        if co.load(Ordering::SeqCst) {
            return;
        }
        let d = &m.duong_dan;
        let cap_dau = d.parent().is_some_and(|p| p.as_os_str().len() == goc_gon.as_os_str().len() || p.as_os_str().len() == goc.as_os_str().len());
        let giu = (|| {
            if tim.bo_cap_dau && cap_dau {
                return None;
            }
            let tt = std::fs::symlink_metadata(d).ok()?;
            let an = tt.file_attributes() & 0x2 != 0;
            if !tim.hien_an && (an || trong_thu_muc_an(&goc_gon, d, &mut nho)) {
                return None;
            }
            let ten = d.file_name()?.to_string_lossy().into_owned();
            let ngay = tt.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|x| x.as_secs() as i64);
            let muc = MucTep::moi(ten, m.la_thu_muc, an, tt.len(), ngay);
            // Filters (extension, kind, size, date, phrase): filter using the info just read from disk.
            // Bộ lọc (đuôi, loại, cỡ, ngày, cụm): lọc bằng thông tin vừa đọc trên đĩa.
            if loc.is_some_and(|l| !l.khop(&muc)) {
                return None;
            }
            Some(muc.voi_duong(d.clone(), vi_tri_tu(&goc_gon, d)))
        })();
        match giu {
            Some(muc) if da_gui + dot.len() < GIOI_HAN_KET_QUA => dot.push(muc),
            Some(_) => {}
            None => tong = tong.saturating_sub(1),
        }
        if dot.len() >= CO_DOT || (!dot.is_empty() && lan_gui.elapsed() >= Duration::from_millis(100)) {
            da_gui += dot.len();
            gui(std::mem::take(&mut dot), tong, false, nguon);
            lan_gui = Instant::now();
        }
    }
    if !co.load(Ordering::SeqCst) {
        gui(dot, tong, true, nguon);
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn vi_tri_tinh_tu_thu_muc_dang_tim() {
        assert_eq!(vi_tri_tu(Path::new(r"C:\a"), Path::new(r"C:\a\b\c.txt")), r"b");
        assert_eq!(vi_tri_tu(Path::new(r"C:\a\"), Path::new(r"C:\A\b\d\c.txt")), r"b\d");
        assert_eq!(vi_tri_tu(Path::new(r"C:\a"), Path::new(r"C:\a\c.txt")), "");
        assert_eq!(vi_tri_tu(Path::new(r"C:\"), Path::new(r"C:\x\c.txt")), "x");
        assert_eq!(vi_tri_tu(Path::new(r"C:\a"), Path::new(r"D:\b\c.txt")), r"D:\b");
    }

    /// Nonexistent fast-index pipe: does not touch the machine's fast index.
    /// Ống chỉ mục nhanh không có thật: không đụng chỉ mục nhanh của máy.
    const KHONG_CO: Option<&str> = Some("khong_co_kiem_thu_gd");

    /// Direct traversal source: batches reach the right pane, there is a final batch; cancelling stops sending.
    /// Nguồn duyệt thẳng: đợt về đúng ngăn, có đợt cuối; huỷ thì thôi gửi.
    #[test]
    fn duyet_thang_va_huy() {
        let g = std::env::temp_dir().join(format!("qlt_gd_tim_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&g);
        std::fs::create_dir_all(g.join(r"sau\hon")).unwrap();
        std::fs::write(g.join(r"sau\hon\muc_tieu.txt"), "x").unwrap();
        std::fs::write(g.join("muc_tieu_goc.txt"), "x").unwrap();
        let yc = YeuCauLietKe {
            ma_ngan: 77,
            the_he: 3,
            duong_dan: g.clone(),
            sap_xep: Default::default(),
            tim: Some(loi::YeuCauTim { truy_van: "muc tieu".into(), bo_cap_dau: true, hien_an: false }),
        };
        let (tx, rx) = std::sync::mpsc::channel();
        chay_voi(yc.clone(), None, KHONG_CO, move |lo| {
            let _ = tx.send(lo);
        });
        let mut muc = Vec::new();
        let mut xong = false;
        while let Ok(lo) = rx.recv_timeout(Duration::from_secs(10)) {
            assert_eq!((lo.ma_ngan, lo.the_he), (77, 3));
            muc.extend(lo.muc);
            if lo.xong {
                xong = true;
                break;
            }
        }
        assert!(xong);
        // Items directly in the folder are already in the pane: not sent again.
        // Mục ngay trong thư mục đã có sẵn ở ngăn: không gửi lại.
        assert_eq!(muc.iter().map(|m| m.ten.as_str()).collect::<Vec<_>>(), ["muc_tieu.txt"]);
        assert_eq!(muc[0].phu.as_ref().unwrap().vi_tri, r"sau\hon");

        // Cancel right after sending (during the typing wait): no batches arrive.
        // Huỷ ngay sau khi gửi (trong lúc chờ gõ): không đợt nào về.
        let (tx, rx) = std::sync::mpsc::channel();
        chay_voi(yc.clone(), None, KHONG_CO, move |lo| {
            let _ = tx.send(lo);
        });
        huy(77);
        assert!(rx.recv_timeout(Duration::from_millis(600)).is_err());
        // A new request from the same pane replaces the old one.
        // Yêu cầu mới của cùng ngăn thay yêu cầu cũ.
        let (tx1, rx1) = std::sync::mpsc::channel();
        chay_voi(yc.clone(), None, KHONG_CO, move |lo| {
            let _ = tx1.send(lo);
        });
        let (tx2, rx2) = std::sync::mpsc::channel();
        chay_voi(YeuCauLietKe { the_he: 4, ..yc }, None, KHONG_CO, move |lo| {
            let _ = tx2.send(lo);
        });
        assert!(rx1.recv_timeout(Duration::from_millis(600)).is_err());
        assert_eq!(rx2.recv_timeout(Duration::from_secs(10)).unwrap().the_he, 4);
        let _ = std::fs::remove_dir_all(&g);
    }

    /// Query with only filters (no words): the index cannot be used, traverse directly
    /// and filter by extension and size while traversing.
    /// Câu chỉ có bộ lọc (không có từ nào): chỉ mục không dùng được, duyệt thẳng
    /// và lọc theo đuôi, cỡ ngay lúc duyệt.
    #[test]
    fn bo_loc_khong_co_tu() {
        let g = std::env::temp_dir().join(format!("qlt_gd_loc_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&g);
        std::fs::create_dir_all(g.join(r"con\chau")).unwrap();
        std::fs::write(g.join(r"con\chau\a.pdf"), "1234").unwrap();
        std::fs::write(g.join(r"con\b.pdf"), "").unwrap();
        std::fs::write(g.join(r"con\c.txt"), "1234").unwrap();
        let chay_cau = |cau: &str| {
            let yc = YeuCauLietKe {
                ma_ngan: 91,
                the_he: 1,
                duong_dan: g.clone(),
                sap_xep: Default::default(),
                tim: Some(loi::YeuCauTim { truy_van: cau.into(), bo_cap_dau: true, hien_an: false }),
            };
            let (tx, rx) = std::sync::mpsc::channel();
            chay_voi(yc, None, KHONG_CO, move |lo| {
                let _ = tx.send(lo);
            });
            let mut ten = Vec::new();
            while let Ok(lo) = rx.recv_timeout(Duration::from_secs(10)) {
                ten.extend(lo.muc.into_iter().map(|m| m.ten));
                if lo.xong {
                    break;
                }
            }
            ten.sort();
            ten
        };
        assert_eq!(chay_cau("ext:pdf"), ["a.pdf", "b.pdf"]);
        assert_eq!(chay_cau("*.pdf size:>0"), ["a.pdf"]);
        assert_eq!(chay_cau("kind:tai_lieu size:rat_nho"), ["a.pdf", "c.txt"]);
        assert_eq!(chay_cau("kind:thu_muc"), ["chau"]);
        let _ = std::fs::remove_dir_all(&g);
    }
}
