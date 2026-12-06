//! Queue: newer batches first, cancelling batches, demoting old batches.
//! Hàng chờ: lô mới làm trước, huỷ lô, hạ ưu tiên lô cũ.
use super::mau::*;
use crate::{CauHinh, KhoXemTruoc, MaLo, UuTien};
use std::time::Duration;

/// Positions (order of arrival) of the results belonging to batch `lo`.
/// Vị trí (thứ tự nhận) của các kết quả thuộc lô `lo`.
fn vi_tri(kq: &[crate::HinhXong], lo: MaLo) -> Vec<usize> {
    kq.iter().enumerate().filter(|(_, x)| x.lo == lo).map(|(i, _)| i).collect()
}

#[test]
fn lo_moi_truoc_huy_va_ha_uu_tien() {
    let d = thu_muc("hang");
    let tep: Vec<_> = (0..60)
        .map(|i| {
            let p = d.join(format!("h{i:02}.jpg"));
            ghi_jpeg(&p, 300, 200, None, DO, LAM);
            p
        })
        .collect();
    // One image thread so the order is clear.
    // Một luồng ảnh để thứ tự rõ ràng.
    let ch = CauHinh { so_luong_anh: 1, ..cau_hinh(&kho("hang")) };
    let (kho, rx) = KhoXemTruoc::mo(ch).unwrap();

    // A later batch (same priority) runs before the rest of the earlier batch.
    // Lô sau (cùng mức) làm trước phần còn lại của lô trước.
    let lo1 = kho.yeu_cau(&tep[..40], 96, UuTien::Thuong);
    let lo2 = kho.yeu_cau(&tep[40..], 96, UuTien::Thuong);
    let kq = nhan_du(&rx, 60);
    let v2 = vi_tri(&kq, lo2);
    assert_eq!(v2.len(), 20);
    assert!(*v2.last().unwrap() <= 21, "lô mới phải xong sớm: {v2:?}");
    assert_eq!(vi_tri(&kq, lo1).len(), 40);

    // Cancel right after requesting: at most a few jobs were already taken.
    // Huỷ ngay sau khi xin: nhiều nhất vài việc đã kịp lấy ra.
    let lo3 = kho.yeu_cau(&tep, 128, UuTien::Thuong);
    kho.huy(lo3);
    assert!(kho.cho_ranh(Duration::from_secs(30)));
    let da_lam = rx.try_iter().filter(|x| x.lo == lo3).count();
    assert!(da_lam <= 2, "huỷ mà vẫn làm {da_lam} việc");

    // Demotion: batch 4 (Normal) is demoted to Background, batch 5 (Background) is newer so it goes first.
    // Hạ ưu tiên: lô 4 (Thường) bị hạ xuống Nền, lô 5 (Nền) mới hơn nên làm trước.
    let lo4 = kho.yeu_cau(&tep[..30], 160, UuTien::Thuong);
    let lo5 = kho.yeu_cau(&tep[30..], 160, UuTien::Nen);
    kho.ha_uu_tien_truoc(lo5);
    let kq = nhan_du(&rx, 60);
    let v5 = vi_tri(&kq, lo5);
    assert!(*v5.last().unwrap() <= 31, "lô 5 phải xong trước: {v5:?}");
    assert_eq!(vi_tri(&kq, lo4).len(), 30);

    // Cancel old batches when switching directories.
    // Huỷ các lô cũ khi chuyển thư mục.
    let lo6 = kho.yeu_cau(&tep, 200, UuTien::Cao);
    let lo7 = kho.yeu_cau(&tep[..5], 64, UuTien::Cao);
    kho.huy_truoc(lo7);
    assert!(kho.cho_ranh(Duration::from_secs(30)));
    let con: Vec<_> = rx.try_iter().collect();
    assert_eq!(con.iter().filter(|x| x.lo == lo7).count(), 5);
    assert!(con.iter().filter(|x| x.lo == lo6).count() <= 2);
}
