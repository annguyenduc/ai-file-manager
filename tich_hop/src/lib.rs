//! Gắn Quản lý tệp vào Windows: nơi cài (Program Files, ProgramData), mục gỡ
//! (HKLM, chỉ bộ cài ghi), tuỳ chọn mở thư mục bằng Quản lý tệp (chỉ HKCU,
//! không cần quyền quản trị). Bộ cài (`bo_cai`) và ứng dụng (`giao_dien`) dùng chung.

pub mod dang_ky;
pub mod mo_thu_muc;
pub mod noi_cai;

#[cfg(windows)]
pub use dang_ky::{DangKyMay, DangKyThat};
