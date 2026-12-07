//! Mouse and touchpad input the list needs to know more about than winit tells.
//!
//! A pinch on a precision touchpad reaches an ordinary Windows program as wheel messages that
//! carry the Ctrl flag (`MK_CONTROL`), the same message a real Ctrl + wheel sends; Windows
//! documents the zoom gesture that way. winit passes the wheel on without that flag and tracks
//! Ctrl from the keyboard, which a pinch may not touch. So this module looks at the wheel
//! message itself, a moment before winit does, and `xem_gd` asks it whether the wheel being
//! handled is a "Ctrl + wheel": Ctrl + wheel and a two-finger pinch then both change the size
//! of the view.
//!
//! In unattended runs `gui_that` posts real messages to the app's own window, so the whole
//! path (Windows message, winit, the app) is tested without touching the real mouse.
//!
//! Dữ liệu chuột và bàn di chuột mà danh sách cần biết nhiều hơn những gì winit cho.
//!
//! Chụm hai ngón trên bàn di chuột chính xác tới một chương trình Windows thường dưới dạng tin
//! nhắn lăn chuột có cờ Ctrl (`MK_CONTROL`), đúng như tin nhắn của Ctrl + lăn chuột thật;
//! Windows mô tả cử chỉ phóng to thu nhỏ như vậy. winit chuyển tin lăn đi mà không kèm cờ đó
//! và theo dõi Ctrl qua bàn phím, thứ mà cử chỉ chụm có thể không đụng tới. Vì vậy mô-đun này
//! xem chính tin nhắn lăn, ngay trước winit, và `xem_gd` hỏi nó xem lần lăn đang xử lý có phải
//! "Ctrl + lăn" không: Ctrl + lăn chuột và chụm hai ngón khi đó đều đổi cỡ của kiểu xem.
//!
//! Ở chế độ tự chạy, `gui_that` gửi tin nhắn thật vào chính cửa sổ của ứng dụng, nên cả đường
//! đi (tin nhắn Windows, winit, ứng dụng) được thử mà không đụng tới chuột thật.

use crate::{che_do, CuaSo};
use slint::ComponentHandle;
use std::cell::Cell;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_MOUSEWHEEL, WM_NCDESTROY, WM_XBUTTONDOWN, WM_XBUTTONUP};

const MA_SUBCLASS: usize = 0x4348_5554;
/// `MK_CONTROL`: Ctrl is part of this mouse message.
/// `MK_CONTROL`: tin nhắn chuột này có kèm Ctrl.
const MK_CONTROL: usize = 0x0008;
/// One notch of a mouse wheel.
/// Một nấc của bánh lăn chuột.
const WHEEL_DELTA: i32 = 120;
/// A wheel message older than this no longer describes the wheel event being handled.
/// Tin nhắn lăn cũ hơn chừng này thì không còn mô tả lần lăn đang xử lý.
const HAN_TIN_LAN: Duration = Duration::from_millis(50);

thread_local! {
    /// The last wheel message: when it came and whether it carried Ctrl.
    /// Tin nhắn lăn gần nhất: tới lúc nào và có kèm Ctrl không.
    static TIN_LAN: Cell<Option<(Instant, bool)>> = const { Cell::new(None) };
    static DA_GAN: Cell<isize> = const { Cell::new(0) };
}

/// Ctrl of the wheel event: the flag of a fresh wheel message decides, the keyboard otherwise.
/// Ctrl của lần lăn: cờ của tin nhắn lăn còn mới quyết định, không có thì theo bàn phím.
fn quyet(tin: Option<(Duration, bool)>, theo_phim: bool) -> bool {
    match tin {
        Some((tuoi, ctrl)) if tuoi <= HAN_TIN_LAN => ctrl,
        _ => theo_phim,
    }
}

/// Whether the wheel event being handled counts as Ctrl + wheel (`theo_phim`: what the keyboard says).
/// Lần lăn đang xử lý có tính là Ctrl + lăn không (`theo_phim`: theo bàn phím thì sao).
pub fn ctrl_khi_lan(theo_phim: bool) -> bool {
    quyet(TIN_LAN.with(|t| t.get()).map(|(luc, ctrl)| (luc.elapsed(), ctrl)), theo_phim)
}

unsafe extern "system" fn xu_ly(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _ma: usize, _du_lieu: usize) -> LRESULT {
    match msg {
        WM_MOUSEWHEEL => TIN_LAN.with(|t| t.set(Some((Instant::now(), wparam & MK_CONTROL != 0)))),
        WM_NCDESTROY => {
            RemoveWindowSubclass(hwnd, Some(xu_ly), MA_SUBCLASS);
            DA_GAN.with(|d| d.set(0));
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

/// Starts watching the wheel messages of the window once winit has created it.
/// Bắt đầu xem các tin nhắn lăn của cửa sổ khi winit đã tạo cửa sổ.
pub fn khoi_tao(ui: &CuaSo) {
    let yeu = ui.as_weak();
    let _ = slint::spawn_local(async move {
        use slint::winit_030::WinitWindowAccessor;
        let Some(ui) = yeu.upgrade() else { return };
        if ui.window().winit_window().await.is_err() {
            return;
        }
        let Some(hwnd) = che_do::hwnd(&ui) else { return };
        if DA_GAN.with(|d| d.get()) != hwnd {
            // SAFETY: UI thread, the window exists; the subclass removes itself in WM_NCDESTROY.
            // SAFETY: luồng giao diện, cửa sổ đang có; subclass tự gỡ ở WM_NCDESTROY.
            unsafe { SetWindowSubclass(hwnd as HWND, Some(xu_ly), MA_SUBCLASS, 0) };
            DA_GAN.with(|d| d.set(hwnd));
        }
    });
}

/// Scripts: posts a real mouse message to the app's own window. `viec`: "lui" / "toi" (the
/// Back / Forward buttons of a mouse), "chum-to" / "chum-nho" (a wheel notch that carries the
/// Ctrl flag while no Ctrl key is down, as a touchpad pinch does), "lan" (a plain wheel notch).
/// Kịch bản: gửi một tin nhắn chuột thật vào chính cửa sổ của ứng dụng. `viec`: "lui" / "toi"
/// (nút Lùi / Tới của chuột), "chum-to" / "chum-nho" (một nấc lăn có cờ Ctrl trong khi không
/// phím Ctrl nào được giữ, như cử chỉ chụm trên bàn di chuột), "lan" (một nấc lăn thường).
pub fn gui_that(ui: &CuaSo, viec: &str) {
    let Some(hwnd) = che_do::hwnd(ui) else { return };
    let hwnd = hwnd as HWND;
    let lan = |nac: i32, ctrl: bool| ((nac * WHEEL_DELTA) as i16 as u16 as usize) << 16 | if ctrl { MK_CONTROL } else { 0 };
    // SAFETY: posting to this process's own window from its UI thread.
    // SAFETY: gửi vào cửa sổ của chính tiến trình này, từ luồng giao diện của nó.
    unsafe {
        match viec {
            "lui" | "toi" => {
                let nut = (if viec == "lui" { 1usize } else { 2 }) << 16;
                PostMessageW(hwnd, WM_XBUTTONDOWN, nut, 0);
                PostMessageW(hwnd, WM_XBUTTONUP, nut, 0);
            }
            "chum-to" => drop(PostMessageW(hwnd, WM_MOUSEWHEEL, lan(1, true), 0)),
            "chum-nho" => drop(PostMessageW(hwnd, WM_MOUSEWHEEL, lan(-1, true), 0)),
            "lan" => drop(PostMessageW(hwnd, WM_MOUSEWHEEL, lan(-1, false), 0)),
            khac => eprintln!("Không biết việc chuột «{khac}»"),
        }
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn co_cua_tin_lan_quyet_dinh_khi_con_moi() {
        let moi = Duration::from_millis(5);
        let cu = Duration::from_millis(500);
        // A pinch: the message carries Ctrl although no key is down.
        // Cử chỉ chụm: tin nhắn có Ctrl dù không phím nào được giữ.
        assert!(quyet(Some((moi, true)), false));
        // A plain wheel right after Ctrl was released but the key state is stale.
        // Lăn thường ngay sau khi nhả Ctrl mà trạng thái phím còn cũ.
        assert!(!quyet(Some((moi, false)), true));
        // No fresh message (a wheel event that did not come from this window's messages): the keyboard decides.
        // Không có tin nhắn mới (lần lăn không tới từ tin nhắn của cửa sổ này): bàn phím quyết định.
        assert!(quyet(Some((cu, false)), true));
        assert!(!quyet(None, false));
        assert!(quyet(None, true));
    }
}
