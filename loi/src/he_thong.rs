//! Windows calls: home directory, known folders, shortcuts, drives, local time,
//! opening a file with its default app. All run with normal privileges and only read
//! information (except `mo_bang_ung_dung_mac_dinh`, which asks Windows to open a file).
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
use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows_sys::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Videos,
    SHGetKnownFolderPath, ShellExecuteW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const O_CO_DINH: u32 = 3; // DRIVE_FIXED
const O_ROI: u32 = 2; // DRIVE_REMOVABLE
const O_QUANG: u32 = 5; // DRIVE_CDROM

/// Folder Options ▸ Hide empty drives / Show drive letters, set by the UI (`dat_tuy_chon_o`).
/// The defaults here keep every drive and its letter.
/// Folder Options ▸ Ẩn ổ đĩa trống / Hiện chữ ổ đĩa, do giao diện đặt (`dat_tuy_chon_o`).
/// Mặc định ở đây là giữ mọi ổ và chữ ổ.
static AN_O_TRONG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static HIEN_CHU_O: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Sets how [`o_dia`] lists drives: leave out removable / disc drives with nothing inserted; put
/// the drive letter in the name.
/// Đặt cách [`o_dia`] liệt kê ổ: bỏ ổ rời / ổ quang chưa có gì bên trong; ghi chữ ổ vào tên.
pub fn dat_tuy_chon_o(an_o_trong: bool, hien_chu_o: bool) {
    AN_O_TRONG.store(an_o_trong, std::sync::atomic::Ordering::Relaxed);
    HIEN_CHU_O.store(hien_chu_o, std::sync::atomic::Ordering::Relaxed);
}

/// Whether the drive root `goc` ("Z:\") is a network drive (Explorer lists those under "Network locations").
/// Gốc ổ `goc` ("Z:\") có phải ổ mạng không (Explorer xếp chúng vào "Network locations").
pub fn la_o_mang(goc: &Path) -> bool {
    const O_MANG: u32 = 4; // DRIVE_REMOTE
    let goc_rong = chuoi_rong(goc);
    // SAFETY: `goc_rong` is a null-terminated UTF-16 string.
    // SAFETY: `goc_rong` là chuỗi UTF-16 kết thúc bằng 0.
    unsafe { GetDriveTypeW(goc_rong.as_ptr()) == O_MANG }
}

/// Whether a removable or disc drive has something inserted (asking for its free space succeeds).
/// Ổ rời hoặc ổ quang có gì bên trong không (hỏi được dung lượng trống của nó).
fn o_co_dia(goc: &Path) -> bool {
    use windows_sys::Win32::System::Diagnostics::Debug::{SetThreadErrorMode, SEM_FAILCRITICALERRORS};
    let goc_rong = chuoi_rong(goc);
    let (mut cu, mut tong) = (0u32, 0u64);
    // SAFETY: the pointers are valid local variables; the string is null-terminated. The error mode is
    // restored right after, so only this probe is silenced.
    // SAFETY: các con trỏ là biến cục bộ hợp lệ; chuỗi kết thúc bằng 0. Chế độ lỗi được trả lại
    // ngay sau đó, nên chỉ lần dò này là im lặng.
    unsafe {
        SetThreadErrorMode(SEM_FAILCRITICALERRORS, &mut cu);
        let ok = GetDiskFreeSpaceExW(goc_rong.as_ptr(), std::ptr::null_mut(), &mut tong, std::ptr::null_mut()) != 0;
        SetThreadErrorMode(cu, std::ptr::null_mut());
        ok
    }
}

/// Icon of a shortcut in the navigation pane. The ordinal is used by the UI.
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
    /// Normal folder (folder pinned in Quick access, item on Home).
    /// Thư mục thường (thư mục ghim ở Truy cập nhanh, mục ở Trang chủ).
    ThuMuc = 8,
    MayNay = 9,
    /// Normal file (a "Recent" item on Home).
    /// Tệp thường (mục "Gần đây" ở Trang chủ).
    Tep = 10,
    /// Recycle Bin.
    /// Thùng rác.
    ThungRac = 11,
    /// The OneDrive folder.
    /// Thư mục OneDrive.
    OneDrive = 12,
    /// Phone, tablet or camera plugged in (no drive letter).
    /// Điện thoại, máy tính bảng, máy ảnh đang cắm (không có chữ ổ).
    ThietBi = 13,
    /// Network.
    /// Mạng.
    Mang = 14,
    /// Libraries.
    /// Thư viện.
    ThuVien = 15,
}

/// Group of a shortcut in the navigation pane.
/// Nhóm của lối tắt ở ngăn điều hướng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NhomLoiTat {
    /// Home.
    /// Trang chủ.
    Dau = 0,
    /// Folder pinned in Quick access (added by the UI after asking Windows).
    /// Thư mục ghim ở Truy cập nhanh (giao diện thêm vào sau khi hỏi Windows).
    Ghim = 1,
    /// Drives, indented under "This PC".
    /// Các ổ đĩa, thụt vào dưới "Máy này".
    ODia = 2,
    /// The six Windows known folders and the Recycle Bin.
    /// Sáu thư mục quen của Windows và Thùng rác.
    QuenThuoc = 3,
    /// The "This PC" item.
    /// Mục "Máy này".
    MayNay = 4,
    /// Last group, after the drives (Libraries, Network), with a separator before it.
    /// Nhóm cuối, sau các ổ đĩa (Thư viện, Mạng), có vạch ngăn phía trước.
    Cuoi = 5,
    /// OneDrive, and the pinned folders that live in a cloud service (Google Drive…).
    /// OneDrive, và các thư mục đã ghim nằm ở một dịch vụ đám mây (Google Drive…).
    DamMay = 6,
}

#[derive(Debug, Clone)]
pub struct LoiTat {
    pub ten: String,
    pub duong_dan: PathBuf,
    pub bieu_tuong: BieuTuongLoiTat,
    pub nhom: NhomLoiTat,
}

/// Null-terminated UTF-16 string to pass to Windows.
/// Chuỗi UTF-16 kết thúc bằng 0 để truyền cho Windows.
fn chuoi_rong(duong: &Path) -> Vec<u16> {
    duong.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

/// The user's home directory.
/// Thư mục nhà của người dùng.
pub fn thu_muc_nha() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\"))
}

/// Ask Windows for the location of a known folder (correct even if it was moved to another drive).
/// Hỏi Windows vị trí một thư mục quen thuộc (đúng cả khi đã dời sang ổ khác).
fn thu_muc_quen(ma: &GUID) -> Option<PathBuf> {
    let mut con_tro: *mut u16 = std::ptr::null_mut();
    // SAFETY: `ma` points to a valid GUID; `con_tro` receives memory allocated by Windows,
    // freed with CoTaskMemFree below whether or not the call succeeded.
    // SAFETY: `ma` trỏ tới GUID hợp lệ; `con_tro` nhận vùng nhớ do Windows
    // cấp, được giải phóng bằng CoTaskMemFree bên dưới dù thành công hay không.
    let ket_qua = unsafe { SHGetKnownFolderPath(ma, 0, std::ptr::null_mut(), &mut con_tro) };
    let duong = if ket_qua >= 0 && !con_tro.is_null() {
        // SAFETY: Windows returns a null-terminated UTF-16 string.
        // SAFETY: Windows trả chuỗi UTF-16 kết thúc bằng 0.
        let dai = unsafe { (0..).take_while(|i| *con_tro.add(*i) != 0).count() };
        let lat = unsafe { std::slice::from_raw_parts(con_tro, dai) };
        Some(PathBuf::from(OsString::from_wide(lat)))
    } else {
        None
    };
    // SAFETY: the pointer was allocated by SHGetKnownFolderPath (or is null, which is still valid).
    // SAFETY: con trỏ do SHGetKnownFolderPath cấp (hoặc null, vẫn hợp lệ).
    unsafe { CoTaskMemFree(con_tro as *const _) };
    duong.filter(|d| d.is_dir())
}

/// A known folder from its id written as text (`{FDD39AD0-238F-46AF-ADB4-6C85480369C7}`, the
/// `knownfolder:` locations of a library).
/// Một thư mục quen từ mã viết dạng chữ (`{FDD39AD0-238F-46AF-ADB4-6C85480369C7}`, vị trí
/// `knownfolder:` của một thư viện).
pub fn thu_muc_quen_theo_ma(ma: &str) -> Option<PathBuf> {
    let hex: String = ma.trim().trim_matches(['{', '}']).chars().filter(|c| *c != '-').collect();
    if hex.len() != 32 {
        return None;
    }
    thu_muc_quen(&GUID::from_u128(u128::from_str_radix(&hex, 16).ok()?))
}

/// The six Windows known folders in navigation-pane order (Desktop,
/// Downloads, Documents, Pictures, Music, Videos); only those that actually exist.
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

/// Key of a shortcut in the saved order.
/// Khoá của một lối tắt trong thứ tự đã lưu.
pub fn khoa_loi_tat(duong: &Path) -> String {
    duong.to_string_lossy().trim_end_matches('\\').to_lowercase()
}

/// Inserts into `ra` every element of `goc` it lacks, each right after the one preceding it in `goc`.
/// Chèn vào `ra` mọi phần tử của `goc` còn thiếu, mỗi phần tử đứng ngay sau phần tử liền trước nó trong `goc`.
pub fn chen_thieu<T: PartialEq + Clone>(ra: &mut Vec<T>, goc: &[T]) {
    for (i, x) in goc.iter().enumerate() {
        if !ra.contains(x) {
            let cho = if i == 0 { 0 } else { ra.iter().position(|y| *y == goc[i - 1]).map_or(0, |p| p + 1) };
            ra.insert(cho, x.clone());
        }
    }
}

/// Applies the order the user dragged (`thu_tu`, keys of [`khoa_loi_tat`]). An item missing from it
/// (just pinned) goes right after the item that precedes it by default.
/// Áp thứ tự người dùng đã kéo (`thu_tu`, khoá của [`khoa_loi_tat`]). Mục chưa có trong đó (vừa
/// ghim) đứng ngay sau mục liền trước nó theo mặc định.
pub fn xep_loi_tat(ds: Vec<LoiTat>, thu_tu: &[String]) -> Vec<LoiTat> {
    let khoa: Vec<String> = ds.iter().map(|l| khoa_loi_tat(&l.duong_dan)).collect();
    let mut ra: Vec<String> = thu_tu.iter().filter(|k| khoa.contains(k)).cloned().collect();
    chen_thieu(&mut ra, &khoa);
    let mut ds: Vec<(String, LoiTat)> = khoa.into_iter().zip(ds).collect();
    ds.sort_by_key(|(k, _)| ra.iter().position(|x| x == k));
    ds.into_iter().map(|(_, l)| l).collect()
}

/// The fixed shortcuts of the navigation pane: Home and the Desktop, the other known folders, the
/// Recycle Bin, OneDrive, This PC. Pinned folders (Quick access) and drives are inserted by the UI.
/// Các lối tắt cố định của ngăn điều hướng: Trang chủ và Màn hình nền, các thư mục quen còn lại,
/// Thùng rác, OneDrive, Máy này. Thư mục ghim (Truy cập nhanh) và ổ đĩa do giao diện chèn thêm.
pub fn loi_tat() -> Vec<LoiTat> {
    let mut ds = vec![LoiTat {
        ten: ViTriAo::TrangChu.ten().to_string(),
        duong_dan: ViTriAo::TrangChu.duong(),
        bieu_tuong: BieuTuongLoiTat::Nha,
        nhom: NhomLoiTat::Dau,
    }];
    // The Desktop right under Home.
    // Màn hình nền ngay dưới Trang chủ.
    let (man_hinh, quen): (Vec<LoiTat>, Vec<LoiTat>) = thu_muc_quen_thuoc().into_iter().partition(|l| l.bieu_tuong == BieuTuongLoiTat::ManHinhNen);
    ds.extend(man_hinh.into_iter().map(|l| LoiTat { nhom: NhomLoiTat::Dau, ..l }));
    ds.extend(quen);
    ds.push(LoiTat { ten: ViTriAo::ThungRac.ten().to_string(), duong_dan: ViTriAo::ThungRac.duong(), bieu_tuong: BieuTuongLoiTat::ThungRac, nhom: NhomLoiTat::QuenThuoc });
    // Only when signed in: the folder exists.
    // Chỉ khi đã đăng nhập: thư mục có thật.
    if let Some(od) = thu_muc_onedrive() {
        ds.push(LoiTat { ten: "OneDrive".to_string(), duong_dan: od, bieu_tuong: BieuTuongLoiTat::OneDrive, nhom: NhomLoiTat::DamMay });
    }
    ds.push(LoiTat {
        ten: ViTriAo::MayNay.ten().to_string(),
        duong_dan: ViTriAo::MayNay.duong(),
        bieu_tuong: BieuTuongLoiTat::MayNay,
        nhom: NhomLoiTat::MayNay,
    });
    ds
}

/// Shortcuts after the drives: Libraries (when shown, like File Explorer's "Show libraries"), then
/// Network.
/// Lối tắt sau các ổ đĩa: Thư viện (khi bật, như "Show libraries" của File Explorer), rồi Mạng.
pub fn loi_tat_cuoi(hien_thu_vien: bool) -> Vec<LoiTat> {
    let thu_vien = LoiTat { ten: ViTriAo::ThuVien.ten().to_string(), duong_dan: ViTriAo::ThuVien.duong(), bieu_tuong: BieuTuongLoiTat::ThuVien, nhom: NhomLoiTat::Cuoi };
    hien_thu_vien.then_some(thu_vien).into_iter().chain([
        LoiTat { ten: ViTriAo::Mang.ten().to_string(), duong_dan: ViTriAo::Mang.duong(), bieu_tuong: BieuTuongLoiTat::Mang, nhom: NhomLoiTat::Cuoi },
    ])
    .collect()
}

/// The signed-in OneDrive folder (personal first, then work / school), if it exists.
/// Thư mục OneDrive đã đăng nhập (cá nhân trước, rồi cơ quan / trường học), nếu có.
pub fn thu_muc_onedrive() -> Option<PathBuf> {
    ["OneDriveConsumer", "OneDrive", "OneDriveCommercial"].iter().filter_map(|k| std::env::var_os(k)).map(PathBuf::from).find(|d| d.is_dir())
}

/// Label of a fixed drive; blank if the drive has no label or it cannot be read.
/// Nhãn của một ổ cố định; trống nếu ổ không đặt nhãn hoặc không đọc được.
fn nhan_o(goc: &Path) -> String {
    let goc_rong = chuoi_rong(goc);
    let mut nhan = [0u16; MAX_PATH as usize + 1];
    // SAFETY: the buffers have exactly the declared sizes; unneeded parameters
    // are passed as null per the GetVolumeInformationW documentation.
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

/// Google Drive labels its drives "address - Google Drive" cut to 32 characters ("me@example.com -
/// Goog..."): the cut-off ending says nothing, so only the part before it is shown.
/// Google Drive đặt nhãn ổ là "địa chỉ - Google Drive" cắt còn 32 ký tự ("me@example.com - Goog..."):
/// phần đuôi bị cắt không nói lên gì, nên chỉ hiện phần trước nó.
fn gon_nhan(nhan: &str) -> &str {
    match nhan.strip_suffix("...").and_then(|n| n.rsplit_once(" - ")) {
        Some((dau, duoi)) if !dau.trim().is_empty() && "Google Drive".starts_with(duoi.trim()) => dau.trim(),
        _ => nhan,
    }
}

/// Whether a drive label is one Google Drive gives ("address - Google Drive", possibly cut off).
/// Nhãn ổ có phải do Google Drive đặt không ("địa chỉ - Google Drive", có thể bị cắt).
fn la_nhan_google(nhan: &str) -> bool {
    nhan.ends_with("Google Drive") || gon_nhan(nhan) != nhan
}

/// Whether the drive of `duong` is one Google Drive mounts. Only fixed drives are asked (Google
/// Drive's are): a network or removable drive could keep the caller waiting.
/// Ổ chứa `duong` có phải ổ do Google Drive gắn vào không. Chỉ hỏi ổ cố định (ổ Google Drive là
/// loại này): ổ mạng hay ổ rời có thể bắt bên gọi chờ.
pub fn tren_o_google(duong: &Path) -> bool {
    let Some(goc) = duong.ancestors().last().filter(|g| g.to_string_lossy().ends_with(":\\")) else { return false };
    let goc_rong = chuoi_rong(goc);
    // SAFETY: `goc_rong` is a null-terminated UTF-16 string.
    // SAFETY: `goc_rong` là chuỗi UTF-16 kết thúc bằng 0.
    unsafe { GetDriveTypeW(goc_rong.as_ptr()) == O_CO_DINH && la_nhan_google(&nhan_o(goc)) }
}

/// The drives currently present. Only reads labels of fixed drives to avoid waiting on network drives
/// or removable drives that are not ready. With `doc_nhan` off no label is read and every drive
/// shows a generic name (used for automated screenshots, since drive labels are the user's
/// private data).
/// Các ổ đĩa đang có. Chỉ đọc nhãn của ổ cố định để không bị chờ ổ mạng
/// hay ổ rời chưa sẵn sàng. `doc_nhan` tắt thì không đọc nhãn nào, mọi ổ
/// hiện tên chung (dùng khi tự chụp hình, vì nhãn ổ là dữ liệu riêng của
/// người dùng).
pub fn o_dia(doc_nhan: bool) -> Vec<LoiTat> {
    // SAFETY: the function takes no parameters and returns a bitmask of drive letters.
    // SAFETY: hàm không nhận tham số, trả về mặt nạ bit các chữ ổ đĩa.
    let mat_na = unsafe { GetLogicalDrives() };
    let an_o_trong = AN_O_TRONG.load(std::sync::atomic::Ordering::Relaxed);
    let hien_chu_o = HIEN_CHU_O.load(std::sync::atomic::Ordering::Relaxed);
    let mut ds = Vec::new();
    for i in 0..26u32 {
        if mat_na & (1 << i) == 0 {
            continue;
        }
        let chu = (b'A' + i as u8) as char;
        let goc = PathBuf::from(format!("{chu}:\\"));
        let goc_rong = chuoi_rong(&goc);
        // SAFETY: `goc_rong` is a null-terminated UTF-16 string.
        // SAFETY: `goc_rong` là chuỗi UTF-16 kết thúc bằng 0.
        let kieu = unsafe { GetDriveTypeW(goc_rong.as_ptr()) };
        if an_o_trong && matches!(kieu, O_ROI | O_QUANG) && !o_co_dia(&goc) {
            continue;
        }
        let nhan = if doc_nhan && kieu == O_CO_DINH { nhan_o(&goc) } else { String::new() };
        let ten = if !nhan.is_empty() {
            gon_nhan(&nhan).to_string()
        } else if kieu == O_CO_DINH {
            tr("Local Disk", "Ổ đĩa").to_string()
        } else {
            tr("Removable or network drive", "Ổ rời hoặc mạng").to_string()
        };
        let ten = if hien_chu_o { format!("{ten} ({chu}:)") } else { ten };
        ds.push(LoiTat { ten, duong_dan: goc, bieu_tuong: BieuTuongLoiTat::ODia, nhom: NhomLoiTat::ODia });
    }
    ds
}

/// Convert seconds since 1970 (UTC) to local time: (year, month, day, hour, minute).
/// Đổi giây tính từ 1970 (UTC) sang giờ địa phương: (năm, tháng, ngày, giờ, phút).
pub fn gio_dia_phuong(giay_unix: i64) -> Option<(u16, u16, u16, u16, u16)> {
    // FILETIME counts 100-nanosecond intervals since 1601.
    // FILETIME đếm từng 100 nano giây kể từ 1601.
    const LECH_1601_1970: i64 = 11_644_473_600;
    let dem = giay_unix.checked_add(LECH_1601_1970)?.checked_mul(10_000_000)?;
    if dem < 0 {
        return None;
    }
    let moc = FILETIME { dwLowDateTime: dem as u32, dwHighDateTime: (dem >> 32) as u32 };
    let rong = SYSTEMTIME { wYear: 0, wMonth: 0, wDayOfWeek: 0, wDay: 0, wHour: 0, wMinute: 0, wSecond: 0, wMilliseconds: 0 };
    let (mut utc, mut dia_phuong) = (rong, rong);
    // SAFETY: every pointer points to a valid local variable; a null time zone means
    // using the machine's current time zone.
    // SAFETY: mọi con trỏ đều trỏ tới biến cục bộ hợp lệ; múi giờ null nghĩa
    // là dùng múi giờ đang đặt của máy.
    let ok = unsafe {
        FileTimeToSystemTime(&moc, &mut utc) != 0
            && SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut dia_phuong) != 0
    };
    ok.then_some((dia_phuong.wYear, dia_phuong.wMonth, dia_phuong.wDay, dia_phuong.wHour, dia_phuong.wMinute))
}

/// Ask Windows to open the file with its default app (like double-clicking in File Explorer).
/// Nhờ Windows mở tệp bằng ứng dụng mặc định (như nháy đúp trong File Explorer).
pub fn mo_bang_ung_dung_mac_dinh(tep: &Path) -> Result<(), String> {
    let tep_rong = chuoi_rong(tep);
    let lenh: Vec<u16> = "open".encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: all strings are null-terminated and live until the call returns.
    // SAFETY: các chuỗi đều kết thúc bằng 0 và sống tới hết lời gọi.
    let ket_qua = unsafe {
        ShellExecuteW(std::ptr::null_mut(), lenh.as_ptr(), tep_rong.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL)
    };
    // Per the ShellExecuteW documentation: a value greater than 32 means success.
    // Theo tài liệu của ShellExecuteW: giá trị lớn hơn 32 là thành công.
    if ket_qua as usize > 32 {
        Ok(())
    } else {
        let ma = ket_qua as usize;
        Err(crate::trf!("Windows couldn't open this file (code {ma}).", "Windows không mở được tệp này (mã {ma})."))
    }
}

/// Asks the Windows shell to run `dich` (a program, a document, a `ms-settings:` or `https://`
/// address) with the verb `dong_tu` ("open", or "runas" for the administrator prompt), optional
/// arguments and working folder. Nothing is waited for.
/// Nhờ shell của Windows chạy `dich` (một chương trình, tài liệu, địa chỉ `ms-settings:` hay
/// `https://`) với động từ `dong_tu` ("open", hoặc "runas" để Windows hỏi quyền quản trị), kèm
/// tham số và thư mục làm việc nếu có. Không chờ gì cả.
pub fn chay_shell(dich: &str, tham_so: &str, dong_tu: &str, thu_muc: Option<&Path>) -> Result<(), String> {
    let rong = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (dich_r, tham_so_r, dong_tu_r) = (rong(dich), rong(tham_so), rong(dong_tu));
    let thu_muc_r = thu_muc.filter(|t| t.is_dir()).map(chuoi_rong);
    // SAFETY: all strings are null-terminated and live until the call returns.
    // SAFETY: các chuỗi đều kết thúc bằng 0 và sống tới hết lời gọi.
    let ket_qua = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            dong_tu_r.as_ptr(),
            dich_r.as_ptr(),
            if tham_so.is_empty() { std::ptr::null() } else { tham_so_r.as_ptr() },
            thu_muc_r.as_ref().map_or(std::ptr::null(), |t| t.as_ptr()),
            SW_SHOWNORMAL,
        )
    };
    let ma = ket_qua as usize;
    if ma > 32 {
        Ok(())
    } else {
        Err(crate::trf!("Windows couldn't open {dich} (code {ma}).", "Windows không mở được {dich} (mã {ma})."))
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn gio_dia_phuong_hop_ly() {
        // 01/01/2024 00:00:00 UTC; local time differs by at most 14 hours, so
        // the date must be 31/12/2023 or 01/01/2024.
        // 01/01/2024 00:00:00 UTC; giờ địa phương lệch tối đa 14 tiếng nên
        // ngày phải là 31/12/2023 hoặc 01/01/2024.
        let (nam, thang, ngay, gio, phut) = gio_dia_phuong(1_704_067_200).unwrap();
        assert!((nam, thang, ngay) == (2024, 1, 1) || (nam, thang, ngay) == (2023, 12, 31));
        assert!(gio < 24 && phut < 60);
    }

    #[test]
    fn co_o_dia_va_trang_chu() {
        assert_eq!(gon_nhan("me@example.com - Google ..."), "me@example.com");
        assert_eq!(gon_nhan("me@example.com - Goo..."), "me@example.com");
        assert_eq!(gon_nhan("Dữ liệu - cũ..."), "Dữ liệu - cũ...");
        assert_eq!(gon_nhan("Data - Google Drive"), "Data - Google Drive");
        assert!(la_nhan_google("me@example.com - Goo...") && la_nhan_google("Data - Google Drive"));
        assert!(!la_nhan_google("New Volume") && !la_nhan_google("") && !la_nhan_google("Dữ liệu - cũ..."));
        assert!(!tren_o_google(Path::new(r"\\may\chia")) && !tren_o_google(Path::new("::{x}")));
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
        // Home and the Desktop, then the other known folders and the Recycle Bin, then OneDrive
        // when signed in.
        // Trang chủ và Màn hình nền, rồi các thư mục quen còn lại và Thùng rác, rồi OneDrive khi đã
        // đăng nhập.
        let dau = lt.iter().take_while(|l| l.nhom == NhomLoiTat::Dau).count();
        assert!(dau == 1 || (dau == 2 && lt[1].bieu_tuong == BieuTuongLoiTat::ManHinhNen));
        let may = lt.iter().filter(|l| l.nhom == NhomLoiTat::DamMay).count();
        assert_eq!(may, usize::from(thu_muc_onedrive().is_some()));
        let quen = &lt[dau..lt.len() - 1 - may];
        assert!(quen.iter().all(|l| l.nhom == NhomLoiTat::QuenThuoc));
        let (rac, thu_muc) = quen.split_last().unwrap();
        assert!(thu_muc.iter().all(|l| l.duong_dan.is_dir()));
        assert_eq!(crate::vi_tri_ao::cua(&rac.duong_dan), Some(ViTriAo::ThungRac));
        assert!(loi_tat_cuoi(true).iter().all(|l| crate::vi_tri_ao::cua(&l.duong_dan) != Some(ViTriAo::ThungRac)));
    }

    #[test]
    fn thu_tu_tu_xep() {
        let muc = |t: &str| LoiTat { ten: t.into(), duong_dan: PathBuf::from(format!(r"X:\{t}")), bieu_tuong: BieuTuongLoiTat::ThuMuc, nhom: NhomLoiTat::QuenThuoc };
        let ds = || ["a", "b", "c", "d"].map(muc).to_vec();
        let ten = |v: Vec<LoiTat>| v.into_iter().map(|l| l.ten).collect::<String>();
        let tt = |s: &str| s.chars().map(|c| format!(r"x:\{c}")).collect::<Vec<_>>();
        assert_eq!(ten(xep_loi_tat(ds(), &[])), "abcd");
        assert_eq!(ten(xep_loi_tat(ds(), &tt("dcba"))), "dcba");
        // "b" is new (just pinned): right after its default neighbour "a". "z" is gone.
        // "b" là mục mới (vừa ghim): đứng ngay sau mục liền trước mặc định "a". "z" không còn.
        assert_eq!(ten(xep_loi_tat(ds(), &tt("dzac"))), "dabc");
        assert_eq!(ten(xep_loi_tat(ds(), &tt("cdb"))), "acdb");
    }
}
