//! Writes a plan to text and back, to hand a job to another process (the separate job window).
//! One step per line, columns separated by TAB, like the log (`nhat_ky.rs`).
//! Ghi kế hoạch ra văn bản và đọc lại, để giao việc cho tiến trình khác (cửa sổ việc tách rời).
//! Mỗi dòng một bước, cột cách nhau bằng TAB, như nhật ký (`nhat_ky.rs`).
use std::path::{Path, PathBuf};

use crate::ke_hoach::{Buoc, HanhDong, KeHoach, LoaiViec};

/// `None` when the plan has a step that is not handed over (new file from a template...) or a name
/// that text cannot hold exactly: such a job stays in the app.
/// `None` khi kế hoạch có bước không giao được (tệp mới từ mẫu...) hoặc có tên mà văn bản không
/// giữ nguyên được: việc đó làm ngay trong ứng dụng.
pub fn ghi(kh: &KeHoach) -> Option<String> {
    fn chu(p: &Path) -> Option<&str> {
        p.to_str().filter(|s| !s.contains(['\t', '\n', '\r']))
    }
    let mut s = String::new();
    for b in &kh.buoc {
        let (ten, a, c) = match &b.hanh_dong {
            HanhDong::DoiTen { tu, den } => ("DOI_TEN", tu, Some(den)),
            HanhDong::Chuyen { tu, den } => ("CHUYEN", tu, Some(den)),
            HanhDong::Chep { tu, den } => ("CHEP", tu, Some(den)),
            HanhDong::TaoThuMuc { duong } => ("TAO_THU_MUC", duong, None),
            HanhDong::VaoThungRac { duong } => ("THUNG_RAC", duong, None),
            HanhDong::XoaVinhVien { duong } => ("XOA_VINH_VIEN", duong, None),
            HanhDong::XoaThuMucRong { duong } => ("XOA_TM_RONG", duong, None),
            HanhDong::TaoTep { .. } | HanhDong::TaoTepMau { .. } | HanhDong::TaoLoiTat { .. } | HanhDong::NenZip { .. } | HanhDong::GiaiNen { .. } => return None,
        };
        s.push_str(ten);
        s.push('\t');
        s.push_str(chu(a)?);
        if let Some(c) = c {
            s.push('\t');
            s.push_str(chu(c)?);
        }
        s.push('\n');
    }
    Some(s)
}

/// Reads what [`ghi`] wrote; any unknown line makes the whole plan `None` (never a partial plan).
/// Đọc lại chữ do [`ghi`] tạo; có dòng lạ thì cả kế hoạch là `None` (không bao giờ làm một phần).
pub fn doc(s: &str) -> Option<KeHoach> {
    let mut kh = KeHoach::moi(LoaiViec::ThaoTacTep);
    for dong in s.lines().filter(|d| !d.is_empty()) {
        let cot: Vec<&str> = dong.split('\t').collect();
        let p = |i: usize| cot.get(i).filter(|c| !c.is_empty()).map(PathBuf::from);
        let hd = match (cot[0], cot.len()) {
            ("DOI_TEN", 3) => HanhDong::DoiTen { tu: p(1)?, den: p(2)? },
            ("CHUYEN", 3) => HanhDong::Chuyen { tu: p(1)?, den: p(2)? },
            ("CHEP", 3) => HanhDong::Chep { tu: p(1)?, den: p(2)? },
            ("TAO_THU_MUC", 2) => HanhDong::TaoThuMuc { duong: p(1)? },
            ("THUNG_RAC", 2) => HanhDong::VaoThungRac { duong: p(1)? },
            ("XOA_VINH_VIEN", 2) => HanhDong::XoaVinhVien { duong: p(1)? },
            ("XOA_TM_RONG", 2) => HanhDong::XoaThuMucRong { duong: p(1)? },
            _ => return None,
        };
        kh.buoc.push(Buoc::moi(hd, "", false));
    }
    Some(kh)
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn ghi_doc_du_va_khong_lam_mot_phan() {
        let d = |s: &str| PathBuf::from(s);
        let mut kh = KeHoach::moi(LoaiViec::ThaoTacTep);
        for hd in [
            HanhDong::VaoThungRac { duong: d(r"D:\Phim\cũ.mkv") },
            HanhDong::Chep { tu: d(r"C:\a b\mới.mkv"), den: d(r"D:\Phim\cũ.mkv") },
            HanhDong::Chuyen { tu: d(r"C:\x"), den: d(r"\\may\chia\x") },
            HanhDong::XoaThuMucRong { duong: d(r"C:\rỗng") },
            HanhDong::XoaVinhVien { duong: d(r"F:\bỏ") },
        ] {
            kh.buoc.push(Buoc::moi(hd, "", false));
        }
        let chu = ghi(&kh).unwrap();
        assert_eq!(doc(&chu).unwrap(), kh);
        assert!(doc(&format!("{chu}LA\tx\n")).is_none());
        assert!(doc("CHEP\tC:\\a\n").is_none());
        kh.buoc.push(Buoc::moi(HanhDong::TaoTep { duong: d(r"C:\t") }, "", false));
        assert!(ghi(&kh).is_none());
    }
}
