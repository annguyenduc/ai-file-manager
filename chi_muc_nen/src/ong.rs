//! Named pipe through which the non-elevated app queries the elevated index. READ-ONLY.
//! Ống có tên để ứng dụng quyền thường hỏi chỉ mục quyền cao. CHỈ ĐỌC.
//!
//! Security:
//! - The pipe name contains the user's SID: `\\.\pipe\QuanLyTep.ChiMuc.<SID>`.
//! - The DACL is protected (not inherited) and contains only:
//!   deny all access to NETWORK (NU); grant exactly the user's SID
//!   FILE_GENERIC_READ | FILE_WRITE_DATA (0x12008B): enough to connect, send requests
//!   and read replies; NO FILE_CREATE_PIPE_INSTANCE (cannot create fake pipe
//!   instances), no WRITE_DAC, no WRITE_OWNER. There is no ACE for
//!   Administrators, Everyone, ALL APPLICATION PACKAGES or other users.
//! - Medium integrity label, NO_WRITE_UP: Low-level (sandboxed) processes of the same
//!   user cannot write to the pipe, i.e. cannot send requests.
//! - PIPE_REJECT_REMOTE_CLIENTS; FILE_FLAG_FIRST_PIPE_INSTANCE (if someone
//!   squatted the name first, do not run, log the error in the run log).
//! - The client must be in the same logon session (GetNamedPipeClientSessionId).
//! - During creation, the user's SID temporarily also has the create-instance right (0x4) so this
//!   process itself can create all `SO_PHIEN_BAN` instances; right after that the DACL is tightened
//!   to 0x12008B. Requests are limited to four read commands (see `tim::ong_chi_muc::giao_thuc`),
//!   lengths are checked before allocating, reads and writes all have timeouts.
//! An ninh:
//! - Tên ống chứa SID người dùng: `\\.\pipe\QuanLyTep.ChiMuc.<SID>`.
//! - DACL được bảo vệ (không kế thừa), chỉ có:
//!   từ chối mọi quyền cho NETWORK (NU); cho đúng SID người dùng quyền
//!   FILE_GENERIC_READ | FILE_WRITE_DATA (0x12008B): đủ để kết nối, gửi yêu cầu
//!   và đọc trả lời; KHÔNG có FILE_CREATE_PIPE_INSTANCE (không tạo được phiên
//!   bản ống giả), không WRITE_DAC, không WRITE_OWNER. Không có ACE nào cho
//!   Administrators, Everyone, ALL APPLICATION PACKAGES hay người dùng khác.
//! - Nhãn toàn vẹn Medium, NO_WRITE_UP: tiến trình mức Low (hộp cát) của cùng
//!   người dùng không ghi được vào ống, tức là không gửi được yêu cầu.
//! - PIPE_REJECT_REMOTE_CLIENTS; FILE_FLAG_FIRST_PIPE_INSTANCE (nếu có kẻ
//!   chiếm tên trước thì không chạy, ghi lỗi vào nhật ký chạy).
//! - Khách phải ở cùng phiên đăng nhập (GetNamedPipeClientSessionId).
//! - Lúc tạo, SID người dùng tạm có thêm quyền tạo phiên bản (0x4) để chính
//!   tiến trình này tạo đủ `SO_PHIEN_BAN` phiên bản; ngay sau đó DACL bị siết
//!   về 0x12008B. Mọi yêu cầu chỉ có bốn lệnh đọc (xem `tim::ong_chi_muc::giao_thuc`),
//!   độ dài được kiểm trước khi cấp phát, đọc ghi đều có hạn giờ.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tim::ong_chi_muc::giao_thuc::{self, Ma, YeuCau, DAI_DAU};
use tim::ong_chi_muc::io::{self as oio, Overlapped, SuKien};

use crate::win::*;

pub const SO_PHIEN_BAN: u32 = 4;
const PIPE_ACCESS_DUPLEX: u32 = 3;
const FILE_FLAG_FIRST_PIPE_INSTANCE: u32 = 0x0008_0000;
const WRITE_DAC: u32 = 0x0004_0000;
const PIPE_REJECT_REMOTE_CLIENTS: u32 = 8;
const ERROR_PIPE_CONNECTED: u32 = 535;
const DACL_SECURITY_INFORMATION: u32 = 4;
const LABEL_SECURITY_INFORMATION: u32 = 0x10;
const PROTECTED_DACL_SECURITY_INFORMATION: u32 = 0x8000_0000;

/// The user's final access rights on the pipe.
/// Quyền cuối cùng của người dùng trên ống.
pub const QUYEN_KHACH: u32 = 0x0012_008B;
/// Temporary rights while creating instances: FILE_GENERIC_READ | FILE_GENERIC_WRITE
/// (including FILE_CREATE_PIPE_INSTANCE), because each later instance is opened duplex.
/// Quyền tạm lúc tạo phiên bản: FILE_GENERIC_READ | FILE_GENERIC_WRITE
/// (gồm FILE_CREATE_PIPE_INSTANCE), vì mỗi phiên bản sau được mở hai chiều.
const QUYEN_LUC_TAO: u32 = 0x0012_019F;

/// SDDL of the pipe. `luc_tao` = the instance-creation phase.
/// SDDL của ống. `luc_tao` = giai đoạn tạo phiên bản.
pub fn sddl(sid: &str, luc_tao: bool) -> String {
    let q = if luc_tao { QUYEN_LUC_TAO } else { QUYEN_KHACH };
    format!("D:P(D;;FA;;;NU)(A;;0x{q:x};;;{sid})S:(ML;;NW;;;ME)")
}

/// Only accept SIDs of the form "S-1-..." made of digits and dashes, so nothing can be injected into the SDDL.
/// Chỉ nhận SID dạng "S-1-..." gồm số và gạch, để không chèn được gì vào SDDL.
pub fn sid_hop_le(sid: &str) -> bool {
    sid.starts_with("S-1-") && sid.len() <= 184 && sid[2..].bytes().all(|b| b.is_ascii_digit() || b == b'-')
}

/// Security descriptor built from SDDL (freed with LocalFree on drop).
/// Mô tả an ninh dựng từ SDDL (giải phóng bằng LocalFree khi bỏ).
pub struct MoTaAnNinh(pub *mut c_void);

impl MoTaAnNinh {
    pub fn tu_sddl(s: &str) -> Result<MoTaAnNinh, u32> {
        let w = w(s);
        let mut p: *mut c_void = std::ptr::null_mut();
        if unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(w.as_ptr(), 1, &mut p, std::ptr::null_mut()) } == 0 {
            return Err(loi_cuoi());
        }
        Ok(MoTaAnNinh(p))
    }
}

impl Drop for MoTaAnNinh {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { LocalFree(self.0) };
        }
    }
}

#[repr(C)]
struct SecAttr {
    n: u32,
    sd: *mut c_void,
    ke_thua: i32,
}

/// Read the DACL and label of a handle as SDDL; the user's SID is replaced by `<SID_NGUOI_DUNG>`.
/// Đọc DACL và nhãn của một tay cầm, dạng SDDL; SID người dùng thay bằng `<SID_NGUOI_DUNG>`.
pub fn sddl_cua_tay(h: HANDLE, sid: &str) -> Result<String, u32> {
    let mut can = 0u32;
    let info = DACL_SECURITY_INFORMATION | LABEL_SECURITY_INFORMATION;
    unsafe { GetKernelObjectSecurity(h, info, std::ptr::null_mut(), 0, &mut can) };
    if can == 0 || can > 65536 {
        return Err(loi_cuoi());
    }
    let mut b = vec![0u64; (can as usize).div_ceil(8)];
    if unsafe { GetKernelObjectSecurity(h, info, b.as_mut_ptr() as *mut c_void, can, &mut can) } == 0 {
        return Err(loi_cuoi());
    }
    let mut p: *mut u16 = std::ptr::null_mut();
    if unsafe { ConvertSecurityDescriptorToStringSecurityDescriptorW(b.as_mut_ptr() as *mut c_void, 1, info, &mut p, std::ptr::null_mut()) } == 0 {
        return Err(loi_cuoi());
    }
    let mut n = 0usize;
    while n < 8192 && unsafe { *p.add(n) } != 0 {
        n += 1;
    }
    let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, n) });
    unsafe { LocalFree(p as *mut c_void) };
    Ok(if sid.is_empty() { s } else { s.replace(sid, "<SID_NGUOI_DUNG>") })
}

/// The side answering requests (read-only).
/// Bên trả lời các yêu cầu (chỉ đọc).
pub trait XuLy: Send + Sync {
    fn tra_loi(&self, y: YeuCau) -> (Ma, Vec<u8>);
    /// Called as soon as a same-session client connects, before reading the request.
    /// Gọi ngay khi một khách đúng phiên vừa kết nối, trước khi đọc yêu cầu.
    fn khi_ket_noi(&self) {}
}

/// Pipe server counters (for the status command).
/// Số đếm của máy chủ ống (cho lệnh trạng thái).
#[derive(Default)]
pub struct DemOng {
    pub ket_noi: AtomicU64,
    pub yeu_cau: AtomicU64,
    pub tu_choi_phien: AtomicU64,
    pub yeu_cau_sai: AtomicU64,
}

/// The created pipe instances, DACL already tightened.
/// Các phiên bản ống đã tạo, DACL đã siết.
pub struct Ong {
    pub cac_tay: Vec<H>,
    /// Error code when creating additional instances (0 = all created).
    /// Mã lỗi khi tạo phiên bản thêm (0 = tạo đủ).
    pub loi_phien_ban_them: u32,
    /// SDDL read back after tightening (SID masked).
    /// SDDL đọc lại sau khi siết (SID đã che).
    pub sddl_thuc: String,
}

/// Create `SO_PHIEN_BAN` instances of pipe `ten` for user `sid`, then tighten the DACL.
/// Tạo `SO_PHIEN_BAN` phiên bản ống `ten` cho người dùng `sid`, rồi siết DACL.
pub fn tao(ten: &str, sid: &str) -> Result<Ong, String> {
    if !sid_hop_le(sid) {
        return Err("sid_khong_hop_le".into());
    }
    let sd_tao = MoTaAnNinh::tu_sddl(&sddl(sid, true)).map_err(|e| format!("sddl_tao loi={e}"))?;
    let sd_cuoi = MoTaAnNinh::tu_sddl(&sddl(sid, false)).map_err(|e| format!("sddl_cuoi loi={e}"))?;
    let tw = w(ten);
    let mut cac_tay = Vec::new();
    let mut loi_them = 0u32;
    for i in 0..SO_PHIEN_BAN {
        let mut sa = SecAttr { n: std::mem::size_of::<SecAttr>() as u32, sd: sd_tao.0, ke_thua: 0 };
        let mo = PIPE_ACCESS_DUPLEX | OVERLAPPED_FLAG | if i == 0 { FILE_FLAG_FIRST_PIPE_INSTANCE | WRITE_DAC } else { 0 };
        let h = unsafe { CreateNamedPipeW(tw.as_ptr(), mo, PIPE_REJECT_REMOTE_CLIENTS, SO_PHIEN_BAN, 1 << 16, 1 << 13, 1000, &mut sa as *mut SecAttr as *mut c_void) };
        if h == INVALID {
            let e = loi_cuoi();
            if i == 0 {
                return Err(format!("tao_ong loi={e}"));
            }
            loi_them = e;
            break; // use the number of instances already created / dùng số phiên bản đã có
        }
        cac_tay.push(H(h));
    }
    if unsafe { SetKernelObjectSecurity(cac_tay[0].0, DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION, sd_cuoi.0) } == 0 {
        return Err(format!("siet_dacl loi={}", loi_cuoi()));
    }
    let sddl_thuc = sddl_cua_tay(cac_tay[0].0, sid).unwrap_or_else(|e| format!("khong_doc_duoc loi={e}"));
    Ok(Ong { cac_tay, loi_phien_ban_them: loi_them, sddl_thuc })
}

/// Run one serving thread per pipe instance until `dung`.
/// Chạy một luồng phục vụ cho mỗi phiên bản ống tới khi `dung`.
pub fn phuc_vu(ong: Ong, xu_ly: Arc<dyn XuLy>, dung: Arc<AtomicBool>, dem: Arc<DemOng>) -> Vec<std::thread::JoinHandle<()>> {
    let phien = phien_hien_tai();
    ong.cac_tay
        .into_iter()
        .enumerate()
        .filter_map(|(i, h)| {
            let x = xu_ly.clone();
            let d = dung.clone();
            let c = dem.clone();
            std::thread::Builder::new().name(format!("ong{i}")).spawn(move || vong_phien_ban(h, x, d, c, phien)).ok()
        })
        .collect()
}

fn vong_phien_ban(h: H, xu_ly: Arc<dyn XuLy>, dung: Arc<AtomicBool>, dem: Arc<DemOng>, phien: u32) {
    let Ok(ev) = SuKien::moi() else { return };
    while !dung.load(Ordering::SeqCst) {
        let mut ov = Overlapped { internal: 0, internal_high: 0, offset: 0, offset_high: 0, h_event: ev.0 };
        let ok = unsafe { ConnectNamedPipe(h.0, &mut ov) } != 0;
        let mut noi = ok;
        if !ok {
            match loi_cuoi() {
                ERROR_PIPE_CONNECTED => noi = true,
                oio::ERROR_IO_PENDING => loop {
                    if unsafe { oio::WaitForSingleObject(ev.0, 500) } == oio::WAIT_OBJECT_0 {
                        let mut n = 0u32;
                        noi = unsafe { oio::GetOverlappedResult(h.0, &mut ov, &mut n, 0) } != 0;
                        break;
                    }
                    if dung.load(Ordering::SeqCst) {
                        unsafe { oio::CancelIoEx(h.0, &mut ov) };
                        let mut n = 0u32;
                        unsafe { oio::GetOverlappedResult(h.0, &mut ov, &mut n, 1) };
                        return;
                    }
                },
                _ => std::thread::sleep(Duration::from_millis(200)),
            }
        }
        if noi {
            dem.ket_noi.fetch_add(1, Ordering::Relaxed);
            let mut s = u32::MAX;
            let dung_phien = unsafe { GetNamedPipeClientSessionId(h.0, &mut s) } != 0 && s == phien;
            if dung_phien {
                xu_ly.khi_ket_noi();
                phuc_vu_mot_khach(h.0, &*xu_ly, &dem);
            } else {
                dem.tu_choi_phien.fetch_add(1, Ordering::Relaxed);
            }
        }
        unsafe { DisconnectNamedPipe(h.0) };
    }
}

/// Serve at most 64 requests per connection; disconnect a client silent for more than 10 seconds.
/// Phục vụ tối đa 64 yêu cầu trên một kết nối; khách im quá 10 giây thì ngắt.
fn phuc_vu_mot_khach(h: HANDLE, xu_ly: &dyn XuLy, dem: &DemOng) {
    for _ in 0..64 {
        let mut d = [0u8; DAI_DAU];
        if oio::doc_du(h, &mut d, Duration::from_secs(10)).is_err() {
            return;
        }
        let (lenh, dai) = match giao_thuc::doc_dau_yeu_cau(&d) {
            Ok(x) => x,
            Err(_) => {
                dem.yeu_cau_sai.fetch_add(1, Ordering::Relaxed);
                let _ = oio::ghi_du(h, &giao_thuc::ma_hoa_tra_loi(Ma::YeuCauSai, b""), Duration::from_secs(2));
                return; // malformed frame: cannot read further, disconnect / khung hỏng: không đọc tiếp được, ngắt
            }
        };
        let mut than = vec![0u8; dai as usize];
        if oio::doc_du(h, &mut than, Duration::from_secs(2)).is_err() {
            return;
        }
        let tra = match giao_thuc::doc_than_yeu_cau(lenh, &than) {
            Ok(y) => {
                dem.yeu_cau.fetch_add(1, Ordering::Relaxed);
                let (ma, t) = xu_ly.tra_loi(y);
                giao_thuc::ma_hoa_tra_loi(ma, &t)
            }
            Err(_) => {
                dem.yeu_cau_sai.fetch_add(1, Ordering::Relaxed);
                giao_thuc::ma_hoa_tra_loi(Ma::YeuCauSai, b"")
            }
        };
        if oio::ghi_du(h, &tra, Duration::from_secs(30)).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn sddl_chi_co_nguoi_dung() {
        let s = sddl("S-1-5-21-1-2-3-1001", false);
        assert_eq!(s, "D:P(D;;FA;;;NU)(A;;0x12008b;;;S-1-5-21-1-2-3-1001)S:(ML;;NW;;;ME)");
        assert!(!s.contains(";BA)") && !s.contains(";WD)") && !s.contains(";AC)") && !s.contains(";SY)"));
        // client rights lack create-instance (0x4), WRITE_DAC, WRITE_OWNER, DELETE
        // quyền khách không có tạo phiên bản (0x4), WRITE_DAC, WRITE_OWNER, DELETE
        assert_eq!(QUYEN_KHACH & (0x4 | 0x0004_0000 | 0x0008_0000 | 0x0001_0000), 0);
        assert!(sddl("S-1-5-21-1", true).contains("0x12019f"));
    }

    #[test]
    fn sid_chen_bi_chan() {
        assert!(sid_hop_le("S-1-5-21-111-222-333-1001"));
        assert!(!sid_hop_le("S-1-5-21)(A;;GA;;;WD"));
        assert!(!sid_hop_le("WD"));
        assert!(!sid_hop_le(""));
    }

    struct Gia;
    impl XuLy for Gia {
        fn tra_loi(&self, y: YeuCau) -> (Ma, Vec<u8>) {
            match y {
                YeuCau::Tim { gioi_han, .. } => (Ma::Duoc, giao_thuc::ma_hoa_ket_qua_tim(gioi_han as u64, [("C:\\x", false)])),
                YeuCau::TrangThai => (Ma::Duoc, b"ok=1\n".to_vec()),
                YeuCau::SoKhop => (Ma::Ban, Vec::new()),
                // Directory "cu": simulates an old indexer that does not know this command.
                // Thư mục "cu": giả bản chỉ mục cũ không biết lệnh này.
                YeuCau::TimTrong { thu_muc, .. } if thu_muc == "cu" => (Ma::YeuCauSai, Vec::new()),
                YeuCau::TimTrong { gioi_han, thu_muc, .. } => (Ma::Duoc, giao_thuc::ma_hoa_ket_qua_tim(gioi_han as u64, [(thu_muc.as_str(), true)])),
            }
        }
    }

    /// Real pipe (name unique to this test run): create, tighten the ACL, query through `tim`'s client.
    /// Ống thật (tên riêng của lần kiểm thử): tạo, siết ACL, hỏi qua khách của `tim`.
    #[test]
    fn ong_that_di_ve() {
        use tim::ong_chi_muc as oc;
        let hau_to = format!("kiem_thu_{}", std::process::id());
        let ten = oc::ten_ong(Some(&hau_to)).unwrap();
        let sid = oc::sid_nguoi_dung().unwrap();
        let o = tao(&ten, &sid).unwrap();
        assert_eq!(o.cac_tay.len(), SO_PHIEN_BAN as usize);
        assert!(o.sddl_thuc.starts_with("D:P(D;;FA;;;NU)(A;;0x12008b;;;<SID_NGUOI_DUNG>)"), "{}", o.sddl_thuc);
        // name already taken: the second creation must fail (FIRST_PIPE_INSTANCE)
        // tên đã có người giữ: lần tạo thứ hai phải thất bại (FIRST_PIPE_INSTANCE)
        assert!(tao(&ten, &sid).is_err());
        let dung = Arc::new(AtomicBool::new(false));
        let dem = Arc::new(DemOng::default());
        let ls = phuc_vu(o, Arc::new(Gia), dung.clone(), dem.clone());
        let k = oc::tim_chi_tiet("x", 7, Some(&hau_to)).unwrap();
        assert_eq!(k.tong_so, 7);
        assert_eq!(k.muc.len(), 1);
        assert_eq!(oc::trang_thai(Some(&hau_to)).unwrap(), "ok=1\n");
        assert_eq!(oc::so_khop(Some(&hau_to)).unwrap_err(), oc::LoiKhach::TraLoi(Ma::Ban));
        let k = oc::tim_trong_chi_tiet("x", 3, "C:/tm", Some(&hau_to)).unwrap();
        assert_eq!((k.tong_so, k.muc.len(), k.muc[0].la_thu_muc), (3, 1, true));
        assert_eq!(oc::tim_trong_chi_tiet("x", 3, "cu", Some(&hau_to)).unwrap_err(), oc::LoiKhach::TraLoi(Ma::YeuCauSai));
        // Directory too long: the client blocks it, nothing is sent.
        // Thư mục quá dài: bên khách chặn, không gửi.
        let dai = "x".repeat(giao_thuc::TRAN_THU_MUC + 1);
        assert!(matches!(oc::tim_trong_chi_tiet("x", 3, &dai, Some(&hau_to)), Err(oc::LoiKhach::GiaoThuc(_))));
        // malformed frame: rejected, the server stays alive
        // khung hỏng: bị từ chối, máy chủ vẫn sống
        let w = w(&ten);
        let h = unsafe { CreateFileW(w.as_ptr(), 0x8000_0002, 0, std::ptr::null_mut(), 3, 0x4000_0000 | 0x0010_0000, 0) };
        assert_ne!(h, INVALID);
        let h = H(h);
        let mut sai = giao_thuc::ma_hoa_yeu_cau(&YeuCau::TrangThai).unwrap();
        sai[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        oio::ghi_du(h.0, &sai, Duration::from_secs(2)).unwrap();
        let mut d = [0u8; DAI_DAU];
        oio::doc_du(h.0, &mut d, Duration::from_secs(2)).unwrap();
        assert_eq!(giao_thuc::doc_dau_tra_loi(&d).unwrap().0, Ma::YeuCauSai);
        drop(h);
        assert!(oc::trang_thai(Some(&hau_to)).is_ok());
        assert!(dem.yeu_cau_sai.load(Ordering::Relaxed) >= 1);
        // Unknown command (as when an old indexer receives TIM_TRONG): answer YeuCauSai, then disconnect.
        // Lệnh lạ (như bản chỉ mục cũ nhận TIM_TRONG): trả YeuCauSai rồi ngắt.
        let h = unsafe { CreateFileW(w.as_ptr(), 0x8000_0002, 0, std::ptr::null_mut(), 3, 0x4000_0000 | 0x0010_0000, 0) };
        assert_ne!(h, INVALID);
        let h = H(h);
        let mut la = giao_thuc::ma_hoa_yeu_cau(&YeuCau::TrangThai).unwrap();
        la[5] = 77;
        oio::ghi_du(h.0, &la, Duration::from_secs(2)).unwrap();
        let mut d = [0u8; DAI_DAU];
        oio::doc_du(h.0, &mut d, Duration::from_secs(2)).unwrap();
        assert_eq!(giao_thuc::doc_dau_tra_loi(&d).unwrap(), (Ma::YeuCauSai, 0));
        drop(h);
        dung.store(true, Ordering::SeqCst);
        for l in ls {
            l.join().unwrap();
        }
    }

    #[test]
    fn sddl_dung_duoc() {
        let sid = tim::ong_chi_muc::sid_nguoi_dung().unwrap();
        assert!(sid_hop_le(&sid));
        assert!(MoTaAnNinh::tu_sddl(&sddl(&sid, false)).is_ok());
    }
}
