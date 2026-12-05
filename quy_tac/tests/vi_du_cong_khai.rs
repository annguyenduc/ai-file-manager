//! 8 ví dụ công khai của pha 2 (do2\vi_du_cong_khai.jsonl) chuyển thành kiểm thử.
//!
//! ĐÁP ÁN ĐÃ ĐỔI theo quyết định mới (ứng dụng không tự thêm dấu):
//! - vd1: "BAO CAO TIEN DO t9-final.docx". Đáp án pha 2 "2026-09 Báo cáo tiến độ.docx" đòi thêm dấu;
//!   đáp án mới "2026-09 Bao cao tien do.docx" (tên gõ không dấu thì giữ không dấu).
//!
//! Bảy ca còn lại giữ nguyên đáp án: vd2 tên đã có dấu sẵn; vd3, vd4 lấy mô tả từ tệp mẫu đã có dấu;
//! vd5, vd6 là dọn rác; vd7, vd8 là hiểu câu lệnh.
//!
//! Mỗi ca kiểm cả hàm thuần (đúng như đặc tả) lẫn kế hoạch dựng trên thư mục giả.
mod chung;

use chung::{doc, ngay, tao_tep, ThuMucTam};
use quy_tac::rac::{tim_rac, TepXet};
use quy_tac::ten::{de_xuat_ten, ten_dong_bo, NguonNgay};
use quy_tac::*;

fn ten_moi(kh: &KeHoach) -> Vec<String> {
    kh.buoc
        .iter()
        .filter_map(|b| match &b.hanh_dong {
            HanhDong::DoiTen { den, .. } => Some(den.file_name().unwrap().to_string_lossy().into_owned()),
            _ => None,
        })
        .collect()
}

fn ung_dung() -> Vec<String> {
    ["AutoCAD 2025", "Microsoft Word", "Microsoft Excel", "Adobe Acrobat", "Notepad"].iter().map(|s| s.to_string()).collect()
}

#[test]
fn vd1_chuan_hoa_khong_them_dau() {
    // Đáp án đã đổi: không thêm dấu.
    let d = de_xuat_ten("BAO CAO TIEN DO t9-final.docx", Some(ngay("2026-09-30")), NguonNgay::NgaySua);
    assert_eq!(d.ten_moi, "2026-09 Bao cao tien do.docx");
    let tam = ThuMucTam::moi("vd1");
    let p = tao_tep(&tam, "BAO CAO TIEN DO t9-final.docx", b"x", Some(ngay("2026-09-30")));
    let kh = chuan_hoa_ten(&[doc(&p)]);
    assert_eq!(ten_moi(&kh), ["2026-09 Bao cao tien do.docx"]);
    assert!(!kh.co_xung_dot());
}

#[test]
fn vd2_chuan_hoa_ten_co_dau() {
    loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
    let d = de_xuat_ten("Mặt_bằng_tầng_2 (1).DWG", Some(ngay("2026-11-26")), NguonNgay::NgaySua);
    assert_eq!(d.ten_moi, "2026-11 Mặt bằng tầng 2.dwg");
    let tam = ThuMucTam::moi("vd2");
    let p = tao_tep(&tam, "Mặt_bằng_tầng_2 (1).DWG", b"x", Some(ngay("2026-11-26")));
    assert_eq!(ten_moi(&chuan_hoa_ten(&[doc(&p)])), ["2026-11 Mặt bằng tầng 2.dwg"]);
}

#[test]
fn vd3_dong_bo_theo_mau() {
    loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
    let mau = "2026-09 Nhật ký công trường.docx";
    let tep = vec![
        ("nhat ky ct thang 10.docx".to_string(), Some(ngay("2026-10-31"))),
        ("NKCT.DOCX".to_string(), Some(ngay("2026-11-30"))),
    ];
    assert_eq!(ten_dong_bo(mau, &tep), ["2026-10 Nhật ký công trường.docx", "2026-11 Nhật ký công trường.docx"]);
    let tam = ThuMucTam::moi("vd3");
    let m = tao_tep(&tam, mau, b"m", Some(ngay("2026-09-30")));
    let a = tao_tep(&tam, "nhat ky ct thang 10.docx", b"a", Some(ngay("2026-10-31")));
    let b = tao_tep(&tam, "NKCT.DOCX", b"b", Some(ngay("2026-11-30")));
    // Không chỉ mẫu: tự chọn tệp đã có dạng chuẩn.
    let kh = dong_bo_ten(&[doc(&m), doc(&a), doc(&b)], None);
    assert_eq!(ten_moi(&kh), ["2026-10 Nhật ký công trường.docx", "2026-11 Nhật ký công trường.docx"]);
    assert_eq!(kh.so_khong_chac(), 0);
}

#[test]
fn vd4_dong_bo_danh_so_khi_trung() {
    loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
    let mau = "2026-11 Ảnh hiện trường.jpg";
    let tep = vec![
        ("IMG_0012.JPG".to_string(), Some(ngay("2026-11-18"))),
        ("IMG_0013.JPG".to_string(), Some(ngay("2026-11-18"))),
    ];
    assert_eq!(ten_dong_bo(mau, &tep), ["2026-11 Ảnh hiện trường (2).jpg", "2026-11 Ảnh hiện trường (3).jpg"]);
    let tam = ThuMucTam::moi("vd4");
    tao_tep(&tam, mau, b"m", Some(ngay("2026-11-02")));
    let a = tao_tep(&tam, "IMG_0012.JPG", b"a", Some(ngay("2026-11-18")));
    let b = tao_tep(&tam, "IMG_0013.JPG", b"b", Some(ngay("2026-11-18")));
    let kh = dong_bo_ten(&[doc(&a), doc(&b)], Some(mau));
    assert_eq!(ten_moi(&kh), ["2026-11 Ảnh hiện trường (2).jpg", "2026-11 Ảnh hiện trường (3).jpg"]);
    assert!(!kh.co_xung_dot());
}

fn xet(ds: &[(&str, u64, &str)]) -> Vec<TepXet> {
    ds.iter().map(|(t, kb, s)| TepXet { ten: t.to_string(), kich_thuoc: kb * 1024, ngay_sua: Some(ngay(s)) }).collect()
}

fn ten_rac(ds: &[TepXet], hom_nay: &str) -> Vec<String> {
    let mut v: Vec<String> = tim_rac(ngay(hom_nay), ds).into_iter().map(|(i, _)| ds[i].ten.clone()).collect();
    v.sort();
    v
}

#[test]
fn vd5_don_rac_tep_tam() {
    let ds = xet(&[
        ("~$Thu moi hop.docx", 1, "2026-12-01"),
        ("Thu moi hop.docx", 48, "2026-12-01"),
        ("tai_lieu.pdf.part", 900, "2026-11-02"),
        ("Hoa don.pdf", 212, "2026-11-30"),
    ]);
    assert_eq!(ten_rac(&ds, "2026-12-02"), ["tai_lieu.pdf.part", "~$Thu moi hop.docx"]);
    // Trên thư mục giả (cỡ thu nhỏ, giữ đúng quan hệ).
    let tam = ThuMucTam::moi("vd5");
    let tep: Vec<TepChon> = [("~$Thu moi hop.docx", 1), ("Thu moi hop.docx", 48), ("tai_lieu.pdf.part", 90), ("Hoa don.pdf", 21)]
        .iter()
        .map(|(t, n)| doc(&tao_tep(&tam, t, &vec![b'x'; *n], Some(ngay("2026-11-20")))))
        .collect();
    let kh = don_rac_tep(&tep, ngay("2026-12-02"), None);
    assert_eq!(kh.buoc.len(), 2);
    assert!(kh.buoc.iter().all(|b| matches!(b.hanh_dong, HanhDong::VaoThungRac { .. }) && !b.ly_do.is_empty()));
}

#[test]
fn vd6_don_rac_ban_sao_va_bo_cai_cu() {
    let ds = xet(&[
        ("Bao gia.xlsx", 40, "2026-11-20"),
        ("Bao gia (1).xlsx", 40, "2026-11-21"),
        ("Bao gia (2).xlsx", 44, "2026-11-22"),
        ("cai_dat.exe", 52000, "2026-07-01"),
        ("cai_dat_moi.exe", 53000, "2026-11-10"),
    ]);
    assert_eq!(ten_rac(&ds, "2026-12-02"), ["Bao gia (1).xlsx", "cai_dat.exe"]);
    let tam = ThuMucTam::moi("vd6");
    let tep = vec![
        doc(&tao_tep(&tam, "Bao gia.xlsx", b"0123456789", Some(ngay("2026-11-20")))),
        doc(&tao_tep(&tam, "Bao gia (1).xlsx", b"0123456789", Some(ngay("2026-11-21")))),
        doc(&tao_tep(&tam, "Bao gia (2).xlsx", b"01234567890", Some(ngay("2026-11-22")))),
        doc(&tao_tep(&tam, "cai_dat.exe", b"MZ", Some(ngay("2026-07-01")))),
        doc(&tao_tep(&tam, "cai_dat_moi.exe", b"MZ", Some(ngay("2026-11-10")))),
    ];
    let kh = don_rac_tep(&tep, ngay("2026-12-02"), None);
    let ten: Vec<String> = kh.buoc.iter().map(|b| b.hanh_dong.nguon().unwrap().file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(ten, ["Bao gia (1).xlsx", "cai_dat.exe"]);
    // Bản sao đã so nội dung: chắc. Bộ cài cũ: không chắc (có thể còn cần).
    assert!(!kh.buoc[0].khong_chac && kh.buoc[1].khong_chac);
}

#[test]
fn vd7_lenh_mo_bang_word() {
    loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
    let y = phan_tich_lenh("mở tệp này bằng word", &["Thư mời họp.docx".to_string()], &ung_dung());
    assert_eq!(y.viec, ViecLenh::Mo);
    assert_eq!(y.ung_dung.as_deref(), Some("Microsoft Word"));
    assert_eq!(y.tep, ["Thư mời họp.docx"]);
    // Mở tệp không phải kế hoạch đổi tên/xoá: hieu_lenh trả None, ứng dụng tự mở.
    let nc = NguCanh { ung_dung: ung_dung(), ..Default::default() };
    assert!(hieu_lenh("mở tệp này bằng word", &nc).is_none());
}

#[test]
fn vd8_lenh_chuan_hoa_tep_excel() {
    let chon: Vec<String> = ["du toan.xlsx", "Ghi chú.txt", "khoi luong.xlsx"].iter().map(|s| s.to_string()).collect();
    let y = phan_tich_lenh("sửa tên mấy tệp excel cho đúng chuẩn", &chon, &ung_dung());
    assert_eq!(y.viec, ViecLenh::ChuanHoa);
    assert_eq!(y.ung_dung, None);
    assert_eq!(y.tep, ["du toan.xlsx", "khoi luong.xlsx"]);
    // Kế hoạch: chỉ hai tệp excel, giữ không dấu.
    let tam = ThuMucTam::moi("vd8");
    let tep: Vec<TepChon> = chon.iter().map(|t| doc(&tao_tep(&tam, t, b"x", Some(ngay("2026-11-05"))))).collect();
    let nc = NguCanh { thu_muc: tam.0.clone(), tep_dang_chon: tep, ung_dung: ung_dung(), ..Default::default() };
    let kh = hieu_lenh("sửa tên mấy tệp excel cho đúng chuẩn", &nc).unwrap();
    assert_eq!(kh.viec, LoaiViec::ChuanHoaTen);
    assert_eq!(ten_moi(&kh), ["2026-11 Du toan.xlsx", "2026-11 Khoi luong.xlsx"]);
}
