//! "Name conflict" dialog when pasting, dropping, moving / copying to the other pane, like Explorer:
//!
//! 1. First dialog: «The destination already has N files with the same name» with three choices "Replace the
//!    files in the destination", "Skip these files", "Let me decide for each file", plus a "Do this for the
//!    remaining N conflicts" check box (checked by default: one click resolves all; unchecked asks one by one).
//! 2. "Let me decide for each file": a two-column list (incoming file / file in the destination: name,
//!    date modified, size), each side with a check box, and a select-whole-column box at each column head.
//!    Only the incoming side checked means replace; only the destination side means skip; both means keep
//!    both (the incoming file gets " (2)"); neither checked also means skip.
//!
//! Folders with the same name are merged without asking (only conflicting files inside them are asked about) —
//! the planning is in `quy_tac::thao_tac::dan_giai`. Replacing is still undoable: the destination copy goes to the Recycle Bin first.
//! Hộp "trùng tên" khi dán, thả, chuyển / chép sang ngăn kia, như Explorer:
//!
//! 1. Hộp đầu: «Đích đã có N tệp cùng tên» với ba lựa chọn "Thay các tệp ở đích", "Bỏ qua các
//!    tệp này", "Để tôi chọn từng tệp", cùng ô "Làm tương tự cho N xung đột còn lại" (đánh dấu
//!    sẵn: một cú bấm giải hết, bỏ dấu thì hỏi từng chỗ một).
//! 2. "Để tôi chọn từng tệp": danh sách hai cột (tệp mang tới / tệp đang ở đích: tên, ngày sửa,
//!    kích thước), mỗi bên một ô đánh dấu, đầu cột có ô chọn cả cột. Chỉ đánh dấu bên mang tới
//!    là thay; chỉ bên đích là bỏ qua; cả hai là giữ cả hai (tệp mang tới thêm " (2)"); không
//!    đánh dấu bên nào cũng là bỏ qua.
//!
//! Thư mục cùng tên thì gộp, không hỏi (chỉ tệp trong đó trùng mới hỏi) — việc lập kế hoạch ở
//! `quy_tac::thao_tac::dan_giai`. Thay vẫn hoàn tác được: bản ở đích vào Thùng rác trước.

use crate::dieu_khien::BoDieuKhien;
use crate::quy_tac_gd::ten;
use crate::{TrungTenGD, GD};
use quy_tac::thao_tac::{CachGiai, TrungTen};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

/// Work to continue once all conflicts are resolved (resolutions in the same order as the conflicts).
/// Việc làm tiếp khi đã giải xong mọi chỗ trùng (cách giải theo đúng thứ tự các chỗ trùng).
pub type KhiXong = Box<dyn FnOnce(&BoDieuKhien, Vec<CachGiai>)>;

struct ChoGiai {
    trung: Vec<TrungTen>,
    /// Conflict currently asked about in the first dialog.
    /// Chỗ trùng đang hỏi ở hộp đầu.
    vi_tri: usize,
    quyet: Vec<Option<CachGiai>>,
    /// Check boxes in the list: (keep incoming file, keep destination file).
    /// Ô đánh dấu ở danh sách: (giữ tệp mang tới, giữ tệp ở đích).
    giu: Vec<(bool, bool)>,
    /// Description of the job ("Copy 3 items from «A» to «B»").
    /// Câu tả việc ("Chép 3 mục từ «A» vào «B»").
    cau: String,
    tu: String,
    vao: String,
    khi_xong: Option<KhiXong>,
}

thread_local! {
    static CHO: RefCell<Option<ChoGiai>> = const { RefCell::new(None) };
    static DS: Rc<VecModel<TrungTenGD>> = Rc::new(VecModel::default());
}

/// Turns a row's two check boxes into a resolution.
/// Hai ô đánh dấu của một hàng thành cách giải.
pub fn cach_tu_o(giu_nguon: bool, giu_dich: bool) -> CachGiai {
    match (giu_nguon, giu_dich) {
        (true, true) => CachGiai::GiuCaHai,
        (true, false) => CachGiai::Thay,
        _ => CachGiai::BoQua,
    }
}

fn ngay_va_co(p: &Path) -> (String, String) {
    let Ok(md) = std::fs::metadata(p) else { return (String::new(), String::new()) };
    let ngay = md
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|d| loi::he_thong::gio_dia_phuong(d.as_secs() as i64))
        .map(|(n, th, ng, g, p)| loi::dinh_dang::ngay_gio(n, th, ng, g, p))
        .unwrap_or_default();
    let co = if md.is_dir() { loi::ngon_ngu::tr("Folder", "Thư mục").to_string() } else { loi::dinh_dang::kich_thuoc(md.len()) };
    (ngay, co)
}

/// Asks how to resolve the name conflicts; calls `khi_xong` once answered. `thu_muc_dich` is used to show
/// the relative path of conflicting files deep inside merged folders.
/// Hỏi cách giải các chỗ trùng tên; trả lời xong thì gọi `khi_xong`. `thu_muc_dich` để hiện
/// đường dẫn tương đối của tệp trùng nằm sâu trong thư mục gộp.
pub fn hoi(bo: &BoDieuKhien, trung: Vec<TrungTen>, cau: String, tu: String, vao: String, khi_xong: KhiXong) {
    let n = trung.len();
    CHO.with(|c| {
        *c.borrow_mut() = Some(ChoGiai {
            quyet: vec![None; n],
            giu: vec![(true, true); n],
            trung,
            vi_tri: 0,
            cau,
            tu,
            vao,
            khi_xong: Some(khi_xong),
        })
    });
    if let Some(ui) = bo.ui() {
        let gd = ui.global::<GD>();
        gd.set_trung_ten_ds(ModelRc::from(DS.with(|d| d.clone())));
        gd.set_trung_ten_tuong_tu(true);
    }
    hien_hop_dau(bo);
}

fn hien_hop_dau(bo: &BoDieuKhien) {
    let Some(ui) = bo.ui() else { return };
    let gd = ui.global::<GD>();
    CHO.with(|c| {
        let c = c.borrow();
        let Some(c) = c.as_ref() else { return };
        let con = c.trung.len() - c.vi_tri;
        let t = &c.trung[c.vi_tri];
        let tieu_de = if con == 1 {
            loi::trf!("The destination already has “{}”", "Đích đã có «{}»", ten(&t.dich))
        } else {
            loi::trf!("The destination already has {con} files with the same names", "Đích đã có {con} tệp cùng tên")
        };
        let cau = if con == 1 || c.vi_tri > 0 {
            loi::trf!("{}. “{}” is already in the destination.", "{}. «{}» đã có ở đích.", c.cau, ten(&t.dich))
        } else {
            format!("{}.", c.cau)
        };
        gd.set_trung_ten_tieu_de(tieu_de.into());
        gd.set_trung_ten_cau(cau.into());
        gd.set_trung_ten_con_lai(con.saturating_sub(1) as i32);
        gd.set_hien_trung_ten(1);
    });
}

fn dat_danh_sach(bo: &BoDieuKhien) {
    let Some(ui) = bo.ui() else { return };
    let gd = ui.global::<GD>();
    CHO.with(|c| {
        let c = c.borrow();
        let Some(c) = c.as_ref() else { return };
        let ds: Vec<TrungTenGD> = c
            .trung
            .iter()
            .zip(&c.giu)
            .zip(&c.quyet)
            .filter(|(_, q)| q.is_none())
            .map(|((t, g), _)| {
                let (ngay_nguon, co_nguon) = ngay_va_co(&t.nguon);
                let (ngay_dich, co_dich) = ngay_va_co(&t.dich);
                // File deep inside a merged folder: show its containing folder; if directly in the destination, nothing.
                // Tệp nằm sâu trong thư mục gộp: hiện thư mục chứa nó; ngay ở đích thì thôi.
                let thu_muc = t.dich.parent().map(|p| ten(p)).filter(|tm| *tm != c.vao).unwrap_or_default();
                TrungTenGD {
                    ten: ten(&t.dich).into(),
                    thu_muc: thu_muc.into(),
                    ngay_nguon: ngay_nguon.into(),
                    co_nguon: co_nguon.into(),
                    ngay_dich: ngay_dich.into(),
                    co_dich: co_dich.into(),
                    giu_nguon: g.0,
                    giu_dich: g.1,
                }
            })
            .collect();
        let con = ds.len();
        DS.with(|d| d.set_vec(ds));
        gd.set_trung_ten_tieu_de(
            if con == 1 {
                loi::trf!("Choose the files to keep ({con} file with the same name)", "Chọn tệp giữ lại ({con} tệp trùng tên)")
            } else {
                loi::trf!("Choose the files to keep ({con} files with the same names)", "Chọn tệp giữ lại ({con} tệp trùng tên)")
            }
            .into(),
        );
        gd.set_trung_ten_cau(
            loi::ngon_ngu::tr(
                "Check both sides to keep both: the incoming file gets a number added to its name. A replaced destination copy goes to the Recycle Bin.",
                "Đánh dấu cả hai bên để giữ cả hai: tệp mang tới sẽ có thêm số vào tên. Bản ở đích bị thay sẽ vào Thùng rác.",
            )
            .into(),
        );
        gd.set_trung_ten_tu(SharedString::from(loi::trf!("Files from “{}”", "Tệp từ «{}»", c.tu)));
        gd.set_trung_ten_vao(SharedString::from(loi::trf!("Files already in “{}”", "Tệp đang ở «{}»", c.vao)));
    });
}

/// Clicks a button in the first dialog: 0 replace, 1 skip, 2 let me decide for each file.
/// Bấm một nút ở hộp đầu: 0 thay, 1 bỏ qua, 2 để tôi chọn từng tệp.
pub fn giai(bo: &BoDieuKhien, kieu: i32) {
    let tuong_tu = bo.ui().map(|ui| ui.global::<GD>().get_trung_ten_tuong_tu()).unwrap_or(true);
    if kieu == 2 {
        dat_danh_sach(bo);
        if let Some(ui) = bo.ui() {
            ui.global::<GD>().set_hien_trung_ten(2);
        }
        return;
    }
    let cach = if kieu == 0 { CachGiai::Thay } else { CachGiai::BoQua };
    let het = CHO.with(|c| {
        let mut c = c.borrow_mut();
        let Some(c) = c.as_mut() else { return true };
        if tuong_tu {
            for q in c.quyet.iter_mut().skip(c.vi_tri) {
                *q = Some(cach);
            }
            c.vi_tri = c.trung.len();
        } else {
            c.quyet[c.vi_tri] = Some(cach);
            c.vi_tri += 1;
        }
        c.vi_tri >= c.trung.len()
    });
    if het {
        xong(bo);
    } else {
        hien_hop_dau(bo);
    }
}

/// Toggles a check box in the list. Negative `hang` means the whole column.
/// Đổi một ô đánh dấu ở danh sách. `hang` âm là cả cột.
pub fn doi_giu(bo: &BoDieuKhien, hang: i32, ben_nguon: bool, gia_tri: bool) {
    CHO.with(|c| {
        let mut c = c.borrow_mut();
        let Some(c) = c.as_mut() else { return };
        // List rows only include unresolved conflicts.
        // Hàng của danh sách chỉ gồm các chỗ chưa giải.
        let con: Vec<usize> = (0..c.trung.len()).filter(|&i| c.quyet[i].is_none()).collect();
        let chon: Vec<usize> = if hang < 0 { con } else { con.get(hang as usize).copied().into_iter().collect() };
        for i in chon {
            if ben_nguon {
                c.giu[i].0 = gia_tri;
            } else {
                c.giu[i].1 = gia_tri;
            }
        }
    });
    dat_danh_sach(bo);
}

/// Clicks "Continue" in the list.
/// Bấm "Tiếp tục" ở danh sách.
pub fn xong_danh_sach(bo: &BoDieuKhien) {
    CHO.with(|c| {
        if let Some(c) = c.borrow_mut().as_mut() {
            for i in 0..c.trung.len() {
                if c.quyet[i].is_none() {
                    c.quyet[i] = Some(cach_tu_o(c.giu[i].0, c.giu[i].1));
                }
            }
        }
    });
    xong(bo);
}

fn an_hop(bo: &BoDieuKhien) {
    if let Some(ui) = bo.ui() {
        ui.global::<GD>().set_hien_trung_ten(0);
    }
    DS.with(|d| d.set_vec(Vec::new()));
}

fn xong(bo: &BoDieuKhien) {
    an_hop(bo);
    let Some(mut c) = CHO.with(|c| c.borrow_mut().take()) else { return };
    let quyet: Vec<CachGiai> = c.quyet.iter().map(|q| q.unwrap_or(CachGiai::BoQua)).collect();
    if let Some(f) = c.khi_xong.take() {
        f(bo, quyet);
    }
}

/// "Cancel": do nothing at all.
/// "Huỷ": không làm gì cả.
pub fn huy(bo: &BoDieuKhien) {
    an_hop(bo);
    if CHO.with(|c| c.borrow_mut().take()).is_some() {
        bo.bao(loi::ngon_ngu::tr("Canceled: nothing was copied or moved.", "Đã huỷ: chưa chép, chưa chuyển gì."));
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn o_danh_dau_thanh_cach_giai() {
        assert_eq!(cach_tu_o(true, true), CachGiai::GiuCaHai);
        assert_eq!(cach_tu_o(true, false), CachGiai::Thay);
        assert_eq!(cach_tu_o(false, true), CachGiai::BoQua);
        assert_eq!(cach_tu_o(false, false), CachGiai::BoQua);
    }
}
