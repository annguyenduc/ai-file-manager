//! Tạo hình theo loại: JPEG (có/không EXIF), PNG (trong suốt, EXIF), PDF, loại không có hình.
use super::mau::*;
use crate::{Hinh, KetQuaHinh, KhoXemTruoc, Nguon, UuTien};
use std::time::Duration;

fn hinh(k: &KetQuaHinh) -> &Hinh {
    match k {
        KetQuaHinh::Co(h) => h,
        KetQuaHinh::KhongCoHinh => panic!("không có hình"),
    }
}

#[test]
fn jpeg_khong_exif_hai_co() {
    let d = thu_muc("jpeg_hai_co");
    let p = d.join("a.jpg");
    ghi_jpeg(&p, 400, 200, None, DO, LAM);
    let (kho, rx) = KhoXemTruoc::mo(cau_hinh(&kho("jpeg_hai_co"))).unwrap();
    kho.yeu_cau([&p], 256, UuTien::Cao);
    kho.yeu_cau([&p], 96, UuTien::Cao);
    for x in nhan_du(&rx, 2) {
        assert_eq!(x.nguon, Nguon::Wic);
        let h = hinh(&x.ket_qua);
        let (r, c) = if x.co == 256 { (256, 128) } else { (96, 48) };
        assert_eq!((h.rong, h.cao), (r, c));
        assert_eq!(h.rgba.len(), (r * c * 4) as usize);
        assert!(gan(h.diem(3, c / 2), DO), "trái phải đỏ: {:?}", h.diem(3, c / 2));
        assert!(gan(h.diem(r - 4, c / 2), LAM));
    }
}

#[test]
fn jpeg_exif_xoay() {
    let d = thu_muc("jpeg_exif");
    // (hướng, rộng, cao, màu ở trên cùng hoặc bên trái sau khi xoay)
    let ca = [(6u16, 400u32, 200u32), (8, 400, 200), (3, 400, 200), (6, 2400, 1200)];
    let tep: Vec<_> = ca
        .iter()
        .enumerate()
        .map(|(i, (hg, w, h))| {
            let p = d.join(format!("x{i}.jpg"));
            ghi_jpeg(&p, *w, *h, Some(*hg), DO, LAM);
            p
        })
        .collect();
    let (kho, rx) = KhoXemTruoc::mo(cau_hinh(&kho("jpeg_exif"))).unwrap();
    kho.yeu_cau(&tep, 256, UuTien::Cao);
    let mut kq = nhan_du(&rx, tep.len());
    kq.sort_by_key(|x| x.duong_dan.clone());
    for (x, (hg, _, _)) in kq.iter().zip(ca.iter()) {
        let h = hinh(&x.ket_qua);
        match hg {
            6 => {
                // Xoay 90 độ chiều kim đồng hồ: nửa trái (đỏ) lên trên.
                assert_eq!((h.rong, h.cao), (128, 256));
                assert!(gan(h.diem(64, 4), DO) && gan(h.diem(64, 251), LAM));
            }
            8 => {
                assert_eq!((h.rong, h.cao), (128, 256));
                assert!(gan(h.diem(64, 4), LAM) && gan(h.diem(64, 251), DO));
            }
            _ => {
                assert_eq!((h.rong, h.cao), (256, 128));
                assert!(gan(h.diem(4, 64), LAM) && gan(h.diem(251, 64), DO));
            }
        }
    }
}

#[test]
fn png_trong_suot_va_exif() {
    let d = thu_muc("png");
    let a = d.join("a.png");
    let b = d.join("b.png");
    ghi_png(&a, 300, 150, None, DO, TRONG);
    ghi_png(&b, 300, 150, Some(6), DO, LAM);
    let duong_kho = kho("png");
    let (kho, rx) = KhoXemTruoc::mo(cau_hinh(&duong_kho)).unwrap();
    kho.yeu_cau([&a, &b], 256, UuTien::Cao);
    let mut kq = nhan_du(&rx, 2);
    kq.sort_by_key(|x| x.duong_dan.clone());
    let ha = hinh(&kq[0].ket_qua);
    assert_eq!((ha.rong, ha.cao), (256, 128));
    assert!(gan(ha.diem(4, 64), DO));
    assert!(ha.diem(250, 64)[3] < 10, "nửa phải phải trong suốt");
    let hb = hinh(&kq[1].ket_qua);
    assert_eq!((hb.rong, hb.cao), (128, 256));
    assert!(gan(hb.diem(64, 4), DO) && gan(hb.diem(64, 251), LAM));

    // Lấy lại từ kho: PNG lưu được alpha.
    assert!(kho.cho_ranh(Duration::from_secs(30)));
    let (n, k) = thuoc_tinh(&a);
    let lai = kho.lay_ngay(&a, n, k, 256).expect("kho phải có");
    assert_eq!(hinh(&lai), ha);
}

#[test]
fn pdf_trang_dau() {
    let d = thu_muc("pdf");
    let p = d.join("mot_trang.pdf");
    ghi_pdf(&p);
    let (kho, rx) = KhoXemTruoc::mo(cau_hinh(&kho("pdf"))).unwrap();
    kho.yeu_cau([&p], 256, UuTien::Cao);
    let x = nhan_du(&rx, 1).remove(0);
    assert_eq!(x.nguon, Nguon::Pdf);
    let h = hinh(&x.ket_qua);
    assert_eq!((h.rong, h.cao), (256, 128));
    assert!(gan(h.diem(30, 64), DO), "trái đỏ: {:?}", h.diem(30, 64));
    assert!(gan(h.diem(220, 64), [255, 255, 255, 255]), "phải trắng: {:?}", h.diem(220, 64));
}

/// Tệp đang bị khoá (mở không chia sẻ): kết quả là lỗi nhất thời, kho KHÔNG
/// ghi nhớ "không có hình"; mở khoá rồi xin lại thì tạo được như thường.
#[test]
fn tep_bi_khoa_khong_ghi_nho_khong_co_hinh() {
    use std::os::windows::fs::OpenOptionsExt;
    let d = thu_muc("bi_khoa");
    let anh = d.join("a.jpg");
    let la = d.join("du_lieu.xyz");
    ghi_jpeg(&anh, 400, 200, None, DO, LAM);
    std::fs::write(&la, b"khong phai anh").unwrap();
    let (kho, rx) = KhoXemTruoc::mo(cau_hinh(&kho("bi_khoa"))).unwrap();
    {
        let _khoa_anh = std::fs::OpenOptions::new().read(true).share_mode(0).open(&anh).unwrap();
        let _khoa_la = std::fs::OpenOptions::new().read(true).share_mode(0).open(&la).unwrap();
        kho.yeu_cau([&anh, &la], 96, UuTien::Cao);
        for x in nhan_du(&rx, 2) {
            assert_eq!((x.ket_qua.clone(), x.nguon), (KetQuaHinh::KhongCoHinh, Nguon::TamLoi), "{:?}", x.duong_dan);
        }
        assert!(kho.cho_ranh(Duration::from_secs(30)));
    }
    for p in [&anh, &la] {
        let (n, k) = thuoc_tinh(p);
        assert_eq!(kho.lay_ngay(p, n, k, 96), None, "lỗi nhất thời không được ghi vào kho: {p:?}");
    }
    // Đã mở khoá: ảnh có hình, tệp lạ mới được ghi nhớ "không có hình".
    kho.yeu_cau([&anh, &la], 96, UuTien::Cao);
    let mut kq = nhan_du(&rx, 2);
    kq.sort_by_key(|x| x.duong_dan.clone());
    assert_eq!(kq[0].nguon, Nguon::Wic);
    assert!(matches!(kq[0].ket_qua, KetQuaHinh::Co(_)));
    assert_eq!((kq[1].ket_qua.clone(), kq[1].nguon), (KetQuaHinh::KhongCoHinh, Nguon::Vo));
    assert!(kho.cho_ranh(Duration::from_secs(30)));
    let (n, k) = thuoc_tinh(&la);
    assert_eq!(kho.lay_ngay(&la, n, k, 96), Some(KetQuaHinh::KhongCoHinh));
}

#[test]
fn ma_loi_tam_thoi() {
    assert!(crate::tho::la_loi_tam_thoi(32) && crate::tho::la_loi_tam_thoi(33) && crate::tho::la_loi_tam_thoi(5));
    assert!(!crate::tho::la_loi_tam_thoi(2) && !crate::tho::la_loi_tam_thoi(0));
}

#[test]
fn khong_co_hinh_duoc_ghi_nho() {
    let d = thu_muc("khong_hinh");
    let p = d.join("du_lieu.xyz");
    std::fs::write(&p, b"khong phai anh, khong co trinh tao hinh").unwrap();
    let (kho, rx) = KhoXemTruoc::mo(cau_hinh(&kho("khong_hinh"))).unwrap();
    kho.yeu_cau([&p], 96, UuTien::Cao);
    let x = nhan_du(&rx, 1).remove(0);
    assert_eq!((x.ket_qua.clone(), x.nguon), (KetQuaHinh::KhongCoHinh, Nguon::Vo));
    assert!(kho.cho_ranh(Duration::from_secs(30)));
    let (n, k) = thuoc_tinh(&p);
    assert_eq!(kho.lay_ngay(&p, n, k, 96), Some(KetQuaHinh::KhongCoHinh));
    // Hỏi lại: trả từ kho, không hỏi Windows nữa.
    kho.yeu_cau([&p], 96, UuTien::Cao);
    assert_eq!(nhan_du(&rx, 1)[0].nguon, Nguon::Kho);
    // Thư mục và tệp không tồn tại: không tạo.
    kho.yeu_cau([d.clone(), d.join("khong_ton_tai.jpg")], 96, UuTien::Cao);
    assert!(nhan_du(&rx, 2).iter().all(|x| x.nguon == Nguon::KhongTao));
}
