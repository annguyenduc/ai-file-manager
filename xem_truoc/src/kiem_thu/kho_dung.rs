//! Store: a changed file makes the old image invalid; with a small limit, cleanup drops exactly the least recently used images.
//! Kho: tệp đổi thì hình cũ coi là sai; giới hạn nhỏ thì dọn đúng hình lâu không dùng.
use super::mau::*;
use crate::{CauHinh, KetQuaHinh, KhoXemTruoc, Nguon, UuTien};
use std::time::{Duration, SystemTime};

#[test]
fn tep_doi_ngay_sua_thi_hinh_cu_sai() {
    let d = thu_muc("doi_ngay");
    let p = d.join("a.jpg");
    ghi_jpeg(&p, 400, 200, None, DO, LAM);
    let (kho, rx) = KhoXemTruoc::mo(cau_hinh(&kho("doi_ngay"))).unwrap();
    kho.yeu_cau([&p], 256, UuTien::Cao);
    nhan_du(&rx, 1);
    assert!(kho.cho_ranh(Duration::from_secs(30)));
    let (n1, k1) = thuoc_tinh(&p);
    let Some(KetQuaHinh::Co(h)) = kho.lay_ngay(&p, n1, k1, 256) else { panic!("kho phải có") };
    assert!(gan(h.diem(4, 64), DO));

    // Overwrite with a colour-inverted image, with a modified date 10 seconds later.
    // Ghi đè bằng ảnh đảo màu, đặt ngày sửa muộn hơn 10 giây.
    ghi_jpeg(&p, 400, 200, None, LAM, DO);
    let moi = SystemTime::UNIX_EPOCH + Duration::from_secs(n1 as u64 + 10);
    std::fs::File::options().write(true).open(&p).unwrap().set_modified(moi).unwrap();
    let (n2, k2) = thuoc_tinh(&p);
    assert_eq!(n2, n1 + 10);
    assert!(kho.lay_ngay(&p, n2, k2, 256).is_none(), "hình cũ phải bị coi là sai");
    // A size difference alone also makes it invalid.
    // Chỉ khác kích thước cũng là sai.
    assert!(kho.lay_ngay(&p, n1, k1 + 1, 256).is_none());

    // Request again: created anew (not taken from the store), then the store holds the new image.
    // Xin lại: tạo mới (không lấy từ kho), rồi kho có hình mới.
    kho.yeu_cau([&p], 256, UuTien::Cao);
    let x = nhan_du(&rx, 1).remove(0);
    assert_eq!(x.nguon, Nguon::Wic);
    assert!(kho.cho_ranh(Duration::from_secs(30)));
    let Some(KetQuaHinh::Co(h)) = kho.lay_ngay(&p, n2, k2, 256) else { panic!("kho phải có hình mới") };
    assert!(gan(h.diem(4, 64), LAM));
}

#[test]
fn gioi_han_nho_thi_don_dung() {
    let d = thu_muc("don");
    let tep: Vec<_> = (0..40)
        .map(|i| {
            let p = d.join(format!("n{i:02}.jpg"));
            ghi_jpeg_nhieu(&p, 512, 512, i);
            p
        })
        .collect();
    let (a, b) = tep.split_at(10);
    let duong_kho = kho("don");
    let tk1 = {
        let ch = CauHinh { cham_lai_sau: Duration::ZERO, ..cau_hinh(&duong_kho) };
        let (kho, rx) = KhoXemTruoc::mo(ch).unwrap();
        kho.yeu_cau(a, 256, UuTien::Cao);
        nhan_du(&rx, a.len());
        assert!(kho.cho_ranh(Duration::from_secs(30)));
        std::thread::sleep(Duration::from_millis(1100));
        kho.yeu_cau(b, 256, UuTien::Cao);
        nhan_du(&rx, b.len());
        assert!(kho.cho_ranh(Duration::from_secs(30)));
        std::thread::sleep(Duration::from_millis(1100));
        // Reuse group A: A's last-used time is newer than B's.
        // Dùng lại nhóm A: thời điểm dùng của A mới hơn B.
        for p in a {
            let (n, k) = thuoc_tinh(p);
            assert!(kho.lay_ngay(p, n, k, 256).is_some());
        }
        assert!(kho.cho_ranh(Duration::from_secs(30)));
        kho.thong_ke()
    };
    assert_eq!(tk1.so_hinh, 40);

    // Reopen with a limit of half the used space.
    // Mở lại với giới hạn bằng nửa dung lượng đang dùng.
    let gioi_han = tk1.byte_dung / 2;
    let ch = CauHinh { gioi_han_byte: gioi_han, ..cau_hinh(&duong_kho) };
    let (kho, _rx) = KhoXemTruoc::mo(ch).unwrap();
    kho.don_ngay();
    let tk2 = kho.thong_ke();
    assert!(tk2.byte_dung <= gioi_han, "dùng {} > giới hạn {}", tk2.byte_dung, gioi_han);
    assert!(tk2.so_hinh < 40 && tk2.so_hinh >= 10);
    for p in a {
        let (n, k) = thuoc_tinh(p);
        assert!(kho.lay_ngay(p, n, k, 256).is_some(), "hình dùng gần đây không được bỏ");
    }
    // The store file shrinks after free space is reclaimed.
    // Tệp kho co lại sau khi thu hồi chỗ trống.
    assert!(tk2.byte_tep < tk1.byte_tep, "tệp không co: {} → {}", tk1.byte_tep, tk2.byte_tep);
    assert!(tk2.byte_tep <= gioi_han + gioi_han / 4 + 65536, "tệp {} vẫn lớn", tk2.byte_tep);
}
