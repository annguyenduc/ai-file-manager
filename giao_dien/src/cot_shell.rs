//! Windows property columns of the Details view (Authors, Title, Tags, Dimensions, Length,
//! Date taken, Pages), like the extra columns of File Explorer. Values are read only for the rows
//! the list asks for (the visible ones), on one background STA thread, newest requests first;
//! formatted by Windows (`PSFormatForDisplayAlloc`), cached, then the lists redraw.
//! Cột thuộc tính Windows của kiểu Chi tiết (Tác giả, Tiêu đề, Thẻ, Kích thước ảnh, Thời lượng,
//! Ngày chụp, Số trang), như các cột thêm của File Explorer. Chỉ đọc cho các hàng danh sách hỏi
//! (các hàng đang hiện), trên một luồng STA nền, yêu cầu mới nhất trước; Windows định dạng giá trị
//! (`PSFormatForDisplayAlloc`), giữ trong bộ đệm, rồi danh sách vẽ lại.

use loi::MucTep;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};

/// Id of the first property column (`CotGD.ma`); ids 0…6 are the app's own columns.
/// Mã của cột thuộc tính đầu tiên (`CotGD.ma`); mã 0…6 là cột riêng của ứng dụng.
pub const MA_DAU: i32 = 7;
/// Number of property columns.
/// Số cột thuộc tính.
pub const SO: usize = 7;

/// Canonical Windows property names, in column order.
/// Tên chuẩn của thuộc tính Windows, theo thứ tự cột.
const THUOC_TINH: [&str; SO] = [
    "System.Author",
    "System.Title",
    "System.Keywords",
    "System.Image.Dimensions",
    "System.Media.Duration",
    "System.Photo.DateTaken",
    "System.Document.PageCount",
];
/// Column names (English, Vietnamese), same order.
/// Tên cột (tiếng Anh, tiếng Việt), cùng thứ tự.
pub const TEN: [(&str, &str); SO] = [
    ("Authors", "Tác giả"),
    ("Title", "Tiêu đề"),
    ("Tags", "Thẻ"),
    ("Dimensions", "Kích thước ảnh"),
    ("Length", "Thời lượng"),
    ("Date taken", "Ngày chụp"),
    ("Pages", "Số trang"),
];

/// At most this many files kept in the cache.
/// Tối đa chừng này tệp trong bộ đệm.
const TOI_DA_DEM: usize = 5000;
/// Requests waiting beyond this are dropped, oldest first (scrolled past; asked again when shown).
/// Yêu cầu chờ quá số này thì bỏ, cũ trước (đã cuộn qua; hiện lại thì hỏi lại).
const TOI_DA_CHO: usize = 256;

/// Values of one file, in column order ("" when the file has none).
/// Giá trị của một tệp, theo thứ tự cột ("" khi tệp không có).
pub type GiaTri = [String; SO];

#[derive(Default)]
struct TrangThai {
    da: HashMap<String, GiaTri>,
    dang: HashSet<String>,
}

thread_local! {
    static TT: RefCell<TrangThai> = RefCell::new(TrangThai::default());
}

/// Is `ma` a property column?
/// `ma` có phải cột thuộc tính không?
pub fn la_cot(ma: i32) -> bool {
    (MA_DAU..MA_DAU + SO as i32).contains(&ma)
}

/// Column name in the current language.
/// Tên cột theo ngôn ngữ hiện tại.
pub fn ten_cot(ma: i32) -> &'static str {
    let (en, vi) = TEN[(ma - MA_DAU) as usize];
    loi::ngon_ngu::tr(en, vi)
}

/// Cache key: lowercase path + modified time + size (a changed file is read again).
/// Khoá bộ đệm: đường dẫn chữ thường + giờ sửa + cỡ (tệp đã đổi thì đọc lại).
fn khoa(duong: &Path, muc: &MucTep) -> String {
    format!("{}|{}|{}", duong.to_string_lossy().to_lowercase(), muc.ngay_sua.unwrap_or(0), muc.kich_thuoc)
}

/// Values already read for a file, without asking.
/// Giá trị đã đọc của một tệp, không hỏi thêm.
pub fn da_co(thu_muc: &Path, muc: &MucTep) -> Option<GiaTri> {
    let k = khoa(&thu_muc.join(&muc.ten), muc);
    TT.with(|t| t.borrow().da.get(&k).cloned())
}

/// Values of a file for the list: from the cache, or asked on the background thread (the lists
/// redraw when they arrive). Folders have none.
/// Giá trị của một tệp cho danh sách: từ bộ đệm, hoặc hỏi ở luồng nền (danh sách vẽ lại khi có).
/// Thư mục thì không có.
pub fn cua(thu_muc: &Path, muc: &MucTep) -> Option<GiaTri> {
    if muc.la_thu_muc {
        return None;
    }
    let duong = thu_muc.join(&muc.ten);
    let k = khoa(&duong, muc);
    TT.with(|t| {
        let mut t = t.borrow_mut();
        if let Some(g) = t.da.get(&k) {
            return Some(g.clone());
        }
        if t.dang.insert(k.clone()) {
            hoi(k, duong);
        }
        None
    })
}

/// Sends a request to the background thread (started the first time).
/// Gửi yêu cầu cho luồng nền (khởi động lần đầu).
fn hoi(k: String, duong: PathBuf) {
    static GUI: OnceLock<Mutex<Sender<(String, PathBuf)>>> = OnceLock::new();
    let gui = GUI.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<(String, PathBuf)>();
        let _ = std::thread::Builder::new().name("cot-shell".into()).spawn(move || {
            #[cfg(windows)]
            // SAFETY: initializes COM once for this thread, which lives as long as the app.
            // SAFETY: khởi tạo COM một lần cho luồng này, luồng sống suốt ứng dụng.
            let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
            let khoa_tt = khoa_thuoc_tinh();
            let mut cho: Vec<(String, PathBuf)> = Vec::new();
            loop {
                if cho.is_empty() {
                    match rx.recv() {
                        Ok(v) => cho.push(v),
                        Err(_) => return,
                    }
                }
                cho.extend(rx.try_iter());
                // Too many waiting: drop the oldest (they are asked again if still shown).
                // Chờ quá nhiều: bỏ yêu cầu cũ nhất (còn hiện thì sẽ được hỏi lại).
                let bo: Vec<String> = if cho.len() > TOI_DA_CHO { cho.drain(..cho.len() - TOI_DA_CHO).map(|(k, _)| k).collect() } else { Vec::new() };
                // Newest first: the rows on screen now.
                // Mới nhất trước: các hàng đang trên màn hình.
                let Some((k, duong)) = cho.pop() else { continue };
                let gia = doc(&duong, &khoa_tt);
                let _ = slint::invoke_from_event_loop(move || nhan(k, gia, bo));
            }
        });
        Mutex::new(tx)
    });
    if let Ok(g) = gui.lock() {
        let _ = g.send((k, duong));
    }
}

fn nhan(k: String, gia: GiaTri, bo: Vec<String>) {
    TT.with(|t| {
        let mut t = t.borrow_mut();
        for b in bo {
            t.dang.remove(&b);
        }
        t.dang.remove(&k);
        if t.da.len() >= TOI_DA_DEM {
            t.da.clear();
        }
        t.da.insert(k, gia);
    });
    crate::hinh_xem::goi_ve(false);
}

#[cfg(windows)]
type KhoaTT = Vec<Option<windows::Win32::Foundation::PROPERTYKEY>>;
#[cfg(not(windows))]
type KhoaTT = ();

/// Property keys of the columns (looked up once on the background thread).
/// Khoá thuộc tính của các cột (tra một lần trên luồng nền).
#[cfg(windows)]
fn khoa_thuoc_tinh() -> KhoaTT {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::UI::Shell::PropertiesSystem::PSGetPropertyKeyFromName;
    THUOC_TINH
        .iter()
        .map(|ten| {
            let mut k = PROPERTYKEY::default();
            // SAFETY: `k` is a valid out pointer for the call.
            // SAFETY: `k` là con trỏ ra hợp lệ cho lời gọi.
            unsafe { PSGetPropertyKeyFromName(&HSTRING::from(*ten), &mut k) }.ok().map(|_| k)
        })
        .collect()
}

#[cfg(not(windows))]
fn khoa_thuoc_tinh() -> KhoaTT {}

/// Reads the column values of a file (on the background STA thread).
/// Đọc giá trị các cột của một tệp (trên luồng STA nền).
#[cfg(windows)]
fn doc(duong: &Path, khoa_tt: &KhoaTT) -> GiaTri {
    use windows::core::HSTRING;
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, PSFormatForDisplayAlloc, GPS_BESTEFFORT, PDFF_DEFAULT};
    use windows::Win32::UI::Shell::{IShellItem2, SHCreateItemFromParsingName};

    let mut ra: GiaTri = Default::default();
    // SAFETY: every COM object is owned by windows-rs and released on drop; strings allocated by
    // Windows are freed right after copying.
    // SAFETY: mọi đối tượng COM do windows-rs giữ và thả khi ra khỏi phạm vi; chuỗi do Windows
    // cấp được giải phóng ngay sau khi chép.
    unsafe {
        let Ok(muc) = SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(duong.as_os_str()), None) else { return ra };
        let Ok(kho) = muc.GetPropertyStore::<IPropertyStore>(GPS_BESTEFFORT) else { return ra };
        for (o, k) in ra.iter_mut().zip(khoa_tt) {
            let Some(k) = k else { continue };
            let Ok(gia) = kho.GetValue(k) else { continue };
            let Ok(p) = PSFormatForDisplayAlloc(k, &gia, PDFF_DEFAULT) else { continue };
            if p.is_null() {
                continue;
            }
            let chu = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as *const _));
            // Windows marks reading direction with invisible characters (U+200E, U+200F...): drop them.
            // Windows đánh dấu chiều đọc bằng ký tự ẩn (U+200E, U+200F...): bỏ đi.
            *o = chu.chars().filter(|c| !matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}')).collect::<String>().trim().to_string();
        }
    }
    ra
}

#[cfg(not(windows))]
fn doc(_: &Path, _: &KhoaTT) -> GiaTri {
    Default::default()
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn ma_va_ten_cot() {
        assert!(la_cot(MA_DAU) && la_cot(MA_DAU + SO as i32 - 1));
        assert!(!la_cot(6) && !la_cot(MA_DAU + SO as i32));
        assert_eq!(TEN.len(), THUOC_TINH.len());
    }

    /// A real picture of Windows: its Dimensions column is filled (run by hand: `--ignored`).
    /// Một ảnh thật của Windows: cột Kích thước ảnh có giá trị (chạy tay: `--ignored`).
    #[test]
    #[ignore]
    #[cfg(windows)]
    fn doc_anh_that() {
        // SAFETY: COM for this test thread.
        // SAFETY: COM cho luồng thử này.
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
        let anh = Path::new(r"C:\Windows\Web\Screen\img100.jpg");
        let g = doc(anh, &khoa_thuoc_tinh());
        println!("{g:?}");
        assert!(!g[3].is_empty(), "{g:?}");
    }
}
