//! Tệp đầu vào của các hàm lập kế hoạch, và phép tính ngày tháng.
//!
//! Lập kế hoạch chỉ ĐỌC siêu dữ liệu (tên, cỡ, ngày sửa); không ghi gì lên đĩa.

use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Một tệp người dùng đã chọn (hoặc có trong thư mục đang xem).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TepChon {
    /// Đường dẫn đầy đủ.
    pub duong_dan: PathBuf,
    /// Cỡ tính bằng byte.
    pub kich_thuoc: u64,
    /// Ngày sửa, giây tính từ 1970 (UTC). `None` nếu không đọc được.
    pub ngay_sua: Option<i64>,
    pub la_thu_muc: bool,
}

impl TepChon {
    /// Đọc siêu dữ liệu của một đường dẫn (chỉ đọc).
    pub fn doc(duong: &Path) -> io::Result<TepChon> {
        let tt = std::fs::symlink_metadata(duong)?;
        let ngay_sua = tt
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64);
        Ok(TepChon {
            duong_dan: duong.to_path_buf(),
            kich_thuoc: tt.len(),
            ngay_sua,
            la_thu_muc: tt.file_attributes() & 0x10 != 0,
        })
    }

    /// Dựng từ một mục do lõi `loi` liệt kê, khỏi đọc đĩa lần nữa.
    pub fn tu_muc(thu_muc: &Path, muc: &loi::MucTep) -> TepChon {
        TepChon {
            duong_dan: thu_muc.join(&muc.ten),
            kich_thuoc: muc.kich_thuoc,
            ngay_sua: muc.ngay_sua,
            la_thu_muc: muc.la_thu_muc,
        }
    }

    /// Tên tệp (phần cuối của đường dẫn).
    pub fn ten(&self) -> String {
        self.duong_dan.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default()
    }

    /// Thư mục chứa tệp.
    pub fn thu_muc(&self) -> PathBuf {
        self.duong_dan.parent().map(Path::to_path_buf).unwrap_or_default()
    }

    /// Ngày sửa theo giờ địa phương.
    pub fn ngay(&self) -> Option<Ngay> {
        self.ngay_sua.and_then(ngay_dia_phuong)
    }
}

/// Một ngày dương lịch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ngay {
    pub nam: i32,
    pub thang: u32,
    pub ngay: u32,
}

impl Ngay {
    pub fn moi(nam: i32, thang: u32, ngay: u32) -> Ngay {
        Ngay { nam, thang, ngay }
    }

    /// Dạng `YYYY-MM` dùng làm tiền tố tên.
    pub fn nam_thang(&self) -> String {
        format!("{:04}-{:02}", self.nam, self.thang)
    }

    /// Số ngày tính từ 1970-01-01.
    pub fn so_ngay(&self) -> i64 {
        let (nam, thang, ngay) = (self.nam as i64, self.thang as i64, self.ngay as i64);
        let y = if thang <= 2 { nam - 1 } else { nam };
        let ky = (if y >= 0 { y } else { y - 399 }) / 400;
        let yoe = y - ky * 400;
        let mp = (thang + 9) % 12;
        let doy = (153 * mp + 2) / 5 + ngay - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        ky * 146097 + doe - 719468
    }

    /// Ngày từ số ngày tính từ 1970-01-01 (giờ UTC).
    pub fn tu_so_ngay(so: i64) -> Ngay {
        let z = so + 719468;
        let ky = (if z >= 0 { z } else { z - 146096 }) / 146097;
        let doe = z - ky * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let ngay = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let thang = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let nam = (yoe + ky * 400 + if thang <= 2 { 1 } else { 0 }) as i32;
        Ngay { nam, thang, ngay }
    }
}

/// Đọc chuỗi ngày `YYYY-MM-DD` (bỏ phần giờ nếu có) hoặc `DD-MM-YYYY`.
pub fn doc_ngay(s: &str) -> Option<Ngay> {
    let so: Vec<i64> = s
        .split(|c: char| !c.is_ascii_digit())
        .filter(|x| !x.is_empty())
        .take(3)
        .filter_map(|x| x.parse().ok())
        .collect();
    if so.len() < 2 {
        return None;
    }
    let (nam, thang, ngay) = if so[0] >= 1000 {
        (so[0], so[1], *so.get(2).unwrap_or(&1))
    } else if so.len() == 3 && so[2] >= 1000 {
        (so[2], so[1], so[0])
    } else {
        return None;
    };
    if !(1..=12).contains(&thang) || !(1..=31).contains(&ngay) {
        return None;
    }
    Some(Ngay::moi(nam as i32, thang as u32, ngay as u32))
}

/// Ngày theo giờ địa phương của máy (nhờ Windows); không đổi được thì dùng UTC.
pub fn ngay_dia_phuong(giay_unix: i64) -> Option<Ngay> {
    if let Some((nam, thang, ngay, _, _)) = loi::he_thong::gio_dia_phuong(giay_unix) {
        return Some(Ngay::moi(nam as i32, thang as u32, ngay as u32));
    }
    Some(Ngay::tu_so_ngay(giay_unix.div_euclid(86_400)))
}

/// Hôm nay theo giờ địa phương.
pub fn hom_nay() -> Ngay {
    let giay = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    ngay_dia_phuong(giay).unwrap_or_else(|| Ngay::tu_so_ngay(giay / 86_400))
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn doi_qua_lai_so_ngay() {
        for n in [0i64, 59, 60, 365, 11_000, 20_789, 20_790] {
            assert_eq!(Ngay::tu_so_ngay(n).so_ngay(), n);
        }
        assert_eq!(Ngay::moi(2026, 12, 2).so_ngay() - Ngay::moi(2026, 7, 1).so_ngay(), 154);
        assert_eq!(doc_ngay("2026-09-30"), Some(Ngay::moi(2026, 9, 30)));
        assert_eq!(doc_ngay("30/09/2026"), Some(Ngay::moi(2026, 9, 30)));
        assert_eq!(doc_ngay("abc"), None);
    }
}
