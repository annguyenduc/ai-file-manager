//! Chạy việc COM của shell trên một luồng STA riêng: tạo luồng, CoInitializeEx(STA), làm việc,
//! CoUninitialize, rồi đợi luồng xong. Nhờ vậy không phụ thuộc luồng gọi đã khởi động COM hay chưa,
//! theo kiểu nào (giao diện có thể gọi từ luồng nền MTA hay luồng chính).
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE};

/// Chạy `viec` trên luồng STA mới và trả kết quả. Mọi đối tượng COM phải được tạo và thả
/// bên trong `viec` (kết quả trả ra không được chứa đối tượng COM).
pub fn tren_luong_sta<T: Send + 'static>(viec: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    let luong = std::thread::Builder::new()
        .name("quy_tac_com_sta".into())
        .spawn(move || {
            // SAFETY: khởi động COM cho chính luồng này; cặp với CoUninitialize bên dưới.
            let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
            if hr.is_err() {
                return Err(loi::trf!("couldn't start COM (code 0x{:08X})", "không khởi động được COM (mã 0x{:08X})", hr.0 as u32));
            }
            let kq = viec();
            // SAFETY: cùng luồng đã CoInitializeEx thành công; mọi đối tượng COM đã thả trong `viec`.
            unsafe { CoUninitialize() };
            Ok(kq)
        })
        .map_err(|e| loi::trf!("couldn't create the COM thread: {}", "không tạo được luồng COM: {}", e))?;
    luong.join().map_err(|_| loi::ngon_ngu::tr("the COM thread hit a fatal error", "luồng COM gặp lỗi nặng").to_string())?
}

/// Xử lý các thông điệp đang chờ của luồng STA (một số việc của shell cần luồng STA bơm
/// thông điệp trong lúc chờ). Không tạo cửa sổ nào.
pub fn bom_thong_diep() {
    let mut msg = MSG::default();
    // SAFETY: MSG hợp lệ; chỉ lấy thông điệp của chính luồng này.
    unsafe {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
