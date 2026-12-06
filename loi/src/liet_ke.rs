//! List a directory. Read-only, changes nothing on disk.
//! Liệt kê một thư mục. Chỉ đọc, không đổi gì trên đĩa.
//!
//! `thuc_hien` is a pure function (takes a request, returns a result) so the UI can run it
//! on a background thread and bring the result back to the UI thread.
//! `thuc_hien` là hàm thuần (nhận yêu cầu, trả kết quả) để giao diện chạy nó
//! ở luồng nền rồi đưa kết quả về luồng giao diện.

use crate::muc::MucTep;
use crate::ngon_ngu::tr;
use crate::sap_xep::{sap_xep, SapXep};
use std::fmt;
use std::io::ErrorKind;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Instant, UNIX_EPOCH};

const THUOC_TINH_AN: u32 = 0x2;
const THUOC_TINH_THU_MUC: u32 = 0x10;

/// Why a directory could not be opened, with a Vietnamese message to show in the pane.
/// Lý do không mở được thư mục, có câu báo tiếng Việt để hiện trong ngăn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoiLietKe {
    KhongTonTai,
    BiChanQuyen,
    KhongPhaiThuMuc,
    Khac(String),
}

impl fmt::Display for LoiLietKe {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoiLietKe::KhongTonTai => f.write_str(tr("This folder can't be found.", "Không tìm thấy thư mục này.")),
            LoiLietKe::BiChanQuyen => f.write_str(tr("You don't have permission to open this folder.", "Không có quyền mở thư mục này.")),
            LoiLietKe::KhongPhaiThuMuc => f.write_str(tr("This path isn't a folder.", "Đường dẫn này không phải thư mục.")),
            LoiLietKe::Khac(chi_tiet) => f.write_str(&crate::trf!("Couldn't open the folder: {chi_tiet}", "Không mở được thư mục: {chi_tiet}")),
        }
    }
}

impl From<std::io::Error> for LoiLietKe {
    fn from(loi: std::io::Error) -> Self {
        match loi.kind() {
            ErrorKind::NotFound => LoiLietKe::KhongTonTai,
            ErrorKind::PermissionDenied => LoiLietKe::BiChanQuyen,
            ErrorKind::NotADirectory => LoiLietKe::KhongPhaiThuMuc,
            _ => LoiLietKe::Khac(loi.to_string()),
        }
    }
}

/// List the direct entries of `thu_muc`, unsorted. An entry that fails to read
/// is skipped rather than failing the whole listing.
/// Liệt kê các mục trực tiếp trong `thu_muc`, chưa sắp xếp. Mục nào đọc lỗi
/// thì bỏ qua mục đó chứ không hỏng cả lần liệt kê.
pub fn liet_ke(thu_muc: &Path) -> Result<Vec<MucTep>, LoiLietKe> {
    let doc = std::fs::read_dir(thu_muc)?;
    let mut ket_qua = Vec::new();
    for muc in doc.flatten() {
        let ten = muc.file_name().to_string_lossy().into_owned();
        // On Windows the metadata comes with the directory enumeration results,
        // so this line costs no extra system call.
        // Trên Windows, siêu dữ liệu đi kèm sẵn trong kết quả duyệt thư mục
        // nên dòng này không tốn thêm lần gọi hệ thống nào.
        let Ok(thong_tin) = muc.metadata() else { continue };
        let thuoc_tinh = thong_tin.file_attributes();
        let giay = |t: std::io::Result<std::time::SystemTime>| t.ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64);
        let mut m = MucTep::moi(
            ten,
            thuoc_tinh & THUOC_TINH_THU_MUC != 0,
            thuoc_tinh & THUOC_TINH_AN != 0,
            thong_tin.len(),
            giay(thong_tin.modified()),
        );
        m.thuoc_tinh = thuoc_tinh;
        m.ngay_tao = giay(thong_tin.created());
        ket_qua.push(m);
    }
    Ok(ket_qua)
}

/// Listing request issued by a pane. `ma_ngan` and `the_he` help match the
/// right result and drop late results of an earlier navigation.
/// Yêu cầu liệt kê do một ngăn phát ra. `ma_ngan` và `the_he` giúp nhận
/// đúng kết quả, bỏ kết quả đến muộn của lần điều hướng cũ.
#[derive(Debug, Clone)]
pub struct YeuCauLietKe {
    pub ma_ngan: u64,
    pub the_he: u64,
    pub duong_dan: PathBuf,
    pub sap_xep: SapXep,
    /// Some: instead of listing, search by name in `duong_dan` and all its
    /// subdirectories (search box in "Folder" mode); results arrive in batches as [`LoTim`].
    /// Có: không liệt kê mà tìm theo tên trong `duong_dan` và mọi thư mục
    /// con (ô tìm ở chế độ "Thư mục"); kết quả về từng đợt bằng [`LoTim`].
    pub tim: Option<YeuCauTim>,
}

/// Search by name in the pane's directory and all its subdirectories.
/// Tìm theo tên trong thư mục của ngăn và mọi thư mục con.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YeuCauTim {
    pub truy_van: String,
    /// Entries directly in the directory are already shown (filtered from the current list), so the search
    /// source only needs to return deeper entries.
    /// Mục ngay trong thư mục đã hiện sẵn (lọc từ danh sách đang có), nguồn
    /// tìm chỉ cần trả các mục nằm sâu hơn.
    pub bo_cap_dau: bool,
    /// Whether to descend into and return hidden entries (per the pane's show-hidden setting).
    /// Có đi vào và trả mục ẩn không (theo cài đặt hiện mục ẩn của ngăn).
    pub hien_an: bool,
}

/// One batch of search results sent to the pane (the last batch has `xong`).
/// Một đợt kết quả tìm gửi về ngăn (đợt cuối có `xong`).
#[derive(Debug, Default)]
pub struct LoTim {
    pub ma_ngan: u64,
    pub the_he: u64,
    /// New entries of this batch, with full paths and the "Location" text attached.
    /// Mục mới của đợt này, đã gắn đường dẫn đầy đủ và chữ "Vị trí".
    pub muc: Vec<MucTep>,
    /// Total matches seen so far (including those not sent because of the cap).
    /// Tổng số mục khớp đã thấy tới lúc này (kể cả phần không gửi vì quá trần).
    pub tong_so: usize,
    pub xong: bool,
    /// Source used (shown in the status bar): "chỉ mục nhanh", "chỉ mục", "duyệt thư mục".
    /// Nguồn đã dùng (để hiện ở thanh trạng thái): "chỉ mục nhanh", "chỉ mục", "duyệt thư mục".
    pub nguon: &'static str,
}

/// Result returned to the UI thread.
/// Kết quả trả về luồng giao diện.
#[derive(Debug)]
pub struct KetQuaLietKe {
    pub ma_ngan: u64,
    pub the_he: u64,
    pub ket_qua: Result<Vec<MucTep>, LoiLietKe>,
    /// Listing plus sorting time, in milliseconds.
    /// Thời gian liệt kê cộng sắp xếp, mili giây.
    pub ms: f64,
}

/// List, then sort as requested, with timing. Safe to call on a background thread.
/// Liệt kê rồi sắp xếp theo yêu cầu, có đo thời gian. An toàn để gọi ở luồng nền.
pub fn thuc_hien(yeu_cau: &YeuCauLietKe) -> KetQuaLietKe {
    let bat_dau = Instant::now();
    let ket_qua = liet_ke(&yeu_cau.duong_dan).map(|mut muc| {
        sap_xep(&mut muc, yeu_cau.sap_xep);
        muc
    });
    KetQuaLietKe {
        ma_ngan: yeu_cau.ma_ngan,
        the_he: yeu_cau.the_he,
        ket_qua,
        ms: bat_dau.elapsed().as_secs_f64() * 1000.0,
    }
}

#[cfg(test)]
pub(crate) mod kiem_thu {
    use super::*;
    use std::fs;

    /// Create a private temporary directory for each test, inside
    /// `ung_dung\thu_nghiem\tam_kiem_thu\` (touching nothing else on the
    /// machine), deleted automatically when done.
    /// Tạo một thư mục tạm riêng cho từng bài kiểm thử, nằm trong
    /// `ung_dung\thu_nghiem\tam_kiem_thu\` (không đụng chỗ nào khác trên
    /// máy), tự xoá khi xong.
    pub(crate) struct ThuMucTam(pub PathBuf);

    impl ThuMucTam {
        pub(crate) fn moi(ten: &str) -> Self {
            let duong = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join("thu_nghiem")
                .join("tam_kiem_thu")
                .join(format!("{}_{}", std::process::id(), ten));
            let _ = fs::remove_dir_all(&duong);
            fs::create_dir_all(&duong).unwrap();
            ThuMucTam(duong)
        }
    }

    impl Drop for ThuMucTam {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn liet_ke_tep_va_thu_muc() {
        let tam = ThuMucTam::moi("liet_ke");
        fs::create_dir(tam.0.join("01_Hợp đồng")).unwrap();
        fs::write(tam.0.join("Báo cáo.docx"), b"12345").unwrap();
        fs::write(tam.0.join("rong.txt"), b"").unwrap();

        let mut muc = liet_ke(&tam.0).unwrap();
        sap_xep(&mut muc, SapXep::default());
        assert_eq!(muc.len(), 3);
        assert!(muc[0].la_thu_muc && muc[0].ten == "01_Hợp đồng");
        assert_eq!((muc[1].ten.as_str(), muc[1].kich_thuoc), ("Báo cáo.docx", 5));
        assert!(muc[1].ngay_sua.is_some());
        assert!(muc[1].ngay_tao.is_some());
        assert!(muc[0].thuoc_tinh & 0x10 != 0, "giữ thuộc tính thô");
        assert_eq!(muc[2].kich_thuoc, 0);
    }

    #[test]
    fn thu_muc_khong_ton_tai_bao_loi_em() {
        crate::ngon_ngu::dat(crate::ngon_ngu::NgonNgu::Vi);
        let tam = ThuMucTam::moi("khong_co");
        let loi = liet_ke(&tam.0.join("không có thật")).unwrap_err();
        assert_eq!(loi, LoiLietKe::KhongTonTai);
        assert!(loi.to_string().contains("Không tìm thấy"));
    }

    #[test]
    fn duong_dan_la_tep_bao_loi_em() {
        let tam = ThuMucTam::moi("la_tep");
        let tep = tam.0.join("a.txt");
        fs::write(&tep, b"x").unwrap();
        assert!(liet_ke(&tep).is_err());
    }

    #[test]
    fn thuc_hien_giu_ma_va_do_thoi_gian() {
        let tam = ThuMucTam::moi("thuc_hien");
        fs::write(tam.0.join("b.txt"), b"").unwrap();
        fs::write(tam.0.join("a.txt"), b"").unwrap();
        let kq = thuc_hien(&YeuCauLietKe { ma_ngan: 7, the_he: 3, duong_dan: tam.0.clone(), sap_xep: SapXep::default(), tim: None });
        assert_eq!((kq.ma_ngan, kq.the_he), (7, 3));
        assert!(kq.ms >= 0.0);
        let muc = kq.ket_qua.unwrap();
        assert_eq!(muc[0].ten, "a.txt");
    }
}
