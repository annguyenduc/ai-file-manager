//! Query the list of fixed drives and the file system of a root.
//! Hỏi danh sách ổ cố định và hệ tệp của một gốc.

use crate::win::*;

/// Letters of the fixed drives present, as "C:".
/// Ký tự các ổ cố định đang có, dạng "C:".
pub fn cac_o_co_dinh() -> Vec<String> {
    let mat_na = unsafe { GetLogicalDrives() };
    let mut ra = Vec::new();
    for i in 0..26u32 {
        if mat_na & (1 << i) == 0 {
            continue;
        }
        let o = format!("{}:", (b'A' + i as u8) as char);
        let p = w(&format!("{o}\\"));
        // 3 = DRIVE_FIXED
        if unsafe { GetDriveTypeW(p.as_ptr()) } == 3 {
            ra.push(o);
        }
    }
    ra
}

/// File system name ("NTFS", "FAT32", "exFAT", "ReFS"...) of the drive holding `goc`; None if the query fails.
/// Tên hệ tệp ("NTFS", "FAT32", "exFAT", "ReFS"...) của ổ chứa `goc`; None nếu không hỏi được.
pub fn he_tep(goc: &str) -> Option<String> {
    let o = ky_tu_o(goc)?;
    let p = w(&format!("{o}\\"));
    let mut he = [0u16; 64];
    let ok = unsafe {
        GetVolumeInformationW(
            p.as_ptr(),
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            he.as_mut_ptr(),
            64,
        )
    };
    if ok == 0 {
        return None;
    }
    let n = he.iter().position(|&c| c == 0).unwrap_or(64);
    Some(String::from_utf16_lossy(&he[..n]))
}

/// "C:" if `goc` starts with a drive letter.
/// "C:" nếu `goc` bắt đầu bằng ký tự ổ.
pub fn ky_tu_o(goc: &str) -> Option<String> {
    let b = goc.as_bytes();
    (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':').then(|| goc[..2].to_ascii_uppercase())
}

/// Normalize a root: `\` separators, drop a trailing `\`, drop the `\\?\` prefix.
/// Chuẩn hoá một gốc: dấu `\`, bỏ `\` cuối, bỏ tiền tố `\\?\`.
pub fn chuan_hoa(goc: &str) -> String {
    let s = goc.replace('/', "\\");
    let s = s.strip_prefix("\\\\?\\").unwrap_or(&s);
    s.trim_end_matches('\\').to_string()
}
