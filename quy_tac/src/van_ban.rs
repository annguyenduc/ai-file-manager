//! Tiện ích chữ dùng chung: dạng Unicode dựng sẵn, bỏ dấu để so khớp, viết hoa chữ đầu.
//!
//! Tầng quy tắc KHÔNG thêm dấu tiếng Việt: tên giữ nguyên chữ như người dùng gõ.
//! Bỏ dấu ở đây chỉ để so khớp từ khoá, không bao giờ dùng để dựng tên mới.

use unicode_normalization::UnicodeNormalization;

/// Đưa về dạng Unicode dựng sẵn (NFC).
pub fn nfc(s: &str) -> String {
    s.nfc().collect()
}

/// Chữ thường, không dấu (dùng chung bảng gập của lõi `loi`).
pub fn bo_dau(s: &str) -> String {
    loi::bo_dau::gap(s)
}

/// Khoá so tên tệp trên Windows: không phân biệt hoa thường (NTFS), giữ nguyên dấu.
pub fn khoa_ten(s: &str) -> String {
    s.to_lowercase()
}

/// Viết hoa chữ cái đầu tiên, giữ nguyên phần còn lại.
pub fn viet_hoa_dau(s: &str) -> String {
    let mut ky_tu = s.chars();
    match ky_tu.next() {
        Some(dau) => dau.to_uppercase().collect::<String>() + ky_tu.as_str(),
        None => String::new(),
    }
}

/// Chữ có toàn bộ ký tự chữ cái là chữ hoa và có ít nhất hai chữ cái (ví dụ "UBND", "BIM").
pub fn la_chu_viet_tat(chu: &str) -> bool {
    let chu_cai: Vec<char> = chu.chars().filter(|c| c.is_alphabetic()).collect();
    chu_cai.len() >= 2 && chu_cai.iter().all(|c| c.is_uppercase())
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn bo_dau_va_nfc() {
        assert_eq!(bo_dau("Báo Cáo TIẾN ĐỘ"), "bao cao tien do");
        assert_eq!(nfc("Tie\u{0302}\u{0301}n"), "Tiến");
        assert_eq!(viet_hoa_dau("đơn giá"), "Đơn giá");
        assert!(la_chu_viet_tat("UBND"));
        assert!(!la_chu_viet_tat("Ubnd"));
        assert!(!la_chu_viet_tat("A"));
    }
}
