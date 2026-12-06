//! Window backdrop material: Mica, Mica Alt, Acrylic or solid
//! color, using the Windows 11 system backdrop (`DWMWA_SYSTEMBACKDROP_TYPE`).
//!
//! How: extend the DWM frame over the whole client area (`DwmExtendFrameIntoClientArea`
//! from the bottom edge, see `dat`) then make the window background partly transparent (`Token.nen_cua_so`,
//! `Token.mat_khung`, `Token.mat_ngan`). Slint's software renderer writes the
//! (premultiplied) alpha channel into the buffer, softbuffer copies the 32-bit buffer to the window
//! with BitBlt, and the winit window is created "transparent" (DwmEnableBlurBehindWindow
//! with an empty region) so DWM uses that alpha channel to blend with the backdrop.
//!
//! Verified (2026-12-03, Windows 11 26340, software renderer, renderer unchanged):
//! reading the window buffer shows a premultiplied 25% background (#3c3c3d = 0.25 × #f2f3f6),
//! the DWM composed image (`PrintWindow` + `PW_RENDERFULLCONTENT`) shows exactly that color blended
//! with the backdrop color (#f2f2f3). When the window is inactive Windows replaces Mica /
//! Acrylic with a solid fallback color (#f3f3f3 / #e8e8e8 / #d3d3d3 in light mode).
//!
//! Only sets attributes of this window itself, does not change system settings. Machines
//! that do not accept the attribute (Windows 10, early Windows 11) return `false` and
//! the UI falls back to a solid color (`Token.co_nen_he_thong`).
//! Chất liệu nền của cửa sổ: Mica, Mica đậm (Mica Alt), Acrylic hoặc màu
//! đặc, bằng backdrop hệ thống của Windows 11 (`DWMWA_SYSTEMBACKDROP_TYPE`).
//!
//! Cách làm: kéo khung DWM phủ cả vùng nội dung (`DwmExtendFrameIntoClientArea`
//! từ mép dưới, xem `dat`) rồi để nền cửa sổ trong suốt một phần (`Token.nen_cua_so`,
//! `Token.mat_khung`, `Token.mat_ngan`). Bộ vẽ phần mềm của Slint ghi kênh
//! alpha (đã nhân trước) vào bộ đệm, softbuffer chép bộ đệm 32 bit lên cửa sổ
//! bằng BitBlt, và cửa sổ winit được tạo "trong suốt" (DwmEnableBlurBehindWindow
//! vùng rỗng) nên DWM dùng kênh alpha đó để trộn với backdrop.
//!
//! Đã kiểm (2026-12-03, Windows 11 26340, bộ vẽ phần mềm, không đổi bộ vẽ):
//! đọc bộ đệm cửa sổ thấy nền 25% đã nhân trước (#3c3c3d = 0.25 × #f2f3f6),
//! ảnh DWM ghép (`PrintWindow` + `PW_RENDERFULLCONTENT`) thấy đúng màu đó trộn
//! với màu backdrop (#f2f2f3). Cửa sổ không kích hoạt thì Windows thay Mica /
//! Acrylic bằng màu đặc thay thế (#f3f3f3 / #e8e8e8 / #d3d3d3 ở chế độ sáng).
//!
//! Chỉ đặt thuộc tính của chính cửa sổ này, không đổi cài đặt hệ thống. Máy
//! không nhận thuộc tính (Windows 10, Windows 11 bản đầu) thì trả `false` và
//! giao diện tự về màu đặc (`Token.co_nen_he_thong`).

use std::cell::Cell;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Dwm::{DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_COLOR_NONE, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows_sys::Win32::UI::Controls::MARGINS;

/// Materials in the settings order.
/// Chất liệu theo thứ tự của cài đặt.
pub const MICA: i32 = 0;
pub const MICA_DAM: i32 = 1;
pub const ACRYLIC: i32 = 2;
pub const DAC: i32 = 3;

/// Names stored in `cai_dat.txt`.
/// Tên lưu trong `cai_dat.txt`.
pub const TEN: [&str; 4] = ["mica", "mica_dam", "acrylic", "dac"];

thread_local! {
    static CUA_SO: Cell<isize> = const { Cell::new(0) };
    /// Currently set material and dark mode, to reapply when Windows changes theme.
    /// Chất liệu và chế độ tối đang đặt, để đặt lại khi Windows đổi chủ đề.
    static DANG_DAT: Cell<(i32, bool)> = const { Cell::new((MICA, false)) };
}

/// DWM_SYSTEMBACKDROP_TYPE value of a material.
/// Giá trị DWM_SYSTEMBACKDROP_TYPE của một chất liệu.
fn kieu_dwm(chat_lieu: i32) -> i32 {
    match chat_lieu {
        MICA => 2,     // DWMSBT_MAINWINDOW
        MICA_DAM => 4, // DWMSBT_TABBEDWINDOW
        ACRYLIC => 3,  // DWMSBT_TRANSIENTWINDOW
        _ => 1,        // DWMSBT_NONE
    }
}

/// Remembers the window (called once winit has created the window).
/// Ghi nhớ cửa sổ (gọi khi winit đã tạo cửa sổ).
pub fn gan(hwnd: isize) {
    CUA_SO.with(|c| c.set(hwnd));
}

/// Sets the backdrop material and light/dark mode. Returns `true` if Windows accepts
/// the system backdrop (even when solid color is chosen: then "no backdrop" is set).
/// Đặt chất liệu và chế độ sáng/tối của backdrop. Trả `true` nếu Windows nhận
/// backdrop hệ thống (kể cả khi chọn màu đặc: lúc đó đặt "không backdrop").
pub fn dat(chat_lieu: i32, toi: bool) -> bool {
    DANG_DAT.with(|d| d.set((chat_lieu, toi)));
    let hwnd = CUA_SO.with(|c| c.get());
    if hwnd == 0 {
        return false;
    }
    let hwnd = hwnd as HWND;
    // High contrast theme: no translucent material, the theme's solid window color only.
    // Chủ đề tương phản cao: không chất liệu trong mờ, chỉ màu cửa sổ đặc của chủ đề.
    let chat_lieu = if crate::he_thong_mau::tuong_phan_cao() { DAC } else { chat_lieu };
    let kieu = kieu_dwm(chat_lieu);
    let toi: i32 = toi.into();
    // SAFETY: hwnd is the app's window, alive on the UI thread; the attribute
    // pointer points to a local variable of exactly the declared size.
    // SAFETY: hwnd là cửa sổ của ứng dụng, còn sống trên luồng giao diện; con
    // trỏ thuộc tính trỏ tới biến cục bộ đúng kích thước đã khai.
    unsafe {
        DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, &toi as *const i32 as *const _, 4);
        let ket_qua = DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE as u32, &kieu as *const i32 as *const _, 4);
        if ket_qua < 0 {
            // No backdrop: keep the DWM frame as before (not extended into the client area).
            // Không có backdrop: giữ khung DWM như cũ (không kéo vào vùng nội dung).
            let khong = MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 0, cyBottomHeight: 0 };
            DwmExtendFrameIntoClientArea(hwnd, &khong);
            return false;
        }
        // Do not color the DWM title bar (DWMWA_CAPTION_COLOR =
        // DWMWA_COLOR_NONE): otherwise, when Windows enables "accent color on title
        // bars", that color band shows through the tab row's transparent background (observed).
        // Không tô màu thanh tiêu đề của DWM (DWMWA_CAPTION_COLOR =
        // DWMWA_COLOR_NONE): nếu không, khi Windows bật "màu nhấn trên thanh
        // tiêu đề", dải màu đó hiện qua nền trong suốt của hàng tab (đã thấy).
        let khong_mau: u32 = DWMWA_COLOR_NONE;
        DwmSetWindowAttribute(hwnd, DWMWA_CAPTION_COLOR as u32, &khong_mau as *const u32 as *const _, 4);
        // Extend the DWM frame from the bottom edge up over the whole window (not margins of -1): extending
        // "sheet of glass" or from the top edge makes DWM draw its own minimize / maximize
        // / close buttons under the app's buttons (observed, two misaligned
        // button sets). Solid color does not extend the frame: transparent pixels on an extended frame
        // without a backdrop show up as black (tested).
        // Kéo khung DWM từ mép dưới lên phủ cả cửa sổ (không dùng lề -1): kéo
        // "cả tấm" hay kéo từ mép trên thì DWM vẽ thêm bộ nút thu nhỏ / phóng
        // to / đóng của nó dưới bộ nút của ứng dụng (đã thấy, hai bộ nút lệch
        // nhau). Màu đặc không kéo khung: điểm trong suốt trên khung kéo mà
        // không có backdrop sẽ hiện thành màu đen (đã thử).
        let duoi = if chat_lieu == DAC { 0 } else { 100_000 };
        let le = MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 0, cyBottomHeight: duoi };
        DwmExtendFrameIntoClientArea(hwnd, &le);
    }
    true
}

/// Reapplies the previous settings (Windows just changed theme, winit may have overwritten
/// the window's dark mode attribute).
/// Đặt lại như lần trước (Windows vừa đổi chủ đề, winit có thể đã ghi đè
/// thuộc tính chế độ tối của cửa sổ).
pub fn dat_lai() {
    let (chat_lieu, toi) = DANG_DAT.with(|d| d.get());
    dat(chat_lieu, toi);
}
