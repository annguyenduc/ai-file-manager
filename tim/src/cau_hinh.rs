//! Cấu hình và các kiểu công khai của chỉ mục.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

/// Cấu hình mở chỉ mục.
#[derive(Clone, Debug)]
pub struct CauHinh {
    /// Các gốc cần lập chỉ mục: ổ ("C:") hoặc thư mục ("D:\Du an").
    /// Rỗng = mọi ổ cố định. Gốc trên ổ NTFS thì theo nhật ký USN; gốc khác
    /// (FAT32, exFAT, ReFS...) thì duyệt lại định kỳ.
    pub cac_goc: Vec<PathBuf>,
    /// Thư mục lưu tệp chỉ mục; mặc định `%LOCALAPPDATA%\QuanLyTep\chi_muc`.
    pub thu_muc_luu: PathBuf,
    /// Khoảng nghỉ giữa hai lần đọc nhật ký khi đang mở (mặc định 0.5 giây).
    pub chu_ky_theo_doi: Duration,
    /// Khoảng lưu lại định kỳ nếu có đổi (mặc định 10 phút).
    pub chu_ky_luu: Duration,
    /// Khoảng duyệt lại cho gốc không có nhật ký (mặc định 15 phút).
    pub chu_ky_duyet_khong_nhat_ky: Duration,
    /// Mức trần số thư mục đổi trong một vòng; vượt thì duyệt lại cả gốc ở nền.
    pub tran_thu_muc_doi: usize,
    /// Số lần thử lại tối đa cho một thư mục không mở được.
    pub so_lan_thu_lai: u32,
    /// Số luồng dùng khi duyệt cây và liệt kê lại.
    pub so_luong: usize,
    /// Coi mọi gốc như ổ không có nhật ký (FAT32...): duyệt bằng
    /// FindFirstFileExW và duyệt lại định kỳ. Dùng để kiểm thử nhánh ổ không
    /// NTFS trên máy chỉ có NTFS; mặc định false.
    pub ep_khong_nhat_ky: bool,
}

impl Default for CauHinh {
    fn default() -> Self {
        let luu = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("QuanLyTep")
            .join("chi_muc");
        let so_luong = std::thread::available_parallelism().map(|v| v.get()).unwrap_or(8).clamp(4, 32);
        CauHinh {
            cac_goc: Vec::new(),
            thu_muc_luu: luu,
            chu_ky_theo_doi: Duration::from_millis(500),
            chu_ky_luu: Duration::from_secs(600),
            chu_ky_duyet_khong_nhat_ky: Duration::from_secs(900),
            tran_thu_muc_doi: 20_000,
            so_lan_thu_lai: 3,
            so_luong,
            ep_khong_nhat_ky: false,
        }
    }
}

/// Trạng thái chỉ mục (gộp mọi gốc, hoặc của một gốc).
#[derive(Clone, Debug, PartialEq)]
pub enum TrangThai {
    /// Đang nạp tệp đã lưu và cập nhật theo nhật ký (thường dưới 1 giây).
    DangNap,
    /// Chưa có tệp lưu: đang duyệt cả gốc lần đầu (ổ C: khoảng 12 tới 15 giây).
    DangLapLanDau { so_muc_da_dem: u64 },
    /// Tìm được và đúng với ổ đĩa tới `cap_nhat_luc`.
    SanSang { so_muc: u64, cap_nhat_luc: SystemTime },
    /// Mất dấu nhật ký (hoặc gốc không có nhật ký): đang duyệt lại ở nền;
    /// trong lúc đó tìm vẫn trả kết quả trên danh sách cũ `so_muc` mục.
    DangDuyetLai { so_muc: u64, so_muc_da_dem: u64 },
    /// Không lập được chỉ mục cho gốc (hoặc mọi gốc).
    Loi(String),
    /// Đã gọi `dong()`.
    DaDong,
}

impl TrangThai {
    /// Đã tìm được trên danh sách đầy đủ (sẵn sàng, hoặc đang duyệt lại trên nền danh sách cũ).
    pub fn tim_duoc(&self) -> bool {
        matches!(self, TrangThai::SanSang { .. } | TrangThai::DangDuyetLai { .. })
    }
}

/// Một kết quả tìm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MucTimThay {
    pub duong_dan: PathBuf,
    pub la_thu_muc: bool,
}

/// Kết quả một lần tìm.
#[derive(Clone, Debug, Default)]
pub struct KetQuaTim {
    /// Tối đa `gioi_han` mục: thư mục trước, tên ngắn trước.
    pub muc: Vec<MucTimThay>,
    /// Tổng số mục khớp (kể cả phần không trả về).
    pub tong_so: usize,
    /// Thời gian tìm.
    pub thoi_gian: Duration,
}
