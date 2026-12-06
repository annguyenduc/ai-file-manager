//! Drive capacity for the thin bar in the left pane. Only queries fixed drives (network
//! and removable drives can block for a long time). Normal privileges, read-only.
//! Dung lượng ổ đĩa cho thanh mảnh ở ngăn trái. Chỉ hỏi ổ cố định (ổ mạng,
//! ổ rời có thể bắt chờ lâu). Quyền thường, chỉ đọc.

use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW};

const O_CO_DINH: u32 = 3; // DRIVE_FIXED

/// (used fraction 0..1, description) of the drive with root `goc`; `None` if it cannot be queried.
/// (phần đã dùng 0..1, câu mô tả) của ổ có gốc `goc`; `None` nếu không hỏi được.
pub fn cua_o(goc: &Path) -> Option<(f32, String)> {
    let rong: Vec<u16> = goc.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    // SAFETY: the string is null-terminated; the pointers point to local variables.
    // SAFETY: chuỗi kết thúc bằng 0; các con trỏ trỏ tới biến cục bộ.
    unsafe {
        if GetDriveTypeW(rong.as_ptr()) != O_CO_DINH {
            return None;
        }
        let (mut cho_dung, mut tong, mut trong) = (0u64, 0u64, 0u64);
        if GetDiskFreeSpaceExW(rong.as_ptr(), &mut cho_dung, &mut tong, &mut trong) == 0 || tong == 0 {
            return None;
        }
        let da_dung = 1.0 - trong as f64 / tong as f64;
        let gb = |byte: u64| byte as f64 / (1024.0 * 1024.0 * 1024.0);
        let mo_ta = match loi::ngon_ngu::hien_tai() {
            loi::ngon_ngu::NgonNgu::Vi => format!("Còn trống {:.0} GB trên {:.0} GB", gb(trong), gb(tong)).replace('.', ","),
            loi::ngon_ngu::NgonNgu::En => format!("{:.0} GB free of {:.0} GB", gb(trong), gb(tong)),
        };
        Some((da_dung as f32, mo_ta))
    }
}

/// (free bytes, total bytes) of the fixed drive with root `goc`; `None` if it cannot be queried.
/// (byte còn trống, tổng byte) của ổ cố định có gốc `goc`; `None` nếu không hỏi được.
pub fn so_lieu(goc: &Path) -> Option<(u64, u64)> {
    let rong: Vec<u16> = goc.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    // SAFETY: the string is null-terminated; the pointers point to local variables.
    // SAFETY: chuỗi kết thúc bằng 0; các con trỏ trỏ tới biến cục bộ.
    unsafe {
        if GetDriveTypeW(rong.as_ptr()) != O_CO_DINH {
            return None;
        }
        let (mut cho_dung, mut tong, mut trong) = (0u64, 0u64, 0u64);
        if GetDiskFreeSpaceExW(rong.as_ptr(), &mut cho_dung, &mut tong, &mut trong) == 0 || tong == 0 {
            return None;
        }
        Some((trong, tong))
    }
}
