//! Thin layer calling Windows APIs (kernel32), declared by hand like the phase-1 measurement code.
//! Lớp mỏng gọi API của Windows (kernel32), khai báo tay như mã đo của pha 1.
//!
//! Only read operations: open folders for listing, open drives with SYNCHRONIZE |
//! FILE_TRAVERSE to query and read the USN journal with normal rights. Never opens a drive
//! for raw data, never reads the MFT.
//! Chỉ dùng các lệnh đọc: mở thư mục để liệt kê, mở ổ ở mức SYNCHRONIZE |
//! FILE_TRAVERSE để hỏi và đọc nhật ký USN bằng quyền thường. Không mở ổ để
//! đọc dữ liệu thô, không đọc MFT.

use std::ffi::c_void;

pub const INVALID_HANDLE: isize = -1;
pub const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
pub const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
/// The "name surrogate" bit of a reparse tag: junction, symlink. When seen, record the name
/// but do not go inside.
/// Bit "name surrogate" của thẻ reparse: junction, symlink. Gặp thì ghi tên
/// nhưng không đi vào trong.
pub const THE_BI_DANH: u32 = 0x2000_0000;
pub const ERROR_NO_MORE_FILES: u32 = 18;
pub const FIND_EX_INFO_BASIC: u32 = 1;
pub const FIND_FIRST_EX_LARGE_FETCH: u32 = 2;

#[repr(C)]
pub struct FindData {
    pub attrs: u32,
    pub ft: [u32; 6],
    pub size_hi: u32,
    pub size_lo: u32,
    pub reserved0: u32, // reparse tag when attrs has FILE_ATTRIBUTE_REPARSE_POINT / thẻ reparse khi attrs có FILE_ATTRIBUTE_REPARSE_POINT
    pub reserved1: u32,
    pub name: [u16; 260],
    pub alt: [u16; 14],
}

#[repr(C)]
pub struct MoTaMaTep {
    pub kich: u32,
    pub loai: u32, // 0 = FileIdType
    pub ma: i64,
    pub dem: u64,
}

#[link(name = "kernel32")]
extern "system" {
    pub fn CreateFileW(
        ten: *const u16,
        access: u32,
        share: u32,
        sec: *mut c_void,
        disp: u32,
        flags: u32,
        mau: isize,
    ) -> isize;
    pub fn CloseHandle(h: isize) -> i32;
    pub fn GetLastError() -> u32;
    pub fn DeviceIoControl(
        h: isize,
        ma: u32,
        vao: *const c_void,
        dai_vao: u32,
        ra: *mut c_void,
        dai_ra: u32,
        tra: *mut u32,
        ov: *mut c_void,
    ) -> i32;
    pub fn GetFileInformationByHandleEx(h: isize, lop: u32, dem: *mut c_void, kich: u32) -> i32;
    pub fn GetFileInformationByHandle(h: isize, tt: *mut [u32; 13]) -> i32;
    pub fn OpenFileById(
        goi_y: isize,
        ma: *const MoTaMaTep,
        access: u32,
        share: u32,
        sec: *mut c_void,
        flags: u32,
    ) -> isize;
    pub fn FindFirstFileExW(
        name: *const u16,
        info_level: u32,
        data: *mut FindData,
        search_op: u32,
        filter: *mut c_void,
        flags: u32,
    ) -> isize;
    pub fn FindNextFileW(h: isize, data: *mut FindData) -> i32;
    pub fn FindClose(h: isize) -> i32;
    pub fn GetLogicalDrives() -> u32;
    pub fn GetDriveTypeW(goc: *const u16) -> u32;
    pub fn GetVolumeInformationW(
        goc: *const u16,
        ten: *mut u16,
        dai_ten: u32,
        so: *mut u32,
        dai_tp: *mut u32,
        co: *mut u32,
        he: *mut u16,
        dai_he: u32,
    ) -> i32;
}

/// Handle that closes itself when it goes out of scope.
/// Tay cầm tự đóng khi ra khỏi tầm.
pub struct Tay(pub isize);

impl Tay {
    pub fn hop_le(&self) -> bool {
        self.0 != INVALID_HANDLE && self.0 != 0
    }
}

impl Drop for Tay {
    fn drop(&mut self) {
        if self.hop_le() {
            unsafe { CloseHandle(self.0) };
        }
    }
}

// Windows kernel handle usable from other threads.
// Tay cầm nhân Windows dùng được từ luồng khác.
unsafe impl Send for Tay {}
unsafe impl Sync for Tay {}

pub fn loi_cuoi() -> u32 {
    unsafe { GetLastError() }
}

/// Rust string to 0-terminated UTF-16.
/// Chuỗi Rust sang UTF-16 kết thúc bằng 0.
pub fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn u16_tai(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
pub fn u32_tai(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}
pub fn u64_tai(b: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(b[i..i + 8].try_into().unwrap())
}

/// Open a folder for listing (FILE_LIST_DIRECTORY | SYNCHRONIZE), not following
/// reparse points. `duong_w` is UTF-16 WITHOUT a trailing 0 and without a trailing `\`.
/// Mở một thư mục để liệt kê (FILE_LIST_DIRECTORY | SYNCHRONIZE), không đi
/// theo điểm reparse. `duong_w` là UTF-16 KHÔNG có số 0 cuối, không có `\` cuối.
pub fn mo_thu_muc(duong_w: &[u16]) -> Result<Tay, u32> {
    let mut p: Vec<u16> = Vec::with_capacity(duong_w.len() + 2);
    p.extend_from_slice(duong_w);
    p.extend_from_slice(&[b'\\' as u16, 0]);
    // FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT; share read/write/delete
    // FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT; chia sẻ đọc/ghi/xoá
    let h = unsafe { CreateFileW(p.as_ptr(), 0x0010_0001, 7, std::ptr::null_mut(), 3, 0x0220_0000, 0) };
    if h == INVALID_HANDLE {
        Err(loi_cuoi())
    } else {
        Ok(Tay(h))
    }
}

/// File ID (FRN) of a folder by path; 0 if the query fails.
/// Mã tệp (FRN) của một thư mục theo đường dẫn; 0 nếu không hỏi được.
pub fn ma_tep_cua_duong(duong_w: &[u16]) -> u64 {
    let mut p: Vec<u16> = duong_w.to_vec();
    p.extend_from_slice(&[b'\\' as u16, 0]);
    // FILE_READ_ATTRIBUTES
    let h = unsafe { CreateFileW(p.as_ptr(), 0x80, 7, std::ptr::null_mut(), 3, 0x0220_0000, 0) };
    if h == INVALID_HANDLE {
        return 0;
    }
    let tay = Tay(h);
    let mut tt = [0u32; 13];
    let ok = unsafe { GetFileInformationByHandle(tay.0, &mut tt) };
    if ok == 0 {
        0
    } else {
        ((tt[11] as u64) << 32) | tt[12] as u64
    }
}

/// Append a UTF-16 name to the UTF-8 name block, terminated by a 0 byte.
/// Thêm tên UTF-16 vào khối tên dạng UTF-8, kết thúc bằng byte 0.
pub fn them_ten(dich: &mut Vec<u8>, ten: &[u16]) {
    let mut buf = [0u8; 4];
    for c in char::decode_utf16(ten.iter().copied()) {
        let c = c.unwrap_or(char::REPLACEMENT_CHARACTER);
        if (c as u32) < 0x80 {
            dich.push(c as u8);
        } else {
            dich.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
        }
    }
    dich.push(0);
}
