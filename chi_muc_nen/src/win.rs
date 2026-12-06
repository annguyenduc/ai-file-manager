//! Thin layer over Windows APIs (declared by hand like the workspace's other crates).
//! Uses only READ operations on the drive: opening the drive for reading, querying and reading the USN journal, reading
//! MFT records. No drive write operations, no registry access.
//! Lớp mỏng gọi API Windows (khai báo tay như các crate khác của workspace).
//! Chỉ dùng lệnh ĐỌC trên ổ đĩa: mở ổ để đọc, hỏi và đọc nhật ký USN, đọc
//! bản ghi MFT. Không có lệnh ghi lên ổ, không đụng registry.
#![allow(clippy::upper_case_acronyms)]

use std::ffi::c_void;

pub type HANDLE = isize;
pub const INVALID: HANDLE = -1;

pub const GENERIC_READ: u32 = 0x8000_0000;
pub const SHARE_RW: u32 = 1 | 2;
pub const OPEN_EXISTING: u32 = 3;
pub const NO_BUF: u32 = 0x2000_0000;
pub const OVERLAPPED_FLAG: u32 = 0x4000_0000;

pub const FSCTL_QUERY_USN_JOURNAL: u32 = 0x0009_00F4;
pub const FSCTL_READ_USN_JOURNAL: u32 = 0x0009_00BB;
pub const FSCTL_ENUM_USN_DATA: u32 = 0x0009_00B3;
pub const FSCTL_GET_NTFS_FILE_RECORD: u32 = 0x0009_0068;
pub const FSCTL_GET_NTFS_VOLUME_DATA: u32 = 0x0009_0064;

pub const ERROR_HANDLE_EOF: u32 = 38;
pub const ERROR_ALREADY_EXISTS: u32 = 183;
pub const ERROR_JOURNAL_DELETE_IN_PROGRESS: u32 = 1178;
pub const ERROR_JOURNAL_NOT_ACTIVE: u32 = 1179;
pub const ERROR_JOURNAL_ENTRY_DELETED: u32 = 1181;

#[repr(C)]
pub struct Ov {
    pub internal: usize,
    pub internal_high: usize,
    pub off: u32,
    pub off_hi: u32,
    pub ev: HANDLE,
}

impl Ov {
    pub fn tai(o: u64, ev: HANDLE) -> Ov {
        Ov { internal: 0, internal_high: 0, off: o as u32, off_hi: (o >> 32) as u32, ev }
    }
}

#[repr(C)]
pub struct SystemTime16 {
    pub nam: u16,
    pub thang: u16,
    pub thu: u16,
    pub ngay: u16,
    pub gio: u16,
    pub phut: u16,
    pub giay: u16,
    pub ms: u16,
}

#[repr(C)]
#[derive(Default)]
pub struct BoNho {
    pub cb: u32,
    pub page_fault: u32,
    pub peak_ws: usize,
    pub ws: usize,
    pub quota_peak_paged: usize,
    pub quota_paged: usize,
    pub quota_peak_nonpaged: usize,
    pub quota_nonpaged: usize,
    pub pagefile: usize,
    pub peak_pagefile: usize,
}

#[link(name = "kernel32")]
extern "system" {
    pub fn CreateFileW(n: *const u16, acc: u32, share: u32, sa: *mut c_void, disp: u32, flags: u32, tpl: HANDLE) -> HANDLE;
    pub fn CloseHandle(h: HANDLE) -> i32;
    pub fn DeviceIoControl(h: HANDLE, code: u32, i: *const c_void, il: u32, o: *mut c_void, ol: u32, ret: *mut u32, ov: *mut c_void) -> i32;
    pub fn GetLastError() -> u32;
    pub fn ReadFile(h: HANDLE, b: *mut c_void, n: u32, r: *mut u32, ov: *mut Ov) -> i32;
    pub fn CreateEventW(sa: *mut c_void, manual: i32, init: i32, name: *const u16) -> HANDLE;
    pub fn GetOverlappedResult(h: HANDLE, ov: *mut Ov, n: *mut u32, wait: i32) -> i32;
    pub fn GetCurrentProcess() -> HANDLE;
    pub fn GetCurrentProcessId() -> u32;
    pub fn ProcessIdToSessionId(pid: u32, s: *mut u32) -> i32;
    pub fn GetProcessTimes(h: HANDLE, c: *mut u64, e: *mut u64, k: *mut u64, u: *mut u64) -> i32;
    pub fn GetSystemTimePreciseAsFileTime(ft: *mut u64);
    pub fn GetTickCount64() -> u64;
    pub fn QueryUnbiasedInterruptTime(t: *mut u64) -> i32;
    pub fn GetLocalTime(t: *mut SystemTime16);
    pub fn CreateMutexW(sa: *mut c_void, own: i32, name: *const u16) -> HANDLE;
    pub fn GetVolumeInformationW(goc: *const u16, ten: *mut u16, dai_ten: u32, so: *mut u32, dai_tp: *mut u32, co: *mut u32, he: *mut u16, dai_he: u32) -> i32;
    pub fn K32GetProcessMemoryInfo(p: HANDLE, b: *mut BoNho, cb: u32) -> i32;
    pub fn LocalFree(p: *mut c_void) -> *mut c_void;
    pub fn SetConsoleCtrlHandler(f: Option<unsafe extern "system" fn(u32) -> i32>, them: i32) -> i32;
    pub fn GetModuleHandleW(n: *const u16) -> HANDLE;
    pub fn CreateNamedPipeW(ten: *const u16, mo: u32, kieu: u32, toi_da: u32, ra: u32, vao: u32, cho: u32, sa: *mut c_void) -> HANDLE;
    pub fn ConnectNamedPipe(h: HANDLE, ov: *mut tim::ong_chi_muc::io::Overlapped) -> i32;
    pub fn DisconnectNamedPipe(h: HANDLE) -> i32;
    pub fn GetNamedPipeClientSessionId(h: HANDLE, s: *mut u32) -> i32;
    pub fn SetPriorityClass(h: HANDLE, c: u32) -> i32;
    pub fn FileTimeToLocalFileTime(ft: *const u64, lft: *mut u64) -> i32;
    pub fn FileTimeToSystemTime(ft: *const u64, st: *mut SystemTime16) -> i32;
    pub fn PrefetchVirtualMemory(p: HANDLE, n: usize, ds: *const VungNho, co: u32) -> i32;
}

/// WIN32_MEMORY_RANGE_ENTRY.
#[repr(C)]
pub struct VungNho {
    pub dia_chi: *mut c_void,
    pub so_byte: usize,
}

#[link(name = "secur32")]
extern "system" {
    pub fn LsaGetLogonSessionData(luid: *const u64, data: *mut *mut u8) -> i32;
    pub fn LsaFreeReturnBuffer(p: *mut c_void) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    pub fn OpenProcessToken(p: HANDLE, acc: u32, t: *mut HANDLE) -> i32;
    pub fn GetTokenInformation(t: HANDLE, c: u32, b: *mut c_void, l: u32, r: *mut u32) -> i32;
    pub fn ConvertStringSecurityDescriptorToSecurityDescriptorW(s: *const u16, rev: u32, sd: *mut *mut c_void, n: *mut u32) -> i32;
    pub fn ConvertSecurityDescriptorToStringSecurityDescriptorW(sd: *mut c_void, rev: u32, info: u32, s: *mut *mut u16, n: *mut u32) -> i32;
    pub fn SetKernelObjectSecurity(h: HANDLE, info: u32, sd: *mut c_void) -> i32;
    pub fn GetKernelObjectSecurity(h: HANDLE, info: u32, sd: *mut c_void, n: u32, can: *mut u32) -> i32;
}

pub fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn loi_cuoi() -> u32 {
    unsafe { GetLastError() }
}

pub fn u16a(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
pub fn u32a(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
pub fn u64a(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(b[o..o + 8].try_into().unwrap())
}

/// Self-closing handle.
/// Tay cầm tự đóng.
pub struct H(pub HANDLE);

impl Drop for H {
    fn drop(&mut self) {
        if self.0 != INVALID && self.0 != 0 {
            unsafe { CloseHandle(self.0) };
        }
    }
}

unsafe impl Send for H {}
unsafe impl Sync for H {}

/// Open drive `o` ("C:") for reading. `co` adds NO_BUF / OVERLAPPED_FLAG for raw reads.
/// Mở ổ `o` ("C:") để đọc. `co` thêm NO_BUF / OVERLAPPED_FLAG khi đọc thô.
pub fn mo_o(o: &str, co: u32) -> Result<H, u32> {
    let p = w(&format!("\\\\.\\{o}"));
    let h = unsafe { CreateFileW(p.as_ptr(), GENERIC_READ, SHARE_RW, std::ptr::null_mut(), OPEN_EXISTING, co, 0) };
    if h == INVALID {
        Err(loi_cuoi())
    } else {
        Ok(H(h))
    }
}

pub fn ioctl(h: &H, code: u32, inp: &[u8], out: &mut [u8]) -> Result<usize, u32> {
    let mut r = 0u32;
    let ok = unsafe {
        DeviceIoControl(h.0, code, inp.as_ptr() as *const c_void, inp.len() as u32, out.as_mut_ptr() as *mut c_void, out.len() as u32, &mut r, std::ptr::null_mut())
    };
    if ok == 0 {
        Err(loi_cuoi())
    } else {
        Ok(r as usize)
    }
}

/// 8-byte aligned buffer (for FSCTL calls).
/// Vùng đệm căn 8 byte (cho các lệnh FSCTL).
pub struct Dem(Vec<u64>);

impl Dem {
    pub fn moi(byte: usize) -> Dem {
        Dem(vec![0u64; byte.div_ceil(8)])
    }
    pub fn b(&mut self) -> &mut [u8] {
        let n = self.0.len() * 8;
        unsafe { std::slice::from_raw_parts_mut(self.0.as_mut_ptr() as *mut u8, n) }
    }
}

/// 4096-byte aligned buffer (NO_BUFFERING reads).
/// Vùng đệm căn 4096 byte (đọc NO_BUFFERING).
pub struct DemCan {
    pub p: *mut u8,
    pub n: usize,
}

unsafe impl Send for DemCan {}

impl DemCan {
    pub fn moi(n: usize) -> DemCan {
        let l = std::alloc::Layout::from_size_align(n.max(4096), 4096).unwrap();
        let p = unsafe { std::alloc::alloc_zeroed(l) };
        assert!(!p.is_null(), "hết bộ nhớ");
        DemCan { p, n: n.max(4096) }
    }
    pub fn s(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.p, self.n) }
    }
}

impl Drop for DemCan {
    fn drop(&mut self) {
        unsafe { std::alloc::dealloc(self.p, std::alloc::Layout::from_size_align(self.n, 4096).unwrap()) }
    }
}

/// Synchronously read `len` bytes at offset `off` (NO_BUFFERING handle, not OVERLAPPED).
/// Đọc đồng bộ `len` byte tại vị trí `off` (tay cầm NO_BUFFERING, không OVERLAPPED).
pub fn doc_tai(h: &H, off: u64, len: usize) -> Result<Vec<u8>, u32> {
    let a = off & !4095;
    let n = ((off - a) as usize + len + 4095) & !4095;
    let mut b = DemCan::moi(n);
    let mut ov = Ov::tai(a, 0);
    let mut r = 0u32;
    if unsafe { ReadFile(h.0, b.p as *mut c_void, n as u32, &mut r, &mut ov) } == 0 {
        return Err(loi_cuoi());
    }
    let s = (off - a) as usize;
    if (r as usize) < s + len {
        return Err(ERROR_HANDLE_EOF);
    }
    Ok(b.s()[s..s + len].to_vec())
}

/// Whether the process is running elevated.
/// Tiến trình có đang chạy quyền cao (đã nâng quyền) không.
pub fn quyen_cao() -> bool {
    let mut t: HANDLE = 0;
    if unsafe { OpenProcessToken(GetCurrentProcess(), 8, &mut t) } == 0 {
        return false;
    }
    let h = H(t);
    let mut e = 0u32;
    let mut r = 0u32;
    // TokenElevation = 20
    unsafe { GetTokenInformation(h.0, 20, &mut e as *mut u32 as *mut c_void, 4, &mut r) != 0 && e != 0 }
}

/// Logon time (FILETIME UTC) of the logon session tied to this process's
/// token (TokenStatistics.AuthenticationId -> LsaGetLogonSessionData).
/// Giờ đăng nhập (FILETIME UTC) của phiên đăng nhập gắn với token của tiến
/// trình này (TokenStatistics.AuthenticationId -> LsaGetLogonSessionData).
pub fn luc_dang_nhap() -> Option<u64> {
    let mut t: HANDLE = 0;
    if unsafe { OpenProcessToken(GetCurrentProcess(), 8, &mut t) } == 0 {
        return None;
    }
    let h = H(t);
    let mut tk = [0u64; 8]; // TOKEN_STATISTICS (56 byte)
    let mut r = 0u32;
    // TokenStatistics = 10; AuthenticationId (LUID) at bytes 8..16
    // TokenStatistics = 10; AuthenticationId (LUID) ở byte 8..16
    if unsafe { GetTokenInformation(h.0, 10, tk.as_mut_ptr() as *mut c_void, 64, &mut r) } == 0 {
        return None;
    }
    let luid = tk[1];
    let mut p: *mut u8 = std::ptr::null_mut();
    if unsafe { LsaGetLogonSessionData(&luid, &mut p) } != 0 || p.is_null() {
        return None;
    }
    // SECURITY_LOGON_SESSION_DATA (x64): Size u32 @0 ... LogonTime i64 @80
    let size = unsafe { std::ptr::read_unaligned(p as *const u32) } as usize;
    let kq = if size >= 88 { Some(unsafe { std::ptr::read_unaligned(p.add(80) as *const u64) }) } else { None };
    unsafe { LsaFreeReturnBuffer(p as *mut c_void) };
    kq.filter(|&v| v > 0)
}

pub fn gio_ft() -> u64 {
    let mut t = 0u64;
    unsafe { GetSystemTimePreciseAsFileTime(&mut t) };
    t
}

/// Creation time of this process (FILETIME).
/// Giờ tạo tiến trình này (FILETIME).
pub fn luc_tao_tien_trinh() -> u64 {
    let (mut c, mut e, mut k, mut u) = (0u64, 0u64, 0u64, 0u64);
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u) };
    c
}

/// CPU time (seconds) of the process.
/// Thời gian CPU (giây) của tiến trình.
pub fn cpu_giay() -> f64 {
    let (mut c, mut e, mut k, mut u) = (0u64, 0u64, 0u64, 0u64);
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u) };
    (k + u) as f64 / 1e7
}

/// (memory in use, peak, private) in MiB.
/// (bộ nhớ đang dùng, đỉnh, riêng) theo MiB.
pub fn bo_nho_mib() -> (f64, f64, f64) {
    let mut b = BoNho { cb: std::mem::size_of::<BoNho>() as u32, ..Default::default() };
    unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut b, b.cb) };
    let m = |x: usize| x as f64 / 1048576.0;
    (m(b.ws), m(b.peak_ws), m(b.pagefile))
}

pub fn phien_hien_tai() -> u32 {
    let mut s = u32::MAX;
    unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut s) };
    s
}

/// Serial number of the drive (changes when reformatted).
/// Số sê-ri của ổ (đổi khi định dạng lại).
pub fn so_seri(o: &str) -> u32 {
    let g = w(&format!("{o}\\"));
    let mut so = 0u32;
    unsafe { GetVolumeInformationW(g.as_ptr(), std::ptr::null_mut(), 0, &mut so, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), 0) };
    so
}

/// Machine time as "YYYY-MM-DD HH:MM:SS.mmm".
/// Giờ máy dạng "YYYY-MM-DD HH:MM:SS.mmm".
pub fn gio_dia_phuong() -> String {
    let mut t = SystemTime16 { nam: 0, thang: 0, thu: 0, ngay: 0, gio: 0, phut: 0, giay: 0, ms: 0 };
    unsafe { GetLocalTime(&mut t) };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}", t.nam, t.thang, t.ngay, t.gio, t.phut, t.giay, t.ms)
}

/// Machine time (local) of a UTC FILETIME, as "YYYY-MM-DD_HH:MM:SS.mmm".
/// Giờ máy (giờ địa phương) của một FILETIME UTC, dạng "YYYY-MM-DD_HH:MM:SS.mmm".
pub fn gio_cua_ft(ft: u64) -> String {
    let mut l = 0u64;
    let mut t = SystemTime16 { nam: 0, thang: 0, thu: 0, ngay: 0, gio: 0, phut: 0, giay: 0, ms: 0 };
    if ft == 0 || unsafe { FileTimeToLocalFileTime(&ft, &mut l) } == 0 || unsafe { FileTimeToSystemTime(&l, &mut t) } == 0 {
        return "khong_doc_duoc".into();
    }
    format!("{:04}-{:02}-{:02}_{:02}:{:02}:{:02}.{:03}", t.nam, t.thang, t.ngay, t.gio, t.phut, t.giay, t.ms)
}

/// Cumulative page fault count of the process.
/// Số lần lỗi trang (page fault) cộng dồn của tiến trình.
pub fn so_loi_trang() -> u64 {
    let mut b = BoNho { cb: std::mem::size_of::<BoNho>() as u32, ..Default::default() };
    unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut b, b.cb) };
    b.page_fault as u64
}

/// Ask Windows to prefetch memory ranges (large, parallel reads) instead of faulting
/// page by page while scanning. Only a hint; errors are ignored.
/// Nhờ Windows nạp trước các vùng nhớ (đọc lớn, song song) thay vì lỗi trang
/// từng trang khi quét. Chỉ là gợi ý; lỗi thì bỏ qua.
pub fn nap_truoc(vung: &[(*const u8, usize)]) -> bool {
    let ds: Vec<VungNho> = vung.iter().filter(|v| v.1 > 0).map(|&(p, n)| VungNho { dia_chi: p as *mut c_void, so_byte: n }).collect();
    if ds.is_empty() {
        return true;
    }
    unsafe { PrefetchVirtualMemory(GetCurrentProcess(), ds.len(), ds.as_ptr(), 0) != 0 }
}

/// Normalise a drive name: "c", "C:", "C:\" -> "C:". Accepts only a single letter.
/// Chuẩn hoá tên ổ: "c", "C:", "C:\" -> "C:". Chỉ nhận một chữ cái.
pub fn chuan_o(s: &str) -> Option<String> {
    let b = s.trim().trim_end_matches(['\\', '/']).as_bytes();
    if (b.len() == 1 || (b.len() == 2 && b[1] == b':')) && b[0].is_ascii_alphabetic() {
        Some(format!("{}:", (b[0] as char).to_ascii_uppercase()))
    } else {
        None
    }
}

#[cfg(test)]
mod kiem_thu {
    #[test]
    fn chuan_o() {
        assert_eq!(super::chuan_o("c").as_deref(), Some("C:"));
        assert_eq!(super::chuan_o("e:\\").as_deref(), Some("E:"));
        assert_eq!(super::chuan_o("C:\\x"), None);
        assert_eq!(super::chuan_o("\\\\.\\C:"), None);
        assert_eq!(super::chuan_o("1:"), None);
    }
}
