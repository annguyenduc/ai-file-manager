//! Fold names into a comparable form: lowercase, Vietnamese diacritics removed.
//! Gập tên về dạng so sánh được: chữ thường, bỏ dấu tiếng Việt.
//!
//! Used for the search box (case-insensitive, diacritic-insensitive) and for
//! sort keys. Handles both ways of writing diacritics: precomposed (one code point for "ế") and
//! decomposed (base letter plus separate combining marks U+0300..U+036F).
//! Dùng cho ô tìm (không phân biệt hoa thường, không phân biệt dấu) và cho
//! khoá sắp xếp. Xử lý cả hai cách ghi dấu: dựng sẵn (một mã cho "ế") và tổ
//! hợp (chữ gốc kèm dấu rời U+0300..U+036F).

/// Remove the diacritics of a character already in lowercase. Returns `None` if the character is a
/// combining mark (to be dropped entirely).
/// Bỏ dấu của một ký tự đã ở dạng chữ thường. Trả về `None` nếu ký tự là dấu
/// rời (phải bỏ hẳn).
fn bo_dau_ky_tu(c: char) -> Option<char> {
    let goc = match c {
        'à' | 'á' | 'ả' | 'ã' | 'ạ' => 'a',
        'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' => 'a',
        'â' | 'ầ' | 'ấ' | 'ẩ' | 'ẫ' | 'ậ' => 'a',
        'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' => 'e',
        'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' => 'e',
        'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' => 'i',
        'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' => 'o',
        'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' => 'o',
        'ơ' | 'ờ' | 'ớ' | 'ở' | 'ỡ' | 'ợ' => 'o',
        'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' => 'u',
        'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' => 'u',
        'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
        'đ' => 'd',
        // Combining marks (decomposed form): grave, acute, hook, tilde, dot below, circumflex, breve, horn...
        // Dấu rời (dạng tổ hợp): huyền, sắc, hỏi, ngã, nặng, mũ, trăng, móc...
        '\u{0300}'..='\u{036F}' => return None,
        khac => khac,
    };
    Some(goc)
}

/// Fold a string: lowercase and without diacritics.
/// Gập một chuỗi: chữ thường và không dấu.
pub fn gap(chuoi: &str) -> String {
    let mut ket_qua = String::with_capacity(chuoi.len());
    for c in chuoi.chars() {
        if c.is_ascii() {
            ket_qua.push(c.to_ascii_lowercase());
            continue;
        }
        for thuong in c.to_lowercase() {
            if let Some(goc) = bo_dau_ky_tu(thuong) {
                ket_qua.push(goc);
            }
        }
    }
    ket_qua
}

/// Whether `khoa` (folded) contains `tu_tim` (folded). An empty search word always matches.
/// `khoa` (đã gập) có chứa `tu_tim` (đã gập) hay không. Từ tìm rỗng thì luôn khớp.
pub fn khop(khoa: &str, tu_tim: &str) -> bool {
    tu_tim.is_empty() || khoa.contains(tu_tim)
}

/// Split the search text into folded words (dropping empty and duplicate words). Same splitting
/// as the search index (`tim::gap::tach_tu`): a name matches when it contains every word.
/// Tách câu tìm thành các từ đã gập (bỏ từ rỗng, từ trùng). Cùng cách tách
/// với chỉ mục tìm (`tim::gap::tach_tu`): tên khớp khi chứa đủ mọi từ.
pub fn tach_tu(truy_van: &str) -> Vec<String> {
    let mut tu: Vec<String> = Vec::new();
    for t in gap(truy_van).split_whitespace() {
        if !tu.iter().any(|x| x == t) {
            tu.push(t.to_string());
        }
    }
    tu
}

/// `khoa` (folded) contains every word in `tu` (folded). With no words it always matches.
/// `khoa` (đã gập) chứa đủ mọi từ trong `tu` (đã gập). Không có từ nào thì luôn khớp.
pub fn khop_tu(khoa: &str, tu: &[String]) -> bool {
    tu.iter().all(|t| khoa.contains(t.as_str()))
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn gap_chu_hoa_va_dau() {
        assert_eq!(gap("Báo Cáo TIẾN ĐỘ"), "bao cao tien do");
        assert_eq!(gap("Mặt bằng tầng 1.dwg"), "mat bang tang 1.dwg");
        assert_eq!(gap("Khối lượng tổng hợp"), "khoi luong tong hop");
        assert_eq!(gap("ƯỚC LƯỢNG"), "uoc luong");
    }

    #[test]
    fn gap_dang_to_hop() {
        // "ế" written as e + circumflex + acute, "đ" stays a single code point.
        // "ế" ghi bằng e + mũ + sắc, "đ" giữ nguyên là một mã.
        let to_hop = "Tie\u{0302}\u{0301}n \u{0111}o\u{0323}\u{0302}";
        assert_eq!(gap(to_hop), "tien do");
    }

    #[test]
    fn khop_khong_phan_biet() {
        let khoa = gap("Biên bản nghiệm thu 12-11.pdf");
        assert!(khop(&khoa, &gap("NGHIEM")));
        assert!(khop(&khoa, &gap("biên bản")));
        assert!(khop(&khoa, ""));
        assert!(!khop(&khoa, &gap("hợp đồng")));
    }

    #[test]
    fn nhieu_tu_va() {
        let khoa = gap("Báo_cáo tiến độ T10.docx");
        assert_eq!(tach_tu("  BÁO   cáo báo "), ["bao", "cao"]);
        assert!(khop_tu(&khoa, &tach_tu("tiến báo")));
        assert!(khop_tu(&khoa, &tach_tu("t10 DOCX")));
        assert!(!khop_tu(&khoa, &tach_tu("báo xlsx")));
        assert!(khop_tu(&khoa, &tach_tu("   ")));
    }
}
