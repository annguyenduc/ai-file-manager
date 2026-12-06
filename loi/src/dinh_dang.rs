//! Format display strings the Vietnamese way: sizes, dates and times, measured durations.
//! Định dạng chuỗi hiển thị kiểu Việt Nam: kích thước, ngày giờ, thời gian đo.

use crate::muc::MucTep;

const KB: u64 = 1024;
const MB: u64 = 1024 * KB;
const GB: u64 = 1024 * MB;

/// Number with one decimal digit, comma as the decimal separator: 1,8.
/// Số thập phân một chữ số, dấu phẩy làm dấu thập phân: 1,8.
fn mot_so_le(gia_tri: f64) -> String {
    // English keeps the decimal point (1.8); Vietnamese uses a comma (1,8).
    // Tiếng Anh giữ dấu chấm thập phân (1.8); tiếng Việt dùng dấu phẩy (1,8).
    let chu = format!("{:.1}", gia_tri);
    if crate::ngon_ngu::la_tieng_viet() { chu.replace('.', ",") } else { chu }
}

/// File size: "640 KB", "1,8 MB", "2,5 GB". Below 1 MB rounds up to KB
/// like File Explorer.
/// Kích thước tệp: "640 KB", "1,8 MB", "2,5 GB". Dưới 1 MB làm tròn lên KB
/// như File Explorer.
pub fn kich_thuoc(byte: u64) -> String {
    if byte == 0 {
        "0 KB".to_string()
    } else if byte < MB {
        format!("{} KB", byte.div_ceil(KB))
    } else if byte < GB {
        format!("{} MB", mot_so_le(byte as f64 / MB as f64))
    } else {
        format!("{} GB", mot_so_le(byte as f64 / GB as f64))
    }
}

/// Size to show in the column: blank for directories.
/// Kích thước để hiện ở cột: thư mục để trống.
pub fn kich_thuoc_muc(muc: &MucTep) -> String {
    if muc.la_thu_muc {
        String::new()
    } else {
        kich_thuoc(muc.kich_thuoc)
    }
}

/// Date and time as "18/11/2026 09:12" from components already in local time.
/// Ngày giờ dạng "18/11/2026 09:12" từ các thành phần đã ở giờ địa phương.
pub fn ngay_gio(nam: u16, thang: u16, ngay: u16, gio: u16, phut: u16) -> String {
    format!("{:02}/{:02}/{:04} {:02}:{:02}", ngay, thang, nam, gio, phut)
}

/// Modified date of an entry in local time; blank if it cannot be read.
/// Ngày sửa của một mục theo giờ địa phương; trống nếu không đọc được.
pub fn ngay_sua_muc(muc: &MucTep) -> String {
    muc.ngay_sua
        .and_then(crate::he_thong::gio_dia_phuong)
        .map(|(nam, thang, ngay, gio, phut)| ngay_gio(nam, thang, ngay, gio, phut))
        .unwrap_or_default()
}

/// Number with dots as thousands separators: 1.234.567.
/// Số có dấu chấm ngăn nhóm nghìn: 1.234.567.
pub fn so_nhom(so: u64) -> String {
    let chu = so.to_string();
    let mut ra = String::with_capacity(chu.len() + chu.len() / 3);
    // Thousands separator: comma in English (1,234,567), dot in Vietnamese.
    // Dấu ngăn nghìn: dấu phẩy khi tiếng Anh (1,234,567), dấu chấm khi tiếng Việt.
    let ngan = if crate::ngon_ngu::la_tieng_viet() { '.' } else { ',' };
    for (i, c) in chu.chars().enumerate() {
        if i > 0 && (chu.len() - i) % 3 == 0 {
            ra.push(ngan);
        }
        ra.push(c);
    }
    ra
}

/// Measured time in milliseconds: below 10 ms shows one decimal.
/// Thời gian đo tính bằng mili giây: dưới 10 ms hiện một số lẻ.
pub fn mili_giay(ms: f64) -> String {
    if ms < 10.0 {
        format!("{} ms", mot_so_le(ms))
    } else {
        format!("{:.0} ms", ms)
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn kich_thuoc_kieu_viet() {
        crate::ngon_ngu::dat(crate::ngon_ngu::NgonNgu::Vi);
        assert_eq!(kich_thuoc(0), "0 KB");
        assert_eq!(kich_thuoc(1), "1 KB");
        assert_eq!(kich_thuoc(640 * KB), "640 KB");
        assert_eq!(kich_thuoc(640 * KB + 1), "641 KB");
        assert_eq!(kich_thuoc(1_887_437), "1,8 MB");
        assert_eq!(kich_thuoc(5 * GB / 2), "2,5 GB");
    }

    #[test]
    fn ngay_gio_hai_chu_so() {
        assert_eq!(ngay_gio(2026, 11, 8, 9, 5), "08/11/2026 09:05");
    }

    #[test]
    fn mili_giay_gon() {
        crate::ngon_ngu::dat(crate::ngon_ngu::NgonNgu::Vi);
        assert_eq!(mili_giay(3.44), "3,4 ms");
        assert_eq!(mili_giay(41.6), "42 ms");
    }

    #[test]
    fn so_kieu_anh() {
        crate::ngon_ngu::dat_cho_luong(Some(crate::ngon_ngu::NgonNgu::En));
        assert_eq!(kich_thuoc(1_887_437), "1.8 MB");
        assert_eq!(mili_giay(3.44), "3.4 ms");
        assert_eq!(so_nhom(1_234_567), "1,234,567");
        crate::ngon_ngu::dat_cho_luong(Some(crate::ngon_ngu::NgonNgu::Vi));
        assert_eq!(so_nhom(1_234_567), "1.234.567");
        crate::ngon_ngu::dat_cho_luong(None);
    }
}
