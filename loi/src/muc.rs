//! Một mục trong thư mục (tệp hoặc thư mục con) và cách phân nhóm theo đuôi tệp.

use crate::ngon_ngu::tr;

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

/// Một mục đã liệt kê. Chỉ giữ dữ liệu thô; chuỗi hiển thị (ngày, kích
/// thước) được định dạng khi cần để danh sách dài không tốn công vô ích.
#[derive(Debug, Clone)]
pub struct MucTep {
    /// Tên hiển thị, đúng như trên đĩa.
    pub ten: String,
    /// Tên đã gập (chữ thường, không dấu) để lọc và sắp xếp.
    pub khoa: String,
    pub la_thu_muc: bool,
    /// Có thuộc tính ẩn của Windows.
    pub an: bool,
    /// Thuộc tính thô của Windows (`FILE_ATTRIBUTE_*`); mục dựng tay chỉ có bit ẩn.
    pub thuoc_tinh: u32,
    /// Kích thước tính bằng byte (thư mục là 0).
    pub kich_thuoc: u64,
    /// Thời điểm sửa đổi, giây tính từ 1970 (UTC). `None` nếu không đọc được.
    pub ngay_sua: Option<i64>,
    /// Thời điểm tạo, giây tính từ 1970 (UTC) (cột "Ngày tạo").
    pub ngay_tao: Option<i64>,
    pub nhom: NhomLoai,
    /// Tên loại để hiển thị và sắp xếp, ví dụ "Văn bản Word".
    pub loai: String,
    /// Phần thêm khi mục không nằm ngay trong thư mục đang mở của ngăn (kết
    /// quả tìm ở thư mục con, mục của Trang chủ, Máy này). `None` với mục
    /// thường để danh sách dài không tốn thêm bộ nhớ.
    pub phu: Option<Box<PhuMuc>>,
}

/// Thông tin thêm của một mục nằm ở nơi khác thư mục đang mở.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PhuMuc {
    /// Đường dẫn đầy đủ. Rỗng: mục chỉ để hiện (chỗ giữ của chế độ tự chụp), mở không làm gì.
    pub duong: std::path::PathBuf,
    /// Chữ cột "Vị trí": thư mục chứa, tính từ thư mục đang tìm (hoặc đầy đủ).
    pub vi_tri: String,
    /// Khối của trang ảo: Trang chủ 0 Truy cập nhanh, 1 Gần đây; Máy này 0 Thư mục, 1 Ổ đĩa.
    pub khoi: u8,
    /// Ký hiệu thay cho biểu tượng Windows ở trang ảo (theo `BieuTuongLoiTat`); âm là không có.
    pub ky_hieu: i8,
    /// Ổ đĩa: phần đã dùng (0..1), âm là không đọc; câu "x GB trống / y GB".
    pub da_dung: f32,
    pub mo_ta: String,
    /// Thư mục đã ghim vào Truy cập nhanh.
    pub ghim: bool,
}

impl MucTep {
    /// Khoá giữ vùng chọn: tên với mục thường, đường dẫn đầy đủ với mục ở nơi
    /// khác (kết quả tìm có thể trùng tên ở hai thư mục con).
    pub fn khoa_chon(&self) -> std::borrow::Cow<'_, str> {
        match &self.phu {
            Some(p) => p.duong.to_string_lossy(),
            None => std::borrow::Cow::Borrowed(self.ten.as_str()),
        }
    }

    /// Gắn đường dẫn đầy đủ và chữ "Vị trí".
    pub fn voi_duong(mut self, duong: std::path::PathBuf, vi_tri: String) -> Self {
        self.phu = Some(Box::new(PhuMuc { duong, vi_tri, ky_hieu: -1, da_dung: -1.0, ..Default::default() }));
        self
    }
}

impl MucTep {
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
        }
    }
}

pub const THUOC_TINH_CHI_DOC: u32 = 0x1;
pub const THUOC_TINH_AN: u32 = 0x2;
pub const THUOC_TINH_HE_THONG: u32 = 0x4;
pub const THUOC_TINH_LUU_TRU: u32 = 0x20;
pub const THUOC_TINH_NEN: u32 = 0x800;
pub const THUOC_TINH_MA_HOA: u32 = 0x4000;

impl MucTep {
    /// Tệp hệ thống được bảo vệ (ẩn + hệ thống): File Explorer giấu cả khi bật
    /// "Mục ẩn" (tuỳ chọn mặc định "Hide protected operating system files").
    pub fn la_he_thong_an(&self) -> bool {
        self.an && self.thuoc_tinh & THUOC_TINH_HE_THONG != 0
    }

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

/// Lấy đuôi tệp (không kèm dấu chấm) từ tên đã gập. Tên bắt đầu bằng dấu
/// chấm mà không có dấu chấm nào khác (".gitignore") coi như không có đuôi.
fn duoi_tep(khoa: &str) -> &str {
    match khoa.rfind('.') {
        Some(vi_tri) if vi_tri > 0 && vi_tri + 1 < khoa.len() => &khoa[vi_tri + 1..],
        _ => "",
    }
}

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
        // Loại lạ, thư mục, tên chỉ có đuôi, tên không đuôi: giữ nguyên.
        assert_eq!(ten_hien("a.xyz", false, false, biet), "a.xyz");
        assert_eq!(ten_hien("Dự án.txt", true, false, biet), "Dự án.txt");
        assert_eq!(ten_hien(".txt", false, false, biet), ".txt");
        assert_eq!(ten_hien("README", false, false, biet), "README");
        assert_eq!(ten_hien("goi.tar.tar", false, false, biet), "goi.tar");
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
