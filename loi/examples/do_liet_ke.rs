//! Time the core's listing plus sorting (no UI).
//! Đo thời gian liệt kê cộng sắp xếp của lõi (không giao diện).
//!
//! Usage: `cargo run --release -p loi --example do_liet_ke -- <directory> [runs]`
//! Prints only the entry count and time, never any file name.
//! Dùng: `cargo run --release -p loi --example do_liet_ke -- <thư mục> [số lần]`
//! Chỉ in số mục và thời gian, không in tên tệp nào.

use loi::{thuc_hien, SapXep, YeuCauLietKe};
use std::path::PathBuf;

fn main() {
    let mut tham_so = std::env::args().skip(1);
    let Some(thu_muc) = tham_so.next() else {
        eprintln!("Thiếu đường dẫn thư mục.");
        std::process::exit(2);
    };
    let so_lan: usize = tham_so.next().and_then(|s| s.parse().ok()).unwrap_or(5);
    let yeu_cau = YeuCauLietKe { ma_ngan: 0, the_he: 0, duong_dan: PathBuf::from(thu_muc), sap_xep: SapXep::default(), tim: None };

    let mut cac_lan = Vec::with_capacity(so_lan);
    let mut so_muc = 0;
    for _ in 0..so_lan {
        let ket_qua = thuc_hien(&yeu_cau);
        match ket_qua.ket_qua {
            Ok(muc) => so_muc = muc.len(),
            Err(loi) => {
                eprintln!("{loi}");
                std::process::exit(1);
            }
        }
        cac_lan.push(ket_qua.ms);
    }
    let dau = cac_lan[0];
    cac_lan.sort_by(|a, b| a.total_cmp(b));
    println!(
        "so_muc={so_muc} so_lan={so_lan} lan_dau_ms={dau:.2} giua_ms={:.2} nho_nhat_ms={:.2} lon_nhat_ms={:.2}",
        cac_lan[cac_lan.len() / 2],
        cac_lan[0],
        cac_lan[cac_lan.len() - 1]
    );
}
