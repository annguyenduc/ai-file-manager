//! Choose how to create a thumbnail by file extension, and connect to `loi::MucTep`.
//! Chọn cách tạo hình theo đuôi tệp, và nối với `loi::MucTep`.
use std::path::{Path, PathBuf};

/// How to create a thumbnail for a file. Any method that fails falls back to `Vo`.
/// Cách tạo hình cho một tệp. Cách nào thất bại thì rơi xuống `Vo`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CachTao {
    /// Decode with WIC; for JPEG ask the decoder to return a reduced scale directly (1/8).
    /// Giải mã bằng WIC; JPEG thì xin bộ giải mã trả thẳng tỉ lệ nhỏ (1/8).
    Wic,
    /// First page via Windows.Data.Pdf, on a dedicated thread.
    /// Trang đầu bằng Windows.Data.Pdf, trên một luồng riêng.
    Pdf,
    /// Page made from the file's content (Word, Excel, PowerPoint, SVG; src/trang/).
    /// Trang dựng từ nội dung tệp (Word, Excel, PowerPoint, SVG; src/trang/).
    Trang,
    /// Ask Windows: IShellItemImageFactory::GetImage flag 0x8.
    /// Hỏi Windows: IShellItemImageFactory::GetImage cờ 0x8.
    Vo,
}

/// Lowercase file extension, without the dot.
/// Đuôi tệp chữ thường, không dấu chấm.
pub(crate) fn duoi(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Document types whose stored thumbnail may be a blank sheet (tools that write them often leave
/// one): a blank picture from Windows is then treated as no picture.
/// Loại tài liệu mà hình thu nhỏ kèm theo có thể là tờ trắng (công cụ tạo tệp hay để lại): khi đó
/// hình trắng Windows trả về coi như không có hình.
pub(crate) fn la_tai_lieu(p: &Path) -> bool {
    let d = duoi(p);
    crate::trang::loai(&d).is_some() || matches!(d.as_str(), "pdf" | "doc" | "dot" | "xls" | "xlt" | "xlsb" | "ppt" | "pps" | "odt" | "ods" | "odp" | "rtf")
}

/// How to create the thumbnail, by file extension.
/// Cách tạo hình theo đuôi tệp.
pub fn cach_tao(p: &Path) -> CachTao {
    match duoi(p).as_str() {
        "jpg" | "jpeg" | "jpe" | "jfif" | "png" | "gif" | "bmp" | "dib" | "tif" | "tiff" | "webp"
        | "heic" | "heif" | "avif" | "ico" | "jxr" | "wdp" => CachTao::Wic,
        "pdf" => CachTao::Pdf,
        d if crate::trang::loai(d).is_some() => CachTao::Trang,
        _ => CachTao::Vo,
    }
}

/// Whether an entry in the core's list should get a thumbnail request (not for directories).
/// Mục trong danh sách của lõi có nên xin hình không (thư mục thì không).
pub fn nen_xin_hinh(muc: &loi::MucTep) -> bool {
    !muc.la_thu_muc
}

/// The (path, modified date, size) triple of an entry, for calling `lay_ngay`.
/// The core's modified date is seconds since 1970 (UTC), the same unit the store uses.
/// Returns `None` for a directory or if the core could not read the modified date.
/// Bộ ba (đường dẫn, ngày sửa, kích thước) của một mục, để gọi `lay_ngay`.
/// Ngày sửa của lõi là giây từ 1970 (UTC), đúng đơn vị kho dùng.
/// Trả `None` nếu là thư mục hoặc lõi không đọc được ngày sửa.
pub fn khoa_muc(thu_muc: &Path, muc: &loi::MucTep) -> Option<(PathBuf, i64, u64)> {
    if !nen_xin_hinh(muc) {
        return None;
    }
    Some((thu_muc.join(&muc.ten), muc.ngay_sua?, muc.kich_thuoc))
}
