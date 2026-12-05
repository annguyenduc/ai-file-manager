//! Áp dụng kế hoạch lên đĩa, từng bước một; hỏng ở bước nào thì dừng ở đó.
//!
//! - Kế hoạch còn xung đột (kiểm lại ngay trước khi làm) thì không làm bước nào.
//! - Đổi tên/chuyển không ghi đè: cùng ổ dùng MoveFileExW; khác ổ thì chép rồi xoá có kiểm
//!   (thư mục khác ổ: báo chưa hỗ trợ). Đường dẫn dài dùng dạng `\\?\`.
//! - Bước Thùng rác: IFileOperation + bộ canh chặn xoá hẳn, không hộp thoại; không vào được Thùng
//!   rác thì báo lỗi, không xoá. Xoá vĩnh viễn chỉ có ở bước `XoaVinhVien` riêng (giao diện phải
//!   hỏi lại trước), và không hoàn tác được.
//! - Chép (tệp hoặc cả thư mục) bằng CopyFileExW không ghi đè, có tiến độ và huỷ được ([`TienDo`]).
pub(crate) mod loi_tat;
pub mod nen;
pub mod nhat_ky;
pub(crate) mod sta;
pub mod thung_rac;
pub(crate) mod win;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::SystemTime;

use crate::ke_hoach::{HanhDong, KeHoach};
use crate::kiem_tra::{khoa, kiem_tra};
pub use nhat_ky::{LoiBuoc, NhatKy, ViecDaLam};
pub use thung_rac::BanTrongThung;

/// Đường dẫn đầy đủ, đã gọn (bỏ "." và ".."), không đổi sang dạng `\\?\`.
fn day_du(p: &Path) -> PathBuf {
    std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf())
}

/// Tiến độ của một lần áp dụng (byte đã chép / tổng byte phải chép, số mục xong / tổng số mục)
/// cùng cờ huỷ và cờ tạm dừng. Giao diện đọc và đặt từ luồng khác:
/// - `huy` bật thì bước đang chép dừng (bản dở bị xoá) và không làm bước nào nữa;
/// - `tam_dung` bật thì việc chép đứng lại ngay trong hàm tiến độ của CopyFileExW (và giữa hai
///   bước, giữa hai khối khi nén / giải nén) cho tới khi tắt cờ hoặc huỷ.
#[derive(Debug, Default)]
pub struct TienDo {
    pub xong: AtomicU64,
    pub tong: AtomicU64,
    pub huy: AtomicBool,
    pub tam_dung: AtomicBool,
    /// Số mục (tệp, hay bước không chép) đã xong và tổng số mục.
    pub muc_xong: AtomicU64,
    pub muc_tong: AtomicU64,
}

impl TienDo {
    pub fn da_huy(&self) -> bool {
        self.huy.load(Ordering::Relaxed)
    }

    /// Đứng chờ khi đang tạm dừng (trả ngay khi huỷ). Trả `true` nếu đã huỷ.
    pub fn cho_neu_tam_dung(&self) -> bool {
        while self.tam_dung.load(Ordering::Relaxed) && !self.da_huy() {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        self.da_huy()
    }

    pub(crate) fn them_muc(&self, n: u64) {
        self.muc_xong.fetch_add(n, Ordering::Relaxed);
    }
}

fn lam_mot_buoc(hd: &HanhDong, td: &TienDo) -> Result<ViecDaLam, String> {
    match hd {
        HanhDong::Chep { tu, den } => {
            win::chep_cay(tu, den, td).map_err(|e| e.to_string())?;
            Ok(ViecDaLam::Chep { tu: tu.clone(), den: den.clone() })
        }
        HanhDong::TaoTep { duong } => {
            fs::OpenOptions::new().write(true).create_new(true).open(duong).map_err(|e| e.to_string())?;
            Ok(ViecDaLam::TaoTep { duong: duong.clone() })
        }
        HanhDong::XoaVinhVien { duong } => {
            win::xoa_vinh_vien(duong).map_err(|e| e.to_string())?;
            Ok(ViecDaLam::XoaVinhVien { duong: duong.clone() })
        }
        HanhDong::DoiTen { tu, den } | HanhDong::Chuyen { tu, den } => {
            if khoa(tu) != khoa(den) && fs::symlink_metadata(den).is_ok() {
                return Err(loi::trf!("\"{}\" already exists; not overwritten", "đã có \"{}\"; không ghi đè", den.display()));
            }
            win::doi_ten_khong_de_td(tu, den, td).map_err(|e| e.to_string())?;
            Ok(match hd {
                HanhDong::DoiTen { .. } => ViecDaLam::DoiTen { tu: tu.clone(), den: den.clone() },
                _ => ViecDaLam::Chuyen { tu: tu.clone(), den: den.clone() },
            })
        }
        HanhDong::TaoThuMuc { duong } => {
            fs::create_dir(duong).map_err(|e| e.to_string())?;
            Ok(ViecDaLam::TaoThuMuc { duong: duong.clone() })
        }
        HanhDong::VaoThungRac { duong } => {
            let duong = day_du(duong);
            if fs::symlink_metadata(&duong).is_err() {
                return Err(loi::ngon_ngu::tr("the file is no longer in its original location", "tệp không còn ở chỗ cũ").into());
            }
            thung_rac::dua_vao_thung_rac(&duong)?;
            // Vị trí trong Thùng rác được điền sau (tìm một lượt cho cả loạt bước Thùng rác).
            Ok(ViecDaLam::VaoThungRac { duong, trong_thung: None })
        }
        HanhDong::XoaThuMucRong { duong } => {
            fs::remove_dir(duong).map_err(|e| match fs::read_dir(duong).map(|mut d| d.next().is_some()) {
                Ok(true) => loi::trf!("folder \"{}\" still has items inside; kept", "thư mục \"{}\" còn mục bên trong; giữ lại", duong.display()),
                _ => e.to_string(),
            })?;
            Ok(ViecDaLam::XoaThuMucRong { duong: duong.clone() })
        }
        HanhDong::TaoTepMau { duong, noi_dung } => {
            tao_tep_noi_dung(duong, noi_dung).map_err(|e| e.to_string())?;
            Ok(ViecDaLam::TaoTepMau { duong: duong.clone(), co: noi_dung.len() as u64, bam: bam(noi_dung), noi_dung: noi_dung.clone() })
        }
        HanhDong::TaoLoiTat { duong, dich } => {
            loi_tat::tao(duong, dich)?;
            Ok(ViecDaLam::TaoLoiTat { duong: duong.clone(), dich: dich.clone() })
        }
        HanhDong::NenZip { cac_muc, den } => {
            nen::nen_zip(cac_muc, den, td).map_err(|e| e.to_string())?;
            Ok(ViecDaLam::NenZip { cac_muc: cac_muc.clone(), den: den.clone() })
        }
        HanhDong::GiaiNen { tu, den } => {
            nen::giai_nen(tu, den, td).map_err(|e| e.to_string())?;
            Ok(ViecDaLam::GiaiNen { tu: tu.clone(), den: den.clone() })
        }
    }
}

/// Băm FNV-1a 64 bit (để hoàn tác biết tệp tạo từ mẫu đã bị sửa chưa).
pub fn bam(du_lieu: &[u8]) -> u64 {
    du_lieu.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// Tạo tệp mới (không ghi đè) với nội dung cho sẵn; hỏng giữa chừng thì xoá bản dở.
fn tao_tep_noi_dung(duong: &Path, noi_dung: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = fs::OpenOptions::new().write(true).create_new(true).open(duong)?;
    if let Err(e) = f.write_all(noi_dung).and_then(|_| f.flush()) {
        drop(f);
        let _ = fs::remove_file(duong);
        return Err(e);
    }
    Ok(())
}

/// Bước Thùng rác đã làm, chờ tìm lại trong Thùng rác: (chỉ số trong nhật ký, chỉ số trong kế hoạch, lúc bắt đầu xoá).
type ChoTim = (usize, usize, SystemTime);

/// Tìm lại (một lượt) các tệp vừa đưa vào Thùng rác và ghi vị trí vào nhật ký. Tệp nào đã biến
/// mất mà không thấy trong Thùng rác thì trả lỗi để dừng kế hoạch (người dùng phải tự kiểm).
fn tim_lai(nk: &mut NhatKy, cho: &mut Vec<ChoTim>, ke_hoach: &KeHoach) -> Option<LoiBuoc> {
    if cho.is_empty() {
        return None;
    }
    let ds: Vec<(PathBuf, SystemTime)> = cho
        .iter()
        .map(|&(i, _, luc)| match &nk.da_lam[i] {
            ViecDaLam::VaoThungRac { duong, .. } => (duong.clone(), luc),
            _ => unreachable!("chỉ bước Thùng rác mới chờ tìm"),
        })
        .collect();
    let thay = thung_rac::tim_nhieu(&ds);
    let mut loi = None;
    for (k, &(i, chi_so, _)) in cho.iter().enumerate() {
        let ban = match &thay {
            Ok(v) => v[k],
            Err(_) => None,
        };
        if let ViecDaLam::VaoThungRac { trong_thung, .. } = &mut nk.da_lam[i] {
            *trong_thung = ban;
        }
        if ban.is_none() && loi.is_none() {
            let ly_do = match &thay {
                Err(e) => format!(" ({})", e),
                Ok(_) => String::new(),
            };
            loi = Some(LoiBuoc {
                chi_so,
                hanh_dong: ke_hoach.buoc[chi_so].hanh_dong.clone(),
                thong_bao: loi::trf!(
                    "The file left its original location but couldn't be found in the Recycle Bin{}; stopped. Please check the Recycle Bin yourself",
                    "Tệp đã rời chỗ cũ nhưng không tìm lại được trong Thùng rác{}; đã dừng. Hãy tự kiểm tra Thùng rác",
                    ly_do
                ),
            });
        }
    }
    cho.clear();
    loi
}

/// Làm từng bước của kế hoạch. Trả nhật ký đủ để hoàn tác những gì đã làm.
pub fn ap_dung(ke_hoach: &KeHoach) -> NhatKy {
    ap_dung_voi(ke_hoach, &TienDo::default())
}

/// Số byte phải chép của kế hoạch: bước Chép, bước chuyển sang ổ khác (phải chép rồi xoá),
/// bước nén (byte đọc vào) và giải nén (byte ghi ra).
pub fn so_byte_phai_chep(ke_hoach: &KeHoach) -> u64 {
    dem_viec(ke_hoach).0
}

/// (Số byte phải chép, số mục) của kế hoạch. Mỗi tệp được chép là một mục; bước không chép
/// (đổi tên, Thùng rác...) là một mục.
pub fn dem_viec(ke_hoach: &KeHoach) -> (u64, u64) {
    let mut byte = 0u64;
    let mut muc = 0u64;
    for b in &ke_hoach.buoc {
        let (b_, m_) = match &b.hanh_dong {
            HanhDong::Chep { tu, .. } => win::dem_cay(tu),
            HanhDong::Chuyen { tu, den } if !win::cung_o(tu, den).unwrap_or(true) => win::dem_cay(tu),
            HanhDong::NenZip { cac_muc, .. } => cac_muc.iter().map(|m| win::dem_cay(m)).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1)),
            HanhDong::GiaiNen { tu, .. } => nen::dem_trong_zip(tu).unwrap_or((0, 1)),
            _ => (0, 1),
        };
        byte += b_;
        muc += m_.max(1);
    }
    (byte, muc)
}

/// Như [`ap_dung`], báo tiến độ chép vào `td` và dừng khi `td.huy` bật. Bị huỷ thì `da_huy` bật,
/// `loi` ghi bước đang làm dở; các bước đã xong vẫn hoàn tác được.
pub fn ap_dung_voi(ke_hoach: &KeHoach, td: &TienDo) -> NhatKy {
    let (byte, muc) = dem_viec(ke_hoach);
    td.tong.store(byte, Ordering::Relaxed);
    td.muc_tong.store(muc, Ordering::Relaxed);
    let mut nk = NhatKy { so_buoc: ke_hoach.buoc.len(), ..Default::default() };
    // Kiểm lại ngay trước khi làm: đĩa có thể đã đổi từ lúc xem trước.
    let mut kiem = ke_hoach.clone();
    kiem_tra(&mut kiem);
    if let Some((i, b)) = kiem.buoc.iter().enumerate().find(|(_, b)| b.xung_dot.is_some()) {
        nk.loi = Some(LoiBuoc {
            chi_so: i,
            hanh_dong: b.hanh_dong.clone(),
            thong_bao: loi::trf!("The plan still has conflicts; no step was run: {}", "Kế hoạch còn xung đột, chưa làm bước nào: {}", b.xung_dot.as_ref().unwrap()),
        });
        return nk;
    }
    let mut cho: Vec<ChoTim> = Vec::new();
    for (i, b) in ke_hoach.buoc.iter().enumerate() {
        let la_rac = matches!(b.hanh_dong, HanhDong::VaoThungRac { .. });
        // Hết một loạt bước Thùng rác: tìm lại cả loạt trước khi làm bước khác.
        if !la_rac {
            if let Some(l) = tim_lai(&mut nk, &mut cho, ke_hoach) {
                nk.loi = Some(l);
                return nk;
            }
        }
        if td.cho_neu_tam_dung() {
            nk.da_huy = true;
            nk.loi = Some(LoiBuoc { chi_so: i, hanh_dong: b.hanh_dong.clone(), thong_bao: loi::ngon_ngu::tr("canceled as requested", "đã huỷ theo yêu cầu").into() });
            break;
        }
        let luc = SystemTime::now();
        let muc_truoc = td.muc_xong.load(Ordering::Relaxed);
        match lam_mot_buoc(&b.hanh_dong, td) {
            Ok(v) => {
                // Bước không chép tệp nào (đổi tên, Thùng rác...) tính là một mục.
                if td.muc_xong.load(Ordering::Relaxed) == muc_truoc {
                    td.them_muc(1);
                }
                if la_rac {
                    cho.push((nk.da_lam.len(), i, luc));
                }
                nk.da_lam.push(v);
            }
            Err(e) => {
                nk.da_huy = td.da_huy();
                nk.loi = Some(LoiBuoc { chi_so: i, hanh_dong: b.hanh_dong.clone(), thong_bao: e });
                break;
            }
        }
    }
    // Loạt bước Thùng rác cuối (kể cả khi đã dừng vì lỗi: vẫn ghi vị trí để hoàn tác được).
    let loi_tim = tim_lai(&mut nk, &mut cho, ke_hoach);
    if nk.loi.is_none() {
        nk.loi = loi_tim;
    }
    nk
}
