//! Khung Agent của trình quản lý tệp là một cửa sổ dòng lệnh đã định dạng, nối thẳng với CLI
//! thật: Claude Code (`claude`) hoặc Antigravity (`agy`). Ứng dụng giữ MỘT tiến trình CLI mở,
//! nói stream-json (mỗi dòng một JSON) trên stdin / stdout, trong thư mục đang xem.
//!
//! - [`noi_chay`]: hai nơi chạy, tìm chương trình, ba mức quyền và cờ dòng lệnh của từng mức.
//! - [`phien`]: tiến trình con ẩn trong Job object (đóng ứng dụng là con chết theo), luồng nền
//!   đọc stdout / stderr, ghi stdin, Dừng giết cả cây tiến trình.
//! - [`su_kien`]: hiểu dòng stream-json của hai CLI thành sự kiện chung (chữ chạy dần, công cụ,
//!   kết quả, bị từ chối, xong lượt).
//! - [`ban_ghi`]: dãy khối của khung (có trần kích thước), giao diện chỉ vẽ lại khối đã đổi.
//! - [`dinh_dang`]: tách khối mã, sửa markdown cho `StyledText` của Slint.
//! - [`du_an`]: gốc dự án và bộ não (`.agents`...) của thư mục đang xem.
//! - [`hoi_thoai`]: hội thoại cũ của một thư mục (kho của chính hai CLI, chỉ đọc).
//! - [`lenh`]: lệnh tại chỗ (`/claude`, `/anti`, `/quyen`, `/model`, `/cd`...).
//! - [`loi`]: lỗi nói bằng lời thường.
//! - [`thong_tin`]: what a CLI tells about itself without a turn (account, models, quota).
//!   Những gì CLI tự cho biết mà không chạy lượt nào (tài khoản, mô hình, hạn mức).
//! - [`chay_ngam`]: a card's command run hidden, its output handed over line by line.
//!   Lệnh của thẻ chạy ẩn, đầu ra được đưa lên từng dòng.
//!
//! Việc tệp có hoàn tác ở crate `quy_tac`.

pub mod ban_ghi;
pub mod chay_ngam;
pub mod dinh_dang;
pub mod du_an;
pub mod hoi_thoai;
pub mod lenh;
pub mod loi;
pub mod noi_chay;
pub mod phien;
pub mod su_kien;
pub mod thong_tin;

pub use ban_ghi::{BanGhi, Khoi, KieuKhoi, ThayDoi};
pub use lenh::{doc_lenh, LenhCuc};
pub use loi::LoiAgent;
pub use noi_chay::{CauHinh, ChuongTrinh, MucQuyen, NoiChay};
pub use phien::{BaoPhien, NhanBao, Phien, TayDung};
pub use su_kien::{BoDoc, KetThuc, SuKien};
