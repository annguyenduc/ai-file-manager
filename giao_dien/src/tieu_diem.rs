//! Keeps the keyboard alive. Slint drops every key when the focused item no longer exists (the
//! Preview or Agent pane was closed, the tree was switched off while it had the focus), so F5,
//! arrows and Delete did nothing until the list was clicked. Before each key press a probe key is
//! sent; when it does not reach the window's key area, the focus goes back to the list.
//! Giữ cho bàn phím luôn dùng được. Slint bỏ mọi phím khi phần tử đang giữ tiêu điểm không còn
//! (khung Xem trước hay Agent vừa đóng, cây vừa tắt lúc đang giữ tiêu điểm), nên F5, phím mũi tên,
//! Delete không chạy cho tới khi bấm vào danh sách. Trước mỗi lần nhấn phím, gửi một phím dò; nó
//! không tới được vùng phím của cửa sổ thì tiêu điểm về lại danh sách.

use crate::{CuaSo, GD};
use slint::platform::WindowEvent;
use slint::ComponentHandle;

/// A private-use character no keyboard key produces.
/// Một ký tự vùng dùng riêng, không phím nào tạo ra.
const PHIM_DO: &str = "\u{F7FE}";

pub fn giu(ui: &CuaSo) {
    let gd = ui.global::<GD>();
    // The right-click menu has its own key area.
    // Bảng chuột phải có vùng phím riêng.
    if gd.get_menu_hien() {
        return;
    }
    gd.set_phim_do(PHIM_DO.into());
    gd.set_phim_toi_noi(false);
    ui.window().dispatch_event(WindowEvent::KeyPressed { text: PHIM_DO.into() });
    if !gd.get_phim_toi_noi() {
        ui.invoke_ve_danh_sach();
    }
}
