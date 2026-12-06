//! Fake files for tests: JPEG, PNG (with/without EXIF rotation, with/without transparency), hand-written PDF.
//! All files and stores live in `ung_dung\thu_nghiem\tam_kiem_thu\xem_truoc\`.
//! Tệp giả cho kiểm thử: JPEG, PNG (có/không EXIF xoay, có/không trong suốt), PDF viết tay.
//! Mọi tệp và mọi kho nằm trong `ung_dung\thu_nghiem\tam_kiem_thu\xem_truoc\`.
use crate::exif::khoi_tiff;
use crate::{CauHinh, HinhXong};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::Duration;

pub const DO: [u8; 4] = [255, 0, 0, 255];
pub const LAM: [u8; 4] = [0, 0, 255, 255];
pub const TRONG: [u8; 4] = [0, 0, 0, 0];

fn goc() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("thu_nghiem").join("tam_kiem_thu").join("xem_truoc")
}

/// New, empty fake-file directory.
/// Thư mục tệp giả mới, rỗng.
pub fn thu_muc(ten: &str) -> PathBuf {
    let p = goc().join("tep").join(ten);
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

/// Path of a test store, with any old store of the same name deleted.
/// Đường dẫn kho thử, đã xoá kho cũ cùng tên.
pub fn kho(ten: &str) -> PathBuf {
    let d = goc().join("kho");
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join(format!("{ten}.sqlite"));
    for duoi in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{duoi}", p.display()));
    }
    p
}

pub fn cau_hinh(kho: &Path) -> CauHinh {
    CauHinh { duong_dan_kho: Some(kho.to_path_buf()), so_luong_anh: 4, ..Default::default() }
}

/// Receive exactly `n` results (60 seconds at most).
/// Nhận đúng `n` kết quả (tối đa 60 giây).
pub fn nhan_du(rx: &Receiver<HinhXong>, n: usize) -> Vec<HinhXong> {
    (0..n).map(|_| rx.recv_timeout(Duration::from_secs(60)).expect("thiếu kết quả")).collect()
}

/// (modified date, size) as the core reads them.
/// (ngày sửa, kích thước) như lõi đọc.
pub fn thuoc_tinh(p: &Path) -> (i64, u64) {
    crate::tep::thuoc_tinh(&std::fs::metadata(p).unwrap())
}

/// Two-half RGBA image: left in colour `trai`, right in colour `phai`.
/// Ảnh RGBA hai nửa: trái màu `trai`, phải màu `phai`.
pub fn hai_nua(w: u32, h: u32, trai: [u8; 4], phai: [u8; 4]) -> Vec<u8> {
    let mut v = Vec::with_capacity((w * h * 4) as usize);
    for _ in 0..h {
        for x in 0..w {
            v.extend_from_slice(if x < w / 2 { &trai } else { &phai });
        }
    }
    v
}

/// JPEG left red right blue (or the given colours), optionally with an EXIF orientation.
/// JPEG trái đỏ phải lam (hoặc theo màu đưa vào), có thể kèm EXIF hướng xoay.
pub fn ghi_jpeg(p: &Path, w: u32, h: u32, huong: Option<u16>, trai: [u8; 4], phai: [u8; 4]) {
    let rgba = hai_nua(w, h, trai, phai);
    let mut ra = Vec::new();
    let mut may = jpeg_encoder::Encoder::new(&mut ra, 90);
    if let Some(hg) = huong {
        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend(khoi_tiff(hg));
        may.add_app_segment(1, app1).unwrap();
    }
    may.encode(&rgba, w as u16, h as u16, jpeg_encoder::ColorType::Rgba).unwrap();
    std::fs::write(p, ra).unwrap();
}

/// RGBA PNG, optionally with an eXIf orientation chunk.
/// PNG RGBA, có thể kèm khối eXIf hướng xoay.
pub fn ghi_png(p: &Path, w: u32, h: u32, huong: Option<u16>, trai: [u8; 4], phai: [u8; 4]) {
    let rgba = hai_nua(w, h, trai, phai);
    let mut ra = Vec::new();
    {
        let mut may = png::Encoder::new(&mut ra, w, h);
        may.set_color(png::ColorType::Rgba);
        may.set_depth(png::BitDepth::Eight);
        let mut viet = may.write_header().unwrap();
        if let Some(hg) = huong {
            viet.write_chunk(png::chunk::ChunkType(*b"eXIf"), &khoi_tiff(hg)).unwrap();
        }
        viet.write_image_data(&rgba).unwrap();
        viet.finish().unwrap();
    }
    std::fs::write(p, ra).unwrap();
}

/// Noisy JPEG (hard to compress), each seed gives a different image.
/// JPEG nhiễu (khó nén), mỗi hạt giống ra một ảnh khác.
pub fn ghi_jpeg_nhieu(p: &Path, w: u32, h: u32, hat: u64) {
    let mut s = hat.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    let mut rgb = vec![0u8; (w * h * 3) as usize];
    for b in rgb.iter_mut() {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        *b = (s >> 56) as u8;
    }
    let mut ra = Vec::new();
    jpeg_encoder::Encoder::new(&mut ra, 90).encode(&rgb, w as u16, h as u16, jpeg_encoder::ColorType::Rgb).unwrap();
    std::fs::write(p, ra).unwrap();
}

/// One-page 400×200 pt PDF, left half filled red, right half white. Hand-written, xref table computed by hand.
/// PDF một trang 400×200 điểm, nửa trái tô đỏ, nửa phải để trắng. Viết tay, tự tính bảng xref.
pub fn ghi_pdf(p: &Path) {
    let noi_dung = "1 0 0 rg 0 0 200 200 re f\n";
    let doi_tuong = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 200] /Contents 4 0 R /Resources << >> >>".to_string(),
        format!("<< /Length {} >>\nstream\n{}endstream", noi_dung.len(), noi_dung),
    ];
    let mut s = String::from("%PDF-1.4\n");
    let mut vi_tri = Vec::new();
    for (i, d) in doi_tuong.iter().enumerate() {
        vi_tri.push(s.len());
        s += &format!("{} 0 obj\n{}\nendobj\n", i + 1, d);
    }
    let xref = s.len();
    s += &format!("xref\n0 {}\n0000000000 65535 f \n", doi_tuong.len() + 1);
    for v in vi_tri {
        s += &format!("{v:010} 00000 n \n");
    }
    s += &format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", doi_tuong.len() + 1);
    std::fs::write(p, s).unwrap();
}

/// Approximate colour (JPEG shifts it by a few units).
/// Màu gần đúng (JPEG làm lệch vài đơn vị).
pub fn gan(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b.iter()).all(|(x, y)| (*x as i32 - *y as i32).abs() <= 40)
}
