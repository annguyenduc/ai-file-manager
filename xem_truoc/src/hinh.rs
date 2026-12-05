//! Các kiểu công khai: hình, kết quả, nguồn hình, mức ưu tiên, mã lô.
use std::path::PathBuf;
use std::time::Duration;

/// Hình thu nhỏ đã giải mã, sẵn để vẽ.
///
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
    /// Điểm ảnh tại (x, y) dạng [r, g, b, a].
    pub fn diem(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.rong + x) * 4) as usize;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]]
    }
}

/// Kết quả cho một tệp ở một cỡ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KetQuaHinh {
    /// Có hình.
    Co(Hinh),
    /// Đã thử mọi cách mà không có hình: giao diện dùng biểu tượng theo loại.
    /// Điều này được ghi nhớ trong kho (kèm ngày sửa, kích thước) để khỏi hỏi lại.
    KhongCoHinh,
}

/// Hình có được từ đâu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Nguon {
    /// Đọc lại từ kho, hình còn đúng.
    Kho,
    /// Giải mã bằng WIC (JPEG thu nhỏ 1/8 ngay khi giải mã; PNG, GIF, BMP, TIFF, WebP, HEIC, AVIF...).
    Wic,
    /// Dựng trang đầu bằng Windows.Data.Pdf.
    Pdf,
    /// Hỏi Windows qua IShellItemImageFactory::GetImage (cờ 0x8, chỉ lấy hình thu nhỏ).
    Vo,
    /// Không tạo: thư mục, tệp đã mất hoặc không đọc được thuộc tính. Không ghi vào kho.
    KhongTao,
    /// Lỗi nhất thời (tệp đang bị khoá, bị chặn tạm, lỗi nặng khi tạo): không
    /// ghi gì vào kho; xin lại sau sẽ thử tạo lại.
    TamLoi,
}

/// Mã một lô yêu cầu. Lô sau luôn có mã lớn hơn lô trước (trong một tiến trình).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MaLo(pub u64);

/// Mức ưu tiên của một lô. Cùng mức thì lô mới hơn làm trước;
/// trong một lô thì làm theo thứ tự danh sách đưa vào.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UuTien {
    /// Làm khi rảnh (ví dụ tạo sẵn cho phần chưa cuộn tới).
    Nen = 0,
    Thuong = 1,
    /// Đang hiện trên màn hình.
    Cao = 2,
}

/// Một hình vừa xong, trả qua kênh hoặc hàm gọi lại.
#[derive(Debug)]
pub struct HinhXong {
    pub lo: MaLo,
    /// Đường dẫn tuyệt đối đúng như đã đưa vào `yeu_cau` (sau khi đổi thành tuyệt đối).
    pub duong_dan: PathBuf,
    pub co: u32,
    pub ket_qua: KetQuaHinh,
    pub nguon: Nguon,
    /// Thời gian làm việc này trong luồng nền (kể cả đọc tệp, giải mã, nén).
    pub thoi_gian: Duration,
}
