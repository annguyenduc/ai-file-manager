//! "Choose details" dialog (Sort ▸ More…, Group by ▸ More…, right-click on the column header), like
//! File Explorer's: every property Windows knows, ticked ones first, then by name, with a filter box
//! that also matches the English name. OK turns the ticked ones into Details columns, which also
//! puts them in the Sort and Group by menus (`xem_gd.rs`).
//! Hộp "Chọn chi tiết" (Sắp xếp ▸ Thêm…, Nhóm theo ▸ Thêm…, chuột phải vào tiêu đề cột), như của File
//! Explorer: mọi thuộc tính Windows biết, mục đã đánh dấu đứng trước, rồi theo tên, có ô lọc khớp cả
//! tên tiếng Anh. OK thì các mục đã đánh dấu thành cột Chi tiết, nhờ đó có luôn trong bảng Sắp xếp và
//! Nhóm theo (`xem_gd.rs`).

use crate::dieu_khien::BoDieuKhien;
use crate::{cot_shell, xem_gd, CotChonGD, CuaSo, GD};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

struct Dong {
    /// Canonical Windows name.
    /// Tên chuẩn của Windows.
    ten: String,
    hien: String,
    /// Folded names the filter looks in.
    /// Các tên đã gập để lọc.
    khoa: String,
    bat: bool,
}

#[derive(Default)]
struct Hop {
    dong: Vec<Dong>,
    ve_sap_xep: bool,
}

thread_local! {
    static HOP: RefCell<Hop> = RefCell::new(Hop::default());
}

/// Rows where every word of the filter starts a word of the names; `ma` is the index in the full list.
/// Các hàng mà mỗi từ của ô lọc đều là đầu một từ trong tên; `ma` là chỉ số trong danh sách đầy đủ.
fn khop(dong: &[Dong], loc: &str) -> Vec<CotChonGD> {
    let loc = loi::bo_dau::gap(loc);
    let tu: Vec<&str> = loc.split_whitespace().collect();
    dong.iter()
        .enumerate()
        .filter(|(_, d)| tu.iter().all(|t| d.khoa.split(|c: char| !c.is_alphanumeric()).any(|k| k.starts_with(t))))
        .map(|(i, d)| CotChonGD { ma: i as i32, ten: d.hien.as_str().into(), bat: d.bat })
        .collect()
}

fn dung() -> Vec<Dong> {
    let mut dong: Vec<Dong> = cot_shell::tat_ca()
        .into_iter()
        .map(|ten| {
            let hien = cot_shell::ten_hien(&ten);
            let khoa = loi::bo_dau::gap(&format!("{hien} {}", cot_shell::ten_windows(&ten)));
            let bat = cot_shell::ma_cua(&ten).is_some_and(xem_gd::cot_dang_bat);
            Dong { ten, hien, khoa, bat }
        })
        .collect();
    dong.sort_by(|a, b| b.bat.cmp(&a.bat).then_with(|| loi::sap_xep::so_tu_nhien(&a.khoa, &b.khoa)));
    dong
}

pub fn noi(ui: &CuaSo, bo: &Rc<BoDieuKhien>) {
    let gd = ui.global::<GD>();
    let mo_hinh: Rc<VecModel<CotChonGD>> = Rc::new(VecModel::default());
    gd.set_ds_chi_tiet(ModelRc::from(mo_hinh.clone()));

    let (ui_yeu, mh) = (ui.as_weak(), mo_hinh.clone());
    gd.on_mo_chon_chi_tiet(move |ve_sap_xep| {
        let Some(ui) = ui_yeu.upgrade() else { return };
        let gd = ui.global::<GD>();
        let dong = dung();
        mh.set_vec(khop(&dong, ""));
        gd.set_so_chi_tiet_bat(dong.iter().filter(|d| d.bat).count() as i32);
        HOP.with(|h| *h.borrow_mut() = Hop { dong, ve_sap_xep });
        gd.invoke_dong_bang();
        gd.set_hien_chi_tiet_chon(true);
    });

    let mh = mo_hinh.clone();
    gd.on_loc_chi_tiet(move |loc| mh.set_vec(HOP.with(|h| khop(&h.borrow().dong, loc.as_str()))));

    let (ui_yeu, mh) = (ui.as_weak(), mo_hinh);
    gd.on_doi_chi_tiet(move |hang| {
        let Ok(hang) = usize::try_from(hang) else { return };
        let Some(mut d) = mh.row_data(hang) else { return };
        d.bat = !d.bat;
        let so = HOP.with(|h| {
            let mut h = h.borrow_mut();
            if let Some(o) = h.dong.get_mut(d.ma as usize) {
                o.bat = d.bat;
            }
            h.dong.iter().filter(|d| d.bat).count()
        });
        mh.set_row_data(hang, d);
        if let Some(ui) = ui_yeu.upgrade() {
            ui.global::<GD>().set_so_chi_tiet_bat(so as i32);
        }
    });

    let (ui_yeu, b) = (ui.as_weak(), bo.clone());
    gd.on_xong_chi_tiet(move |dong_y| {
        let Some(ui) = ui_yeu.upgrade() else { return };
        let gd = ui.global::<GD>();
        let hop = HOP.with(|h| std::mem::take(&mut *h.borrow_mut()));
        gd.set_hien_chi_tiet_chon(false);
        if !dong_y {
            return;
        }
        let doi: Vec<(i32, bool)> = hop
            .dong
            .iter()
            .filter(|d| d.bat != cot_shell::ma_cua(&d.ten).is_some_and(xem_gd::cot_dang_bat))
            .map(|d| (cot_shell::ma_cua_hoac_them(&d.ten), d.bat))
            .collect();
        if !doi.is_empty() {
            xem_gd::dat_cot_shell(&b, &doi);
        }
        // Back to the Sort menu, where the new rows can be picked right away.
        // Quay lại bảng Sắp xếp để chọn luôn được các hàng mới.
        gd.set_hien_sap_xep(hop.ve_sap_xep);
    });
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn loc_khong_dau_va_ten_tieng_anh() {
        let d = |hien: &str, anh: &str| Dong { ten: String::new(), hien: hien.into(), khoa: loi::bo_dau::gap(&format!("{hien} {anh}")), bat: false };
        let ds = [d("Kiểu máy ảnh", "Camera model"), d("Nghệ sĩ album", "Album artist"), d("Album", "Album")];
        let ma = |loc: &str| khop(&ds, loc).iter().map(|c| c.ma).collect::<Vec<_>>();
        assert_eq!(ma(""), [0, 1, 2]);
        assert_eq!(ma("may anh"), [0]);
        assert_eq!(ma("CAMERA"), [0]);
        assert_eq!(ma("album nghe"), [1]);
        assert_eq!(ma("anh"), [0]);
        assert!(ma("bum").is_empty());
        assert!(ma("xyz").is_empty());
    }
}
