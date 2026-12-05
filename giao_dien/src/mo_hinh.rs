//! Mô hình dữ liệu của danh sách tệp cho Slint.
//!
//! Mô hình không chép dữ liệu: nó đọc thẳng từ trạng thái của lõi và chỉ
//! định dạng chuỗi (ngày, kích thước) cho hàng nào Slint hỏi tới. ListView
//! chỉ hỏi các hàng đang trong tầm nhìn, nên thư mục vài nghìn mục vẫn nhẹ.

use crate::{bieu_tuong_tep, hinh_xem, xem_gd, HangTep};
use loi::dinh_dang;
use loi::TrangThai;
use slint::{Model, ModelNotify, ModelTracker};
use std::cell::RefCell;
use std::rc::Rc;

pub struct MoHinhNgan {
    trang_thai: Rc<RefCell<TrangThai>>,
    /// 0 là ngăn trái, 1 là ngăn phải của tab đang hiện.
    so_ngan: usize,
    bao: ModelNotify,
}

impl MoHinhNgan {
    pub fn moi(trang_thai: Rc<RefCell<TrangThai>>, so_ngan: usize) -> Self {
        MoHinhNgan { trang_thai, so_ngan, bao: ModelNotify::default() }
    }

    /// Báo cho Slint biết toàn bộ danh sách đã đổi (sang thư mục khác, sắp
    /// xếp lại, lọc, đổi tab).
    pub fn dat_lai(&self) {
        self.bao.reset();
    }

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
        // Kiểu "Hình lớn", "Biểu tượng vừa": hình 96 của kho nếu đã có, không thì
        // biểu tượng lớn của Windows. Kiểu "Ô": biểu tượng lớn. Kiểu hàng, Danh
        // sách, Biểu tượng nhỏ: không đụng tới kho.
        let kieu = ngan.kieu_xem();
        let co_lon = !ngan.dang_o_tim() && (kieu == loi::xem::kieu::LON || kieu == loi::xem::kieu::VUA);
        let (hinh, co_hinh) = if co_lon && hinh_xem::luoi() {
            match hinh_xem::hinh_nho(&ngan.thu_muc_cua(muc), muc) {
                Some(hinh) => (hinh, true),
                None => (bieu_tuong_tep::theo_muc(&muc.ten, muc.la_thu_muc, true), false),
            }
        } else if (muc.phu.is_some() && ngan.vi_tri_ao().is_some()) || co_lon || (kieu == loi::xem::kieu::O && !ngan.dang_o_tim()) {
            // Ô của Trang chủ, Máy này: biểu tượng lớn của Windows.
            (bieu_tuong_tep::theo_muc(&muc.ten, muc.la_thu_muc, true), false)
        } else {
            (Default::default(), false)
        };
        let phu = muc.phu.as_deref();
        Some(HangTep {
            ten: loi::muc::ten_hien(&muc.ten, muc.la_thu_muc, xem_gd::hien_duoi(), xem_gd::duoi_biet).into(),
            ngay: dinh_dang::ngay_sua_muc(muc).into(),
            loai: muc.loai.as_str().into(),
            kich_thuoc: dinh_dang::kich_thuoc_muc(muc).into(),
            bieu_tuong: bieu_tuong_tep::theo_muc(&muc.ten, muc.la_thu_muc, false),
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
        })
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.bao
    }
}
