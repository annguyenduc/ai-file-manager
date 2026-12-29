//! Picks the renderer and the unattended modes (auto screenshot, auto measure, script).
//!
//! In unattended mode, the window is created NOT activated, off screen and
//! without a taskbar button, so it does not steal focus from whoever is
//! using the machine.
//! Chọn bộ vẽ và các chế độ tự chạy (tự chụp, tự đo, kịch bản).
//!
//! Ở chế độ tự chạy, cửa sổ được tạo KHÔNG kích hoạt, nằm ngoài màn hình và
//! không có nút trên thanh tác vụ, để không giành tiêu điểm của người đang
//! dùng máy.

use crate::dieu_khien::BoDieuKhien;
use crate::kich_ban::TuChay;
use crate::tham_so::{BoVe, ThamSo};
use crate::{chup, do_luong, CuaSo};
use slint::winit_030::winit;
use slint::winit_030::WinitWindowAccessor;
use slint::{ComponentHandle, Timer};
use std::rc::Rc;
use std::time::Duration;

/// Renderer used when `--bo-ve` is not given. The software renderer is chosen because on the
/// test machine it starts faster, uses several times less memory than FemtoVG and does not
/// depend on the OpenGL driver (measurements recorded in the report).
/// Bộ vẽ dùng khi không chỉ định `--bo-ve`. Chọn bộ vẽ phần mềm vì trên máy
/// đo nó khởi động nhanh hơn, tốn ít bộ nhớ hơn FemtoVG nhiều lần và không
/// phụ thuộc trình điều khiển OpenGL (số đo ghi trong báo cáo).
pub const BO_VE_MAC_DINH: BoVe = BoVe::Software;

/// Picks the winit platform and the renderer; in unattended mode also attaches the
/// "not activated, off screen" window attributes.
/// Chọn nền tảng winit và bộ vẽ; ở chế độ tự chạy thì gắn thêm thuộc tính
/// cửa sổ "không kích hoạt, ngoài màn hình".
pub fn chon_nen(tham_so: &ThamSo) -> Result<(), String> {
    let mut chon = slint::BackendSelector::new().backend_name("winit".into());
    let bo_ve = tham_so.bo_ve.unwrap_or(BO_VE_MAC_DINH);
    if bo_ve != BoVe::Software && !cfg!(feature = "femtovg") {
        return Err("Bản dựng này không kèm FemtoVG; dựng lại với --features femtovg.".to_string());
    }
    chon = match bo_ve {
        BoVe::Femtovg => chon.renderer_name("femtovg".into()),
        BoVe::FemtovgGl => chon.renderer_name("femtovg".into()).require_opengl(),
        BoVe::Software => chon.renderer_name("software".into()),
    };
    // Frameless window (custom-drawn title bar) that still keeps the Windows 11
    // shadow and rounded corners.
    // Cửa sổ không khung (thanh tiêu đề tự vẽ) nhưng vẫn giữ bóng và góc bo
    // của Windows 11.
    let tu_dong = tham_so.tu_dong();
    TU_DONG.store(tu_dong, std::sync::atomic::Ordering::Relaxed);
    chon = chon.with_winit_window_attributes_hook(move |thuoc_tinh| {
        use winit::platform::windows::{CornerPreference, WindowAttributesExtWindows};
        let thuoc_tinh = thuoc_tinh.with_undecorated_shadow(true).with_corner_preference(CornerPreference::Round);
        if !tu_dong {
            return thuoc_tinh;
        }
        thuoc_tinh
            .with_active(false)
            .with_position(winit::dpi::PhysicalPosition::new(-20000, -20000))
            .with_skip_taskbar(true)
    });
    chon.select().map_err(|loi| format!("Không chọn được bộ vẽ: {loi}"))
}

/// Same for the separate job window: Windows' own frame, and never activated when it appears.
/// Như vậy cho cửa sổ việc tách rời: khung của Windows, và hiện lên thì không kích hoạt.
pub fn chon_nen_viec(tham_so: &ThamSo) -> Result<(), String> {
    let ngam = tham_so.tu_dong();
    TU_DONG.store(ngam, std::sync::atomic::Ordering::Relaxed);
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .with_winit_window_attributes_hook(move |t| {
            use winit::platform::windows::WindowAttributesExtWindows;
            let t = t.with_active(false);
            if ngam { t.with_position(winit::dpi::PhysicalPosition::new(-20000, -20000)).with_skip_taskbar(true) } else { t }
        })
        .select()
        .map_err(|loi| format!("Không chọn được bộ vẽ: {loi}"))
}

static TU_DONG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// This run is in unattended mode (set in [`chon_nen`]).
/// Lần chạy này là chế độ tự chạy (đặt trong [`chon_nen`]).
pub fn la_tu_dong() -> bool {
    TU_DONG.load(std::sync::atomic::Ordering::Relaxed)
}

/// The Win32 window has just been created. In unattended mode, add `WS_EX_NOACTIVATE`:
/// an off-screen window is still in the Z order, so when the user closes or
/// minimizes the window they are using, Windows may pass activation to it (seen
/// once during testing). With this flag Windows skips it.
/// Cửa sổ Win32 vừa được tạo. Ở chế độ tự chạy, thêm `WS_EX_NOACTIVATE`:
/// cửa sổ ngoài màn hình vẫn nằm trong thứ tự Z, nên khi người dùng đóng hay
/// thu nhỏ cửa sổ đang dùng, Windows có thể chuyển kích hoạt sang nó (đã gặp
/// một lần khi thử). Có cờ này thì Windows bỏ qua nó.
pub fn khi_tao_cua_so(hwnd: isize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_NOACTIVATE};
    if !TU_DONG.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    // SAFETY: hwnd is the application's window, alive on this thread.
    // SAFETY: hwnd là cửa sổ của ứng dụng, đang sống trên luồng này.
    unsafe {
        let kieu = GetWindowLongPtrW(hwnd as _, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd as _, GWL_EXSTYLE, kieu | WS_EX_NOACTIVATE as isize);
    }
}

/// Win32 handle and position of the application window (for the self-check).
/// Tay nắm Win32 và vị trí của cửa sổ ứng dụng (để tự kiểm).
fn cua_so_cua_toi(ui: &CuaSo) -> Option<(isize, i32, i32)> {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    ui.window()
        .with_winit_window(|cua_so| {
            let tay_nam = match cua_so.window_handle().ok()?.as_raw() {
                RawWindowHandle::Win32(tay_nam) => tay_nam.hwnd.get(),
                _ => return None,
            };
            let vi_tri = cua_so.outer_position().ok()?;
            Some((tay_nam, vi_tri.x, vi_tri.y))
        })
        .flatten()
}

/// Win32 handle of the application window (clipboard owner on Cut / Copy).
/// Tay nắm Win32 của cửa sổ ứng dụng (chủ bảng tạm khi Cắt / Chép).
pub fn hwnd(ui: &CuaSo) -> Option<isize> {
    cua_so_cua_toi(ui).map(|(tay_nam, _, _)| tay_nam)
}

/// Prints the self-check result: whether the window is in the foreground and where it is.
/// In kết quả tự kiểm: cửa sổ có đang ở tiền cảnh không, nằm ở đâu.
pub fn in_tu_kiem(ui: &CuaSo, tien_canh_luc_dau: isize) {
    do_luong::ghi_tien_canh();
    let token = ui.global::<crate::Token>();
    println!(
        "nen: chat_lieu={} co_nen_he_thong={} chat_lieu_dung={} mat_do={} vien_mot_mau={} toi={}",
        token.get_chat_lieu(),
        token.get_co_nen_he_thong(),
        token.get_chat_lieu_dung(),
        token.get_mat_do(),
        token.get_vien_mot_mau(),
        token.get_toi()
    );
    let tien_canh = do_luong::cua_so_tien_canh();
    match cua_so_cua_toi(ui) {
        Some((tay_nam, x, y)) => println!(
            "tu_kiem: cua_so_nay_o_tien_canh={} tien_canh_da_doi={} chuoi_tien_canh={} vi_tri=({x},{y}) tien_canh_cuoi[{}]",
            tien_canh == tay_nam,
            tien_canh != tien_canh_luc_dau,
            do_luong::tom_tat_tien_canh(tay_nam),
            do_luong::mo_ta_tien_canh()
        ),
        None => println!("tu_kiem: khong_lay_duoc_tay_nam tien_canh_da_doi={}", tien_canh != tien_canh_luc_dau),
    }
}

/// Runs the script (if any), then takes a screenshot or prints memory per the arguments, then exits.
/// Chạy kịch bản (nếu có), rồi chụp hình hoặc in bộ nhớ theo tham số, rồi thoát.
pub fn tu_chay(ui: &CuaSo, bo: &Rc<BoDieuKhien>, tham_so: &ThamSo) -> Rc<TuChay> {
    let tien_canh_luc_dau = do_luong::cua_so_tien_canh();
    let mut buoc = tham_so.kich_ban.clone();
    if tham_so.do_bo_nho {
        // Stay idle for a while before measuring.
        // Đứng yên một lúc rồi mới đo.
        buoc.push("cho:1500".to_string());
    }
    let tep_chup = tham_so.tu_chup.clone();
    let vung_chup = tham_so.vung_chup;
    let do_bo_nho = tham_so.do_bo_nho;

    // Safety net: if it takes too long without finishing, exit on its own instead of leaving
    // the process hung. Scripts with wait steps (image, index, rules) get 240 seconds.
    // Scripts with a large agent (up to 120 seconds per turn) get 900 seconds.
    // Chốt an toàn: quá lâu mà chưa xong thì tự thoát, không để tiến trình
    // treo. Kịch bản có bước chờ (hình, chỉ mục, quy tắc) được 240 giây.
    // Kịch bản có agent lớn (mỗi lượt tới 120 giây) được 900 giây.
    let co_cho = buoc.iter().any(|b| b.starts_with("cho-"));
    let co_agent = buoc.iter().any(|b| b.starts_with("cho-agent"));
    let toi_da = if co_agent { 900 } else if co_cho { 240 } else { 30 };
    Timer::single_shot(Duration::from_secs(toi_da), move || {
        eprintln!("Quá {toi_da} giây chưa xong, tự thoát.");
        std::process::exit(3);
    });

    TuChay::bat_dau(ui, bo, buoc, move |ui| {
        if let Some(tep) = &tep_chup {
            match chup::chup(ui, tep, vung_chup) {
                Ok((rong, cao)) => println!("da_chup={rong}x{cao} he_so_phong={}", ui.window().scale_factor()),
                Err(loi) => eprintln!("{loi}"),
            }
        }
        if do_bo_nho {
            match do_luong::bo_nho() {
                Some((dang_dung, rieng)) => {
                    println!("working_set_mb={} private_mb={}", do_luong::mb(dang_dung), do_luong::mb(rieng))
                }
                None => eprintln!("Không đọc được bộ nhớ của tiến trình."),
            }
        }
        in_tu_kiem(ui, tien_canh_luc_dau);
        let _ = slint::quit_event_loop();
    })
}
