//! Background threads: take jobs from the queue, check the store, create thumbnails, send them to be written, return results.
//! Luồng nền: lấy việc từ hàng chờ, kiểm kho, tạo hình, gửi đi ghi, trả kết quả.
use crate::anh::Anh;
use crate::doc;
use crate::ghi::{DongMoi, LenhGhi};
use crate::hang_cho::{Hang, HangCho, Viec};
use crate::hinh::{HinhXong, KetQuaHinh, Nguon};
use crate::loai::{cach_tao, la_tai_lieu, CachTao};
use crate::ma_hoa::{self, Dang};
use crate::{exif, kho_sql, pdf, tep, trang, vo, wic};
use rusqlite::Connection;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Instant;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED};

/// Image files larger than this threshold are left for WIC to read incrementally instead of being read fully into memory.
/// Tệp ảnh lớn hơn ngưỡng này thì để WIC tự đọc dần thay vì đọc cả vào bộ nhớ.
const DOC_CA_TEP_TOI_DA: u64 = 64 * 1024 * 1024;

pub(crate) type HamTra = Box<dyn Fn(HinhXong) + Send + Sync>;

/// Shared state between the background threads and the store object.
/// Phần dùng chung giữa các luồng nền và đối tượng kho.
pub(crate) struct Chung {
    pub hang: HangCho,
    pub tra: HamTra,
    pub duong_kho: PathBuf,
    pub chat_luong: u8,
    pub cham_lai_sau: i64,
}

enum Lam {
    Xong(KetQuaHinh, Nguon),
    ChuyenVo,
}

/// Lifecycle of one background thread of a queue.
/// Vòng đời một luồng nền của một hàng.
pub(crate) fn chay(chung: Arc<Chung>, ghi: Sender<LenhGhi>, hang: Hang) {
    // WIC and Windows.Data.Pdf run in the MTA; GetImage needs an STA. Threads live until the store closes.
    // WIC và Windows.Data.Pdf chạy ở MTA; GetImage cần STA. Luồng sống tới khi kho đóng.
    let kieu = if hang == Hang::Vo { COINIT_APARTMENTTHREADED } else { COINIT_MULTITHREADED };
    // (Tried uninitialising COM on the PDF thread when idle: Windows.Data.Pdf memory did not shrink, so dropped.)
    // (Đã thử đóng COM của luồng PDF khi rảnh: bộ nhớ Windows.Data.Pdf giữ không giảm, nên bỏ.)
    let _ = unsafe { CoInitializeEx(None, kieu) };
    let mut kn: Option<Connection> = None;
    while let Some(v) = chung.hang.lay(hang) {
        let t0 = Instant::now();
        // A fatal error (panic) while creating one file's thumbnail only drops that job (returns "no
        // image", nothing stored); the thread stays alive and the queue is still notified of completion.
        // Lỗi nặng (panic) khi tạo hình một tệp chỉ bỏ việc đó (trả "không có
        // hình", không ghi kho); luồng vẫn sống, hàng chờ vẫn được báo xong.
        let lam_an_toan = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| lam(&chung, &ghi, &mut kn, &v, hang)));
        let ket_qua = lam_an_toan.unwrap_or_else(|_| {
            kn = None;
            Lam::Xong(KetQuaHinh::KhongCoHinh, Nguon::TamLoi)
        });
        match ket_qua {
            Lam::Xong(ket_qua, nguon) => (chung.tra)(HinhXong {
                lo: v.lo,
                duong_dan: v.duong_dan.clone(),
                co: v.co,
                ket_qua,
                nguon,
                thoi_gian: t0.elapsed(),
            }),
            Lam::ChuyenVo => chung.hang.chuyen(v.clone(), Hang::Vo),
        }
        chung.hang.xong();
    }
}

fn lam(chung: &Chung, ghi: &Sender<LenhGhi>, kn: &mut Option<Connection>, v: &Viec, hang: Hang) -> Lam {
    let md = match std::fs::metadata(&v.duong_dan) {
        Ok(m) if !m.is_dir() => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // The source file is gone: drop its images from the store.
            // Tệp gốc đã mất: bỏ hình của nó trong kho.
            let _ = ghi.send(LenhGhi::XoaKhoa(v.khoa.clone()));
            return Lam::Xong(KetQuaHinh::KhongCoHinh, Nguon::KhongTao);
        }
        _ => return Lam::Xong(KetQuaHinh::KhongCoHinh, Nguon::KhongTao),
    };
    let (ngay, kich) = tep::thuoc_tinh(&md);
    // File locked (another process opened it without sharing) or temporarily unreadable:
    // not created, nothing remembered; the next request will retry.
    // Tệp đang bị khoá (tiến trình khác mở không chia sẻ) hay tạm không đọc
    // được: không tạo, không ghi nhớ gì; lần xin sau sẽ thử lại.
    if loi_tam_thoi_khi_mo(&v.duong_dan) {
        return Lam::Xong(KetQuaHinh::KhongCoHinh, Nguon::TamLoi);
    }

    // If the store has a valid image (e.g. another process just created it), use it right away.
    // Kho còn hình đúng (ví dụ tiến trình khác vừa tạo) thì dùng luôn.
    if kn.is_none() {
        *kn = kho_sql::mo_ket_noi(&chung.duong_kho, 256).ok();
    }
    if let Some(d) = kn.as_ref().and_then(|k| doc::dong_hop_le(k, &v.khoa, v.co, ngay, kich)) {
        if let Some(kq) = doc::giai_dong(&d) {
            if doc::can_cham(&d, tep::bay_gio(), chung.cham_lai_sau) {
                let _ = ghi.send(LenhGhi::Cham(d.id));
            }
            return Lam::Xong(kq, Nguon::Kho);
        }
    }

    // Content only in the cloud: browsing must not download it, ask Windows (the provider's own thumbnail).
    // Nội dung chỉ ở đám mây: lướt qua không được làm tải về, hỏi Windows (hình của chính dịch vụ đó).
    if hang != Hang::Vo && tep::chi_o_dam_may(&md) {
        return Lam::ChuyenVo;
    }
    let (tao, nguon) = match hang {
        Hang::Anh if cach_tao(&v.duong_dan) == CachTao::Trang => (trang::trang_dau(&v.duong_dan, v.co).map(|a| Some((a, 1))), Nguon::Trang),
        Hang::Anh => (tao_anh(&v.duong_dan, v.co, kich), Nguon::Wic),
        Hang::Pdf => (pdf::tao_hinh(&v.duong_dan, v.co).map(|a| Some((a, 1))), Nguon::Pdf),
        Hang::Vo => {
            let hinh = vo::lay_hinh(&v.duong_dan, v.co).map(|o| o.filter(|a| !(la_tai_lieu(&v.duong_dan) && a.trang_tron())).map(|a| (a, 1)));
            (hinh, Nguon::Vo)
        }
    };
    let anh = match tao.and_then(|o| o.map(|(a, huong)| a.thu_ve(v.co).map(|a| a.xoay_exif(huong))).transpose()) {
        Ok(Some(a)) => a,
        Ok(None) => return ghi_khong_co(ghi, v, ngay, kich),
        Err(_) if hang != Hang::Vo => return Lam::ChuyenVo,
        Err(_) => return ghi_khong_co(ghi, v, ngay, kich),
    };
    let duc = anh.duc();
    let hinh = anh.vao_hinh();
    if let Ok((dang, du)) = ma_hoa::nen(&hinh, duc, chung.chat_luong) {
        let _ = ghi.send(LenhGhi::Ghi(DongMoi {
            khoa: v.khoa.clone(),
            co: v.co,
            ngay_sua: ngay,
            kich_thuoc: kich,
            dang,
            du_lieu: Some(du),
        }));
    }
    Lam::Xong(KetQuaHinh::Co(hinh), nguon)
}

/// Windows error codes treated as transient: file locked, temporarily blocked, drive not
/// ready, flaky network. For these errors "no image" is not remembered.
/// Mã lỗi Windows coi là nhất thời: tệp đang bị khoá, bị chặn tạm, ổ chưa sẵn
/// sàng, mạng chập chờn. Gặp các lỗi này thì không ghi nhớ "không có hình".
pub(crate) fn la_loi_tam_thoi(ma: i32) -> bool {
    matches!(
        ma,
        5      // ERROR_ACCESS_DENIED (usually another program holding the file) / ERROR_ACCESS_DENIED (thường do phần mềm khác đang giữ tệp)
        | 21   // ERROR_NOT_READY
        | 32   // ERROR_SHARING_VIOLATION
        | 33   // ERROR_LOCK_VIOLATION
        | 53 | 59 | 64 | 121 // network errors, timeouts / lỗi mạng, hết thời gian chờ
        | 1224 // ERROR_USER_MAPPED_FILE
    )
}

/// Try opening the file for reading: `true` if it fails with a transient error.
/// Thử mở tệp để đọc: `true` nếu hỏng vì lỗi nhất thời.
pub(crate) fn loi_tam_thoi_khi_mo(p: &Path) -> bool {
    match std::fs::File::open(p) {
        Ok(_) => false,
        Err(e) => e.raw_os_error().is_some_and(la_loi_tam_thoi),
    }
}

/// Remember "no image" (with the modified date and size) so it is not asked again next time.
/// Only written when the file type truly has no image: if the file happens to be
/// locked right now (a transient error making every creation method fail), nothing is written.
/// Ghi nhớ "không có hình" (kèm ngày sửa, kích thước) để lần sau khỏi hỏi lại.
/// Chỉ ghi khi loại tệp thật sự không có hình: nếu lúc này tệp lại đang bị
/// khoá (lỗi nhất thời làm các cách tạo hình đều hỏng) thì không ghi gì.
fn ghi_khong_co(ghi: &Sender<LenhGhi>, v: &Viec, ngay: i64, kich: u64) -> Lam {
    let md = std::fs::metadata(&v.duong_dan).ok();
    let dam_may = md.as_ref().is_some_and(tep::chi_o_dam_may);
    // The file changed while its image was being made: it was read half written.
    // Tệp đổi trong lúc đang tạo hình: vừa đọc phải bản ghi dở.
    let dang_ghi = md.as_ref().is_some_and(|m| tep::thuoc_tinh(m) != (ngay, kich));
    if dam_may || dang_ghi || loi_tam_thoi_khi_mo(&v.duong_dan) {
        return Lam::Xong(KetQuaHinh::KhongCoHinh, Nguon::TamLoi);
    }
    let _ = ghi.send(LenhGhi::Ghi(DongMoi {
        khoa: v.khoa.clone(),
        co: v.co,
        ngay_sua: ngay,
        kich_thuoc: kich,
        dang: Dang::KhongCo,
        du_lieu: None,
    }));
    Lam::Xong(KetQuaHinh::KhongCoHinh, Nguon::Vo)
}

/// Decode an image with WIC, along with the EXIF orientation read from the start of the file.
/// Giải mã ảnh bằng WIC, kèm hướng xoay EXIF đọc từ đầu tệp.
fn tao_anh(p: &Path, co: u32, kich: u64) -> Result<Option<(Anh, u16)>, String> {
    if kich <= DOC_CA_TEP_TOI_DA {
        let d = std::fs::read(p).map_err(|e| e.to_string())?;
        let huong = exif::huong_xoay(&d);
        Ok(Some((wic::giai_ma_byte(&d, co)?, huong)))
    } else {
        let mut dau = Vec::with_capacity(1 << 20);
        std::fs::File::open(p).and_then(|f| f.take(1 << 20).read_to_end(&mut dau)).map_err(|e| e.to_string())?;
        let huong = exif::huong_xoay(&dau);
        Ok(Some((wic::giai_ma_tep(p, co)?, huong)))
    }
}
