//! Tìm các tiến trình đang chạy từ thư mục cài. Ứng dụng của người dùng
//! (quanlytep.exe) thì chỉ báo để người dùng tự đóng, KHÔNG bao giờ tự đóng
//! hay giết. Riêng tiến trình chỉ mục nhanh (quanlytep_chimuc.exe, không có
//! cửa sổ, do bộ cài đặt chạy) thì bộ cài dừng trước khi thay tệp hay đổi quyền:
//! gửi WM_CLOSE (như `taskkill` không /F, để nó kịp lưu), chờ, quá hạn mới buộc dừng.

use std::path::{Path, PathBuf};
use std::time::Duration;
use windows_sys::Win32::Foundation::{CloseHandle, HWND, INVALID_HANDLE_VALUE, LPARAM, WAIT_OBJECT_0};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};

fn duong_tien_trinh(pid: u32) -> Option<PathBuf> {
    // SAFETY: chỉ xin quyền hỏi tên; tay nắm được đóng ngay.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut bo_dem = vec![0u16; 32768];
        let mut dai = bo_dem.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, bo_dem.as_mut_ptr(), &mut dai);
        CloseHandle(h);
        (ok != 0).then(|| PathBuf::from(String::from_utf16_lossy(&bo_dem[..dai as usize])))
    }
}

/// Mã tiến trình (trừ chính mình) chạy một trong `ten_tep` mà đường dẫn thoả `hop`.
fn tim(ten_tep: &[&str], hop: impl Fn(&Path) -> bool) -> Vec<u32> {
    let toi = std::process::id();
    let mut ra = Vec::new();
    // SAFETY: ảnh chụp danh sách tiến trình; cấu trúc có dwSize đúng như yêu cầu.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return ra;
        }
        let mut muc: PROCESSENTRY32W = std::mem::zeroed();
        muc.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut con = Process32FirstW(snap, &mut muc) != 0;
        while con {
            let dai = muc.szExeFile.iter().position(|&c| c == 0).unwrap_or(muc.szExeFile.len());
            let ten = String::from_utf16_lossy(&muc.szExeFile[..dai]);
            if muc.th32ProcessID != toi && ten_tep.iter().any(|t| t.eq_ignore_ascii_case(&ten)) {
                if let Some(duong) = duong_tien_trinh(muc.th32ProcessID) {
                    if hop(&duong) {
                        ra.push(muc.th32ProcessID);
                    }
                }
            }
            con = Process32NextW(snap, &mut muc) != 0;
        }
        CloseHandle(snap);
    }
    ra
}

/// Mã tiến trình (trừ chính mình) đang chạy một trong `ten_tep` nằm ngay trong `thu_muc`.
pub fn dang_chay(thu_muc: &Path, ten_tep: &[&str]) -> Vec<u32> {
    tim(ten_tep, |d| d.parent().is_some_and(|cha| tich_hop::noi_cai::cung_duong(cha, thu_muc)))
}

/// Như [`dang_chay`] nhưng tệp nằm ở bất kỳ đâu bên trong `goc` (kể cả thư mục con,
/// ví dụ bản chỉ mục cũ ở `QuanLyTep\ChiMuc`).
pub fn dang_chay_duoi(goc: &Path, ten_tep: &[&str]) -> Vec<u32> {
    tim(ten_tep, |d| tich_hop::noi_cai::nam_trong(d, goc))
}

/// Lớp cửa sổ ẩn của chỉ mục nhanh (chi_muc_nen/src/ket_thuc.rs): chỉ gửi
/// WM_CLOSE cho đúng lớp này, không bao giờ cho cửa sổ nào khác.
pub const LOP_CUA_SO_CHI_MUC: &str = "QuanLyTep.ChiMuc.CuaSoAn";

unsafe extern "system" fn gom_cua_so(hwnd: HWND, lp: LPARAM) -> i32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetWindowThreadProcessId};
    let (pid, ds) = &mut *(lp as *mut (u32, Vec<usize>));
    let mut cua = 0u32;
    GetWindowThreadProcessId(hwnd, &mut cua);
    if cua == *pid {
        let mut lop = [0u16; 64];
        let n = GetClassNameW(hwnd, lop.as_mut_ptr(), lop.len() as i32);
        if n > 0 && String::from_utf16_lossy(&lop[..n as usize]) == LOP_CUA_SO_CHI_MUC {
            ds.push(hwnd as usize);
        }
    }
    1
}

/// Dừng tiến trình chỉ mục nhanh: gửi WM_CLOSE tới cửa sổ ẩn của nó (nó lưu
/// rồi thoát), chờ tối đa `cho`, rồi buộc dừng nếu còn chạy. Trả `true` nếu
/// nó tự thoát.
pub fn dung(pid: u32, cho: Duration) -> Result<bool, String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, PostMessageW, WM_CLOSE};
    // SAFETY: danh sách cửa sổ gom vào biến cục bộ qua LPARAM, chỉ dùng trong
    // EnumWindows; tay nắm tiến trình được đóng.
    unsafe {
        let h = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, 0, pid);
        if h.is_null() {
            // Đã thoát (hoặc không mở được): kiểm lại ở bước sau.
            return Ok(true);
        }
        let mut gom: (u32, Vec<usize>) = (pid, Vec::new());
        EnumWindows(Some(gom_cua_so), &mut gom as *mut _ as LPARAM);
        for hwnd in &gom.1 {
            PostMessageW(*hwnd as HWND, WM_CLOSE, 0, 0);
        }
        let ket_qua = if WaitForSingleObject(h, cho.as_millis() as u32) == WAIT_OBJECT_0 {
            Ok(true)
        } else if TerminateProcess(h, 1) != 0 {
            WaitForSingleObject(h, 5000);
            Ok(false)
        } else {
            Err(loi::trf!("Couldn't stop the fast index process (ID {pid}).", "Không dừng được tiến trình chỉ mục nhanh (mã {pid})."))
        };
        CloseHandle(h);
        ket_qua
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn tim_thay_tien_trinh_con() {
        // Chính tiến trình kiểm thử bị loại (là chính mình) nên danh sách phải rỗng.
        let exe = std::env::current_exe().unwrap();
        let ten = exe.file_name().unwrap().to_string_lossy().into_owned();
        assert!(dang_chay(exe.parent().unwrap(), &[ten.as_str()]).is_empty());
        // Tiến trình con tự tạo (cmd chờ đọc stdin, không cửa sổ): phải thấy;
        // thư mục khác thì không thấy.
        let cmd = PathBuf::from(std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into()));
        let mut con = std::process::Command::new(&cmd)
            .args(["/d", "/q"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let thay = dang_chay(cmd.parent().unwrap(), &["cmd.exe"]);
        let khong_thay = dang_chay(&std::env::temp_dir(), &["cmd.exe"]);
        let duoi = dang_chay_duoi(cmd.parent().unwrap().parent().unwrap(), &["cmd.exe"]);
        drop(con.stdin.take());
        let _ = con.wait();
        assert!(thay.contains(&con.id()));
        assert!(!khong_thay.contains(&con.id()));
        assert!(duoi.contains(&con.id()), "System32 nằm trong Windows");
    }
}

#[cfg(test)]
mod kiem_thu_dung {
    use super::*;

    #[test]
    fn dung_tien_trinh_con_khong_cua_so() {
        // Tiến trình con của chính kiểm thử (không cửa sổ): không nhận WM_CLOSE
        // nên sau hạn chờ ngắn thì bị buộc dừng.
        let cmd = PathBuf::from(std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into()));
        use std::os::windows::process::CommandExt;
        let mut con = std::process::Command::new(&cmd)
            .args(["/d", "/q"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .creation_flags(0x0800_0000)
            .spawn()
            .unwrap();
        assert_eq!(dung(con.id(), Duration::from_millis(200)), Ok(false));
        assert!(con.wait().is_ok());
    }
}
