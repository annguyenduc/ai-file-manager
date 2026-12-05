//! Chỉ mục tên tệp quyền cao cho tính năng "tìm cả máy" (bản thử, vòng 3).
//!
//! Tiến trình `quanlytep_chimuc.exe` chạy bằng tác vụ Task Scheduler lúc người
//! dùng đăng nhập, quyền cao nhất, không hiện hộp UAC (người dùng tự đăng ký
//! tác vụ bằng `thu_nghiem\dang_ky_chi_muc.ps1`). Mỗi lần chạy:
//! 1. nạp chỉ mục đã lưu (bảng + mã nhật ký + vị trí nhật ký) nếu có;
//! 2. nhật ký còn liền mạch thì bắt kịp bằng nhật ký USN, không thì đọc thô MFT;
//! 3. theo nhật ký liên tục; lưu vị trí định kỳ, lưu bảng định kỳ và lúc thoát;
//! 4. trả lời ứng dụng quyền thường qua ống có tên CHỈ ĐỌC (xem `ong`).
//!
//! Nhật ký chạy (`nhat_ky.txt`) chỉ có số đếm, thời gian, mã lỗi và cách lập;
//! không bao giờ có tên tệp.

pub mod bang;
pub mod dich_vu;
pub mod ghi_log;
pub mod ket_thuc;
pub mod luu;
pub mod mft;
pub mod nhat_ky;
pub mod ntfs;
pub mod ong;
pub mod so_khop;
pub mod win;
