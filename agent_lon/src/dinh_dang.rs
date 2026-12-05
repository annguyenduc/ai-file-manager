//! Định dạng nhẹ cho chữ trả lời: tách khối mã (```…```) và bảng ra thành đoạn chữ đều (phông
//! đơn cách), phần còn lại sửa thành markdown mà `StyledText` của Slint 1.19 nhận được.
//!
//! `StyledText` nhận đậm, nghiêng, gạch, mã trong dòng, liên kết, danh sách; KHÔNG nhận tiêu
//! đề, trích dẫn, khối mã, bảng, đường kẻ, HTML (gặp là lỗi cả đoạn). Nên: tiêu đề thành chữ
//! đậm, bỏ dấu trích dẫn và đường kẻ, thoát `<` và `![` ngoài mã trong dòng, bỏ thụt đầu dòng
//! của dòng thường (thụt 4 dấu cách là khối mã thụt). Giao diện vẫn có lối lùi: đoạn nào Slint
//! vẫn không nhận thì hiện chữ thường.

/// Một đoạn để vẽ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Doan {
    /// Đoạn mã / bảng: phông đơn cách, nền riêng.
    pub ma: bool,
    /// Ngôn ngữ ghi sau ``` (nếu có).
    pub ngon_ngu: String,
    /// Đoạn mã: chữ nguyên văn. Đoạn chữ: markdown đã sửa cho `StyledText`.
    pub chu: String,
}

fn la_dong_bang(t: &str) -> bool {
    let t = t.trim();
    t.starts_with('|') && t.len() > 1 && t[1..].contains('|')
}

/// Mở / đóng rào mã: trả độ dài và ký tự rào nếu dòng là rào.
fn rao(t: &str) -> Option<(char, usize, String)> {
    let t = t.trim_start();
    let c = t.chars().next()?;
    if c != '`' && c != '~' {
        return None;
    }
    let n = t.chars().take_while(|&x| x == c).count();
    (n >= 3).then(|| (c, n, t[n * c.len_utf8()..].trim().to_string()))
}

/// Tách chữ trả lời thành các đoạn chữ / mã theo thứ tự.
pub fn tach_doan(md: &str) -> Vec<Doan> {
    let mut ra: Vec<Doan> = Vec::new();
    let mut chu: Vec<&str> = Vec::new();
    let mut ma: Vec<&str> = Vec::new();
    let mut trong_ma: Option<(char, usize, String)> = None;
    let mut bang: Vec<&str> = Vec::new();
    let day_chu = |chu: &mut Vec<&str>, ra: &mut Vec<Doan>| {
        if chu.iter().any(|d| !d.trim().is_empty()) {
            ra.push(Doan { ma: false, ngon_ngu: String::new(), chu: md_an_toan(&chu.join("\n")) });
        }
        chu.clear();
    };
    let day_bang = |bang: &mut Vec<&str>, ra: &mut Vec<Doan>| {
        if !bang.is_empty() {
            ra.push(Doan { ma: true, ngon_ngu: ::loi::ngon_ngu::tr("table", "bảng").into(), chu: bang.join("\n") });
        }
        bang.clear();
    };
    for dong in md.split('\n') {
        let dong = dong.strip_suffix('\r').unwrap_or(dong);
        if let Some((c, n, _)) = &trong_ma {
            match rao(dong) {
                Some((c2, n2, ref sau)) if c2 == *c && n2 >= *n && sau.is_empty() => {
                    let ngon_ngu = trong_ma.take().map(|x| x.2).unwrap_or_default();
                    ra.push(Doan { ma: true, ngon_ngu, chu: ma.join("\n") });
                    ma.clear();
                }
                _ => ma.push(dong),
            }
            continue;
        }
        if let Some(r) = rao(dong) {
            day_chu(&mut chu, &mut ra);
            day_bang(&mut bang, &mut ra);
            trong_ma = Some(r);
            continue;
        }
        if la_dong_bang(dong) {
            day_chu(&mut chu, &mut ra);
            bang.push(dong);
            continue;
        }
        day_bang(&mut bang, &mut ra);
        chu.push(dong);
    }
    day_chu(&mut chu, &mut ra);
    day_bang(&mut bang, &mut ra);
    // Rào chưa đóng (đang chạy dần): phần đã có vẫn là mã.
    if let Some((_, _, ngon_ngu)) = trong_ma {
        ra.push(Doan { ma: true, ngon_ngu, chu: ma.join("\n") });
    }
    ra
}

/// Dòng là mục danh sách không (`- `, `* `, `+ `, `1. `, `1) `).
fn la_muc_ds(t: &str) -> bool {
    let mut cs = t.chars();
    match cs.next() {
        Some('-' | '*' | '+') => matches!(cs.next(), Some(' ')),
        Some(c) if c.is_ascii_digit() => {
            let so = t.chars().take_while(|c| c.is_ascii_digit()).count();
            let sau = &t[so..];
            so <= 9 && (sau.starts_with(". ") || sau.starts_with(") "))
        }
        _ => false,
    }
}

/// Thoát `<`, `![` ngoài mã trong dòng (giữ nguyên trong cặp dấu huyền).
fn thoat(dong: &str) -> String {
    let mut ra = String::with_capacity(dong.len() + 8);
    let cs: Vec<char> = dong.chars().collect();
    let mut i = 0;
    let mut mo: Option<usize> = None;
    while i < cs.len() {
        let c = cs[i];
        if c == '`' {
            let n = cs[i..].iter().take_while(|&&x| x == '`').count();
            match mo {
                None => {
                    // Chỉ mở khi còn dấu đóng cùng độ dài phía sau.
                    let sau: String = cs[i + n..].iter().collect();
                    let rao = "`".repeat(n);
                    if sau.contains(&rao) {
                        mo = Some(n);
                    }
                }
                Some(m) if m == n => mo = None,
                _ => {}
            }
            for _ in 0..n {
                ra.push('`');
            }
            i += n;
            continue;
        }
        if mo.is_none() {
            if c == '<' {
                ra.push_str("\\<");
                i += 1;
                continue;
            }
            if c == '!' && cs.get(i + 1) == Some(&'[') {
                ra.push_str("\\!");
                i += 1;
                continue;
            }
        }
        ra.push(c);
        i += 1;
    }
    ra
}

/// Sửa markdown (không có khối mã, bảng) cho `StyledText` nhận được.
pub fn md_an_toan(md: &str) -> String {
    let mut ra: Vec<String> = Vec::new();
    for dong in md.split('\n') {
        let dong = dong.strip_suffix('\r').unwrap_or(dong);
        let mut t = dong.trim_start();
        // Trích dẫn: bỏ dấu '>'.
        while let Some(s) = t.strip_prefix('>') {
            t = s.trim_start();
        }
        // Đường kẻ, gạch dưới tiêu đề kiểu setext: bỏ.
        let gon: String = t.chars().filter(|c| !c.is_whitespace()).collect();
        if gon.len() >= 3 && (gon.chars().all(|c| c == '-') || gon.chars().all(|c| c == '*') || gon.chars().all(|c| c == '_') || gon.chars().all(|c| c == '='))
        {
            ra.push(String::new());
            continue;
        }
        // Tiêu đề: chữ đậm.
        let thang = t.chars().take_while(|&c| c == '#').count();
        if (1..=6).contains(&thang) && (t.len() == thang || t[thang..].starts_with(' ')) {
            let noi_dung = t[thang..].trim().trim_end_matches('#').trim();
            if noi_dung.is_empty() {
                ra.push(String::new());
            } else {
                let noi_dung = noi_dung.trim_matches('*');
                ra.push(format!("**{}**", thoat(noi_dung)));
            }
            continue;
        }
        if la_muc_ds(t) {
            // Giữ thụt (danh sách lồng); việc cần làm thành ô vuông.
            let thut = &dong[..dong.len() - dong.trim_start().len()];
            let thut = if dong.trim_start().starts_with('>') { "" } else { thut };
            let mut m = t.to_string();
            for (cu, moi) in [("[ ] ", "☐ "), ("[x] ", "☑ "), ("[X] ", "☑ ")] {
                if let Some(p) = m.find(cu) {
                    if p <= 4 {
                        m.replace_range(p..p + cu.len(), moi);
                    }
                }
            }
            ra.push(format!("{thut}{}", thoat(&m)));
            continue;
        }
        ra.push(thoat(t));
    }
    ra.join("\n")
}

/// Bỏ dấu markdown để chép ra chữ thường (nút "Sao chép" chép nguyên văn nên ít dùng).
pub fn chu_thuong(md: &str) -> String {
    md.replace("**", "").replace('`', "")
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn tach_ma_va_bang() {
        let md = "# Kết quả\nCó **2** tệp:\n- `a.txt`\n- b.md\n\n```powershell\nGet-ChildItem\n  | Select Name\n```\n| A | B |\n|---|---|\n| 1 | 2 |\nXong.";
        let d = tach_doan(md);
        assert_eq!(d.len(), 4, "{d:?}");
        assert!(!d[0].ma && d[0].chu.starts_with("**Kết quả**\nCó **2** tệp:\n- `a.txt`"));
        assert!(d[1].ma && d[1].ngon_ngu == "powershell" && d[1].chu == "Get-ChildItem\n  | Select Name");
        assert!(d[2].ma && d[2].chu.lines().count() == 3);
        assert_eq!(d[3].chu, "Xong.");
    }

    #[test]
    fn rao_chua_dong_van_la_ma() {
        let d = tach_doan("Đây:\n```\nlệnh 1\nlệnh 2");
        assert_eq!(d.len(), 2);
        assert!(d[1].ma && d[1].chu == "lệnh 1\nlệnh 2");
        // Rào ~~~ và rào dài hơn.
        let d = tach_doan("~~~~\n```\nx\n~~~~");
        assert_eq!(d, vec![Doan { ma: true, ngon_ngu: String::new(), chu: "```\nx".into() }]);
    }

    #[test]
    fn md_an_toan_dung() {
        assert_eq!(md_an_toan("## Tiêu đề ##"), "**Tiêu đề**");
        assert_eq!(md_an_toan("> trích dẫn"), "trích dẫn");
        assert_eq!(md_an_toan("a\n---\nb"), "a\n\nb");
        assert_eq!(md_an_toan("    thụt"), "thụt");
        assert_eq!(md_an_toan("  - con\n- [ ] việc\n- [x] xong"), "  - con\n- ☐ việc\n- ☑ xong");
        assert_eq!(md_an_toan("dùng <tên> và `<giữ>` và ![hình](x)"), "dùng \\<tên> và `<giữ>` và \\![hình](x)");
        assert_eq!(md_an_toan("1. một\n2) hai"), "1. một\n2) hai");
        // Dấu huyền lẻ không mở mã: vẫn thoát '<'.
        assert_eq!(md_an_toan("a ` b <c>"), "a ` b \\<c>");
        assert_eq!(chu_thuong("**đậm** `mã`"), "đậm mã");
    }
}
