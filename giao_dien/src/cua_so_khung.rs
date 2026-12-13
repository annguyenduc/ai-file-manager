//! Frameless window: drag to move, double-click to maximize / restore,
//! drag the edges to resize (all via winit, so Windows handles snapping), three
//! minimize / maximize / close buttons.
//!
//! The Windows 11 snap layouts flyout only appears when Windows sees the mouse
//! over the window's "maximize button", so the window gets a Win32 subclass:
//! `WM_NCHITTEST` returns `HTMAXBUTTON` over the custom-drawn maximize button area. Then
//! Windows keeps the mouse in the button area, so the subclass itself reports hover / pressed
//! state for Slint to draw and maximizes / restores on mouse release. The subclass also reports
//! whether the window is active and whether it is maximized.
//! Cửa sổ không khung: kéo để di chuyển, nháy đúp để phóng to / khôi phục,
//! kéo mép để đổi kích thước (đều nhờ winit, để Windows tự lo bám cạnh), ba
//! nút thu nhỏ / phóng to / đóng.
//!
//! Bảng bố cục bám cạnh của Windows 11 chỉ hiện khi Windows thấy chuột đang
//! ở "nút phóng to" của cửa sổ, nên cửa sổ được gắn một subclass Win32:
//! `WM_NCHITTEST` trả `HTMAXBUTTON` trên vùng nút phóng to tự vẽ. Khi đó
//! Windows giữ chuột ở vùng nút, nên subclass tự báo trạng thái rê / nhấn
//! cho Slint vẽ và tự phóng to / khôi phục khi nhả chuột. Subclass cũng báo
//! cửa sổ có đang hoạt động và có đang phóng to không.

use crate::{CuaSo, GD};
use slint::winit_030::winit;
use slint::winit_030::WinitWindowAccessor;
use slint::ComponentHandle;
use std::cell::{Cell, RefCell};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClientRect, HTMAXBUTTON, SIZE_MAXIMIZED, SIZE_MINIMIZED, WA_INACTIVE, WM_ACTIVATE, WM_MOUSEMOVE, WM_NCDESTROY,
    WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE, WM_SETTINGCHANGE, WM_SIZE, WM_SYSCOLORCHANGE,
    WM_THEMECHANGED,
};

/// Logical width of the window button area (matches Token.rong_nut_cua_so). Height
/// follows Token.cao_tieu_de (40, or 32 when the whole app is compact), set via [`dat_cao_tieu_de`].
/// Bề rộng lô-gíc của vùng nút cửa sổ (khớp Token.rong_nut_cua_so). Chiều cao
/// theo Token.cao_tieu_de (40, gọn cả ứng dụng thì 32), đặt bằng [`dat_cao_tieu_de`].
const RONG_NUT: f64 = 46.0;
const MA_SUBCLASS: usize = 0x5154_4b48;

thread_local! {
    static UI: RefCell<Option<slint::Weak<CuaSo>>> = const { RefCell::new(None) };
    static RO: Cell<bool> = const { Cell::new(false) };
    static NHAN: Cell<bool> = const { Cell::new(false) };
    static CAO_NUT: Cell<f64> = const { Cell::new(40.0) };
}

/// Logical height of the title bar (the maximize button area reported to Windows).
/// Chiều cao lô-gíc của thanh tiêu đề (vùng nút phóng to báo cho Windows).
pub fn dat_cao_tieu_de(cao: f32) {
    CAO_NUT.with(|c| c.set(cao as f64));
}

pub fn cao_tieu_de() -> f64 {
    CAO_NUT.with(|c| c.get())
}

/// Sets a GD property after the current message finishes processing (do not
/// call Slint in the middle of a Win32 message).
/// Đặt một thuộc tính của GD sau khi thông điệp hiện tại xử lý xong (không
/// gọi Slint giữa chừng một thông điệp Win32).
pub fn dat_sau(viec: impl FnOnce(&CuaSo) + Send + 'static) -> bool {
    slint::invoke_from_event_loop(move || {
        if let Some(ui) = UI.with(|u| u.borrow().as_ref().and_then(|w| w.upgrade())) {
            viec(&ui);
        }
    })
    .is_ok()
}

fn dat_ro(gia_tri: bool) {
    if RO.with(|r| r.replace(gia_tri)) != gia_tri {
        dat_sau(move |ui| ui.global::<GD>().set_nut_giua_ro(gia_tri));
    }
}

fn dat_nhan(gia_tri: bool) {
    if NHAN.with(|n| n.replace(gia_tri)) != gia_tri {
        dat_sau(move |ui| ui.global::<GD>().set_nut_giua_nhan(gia_tri));
    }
}

/// Toggles maximize / restore.
/// Đảo phóng to / khôi phục.
fn dao_phong_to(ui: &CuaSo) {
    ui.window().with_winit_window(|w| w.set_maximized(!w.is_maximized()));
}

/// Whether the point (screen coordinates) is over the custom-drawn maximize button.
///
/// SAFETY: `hwnd` is a live window.
/// Điểm (toạ độ màn hình) có nằm trên nút phóng to tự vẽ không.
///
/// SAFETY: `hwnd` là cửa sổ còn sống.
unsafe fn tren_nut_phong_to(hwnd: HWND, lparam: LPARAM) -> bool {
    let mut diem = POINT { x: (lparam & 0xffff) as i16 as i32, y: ((lparam >> 16) & 0xffff) as i16 as i32 };
    if ScreenToClient(hwnd, &mut diem) == 0 {
        return false;
    }
    let mut khung = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    GetClientRect(hwnd, &mut khung);
    // The app's own scale, which a pinned interface scale makes differ from the monitor's.
    // Tỷ lệ của chính ứng dụng; khi ghim tỷ lệ giao diện thì nó khác tỷ lệ của màn hình.
    let ty_le = crate::ti_le::dang_ve(GetDpiForWindow(hwnd).max(96) as f64 / 96.0);
    let (rong, cao) = ((RONG_NUT * ty_le).round() as i32, (CAO_NUT.with(|c| c.get()) * ty_le).round() as i32);
    let phai = khung.right - rong;
    diem.y >= 0 && diem.y < cao && diem.x >= phai - rong && diem.x < phai
}

unsafe extern "system" fn xu_ly(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _ma: usize, _du_lieu: usize) -> LRESULT {
    // Tabs dragged between windows (src/keo_tab.rs).
    // Tab kéo giữa các cửa sổ (src/keo_tab.rs).
    if let Some(tra) = crate::keo_tab::thong_diep(hwnd, msg, wparam, lparam) {
        return tra;
    }
    match msg {
        WM_NCHITTEST => {
            if tren_nut_phong_to(hwnd, lparam) {
                return HTMAXBUTTON as LRESULT;
            }
        }
        WM_NCMOUSEMOVE => {
            if wparam == HTMAXBUTTON as WPARAM {
                dat_ro(true);
                let mut theo_doi = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE | TME_NONCLIENT,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut theo_doi);
            } else {
                dat_ro(false);
                dat_nhan(false);
            }
        }
        WM_NCMOUSELEAVE | WM_MOUSEMOVE => {
            dat_ro(false);
            dat_nhan(false);
        }
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if wparam == HTMAXBUTTON as WPARAM => {
            dat_nhan(true);
            return 0;
        }
        WM_NCLBUTTONUP if wparam == HTMAXBUTTON as WPARAM => {
            if NHAN.with(|n| n.get()) {
                dat_sau(dao_phong_to);
            }
            dat_nhan(false);
            return 0;
        }
        WM_ACTIVATE => {
            let hoat_dong = (wparam & 0xffff) as u32 != WA_INACTIVE;
            dat_sau(move |ui| ui.global::<GD>().set_cua_so_hoat_dong(hoat_dong));
        }
        WM_SIZE => {
            if wparam as u32 != SIZE_MINIMIZED {
                let phong_to = wparam as u32 == SIZE_MAXIMIZED;
                dat_sau(move |ui| ui.global::<GD>().set_phong_to(phong_to));
            }
        }
        WM_SETTINGCHANGE | WM_THEMECHANGED | WM_SYSCOLORCHANGE => {
            // Windows changed theme, contrast theme, system colors or animation setting: read them
            // again; winit may reset the window's dark mode to follow the system, so reapply the
            // backdrop according to the app's mode.
            // Windows đổi chủ đề, chủ đề tương phản, màu hệ thống hay cài đặt hiệu ứng: đọc lại;
            // winit có thể đặt lại chế độ tối của cửa sổ theo hệ thống nên đặt lại backdrop theo
            // chế độ của ứng dụng.
            let ket_qua = DefSubclassProc(hwnd, msg, wparam, lparam);
            dat_sau(|ui| {
                crate::he_thong_mau::ap_dung_tiep_can(ui);
                crate::nen_he_thong::dat_lai();
            });
            return ket_qua;
        }
        WM_NCDESTROY => {
            crate::keo_tab::bo_dau(hwnd);
            RemoveWindowSubclass(hwnd, Some(xu_ly), MA_SUBCLASS);
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

/// Attaches the subclass and window shadow once winit has created the window. Returns the Win32 handle.
/// Gắn subclass và bóng cửa sổ khi winit đã tạo cửa sổ. Trả tay nắm Win32.
fn gan_subclass(cua_so: &winit::window::Window) -> Option<isize> {
    use winit::platform::windows::WindowExtWindows;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    cua_so.set_undecorated_shadow(true);
    let tay_nam = cua_so.window_handle().ok()?;
    let RawWindowHandle::Win32(w) = tay_nam.as_raw() else { return None };
    // SAFETY: the handle is a live Win32 window created by winit on this thread.
    // SAFETY: tay nắm là cửa sổ Win32 còn sống do winit tạo trên luồng này.
    unsafe { SetWindowSubclass(w.hwnd.get() as HWND, Some(xu_ly), MA_SUBCLASS, 0) };
    crate::keo_tab::danh_dau(w.hwnd.get());
    Some(w.hwnd.get())
}

/// Wires the window frame callbacks.
/// Nối các lời gọi lại của khung cửa sổ.
pub fn noi(ui: &CuaSo) {
    UI.with(|u| *u.borrow_mut() = Some(ui.as_weak()));
    let gd = ui.global::<GD>();

    let yeu = ui.as_weak();
    gd.on_keo_cua_so(move || {
        crate::keo_tab::xin_keo_cua_so(false);
        if let Some(ui) = yeu.upgrade() {
            ui.window().with_winit_window(|w| {
                let _ = w.drag_window();
            });
        }
    });
    let yeu = ui.as_weak();
    gd.on_doi_kich(move |huong| {
        use winit::window::ResizeDirection as H;
        crate::keo_tab::xin_keo_cua_so(false);
        let huong = match huong {
            0 => H::West,
            1 => H::East,
            2 => H::North,
            3 => H::South,
            4 => H::NorthWest,
            5 => H::NorthEast,
            6 => H::SouthWest,
            _ => H::SouthEast,
        };
        if let Some(ui) = yeu.upgrade() {
            ui.window().with_winit_window(|w| {
                let _ = w.drag_resize_window(huong);
            });
        }
    });
    let yeu = ui.as_weak();
    gd.on_thu_nho(move || {
        if let Some(ui) = yeu.upgrade() {
            ui.window().with_winit_window(|w| w.set_minimized(true));
        }
    });
    let yeu = ui.as_weak();
    gd.on_phong_to_khoi_phuc(move || {
        if let Some(ui) = yeu.upgrade() {
            dao_phong_to(&ui);
        }
    });
    gd.on_dong_cua_so(|| {
        let _ = slint::quit_event_loop();
    });

    // The winit window exists only once the event loop is running.
    // Cửa sổ winit chỉ có khi vòng lặp sự kiện đã chạy.
    let yeu = ui.as_weak();
    let _ = slint::spawn_local(async move {
        let Some(ui) = yeu.upgrade() else { return };
        if let Ok(cua_so) = ui.window().winit_window().await {
            if let Some(hwnd) = gan_subclass(&cua_so) {
                // The backdrop material (Mica, Acrylic...) needs the window handle.
                // Chất liệu nền (Mica, Acrylic...) cần tay nắm cửa sổ.
                crate::cai_dat::khi_co_cua_so(&ui, hwnd);
            }
        }
    });
}
