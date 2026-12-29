//! The right-click menu, drawn by Slint (ui/menu_chuot_phai.slint): ONE menu for everything.
//!
//! A top row of icon buttons (Cut, Copy, Rename, Copy path, Share, Delete), then groups: open (Open,
//! Open with ▸, Edit, Print, new tab / other pane…), pin, compress (ZIP, WinRAR ▸, 7-Zip ▸), other
//! apps, Windows (Send to ▸, Create shortcut, Give access to ▸…), Properties. Empty space: View ▸,
//! Sort by ▸, Group by ▸, Refresh, Paste, Undo / Redo, New ▸, Terminal, then the same last groups.
//!
//! The commands of Windows and other apps come from src/menu_shell.rs (own thread) and are sorted by
//! src/menu_xep.rs. The menu opens when they are ready, or after `CHO_SHELL` with a "loading" row that
//! they replace. Shift held (Shift+right-click, Shift+F10) adds the extended verbs.
//!
//! Commands are strings sent back by the UI (`GD.menu_chon`): "dt:<verb>" (verbs the app does
//! itself, with Undo, else Windows), "verb:<verb>" (Windows verb), "w:<offset>" (command of
//! menu_shell), "app:<n>" (LenhApp), "tep:<command>" (command bar), "xem:<k>", "sx:<column>:<desc>",
//! "nhom:<k>", "moi:<k>", "moi_loai:<i>", "mo_bang:<i>", "trang_chu:<command>", "ghim", "terminal",
//! "cua_so_moi".
//! Rows that open a submenu carry "con:<id>" ("con:w<n>": submenu n of menu_shell).
//!
//! Bảng chuột phải do Slint vẽ (ui/menu_chuot_phai.slint): MỘT bảng cho mọi thứ.
//!
//! Hàng nút biểu tượng đầu (Cắt, Chép, Đổi tên, Sao chép đường dẫn, Chia sẻ, Xoá), rồi các nhóm: mở
//! (Mở, Mở bằng ▸, Sửa, In, tab mới / ngăn kia…), ghim, nén (ZIP, WinRAR ▸, 7-Zip ▸), ứng dụng khác,
//! Windows (Gửi tới ▸, Tạo lối tắt, Cấp quyền truy cập ▸…), Thuộc tính. Chỗ trống: Xem ▸, Sắp xếp
//! theo ▸, Nhóm theo ▸, Làm mới, Dán, Hoàn tác / Làm lại, Mới ▸, Terminal, rồi các nhóm cuối như trên.
//!
//! Lệnh của Windows và ứng dụng khác lấy từ src/menu_shell.rs (luồng riêng), xếp nhóm ở
//! src/menu_xep.rs. Bảng mở khi đã có chúng, hoặc sau `CHO_SHELL` với một dòng "đang tải" rồi thay vào.
//! Giữ Shift (Shift+chuột phải, Shift+F10) thì thêm động từ mở rộng.
//!
//! Lệnh là chuỗi giao diện gửi về (`GD.menu_chon`): "dt:<động từ>" (động từ ứng dụng tự làm, có Hoàn
//! tác, không thì Windows), "verb:<động từ>" (động từ Windows), "w:<độ lệch>" (lệnh của menu_shell),
//! "app:<n>" (LenhApp), "tep:<lệnh>" (thanh lệnh), "xem:<k>", "sx:<cột>:<giảm>", "nhom:<k>", "moi:<k>",
//! "moi_loai:<i>", "mo_bang:<i>", "trang_chu:<lệnh>", "ghim", "terminal", "cua_so_moi". Hàng mở bảng con mang
//! "con:<mã>" ("con:w<n>": bảng con n của menu_shell).

use crate::dieu_khien::BoDieuKhien;
use crate::menu_phai::{self, DinhTuyen, KieuMenu, LenhApp, MucMenu, NoiBam, YeuCau};
use crate::menu_shell::{DeTai, MucShell, Phien, TuShell};
use crate::menu_xep::{self, NguCanh, Nhom};
use crate::{bang_tam, che_do, lenh_tep, trang_ao, CuaSo, MucMenuGD, GD};
use slint::{ComponentHandle, Image, Model, ModelRc, Timer, TimerMode, VecModel};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

/// The menu waits this long for the commands of Windows before opening without them.
/// Bảng chờ lệnh của Windows chừng này rồi mở trước.
const CHO_SHELL: Duration = Duration::from_millis(220);
/// Clicks are ignored this long after rows were added under the mouse.
/// Bỏ qua cú bấm chừng này sau khi các hàng được thêm vào dưới con trỏ.
const KHOA_BAM: Duration = Duration::from_millis(350);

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
    pub const CHIA_SE: &str = "\u{E72D}";
    pub const LUI: &str = "\u{E96F}";
    pub const XEM: &str = "\u{E8A9}";
    pub const SAP_XEP: &str = "\u{E8CB}";
    pub const NHOM: &str = "\u{F168}";
    pub const TAI_LAI: &str = "\u{E72C}";
    pub const DAN: &str = "\u{E77F}";
    pub const HOAN_TAC: &str = "\u{E7A7}";
    pub const LAM_LAI: &str = "\u{E7A6}";
    pub const MOI: &str = "\u{E710}";
    pub const DONG_LENH: &str = "\u{E756}";
    pub const CUA_SO: &str = "\u{E8A7}";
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
    ma: u64,
    yc: YeuCau,
    mo_bang: Vec<MoBang>,
    phien: Option<Phien>,
    /// Commands of Windows and other apps; `None`: still loading. / Lệnh của Windows và ứng dụng khác; `None`: đang tải.
    shell: Option<Vec<MucShell>>,
    hien: bool,
    /// Open submenus of menu_shell, outermost first: (number, items). / Các bảng con của menu_shell đang mở, ngoài cùng trước: (số, mục).
    con: Vec<(usize, Vec<MucShell>)>,
}

impl DangMo {
    /// Verb of a command of menu_shell. / Động từ của một lệnh của menu_shell.
    fn dong_tu(&self, lech: u32) -> String {
        let tat_ca = self.shell.iter().flatten().chain(self.con.iter().flat_map(|c| &c.1));
        tat_ca.filter(|m| m.lech == Some(lech)).map(|m| m.dong_tu.clone()).next().unwrap_or_default()
    }
}

thread_local! {
    static DANG: RefCell<Option<DangMo>> = const { RefCell::new(None) };
    static MO_HINH: [Rc<VecModel<MucMenuGD>>; 3] = Default::default();
    static SO_LAN: Cell<u64> = const { Cell::new(0) };
    static HEN_HIEN: Timer = Timer::default();
    static HEN_KHOA: Timer = Timer::default();
    /// Commands running: whether the folder is listed again when they end.
    /// Lệnh đang chạy: xong thì có liệt kê lại thư mục không.
    static DANG_CHAY: RefCell<HashMap<u64, bool>> = RefCell::default();
    /// Script `menu-windows:1`: test mode also lists the commands of Windows (never runs them).
    /// Kịch bản `menu-windows:1`: chế độ thử cũng liệt kê lệnh của Windows (không bao giờ chạy).
    static SHELL_KHI_THU: Cell<bool> = const { Cell::new(false) };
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
    gd.on_menu_vao_con(vao_con);
    gd.on_menu_dong(|| {
        DANG.with(|d| d.borrow_mut().take());
    });
}

pub fn dat_shell_khi_thu(bat: bool) {
    SHELL_KHI_THU.with(|s| s.set(bat));
}

/// Opens the menu for this request. / Mở bảng chọn cho yêu cầu này.
pub fn mo(bo: &BoDieuKhien, yc: &YeuCau) {
    let Some(ui) = bo.ui() else { return };
    let gd = ui.global::<GD>();
    gd.set_menu_hien(false);
    let (x, y) = diem_trong_cua_so(&ui, yc.diem);
    gd.set_menu_x(x);
    gd.set_menu_y(y);
    let ma = SO_LAN.with(|s| {
        s.set(s.get() + 1);
        s.get()
    });
    let de_tai = de_tai(bo, yc).filter(|_| !bang_tam::la_noi_bo() || SHELL_KHI_THU.with(|s| s.get()));
    // The answer comes through the event loop, so after `DANG` is set below.
    // Câu trả lời về qua vòng sự kiện, nên luôn sau khi `DANG` được đặt ở dưới.
    let phien = de_tai.and_then(|dt| {
        Phien::moi(dt, move |t| {
            let _ = slint::invoke_from_event_loop(move || tu_shell(ma, t));
        })
    });
    let cho = phien.is_some();
    DANG.with(|d| *d.borrow_mut() = Some(DangMo { ma, yc: yc.clone(), mo_bang: Vec::new(), phien, shell: None, hien: false, con: Vec::new() }));
    if cho {
        HEN_HIEN.with(|h| h.start(TimerMode::SingleShot, CHO_SHELL, move || hien(ma)));
    } else {
        hien(ma);
    }
}

/// What menu_shell builds for this request, if Windows has a menu there.
/// Cái mà menu_shell dựng cho yêu cầu này, nếu Windows có bảng chọn ở đó.
fn de_tai(bo: &BoDieuKhien, yc: &YeuCau) -> Option<DeTai> {
    let hwnd = bo.ui().and_then(|ui| che_do::hwnd(&ui)).unwrap_or(0);
    let (cac, nen, doi_ten) = match &yc.kieu {
        KieuMenu::Muc(m) if m.cac.is_empty() || m.cac.iter().any(|(d, _)| crate::thung_rac::la_muc_rac(d) || crate::thiet_bi::la(d) || d.to_string_lossy().starts_with("tim:")) => return None,
        KieuMenu::Muc(m) => (m.duong(), None, m.noi != NoiBam::DieuHuong),
        KieuMenu::Nen { thu_muc: Some(d), .. } => (Vec::new(), Some(d.clone()), false),
        _ => return None,
    };
    Some(DeTai { cac, nen, hwnd, doi_ten, mo_rong: yc.shift })
}

/// Fills the menu (first time or again) and shows it. / Lấp bảng (lần đầu hay lấp lại) rồi hiện.
fn hien(ma: u64) {
    let Some(bo) = crate::dieu_khien::bo_hien_tai() else { return };
    let Some(ui) = bo.ui() else { return };
    // Taken out while building: building may call back into this module.
    // Lấy ra trong lúc dựng: khi dựng có thể gọi lại mô-đun này.
    let Some(mut dang) = DANG.with(|d| d.borrow_mut().take_if(|d| d.ma == ma)) else { return };
    let gd = ui.global::<GD>();
    // Closed by the user while loading. / Người dùng đã đóng trong lúc đang tải.
    if dang.hien && !gd.get_menu_hien() {
        return;
    }
    let (dau, than) = dung(&bo, &dang);
    if than.is_empty() {
        return;
    }
    let con_cua = gd.get_menu_con_cua();
    let lenh_cu = usize::try_from(con_cua).ok().and_then(|i| MO_HINH.with(|m| m[1].row_data(i))).map(|r| r.lenh);
    let giu_con = dang.hien && lenh_cu.is_some() && than.get(con_cua as usize).map(|r| &r.lenh) == lenh_cu.as_ref();
    MO_HINH.with(|m| {
        m[0].set_vec(dau);
        m[1].set_vec(than);
        if !giu_con {
            m[2].set_vec(Vec::new());
        }
    });
    if !giu_con {
        gd.set_menu_con_cua(-1);
    }
    if dang.hien {
        // Rows just appeared, maybe under the mouse. / Các hàng vừa hiện ra, có thể ngay dưới con trỏ.
        gd.set_menu_khoa(true);
        HEN_KHOA.with(|h| {
            let ui = ui.as_weak();
            h.start(TimerMode::SingleShot, KHOA_BAM, move || {
                if let Some(ui) = ui.upgrade() {
                    ui.global::<GD>().set_menu_khoa(false);
                }
            })
        });
    } else {
        gd.set_menu_khoa(false);
    }
    dang.hien = true;
    DANG.with(|d| *d.borrow_mut() = Some(dang));
    gd.set_menu_hien(true);
}

/// An answer of menu_shell, on the UI thread. / Một câu trả lời của menu_shell, trên luồng giao diện.
fn tu_shell(ma: u64, t: TuShell) {
    match t {
        TuShell::Muc(kq) => {
            let dung = DANG.with(|d| {
                let mut d = d.borrow_mut();
                let Some(d) = d.as_mut().filter(|d| d.ma == ma) else { return false };
                if kq.is_err() {
                    d.phien = None;
                }
                d.shell = Some(kq.unwrap_or_default());
                if bang_tam::la_noi_bo() {
                    println!("[menu_moi] cua_windows={:?}", d.shell.iter().flatten().filter(|m| !m.vach).map(|m| &m.ten).collect::<Vec<_>>());
                }
                true
            });
            if dung {
                HEN_HIEN.with(|h| h.stop());
                hien(ma);
            }
        }
        TuShell::Con(so, cac) => {
            let ds = DANG.with(|d| {
                let mut d = d.borrow_mut();
                let cho = d.as_mut().filter(|d| d.ma == ma)?.con.last_mut().filter(|c| c.0 == so)?;
                cho.1 = cac;
                Some(())
            });
            if ds.is_some() {
                hien_con();
            }
        }
        TuShell::Xong(loi) => {
            let lam_moi = DANG_CHAY.with(|d| d.borrow_mut().remove(&ma)).unwrap_or(true);
            let Some(bo) = crate::dieu_khien::bo_hien_tai() else { return };
            if let Some(e) = loi {
                bo.bao(&e);
            }
            if lam_moi {
                menu_phai::hen_lam_moi();
            }
        }
    }
}

/// One row for an item of menu_shell. / Một hàng cho một mục của menu_shell.
fn hang_shell(m: &MucShell, ten: &str, ky_hieu: &str) -> MucMenuGD {
    let lenh = match (m.con, m.lech) {
        (Some(c), _) => format!("con:w{c}"),
        (_, Some(l)) => format!("w:{l}"),
        _ => String::new(),
    };
    let mut r = muc(ten, ky_hieu, "", lenh);
    r.loai = if m.con.is_some() { 2 } else { 0 };
    r.hinh = m.hinh.clone().map(Image::from_rgba8).unwrap_or_default();
    r.duoc = m.duoc && (m.con.is_some() || m.lech.is_some());
    r.chon = m.chon;
    r
}

fn dang_tai() -> MucMenuGD {
    duoc(muc(tr("Loading more commands…", "Đang tải thêm lệnh…"), "", "", ""), false)
}

/// Shows the innermost open submenu of menu_shell, with a way back when it is nested.
/// Hiện bảng con trong cùng của menu_shell đang mở, có đường quay lại khi nó nằm lồng.
fn hien_con() {
    let Some((cac, long)) = DANG.with(|d| d.borrow().as_ref().and_then(|d| d.con.last().map(|c| (c.1.clone(), d.con.len() > 1)))) else { return };
    let mut v = Vec::new();
    if long {
        v.push(MucMenuGD { loai: 3, ..muc(tr("Back", "Quay lại"), kh::LUI, "", "lui") });
        v.push(vach());
    }
    v.extend(cac.iter().map(|m| if m.vach { vach() } else { hang_shell(m, &menu_xep::ten_con(&m.ten), "") }));
    if cac.is_empty() {
        v.push(dang_tai());
    }
    MO_HINH.with(|m| m[2].set_vec(v));
    if let Some(ui) = crate::dieu_khien::bo_hien_tai().and_then(|b| b.ui()) {
        let gd = ui.global::<GD>();
        gd.set_menu_con_lan(gd.get_menu_con_lan().wrapping_add(1));
    }
}

/// `GD.menu_vao_con`: row `i` of the submenu opens a deeper one, or goes back.
/// `GD.menu_vao_con`: hàng `i` của bảng con mở bảng sâu hơn, hoặc quay lại.
fn vao_con(i: i32) {
    let Some(r) = usize::try_from(i).ok().and_then(|i| MO_HINH.with(|m| m[2].row_data(i))) else { return };
    DANG.with(|d| {
        let mut d = d.borrow_mut();
        let Some(d) = d.as_mut() else { return };
        if r.lenh == "lui" {
            if d.con.len() > 1 {
                d.con.pop();
            }
        } else if let Some(so) = r.lenh.strip_prefix("con:w").and_then(|s| s.parse().ok()) {
            d.con.push((so, Vec::new()));
            if let Some(p) = &d.phien {
                p.mo_con(so);
            }
        }
    });
    hien_con();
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
fn dung(bo: &BoDieuKhien, dang: &DangMo) -> (Vec<MucMenuGD>, Vec<MucMenuGD>) {
    let kieu = &dang.yc.kieu;
    match kieu {
        KieuMenu::Muc(m) => dung_muc(bo, m, dang),
        KieuMenu::Nen { thu_muc, so_ngan } => (Vec::new(), dung_nen(bo, *so_ngan, thu_muc.as_deref(), dang)),
        KieuMenu::Tab { .. } | KieuMenu::DiaChi { .. } => {
            let than = menu_phai::cac_lenh_app(kieu)
                .into_iter()
                .map(|l| duoc(muc(&menu_phai::bo_dau_tat(l.nhan()), l.ky_hieu(), "", format!("app:{}", l as u32)), !menu_phai::lenh_bi_mo(l, kieu)))
                .collect();
            (Vec::new(), than)
        }
    }
}

/// Adds a group, with a separator before it. / Thêm một nhóm, có vạch ngăn phía trước.
fn them_nhom(than: &mut Vec<MucMenuGD>, nhom: Vec<MucMenuGD>) {
    if nhom.is_empty() {
        return;
    }
    if !than.is_empty() {
        than.push(vach());
    }
    than.extend(nhom);
}

fn dung_muc(bo: &BoDieuKhien, m: &MucMenu, dang: &DangMo) -> (Vec<MucMenuGD>, Vec<MucMenuGD>) {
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
    // On a phone: the app's own commands only (Windows' menu there offers little more).
    // Trên điện thoại: chỉ lệnh của ứng dụng (bảng chọn của Windows ở đó cũng không có gì hơn).
    if m.cac.iter().any(|(d, _)| crate::thiet_bi::la(d)) {
        let sua_duoc = m.noi == NoiBam::DanhSach && m.la_vung_chon && m.cac.iter().all(|(d, _)| loi::vi_tri_ao::manh_thiet_bi(d).is_some_and(|x| x.len() > 2));
        let mut dau = Vec::new();
        if sua_duoc {
            dau.push(muc(tr("Cut", "Cắt"), kh::CAT, "Ctrl+X", "tep:cat"));
            dau.push(muc(tr("Copy", "Chép"), kh::CHEP, "Ctrl+C", "tep:chep"));
            if m.cac.len() == 1 {
                dau.push(muc(tr("Rename", "Đổi tên"), kh::DOI_TEN, "F2", "tep:doi_ten"));
            }
        }
        dau.push(muc(tr("Copy path", "Sao chép đường dẫn"), kh::LIEN_KET, "Ctrl+Shift+C", format!("app:{}", LenhApp::SaoChepDuongDan as u32)));
        if sua_duoc {
            dau.push(muc(tr("Delete", "Xoá"), kh::XOA, "Del", "tep:xoa"));
        }
        let mut than = vec![muc(tr("Open", "Mở"), kh::MO, "Enter", "dt:open")];
        for l in menu_phai::cac_lenh_app(&dang.yc.kieu) {
            if l != LenhApp::SaoChepDuongDan && !l.la_thu_tu() {
                than.push(muc(&menu_phai::bo_dau_tat(l.nhan()), l.ky_hieu(), "", format!("app:{}", l as u32)));
            }
        }
        return (dau, than);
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
        if m.cac.iter().all(|(_, tm)| !tm) {
            dau.push(muc(tr("Share", "Chia sẻ"), kh::CHIA_SE, "", "verb:windows.modernshare"));
        }
        dau.push(duoc(muc(tr("Delete", "Xoá"), kh::XOA, "Del", "dt:delete"), !o_dia));
    }

    // Compress / Extract use the app's own commands (with Undo), on the pane's selection.
    // Nén / Giải nén dùng lệnh của ứng dụng (có Hoàn tác), trên vùng chọn của ngăn.
    let nen_duoc = m.noi == NoiBam::DanhSach && m.la_vung_chon && !ao;
    let giai_nen = nen_duoc && mot && m.cac[0].0.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"));
    let shell = menu_xep::xep(dang.shell.as_deref().unwrap_or_default(), NguCanh { nen: false, ao, co_giai_nen: giai_nen });
    let cua = |n: Nhom| shell.iter().filter(move |x| x.nhom == n).map(|x| hang_shell(&x.muc, &x.ten, x.ky_hieu));

    let mut than = vec![muc(tr("Open", "Mở"), kh::MO, "Enter", "dt:open")];
    // Open with: files only, and not for programs (Windows has no such command there). The
    // programs come from Windows when the submenu opens.
    // Mở bằng: chỉ cho tệp, trừ tệp chương trình (Windows không có lệnh đó). Chương trình lấy từ
    // Windows khi mở bảng con.
    let co_mo_bang = !mot || dang.shell.as_ref().is_none_or(|s| s.is_empty() || s.iter().any(|x| x.dong_tu == "openas"));
    if !ao && m.cac.iter().all(|(_, tm)| !tm) && co_mo_bang {
        than.push(con(tr("Open with", "Mở bằng"), kh::MO_BANG, "mo_bang"));
    }
    for l in menu_phai::cac_lenh_app(&dang.yc.kieu) {
        if l != LenhApp::SaoChepDuongDan && !l.la_thu_tu() {
            than.push(muc(&menu_phai::bo_dau_tat(l.nhan()), l.ky_hieu(), "", format!("app:{}", l as u32)));
        }
    }
    if mot && thu_muc && !ao {
        than.push(muc(tr("Open in new window", "Mở trong cửa sổ mới"), kh::CUA_SO, "", "cua_so_moi"));
        than.push(muc(tr("Open in Terminal", "Mở trong Terminal"), kh::DONG_LENH, "", "terminal"));
    }
    than.extend(cua(Nhom::Mo));

    let mut nhom = Vec::new();
    // Home: remove the item from Recent / Quick access (also the × on the page).
    // Trang chủ: gỡ mục khỏi Gần đây / Truy cập nhanh (cũng là dấu × trên trang).
    nhom.extend(go_trang_chu(bo, m));
    if mot && thu_muc && !ao && !o_dia {
        let da_ghim = bo.da_ghim(&m.cac[0].0);
        let (ten, ky) = if da_ghim { (tr("Unpin from Quick access", "Bỏ ghim khỏi Truy cập nhanh"), kh::BO_GHIM) } else { (tr("Pin to Quick access", "Ghim vào Truy cập nhanh"), kh::GHIM) };
        nhom.push(muc(ten, ky, "", "ghim"));
    }
    // Navigation pane: the place of a pinned or known folder among them, next to pinning.
    // Ngăn điều hướng: chỗ của một thư mục ghim hay thư mục quen trong cụm, đặt cạnh mục ghim.
    for l in menu_phai::cac_lenh_app(&dang.yc.kieu).into_iter().filter(|l| l.la_thu_tu()) {
        nhom.push(duoc(muc(&menu_phai::bo_dau_tat(l.nhan()), l.ky_hieu(), "", format!("app:{}", l as u32)), !menu_phai::lenh_bi_mo(l, &dang.yc.kieu)));
    }
    if giai_nen {
        nhom.push(muc(tr("Extract All…", "Giải nén tất cả…"), kh::NEN, "", "tep:giai_nen"));
    }
    if nen_duoc {
        nhom.push(muc(tr("Compress to ZIP file", "Nén thành tệp ZIP"), kh::NEN, "", "tep:nen_zip"));
    }
    nhom.extend(cua(Nhom::Nen));
    them_nhom(&mut than, nhom);
    if dang.phien.is_some() && dang.shell.is_none() {
        them_nhom(&mut than, vec![dang_tai()]);
    }
    them_nhom(&mut than, cua(Nhom::UngDung).collect());
    them_nhom(&mut than, cua(Nhom::Windows).collect());
    if !ao {
        them_nhom(&mut than, vec![muc(tr("Properties", "Thuộc tính"), kh::THONG_TIN, "Alt+Enter", "verb:properties")]);
    }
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

fn dung_nen(bo: &BoDieuKhien, so_ngan: usize, thu_muc: Option<&Path>, dang: &DangMo) -> Vec<MucMenuGD> {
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
        than.push(muc(tr("Open in Terminal", "Mở trong Terminal"), kh::DONG_LENH, "", "terminal"));
        let shell = menu_xep::xep(dang.shell.as_deref().unwrap_or_default(), NguCanh { nen: true, ..Default::default() });
        let cua = |dung: fn(Nhom) -> bool| shell.iter().filter(|x| dung(x.nhom)).map(|x| hang_shell(&x.muc, &x.ten, x.ky_hieu)).collect::<Vec<_>>();
        if dang.phien.is_some() && dang.shell.is_none() {
            them_nhom(&mut than, vec![dang_tai()]);
        }
        them_nhom(&mut than, cua(|n| n != Nhom::Windows));
        them_nhom(&mut than, cua(|n| n == Nhom::Windows));
        them_nhom(&mut than, vec![muc(tr("Properties", "Thuộc tính"), kh::THONG_TIN, "Alt+Enter", "verb:properties")]);
    }
    if bo.trang_thai.borrow().tab_hien().ngan.get(so_ngan.min(1)).is_some_and(|n| crate::thiet_bi::chua_duoc(n.duong_dan())) {
        than.push(vach());
        than.push(muc(tr("Paste", "Dán"), kh::DAN, "Ctrl+V", "tep:dan"));
        than.push(muc(tr("New folder", "Thư mục mới"), kh::MOI, "", "moi:0"));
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
    if let Some(so) = id.strip_prefix('w').and_then(|s| s.parse::<usize>().ok()) {
        DANG.with(|d| {
            if let Some(d) = d.borrow_mut().as_mut() {
                d.con = vec![(so, Vec::new())];
                if let Some(p) = &d.phien {
                    p.mo_con(so);
                }
            }
        });
        hien_con();
        gd.set_menu_con_cua(i);
        return;
    }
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
            let mut v: Vec<MucMenuGD> =
                gd.get_cot_xep().iter().map(|c| chon(muc(&c.ten, "", "", format!("sx:{}:{}", c.ma, u8::from(ngan.giam))), c.bat)).collect();
            v.push(muc(tr("More…", "Thêm…"), "", "", "them_ct:0"));
            v.push(vach());
            v.push(chon(muc(tr("Ascending", "Tăng dần"), "", "", format!("sx:{}:0", ngan.cot)), !ngan.giam));
            v.push(chon(muc(tr("Descending", "Giảm dần"), "", "", format!("sx:{}:1", ngan.cot)), ngan.giam));
            v
        }
        "nhom" => {
            let mut v: Vec<MucMenuGD> = gd.get_nhom_xep().iter().map(|n| chon(muc(&n.ten, "", "", format!("nhom:{}", n.ma)), n.bat)).collect();
            v.push(muc(tr("More…", "Thêm…"), "", "", "them_ct:0"));
            v
        }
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
    gd.set_menu_con_lan(gd.get_menu_con_lan().wrapping_add(1));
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
        "w" => chay_shell(bo, &dang, so(gia_tri).max(0) as u32),
        "dt" => {
            let dt = menu_phai::dinh_tuyen_theo(gia_tri, kieu);
            if let KieuMenu::Muc(m) = kieu {
                if dt == DinhTuyen::Shell && m.cac.iter().any(|(d, _)| crate::thiet_bi::la(d)) {
                    return m.cac.iter().filter(|(_, tm)| !tm).take(10).for_each(|(d, _)| crate::thiet_bi::mo_tep(bo, d.clone()));
                }
            }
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
        "terminal" | "cua_so_moi" => {
            let d = match kieu {
                KieuMenu::Nen { thu_muc: Some(d), .. } => d.clone(),
                KieuMenu::Muc(m) if m.cac.len() == 1 => m.cac[0].0.clone(),
                _ => return,
            };
            if ten == "terminal" {
                mo_terminal(bo, &d);
            } else {
                crate::mot_cua_so::mo_cua_so_tai(bo, &d);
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
                "them_ct" => gd.invoke_mo_chon_chi_tiet(false),
                "moi" => gd.invoke_tao_moi(so(gia_tri)),
                "moi_loai" => gd.invoke_tao_moi_loai(so(gia_tri)),
                _ => {}
            }
        }
    }
}

/// Runs a command of menu_shell on its thread (the app does its own verbs, with Undo).
/// Chạy một lệnh của menu_shell trên luồng của nó (động từ ứng dụng tự làm được thì ứng dụng làm, có Hoàn tác).
fn chay_shell(bo: &BoDieuKhien, dang: &DangMo, lech: u32) {
    let dong_tu = dang.dong_tu(lech);
    let dt = menu_phai::dinh_tuyen_theo(&dong_tu, &dang.yc.kieu);
    if dt != DinhTuyen::Shell {
        return menu_phai::lam_dinh_tuyen(bo, dt, &dang.yc.kieu);
    }
    if bang_tam::la_noi_bo() {
        println!("[menu_moi] lenh_windows dong_tu={dong_tu}");
        return bo.bao(tr("Test mode: Windows commands are not run.", "Chế độ tự thử: không chạy lệnh của Windows."));
    }
    let Some(phien) = &dang.phien else { return };
    DANG_CHAY.with(|d| d.borrow_mut().insert(dang.ma, !menu_phai::chi_doc(&dong_tu)));
    let mut p = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
    // SAFETY: writes the cursor position into a local POINT; reads key states of this thread.
    // SAFETY: ghi vị trí con trỏ vào một POINT cục bộ; đọc trạng thái phím của luồng này.
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) };
    phien.goi(lech, (p.x, p.y), menu_phai::phim_dang_giu(0x10), menu_phai::phim_dang_giu(0x11));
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
    let da_ghim = bo.da_ghim(d);
    goi_windows(bo, kieu, Some(if da_ghim { "unpinfromhome" } else { "pintohome" }));
    // Windows updates Quick access a moment later: the app notes the change at once and re-reads
    // the real pins afterwards (a single early read used to come back stale, and the menu then
    // offered "Pin" for a folder already pinned).
    // Windows cập nhật Truy cập nhanh sau một chút: ứng dụng ghi nhận thay đổi ngay rồi đọc lại
    // phần ghim thật sau đó (trước đây chỉ đọc sớm một lần nên có khi nhận danh sách cũ, và bảng
    // chọn lại mời "Ghim" cho thư mục đã ghim).
    if !bang_tam::la_noi_bo() {
        bo.nho_doi_ghim(d, !da_ghim);
    }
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
