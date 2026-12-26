//! Clipboard for Cut / Copy / Paste and "Copy path".
//!
//! Two modes:
//! - **Windows** (normal run): CF_HDROP format (DROPFILES structure + list of UTF-16
//!   paths) plus "Preferred DropEffect" (1 = copy, 2 = move), like File Explorer, so copying
//!   works back and forth with Explorer. Text paths use CF_UNICODETEXT.
//! - **Internal** (automated mode, test scripts): kept only in the process's memory, NEVER reads
//!   or writes the Windows clipboard (so automated runs don't touch the user's clipboard).
//!
//! Building and reading DROPFILES data are pure functions ([`dung_dropfiles`], [`doc_dropfiles`]),
//! with in-memory unit tests. The real clipboard path (OpenClipboard, SetClipboardData...) is not
//! yet tested automatically.
//! Bảng tạm (clipboard) cho Cắt / Chép / Dán và "Sao chép đường dẫn".
//!
//! Hai chế độ:
//! - **Windows** (chạy thường): định dạng CF_HDROP (cấu trúc DROPFILES + danh sách đường dẫn
//!   UTF-16) kèm "Preferred DropEffect" (1 = chép, 2 = chuyển), giống File Explorer, nên chép
//!   qua lại được với Explorer. Đường dẫn chữ dùng CF_UNICODETEXT.
//! - **Nội bộ** (chế độ tự chạy, kịch bản thử): chỉ giữ trong bộ nhớ của tiến trình, KHÔNG đọc
//!   hay ghi bảng tạm của Windows (để lần thử tự động không đụng bảng tạm của người dùng).
//!
//! Dựng và đọc dữ liệu DROPFILES là hàm thuần ([`dung_dropfiles`], [`doc_dropfiles`]), có kiểm
//! thử đơn vị trong bộ nhớ. Đường gọi bảng tạm thật (OpenClipboard, SetClipboardData...) chưa
//! được thử tự động.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;

/// Standard Windows format codes.
/// Mã định dạng chuẩn của Windows.
const CF_UNICODETEXT: u32 = 13;
const CF_HDROP: u32 = 15;
/// Size of the DROPFILES structure: pFiles (4), pt (8), fNC (4), fWide (4).
/// Cỡ cấu trúc DROPFILES: pFiles (4), pt (8), fNC (4), fWide (4).
const CO_DROPFILES: usize = 20;
const DROPEFFECT_COPY: u32 = 1;
const DROPEFFECT_MOVE: u32 = 2;

thread_local! {
    static NOI_BO: Cell<bool> = const { Cell::new(false) };
    /// Internal clipboard: (paths, is cut), and text (copied path).
    /// Bảng tạm nội bộ: (các đường dẫn, là cắt), và chữ (đường dẫn đã chép).
    static TEP: RefCell<Option<(Vec<PathBuf>, bool)>> = const { RefCell::new(None) };
    static CHU: RefCell<String> = const { RefCell::new(String::new()) };
    static SO_THU_TU: Cell<u32> = const { Cell::new(0) };
    /// Items of a phone put here by this window: (clipboard sequence number, is cut).
    /// Mục trên điện thoại do cửa sổ này đặt lên: (số thứ tự bảng tạm, là cắt).
    static CAT_THIET_BI: Cell<(u32, bool)> = const { Cell::new((0, false)) };
}

/// Chooses internal mode (automated mode) or the Windows clipboard.
/// Chọn chế độ nội bộ (chế độ tự chạy) hay bảng tạm Windows.
pub fn dat_noi_bo(noi_bo: bool) {
    NOI_BO.with(|n| n.set(noi_bo));
}

pub fn la_noi_bo() -> bool {
    NOI_BO.with(|n| n.get())
}

/// Builds a DROPFILES block (fWide = 1): 20-byte header, zero-terminated UTF-16 paths,
/// plus one extra 0 character terminating the list.
/// Dựng khối DROPFILES (fWide = 1): tiêu đề 20 byte, các đường dẫn UTF-16 kết thúc bằng 0,
/// thêm một ký tự 0 kết thúc danh sách.
pub fn dung_dropfiles(ds: &[PathBuf]) -> Vec<u8> {
    use std::os::windows::ffi::OsStrExt;
    let mut v = Vec::with_capacity(CO_DROPFILES + ds.len() * 128);
    v.extend_from_slice(&(CO_DROPFILES as u32).to_le_bytes());
    v.extend_from_slice(&[0u8; 12]); // pt (0, 0), fNC = 0
    v.extend_from_slice(&1u32.to_le_bytes()); // fWide
    for p in ds {
        for c in p.as_os_str().encode_wide() {
            v.extend_from_slice(&c.to_le_bytes());
        }
        v.extend_from_slice(&[0, 0]);
    }
    v.extend_from_slice(&[0, 0]);
    v
}

/// Reads a DROPFILES block (set by Explorer or another app). Corrupt data returns an empty list.
/// Đọc khối DROPFILES (do Explorer hay ứng dụng khác đặt). Dữ liệu hỏng thì trả danh sách rỗng.
pub fn doc_dropfiles(du_lieu: &[u8]) -> Vec<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    if du_lieu.len() < CO_DROPFILES {
        return Vec::new();
    }
    let p_files = u32::from_le_bytes([du_lieu[0], du_lieu[1], du_lieu[2], du_lieu[3]]) as usize;
    let rong = u32::from_le_bytes([du_lieu[16], du_lieu[17], du_lieu[18], du_lieu[19]]) != 0;
    let Some(than) = du_lieu.get(p_files..) else { return Vec::new() };
    let mut ra = Vec::new();
    if rong {
        let chu: Vec<u16> = than.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        for manh in chu.split(|&c| c == 0) {
            if manh.is_empty() {
                break;
            }
            ra.push(PathBuf::from(std::ffi::OsString::from_wide(manh)));
        }
    } else {
        // ANSI form (rare): read as Latin-1 so nothing breaks; good enough for ASCII paths.
        // Dạng ANSI (hiếm): đọc theo Latin-1 cho khỏi hỏng, đủ cho đường dẫn ASCII.
        for manh in than.split(|&c| c == 0) {
            if manh.is_empty() {
                break;
            }
            ra.push(PathBuf::from(manh.iter().map(|&b| b as char).collect::<String>()));
        }
    }
    ra
}

/// Reads the "Preferred DropEffect" value: if the move bit (2) is set, it's a cut.
/// Đọc giá trị "Preferred DropEffect": có bit chuyển (2) thì là cắt.
pub fn la_cat(hieu_ung: &[u8]) -> bool {
    hieu_ung.len() >= 4 && u32::from_le_bytes([hieu_ung[0], hieu_ung[1], hieu_ung[2], hieu_ung[3]]) & DROPEFFECT_MOVE != 0
}

/// Puts files on the clipboard (cut or copy). `hwnd` is the app's window (clipboard owner).
/// Đặt các tệp lên bảng tạm (cắt hoặc chép). `hwnd` là cửa sổ của ứng dụng (chủ bảng tạm).
pub fn ghi_tep(ds: &[PathBuf], cat: bool, hwnd: isize) -> Result<(), String> {
    if la_noi_bo() {
        TEP.with(|t| *t.borrow_mut() = Some((ds.to_vec(), cat)));
        SO_THU_TU.with(|s| s.set(s.get() + 1));
        return Ok(());
    }
    let hieu_ung = if cat { DROPEFFECT_MOVE } else { DROPEFFECT_COPY };
    if crate::thiet_bi::co_thiet_bi(ds) {
        return ghi_doi_tuong(ds, hieu_ung);
    }
    win::ghi(hwnd, &[(CF_HDROP, dung_dropfiles(ds)), (win::dinh_dang_hieu_ung(), hieu_ung.to_le_bytes().to_vec())])
}

/// Items of a phone have no path to write: the shell's data object goes on the clipboard, so
/// pasting works here and in File Explorer.
/// Mục trên điện thoại không có đường dẫn để ghi: đặt đối tượng dữ liệu của shell lên bảng tạm, nên
/// dán được cả ở đây lẫn trong File Explorer.
fn ghi_doi_tuong(ds: &[PathBuf], hieu_ung: u32) -> Result<(), String> {
    use windows::Win32::System::Ole::OleSetClipboard;
    let dl = crate::thiet_bi::du_lieu(ds)?;
    crate::lenh_tep::keo_tha::ghi_so_du_lieu(&dl, "Preferred DropEffect", hieu_ung);
    // SAFETY: UI thread, where OLE is initialized; the clipboard keeps its own reference.
    // SAFETY: luồng giao diện, đã khởi tạo OLE; bảng tạm giữ tham chiếu riêng.
    unsafe { OleSetClipboard(&dl) }.map_err(|e| loi::trf!("Windows didn't accept the clipboard data ({}).", "Windows không nhận dữ liệu bảng tạm ({}).", e.message()))?;
    CAT_THIET_BI.with(|c| c.set((win::so_thu_tu(), hieu_ung == DROPEFFECT_MOVE)));
    Ok(())
}

/// Files on the clipboard and whether it's a cut. `None` when the clipboard has no files.
/// Các tệp trên bảng tạm và có phải là cắt không. `None` khi bảng tạm không có tệp.
pub fn doc_tep(hwnd: isize) -> Option<(Vec<PathBuf>, bool)> {
    if la_noi_bo() {
        return TEP.with(|t| t.borrow().clone());
    }
    // Copied from a phone (here or in File Explorer): no CF_HDROP, only item id lists.
    // Chép từ điện thoại (ở đây hay ở File Explorer): không có CF_HDROP, chỉ có danh sách định danh.
    let ds = match win::doc(hwnd, CF_HDROP) {
        Some(du_lieu) => doc_dropfiles(&du_lieu),
        None => crate::thiet_bi::tu_khoi_dinh_danh(&win::doc(hwnd, win::dinh_dang_dinh_danh())?),
    };
    if ds.is_empty() {
        return None;
    }
    let cat = CAT_THIET_BI.with(|c| c.get()) == (win::so_thu_tu(), true) || win::doc(hwnd, win::dinh_dang_hieu_ung()).is_some_and(|h| la_cat(&h));
    Some((ds, cat))
}

/// Whether the clipboard has files (to enable the Paste button). Only asks Windows, doesn't open the clipboard.
/// Bảng tạm có tệp không (để bật nút Dán). Chỉ hỏi Windows, không mở bảng tạm.
pub fn co_tep() -> bool {
    if la_noi_bo() {
        return TEP.with(|t| t.borrow().is_some());
    }
    win::co_dinh_dang(CF_HDROP) || win::co_dinh_dang(win::dinh_dang_dinh_danh())
}

/// Clipboard change sequence number (to know when to re-check the Paste button).
/// Số thứ tự thay đổi của bảng tạm (để biết khi nào cần xem lại nút Dán).
pub fn so_thu_tu() -> u32 {
    if la_noi_bo() {
        return SO_THU_TU.with(|s| s.get());
    }
    win::so_thu_tu()
}

/// After pasting cut files: clear the clipboard (the files are no longer at the old location), like Explorer.
/// Sau khi dán các tệp đã cắt: dọn bảng tạm (tệp không còn ở chỗ cũ), như Explorer.
pub fn xoa_sau_khi_cat(hwnd: isize) {
    if la_noi_bo() {
        TEP.with(|t| *t.borrow_mut() = None);
        SO_THU_TU.with(|s| s.set(s.get() + 1));
        return;
    }
    let _ = win::ghi(hwnd, &[]);
}

/// Puts text (a path) on the clipboard.
/// Đặt chữ (đường dẫn) lên bảng tạm.
pub fn ghi_chu(chu: &str, hwnd: isize) -> Result<(), String> {
    if la_noi_bo() {
        CHU.with(|c| *c.borrow_mut() = chu.to_string());
        return Ok(());
    }
    let mut du_lieu = Vec::new();
    for c in chu.encode_utf16().chain(std::iter::once(0)) {
        du_lieu.extend_from_slice(&c.to_le_bytes());
    }
    win::ghi(hwnd, &[(CF_UNICODETEXT, du_lieu)])
}

/// Text on the internal clipboard (for test scripts to print).
/// Chữ trên bảng tạm nội bộ (cho kịch bản thử in ra).
pub fn chu_noi_bo() -> String {
    CHU.with(|c| c.borrow().clone())
}

/// Real Windows clipboard calls.
/// Lời gọi bảng tạm thật của Windows.
mod win {
    use windows_sys::Win32::Foundation::{GlobalFree, HWND};
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, IsClipboardFormatAvailable,
        OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};

    pub fn dinh_dang_hieu_ung() -> u32 {
        dang_ky("Preferred DropEffect")
    }

    /// Item id lists of the shell (CFSTR_SHELLIDLIST). / Danh sách định danh của shell (CFSTR_SHELLIDLIST).
    pub fn dinh_dang_dinh_danh() -> u32 {
        dang_ky("Shell IDList Array")
    }

    fn dang_ky(ten: &str) -> u32 {
        let ten: Vec<u16> = ten.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: the string is zero-terminated and lives until the call ends.
        // SAFETY: chuỗi kết thúc bằng 0 và sống tới hết lời gọi.
        unsafe { RegisterClipboardFormatW(ten.as_ptr()) }
    }

    pub fn co_dinh_dang(dinh_dang: u32) -> bool {
        // SAFETY: only queries, doesn't open the clipboard.
        // SAFETY: chỉ hỏi, không mở bảng tạm.
        unsafe { IsClipboardFormatAvailable(dinh_dang) != 0 }
    }

    pub fn so_thu_tu() -> u32 {
        // SAFETY: no parameters.
        // SAFETY: không tham số.
        unsafe { GetClipboardSequenceNumber() }
    }

    /// Opens the clipboard (retrying a few times if another app has it open), runs `viec`, closes it.
    /// Mở bảng tạm (thử lại vài lần nếu ứng dụng khác đang mở), chạy `viec`, đóng lại.
    fn mo<T>(hwnd: isize, viec: impl FnOnce() -> T) -> Option<T> {
        for _ in 0..10 {
            // SAFETY: hwnd is the app's own window (or 0).
            // SAFETY: hwnd là cửa sổ của chính ứng dụng (hoặc 0).
            if unsafe { OpenClipboard(hwnd as HWND) } != 0 {
                let kq = viec();
                // SAFETY: opened successfully above.
                // SAFETY: đã mở thành công ở trên.
                unsafe { CloseClipboard() };
                return Some(kq);
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        None
    }

    /// Clears the clipboard then sets the formats. An empty list only clears.
    /// Xoá bảng tạm rồi đặt các định dạng. Danh sách rỗng thì chỉ xoá.
    pub fn ghi(hwnd: isize, cac: &[(u32, Vec<u8>)]) -> Result<(), String> {
        mo(hwnd, || {
            // SAFETY: the clipboard is open by this thread.
            // SAFETY: bảng tạm đang mở bởi luồng này.
            if unsafe { EmptyClipboard() } == 0 {
                return Err(loi::ngon_ngu::tr("Couldn't clear the clipboard", "Không xoá được bảng tạm").to_string());
            }
            for (dinh_dang, du_lieu) in cac {
                // SAFETY: allocates global memory, copies the data in, hands it to the clipboard; on failure frees it.
                // SAFETY: cấp vùng nhớ toàn cục, chép dữ liệu vào, giao cho bảng tạm; hỏng thì tự giải phóng.
                unsafe {
                    let h = GlobalAlloc(GMEM_MOVEABLE, du_lieu.len().max(1));
                    if h.is_null() {
                        return Err(loi::ngon_ngu::tr("Couldn't allocate memory for the clipboard", "Không cấp được bộ nhớ cho bảng tạm").to_string());
                    }
                    let p = GlobalLock(h) as *mut u8;
                    if p.is_null() {
                        GlobalFree(h);
                        return Err(loi::ngon_ngu::tr("Couldn't lock clipboard memory", "Không khoá được bộ nhớ bảng tạm").to_string());
                    }
                    std::ptr::copy_nonoverlapping(du_lieu.as_ptr(), p, du_lieu.len());
                    GlobalUnlock(h);
                    if SetClipboardData(*dinh_dang, h).is_null() {
                        GlobalFree(h);
                        return Err(loi::ngon_ngu::tr("Windows didn't accept the clipboard data", "Windows không nhận dữ liệu bảng tạm").to_string());
                    }
                }
            }
            Ok(())
        })
        .unwrap_or_else(|| Err(loi::ngon_ngu::tr("The clipboard is being used by another app", "Bảng tạm đang bị ứng dụng khác giữ").to_string()))
    }

    /// Reads the whole data block of one format.
    /// Đọc nguyên khối dữ liệu của một định dạng.
    pub fn doc(hwnd: isize, dinh_dang: u32) -> Option<Vec<u8>> {
        if !co_dinh_dang(dinh_dang) {
            return None;
        }
        mo(hwnd, || {
            // SAFETY: the clipboard is open; the memory belongs to the clipboard, locked only to copy out, then unlocked.
            // SAFETY: bảng tạm đang mở; vùng nhớ thuộc bảng tạm, chỉ khoá để chép ra rồi mở khoá.
            unsafe {
                let h = GetClipboardData(dinh_dang);
                if h.is_null() {
                    return None;
                }
                let p = GlobalLock(h) as *const u8;
                if p.is_null() {
                    return None;
                }
                let v = std::slice::from_raw_parts(p, GlobalSize(h)).to_vec();
                GlobalUnlock(h);
                Some(v)
            }
        })
        .flatten()
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn dropfiles_dung_roi_doc_lai() {
        let ds = vec![PathBuf::from(r"C:\Dự án\Báo cáo tháng 11.docx"), PathBuf::from(r"D:\a b\c")];
        let khoi = dung_dropfiles(&ds);
        // Header: pFiles = 20, fWide = 1; ends with two 0 characters (4 zero bytes).
        // Tiêu đề: pFiles = 20, fWide = 1; kết thúc bằng hai ký tự 0 (4 byte 0).
        assert_eq!(&khoi[..4], &20u32.to_le_bytes());
        assert_eq!(&khoi[16..20], &1u32.to_le_bytes());
        assert_eq!(&khoi[khoi.len() - 4..], &[0, 0, 0, 0]);
        assert_eq!(doc_dropfiles(&khoi), ds);
    }

    #[test]
    fn dropfiles_cua_explorer_va_du_lieu_hong() {
        // Block as Explorer sets it: pFiles = 20, with coordinates, fWide = 1.
        // Khối như Explorer đặt: pFiles = 20, có toạ độ, fWide = 1.
        let mut khoi = vec![20, 0, 0, 0, 5, 0, 0, 0, 7, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0];
        for c in "C:\\x.txt\0\0".encode_utf16() {
            khoi.extend_from_slice(&c.to_le_bytes());
        }
        assert_eq!(doc_dropfiles(&khoi), [PathBuf::from(r"C:\x.txt")]);
        // ANSI form.
        // Dạng ANSI.
        let mut ansi = vec![20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        ansi.extend_from_slice(b"C:\\a.txt\0C:\\b.txt\0\0");
        assert_eq!(doc_dropfiles(&ansi), [PathBuf::from(r"C:\a.txt"), PathBuf::from(r"C:\b.txt")]);
        // Corrupt: too short, pFiles points outside.
        // Hỏng: ngắn quá, pFiles chỉ ra ngoài.
        assert!(doc_dropfiles(&[1, 2, 3]).is_empty());
        let mut sai = khoi.clone();
        sai[0] = 0xFF;
        assert!(doc_dropfiles(&sai).is_empty());
    }

    #[test]
    fn hieu_ung_cat_chep() {
        assert!(la_cat(&2u32.to_le_bytes()));
        assert!(la_cat(&3u32.to_le_bytes()));
        assert!(!la_cat(&1u32.to_le_bytes()));
        assert!(!la_cat(&[]));
    }

    #[test]
    fn che_do_noi_bo_khong_dung_bang_tam_windows() {
        dat_noi_bo(true);
        assert!(!co_tep());
        let ds = vec![PathBuf::from(r"C:\x.txt")];
        let truoc = so_thu_tu();
        ghi_tep(&ds, true, 0).unwrap();
        assert!(co_tep() && so_thu_tu() != truoc);
        assert_eq!(doc_tep(0), Some((ds, true)));
        xoa_sau_khi_cat(0);
        assert_eq!(doc_tep(0), None);
        ghi_chu(r"C:\x.txt", 0).unwrap();
        assert_eq!(chu_noi_bo(), r"C:\x.txt");
    }
}
