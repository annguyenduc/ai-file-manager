//! The app's data folder (preview image store, whole-PC search index,
//! settings, rule log). Defaults to `%LOCALAPPDATA%\QuanLyTep`; change it with
//! `--du-lieu`. Auto-run mode without `--du-lieu` has no folder
//! at all: the app writes no data (so test runs do not touch real data).
//! Thư mục dữ liệu của ứng dụng (kho hình xem trước, chỉ mục tìm cả máy,
//! cài đặt, nhật ký quy tắc). Mặc định `%LOCALAPPDATA%\QuanLyTep`; đổi bằng
//! `--du-lieu`. Chế độ tự chạy mà không có `--du-lieu` thì không có thư mục
//! nào: ứng dụng không ghi dữ liệu gì (để lần thử không đụng dữ liệu thật).

use std::path::PathBuf;
use std::sync::OnceLock;

static THU_MUC: OnceLock<Option<PathBuf>> = OnceLock::new();

/// Set once at startup.
/// Đặt một lần lúc khởi động.
pub fn dat(thu_muc: Option<PathBuf>) {
    let _ = THU_MUC.set(thu_muc);
}

/// The data folder, `None` when this run is not allowed to write data.
/// Thư mục dữ liệu, `None` khi lần chạy này không được ghi dữ liệu.
pub fn thu_muc() -> Option<PathBuf> {
    THU_MUC.get().cloned().flatten()
}

/// Path of a file or subfolder inside the data folder.
/// Đường dẫn một tệp hoặc thư mục con trong thư mục dữ liệu.
pub fn duong(ten: &str) -> Option<PathBuf> {
    thu_muc().map(|g| g.join(ten))
}

/// Reads a key from the settings file `cai_dat.txt` (one `key=value` per line).
/// Đọc một khoá của tệp cài đặt `cai_dat.txt` (mỗi dòng `khoá=giá trị`).
pub fn doc_cai_dat(khoa: &str) -> Option<String> {
    let van_ban = std::fs::read_to_string(duong("cai_dat.txt")?).ok()?;
    van_ban.lines().find_map(|dong| {
        let (k, v) = dong.split_once('=')?;
        (k.trim() == khoa).then(|| v.trim().to_string())
    })
}

/// Writes a key to the settings file (keeps the other keys).
/// Ghi một khoá vào tệp cài đặt (giữ các khoá khác).
pub fn ghi_cai_dat(khoa: &str, gia_tri: &str) -> Result<(), String> {
    let tep = duong("cai_dat.txt").ok_or("Lần chạy này không có thư mục dữ liệu")?;
    let cu = std::fs::read_to_string(&tep).unwrap_or_default();
    let mut dong: Vec<String> = cu
        .lines()
        .filter(|d| d.split_once('=').map(|(k, _)| k.trim() != khoa).unwrap_or(!d.trim().is_empty()))
        .map(str::to_string)
        .collect();
    dong.push(format!("{khoa}={gia_tri}"));
    if let Some(cha) = tep.parent() {
        std::fs::create_dir_all(cha).map_err(|e| e.to_string())?;
    }
    std::fs::write(&tep, dong.join("\n") + "\n").map_err(|e| e.to_string())
}
