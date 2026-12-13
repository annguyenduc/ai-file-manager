//! App side of the "Open folders with File Manager" option (Settings › Window,
//! flag `--dat-mo-thu-muc`). Writing / restoring the registry lives in the `tich_hop` crate,
//! shared with the installer; here we only check the conditions and report in plain words.
//!
//! Can only be enabled when the running executable is the copy installed by the installer (install
//! folder recorded in the HKLM uninstall entry, usually `C:\Program Files\QuanLyTep`): uninstalling
//! the app makes the uninstaller restore things. If a copy unzipped from a zip enabled it, deleting
//! its folder would lose the way to open folders, so it's not allowed. Enabling / disabling only
//! writes HKCU, no admin rights needed.
//! Tuỳ chọn "Mở thư mục bằng Quản lý tệp" phía ứng dụng (Cài đặt › Cửa sổ,
//! cờ `--dat-mo-thu-muc`). Việc ghi / trả lại registry nằm ở crate `tich_hop`,
//! dùng chung với bộ cài; ở đây chỉ kiểm điều kiện và báo bằng lời thường.
//!
//! Chỉ bật được khi chính tệp đang chạy là bản đã cài bằng bộ cài (thư mục cài
//! ghi trong mục gỡ HKLM, thường là `C:\Program Files\QuanLyTep`): gỡ ứng dụng
//! thì bộ gỡ trả lại như cũ. Bản giải nén từ zip mà bật thì xoá thư mục là mất
//! cách mở thư mục, nên không cho. Bật / tắt chỉ ghi HKCU, không cần quyền quản trị.

use std::path::{Path, PathBuf};
use tich_hop::{mo_thu_muc, noi_cai, DangKyMay, DangKyThat};

/// From this Windows build onward, Windows ignores the user's Win+E key (see `tich_hop::mo_thu_muc`).
/// Từ bản Windows này trở đi, Windows bỏ qua khoá Win+E của người dùng (xem `tich_hop::mo_thu_muc`).
const BAN_BO_QUA_WIN_E: u32 = 26200;

/// State to show in the Settings panel.
/// Trạng thái để hiện trong bảng Cài đặt.
pub struct TrangThai {
    pub bat: bool,
    /// The running copy is the installed one (can be toggled).
    /// Bản đang chạy là bản đã cài (bật / tắt được).
    pub dung_duoc: bool,
}

fn exe() -> Option<PathBuf> {
    std::env::current_exe().ok()
}

/// The running copy is quanlytep.exe of the machine-wide installation.
/// Bản đang chạy là quanlytep.exe của bản đã cài cho cả máy.
fn la_ban_da_cai(exe: &Path) -> bool {
    noi_cai::la_ban_da_cai(&DangKyMay, exe)
}

pub fn trang_thai() -> TrangThai {
    let dung_duoc = exe().map(|e| la_ban_da_cai(&e)).unwrap_or(false);
    TrangThai { bat: mo_thu_muc::dang_bat(&DangKyThat), dung_duoc }
}

/// Windows build number (e.g. 26340), read from HKLM (read-only).
/// Số bản dựng Windows (ví dụ 26340), đọc HKLM (chỉ đọc).
pub fn ban_windows() -> Option<u32> {
    use tich_hop::dang_ky::DangKy;
    DangKyMay.doc_chuoi(r"Software\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber")?.trim().parse().ok()
}

/// Note about Win+E for the Settings panel (empty if this Windows build still honors the Win+E key).
/// Câu ghi chú về Win+E cho bảng Cài đặt (trống nếu bản Windows còn nghe khoá Win+E).
pub fn ghi_chu_win_e(ban: Option<u32>) -> String {
    match ban {
        Some(b) if b >= BAN_BO_QUA_WIN_E => loi::trf!("On Windows build {b}, Win+E may still open File Explorer; double-clicking folders and opening drives opens them here.", "Trên Windows bản {b}, Win+E có thể vẫn mở File Explorer; bấm đúp thư mục và mở ổ đĩa thì mở ở đây."),
        _ => String::new(),
    }
}

/// Enable / disable. Returns a message for the user.
/// Bật / tắt. Trả câu báo cho người dùng.
pub fn dat(bat: bool) -> Result<String, String> {
    let dk = DangKyThat;
    if bat {
        let exe = exe().ok_or(loi::ngon_ngu::tr("Couldn't find the running program file.", "Không biết tệp chương trình đang chạy."))?;
        if !la_ban_da_cai(&exe) {
            return Err(loi::ngon_ngu::tr("This can only be turned on in a copy installed with QuanLyTep-1.2.2-setup.exe.", "Chỉ bật được ở bản đã cài bằng bộ cài QuanLyTep-1.2.2-setup.exe.").into());
        }
        mo_thu_muc::bat(&dk, &exe)?;
        mo_thu_muc::bao_windows();
        Ok(loi::ngon_ngu::tr("Turned on: double-clicking a folder or drive opens it in AI File Manager.", "Đã bật: bấm đúp thư mục hay ổ đĩa sẽ mở bằng Quản lý tệp.").into())
    } else if mo_thu_muc::tat(&dk)? {
        mo_thu_muc::bao_windows();
        Ok(loi::ngon_ngu::tr("Turned off: folders open in File Explorer again.", "Đã tắt: thư mục lại mở bằng File Explorer.").into())
    } else {
        Ok(loi::ngon_ngu::tr("This option is already off.", "Tuỳ chọn này đang tắt sẵn.").into())
    }
}

/// The app couldn't run when Windows invoked it: open that folder with File Explorer
/// so the user doesn't lose the ability to open folders. Without a path (Win+E), open the
/// home folder. Calling `explorer.exe <path>` doesn't loop back to this app
/// (Windows only redirects the default verb, not explorer commands
/// with a path); don't call bare `explorer.exe` because that may go through Win+E.
/// Ứng dụng không chạy được khi Windows gọi: mở thư mục đó bằng File Explorer
/// để người dùng không mất cách mở thư mục. Không có đường dẫn (Win+E) thì mở
/// thư mục nhà. Gọi `explorer.exe <đường dẫn>` không quay lại ứng dụng này
/// (Windows chỉ chuyển hướng động từ mặc định, không chuyển hướng lệnh explorer
/// có đường dẫn); không gọi `explorer.exe` trơn vì lệnh đó có thể đi qua Win+E.
pub fn mo_bang_explorer(duong: Option<&Path>) {
    use std::os::windows::process::CommandExt;
    let dich = duong.map(Path::to_path_buf).unwrap_or_else(loi::he_thong::thu_muc_nha);
    let windows = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let chu = dich.to_string_lossy().into_owned();
    // Wrap in double quotes, strip the trailing `\` (so it doesn't become `\"`); drive roots (`C:\`,
    // no spaces) stay bare.
    // Bọc ngoặc kép, bỏ `\` cuối (để không thành `\"`); gốc ổ đĩa (`C:\`, không
    // có dấu cách) để trơn.
    let tham_so = if chu.len() == 3 && chu.ends_with(":\\") { chu } else { format!("\"{}\"", chu.trim_end_matches('\\')) };
    let _ = std::process::Command::new(windows.join("explorer.exe")).raw_arg(tham_so).spawn();
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn ghi_chu_win_e_theo_ban_windows() {
        assert!(ghi_chu_win_e(Some(26340)).contains("26340"));
        assert!(ghi_chu_win_e(Some(26200)).contains("Win+E"));
        assert_eq!(ghi_chu_win_e(Some(22631)), "");
        assert_eq!(ghi_chu_win_e(None), "");
    }
}
