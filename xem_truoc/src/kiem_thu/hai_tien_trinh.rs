//! Two processes open the same store and write at once: the store is not corrupted, no rows are lost.
//! The child process is the test executable itself, running only the `con_ghi` function (skipped in normal runs).
//! Hai tiến trình cùng mở một kho và cùng ghi: kho không hỏng, không mất dòng.
//! Tiến trình con là chính tệp chạy kiểm thử, chạy riêng hàm `con_ghi` (bị bỏ qua khi chạy thường).
use super::mau::*;
use crate::ghi::{DongMoi, LenhGhi};
use crate::ma_hoa::Dang;
use crate::{KhoXemTruoc, UuTien};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

const SO_ANH: usize = 50;
const SO_GHI_THO: usize = 300;

#[test]
fn hai_tien_trinh_cung_ghi() {
    let d = thu_muc("hai_tien_trinh");
    for i in 0..SO_ANH {
        ghi_jpeg(&d.join(format!("t{i:02}.jpg")), 320, 240, None, DO, LAM);
    }
    let duong_kho = kho("hai_tien_trinh");
    let exe = std::env::current_exe().unwrap();
    let con: Vec<_> = (0..2)
        .map(|phan| {
            Command::new(&exe)
                .args(["kiem_thu::hai_tien_trinh::con_ghi", "--exact", "--ignored", "--test-threads=1"])
                .env("XT_KHO", &duong_kho)
                .env("XT_THU_MUC", &d)
                .env("XT_PHAN", phan.to_string())
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap()
        })
        .collect();
    for mut c in con {
        assert!(c.wait().unwrap().success(), "tiến trình con lỗi");
    }

    let kn = rusqlite::Connection::open(&duong_kho).unwrap();
    let kiem: String = kn.query_row("PRAGMA integrity_check", [], |h| h.get(0)).unwrap();
    assert_eq!(kiem, "ok");
    let so: i64 = kn.query_row("SELECT COUNT(*) FROM hinh", [], |h| h.get(0)).unwrap();
    assert_eq!(so as usize, SO_ANH * 2 + SO_GHI_THO * 2);
    let mut c = kn.prepare("SELECT dang, du_lieu FROM hinh").unwrap();
    let dong = c.query_map([], |h| Ok((h.get::<_, i64>(0)?, h.get::<_, Vec<u8>>(1)?))).unwrap();
    for x in dong {
        let (dang, du) = x.unwrap();
        crate::ma_hoa::giai(dang, &du).expect("hình trong kho phải giải được");
    }
}

/// A child process's work: request 50 images at two sizes (overlapping with the other process)
/// and raw-write 300 rows of its own, at the same time.
/// Phần việc của một tiến trình con: xin 50 ảnh ở hai cỡ (trùng với tiến trình kia)
/// và ghi thô 300 dòng riêng, cùng lúc.
#[test]
#[ignore]
fn con_ghi() {
    let (Some(k), Some(d), Some(phan)) = (std::env::var_os("XT_KHO"), std::env::var_os("XT_THU_MUC"), std::env::var("XT_PHAN").ok()) else {
        return;
    };
    let d = PathBuf::from(d);
    let (kho, rx) = KhoXemTruoc::mo(cau_hinh(&PathBuf::from(k))).unwrap();
    let tep: Vec<_> = (0..SO_ANH).map(|i| d.join(format!("t{i:02}.jpg"))).collect();
    kho.yeu_cau(&tep, 96, UuTien::Cao);
    kho.yeu_cau(&tep, 256, UuTien::Cao);
    // A valid JPEG used as data for the raw-written rows.
    // Một JPEG hợp lệ dùng làm dữ liệu cho các dòng ghi thô.
    let mau = d.join("t00.jpg");
    let du = std::fs::read(&mau).unwrap();
    for i in 0..SO_GHI_THO {
        kho.gui_ghi(LenhGhi::Ghi(DongMoi {
            khoa: format!("ao://{phan}/{i}"),
            co: 96,
            ngay_sua: i as i64,
            kich_thuoc: 1,
            dang: Dang::Jpeg,
            du_lieu: Some(du.clone()),
        }));
        if i % 50 == 0 {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    nhan_du(&rx, SO_ANH * 2);
    assert!(kho.cho_ranh(Duration::from_secs(60)));
    assert_eq!(kho.thong_ke().so_loi_ghi, 0);
}
