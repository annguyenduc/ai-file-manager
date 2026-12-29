//! Which folders live in a cloud service: the "Cloud" cluster of the navigation pane.
//! Thư mục nào nằm ở một dịch vụ đám mây: cụm "Đám mây" của ngăn điều hướng.
//!
//! Known places: the OneDrive folders, the folders registered with Windows as sync roots (OneDrive,
//! Dropbox, iCloud, Box…: what File Explorer shows with a cloud status), the drives Google Drive
//! mounts (they are not registered; their label tells).
//! Các nơi nhận ra được: thư mục OneDrive, các thư mục đã đăng ký với Windows là gốc đồng bộ
//! (OneDrive, Dropbox, iCloud, Box…: thứ File Explorer hiện kèm trạng thái đám mây), các ổ do Google
//! Drive gắn vào (không đăng ký; nhận ra qua nhãn ổ).

use std::path::{Path, PathBuf};

use loi::he_thong;

/// Whether `duong` is `goc` or inside it (both as [`he_thong::khoa_loi_tat`] keys).
/// `duong` có phải là `goc` hoặc nằm trong nó không (cả hai là khoá [`he_thong::khoa_loi_tat`]).
fn trong(duong: &str, goc: &str) -> bool {
    !goc.is_empty() && duong.strip_prefix(goc).is_some_and(|r| r.is_empty() || r.starts_with('\\'))
}

/// The cloud folders of this machine, read once for a batch of questions.
/// Các thư mục đám mây của máy này, đọc một lần cho cả loạt câu hỏi.
pub struct DamMay {
    goc: Vec<String>,
}

impl DamMay {
    pub fn doc() -> DamMay {
        let bien = ["OneDriveConsumer", "OneDrive", "OneDriveCommercial"].iter().filter_map(|k| std::env::var_os(k)).map(PathBuf::from);
        DamMay { goc: bien.chain(goc_dong_bo()).map(|d| he_thong::khoa_loi_tat(&d)).collect() }
    }

    pub fn co(&self, duong: &Path) -> bool {
        let khoa = he_thong::khoa_loi_tat(duong);
        self.goc.iter().any(|g| trong(&khoa, g)) || he_thong::tren_o_google(duong)
    }
}

/// Sync roots registered with Windows: `SyncRootManager\<provider>\UserSyncRoots`, one value per
/// user holding the folder.
/// Các gốc đồng bộ đã đăng ký với Windows: `SyncRootManager\<nhà cung cấp>\UserSyncRoots`, mỗi người
/// dùng một giá trị chứa thư mục.
fn goc_dong_bo() -> Vec<PathBuf> {
    use windows_sys::Win32::System::Registry::{RegCloseKey, RegEnumKeyExW, RegEnumValueW, RegOpenKeyExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ};
    let rong = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let mut ra = Vec::new();
    // SAFETY: every string is NUL-terminated, every buffer is passed with its real size, every key
    // opened is closed once.
    // SAFETY: mọi chuỗi kết thúc bằng 0, mọi bộ đệm truyền kèm đúng cỡ của nó, mọi khoá đã mở được
    // đóng đúng một lần.
    unsafe {
        let mut goc: HKEY = std::ptr::null_mut();
        let ten = rong(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\SyncRootManager");
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, ten.as_ptr(), 0, KEY_READ, &mut goc) != 0 {
            return ra;
        }
        for i in 0..256 {
            let mut con = [0u16; 260];
            let mut dai = con.len() as u32;
            if RegEnumKeyExW(goc, i, con.as_mut_ptr(), &mut dai, std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) != 0 {
                break;
            }
            let duoi = rong(&format!(r"{}\UserSyncRoots", String::from_utf16_lossy(&con[..dai as usize])));
            let mut khoa: HKEY = std::ptr::null_mut();
            if RegOpenKeyExW(goc, duoi.as_ptr(), 0, KEY_READ, &mut khoa) != 0 {
                continue;
            }
            for j in 0..64 {
                let (mut t, mut d) = ([0u16; 260], [0u16; 1024]);
                let (mut dai_t, mut dai_d, mut kieu) = (t.len() as u32, std::mem::size_of_val(&d) as u32, 0u32);
                if RegEnumValueW(khoa, j, t.as_mut_ptr(), &mut dai_t, std::ptr::null(), &mut kieu, d.as_mut_ptr() as *mut u8, &mut dai_d) != 0 {
                    break;
                }
                if kieu == REG_SZ {
                    let chu = String::from_utf16_lossy(&d[..(dai_d as usize / 2).min(d.len())]);
                    ra.push(PathBuf::from(chu.trim_end_matches('\0')));
                }
            }
            RegCloseKey(khoa);
        }
        RegCloseKey(goc);
    }
    ra
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn nhan_ra_thu_muc_dam_may() {
        let d = DamMay { goc: vec![r"x:\toi\onedrive".into(), String::new()] };
        assert!(d.co(Path::new(r"X:\Toi\OneDrive\")));
        assert!(d.co(Path::new(r"X:\Toi\OneDrive\Ảnh")));
        assert!(!d.co(Path::new(r"X:\Toi\OneDrive cũ")));
        assert!(!d.co(Path::new(r"X:\Toi")));
    }
}
