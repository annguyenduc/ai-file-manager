//! Read/write an exact number of bytes on a pipe handle opened in OVERLAPPED mode, with a timeout.
//! Shared by the app side (client) and the background index side (server), so that one side
//! hanging does not make the other hang too.
//! Đọc, ghi đủ số byte trên một tay cầm ống mở kiểu OVERLAPPED, có hạn giờ.
//! Dùng chung cho bên ứng dụng (khách) và bên chỉ mục nền (chủ), để một bên
//! treo không làm bên kia treo theo.

use std::ffi::c_void;
use std::time::{Duration, Instant};

pub const ERROR_IO_PENDING: u32 = 997;
pub const ERROR_BROKEN_PIPE: u32 = 109;
pub const ERROR_TIMEOUT: u32 = 1460;
pub const WAIT_OBJECT_0: u32 = 0;

#[repr(C)]
pub struct Overlapped {
    pub internal: usize,
    pub internal_high: usize,
    pub offset: u32,
    pub offset_high: u32,
    pub h_event: isize,
}

#[link(name = "kernel32")]
extern "system" {
    pub fn ReadFile(h: isize, buf: *mut c_void, n: u32, doc: *mut u32, ov: *mut Overlapped) -> i32;
    pub fn WriteFile(h: isize, buf: *const c_void, n: u32, ghi: *mut u32, ov: *mut Overlapped) -> i32;
    pub fn GetOverlappedResult(h: isize, ov: *mut Overlapped, n: *mut u32, cho: i32) -> i32;
    pub fn WaitForSingleObject(h: isize, ms: u32) -> u32;
    pub fn CancelIoEx(h: isize, ov: *mut Overlapped) -> i32;
    pub fn CreateEventW(sa: *mut c_void, tay: i32, dau: i32, ten: *const u16) -> isize;
    fn CloseHandle(h: isize) -> i32;
    fn GetLastError() -> u32;
}

/// Self-closing event.
/// Sự kiện tự đóng.
pub struct SuKien(pub isize);

impl SuKien {
    pub fn moi() -> Result<SuKien, u32> {
        let h = unsafe { CreateEventW(std::ptr::null_mut(), 1, 0, std::ptr::null()) };
        if h == 0 {
            Err(unsafe { GetLastError() })
        } else {
            Ok(SuKien(h))
        }
    }
}

impl Drop for SuKien {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe { CloseHandle(self.0) };
        }
    }
}

/// Wait for an OVERLAPPED operation to finish within `con` milliseconds; cancel on timeout.
/// `bat_dau_ok` is the return value of ReadFile/WriteFile/ConnectNamedPipe.
/// Chờ một thao tác OVERLAPPED xong trong `con` mili giây; hết giờ thì huỷ.
/// `bat_dau_ok` là kết quả trả về của ReadFile/WriteFile/ConnectNamedPipe.
pub fn cho_xong(h: isize, ov: &mut Overlapped, bat_dau_ok: bool, con: Duration) -> Result<u32, u32> {
    if !bat_dau_ok {
        let e = unsafe { GetLastError() };
        if e != ERROR_IO_PENDING {
            return Err(e);
        }
        let ms = con.as_millis().min(u32::MAX as u128 - 1) as u32;
        if unsafe { WaitForSingleObject(ov.h_event, ms) } != WAIT_OBJECT_0 {
            unsafe { CancelIoEx(h, ov) };
            let mut n = 0u32;
            // Wait for the cancelled operation to truly finish before the buffer is freed.
            // Chờ thao tác bị huỷ thật sự kết thúc trước khi vùng đệm bị giải phóng.
            unsafe { GetOverlappedResult(h, ov, &mut n, 1) };
            return Err(ERROR_TIMEOUT);
        }
    }
    let mut n = 0u32;
    if unsafe { GetOverlappedResult(h, ov, &mut n, 0) } == 0 {
        return Err(unsafe { GetLastError() });
    }
    Ok(n)
}

fn ov_moi(ev: &SuKien) -> Overlapped {
    Overlapped { internal: 0, internal_high: 0, offset: 0, offset_high: 0, h_event: ev.0 }
}

/// Read exactly `dich.len()` bytes within the deadline `han`.
/// Đọc đủ `dich.len()` byte trong thời hạn `han`.
pub fn doc_du(h: isize, dich: &mut [u8], han: Duration) -> Result<(), u32> {
    let ev = SuKien::moi()?;
    let het = Instant::now() + han;
    let mut da = 0usize;
    while da < dich.len() {
        let con = het.saturating_duration_since(Instant::now());
        if con.is_zero() {
            return Err(ERROR_TIMEOUT);
        }
        let mut ov = ov_moi(&ev);
        let can = (dich.len() - da).min(1 << 20) as u32;
        let ok = unsafe { ReadFile(h, dich[da..].as_mut_ptr() as *mut c_void, can, std::ptr::null_mut(), &mut ov) } != 0;
        let n = cho_xong(h, &mut ov, ok, con)?;
        if n == 0 {
            return Err(ERROR_BROKEN_PIPE);
        }
        da += n as usize;
    }
    Ok(())
}

/// Write all of `nguon` within the deadline `han`.
/// Ghi đủ `nguon` trong thời hạn `han`.
pub fn ghi_du(h: isize, nguon: &[u8], han: Duration) -> Result<(), u32> {
    let ev = SuKien::moi()?;
    let het = Instant::now() + han;
    let mut da = 0usize;
    while da < nguon.len() {
        let con = het.saturating_duration_since(Instant::now());
        if con.is_zero() {
            return Err(ERROR_TIMEOUT);
        }
        let mut ov = ov_moi(&ev);
        let can = (nguon.len() - da).min(1 << 20) as u32;
        let ok = unsafe { WriteFile(h, nguon[da..].as_ptr() as *const c_void, can, std::ptr::null_mut(), &mut ov) } != 0;
        let n = cho_xong(h, &mut ov, ok, con)?;
        if n == 0 {
            return Err(ERROR_BROKEN_PIPE);
        }
        da += n as usize;
    }
    Ok(())
}
