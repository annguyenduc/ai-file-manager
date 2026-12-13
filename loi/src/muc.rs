//! One entry in a directory (file or subdirectory) and grouping by file extension.
//! Một mục trong thư mục (tệp hoặc thư mục con) và cách phân nhóm theo đuôi tệp.

use crate::ngon_ngu::tr;

/// Kind group for choosing the icon. The ordinal is used directly by the UI.
/// Nhóm loại để chọn biểu tượng. Số thứ tự được giao diện dùng trực tiếp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum NhomLoai {
    ThuMuc = 0,
    VanBan = 1,
    BangTinh = 2,
    Pdf = 3,
    Anh = 4,
    BanVe = 5,
    Khac = 6,
}

/// A listed entry. Keeps only raw data; display strings (date,
/// size) are formatted on demand so long lists waste no effort.
/// Một mục đã liệt kê. Chỉ giữ dữ liệu thô; chuỗi hiển thị (ngày, kích
/// thước) được định dạng khi cần để danh sách dài không tốn công vô ích.
#[derive(Debug, Clone)]
pub struct MucTep {
    /// Display name, exactly as on disk.
    /// Tên hiển thị, đúng như trên đĩa.
    pub ten: String,
    /// Folded name (lowercase, no diacritics) for filtering and sorting.
    /// Tên đã gập (chữ thường, không dấu) để lọc và sắp xếp.
    pub khoa: String,
    pub la_thu_muc: bool,
    /// Has the Windows hidden attribute.
    /// Có thuộc tính ẩn của Windows.
    pub an: bool,
    /// Raw Windows attributes (`FILE_ATTRIBUTE_*`); hand-built entries only have the hidden bit.
    /// Thuộc tính thô của Windows (`FILE_ATTRIBUTE_*`); mục dựng tay chỉ có bit ẩn.
    pub thuoc_tinh: u32,
    /// Size in bytes (0 for directories).
    /// Kích thước tính bằng byte (thư mục là 0).
    pub kich_thuoc: u64,
    /// Modification time, seconds since 1970 (UTC). `None` if it cannot be read.
    /// Thời điểm sửa đổi, giây tính từ 1970 (UTC). `None` nếu không đọc được.
    pub ngay_sua: Option<i64>,
    /// Creation time, seconds since 1970 (UTC) (the "Date created" column).
    /// Thời điểm tạo, giây tính từ 1970 (UTC) (cột "Ngày tạo").
    pub ngay_tao: Option<i64>,
    pub nhom: NhomLoai,
    /// Type name for display and sorting, e.g. "Văn bản Word".
    /// Tên loại để hiển thị và sắp xếp, ví dụ "Văn bản Word".
    pub loai: String,
    /// Extra data when the entry is not directly in the pane's open directory (search
    /// results in subdirectories, Home and This PC items). `None` for normal
    /// entries so long lists use no extra memory.
    /// Phần thêm khi mục không nằm ngay trong thư mục đang mở của ngăn (kết
    /// quả tìm ở thư mục con, mục của Trang chủ, Máy này). `None` với mục
    /// thường để danh sách dài không tốn thêm bộ nhớ.
    pub phu: Option<Box<PhuMuc>>,
    /// Windows property values read so far (only when the list is sorted or grouped by one).
    /// Giá trị thuộc tính Windows đã đọc (chỉ khi danh sách sắp xếp hoặc nhóm theo thuộc tính đó).
    pub them: Option<Box<ThemMuc>>,
}

/// Sortable form of a Windows property value.
/// Dạng so sánh được của một giá trị thuộc tính Windows.
#[derive(Debug, Clone, PartialEq)]
pub enum KhoaThem {
    So(f64),
    /// Seconds since 1970 (UTC).
    /// Giây tính từ 1970 (UTC).
    Ngay(i64),
    /// Folded text (lowercase, no diacritics).
    /// Chữ đã gập (chữ thường, không dấu).
    Chu(String),
}

impl KhoaThem {
    pub fn so_voi(&self, khac: &KhoaThem) -> std::cmp::Ordering {
        use KhoaThem::*;
        let bac = |k: &KhoaThem| match k {
            So(_) => 0,
            Ngay(_) => 1,
            Chu(_) => 2,
        };
        match (self, khac) {
            (So(a), So(b)) => a.total_cmp(b),
            (Ngay(a), Ngay(b)) => a.cmp(b),
            (Chu(a), Chu(b)) => crate::sap_xep::so_tu_nhien(a, b),
            _ => bac(self).cmp(&bac(khac)),
        }
    }
}

/// One Windows property value: how it sorts (`None` when the file has no value) and its text.
/// Một giá trị thuộc tính Windows: cách so sánh (`None` khi tệp không có) và chữ để hiện.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GiaTriThem {
    pub khoa: Option<KhoaThem>,
    pub chu: String,
}

/// Property values of an entry, by column id.
/// Các giá trị thuộc tính của một mục, theo mã cột.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThemMuc {
    pub gia_tri: Vec<(i32, GiaTriThem)>,
}

/// Extra info for an entry located outside the open directory.
/// Thông tin thêm của một mục nằm ở nơi khác thư mục đang mở.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PhuMuc {
    /// Full path. Empty: display-only entry (placeholder in screenshot mode), opening does nothing.
    /// Đường dẫn đầy đủ. Rỗng: mục chỉ để hiện (chỗ giữ của chế độ tự chụp), mở không làm gì.
    pub duong: std::path::PathBuf,
    /// "Location" column text: the containing directory, relative to the searched directory (or full).
    /// Chữ cột "Vị trí": thư mục chứa, tính từ thư mục đang tìm (hoặc đầy đủ).
    pub vi_tri: String,
    /// Section of a virtual page: Home 0 Quick access, 1 Recent; This PC 0 Folders, 1 Drives.
    /// Khối của trang ảo: Trang chủ 0 Truy cập nhanh, 1 Gần đây; Máy này 0 Thư mục, 1 Ổ đĩa.
    pub khoi: u8,
    /// Glyph replacing the Windows icon on virtual pages (per `BieuTuongLoiTat`); negative means none.
    /// Ký hiệu thay cho biểu tượng Windows ở trang ảo (theo `BieuTuongLoiTat`); âm là không có.
    pub ky_hieu: i8,
    /// Drive: fraction used (0..1), negative if not read; text "x GB free / y GB".
    /// Ổ đĩa: phần đã dùng (0..1), âm là không đọc; câu "x GB trống / y GB".
    pub da_dung: f32,
    pub mo_ta: String,
    /// Folder pinned to Quick access.
    /// Thư mục đã ghim vào Truy cập nhanh.
    pub ghim: bool,
}

impl MucTep {
    /// Selection key: the name for normal entries, the full path for entries located
    /// elsewhere (search results may have the same name in two subdirectories).
    /// Khoá giữ vùng chọn: tên với mục thường, đường dẫn đầy đủ với mục ở nơi
    /// khác (kết quả tìm có thể trùng tên ở hai thư mục con).
    pub fn khoa_chon(&self) -> std::borrow::Cow<'_, str> {
        match &self.phu {
            Some(p) => p.duong.to_string_lossy(),
            None => std::borrow::Cow::Borrowed(self.ten.as_str()),
        }
    }

    /// Attach the full path and the "Location" text.
    /// Gắn đường dẫn đầy đủ và chữ "Vị trí".
    pub fn voi_duong(mut self, duong: std::path::PathBuf, vi_tri: String) -> Self {
        self.phu = Some(Box::new(PhuMuc { duong, vi_tri, ky_hieu: -1, da_dung: -1.0, ..Default::default() }));
        self
    }
}

impl MucTep {
    /// Build an entry from raw data; computes the key, group and type name itself.
    /// Dựng một mục từ dữ liệu thô; tự tính khoá, nhóm và tên loại.
    pub fn moi(ten: String, la_thu_muc: bool, an: bool, kich_thuoc: u64, ngay_sua: Option<i64>) -> Self {
        let khoa = crate::bo_dau::gap(&ten);
        let (nhom, loai) = if la_thu_muc {
            (NhomLoai::ThuMuc, tr("File folder", "Thư mục").to_string())
        } else {
            phan_loai(&khoa)
        };
        MucTep {
            ten,
            khoa,
            la_thu_muc,
            an,
            thuoc_tinh: if an { THUOC_TINH_AN } else { 0 },
            kich_thuoc: if la_thu_muc { 0 } else { kich_thuoc },
            ngay_sua,
            ngay_tao: None,
            nhom,
            loai,
            phu: None,
            them: None,
        }
    }

    /// Value of property column `ma` (`None`: not read yet).
    /// Giá trị của cột thuộc tính `ma` (`None`: chưa đọc).
    pub fn gia_tri_them(&self, ma: i32) -> Option<&GiaTriThem> {
        self.them.as_ref()?.gia_tri.iter().find(|(m, _)| *m == ma).map(|(_, g)| g)
    }

    pub fn dat_gia_tri_them(&mut self, gia_tri: Vec<(i32, GiaTriThem)>) {
        self.them = Some(Box::new(ThemMuc { gia_tri }));
    }
}

pub const THUOC_TINH_CHI_DOC: u32 = 0x1;
pub const THUOC_TINH_AN: u32 = 0x2;
pub const THUOC_TINH_HE_THONG: u32 = 0x4;
pub const THUOC_TINH_LUU_TRU: u32 = 0x20;
pub const THUOC_TINH_NEN: u32 = 0x800;
pub const THUOC_TINH_MA_HOA: u32 = 0x4000;

impl MucTep {
    /// Protected system file (hidden + system): File Explorer hides it even with
    /// "Hidden items" on (the default option "Hide protected operating system files").
    /// Tệp hệ thống được bảo vệ (ẩn + hệ thống): File Explorer giấu cả khi bật
    /// "Mục ẩn" (tuỳ chọn mặc định "Hide protected operating system files").
    pub fn la_he_thong_an(&self) -> bool {
        self.an && self.thuoc_tinh & THUOC_TINH_HE_THONG != 0
    }

    /// "Attributes" column text like File Explorer: R read-only, H hidden, S system,
    /// A archive, C compressed, E encrypted ("HSA", "RA"...).
    /// Chữ cột "Thuộc tính" như File Explorer: R chỉ đọc, H ẩn, S hệ thống,
    /// A lưu trữ, C nén, E mã hoá ("HSA", "RA"...).
    pub fn chu_thuoc_tinh(&self) -> String {
        [
            (THUOC_TINH_CHI_DOC, 'R'),
            (THUOC_TINH_AN, 'H'),
            (THUOC_TINH_HE_THONG, 'S'),
            (THUOC_TINH_LUU_TRU, 'A'),
            (THUOC_TINH_NEN, 'C'),
            (THUOC_TINH_MA_HOA, 'E'),
        ]
        .iter()
        .filter(|(bit, _)| self.thuoc_tinh & bit != 0)
        .map(|(_, c)| *c)
        .collect()
    }
}

/// Name to show when "File name extensions" is off: drop the extension of files whose type Windows knows
/// (`biet(lowercase extension)`), like "Hide extensions for known file types". Directories,
/// extension-only names (".gitignore") and names without an extension stay as is. Renaming still
/// edits the full name (`MucTep::ten`), so the extension is never lost.
/// Tên để hiện khi tắt "Đuôi tên tệp": bỏ đuôi của tệp có loại Windows biết
/// (`biet(đuôi thường)`), như "Hide extensions for known file types". Thư mục,
/// tên chỉ có đuôi (".gitignore"), tên không có đuôi giữ nguyên. Đổi tên vẫn
/// sửa trên tên đầy đủ (`MucTep::ten`), nên đuôi không bao giờ mất.
pub fn ten_hien<'a>(ten: &'a str, la_thu_muc: bool, hien_duoi: bool, biet: impl Fn(&str) -> bool) -> &'a str {
    if hien_duoi || la_thu_muc {
        return ten;
    }
    match ten.rfind('.') {
        Some(vt) if vt > 0 && vt + 1 < ten.len() && biet(&ten[vt + 1..].to_lowercase()) => &ten[..vt],
        _ => ten,
    }
}

/// Get the file extension (without the dot) from the folded name. A name starting with a
/// dot and containing no other dot (".gitignore") counts as having no extension.
/// Lấy đuôi tệp (không kèm dấu chấm) từ tên đã gập. Tên bắt đầu bằng dấu
/// chấm mà không có dấu chấm nào khác (".gitignore") coi như không có đuôi.
fn duoi_tep(khoa: &str) -> &str {
    match khoa.rfind('.') {
        Some(vi_tri) if vi_tri > 0 && vi_tri + 1 < khoa.len() => &khoa[vi_tri + 1..],
        _ => "",
    }
}

/// Group and name the type by file extension.
/// Phân nhóm và đặt tên loại theo đuôi tệp.
pub fn phan_loai(khoa: &str) -> (NhomLoai, String) {
    let duoi = duoi_tep(khoa);
    let (nhom, ten) = match duoi {
        "doc" | "docx" | "docm" | "rtf" | "odt" => (NhomLoai::VanBan, tr("Word document", "Văn bản Word")),
        "txt" | "log" => (NhomLoai::VanBan, tr("Text document", "Văn bản thuần")),
        "md" => (NhomLoai::VanBan, tr("Markdown document", "Văn bản Markdown")),
        "xls" | "xlsx" | "xlsm" | "ods" => (NhomLoai::BangTinh, tr("Excel worksheet", "Bảng tính Excel")),
        "csv" => (NhomLoai::BangTinh, tr("CSV file", "Bảng CSV")),
        "pdf" => (NhomLoai::Pdf, tr("PDF document", "Tài liệu PDF")),
        "jpg" | "jpeg" => (NhomLoai::Anh, tr("JPEG image", "Ảnh JPEG")),
        "png" => (NhomLoai::Anh, tr("PNG image", "Ảnh PNG")),
        "gif" => (NhomLoai::Anh, tr("GIF image", "Ảnh GIF")),
        "bmp" => (NhomLoai::Anh, tr("BMP image", "Ảnh BMP")),
        "webp" => (NhomLoai::Anh, tr("WebP image", "Ảnh WebP")),
        "tif" | "tiff" => (NhomLoai::Anh, tr("TIFF image", "Ảnh TIFF")),
        "svg" => (NhomLoai::Anh, tr("SVG image", "Ảnh SVG")),
        "heic" => (NhomLoai::Anh, tr("HEIC image", "Ảnh HEIC")),
        "dwg" => (NhomLoai::BanVe, tr("AutoCAD drawing", "Bản vẽ AutoCAD")),
        "dxf" => (NhomLoai::BanVe, tr("DXF drawing", "Bản vẽ DXF")),
        "dgn" => (NhomLoai::BanVe, tr("DGN drawing", "Bản vẽ DGN")),
        "rvt" => (NhomLoai::BanVe, tr("Revit model", "Mô hình Revit")),
        "skp" => (NhomLoai::BanVe, tr("SketchUp model", "Mô hình SketchUp")),
        "ppt" | "pptx" => (NhomLoai::Khac, tr("PowerPoint presentation", "Trình chiếu PowerPoint")),
        "zip" | "rar" | "7z" => (NhomLoai::Khac, tr("Compressed file", "Tệp nén")),
        "exe" => (NhomLoai::Khac, tr("Application", "Ứng dụng")),
        "dll" => (NhomLoai::Khac, tr("DLL library", "Thư viện DLL")),
        "lnk" => (NhomLoai::Khac, tr("Shortcut", "Lối tắt")),
        "mp4" | "mov" | "mkv" | "avi" => (NhomLoai::Khac, "Video"),
        "mp3" | "wav" | "flac" => (NhomLoai::Khac, tr("Audio", "Âm thanh")),
        "" => (NhomLoai::Khac, tr("File", "Tệp")),
        _ => {
            let duoi = duoi.to_uppercase();
            return (NhomLoai::Khac, crate::trf!("{duoi} File", "Tệp {duoi}"));
        }
    };
    (nhom, ten.to_string())
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn phan_loai_theo_duoi() {
        crate::ngon_ngu::dat(crate::ngon_ngu::NgonNgu::Vi);
        assert_eq!(MucTep::moi("Báo cáo.DOCX".into(), false, false, 1, None).nhom, NhomLoai::VanBan);
        assert_eq!(MucTep::moi("a.xlsx".into(), false, false, 1, None).loai, "Bảng tính Excel");
        assert_eq!(MucTep::moi("a.pdf".into(), false, false, 1, None).nhom, NhomLoai::Pdf);
        assert_eq!(MucTep::moi("IMG_1.JPG".into(), false, false, 1, None).nhom, NhomLoai::Anh);
        assert_eq!(MucTep::moi("Mặt bằng.dwg".into(), false, false, 1, None).nhom, NhomLoai::BanVe);
        assert_eq!(MucTep::moi("x.abc".into(), false, false, 1, None).loai, "Tệp ABC");
        assert_eq!(MucTep::moi("README".into(), false, false, 1, None).loai, "Tệp");
        assert_eq!(MucTep::moi(".gitignore".into(), false, false, 1, None).loai, "Tệp");
        // English type names (this thread only).
        // Tên loại tiếng Anh (chỉ luồng này).
        crate::ngon_ngu::dat_cho_luong(Some(crate::ngon_ngu::NgonNgu::En));
        assert_eq!(MucTep::moi("a.xlsx".into(), false, false, 1, None).loai, "Excel worksheet");
        assert_eq!(MucTep::moi("x.abc".into(), false, false, 1, None).loai, "ABC File");
        assert_eq!(MucTep::moi("d".into(), true, false, 1, None).loai, "File folder");
        crate::ngon_ngu::dat_cho_luong(None);
    }

    #[test]
    fn an_duoi_ten_va_doi_ten_giu_ten_day_du() {
        let biet = |d: &str| matches!(d, "docx" | "txt" | "tar");
        assert_eq!(ten_hien("Báo cáo.DOCX", false, false, biet), "Báo cáo");
        assert_eq!(ten_hien("Báo cáo.docx", false, true, biet), "Báo cáo.docx");
        // Unknown types, directories, extension-only names, names without extension: unchanged.
        // Loại lạ, thư mục, tên chỉ có đuôi, tên không đuôi: giữ nguyên.
        assert_eq!(ten_hien("a.xyz", false, false, biet), "a.xyz");
        assert_eq!(ten_hien("Dự án.txt", true, false, biet), "Dự án.txt");
        assert_eq!(ten_hien(".txt", false, false, biet), ".txt");
        assert_eq!(ten_hien("README", false, false, biet), "README");
        assert_eq!(ten_hien("goi.tar.tar", false, false, biet), "goi.tar");
        // Renaming starts from the entry's full name (not the displayed name): the extension stays intact.
        // Đổi tên đi từ tên đầy đủ của mục (không phải tên đang hiện): đuôi còn nguyên.
        let m = MucTep::moi("Báo cáo.docx".into(), false, false, 1, None);
        assert_eq!(ten_hien(&m.ten, false, false, biet), "Báo cáo");
        assert_eq!(m.ten, "Báo cáo.docx");
    }

    #[test]
    fn thuoc_tinh_va_tep_he_thong() {
        let mut m = MucTep::moi("pagefile.sys".into(), false, true, 1, None);
        assert_eq!(m.chu_thuoc_tinh(), "H");
        assert!(!m.la_he_thong_an());
        m.thuoc_tinh |= THUOC_TINH_HE_THONG | THUOC_TINH_LUU_TRU;
        assert_eq!(m.chu_thuoc_tinh(), "HSA");
        assert!(m.la_he_thong_an());
    }

    #[test]
    fn thu_muc_khong_xet_duoi() {
        crate::ngon_ngu::dat(crate::ngon_ngu::NgonNgu::Vi);
        let m = MucTep::moi("Tài liệu.pdf".into(), true, false, 99, None);
        assert_eq!(m.nhom, NhomLoai::ThuMuc);
        assert_eq!(m.loai, "Thư mục");
        assert_eq!(m.kich_thuoc, 0);
    }
}
