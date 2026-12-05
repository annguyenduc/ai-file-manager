//! Vị trí ảo của ngăn: "Trang chủ" (Home) và "Máy này" (This PC), như File
//! Explorer. Chúng đi chung đường với thư mục thật trong lịch sử lùi/tới:
//! đường dẫn của chúng là tên phân tích của Windows (`::{CLSID}`), nên ô địa
//! chỉ, tham số dòng lệnh và Win+E dùng cùng một cách viết.

use std::path::{Path, PathBuf};

/// Tên phân tích của Trang chủ (Home) trên Windows 11.
pub const TRANG_CHU: &str = "::{f874310e-b6b7-47dc-bc84-b9e6b38f5903}";
/// Tên phân tích của Máy này (This PC).
pub const MAY_NAY: &str = "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}";
/// Truy cập nhanh (Quick access): Windows 11 coi như Trang chủ.
const TRUY_CAP_NHANH: &str = "::{679f85cb-0220-4080-b29b-5540cc05aab6}";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViTriAo {
    TrangChu,
    MayNay,
}

impl ViTriAo {
    /// Đường dẫn (tên phân tích) để giữ trong lịch sử.
    pub fn duong(self) -> PathBuf {
        PathBuf::from(match self {
            ViTriAo::TrangChu => TRANG_CHU,
            ViTriAo::MayNay => MAY_NAY,
        })
    }

    /// Tên hiện ở ô địa chỉ, tab, đầu ngăn.
    pub fn ten(self) -> &'static str {
        match self {
            ViTriAo::TrangChu => crate::ngon_ngu::tr("Home", "Trang chủ"),
            ViTriAo::MayNay => crate::ngon_ngu::tr("This PC", "Máy này"),
        }
    }
}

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
    None
}

/// Đường dẫn này có phải một vị trí ảo không.
pub fn cua(duong: &Path) -> Option<ViTriAo> {
    let s = duong.as_os_str().to_str()?;
    if !s.starts_with("::") {
        return None;
    }
    nhan_dien(s)
}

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
        for v in [ViTriAo::TrangChu, ViTriAo::MayNay] {
            assert_eq!(cua(&v.duong()), Some(v));
        }
        assert_eq!(cua(Path::new("Trang chủ")), None, "tên thư mục thật không phải vị trí ảo");
        assert!(la_goc_o(Path::new(r"C:\")) && !la_goc_o(Path::new(r"C:\a")) && !la_goc_o(Path::new("C:")));
    }
}
