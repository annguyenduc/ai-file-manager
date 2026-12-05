//! Nhật ký áp dụng: ghi đúng những gì đã làm trên đĩa để hoàn tác. Ghi/đọc được dạng văn bản
//! (mỗi dòng một việc, cột cách nhau bằng TAB) để ứng dụng lưu lại sau khi tắt mở.
//!
//! Dòng Thùng rác: `THUNG_RAC<TAB><đường dẫn gốc>[<TAB>FILETIME=<thời điểm xoá>]`, thời điểm xoá là
//! số FILETIME (100 ns từ 1601-01-01 UTC) đọc từ chính mục trong Thùng rác. Dòng dạng cũ
//! (`THUNG_RAC<TAB>gốc<TAB>...\$R...<TAB>...\$I...`) vẫn đọc được, thành `trong_thung: None`.
use std::fmt;
use std::path::PathBuf;

use super::thung_rac::BanTrongThung;
use crate::ke_hoach::HanhDong;

/// Một việc đã làm xong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViecDaLam {
    DoiTen { tu: PathBuf, den: PathBuf },
    Chuyen { tu: PathBuf, den: PathBuf },
    TaoThuMuc { duong: PathBuf },
    /// `trong_thung` là `None` khi không tìm lại được bản trong Thùng rác (khi đó người dùng
    /// phải tự khôi phục từ Thùng rác).
    VaoThungRac { duong: PathBuf, trong_thung: Option<BanTrongThung> },
    Chep { tu: PathBuf, den: PathBuf },
    TaoTep { duong: PathBuf },
    /// Đã xoá vĩnh viễn: ghi lại để báo, không hoàn tác được.
    XoaVinhVien { duong: PathBuf },
    /// Đã xoá thư mục rỗng (nguồn sau khi chuyển gộp). Hoàn tác: tạo lại.
    XoaThuMucRong { duong: PathBuf },
    /// Đã tạo tệp có nội dung cho sẵn: cỡ và băm FNV-1a của nội dung (hoàn tác chỉ xoá khi tệp
    /// chưa đổi). `noi_dung` chỉ giữ trong bộ nhớ (để làm lại); nhật ký đọc từ đĩa thì rỗng.
    TaoTepMau { duong: PathBuf, co: u64, bam: u64, noi_dung: Vec<u8> },
    TaoLoiTat { duong: PathBuf, dich: PathBuf },
    NenZip { cac_muc: Vec<PathBuf>, den: PathBuf },
    GiaiNen { tu: PathBuf, den: PathBuf },
}

impl fmt::Display for ViecDaLam {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ViecDaLam::DoiTen { tu, den } => f.write_str(&loi::trf!("Renamed {} to {}", "Đã đổi tên {} thành {}", tu.display(), den.display())),
            ViecDaLam::Chuyen { tu, den } => f.write_str(&loi::trf!("Moved {} to {}", "Đã chuyển {} tới {}", tu.display(), den.display())),
            ViecDaLam::TaoThuMuc { duong } => f.write_str(&loi::trf!("Created folder {}", "Đã tạo thư mục {}", duong.display())),
            ViecDaLam::VaoThungRac { duong, .. } => f.write_str(&loi::trf!("Moved {} to the Recycle Bin", "Đã đưa {} vào Thùng rác", duong.display())),
            ViecDaLam::Chep { tu, den } => f.write_str(&loi::trf!("Copied {} as {}", "Đã chép {} thành {}", tu.display(), den.display())),
            ViecDaLam::TaoTep { duong } => f.write_str(&loi::trf!("Created file {}", "Đã tạo tệp {}", duong.display())),
            ViecDaLam::XoaVinhVien { duong } => f.write_str(&loi::trf!("Permanently deleted {}", "Đã xoá vĩnh viễn {}", duong.display())),
            ViecDaLam::XoaThuMucRong { duong } => f.write_str(&loi::trf!("Deleted empty folder {}", "Đã xoá thư mục rỗng {}", duong.display())),
            ViecDaLam::TaoTepMau { duong, .. } => f.write_str(&loi::trf!("Created file {}", "Đã tạo tệp {}", duong.display())),
            ViecDaLam::TaoLoiTat { duong, .. } => f.write_str(&loi::trf!("Created shortcut {}", "Đã tạo lối tắt {}", duong.display())),
            ViecDaLam::NenZip { den, .. } => f.write_str(&loi::trf!("Compressed to {}", "Đã nén thành {}", den.display())),
            ViecDaLam::GiaiNen { den, .. } => f.write_str(&loi::trf!("Extracted to {}", "Đã giải nén vào {}", den.display())),
        }
    }
}

/// Bước hỏng: chỉ số trong kế hoạch, bước đó, câu báo lỗi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoiBuoc {
    pub chi_so: usize,
    pub hanh_dong: HanhDong,
    pub thong_bao: String,
}

/// Nhật ký của một lần áp dụng.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NhatKy {
    /// Các việc đã làm xong, theo thứ tự.
    pub da_lam: Vec<ViecDaLam>,
    /// Bước hỏng (đã dừng tại đó, các bước sau chưa làm).
    pub loi: Option<LoiBuoc>,
    /// Tổng số bước của kế hoạch.
    pub so_buoc: usize,
    /// Người dùng đã huỷ giữa chừng (các bước đã xong vẫn ở `da_lam`, hoàn tác được).
    pub da_huy: bool,
}

impl NhatKy {
    /// Làm đủ mọi bước, không lỗi.
    pub fn tron_ven(&self) -> bool {
        self.loi.is_none() && self.da_lam.len() == self.so_buoc
    }

    /// Có việc nào hoàn tác được không (xoá vĩnh viễn thì không).
    pub fn hoan_tac_duoc(&self) -> bool {
        self.da_lam.iter().any(|v| !matches!(v, ViecDaLam::XoaVinhVien { .. }))
    }

    /// Ghi ra văn bản để lưu (mỗi dòng một việc).
    pub fn ghi_van_ban(&self) -> String {
        let mut s = format!("SO_BUOC\t{}\n", self.so_buoc);
        for v in &self.da_lam {
            let dong = match v {
                ViecDaLam::DoiTen { tu, den } => format!("DOI_TEN\t{}\t{}", tu.display(), den.display()),
                ViecDaLam::Chuyen { tu, den } => format!("CHUYEN\t{}\t{}", tu.display(), den.display()),
                ViecDaLam::TaoThuMuc { duong } => format!("TAO_THU_MUC\t{}", duong.display()),
                ViecDaLam::VaoThungRac { duong, trong_thung: Some(b) } => {
                    format!("THUNG_RAC\t{}\tFILETIME={}", duong.display(), b.luc_xoa)
                }
                ViecDaLam::VaoThungRac { duong, trong_thung: None } => format!("THUNG_RAC\t{}", duong.display()),
                ViecDaLam::Chep { tu, den } => format!("CHEP\t{}\t{}", tu.display(), den.display()),
                ViecDaLam::TaoTep { duong } => format!("TAO_TEP\t{}", duong.display()),
                ViecDaLam::XoaVinhVien { duong } => format!("XOA_VINH_VIEN\t{}", duong.display()),
                ViecDaLam::XoaThuMucRong { duong } => format!("XOA_TM_RONG\t{}", duong.display()),
                ViecDaLam::TaoTepMau { duong, co, bam, .. } => format!("TAO_TEP_MAU\t{}\t{}\t{:016x}", duong.display(), co, bam),
                ViecDaLam::TaoLoiTat { duong, dich } => format!("TAO_LOI_TAT\t{}\t{}", duong.display(), dich.display()),
                ViecDaLam::NenZip { cac_muc, den } => {
                    let mut d = format!("NEN_ZIP\t{}", den.display());
                    for m in cac_muc {
                        d.push('\t');
                        d.push_str(&m.display().to_string());
                    }
                    d
                }
                ViecDaLam::GiaiNen { tu, den } => format!("GIAI_NEN\t{}\t{}", tu.display(), den.display()),
            };
            s.push_str(&dong);
            s.push('\n');
        }
        s
    }

    /// Đọc lại văn bản do `ghi_van_ban` tạo. Dòng hỏng thì trả None. (Không lưu phần lỗi.)
    pub fn doc_van_ban(s: &str) -> Option<NhatKy> {
        let mut nk = NhatKy::default();
        for dong in s.lines().filter(|d| !d.trim().is_empty()) {
            let cot: Vec<&str> = dong.split('\t').collect();
            let p = |i: usize| cot.get(i).map(PathBuf::from);
            let v = match cot[0] {
                "SO_BUOC" => {
                    nk.so_buoc = cot.get(1)?.parse().ok()?;
                    continue;
                }
                "DOI_TEN" => ViecDaLam::DoiTen { tu: p(1)?, den: p(2)? },
                "CHUYEN" => ViecDaLam::Chuyen { tu: p(1)?, den: p(2)? },
                "TAO_THU_MUC" => ViecDaLam::TaoThuMuc { duong: p(1)? },
                "CHEP" => ViecDaLam::Chep { tu: p(1)?, den: p(2)? },
                "TAO_TEP" => ViecDaLam::TaoTep { duong: p(1)? },
                "XOA_VINH_VIEN" => ViecDaLam::XoaVinhVien { duong: p(1)? },
                "XOA_TM_RONG" => ViecDaLam::XoaThuMucRong { duong: p(1)? },
                "TAO_TEP_MAU" => ViecDaLam::TaoTepMau {
                    duong: p(1)?,
                    co: cot.get(2)?.parse().ok()?,
                    bam: u64::from_str_radix(cot.get(3)?, 16).ok()?,
                    noi_dung: Vec::new(),
                },
                "TAO_LOI_TAT" => ViecDaLam::TaoLoiTat { duong: p(1)?, dich: p(2)? },
                "NEN_ZIP" => ViecDaLam::NenZip { den: p(1)?, cac_muc: cot[2..].iter().map(PathBuf::from).collect() },
                "GIAI_NEN" => ViecDaLam::GiaiNen { tu: p(1)?, den: p(2)? },
                "THUNG_RAC" => ViecDaLam::VaoThungRac {
                    duong: p(1)?,
                    // Dạng cũ ghi đường dẫn `$R`/`$I`: không dùng nữa, coi như không tìm lại được.
                    trong_thung: match cot.get(2).and_then(|c| c.strip_prefix("FILETIME=")) {
                        Some(so) => Some(BanTrongThung { luc_xoa: so.trim().parse().ok()? }),
                        None => None,
                    },
                },
                _ => return None,
            };
            nk.da_lam.push(v);
        }
        Some(nk)
    }
}
