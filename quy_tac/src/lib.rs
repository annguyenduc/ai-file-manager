//! Tầng quy tắc của trình quản lý tệp: việc nhẹ làm bằng quy tắc, không AI.
//!
//! Ba bước, đúng thiết kế pha 2 (luôn xem trước trước khi đổi tên hay xoá):
//! 1. Lập kế hoạch (KHÔNG ghi đĩa): [`chuan_hoa_ten`], [`dong_bo_ten`], [`don_rac`], [`hieu_lenh`].
//!    Mỗi [`KeHoach`] là danh sách [`Buoc`] có lý do, cờ không chắc, và xung đột nếu có.
//! 2. Áp dụng: [`ap_dung`] làm từng bước, dừng ở bước hỏng, trả [`NhatKy`].
//! 3. Hoàn tác: [`hoan_tac`] đảo các bước trong nhật ký.
//!
//! Tên giữ nguyên chữ như người dùng gõ: tầng này KHÔNG thêm dấu tiếng Việt.

pub mod ap_dung;
pub mod hoan_tac;
pub mod ke_hoach;
pub mod kiem_tra;
pub mod lap;
pub mod lenh;
pub mod rac;
pub mod ten;
pub mod tep;
pub mod thao_tac;
pub mod van_ban;
#[cfg(test)]
mod thu_tam;

pub use ap_dung::theo_doi::{NguoiNghe, Pha, TraLoi};
pub use ap_dung::{ap_dung, ap_dung_voi, BanTrongThung, LoiBuoc, NhatKy, TienDo, ViecDaLam};
pub use hoan_tac::{hoan_tac, ke_hoach_lam_lai, KetQua, KetQuaViec};
pub use ke_hoach::{Buoc, HanhDong, KeHoach, LoaiViec, XungDot};
pub use kiem_tra::kiem_tra;
pub use lap::{chuan_hoa_ten, chuan_hoa_ten_voi, don_rac, don_rac_tep, dong_bo_ten, gom_vao_thu_muc};
pub use lenh::{hieu_lenh, phan_tich_lenh, NguCanh, ViecLenh, YDinh};
pub use rac::NhomRac;
pub use ten::NguonNgay;
pub use tep::{Ngay, TepChon};
