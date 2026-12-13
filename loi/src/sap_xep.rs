//! Sort the list by column. Directories always come before files; names compare
//! naturally (tep_2 before tep_10), case- and diacritic-insensitive.
//! Sắp xếp danh sách theo cột. Thư mục luôn đứng trước tệp; tên so theo kiểu
//! tự nhiên (tep_2 trước tep_10), không phân biệt hoa thường và dấu.

use crate::muc::MucTep;
use std::cmp::Ordering;

/// First column id of the Windows properties (6 is Location, which cannot be sorted).
/// Mã cột đầu tiên của các thuộc tính Windows (6 là Vị trí, không sắp xếp được).
pub const MA_THEM_DAU: i32 = 7;

/// Column used for sorting. The UI uses its number (`so`).
/// Cột dùng để sắp xếp. Giao diện dùng số của nó (`so`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cot {
    Ten,
    NgaySua,
    Loai,
    KichThuoc,
    NgayTao,
    ThuocTinh,
    /// A Windows property (Authors, Album, Camera model...), by column id.
    /// Một thuộc tính Windows (Tác giả, Album, Kiểu máy ảnh...), theo mã cột.
    Them(i32),
}

impl Cot {
    /// Convert from the UI's column ordinal; unknown numbers fall back to the Name column.
    /// Đổi từ số thứ tự cột của giao diện; số lạ thì về cột Tên.
    pub fn tu_so(so: i32) -> Cot {
        match so {
            1 => Cot::NgaySua,
            2 => Cot::Loai,
            3 => Cot::KichThuoc,
            4 => Cot::NgayTao,
            5 => Cot::ThuocTinh,
            n if n >= MA_THEM_DAU => Cot::Them(n),
            _ => Cot::Ten,
        }
    }
    /// The UI's column number.
    /// Số thứ tự cột của giao diện.
    pub fn so(self) -> i32 {
        match self {
            Cot::Ten => 0,
            Cot::NgaySua => 1,
            Cot::Loai => 2,
            Cot::KichThuoc => 3,
            Cot::NgayTao => 4,
            Cot::ThuocTinh => 5,
            Cot::Them(n) => n,
        }
    }
}

/// Sort criteria: which column and whether descending.
/// Tiêu chí sắp xếp: cột nào và có giảm dần không.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SapXep {
    pub cot: Cot,
    pub giam: bool,
}

impl Default for SapXep {
    fn default() -> Self {
        SapXep { cot: Cot::Ten, giam: false }
    }
}

impl SapXep {
    /// Clicking a column header: same column reverses the direction, a different column sorts ascending.
    /// Bấm vào tiêu đề cột: cùng cột thì đảo chiều, khác cột thì tăng dần.
    pub fn bam_cot(self, cot: Cot) -> SapXep {
        if self.cot == cot {
            SapXep { cot, giam: !self.giam }
        } else {
            SapXep { cot, giam: false }
        }
    }
}

/// Split a run of digits off the start of a byte string; returns (digits, remainder).
/// Cắt một dãy chữ số ở đầu chuỗi byte; trả về (dãy số, phần còn lại).
fn cat_so(b: &[u8]) -> (&[u8], &[u8]) {
    let dai = b.iter().take_while(|c| c.is_ascii_digit()).count();
    b.split_at(dai)
}

/// Strip leading zeros from a run of digits.
/// Bỏ các số 0 ở đầu một dãy chữ số.
fn bo_khong_dau(so: &[u8]) -> &[u8] {
    let dau = so.iter().take_while(|c| **c == b'0').count();
    &so[dau..]
}

/// Natural comparison of two folded keys: digit runs compare by value, the rest
/// compares by bytes (UTF-8 preserves code point order).
/// So sánh tự nhiên hai khoá đã gập: đoạn chữ số so theo giá trị, phần còn
/// lại so theo byte (UTF-8 giữ đúng thứ tự mã ký tự).
pub fn so_tu_nhien(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.as_bytes(), b.as_bytes());
    loop {
        match (a.first(), b.first()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let (so_a, con_a) = cat_so(a);
                let (so_b, con_b) = cat_so(b);
                let (gon_a, gon_b) = (bo_khong_dau(so_a), bo_khong_dau(so_b));
                let thu_tu = gon_a.len().cmp(&gon_b.len()).then_with(|| gon_a.cmp(gon_b));
                if thu_tu != Ordering::Equal {
                    return thu_tu;
                }
                a = con_a;
                b = con_b;
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(y);
                }
                a = &a[1..];
                b = &b[1..];
            }
        }
    }
}

/// Compare by name: folded key first, then the original name so the order is always deterministic.
/// So theo tên: khoá gập trước, tên gốc sau để thứ tự luôn xác định.
fn so_ten(a: &MucTep, b: &MucTep) -> Ordering {
    so_tu_nhien(&a.khoa, &b.khoa).then_with(|| a.ten.cmp(&b.ten))
}

/// Compare two entries by the criteria. Directories always come before files, regardless of direction.
/// So hai mục theo tiêu chí. Thư mục luôn trước tệp, bất kể chiều sắp xếp.
pub fn so_sanh(a: &MucTep, b: &MucTep, sx: SapXep) -> Ordering {
    if a.la_thu_muc != b.la_thu_muc {
        return if a.la_thu_muc { Ordering::Less } else { Ordering::Greater };
    }
    let chinh = match sx.cot {
        Cot::Ten => Ordering::Equal,
        Cot::NgaySua => a.ngay_sua.cmp(&b.ngay_sua),
        Cot::Loai => a.loai.cmp(&b.loai),
        Cot::KichThuoc => a.kich_thuoc.cmp(&b.kich_thuoc),
        Cot::NgayTao => a.ngay_tao.cmp(&b.ngay_tao),
        Cot::ThuocTinh => a.chu_thuoc_tinh().cmp(&b.chu_thuoc_tinh()),
        // Entries without a value come last in both directions.
        // Mục không có giá trị đứng cuối ở cả hai chiều.
        Cot::Them(ma) => {
            let khoa = |m| MucTep::gia_tri_them(m, ma).and_then(|g| g.khoa.as_ref());
            match (khoa(a), khoa(b)) {
                (Some(x), Some(y)) => x.so_voi(y),
                (Some(_), None) => return Ordering::Less,
                (None, Some(_)) => return Ordering::Greater,
                (None, None) => Ordering::Equal,
            }
        }
    };
    let thu_tu = chinh.then_with(|| so_ten(a, b));
    if sx.giam {
        thu_tu.reverse()
    } else {
        thu_tu
    }
}

/// Sort in place.
/// Sắp xếp tại chỗ.
pub fn sap_xep(muc: &mut [MucTep], sx: SapXep) {
    muc.sort_unstable_by(|a, b| so_sanh(a, b, sx));
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    fn tep(ten: &str, kich_thuoc: u64, ngay: i64) -> MucTep {
        MucTep::moi(ten.into(), false, false, kich_thuoc, Some(ngay))
    }
    fn thu_muc(ten: &str) -> MucTep {
        MucTep::moi(ten.into(), true, false, 0, Some(0))
    }
    fn ten(muc: &[MucTep]) -> Vec<&str> {
        muc.iter().map(|m| m.ten.as_str()).collect()
    }

    #[test]
    fn tu_nhien_theo_gia_tri_so() {
        assert_eq!(so_tu_nhien("tep_2", "tep_10"), Ordering::Less);
        assert_eq!(so_tu_nhien("tep_010", "tep_10"), Ordering::Equal);
        assert_eq!(so_tu_nhien("a", "ab"), Ordering::Less);
        assert_eq!(so_tu_nhien("b1", "a2"), Ordering::Greater);
    }

    #[test]
    fn thu_muc_truoc_ten_khong_dau() {
        let mut ds = vec![tep("Ảnh.png", 1, 1), tep("an.txt", 1, 1), thu_muc("Zalo"), tep("Bài 10.txt", 1, 1), tep("bài 9.txt", 1, 1)];
        sap_xep(&mut ds, SapXep::default());
        assert_eq!(ten(&ds), ["Zalo", "an.txt", "Ảnh.png", "bài 9.txt", "Bài 10.txt"]);
    }

    #[test]
    fn theo_kich_thuoc_va_dao_chieu() {
        let mut ds = vec![tep("a", 30, 1), tep("b", 10, 2), thu_muc("c"), tep("d", 20, 3)];
        sap_xep(&mut ds, SapXep { cot: Cot::KichThuoc, giam: false });
        assert_eq!(ten(&ds), ["c", "b", "d", "a"]);
        sap_xep(&mut ds, SapXep { cot: Cot::KichThuoc, giam: true });
        assert_eq!(ten(&ds), ["c", "a", "d", "b"]);
    }

    #[test]
    fn theo_ngay_va_loai() {
        let mut ds = vec![tep("x.pdf", 1, 300), tep("y.docx", 1, 100), tep("z.pdf", 1, 200)];
        sap_xep(&mut ds, SapXep { cot: Cot::NgaySua, giam: false });
        assert_eq!(ten(&ds), ["y.docx", "z.pdf", "x.pdf"]);
        // "Tài liệu PDF" comes before "Văn bản Word"; same type falls back to name.
        // "Tài liệu PDF" đứng trước "Văn bản Word"; cùng loại thì theo tên.
        sap_xep(&mut ds, SapXep { cot: Cot::Loai, giam: false });
        assert_eq!(ten(&ds), ["x.pdf", "z.pdf", "y.docx"]);
    }

    #[test]
    fn theo_ngay_tao() {
        let mut ds = vec![tep("a", 1, 1), tep("b", 1, 1)];
        ds[0].ngay_tao = Some(20);
        ds[1].ngay_tao = Some(10);
        sap_xep(&mut ds, SapXep { cot: Cot::tu_so(4), giam: false });
        assert_eq!(ten(&ds), ["b", "a"]);
    }

    #[test]
    fn theo_thuoc_tinh_windows_khong_co_dung_cuoi() {
        use crate::muc::{GiaTriThem, KhoaThem};
        let mut ds = vec![tep("a", 1, 1), tep("b", 1, 1), tep("c", 1, 1), thu_muc("t")];
        ds[0].dat_gia_tri_them(vec![(9, GiaTriThem { khoa: Some(KhoaThem::So(20.0)), chu: "20".into() })]);
        ds[1].dat_gia_tri_them(vec![(9, GiaTriThem::default())]);
        ds[2].dat_gia_tri_them(vec![(9, GiaTriThem { khoa: Some(KhoaThem::So(3.0)), chu: "3".into() })]);
        sap_xep(&mut ds, SapXep { cot: Cot::tu_so(9), giam: false });
        assert_eq!(ten(&ds), ["t", "c", "a", "b"]);
        sap_xep(&mut ds, SapXep { cot: Cot::tu_so(9), giam: true });
        assert_eq!(ten(&ds), ["t", "a", "c", "b"]);
        assert_eq!((0..=12).map(|n| Cot::tu_so(n).so()).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5, 0, 7, 8, 9, 10, 11, 12]);
    }

    #[test]
    fn bam_cot_dao_chieu() {
        let sx = SapXep::default().bam_cot(Cot::Ten);
        assert!(sx.giam);
        let sx = sx.bam_cot(Cot::KichThuoc);
        assert_eq!(sx, SapXep { cot: Cot::KichThuoc, giam: false });
    }
}
