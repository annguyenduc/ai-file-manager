//! Hậu tố rác trong tên ("final", "copy", "(1)", "v2", "bản cuối", "- Copy"...) và cách tách chữ.
//! Lấy lại từ chương trình quy tắc pha 2, thêm cờ "không chắc" cho các chữ có thể mang nghĩa.
use regex::Regex;
use std::sync::OnceLock;

use crate::van_ban::bo_dau;

fn ngoac() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    // số hoặc chữ rác trong ngoặc: (1), (copy), (bản sao)...
    R.get_or_init(|| {
        Regex::new(r"[(\[]\s*(?:[0-9]+|copy|final|new|mới|moi|cuối|cuoi|bản sao|ban sao|bản cuối|ban cuoi)\s*[)\]]").unwrap()
    })
}

fn phien_ban() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"^(?:v|ver|rev|version|final|copy)\.?[0-9]+(?:\.[0-9]+)*$").unwrap())
}

/// Bỏ các ngoặc rác; trả về chuỗi còn lại và các đoạn đã bỏ.
pub fn bo_ngoac_rac(s: &str) -> (String, Vec<String>) {
    let da_bo: Vec<String> = ngoac().find_iter(s).map(|m| m.as_str().to_string()).collect();
    (ngoac().replace_all(s, " ").into_owned(), da_bo)
}

/// Một chữ đứng riêng là rác chắc chắn: final, copy, new, v2, ver.3...
pub fn la_rac_don(chu: &str) -> bool {
    matches!(chu, "final" | "copy" | "new") || phien_ban().is_match(chu)
}

/// Số chữ rác ở cuối dãy (0 nếu không có) và cờ "không chắc" khi chữ bỏ đi có thể mang nghĩa
/// ("mới" trong "nhà mới", "moi" có thể là "mời", "cuoi" có thể là "cưới").
pub fn rac_cuoi(chu: &[String]) -> (usize, bool) {
    let n = chu.len();
    if n == 0 {
        return (0, false);
    }
    let c1 = chu[n - 1].as_str();
    let p2 = if n >= 2 { chu[n - 2].as_str() } else { "" };
    let c2 = bo_dau(p2);
    let c3 = if n >= 3 { bo_dau(&chu[n - 3]) } else { String::new() };
    let la_so = c1.chars().all(|c| c.is_ascii_digit() || c == '.');
    // "phiên bản 2", "ver 2", "v 2", "copy 2"
    if la_so && n >= 2 {
        if matches!(c2.as_str(), "v" | "ver" | "rev" | "version" | "copy" | "final") {
            return (2, false);
        }
        if n >= 3 && c2 == "ban" && c3 == "phien" {
            return (3, false);
        }
    }
    if c1 == "new" {
        return (1, true);
    }
    if la_rac_don(c1) {
        return (1, false);
    }
    match c1 {
        "nhất" | "nhat" if matches!(p2, "mới" | "moi") => {
            return (if c3 == "ban" { 3 } else { 2 }, false);
        }
        "cuối" | "mới" | "sao" | "cuoi" | "moi" => {}
        _ => return (0, false),
    }
    let k = bo_dau(c1);
    if c2 == "ban" || (c2 == "lan" && k == "cuoi") {
        // "bản cuối", "bản sao", "bản mới", "lần cuối"
        return (2, false);
    }
    if k == "sao" {
        return (0, false); // chữ "sao" đứng riêng không phải rác
    }
    // Viết không dấu thì "moi", "cuoi" có thể là "mời", "cưới": giữ lại khi đi sau các chữ này.
    if c1 == "moi" && matches!(c2.as_str(), "thu" | "giay" | "loi" | "khach" | "thiep" | "duoc") {
        return (0, false);
    }
    if c1 == "cuoi" && matches!(c2.as_str(), "dam" | "le" | "tiec" | "thiep" | "anh") {
        return (0, false);
    }
    // Một chữ "mới"/"cuối" đứng riêng: theo đặc tả là rác, nhưng có thể là một phần nghĩa.
    (1, true)
}

/// Gạch nối dùng làm dấu cách thì đổi thành dấu cách. Giữ lại gạch nối của mã số kiểu `a-a`,
/// `kt-01`, `45-46`: hai bên liền nhau, đều ngắn hoặc có chữ số, và tên còn dấu cách khác.
pub fn bo_gach_noi(s: &str) -> String {
    let co_cach = s.trim().contains(' ');
    let giong_ma = |x: &str| {
        !x.is_empty()
            && x.chars().all(|k| k.is_alphanumeric())
            && (x.chars().any(|k| k.is_ascii_digit()) || x.chars().count() <= 2)
            && !la_rac_don(x)
    };
    let mut kq: Vec<String> = Vec::new();
    for manh in s.split_whitespace() {
        let phan: Vec<&str> = manh.split('-').collect();
        if co_cach && phan.len() >= 2 && phan.len() <= 3 && phan.iter().all(|x| giong_ma(x)) {
            kq.push(manh.to_string());
        } else {
            kq.push(manh.replace('-', " "));
        }
    }
    kq.join(" ")
}

/// Tách thành chữ, bỏ dấu câu dính hai đầu, bỏ mẩu không có chữ hay số.
pub fn tach_chu(s: &str) -> Vec<String> {
    s.split_whitespace()
        .map(|c| c.trim_matches(|k: char| matches!(k, ',' | ';' | '.' | '-' | '(' | ')' | '[' | ']')))
        .filter(|c| c.chars().any(|k| k.is_alphanumeric()))
        .map(|c| c.to_string())
        .collect()
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    fn v(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn hau_to() {
        assert_eq!(rac_cuoi(&v("hop dong v2")), (1, false));
        assert_eq!(rac_cuoi(&v("hop dong phiên bản 2")), (3, false));
        assert_eq!(rac_cuoi(&v("thư mời họp bản cuối")), (2, false));
        assert_eq!(rac_cuoi(&v("thu moi")), (0, false));
        assert_eq!(rac_cuoi(&v("du toan moi")), (1, true));
        assert_eq!(bo_ngoac_rac("mat bang (1)").1, vec!["(1)".to_string()]);
        assert_eq!(bo_gach_noi("truc a-b mat cat"), "truc a-b mat cat");
        assert_eq!(bo_gach_noi("bao-cao-tien-do"), "bao cao tien do");
    }
}
