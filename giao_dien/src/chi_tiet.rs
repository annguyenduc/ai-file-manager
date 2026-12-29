//! Details of the selected file under the preview, like the Details pane of File Explorer 11:
//! date created, attributes, location (read right away), then the properties Windows lists for that
//! file type in `System.PropList.PreviewDetails` (picture dimensions, duration, authors, pages,
//! camera, artist...), with the labels and values Windows formats (in the language of Windows).
//! The Windows properties are read on one background STA thread (a slow file never blocks the UI),
//! kept in a small cache, then the pane redraws.
//! Chi tiết của tệp đang chọn dưới hình xem trước, như khung Chi tiết của File Explorer 11:
//! ngày tạo, thuộc tính, vị trí (đọc ngay), rồi các thuộc tính Windows liệt kê cho loại tệp đó ở
//! `System.PropList.PreviewDetails` (kích thước ảnh, thời lượng, tác giả, số trang, máy ảnh,
//! nghệ sĩ...), với nhãn và giá trị do Windows định dạng (theo ngôn ngữ của Windows).
//! Thuộc tính Windows đọc trên một luồng STA nền (tệp chậm không làm treo giao diện), giữ trong
//! bộ đệm nhỏ, rồi khung vẽ lại.

use loi::MucTep;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};

/// One row: (label, value).
/// Một dòng: (nhãn, giá trị).
pub type Dong = (String, String);

/// At most this many files kept in the cache.
/// Tối đa chừng này tệp trong bộ đệm.
const TOI_DA_DEM: usize = 400;
/// At most this many Windows rows per file (the pane stays short).
/// Tối đa chừng này dòng Windows cho mỗi tệp (khung không quá dài).
const TOI_DA_DONG: usize = 14;

/// Properties already shown above (name, type, size, date modified) or by our own rows, and sharing.
/// Thuộc tính đã hiện phía trên (tên, loại, kích thước, ngày sửa) hoặc ở dòng của mình, và chia sẻ.
const BO_QUA: [&str; 14] = [
    "System.ItemNameDisplay",
    "System.ItemNameDisplayWithoutExtension",
    "System.FileName",
    "System.ItemTypeText",
    "System.ItemType",
    "System.Size",
    "System.DateModified",
    "System.DateCreated",
    "System.FileAttributes",
    "System.ItemFolderPathDisplay",
    "System.ItemFolderPathDisplayNarrow",
    "System.ItemPathDisplay",
    // Sharing (lists accounts of the machine: noise in a preview, and private).
    // Chia sẻ (liệt kê tài khoản của máy: thừa trong khung xem trước, và riêng tư).
    "System.SharedWith",
    "System.Sharing.SharingStatus",
];

#[derive(Default)]
struct TrangThai {
    /// Cache key → rows.
    /// Khoá bộ đệm → các dòng.
    da: HashMap<String, Vec<Dong>>,
    dang: HashSet<String>,
}

thread_local! {
    static TT: RefCell<TrangThai> = RefCell::new(TrangThai::default());
}

/// Cache key: lowercase path + modified time (a changed file is read again).
/// Khoá bộ đệm: đường dẫn chữ thường + giờ sửa (tệp đã đổi thì đọc lại).
fn khoa(duong: &Path, muc: &MucTep) -> String {
    format!("{}|{}|{}", duong.to_string_lossy().to_lowercase(), muc.ngay_sua.unwrap_or(0), muc.kich_thuoc)
}

/// Rows of the selected item: our own rows, then the Windows rows when they are ready (asked on the
/// background thread the first time; the pane redraws when they arrive).
/// Các dòng của mục đang chọn: dòng của mình, rồi dòng Windows khi đã có (lần đầu thì hỏi ở luồng
/// nền; khung vẽ lại khi có kết quả).
pub fn cua(thu_muc: &Path, muc: &MucTep, doc_windows: bool) -> Vec<Dong> {
    let mut ra = Vec::new();
    let ngay_tao = muc
        .ngay_tao
        .and_then(loi::he_thong::gio_dia_phuong)
        .map(|(nam, thang, ngay, gio, phut)| loi::dinh_dang::ngay_gio(nam, thang, ngay, gio, phut));
    if let Some(n) = ngay_tao {
        ra.push((loi::ngon_ngu::tr("Date created", "Ngày tạo").to_string(), n));
    }
    let tt = muc.chu_thuoc_tinh();
    if !tt.is_empty() {
        ra.push((loi::ngon_ngu::tr("Attributes", "Thuộc tính").to_string(), tt));
    }
    if muc.phu.is_some() {
        ra.push((loi::ngon_ngu::tr("Location", "Vị trí").to_string(), thu_muc.display().to_string()));
    }
    if !doc_windows || crate::thiet_bi::la(thu_muc) {
        return ra;
    }
    let duong = thu_muc.join(&muc.ten);
    let k = khoa(&duong, muc);
    let co = TT.with(|t| {
        let mut t = t.borrow_mut();
        if let Some(d) = t.da.get(&k) {
            return Some(d.clone());
        }
        if t.dang.insert(k.clone()) {
            hoi(k.clone(), duong);
        }
        None
    });
    if let Some(d) = co {
        ra.extend(d);
    }
    ra
}

/// Sends a request to the background thread (started the first time).
/// Gửi yêu cầu cho luồng nền (khởi động lần đầu).
fn hoi(k: String, duong: PathBuf) {
    static GUI: OnceLock<Mutex<Sender<(String, PathBuf)>>> = OnceLock::new();
    let gui = GUI.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<(String, PathBuf)>();
        let _ = std::thread::Builder::new().name("chi-tiet".into()).spawn(move || {
            #[cfg(windows)]
            // SAFETY: initializes COM once for this thread, which lives as long as the app.
            // SAFETY: khởi tạo COM một lần cho luồng này, luồng sống suốt ứng dụng.
            let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
            while let Ok(mut viec) = rx.recv() {
                // Keep only the newest request: arrowing through a list skips the files passed over;
                // the skipped ones are asked again if they are selected later.
                // Chỉ giữ yêu cầu mới nhất: đi phím mũi tên qua danh sách thì bỏ các tệp lướt qua;
                // tệp bị bỏ sẽ được hỏi lại nếu sau này được chọn.
                let mut bo = Vec::new();
                while let Ok(moi) = rx.try_recv() {
                    bo.push(std::mem::replace(&mut viec, moi).0);
                }
                let (k, duong) = viec;
                let dong = doc(&duong);
                let _ = slint::invoke_from_event_loop(move || nhan(k, dong, bo));
            }
        });
        Mutex::new(tx)
    });
    if let Ok(g) = gui.lock() {
        let _ = g.send((k, duong));
    }
}

fn nhan(k: String, dong: Vec<Dong>, bo: Vec<String>) {
    TT.with(|t| {
        let mut t = t.borrow_mut();
        for b in bo {
            t.dang.remove(&b);
        }
        t.dang.remove(&k);
        if t.da.len() >= TOI_DA_DEM {
            t.da.clear();
        }
        t.da.insert(k, dong);
    });
    crate::hinh_xem::goi_ve(true);
}

/// Reads the Windows rows of a file (on the background STA thread).
/// Đọc các dòng Windows của một tệp (trên luồng STA nền).
#[cfg(windows)]
fn doc(duong: &Path) -> Vec<Dong> {
    use windows::core::{HSTRING, PWSTR};
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyDescription, IPropertyDescriptionList, IPropertyStore, PSFormatForDisplayAlloc, PSGetPropertyKeyFromName, GPS_BESTEFFORT, PDFF_DEFAULT};
    use windows::Win32::UI::Shell::{IShellItem2, SHCreateItemFromParsingName};

    unsafe fn chuoi(p: PWSTR) -> Option<String> {
        if p.is_null() {
            return None;
        }
        let s = unsafe { p.to_string() }.ok();
        unsafe { CoTaskMemFree(Some(p.0 as *const _)) };
        s
    }

    let mut ra = Vec::new();
    // SAFETY: every COM object is owned by windows-rs and released on drop; strings allocated by
    // Windows are freed in `chuoi`.
    // SAFETY: mọi đối tượng COM do windows-rs giữ và thả khi ra khỏi phạm vi; chuỗi do Windows
    // cấp được giải phóng ở `chuoi`.
    unsafe {
        let Ok(muc) = SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(duong.as_os_str()), None) else { return ra };
        let mut k_ds = PROPERTYKEY::default();
        if PSGetPropertyKeyFromName(&HSTRING::from("System.PropList.PreviewDetails"), &mut k_ds).is_err() {
            return ra;
        }
        let Ok(ds) = muc.GetPropertyDescriptionList::<IPropertyDescriptionList>(&k_ds) else { return ra };
        let Ok(kho) = muc.GetPropertyStore::<IPropertyStore>(GPS_BESTEFFORT) else { return ra };
        let so = ds.GetCount().unwrap_or(0);
        for i in 0..so {
            if ra.len() >= TOI_DA_DONG {
                break;
            }
            let Ok(mo_ta) = ds.GetAt::<IPropertyDescription>(i) else { continue };
            let ten = mo_ta.GetCanonicalName().ok().and_then(|p| chuoi(p)).unwrap_or_default();
            if BO_QUA.contains(&ten.as_str()) {
                continue;
            }
            let mut k = PROPERTYKEY::default();
            if mo_ta.GetPropertyKey(&mut k).is_err() {
                continue;
            }
            let Ok(gia) = kho.GetValue(&k) else { continue };
            let Some(chu) = PSFormatForDisplayAlloc(&k, &gia, PDFF_DEFAULT).ok().and_then(|p| chuoi(p)) else { continue };
            // Windows marks reading direction with invisible characters (U+200E, U+200F...): drop them.
            // Windows đánh dấu chiều đọc bằng ký tự ẩn (U+200E, U+200F...): bỏ đi.
            let chu: String = chu.chars().filter(|c| !matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}')).collect();
            let chu = chu.trim().to_string();
            if chu.is_empty() {
                continue;
            }
            let nhan = mo_ta.GetDisplayName().ok().and_then(|p| chuoi(p)).filter(|s| !s.is_empty()).unwrap_or(ten);
            ra.push((nhan, chu));
        }
    }
    ra
}

#[cfg(not(windows))]
fn doc(_: &Path) -> Vec<Dong> {
    Vec::new()
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    /// Our own rows: date created, attributes; a search result also shows its folder.
    /// Dòng của mình: ngày tạo, thuộc tính; kết quả tìm còn hiện thư mục.
    #[test]
    fn dong_cua_minh() {
        let mut m = MucTep::moi("a.txt".into(), false, false, 10, Some(1_700_000_000));
        m.ngay_tao = Some(1_600_000_000);
        m.thuoc_tinh = 0x1 | 0x20;
        let d = cua(Path::new("C:\\x"), &m, false);
        assert_eq!(d.len(), 2);
        assert_eq!(d[1].1, "RA");
        let m = m.voi_duong(PathBuf::from("C:\\x\\a.txt"), "x".into());
        assert_eq!(cua(Path::new("C:\\x"), &m, false).len(), 3);
    }

    /// The Windows properties of a real picture (ignored by default: needs the Windows shell).
    /// Thuộc tính Windows của một ảnh thật (bỏ qua mặc định: cần shell của Windows).
    #[test]
    #[ignore]
    fn doc_anh_that() {
        let d = std::env::temp_dir().join(format!("qlt_chi_tiet_{}.bmp", std::process::id()));
        // 2x1 24-bit BMP.
        // BMP 24 bit 2x1.
        let mut b = vec![b'B', b'M'];
        b.extend(62u32.to_le_bytes());
        b.extend([0u8; 4]);
        b.extend(54u32.to_le_bytes());
        b.extend(40u32.to_le_bytes());
        b.extend(2i32.to_le_bytes());
        b.extend(1i32.to_le_bytes());
        b.extend(1u16.to_le_bytes());
        b.extend(24u16.to_le_bytes());
        b.extend([0u8; 24]);
        b.extend([0u8; 8]);
        std::fs::write(&d, &b).unwrap();
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
        let r = doc(&d);
        let _ = std::fs::remove_file(&d);
        println!("{r:?}");
        assert!(r.iter().any(|(_, v)| v.contains('2') && v.contains('1')), "{r:?}");
    }
}
