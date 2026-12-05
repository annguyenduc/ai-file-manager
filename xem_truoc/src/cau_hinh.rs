//! Cấu hình kho và các bể luồng.
use std::path::PathBuf;
use std::time::Duration;

/// Cấu hình khi mở kho. Dùng `CauHinh::default()` rồi sửa trường cần.
#[derive(Clone, Debug)]
pub struct CauHinh {
    /// Tệp kho. `None` = `%LOCALAPPDATA%\QuanLyTep\xem_truoc.sqlite` (tạo thư mục nếu thiếu).
    pub duong_dan_kho: Option<PathBuf>,
    /// Giới hạn dung lượng dùng của kho, tính bằng byte. Mặc định 2 GiB.
    pub gioi_han_byte: u64,
    /// Số luồng giải mã ảnh (WIC). 0 = số lõi lô-gic trừ 2, ít nhất 1.
    pub so_luong_anh: usize,
    /// Số luồng STA gọi IShellItemImageFactory::GetImage. Mặc định 2.
    pub so_luong_vo: usize,
    /// Chất lượng JPEG khi lưu hình không trong suốt. Mặc định 85.
    pub chat_luong_jpeg: u8,
    /// Kho rảnh bao lâu thì thu hồi chỗ trống (incremental_vacuum). Mặc định 3 giây.
    pub cho_ranh_de_co: Duration,
    /// Chỉ ghi lại thời điểm dùng của một hình khi lần ghi trước đã cũ hơn
    /// khoảng này, để không ghi đĩa mỗi lần đọc. Mặc định 1 giờ.
    pub cham_lai_sau: Duration,
}

impl Default for CauHinh {
    fn default() -> Self {
        CauHinh {
            duong_dan_kho: None,
            gioi_han_byte: 2 * 1024 * 1024 * 1024,
            so_luong_anh: 0,
            so_luong_vo: 2,
            chat_luong_jpeg: 85,
            cho_ranh_de_co: Duration::from_secs(3),
            cham_lai_sau: Duration::from_secs(3600),
        }
    }
}

impl CauHinh {
    /// Đường dẫn kho mặc định trong `%LOCALAPPDATA%`. Chỉ tính, không tạo gì.
    pub fn duong_dan_kho_mac_dinh() -> Option<PathBuf> {
        let goc = std::env::var_os("LOCALAPPDATA")?;
        Some(PathBuf::from(goc).join("QuanLyTep").join("xem_truoc.sqlite"))
    }

    /// Số luồng ảnh thực dùng.
    pub(crate) fn so_luong_anh_that(&self) -> usize {
        if self.so_luong_anh > 0 {
            return self.so_luong_anh;
        }
        let loi = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        loi.saturating_sub(2).max(1)
    }
}
