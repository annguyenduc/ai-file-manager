//! Plain-text run log, one line per "machine-time  EVENT key=value ...".
//! Records only counts, timings, error codes and build method; NEVER file names or paths.
//! Nhật ký chạy dạng văn bản, mỗi dòng "giờ máy  SỰ_KIỆN khoá=giá_trị ...".
//! Chỉ ghi số đếm, thời gian, mã lỗi, cách lập; KHÔNG ghi tên hay đường dẫn tệp.
//!
//! The line's leading time is taken IMMEDIATELY when `dong` is called (before the lock, before any file operation),
//! so it is not delayed by slow file opens right after boot. Important timing
//! marks are also written in the line body (e.g. `..._ms=`), not only at the start.
//! Giờ đầu dòng lấy NGAY khi gọi `dong` (trước khoá, trước mọi thao tác tệp),
//! nên không bị trễ vì mở tệp chậm lúc máy vừa khởi động. Các mốc đo quan
//! trọng còn được ghi trong nội dung dòng (vd. `..._ms=`), không chỉ ở đầu dòng.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub struct NhatKyChay {
    duong: PathBuf,
    khoa: Mutex<()>,
}

/// A log over 2 MiB is renamed to `.cu.txt` (keeping one old copy).
/// Nhật ký quá 2 MiB thì đổi tên thành `.cu.txt` (giữ một bản cũ).
const TRAN: u64 = 2 << 20;

impl NhatKyChay {
    pub fn moi(thu_muc: &Path) -> NhatKyChay {
        NhatKyChay { duong: thu_muc.join("nhat_ky.txt"), khoa: Mutex::new(()) }
    }

    pub fn duong(&self) -> &Path {
        &self.duong
    }

    /// Write one line. Write errors are ignored (they never stop the indexer). Returns the time
    /// (seconds) from the call until the write finished (including lock wait and file open).
    /// Ghi một dòng. Lỗi ghi bị bỏ qua (không làm dừng chỉ mục). Trả thời
    /// gian (giây) từ lúc gọi tới lúc ghi xong (gồm chờ khoá, mở tệp).
    pub fn dong(&self, s: &str) -> f64 {
        let gio = crate::win::gio_dia_phuong();
        let t = std::time::Instant::now();
        let _g = self.khoa.lock().unwrap_or_else(|e| e.into_inner());
        if std::fs::metadata(&self.duong).map(|m| m.len() > TRAN).unwrap_or(false) {
            let _ = std::fs::rename(&self.duong, self.duong.with_extension("cu.txt"));
        }
        let dong = format!("{gio}  {}\r\n", s.replace(['\r', '\n'], " "));
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&self.duong) {
            let _ = f.write_all(dong.as_bytes());
        }
        t.elapsed().as_secs_f64()
    }
}
