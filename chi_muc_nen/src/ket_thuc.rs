//! Catch termination signals: a hidden window receives WM_QUERYENDSESSION / WM_ENDSESSION
//! (logoff, shutdown, restart) and WM_CLOSE; a console Ctrl handler
//! (when test-running in a command window). The window is never shown, never takes
//! focus, never touches the mouse or keyboard.
//! Bắt tín hiệu kết thúc: cửa sổ ẩn nhận WM_QUERYENDSESSION / WM_ENDSESSION
//! (đăng xuất, tắt máy, khởi động lại) và WM_CLOSE; bộ bắt Ctrl của console
//! (khi chạy thử trong cửa sổ lệnh). Cửa sổ không bao giờ hiện, không lấy
//! tiêu điểm, không đụng chuột hay bàn phím.
//!
//! The window must be a normal top-level window (not "message-only"), because
//! session-end messages are only sent to top-level windows.
//! Cửa sổ phải là cửa sổ cấp cao thường (không phải "message-only"), vì thông
//! điệp kết thúc phiên chỉ gửi tới cửa sổ cấp cao.

use std::ffi::c_void;
use std::sync::OnceLock;

use crate::win::{w, GetModuleHandleW, SetConsoleCtrlHandler};

type Hwnd = isize;

#[repr(C)]
struct WndClassExW {
    cb: u32,
    style: u32,
    proc_: unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize,
    cls_extra: i32,
    wnd_extra: i32,
    inst: isize,
    icon: isize,
    cursor: isize,
    bg: isize,
    menu: *const u16,
    class: *const u16,
    icon_sm: isize,
}

#[repr(C)]
struct Msg {
    hwnd: Hwnd,
    msg: u32,
    wp: usize,
    lp: isize,
    time: u32,
    pt: [i32; 2],
    private: u32,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(c: *const WndClassExW) -> u16;
    fn CreateWindowExW(ex: u32, cls: *const u16, ten: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, cha: Hwnd, menu: isize, inst: isize, p: *mut c_void) -> Hwnd;
    fn DefWindowProcW(h: Hwnd, m: u32, wp: usize, lp: isize) -> isize;
    fn GetMessageW(m: *mut Msg, h: Hwnd, a: u32, b: u32) -> i32;
    fn TranslateMessage(m: *const Msg) -> i32;
    fn DispatchMessageW(m: *const Msg) -> isize;
    fn PostQuitMessage(c: i32);
}

const WM_DESTROY: u32 = 0x0002;
const WM_CLOSE: u32 = 0x0010;
const WM_QUERYENDSESSION: u32 = 0x0011;
const WM_ENDSESSION: u32 = 0x0016;

/// Action to run when a signal arrives; the argument is the reason ("endsession", "ctrl"...).
/// `query` is only advance notice (write a quick checkpoint), the other reasons are a real stop.
/// Việc phải làm khi nhận tín hiệu; tham số là lý do ("endsession", "ctrl"...).
/// `query` chỉ báo trước (ghi mốc nhanh), các lý do khác là dừng thật.
pub type ViecKetThuc = Box<dyn Fn(&str) + Send + Sync>;

static VIEC: OnceLock<ViecKetThuc> = OnceLock::new();

fn goi(ly_do: &str) {
    if let Some(f) = VIEC.get() {
        f(ly_do);
    }
}

unsafe extern "system" fn thu_tuc(h: Hwnd, m: u32, wp: usize, lp: isize) -> isize {
    match m {
        WM_QUERYENDSESSION => {
            goi("query_endsession");
            1
        }
        WM_ENDSESSION => {
            if wp != 0 {
                goi(if lp & 0x8000_0000u32 as isize != 0 { "endsession_dang_xuat" } else { "endsession_tat_may" });
            }
            0
        }
        WM_CLOSE => {
            goi("wm_close");
            PostQuitMessage(0);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

unsafe extern "system" fn bat_ctrl(loai: u32) -> i32 {
    // 0 Ctrl+C, 1 Ctrl+Break, 2 console window closed, 5 logoff, 6 shutdown
    // 0 Ctrl+C, 1 Ctrl+Break, 2 đóng cửa sổ lệnh, 5 đăng xuất, 6 tắt máy
    goi(match loai {
        0 => "ctrl_c",
        1 => "ctrl_break",
        2 => "ctrl_close",
        5 => "ctrl_logoff",
        6 => "ctrl_shutdown",
        _ => "ctrl_khac",
    });
    std::process::exit(0);
}

/// Register the termination action and run the hidden window's message loop (blocks until
/// WM_CLOSE). Returns false if the window could not be created.
/// Đăng ký việc kết thúc rồi chạy vòng thông điệp của cửa sổ ẩn (chặn tới khi
/// WM_CLOSE). Trả false nếu không tạo được cửa sổ.
pub fn chay(viec: ViecKetThuc) -> bool {
    let _ = VIEC.set(viec);
    unsafe { SetConsoleCtrlHandler(Some(bat_ctrl), 1) };
    let lop = w("QuanLyTep.ChiMuc.CuaSoAn");
    let ten = w("QuanLyTep ChiMuc");
    let inst = unsafe { GetModuleHandleW(std::ptr::null()) };
    let c = WndClassExW {
        cb: std::mem::size_of::<WndClassExW>() as u32,
        style: 0,
        proc_: thu_tuc,
        cls_extra: 0,
        wnd_extra: 0,
        inst,
        icon: 0,
        cursor: 0,
        bg: 0,
        menu: std::ptr::null(),
        class: lop.as_ptr(),
        icon_sm: 0,
    };
    if unsafe { RegisterClassExW(&c) } == 0 {
        return false;
    }
    // WS_OVERLAPPED, no WS_VISIBLE, never ShowWindow.
    // WS_OVERLAPPED, không WS_VISIBLE, không bao giờ ShowWindow.
    let h = unsafe { CreateWindowExW(0, lop.as_ptr(), ten.as_ptr(), 0, 0, 0, 0, 0, 0, 0, inst, std::ptr::null_mut()) };
    if h == 0 {
        return false;
    }
    let mut m = Msg { hwnd: 0, msg: 0, wp: 0, lp: 0, time: 0, pt: [0, 0], private: 0 };
    while unsafe { GetMessageW(&mut m, 0, 0, 0) } > 0 {
        unsafe {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
    true
}
