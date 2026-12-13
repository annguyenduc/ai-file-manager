//! View mode of a pane: layout (details, list, icons, tiles), group
//! by, per-directory view memory, type to jump to an entry.
//! All pure functions, no disk reads, so they are testable.
//! Kiểu xem của một ngăn: bố cục (chi tiết, danh sách, biểu tượng, ô), nhóm
//! theo (Group by), bộ nhớ kiểu xem theo từng thư mục, gõ chữ để nhảy tới mục.
//! Toàn hàm thuần, không đọc đĩa, để kiểm thử được.

use crate::bo_dau;
use crate::muc::MucTep;
use crate::ngon_ngu::tr;
use crate::muc::KhoaThem;
use crate::sap_xep::{Cot, SapXep};
use std::collections::VecDeque;

// ----- Layout -----
// ----- Bố cục -----

/// Layout numbers used directly by the UI (`NganGD.kieu`, `GD.kieu_xem`).
/// Số bố cục giao diện dùng trực tiếp (`NganGD.kieu`, `GD.kieu_xem`).
pub mod kieu {
    pub const CHI_TIET: u8 = 0;
    /// Details, short rows (28).
    /// Chi tiết, hàng thấp (28).
    pub const GON: u8 = 1;
    /// Large icons: tile grid, 96 thumbnails.
    /// Biểu tượng lớn: lưới ô, hình thu nhỏ 96.
    pub const LON: u8 = 2;
    /// List: 16 icon and name, flowing in columns, horizontal scrolling.
    /// Danh sách: biểu tượng 16 và tên, chảy theo cột, cuộn ngang.
    pub const DANH_SACH: u8 = 3;
    /// Medium icons: tile grid, 48 images.
    /// Biểu tượng vừa: lưới ô, hình 48.
    pub const VUA: u8 = 4;
    /// Small icons: horizontal tile grid, 16 icon and name.
    /// Biểu tượng nhỏ: lưới ô ngang, biểu tượng 16 và tên.
    pub const NHO: u8 = 5;
    /// Tiles: 48 icon, name, type, size.
    /// Ô (Tiles): biểu tượng 48, tên, loại, kích thước.
    pub const O: u8 = 6;
    /// Extra large icons: tile grid, 256 thumbnails shown at 192.
    /// Biểu tượng rất lớn: lưới ô, hình thu nhỏ 256 hiện ở cỡ 192.
    pub const RAT_LON: u8 = 7;
    /// Content: one item per row across the pane: thumbnail, name and type, date and size on the right.
    /// Nội dung: mỗi hàng một mục suốt bề ngang: hình, tên và loại, bên phải ngày và kích thước.
    pub const NOI_DUNG: u8 = 8;
    pub const SO_KIEU: u8 = 9;
}

/// Ctrl+Shift+1…8 in File Explorer's order (1 extra large, 2 large, 3 medium,
/// 4 small, 5 list, 6 details, 7 tiles, 8 content).
/// Ctrl+Shift+1…8 theo thứ tự của File Explorer (1 rất lớn, 2 lớn, 3 vừa,
/// 4 nhỏ, 5 danh sách, 6 chi tiết, 7 ô, 8 nội dung).
pub fn kieu_theo_phim(so: u8) -> Option<u8> {
    Some(match so {
        1 => kieu::RAT_LON,
        2 => kieu::LON,
        3 => kieu::VUA,
        4 => kieu::NHO,
        5 => kieu::DANH_SACH,
        6 => kieu::CHI_TIET,
        7 => kieu::O,
        8 => kieu::NOI_DUNG,
        _ => return None,
    })
}

/// Ctrl+mouse wheel: order from small to large like File Explorer (Content, Tiles, Details,
/// List, Small icons, medium, large, extra large). Compact counts as Details.
/// Ctrl+lăn chuột: thứ tự từ nhỏ tới lớn như File Explorer (Nội dung, Ô, Chi tiết,
/// Danh sách, Biểu tượng nhỏ, vừa, lớn, rất lớn). Gọn tính như Chi tiết.
const THANG_LAN: [u8; 8] = [kieu::NOI_DUNG, kieu::O, kieu::CHI_TIET, kieu::DANH_SACH, kieu::NHO, kieu::VUA, kieu::LON, kieu::RAT_LON];

/// Next step when scrolling: `to` (scroll up) is larger. At the start / end it stays put.
/// Bậc kế khi lăn: `to` (lăn lên) là lớn hơn. Đã ở đầu / cuối thì đứng yên.
pub fn kieu_khi_lan(hien_tai: u8, to: bool) -> u8 {
    let goc = if hien_tai == kieu::GON { kieu::CHI_TIET } else { hien_tai };
    let i = THANG_LAN.iter().position(|k| *k == goc).unwrap_or(2);
    let j = if to { (i + 1).min(THANG_LAN.len() - 1) } else { i.saturating_sub(1) };
    THANG_LAN[j]
}

/// Layouts that show thumbnails (large, medium, extra large icons, tiles, content).
/// Bố cục hiện hình thu nhỏ (biểu tượng lớn, vừa, rất lớn, ô, nội dung).
pub fn co_hinh(k: u8) -> bool {
    matches!(k, kieu::LON | kieu::VUA | kieu::O | kieu::RAT_LON | kieu::NOI_DUNG)
}

/// Layouts with a column header row (details, compact).
/// Bố cục có hàng tiêu đề cột (chi tiết, gọn).
pub fn la_hang(k: u8) -> bool {
    k == kieu::CHI_TIET || k == kieu::GON
}

// ----- Group by -----
// ----- Nhóm theo -----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NhomTheo {
    #[default]
    Khong,
    Ten,
    NgaySua,
    Loai,
    KichThuoc,
    NgayTao,
    /// A Windows property, by column id (`sap_xep::MA_THEM_DAU`…).
    /// Một thuộc tính Windows, theo mã cột (`sap_xep::MA_THEM_DAU`…).
    Them(i32),
}

impl NhomTheo {
    pub fn tu_so(so: i32) -> NhomTheo {
        match so {
            1 => NhomTheo::Ten,
            2 => NhomTheo::NgaySua,
            3 => NhomTheo::Loai,
            4 => NhomTheo::KichThuoc,
            5 => NhomTheo::NgayTao,
            n if n >= crate::sap_xep::MA_THEM_DAU => NhomTheo::Them(n),
            _ => NhomTheo::Khong,
        }
    }
    pub fn so(self) -> i32 {
        match self {
            NhomTheo::Khong => 0,
            NhomTheo::Ten => 1,
            NhomTheo::NgaySua => 2,
            NhomTheo::Loai => 3,
            NhomTheo::KichThuoc => 4,
            NhomTheo::NgayTao => 5,
            NhomTheo::Them(n) => n,
        }
    }
}

/// Calendar date (year, month, day) in local time.
/// Ngày lịch (năm, tháng, ngày) theo giờ địa phương.
pub type Ngay = (i32, u32, u32);

/// Days since 1970-01-01 of a calendar date (the "days from civil" algorithm).
/// Số ngày từ 1970-01-01 của một ngày lịch (thuật toán "days from civil").
pub fn so_ngay(ngay: Ngay) -> i64 {
    let (y, m, d) = ngay;
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = m as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Day of the week, 0 is Monday (weeks start on Monday as in the Vietnamese calendar).
/// Thứ trong tuần, 0 là thứ Hai (tuần bắt đầu thứ Hai như lịch Việt Nam).
fn thu(ngay: Ngay) -> i64 {
    (so_ngay(ngay) + 3).rem_euclid(7)
}

/// "Date modified" groups in display order (newest first), like File Explorer.
/// Các nhóm "Ngày sửa đổi" theo thứ tự hiện (mới trước), như File Explorer.
pub const NHOM_NGAY: [&str; 9] =
    ["Hôm nay", "Hôm qua", "Đầu tuần này", "Tuần trước", "Đầu tháng này", "Tháng trước", "Đầu năm nay", "Trước đó", "Không rõ ngày"];

/// English names of [`NHOM_NGAY`], same order.
/// Tên tiếng Anh của [`NHOM_NGAY`], cùng thứ tự.
pub const NHOM_NGAY_EN: [&str; 9] =
    ["Today", "Yesterday", "Earlier this week", "Last week", "Earlier this month", "Last month", "Earlier this year", "A long time ago", "Unknown date"];

/// Date group of an entry relative to today (both in local time).
/// Nhóm ngày của một mục so với hôm nay (cả hai theo giờ địa phương).
pub fn nhom_ngay(ngay: Option<Ngay>, hom_nay: Ngay) -> usize {
    let Some(ngay) = ngay else { return 8 };
    let (n, h) = (so_ngay(ngay), so_ngay(hom_nay));
    let dau_tuan = h - thu(hom_nay);
    let thang_truoc = if hom_nay.1 == 1 { (hom_nay.0 - 1, 12) } else { (hom_nay.0, hom_nay.1 - 1) };
    if n >= h {
        0
    } else if n == h - 1 {
        1
    } else if n >= dau_tuan {
        2
    } else if n >= dau_tuan - 7 {
        3
    } else if (ngay.0, ngay.1) == (hom_nay.0, hom_nay.1) {
        4
    } else if (ngay.0, ngay.1) == thang_truoc {
        5
    } else if ngay.0 == hom_nay.0 {
        6
    } else {
        7
    }
}

const KB: u64 = 1024;
const MB: u64 = 1024 * KB;
const GB: u64 = 1024 * MB;

/// "Size" groups (directories separately at the top), like File Explorer.
/// Các nhóm "Kích thước" (thư mục đứng riêng ở đầu), như File Explorer.
pub const NHOM_CO: [&str; 8] = [
    "Thư mục",
    "Rỗng (0 KB)",
    "Rất nhỏ (0 – 16 KB)",
    "Nhỏ (16 KB – 1 MB)",
    "Vừa (1 – 128 MB)",
    "Lớn (128 MB – 1 GB)",
    "Rất lớn (1 – 4 GB)",
    "Khổng lồ (> 4 GB)",
];

/// English names of [`NHOM_CO`], same order.
/// Tên tiếng Anh của [`NHOM_CO`], cùng thứ tự.
pub const NHOM_CO_EN: [&str; 8] = [
    "Folders",
    "Empty (0 KB)",
    "Tiny (0 – 16 KB)",
    "Small (16 KB – 1 MB)",
    "Medium (1 – 128 MB)",
    "Large (128 MB – 1 GB)",
    "Huge (1 – 4 GB)",
    "Gigantic (> 4 GB)",
];

pub fn nhom_co(muc: &MucTep) -> usize {
    if muc.la_thu_muc {
        return 0;
    }
    match muc.kich_thuoc {
        0 => 1,
        b if b <= 16 * KB => 2,
        b if b <= MB => 3,
        b if b <= 128 * MB => 4,
        b if b <= GB => 5,
        b if b <= 4 * GB => 6,
        _ => 7,
    }
}

/// "Name" groups by first letter (diacritic- and case-insensitive).
/// Các nhóm "Tên" theo chữ cái đầu (không phân biệt dấu, hoa thường).
pub const NHOM_TEN: [&str; 5] = ["0 – 9", "A – H", "I – P", "Q – Z", "Khác"];

/// English names of [`NHOM_TEN`], same order.
/// Tên tiếng Anh của [`NHOM_TEN`], cùng thứ tự.
pub const NHOM_TEN_EN: [&str; 5] = ["0 – 9", "A – H", "I – P", "Q – Z", "Other"];

pub fn nhom_ten(khoa: &str) -> usize {
    match khoa.chars().next() {
        Some('0'..='9') => 0,
        Some('a'..='h') => 1,
        Some('i'..='p') => 2,
        Some('q'..='z') => 3,
        _ => 4,
    }
}

/// Group key of an entry: group order and group name. The "Type" group sorts by
/// text (directories first). `hom_nay` is only used for date grouping;
/// `ngay_cua` converts UTC seconds to a local date.
/// Khoá nhóm của một mục: thứ tự nhóm và tên nhóm. Nhóm "Loại" xếp theo
/// chữ (thư mục đầu tiên). `hom_nay` chỉ dùng cho nhóm theo ngày;
/// `ngay_cua` đổi giây UTC ra ngày địa phương.
pub fn khoa_nhom(muc: &MucTep, nhom: NhomTheo, hom_nay: Ngay, ngay_cua: &dyn Fn(i64) -> Option<Ngay>) -> (u32, String) {
    match nhom {
        NhomTheo::Khong => (0, String::new()),
        NhomTheo::Ten => {
            let i = nhom_ten(&muc.khoa);
            (i as u32, tr(NHOM_TEN_EN[i], NHOM_TEN[i]).to_string())
        }
        NhomTheo::NgaySua => {
            let i = nhom_ngay(muc.ngay_sua.and_then(ngay_cua), hom_nay);
            (i as u32, tr(NHOM_NGAY_EN[i], NHOM_NGAY[i]).to_string())
        }
        NhomTheo::NgayTao => {
            let i = nhom_ngay(muc.ngay_tao.and_then(ngay_cua), hom_nay);
            (i as u32, tr(NHOM_NGAY_EN[i], NHOM_NGAY[i]).to_string())
        }
        // Folders first, then the values (`Ngan::chia_nhom` puts them in order), files without one last.
        // Thư mục trước, rồi tới các giá trị (`Ngan::chia_nhom` xếp thứ tự), tệp không có giá trị ở cuối.
        NhomTheo::Them(ma) => {
            if muc.la_thu_muc {
                return (0, tr(NHOM_CO_EN[0], NHOM_CO[0]).to_string());
            }
            match muc.gia_tri_them(ma).map(|g| (&g.khoa, &g.chu)) {
                Some((Some(KhoaThem::Ngay(giay)), _)) => {
                    let i = nhom_ngay(ngay_cua(*giay), hom_nay);
                    (1 + i as u32, tr(NHOM_NGAY_EN[i], NHOM_NGAY[i]).to_string())
                }
                Some((Some(_), chu)) => (1, chu.clone()),
                _ => (u32::MAX, tr("Unspecified", "Không có").to_string()),
            }
        }
        NhomTheo::KichThuoc => {
            let i = nhom_co(muc);
            (i as u32, tr(NHOM_CO_EN[i], NHOM_CO[i]).to_string())
        }
        NhomTheo::Loai => (u32::from(!muc.la_thu_muc), muc.loai.clone()),
    }
}

// ----- Per-directory remembered view modes -----
// ----- Kiểu xem nhớ theo thư mục -----

/// View mode of a directory: layout, sort, grouping.
/// Kiểu xem của một thư mục: bố cục, sắp xếp, nhóm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XemThuMuc {
    pub kieu: u8,
    pub sap_xep: SapXep,
    pub nhom: NhomTheo,
}

impl XemThuMuc {
    /// Default for directories not yet in the store: the common layout, name ascending, no grouping.
    /// Mặc định cho thư mục chưa có trong kho: bố cục chung, tên tăng dần, không nhóm.
    pub fn mac_dinh(kieu: u8) -> XemThuMuc {
        XemThuMuc { kieu, sap_xep: SapXep::default(), nhom: NhomTheo::Khong }
    }
}

/// Per-directory view mode store, capped in the number of directories (dropping the least recently
/// changed one), like File Explorer's "folder view memory". The key is the path folded
/// to lowercase, without a trailing "\".
/// Kho kiểu xem theo thư mục, giới hạn số thư mục (bỏ thư mục lâu chưa đổi
/// nhất), như "folder view memory" của File Explorer. Khoá là đường dẫn đã
/// gập chữ thường, bỏ dấu "\" cuối.
#[derive(Debug, Clone)]
pub struct KhoXem {
    /// Newest at the end.
    /// Mới nhất ở cuối.
    muc: VecDeque<(String, XemThuMuc)>,
    tran: usize,
}

/// Store key of a path (Windows is case-insensitive).
/// Khoá kho của một đường dẫn (Windows không phân biệt hoa thường).
pub fn khoa_thu_muc(duong: &std::path::Path) -> String {
    let s = duong.to_string_lossy().to_lowercase();
    let gon = s.trim_end_matches('\\');
    if gon.ends_with(':') {
        format!("{gon}\\")
    } else {
        gon.to_string()
    }
}

impl KhoXem {
    pub fn moi(tran: usize) -> KhoXem {
        KhoXem { muc: VecDeque::new(), tran: tran.max(1) }
    }
    pub fn so_muc(&self) -> usize {
        self.muc.len()
    }
    pub fn lay(&self, duong: &std::path::Path) -> Option<XemThuMuc> {
        let k = khoa_thu_muc(duong);
        self.muc.iter().rev().find(|(a, _)| *a == k).map(|(_, x)| *x)
    }
    /// Record a directory's view mode (moving it to newest); over the cap the oldest entry is dropped.
    /// Ghi kiểu xem của một thư mục (đưa lên mới nhất); quá trần thì bỏ mục cũ nhất.
    pub fn dat(&mut self, duong: &std::path::Path, xem: XemThuMuc) {
        let k = khoa_thu_muc(duong);
        self.muc.retain(|(a, _)| *a != k);
        self.muc.push_back((k, xem));
        while self.muc.len() > self.tran {
            self.muc.pop_front();
        }
    }
    /// Read from stored text (each line: layout, column, descending, grouping, path; tab-separated).
    /// Malformed lines are skipped.
    /// Đọc từ chữ đã ghi (mỗi dòng: kiểu, cột, giảm, nhóm, đường dẫn; tab ngăn).
    /// Dòng hỏng thì bỏ qua.
    pub fn doc(van_ban: &str, tran: usize) -> KhoXem {
        let mut kho = KhoXem::moi(tran);
        for dong in van_ban.lines() {
            let phan: Vec<&str> = dong.splitn(5, '\t').collect();
            let [k, c, g, n, d] = phan[..] else { continue };
            let (Ok(k), Ok(c), Ok(n)) = (k.parse::<u8>(), c.parse::<i32>(), n.parse::<i32>()) else { continue };
            if k >= kieu::SO_KIEU || d.is_empty() {
                continue;
            }
            let xem = XemThuMuc { kieu: k, sap_xep: SapXep { cot: Cot::tu_so(c), giam: g == "1" }, nhom: NhomTheo::tu_so(n) };
            kho.dat(std::path::Path::new(d), xem);
        }
        kho
    }
    pub fn ghi(&self) -> String {
        let mut ra = String::new();
        for (d, x) in &self.muc {
            ra.push_str(&format!("{}\t{}\t{}\t{}\t{}\n", x.kieu, x.sap_xep.cot.so(), u8::from(x.sap_xep.giam), x.nhom.so(), d));
        }
        ra
    }
}

// ----- Type to jump to an entry -----
// ----- Gõ chữ để nhảy tới mục -----

/// Buffer of typed text: keys less than `cho_ms` apart are joined into one
/// string, otherwise a new string starts (like File Explorer, about one second).
/// Bộ đệm chữ đang gõ: các phím cách nhau dưới `cho_ms` thì nối thành một
/// chuỗi, quá thì bắt đầu chuỗi mới (như File Explorer, khoảng một giây).
#[derive(Debug, Default)]
pub struct GoNhanh {
    chu: String,
    luc: Option<std::time::Instant>,
}

pub const CHO_GO_NHANH_MS: u64 = 1000;

impl GoNhanh {
    /// Add one key; returns the folded string (no diacritics, lowercase) to search for.
    /// Thêm một phím; trả chuỗi đã gập (không dấu, chữ thường) để tìm.
    pub fn go(&mut self, phim: &str, bay_gio: std::time::Instant) -> String {
        let het_gio = self.luc.is_none_or(|l| bay_gio.saturating_duration_since(l).as_millis() as u64 > CHO_GO_NHANH_MS);
        if het_gio {
            self.chu.clear();
        }
        self.chu.push_str(phim);
        self.luc = Some(bay_gio);
        bo_dau::gap(&self.chu)
    }
    /// In the middle of a typed string (space also counts as a character).
    /// Đang giữa một chuỗi gõ (phím cách cũng tính là chữ).
    pub fn dang_go(&self, bay_gio: std::time::Instant) -> bool {
        self.luc.is_some_and(|l| bay_gio.saturating_duration_since(l).as_millis() as u64 <= CHO_GO_NHANH_MS) && !self.chu.is_empty()
    }
}

/// Find the next row whose (folded) key starts with `go` (folded). One letter (or
/// the same letter repeated, "aaa"): start after the focused row and wrap around,
/// so repeated typing cycles through entries with the same first letter. Several different letters: search
/// from the focused row itself (typing more keeps the current match).
/// Tìm hàng kế tiếp có khoá (đã gập) bắt đầu bằng `go` (đã gập). Một chữ (hoặc
/// cùng một chữ gõ lặp, "aaa"): bắt đầu từ sau hàng đang trỏ, vòng lại đầu,
/// để gõ lặp đi qua lần lượt các mục cùng chữ đầu. Nhiều chữ khác nhau: tìm
/// từ chính hàng đang trỏ (gõ tiếp vẫn giữ mục đang khớp).
pub fn tim_go_nhanh<'a>(khoa: impl Fn(usize) -> &'a str, so_hang: usize, tro: Option<usize>, go: &str) -> Option<usize> {
    if go.is_empty() || so_hang == 0 {
        return None;
    }
    let mut ky_tu = go.chars();
    let dau = ky_tu.next()?;
    let lap = ky_tu.all(|c| c == dau);
    let (can, tu) = if lap {
        (&go[..dau.len_utf8()], tro.map_or(0, |t| t + 1))
    } else {
        (go, tro.unwrap_or(0))
    };
    (0..so_hang).map(|i| (tu + i) % so_hang).find(|&h| khoa(h).starts_with(can))
}

#[cfg(test)]
mod kiem_thu {
    use super::*;
    use std::path::Path;
    use std::time::{Duration, Instant};

    #[test]
    fn phim_va_lan_chuot() {
        assert_eq!(kieu_theo_phim(2), Some(kieu::LON));
        assert_eq!(kieu_theo_phim(6), Some(kieu::CHI_TIET));
        assert_eq!(kieu_theo_phim(5), Some(kieu::DANH_SACH));
        assert_eq!(kieu_theo_phim(9), None);
        assert_eq!(kieu_khi_lan(kieu::CHI_TIET, true), kieu::DANH_SACH);
        assert_eq!(kieu_khi_lan(kieu::GON, true), kieu::DANH_SACH);
        assert_eq!(kieu_khi_lan(kieu::VUA, true), kieu::LON);
        assert_eq!(kieu_khi_lan(kieu::LON, true), kieu::RAT_LON);
        assert_eq!(kieu_khi_lan(kieu::RAT_LON, true), kieu::RAT_LON);
        assert_eq!(kieu_khi_lan(kieu::CHI_TIET, false), kieu::O);
        assert_eq!(kieu_khi_lan(kieu::O, false), kieu::NOI_DUNG);
        assert_eq!(kieu_khi_lan(kieu::NOI_DUNG, false), kieu::NOI_DUNG);
        assert_eq!(kieu_theo_phim(1), Some(kieu::RAT_LON));
        assert_eq!(kieu_theo_phim(8), Some(kieu::NOI_DUNG));
    }

    #[test]
    fn nhom_ngay_sua() {
        // Friday 4/12/2026.
        // Thứ Sáu 4/12/2026.
        let h = (2026, 12, 4);
        assert_eq!(thu(h), 4);
        assert_eq!(nhom_ngay(Some(h), h), 0);
        assert_eq!(nhom_ngay(Some((2026, 12, 5)), h), 0, "ngày tương lai vào Hôm nay");
        assert_eq!(nhom_ngay(Some((2026, 12, 3)), h), 1);
        assert_eq!(nhom_ngay(Some((2026, 11, 30)), h), 2, "thứ Hai đầu tuần này");
        assert_eq!(nhom_ngay(Some((2026, 11, 29)), h), 3);
        assert_eq!(nhom_ngay(Some((2026, 11, 23)), h), 3);
        assert_eq!(nhom_ngay(Some((2026, 11, 22)), h), 5, "tháng trước");
        assert_eq!(nhom_ngay(Some((2026, 2, 1)), h), 6);
        assert_eq!(nhom_ngay(Some((2025, 12, 31)), h), 7);
        assert_eq!(nhom_ngay(None, h), 8);
        // Mid-month: "Earlier this month" before "Last week".
        // Giữa tháng: "Đầu tháng này" trước "Tuần trước".
        let h = (2026, 12, 24);
        assert_eq!(nhom_ngay(Some((2026, 12, 2)), h), 4);
        // January: last month is December of the previous year.
        // Tháng Một: tháng trước là tháng Mười Hai năm trước.
        let h = (2027, 1, 20);
        assert_eq!(nhom_ngay(Some((2026, 12, 2)), h), 5);
        // Monday: yesterday (Sunday) belongs to last week but is still "Yesterday".
        // Thứ Hai: hôm qua (Chủ nhật) thuộc tuần trước nhưng vẫn là "Hôm qua".
        let h = (2026, 11, 30);
        assert_eq!(thu(h), 0);
        assert_eq!(nhom_ngay(Some((2026, 11, 29)), h), 1);
        assert_eq!(nhom_ngay(Some((2026, 11, 28)), h), 3);
        assert_eq!(so_ngay((1970, 1, 1)), 0);
        assert_eq!(so_ngay((2000, 3, 1)), 11_017);
    }

    #[test]
    fn nhom_kich_thuoc_ten_loai() {
        crate::ngon_ngu::dat(crate::ngon_ngu::NgonNgu::Vi);
        let tep = |ten: &str, b: u64| MucTep::moi(ten.into(), false, false, b, None);
        let ten_nhom = |m: &MucTep, n| khoa_nhom(m, n, (2026, 1, 1), &|_| None).1;
        assert_eq!(ten_nhom(&tep("a", 0), NhomTheo::KichThuoc), "Rỗng (0 KB)");
        assert_eq!(ten_nhom(&tep("a", 16 * KB), NhomTheo::KichThuoc), "Rất nhỏ (0 – 16 KB)");
        assert_eq!(ten_nhom(&tep("a", 16 * KB + 1), NhomTheo::KichThuoc), "Nhỏ (16 KB – 1 MB)");
        assert_eq!(ten_nhom(&tep("a", 5 * MB), NhomTheo::KichThuoc), "Vừa (1 – 128 MB)");
        assert_eq!(ten_nhom(&tep("a", 500 * MB), NhomTheo::KichThuoc), "Lớn (128 MB – 1 GB)");
        assert_eq!(ten_nhom(&tep("a", 3 * GB), NhomTheo::KichThuoc), "Rất lớn (1 – 4 GB)");
        assert_eq!(ten_nhom(&tep("a", 5 * GB), NhomTheo::KichThuoc), "Khổng lồ (> 4 GB)");
        let tm = MucTep::moi("Zeta".into(), true, false, 0, None);
        assert_eq!(ten_nhom(&tm, NhomTheo::KichThuoc), "Thư mục");
        assert_eq!(ten_nhom(&tep("Đơn.txt", 1), NhomTheo::Ten), "A – H");
        assert_eq!(ten_nhom(&tep("ảnh", 1), NhomTheo::Ten), "A – H");
        assert_eq!(ten_nhom(&tep("Ồ", 1), NhomTheo::Ten), "I – P");
        assert_eq!(ten_nhom(&tep("2026", 1), NhomTheo::Ten), "0 – 9");
        assert_eq!(ten_nhom(&tep("_x", 1), NhomTheo::Ten), "Khác");
        assert_eq!(ten_nhom(&tm, NhomTheo::Ten), "Q – Z");
        assert_eq!(khoa_nhom(&tm, NhomTheo::Loai, (2026, 1, 1), &|_| None), (0, "Thư mục".to_string()));
        assert_eq!(khoa_nhom(&tep("a.pdf", 1), NhomTheo::Loai, (2026, 1, 1), &|_| None), (1, "Tài liệu PDF".to_string()));
        let m = MucTep::moi("a".into(), false, false, 1, Some(123));
        assert_eq!(khoa_nhom(&m, NhomTheo::NgaySua, (2026, 1, 1), &|_| Some((2026, 1, 1))).1, "Hôm nay");
    }

    #[test]
    fn kho_xem_theo_thu_muc_co_tran() {
        let x = |k: u8| XemThuMuc { kieu: k, sap_xep: SapXep { cot: Cot::NgaySua, giam: true }, nhom: NhomTheo::Loai };
        let mut kho = KhoXem::moi(3);
        kho.dat(Path::new(r"X:\A"), x(2));
        kho.dat(Path::new(r"X:\b\"), x(3));
        // Case-insensitive, trailing "\" dropped.
        // Không phân biệt hoa thường, bỏ "\" cuối.
        assert_eq!(kho.lay(Path::new(r"x:\a\")), Some(x(2)));
        assert_eq!(kho.lay(Path::new(r"X:\B")), Some(x(3)));
        assert_eq!(kho.lay(Path::new(r"X:\c")), None);
        // Changing an old directory again: it moves to newest; over the cap the oldest entry is dropped.
        // Đổi lại thư mục cũ: đưa lên mới nhất; quá trần thì bỏ mục lâu nhất.
        kho.dat(Path::new(r"X:\a"), x(4));
        kho.dat(Path::new(r"X:\c"), x(5));
        kho.dat(Path::new(r"X:\d"), x(6));
        assert_eq!(kho.so_muc(), 3);
        assert_eq!(kho.lay(Path::new(r"X:\b")), None, "mục lâu nhất bị bỏ");
        assert_eq!(kho.lay(Path::new(r"X:\a")), Some(x(4)));
        // Write then read back unchanged; malformed lines are skipped.
        // Ghi rồi đọc lại giữ nguyên; dòng hỏng bị bỏ qua.
        let chu = kho.ghi() + "rác\n9\t0\t0\t0\tX:\\z\n";
        let doc = KhoXem::doc(&chu, 3);
        assert_eq!(doc.ghi(), kho.ghi());
        assert_eq!(doc.lay(Path::new(r"X:\D")), Some(x(6)));
        assert_eq!(khoa_thu_muc(Path::new(r"C:")), r"c:\");
        // Reading with a smaller cap: keeps the newest entries.
        // Đọc với trần nhỏ hơn: giữ các mục mới nhất.
        assert_eq!(KhoXem::doc(&kho.ghi(), 1).lay(Path::new(r"X:\d")), Some(x(6)));
    }

    #[test]
    fn go_nhanh_khop_khong_dau() {
        let ds = ["bao cao", "ban ve", "anh", "bang tinh", "zalo"];
        let k = |i: usize| ds[i];
        let t0 = Instant::now();
        let mut g = GoNhanh::default();
        // "B" then "Á" quickly: the string "bá" → "ba", searched from the focused row.
        // "B" rồi "Á" nhanh: chuỗi "bá" → "ba", tìm từ hàng đang trỏ.
        let go = g.go("B", t0);
        assert_eq!(tim_go_nhanh(k, ds.len(), None, &go), Some(0));
        let go = g.go("Á", t0 + Duration::from_millis(200));
        assert_eq!(go, "ba");
        assert_eq!(tim_go_nhanh(k, ds.len(), Some(0), &go), Some(0));
        let go = g.go("n", t0 + Duration::from_millis(400));
        assert_eq!(tim_go_nhanh(k, ds.len(), Some(0), &go), Some(1));
        assert!(g.dang_go(t0 + Duration::from_millis(900)));
        // Pause longer than a second: a new string. Repeating one letter cycles through, wrapping around.
        // Nghỉ quá một giây: chuỗi mới. Gõ lặp một chữ đi qua lần lượt, vòng lại.
        let go = g.go("b", t0 + Duration::from_millis(3000));
        assert_eq!(go, "b");
        assert_eq!(tim_go_nhanh(k, ds.len(), Some(1), &go), Some(3));
        assert_eq!(tim_go_nhanh(k, ds.len(), Some(3), "bb"), Some(0));
        assert_eq!(tim_go_nhanh(k, ds.len(), None, "q"), None);
        assert_eq!(tim_go_nhanh(k, 0, None, "a"), None);
    }
}
