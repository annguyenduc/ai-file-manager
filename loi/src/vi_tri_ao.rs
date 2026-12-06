//! Virtual locations of a pane: "Trang chủ" (Home) and "Máy này" (This PC), like File
//! Explorer. They travel the same way as real directories in back/forward history:
//! their path is the Windows parsing name (`::{CLSID}`), so the address
//! box, command-line arguments and Win+E all use the same notation.
//! Vị trí ảo của ngăn: "Trang chủ" (Home) và "Máy này" (This PC), như File
//! Explorer. Chúng đi chung đường với thư mục thật trong lịch sử lùi/tới:
//! đường dẫn của chúng là tên phân tích của Windows (`::{CLSID}`), nên ô địa
//! chỉ, tham số dòng lệnh và Win+E dùng cùng một cách viết.

use std::path::{Path, PathBuf};

/// Parsing name of Home on Windows 11.
/// Tên phân tích của Trang chủ (Home) trên Windows 11.
pub const TRANG_CHU: &str = "::{f874310e-b6b7-47dc-bc84-b9e6b38f5903}";
/// Parsing name of This PC.
/// Tên phân tích của Máy này (This PC).
pub const MAY_NAY: &str = "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}";
/// The app's Settings page (opened in a tab like a folder; not a Windows location).
/// Trang Cài đặt của ứng dụng (mở trong tab như một thư mục; không phải vị trí của Windows).
pub const CAI_DAT: &str = "::{7154ca1d-5e77-4e6b-9b1a-c0de5e771465}";
/// Recycle Bin (items read from the `$I` / `$R` files of each drive, see giao_dien/src/thung_rac.rs).
/// Thùng rác (mục đọc từ tệp `$I` / `$R` của từng ổ, xem giao_dien/src/thung_rac.rs).
pub const THUNG_RAC: &str = "::{645FF040-5081-101B-9F08-00AA002F954E}";
/// Gallery of Windows 11 (pictures and videos of the Pictures folder, giao_dien/src/thu_vien_anh.rs).
/// Thư viện ảnh (Gallery) của Windows 11 (ảnh và video của thư mục Ảnh, giao_dien/src/thu_vien_anh.rs).
pub const THU_VIEN_ANH: &str = "::{e88865ea-0e1c-4e20-9aa6-edcd0212c87c}";
/// Network: computers on the local network (giao_dien/src/mang.rs).
/// Mạng: các máy trong mạng nội bộ (giao_dien/src/mang.rs).
pub const MANG: &str = "::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}";
/// Libraries: the user's libraries (`.library-ms` files, giao_dien/src/thu_vien.rs).
/// Thư viện: các thư viện của người dùng (tệp `.library-ms`, giao_dien/src/thu_vien.rs).
pub const THU_VIEN: &str = "::{031E4825-7B94-4dc3-B131-E946B44C8DD5}";
/// Quick access: Windows 11 treats it as Home.
/// Truy cập nhanh (Quick access): Windows 11 coi như Trang chủ.
const TRUY_CAP_NHANH: &str = "::{679f85cb-0220-4080-b29b-5540cc05aab6}";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViTriAo {
    TrangChu,
    MayNay,
    CaiDat,
    ThungRac,
    ThuVienAnh,
    Mang,
    ThuVien,
}

impl ViTriAo {
    /// Path (parsing name) to keep in history.
    /// Đường dẫn (tên phân tích) để giữ trong lịch sử.
    pub fn duong(self) -> PathBuf {
        PathBuf::from(match self {
            ViTriAo::TrangChu => TRANG_CHU,
            ViTriAo::MayNay => MAY_NAY,
            ViTriAo::CaiDat => CAI_DAT,
            ViTriAo::ThungRac => THUNG_RAC,
            ViTriAo::ThuVienAnh => THU_VIEN_ANH,
            ViTriAo::Mang => MANG,
            ViTriAo::ThuVien => THU_VIEN,
        })
    }

    /// Name shown in the address box, tab and pane header.
    /// Tên hiện ở ô địa chỉ, tab, đầu ngăn.
    pub fn ten(self) -> &'static str {
        match self {
            ViTriAo::TrangChu => crate::ngon_ngu::tr("Home", "Trang chủ"),
            ViTriAo::MayNay => crate::ngon_ngu::tr("This PC", "Máy này"),
            ViTriAo::CaiDat => crate::ngon_ngu::tr("Settings", "Cài đặt"),
            ViTriAo::ThungRac => crate::ngon_ngu::tr("Recycle Bin", "Thùng rác"),
            ViTriAo::ThuVienAnh => crate::ngon_ngu::tr("Gallery", "Thư viện ảnh"),
            ViTriAo::Mang => crate::ngon_ngu::tr("Network", "Mạng"),
            ViTriAo::ThuVien => crate::ngon_ngu::tr("Libraries", "Thư viện"),
        }
    }
}

/// Recognise a virtual location from text the user typed or Windows passed in:
/// `::{CLSID}`, `shell:::{CLSID}`, `shell:MyComputerFolder`, `shell:Home`, or
/// the Vietnamese / English names ("Trang chủ", "Máy này", "Home", "This PC").
/// Nhận ra vị trí ảo từ chữ người dùng gõ hoặc Windows truyền vào:
/// `::{CLSID}`, `shell:::{CLSID}`, `shell:MyComputerFolder`, `shell:Home`, hay
/// tên tiếng Việt / tiếng Anh ("Trang chủ", "Máy này", "Home", "This PC").
pub fn nhan_dien(van_ban: &str) -> Option<ViTriAo> {
    let s = van_ban.trim().trim_matches('"').trim().trim_end_matches('\\');
    let thuong = crate::bo_dau::gap(s);
    let thuong = thuong.strip_prefix("shell:").unwrap_or(&thuong);
    let la = |clsid: &str| thuong.eq_ignore_ascii_case(clsid);
    if la(TRANG_CHU) || la(TRUY_CAP_NHANH) || matches!(thuong, "home" | "trang chu" | "quick access" | "truy cap nhanh") {
        return Some(ViTriAo::TrangChu);
    }
    if la(MAY_NAY) || matches!(thuong, "mycomputerfolder" | "this pc" | "may nay" | "thispcfolder") {
        return Some(ViTriAo::MayNay);
    }
    if la(CAI_DAT) || matches!(thuong, "settings" | "cai dat") {
        return Some(ViTriAo::CaiDat);
    }
    if la(THUNG_RAC) || matches!(thuong, "recyclebinfolder" | "recycle bin" | "thung rac") {
        return Some(ViTriAo::ThungRac);
    }
    if la(THU_VIEN_ANH) || matches!(thuong, "gallery" | "thu vien anh") {
        return Some(ViTriAo::ThuVienAnh);
    }
    if la(MANG) || matches!(thuong, "networkplacesfolder" | "network" | "mang") {
        return Some(ViTriAo::Mang);
    }
    if la(THU_VIEN) || matches!(thuong, "libraries" | "userslibrariesfolder" | "thu vien") {
        return Some(ViTriAo::ThuVien);
    }
    None
}

/// A library (`….library-ms` file): opened as the merged contents of its folders.
/// Một thư viện (tệp `….library-ms`): mở ra là nội dung gộp của các thư mục của nó.
pub fn la_thu_vien(duong: &Path) -> bool {
    duong.extension().is_some_and(|d| d.eq_ignore_ascii_case("library-ms"))
}

/// Name of a library as File Explorer shows it: the Windows libraries are named in the app's
/// language, a library the user made keeps its file name.
/// Tên một thư viện như File Explorer hiện: thư viện của Windows đặt tên theo ngôn ngữ của ứng
/// dụng, thư viện người dùng tự tạo giữ tên tệp.
pub fn ten_thu_vien(duong: &Path) -> String {
    let goc = duong.file_stem().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
    let tr = crate::ngon_ngu::tr;
    match goc.to_ascii_lowercase().as_str() {
        "documents" => tr("Documents", "Tài liệu"),
        "music" => tr("Music", "Nhạc"),
        "pictures" => tr("Pictures", "Ảnh"),
        "videos" => tr("Videos", "Video"),
        "cameraroll" => tr("Camera Roll", "Cuộn camera"),
        "savedpictures" => tr("Saved Pictures", "Ảnh đã lưu"),
        _ => return goc,
    }
    .to_string()
}

/// Whether this path is a virtual location.
/// Đường dẫn này có phải một vị trí ảo không.
pub fn cua(duong: &Path) -> Option<ViTriAo> {
    let s = duong.as_os_str().to_str()?;
    if !s.starts_with("::") {
        return None;
    }
    nhan_dien(s)
}

/// `\\name` alone (a computer of the network, not yet a shared folder). `\\?\` and `\\.\` are not computers.
/// Riêng `\\tên` (một máy trong mạng, chưa tới thư mục chia sẻ). `\\?\` và `\\.\` không phải máy.
pub fn la_may_chu(duong: &Path) -> bool {
    let Some(s) = duong.to_str() else { return false };
    let Some(con) = s.strip_prefix("\\\\") else { return false };
    let ten = con.trim_end_matches('\\');
    !ten.is_empty() && !ten.contains(['\\', '/']) && ten != "?" && ten != "."
}

/// Root of a shared folder (`\\name\share`) → its computer (`\\name`): going up leads there.
/// Gốc một thư mục chia sẻ (`\\tên\chia_sẻ`) → máy của nó (`\\tên`): đi lên thì tới đó.
pub fn may_cua_goc_chia_se(duong: &Path) -> Option<PathBuf> {
    let s = duong.to_str()?.trim_end_matches('\\');
    let con = s.strip_prefix("\\\\")?;
    let (may, chia_se) = con.split_once('\\')?;
    (!may.is_empty() && !chia_se.is_empty() && !chia_se.contains('\\') && may != "?" && may != ".").then(|| PathBuf::from(format!("\\\\{may}")))
}

/// Drive root ("C:\"): going up from here leads to This PC, like File Explorer.
/// Gốc ổ đĩa ("C:\"): lên từ đây thì tới Máy này, như File Explorer.
pub fn la_goc_o(duong: &Path) -> bool {
    let b = duong.as_os_str().as_encoded_bytes();
    b.len() == 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn nhan_ra_cach_viet() {
        assert_eq!(nhan_dien("shell:::{679f85cb-0220-4080-b29b-5540cc05aab6}"), Some(ViTriAo::TrangChu));
        assert_eq!(nhan_dien("::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}"), Some(ViTriAo::TrangChu));
        assert_eq!(nhan_dien("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"), Some(ViTriAo::MayNay));
        assert_eq!(nhan_dien("shell:::{20d04fe0-3aea-1069-a2d8-08002b30309d}"), Some(ViTriAo::MayNay));
        assert_eq!(nhan_dien("  Máy NÀY "), Some(ViTriAo::MayNay));
        assert_eq!(nhan_dien("Trang chủ"), Some(ViTriAo::TrangChu));
        assert_eq!(nhan_dien("shell:MyComputerFolder"), Some(ViTriAo::MayNay));
        assert_eq!(nhan_dien(r"C:\Windows"), None);
        assert_eq!(nhan_dien("::{52205fd8-5dfb-447d-801a-d0b52f2e83e1}"), None);
        assert_eq!(nhan_dien("shell:RecycleBinFolder"), Some(ViTriAo::ThungRac));
        assert_eq!(nhan_dien("Thùng rác"), Some(ViTriAo::ThungRac));
        assert_eq!(nhan_dien("Gallery"), Some(ViTriAo::ThuVienAnh));
        assert_eq!(nhan_dien("shell:NetworkPlacesFolder"), Some(ViTriAo::Mang));
        assert!(la_may_chu(Path::new(r"\\MAY-CHU")) && la_may_chu(Path::new(r"\\MAY-CHU\")));
        assert!(!la_may_chu(Path::new(r"\\MAY-CHU\chung")) && !la_may_chu(Path::new(r"\\?\")) && !la_may_chu(Path::new(r"C:\")));
        assert_eq!(may_cua_goc_chia_se(Path::new(r"\\MAY-CHU\chung\")), Some(PathBuf::from(r"\\MAY-CHU")));
        assert_eq!(may_cua_goc_chia_se(Path::new(r"\\MAY-CHU\chung\con")), None);
        assert_eq!(may_cua_goc_chia_se(Path::new(r"\\?\C:")), None);
        assert_eq!(nhan_dien("shell:Libraries"), Some(ViTriAo::ThuVien));
        assert!(la_thu_vien(Path::new(r"C:\U\Libraries\Documents.library-ms")) && la_thu_vien(Path::new(r"X\A.LIBRARY-MS")));
        assert!(!la_thu_vien(Path::new(r"C:\U\Libraries")));
        assert_eq!(ten_thu_vien(Path::new(r"C:\L\Bản vẽ.library-ms")), "Bản vẽ");
        for v in [ViTriAo::TrangChu, ViTriAo::MayNay, ViTriAo::CaiDat, ViTriAo::ThungRac, ViTriAo::ThuVienAnh, ViTriAo::Mang, ViTriAo::ThuVien] {
            assert_eq!(cua(&v.duong()), Some(v));
        }
        assert_eq!(cua(Path::new("Trang chủ")), None, "tên thư mục thật không phải vị trí ảo");
        assert!(la_goc_o(Path::new(r"C:\")) && !la_goc_o(Path::new(r"C:\a")) && !la_goc_o(Path::new("C:")));
    }
}
