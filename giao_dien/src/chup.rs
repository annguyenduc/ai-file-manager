//! Captures the window contents using Slint's API and writes a PNG. No simulated keys
//! or mouse, does not bring the window to the front. Can crop a region and
//! scale it up 2x (to inspect the three window buttons).
//! Tự chụp nội dung cửa sổ bằng API của Slint rồi ghi ra PNG. Không dùng
//! phím hay chuột giả, không đưa cửa sổ lên trước. Có thể cắt một vùng và
//! phóng to gấp đôi (để soi ba nút cửa sổ).

use crate::CuaSo;
use slint::ComponentHandle;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

/// Crop region (x, y, width, height) in logical points; negative x counts from the right edge.
/// Vùng cắt (x, y, rộng, cao) theo điểm lô-gíc; x âm tính từ mép phải.
pub type VungChup = [f32; 4];

/// Crops the region (physical px) then scales it up `he_so` times by pixel replication.
/// Cắt vùng (điểm ảnh thật) rồi phóng to `he_so` lần bằng nhân điểm ảnh.
fn cat_va_phong(diem: &[u8], rong: u32, cao: u32, vung: [u32; 4], he_so: u32) -> (Vec<u8>, u32, u32) {
    let [x0, y0, w, h] = vung;
    let (w, h) = (w.min(rong - x0), h.min(cao - y0));
    let (rr, cr) = (w * he_so, h * he_so);
    let mut ra = vec![0u8; (rr * cr * 4) as usize];
    for y in 0..cr {
        for x in 0..rr {
            let nguon = (((y0 + y / he_so) * rong + x0 + x / he_so) * 4) as usize;
            let dich = ((y * rr + x) * 4) as usize;
            ra[dich..dich + 4].copy_from_slice(&diem[nguon..nguon + 4]);
        }
    }
    (ra, rr, cr)
}

/// Writes RGBA pixels to a PNG file.
/// Ghi điểm ảnh RGBA ra tệp PNG.
pub(crate) fn ghi_png(tep: &Path, diem: &[u8], rong: u32, cao: u32) -> Result<(), String> {
    if let Some(thu_muc) = tep.parent().filter(|t| !t.as_os_str().is_empty()) {
        std::fs::create_dir_all(thu_muc).map_err(|loi| format!("Không tạo được thư mục chứa ảnh: {loi}"))?;
    }
    let tep_ra = File::create(tep).map_err(|loi| format!("Không tạo được tệp ảnh: {loi}"))?;
    let mut ma_hoa = png::Encoder::new(BufWriter::new(tep_ra), rong, cao);
    ma_hoa.set_color(png::ColorType::Rgba);
    ma_hoa.set_depth(png::BitDepth::Eight);
    let mut ghi = ma_hoa.write_header().map_err(|loi| format!("Không ghi được PNG: {loi}"))?;
    ghi.write_image_data(diem).map_err(|loi| format!("Không ghi được PNG: {loi}"))?;
    ghi.finish().map_err(|loi| format!("Không ghi được PNG: {loi}"))
}


/// Captures the window and writes a PNG. Returns the image size (px).
/// Chụp cửa sổ và ghi PNG. Trả về kích thước ảnh (điểm ảnh).
pub fn chup(ui: &CuaSo, tep: &Path, vung: Option<VungChup>) -> Result<(u32, u32), String> {
    chup_cua_so(ui.window(), tep, vung)
}

/// Same, for any window. / Như trên, cho cửa sổ bất kỳ.
pub fn chup_cua_so(cua_so: &slint::Window, tep: &Path, vung: Option<VungChup>) -> Result<(u32, u32), String> {
    let anh = cua_so.take_snapshot().map_err(|loi| format!("Slint không chụp được cửa sổ: {loi}"))?;
    let (mut diem, mut rong, mut cao) = (anh.as_bytes().to_vec(), anh.width(), anh.height());
    if let Some([x, y, w, h]) = vung {
        let ty_le = cua_so.scale_factor();
        let rong_lg = rong as f32 / ty_le;
        let x = if x < 0.0 { rong_lg + x } else { x };
        let doi = |v: f32| (v * ty_le).round().max(0.0) as u32;
        let vung_that = [doi(x).min(rong - 1), doi(y).min(cao - 1), doi(w).max(1), doi(h).max(1)];
        (diem, rong, cao) = cat_va_phong(&diem, rong, cao, vung_that, 2);
    }
    ghi_png(tep, &diem, rong, cao)?;
    Ok((rong, cao))
}
