//! Lets another part of the program follow a job file by file and answer when one fails: the
//! separate job window (giao_dien/src/cua_so_viec.rs). Without a listener everything works as
//! before: the first failure stops the job.
//! Để nơi khác theo dõi một việc tới từng tệp và trả lời khi một tệp hỏng: cửa sổ việc tách rời
//! (giao_dien/src/cua_so_viec.rs). Không có người nghe thì mọi thứ như cũ: hỏng tệp đầu là dừng.
use std::path::{Path, PathBuf};

/// What to do with the file that just failed.
/// Làm gì với tệp vừa hỏng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TraLoi {
    ThuLai,
    BoQua,
    /// Stop the whole job. / Dừng cả việc.
    Dung,
}

/// Which stage the job is in.
/// Việc đang ở giai đoạn nào.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pha {
    /// Counting files and bytes. / Đang đếm tệp và dung lượng.
    Dem,
    Lam,
    /// Comparing the copy with the source before the source is deleted.
    /// Đang so bản chép với nguồn trước khi xoá nguồn.
    SoLai,
    /// Removing the source after a move, or an unfinished copy after a cancel.
    /// Đang xoá nguồn sau khi chuyển, hoặc bản chép dở sau khi huỷ.
    Don,
}

/// Called from the working threads (several at once): return quickly, except `hoi_loi`.
/// Được gọi từ các luồng đang làm (nhiều luồng cùng lúc): trả về nhanh, trừ `hoi_loi`.
pub trait NguoiNghe: Send + Sync + std::fmt::Debug {
    /// Every file of the job with its size, in working order.
    /// Mọi tệp của việc kèm cỡ, theo thứ tự làm.
    fn danh_sach(&self, tep: Vec<(PathBuf, u64)>);
    fn pha(&self, pha: Pha);
    fn bat_dau(&self, tep: &Path, co: u64);
    fn tien(&self, tep: &Path, xong: u64);
    fn xong(&self, tep: &Path, loi: Option<&str>);
    /// Waits for the user's answer. / Chờ người dùng trả lời.
    fn hoi_loi(&self, tep: &Path, loi: &str) -> TraLoi;
}
