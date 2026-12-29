//! Wires the `DH` callbacks (ui/dieu_huong_tt.slint): tabs (Ctrl+Tab,
//! Ctrl+number, drag to reorder, middle-click opens a background tab), address bar (dia_chi.rs),
//! search box filters, keyboard shortcuts panel, full screen, Properties (Alt+Enter).
//! Nối các lời gọi lại của `DH` (ui/dieu_huong_tt.slint): tab (Ctrl+Tab,
//! Ctrl+số, kéo đổi chỗ, chuột giữa mở tab nền), ô địa chỉ (dia_chi.rs), bộ
//! lọc của ô tìm, bảng phím tắt, toàn màn hình, Thuộc tính (Alt+Enter).

use crate::dieu_khien::BoDieuKhien;
use crate::{dia_chi, menu_phai, phien, phim_tat, tim_ca_may, CuaSo, DH, GD};
use loi::truy_van::{self, CoTim, LoaiTim, NgayTim, NhomLoc};
use loi::vi_tri_ao;
use loi::TrangThai;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::path::{Path, PathBuf};
use std::rc::Rc;

thread_local! {
    static DUONG_TAB: Rc<VecModel<SharedString>> = Rc::new(VecModel::default());
}

fn mo_hinh_chu(ds: impl Iterator<Item = &'static str>) -> ModelRc<SharedString> {
    ModelRc::from(Rc::new(VecModel::from(ds.map(SharedString::from).collect::<Vec<_>>())))
}

/// Filter names (Type, Date modified, Size) in the current language; called again when the language changes.
/// Tên bộ lọc (Loại, Ngày sửa, Cỡ) theo ngôn ngữ hiện tại; gọi lại khi đổi ngôn ngữ.
pub fn dat_ten_bo_loc(ui: &CuaSo) {
    let dh = ui.global::<DH>();
    dh.set_ten_loai(mo_hinh_chu(LoaiTim::TAT_CA.iter().map(|l| l.ten())));
    dh.set_ten_ngay(mo_hinh_chu(NgayTim::BANG_CHON.iter().map(|l| l.ten())));
    dh.set_ten_co(mo_hinh_chu(CoTim::TAT_CA.iter().map(|l| l.ten())));
}

/// Attaches callbacks and the static models (filter names, keyboard shortcuts panel).
/// Gắn lời gọi lại và các mô hình tĩnh (tên bộ lọc, bảng phím tắt).
pub fn noi(ui: &CuaSo, bo: &Rc<BoDieuKhien>) {
    let dh = ui.global::<DH>();
    DUONG_TAB.with(|m| dh.set_duong_tab(ModelRc::from(m.clone())));
    dat_ten_bo_loc(ui);
    dh.set_mo_lai_tab(phien::mo_lai_tab());
    dia_chi::khoi_tao(ui);
    phim_tat::khoi_tao(ui);

    // ----- Tab -----
    let b = bo.clone();
    dh.on_ke_tab(move |buoc| {
        b.sua(|t| t.ke_tab(buoc as isize));
        b.dat_lai_hang();
        b.dong_bo();
    });
    let b = bo.clone();
    dh.on_chon_tab_so(move |so| {
        b.sua(|t| t.chon_tab_so(so.max(0) as usize));
        b.dat_lai_hang();
        b.dong_bo();
    });
    let b = bo.clone();
    dh.on_doi_cho_tab(move |tu, toi| {
        if tu < 0 || toi < 0 {
            return;
        }
        b.sua(|t| t.doi_cho_tab(tu as usize, toi as usize));
        b.dong_bo();
    });
    let b = bo.clone();
    dh.on_mo_tab_nen(move |duong| mo_tab_nen(&b, PathBuf::from(duong.as_str())));
    let b = bo.clone();
    dh.on_mo_muc_tab_nen(move |ten, vi_tri| mo_muc_tab_nen(&b, ten.as_str(), vi_tri.as_str()));

    // ----- Address bar -----
    // ----- Ô địa chỉ -----
    let b = bo.clone();
    dh.on_mo_ds(move |duong, kieu| dia_chi::mo_ds(&b, duong.as_str(), kieu));
    let b = bo.clone();
    dh.on_chon_ds(move |duong, tab_moi| dia_chi::chon_ds(&b, duong.as_str(), tab_moi));
    let b = bo.clone();
    dh.on_sua_dia_chi(move |chu| dia_chi::sua(&b, chu.as_str()));
    let b = bo.clone();
    dh.on_menu_dia_chi(move |duong| crate::menu_phai::bam_phai_dia_chi(&b, duong.as_str()));
    let ui_yeu = ui.as_weak();
    dh.on_doi_goi_y(move |buoc| {
        if let Some(ui) = ui_yeu.upgrade() {
            dia_chi::doi_goi_y(&ui, buoc);
        }
    });
    let b = bo.clone();
    dh.on_nhan_goi_y(move || dia_chi::nhan_goi_y(&b));
    let b = bo.clone();
    dh.on_mo_goi_y(move || dia_chi::mo_goi_y(&b));
    let b = bo.clone();
    dh.on_di_toi_goi_y(move |duong| dia_chi::di_toi(&b, duong.as_str()));

    // ----- Search box filters -----
    // ----- Bộ lọc của ô tìm -----
    let ui_yeu = ui.as_weak();
    dh.on_chon_bo_loc(move |nhom, gia_tri| {
        let Some(ui) = ui_yeu.upgrade() else { return };
        let gd = ui.global::<GD>();
        let cau = gd.get_loc().to_string();
        let moi = cau_sau_bo_loc(&cau, nhom, gia_tri);
        if moi.trim_end() != cau.trim_end() {
            // Adds a trailing space: the search box puts the caret at the end (DH.bam_bo_loc),
            // so further typing starts a new word instead of sticking to the filter just written.
            // Thêm một dấu cách cuối: ô tìm đặt con trỏ ở cuối (DH.bam_bo_loc), gõ
            // tiếp là thêm một từ mới chứ không dính vào bộ lọc vừa ghi.
            let moi = if moi.is_empty() { moi } else { format!("{} ", moi.trim_end()) };
            gd.set_loc(moi.as_str().into());
            gd.invoke_dat_loc(moi.into());
        }
    });

    // ----- Other keys -----
    // ----- Phím khác -----
    let ui_yeu = ui.as_weak();
    dh.on_toan_man_hinh(move || {
        if let Some(ui) = ui_yeu.upgrade() {
            // Self-test mode: the window is off-screen, do not go full screen.
            // Chế độ tự chạy: cửa sổ nằm ngoài màn hình, không phóng ra toàn màn hình.
            if crate::bang_tam::la_noi_bo() {
                return println!("[dieu_huong] toan_man_hinh (che do tu thu: khong doi)");
            }
            let w = ui.window();
            w.set_fullscreen(!w.is_fullscreen());
        }
    });
    let b = bo.clone();
    dh.on_thuoc_tinh(move || menu_phai::thuoc_tinh(&b));
}

/// Query after clicking a tile in the "Filter" panel: group 0 Type, 1 Date modified, 2 Size
/// (clicking the selected tile again clears it); group 3 clears all three groups.
/// Câu tìm sau khi bấm một ô của bảng "Bộ lọc": nhóm 0 Loại, 1 Ngày sửa, 2 Cỡ
/// (bấm lại ô đang chọn thì bỏ); nhóm 3 xoá cả ba nhóm.
pub fn cau_sau_bo_loc(cau: &str, nhom: i32, gia_tri: i32) -> String {
    let (loai, ngay, co) = truy_van::nhom_dang_chon(cau);
    let i = usize::try_from(gia_tri).ok();
    let (n, dang, khoa) = match nhom {
        0 => (NhomLoc::Loai, loai, i.and_then(|i| LoaiTim::TAT_CA.get(i)).map(|l| l.khoa())),
        1 => (NhomLoc::Ngay, ngay, i.and_then(|i| NgayTim::BANG_CHON.get(i)).map(|l| l.khoa())),
        2 => (NhomLoc::Co, co, i.and_then(|i| CoTim::TAT_CA.get(i)).map(|l| l.khoa())),
        _ => {
            let c = truy_van::dat_nhom(cau, NhomLoc::Loai, None);
            let c = truy_van::dat_nhom(&c, NhomLoc::Ngay, None);
            return truy_van::dat_nhom(&c, NhomLoc::Co, None);
        }
    };
    let khoa = if dang == gia_tri { None } else { khoa };
    truy_van::dat_nhom(cau, n, khoa)
}

/// Adds a new tab at the end but stays on the current tab (middle-click on a folder).
/// Thêm tab mới ở cuối nhưng vẫn ở tab đang xem (chuột giữa vào thư mục).
pub fn mo_tab_nen(bo: &BoDieuKhien, duong: PathBuf) {
    if duong.as_os_str().is_empty() {
        return;
    }
    let yeu_cau = bo.sua(|t| t.them_tab_nen(duong));
    bo.chay(yeu_cau);
    bo.dong_bo();
}

/// Real path of an item in a pane (like menu_phai::duong_muc).
/// Đường dẫn thật của một mục trong ngăn (như menu_phai::duong_muc).
fn duong_muc(thu_muc: &Path, m: &loi::MucTep) -> Option<PathBuf> {
    match &m.phu {
        Some(p) if !p.duong.as_os_str().is_empty() => Some(p.duong.clone()),
        Some(_) => None,
        None if vi_tri_ao::cua(thu_muc).is_some() => None,
        None => Some(thu_muc.join(&m.ten)),
    }
}

/// Middle-click on a row / tile (list, grid, Home, This PC): the row only knows
/// the displayed name and location, so look the item up in the active pane, then the other one.
/// Only folders (and drives) open a background tab.
/// Chuột giữa vào một hàng / ô (danh sách, lưới, Trang chủ, Máy này): hàng chỉ
/// biết tên và vị trí hiện ra, nên tìm mục đó ở ngăn hoạt động rồi ngăn kia.
/// Chỉ thư mục (và ổ đĩa) mới mở tab nền.
fn mo_muc_tab_nen(bo: &BoDieuKhien, ten: &str, vi_tri: &str) {
    if let Some(d) = thu_muc_cua_hang(bo, ten, vi_tri) {
        mo_tab_nen(bo, d);
    }
}

/// Path of the folder shown as the row named `ten` (location `vi_tri` for search results) in the
/// visible panes; `None` when the row is a file or is not found.
/// Đường dẫn của thư mục đang hiện thành hàng tên `ten` (vị trí `vi_tri` với kết quả tìm) ở các ngăn
/// đang hiện; `None` khi hàng là tệp hoặc không tìm thấy.
pub fn thu_muc_cua_hang(bo: &BoDieuKhien, ten: &str, vi_tri: &str) -> Option<PathBuf> {
    let tim_thay = {
        let t = bo.trang_thai.borrow();
        let tab = t.tab_hien();
        let thu_tu: &[usize] = if tab.chia_doi { if tab.hoat_dong == 0 { &[0, 1] } else { &[1, 0] } } else { &[0] };
        thu_tu.iter().find_map(|&so| {
            if so == 0 && tim_ca_may::dang_hien() {
                return None;
            }
            let ngan = &tab.ngan[so];
            (0..ngan.so_hien()).filter_map(|h| ngan.muc_hien(h)).find_map(|m| {
                let cung_vi_tri = vi_tri.is_empty() || m.phu.as_ref().is_none_or(|p| p.vi_tri == vi_tri);
                if m.ten != ten || !cung_vi_tri {
                    return None;
                }
                Some(duong_muc(&ngan.thu_muc_cua(m), m).filter(|_| m.la_thu_muc))
            })
        })
    };
    match tim_thay {
        Some(d) => d,
        // Whole-PC search results: the row carries its parent folder.
        // Kết quả tìm cả máy: hàng có thư mục chứa.
        None if !vi_tri.is_empty() => Some(Path::new(vi_tri).join(ten)).filter(|d| d.is_dir()),
        None => None,
    }
}

/// Called from `BoDieuKhien::dong_bo`: full paths of the tabs (hover tooltips),
/// the selected group of the "Filter" panel according to the search box text.
/// Gọi từ `BoDieuKhien::dong_bo`: đường dẫn đủ của các tab (gợi ý khi rê chuột),
/// nhóm đang chọn của bảng "Bộ lọc" theo chữ ở ô tìm.
pub fn dong_bo(ui: &CuaSo, trang_thai: &TrangThai) {
    let dh = ui.global::<DH>();
    let duong: Vec<SharedString> = trang_thai
        .cac_tab()
        .iter()
        .map(|t| {
            let d = t.ngan_hd().duong_dan();
            match vi_tri_ao::cua(d) {
                Some(vt) => vt.ten().into(),
                None => vi_tri_ao::chu_thiet_bi(d).unwrap_or_else(|| d.to_string_lossy().into_owned()).as_str().into(),
            }
        })
        .collect();
    DUONG_TAB.with(|m| {
        if m.row_count() != duong.len() || m.iter().zip(duong.iter()).any(|(a, b)| a != *b) {
            m.set_vec(duong);
        }
    });
    let (loai, ngay, co) = truy_van::nhom_dang_chon(ui.global::<GD>().get_loc().as_str());
    dh.set_loc_loai(loai);
    dh.set_loc_ngay(ngay);
    dh.set_loc_co(co);
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn bang_bo_loc_sua_cau_tim() {
        assert_eq!(cau_sau_bo_loc("bao cao", 0, 2), "bao cao kind:anh");
        // Clicking the selected tile again: clears it.
        // Bấm lại ô đang chọn: bỏ.
        assert_eq!(cau_sau_bo_loc("bao cao kind:anh", 0, 2), "bao cao");
        assert_eq!(cau_sau_bo_loc("bao kind:anh", 0, 1), "bao kind:tai_lieu");
        assert_eq!(cau_sau_bo_loc("x", 1, 0), "x date:hom_nay");
        assert_eq!(cau_sau_bo_loc("x", 2, 6), "x size:khong_lo");
        assert_eq!(cau_sau_bo_loc("x kind:anh date:hom_nay size:lon \"y z\"", 3, -1), "x \"y z\"");
    }
}
