//! Số đo của chính tiến trình này: thời gian kể từ lúc được gọi, bộ nhớ
//! đang dùng, và cửa sổ nào đang ở tiền cảnh (để tự kiểm là chế độ tự chạy
//! không giành tiêu điểm của người dùng).

use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows_sys::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId};

const RONG: FILETIME = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };

fn dem(moc: &FILETIME) -> u64 {
    ((moc.dwHighDateTime as u64) << 32) | moc.dwLowDateTime as u64
}

/// Mili giây kể từ lúc Windows tạo tiến trình này (tính cả thời gian nạp
/// tệp chạy, trước khi `main` bắt đầu).
pub fn ms_tu_luc_goi() -> f64 {
    let (mut tao, mut thoat, mut nhan, mut dung, mut nay) = (RONG, RONG, RONG, RONG, RONG);
    // SAFETY: mọi con trỏ trỏ tới biến cục bộ hợp lệ; tay nắm tiến trình hiện
    // tại là tay nắm giả, không cần đóng.
    let ok = unsafe {
        GetSystemTimePreciseAsFileTime(&mut nay);
        GetProcessTimes(GetCurrentProcess(), &mut tao, &mut thoat, &mut nhan, &mut dung)
    };
    if ok == 0 {
        return f64::NAN;
    }
    // FILETIME đếm từng 100 nano giây.
    dem(&nay).saturating_sub(dem(&tao)) as f64 / 10_000.0
}

/// Bộ nhớ đang dùng: (working set, private bytes), tính bằng byte.
pub fn bo_nho() -> Option<(usize, usize)> {
    // SAFETY: cấu trúc toàn số nên để toàn 0 là hợp lệ; `cb` báo đúng kích
    // thước cấu trúc mở rộng mà ta truyền vào.
    unsafe {
        let mut dem: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        dem.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let ok = K32GetProcessMemoryInfo(GetCurrentProcess(), &mut dem as *mut _ as *mut PROCESS_MEMORY_COUNTERS, dem.cb);
        (ok != 0).then_some((dem.WorkingSetSize, dem.PrivateUsage))
    }
}

/// Tay nắm của cửa sổ đang ở tiền cảnh (0 nếu không có).
pub fn cua_so_tien_canh() -> isize {
    // SAFETY: hàm không nhận tham số.
    unsafe { GetForegroundWindow() as isize }
}

/// Mô tả cửa sổ đang ở tiền cảnh mà không lộ nội dung của nó: có thuộc
/// tiến trình này không, và tên lớp cửa sổ (tên kỹ thuật do chương trình đặt,
/// không phải tiêu đề).
pub fn mo_ta_tien_canh() -> String {
    // SAFETY: tay nắm lấy từ GetForegroundWindow; bộ đệm tên lớp có kích
    // thước đúng như đã khai; các hàm chịu được tay nắm đã hết hiệu lực.
    unsafe {
        let cua_so = GetForegroundWindow();
        if cua_so.is_null() {
            return "khong_co".to_string();
        }
        let mut ma_tien_trinh = 0u32;
        GetWindowThreadProcessId(cua_so, &mut ma_tien_trinh);
        let mut lop = [0u16; 128];
        let dai = GetClassNameW(cua_so, lop.as_mut_ptr(), lop.len() as i32).max(0) as usize;
        format!("cung_tien_trinh={} lop={}", ma_tien_trinh == std::process::id(), String::from_utf16_lossy(&lop[..dai]))
    }
}

thread_local! {
    /// Các lần ghi nhận cửa sổ tiền cảnh trong lúc tự chạy.
    static MAU_TIEN_CANH: std::cell::RefCell<Vec<isize>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Ghi nhận cửa sổ đang ở tiền cảnh tại thời điểm này.
pub fn ghi_tien_canh() {
    MAU_TIEN_CANH.with(|m| m.borrow_mut().push(cua_so_tien_canh()));
}

/// Tóm tắt các lần ghi nhận thành chuỗi chữ cái: mỗi cửa sổ khác nhau một
/// chữ (A, B...), cửa sổ của chính ứng dụng là "X", không có cửa sổ là "-".
/// Ví dụ "AAAA" nghĩa là tiền cảnh không đổi suốt lúc chạy.
pub fn tom_tat_tien_canh(cua_so_nay: isize) -> String {
    MAU_TIEN_CANH.with(|m| {
        let mut da_gap: Vec<isize> = Vec::new();
        m.borrow()
            .iter()
            .map(|tay_nam| {
                if *tay_nam == 0 {
                    return '-';
                }
                if *tay_nam == cua_so_nay {
                    return 'X';
                }
                let vi_tri = da_gap.iter().position(|t| t == tay_nam).unwrap_or_else(|| {
                    da_gap.push(*tay_nam);
                    da_gap.len() - 1
                });
                (b'A' + (vi_tri as u8).min(22)) as char
            })
            .collect()
    })
}

/// Đổi byte sang MB với một số lẻ, để in.
pub fn mb(byte: usize) -> String {
    format!("{:.1}", byte as f64 / (1024.0 * 1024.0))
}
