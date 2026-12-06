//! Query the background index process (`quanlytep_chimuc.exe`, run elevated by a logon
//! task) over a named pipe. This side runs with normal rights.
//! Hỏi tiến trình chỉ mục nền (`quanlytep_chimuc.exe`, chạy quyền cao bằng tác
//! vụ lúc đăng nhập) qua ống có tên. Bên này chạy quyền thường.
//!
//! - Background index absent (not registered, uninstalled, not running): the pipe does not exist,
//!   the function fails immediately (a few microseconds), and the caller uses the existing normal-rights index.
//! - Connects at the "anonymous" impersonation level (SECURITY_SQOS_PRESENT, SecurityAnonymous):
//!   the other side cannot impersonate the user's account, even if a rogue
//!   process grabs the pipe name.
//! - Every read and write has a timeout: if the other side hangs, `HetGio` is reported.
//! - Only talks to a pipe created by a process in the SAME logon session
//!   (GetNamedPipeServerSessionId): another user (other session) or a service
//!   (session 0) grabbing the pipe name first still receives no queries.
//! - Chỉ mục nền vắng mặt (chưa đăng ký, đã gỡ, chưa chạy): ống không có, hàm
//!   trả lỗi ngay (vài micro giây), người gọi dùng chỉ mục quyền thường sẵn có.
//! - Kết nối ở mức mạo danh "ẩn danh" (SECURITY_SQOS_PRESENT, SecurityAnonymous):
//!   bên kia không mạo danh được tài khoản của người dùng, kể cả khi một tiến
//!   trình lạ giành tên ống.
//! - Mọi thao tác đọc, ghi có hạn giờ: bên kia treo thì báo `HetGio`.
//! - Chỉ nói chuyện với ống do một tiến trình CÙNG PHIÊN đăng nhập tạo ra
//!   (GetNamedPipeServerSessionId): người dùng khác (phiên khác) hay dịch vụ
//!   (phiên 0) có giành tên ống trước cũng không nhận được truy vấn.
//!
//! Used by the UI in `giao_dien/src/tim_ca_may.rs` (the "Whole computer" search box, drive C: part),
//! always on a background thread.
//! Giao diện dùng ở `giao_dien/src/tim_ca_may.rs` (ô tìm "Cả máy", phần ổ C:),
//! luôn ở luồng nền.

pub mod giao_thuc;
pub mod io;

use std::ffi::c_void;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::cau_hinh::{KetQuaTim, MucTimThay};
use giao_thuc::{Ma, YeuCau, DAI_DAU};

/// Pipe name prefix; the full name adds the user's SID.
/// Tiền tố tên ống; tên đầy đủ có thêm SID của người dùng.
pub const TIEN_TO_ONG: &str = r"\\.\pipe\QuanLyTep.ChiMuc.";

const GENERIC_READ: u32 = 0x8000_0000;
const FILE_WRITE_DATA: u32 = 0x0002;
const OPEN_EXISTING: u32 = 3;
const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;
/// SECURITY_SQOS_PRESENT | SECURITY_ANONYMOUS.
const SQOS_AN_DANH: u32 = 0x0010_0000;
const ERROR_FILE_NOT_FOUND: u32 = 2;
const ERROR_PIPE_BUSY: u32 = 231;

#[link(name = "kernel32")]
extern "system" {
    fn WaitNamedPipeW(ten: *const u16, ms: u32) -> i32;
    fn GetCurrentProcess() -> isize;
    fn GetCurrentProcessId() -> u32;
    fn ProcessIdToSessionId(pid: u32, phien: *mut u32) -> i32;
    fn GetNamedPipeServerSessionId(h: isize, phien: *mut u32) -> i32;
    fn LocalFree(p: *mut c_void) -> *mut c_void;
}

#[link(name = "advapi32")]
extern "system" {
    fn OpenProcessToken(p: isize, quyen: u32, tay: *mut isize) -> i32;
    fn GetTokenInformation(t: isize, lop: u32, b: *mut c_void, dai: u32, tra: *mut u32) -> i32;
    fn ConvertSidToStringSidW(sid: *mut c_void, chuoi: *mut *mut u16) -> i32;
}

/// Errors when querying the background index.
/// Lỗi khi hỏi chỉ mục nền.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoiKhach {
    /// No pipe: the background index is not running.
    /// Không có ống: chỉ mục nền không chạy.
    KhongCoChiMucNen,
    /// Pipe busy for too long.
    /// Ống bận quá lâu.
    Ban,
    HetGio,
    /// Invalid pipe name suffix.
    /// Hậu tố tên ống không hợp lệ.
    TenSai,
    GiaoThuc(giao_thuc::LoiGiaoThuc),
    /// The background index returned a code other than `Duoc`.
    /// Chỉ mục nền trả mã khác `Duoc`.
    TraLoi(Ma),
    /// Pipe created by a process in another logon session: not trusted, nothing sent.
    /// Ống do tiến trình ở phiên đăng nhập khác tạo: không tin, không gửi gì.
    KhacPhien,
    Win(u32),
}

/// SID of the user running this process, as a string "S-1-5-21-...".
/// SID của người dùng đang chạy tiến trình này, dạng chuỗi "S-1-5-21-...".
pub fn sid_nguoi_dung() -> Option<String> {
    let mut t: isize = 0;
    // TOKEN_QUERY = 8
    if unsafe { OpenProcessToken(GetCurrentProcess(), 8, &mut t) } == 0 {
        return None;
    }
    let tay = crate::win::Tay(t);
    let mut b = vec![0u64; 64]; // 512 bytes, 8-aligned / 512 byte, căn 8
    let mut tra = 0u32;
    // TokenUser = 1
    if unsafe { GetTokenInformation(tay.0, 1, b.as_mut_ptr() as *mut c_void, 512, &mut tra) } == 0 {
        return None;
    }
    let sid = b[0] as usize as *mut c_void; // TOKEN_USER { SID_AND_ATTRIBUTES { Sid, Attributes } }
    let mut p: *mut u16 = std::ptr::null_mut();
    if unsafe { ConvertSidToStringSidW(sid, &mut p) } == 0 || p.is_null() {
        return None;
    }
    let mut n = 0usize;
    while n < 256 && unsafe { *p.add(n) } != 0 {
        n += 1;
    }
    let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, n) });
    unsafe { LocalFree(p as *mut c_void) };
    Some(s)
}

/// Valid suffix: 1..=32 characters of letters, digits, `_`, `-` (for test runs).
/// Hậu tố hợp lệ: 1..=32 ký tự chữ, số, `_`, `-` (dùng cho lần chạy thử).
pub fn hau_to_hop_le(h: &str) -> bool {
    !h.is_empty() && h.len() <= 32 && h.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Pipe name for the current user; `hau_to` is for test runs (does not touch the real pipe).
/// Tên ống của người dùng hiện tại; `hau_to` cho lần chạy thử (không đụng ống thật).
pub fn ten_ong(hau_to: Option<&str>) -> Result<String, LoiKhach> {
    let sid = sid_nguoi_dung().ok_or(LoiKhach::Win(0))?;
    let mut s = format!("{TIEN_TO_ONG}{sid}");
    if let Some(h) = hau_to {
        if !hau_to_hop_le(h) {
            return Err(LoiKhach::TenSai);
        }
        s.push('.');
        s.push_str(h);
    }
    Ok(s)
}

fn mo_ong(ten: &str) -> Result<crate::win::Tay, LoiKhach> {
    let w = crate::win::w(ten);
    for lan in 0..2 {
        let h = unsafe {
            crate::win::CreateFileW(w.as_ptr(), GENERIC_READ | FILE_WRITE_DATA, 0, std::ptr::null_mut(), OPEN_EXISTING, FILE_FLAG_OVERLAPPED | SQOS_AN_DANH, 0)
        };
        if h != crate::win::INVALID_HANDLE {
            let tay = crate::win::Tay(h);
            let mut cua_toi = u32::MAX;
            let mut cua_ong = u32::MAX - 1;
            let ok = unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut cua_toi) != 0 && GetNamedPipeServerSessionId(tay.0, &mut cua_ong) != 0 };
            if !ok || cua_toi != cua_ong {
                return Err(LoiKhach::KhacPhien);
            }
            return Ok(tay);
        }
        match crate::win::loi_cuoi() {
            ERROR_FILE_NOT_FOUND => return Err(LoiKhach::KhongCoChiMucNen),
            ERROR_PIPE_BUSY if lan == 0 => {
                unsafe { WaitNamedPipeW(w.as_ptr(), 1000) };
            }
            ERROR_PIPE_BUSY => return Err(LoiKhach::Ban),
            e => return Err(LoiKhach::Win(e)),
        }
    }
    Err(LoiKhach::Ban)
}

fn loi_io(e: u32) -> LoiKhach {
    if e == io::ERROR_TIMEOUT {
        LoiKhach::HetGio
    } else {
        LoiKhach::Win(e)
    }
}

/// Send one request and receive the reply body (code `Duoc`). `cho` is the reply timeout.
/// Gửi một yêu cầu và nhận thân trả lời (mã `Duoc`). `cho` là thời hạn chờ trả lời.
pub fn hoi(y: &YeuCau, hau_to: Option<&str>, cho: Duration) -> Result<Vec<u8>, LoiKhach> {
    let khung = giao_thuc::ma_hoa_yeu_cau(y).map_err(LoiKhach::GiaoThuc)?;
    let tay = mo_ong(&ten_ong(hau_to)?)?;
    io::ghi_du(tay.0, &khung, Duration::from_secs(2)).map_err(loi_io)?;
    let mut d = [0u8; DAI_DAU];
    io::doc_du(tay.0, &mut d, cho).map_err(loi_io)?;
    let (ma, dai) = giao_thuc::doc_dau_tra_loi(&d).map_err(LoiKhach::GiaoThuc)?;
    let mut than = vec![0u8; dai as usize];
    io::doc_du(tay.0, &mut than, Duration::from_secs(10)).map_err(loi_io)?;
    if ma != Ma::Duoc {
        return Err(LoiKhach::TraLoi(ma));
    }
    Ok(than)
}

/// Search via the background index, with detailed errors.
/// Tìm qua chỉ mục nền, báo lỗi chi tiết.
pub fn tim_chi_tiet(truy_van: &str, gioi_han: usize, hau_to: Option<&str>) -> Result<KetQuaTim, LoiKhach> {
    let bat_dau = Instant::now();
    let y = YeuCau::Tim { truy_van: truy_van.to_string(), gioi_han: gioi_han.min(u32::MAX as usize) as u32 };
    let than = hoi(&y, hau_to, Duration::from_secs(3))?;
    let (tong, ds) = giao_thuc::doc_ket_qua_tim(&than).map_err(LoiKhach::GiaoThuc)?;
    Ok(KetQuaTim {
        muc: ds.into_iter().map(|(d, la_thu_muc)| MucTimThay { duong_dan: PathBuf::from(d), la_thu_muc }).collect(),
        tong_so: tong as usize,
        thoi_gian: bat_dau.elapsed(),
    })
}

/// Search in `thu_muc` and all subfolders via the background index, with detailed errors.
/// Older background index builds (without this command) reply `TraLoi(Ma::YeuCauSai)`; overly
/// long folders are blocked right here (`GiaoThuc(QuaDai)`), nothing is sent.
/// Tìm trong `thu_muc` và mọi thư mục con qua chỉ mục nền, báo lỗi chi tiết.
/// Bản chỉ mục nền cũ (chưa có lệnh này) trả `TraLoi(Ma::YeuCauSai)`; thư mục
/// quá dài bị chặn ngay ở đây (`GiaoThuc(QuaDai)`), không gửi gì.
pub fn tim_trong_chi_tiet(truy_van: &str, gioi_han: usize, thu_muc: &str, hau_to: Option<&str>) -> Result<KetQuaTim, LoiKhach> {
    let bat_dau = Instant::now();
    let y = YeuCau::TimTrong {
        truy_van: truy_van.to_string(),
        gioi_han: gioi_han.min(u32::MAX as usize) as u32,
        thu_muc: thu_muc.to_string(),
    };
    // Encode first so an overly long folder does not cost a pipe open.
    // Mã hoá trước để thư mục quá dài không tốn một lần mở ống.
    giao_thuc::ma_hoa_yeu_cau(&y).map_err(LoiKhach::GiaoThuc)?;
    let than = hoi(&y, hau_to, Duration::from_secs(3))?;
    let (tong, ds) = giao_thuc::doc_ket_qua_tim(&than).map_err(LoiKhach::GiaoThuc)?;
    Ok(KetQuaTim {
        muc: ds.into_iter().map(|(d, la_thu_muc)| MucTimThay { duong_dan: PathBuf::from(d), la_thu_muc }).collect(),
        tong_so: tong as usize,
        thoi_gian: bat_dau.elapsed(),
    })
}

/// Search via the background index. `None` when the background index is absent, busy, not ready
/// or replies wrongly: the caller falls back to the normal-rights index (`ChiMuc::tim`).
/// Tìm qua chỉ mục nền. `None` khi chỉ mục nền vắng mặt, bận, chưa sẵn sàng
/// hay trả lời sai: người gọi quay về chỉ mục quyền thường (`ChiMuc::tim`).
pub fn tim_qua_chi_muc_nen(truy_van: &str, gioi_han: usize) -> Option<KetQuaTim> {
    tim_chi_tiet(truy_van, gioi_han, None).ok()
}

/// Background index status ("key=value" text, no file names).
/// Trạng thái chỉ mục nền (văn bản "khoá=giá trị", không có tên tệp).
pub fn trang_thai(hau_to: Option<&str>) -> Result<String, LoiKhach> {
    let than = hoi(&YeuCau::TrangThai, hau_to, Duration::from_secs(3))?;
    Ok(String::from_utf8_lossy(&than).into_owned())
}

/// Ask the background index to cross-check against a freshly taken ENUM snapshot (counts only).
/// May take a few tens of seconds on large drives.
/// Xin chỉ mục nền đối chiếu với một lần ENUM mới chụp (chỉ số đếm). Có thể
/// mất vài chục giây trên ổ lớn.
pub fn so_khop(hau_to: Option<&str>) -> Result<String, LoiKhach> {
    let than = hoi(&YeuCau::SoKhop, hau_to, Duration::from_secs(300))?;
    Ok(String::from_utf8_lossy(&than).into_owned())
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn vang_mat_thi_bao_ngay() {
        let t = Instant::now();
        let r = tim_chi_tiet("abc", 10, Some("khong_ton_tai_kiem_thu"));
        assert_eq!(r.unwrap_err(), LoiKhach::KhongCoChiMucNen);
        assert!(t.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn hau_to() {
        assert!(hau_to_hop_le("thu_e-1"));
        assert!(!hau_to_hop_le(""));
        assert!(!hau_to_hop_le("a\\b"));
        assert!(!hau_to_hop_le("a.b"));
        assert!(!hau_to_hop_le(&"a".repeat(33)));
        assert_eq!(ten_ong(Some("..\\x")).unwrap_err(), LoiKhach::TenSai);
        let t = ten_ong(Some("thu")).unwrap();
        assert!(t.starts_with(TIEN_TO_ONG) && t.ends_with(".thu") && t.contains("S-1-"));
    }
}
