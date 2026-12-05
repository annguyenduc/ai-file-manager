//! Tách và ghép tên tệp: phần gốc, đuôi, tiền tố `YYYY-MM`.

/// Tách tên thành (phần gốc, đuôi viết thường). Không có đuôi hợp lệ thì đuôi là None.
/// Đuôi hợp lệ: 1 tới 10 ký tự chữ hoặc số, không toàn số ("Bản 1.2" không có đuôi "2").
pub fn tach_duoi(ten: &str) -> (String, Option<String>) {
    if let Some(vt) = ten.rfind('.') {
        let duoi = &ten[vt + 1..];
        let hop_le = vt > 0
            && !duoi.is_empty()
            && duoi.chars().count() <= 10
            && duoi.chars().all(|c| c.is_ascii_alphanumeric())
            && !duoi.chars().all(|c| c.is_ascii_digit());
        if hop_le {
            return (ten[..vt].to_string(), Some(duoi.to_lowercase()));
        }
    }
    (ten.to_string(), None)
}

/// Đuôi như đang ghi trên tên (giữ hoa thường), để biết có phải viết thường lại không.
pub fn duoi_goc(ten: &str) -> Option<&str> {
    let vt = ten.rfind('.')?;
    (vt > 0).then(|| &ten[vt + 1..])
}

/// Ghép `YYYY-MM <mô tả>.<đuôi>`; phần nào rỗng thì bỏ.
pub fn ghep_ten(nam_thang: &str, mo_ta: &str, duoi: &Option<String>) -> String {
    let mut ten = String::from(nam_thang.trim());
    if !mo_ta.is_empty() {
        if !ten.is_empty() {
            ten.push(' ');
        }
        ten.push_str(mo_ta);
    }
    if let Some(d) = duoi {
        ten.push('.');
        ten.push_str(d);
    }
    ten
}

/// Nếu tên bắt đầu bằng tiền tố chuẩn `YYYY-MM` (hoặc `YYYY-MM-DD`) theo sau là dấu cách,
/// gạch dưới hay gạch nối, trả về (năm, tháng, phần còn lại).
pub fn tien_to_chuan(goc: &str) -> Option<(i32, u32, &str)> {
    let b = goc.as_bytes();
    let la_so = |i: usize| b.get(i).is_some_and(|c| c.is_ascii_digit());
    if !((0..4).all(la_so) && b.get(4) == Some(&b'-') && la_so(5) && la_so(6)) {
        return None;
    }
    let nam: i32 = goc[..4].parse().ok()?;
    let thang: u32 = goc[5..7].parse().ok()?;
    if !(1900..=2099).contains(&nam) || !(1..=12).contains(&thang) {
        return None;
    }
    let mut vt = 7;
    if b.get(7) == Some(&b'-') && la_so(8) && la_so(9) {
        vt = 10;
    }
    let con_lai = &goc[vt..];
    if con_lai.is_empty() {
        return Some((nam, thang, ""));
    }
    if con_lai.starts_with([' ', '_', '-']) {
        return Some((nam, thang, con_lai[1..].trim()));
    }
    None
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn tach_va_ghep() {
        assert_eq!(tach_duoi("Mặt bằng.DWG"), ("Mặt bằng".into(), Some("dwg".into())));
        assert_eq!(tach_duoi("Bản 1.2"), ("Bản 1.2".into(), None));
        assert_eq!(tach_duoi(".gitignore"), (".gitignore".into(), None));
        assert_eq!(ghep_ten("2026-09", "Báo cáo", &Some("docx".into())), "2026-09 Báo cáo.docx");
        assert_eq!(tien_to_chuan("2026-09 Nhật ký"), Some((2026, 9, "Nhật ký")));
        assert_eq!(tien_to_chuan("2026-09-30_Nhật ký"), Some((2026, 9, "Nhật ký")));
        assert_eq!(tien_to_chuan("2026-0930"), None);
    }
}
