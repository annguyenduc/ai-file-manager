//! Windows 11-style context menu (drawn by Slint: ui/menu_chuot_phai.slint).
//!
//! Like File Explorer 11: a top row of icon buttons (Cut, Copy, Rename, Copy path, Delete), then
//! the common commands (Open, Open with ▸, Open in new tab / other pane, Open file location,
//! Pin / Unpin, Compress ▸, Properties; on empty space View ▸, Sort by ▸, Group by ▸, Refresh,
//! Paste, Undo / Redo, New ▸, Open in Terminal, Properties) and "Show more options", which opens
//! the classic Windows menu (src/menu_phai.rs) at the same place. Shift+right-click and Shift+F10
//! open the classic menu directly (with the extended verbs), as in Windows 11.
//!
//! Commands are strings sent back by the UI (`GD.menu_chon`): "dt:<verb>" (verbs the app does
//! itself, with Undo, else Windows), "verb:<verb>" (Windows verb), "app:<n>" (LenhApp),
//! "tep:<command>" (command bar), "xem:<k>", "sx:<column>:<desc>", "nhom:<k>", "moi:<k>",
//! "moi_loai:<i>", "mo_bang:<i>", "trang_chu:<command>", "ghim", "terminal", "co_dien".
//!
//! Bảng chọn chuột phải kiểu Windows 11 (Slint vẽ: ui/menu_chuot_phai.slint).
//!
//! Như File Explorer 11: hàng nút biểu tượng đầu (Cắt, Chép, Đổi tên, Sao chép đường dẫn, Xoá),
//! rồi các lệnh thường dùng (Mở, Mở bằng ▸, Mở trong tab mới / ngăn kia, Mở vị trí tệp, Ghim /
//! Bỏ ghim, Nén ▸, Thuộc tính; ở chỗ trống: Xem ▸, Sắp xếp theo ▸, Nhóm theo ▸, Làm mới, Dán,
//! Hoàn tác / Làm lại, Mới ▸, Mở trong Terminal, Thuộc tính) và "Hiện thêm tuỳ chọn", mở bảng
//! cổ điển của Windows (src/menu_phai.rs) ngay chỗ đó. Shift+chuột phải và Shift+F10 mở thẳng
//! bảng cổ điển (có động từ mở rộng), như Windows 11.
//!
//! Lệnh là chuỗi giao diện gửi về (`GD.menu_chon`): "dt:<động từ>" (động từ ứng dụng tự làm,
//! có Hoàn tác, không thì Windows), "verb:<động từ>" (động từ Windows), "app:<n>" (LenhApp),
//! "tep:<lệnh>" (thanh lệnh), "xem:<k>", "sx:<cột>:<giảm>", "nhom:<k>", "moi:<k>",
//! "moi_loai:<i>", "mo_bang:<i>", "trang_chu:<lệnh>", "ghim", "terminal", "co_dien".

use crate::dieu_khien::BoDieuKhien;
use crate::menu_phai::{self, DinhTuyen, KieuMenu, LenhApp, MucMenu, NoiBam, YeuCau};
use crate::{bang_tam, che_do, lenh_tep, trang_ao, CuaSo, MucMenuGD, GD};
use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Glyphs (Segoe Fluent Icons, same set as ui/bieu_tuong.slint).
/// Ký hiệu (Segoe Fluent Icons, cùng bộ với ui/bieu_tuong.slint).
mod kh {
    pub const CAT: &str = "\u{E8C6}";
    pub const CHEP: &str = "\u{E8C8}";
    pub const DOI_TEN: &str = "\u{E8AC}";
    pub const LIEN_KET: &str = "\u{E71B}";
    pub const XOA: &str = "\u{E74D}";
    pub const MO: &str = "\u{E8E5}";
    pub const MO_BANG: &str = "\u{E7AC}";
    pub const GHIM: &str = "\u{E718}";
    pub const BO_GHIM: &str = "\u{E77A}";
    pub const NEN: &str = "\u{F012}";
    pub const THONG_TIN: &str = "\u{E946}";
    pub const THEM: &str = "\u{E712}";
    pub const XEM: &str = "\u{E8A9}";
    pub const SAP_XEP: &str = "\u{E8CB}";
    pub const NHOM: &str = "\u{F168}";
    pub const TAI_LAI: &str = "\u{E72C}";
    pub const DAN: &str = "\u{E77F}";
    pub const HOAN_TAC: &str = "\u{E7A7}";
    pub const LAM_LAI: &str = "\u{E7A6}";
    pub const MOI: &str = "\u{E710}";
    pub const DONG_LENH: &str = "\u{E756}";
    pub const HUY: &str = "\u{E711}";
    pub const THU_MUC_MOI: &str = "\u{E8F4}";
    pub const TEP_MOI: &str = "\u{E8E5}";
    pub const UNG_DUNG: &str = "\u{E71D}";
}

/// A program offered under "Open with" (SHAssocEnumHandlers).
/// Một chương trình trong "Mở bằng" (SHAssocEnumHandlers).
struct MoBang {
    ten: String,
    hinh: Image,
    xu_ly: windows::Win32::UI::Shell::IAssocHandler,
}

struct DangMo {
    yc: YeuCau,
    mo_bang: Vec<MoBang>,
}

thread_local! {
    static DANG: RefCell<Option<DangMo>> = const { RefCell::new(None) };
    static MO_HINH: [Rc<VecModel<MucMenuGD>>; 3] = Default::default();
}

fn tr(en: &'static str, vi: &'static str) -> &'static str {
    loi::ngon_ngu::tr(en, vi)
}

fn muc(ten: &str, ky_hieu: &str, phim: &str, lenh: impl Into<String>) -> MucMenuGD {
    MucMenuGD {
        ten: ten.into(),
        ky_hieu: ky_hieu.into(),
        hinh: Image::default(),
        phim: phim.into(),
        lenh: lenh.into().into(),
        loai: 0,
        duoc: true,
        chon: false,
    }
}

fn vach() -> MucMenuGD {
    MucMenuGD { loai: 1, ..muc("", "", "", "") }
}

fn con(ten: &str, ky_hieu: &str, id: &str) -> MucMenuGD {
    MucMenuGD { loai: 2, ..muc(ten, ky_hieu, "", format!("con:{id}")) }
}

fn chon(mut m: MucMenuGD, co: bool) -> MucMenuGD {
    m.chon = co;
    m
}

fn duoc(mut m: MucMenuGD, co: bool) -> MucMenuGD {
    m.duoc = co;
    m
}

/// Wires the models and callbacks (called once with the other context-menu callbacks).
/// Nối mô hình và lời gọi lại (gọi một lần cùng các lời gọi lại chuột phải khác).
pub fn noi(ui: &CuaSo, bo: &Rc<BoDieuKhien>) {
    let gd = ui.global::<GD>();
    MO_HINH.with(|m| {
        gd.set_menu_dau(ModelRc::from(m[0].clone()));
        gd.set_menu_than(ModelRc::from(m[1].clone()));
        gd.set_menu_con(ModelRc::from(m[2].clone()));
    });
    let b = bo.clone();
    gd.on_menu_chon(move |lenh| chay(&b, lenh.as_str()));
    let b = bo.clone();
    gd.on_menu_mo_con(move |i| mo_con(&b, i));
    gd.on_menu_buoc(buoc);
}

/// Opens the Windows 11-style menu for this request; `false` if it has nothing to show
/// (the caller then opens the classic menu).
/// Mở bảng chọn kiểu Windows 11 cho yêu cầu này; `false` nếu không có gì để hiện
/// (khi đó bên gọi mở bảng cổ điển).
pub fn mo(bo: &BoDieuKhien, yc: &YeuCau) -> bool {
    let Some(ui) = bo.ui() else { return false };
    let (dau, than) = dung(bo, &yc.kieu);
    if than.is_empty() {
        return false;
    }
    let (x, y) = diem_trong_cua_so(&ui, yc.diem);
    MO_HINH.with(|m| {
        m[0].set_vec(dau);
        m[1].set_vec(than);
        m[2].set_vec(Vec::new());
    });
    DANG.with(|d| *d.borrow_mut() = Some(DangMo { yc: yc.clone(), mo_bang: Vec::new() }));
    let gd = ui.global::<GD>();
    gd.set_menu_x(x);
    gd.set_menu_y(y);
    gd.set_menu_con_cua(-1);
    gd.set_menu_hien(true);
    true
}

/// Anchor of the menu in logical window coordinates: the given screen point (keyboard), else the mouse.
/// Điểm neo của bảng chọn theo toạ độ lô-gíc trong cửa sổ: điểm màn hình được cho (bàn phím), không thì chuột.
fn diem_trong_cua_so(ui: &CuaSo, diem: Option<(i32, i32)>) -> (f32, f32) {
    use windows_sys::Win32::Foundation::POINT;
    let mut p = POINT { x: 0, y: 0 };
    match diem {
        Some((x, y)) => p = POINT { x, y },
        // SAFETY: writes the cursor position into a local POINT.
        // SAFETY: ghi vị trí con trỏ vào một POINT cục bộ.
        None => unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p);
        },
    }
    if let Some(hwnd) = che_do::hwnd(ui) {
        // SAFETY: hwnd is the app's window on this thread.
        // SAFETY: hwnd là cửa sổ của ứng dụng trên luồng này.
        unsafe { windows_sys::Win32::Graphics::Gdi::ScreenToClient(hwnd as _, &mut p) };
    }
    let ty_le = ui.window().scale_factor().max(0.5);
    (p.x as f32 / ty_le, p.y as f32 / ty_le)
}

/// Top row and body of the menu for a request.
/// Hàng đầu và thân bảng chọn cho một yêu cầu.
fn dung(bo: &BoDieuKhien, kieu: &KieuMenu) -> (Vec<MucMenuGD>, Vec<MucMenuGD>) {
    match kieu {
        KieuMenu::Muc(m) => dung_muc(bo, m, kieu),
        KieuMenu::Nen { thu_muc, so_ngan } => (Vec::new(), dung_nen(bo, *so_ngan, thu_muc.as_deref())),
        KieuMenu::Tab { .. } | KieuMenu::DiaChi { .. } => {
            let than = menu_phai::cac_lenh_app(kieu)
                .into_iter()
                .map(|l| duoc(muc(&menu_phai::bo_dau_tat(l.nhan()), l.ky_hieu(), "", format!("app:{}", l as u32)), !menu_phai::lenh_bi_mo(l, kieu)))
                .collect();
            (Vec::new(), than)
        }
    }
}

fn dung_muc(bo: &BoDieuKhien, m: &MucMenu, kieu: &KieuMenu) -> (Vec<MucMenuGD>, Vec<MucMenuGD>) {
    // Recycle Bin items: Restore, Delete permanently, Properties (like File Explorer).
    // Mục trong Thùng rác: Khôi phục, Xoá vĩnh viễn, Thuộc tính (như File Explorer).
    if !m.cac.is_empty() && m.cac.iter().all(|(d, _)| crate::thung_rac::la_muc_rac(d)) {
        let than = vec![
            muc(tr("Restore", "Khôi phục"), kh::HOAN_TAC, "", "tep:rac_khoi_phuc"),
            muc(tr("Delete permanently", "Xoá vĩnh viễn"), kh::XOA, "Del", "tep:rac_xoa"),
            vach(),
            muc(tr("Properties", "Thuộc tính"), kh::THONG_TIN, "Alt+Enter", "verb:properties"),
        ];
        return (Vec::new(), than);
    }
    let ao = m.cac.iter().any(|(d, _)| menu_phai::la_ao(d));
    let mot = m.cac.len() == 1;
    let thu_muc = m.tat_ca_thu_muc();
    let o_dia = mot && m.cac[0].0.parent().is_none();
    let mut dau = Vec::new();
    if !ao {
        dau.push(duoc(muc(tr("Cut", "Cắt"), kh::CAT, "Ctrl+X", "dt:cut"), !o_dia));
        dau.push(muc(tr("Copy", "Chép"), kh::CHEP, "Ctrl+C", "dt:copy"));
        if mot && m.noi == NoiBam::DanhSach && !m.o_noi_khac {
            dau.push(muc(tr("Rename", "Đổi tên"), kh::DOI_TEN, "F2", "dt:rename"));
        }
        dau.push(muc(tr("Copy path", "Sao chép đường dẫn"), kh::LIEN_KET, "Ctrl+Shift+C", format!("app:{}", LenhApp::SaoChepDuongDan as u32)));
        dau.push(duoc(muc(tr("Delete", "Xoá"), kh::XOA, "Del", "dt:delete"), !o_dia));
    }

    let mut than = vec![muc(tr("Open", "Mở"), kh::MO, "Enter", "dt:open")];
    // Open with: files only (the programs come from Windows when the submenu opens).
    // Mở bằng: chỉ cho tệp (chương trình lấy từ Windows khi mở bảng con).
    if !ao && !thu_muc && m.cac.iter().all(|(_, tm)| !tm) {
        than.push(con(tr("Open with", "Mở bằng"), kh::MO_BANG, "mo_bang"));
    }
    for l in menu_phai::cac_lenh_app(&KieuMenu::Muc(m.clone())) {
        if l != LenhApp::SaoChepDuongDan {
            than.push(muc(&menu_phai::bo_dau_tat(l.nhan()), l.ky_hieu(), "", format!("app:{}", l as u32)));
        }
    }
    // Home: remove the item from Recent / Quick access (also the × on the page).
    // Trang chủ: gỡ mục khỏi Gần đây / Truy cập nhanh (cũng là dấu × trên trang).
    if let Some(go) = go_trang_chu(bo, m) {
        than.push(go);
    }
    if mot && thu_muc && !ao && !o_dia {
        let da_ghim = bo.da_ghim(&m.cac[0].0);
        let (ten, ky) = if da_ghim { (tr("Unpin from Quick access", "Bỏ ghim khỏi Truy cập nhanh"), kh::BO_GHIM) } else { (tr("Pin to Quick access", "Ghim vào Truy cập nhanh"), kh::GHIM) };
        than.push(muc(ten, ky, "", "ghim"));
    }
    // Compress / Extract use the app's own commands (with Undo), on the pane's selection.
    // Nén / Giải nén dùng lệnh của ứng dụng (có Hoàn tác), trên vùng chọn của ngăn.
    if m.noi == NoiBam::DanhSach && m.la_vung_chon && !ao {
        let la_zip = mot && m.cac[0].0.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"));
        if la_zip {
            than.push(muc(tr("Extract All…", "Giải nén tất cả…"), kh::NEN, "", "tep:giai_nen"));
        }
        than.push(con(tr("Compress to", "Nén thành"), kh::NEN, "nen"));
    }
    if !ao {
        than.push(vach());
        than.push(muc(tr("Properties", "Thuộc tính"), kh::THONG_TIN, "Alt+Enter", "verb:properties"));
    }
    let _ = kieu;
    than.push(vach());
    than.push(muc(tr("Show more options", "Hiện thêm tuỳ chọn"), kh::THEM, "Shift+F10", "co_dien"));
    (dau, than)
}

/// "Remove from Recent" / "Unpin" / "Remove from Quick access" for one item on Home.
/// "Gỡ khỏi Gần đây" / "Bỏ ghim" / "Gỡ khỏi Truy cập nhanh" cho một mục ở Trang chủ.
fn go_trang_chu(bo: &BoDieuKhien, m: &MucMenu) -> Option<MucMenuGD> {
    if m.noi != NoiBam::DanhSach || m.cac.len() != 1 {
        return None;
    }
    let t = bo.trang_thai.borrow();
    let ngan = &t.tab_hien().ngan[m.so_ngan];
    if ngan.vi_tri_ao() != Some(loi::vi_tri_ao::ViTriAo::TrangChu) {
        return None;
    }
    let hang = ngan.chon()?;
    let phu = ngan.muc_chon()?.phu.as_ref()?;
    let ten = if phu.khoi == trang_ao::KHOI_SAU {
        tr("Remove from Recent", "Gỡ khỏi Gần đây")
    } else if phu.ghim {
        tr("Unpin from Quick access", "Bỏ ghim khỏi Truy cập nhanh")
    } else {
        tr("Remove from Quick access", "Gỡ khỏi Truy cập nhanh")
    };
    Some(muc(ten, kh::HUY, "", format!("trang_chu:go:{hang}")))
}

fn dung_nen(bo: &BoDieuKhien, so_ngan: usize, thu_muc: Option<&Path>) -> Vec<MucMenuGD> {
    let that = thu_muc.is_some();
    let thung_rac = bo.trang_thai.borrow().tab_hien().ngan[so_ngan.min(1)].vi_tri_ao() == Some(loi::ViTriAo::ThungRac);
    let mut than = vec![
        con(tr("View", "Xem"), kh::XEM, "xem"),
        con(tr("Sort by", "Sắp xếp theo"), kh::SAP_XEP, "sx"),
        con(tr("Group by", "Nhóm theo"), kh::NHOM, "nhom"),
        muc(&menu_phai::bo_dau_tat(LenhApp::LamMoi.nhan()), kh::TAI_LAI, "F5", format!("app:{}", LenhApp::LamMoi as u32)),
    ];
    if that {
        than.push(vach());
        than.push(muc(tr("Paste", "Dán"), kh::DAN, "Ctrl+V", "dt:paste"));
        than.push(muc(tr("Undo", "Hoàn tác"), kh::HOAN_TAC, "Ctrl+Z", "tep:hoan_tac"));
        than.push(muc(tr("Redo", "Làm lại"), kh::LAM_LAI, "Ctrl+Y", "tep:lam_lai"));
        than.push(vach());
        than.push(con(tr("New", "Mới"), kh::MOI, "moi"));
        than.push(vach());
        than.push(muc(tr("Open in Terminal", "Mở trong Terminal"), kh::DONG_LENH, "", "terminal"));
        than.push(muc(tr("Properties", "Thuộc tính"), kh::THONG_TIN, "Alt+Enter", "verb:properties"));
        than.push(vach());
        than.push(muc(tr("Show more options", "Hiện thêm tuỳ chọn"), kh::THEM, "Shift+F10", "co_dien"));
    }
    if thung_rac {
        than.push(vach());
        than.push(muc(tr("Empty Recycle Bin", "Dọn sạch Thùng rác"), kh::XOA, "", "tep:rac_don"));
    }
    than
}

/// Fills the submenu of body row `i` and opens it.
/// Lấp bảng con của hàng `i` trong thân rồi mở nó.
fn mo_con(bo: &BoDieuKhien, i: i32) {
    let Some(ui) = bo.ui() else { return };
    let gd = ui.global::<GD>();
    if gd.get_menu_con_cua() == i {
        return;
    }
    let lenh = MO_HINH.with(|m| usize::try_from(i).ok().and_then(|i| m[1].row_data(i)).map(|r| r.lenh.to_string()));
    let Some(id) = lenh.as_deref().and_then(|l| l.strip_prefix("con:")) else { return };
    let ngan = if gd.get_ngan_hoat_dong() == 1 { gd.get_ngan_phai() } else { gd.get_ngan_trai() };
    let ds: Vec<MucMenuGD> = match id {
        "xem" => [
            (tr("Large icons", "Biểu tượng lớn"), 2, "\u{E8A9}"),
            (tr("Medium icons", "Biểu tượng vừa"), 4, "\u{F0E2}"),
            (tr("Small icons", "Biểu tượng nhỏ"), 5, "\u{E71D}"),
            (tr("List", "Danh sách"), 3, "\u{EA37}"),
            (tr("Details", "Chi tiết"), 0, "\u{E8FD}"),
            (tr("Tiles", "Ô"), 6, "\u{ECA5}"),
            (tr("Compact details", "Chi tiết gọn"), 1, "\u{EA37}"),
        ]
        .into_iter()
        .map(|(ten, k, ky)| chon(muc(ten, ky, "", format!("xem:{k}")), ngan.kieu == k))
        .collect(),
        "sx" => {
            let mut v: Vec<MucMenuGD> = [
                (tr("Name", "Tên"), 0),
                (tr("Date modified", "Ngày sửa đổi"), 1),
                (tr("Type", "Loại"), 2),
                (tr("Size", "Kích thước"), 3),
                (tr("Date created", "Ngày tạo"), 4),
            ]
            .into_iter()
            .map(|(ten, c)| chon(muc(ten, "", "", format!("sx:{c}:{}", u8::from(ngan.giam))), ngan.cot == c))
            .collect();
            v.push(vach());
            v.push(chon(muc(tr("Ascending", "Tăng dần"), "", "", format!("sx:{}:0", ngan.cot)), !ngan.giam));
            v.push(chon(muc(tr("Descending", "Giảm dần"), "", "", format!("sx:{}:1", ngan.cot)), ngan.giam));
            v
        }
        "nhom" => [tr("(None)", "(Không)"), tr("Name", "Tên"), tr("Date modified", "Ngày sửa đổi"), tr("Type", "Loại"), tr("Size", "Kích thước")]
            .into_iter()
            .enumerate()
            .map(|(k, ten)| chon(muc(ten, "", "", format!("nhom:{k}")), gd.get_nhom_theo() == k as i32))
            .collect(),
        "moi" => {
            let mut v = vec![
                muc(tr("Folder", "Thư mục"), kh::THU_MUC_MOI, "Ctrl+Shift+N", "moi:0"),
                muc(tr("Text document", "Tệp văn bản"), kh::TEP_MOI, ".txt", "moi:1"),
                muc("Markdown", kh::TEP_MOI, ".md", "moi:2"),
                muc("CSV", kh::TEP_MOI, ".csv", "moi:3"),
            ];
            let loai = gd.get_loai_moi();
            if loai.row_count() > 0 {
                v.push(vach());
            }
            for (j, l) in loai.iter().enumerate() {
                v.push(muc(&l.ten, kh::TEP_MOI, &l.duoi, format!("moi_loai:{j}")));
            }
            v
        }
        "nen" => vec![muc(tr("ZIP file", "Tệp ZIP"), kh::NEN, "", "tep:nen_zip")],
        "mo_bang" => {
            let cac = DANG.with(|d| match d.borrow().as_ref().map(|d| &d.yc.kieu) {
                Some(KieuMenu::Muc(m)) => m.duong(),
                _ => Vec::new(),
            });
            let ds = cac.first().map(|d| chuong_trinh_mo(d)).unwrap_or_default();
            let mut v: Vec<MucMenuGD> = ds
                .iter()
                .enumerate()
                .map(|(j, p)| {
                    let mut r = muc(&p.ten, kh::UNG_DUNG, "", format!("mo_bang:{j}"));
                    r.hinh = p.hinh.clone();
                    r
                })
                .collect();
            DANG.with(|d| {
                if let Some(d) = d.borrow_mut().as_mut() {
                    d.mo_bang = ds;
                }
            });
            if !v.is_empty() {
                v.push(vach());
            }
            v.push(muc(tr("Choose another app", "Chọn ứng dụng khác"), "", "", "verb:openas"));
            v
        }
        _ => return,
    };
    MO_HINH.with(|m| m[2].set_vec(ds));
    gd.set_menu_con_cua(i);
}

/// Next selectable row (not a separator, enabled) from `tu`, wrapping around; -1 if none.
/// Hàng chọn được kế tiếp (không phải vạch, đang bật) từ `tu`, quay vòng; -1 nếu không có.
fn buoc(tu: i32, huong: i32, o_con: bool) -> i32 {
    MO_HINH.with(|m| {
        let ds = &m[if o_con { 2 } else { 1 }];
        let n = ds.row_count() as i32;
        if n == 0 {
            return -1;
        }
        let mut i = if tu < 0 && huong < 0 { n } else { tu };
        for _ in 0..n {
            i = (i + huong).rem_euclid(n);
            if ds.row_data(i as usize).is_some_and(|r| r.loai != 1 && r.duoc) {
                return i;
            }
        }
        -1
    })
}

/// Runs a chosen command (the UI has already closed the menu).
/// Chạy lệnh vừa chọn (giao diện đã đóng bảng chọn).
fn chay(bo: &BoDieuKhien, lenh: &str) {
    let Some(dang) = DANG.with(|d| d.borrow_mut().take()) else { return };
    let kieu = &dang.yc.kieu;
    let ui = bo.ui();
    let (ten, gia_tri) = lenh.split_once(':').unwrap_or((lenh, ""));
    let so = |s: &str| s.parse::<i32>().unwrap_or(0);
    match ten {
        "co_dien" => menu_phai::gui_co_dien(bo, YeuCau { shift: false, ..dang.yc.clone() }),
        "dt" => {
            let dt = menu_phai::dinh_tuyen_theo(gia_tri, kieu);
            if dt == DinhTuyen::Shell {
                if gia_tri == "open" {
                    goi_windows(bo, kieu, None);
                } else {
                    goi_windows(bo, kieu, Some(gia_tri));
                }
            } else {
                menu_phai::lam_dinh_tuyen(bo, dt, kieu);
            }
        }
        "verb" => goi_windows(bo, kieu, Some(gia_tri)),
        "app" => {
            if let Some(l) = LenhApp::tu_so(so(gia_tri) as u32) {
                menu_phai::lam_app(bo, l, kieu);
            }
        }
        "tep" => lenh_tep::lenh(bo, gia_tri),
        "trang_chu" => bo.lenh_trang_chu(gia_tri),
        "ghim" => ghim(bo, kieu),
        "terminal" => {
            if let KieuMenu::Nen { thu_muc: Some(d), .. } = kieu {
                mo_terminal(bo, d);
            }
        }
        "mo_bang" => {
            let cac = match kieu {
                KieuMenu::Muc(m) => m.duong(),
                _ => Vec::new(),
            };
            if let Some(p) = usize::try_from(so(gia_tri)).ok().and_then(|j| dang.mo_bang.get(j)) {
                mo_bang(bo, &p.xu_ly, &cac);
            }
        }
        _ => {
            let Some(ui) = ui else { return };
            let gd = ui.global::<GD>();
            match ten {
                "xem" => gd.invoke_doi_kieu_xem(so(gia_tri)),
                "sx" => {
                    let (c, g) = gia_tri.split_once(':').unwrap_or((gia_tri, "0"));
                    gd.invoke_dat_sap_xep(so(c), g == "1");
                }
                "nhom" => gd.invoke_dat_nhom(so(gia_tri)),
                "moi" => gd.invoke_tao_moi(so(gia_tri)),
                "moi_loai" => gd.invoke_tao_moi_loai(so(gia_tri)),
                _ => {}
            }
        }
    }
}

/// Runs a Windows verb (or the default command when `dong_tu` is `None`) on the menu's items or folder.
/// Chạy một động từ của Windows (hoặc lệnh mặc định khi `dong_tu` là `None`) trên các mục / thư mục của bảng chọn.
fn goi_windows(bo: &BoDieuKhien, kieu: &KieuMenu, dong_tu: Option<&str>) {
    if bang_tam::la_noi_bo() {
        println!("[menu_moi] dong_tu={}", dong_tu.unwrap_or("(mac dinh)"));
        return bo.bao(tr("Test mode: Windows commands are not run.", "Chế độ tự thử: không chạy lệnh của Windows."));
    }
    let (cac, nen) = match kieu {
        KieuMenu::Muc(m) => (m.duong(), None),
        KieuMenu::Nen { thu_muc: Some(d), .. } => (Vec::new(), Some(d.clone())),
        _ => return,
    };
    match menu_phai::chay_dong_tu(bo, &cac, nen.as_deref(), dong_tu) {
        Ok(()) => menu_phai::hen_lam_moi(),
        Err(e) => bo.bao(&e),
    }
}

/// Pin / unpin one folder to Quick access (the pane's selection goes through the app's command).
/// Ghim / bỏ ghim một thư mục vào Truy cập nhanh (vùng chọn của ngăn đi qua lệnh của ứng dụng).
fn ghim(bo: &BoDieuKhien, kieu: &KieuMenu) {
    let KieuMenu::Muc(m) = kieu else { return };
    if m.noi == NoiBam::DanhSach && m.la_vung_chon {
        return bo.doi_ghim_chon();
    }
    let Some((d, _)) = m.cac.first() else { return };
    let dong_tu = if bo.da_ghim(d) { "unpinfromhome" } else { "pintohome" };
    goi_windows(bo, kieu, Some(dong_tu));
    // Windows updates Quick access a moment later: re-read the pins then.
    // Windows cập nhật Truy cập nhanh sau một chút: lúc đó đọc lại thư mục ghim.
    slint::Timer::single_shot(std::time::Duration::from_millis(400), || {
        if let Some(bo) = crate::dieu_khien::bo_hien_tai() {
            bo.lam_moi_ghim();
        }
    });
}

/// "Open in Terminal": Windows Terminal in this folder, else PowerShell.
/// "Mở trong Terminal": Windows Terminal tại thư mục này, không có thì PowerShell.
fn mo_terminal(bo: &BoDieuKhien, thu_muc: &Path) {
    if bang_tam::la_noi_bo() {
        println!("[menu_moi] terminal {}", thu_muc.display());
        return;
    }
    let wt = std::process::Command::new("wt.exe").arg("-d").arg(thu_muc).spawn();
    if wt.is_err() {
        if let Err(e) = std::process::Command::new("powershell.exe").current_dir(thu_muc).spawn() {
            bo.bao(&loi::trf!("Couldn't open a terminal ({}).", "Không mở được cửa sổ dòng lệnh ({}).", e));
        }
    }
}

/// Programs Windows recommends for this file type (Open with), with their icons.
/// Các chương trình Windows gợi ý cho loại tệp này (Mở bằng), kèm biểu tượng.
fn chuong_trinh_mo(tep: &Path) -> Vec<MoBang> {
    use windows::core::{HSTRING, PWSTR};
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{SHAssocEnumHandlers, ASSOC_FILTER_RECOMMENDED, IAssocHandler};
    let Some(duoi) = tep.extension().map(|e| format!(".{}", e.to_string_lossy())) else { return Vec::new() };
    let _com = menu_phai::shell::Com::moi();
    let chuoi = |p: PWSTR| -> String {
        if p.is_null() {
            return String::new();
        }
        // SAFETY: p is a CoTaskMem string returned by the handler; freed right after reading.
        // SAFETY: p là chuỗi CoTaskMem do trình xử lý trả; giải phóng ngay sau khi đọc.
        unsafe {
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            s
        }
    };
    let mut ra = Vec::new();
    // SAFETY: plain COM calls on this STA thread; out-pointers are locals.
    // SAFETY: lời gọi COM thường trên luồng STA này; con trỏ ra là biến cục bộ.
    unsafe {
        let Ok(ds) = SHAssocEnumHandlers(&HSTRING::from(duoi), ASSOC_FILTER_RECOMMENDED) else { return ra };
        loop {
            let mut mot: [Option<IAssocHandler>; 1] = [None];
            let mut n = 0u32;
            if ds.Next(&mut mot, Some(&mut n)).is_err() || n == 0 {
                break;
            }
            let Some(h) = mot[0].take() else { break };
            let ten = h.GetUIName().map(chuoi).unwrap_or_default();
            if ten.is_empty() {
                continue;
            }
            let mut p = PWSTR::null();
            let mut chi_so = 0i32;
            let bt = if h.GetIconLocation(&mut p, &mut chi_so).is_ok() { chuoi(p) } else { String::new() };
            let exe = h.GetName().map(chuoi).unwrap_or_default();
            let hinh = [bt, exe]
                .iter()
                .map(|s| PathBuf::from(std::env::var("SystemRoot").map(|r| s.replace("%SystemRoot%", &r)).unwrap_or_else(|_| s.clone())))
                .find(|d| d.is_file())
                .and_then(|d| crate::hicon::lay_he_thong(crate::hicon::NguonBieuTuong::Duong(&d), false, 0))
                .map(Image::from_rgba8)
                .unwrap_or_default();
            ra.push(MoBang { ten, hinh, xu_ly: h });
            if ra.len() >= 12 {
                break;
            }
        }
    }
    ra
}

/// Opens the items with the chosen program.
/// Mở các mục bằng chương trình đã chọn.
fn mo_bang(bo: &BoDieuKhien, xu_ly: &windows::Win32::UI::Shell::IAssocHandler, cac: &[PathBuf]) {
    if bang_tam::la_noi_bo() {
        println!("[menu_moi] mo_bang so_muc={}", cac.len());
        return;
    }
    match menu_phai::shell::du_lieu_cua(cac) {
        // SAFETY: COM call with a live data object on this STA thread.
        // SAFETY: lời gọi COM với đối tượng dữ liệu còn sống trên luồng STA này.
        Ok(dl) => {
            if let Err(e) = unsafe { xu_ly.Invoke(&dl) } {
                bo.bao(&loi::trf!("Couldn't open with this app ({}).", "Không mở được bằng ứng dụng này ({}).", e.message()));
            }
        }
        Err(e) => bo.bao(&e),
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn buoc_bo_qua_vach_va_muc_tat() {
        MO_HINH.with(|m| {
            m[1].set_vec(vec![muc("a", "", "", "x"), vach(), duoc(muc("b", "", "", "y"), false), muc("c", "", "", "z")]);
        });
        assert_eq!(buoc(-1, 1, false), 0);
        assert_eq!(buoc(0, 1, false), 3);
        assert_eq!(buoc(3, 1, false), 0);
        assert_eq!(buoc(-1, -1, false), 3);
        assert_eq!(buoc(0, -1, false), 3);
        MO_HINH.with(|m| m[2].set_vec(Vec::new()));
        assert_eq!(buoc(-1, 1, true), -1);
    }
}
