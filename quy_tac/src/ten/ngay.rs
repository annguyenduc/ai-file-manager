//! Nhận ra và bỏ phần ngày tháng đã ghi trong tên ("T9", "tháng 10", "12-11", "2026-09"...),
//! đồng thời ghi lại năm, tháng đọc được để chọn tiền tố hoặc báo lệch với ngày sửa.
//! Lấy lại từ chương trình quy tắc pha 2 (do2\quy_tac\src\chuan_hoa.rs), thêm phần đọc năm tháng.
use regex::{Captures, Regex};
use std::sync::OnceLock;

use crate::van_ban::bo_dau;

/// Cách đọc các nhóm chữ số trong một đoạn ngày đã khớp.
#[derive(Clone, Copy)]
enum Kieu {
    NgayThangNam,     // D M [Y]
    NamThangNgay,     // Y M D
    ThangNam,         // M [Y]
    NamThang,         // Y M
    LienNamThangNgay, // YYYYMMDD
    LienNgayThangNam, // DDMMYYYY
}

/// Ngày tháng đọc được trong tên.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NgayTrongTen {
    pub nam: Option<i32>,
    pub thang: Option<u32>,
    /// Đoạn chữ gốc đã bỏ khỏi tên.
    pub van_ban: String,
}

struct Mau {
    ngay: Vec<(Regex, Kieu)>,
    ngay_thang_ngan: Regex,
    khoang_ngay: Regex,
}

fn mau() -> &'static Mau {
    static M: OnceLock<Mau> = OnceLock::new();
    M.get_or_init(|| {
        let r = |s: &str| Regex::new(s).unwrap();
        let nam = r"(?:19|20)[0-9]{2}";
        let thang = r"(?:0?[1-9]|1[0-2])";
        let ngay = r"(?:0?[1-9]|[12][0-9]|3[01])";
        Mau {
            ngay: vec![
                // ngày 12 tháng 11 (năm 2026)
                (r(&format!(r"\bng[aà]y\s+{ngay}\s+th[aá]ng\s+{thang}(?:\s+n[aă]m\s+{nam})?\b")), Kieu::NgayThangNam),
                // 12-11-2026, 12.11.26, ngày 12-11-2026
                (r(&format!(r"\b(?:ng[aà]y\s+)?{ngay}[-./]{thang}[-./](?:{nam}|[0-9]{{2}})\b")), Kieu::NgayThangNam),
                // 2026-11-12
                (r(&format!(r"\b{nam}[-./]{thang}[-./]{ngay}\b")), Kieu::NamThangNgay),
                // tháng 9, thang 10, tháng 9-2026, tháng 9 năm 2026
                (r(&format!(r"\bth[aá]ng\s*{thang}(?:\s*[-./ ]\s*(?:n[aă]m\s+)?{nam})?\b")), Kieu::ThangNam),
                // T9, t09, T9-2026, T9.2026
                (r(&format!(r"\bt{thang}(?:[-./ ]?{nam})?\b")), Kieu::ThangNam),
                // 2026-09 và 09-2026
                (r(&format!(r"\b{nam}[-./]{thang}\b")), Kieu::NamThang),
                (r(&format!(r"\b{thang}[-./]{nam}\b")), Kieu::ThangNam),
                // 20261112 và 12112026
                (r(r"\b(?:19|20)[0-9]{2}(?:0[1-9]|1[0-2])(?:0[1-9]|[12][0-9]|3[01])\b"), Kieu::LienNamThangNgay),
                (r(r"\b(?:0[1-9]|[12][0-9]|3[01])(?:0[1-9]|1[0-2])(?:19|20)[0-9]{2}\b"), Kieu::LienNgayThangNam),
                // 12 11 2026 và 2026 11 12 (do gạch dưới đã đổi thành dấu cách)
                (r(&format!(r"\b{ngay} {thang} {nam}\b")), Kieu::NgayThangNam),
                (r(&format!(r"\b{nam} {thang} {ngay}\b")), Kieu::NamThangNgay),
            ],
            // 12-11, 12.11 (dạng chấm phải đủ hai chữ số mỗi bên), ngày 12
            ngay_thang_ngan: r(&format!(
                r"\b(?:ng[aà]y\s+)?(?:{ngay}-{thang}|(?:0[1-9]|[12][0-9]|3[01])\.(?:0[1-9]|1[0-2]))\b|\bng[aà]y\s+{ngay}\b"
            )),
            // (từ) <ngày> đến <ngày>
            khoang_ngay: r(r"(?:\b(?:từ|tu)\s+)?§\s+(?:đến|den|tới|toi|-|~)\s+§"),
        }
    })
}

// Chữ đứng trước một cặp số `a-b` cho biết đó là mã số chứ không phải ngày-tháng.
const TRUOC_MA_SO: &[&str] = &[
    "tang", "truc", "so", "lo", "phong", "khu", "goi", "block", "lau", "muc", "dot", "lan", "quy", "tuan", "can", "nha",
    "to", "cat", "trang", "dieu", "khoan", "phan", "chuong", "bai", "lop", "km",
];

fn doc_so(van_ban: &str) -> Vec<String> {
    van_ban.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).map(String::from).collect()
}

fn nam_tu(s: &str) -> Option<i32> {
    let v: i32 = s.parse().ok()?;
    Some(if s.len() == 2 { 2000 + v } else { v })
}

fn doc_ngay_khop(van_ban: &str, kieu: Kieu) -> NgayTrongTen {
    let so = doc_so(van_ban);
    let lay = |i: usize| so.get(i).map(String::as_str);
    let (nam, thang) = match kieu {
        Kieu::NgayThangNam => (lay(2).and_then(nam_tu), lay(1).and_then(|s| s.parse().ok())),
        Kieu::NamThangNgay | Kieu::NamThang => (lay(0).and_then(nam_tu), lay(1).and_then(|s| s.parse().ok())),
        Kieu::ThangNam => (lay(1).and_then(nam_tu), lay(0).and_then(|s| s.parse().ok())),
        Kieu::LienNamThangNgay => {
            let s = lay(0).unwrap_or("");
            (s.get(0..4).and_then(nam_tu), s.get(4..6).and_then(|x| x.parse().ok()))
        }
        Kieu::LienNgayThangNam => {
            let s = lay(0).unwrap_or("");
            (s.get(4..8).and_then(nam_tu), s.get(2..4).and_then(|x| x.parse().ok()))
        }
    };
    NgayTrongTen { nam, thang, van_ban: van_ban.trim().to_string() }
}

/// Bỏ mọi đoạn ngày tháng trong chuỗi (đã viết thường). Trả về chuỗi còn lại và các ngày đã đọc.
pub fn xoa_ngay(s: &str) -> (String, Vec<NgayTrongTen>) {
    let m = mau();
    let mut doc_duoc: Vec<NgayTrongTen> = Vec::new();
    // Chỗ vừa bỏ ngày được đánh dấu bằng § để bỏ luôn chữ nối giữa hai ngày ("12-11 đến 18-11").
    let mut kq = s.replace('§', " ");
    for (r, kieu) in &m.ngay {
        kq = r
            .replace_all(&kq, |c: &Captures| {
                doc_duoc.push(doc_ngay_khop(&c[0], *kieu));
                " § "
            })
            .into_owned();
    }
    let goc = kq.clone();
    let kq = m
        .ngay_thang_ngan
        .replace_all(&goc, |c: &Captures| {
            let khop = c.get(0).unwrap();
            let truoc = bo_dau(goc[..khop.start()].split_whitespace().last().unwrap_or(""));
            if !khop.as_str().starts_with("ng") && TRUOC_MA_SO.contains(&truoc.as_str()) {
                khop.as_str().to_string()
            } else {
                let so = doc_so(khop.as_str());
                let thang = if so.len() >= 2 { so[1].parse().ok() } else { None };
                doc_duoc.push(NgayTrongTen { nam: None, thang, van_ban: khop.as_str().trim().to_string() });
                " § ".to_string()
            }
        })
        .into_owned();
    let kq = m.khoang_ngay.replace_all(&kq, " ").into_owned();
    (kq.replace('§', " "), doc_duoc)
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn doc_va_bo_ngay() {
        let (con, ngay) = xoa_ngay("bao cao tien do t9");
        assert_eq!(con.split_whitespace().collect::<Vec<_>>(), ["bao", "cao", "tien", "do"]);
        assert_eq!((ngay[0].nam, ngay[0].thang), (None, Some(9)));
        let (_, ngay) = xoa_ngay("bien ban 12-11-2026");
        assert_eq!((ngay[0].nam, ngay[0].thang), (Some(2026), Some(11)));
        let (_, ngay) = xoa_ngay("nhat ky thang 10 nam 2026");
        assert_eq!((ngay[0].nam, ngay[0].thang), (Some(2026), Some(10)));
        let (con, ngay) = xoa_ngay("mat bang tang 2-3");
        assert!(ngay.is_empty() && con.contains("2-3"));
        let (_, ngay) = xoa_ngay("anh 20261118");
        assert_eq!((ngay[0].nam, ngay[0].thang), (Some(2026), Some(11)));
    }
}
