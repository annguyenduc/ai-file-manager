//! NTFS USN change journal, read with normal rights
//! (FSCTL_READ_UNPRIVILEGED_USN_JOURNAL). Records have no file names (hidden for
//! normal rights), only file IDs and parent folder IDs: enough to know which folders
//! need re-listing. Taken from the phase-1 measurement code.
//! Nhật ký thay đổi USN của NTFS, đọc bằng quyền thường
//! (FSCTL_READ_UNPRIVILEGED_USN_JOURNAL). Bản ghi không có tên tệp (quyền
//! thường bị giấu tên), chỉ có mã tệp và mã thư mục cha: đủ để biết thư mục
//! nào cần liệt kê lại. Lấy lại từ mã đo pha 1.
//!
//! The drive is opened with SYNCHRONIZE | FILE_TRAVERSE: only to send query and read
//! journal requests; the drive's raw data cannot be read.
//! Ổ được mở ở mức SYNCHRONIZE | FILE_TRAVERSE: chỉ để gửi lệnh hỏi và đọc
//! nhật ký, không đọc được dữ liệu thô của ổ.

use std::collections::HashSet;
use std::ffi::c_void;

use crate::win::*;

/// Reasons that change the set of names in a folder: create, delete, rename (old, new),
/// hard link change, reparse point change.
/// Các lý do làm đổi tập tên trong một thư mục: tạo, xoá, đổi tên (cũ, mới),
/// đổi liên kết cứng, đổi điểm reparse.
pub const LY_DO_TEN: u32 = 0x0000_0100 | 0x0000_0200 | 0x0000_1000 | 0x0000_2000 | 0x0001_0000 | 0x0010_0000;

/// Các lý do làm đổi nội dung tệp tại chỗ: ghi đè, mở rộng, cắt ngắn.
pub const LY_DO_NOI_DUNG: u32 = 0x0000_0001 | 0x0000_0002 | 0x0000_0004;

pub struct NhatKy {
    pub tay: Tay,
    pub ma: u64,
    /// Position of the next record (to be written) at open time.
    /// Vị trí bản ghi kế tiếp (sẽ ghi) lúc mở.
    pub ke: i64,
}

/// Open the journal of the drive with letter `o` (e.g. "C:"). Errors return the Windows error code.
/// Mở nhật ký của ổ có ký tự `o` (ví dụ "C:"). Lỗi trả về mã lỗi Windows.
pub fn mo(o: &str) -> Result<NhatKy, u32> {
    let ten = w(&format!("\\\\.\\{o}"));
    let h = unsafe { CreateFileW(ten.as_ptr(), 0x0010_0020, 7, std::ptr::null_mut(), 3, 0, 0) };
    if h == INVALID_HANDLE {
        return Err(loi_cuoi());
    }
    let tay = Tay(h);
    let (ma, _dau, ke) = hoi(&tay)?;
    Ok(NhatKy { tay, ma, ke })
}

/// FSCTL_QUERY_USN_JOURNAL: (journal ID, oldest retained record position, next position).
/// FSCTL_QUERY_USN_JOURNAL: (mã nhật ký, vị trí bản ghi cũ nhất còn giữ, vị trí kế tiếp).
fn hoi(tay: &Tay) -> Result<(u64, i64, i64), u32> {
    let mut ra = [0u8; 80];
    let mut tra = 0u32;
    let ok = unsafe {
        DeviceIoControl(tay.0, 0x0009_00F4, std::ptr::null(), 0, ra.as_mut_ptr() as *mut c_void, ra.len() as u32, &mut tra, std::ptr::null_mut())
    };
    if ok == 0 || (tra as usize) < 56 {
        return Err(loi_cuoi());
    }
    Ok((u64_tai(&ra, 0), u64_tai(&ra, 8) as i64, u64_tai(&ra, 16) as i64))
}

fn goi_doc(h: isize, ma_nk: u64, tu: i64, dem: &mut [u8]) -> Result<usize, u32> {
    // READ_USN_JOURNAL_DATA_V0: StartUsn, ReasonMask, ReturnOnlyOnClose, Timeout, BytesToWaitFor, UsnJournalID
    let mut vao = [0u8; 40];
    vao[0..8].copy_from_slice(&tu.to_le_bytes());
    vao[8..12].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
    vao[32..40].copy_from_slice(&ma_nk.to_le_bytes());
    let mut tra = 0u32;
    let ok = unsafe {
        DeviceIoControl(h, 0x0009_03AB, vao.as_ptr() as *const c_void, 40, dem.as_mut_ptr() as *mut c_void, dem.len() as u32, &mut tra, std::ptr::null_mut())
    };
    if ok == 0 {
        Err(loi_cuoi())
    } else {
        Ok(tra as usize)
    }
}

/// (parent folder ID, reason) of a V2 or V3 record.
/// (mã thư mục cha, lý do) của một bản ghi V2 hoặc V3.
fn tach(r: &[u8]) -> Option<(u64, u32)> {
    if r.len() < 8 {
        return None;
    }
    match u16_tai(r, 4) {
        2 if r.len() >= 60 => Some((u64_tai(r, 16), u32_tai(r, 40))),
        3 if r.len() >= 76 => Some((u64_tai(r, 24), u32_tai(r, 56))),
        _ => None,
    }
}

/// Result of one journal read.
/// Kết quả một lần đọc nhật ký.
#[derive(Default)]
pub struct DocNhatKy {
    /// IDs of parent folders whose name set changed.
    /// Mã các thư mục cha có tập tên bị đổi.
    pub cha_doi: HashSet<u64>,
    /// Mã các thư mục cha có tệp thay đổi tên hoặc nội dung (dùng cho đồng bộ FTS5).
    pub cha_noi_dung: HashSet<u64>,
    pub so_ban_ghi: u64,
    /// Position to continue reading from next time.
    /// Vị trí đọc tiếp lần sau.
    pub ke: i64,
}

/// Read the journal from position `tu` to the end. `dem` is a buffer reused across calls.
/// An error (e.g. 1181 = position already purged from the journal) means track is lost.
/// Đọc nhật ký từ vị trí `tu` tới hết. `dem` là vùng đệm dùng lại giữa các lần.
/// Lỗi (ví dụ 1181 = vị trí đã bị xoá khỏi nhật ký) nghĩa là mất dấu.
pub fn doc(nk: &NhatKy, tu: i64, dem: &mut [u8]) -> Result<DocNhatKy, u32> {
    let mut kq = DocNhatKy { ke: tu, ..Default::default() };
    let mut usn = tu;
    loop {
        let tra = goi_doc(nk.tay.0, nk.ma, usn, dem)?;
        if tra < 8 {
            return Ok(kq);
        }
        let ke = i64::from_le_bytes(dem[0..8].try_into().unwrap());
        let mut b = &dem[8..tra];
        while b.len() >= 8 {
            let dai = u32_tai(b, 0) as usize;
            if dai < 8 || dai > b.len() {
                break;
            }
            if let Some((cha, ly_do)) = tach(&b[..dai]) {
                kq.so_ban_ghi += 1;
                if ly_do & LY_DO_TEN != 0 {
                    kq.cha_doi.insert(cha);
                    kq.cha_noi_dung.insert(cha);
                } else if ly_do & LY_DO_NOI_DUNG != 0 {
                    kq.cha_noi_dung.insert(cha);
                }
            }
            b = &b[dai..];
        }
        kq.ke = ke;
        if tra == 8 || ke == usn {
            return Ok(kq);
        }
        usn = ke;
    }
}
