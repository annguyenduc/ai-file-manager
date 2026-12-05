//! Tạo lối tắt (.lnk) bằng `IShellLinkW` + `IPersistFile` của shell, trên luồng STA riêng
//! ([`super::sta`]). Không ghi đè: lối tắt đã có thì báo lỗi.
use std::path::Path;

use windows::core::{Interface, HSTRING};
use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

/// Tạo lối tắt `duong` trỏ tới `dich` (thư mục làm việc là thư mục chứa `dich`).
pub fn tao(duong: &Path, dich: &Path) -> Result<(), String> {
    if std::fs::symlink_metadata(duong).is_ok() {
        return Err(loi::trf!("\"{}\" already exists; not overwritten", "đã có \"{}\"; không ghi đè", duong.display()));
    }
    if std::fs::symlink_metadata(dich).is_err() {
        return Err(loi::trf!("can't find \"{}\" to create a shortcut", "không thấy \"{}\" để tạo lối tắt", dich.display()));
    }
    let (duong, dich) = (duong.to_path_buf(), dich.to_path_buf());
    super::sta::tren_luong_sta(move || -> Result<(), String> {
        // SAFETY: luồng STA đã khởi động COM; mọi đối tượng COM tạo và thả trong khối này.
        unsafe {
            let lk: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(|e| loi::trf!("couldn't create the shortcut: {e}", "không tạo được lối tắt: {e}"))?;
            lk.SetPath(&HSTRING::from(dich.as_os_str())).map_err(|e| loi::trf!("couldn't set the shortcut target: {e}", "không đặt được đích lối tắt: {e}"))?;
            if let Some(cha) = dich.parent() {
                let _ = lk.SetWorkingDirectory(&HSTRING::from(cha.as_os_str()));
            }
            let tep: IPersistFile = lk.cast().map_err(|e| e.to_string())?;
            tep.Save(&HSTRING::from(duong.as_os_str()), true).map_err(|e| loi::trf!("couldn't save the shortcut: {e}", "không lưu được lối tắt: {e}"))?;
        }
        Ok(())
    })?
}
