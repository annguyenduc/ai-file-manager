//! Nơi cài, nơi giữ dữ liệu và mục gỡ của Quản lý tệp (cài cho cả máy, như
//! một ứng dụng thường).
//!
//! - Tệp chương trình: `%ProgramFiles%\QuanLyTep\` (quanlytep.exe, chỉ mục
//!   nhanh quanlytep_chimuc.exe, công cụ kiểm quanlytep_chimuc_kiem.exe, bộ gỡ).
//! - Dữ liệu của chỉ mục nhanh: `%ProgramData%\QuanLyTep\ChiMuc\` (chỉ quản
//!   trị và SYSTEM ghi được; người dùng đã cài chỉ đọc).
//! - Mục gỡ trong Cài đặt Windows › Ứng dụng:
//!   `HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\QuanLyTep`
//! - Dữ liệu riêng của từng người dùng (không thuộc bộ cài): `%LOCALAPPDATA%\QuanLyTep\`
//! - Cài đặt riêng của người dùng trong registry: `HKCU\Software\QuanLyTep`
//!   (bản sao lưu của tuỳ chọn "Mở thư mục bằng Quản lý tệp").
//!
//! Bản cũ (bộ cài trước, cho riêng người dùng): `%LOCALAPPDATA%\Programs\QuanLyTep\`
//! và mục gỡ cùng tên khoá nhưng trong HKCU. Bộ cài mới tìm và dọn bản này.
//!
//! Đường dẫn Program Files, ProgramData, menu Start chung lấy từ Windows
//! (`SHGetKnownFolderPath`), không viết cứng.

use crate::dang_ky::DangKy;
use std::path::{Path, PathBuf};

pub const PHIEN_BAN: &str = env!("CARGO_PKG_VERSION");
/// Tên hiện trong Cài đặt Windows, menu Start, lối tắt.
pub const TEN_UNG_DUNG: &str = "Quản lý tệp";
/// Tên thư mục cài, thư mục dữ liệu.
pub const TEN_THU_MUC: &str = "QuanLyTep";
/// Khoá mục gỡ (bản mới: tính từ HKLM; bản cũ: cùng đường nhưng trong HKCU).
pub const KHOA_GO: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\QuanLyTep";
/// Khoá cài đặt riêng của người dùng (tính từ HKCU).
pub const KHOA_CA_NHAN: &str = r"Software\QuanLyTep";
pub const TEP_UNG_DUNG: &str = "quanlytep.exe";
pub const TEP_GO: &str = "go_cai_dat.exe";
/// Tiến trình chỉ mục nhanh (quyền cao, chạy bằng tác vụ lúc đăng nhập).
pub const TEP_CHI_MUC: &str = "quanlytep_chimuc.exe";
/// Công cụ kiểm chỉ mục nhanh (dòng lệnh, quyền thường).
pub const TEP_CHI_MUC_KIEM: &str = "quanlytep_chimuc_kiem.exe";
/// Tên tác vụ Task Scheduler chạy chỉ mục nhanh.
pub const TEN_TAC_VU: &str = "QuanLyTep ChiMuc";
/// Thư mục con giữ dữ liệu chỉ mục nhanh (trong ProgramData\QuanLyTep).
pub const THU_MUC_CHI_MUC: &str = "ChiMuc";
/// Tên lối tắt (menu Start, màn hình nền).
pub const TEN_LOI_TAT: &str = "Quản lý tệp.lnk";

/// Thư mục đặc biệt của Windows theo mã KNOWNFOLDERID.
#[cfg(windows)]
pub fn thu_muc_biet(id: &windows_sys::core::GUID) -> Option<PathBuf> {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::SHGetKnownFolderPath;
    let mut p: *mut u16 = std::ptr::null_mut();
    // SAFETY: con trỏ tới biến cục bộ; chuỗi trả về được giải phóng bằng CoTaskMemFree.
    unsafe {
        let hr = SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut p);
        let ra = if hr >= 0 && !p.is_null() {
            let dai = (0..).take_while(|&i| *p.add(i) != 0).count();
            Some(PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(p, dai))))
        } else {
            None
        };
        CoTaskMemFree(p as _);
        ra
    }
}

/// `C:\Program Files` thật (bản 64 bit) của máy.
#[cfg(windows)]
pub fn program_files() -> Option<PathBuf> {
    thu_muc_biet(&windows_sys::Win32::UI::Shell::FOLDERID_ProgramFiles)
}

/// `C:\ProgramData` thật của máy.
#[cfg(windows)]
pub fn program_data() -> Option<PathBuf> {
    thu_muc_biet(&windows_sys::Win32::UI::Shell::FOLDERID_ProgramData)
}

/// `%ProgramFiles%\QuanLyTep`.
#[cfg(windows)]
pub fn thu_muc_cai() -> Option<PathBuf> {
    program_files().map(|g| g.join(TEN_THU_MUC))
}

/// `%ProgramData%\QuanLyTep` (chỉ quản trị ghi; dữ liệu của chỉ mục nhanh ở thư mục con).
#[cfg(windows)]
pub fn thu_muc_du_lieu_may() -> Option<PathBuf> {
    program_data().map(|g| g.join(TEN_THU_MUC))
}

/// `%ProgramData%\QuanLyTep\ChiMuc`.
#[cfg(windows)]
pub fn thu_muc_chi_muc() -> Option<PathBuf> {
    thu_muc_du_lieu_may().map(|g| g.join(THU_MUC_CHI_MUC))
}

/// Nơi bộ cài cũ (cho riêng người dùng) đã cài: `%LOCALAPPDATA%\Programs\QuanLyTep`.
pub fn thu_muc_cai_cu() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|g| PathBuf::from(g).join("Programs").join(TEN_THU_MUC))
}

/// `%LOCALAPPDATA%\QuanLyTep` (chỉ mục, hình xem trước, cài đặt, nhật ký).
pub fn thu_muc_du_lieu() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|g| PathBuf::from(g).join(TEN_THU_MUC))
}

fn chuan(p: &Path) -> String {
    let p = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    p.to_string_lossy().trim_end_matches('\\').to_lowercase()
}

/// So hai đường dẫn kiểu Windows (không phân biệt hoa thường, bỏ `\` cuối).
pub fn cung_duong(a: &Path, b: &Path) -> bool {
    chuan(a) == chuan(b)
}

/// `con` nằm trong `cha` (hoặc chính là `cha`), so kiểu Windows, theo ranh giới thư mục.
pub fn nam_trong(con: &Path, cha: &Path) -> bool {
    let (con, cha) = (chuan(con), chuan(cha));
    con == cha || (con.starts_with(&cha) && con[cha.len()..].starts_with('\\'))
}

/// Thư mục cài đang ghi trong mục gỡ (nếu đã cài). `dk` là HKLM cho bản mới,
/// HKCU cho bản cũ.
pub fn noi_da_cai(dk: &dyn DangKy) -> Option<PathBuf> {
    dk.doc_chuoi(KHOA_GO, "InstallLocation").filter(|s| !s.is_empty()).map(PathBuf::from)
}

/// `exe` có phải là quanlytep.exe của bản đã cài bằng bộ cài không (đọc mục gỡ trong `dk`).
pub fn la_ban_da_cai(dk: &dyn DangKy, exe: &Path) -> bool {
    match noi_da_cai(dk) {
        Some(noi) => cung_duong(&noi.join(TEP_UNG_DUNG), exe),
        None => false,
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn nam_trong_theo_ranh_gioi() {
        let goc = Path::new(r"C:\Program Files\QuanLyTep");
        assert!(nam_trong(Path::new(r"c:\program files\quanlytep\ChiMuc\quanlytep_chimuc.exe"), goc));
        assert!(nam_trong(Path::new(r"C:\Program Files\QuanLyTep\"), goc));
        assert!(!nam_trong(Path::new(r"C:\Program Files\QuanLyTep2\quanlytep_chimuc.exe"), goc));
        assert!(!nam_trong(Path::new(r"C:\Program Files"), goc));
    }

    #[test]
    fn duong_that_cua_may() {
        // Lấy từ Windows, không viết cứng; tên thư mục là QuanLyTep.
        let cai = thu_muc_cai().unwrap();
        assert!(cai.is_absolute() && cai.ends_with(TEN_THU_MUC));
        assert!(cung_duong(cai.parent().unwrap(), &program_files().unwrap()));
        let cm = thu_muc_chi_muc().unwrap();
        assert!(cm.ends_with(r"QuanLyTep\ChiMuc"));
        assert!(nam_trong(&cm, &program_data().unwrap()));
    }
}
