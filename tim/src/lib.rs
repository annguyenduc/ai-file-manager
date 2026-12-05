//! Tìm tệp và thư mục theo tên trên cả ổ đĩa, tức thì, bằng quyền thường.
//!
//! Thiết kế theo tổng kết pha 1 (`2_XU_LY/nghien_cuu/phase_1.md`):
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
pub mod ong_chi_muc;
pub mod tim_thu_muc;
mod tim_kiem;
mod win;

#[cfg(test)]
mod kiem_thu;

pub use cau_hinh::{CauHinh, KetQuaTim, MucTimThay, TrangThai};
pub use chi_muc::ChiMuc;
pub use o_dia::cac_o_co_dinh;
