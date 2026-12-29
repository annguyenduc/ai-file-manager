//! Find files and folders by name across whole drives, instantly, with normal user rights.
//! Tìm tệp và thư mục theo tên trên cả ổ đĩa, tức thì, bằng quyền thường.
//!
//! Design follows the phase-1 summary (`.research/phase_1.md`):
//! - Build the first name list by walking the whole drive with many threads (drive C: 12 to 15 seconds).
//! - Save to disk one file holding names, parent-child links, folder file IDs and the
//!   USN journal position.
//! - On each open: load the file, read the new part of the journal with normal rights (the journal
//!   has no file names, only parent folder IDs), re-list exactly the changed folders.
//! - While open: follow the journal continuously.
//! - Lost track of the journal, over the cap on changed folders, or a drive without a journal
//!   (FAT32...): re-walk the whole root in the background, still searching the old list meanwhile.
//! - Retry queue for folders that cannot be opened.
//! - Does not read the MFT, does not open the drive for raw data, does not require admin rights.
//! Thiết kế theo tổng kết pha 1 (`.research/phase_1.md`):
//! - Lập danh sách tên lần đầu bằng duyệt cả ổ nhiều luồng (ổ C: 12 tới 15 giây).
//! - Lưu xuống đĩa một tệp gồm tên, quan hệ cha con, mã tệp của thư mục và vị
//!   trí nhật ký USN.
//! - Mỗi lần mở: nạp tệp, đọc phần nhật ký mới bằng quyền thường (nhật ký không
//!   có tên tệp, chỉ có mã thư mục cha), liệt kê lại đúng các thư mục có đổi.
//! - Khi đang mở: theo nhật ký liên tục.
//! - Mất dấu nhật ký, vượt mức trần số thư mục đổi, hoặc ổ không có nhật ký
//!   (FAT32...): duyệt lại cả gốc ở nền, trong lúc đó vẫn tìm trên danh sách cũ.
//! - Hàng chờ thử lại cho thư mục không mở được.
//! - Không đọc MFT, không mở ổ để đọc dữ liệu thô, không đòi quyền quản trị.
//!
//! Usage:
//! Dùng:
//! ```no_run
//! let chi_muc = tim::ChiMuc::mo(tim::CauHinh::default());
//! chi_muc.doi_san_sang(std::time::Duration::from_secs(60));
//! let kq = chi_muc.tim("bao cao", 100);
//! println!("{} kết quả", kq.tong_so);
//! chi_muc.dong();
//! ```

mod ap_dung;
mod cap_nhat;
mod cau_hinh;
mod cay;
mod chi_muc;
mod duyet;
mod gap;
mod gon;
mod liet_ke;
mod luu;
mod nen;
mod nhat_ky;
mod o_dia;
pub mod fts5;
pub mod noi_dung;
pub mod ong_chi_muc;
pub mod tim_thu_muc;
mod tim_kiem;
mod win;

#[cfg(test)]
mod kiem_thu;

pub use cau_hinh::{CauHinh, KetQuaTim, MucTimThay, SuKienNoiDung, TrangThai};
pub use chi_muc::ChiMuc;
pub use o_dia::cac_o_co_dinh;
