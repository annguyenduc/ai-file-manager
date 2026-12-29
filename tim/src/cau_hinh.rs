//! Configuration and public types of the index.
//! Cấu hình và các kiểu công khai của chỉ mục.

use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::{Duration, SystemTime};

/// Sự kiện thay đổi trên đĩa từ luồng nền `tim` gửi sang chỉ mục nội dung FTS5.
#[derive(Clone, Debug)]
pub enum SuKienNoiDung {
    /// Một số thư mục cha có tệp thay đổi (tạo/sửa/xóa/đổi tên) từ NTFS USN Journal.
    ThuMucDoi(Vec<PathBuf>),
    /// Toàn bộ một gốc vừa được duyệt lại (lần đầu, mất dấu USN, hoặc gốc không có USN).
    DuyetLaiGoc(PathBuf),
}

/// Configuration for opening the index.
/// Cấu hình mở chỉ mục.
#[derive(Clone, Debug)]
pub struct CauHinh {
    /// Roots to index: a drive ("C:") or a folder ("D:\Du an").
    /// Empty = every fixed drive. Roots on NTFS drives follow the USN journal; other roots
    /// (FAT32, exFAT, ReFS...) are re-walked periodically.
    /// Các gốc cần lập chỉ mục: ổ ("C:") hoặc thư mục ("D:\Du an").
    /// Rỗng = mọi ổ cố định. Gốc trên ổ NTFS thì theo nhật ký USN; gốc khác
    /// (FAT32, exFAT, ReFS...) thì duyệt lại định kỳ.
    pub cac_goc: Vec<PathBuf>,
    /// Folder for index files; default `%LOCALAPPDATA%\QuanLyTep\chi_muc`.
    /// Thư mục lưu tệp chỉ mục; mặc định `%LOCALAPPDATA%\QuanLyTep\chi_muc`.
    pub thu_muc_luu: PathBuf,
    /// Pause between two journal reads while open (default 0.5 seconds).
    /// Khoảng nghỉ giữa hai lần đọc nhật ký khi đang mở (mặc định 0.5 giây).
    pub chu_ky_theo_doi: Duration,
    /// Periodic save interval when something changed (default 10 minutes).
    /// Khoảng lưu lại định kỳ nếu có đổi (mặc định 10 phút).
    pub chu_ky_luu: Duration,
    /// Re-walk interval for roots without a journal (default 15 minutes).
    /// Khoảng duyệt lại cho gốc không có nhật ký (mặc định 15 phút).
    pub chu_ky_duyet_khong_nhat_ky: Duration,
    /// Cap on changed folders per round; above it the whole root is re-walked in the background.
    /// Mức trần số thư mục đổi trong một vòng; vượt thì duyệt lại cả gốc ở nền.
    pub tran_thu_muc_doi: usize,
    /// Maximum retries for a folder that cannot be opened.
    /// Số lần thử lại tối đa cho một thư mục không mở được.
    pub so_lan_thu_lai: u32,
    /// Number of threads used for walking the tree and re-listing.
    /// Số luồng dùng khi duyệt cây và liệt kê lại.
    pub so_luong: usize,
    /// Treat every root as a drive without a journal (FAT32...): walk with
    /// FindFirstFileExW and re-walk periodically. Used to test the non-NTFS
    /// branch on machines with only NTFS; default false.
    /// Coi mọi gốc như ổ không có nhật ký (FAT32...): duyệt bằng
    /// FindFirstFileExW và duyệt lại định kỳ. Dùng để kiểm thử nhánh ổ không
    /// NTFS trên máy chỉ có NTFS; mặc định false.
    pub ep_khong_nhat_ky: bool,
    /// Kênh nhận sự kiện thay đổi thư mục từ USN Journal (tùy chọn, dùng đồng bộ FTS5).
    pub kenh_noi_dung: Option<Sender<SuKienNoiDung>>,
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
            kenh_noi_dung: None,
        }
    }
}

/// Index status (merged over all roots, or for one root).
/// Trạng thái chỉ mục (gộp mọi gốc, hoặc của một gốc).
#[derive(Clone, Debug, PartialEq)]
pub enum TrangThai {
    /// Loading the saved file and catching up from the journal (usually under 1 second).
    /// Đang nạp tệp đã lưu và cập nhật theo nhật ký (thường dưới 1 giây).
    DangNap,
    /// No saved file yet: walking the whole root for the first time (drive C: about 12 to 15 seconds).
    /// Chưa có tệp lưu: đang duyệt cả gốc lần đầu (ổ C: khoảng 12 tới 15 giây).
    DangLapLanDau { so_muc_da_dem: u64 },
    /// Searchable and in sync with the drive as of `cap_nhat_luc`.
    /// Tìm được và đúng với ổ đĩa tới `cap_nhat_luc`.
    SanSang { so_muc: u64, cap_nhat_luc: SystemTime },
    /// Lost track of the journal (or the root has no journal): re-walking in the background;
    /// meanwhile searches still return results from the old list of `so_muc` entries.
    /// Mất dấu nhật ký (hoặc gốc không có nhật ký): đang duyệt lại ở nền;
    /// trong lúc đó tìm vẫn trả kết quả trên danh sách cũ `so_muc` mục.
    DangDuyetLai { so_muc: u64, so_muc_da_dem: u64 },
    /// Could not index the root (or any root).
    /// Không lập được chỉ mục cho gốc (hoặc mọi gốc).
    Loi(String),
    /// `dong()` has been called.
    /// Đã gọi `dong()`.
    DaDong,
}

impl TrangThai {
    /// Searchable over a complete list (ready, or re-walking in the background over the old list).
    /// Đã tìm được trên danh sách đầy đủ (sẵn sàng, hoặc đang duyệt lại trên nền danh sách cũ).
    pub fn tim_duoc(&self) -> bool {
        matches!(self, TrangThai::SanSang { .. } | TrangThai::DangDuyetLai { .. })
    }
}

/// One search hit.
/// Một kết quả tìm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MucTimThay {
    pub duong_dan: PathBuf,
    pub la_thu_muc: bool,
}

/// Result of one search.
/// Kết quả một lần tìm.
#[derive(Clone, Debug, Default)]
pub struct KetQuaTim {
    /// At most `gioi_han` entries: folders first, shorter names first.
    /// Tối đa `gioi_han` mục: thư mục trước, tên ngắn trước.
    pub muc: Vec<MucTimThay>,
    /// Total number of matching entries (including those not returned).
    /// Tổng số mục khớp (kể cả phần không trả về).
    pub tong_so: usize,
    /// Search time.
    /// Thời gian tìm.
    pub thoi_gian: Duration,
}
