//! Quy tắc nhận ra tệp rác (hàm thuần, theo đặc tả pha 2), đúng sáu loại:
//! (a) tệp tạm của Office `~$...`; (b) đuôi .tmp .crdownload .part .bak; (c) Thumbs.db, .DS_Store;
//! (d) tệp 0 byte; (e) bản sao `X (n).đuôi`, `X(n).đuôi`, `X - Copy.đuôi`, `X - Copy (n).đuôi`,
//! `X - Bản sao.đuôi` khi có `X.đuôi` cùng cỡ; (f) bộ cài .exe/.msi cũ hơn 90 ngày.
use std::collections::HashMap;

use crate::tep::Ngay;
use crate::van_ban::nfc;

/// Nhóm rác (không kèm chi tiết), để lọc theo câu lệnh ("xoá tệp tạm" chỉ lấy a, b, c).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NhomRac {
    TamOffice,
    DuoiTam,
    HeThong,
    Rong,
    BanSao,
    BoCaiCu,
}

/// Một kết luận rác kèm chi tiết.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoaiRac {
    TamOffice,
    DuoiTam(String),
    HeThong,
    Rong,
    BanSao { ten_goc: String },
    BoCaiCu { so_ngay: i64 },
}

impl LoaiRac {
    pub fn nhom(&self) -> NhomRac {
        match self {
            LoaiRac::TamOffice => NhomRac::TamOffice,
            LoaiRac::DuoiTam(_) => NhomRac::DuoiTam,
            LoaiRac::HeThong => NhomRac::HeThong,
            LoaiRac::Rong => NhomRac::Rong,
            LoaiRac::BanSao { .. } => NhomRac::BanSao,
            LoaiRac::BoCaiCu { .. } => NhomRac::BoCaiCu,
        }
    }

    pub fn ly_do(&self) -> String {
        match self {
            LoaiRac::TamOffice => loi::ngon_ngu::tr("Office temporary/lock file (name starts with ~$); Office re-creates it when needed", "Tệp tạm/khoá của Office (tên bắt đầu bằng ~$); Office tự tạo lại khi cần").into(),
            LoaiRac::DuoiTam(d) => loi::trf!("Temporary or partly downloaded file (.{} extension)", "Tệp tạm hoặc tải dở (đuôi .{})", d),
            LoaiRac::HeThong => loi::ngon_ngu::tr("Auto-generated system file (thumbnail cache or macOS)", "Tệp hệ thống tự sinh (ảnh thu nhỏ hoặc của macOS)").into(),
            LoaiRac::Rong => loi::ngon_ngu::tr("Empty file (0 bytes)", "Tệp rỗng (0 byte)").into(),
            LoaiRac::BanSao { ten_goc } => loi::trf!("Copy of \"{}\" (same size)", "Bản sao của \"{}\" (cùng cỡ)", ten_goc),
            LoaiRac::BoCaiCu { so_ngay } => loi::trf!("Installer downloaded {} days ago (over 90 days)", "Bộ cài đã tải về {} ngày trước (hơn 90 ngày)", so_ngay),
        }
    }
}

/// Một tệp để xét.
#[derive(Debug, Clone)]
pub struct TepXet {
    pub ten: String,
    pub kich_thuoc: u64,
    pub ngay_sua: Option<Ngay>,
}

/// Bỏ một lớp hậu tố bản chép ở cuối phần tên (đã viết thường, không đuôi): ` (n)`, `(n)`,
/// ` - copy`, ` - bản sao` (Windows tiếng Việt), ` - ban sao`. Không có thì `None`.
fn bo_mot_lop(goc: &str) -> Option<&str> {
    if let Some(trong) = goc.strip_suffix(')') {
        if let Some(mo) = trong.rfind('(') {
            let so = &trong[mo + 1..];
            if !so.is_empty() && so.chars().all(|c| c.is_ascii_digit()) {
                let truoc = trong[..mo].trim_end();
                return (!truoc.is_empty()).then_some(truoc);
            }
        }
    }
    for hau_to in [" - copy", " - bản sao", " - ban sao"] {
        if let Some(truoc) = goc.strip_suffix(hau_to) {
            return (!truoc.trim().is_empty()).then_some(truoc);
        }
    }
    None
}

/// Các tên gốc có thể của một bản chép (tên đã viết thường), gần nhất trước:
/// `x - copy (2).pdf` cho `["x - copy.pdf", "x.pdf"]`; `x (1).pdf` cho `["x.pdf"]`.
pub fn ung_vien_goc(ten_thuong: &str) -> Vec<String> {
    let (mut goc, duoi) = match ten_thuong.rfind('.') {
        Some(vt) if vt > 0 => (&ten_thuong[..vt], &ten_thuong[vt..]),
        _ => (ten_thuong, ""),
    };
    let mut ra = Vec::new();
    while let Some(truoc) = bo_mot_lop(goc) {
        ra.push(format!("{}{}", truoc, duoi));
        goc = truoc;
    }
    ra
}

/// Nếu tên (đã viết thường) là bản chép kiểu `X (n).đuôi`, `X - Copy.đuôi`, `X - Copy (n).đuôi`
/// thì trả về tên gốc gần nhất (bỏ một lớp hậu tố).
pub fn ten_goc_cua_ban_sao(ten_thuong: &str) -> Option<String> {
    ung_vien_goc(ten_thuong).into_iter().next()
}

/// Xét một danh sách tệp; trả về (chỉ số tệp, loại rác) theo thứ tự danh sách.
pub fn tim_rac(hom_nay: Ngay, tep: &[TepXet]) -> Vec<(usize, LoaiRac)> {
    let thuong: Vec<String> = tep.iter().map(|t| nfc(&t.ten).to_lowercase()).collect();
    let mut theo_ten: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, t) in thuong.iter().enumerate() {
        theo_ten.entry(t.as_str()).or_default().push(i);
    }
    let nay = hom_nay.so_ngay();
    let mut kq = Vec::new();
    for (i, t) in tep.iter().enumerate() {
        let ten = thuong[i].as_str();
        let duoi = match ten.rfind('.') {
            Some(vt) => &ten[vt + 1..],
            None => "",
        };
        let loai = if ten.starts_with("~$") {
            Some(LoaiRac::TamOffice)
        } else if matches!(duoi, "tmp" | "crdownload" | "part" | "bak") {
            Some(LoaiRac::DuoiTam(duoi.to_string()))
        } else if ten == "thumbs.db" || ten == ".ds_store" {
            Some(LoaiRac::HeThong)
        } else if t.kich_thuoc == 0 {
            Some(LoaiRac::Rong)
        } else {
            let ban_sao = ung_vien_goc(ten).into_iter().find_map(|goc| {
                let ds = theo_ten.get(goc.as_str())?;
                let j = *ds.iter().find(|&&j| j != i && tep[j].kich_thuoc == t.kich_thuoc)?;
                Some(LoaiRac::BanSao { ten_goc: tep[j].ten.clone() })
            });
            ban_sao.or_else(|| {
                if !matches!(duoi, "exe" | "msi") {
                    return None;
                }
                let so_ngay = nay - t.ngay_sua?.so_ngay();
                (so_ngay > 90).then_some(LoaiRac::BoCaiCu { so_ngay })
            })
        };
        if let Some(l) = loai {
            kq.push((i, l));
        }
    }
    kq
}
