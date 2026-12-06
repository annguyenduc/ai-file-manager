//! Source file attributes and the store key.
//! Thuộc tính tệp gốc và khoá trong kho.
use std::fs::Metadata;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// (modified date, size) of a file. The modified date is seconds since 1970 (UTC), computed
/// exactly like `loi::liet_ke` so the values the core passes in match the values the store keeps.
/// (ngày sửa, kích thước) của tệp. Ngày sửa là giây từ 1970 (UTC), tính
/// giống hệt `loi::liet_ke` để giá trị lõi đưa vào khớp với giá trị kho lưu.
pub(crate) fn thuoc_tinh(md: &Metadata) -> (i64, u64) {
    let ngay = md
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    (ngay, md.len())
}

/// Store key of a path: lowercase, `\` separators. Windows is
/// case-insensitive, so `A.JPG` and `a.jpg` are the same file.
/// Khoá của một đường dẫn trong kho: chữ thường, dấu `\`. Windows không
/// phân biệt hoa thường nên `A.JPG` và `a.jpg` là một tệp.
pub(crate) fn khoa(p: &Path) -> String {
    p.to_string_lossy().replace('/', "\\").to_lowercase()
}

/// Convert to an absolute path (Windows.Data.Pdf and GetImage require it).
/// Đổi thành đường dẫn tuyệt đối (Windows.Data.Pdf và GetImage cần vậy).
pub(crate) fn tuyet_doi(p: &Path) -> PathBuf {
    std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf())
}

/// Seconds since 1970, now.
/// Giây từ 1970 lúc này.
pub(crate) fn bay_gio() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}
