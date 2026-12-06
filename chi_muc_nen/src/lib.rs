//! Elevated file name index for the "search whole PC" feature (trial build, round 3).
//! Chỉ mục tên tệp quyền cao cho tính năng "tìm cả máy" (bản thử, vòng 3).
//!
//! The `quanlytep_chimuc.exe` process is run by a Task Scheduler task at user
//! logon, with highest privileges, without a UAC prompt (the user registers the
//! task with `thu_nghiem\dang_ky_chi_muc.ps1`). Each run:
//! 1. load the saved index (table + journal ID + journal position) if present;
//! 2. if the journal is still continuous, catch up from the USN journal, otherwise read the MFT raw;
//! 3. follow the journal continuously; save the position periodically, save the table periodically and on exit;
//! 4. answer the non-elevated app over a READ-ONLY named pipe (see `ong`).
//! Tiến trình `quanlytep_chimuc.exe` chạy bằng tác vụ Task Scheduler lúc người
//! dùng đăng nhập, quyền cao nhất, không hiện hộp UAC (người dùng tự đăng ký
//! tác vụ bằng `thu_nghiem\dang_ky_chi_muc.ps1`). Mỗi lần chạy:
//! 1. nạp chỉ mục đã lưu (bảng + mã nhật ký + vị trí nhật ký) nếu có;
//! 2. nhật ký còn liền mạch thì bắt kịp bằng nhật ký USN, không thì đọc thô MFT;
//! 3. theo nhật ký liên tục; lưu vị trí định kỳ, lưu bảng định kỳ và lúc thoát;
//! 4. trả lời ứng dụng quyền thường qua ống có tên CHỈ ĐỌC (xem `ong`).
//!
//! The run log (`nhat_ky.txt`) only has counts, timings, error codes and the build method;
//! never file names.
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
