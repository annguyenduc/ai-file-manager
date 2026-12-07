//! Thumbnails for the file manager: created in the background and stored in a dedicated store.
//! Hình thu nhỏ cho trình quản lý tệp: tạo ở nền và lưu trong một kho riêng.
//!
//! Design per the phase 3 summary (`phase_3.md`):
//! - The store is ONE SQLite file in WAL mode. Each image carries the path, modified date and size
//!   of the source file; on fetch these two numbers are compared to know whether the image is still valid.
//! - Created in the background by several threads, written to the store in batches (one writer thread, IMMEDIATE transactions).
//! - JPEG decodes straight to 1/8 scale with WIC; other images go through WIC; PDF first pages via
//!   Windows.Data.Pdf on a dedicated thread; remaining types ask Windows via
//!   `IShellItemImageFactory::GetImage` flag 0x8. With no image, "no image" is remembered.
//! - Space limit: when exceeded, the least recently used images are dropped; when idle, free space is reclaimed.
//! Thiết kế theo tổng kết pha 3 (`phase_3.md`):
//! - Kho là MỘT tệp SQLite chế độ WAL. Mỗi hình kèm đường dẫn, ngày sửa và kích
//!   thước tệp gốc; lấy ra thì so hai số đó để biết hình còn đúng.
//! - Tạo ở nền bằng nhiều luồng, ghi vào kho theo lô (một luồng ghi, giao dịch IMMEDIATE).
//! - JPEG giải mã thẳng ra tỉ lệ 1/8 bằng WIC; ảnh khác qua WIC; PDF trang đầu bằng
//!   Windows.Data.Pdf trên một luồng riêng; loại còn lại hỏi Windows bằng
//!   `IShellItemImageFactory::GetImage` cờ 0x8. Không có hình thì ghi nhớ "không có hình".
//! - Giới hạn dung lượng: vượt thì bỏ hình lâu không dùng nhất, rảnh thì thu hồi chỗ trống.
//!
//! Threads: `so_luong_anh` image threads (default logical cores minus 2), 1 PDF thread,
//! `so_luong_vo` STA threads for GetImage (default 2), 1 writer thread.
//! Luồng: `so_luong_anh` luồng ảnh (mặc định số lõi lô-gic trừ 2), 1 luồng PDF,
//! `so_luong_vo` luồng STA cho GetImage (mặc định 2), 1 luồng ghi.

mod anh;
mod cau_hinh;
mod doc;
mod don;
mod exif;
mod ghi;
mod hang_cho;
mod hinh;
mod kho_sql;
mod kho_xem_truoc;
mod loai;
mod ma_hoa;
mod pdf;
mod tep;
mod tho;
mod trang;
mod vo;
mod wic;

#[cfg(test)]
mod kiem_thu;

pub use cau_hinh::CauHinh;
pub use hinh::{canh_vua_o, Hinh, HinhXong, KetQuaHinh, MaLo, Nguon, UuTien};
pub use kho_xem_truoc::{KhoXemTruoc, LoiKho, ThongKeKho};
pub use loai::{cach_tao, khoa_muc, nen_xin_hinh, CachTao};
pub use tep::chi_o_dam_may;
pub use trang::{co_trang, muc_zip, TaiLieu, TrangXem};

/// Small thumbnail size (list, small grid).
/// Cỡ hình nhỏ (danh sách, lưới nhỏ).
pub const CO_NHO: u32 = 96;
/// Large thumbnail size (large grid, preview pane).
/// Cỡ hình lớn (lưới lớn, ngăn xem trước).
pub const CO_LON: u32 = 256;
