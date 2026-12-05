//! Đề xuất tên chuẩn `YYYY-MM <mô tả>.<đuôi>` cho một tên tệp. Hàm thuần, không đụng đĩa.
//!
//! Chỉ làm phần máy móc: tiền tố năm-tháng, bỏ hậu tố rác và ngày đã ghi, gộp khoảng trắng,
//! đổi gạch dưới thành dấu cách, viết hoa chữ đầu, viết thường đuôi. KHÔNG thêm dấu tiếng Việt:
//! tên gõ không dấu thì giữ không dấu.

use super::hau_to::{bo_gach_noi, bo_ngoac_rac, la_rac_don, rac_cuoi, tach_chu};
use super::ngay::{xoa_ngay, NgayTrongTen};
use super::tach::{duoi_goc, ghep_ten, tach_duoi, tien_to_chuan};
use crate::tep::Ngay;
use crate::van_ban::{bo_dau, la_chu_viet_tat, nfc, viet_hoa_dau};

/// Lấy tiền tố năm-tháng từ đâu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NguonNgay {
    /// Theo ngày sửa của tệp (đúng đặc tả pha 2). Tên ghi tháng khác thì bật cờ không chắc.
    #[default]
    NgaySua,
    /// Ưu tiên năm-tháng ghi trong tên; tên không ghi thì dùng ngày sửa.
    UuTienTen,
}

/// Kết quả đề xuất cho một tên.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeXuatTen {
    pub ten_moi: String,
    /// Những gì đã đổi, để ghép thành lý do.
    pub thay_doi: Vec<String>,
    /// Vì sao quy tắc không chắc; rỗng là chắc.
    pub canh_bao: Vec<String>,
}

impl DeXuatTen {
    pub fn khong_chac(&self) -> bool {
        !self.canh_bao.is_empty()
    }
}

/// Phần mô tả đã làm sạch.
pub struct MoTa {
    pub chu: String,
    pub ngay: Vec<NgayTrongTen>,
    pub da_bo: Vec<String>,
    pub canh_bao: Vec<String>,
}

/// Làm sạch phần mô tả (tên đã bỏ đuôi): bỏ ngày, bỏ hậu tố rác, viết hoa chữ đầu.
pub fn mo_ta(goc: &str) -> MoTa {
    let mut da_bo: Vec<String> = Vec::new();
    let mut canh_bao: Vec<String> = Vec::new();
    let mut s = nfc(goc).to_lowercase();
    s = s.replace(['_', '+'], " ").replace(['–', '—'], "-");
    // Tên chỉ dùng dấu chấm làm dấu cách (bao.cao.tien.do)
    if !s.contains(' ') && !s.contains('-') && s.matches('.').count() >= 2 {
        s = s.replace('.', " ");
    }
    let tho = tach_chu(&s.replace('-', " "));
    let (s1, ngoac) = bo_ngoac_rac(&s);
    da_bo.extend(ngoac);
    let (s2, ngay) = xoa_ngay(&s1);
    let mut chu = tach_chu(&bo_gach_noi(&s2));
    // Tiền tố "copy of", "bản sao của"
    let kd: Vec<String> = chu.iter().map(|c| bo_dau(c)).collect();
    if kd.len() > 2 && kd[0] == "copy" && kd[1] == "of" {
        da_bo.extend(chu.drain(..2));
    } else if kd.len() > 3 && kd[0] == "ban" && kd[1] == "sao" && kd[2] == "cua" {
        da_bo.extend(chu.drain(..3));
    }
    loop {
        let (k, khong_chac) = rac_cuoi(&chu);
        if k == 0 || k > chu.len() {
            break;
        }
        let bo: Vec<String> = chu.split_off(chu.len() - k);
        if khong_chac {
            canh_bao.push(loi::trf!("removed \"{}\" at the end; it may be part of the name's meaning", "bỏ chữ \"{}\" ở cuối; chữ này có thể là một phần nghĩa của tên", bo.join(" ")));
        }
        da_bo.push(bo.join(" "));
    }
    chu.retain(|c| {
        let rac = la_rac_don(c);
        if rac {
            da_bo.push(c.clone());
        }
        !rac
    });
    if chu.is_empty() {
        chu = tho; // tên chỉ toàn rác: giữ lại nguyên để không ra tên rỗng
        da_bo.clear();
        canh_bao.push(loi::ngon_ngu::tr("the name only has junk suffixes or dates; the words are kept", "tên chỉ có hậu tố rác hoặc ngày; giữ nguyên các chữ").into());
    }
    // Chữ viết tắt (UBND, BIM) xen giữa chữ thường sẽ bị viết thường theo đặc tả: bật cờ.
    // Tên viết hoa gần hết ("BAO CAO TIEN DO t9") là gõ hoa cả tên, không phải viết tắt.
    let manh: Vec<&str> = goc.split(|c: char| !c.is_alphanumeric()).collect();
    let so_tat = manh.iter().filter(|t| la_chu_viet_tat(t)).count();
    let so_thuong = manh
        .iter()
        .filter(|t| t.chars().filter(|c| c.is_alphabetic()).count() >= 2 && t.chars().skip(1).all(|c| !c.is_uppercase()))
        .count();
    if so_tat > 0 && so_tat < so_thuong {
        for t in manh {
            if la_chu_viet_tat(t) && chu.contains(&t.to_lowercase()) {
                canh_bao.push(loi::trf!("abbreviation \"{}\" is lowercased by the rule", "chữ viết tắt \"{}\" bị viết thường theo quy tắc", t));
            }
        }
    }
    MoTa { chu: viet_hoa_dau(&chu.join(" ")), ngay, da_bo, canh_bao }
}

fn thang_trong_ten(ngay: &[NgayTrongTen]) -> (Option<(i32, u32)>, Option<u32>) {
    let du = ngay.iter().find_map(|n| Some((n.nam?, n.thang?)));
    let thang = ngay.iter().find_map(|n| n.thang);
    (du, thang)
}

/// Đề xuất tên chuẩn cho một tên tệp, với ngày sửa (giờ địa phương) nếu biết.
pub fn de_xuat_ten(ten: &str, ngay_sua: Option<Ngay>, nguon: NguonNgay) -> DeXuatTen {
    let ten = nfc(ten.trim());
    let (goc, duoi) = tach_duoi(&ten);
    let mut thay_doi: Vec<String> = Vec::new();
    let mut canh_bao: Vec<String> = Vec::new();

    // Tên đã có tiền tố chuẩn do người dùng đặt: giữ tiền tố đó.
    let (tien_to, mt) = if let Some((nam, thang, con_lai)) = tien_to_chuan(&goc) {
        (Some(format!("{:04}-{:02}", nam, thang)), mo_ta(con_lai))
    } else {
        let mt = mo_ta(&goc);
        let (du, thang) = thang_trong_ten(&mt.ngay);
        let tt = match (nguon, du, ngay_sua) {
            (NguonNgay::UuTienTen, Some((nam, th)), _) => {
                thay_doi.push(loi::trf!("added prefix {:04}-{:02} taken from the name", "thêm tiền tố {:04}-{:02} lấy từ tên", nam, th));
                Some(format!("{:04}-{:02}", nam, th))
            }
            (NguonNgay::UuTienTen, None, Some(ns)) if thang.is_some() => {
                let th = thang.unwrap();
                let nam = if th > ns.thang { ns.nam - 1 } else { ns.nam };
                canh_bao.push(loi::trf!("the name only gives month {}; year {} inferred from the modified date", "tên chỉ ghi tháng {}; năm {} suy ra từ ngày sửa", th, nam));
                Some(format!("{:04}-{:02}", nam, th))
            }
            (_, _, Some(ns)) => {
                thay_doi.push(loi::trf!("added prefix {} taken from the modified date", "thêm tiền tố {} lấy từ ngày sửa", ns.nam_thang()));
                let lech_thang = thang.is_some_and(|t| t != ns.thang);
                let lech_nam = du.is_some_and(|(n, _)| n != ns.nam);
                if lech_thang || lech_nam {
                    let ghi: Vec<&str> = mt.ngay.iter().map(|n| n.van_ban.as_str()).collect();
                    canh_bao.push(loi::trf!("the name says \"{}\" but the modified date is {}", "tên ghi \"{}\" nhưng ngày sửa là {}", ghi.join(", "), ns.nam_thang()));
                }
                Some(ns.nam_thang())
            }
            (_, Some((nam, th)), None) => {
                thay_doi.push(loi::trf!("added prefix {:04}-{:02} taken from the name (modified date unreadable)", "thêm tiền tố {:04}-{:02} lấy từ tên (không đọc được ngày sửa)", nam, th));
                Some(format!("{:04}-{:02}", nam, th))
            }
            (_, None, None) => {
                canh_bao.push(loi::ngon_ngu::tr("the modified date couldn't be read; no year-month prefix added", "không đọc được ngày sửa; chưa thêm tiền tố năm-tháng").into());
                None
            }
        };
        (tt, mt)
    };

    let ngay_ghi: Vec<&str> = mt.ngay.iter().map(|n| n.van_ban.as_str()).collect();
    if !ngay_ghi.is_empty() {
        thay_doi.push(loi::trf!("removed dates written in the name: {}", "bỏ ngày đã ghi trong tên: {}", ngay_ghi.join(", ")));
    }
    if !mt.da_bo.is_empty() {
        thay_doi.push(loi::trf!("removed suffixes: {}", "bỏ hậu tố: {}", mt.da_bo.join(", ")));
    }
    if goc.contains('_') {
        thay_doi.push(loi::ngon_ngu::tr("replaced underscores with spaces", "đổi gạch dưới thành dấu cách").into());
    }
    let ten_moi = ghep_ten(tien_to.as_deref().unwrap_or(""), &mt.chu, &duoi);
    if duoi_goc(&ten).is_some_and(|d| duoi.as_deref().is_some_and(|m| m != d)) {
        thay_doi.push(loi::ngon_ngu::tr("lowercased the extension", "viết thường đuôi").into());
    }
    canh_bao.extend(mt.canh_bao);
    DeXuatTen { ten_moi, thay_doi, canh_bao }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn khong_them_dau() {
        let d = de_xuat_ten("BAO CAO TIEN DO t9-final.docx", Some(Ngay::moi(2026, 9, 30)), NguonNgay::NgaySua);
        assert_eq!(d.ten_moi, "2026-09 Bao cao tien do.docx");
        assert!(!d.khong_chac());
    }

    #[test]
    fn lech_thang_bat_co() {
        let d = de_xuat_ten("Bao cao thang 10.docx", Some(Ngay::moi(2026, 11, 2)), NguonNgay::NgaySua);
        assert_eq!(d.ten_moi, "2026-11 Bao cao.docx");
        assert!(d.khong_chac());
        let d = de_xuat_ten("Bao cao thang 10-2026.docx", Some(Ngay::moi(2026, 11, 2)), NguonNgay::UuTienTen);
        assert_eq!(d.ten_moi, "2026-10 Bao cao.docx");
    }

    #[test]
    fn giu_tien_to_co_san() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        let d = de_xuat_ten("2026-09 Nhật ký công trường.docx", Some(Ngay::moi(2026, 11, 2)), NguonNgay::NgaySua);
        assert_eq!(d.ten_moi, "2026-09 Nhật ký công trường.docx");
    }
}
