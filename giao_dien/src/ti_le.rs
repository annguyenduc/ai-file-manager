//! Interface scale: how large text, icons and controls are drawn.
//!
//! By default the app follows the display scale of Windows (Settings › System › Display ›
//! Scale), monitor by monitor. Settings › Appearance › "Interface scale" can pin one size
//! instead (100 % to 250 %), for people who find the Windows scale too small or too large in
//! this app only. The scale covers everything: text, icons, row heights, paddings.
//!
//! How it is applied. Slint draws at one scale factor per window. At startup a pinned size is
//! handed to Slint through `SLINT_SCALE_FACTOR`, its own supported override, before the window
//! exists, so every size Slint gives Windows (first window size, minimum size) is right. A
//! change made in Settings is applied at once to the open window (`ap`): the factor is replaced
//! and the same pixels are laid out again at the new size. Windows messages that announce a new
//! display scale are answered the same way (`xem_gd::cai_ctrl_lan`), so a pinned size stays
//! when the window moves to another monitor.
//!
//! Tỷ lệ giao diện: chữ, biểu tượng và các nút được vẽ to cỡ nào.
//!
//! Mặc định ứng dụng theo tỷ lệ màn hình của Windows (Cài đặt › Hệ thống › Màn hình › Tỷ lệ),
//! theo từng màn hình. Cài đặt › Giao diện › "Tỷ lệ giao diện" cho ghim một cỡ thay vào đó
//! (100 % tới 250 %), cho người thấy tỷ lệ của Windows quá nhỏ hoặc quá to riêng ở ứng dụng này.
//! Tỷ lệ áp cho mọi thứ: chữ, biểu tượng, chiều cao hàng, khoảng đệm.
//!
//! Cách áp. Slint vẽ mỗi cửa sổ theo một hệ số phóng. Lúc khởi động, cỡ đã ghim được đưa cho
//! Slint qua `SLINT_SCALE_FACTOR`, lối ghi đè chính thức của nó, trước khi có cửa sổ, nên mọi
//! kích thước Slint báo cho Windows (cỡ cửa sổ đầu, cỡ tối thiểu) đều đúng. Thay đổi trong Cài
//! đặt được áp ngay cho cửa sổ đang mở (`ap`): thay hệ số rồi xếp lại đúng số điểm ảnh đó theo cỡ
//! mới. Tin nhắn của Windows báo tỷ lệ màn hình mới cũng được trả lời theo cách này
//! (`xem_gd::cai_ctrl_lan`), nên cỡ đã ghim giữ nguyên khi cửa sổ sang màn hình khác.

use crate::{CuaSo, GD};
use slint::platform::WindowEvent;
use slint::ComponentHandle;
use std::sync::atomic::{AtomicU32, Ordering};

/// Choices of the setting, in the order Settings shows them: 0 follows Windows, else a percentage.
/// Các lựa chọn của cài đặt, theo thứ tự Cài đặt hiện: 0 là theo Windows, còn lại là phần trăm.
pub const MUC: [u32; 7] = [0, 100, 125, 150, 175, 200, 250];

const KHOA: &str = "ti_le";
const BIEN: &str = "SLINT_SCALE_FACTOR";

/// The pinned size in percent, 0 when following Windows.
/// Cỡ đã ghim tính bằng phần trăm, 0 khi theo Windows.
static GHIM: AtomicU32 = AtomicU32::new(0);
/// The factor the window is drawn at, times 1000 (0: not known yet).
/// Hệ số cửa sổ đang được vẽ, nhân 1000 (0: chưa biết).
static DANG_VE: AtomicU32 = AtomicU32::new(0);

/// Reads a saved value: "he_thong" (or anything unknown) follows Windows, "175" pins 175 %.
/// Đọc một giá trị đã lưu: "he_thong" (hoặc thứ gì lạ) là theo Windows, "175" là ghim 175 %.
fn tu_chu(chu: Option<&str>) -> u32 {
    chu.and_then(|c| c.trim().parse::<u32>().ok()).filter(|pt| *pt != 0 && MUC.contains(pt)).unwrap_or(0)
}

fn ra_chu(phan_tram: u32) -> String {
    if phan_tram == 0 {
        "he_thong".to_string()
    } else {
        phan_tram.to_string()
    }
}

/// Position of a percentage in `MUC` (what the Settings control selects).
/// Vị trí của một mức phần trăm trong `MUC` (mục mà điều khiển ở Cài đặt chọn).
fn vi_tri(phan_tram: u32) -> i32 {
    MUC.iter().position(|m| *m == phan_tram).unwrap_or(0) as i32
}

/// The factor to draw at: the pinned size, else what Windows says for the window's monitor.
/// Hệ số cần vẽ: cỡ đã ghim, không có thì theo Windows báo cho màn hình của cửa sổ.
fn he_so_can(ghim: u32, cua_windows: f32) -> f32 {
    if ghim == 0 {
        cua_windows
    } else {
        ghim as f32 / 100.0
    }
}

/// Startup, before the window exists: reads the setting and hands a pinned size to Slint.
/// A `SLINT_SCALE_FACTOR` already set from outside is left alone.
/// Lúc khởi động, trước khi có cửa sổ: đọc cài đặt và đưa cỡ đã ghim cho Slint.
/// `SLINT_SCALE_FACTOR` đã được đặt sẵn từ ngoài thì để nguyên.
pub fn khoi_dau() {
    let ghim = tu_chu(crate::du_lieu::doc_cai_dat(KHOA).as_deref());
    GHIM.store(ghim, Ordering::Relaxed);
    if ghim != 0 && std::env::var_os(BIEN).is_none() {
        std::env::set_var(BIEN, format!("{}", ghim as f32 / 100.0));
    }
}

/// The factor the window is drawn at, for code that turns the app's sizes into screen pixels
/// (hit-testing the title bar): `du_phong` (Windows' own factor) until the window has reported one.
/// Hệ số cửa sổ đang được vẽ, cho mã đổi kích thước của ứng dụng ra điểm ảnh màn hình (dò vùng
/// thanh tiêu đề): `du_phong` (hệ số của chính Windows) cho tới khi cửa sổ báo hệ số của nó.
pub fn dang_ve(du_phong: f64) -> f64 {
    match DANG_VE.load(Ordering::Relaxed) {
        0 => du_phong,
        v => f64::from(v) / 1000.0,
    }
}

/// What Windows says for the monitor the window is on.
/// Điều Windows báo cho màn hình mà cửa sổ đang nằm.
fn cua_windows(ui: &CuaSo) -> f32 {
    use slint::winit_030::WinitWindowAccessor;
    ui.window().with_winit_window(|w| w.scale_factor() as f32).unwrap_or_else(|| ui.window().scale_factor())
}

/// Shows the setting in Settings (the selected choice and the Windows scale for the hint).
/// Hiện cài đặt ở trang Cài đặt (mục đang chọn và tỷ lệ của Windows cho dòng chú).
fn bao_giao_dien(ui: &CuaSo) {
    let gd = ui.global::<GD>();
    gd.set_ti_le_chon(vi_tri(GHIM.load(Ordering::Relaxed)));
    gd.set_ti_le_windows((cua_windows(ui) * 100.0).round() as i32);
}

/// Draws the window at the factor that applies now (pinned size, else Windows), laying the same
/// pixels out again; does nothing when the window is already at that factor. Called when the
/// window appears, when the setting changes and when Windows announces a new display scale.
/// Vẽ cửa sổ theo hệ số đang áp dụng (cỡ đã ghim, không thì theo Windows), xếp lại đúng số điểm
/// ảnh đó; không làm gì khi cửa sổ đã ở hệ số ấy. Gọi khi cửa sổ hiện, khi cài đặt đổi và khi
/// Windows báo tỷ lệ màn hình mới.
pub fn ap(ui: &CuaSo) {
    let he_so = he_so_can(GHIM.load(Ordering::Relaxed), cua_windows(ui)).clamp(0.5, 4.0);
    let cua_so = ui.window();
    if (cua_so.scale_factor() - he_so).abs() > 0.001 {
        let diem_anh = cua_so.size();
        cua_so.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: he_so });
        cua_so.dispatch_event(WindowEvent::Resized { size: diem_anh.to_logical(he_so) });
        // Large icons and thumbnails were made for the old pixel size.
        // Biểu tượng lớn và hình thu nhỏ đã dựng theo số điểm ảnh cũ.
        crate::bieu_tuong_tep::dat_ti_le(he_so);
        crate::hinh_xem::goi_ve(false);
    }
    DANG_VE.store((cua_so.scale_factor() * 1000.0).round() as u32, Ordering::Relaxed);
    bao_giao_dien(ui);
}

/// Settings: choice `so` of `MUC` was picked. Saved, and applied to the open window at once.
/// Cài đặt: vừa chọn mục `so` của `MUC`. Lưu lại, và áp ngay cho cửa sổ đang mở.
pub fn doi(ui: &CuaSo, so: i32) -> String {
    let ghim = usize::try_from(so).ok().and_then(|i| MUC.get(i).copied()).unwrap_or(0);
    GHIM.store(ghim, Ordering::Relaxed);
    ap(ui);
    ra_chu(ghim)
}

/// Whether a size is pinned (Windows' own scale announcements are then not passed on to Slint).
/// Có đang ghim một cỡ không (khi đó tin báo tỷ lệ của Windows không được chuyển tiếp cho Slint).
pub fn dang_ghim() -> bool {
    GHIM.load(Ordering::Relaxed) != 0
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn doc_va_ghi_gia_tri() {
        assert_eq!(tu_chu(None), 0);
        assert_eq!(tu_chu(Some("he_thong")), 0);
        assert_eq!(tu_chu(Some(" 175 ")), 175);
        // A size that is not offered (edited by hand, or from a newer version) follows Windows.
        // Cỡ không có trong danh sách (sửa tay, hoặc từ bản mới hơn) thì theo Windows.
        assert_eq!(tu_chu(Some("180")), 0);
        assert_eq!(tu_chu(Some("0")), 0);
        for pt in MUC {
            assert_eq!(tu_chu(Some(&ra_chu(pt))), pt);
            assert_eq!(MUC[vi_tri(pt) as usize], pt);
        }
    }

    #[test]
    fn he_so_theo_ghim_hoac_windows() {
        assert_eq!(he_so_can(0, 1.5), 1.5);
        assert_eq!(he_so_can(200, 1.5), 2.0);
        assert_eq!(he_so_can(125, 3.0), 1.25);
    }
}
