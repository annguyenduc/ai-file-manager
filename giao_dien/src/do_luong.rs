//! Measurements of this process itself: time since launch, memory
//! in use, and which window is in the foreground (to self-check that auto-run mode
//! does not steal the user's focus).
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

/// Milliseconds since Windows created this process (including the time to load
/// the executable, before `main` starts).
/// Mili giây kể từ lúc Windows tạo tiến trình này (tính cả thời gian nạp
/// tệp chạy, trước khi `main` bắt đầu).
pub fn ms_tu_luc_goi() -> f64 {
    let (mut tao, mut thoat, mut nhan, mut dung, mut nay) = (RONG, RONG, RONG, RONG, RONG);
    // SAFETY: every pointer points to a valid local variable; the current process
    // handle is a pseudo-handle and does not need closing.
    // SAFETY: mọi con trỏ trỏ tới biến cục bộ hợp lệ; tay nắm tiến trình hiện
    // tại là tay nắm giả, không cần đóng.
    let ok = unsafe {
        GetSystemTimePreciseAsFileTime(&mut nay);
        GetProcessTimes(GetCurrentProcess(), &mut tao, &mut thoat, &mut nhan, &mut dung)
    };
    if ok == 0 {
        return f64::NAN;
    }
    // FILETIME counts in 100-nanosecond units.
    // FILETIME đếm từng 100 nano giây.
    dem(&nay).saturating_sub(dem(&tao)) as f64 / 10_000.0
}

/// Memory in use: (working set, private bytes), in bytes.
/// Bộ nhớ đang dùng: (working set, private bytes), tính bằng byte.
pub fn bo_nho() -> Option<(usize, usize)> {
    // SAFETY: the struct is all numbers so all-zero is valid; `cb` reports the exact size
    // of the extended struct we pass in.
    // SAFETY: cấu trúc toàn số nên để toàn 0 là hợp lệ; `cb` báo đúng kích
    // thước cấu trúc mở rộng mà ta truyền vào.
    unsafe {
        let mut dem: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        dem.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let ok = K32GetProcessMemoryInfo(GetCurrentProcess(), &mut dem as *mut _ as *mut PROCESS_MEMORY_COUNTERS, dem.cb);
        (ok != 0).then_some((dem.WorkingSetSize, dem.PrivateUsage))
    }
}

/// Handle of the foreground window (0 if none).
/// Tay nắm của cửa sổ đang ở tiền cảnh (0 nếu không có).
pub fn cua_so_tien_canh() -> isize {
    // SAFETY: the function takes no parameters.
    // SAFETY: hàm không nhận tham số.
    unsafe { GetForegroundWindow() as isize }
}

/// Describes the foreground window without revealing its content: whether it belongs
/// to this process, and the window class name (a technical name set by the program,
/// not the title).
/// Mô tả cửa sổ đang ở tiền cảnh mà không lộ nội dung của nó: có thuộc
/// tiến trình này không, và tên lớp cửa sổ (tên kỹ thuật do chương trình đặt,
/// không phải tiêu đề).
pub fn mo_ta_tien_canh() -> String {
    // SAFETY: the handle comes from GetForegroundWindow; the class name buffer has
    // exactly the declared size; the functions tolerate a stale handle.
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
    /// Recorded foreground-window samples during auto-run.
    /// Các lần ghi nhận cửa sổ tiền cảnh trong lúc tự chạy.
    static MAU_TIEN_CANH: std::cell::RefCell<Vec<isize>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Records the window in the foreground at this moment.
/// Ghi nhận cửa sổ đang ở tiền cảnh tại thời điểm này.
pub fn ghi_tien_canh() {
    MAU_TIEN_CANH.with(|m| m.borrow_mut().push(cua_so_tien_canh()));
}

/// Summarizes the samples as a letter string: one letter per distinct window
/// (A, B...), the app's own window is "X", no window is "-".
/// E.g. "AAAA" means the foreground never changed during the run.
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

/// Converts bytes to MB with one decimal, for printing.
/// Đổi byte sang MB với một số lẻ, để in.
pub fn mb(byte: usize) -> String {
    format!("{:.1}", byte as f64 / (1024.0 * 1024.0))
}
