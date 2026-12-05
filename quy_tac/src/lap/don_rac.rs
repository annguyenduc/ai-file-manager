//! Lập kế hoạch dọn rác: liệt kê tệp rác theo quy tắc, mỗi tệp một bước "đưa vào Thùng rác".
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use crate::ke_hoach::{Buoc, HanhDong, KeHoach, LoaiViec};
use crate::kiem_tra::hoan_thien;
use crate::rac::{tim_rac, LoaiRac, NhomRac, TepXet};
use crate::tep::{hom_nay, Ngay, TepChon};

/// Bản sao lớn hơn mức này thì không so nội dung (để lập kế hoạch luôn nhanh); bật cờ không chắc.
pub const SO_NOI_DUNG_TOI_DA: u64 = 8 * 1024 * 1024;

/// So nội dung hai tệp cùng cỡ. `None` là không so (quá lớn hoặc không đọc được).
fn cung_noi_dung(a: &Path, b: &Path, co: u64) -> Option<bool> {
    if co > SO_NOI_DUNG_TOI_DA {
        return None;
    }
    let mut ra = BufReader::with_capacity(1 << 16, File::open(a).ok()?);
    let mut rb = BufReader::with_capacity(1 << 16, File::open(b).ok()?);
    let (mut ka, mut kb) = (vec![0u8; 1 << 16], vec![0u8; 1 << 16]);
    loop {
        let na = ra.read(&mut ka).ok()?;
        if na == 0 {
            return Some(true);
        }
        rb.read_exact(&mut kb[..na]).ok()?;
        if ka[..na] != kb[..na] {
            return Some(false);
        }
    }
}

/// Dọn rác trong một thư mục (chỉ tầng trên cùng, không đi vào thư mục con).
pub fn don_rac(thu_muc: &Path) -> Result<KeHoach, loi::LoiLietKe> {
    let muc = loi::liet_ke(thu_muc)?;
    let tep: Vec<TepChon> = muc.iter().map(|m| TepChon::tu_muc(thu_muc, m)).collect();
    Ok(don_rac_tep(&tep, hom_nay(), None))
}

/// Dọn rác trong một danh sách tệp. `chi_nhom` giới hạn loại rác (ví dụ chỉ tệp tạm).
pub fn don_rac_tep(cac_tep: &[TepChon], hom_nay: Ngay, chi_nhom: Option<&[NhomRac]>) -> KeHoach {
    let mut kh = KeHoach::moi(LoaiViec::DonRac);
    let tep: Vec<&TepChon> = cac_tep.iter().filter(|t| !t.la_thu_muc).collect();
    let xet: Vec<TepXet> =
        tep.iter().map(|t| TepXet { ten: t.ten(), kich_thuoc: t.kich_thuoc, ngay_sua: t.ngay() }).collect();
    let mut khac_noi_dung = 0usize;
    for (i, loai) in tim_rac(hom_nay, &xet) {
        if chi_nhom.is_some_and(|ds| !ds.contains(&loai.nhom())) {
            continue;
        }
        let t = tep[i];
        let mut ly_do = loai.ly_do();
        let mut khong_chac = false;
        match &loai {
            LoaiRac::BanSao { ten_goc } => {
                let goc = t.duong_dan.with_file_name(ten_goc);
                match cung_noi_dung(&t.duong_dan, &goc, t.kich_thuoc) {
                    Some(true) => ly_do.push_str(loi::ngon_ngu::tr(", identical content", ", nội dung giống hệt")),
                    Some(false) => {
                        khac_noi_dung += 1;
                        continue; // cùng cỡ nhưng khác nội dung: không phải bản sao
                    }
                    None => {
                        ly_do.push_str(loi::ngon_ngu::tr(". Uncertain because: content not compared (file larger than 8 MB or unreadable)", ". Không chắc vì: chưa so nội dung (tệp lớn hơn 8 MB hoặc không đọc được)"));
                        khong_chac = true;
                    }
                }
            }
            LoaiRac::BoCaiCu { .. } => {
                ly_do.push_str(loi::ngon_ngu::tr(". Uncertain because: this installer may still be needed to reinstall", ". Không chắc vì: có thể vẫn cần bộ cài này để cài lại"));
                khong_chac = true;
            }
            LoaiRac::Rong if t.ten().starts_with('.') || t.ten().starts_with("__") => {
                ly_do.push_str(loi::ngon_ngu::tr(". Uncertain because: empty files like this are sometimes marker files used by programs", ". Không chắc vì: tệp rỗng kiểu này đôi khi là tệp đánh dấu của chương trình"));
                khong_chac = true;
            }
            LoaiRac::TamOffice => {
                ly_do.push_str(loi::ngon_ngu::tr("; if the original document is open this step will fail, so close the document first", "; nếu tài liệu gốc đang mở thì bước này sẽ báo lỗi, hãy đóng tài liệu trước"));
            }
            _ => {}
        }
        kh.buoc.push(Buoc::moi(HanhDong::VaoThungRac { duong: t.duong_dan.clone() }, ly_do, khong_chac));
    }
    if khac_noi_dung > 0 {
        kh.ghi_chu.push(loi::trf!("{} file(s) named like \"X (n)\" with the same size but different content: kept", "{} tệp tên dạng \"X (n)\" cùng cỡ nhưng khác nội dung: giữ lại", khac_noi_dung));
    }
    if kh.buoc.is_empty() {
        kh.ghi_chu.push(loi::ngon_ngu::tr("No junk files found", "Không thấy tệp rác").into());
    }
    hoan_thien(&mut kh);
    kh
}

#[cfg(test)]
mod kiem_thu {
    use super::*;
    use crate::rac::ung_vien_goc;
    use crate::thu_tam::ThuMucTam;

    #[test]
    fn ung_vien_ten_goc() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        assert_eq!(ung_vien_goc("bao cao - copy.docx"), ["bao cao.docx"]);
        assert_eq!(ung_vien_goc("bao cao - copy (2).docx"), ["bao cao - copy.docx", "bao cao.docx"]);
        assert_eq!(ung_vien_goc("bao cao (1).docx"), ["bao cao.docx"]);
        assert_eq!(ung_vien_goc("bao cao(3).docx"), ["bao cao.docx"]);
        assert_eq!(ung_vien_goc("bao cao - bản sao.docx"), ["bao cao.docx"]);
        assert!(ung_vien_goc("bao cao.docx").is_empty());
        assert!(ung_vien_goc("(1).docx").is_empty());
        assert!(ung_vien_goc("bao cao (ban nhap).docx").is_empty());
    }

    #[test]
    fn nhan_ra_ban_chep_thua() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        let tam = ThuMucTam::moi("don_rac_ban_chep");
        let ghi = |ten: &str, nd: &[u8]| std::fs::write(tam.p(ten), nd).unwrap();
        ghi("Hop dong.docx", b"noi dung hop dong");
        ghi("Hop dong - Copy.docx", b"noi dung hop dong");
        ghi("Hop dong - Copy (2).docx", b"noi dung hop dong");
        ghi("Hop dong (1).docx", b"noi dung hop dong");
        // Cùng cỡ nhưng khác nội dung: giữ lại.
        ghi("Hop dong (2).docx", b"NOI DUNG HOP DONG");
        // Không có tệp gốc cùng tên: giữ lại.
        ghi("Bien ban - Copy.pdf", b"bien ban");
        // Khác cỡ với tệp gốc: giữ lại.
        ghi("Bang gia.xlsx", b"gia cu");
        ghi("Bang gia - Copy.xlsx", b"gia moi hon");
        let kh = don_rac(&tam.0).unwrap();
        let mut ten: Vec<String> =
            kh.buoc.iter().map(|b| b.hanh_dong.nguon().unwrap().file_name().unwrap().to_string_lossy().into_owned()).collect();
        ten.sort();
        assert_eq!(ten, ["Hop dong (1).docx", "Hop dong - Copy (2).docx", "Hop dong - Copy.docx"], "{kh}");
        assert!(kh.buoc.iter().all(|b| !b.khong_chac && b.ly_do.contains("giống hệt")), "{kh}");
        assert!(kh.ghi_chu.iter().any(|g| g.starts_with("1 tệp")), "{:?}", kh.ghi_chu);
    }

    #[test]
    fn ban_chep_lon_danh_dau_chua_chac() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        let tam = ThuMucTam::moi("don_rac_ban_chep_lon");
        let nd = vec![7u8; (SO_NOI_DUNG_TOI_DA + 1) as usize];
        std::fs::write(tam.p("Phim.mp4"), &nd).unwrap();
        std::fs::write(tam.p("Phim - Copy.mp4"), &nd).unwrap();
        let kh = don_rac(&tam.0).unwrap();
        assert_eq!(kh.buoc.len(), 1, "{kh}");
        assert!(kh.buoc[0].khong_chac && kh.buoc[0].ly_do.contains("chưa so nội dung"), "{kh}");
    }
}
