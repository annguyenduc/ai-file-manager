//! Intermediate RGBA image in the background threads: scale to the target size, rotate per EXIF, un-premultiply alpha.
//! Ảnh RGBA trung gian trong luồng nền: thu về cỡ đích, xoay theo EXIF, bỏ nhân sẵn alpha.
use crate::hinh::Hinh;
use fast_image_resize as fr;

/// 8-bit RGBA image. `nhan_san` = true if the colour channels are premultiplied by alpha
/// (output of GetImage and of WIC's PRGBA format converter).
/// Ảnh RGBA 8 bit. `nhan_san` = true nếu kênh màu đã nhân sẵn với alpha
/// (đầu ra GetImage và bộ đổi định dạng PRGBA của WIC).
pub(crate) struct Anh {
    pub rong: u32,
    pub cao: u32,
    pub rgba: Vec<u8>,
    pub nhan_san: bool,
}

/// Target size keeping the aspect ratio, long side equal to `co` (4000×3000, 256 → 256×192).
/// Cỡ đích giữ tỉ lệ, cạnh dài bằng `co` (4000×3000, 256 → 256×192).
pub(crate) fn co_dich(rong: u32, cao: u32, co: u32) -> (u32, u32) {
    let (r, c) = (rong.max(1) as f64, cao.max(1) as f64);
    if rong >= cao {
        (co, ((c * co as f64 / r).round() as u32).max(1))
    } else {
        (((r * co as f64 / c).round() as u32).max(1), co)
    }
}

impl Anh {
    /// Every pixel is opaque (alpha 255).
    /// Mọi điểm ảnh đều đục (alpha 255).
    pub fn duc(&self) -> bool {
        self.rgba.chunks_exact(4).all(|p| p[3] == 255)
    }

    /// Scale down (or up) so the long side equals `co`, Lanczos3 filter, then un-premultiply.
    /// Thu (hoặc phóng) về cạnh dài bằng `co`, bộ lọc Lanczos3, rồi bỏ nhân sẵn.
    pub fn thu_ve(self, co: u32) -> Result<Anh, String> {
        let (r, c) = co_dich(self.rong, self.cao, co);
        let mut ra = if r == self.rong && c == self.cao {
            self
        } else {
            let dung_alpha = !self.nhan_san && !self.duc();
            let nguon = fr::images::ImageRef::new(self.rong, self.cao, &self.rgba, fr::PixelType::U8x4)
                .map_err(|e| format!("fast_image_resize nguồn: {e}"))?;
            let mut dich = fr::images::Image::new(r, c, fr::PixelType::U8x4);
            let tuy = fr::ResizeOptions::new()
                .resize_alg(fr::ResizeAlg::Convolution(fr::FilterType::Lanczos3))
                .use_alpha(dung_alpha);
            fr::Resizer::new().resize(&nguon, &mut dich, &tuy).map_err(|e| format!("fast_image_resize: {e}"))?;
            Anh { rong: r, cao: c, rgba: dich.into_vec(), nhan_san: self.nhan_san }
        };
        ra.bo_nhan_san();
        Ok(ra)
    }

    /// Divide the colour channels by alpha if premultiplied.
    /// Chia kênh màu cho alpha nếu đang nhân sẵn.
    fn bo_nhan_san(&mut self) {
        if !self.nhan_san {
            return;
        }
        for p in self.rgba.chunks_exact_mut(4) {
            let a = p[3] as u32;
            if a != 0 && a != 255 {
                for k in &mut p[..3] {
                    *k = ((*k as u32 * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
        self.nhan_san = false;
    }

    /// Darken the outermost pixels a little: a white page stays visible on a white background.
    /// Làm sẫm nhẹ viền ngoài cùng: trang giấy trắng vẫn thấy được trên nền trắng.
    pub fn vien_giay(mut self) -> Anh {
        let (w, h) = (self.rong as usize, self.cao as usize);
        for (i, p) in self.rgba.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % w, i / w);
            if x == 0 || y == 0 || x + 1 == w || y + 1 == h {
                for k in &mut p[..3] {
                    *k = (*k as u16 * 84 / 100) as u8;
                }
            }
        }
        self
    }

    /// Blank sheet: (almost) every pixel inside the border is the same light colour.
    /// Tờ trắng: (gần như) mọi điểm bên trong viền cùng một màu sáng.
    pub fn trang_tron(&self) -> bool {
        let (w, h) = (self.rong as usize, self.cao as usize);
        if w < 8 || h < 8 {
            return false;
        }
        let khac = self.rgba.chunks_exact(4).enumerate().filter(|(i, p)| {
            let (x, y) = (i % w, i / w);
            let trong = x > w / 16 && x < w - w / 16 && y > h / 16 && y < h - h / 16;
            trong && p[3] > 16 && p[..3].iter().any(|k| *k < 240)
        });
        khac.count() * 2000 < w * h
    }

    /// Rotate/flip per the EXIF orientation value (1 to 8). Other values are left unchanged.
    /// Xoay, lật theo giá trị hướng EXIF (1 tới 8). Giá trị khác thì giữ nguyên.
    pub fn xoay_exif(self, huong: u16) -> Anh {
        if !(2..=8).contains(&huong) {
            return self;
        }
        let (w, h) = (self.rong, self.cao);
        let doi_canh = huong >= 5;
        let (w2, h2) = if doi_canh { (h, w) } else { (w, h) };
        let mut ra = vec![0u8; self.rgba.len()];
        for y2 in 0..h2 {
            for x2 in 0..w2 {
                // (x, y) in the source image corresponding to (x2, y2) in the rotated image.
                // (x, y) trong ảnh nguồn ứng với (x2, y2) trong ảnh đã xoay.
                let (x, y) = match huong {
                    2 => (w - 1 - x2, y2),
                    3 => (w - 1 - x2, h - 1 - y2),
                    4 => (x2, h - 1 - y2),
                    5 => (y2, x2),
                    6 => (y2, h - 1 - x2),
                    7 => (w - 1 - y2, h - 1 - x2),
                    _ => (w - 1 - y2, x2), // 8
                };
                let i = ((y * w + x) * 4) as usize;
                let j = ((y2 * w2 + x2) * 4) as usize;
                ra[j..j + 4].copy_from_slice(&self.rgba[i..i + 4]);
            }
        }
        Anh { rong: w2, cao: h2, rgba: ra, nhan_san: self.nhan_san }
    }

    pub fn vao_hinh(self) -> Hinh {
        Hinh { rong: self.rong, cao: self.cao, rgba: self.rgba }
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    fn anh_2x1() -> Anh {
        // Left red, right blue.
        // Trái đỏ, phải xanh lam.
        Anh { rong: 2, cao: 1, rgba: vec![255, 0, 0, 255, 0, 0, 255, 255], nhan_san: false }
    }

    #[test]
    fn co_dich_giu_ti_le() {
        assert_eq!(co_dich(4000, 3000, 256), (256, 192));
        assert_eq!(co_dich(3000, 4000, 96), (72, 96));
        assert_eq!(co_dich(10, 10, 256), (256, 256));
    }

    #[test]
    fn xoay_6_va_8() {
        let a = anh_2x1().xoay_exif(6); // rotate 90 degrees clockwise: left goes to the top / xoay 90 độ chiều kim đồng hồ: trái lên trên
        assert_eq!((a.rong, a.cao), (1, 2));
        assert_eq!(&a.rgba[0..3], &[255, 0, 0]);
        let b = anh_2x1().xoay_exif(8); // counterclockwise: right goes to the top / ngược chiều: phải lên trên
        assert_eq!(&b.rgba[0..3], &[0, 0, 255]);
        let c = anh_2x1().xoay_exif(3);
        assert_eq!(&c.rgba[0..3], &[0, 0, 255]);
    }

    #[test]
    fn bo_nhan_san_alpha() {
        let a = Anh { rong: 1, cao: 1, rgba: vec![64, 0, 0, 128], nhan_san: true };
        let a = a.thu_ve(1).unwrap();
        assert_eq!(a.rgba, vec![128, 0, 0, 128]);
    }
}
