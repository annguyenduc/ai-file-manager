//! Data model of the file list for Slint.
//!
//! The model copies no data: it reads straight from the core's state and only
//! formats strings (date, size) for the rows Slint asks for. ListView
//! only asks for visible rows, so folders with thousands of items stay light.
//! Mô hình dữ liệu của danh sách tệp cho Slint.
//!
//! Mô hình không chép dữ liệu: nó đọc thẳng từ trạng thái của lõi và chỉ
//! định dạng chuỗi (ngày, kích thước) cho hàng nào Slint hỏi tới. ListView
//! chỉ hỏi các hàng đang trong tầm nhìn, nên thư mục vài nghìn mục vẫn nhẹ.

use crate::{bieu_tuong_tep, hinh_xem, xem_gd, HangTep};
use loi::dinh_dang;
use loi::TrangThai;
use slint::{Model, ModelNotify, ModelRc, ModelTracker, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

pub struct MoHinhNgan {
    trang_thai: Rc<RefCell<TrangThai>>,
    /// 0 is the left pane, 1 the right pane of the current tab.
    /// 0 là ngăn trái, 1 là ngăn phải của tab đang hiện.
    so_ngan: usize,
    bao: ModelNotify,
}

impl MoHinhNgan {
    pub fn moi(trang_thai: Rc<RefCell<TrangThai>>, so_ngan: usize) -> Self {
        MoHinhNgan { trang_thai, so_ngan, bao: ModelNotify::default() }
    }

    /// Tells Slint the whole list changed (another folder, re-sorted,
    /// filtered, tab switched).
    /// Báo cho Slint biết toàn bộ danh sách đã đổi (sang thư mục khác, sắp
    /// xếp lại, lọc, đổi tab).
    pub fn dat_lai(&self) {
        self.bao.reset();
    }

    /// Reports that one row changed (entered or left the selection).
    /// Báo một hàng đã đổi (vào hoặc ra khỏi vùng chọn).
    pub fn bao_hang(&self, hang: usize) {
        self.bao.row_changed(hang);
    }
}

impl Model for MoHinhNgan {
    type Data = HangTep;

    fn row_count(&self) -> usize {
        self.trang_thai.borrow().tab_hien().ngan[self.so_ngan].so_hien()
    }

    fn row_data(&self, hang: usize) -> Option<HangTep> {
        let trang_thai = self.trang_thai.borrow();
        let ngan = &trang_thai.tab_hien().ngan[self.so_ngan];
        let muc = ngan.muc_hien(hang)?;
        // "Large icons", "Medium icons" views: the cache's 96 image if present, otherwise
        // the large Windows icon. "Tiles" view: the same (thumbnail like File Explorer). Row views, List,
        // Small icons: do not touch the cache.
        // Kiểu "Hình lớn", "Biểu tượng vừa": hình 96 của kho nếu đã có, không thì
        // biểu tượng lớn của Windows. Kiểu "Ô": biểu tượng lớn. Kiểu hàng, Danh
        // sách, Biểu tượng nhỏ: không đụng tới kho.
        let kieu = ngan.kieu_xem();
        let kieu_lon = loi::xem::co_hinh(kieu);
        let co_lon = kieu_lon;
        // The "Large icons" and "Extra large icons" grids draw icons as big as their thumbnails.
        // Lưới "Biểu tượng lớn" và "Biểu tượng rất lớn" vẽ biểu tượng to bằng hình thu nhỏ.
        let co_bt = match kieu {
            loi::xem::kieu::LON => bieu_tuong_tep::Co::Luoi,
            loi::xem::kieu::RAT_LON => bieu_tuong_tep::Co::LuoiRatLon,
            _ => bieu_tuong_tep::Co::Lon,
        };
        // Search results can be thousands: images are asked for only for the rows drawn (here).
        // Kết quả tìm có thể hàng nghìn: chỉ xin hình cho các hàng đang được vẽ (chính là ở đây).
        if co_lon && ngan.dang_o_tim() && hinh_xem::luoi() && !hinh_xem::chi_bieu_tuong() {
            hinh_xem::can_hinh(&ngan.thu_muc_cua(muc), muc);
        }
        let (hinh, co_hinh) = if co_lon && hinh_xem::luoi() && !hinh_xem::chi_bieu_tuong() {
            match hinh_xem::hinh_nho(&ngan.thu_muc_cua(muc), muc) {
                Some(hinh) => (hinh, true),
                None => (bieu_tuong_tep::trong_ngan(ngan, muc, co_bt), false),
            }
        } else if (muc.phu.is_some() && ngan.vi_tri_ao().is_some()) || kieu_lon {
            // Home and This PC tiles: large Windows icon.
            // Ô của Trang chủ, Máy này: biểu tượng lớn của Windows.
            (bieu_tuong_tep::trong_ngan(ngan, muc, co_bt), false)
        } else {
            (Default::default(), false)
        };
        // Folder tile with its first picture in front (icon views of a real folder, like File Explorer 11).
        // Ô thư mục có ảnh đầu tiên phía trước (kiểu biểu tượng của thư mục thật, như File Explorer 11).
        let hinh_con = (co_lon && muc.la_thu_muc && hinh_xem::luoi() && !hinh_xem::chi_bieu_tuong() && ngan.vi_tri_ao().is_none())
            .then(|| crate::dai_dien::da_co(&ngan.thu_muc_cua(muc), muc))
            .flatten()
            .and_then(|(p, _, _)| hinh_xem::hinh_cua(&p));
        let phu = muc.phu.as_deref();
        let goc = co_hinh && bt_goc(muc);
        Some(HangTep {
            ten: loi::muc::ten_hien(&muc.ten, muc.la_thu_muc, xem_gd::hien_duoi(), xem_gd::duoi_biet).into(),
            ngay: dinh_dang::ngay_sua_muc(muc).into(),
            loai: muc.loai.as_str().into(),
            kich_thuoc: dinh_dang::kich_thuoc_muc(muc).into(),
            bieu_tuong: bieu_tuong_tep::trong_ngan(ngan, muc, false),
            hinh,
            co_hinh,
            vi_tri: phu.map(|p| p.vi_tri.as_str()).unwrap_or_default().into(),
            chon: ngan.dang_chon(hang),
            khoi: phu.map_or(0, |p| p.khoi as i32),
            ky_hieu: phu.map_or(-1, |p| p.ky_hieu as i32),
            da_dung: phu.map_or(-1.0, |p| p.da_dung),
            mo_ta: phu.map(|p| p.mo_ta.as_str()).unwrap_or_default().into(),
            ghim: phu.is_some_and(|p| p.ghim),
            an: muc.an,
            ngay_tao: muc
                .ngay_tao
                .and_then(loi::he_thong::gio_dia_phuong)
                .map(|(nam, thang, ngay, gio, phut)| dinh_dang::ngay_gio(nam, thang, ngay, gio, phut))
                .unwrap_or_default()
                .into(),
            thuoc_tinh: muc.chu_thuoc_tinh().into(),
            // A document thumbnail borrows `hinh_con` for the file type icon in its corner.
            // Hình thu nhỏ của tài liệu mượn `hinh_con` cho biểu tượng loại tệp ở góc.
            hinh_con: if goc { bieu_tuong_tep::trong_ngan(ngan, muc, true) } else { hinh_con.clone().unwrap_or_default() },
            co_hinh_con: hinh_con.is_some(),
            mau_ten: mau_ten(muc),
            bt_goc: goc,
            // Windows property columns: only in Details with such a column on, for files of real folders.
            // Cột thuộc tính Windows: chỉ ở kiểu Chi tiết có bật cột đó, cho tệp của thư mục thật.
            shell: if kieu == loi::xem::kieu::CHI_TIET && (ngan.vi_tri_ao().is_none() || phu.is_some()) {
                chu_cot_shell(crate::cot_shell::cua(&ngan.thu_muc_cua(muc), muc, &xem_gd::cot_shell_bat()))
            } else {
                ModelRc::default()
            },
        })
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.bao
    }
}

/// Texts of the Windows property columns, each at its column id − 7 (what the row draws from).
/// Chữ của các cột thuộc tính Windows, mỗi cột ở vị trí mã cột − 7 (hàng lấy từ đây để vẽ).
fn chu_cot_shell(gia_tri: crate::cot_shell::GiaTri) -> ModelRc<SharedString> {
    let Some(cuoi) = gia_tri.iter().map(|(ma, _)| ma - crate::cot_shell::MA_DAU).max() else { return ModelRc::default() };
    let mut chu = vec![SharedString::new(); cuoi.max(0) as usize + 1];
    for (ma, g) in gia_tri {
        if let Some(o) = usize::try_from(ma - crate::cot_shell::MA_DAU).ok().and_then(|i| chu.get_mut(i)) {
            *o = g.chu.into();
        }
    }
    ModelRc::new(VecModel::from(chu))
}

/// Name color of an entry (Folder Options ▸ Show encrypted or compressed NTFS files in color):
/// 0 normal, 1 compressed, 2 encrypted.
/// Màu tên của một mục (Folder Options ▸ Tô màu tệp NTFS nén hoặc mã hoá): 0 thường, 1 nén, 2 mã hoá.
fn mau_ten(muc: &loi::MucTep) -> i32 {
    use crate::tuy_chon::{bat, TuyChon};
    if muc.thuoc_tinh & (loi::muc::THUOC_TINH_NEN | loi::muc::THUOC_TINH_MA_HOA) == 0 || !bat(TuyChon::MauNenMaHoa) {
        0
    } else if muc.thuoc_tinh & loi::muc::THUOC_TINH_MA_HOA != 0 {
        2
    } else {
        1
    }
}

/// Whether a thumbnail of this entry carries the file type icon in its corner (Folder Options ▸
/// Display file icon on thumbnails): documents only, like File Explorer (pictures and videos never do).
/// Hình thu nhỏ của mục này có biểu tượng loại tệp ở góc không (Folder Options ▸ Hiện biểu tượng tệp
/// trên hình thu nhỏ): chỉ tài liệu, như File Explorer (ảnh và video thì không).
fn bt_goc(muc: &loi::MucTep) -> bool {
    use loi::muc::NhomLoai;
    !muc.la_thu_muc
        && matches!(muc.nhom, NhomLoai::VanBan | NhomLoai::BangTinh | NhomLoai::Pdf | NhomLoai::BanVe)
        && crate::tuy_chon::bat(crate::tuy_chon::TuyChon::BieuTuongTrenHinh)
}
