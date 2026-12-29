//! Áp dụng kế hoạch lên đĩa, từng bước một; hỏng ở bước nào thì dừng ở đó.
//!
//! - Kế hoạch còn xung đột (kiểm lại ngay trước khi làm) thì không làm bước nào.
//! - Đổi tên/chuyển không ghi đè: cùng ổ dùng MoveFileExW; khác ổ thì chép rồi xoá có kiểm
//!   (thư mục khác ổ: báo chưa hỗ trợ). Đường dẫn dài dùng dạng `\\?\`.
//! - Bước Thùng rác: IFileOperation + bộ canh chặn xoá hẳn, không hộp thoại; không vào được Thùng
//!   rác thì báo lỗi, không xoá. Xoá vĩnh viễn chỉ có ở bước `XoaVinhVien` riêng (giao diện phải
//!   hỏi lại trước), và không hoàn tác được.
//! - Chép (tệp hoặc cả thư mục) bằng CopyFileExW không ghi đè, có tiến độ và huỷ được ([`TienDo`]).
pub mod goi_viec;
pub(crate) mod loi_tat;
pub mod nen;
pub mod nhat_ky;
pub(crate) mod sta;
pub mod theo_doi;
pub mod thung_rac;
pub(crate) mod win;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use crate::ke_hoach::{HanhDong, KeHoach};
use crate::kiem_tra::{khoa, kiem_tra};
pub use nhat_ky::{LoiBuoc, NhatKy, ViecDaLam};
use theo_doi::{NguoiNghe, Pha, TraLoi};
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
    /// Số byte phải so lại trước khi xoá nguồn (chuyển tệp sang ổ khác) và đã so.
    pub kiem_xong: AtomicU64,
    pub kiem_tong: AtomicU64,
    /// Người theo dõi từng tệp và trả lời khi có tệp hỏng (cửa sổ việc tách rời).
    pub nghe: Option<Arc<dyn NguoiNghe>>,
    /// Các tệp người dùng cho bỏ qua, kèm lý do hỏng.
    pub bo_qua: Mutex<Vec<(PathBuf, String)>>,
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

    /// Số tệp đã bỏ qua tới lúc này.
    pub fn so_bo_qua(&self) -> usize {
        self.bo_qua.lock().map(|b| b.len()).unwrap_or(0)
    }
    pub(crate) fn pha(&self, pha: Pha) {
        if let Some(n) = &self.nghe {
            n.pha(pha);
        }
    }
    /// Hỏi khi `tep` hỏng. `None`: không có ai để hỏi (hoặc đã huỷ), dừng như cũ. Trả lời "Dừng"
    /// là huỷ cả việc.
    pub(crate) fn hoi(&self, tep: &Path, loi: &str) -> Option<TraLoi> {
        if self.da_huy() {
            return None;
        }
        let tl = self.nghe.as_ref()?.hoi_loi(tep, loi);
        match tl {
            TraLoi::Dung => self.huy.store(true, Ordering::Relaxed),
            TraLoi::BoQua => {
                if let Ok(mut b) = self.bo_qua.lock() {
                    b.push((tep.to_path_buf(), loi.to_string()));
                }
            }
            TraLoi::ThuLai => {}
        }
        Some(tl)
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
            win::xoa_vinh_vien_td(duong, Some(td)).map_err(|e| e.to_string())?;
            Ok(ViecDaLam::XoaVinhVien { duong: duong.clone() })
        }
        HanhDong::DoiTen { tu, den } | HanhDong::Chuyen { tu, den } => {
            if khoa(tu) != khoa(den) && fs::symlink_metadata(den).is_ok() {
                return Err(loi::trf!("\"{}\" already exists; not overwritten", "đã có \"{}\"; không ghi đè", den.display()));
            }
            let bo_qua = td.so_bo_qua();
            win::doi_ten_khong_de_td(tu, den, td).map_err(|e| e.to_string())?;
            if td.so_bo_qua() > bo_qua && fs::symlink_metadata(tu).is_ok() {
                // Có tệp bị bỏ qua: nguồn còn nguyên, nên việc đã làm là chép chứ không phải chuyển.
                return Ok(ViecDaLam::Chep { tu: tu.clone(), den: den.clone() });
            }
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
    let (byte, muc, _) = dem_viec_td(ke_hoach, &TienDo::default());
    (byte, muc)
}

/// Hai đường dẫn có cùng một ổ không (không rõ thì coi như cùng ổ).
pub fn cung_o(a: &Path, b: &Path) -> bool {
    win::cung_o(a, b).unwrap_or(true)
}

/// Các ổ mà kế hoạch phải đọc ghi lâu (chép, chuyển sang ổ khác, xoá vĩnh viễn): hai việc cùng
/// chạm một ổ thì nên làm lần lượt. Rỗng: việc xong trong chốc lát, không cần xếp hàng.
pub fn cac_o(ke_hoach: &KeHoach) -> std::collections::BTreeSet<String> {
    let mut ra = std::collections::BTreeSet::new();
    for b in ke_hoach.buoc.iter().filter(|b| theo_tung_tep(&b.hanh_dong)) {
        let (nguon, dich) = match &b.hanh_dong {
            HanhDong::Chep { tu, den } => (Some(tu), Some(den)),
            hd => (hd.nguon(), hd.dich()),
        };
        ra.extend(nguon.into_iter().chain(dich).filter_map(|p| win::goc_o(p).ok()).map(|g| win::khoa_goc_o(&g)));
    }
    ra
}

/// Bước này có làm tới từng tệp (chép, chuyển sang ổ khác, xoá vĩnh viễn) không; các bước khác
/// (đổi tên, Thùng rác...) làm một lượt cả mục.
fn theo_tung_tep(hd: &HanhDong) -> bool {
    match hd {
        HanhDong::Chep { .. } | HanhDong::XoaVinhVien { .. } => true,
        HanhDong::Chuyen { tu, den } | HanhDong::DoiTen { tu, den } => !win::cung_o(tu, den).unwrap_or(true),
        _ => false,
    }
}

/// Như [`dem_viec`], kèm số byte phải so lại; báo danh sách tệp cho người nghe, dừng sớm khi huỷ.
fn dem_viec_td(ke_hoach: &KeHoach, td: &TienDo) -> (u64, u64, u64) {
    let mut ds = td.nghe.is_some().then(Vec::new);
    let mut kiem = 0u64;
    let mut byte = 0u64;
    let mut muc = 0u64;
    for b in &ke_hoach.buoc {
        if td.da_huy() {
            break;
        }
        let (b_, m_) = match &b.hanh_dong {
            HanhDong::Chep { tu, .. } => win::dem_cay_ds(tu, &mut ds, td),
            HanhDong::Chuyen { tu, .. } if theo_tung_tep(&b.hanh_dong) => {
                let d = win::dem_cay_ds(tu, &mut ds, td);
                if !tu.is_dir() {
                    kiem += d.0;
                }
                d
            }
            HanhDong::XoaVinhVien { duong } => (0, win::dem_cay_ds(duong, &mut ds, td).1),
            HanhDong::NenZip { cac_muc, .. } => cac_muc.iter().map(|m| win::dem_cay(m)).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1)),
            HanhDong::GiaiNen { tu, .. } => nen::dem_trong_zip(tu).unwrap_or((0, 1)),
            hd => {
                if let (Some(ds), Some(p)) = (ds.as_mut(), hd.nguon()) {
                    ds.push((p.clone(), fs::symlink_metadata(p).map(|m| if m.is_dir() { 0 } else { m.len() }).unwrap_or(0)));
                }
                (0, 1)
            }
        };
        byte += b_;
        muc += m_.max(1);
    }
    if let (Some(ds), Some(n)) = (ds, &td.nghe) {
        n.danh_sach(ds);
    }
    (byte, muc, kiem)
}

/// Như [`ap_dung`], báo tiến độ chép vào `td` và dừng khi `td.huy` bật. Bị huỷ thì `da_huy` bật,
/// `loi` ghi bước đang làm dở; các bước đã xong vẫn hoàn tác được.
pub fn ap_dung_voi(ke_hoach: &KeHoach, td: &TienDo) -> NhatKy {
    td.pha(Pha::Dem);
    let (byte, muc, kiem) = dem_viec_td(ke_hoach, td);
    td.kiem_tong.store(kiem, Ordering::Relaxed);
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
        td.pha(Pha::Lam);
        let mut luc = SystemTime::now();
        let doc = |a: &AtomicU64| a.load(Ordering::Relaxed);
        let (muc_truoc, xong_truoc, kiem_truoc) = (doc(&td.muc_xong), doc(&td.xong), doc(&td.kiem_xong));
        // Bước làm một lượt cả mục (Thùng rác, đổi tên) thì báo ở đây; bước chép, xoá báo từng tệp.
        let muc_bao = b.hanh_dong.nguon().filter(|_| td.nghe.is_some() && !theo_tung_tep(&b.hanh_dong));
        let kq = loop {
            if let (Some(n), Some(p)) = (&td.nghe, muc_bao) {
                n.bat_dau(p, 0);
            }
            let kq = lam_mot_buoc(&b.hanh_dong, td);
            if let (Some(n), Some(p)) = (&td.nghe, muc_bao) {
                n.xong(p, kq.as_ref().err().map(String::as_str));
            }
            let Err(e) = &kq else { break kq.map(Some) };
            // Bước hỏng đã dọn phần dở của nó: tiến độ trở về lúc trước bước.
            td.muc_xong.store(muc_truoc, Ordering::Relaxed);
            td.xong.store(xong_truoc, Ordering::Relaxed);
            td.kiem_xong.store(kiem_truoc, Ordering::Relaxed);
            // Không vào được Thùng rác: ứng dụng tự hỏi có xoá hẳn không, không hỏi ở đây.
            if td.da_huy() || thung_rac::la_bi_chan(e) {
                break kq.map(Some);
            }
            // Thư mục nguồn còn tệp vì vừa có tệp bị bỏ qua: giữ lại là đúng, không hỏi.
            if matches!(b.hanh_dong, HanhDong::XoaThuMucRong { .. }) && td.so_bo_qua() > 0 {
                break Ok(None);
            }
            let muc = match &b.hanh_dong {
                HanhDong::Chep { tu, .. } => tu,
                hd => hd.nguon().or(hd.dich()).expect("bước nào cũng có nguồn hoặc đích"),
            };
            match td.hoi(muc, e) {
                Some(TraLoi::ThuLai) => luc = SystemTime::now(),
                Some(TraLoi::BoQua) => {
                    // Phần bỏ qua không còn phải chép: trừ khỏi tổng để thanh tiến độ vẫn tới cuối.
                    if let HanhDong::Chep { tu, .. } | HanhDong::Chuyen { tu, .. } = &b.hanh_dong {
                        if theo_tung_tep(&b.hanh_dong) {
                            let (byte, muc) = win::dem_cay(tu);
                            td.tong.fetch_sub(byte.min(doc(&td.tong)), Ordering::Relaxed);
                            if !tu.is_dir() {
                                td.kiem_tong.fetch_sub(byte.min(doc(&td.kiem_tong)), Ordering::Relaxed);
                            }
                            td.them_muc(muc.saturating_sub(1));
                        }
                    }
                    break Ok(None);
                }
                Some(TraLoi::Dung) | None => break kq.map(Some),
            }
        };
        match kq {
            Ok(None) => td.them_muc(1),
            Ok(Some(v)) => {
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
