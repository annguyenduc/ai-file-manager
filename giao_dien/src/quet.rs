//! Drag-select (the selection rectangle), like File Explorer. A press on empty space, or on the empty
//! part of a row that is not selected, waits; once the mouse moves past the threshold a rectangle
//! follows it and the items it touches are selected. With Ctrl they are toggled, with Shift added.
//! The mouse is followed from the window's events (`re`, `nha`), not from the pressed row: the row
//! disappears when the list scrolls. The pane (danh_sach.slint) calls `GD.quet_den` on a timer with
//! its scroll position and layout, and scrolls by itself while the mouse is past an edge.
//! Quét chọn (khung chọn bằng cách kéo chuột), như File Explorer. Nhấn vào chỗ trống, hoặc vào phần
//! trống của một hàng chưa chọn, thì chờ; chuột nhích quá ngưỡng thì có khung chữ nhật chạy theo và
//! các mục nó chạm tới được chọn. Giữ Ctrl thì đảo, giữ Shift thì thêm. Chuột theo dõi từ sự kiện
//! của cửa sổ (`re`, `nha`), không từ hàng vừa nhấn: hàng đó mất đi khi danh sách cuộn. Ngăn
//! (danh_sach.slint) gọi `GD.quet_den` theo hẹn giờ kèm chỗ cuộn và bố cục, và tự cuộn khi chuột ở
//! ngoài mép.

use crate::dieu_khien::BoDieuKhien;
use crate::{CuaSo, DongGD, GD};
use slint::{ComponentHandle, Model};
use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;

/// Mouse movement (logical px) that turns a press into a drag.
/// Chuột nhích bao nhiêu (điểm lô-gíc) thì cú nhấn thành kéo.
const NGUONG: f32 = 4.0;

struct Quet {
    ngan: usize,
    thu_muc: PathBuf,
    x: f32,
    y: f32,
    ctrl: bool,
    shift: bool,
    /// The press was on the background (not on a row).
    /// Cú nhấn nằm trên nền (không trên hàng nào).
    nen: bool,
    dang_quet: bool,
    /// Selection kept from before the press (Ctrl / Shift).
    /// Vùng chọn giữ lại từ trước cú nhấn (Ctrl / Shift).
    giu: HashSet<String>,
    /// Start corner in list coordinates, and the items touched last time.
    /// Góc đầu theo toạ độ danh sách, và các mục chạm lần trước.
    goc: Option<(f32, f32)>,
    truoc: Option<Vec<usize>>,
}

thread_local! {
    static QUET: RefCell<Option<Quet>> = const { RefCell::new(None) };
}

// ----- Pure part -----
// ----- Phần thuần -----

/// Cells `0..n` of size `co` touched by `a..=b`.
/// Các ô `0..n` cỡ `co` mà đoạn `a..=b` chạm tới.
fn doan(a: f32, b: f32, co: f32, n: usize) -> std::ops::Range<usize> {
    if n == 0 || co <= 0.0 || b < 0.0 {
        return 0..0;
    }
    let dau = (a.max(0.0) / co).floor() as usize;
    let cuoi = ((b / co).floor() as usize + 1).min(n);
    dau.min(cuoi)..cuoi
}

/// Grid of `n` items, `cot` per row (one column: plain rows, touched across the whole width).
/// Lưới `n` mục, mỗi dòng `cot` ô (một cột: hàng thường, chạm suốt bề ngang).
fn trong_luoi(k: [f32; 4], cot: usize, rong: f32, cao: f32, n: usize) -> Vec<usize> {
    let cot = cot.max(1);
    let ngang = if cot == 1 { 0..1 } else { doan(k[0], k[2], rong, cot) };
    doan(k[1], k[3], cao, n.div_ceil(cot)).flat_map(|d| ngang.clone().map(move |c| d * cot + c)).filter(|i| *i < n).collect()
}

/// List layout: columns of `hang` items.
/// Kiểu Danh sách: các cột, mỗi cột `hang` mục.
fn trong_ds(k: [f32; 4], hang: usize, rong: f32, cao: f32, n: usize) -> Vec<usize> {
    let hang = hang.max(1);
    let doc = doan(k[1], k[3], cao, hang);
    doan(k[0], k[2], rong, n.div_ceil(hang)).flat_map(|c| doc.clone().map(move |h| c * hang + h)).filter(|i| *i < n).collect()
}

/// Grouped: headers `cao_nhom` high between the item rows; returns the items touched.
/// Có nhóm: tiêu đề cao `cao_nhom` xen giữa các dòng mục; trả các mục chạm tới.
fn trong_nhom(k: [f32; 4], dong: impl Iterator<Item = DongGD>, cot: usize, rong: f32, cao: f32, cao_nhom: f32) -> Vec<usize> {
    let mut ra = Vec::new();
    let mut y = 0.0;
    for d in dong {
        if y > k[3] {
            break;
        }
        let h = if d.la_nhom { cao_nhom } else { cao };
        if !d.la_nhom && y + h > k[1] {
            let so = d.so_o.max(1) as usize;
            let ngang = if cot <= 1 { 0..so } else { doan(k[0], k[2], rong, so) };
            ra.extend(ngang.map(|c| d.dau as usize + c));
        }
        y += h;
    }
    ra
}

/// Top of display row `so` when grouped.
/// Mép trên của dòng hiển thị `so` khi có nhóm.
fn dinh_dong(dong: impl Iterator<Item = DongGD>, so: usize, cao: f32, cao_nhom: f32) -> f32 {
    dong.take(so).map(|d| if d.la_nhom { cao_nhom } else { cao }).sum()
}

// ----- Mouse -----
// ----- Chuột -----

fn nhan(b: &BoDieuKhien, ngan: usize, (x, y): (f32, f32), ctrl: bool, shift: bool, nen: bool) {
    let t = b.trang_thai.borrow();
    let Some(n) = t.tab_hien().ngan.get(ngan) else { return };
    let giu = if ctrl || shift { n.khoa_dang_chon().clone() } else { HashSet::new() };
    let q = Quet { ngan, thu_muc: n.duong_dan().to_path_buf(), x, y, ctrl, shift, nen, dang_quet: false, giu, goc: None, truoc: None };
    QUET.with(|o| *o.borrow_mut() = Some(q));
}

/// A row was pressed (called before the row is selected): waits for a drag when the press was on its
/// empty part and it is not selected (a selected row is dragged).
/// Vừa nhấn một hàng (gọi trước khi hàng được chọn): chờ kéo khi nhấn vào phần trống và hàng chưa
/// được chọn (hàng đã chọn thì là kéo thả).
pub fn nhan_hang(b: &BoDieuKhien, ngan: i32, hang: i32, ctrl: bool, shift: bool) {
    dung(b);
    let Some(ui) = b.ui() else { return };
    let gd = ui.global::<GD>();
    let trong = gd.get_quet_trong();
    gd.set_quet_trong(false);
    let (Ok(ngan), Ok(hang)) = (usize::try_from(ngan), usize::try_from(hang)) else { return };
    let chua_chon = b.trang_thai.borrow().tab_hien().ngan.get(ngan).is_some_and(|n| !n.dang_chon(hang));
    if trong && chua_chon && !(ngan == 0 && crate::tim_ca_may::dang_hien()) {
        nhan(b, ngan, (gd.get_quet_x1(), gd.get_quet_y1()), ctrl, shift, false);
    }
}

/// A press that may become a drag-select is down: no drag and drop from it (src/keo_tha.rs).
/// Đang giữ một cú nhấn có thể thành quét chọn: không kéo thả từ nó (src/keo_tha.rs).
pub fn dang_cho() -> bool {
    QUET.with(|o| o.borrow().is_some())
}

/// The mouse moved to a window position (logical px). `true`: the drag-select takes the move.
/// Chuột tới một chỗ trong cửa sổ (điểm lô-gíc). `true`: quét chọn nhận lần rê này.
pub fn re(ui: &CuaSo, x: f32, y: f32) -> bool {
    let gd = ui.global::<GD>();
    if gd.get_quet_nha() {
        return false;
    }
    let dang = QUET.with(|o| {
        let mut o = o.borrow_mut();
        let q = o.as_mut()?;
        if !q.dang_quet && (x - q.x).abs().max((y - q.y).abs()) <= NGUONG {
            return None;
        }
        let moi = !std::mem::replace(&mut q.dang_quet, true);
        Some((moi, q.ngan, q.x, q.y))
    });
    let Some((moi, ngan, x1, y1)) = dang else { return false };
    gd.set_quet_x2(x);
    gd.set_quet_y2(y);
    if moi {
        crate::noi_day::quen_bam();
        gd.set_quet_x1(x1);
        gd.set_quet_y1(y1);
        gd.set_quet_ngan(ngan as i32);
    }
    true
}

/// The left button was released. A drag: the pane takes the last position, then ends it. A plain
/// click on empty space: selects nothing, like File Explorer.
/// Vừa nhả nút trái. Đang quét: ngăn lấy vị trí cuối rồi kết thúc. Chỉ bấm vào chỗ trống: bỏ chọn,
/// như File Explorer.
pub fn nha(b: &BoDieuKhien) {
    let Some((dang_quet, bo_chon, ngan)) = QUET.with(|o| o.borrow().as_ref().map(|q| (q.dang_quet, q.nen && !q.ctrl && !q.shift, q.ngan))) else { return };
    if dang_quet {
        if let Some(ui) = b.ui() {
            ui.global::<GD>().set_quet_nha(true);
        }
        return;
    }
    let cung_cho = cung_thu_muc(b);
    dung(b);
    if bo_chon && cung_cho {
        b.doi_vung_chon(ngan, |n| n.bo_chon_het());
    }
}

/// Ends the drag-select, keeping what is selected.
/// Kết thúc quét chọn, giữ những gì đang chọn.
pub fn dung(b: &BoDieuKhien) {
    QUET.with(|o| *o.borrow_mut() = None);
    if let Some(ui) = b.ui() {
        let gd = ui.global::<GD>();
        gd.set_quet_ngan(-1);
        gd.set_quet_nha(false);
    }
}

/// The pane still shows the folder the press was in (a double-click may have opened another).
/// Ngăn vẫn ở thư mục lúc nhấn (bấm đúp có thể đã mở thư mục khác).
fn cung_thu_muc(b: &BoDieuKhien) -> bool {
    QUET.with(|o| {
        let o = o.borrow();
        let t = b.trang_thai.borrow();
        o.as_ref().is_some_and(|q| t.tab_hien().ngan.get(q.ngan).is_some_and(|n| n.duong_dan() == q.thu_muc))
    })
}

pub fn noi(ui: &CuaSo, bo: &Rc<BoDieuKhien>) {
    let gd = ui.global::<GD>();
    let b = bo.clone();
    gd.on_quet_nen(move |ngan, x, y, ctrl, shift| {
        dung(&b);
        nhan(&b, ngan.max(0) as usize, (x, y), ctrl, shift, true);
    });
    let b = bo.clone();
    gd.on_xong_quet(move || dung(&b));
    let (b, ui_yeu) = (bo.clone(), ui.as_weak());
    gd.on_quet_den(move |v| {
        let Some(ui) = ui_yeu.upgrade() else { return };
        if !cung_thu_muc(&b) {
            dung(&b);
            return;
        }
        let gd = ui.global::<GD>();
        let Some((ngan, goc, ctrl)) = QUET.with(|o| o.borrow().as_ref().map(|q| (q.ngan, q.goc, q.ctrl))) else { return };
        let dong = if ngan == 1 { gd.get_dong_phai() } else { gd.get_dong_trai() };
        // Grouped rows have two heights, and the ListView only estimates where far rows are: a row
        // really on screen tells how far its coordinates are from the exact ones.
        // Dòng có nhóm có hai cỡ cao, và ListView chỉ ước lượng chỗ của dòng ở xa: một dòng đang
        // thật sự hiện cho biết toạ độ của nó lệch bao nhiêu so với toạ độ đúng.
        let lech = if v.kieu == 2 && v.neo_dong >= 0 { dinh_dong(dong.iter(), v.neo_dong as usize, v.cao, v.cao_nhom) - v.neo_y } else { 0.0 };
        let (gx, gy) = goc.unwrap_or((v.x1, v.y1 + lech));
        gd.set_quet_goc_x(gx);
        gd.set_quet_goc_y(gy - lech);
        let (x, y) = (v.x2, v.y2 + lech);
        let k = [gx.min(x), gy.min(y), gx.max(x), gy.max(y)];
        let n = b.trang_thai.borrow().tab_hien().ngan[ngan].so_hien();
        let cot = v.cot.max(1) as usize;
        let trong = match v.kieu {
            1 => trong_ds(k, cot, v.rong, v.cao, n),
            2 => trong_nhom(k, dong.iter(), cot, v.rong, v.cao, v.cao_nhom),
            _ => trong_luoi(k, cot, v.rong, v.cao, n),
        };
        let giu = QUET.with(|o| {
            let mut o = o.borrow_mut();
            let q = o.as_mut()?;
            q.goc = Some((gx, gy));
            if q.truoc.as_ref() == Some(&trong) {
                return None;
            }
            q.truoc = Some(trong.clone());
            Some(q.giu.clone())
        });
        if let Some(giu) = giu {
            b.doi_vung_chon(ngan, |n| n.chon_quet(&trong, giu, ctrl));
        }
    });
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn hang_va_luoi() {
        // Rows 10 high: 12..=35 touches rows 1, 2, 3; outside the list touches none.
        // Hàng cao 10: 12..=35 chạm hàng 1, 2, 3; ngoài danh sách thì không chạm gì.
        assert_eq!(trong_luoi([5.0, 12.0, 6.0, 35.0], 1, 0.0, 10.0, 9), [1, 2, 3]);
        assert!(trong_luoi([0.0, 95.0, 6.0, 200.0], 1, 0.0, 10.0, 9).is_empty());
        assert!(trong_luoi([0.0, -20.0, 6.0, -5.0], 1, 0.0, 10.0, 9).is_empty());
        assert_eq!(trong_luoi([0.0, -20.0, 6.0, 500.0], 1, 0.0, 10.0, 3), [0, 1, 2]);
        // 3 columns 20 wide, 8 items: the last cell does not exist; right of the grid: nothing.
        // 3 cột rộng 20, 8 mục: ô cuối không có; bên phải lưới: không có gì.
        assert_eq!(trong_luoi([25.0, 12.0, 45.0, 29.0], 3, 20.0, 10.0, 8), [4, 5, 7]);
        assert!(trong_luoi([61.0, 0.0, 80.0, 29.0], 3, 20.0, 10.0, 8).is_empty());
    }

    #[test]
    fn danh_sach_theo_cot() {
        assert_eq!(trong_ds([10.0, 12.0, 30.0, 25.0], 3, 20.0, 10.0, 5), [1, 2, 4]);
    }

    #[test]
    fn co_nhom() {
        let d = |la_nhom, dau, so_o| DongGD { la_nhom, dau, so_o, ..Default::default() };
        // Header 0..15, rows 15..25, 25..35, header 35..50, row 50..60.
        // Tiêu đề 0..15, hàng 15..25, 25..35, tiêu đề 35..50, hàng 50..60.
        let hang = [d(true, 0, 0), d(false, 0, 1), d(false, 1, 1), d(true, 0, 0), d(false, 2, 1)];
        let thu = |a, b| trong_nhom([0.0, a, 1.0, b], hang.iter().cloned(), 1, 0.0, 10.0, 15.0);
        assert!(thu(2.0, 14.0).is_empty());
        assert_eq!(thu(26.0, 55.0), [1, 2]);
        assert!(thu(36.0, 49.0).is_empty());
        assert_eq!(dinh_dong(hang.iter().cloned(), 4, 10.0, 15.0), 50.0);
        let o = [d(true, 0, 0), d(false, 0, 3), d(false, 3, 2)];
        assert_eq!(trong_nhom([25.0, 16.0, 45.0, 30.0], o.iter().cloned(), 3, 20.0, 10.0, 15.0), [1, 2, 4]);
    }
}
