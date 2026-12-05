//! Kiểm thử lập kế hoạch: xung đột (trùng đích, ký tự cấm, đường dẫn dài), câu lệnh, cờ không chắc.
//! Chỉ đọc thư mục giả; không ghi gì ngoài việc tạo tệp giả.
mod chung;

use chung::{doc, ngay, tao_tep, ThuMucTam};
use quy_tac::*;

#[test]
fn hai_tep_cung_ve_mot_ten_bao_xung_dot() {
    let tam = ThuMucTam::moi("trung_dich");
    let a = tao_tep(&tam, "Bao cao final.docx", b"a", Some(ngay("2026-10-05")));
    let b = tao_tep(&tam, "Bao cao (1).docx", b"b", Some(ngay("2026-10-06")));
    let kh = chuan_hoa_ten(&[doc(&a), doc(&b)]);
    assert_eq!(kh.buoc.len(), 2);
    assert!(kh.buoc[0].xung_dot.is_none());
    assert!(matches!(kh.buoc[1].xung_dot, Some(XungDot::TrungTenDich { .. })));
    assert!(kh.co_xung_dot());
    // Người dùng bỏ bước xung đột ở màn xem trước: kế hoạch hết xung đột.
    let mut kh = kh;
    kh.bo_buoc(&[1]);
    assert!(!kh.co_xung_dot() && kh.buoc.len() == 1);
}

#[test]
fn dich_da_co_tep_khac_khong_ghi_de() {
    let tam = ThuMucTam::moi("dich_da_co");
    tao_tep(&tam, "2026-10 Du toan.xlsx", b"cu", Some(ngay("2026-10-01")));
    let a = tao_tep(&tam, "du_toan_v2.xlsx", b"moi", Some(ngay("2026-10-20")));
    let kh = chuan_hoa_ten(&[doc(&a)]);
    assert!(matches!(kh.buoc[0].xung_dot, Some(XungDot::TrungTenDich { .. })));
    // Áp dụng từ chối, không làm bước nào.
    let nk = ap_dung(&kh);
    assert!(nk.da_lam.is_empty() && nk.loi.is_some());
    assert!(a.exists());
}

#[test]
fn chi_doi_hoa_thuong_khong_phai_xung_dot() {
    let tam = ThuMucTam::moi("hoa_thuong");
    let a = tao_tep(&tam, "2026-10 bao cao.DOCX", b"a", Some(ngay("2026-10-05")));
    let kh = chuan_hoa_ten(&[doc(&a)]);
    assert_eq!(kh.buoc.len(), 1);
    assert!(kh.buoc[0].xung_dot.is_none(), "{:?}", kh.buoc[0].xung_dot);
}

#[test]
fn ky_tu_cam_va_ten_danh_rieng() {
    let tam = ThuMucTam::moi("ky_tu_cam");
    let a = tao_tep(&tam, "a.pdf", b"a", None);
    let kh = gom_vao_thu_muc(&[doc(&a)], &tam.p("Hồ sơ: 2026"), "thử");
    assert!(matches!(kh.buoc[0].xung_dot, Some(XungDot::KyTuCam(':'))));
    let kh = gom_vao_thu_muc(&[doc(&a)], &tam.p("CON"), "thử");
    assert!(matches!(kh.buoc[0].xung_dot, Some(XungDot::TenDanhRieng(_))));
}

#[test]
fn duong_dan_qua_dai() {
    let tam = ThuMucTam::moi("qua_dai");
    let a = tao_tep(&tam, "a.pdf", b"a", None);
    // Đường dẫn trên 259 ký tự không còn là xung đột (ghi đĩa dùng dạng `\\?\`).
    let dai = "x".repeat(240);
    let kh = gom_vao_thu_muc(&[doc(&a)], &tam.p(&dai), "thử");
    assert!(quy_tac::kiem_tra::do_dai(&tam.p(&dai).join("a.pdf")) > 259);
    assert!(!kh.co_xung_dot(), "{kh}");
    // Một phần tên quá 255 ký tự vẫn là xung đột.
    let kh = gom_vao_thu_muc(&[doc(&a)], &tam.p(&"x".repeat(256)), "thử");
    assert!(kh.buoc.iter().any(|b| matches!(b.xung_dot, Some(XungDot::DuongDanQuaDai { .. }))));
    // Cả đường dẫn vượt giới hạn trên (~32 000 ký tự) vẫn là xung đột.
    let mut sau = tam.0.clone();
    for _ in 0..130 {
        sau.push("y".repeat(250));
    }
    let kh = gom_vao_thu_muc(&[doc(&a)], &sau, "thử");
    assert!(matches!(kh.buoc[0].xung_dot, Some(XungDot::DuongDanQuaDai { .. })), "{kh}");
}

#[test]
fn nguon_khong_con() {
    let tam = ThuMucTam::moi("nguon_mat");
    let a = tao_tep(&tam, "Bao cao final.docx", b"a", Some(ngay("2026-10-05")));
    let t = doc(&a);
    std::fs::remove_file(&a).unwrap();
    let kh = chuan_hoa_ten(&[t]);
    assert_eq!(kh.buoc[0].xung_dot, Some(XungDot::NguonKhongTonTai));
}

#[test]
fn co_khong_chac_khi_ten_lech_ngay_sua() {
    loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
    let tam = ThuMucTam::moi("lech_ngay");
    let a = tao_tep(&tam, "Nhat ky thang 9.docx", b"a", Some(ngay("2026-11-02")));
    let kh = chuan_hoa_ten(&[doc(&a)]);
    assert!(kh.buoc[0].khong_chac);
    assert!(kh.buoc[0].ly_do.contains("Không chắc"));
    // Ưu tiên ngày trong tên: tên chỉ ghi tháng nên năm suy ra, vẫn không chắc.
    let kh = chuan_hoa_ten_voi(&[doc(&a)], NguonNgay::UuTienTen);
    assert!(kh.buoc[0].hanh_dong.dich().unwrap().ends_with("2026-09 Nhat ky.docx"));
}

fn nguc_canh(tam: &ThuMucTam) -> NguCanh {
    let ds: Vec<_> = std::fs::read_dir(&tam.0).unwrap().flatten().map(|m| doc(&m.path())).collect();
    NguCanh { thu_muc: tam.0.clone(), tep_trong_thu_muc: ds, hom_nay: Some(ngay("2026-12-02")), ..Default::default() }
}

#[test]
fn lenh_gom_pdf_vao_thu_muc() {
    loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
    let tam = ThuMucTam::moi("lenh_gom");
    tao_tep(&tam, "Hop dong.pdf", b"a", None);
    tao_tep(&tam, "Ban ve.PDF", b"b", None);
    tao_tep(&tam, "Du toan.xlsx", b"c", None);
    let kh = hieu_lenh("gom các tệp pdf vào thư mục Hồ sơ PDF", &nguc_canh(&tam)).unwrap();
    assert_eq!(kh.viec, LoaiViec::GomVaoThuMuc);
    assert_eq!(kh.buoc[0].hanh_dong, HanhDong::TaoThuMuc { duong: tam.p("Hồ sơ PDF") });
    let chuyen: Vec<_> = kh.buoc[1..].iter().map(|b| b.hanh_dong.nguon().unwrap().clone()).collect();
    assert_eq!(chuyen.len(), 2);
    assert!(!chuyen.contains(&tam.p("Du toan.xlsx")));
    assert!(!kh.co_xung_dot());
}

#[test]
fn lenh_xoa_tep_tam_chi_lay_tep_tam() {
    let tam = ThuMucTam::moi("lenh_tam");
    tao_tep(&tam, "~$Bao cao.docx", b"a", None);
    tao_tep(&tam, "rong.txt", b"", None);
    tao_tep(&tam, "tai.crdownload", b"a", None);
    let kh = hieu_lenh("xoá tệp tạm", &nguc_canh(&tam)).unwrap();
    assert_eq!(kh.viec, LoaiViec::DonRac);
    assert_eq!(kh.buoc.len(), 2, "{kh}");
    let kh = hieu_lenh("dọn rác thư mục này", &nguc_canh(&tam)).unwrap();
    assert_eq!(kh.buoc.len(), 3, "{kh}");
}

#[test]
fn lenh_don_rac_trung_tam_khong_phai_tep_tam() {
    loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
    let tam = ThuMucTam::moi("lenh_trung_tam");
    tao_tep(&tam, "~$Bao cao.docx", b"a", None);
    tao_tep(&tam, "rong.txt", b"", None);
    tao_tep(&tam, "tai.crdownload", b"a", None);
    tao_tep(&tam, "Bao gia.xlsx", b"0123456789", None);
    tao_tep(&tam, "Bao gia (1).xlsx", b"0123456789", None);
    let nc = nguc_canh(&tam);
    let tat_ca = hieu_lenh("dọn rác thư mục này", &nc).unwrap().buoc.len();
    assert_eq!(tat_ca, 4, "tạm Office, tải dở, rỗng, bản sao");
    // "trung tâm" không bị hiểu là "tạm" hay "trùng": vẫn là mọi loại rác.
    for cau in ["dọn rác ở thư mục trung tâm", "don rac o thu muc trung tam"] {
        let kh = hieu_lenh(cau, &nc).unwrap();
        assert_eq!(kh.buoc.len(), tat_ca, "{cau}: {kh}");
        assert!(kh.ghi_chu.iter().any(|g| g.contains("mọi loại rác")), "{cau}: {kh}");
    }
    // Có dấu và không dấu đều hiểu là tệp tạm.
    for cau in ["xoá tệp tạm", "xoa tep tam"] {
        let kh = hieu_lenh(cau, &nc).unwrap();
        assert_eq!(kh.buoc.len(), 2, "{cau}: {kh}");
    }
    // "tệp trùng": chỉ bản sao.
    let kh = hieu_lenh("xoá tệp trùng", &nc).unwrap();
    assert_eq!(kh.buoc.len(), 1, "{kh}");
    assert!(kh.buoc[0].hanh_dong.nguon().unwrap().ends_with("Bao gia (1).xlsx"), "{kh}");
}

#[test]
fn lenh_doi_ten_theo_ngay() {
    let tam = ThuMucTam::moi("lenh_ngay");
    tao_tep(&tam, "hop dong thi cong.docx", b"a", Some(ngay("2026-08-05")));
    let kh = hieu_lenh("đổi tên theo ngày", &nguc_canh(&tam)).unwrap();
    assert_eq!(kh.viec, LoaiViec::ChuanHoaTen);
    assert!(kh.buoc[0].hanh_dong.dich().unwrap().ends_with("2026-08 Hop dong thi cong.docx"));
}

#[test]
fn lenh_khong_hieu_tra_none() {
    loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
    let tam = ThuMucTam::moi("lenh_none");
    tao_tep(&tam, "a.docx", b"a", None);
    let nc = nguc_canh(&tam);
    assert!(hieu_lenh("thời tiết hôm nay thế nào", &nc).is_none());
    assert!(hieu_lenh("gửi tệp này cho anh Nam", &nc).is_none());
    assert!(hieu_lenh("đổi tên tệp này thành Hợp đồng ký", &nc).is_none());
}
