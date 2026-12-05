//! Chạy lập kế hoạch trên một thư mục và in kế hoạch ra màn hình. KHÔNG áp dụng gì lên đĩa.
//! Chỉ nhận thư mục nằm trong `ung_dung\thu_nghiem\tam_kiem_thu\quy_tac\` (thư mục giả).
//!
//! Cách gọi:
//!   cargo run --example thu_quy_tac -- <thư mục> [--lenh "câu lệnh"] [--tao-mau]
//! `--tao-mau` tạo sẵn vài tệp giả trong thư mục (thư mục phải chưa có hoặc rỗng).
use std::fs;
use std::path::{Path, PathBuf};

use quy_tac::*;

fn goc_thu_nghiem() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("thu_nghiem").join("tam_kiem_thu").join("quy_tac")
}

fn tao_mau(thu_muc: &Path) {
    fs::create_dir_all(thu_muc).unwrap();
    let ds: &[(&str, &[u8])] = &[
        ("BAO CAO TIEN DO t9-final.docx", b"bao cao"),
        ("Mặt_bằng_tầng_2 (1).DWG", b"ban ve"),
        ("du_toan_v2.xlsx", b"du toan"),
        ("Bao gia.xlsx", b"0123456789"),
        ("Bao gia (1).xlsx", b"0123456789"),
        ("~$Thu moi hop.docx", b"k"),
        ("tai_lieu.pdf.part", b"dang tai"),
        ("rong.txt", b""),
        ("Hop dong.pdf", b"pdf"),
    ];
    for (ten, nd) in ds {
        fs::write(thu_muc.join(ten), nd).unwrap();
    }
    println!("Đã tạo {} tệp giả trong {}", ds.len(), thu_muc.display());
}

fn main() {
    let doi_so: Vec<String> = std::env::args().skip(1).collect();
    let Some(thu_muc) = doi_so.first().map(PathBuf::from) else {
        eprintln!("Cách gọi: thu_quy_tac <thư mục trong ung_dung\\thu_nghiem\\tam_kiem_thu\\quy_tac> [--lenh \"...\"] [--tao-mau]");
        std::process::exit(2);
    };
    let thu_muc = std::path::absolute(&thu_muc).unwrap();
    let goc = std::path::absolute(goc_thu_nghiem()).unwrap();
    let trong_thu_nghiem = thu_muc.to_string_lossy().to_lowercase().starts_with(&(goc.to_string_lossy().to_lowercase() + "\\"));
    if !trong_thu_nghiem {
        eprintln!("Từ chối: chỉ chạy trên thư mục giả trong {}", goc.display());
        std::process::exit(2);
    }
    if doi_so.iter().any(|d| d == "--tao-mau") {
        tao_mau(&thu_muc);
    }
    let lenh = doi_so.iter().position(|d| d == "--lenh").and_then(|i| doi_so.get(i + 1));

    let nc = NguCanh::doc(&thu_muc, &[]).unwrap_or_else(|e| {
        eprintln!("Không đọc được thư mục: {e}");
        std::process::exit(1);
    });
    if let Some(cau) = lenh {
        match hieu_lenh(cau, &nc) {
            Some(kh) => println!("{kh}"),
            None => println!("Câu \"{cau}\" không phải việc quy tắc lo được: giao cho agent."),
        }
        return;
    }
    match don_rac(&thu_muc) {
        Ok(kh) => println!("{kh}"),
        Err(e) => println!("Dọn rác lỗi: {e}"),
    }
    println!("{}", chuan_hoa_ten(&nc.tep_trong_thu_muc));
    println!("(Chỉ là kế hoạch xem trước; không có gì bị đổi trên đĩa.)");
}
