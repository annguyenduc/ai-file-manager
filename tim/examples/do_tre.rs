//! Measure the latency from creating a file in `ung_dung/thu_nghiem/tam_kiem_thu/tim/` until it is found,
//! and from deleting it until it is no longer found. Prints only measurements, no paths.
//! Đo độ trễ từ lúc tạo một tệp trong `ung_dung/thu_nghiem/tam_kiem_thu/tim/` tới lúc tìm thấy nó,
//! và từ lúc xoá tới lúc hết thấy. Chỉ in số đo, không in đường dẫn.
//!
//! Usage: `cargo run --release --example do_tre -- [--luu <save folder>] [--goc <root>]... [count]`
//! Dùng: `cargo run --release --example do_tre -- [--luu <thư mục lưu>] [--goc <gốc>]... [số lần]`

mod chung;

use std::time::{Duration, Instant};

use tim::{CauHinh, ChiMuc};

fn cho(cm: &ChiMuc, ten: &str, can: usize) -> f64 {
    let t = Instant::now();
    loop {
        if cm.tim(ten, 1).tong_so == can {
            return t.elapsed().as_secs_f64();
        }
        if t.elapsed() > Duration::from_secs(30) {
            return f64::NAN;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn main() {
    let ts = chung::doc_tham_so();
    let so_lan: usize = ts.tu_khoa.first().and_then(|s| s.parse().ok()).unwrap_or(5);
    let mut ch = CauHinh::default();
    if let Some(l) = ts.luu {
        ch.thu_muc_luu = l;
    }
    ch.cac_goc = ts.goc;
    let cm = ChiMuc::mo(ch);
    if !cm.doi_san_sang(Duration::from_secs(600)) {
        println!("Không sẵn sàng: {:?}", cm.trang_thai());
        return;
    }
    let thu_muc = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("thu_nghiem").join("tam_kiem_thu").join("tim").join("tre");
    std::fs::create_dir_all(&thu_muc).unwrap();
    // Wait a moment for the first watch round to finish.
    // Chờ một chút cho vòng theo dõi đầu tiên chạy xong.
    std::thread::sleep(Duration::from_secs(1));
    for i in 0..so_lan {
        let ten = format!("tre_{}_{i}_qzxw.txt", std::process::id());
        let tep = thu_muc.join(&ten);
        let tao = Instant::now();
        std::fs::write(&tep, b"x").unwrap();
        let g_tao = tao.elapsed().as_secs_f64() + cho(&cm, &ten, 1);
        let xoa = Instant::now();
        std::fs::remove_file(&tep).unwrap();
        let g_xoa = xoa.elapsed().as_secs_f64() + cho(&cm, &ten, 0);
        println!("Lần {}: tạo -> tìm thấy {:.3} giây; xoá -> hết thấy {:.3} giây", i + 1, g_tao, g_xoa);
        std::thread::sleep(Duration::from_millis(300));
    }
    cm.dong();
}
