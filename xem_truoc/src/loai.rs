//! Chọn cách tạo hình theo đuôi tệp, và nối với `loi::MucTep`.
use std::path::{Path, PathBuf};

/// Cách tạo hình cho một tệp. Cách nào thất bại thì rơi xuống `Vo`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CachTao {
    /// Giải mã bằng WIC; JPEG thì xin bộ giải mã trả thẳng tỉ lệ nhỏ (1/8).
    Wic,
    /// Trang đầu bằng Windows.Data.Pdf, trên một luồng riêng.
    Pdf,
    /// Hỏi Windows: IShellItemImageFactory::GetImage cờ 0x8.
    Vo,
}

/// Đuôi tệp chữ thường, không dấu chấm.
pub(crate) fn duoi(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Cách tạo hình theo đuôi tệp.
pub fn cach_tao(p: &Path) -> CachTao {
    match duoi(p).as_str() {
        "jpg" | "jpeg" | "jpe" | "jfif" | "png" | "gif" | "bmp" | "dib" | "tif" | "tiff" | "webp"
        | "heic" | "heif" | "avif" | "ico" | "jxr" | "wdp" => CachTao::Wic,
        "pdf" => CachTao::Pdf,
        _ => CachTao::Vo,
    }
}

/// Mục trong danh sách của lõi có nên xin hình không (thư mục thì không).
pub fn nen_xin_hinh(muc: &loi::MucTep) -> bool {
    !muc.la_thu_muc
}

/// Bộ ba (đường dẫn, ngày sửa, kích thước) của một mục, để gọi `lay_ngay`.
/// Ngày sửa của lõi là giây từ 1970 (UTC), đúng đơn vị kho dùng.
/// Trả `None` nếu là thư mục hoặc lõi không đọc được ngày sửa.
pub fn khoa_muc(thu_muc: &Path, muc: &loi::MucTep) -> Option<(PathBuf, i64, u64)> {
    if !nen_xin_hinh(muc) {
        return None;
    }
    Some((thu_muc.join(&muc.ten), muc.ngay_sua?, muc.kich_thuoc))
}
