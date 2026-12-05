//! Quy tắc về tên tệp (hàm thuần, không đụng đĩa): tách đuôi, ngày trong tên, hậu tố rác,
//! đề xuất tên chuẩn, đặt tên theo tệp mẫu.
pub mod chuan;
pub mod dong_bo;
pub mod hau_to;
pub mod may_anh;
pub mod ngay;
pub mod tach;

pub use chuan::{de_xuat_ten, DeXuatTen, NguonNgay};
pub use may_anh::la_ten_may_anh;
pub use dong_bo::{mo_ta_mau, ten_dong_bo};
