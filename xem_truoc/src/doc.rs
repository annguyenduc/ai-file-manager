//! Đọc kho có kiểm tệp gốc: dùng chung cho `lay_ngay` và luồng nền.
use crate::hinh::KetQuaHinh;
use crate::kho_sql::{self, Dong};
use crate::ma_hoa;
use rusqlite::Connection;

/// Dòng của (khoá, cỡ) nếu ngày sửa và kích thước còn khớp tệp gốc.
pub(crate) fn dong_hop_le(kn: &Connection, khoa: &str, co: u32, ngay_sua: i64, kich_thuoc: u64) -> Option<Dong> {
    let d = kho_sql::doc(kn, khoa, co).ok()??;
    (d.ngay_sua == ngay_sua && d.kich_thuoc == kich_thuoc as i64).then_some(d)
}

/// Giải nén dòng ra kết quả. Dữ liệu hỏng thì None (sẽ tạo lại).
pub(crate) fn giai_dong(d: &Dong) -> Option<KetQuaHinh> {
    if d.dang == ma_hoa::Dang::KhongCo as i64 {
        return Some(KetQuaHinh::KhongCoHinh);
    }
    ma_hoa::giai(d.dang, d.du_lieu.as_deref()?).ok().map(KetQuaHinh::Co)
}

/// Có cần ghi lại thời điểm dùng không (chỉ khi lần ghi trước đã cũ).
pub(crate) fn can_cham(d: &Dong, bay_gio: i64, cham_lai_sau: i64) -> bool {
    bay_gio - d.dung_luc >= cham_lai_sau
}
