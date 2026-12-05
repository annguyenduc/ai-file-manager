//! Phần gọi Windows: thư mục nhà, thư mục quen, lối tắt, ổ đĩa, giờ địa phương,
//! mở tệp bằng ứng dụng mặc định. Tất cả chạy bằng quyền thường, chỉ đọc
//! thông tin (riêng `mo_bang_ung_dung_mac_dinh` nhờ Windows mở một tệp).

use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use crate::ngon_ngu::tr;
use crate::vi_tri_ao::ViTriAo;
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{FILETIME, MAX_PATH, SYSTEMTIME};
use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows_sys::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Videos,
    SHGetKnownFolderPath, ShellExecuteW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const O_CO_DINH: u32 = 3; // DRIVE_FIXED

/// Biểu tượng của một lối tắt ở ngăn điều hướng. Số thứ tự được giao diện dùng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BieuTuongLoiTat {
    Nha = 0,
    ManHinhNen = 1,
    TaiVe = 2,
    TaiLieu = 3,
    Anh = 4,
    ODia = 5,
    Nhac = 6,
    Video = 7,
    /// Thư mục thường (thư mục ghim ở Truy cập nhanh, mục ở Trang chủ).
    ThuMuc = 8,
    MayNay = 9,
    /// Tệp thường (mục "Gần đây" ở Trang chủ).
    Tep = 10,
}

/// Nhóm của lối tắt ở ngăn điều hướng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NhomLoiTat {
    /// Trang chủ.
    Dau = 0,
    /// Thư mục ghim ở Truy cập nhanh (giao diện thêm vào sau khi hỏi Windows).
    Ghim = 1,
    /// Các ổ đĩa, thụt vào dưới "Máy này".
    ODia = 2,
    /// Sáu thư mục quen của Windows.
    QuenThuoc = 3,
    /// Mục "Máy này".
    MayNay = 4,
}

#[derive(Debug, Clone)]
pub struct LoiTat {
    pub ten: String,
    pub duong_dan: PathBuf,
    pub bieu_tuong: BieuTuongLoiTat,
    pub nhom: NhomLoiTat,
}

/// Chuỗi UTF-16 kết thúc bằng 0 để truyền cho Windows.
fn chuoi_rong(duong: &Path) -> Vec<u16> {
    duong.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

/// Thư mục nhà của người dùng.
pub fn thu_muc_nha() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\"))
}

/// Hỏi Windows vị trí một thư mục quen thuộc (đúng cả khi đã dời sang ổ khác).
fn thu_muc_quen(ma: &GUID) -> Option<PathBuf> {
    let mut con_tro: *mut u16 = std::ptr::null_mut();
    // SAFETY: `ma` trỏ tới GUID hợp lệ; `con_tro` nhận vùng nhớ do Windows
    // cấp, được giải phóng bằng CoTaskMemFree bên dưới dù thành công hay không.
    let ket_qua = unsafe { SHGetKnownFolderPath(ma, 0, std::ptr::null_mut(), &mut con_tro) };
    let duong = if ket_qua >= 0 && !con_tro.is_null() {
        // SAFETY: Windows trả chuỗi UTF-16 kết thúc bằng 0.
        let dai = unsafe { (0..).take_while(|i| *con_tro.add(*i) != 0).count() };
        let lat = unsafe { std::slice::from_raw_parts(con_tro, dai) };
        Some(PathBuf::from(OsString::from_wide(lat)))
    } else {
        None
    };
    // SAFETY: con trỏ do SHGetKnownFolderPath cấp (hoặc null, vẫn hợp lệ).
    unsafe { CoTaskMemFree(con_tro as *const _) };
    duong.filter(|d| d.is_dir())
}

/// Sáu thư mục quen của Windows theo thứ tự ở ngăn điều hướng (Màn hình nền,
/// Tải về, Tài liệu, Ảnh, Nhạc, Video); chỉ những thư mục đang có thật.
pub fn thu_muc_quen_thuoc() -> Vec<LoiTat> {
    let quen: [(&str, &GUID, BieuTuongLoiTat); 6] = [
        (tr("Desktop", "Màn hình nền"), &FOLDERID_Desktop, BieuTuongLoiTat::ManHinhNen),
        (tr("Downloads", "Tải về"), &FOLDERID_Downloads, BieuTuongLoiTat::TaiVe),
        (tr("Documents", "Tài liệu"), &FOLDERID_Documents, BieuTuongLoiTat::TaiLieu),
        (tr("Pictures", "Ảnh"), &FOLDERID_Pictures, BieuTuongLoiTat::Anh),
        (tr("Music", "Nhạc"), &FOLDERID_Music, BieuTuongLoiTat::Nhac),
        ("Video", &FOLDERID_Videos, BieuTuongLoiTat::Video),
    ];
    quen.into_iter()
        .filter_map(|(ten, ma, bieu_tuong)| {
            thu_muc_quen(ma).map(|duong_dan| LoiTat { ten: ten.to_string(), duong_dan, bieu_tuong, nhom: NhomLoiTat::QuenThuoc })
        })
        .collect()
}

/// Các lối tắt cố định của ngăn điều hướng: Trang chủ, sáu thư mục quen, Máy
/// này. Thư mục ghim (Truy cập nhanh) và ổ đĩa do giao diện chèn thêm.
pub fn loi_tat() -> Vec<LoiTat> {
    let mut ds = vec![LoiTat {
        ten: ViTriAo::TrangChu.ten().to_string(),
        duong_dan: ViTriAo::TrangChu.duong(),
        bieu_tuong: BieuTuongLoiTat::Nha,
        nhom: NhomLoiTat::Dau,
    }];
    ds.extend(thu_muc_quen_thuoc());
    ds.push(LoiTat {
        ten: ViTriAo::MayNay.ten().to_string(),
        duong_dan: ViTriAo::MayNay.duong(),
        bieu_tuong: BieuTuongLoiTat::MayNay,
        nhom: NhomLoiTat::MayNay,
    });
    ds
}

/// Nhãn của một ổ cố định; trống nếu ổ không đặt nhãn hoặc không đọc được.
fn nhan_o(goc: &Path) -> String {
    let goc_rong = chuoi_rong(goc);
    let mut nhan = [0u16; MAX_PATH as usize + 1];
    // SAFETY: các bộ đệm có kích thước đúng như đã khai; các tham số không
    // cần thì truyền null theo tài liệu của GetVolumeInformationW.
    let ok = unsafe {
        GetVolumeInformationW(
            goc_rong.as_ptr(),
            nhan.as_mut_ptr(),
            nhan.len() as u32,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0,
        )
    };
    if ok == 0 {
        return String::new();
    }
    let dai = nhan.iter().position(|c| *c == 0).unwrap_or(nhan.len());
    String::from_utf16_lossy(&nhan[..dai])
}

/// Các ổ đĩa đang có. Chỉ đọc nhãn của ổ cố định để không bị chờ ổ mạng
/// hay ổ rời chưa sẵn sàng. `doc_nhan` tắt thì không đọc nhãn nào, mọi ổ
/// hiện tên chung (dùng khi tự chụp hình, vì nhãn ổ là dữ liệu riêng của
/// người dùng).
pub fn o_dia(doc_nhan: bool) -> Vec<LoiTat> {
    // SAFETY: hàm không nhận tham số, trả về mặt nạ bit các chữ ổ đĩa.
    let mat_na = unsafe { GetLogicalDrives() };
    let mut ds = Vec::new();
    for i in 0..26u32 {
        if mat_na & (1 << i) == 0 {
            continue;
        }
        let chu = (b'A' + i as u8) as char;
        let goc = PathBuf::from(format!("{chu}:\\"));
        let goc_rong = chuoi_rong(&goc);
        // SAFETY: `goc_rong` là chuỗi UTF-16 kết thúc bằng 0.
        let kieu = unsafe { GetDriveTypeW(goc_rong.as_ptr()) };
        let nhan = if doc_nhan && kieu == O_CO_DINH { nhan_o(&goc) } else { String::new() };
        let ten = if !nhan.is_empty() {
            format!("{nhan} ({chu}:)")
        } else if kieu == O_CO_DINH {
            crate::trf!("Local Disk ({chu}:)", "Ổ đĩa ({chu}:)")
        } else {
            crate::trf!("Removable or network drive ({chu}:)", "Ổ rời hoặc mạng ({chu}:)")
        };
        ds.push(LoiTat { ten, duong_dan: goc, bieu_tuong: BieuTuongLoiTat::ODia, nhom: NhomLoiTat::ODia });
    }
    ds
}

/// Đổi giây tính từ 1970 (UTC) sang giờ địa phương: (năm, tháng, ngày, giờ, phút).
pub fn gio_dia_phuong(giay_unix: i64) -> Option<(u16, u16, u16, u16, u16)> {
    // FILETIME đếm từng 100 nano giây kể từ 1601.
    const LECH_1601_1970: i64 = 11_644_473_600;
    let dem = giay_unix.checked_add(LECH_1601_1970)?.checked_mul(10_000_000)?;
    if dem < 0 {
        return None;
    }
    let moc = FILETIME { dwLowDateTime: dem as u32, dwHighDateTime: (dem >> 32) as u32 };
    let rong = SYSTEMTIME { wYear: 0, wMonth: 0, wDayOfWeek: 0, wDay: 0, wHour: 0, wMinute: 0, wSecond: 0, wMilliseconds: 0 };
    let (mut utc, mut dia_phuong) = (rong, rong);
    // SAFETY: mọi con trỏ đều trỏ tới biến cục bộ hợp lệ; múi giờ null nghĩa
    // là dùng múi giờ đang đặt của máy.
    let ok = unsafe {
        FileTimeToSystemTime(&moc, &mut utc) != 0
            && SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut dia_phuong) != 0
    };
    ok.then_some((dia_phuong.wYear, dia_phuong.wMonth, dia_phuong.wDay, dia_phuong.wHour, dia_phuong.wMinute))
}

/// Nhờ Windows mở tệp bằng ứng dụng mặc định (như nháy đúp trong File Explorer).
pub fn mo_bang_ung_dung_mac_dinh(tep: &Path) -> Result<(), String> {
    let tep_rong = chuoi_rong(tep);
    let lenh: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: các chuỗi đều kết thúc bằng 0 và sống tới hết lời gọi.
    let ket_qua = unsafe {
        ShellExecuteW(std::ptr::null_mut(), lenh.as_ptr(), tep_rong.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL)
    };
    // Theo tài liệu của ShellExecuteW: giá trị lớn hơn 32 là thành công.
    if ket_qua as usize > 32 {
        Ok(())
    } else {
        let ma = ket_qua as usize;
        Err(crate::trf!("Windows couldn't open this file (code {ma}).", "Windows không mở được tệp này (mã {ma})."))
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn gio_dia_phuong_hop_ly() {
        // 01/01/2024 00:00:00 UTC; giờ địa phương lệch tối đa 14 tiếng nên
        // ngày phải là 31/12/2023 hoặc 01/01/2024.
        let (nam, thang, ngay, gio, phut) = gio_dia_phuong(1_704_067_200).unwrap();
        assert!((nam, thang, ngay) == (2024, 1, 1) || (nam, thang, ngay) == (2023, 12, 31));
        assert!(gio < 24 && phut < 60);
    }

    #[test]
    fn co_o_dia_va_trang_chu() {
        let o = o_dia(true);
        assert_eq!(o.len(), o_dia(false).len());
        assert!(!o.is_empty());
        assert!(o.iter().all(|l| l.duong_dan.to_string_lossy().ends_with(":\\")));
        crate::ngon_ngu::dat(crate::ngon_ngu::NgonNgu::Vi);
        let lt = loi_tat();
        assert_eq!(lt[0].ten, "Trang chủ");
        assert_eq!(crate::vi_tri_ao::cua(&lt[0].duong_dan), Some(ViTriAo::TrangChu));
        let cuoi = lt.last().unwrap();
        assert_eq!(crate::vi_tri_ao::cua(&cuoi.duong_dan), Some(ViTriAo::MayNay));
        assert!(lt[1..lt.len() - 1].iter().all(|l| l.duong_dan.is_dir() && l.nhom == NhomLoiTat::QuenThuoc));
    }
}
