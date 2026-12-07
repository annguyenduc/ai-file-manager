//! Public types: image, result, image source, priority, batch ID.
//! Các kiểu công khai: hình, kết quả, nguồn hình, mức ưu tiên, mã lô.
use std::path::PathBuf;
use std::time::Duration;

/// Decoded thumbnail, ready to draw.
/// Hình thu nhỏ đã giải mã, sẵn để vẽ.
///
/// RGBA pixels, 8 bits per channel, straight (not premultiplied) alpha, rows
/// top to bottom with no row padding: `rgba.len() == rong * cao * 4`.
/// Passed straight to slint with
/// `slint::Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&h.rgba, h.rong, h.cao))`.
/// The image keeps the source file's aspect ratio, long side exactly the requested size.
/// Điểm ảnh RGBA 8 bit mỗi kênh, alpha thẳng (không nhân sẵn), các hàng nối
/// tiếp từ trên xuống, không đệm cuối hàng: `rgba.len() == rong * cao * 4`.
/// Đưa thẳng vào slint bằng
/// `slint::Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&h.rgba, h.rong, h.cao))`.
/// Hình giữ tỉ lệ của tệp gốc, cạnh dài bằng đúng cỡ đã xin.
#[derive(Clone, PartialEq, Eq)]
pub struct Hinh {
    pub rong: u32,
    pub cao: u32,
    pub rgba: Vec<u8>,
}

impl std::fmt::Debug for Hinh {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Hinh({}x{}, {} byte)", self.rong, self.cao, self.rgba.len())
    }
}

impl Hinh {
    /// Pixel at (x, y) as [r, g, b, a].
    /// Điểm ảnh tại (x, y) dạng [r, g, b, a].
    pub fn diem(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.rong + x) * 4) as usize;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]]
    }

    /// Scaled to fit a `rong` × `cao` box, keeping the aspect ratio (Lanczos3).
    /// Co giãn vừa ô `rong` × `cao`, giữ tỉ lệ (Lanczos3).
    pub fn vua_o(self, rong: u32, cao: u32) -> Result<Hinh, String> {
        let canh = canh_vua_o((self.rong, self.cao), (rong, cao));
        let a = crate::anh::Anh { rong: self.rong, cao: self.cao, rgba: self.rgba, nhan_san: false };
        a.thu_ve(canh).map(crate::anh::Anh::vao_hinh)
    }
}

/// Long side of a `hinh` (width, height) image once it fits the box `o`.
/// Cạnh dài của hình `hinh` (rộng, cao) khi đã vừa ô `o`.
pub fn canh_vua_o(hinh: (u32, u32), o: (u32, u32)) -> u32 {
    let (r, c) = (hinh.0.max(1) as f64, hinh.1.max(1) as f64);
    let ti_le = (o.0 as f64 / r).min(o.1 as f64 / c);
    ((r.max(c) * ti_le).floor() as u32).max(1)
}

/// Result for one file at one size.
/// Kết quả cho một tệp ở một cỡ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KetQuaHinh {
    /// Has an image.
    /// Có hình.
    Co(Hinh),
    /// Every method was tried with no image: the UI uses the icon for the type.
    /// This is remembered in the store (with the modified date and size) so it is not asked again.
    /// Đã thử mọi cách mà không có hình: giao diện dùng biểu tượng theo loại.
    /// Điều này được ghi nhớ trong kho (kèm ngày sửa, kích thước) để khỏi hỏi lại.
    KhongCoHinh,
}

/// Where the image came from.
/// Hình có được từ đâu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Nguon {
    /// Read back from the store, the image is still valid.
    /// Đọc lại từ kho, hình còn đúng.
    Kho,
    /// Decoded with WIC (JPEG scaled to 1/8 while decoding; PNG, GIF, BMP, TIFF, WebP, HEIC, AVIF...).
    /// Giải mã bằng WIC (JPEG thu nhỏ 1/8 ngay khi giải mã; PNG, GIF, BMP, TIFF, WebP, HEIC, AVIF...).
    Wic,
    /// First page rendered by Windows.Data.Pdf.
    /// Dựng trang đầu bằng Windows.Data.Pdf.
    Pdf,
    /// Page made from the content (Word, Excel, PowerPoint, SVG).
    /// Trang dựng từ nội dung (Word, Excel, PowerPoint, SVG).
    Trang,
    /// Asked Windows via IShellItemImageFactory::GetImage (flag 0x8, thumbnails only).
    /// Hỏi Windows qua IShellItemImageFactory::GetImage (cờ 0x8, chỉ lấy hình thu nhỏ).
    Vo,
    /// Not created: a directory, a file that is gone, or whose attributes cannot be read. Not stored.
    /// Không tạo: thư mục, tệp đã mất hoặc không đọc được thuộc tính. Không ghi vào kho.
    KhongTao,
    /// Transient error (file locked, temporarily blocked, fatal error while creating): nothing
    /// is written to the store; requesting again later retries creation.
    /// Lỗi nhất thời (tệp đang bị khoá, bị chặn tạm, lỗi nặng khi tạo): không
    /// ghi gì vào kho; xin lại sau sẽ thử tạo lại.
    TamLoi,
}

/// ID of a request batch. A later batch always has a larger ID than an earlier one (within a process).
/// Mã một lô yêu cầu. Lô sau luôn có mã lớn hơn lô trước (trong một tiến trình).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MaLo(pub u64);

/// Priority of a batch. At the same priority newer batches go first;
/// within a batch, jobs follow the order of the given list.
/// Mức ưu tiên của một lô. Cùng mức thì lô mới hơn làm trước;
/// trong một lô thì làm theo thứ tự danh sách đưa vào.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UuTien {
    /// Done when idle (e.g. pre-creating for parts not yet scrolled to).
    /// Làm khi rảnh (ví dụ tạo sẵn cho phần chưa cuộn tới).
    Nen = 0,
    Thuong = 1,
    /// Currently visible on screen.
    /// Đang hiện trên màn hình.
    Cao = 2,
}

/// A just-finished image, delivered via a channel or callback.
/// Một hình vừa xong, trả qua kênh hoặc hàm gọi lại.
#[derive(Debug)]
pub struct HinhXong {
    pub lo: MaLo,
    /// Absolute path exactly as passed to `yeu_cau` (after conversion to absolute).
    /// Đường dẫn tuyệt đối đúng như đã đưa vào `yeu_cau` (sau khi đổi thành tuyệt đối).
    pub duong_dan: PathBuf,
    pub co: u32,
    pub ket_qua: KetQuaHinh,
    pub nguon: Nguon,
    /// Time spent on this job in the background thread (including file reading, decoding, compression).
    /// Thời gian làm việc này trong luồng nền (kể cả đọc tệp, giải mã, nén).
    pub thoi_gian: Duration,
}
