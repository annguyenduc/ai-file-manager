//! Câu tìm có bộ lọc, như ô tìm của File Explorer.
//!
//! - Từ thường: tên phải chứa đủ mọi từ (không phân biệt hoa thường, dấu), như cũ.
//! - `"cụm từ"`: tên chứa đúng cụm đó (vẫn không phân biệt hoa thường, dấu).
//! - `ext:pdf`, `ext:.pdf`, `ext:pdf,docx`, `*.pdf`: đuôi tệp (nhiều đuôi là "hoặc").
//! - `kind:anh` / `kind:picture`, `loai:tai_lieu`...: loại (Thư mục, Tài liệu, Ảnh,
//!   Nhạc, Video, Nén, Chương trình).
//! - `size:>10MB`, `size:<1kb`, `size:1mb..5mb`, `size:lon` / `size:large`: cỡ tệp
//!   (KB = 1024 byte như Explorer); tên nhóm: rong, rat_nho, nho, vua, lon, rat_lon, khong_lo.
//! - `date:homnay` / `date:today`, `date:>2026-01-01`, `date:1/12/2026`,
//!   `date:2026-01-01..2026-02-01`, `date:2025`: ngày sửa (giờ địa phương).
//! - `name:"báo cáo"`: tên chứa chuỗi đó.
//!
//! Phân tích một lần thành [`TruyVan`]; so một mục chỉ là vài phép so chuỗi và số.
//! Khoá lạ (`abc:xyz`) coi như từ thường; giá trị không hiểu (`size:abc`, `ext:`)
//! bị bỏ qua để câu đang gõ dở không làm danh sách trống bất ngờ.

use crate::bo_dau::gap;
use crate::muc::MucTep;
use crate::ngon_ngu::tr;

/// Loại tệp của bộ lọc "Loại".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoaiTim {
    ThuMuc,
    TaiLieu,
    Anh,
    Nhac,
    Video,
    Nen,
    ChuongTrinh,
}

impl LoaiTim {
    /// Thứ tự trong bảng chọn "Bộ lọc".
    pub const TAT_CA: [LoaiTim; 7] =
        [LoaiTim::ThuMuc, LoaiTim::TaiLieu, LoaiTim::Anh, LoaiTim::Nhac, LoaiTim::Video, LoaiTim::Nen, LoaiTim::ChuongTrinh];

    pub fn ten(self) -> &'static str {
        match self {
            LoaiTim::ThuMuc => tr("Folder", "Thư mục"),
            LoaiTim::TaiLieu => tr("Document", "Tài liệu"),
            LoaiTim::Anh => tr("Picture", "Ảnh"),
            LoaiTim::Nhac => tr("Music", "Nhạc"),
            LoaiTim::Video => "Video",
            LoaiTim::Nen => tr("Compressed", "Nén"),
            LoaiTim::ChuongTrinh => tr("Program", "Chương trình"),
        }
    }

    /// Chữ ghi vào ô tìm khi chọn từ bảng chọn (`kind:<khoá>`).
    pub fn khoa(self) -> &'static str {
        match self {
            LoaiTim::ThuMuc => "thu_muc",
            LoaiTim::TaiLieu => "tai_lieu",
            LoaiTim::Anh => "anh",
            LoaiTim::Nhac => "nhac",
            LoaiTim::Video => "video",
            LoaiTim::Nen => "nen",
            LoaiTim::ChuongTrinh => "chuong_trinh",
        }
    }

    /// Đuôi tệp thuộc loại này (thư mục thì không theo đuôi).
    pub fn duoi(self) -> &'static [&'static str] {
        match self {
            LoaiTim::ThuMuc => &[],
            LoaiTim::TaiLieu => &[
                "doc", "docx", "docm", "dot", "dotx", "rtf", "odt", "txt", "md", "pdf", "xls", "xlsx", "xlsm", "xlsb", "ods", "csv", "ppt",
                "pptx", "pptm", "odp", "epub", "xps", "oxps", "one", "log", "tex",
            ],
            LoaiTim::Anh => &[
                "jpg", "jpeg", "jfif", "png", "gif", "bmp", "webp", "tif", "tiff", "svg", "heic", "heif", "avif", "ico", "raw", "cr2", "cr3",
                "nef", "arw", "dng", "psd",
            ],
            LoaiTim::Nhac => &["mp3", "wav", "flac", "aac", "m4a", "ogg", "oga", "wma", "opus", "aif", "aiff", "mid", "midi"],
            LoaiTim::Video => &["mp4", "m4v", "mov", "mkv", "avi", "wmv", "webm", "mpg", "mpeg", "3gp", "ts", "mts", "m2ts", "flv"],
            LoaiTim::Nen => &["zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz", "zst", "cab", "iso", "lz", "lzma"],
            LoaiTim::ChuongTrinh => &["exe", "msi", "msix", "appx", "bat", "cmd", "com", "ps1", "scr"],
        }
    }

    /// Nhận tên loại người dùng gõ (Việt hoặc Anh, có dấu hay không).
    pub fn tu_chu(s: &str) -> Option<LoaiTim> {
        Some(match chuan_ten(s).as_str() {
            "thumuc" | "folder" | "folders" | "thu" | "dir" => LoaiTim::ThuMuc,
            "tailieu" | "document" | "documents" | "doc" | "docs" | "vanban" => LoaiTim::TaiLieu,
            "anh" | "hinh" | "hinhanh" | "picture" | "pictures" | "pic" | "pics" | "image" | "images" | "photo" | "photos" => LoaiTim::Anh,
            "nhac" | "amthanh" | "music" | "audio" | "song" | "songs" => LoaiTim::Nhac,
            "video" | "videos" | "phim" | "movie" | "movies" => LoaiTim::Video,
            "nen" | "tepnen" | "zip" | "archive" | "archives" | "compressed" => LoaiTim::Nen,
            "chuongtrinh" | "ungdung" | "program" | "programs" | "app" | "apps" | "application" => LoaiTim::ChuongTrinh,
            _ => return None,
        })
    }
}

/// Nhóm cỡ của bộ lọc "Cỡ" (như Explorer).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoTim {
    Rong,
    RatNho,
    Nho,
    Vua,
    Lon,
    RatLon,
    KhongLo,
}

const KB: u64 = 1024;
const MB: u64 = 1024 * KB;
const GB: u64 = 1024 * MB;

impl CoTim {
    pub const TAT_CA: [CoTim; 7] = [CoTim::Rong, CoTim::RatNho, CoTim::Nho, CoTim::Vua, CoTim::Lon, CoTim::RatLon, CoTim::KhongLo];

    pub fn ten(self) -> &'static str {
        match self {
            CoTim::Rong => tr("Empty (0 KB)", "Rỗng (0 KB)"),
            CoTim::RatNho => tr("Tiny (0 – 16 KB)", "Rất nhỏ (0 – 16 KB)"),
            CoTim::Nho => tr("Small (16 KB – 1 MB)", "Nhỏ (16 KB – 1 MB)"),
            CoTim::Vua => tr("Medium (1 – 128 MB)", "Vừa (1 – 128 MB)"),
            CoTim::Lon => tr("Large (128 MB – 1 GB)", "Lớn (128 MB – 1 GB)"),
            CoTim::RatLon => tr("Huge (1 – 4 GB)", "Rất lớn (1 – 4 GB)"),
            CoTim::KhongLo => tr("Gigantic (> 4 GB)", "Khổng lồ (> 4 GB)"),
        }
    }

    pub fn khoa(self) -> &'static str {
        match self {
            CoTim::Rong => "rong",
            CoTim::RatNho => "rat_nho",
            CoTim::Nho => "nho",
            CoTim::Vua => "vua",
            CoTim::Lon => "lon",
            CoTim::RatLon => "rat_lon",
            CoTim::KhongLo => "khong_lo",
        }
    }

    /// Khoảng cỡ [từ, đến] tính bằng byte, gồm cả hai đầu.
    pub fn khoang(self) -> (u64, u64) {
        match self {
            CoTim::Rong => (0, 0),
            CoTim::RatNho => (1, 16 * KB - 1),
            CoTim::Nho => (16 * KB, MB - 1),
            CoTim::Vua => (MB, 128 * MB - 1),
            CoTim::Lon => (128 * MB, GB - 1),
            CoTim::RatLon => (GB, 4 * GB - 1),
            CoTim::KhongLo => (4 * GB, u64::MAX),
        }
    }

    pub fn tu_chu(s: &str) -> Option<CoTim> {
        Some(match chuan_ten(s).as_str() {
            "rong" | "empty" => CoTim::Rong,
            "ratnho" | "tiny" => CoTim::RatNho,
            "nho" | "small" => CoTim::Nho,
            "vua" | "medium" => CoTim::Vua,
            "lon" | "large" => CoTim::Lon,
            "ratlon" | "huge" => CoTim::RatLon,
            "khonglo" | "gigantic" => CoTim::KhongLo,
            _ => return None,
        })
    }
}

/// Mốc ngày có tên của bộ lọc "Ngày sửa".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NgayTim {
    HomNay,
    HomQua,
    TuanNay,
    TuanTruoc,
    ThangNay,
    ThangTruoc,
    NamNay,
    NamTruoc,
}

impl NgayTim {
    /// Các mốc có trong bảng chọn (tuần trước, tháng trước chỉ gõ tay).
    pub const BANG_CHON: [NgayTim; 6] = [NgayTim::HomNay, NgayTim::HomQua, NgayTim::TuanNay, NgayTim::ThangNay, NgayTim::NamNay, NgayTim::NamTruoc];

    pub fn ten(self) -> &'static str {
        match self {
            NgayTim::HomNay => tr("Today", "Hôm nay"),
            NgayTim::HomQua => tr("Yesterday", "Hôm qua"),
            NgayTim::TuanNay => tr("This week", "Tuần này"),
            NgayTim::TuanTruoc => tr("Last week", "Tuần trước"),
            NgayTim::ThangNay => tr("This month", "Tháng này"),
            NgayTim::ThangTruoc => tr("Last month", "Tháng trước"),
            NgayTim::NamNay => tr("This year", "Năm nay"),
            NgayTim::NamTruoc => tr("Last year", "Năm trước"),
        }
    }

    pub fn khoa(self) -> &'static str {
        match self {
            NgayTim::HomNay => "hom_nay",
            NgayTim::HomQua => "hom_qua",
            NgayTim::TuanNay => "tuan_nay",
            NgayTim::TuanTruoc => "tuan_truoc",
            NgayTim::ThangNay => "thang_nay",
            NgayTim::ThangTruoc => "thang_truoc",
            NgayTim::NamNay => "nam_nay",
            NgayTim::NamTruoc => "nam_truoc",
        }
    }

    pub fn tu_chu(s: &str) -> Option<NgayTim> {
        Some(match chuan_ten(s).as_str() {
            "homnay" | "today" => NgayTim::HomNay,
            "homqua" | "yesterday" => NgayTim::HomQua,
            "tuannay" | "thisweek" => NgayTim::TuanNay,
            "tuantruoc" | "lastweek" => NgayTim::TuanTruoc,
            "thangnay" | "thismonth" => NgayTim::ThangNay,
            "thangtruoc" | "lastmonth" => NgayTim::ThangTruoc,
            "namnay" | "thisyear" => NgayTim::NamNay,
            "namtruoc" | "lastyear" => NgayTim::NamTruoc,
            _ => return None,
        })
    }

    /// Khoảng ngày địa phương [từ, đến) tính theo số ngày kể từ 1970-01-01.
    fn khoang_ngay(self, hom_nay: i64) -> (i64, i64) {
        let (n, t, _) = lich_tu_ngay(hom_nay);
        let thu = (hom_nay + 3).rem_euclid(7); // 0 = thứ Hai
        let dau_tuan = hom_nay - thu;
        let dau_thang = ngay_tu_lich(n, t, 1);
        let (nt, tt) = if t == 12 { (n + 1, 1) } else { (n, t + 1) };
        let (ntr, ttr) = if t == 1 { (n - 1, 12) } else { (n, t - 1) };
        match self {
            NgayTim::HomNay => (hom_nay, hom_nay + 1),
            NgayTim::HomQua => (hom_nay - 1, hom_nay),
            NgayTim::TuanNay => (dau_tuan, dau_tuan + 7),
            NgayTim::TuanTruoc => (dau_tuan - 7, dau_tuan),
            NgayTim::ThangNay => (dau_thang, ngay_tu_lich(nt, tt, 1)),
            NgayTim::ThangTruoc => (ngay_tu_lich(ntr, ttr, 1), dau_thang),
            NgayTim::NamNay => (ngay_tu_lich(n, 1, 1), ngay_tu_lich(n + 1, 1, 1)),
            NgayTim::NamTruoc => (ngay_tu_lich(n - 1, 1, 1), ngay_tu_lich(n, 1, 1)),
        }
    }
}

/// Ba nhóm của bảng chọn "Bộ lọc".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NhomLoc {
    Loai,
    Ngay,
    Co,
}

impl NhomLoc {
    /// Khoá chuẩn ghi vào ô tìm.
    fn khoa_ghi(self) -> &'static str {
        match self {
            NhomLoc::Loai => "kind",
            NhomLoc::Ngay => "date",
            NhomLoc::Co => "size",
        }
    }
}

/// Lịch địa phương lúc phân tích: hôm nay (số ngày từ 1970) và độ lệch giờ địa
/// phương so với UTC (giây). Tách riêng để kiểm thử không phụ thuộc đồng hồ máy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lich {
    pub hom_nay: i64,
    pub lech: i64,
}

impl Lich {
    /// Lịch theo đồng hồ và múi giờ của máy.
    pub fn bay_gio() -> Lich {
        let bay_gio = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        match crate::he_thong::gio_dia_phuong(bay_gio) {
            Some((n, t, ng, g, p)) => {
                let ngay = ngay_tu_lich(n as i64, t as i64, ng as i64);
                let dia_phuong = ngay * 86_400 + g as i64 * 3600 + p as i64 * 60;
                Lich { hom_nay: ngay, lech: dia_phuong - (bay_gio - bay_gio.rem_euclid(60)) }
            }
            None => Lich { hom_nay: bay_gio.div_euclid(86_400), lech: 0 },
        }
    }

    /// Giây unix lúc nửa đêm (giờ địa phương) của một ngày.
    fn nua_dem(&self, ngay: i64) -> i64 {
        ngay * 86_400 - self.lech
    }
}

/// Số ngày từ 1970-01-01 của một ngày dương lịch (thuật toán của H. Hinnant).
pub fn ngay_tu_lich(nam: i64, thang: i64, ngay: i64) -> i64 {
    let y = if thang <= 2 { nam - 1 } else { nam };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (thang + 9) % 12;
    let doy = (153 * mp + 2) / 5 + ngay - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Ngược lại của [`ngay_tu_lich`]: (năm, tháng, ngày).
pub fn lich_tu_ngay(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Gập rồi bỏ khoảng trắng, gạch dưới, gạch ngang ("Rất_nhỏ" → "ratnho").
fn chuan_ten(s: &str) -> String {
    gap(s).chars().filter(|c| !matches!(c, ' ' | '_' | '-')).collect()
}

/// Đuôi (không dấu chấm) của tên đã gập; "" nếu không có.
fn duoi_cua(khoa: &str) -> &str {
    match khoa.rfind('.') {
        Some(i) if i > 0 && i + 1 < khoa.len() => &khoa[i + 1..],
        _ => "",
    }
}

/// Một mảnh của câu tìm (giữ vị trí trong câu gốc để sửa câu từ bảng chọn).
#[derive(Debug, Clone, PartialEq)]
struct Manh {
    dau: usize,
    cuoi: usize,
    /// Khoá đã gập (trống là từ thường hay cụm).
    khoa: String,
    gia_tri: String,
    /// Là cụm trong ngoặc kép (không có khoá).
    cum: bool,
}

/// Tách câu thành mảnh: khoảng trắng ngăn mảnh, trừ trong ngoặc kép.
fn tach_manh(cau: &str) -> Vec<Manh> {
    let b = cau.as_bytes();
    let mut ra = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let dau = i;
        if b[i] == b'"' {
            let het = cau[i + 1..].find('"').map(|k| i + 1 + k);
            let cuoi = het.map_or(b.len(), |k| k + 1);
            ra.push(Manh { dau, cuoi, khoa: String::new(), gia_tri: cau[i + 1..het.unwrap_or(b.len())].to_string(), cum: true });
            i = cuoi;
            continue;
        }
        // Một mảnh thường; `khoá:"giá trị có khoảng trắng"` đọc tới ngoặc đóng.
        let mut j = i;
        while j < b.len() && !b[j].is_ascii_whitespace() {
            if b[j] == b'"' {
                j = cau[j + 1..].find('"').map_or(b.len(), |k| j + 1 + k + 1);
                continue;
            }
            j += 1;
        }
        let chu = &cau[i..j];
        let manh = match chu.find(':') {
            // "C:\..." hay chữ một ký tự trước dấu hai chấm không phải khoá.
            Some(k) if k >= 2 => {
                let gia_tri = chu[k + 1..].trim_matches('"').to_string();
                Manh { dau, cuoi: j, khoa: gap(&chu[..k]), gia_tri, cum: false }
            }
            _ => Manh { dau, cuoi: j, khoa: String::new(), gia_tri: chu.to_string(), cum: false },
        };
        ra.push(manh);
        i = j;
    }
    ra
}

/// Khoá thuộc nhóm nào của bảng chọn (kể cả tên khác của cùng khoá).
fn nhom_cua_khoa(khoa: &str) -> Option<NhomLoc> {
    match khoa {
        "kind" | "loai" => Some(NhomLoc::Loai),
        "date" | "datemodified" | "modified" | "ngay" | "ngaysua" | "ngay_sua" => Some(NhomLoc::Ngay),
        "size" | "co" | "kichthuoc" | "kich_thuoc" => Some(NhomLoc::Co),
        _ => None,
    }
}

fn la_khoa_ten(khoa: &str) -> bool {
    matches!(khoa, "name" | "filename" | "file" | "ten")
}

fn la_khoa_duoi(khoa: &str) -> bool {
    matches!(khoa, "ext" | "fileext" | "duoi")
}

/// Dấu so sánh ở đầu giá trị.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DauSo {
    Bang,
    Lon,
    LonBang,
    Nho,
    NhoBang,
}

fn tach_dau(s: &str) -> (DauSo, &str) {
    let s = s.trim();
    for (tien_to, dau) in [(">=", DauSo::LonBang), ("<=", DauSo::NhoBang), (">", DauSo::Lon), ("<", DauSo::Nho), ("=", DauSo::Bang)] {
        if let Some(r) = s.strip_prefix(tien_to) {
            return (dau, r.trim());
        }
    }
    (DauSo::Bang, s)
}

/// "10MB", "1,5 gb", "500", "16k" → byte.
fn doc_co(s: &str) -> Option<u64> {
    let s = s.trim().to_ascii_lowercase().replace(',', ".");
    let vi_tri = s.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(s.len());
    let (so, don_vi) = s.split_at(vi_tri);
    let so: f64 = so.parse().ok()?;
    let nhan = match don_vi.trim() {
        "" | "b" | "byte" | "bytes" => 1,
        "k" | "kb" => KB,
        "m" | "mb" => MB,
        "g" | "gb" => GB,
        "t" | "tb" => 1024 * GB,
        _ => return None,
    };
    let v = so * nhan as f64;
    (v.is_finite() && v >= 0.0).then(|| v.round() as u64)
}

/// Khoảng cỡ [từ, đến] từ giá trị của `size:`.
fn doc_khoang_co(gia_tri: &str) -> Option<(u64, u64)> {
    if let Some(nhom) = CoTim::tu_chu(gia_tri) {
        return Some(nhom.khoang());
    }
    if let Some((a, b)) = gia_tri.split_once("..") {
        let (a, b) = (doc_co(a)?, doc_co(b)?);
        return Some((a.min(b), a.max(b)));
    }
    let (dau, so) = tach_dau(gia_tri);
    let v = doc_co(so)?;
    Some(match dau {
        DauSo::Bang => (v, v),
        DauSo::Lon => (v.saturating_add(1), u64::MAX),
        DauSo::LonBang => (v, u64::MAX),
        DauSo::Nho => (0, v.checked_sub(1)?),
        DauSo::NhoBang => (0, v),
    })
}

/// Một ngày (hay tháng, năm) gõ tay → khoảng ngày [từ, đến).
/// Nhận `2026-01-31`, `2026/1/31`, `31/1/2026`, `31-01-2026`, `2026-01`, `2026`.
fn doc_ngay(s: &str) -> Option<(i64, i64)> {
    let phan: Vec<&str> = s.trim().split(['-', '/', '.']).filter(|p| !p.is_empty()).collect();
    let so: Vec<i64> = phan.iter().map(|p| p.parse::<i64>().ok()).collect::<Option<_>>()?;
    let hop_le = |n: i64, t: i64, d: i64| (1..=12).contains(&t) && (1..=31).contains(&d) && (1600..=9999).contains(&n);
    match so.as_slice() {
        [n] if (1600..=9999).contains(n) => Some((ngay_tu_lich(*n, 1, 1), ngay_tu_lich(n + 1, 1, 1))),
        [n, t] if phan[0].len() == 4 && (1..=12).contains(t) => {
            let (nt, tt) = if *t == 12 { (n + 1, 1) } else { (*n, t + 1) };
            Some((ngay_tu_lich(*n, *t, 1), ngay_tu_lich(nt, tt, 1)))
        }
        [a, b, c] => {
            // Năm đứng đầu (ISO) hoặc cuối (ngày/tháng/năm như ở Việt Nam).
            let (n, t, d) = if phan[0].len() == 4 { (*a, *b, *c) } else { (*c, *b, *a) };
            hop_le(n, t, d).then(|| {
                let x = ngay_tu_lich(n, t, d);
                (x, x + 1)
            })
        }
        _ => None,
    }
}

/// Khoảng ngày địa phương [từ, đến) từ giá trị của `date:`.
fn doc_khoang_ngay(gia_tri: &str, lich: &Lich) -> Option<(i64, i64)> {
    if let Some(moc) = NgayTim::tu_chu(gia_tri) {
        return Some(moc.khoang_ngay(lich.hom_nay));
    }
    if let Some((a, b)) = gia_tri.split_once("..") {
        let (a, b) = (doc_ngay(a)?, doc_ngay(b)?);
        return Some((a.0.min(b.0), a.1.max(b.1)));
    }
    let (dau, chu) = tach_dau(gia_tri);
    let (tu, den) = doc_ngay(chu)?;
    Some(match dau {
        DauSo::Bang => (tu, den),
        DauSo::Lon => (den, i64::MAX / 172_800),
        DauSo::LonBang => (tu, i64::MAX / 172_800),
        DauSo::Nho => (i64::MIN / 172_800, tu),
        DauSo::NhoBang => (i64::MIN / 172_800, den),
    })
}

fn giao<T: Ord + Copy>(cu: Option<(T, T)>, moi: (T, T)) -> (T, T) {
    match cu {
        Some((a, b)) => (a.max(moi.0), b.min(moi.1)),
        None => moi,
    }
}

/// Câu tìm đã phân tích.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TruyVan {
    /// Từ thường đã gập: tên chứa đủ mọi từ.
    pub tu: Vec<String>,
    /// Cụm trong ngoặc kép đã gập: tên chứa đúng cụm.
    pub cum: Vec<String>,
    /// `name:` đã gập: tên chứa chuỗi.
    pub ten: Vec<String>,
    /// Đuôi được nhận (chữ thường, không dấu chấm); trống là mọi đuôi.
    pub duoi: Vec<String>,
    pub loai: Option<LoaiTim>,
    /// Cỡ tệp [từ, đến] byte. Có lọc cỡ thì thư mục không khớp (như Explorer).
    pub co: Option<(u64, u64)>,
    /// Ngày sửa [từ, đến) giây unix.
    pub ngay: Option<(i64, i64)>,
}

impl TruyVan {
    /// Phân tích theo lịch của máy lúc này.
    pub fn phan_tich(cau: &str) -> TruyVan {
        // Câu không có dấu hai chấm hay ngoặc kép (hay gặp nhất) thì khỏi đọc đồng hồ.
        if !cau.contains([':', '"', '*']) {
            return TruyVan { tu: crate::bo_dau::tach_tu(cau), ..Default::default() };
        }
        TruyVan::phan_tich_luc(cau, &Lich::bay_gio())
    }

    pub fn phan_tich_luc(cau: &str, lich: &Lich) -> TruyVan {
        let mut tv = TruyVan::default();
        let mut ngay: Option<(i64, i64)> = None;
        for m in tach_manh(cau) {
            if m.cum {
                let c = gap(m.gia_tri.trim());
                if !c.is_empty() && !tv.cum.contains(&c) {
                    tv.cum.push(c);
                }
                continue;
            }
            if m.khoa.is_empty() {
                let chu = m.gia_tri.as_str();
                // "*.pdf" là lọc đuôi; dấu * khác chỉ là ký tự đại diện, bỏ đi.
                if let Some(d) = chu.strip_prefix("*.") {
                    let d = d.trim_matches('*').to_ascii_lowercase();
                    if !d.is_empty() && !tv.duoi.contains(&d) {
                        tv.duoi.push(d);
                    }
                    continue;
                }
                for t in gap(chu).split('*').filter(|t| !t.is_empty()) {
                    if !tv.tu.iter().any(|x| x == t) {
                        tv.tu.push(t.to_string());
                    }
                }
                continue;
            }
            let k = m.khoa.as_str();
            let v = m.gia_tri.trim();
            if la_khoa_duoi(k) {
                for d in v.split([',', ';']).map(|d| d.trim().trim_start_matches("*.").trim_start_matches('.').to_ascii_lowercase()) {
                    if !d.is_empty() && !tv.duoi.contains(&d) {
                        tv.duoi.push(d);
                    }
                }
            } else if la_khoa_ten(k) {
                let t = gap(v);
                if !t.is_empty() && !tv.ten.contains(&t) {
                    tv.ten.push(t);
                }
            } else {
                match nhom_cua_khoa(k) {
                    Some(NhomLoc::Loai) => {
                        if let Some(l) = LoaiTim::tu_chu(v) {
                            tv.loai = Some(l);
                        }
                    }
                    Some(NhomLoc::Co) => {
                        if let Some(kc) = doc_khoang_co(v) {
                            tv.co = Some(giao(tv.co, kc));
                        }
                    }
                    Some(NhomLoc::Ngay) => {
                        if let Some(kn) = doc_khoang_ngay(v, lich) {
                            ngay = Some(giao(ngay, kn));
                        }
                    }
                    // Khoá lạ: cả mảnh là một từ thường.
                    None => {
                        let t = gap(&cau[m.dau..m.cuoi]);
                        if !tv.tu.contains(&t) {
                            tv.tu.push(t);
                        }
                    }
                }
            }
        }
        tv.ngay = ngay.map(|(a, b)| (lich.nua_dem(a), lich.nua_dem(b)));
        tv
    }

    /// Không có điều kiện nào (mọi mục đều khớp).
    pub fn rong(&self) -> bool {
        self.tu.is_empty() && !self.can_loc_them()
    }

    /// Có điều kiện ngoài các từ trong tên (nguồn tìm theo tên trả về phải lọc thêm).
    pub fn can_loc_them(&self) -> bool {
        !self.cum.is_empty() || !self.ten.is_empty() || !self.duoi.is_empty() || self.loai.is_some() || self.co.is_some() || self.ngay.is_some()
    }

    /// Các từ đưa cho chỉ mục tìm theo tên (chỉ mục chỉ hiểu "tên chứa đủ mọi
    /// từ"): từ thường, từ trong cụm và trong `name:`. Không có từ nào mà chỉ lọc
    /// một đuôi thì dùng ".đuôi". `None`: chỉ mục không giúp được, phải duyệt.
    pub fn cau_ten(&self) -> Option<String> {
        let mut tu: Vec<&str> = Vec::new();
        for t in self.tu.iter().map(String::as_str).chain(self.cum.iter().chain(self.ten.iter()).flat_map(|c| c.split_whitespace())) {
            if !tu.contains(&t) {
                tu.push(t);
            }
        }
        if tu.is_empty() {
            return match self.duoi.as_slice() {
                [d] => Some(format!(".{d}")),
                _ => None,
            };
        }
        Some(tu.join(" "))
    }

    /// So một mục bằng dữ liệu thô: tên đã gập, là thư mục, cỡ, ngày sửa (giây unix).
    pub fn khop_tho(&self, khoa: &str, la_thu_muc: bool, kich_thuoc: u64, ngay_sua: Option<i64>) -> bool {
        if !self.tu.iter().all(|t| khoa.contains(t.as_str())) {
            return false;
        }
        if !self.cum.iter().chain(self.ten.iter()).all(|t| khoa.contains(t.as_str())) {
            return false;
        }
        if !self.duoi.is_empty() && (la_thu_muc || !self.duoi.iter().any(|d| d == duoi_cua(khoa))) {
            return false;
        }
        match self.loai {
            Some(LoaiTim::ThuMuc) if !la_thu_muc => return false,
            Some(l) if l != LoaiTim::ThuMuc && (la_thu_muc || !l.duoi().contains(&duoi_cua(khoa))) => return false,
            _ => {}
        }
        if let Some((a, b)) = self.co {
            if la_thu_muc || kich_thuoc < a || kich_thuoc > b {
                return false;
            }
        }
        if let Some((a, b)) = self.ngay {
            if !ngay_sua.is_some_and(|n| n >= a && n < b) {
                return false;
            }
        }
        true
    }

    pub fn khop(&self, m: &MucTep) -> bool {
        self.khop_tho(&m.khoa, m.la_thu_muc, m.kich_thuoc, m.ngay_sua)
    }
}

/// Đặt lại một nhóm của bảng chọn "Bộ lọc" trong câu tìm: bỏ mọi mảnh của nhóm
/// đó (kể cả tên khoá khác như `loai:`, `ngay:`), thêm `khoá:giá_trị` ở cuối
/// nếu có. Các mảnh khác giữ nguyên chữ người dùng đã gõ.
pub fn dat_nhom(cau: &str, nhom: NhomLoc, gia_tri: Option<&str>) -> String {
    let mut ra: Vec<&str> = tach_manh(cau)
        .into_iter()
        .filter(|m| m.cum || m.khoa.is_empty() || nhom_cua_khoa(&m.khoa) != Some(nhom))
        .map(|m| &cau[m.dau..m.cuoi])
        .collect();
    let them = gia_tri.map(|v| format!("{}:{v}", nhom.khoa_ghi()));
    if let Some(t) = &them {
        ra.push(t);
    }
    ra.join(" ")
}

/// Giá trị đang chọn của ba nhóm (để tô trong bảng chọn): vị trí trong
/// `LoaiTim::TAT_CA`, `NgayTim::BANG_CHON`, `CoTim::TAT_CA`; -1 là không có
/// (hoặc giá trị gõ tay không có trong bảng).
pub fn nhom_dang_chon(cau: &str) -> (i32, i32, i32) {
    let (mut loai, mut ngay, mut co) = (-1, -1, -1);
    for m in tach_manh(cau) {
        if m.cum || m.khoa.is_empty() {
            continue;
        }
        let v = m.gia_tri.trim();
        let vi_tri = |n: Option<usize>| n.map_or(-1, |i| i as i32);
        match nhom_cua_khoa(&m.khoa) {
            Some(NhomLoc::Loai) => loai = vi_tri(LoaiTim::tu_chu(v).and_then(|l| LoaiTim::TAT_CA.iter().position(|x| *x == l))),
            Some(NhomLoc::Ngay) => ngay = vi_tri(NgayTim::tu_chu(v).and_then(|l| NgayTim::BANG_CHON.iter().position(|x| *x == l))),
            Some(NhomLoc::Co) => co = vi_tri(CoTim::tu_chu(v).and_then(|l| CoTim::TAT_CA.iter().position(|x| *x == l))),
            None => {}
        }
    }
    (loai, ngay, co)
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    /// Thứ Năm 2026-12-03, giờ Việt Nam (UTC+7).
    fn lich() -> Lich {
        Lich { hom_nay: ngay_tu_lich(2026, 12, 3), lech: 7 * 3600 }
    }

    fn tv(cau: &str) -> TruyVan {
        TruyVan::phan_tich_luc(cau, &lich())
    }

    fn muc(ten: &str, thu_muc: bool, co: u64, ngay: Option<i64>) -> MucTep {
        MucTep::moi(ten.to_string(), thu_muc, false, co, ngay)
    }

    /// Giây unix của một giờ địa phương (UTC+7).
    fn luc(n: i64, t: i64, d: i64, g: i64) -> i64 {
        ngay_tu_lich(n, t, d) * 86_400 + g * 3600 - 7 * 3600
    }

    #[test]
    fn lich_hai_chieu() {
        assert_eq!(ngay_tu_lich(1970, 1, 1), 0);
        assert_eq!(ngay_tu_lich(2024, 2, 29) + 1, ngay_tu_lich(2024, 3, 1));
        for z in [-800_000, -1, 0, 1, 19_000, 20_790, 2_932_896] {
            let (n, t, d) = lich_tu_ngay(z);
            assert_eq!(ngay_tu_lich(n, t, d), z);
        }
        // 2026-12-03 là thứ Năm (0 = thứ Hai).
        assert_eq!((ngay_tu_lich(2026, 12, 3) + 3).rem_euclid(7), 3);
    }

    #[test]
    fn tu_thuong_nhu_cu() {
        let q = tv("  BÁO   cáo báo ");
        assert_eq!(q.tu, ["bao", "cao"]);
        assert!(!q.can_loc_them());
        assert!(q.khop(&muc("Báo_cáo tiến độ.docx", false, 1, None)));
        assert!(!q.khop(&muc("Biên bản.docx", false, 1, None)));
        assert_eq!(TruyVan::phan_tich("Báo cáo"), TruyVan { tu: vec!["bao".into(), "cao".into()], ..Default::default() });
        assert!(TruyVan::phan_tich("   ").rong());
        // Từ có dấu * là ký tự đại diện: bỏ dấu *.
        assert_eq!(tv("bao*cao").tu, ["bao", "cao"]);
    }

    #[test]
    fn duoi_va_mau_sao() {
        for cau in ["ext:pdf", "ext:.PDF", "*.pdf", "fileext:pdf", "đuôi:pdf"] {
            let q = tv(cau);
            if cau.starts_with("đuôi") {
                // "duoi" sau khi gập cũng là khoá đuôi.
                assert_eq!(q.duoi, ["pdf"], "{cau}");
                continue;
            }
            assert_eq!(q.duoi, ["pdf"], "{cau}");
            assert!(q.tu.is_empty());
            assert!(q.khop(&muc("Hợp đồng.PDF", false, 10, None)));
            assert!(!q.khop(&muc("a.pdf.txt", false, 10, None)));
            assert!(!q.khop(&muc("tai_lieu.pdf", true, 0, None)), "thư mục không có đuôi tệp");
            assert_eq!(q.cau_ten().as_deref(), Some(".pdf"));
        }
        let q = tv("ext:pdf,docx bao");
        assert_eq!(q.duoi, ["pdf", "docx"]);
        assert!(q.khop(&muc("bao cao.docx", false, 1, None)));
        assert!(!q.khop(&muc("bao cao.xlsx", false, 1, None)));
        assert_eq!(q.cau_ten().as_deref(), Some("bao"));
        // Hai đuôi, không có từ: chỉ mục không giúp được.
        assert_eq!(tv("ext:pdf;docx").cau_ten(), None);
        // Đang gõ dở "ext:" thì không lọc gì.
        assert!(tv("ext:").rong());
    }

    #[test]
    fn loai() {
        assert_eq!(tv("kind:anh").loai, Some(LoaiTim::Anh));
        assert_eq!(tv("kind:picture").loai, Some(LoaiTim::Anh));
        assert_eq!(tv("loại:ảnh").loai, Some(LoaiTim::Anh));
        assert_eq!(tv("kind:folder").loai, Some(LoaiTim::ThuMuc));
        assert_eq!(tv("kind:\"tài liệu\"").loai, Some(LoaiTim::TaiLieu));
        assert_eq!(tv("kind:chuong_trinh").loai, Some(LoaiTim::ChuongTrinh));
        assert_eq!(tv("kind:xyz").loai, None);
        let anh = tv("kind:anh");
        assert!(anh.khop(&muc("IMG_1.JPG", false, 1, None)));
        assert!(!anh.khop(&muc("ghi chu.txt", false, 1, None)));
        assert!(!anh.khop(&muc("Ảnh.png", true, 0, None)));
        let tm = tv("kind:thu_muc du an");
        assert!(tm.khop(&muc("Dự án 1", true, 0, None)));
        assert!(!tm.khop(&muc("du an.txt", false, 1, None)));
        for l in LoaiTim::TAT_CA {
            assert_eq!(LoaiTim::tu_chu(l.khoa()), Some(l));
        }
        assert!(tv("kind:nen").khop(&muc("bo.7z", false, 1, None)));
        assert!(tv("kind:nhac").khop(&muc("bai.flac", false, 1, None)));
        assert!(tv("kind:video").khop(&muc("clip.MKV", false, 1, None)));
        assert!(tv("kind:program").khop(&muc("cai.exe", false, 1, None)));
    }

    #[test]
    fn co() {
        let q = tv("size:>10MB");
        assert_eq!(q.co, Some((10 * MB + 1, u64::MAX)));
        assert!(q.khop(&muc("a.bin", false, 11 * MB, None)));
        assert!(!q.khop(&muc("a.bin", false, 10 * MB, None)));
        assert!(!q.khop(&muc("thu muc", true, 0, None)));
        assert_eq!(tv("size:<1kb").co, Some((0, 1023)));
        assert_eq!(tv("size:<=1kb").co, Some((0, 1024)));
        assert_eq!(tv("size:>=1,5k").co, Some((1536, u64::MAX)));
        assert_eq!(tv("size:500").co, Some((500, 500)));
        assert_eq!(tv("size:1mb..2mb").co, Some((MB, 2 * MB)));
        assert_eq!(tv("size:lon").co, Some((128 * MB, GB - 1)));
        assert_eq!(tv("size:large").co, tv("size:lớn").co);
        assert_eq!(tv("size:rat_nho").co, Some((1, 16 * KB - 1)));
        assert_eq!(tv("size:\"rất nhỏ\"").co, Some((1, 16 * KB - 1)));
        assert_eq!(tv("size:khong_lo").co, Some((4 * GB, u64::MAX)));
        assert_eq!(tv("size:rong").co, Some((0, 0)));
        assert!(tv("size:rong").khop(&muc("trong.txt", false, 0, None)));
        // Hai điều kiện thì giao nhau.
        assert_eq!(tv("size:>1kb size:<1mb").co, Some((1025, MB - 1)));
        // Giá trị không hiểu: bỏ qua.
        assert_eq!(tv("size:abc").co, None);
        assert_eq!(tv("size:>").co, None);
        for c in CoTim::TAT_CA {
            assert_eq!(CoTim::tu_chu(c.khoa()), Some(c));
        }
    }

    #[test]
    fn ngay() {
        let q = tv("date:homnay");
        assert_eq!(q.ngay, Some((luc(2026, 12, 3, 0), luc(2026, 12, 4, 0))));
        assert!(q.khop(&muc("a.txt", false, 1, Some(luc(2026, 12, 3, 23)))));
        assert!(!q.khop(&muc("a.txt", false, 1, Some(luc(2026, 12, 2, 23)))));
        assert!(!q.khop(&muc("a.txt", false, 1, None)), "không đọc được ngày thì không khớp");
        assert_eq!(tv("date:today").ngay, q.ngay);
        assert_eq!(tv("date:\"hôm nay\"").ngay, q.ngay);
        assert_eq!(tv("ngày:hôm_qua").ngay, Some((luc(2026, 12, 2, 0), luc(2026, 12, 3, 0))));
        // Tuần bắt đầu thứ Hai (30/11/2026).
        assert_eq!(tv("date:tuan_nay").ngay, Some((luc(2026, 11, 30, 0), luc(2026, 12, 7, 0))));
        assert_eq!(tv("date:lastweek").ngay, Some((luc(2026, 11, 23, 0), luc(2026, 11, 30, 0))));
        assert_eq!(tv("date:thang_nay").ngay, Some((luc(2026, 12, 1, 0), luc(2027, 1, 1, 0))));
        assert_eq!(tv("date:thang_truoc").ngay, Some((luc(2026, 11, 1, 0), luc(2026, 12, 1, 0))));
        assert_eq!(tv("date:nam_nay").ngay, Some((luc(2026, 1, 1, 0), luc(2027, 1, 1, 0))));
        assert_eq!(tv("date:nam_truoc").ngay, Some((luc(2025, 1, 1, 0), luc(2026, 1, 1, 0))));
        // Ngày gõ tay: ISO và ngày/tháng/năm.
        let sau = tv("date:>2026-01-01").ngay.unwrap();
        assert_eq!(sau.0, luc(2026, 1, 2, 0));
        let tu = tv("date:>=1/1/2026").ngay.unwrap();
        assert_eq!(tu.0, luc(2026, 1, 1, 0));
        assert_eq!(tv("date:<2026-01-01").ngay.unwrap().1, luc(2026, 1, 1, 0));
        assert_eq!(tv("date:31/12/2025").ngay, Some((luc(2025, 12, 31, 0), luc(2026, 1, 1, 0))));
        assert_eq!(tv("date:2025").ngay, Some((luc(2025, 1, 1, 0), luc(2026, 1, 1, 0))));
        assert_eq!(tv("date:2026-02").ngay, Some((luc(2026, 2, 1, 0), luc(2026, 3, 1, 0))));
        assert_eq!(tv("date:2026-01-01..2026-01-31").ngay, Some((luc(2026, 1, 1, 0), luc(2026, 2, 1, 0))));
        assert_eq!(tv("date:31/2/x").ngay, None);
        assert_eq!(tv("date:32/1/2026").ngay, None);
        for m in NgayTim::BANG_CHON {
            assert_eq!(NgayTim::tu_chu(m.khoa()), Some(m));
        }
    }

    #[test]
    fn ten_va_cum() {
        let q = tv("name:\"báo cáo\" tháng");
        assert_eq!(q.ten, ["bao cao"]);
        assert_eq!(q.tu, ["thang"]);
        assert!(q.khop(&muc("Báo cáo tháng 11.docx", false, 1, None)));
        assert!(!q.khop(&muc("cáo báo tháng.docx", false, 1, None)));
        assert_eq!(q.cau_ten().as_deref(), Some("thang bao cao"));
        let q = tv("\"Mặt bằng tầng\" dwg");
        assert_eq!(q.cum, ["mat bang tang"]);
        assert!(q.can_loc_them());
        assert!(q.khop(&muc("MAT BANG TANG 2.dwg", false, 1, None)));
        assert!(!q.khop(&muc("mat tang bang.dwg", false, 1, None)));
        // Ngoặc chưa đóng (đang gõ): lấy tới cuối câu.
        assert_eq!(tv("\"mat ba").cum, ["mat ba"]);
        // Khoá lạ là từ thường; đường dẫn có ổ đĩa không phải khoá.
        assert_eq!(tv("abc:xyz").tu, ["abc:xyz"]);
        assert_eq!(tv("c:").tu, ["c:"]);
    }

    #[test]
    fn ket_hop() {
        let q = tv("bao cao ext:pdf size:>1mb date:nam_nay");
        let ngay = Some(luc(2026, 6, 1, 9));
        assert!(q.khop(&muc("Báo cáo năm.pdf", false, 2 * MB, ngay)));
        assert!(!q.khop(&muc("Báo cáo năm.pdf", false, 2 * KB, ngay)));
        assert!(!q.khop(&muc("Báo cáo năm.pdf", false, 2 * MB, Some(luc(2025, 6, 1, 9)))));
        assert!(!q.khop(&muc("Báo cáo năm.docx", false, 2 * MB, ngay)));
        assert_eq!(q.cau_ten().as_deref(), Some("bao cao"));
        // Chỉ có bộ lọc, không có từ: chỉ mục không dùng được.
        assert_eq!(tv("kind:anh size:lon").cau_ten(), None);
    }

    #[test]
    fn sua_cau_tu_bang_chon() {
        assert_eq!(dat_nhom("bao cao", NhomLoc::Loai, Some("anh")), "bao cao kind:anh");
        assert_eq!(dat_nhom("bao loai:ảnh cao", NhomLoc::Loai, Some("video")), "bao cao kind:video");
        assert_eq!(dat_nhom("bao kind:anh date:hom_nay", NhomLoc::Loai, None), "bao date:hom_nay");
        assert_eq!(dat_nhom("x size:>1mb size:<2mb", NhomLoc::Co, Some("lon")), "x size:lon");
        assert_eq!(dat_nhom("\"kind:anh\" y", NhomLoc::Loai, Some("nen")), "\"kind:anh\" y kind:nen");
        assert_eq!(dat_nhom("", NhomLoc::Ngay, Some("nam_nay")), "date:nam_nay");
        assert_eq!(nhom_dang_chon("bao kind:picture date:hôm_qua size:lon"), (2, 1, 4));
        assert_eq!(nhom_dang_chon("date:tuan_truoc size:>1mb"), (-1, -1, -1));
        assert_eq!(nhom_dang_chon("bao"), (-1, -1, -1));
    }
}
