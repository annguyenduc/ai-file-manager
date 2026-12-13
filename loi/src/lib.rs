//! Core of the file manager.
//! Lõi của trình quản lý tệp.
//!
//! All logic lives here so the UI toolkit can be swapped later without a rewrite:
//! directory listing, sorting, name filtering, back/forward history, multi-tab
//! and dual-pane state. The core NEVER writes, renames or deletes anything on disk.
//! Mọi lô-gíc nằm ở đây để sau này đổi bộ dựng giao diện mà không viết lại:
//! liệt kê thư mục, sắp xếp, lọc theo tên, lịch sử lùi/tới, trạng thái nhiều
//! tab và hai ngăn. Lõi KHÔNG ghi, đổi tên hay xoá gì trên đĩa.
//!
//! Only the `he_thong` module calls Windows APIs (shortcuts, drives, local
//! time, opening files with the default app).
//! Riêng mô-đun `he_thong` gọi API của Windows (lối tắt, ổ đĩa, giờ địa
//! phương, mở tệp bằng ứng dụng mặc định).

pub mod bo_dau;
pub mod dinh_dang;
pub mod he_thong;
pub mod lich_su;
pub mod liet_ke;
pub mod muc;
pub mod ngan;
pub mod ngon_ngu;
pub mod sap_xep;
pub mod tab;
pub mod truy_van;
pub mod vi_tri_ao;
pub mod xem;

pub use lich_su::LichSu;
pub use liet_ke::{liet_ke, thuc_hien, KetQuaLietKe, LoTim, LoiLietKe, YeuCauLietKe, YeuCauTim};
pub use muc::{GiaTriThem, KhoaThem, MucTep, NhomLoai, PhuMuc};
pub use ngan::{Ngan, GIOI_HAN_KET_QUA};
pub use sap_xep::{sap_xep, Cot, SapXep};
pub use tab::{Tab, TabPhien, TrangThai};
pub use truy_van::TruyVan;
pub use vi_tri_ao::ViTriAo;
pub use xem::{KhoXem, NhomTheo, XemThuMuc};
