//! Self-measure modes: startup time and scrolling smoothness. The window is not
//! activated and is off-screen (see `che_do::chon_nen`); exits by itself when done.
//! Các chế độ tự đo: thời gian khởi động và độ mượt khi cuộn. Cửa sổ không
//! kích hoạt, ngoài màn hình (xem `che_do::chon_nen`); đo xong tự thoát.

use crate::dieu_khien::BoDieuKhien;
use crate::{che_do, do_luong, CuaSo, GD};
use slint::winit_030::winit;
use slint::winit_030::WinitWindowAccessor;
use slint::{ComponentHandle, RenderingState, Timer, TimerMode};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Safety latch: if measuring takes too long, exit by itself instead of leaving the process hung.
/// Chốt an toàn: quá lâu mà chưa đo xong thì tự thoát, không để tiến trình treo.
fn chot_an_toan() {
    Timer::single_shot(Duration::from_secs(30), || {
        eprintln!("Quá 30 giây chưa đo xong, tự thoát.");
        std::process::exit(3);
    });
}

/// Calls `viec(draw time, milliseconds)` each time a frame has just finished drawing.
/// Returns the name of the measuring method used:
/// - "bo_ve_bao": the renderer reports when it starts and finishes drawing (FemtoVG); the
///   time does not include presenting the frame to the window.
/// - "su_kien_ve_lai": the renderer does not report (software renderer), so time from when
///   the window receives the redraw request until right after Slint finishes handling it; the
///   time includes presenting to the window.
/// Gọi `viec(thời gian vẽ, mili giây)` mỗi khi một khung hình vừa vẽ xong.
/// Trả về tên cách đo đã dùng:
/// - "bo_ve_bao": bộ vẽ tự báo lúc bắt đầu và lúc vẽ xong (FemtoVG); thời
///   gian chưa tính bước đưa khung hình lên cửa sổ.
/// - "su_kien_ve_lai": bộ vẽ không báo (bộ vẽ phần mềm) nên bấm giờ từ lúc
///   cửa sổ nhận lệnh vẽ lại tới ngay sau khi Slint xử lý xong lệnh đó; thời
///   gian đã tính cả bước đưa lên cửa sổ.
fn khi_ve_xong(ui: &CuaSo, viec: impl FnMut(f64) + 'static) -> &'static str {
    let viec = Rc::new(RefCell::new(viec));
    let bat_dau = Cell::new(None::<Instant>);
    let viec_bo_ve = viec.clone();
    let ket_qua = ui.window().set_rendering_notifier(move |giai_doan, _| match giai_doan {
        RenderingState::BeforeRendering => bat_dau.set(Some(Instant::now())),
        RenderingState::AfterRendering => {
            if let Some(luc_dau) = bat_dau.take() {
                (viec_bo_ve.borrow_mut())(luc_dau.elapsed().as_secs_f64() * 1000.0);
            }
        }
        _ => {}
    });
    if ket_qua.is_ok() {
        return "bo_ve_bao";
    }
    ui.window().on_winit_window_event(move |_, su_kien| {
        if matches!(su_kien, winit::event::WindowEvent::RedrawRequested) {
            let luc_dau = Instant::now();
            let viec = viec.clone();
            // 0 ms timer: runs right after this redraw request has been handled.
            // Hẹn 0 ms: chạy ngay sau khi lệnh vẽ lại này được xử lý xong.
            Timer::single_shot(Duration::ZERO, move || (viec.borrow_mut())(luc_dau.elapsed().as_secs_f64() * 1000.0));
        }
        slint::winit_030::EventResult::Propagate
    });
    "su_kien_ve_lai"
}

/// Measures the time from process launch until the first frame finishes
/// drawing, prints it, then exits.
/// - `khung_dau_ms`: the first frame just finished drawing (the list may not be there yet).
/// - `co_danh_sach_ms`: the first frame drawn after the folder listing arrived.
/// Đo thời gian từ lúc tiến trình được gọi tới khi khung hình đầu tiên vẽ
/// xong, in ra rồi thoát.
/// - `khung_dau_ms`: khung hình đầu tiên vừa vẽ xong (có thể chưa có danh sách).
/// - `co_danh_sach_ms`: khung hình đầu tiên vẽ sau khi danh sách thư mục đã về.
pub fn do_khoi_dong(ui: &CuaSo, bo: &Rc<BoDieuKhien>) {
    chot_an_toan();
    let tien_canh_luc_dau = do_luong::cua_so_tien_canh();
    let khung_dau = Cell::new(f64::NAN);
    let so_khung = Cell::new(0u32);
    let da_xong = Cell::new(false);
    let cach_do = Rc::new(Cell::new(""));
    let (trang_thai, ui_yeu, cach_do_in) = (bo.trang_thai.clone(), ui.as_weak(), cach_do.clone());
    cach_do.set(khi_ve_xong(ui, move |_| {
        if da_xong.get() {
            return;
        }
        let luc_nay = do_luong::ms_tu_luc_goi();
        so_khung.set(so_khung.get() + 1);
        if khung_dau.get().is_nan() {
            khung_dau.set(luc_nay);
        }
        if trang_thai.borrow().dang_tai() {
            return;
        }
        da_xong.set(true);
        println!(
            "khung_dau_ms={:.1} co_danh_sach_ms={luc_nay:.1} liet_ke_ms={:.1} so_khung={} cach_do={}",
            khung_dau.get(),
            trang_thai.borrow().ngan_hd().ms().unwrap_or(f64::NAN),
            so_khung.get(),
            cach_do_in.get()
        );
        if let Some(ui) = ui_yeu.upgrade() {
            che_do::in_tu_kiem(&ui, tien_canh_luc_dau);
        }
        let _ = slint::quit_event_loop();
    }));
}

/// Measures scrolling smoothness: every 16 ms tick, move the selected row down 12 rows (the
/// list scrolls along), 150 ticks. Prints the draw time of each frame and the interval
/// between two ticks (an abnormally long tick means the UI thread stalled).
/// Đo độ mượt khi cuộn: cứ mỗi nhịp 16 ms dời hàng chọn xuống 12 hàng (danh
/// sách cuộn theo), 150 nhịp. In thời gian vẽ từng khung hình và khoảng cách
/// giữa hai nhịp (nhịp nào dài bất thường nghĩa là luồng giao diện bị đứng).
pub fn do_cuon(ui: &CuaSo, bo: &Rc<BoDieuKhien>) {
    const SO_NHIP: usize = 150;
    chot_an_toan();

    let cac_khung = Rc::new(RefCell::new(Vec::<f64>::new()));
    let dang_do = Rc::new(Cell::new(false));
    let (cac_khung_ghi, dang_do_doc) = (cac_khung.clone(), dang_do.clone());
    let cach_do = khi_ve_xong(ui, move |ms| {
        if dang_do_doc.get() {
            cac_khung_ghi.borrow_mut().push(ms);
        }
    });

    let nhip = Rc::new(Timer::default());
    let cac_nhip = RefCell::new(Vec::<f64>::new());
    let nhip_truoc = Cell::new(None::<Instant>);
    let (ui_yeu, trang_thai, nhip_giu) = (ui.as_weak(), bo.trang_thai.clone(), nhip.clone());
    nhip.start(TimerMode::Repeated, Duration::from_millis(16), move || {
        let Some(ui) = ui_yeu.upgrade() else { return };
        // Wait for the folder listing to finish before starting to measure.
        // Chờ thư mục liệt kê xong rồi mới bắt đầu đo.
        if trang_thai.borrow().dang_tai() {
            return;
        }
        dang_do.set(true);
        let luc_nay = Instant::now();
        if let Some(truoc) = nhip_truoc.replace(Some(luc_nay)) {
            cac_nhip.borrow_mut().push((luc_nay - truoc).as_secs_f64() * 1000.0);
        }
        if cac_nhip.borrow().len() < SO_NHIP {
            ui.global::<GD>().invoke_doi_chon(12);
            return;
        }
        nhip_giu.stop();
        let tom_tat = |ten: &str, so: &mut Vec<f64>| {
            so.sort_by(|a, b| a.total_cmp(b));
            match so.len() {
                0 => println!("{ten}: khong_co_mau"),
                n => println!("{ten}: so_mau={n} giua_ms={:.2} p95_ms={:.2} lon_nhat_ms={:.2}", so[n / 2], so[n * 95 / 100], so[n - 1]),
            }
        };
        let ngan_hd = trang_thai.borrow();
        println!("so_muc={} hang_chon_cuoi={:?} cach_do={cach_do}", ngan_hd.ngan_hd().so_hien(), ngan_hd.ngan_hd().chon());
        tom_tat("ve_khung_hinh", &mut cac_khung.borrow_mut());
        tom_tat("khoang_cach_nhip_16ms", &mut cac_nhip.borrow_mut());
        let _ = slint::quit_event_loop();
    });
    // Keep the timer alive until the process exits.
    // Giữ bộ hẹn giờ sống tới khi tiến trình thoát.
    std::mem::forget(nhip);
}
