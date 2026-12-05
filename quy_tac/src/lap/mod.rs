//! Các hàm lập kế hoạch: chỉ đọc đĩa (tên, cỡ, ngày sửa, có tồn tại không), không ghi gì.
pub mod chuan_hoa;
pub mod don_rac;
pub mod dong_bo;
pub mod gom;

pub use chuan_hoa::{chuan_hoa_ten, chuan_hoa_ten_voi};
pub use don_rac::{don_rac, don_rac_tep};
pub use dong_bo::dong_bo_ten;
pub use gom::gom_vao_thu_muc;
