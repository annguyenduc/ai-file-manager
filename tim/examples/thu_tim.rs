//! Open the index, wait until ready, search for the given keywords.
//! ONLY prints result counts, timings and memory; NEVER file names or paths.
//! Mở chỉ mục, đợi sẵn sàng, tìm các từ khoá truyền vào.
//! CHỈ in số kết quả, thời gian và bộ nhớ; KHÔNG in tên tệp hay đường dẫn.
//!
//! Usage: `cargo run --release --example thu_tim -- [--luu <save folder>] [--goc <root>]... <keyword>...`
//! Without `--goc`, every fixed drive is indexed.
//! Dùng: `cargo run --release --example thu_tim -- [--luu <thư mục lưu>] [--goc <gốc>]... <từ khoá>...`
//! Không có `--goc` thì lập chỉ mục mọi ổ cố định.

mod chung;

use std::time::{Duration, Instant};

use tim::{CauHinh, ChiMuc, TrangThai};

fn main() {
    let ts = chung::doc_tham_so();
    let mut ch = CauHinh::default();
    if let Some(l) = ts.luu {
        ch.thu_muc_luu = l;
    }
    ch.cac_goc = ts.goc;
    let thu_muc_luu = ch.thu_muc_luu.clone();
    let (co_tep, _) = chung::kich_thuoc_luu(&thu_muc_luu);
    println!("Tệp chỉ mục đã lưu trước khi mở: {co_tep}");

    let t_mo = Instant::now();
    let cm = ChiMuc::mo(ch);
    // Track progress during the first indexing (print every 2 seconds).
    // Theo dõi tiến độ khi lập lần đầu (in mỗi 2 giây).
    let mut lan_in = Instant::now();
    let mut da_lap = false;
    while !cm.doi_san_sang(Duration::from_millis(50)) {
        match cm.trang_thai() {
            TrangThai::DangLapLanDau { so_muc_da_dem } => {
                da_lap = true;
                if lan_in.elapsed() >= Duration::from_secs(2) {
                    println!("  đang lập lần đầu: {so_muc_da_dem} mục, {:.1} giây", t_mo.elapsed().as_secs_f64());
                    lan_in = Instant::now();
                }
            }
            TrangThai::Loi(l) => {
                println!("Lỗi: {l}");
                return;
            }
            _ => {}
        }
    }
    let giay_san_sang = t_mo.elapsed().as_secs_f64();
    let tt = cm.trang_thai();
    let so_muc = match &tt {
        TrangThai::SanSang { so_muc, .. } | TrangThai::DangDuyetLai { so_muc, .. } => *so_muc,
        _ => 0,
    };
    let loai = match tt {
        TrangThai::SanSang { .. } => "sẵn sàng",
        TrangThai::DangDuyetLai { .. } => "đang duyệt lại ở nền (tìm trên danh sách cũ)",
        _ => "khác",
    };
    println!(
        "{} sau {:.3} giây kể từ ChiMuc::mo ({}); {} mục",
        loai,
        giay_san_sang,
        if da_lap { "lập lần đầu" } else { "nạp tệp và cập nhật theo nhật ký" },
        so_muc
    );

    let mut dau = true;
    for tu in &ts.tu_khoa {
        let kq = cm.tim(tu, 100);
        if dau {
            println!(
                "Lần tìm đầu: tổng từ lúc Windows tạo tiến trình tới lúc có kết quả: {:.3} giây",
                chung::giay_tu_luc_tao()
            );
            dau = false;
        }
        let mut lan: Vec<f64> = (0..5).map(|_| cm.tim(tu, 100).thoi_gian.as_secs_f64()).collect();
        lan.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!(
            "Từ khoá thứ {} ({} ký tự): {} kết quả; lần đầu {:.4} giây; 5 lần sau: nhanh nhất {:.4}, giữa {:.4}, chậm nhất {:.4} giây",
            ts.tu_khoa.iter().position(|t| t == tu).unwrap() + 1,
            tu.chars().count(),
            kq.tong_so,
            kq.thoi_gian.as_secs_f64(),
            lan[0],
            lan[2],
            lan[4]
        );
    }
    let (ws, dinh, rieng) = chung::bo_nho_mb();
    println!("Bộ nhớ khi sẵn sàng: làm việc {ws:.1} MB, cao nhất {dinh:.1} MB, riêng {rieng:.1} MB");
    let t_dong = Instant::now();
    cm.dong();
    let (so, tong) = chung::kich_thuoc_luu(&thu_muc_luu);
    println!(
        "Đóng (lưu và dừng luồng nền): {:.3} giây; {} tệp chỉ mục, tổng {:.1} MB",
        t_dong.elapsed().as_secs_f64(),
        so,
        tong as f64 / 1048576.0
    );
}
