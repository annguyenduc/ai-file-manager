//! Lập kế hoạch chuẩn hoá tên cho các tệp đã chọn. Chỉ đọc đĩa để kiểm xung đột.
use crate::ke_hoach::{Buoc, HanhDong, KeHoach, LoaiViec};
use crate::kiem_tra::hoan_thien;
use crate::ten::{de_xuat_ten, la_ten_may_anh, NguonNgay};
use crate::tep::TepChon;

/// Ghép lý do từ những gì đã đổi và các cảnh báo.
pub(crate) fn ghep_ly_do(thay_doi: &[String], canh_bao: &[String]) -> String {
    let mut s = if thay_doi.is_empty() { loi::ngon_ngu::tr("Normalize the spelling", "Chuẩn hoá cách viết").to_string() } else { thay_doi.join("; ") };
    s = crate::van_ban::viet_hoa_dau(&s);
    if !canh_bao.is_empty() {
        s.push_str(loi::ngon_ngu::tr(". Uncertain because: ", ". Không chắc vì: "));
        s.push_str(&canh_bao.join("; "));
    }
    s
}

/// Tệp tạm, tệp hệ thống: đổi tên chúng vô ích hoặc làm hỏng chương trình đang dùng chúng.
fn la_tep_tam_he_thong(ten: &str) -> bool {
    let t = ten.to_lowercase();
    let duoi = t.rsplit_once('.').map(|(_, d)| d).unwrap_or("");
    t.starts_with("~$")
        || t.starts_with('.')
        || matches!(t.as_str(), "thumbs.db" | "desktop.ini")
        || matches!(duoi, "tmp" | "crdownload" | "part" | "bak" | "lnk" | "ini")
}

/// Đề xuất tên chuẩn cho các tệp đã chọn (tiền tố năm-tháng lấy theo ngày sửa).
pub fn chuan_hoa_ten(cac_tep: &[TepChon]) -> KeHoach {
    chuan_hoa_ten_voi(cac_tep, NguonNgay::NgaySua)
}

/// Như `chuan_hoa_ten`, chọn được nguồn của tiền tố năm-tháng.
pub fn chuan_hoa_ten_voi(cac_tep: &[TepChon], nguon: NguonNgay) -> KeHoach {
    let mut kh = KeHoach::moi(LoaiViec::ChuanHoaTen);
    let mut da_chuan = 0usize;
    let mut thu_muc = 0usize;
    let mut tam = 0usize;
    let mut may_anh = 0usize;
    for t in cac_tep {
        if t.la_thu_muc {
            thu_muc += 1;
            continue;
        }
        let ten = t.ten();
        if la_tep_tam_he_thong(&ten) {
            tam += 1;
            continue;
        }
        if la_ten_may_anh(&ten) {
            may_anh += 1;
            continue;
        }
        let dx = de_xuat_ten(&ten, t.ngay(), nguon);
        if dx.ten_moi == ten {
            da_chuan += 1;
            continue;
        }
        let den = t.duong_dan.with_file_name(&dx.ten_moi);
        let ly_do = ghep_ly_do(&dx.thay_doi, &dx.canh_bao);
        kh.buoc.push(Buoc::moi(HanhDong::DoiTen { tu: t.duong_dan.clone(), den }, ly_do, dx.khong_chac()));
    }
    if da_chuan > 0 {
        kh.ghi_chu.push(loi::trf!("{} file(s) already follow the standard; unchanged", "{} tệp đã đúng chuẩn, giữ nguyên", da_chuan));
    }
    if thu_muc > 0 {
        kh.ghi_chu.push(loi::trf!("Skipped {} folder(s) (only file names are normalized)", "Bỏ qua {} thư mục (chỉ chuẩn hoá tên tệp)", thu_muc));
    }
    if may_anh > 0 {
        kh.ghi_chu.push(loi::trf!("Kept the names of {} photo(s) and video(s) named by a camera or phone (IMG_, PXL_, DSC...)", "Giữ nguyên tên {} ảnh, video do máy ảnh hoặc điện thoại đặt (IMG_, PXL_, DSC...)", may_anh));
    }
    if tam > 0 {
        kh.ghi_chu.push(loi::trf!("Skipped {} temporary or system file(s) (~$, .tmp, .part, hidden files like .x...)", "Bỏ qua {} tệp tạm hoặc tệp hệ thống (~$, .tmp, .part, tệp ẩn kiểu .x...)", tam));
    }
    hoan_thien(&mut kh);
    kh
}

#[cfg(test)]
mod kiem_thu {
    use super::*;
    use std::path::PathBuf;

    fn tep(ten: &str) -> TepChon {
        // Ngày sửa 2026-11-18 (giây từ 1970), không đụng đĩa.
        TepChon { duong_dan: PathBuf::from(r"X:\anh").join(ten), kich_thuoc: 10, ngay_sua: Some(1_795_000_000), la_thu_muc: false }
    }

    #[test]
    fn giu_nguyen_ten_may_anh_dien_thoai() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        let ds: Vec<TepChon> = [
            "IMG_1234.JPG",
            "PXL_20261118_083012345.jpg",
            "20261118_083012.mp4",
            "Screenshot_20261118-083012_Zalo.jpg",
            "GX010123.MP4",
            "DSC_0001.NEF",
            "IMG20261118083012.jpg",
        ]
        .iter()
        .map(|t| tep(t))
        .collect();
        let kh = chuan_hoa_ten(&ds);
        assert!(kh.buoc.is_empty(), "không được sinh bước nào: {kh}");
        assert!(kh.ghi_chu.iter().any(|g| g.contains("Giữ nguyên tên 7")), "{:?}", kh.ghi_chu);
        // Tên người dùng tự đặt vẫn được chuẩn hoá như cũ.
        let kh = chuan_hoa_ten(&[tep("bao_cao_final.docx"), tep("IMG_5678.jpg")]);
        assert_eq!(kh.buoc.len(), 1);
    }
}
