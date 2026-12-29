//! File Explorer-style drag and drop, using Windows OLE.
//!
//! **Drag out** (from list rows): a window subclass watches WM_xBUTTONDOWN / WM_MOUSEMOVE;
//! moving past the Windows threshold (SM_CXDRAG / SM_CYDRAG) from a row calls `DoDragDrop` with the
//! shell data object (`SHCreateShellItemArrayFromIDLists` + `BHID_DataObject`: CF_HDROP, PIDL,
//! file names... like Explorer) and the shell drag image (`IDragSourceHelper2`, icon + item count,
//! allowing the "Move to X" caption). After the drag, the panes reload (the target may have moved away).
//! Clicking an item already inside a multi-selection waits for mouse-up before selecting it alone, so
//! the whole selection can be dragged.
//!
//! **Drop in** (from the app itself, Explorer, the desktop...): `RegisterDragDrop` with
//! our own `IDropTarget` (replacing winit's receiver) + `IDropTargetHelper` (the source drag image).
//! Accepts CF_HDROP; virtual files (FILEDESCRIPTOR / FILECONTENTS, e.g. Outlook attachments) have
//! their contents copied into new files. The drop spot is detected by the Slint UI itself: a fake
//! PointerMoved is sent to the window while `GD.keo_do` is on, and the hit areas (folder rows, whole
//! panes, left-pane shortcuts, tabs) report back via `GD.keo_qua`. Hovering over a tab for ~0.6 s
//! switches to that tab.
//!
//! Rules as in Explorer: same drive moves, different drive copies; Ctrl copies, Shift moves, Alt (or
//! Ctrl+Shift) creates a shortcut; a right-button drag shows the "Copy here /
//! Move here / Create shortcuts here / Cancel" menu on drop. No dropping onto itself or its subfolders.
//! The "Move to «X»" caption appears next to the drag image (DROPDESCRIPTION). All disk writes go
//! through `quy_tac` (log, Undo, Redo, name-conflict dialog).
//!
//! Moving in from another app: the app performs the move itself and returns DROPEFFECT_NONE (the
//! shell's "optimized move"), so the source does not delete the originals before we finish moving.
//! Kéo thả kiểu File Explorer, bằng OLE của Windows.
//!
//! **Kéo ra** (từ hàng của danh sách): subclass của cửa sổ nhìn WM_xBUTTONDOWN / WM_MOUSEMOVE;
//! rê quá ngưỡng của Windows (SM_CXDRAG / SM_CYDRAG) từ một hàng thì `DoDragDrop` với đối tượng
//! dữ liệu của shell (`SHCreateShellItemArrayFromIDLists` + `BHID_DataObject`: CF_HDROP, PIDL,
//! tên tệp... như Explorer) và hình kéo của shell (`IDragSourceHelper2`, biểu tượng + số mục,
//! cho phép câu "Di chuyển tới X"). Kéo xong thì tải lại các ngăn (đích có thể đã chuyển đi).
//! Bấm vào mục đã nằm trong vùng chọn nhiều mục thì chờ nhả chuột mới chọn riêng nó, để kéo
//! được cả vùng chọn.
//!
//! **Thả vào** (từ chính ứng dụng, Explorer, màn hình nền...): `RegisterDragDrop` với
//! `IDropTarget` riêng (thay bộ nhận của winit) + `IDropTargetHelper` (hình kéo của nguồn). Nhận
//! CF_HDROP; tệp ảo (FILEDESCRIPTOR / FILECONTENTS, ví dụ tệp đính kèm Outlook) thì chép nội
//! dung thành tệp mới. Chỗ thả dò bằng chính giao diện Slint: gửi một PointerMoved giả cho cửa
//! sổ trong lúc `GD.keo_do` bật, các vùng dò (hàng thư mục, cả ngăn, lối tắt ngăn trái, tab) báo
//! về qua `GD.keo_qua`. Rê lên một tab ~0,6 giây thì chuyển sang tab đó.
//!
//! Quy tắc như Explorer: cùng ổ thì chuyển, khác ổ thì chép; Ctrl chép, Shift chuyển, Alt (hoặc
//! Ctrl+Shift) tạo lối tắt; kéo bằng chuột phải thì thả xong hiện bảng chọn "Sao chép vào đây /
//! Di chuyển vào đây / Tạo lối tắt ở đây / Huỷ". Không thả vào chính nó hay thư mục con của nó.
//! Câu "Di chuyển tới «X»" hiện cạnh hình kéo (DROPDESCRIPTION). Mọi việc ghi đĩa đi qua
//! `quy_tac` (nhật ký, Hoàn tác, Làm lại, hộp trùng tên).
//!
//! Chuyển từ ứng dụng khác vào: ứng dụng tự chuyển rồi trả DROPEFFECT_NONE ("chuyển tối ưu"
//! của shell), để nguồn không tự xoá bản gốc trước khi ta chuyển xong.

use crate::dieu_khien::{bo_hien_tai, BoDieuKhien};
use crate::quy_tac_gd::ten;
use crate::{che_do, thiet_bi, tim_ca_may, CuaSo, GD};
use quy_tac::kiem_tra::{khoa, nam_trong};
use quy_tac::{thao_tac, Buoc, HanhDong, KeHoach, LoaiViec};
use slint::{ComponentHandle, SharedString};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

// ======================= Pure part (testable) =======================
// ======================= Phần thuần (kiểm thử được) =======================

/// What to do on drop.
/// Việc sẽ làm khi thả.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KieuTha {
    Chep,
    Chuyen,
    LoiTat,
    /// Attach to the agent chat: the files stay where they are.
    /// Đính kèm vào khung chat: tệp vẫn ở nguyên chỗ.
    DinhKem,
    KhongDuoc,
}

/// DROPEFFECT bits the source allows.
/// Bit DROPEFFECT nguồn cho phép.
pub const CHO_CHEP: u32 = 1;
pub const CHO_CHUYEN: u32 = 2;
pub const CHO_LOI_TAT: u32 = 4;

/// Picks the drop kind from drive and keys like Explorer: Alt or Ctrl+Shift creates a shortcut, Ctrl
/// copies, Shift moves; with no key, same drive moves, different drive copies. A key forcing a kind
/// the source disallows means no drop; with no key, if the default kind is disallowed, take another one
/// the source allows.
/// Chọn kiểu thả theo ổ và phím như Explorer: Alt hoặc Ctrl+Shift tạo lối tắt, Ctrl chép,
/// Shift chuyển; không phím thì cùng ổ chuyển, khác ổ chép. Phím ép một kiểu nguồn không cho
/// thì không thả được; không phím mà kiểu mặc định không được thì lấy kiểu khác nguồn cho.
pub fn chon_kieu_tha(cung_o: bool, ctrl: bool, shift: bool, alt: bool, cho_phep: u32) -> KieuTha {
    use KieuTha::*;
    let duoc = |k: KieuTha| match k {
        Chep => cho_phep & CHO_CHEP != 0,
        Chuyen => cho_phep & CHO_CHUYEN != 0,
        LoiTat => cho_phep & CHO_LOI_TAT != 0,
        DinhKem | KhongDuoc => true,
    };
    let muon = if alt || (ctrl && shift) {
        LoiTat
    } else if ctrl {
        Chep
    } else if shift {
        Chuyen
    } else if cung_o {
        Chuyen
    } else {
        Chep
    };
    if duoc(muon) {
        return muon;
    }
    if ctrl || shift || alt {
        return KhongDuoc;
    }
    [Chep, Chuyen, LoiTat].into_iter().find(|k| duoc(*k)).unwrap_or(KhongDuoc)
}

/// Which item is dropped onto itself or into one of its subfolders.
/// Mục nào bị thả vào chính nó hay vào một thư mục con của nó.
pub fn tha_vao_chinh_no<'a>(cac_muc: &'a [PathBuf], dich: &Path) -> Option<&'a PathBuf> {
    let kd = khoa(dich);
    cac_muc.iter().find(|m| khoa(m) == kd || nam_trong(dich, m))
}

/// All items are already directly inside the target folder (a move has nothing to do).
/// Mọi mục đã nằm ngay trong thư mục đích (chuyển thì không có gì để làm).
pub fn da_o_dich(cac_muc: &[PathBuf], dich: &Path) -> bool {
    let kd = khoa(dich);
    !cac_muc.is_empty() && cac_muc.iter().all(|m| m.parent().is_some_and(|p| khoa(p) == kd))
}

/// Final drop kind for the items into folder `dich` (excluding drops onto self and in-place moves).
/// Kiểu thả cuối cùng cho các mục vào thư mục `dich` (đã loại thả vào chính nó, chuyển tại chỗ).
pub fn xet_tha(cac_muc: &[PathBuf], dich: &Path, ctrl: bool, shift: bool, alt: bool, cho_phep: u32) -> KieuTha {
    let Some(dau) = cac_muc.first() else { return KieuTha::KhongDuoc };
    // To or from a phone: copy, or move with Shift; no shortcut to something without a path.
    // Vào hoặc ra từ điện thoại: chép, giữ Shift thì chuyển; không có lối tắt tới thứ không có đường dẫn.
    if thiet_bi::co_thiet_bi(cac_muc) || thiet_bi::la(dich) {
        return match (alt || (ctrl && shift), shift) {
            (true, _) => KieuTha::KhongDuoc,
            _ if tha_vao_chinh_no(cac_muc, dich).is_some() => KieuTha::KhongDuoc,
            (_, true) if cho_phep & CHO_CHUYEN != 0 && !da_o_dich(cac_muc, dich) => KieuTha::Chuyen,
            (_, false) if cho_phep & CHO_CHEP != 0 && (ctrl || !da_o_dich(cac_muc, dich)) => KieuTha::Chep,
            _ => KieuTha::KhongDuoc,
        };
    }
    let kieu = chon_kieu_tha(thao_tac::cung_o(dau, dich), ctrl, shift, alt, cho_phep);
    match kieu {
        KieuTha::Chep | KieuTha::Chuyen if tha_vao_chinh_no(cac_muc, dich).is_some() => KieuTha::KhongDuoc,
        KieuTha::Chuyen if da_o_dich(cac_muc, dich) => KieuTha::KhongDuoc,
        k => k,
    }
}

/// Caption next to the drag image; `%1` is where Windows inserts the target name.
/// Câu cạnh hình kéo; `%1` là chỗ Windows chèn tên đích.
pub fn cau_tha(kieu: KieuTha) -> &'static str {
    match kieu {
        KieuTha::Chep => loi::ngon_ngu::tr("Copy to %1", "Sao chép tới %1"),
        KieuTha::Chuyen => loi::ngon_ngu::tr("Move to %1", "Di chuyển tới %1"),
        KieuTha::LoiTat => loi::ngon_ngu::tr("Create link in %1", "Tạo lối tắt ở %1"),
        KieuTha::DinhKem => loi::ngon_ngu::tr("Attach to %1", "Đính kèm vào %1"),
        KieuTha::KhongDuoc => "",
    }
}

/// Plans creating virtual files (name, contents) in `thu_muc`: forbidden characters stripped, name conflicts get a number.
/// Kế hoạch tạo các tệp ảo (tên, nội dung) trong `thu_muc`: tên bỏ ký tự cấm, trùng thì thêm số.
pub fn ke_hoach_tep_ao(thu_muc: &Path, tep: Vec<(String, Vec<u8>)>) -> KeHoach {
    let mut kh = KeHoach::moi(LoaiViec::ThaoTacTep);
    let mut da_dung = std::collections::HashSet::new();
    for (ten_goc, noi_dung) in tep {
        let sach: String = ten_goc.chars().map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { '_' } else { c }).collect();
        let sach = sach.trim().trim_end_matches('.').to_string();
        let sach = if sach.is_empty() { loi::ngon_ngu::tr("Dropped file", "Tệp thả vào").to_string() } else { sach };
        let duong = thao_tac::ten_khong_trung(thu_muc, &sach, false, &da_dung);
        da_dung.insert(khoa(&duong));
        kh.buoc.push(Buoc::moi(HanhDong::TaoTepMau { duong, noi_dung }, loi::ngon_ngu::tr("Dropped from another app", "Thả từ ứng dụng khác"), false));
    }
    quy_tac::kiem_tra(&mut kh);
    kh
}

// ======================= Detecting the pointer position =======================
// ======================= Dò chỗ con trỏ =======================

/// Area under the pointer (reported by the UI).
/// Vùng dưới con trỏ (do giao diện báo về).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Vung {
    Hang { ngan: usize, hang: usize },
    Ngan(usize),
    LoiTat(PathBuf),
    Tab(usize),
    /// Agent pane.
    /// Khung Agent.
    Chat,
}

/// Target folder of a drop.
/// Thư mục đích của một lần thả.
#[derive(Clone, Debug, PartialEq, Eq)]
struct DichTha {
    thu_muc: PathBuf,
    /// Pane id used to select items after the drop (0: no pane).
    /// Mã ngăn để chọn mục sau khi thả (0: không ngăn nào).
    ma: u64,
}

thread_local! {
    static QUA: RefCell<Option<Vung>> = const { RefCell::new(None) };
    /// Mouse press on a row: (x, y) in the window, right button or not, pane, row.
    /// Nhấn chuột trên một hàng: (x, y) trong cửa sổ, chuột phải không, ngăn, hàng.
    static NHAN: Cell<Option<(i32, i32, bool, usize, usize)>> = const { Cell::new(None) };
    /// Click on an item inside a multi-selection: wait for mouse-up (no drag) before selecting it alone.
    /// Bấm vào mục trong vùng chọn nhiều mục: chờ nhả chuột (không kéo) mới chọn riêng nó.
    static CHO_CHON: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
    /// Previous left-button press (time, x, y): to recognize the second click of a double-click.
    /// Lần nhấn chuột trái trước (lúc, x, y): để nhận ra cú thứ hai của một lần bấm đúp.
    static NHAN_TRUOC: Cell<Option<(std::time::Instant, i32, i32)>> = const { Cell::new(None) };
    static DANG_KEO: Cell<bool> = const { Cell::new(false) };
    static DA_GAN: Cell<isize> = const { Cell::new(0) };
    static PHIEN: RefCell<Option<PhienKeo>> = const { RefCell::new(None) };
}

/// `GD.keo_qua`: a hit area reports back (0 row, 1 shortcut, 2 tab, 3 whole pane, 4 agent chat).
/// `GD.keo_qua`: vùng dò báo về (0 hàng, 1 lối tắt, 2 tab, 3 cả ngăn, 4 khung chat).
pub fn bao_qua(loai: i32, a: i32, b: i32, duong: SharedString) {
    let v = match loai {
        0 if a >= 0 && b >= 0 => Some(Vung::Hang { ngan: a as usize, hang: b as usize }),
        0 | 3 if a >= 0 => Some(Vung::Ngan(a as usize)),
        1 if !duong.is_empty() => Some(Vung::LoiTat(PathBuf::from(duong.as_str()))),
        2 if a >= 0 => Some(Vung::Tab(a as usize)),
        4 => Some(Vung::Chat),
        _ => None,
    };
    QUA.with(|q| *q.borrow_mut() = v);
}

/// Asks the UI which area lies under the point (physical coordinates in the window): pass 1 probes rows,
/// shortcuts, tabs; on a miss, pass 2 probes whole panes. Then sends an ordinary PointerMoved so the item
/// under the pointer highlights like on hover.
/// Hỏi giao diện vùng nào nằm dưới điểm (toạ độ vật lý trong cửa sổ): lượt 1 dò hàng, lối tắt,
/// tab; không trúng thì lượt 2 dò cả ngăn. Xong gửi thêm một PointerMoved thường để mục dưới
/// con trỏ sáng lên như rê chuột.
/// `do_vung` at a logical point, for scenario runs (`do-vung:x,y`).
/// `do_vung` tại một điểm logic, cho kịch bản thử (`do-vung:x,y`).
pub fn thu_do_vung(ui: &CuaSo, x: f32, y: f32) -> Option<Vung> {
    let ty_le = ui.window().scale_factor().max(0.1);
    do_vung(ui, (x * ty_le) as i32, (y * ty_le) as i32)
}

/// Files dragged to a logical point through the app's own drop target, for scenario runs; `tha` drops them.
/// Kéo tệp tới một điểm logic qua chính bộ nhận thả của ứng dụng, cho kịch bản thử; `tha` là thả ra.
pub fn thu_tha(ui: &CuaSo, x: f32, y: f32, cac_muc: &[PathBuf], tha: bool) -> Result<u32, String> {
    use windows::Win32::Foundation::POINTL;
    use windows::Win32::System::Ole::{IDropTarget, DROPEFFECT};
    use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
    let hwnd = che_do::hwnd(ui).ok_or("chưa có cửa sổ")?;
    let ty_le = ui.window().scale_factor();
    let mut p = windows_sys::Win32::Foundation::POINT { x: (x * ty_le) as i32, y: (y * ty_le) as i32 };
    let dl = ole::tao_du_lieu(cac_muc)?;
    let dich: IDropTarget = dich_ole::DichOle { hwnd, tro_giup: None }.into();
    let mut hu = DROPEFFECT(7);
    // SAFETY: UI thread; the window, data and effect outlive the calls.
    // SAFETY: luồng giao diện; cửa sổ, dữ liệu và hiệu ứng sống lâu hơn các lời gọi.
    unsafe {
        windows_sys::Win32::Graphics::Gdi::ClientToScreen(hwnd as _, &mut p);
        let pt = POINTL { x: p.x, y: p.y };
        dich.DragEnter(&dl, MODIFIERKEYS_FLAGS(1), pt, &mut hu).map_err(|e| e.to_string())?;
        if tha {
            dich.Drop(&dl, MODIFIERKEYS_FLAGS(0), pt, &mut hu).map_err(|e| e.to_string())?;
        }
    }
    Ok(hu.0)
}

fn do_vung(ui: &CuaSo, x: i32, y: i32) -> Option<Vung> {
    use slint::platform::WindowEvent;
    let ty_le = ui.window().scale_factor().max(0.1);
    let vt = slint::LogicalPosition::new(x as f32 / ty_le, y as f32 / ty_le);
    let gd = ui.global::<GD>();
    QUA.with(|q| *q.borrow_mut() = None);
    let mut vung = None;
    for luot in [1, 2] {
        gd.set_keo_do(luot);
        ui.window().dispatch_event(WindowEvent::PointerMoved { position: vt });
        vung = QUA.with(|q| q.borrow_mut().take());
        if vung.is_some() {
            break;
        }
    }
    gd.set_keo_do(0);
    ui.window().dispatch_event(WindowEvent::PointerMoved { position: vt });
    vung
}

/// Area → target folder (only real folders accept drops).
/// Vùng → thư mục đích (thư mục thật mới thả được).
fn giai_vung(bo: &BoDieuKhien, v: &Vung) -> Option<DichTha> {
    let t = bo.trang_thai.borrow();
    let tab = t.tab_hien();
    let cua_ngan = |i: usize| -> Option<DichTha> {
        if i > 1 || (i == 1 && !tab.chia_doi) || (i == 0 && tim_ca_may::dang_hien()) {
            return None;
        }
        let n = &tab.ngan[i];
        (n.la_thu_muc_that() && !n.dang_o_tim()).then(|| DichTha { thu_muc: n.duong_dan().to_path_buf(), ma: n.ma() })
    };
    match v {
        Vung::Hang { ngan, hang } => {
            if *ngan > 1 || (*ngan == 0 && tim_ca_may::dang_hien()) {
                return None;
            }
            let n = &tab.ngan[*ngan];
            match n.muc_hien(*hang) {
                Some(m) if m.la_thu_muc => {
                    let p = n.duong_muc(m);
                    (p.is_dir() || thiet_bi::chua_duoc(&p)).then_some(DichTha { thu_muc: p, ma: 0 })
                }
                _ => cua_ngan(*ngan),
            }
        }
        Vung::Ngan(i) => cua_ngan(*i),
        Vung::LoiTat(p) => (p.is_dir() || thiet_bi::chua_duoc(p)).then(|| DichTha { thu_muc: p.clone(), ma: 0 }),
        Vung::Tab(_) | Vung::Chat => None,
    }
}

/// Runs work on the next turn of the Slint event loop (no disk writes, no dialogs in the middle of OLE).
/// Làm việc ở lượt sau của vòng lặp Slint (không ghi đĩa, không mở hộp giữa chừng OLE).
fn sau(viec: impl FnOnce(&BoDieuKhien) + 'static) {
    slint::Timer::single_shot(Duration::ZERO, move || {
        if let Some(bo) = bo_hien_tai() {
            viec(&bo);
        }
    });
}

/// Performs a real-file drop.
/// Làm việc của một lần thả tệp thật.
pub fn thuc_hien(bo: &BoDieuKhien, cac_muc: Vec<PathBuf>, dich: PathBuf, ma: u64, kieu: KieuTha) {
    match kieu {
        KieuTha::Chep => super::chep_chuyen(bo, &cac_muc, &dich, ma, false, None),
        KieuTha::Chuyen => super::chep_chuyen(bo, &cac_muc, &dich, ma, true, None),
        KieuTha::LoiTat => {
            let kh = thao_tac::tao_loi_tat(&cac_muc, &dich);
            let goi = match cac_muc.as_slice() {
                [p] => loi::trf!("a shortcut to “{}”", "lối tắt tới «{}»", ten(p)),
                ds => loi::trf!("{} shortcuts", "{} lối tắt", ds.len()),
            };
            let noi = ten(&dich);
            super::chay(bo, kh, loi::trf!("Create {goi} in “{noi}”", "Tạo {goi} ở «{noi}»"), loi::trf!("Created {goi} in “{noi}”.", "Đã tạo {goi} ở «{noi}»."), dich, None);
        }
        KieuTha::DinhKem | KieuTha::KhongDuoc => {}
    }
}

/// Click (without Ctrl / Shift) on an item already inside a multi-selection: keep the selection, and only
/// select that item alone after mouse-up without dragging (like Explorer). Returns `true` when kept.
/// Bấm (không Ctrl / Shift) vào mục đã nằm trong vùng chọn nhiều mục: giữ vùng chọn, chờ nhả
/// chuột mà không kéo mới chọn riêng mục đó (như Explorer). Trả `true` khi đã giữ lại.
pub fn hoan_chon(bo: &BoDieuKhien, ngan: usize, hang: usize) -> bool {
    if DA_GAN.with(|d| d.get()) == 0 || ngan > 1 {
        return false;
    }
    let giu = {
        let t = bo.trang_thai.borrow();
        let n = &t.tab_hien().ngan[ngan];
        n.dang_chon(hang) && n.cac_hang_chon().len() > 1
    };
    if giu {
        CHO_CHON.with(|c| c.set(Some((ngan, hang))));
        bo.sua(|t| t.kich_hoat_ngan(ngan));
        bo.dong_bo();
    }
    giu
}

// ======================= OLE data =======================
// ======================= Dữ liệu OLE =======================

mod ole {
    use super::*;
    use std::mem::ManuallyDrop;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::Com::{IDataObject, FORMATETC, STGMEDIUM, STGMEDIUM_0, DVASPECT_CONTENT, TYMED_HGLOBAL, TYMED_ISTREAM};
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::System::Ole::{ReleaseStgMedium, CF_HDROP};
    use windows::Win32::UI::Shell::Common::ITEMIDLIST;
    use windows::Win32::UI::Shell::{
        IShellItemArray, ILCreateFromPathW, ILFree, SHCreateShellItemArrayFromIDLists, BHID_DataObject, DROPDESCRIPTION,
        FILEDESCRIPTORW,
    };
    

    pub fn dang_ky(ten: &str) -> u16 {
        let w: Vec<u16> = ten.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: the string is null-terminated.
        // SAFETY: chuỗi kết thúc bằng 0.
        unsafe { windows_sys::Win32::System::DataExchange::RegisterClipboardFormatW(w.as_ptr()) as u16 }
    }

    fn dinh_dang(cf: u16, lindex: i32, tymed: u32) -> FORMATETC {
        FORMATETC { cfFormat: cf, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex, tymed }
    }

    /// Bytes of an HGLOBAL block.
    /// Byte của một khối HGLOBAL.
    unsafe fn doc_hglobal(h: HGLOBAL) -> Vec<u8> {
        let co = GlobalSize(h);
        let p = GlobalLock(h) as *const u8;
        if p.is_null() {
            return Vec::new();
        }
        let v = std::slice::from_raw_parts(p, co).to_vec();
        let _ = GlobalUnlock(h);
        v
    }

    /// Reads a format as HGLOBAL; `None` if absent.
    /// Đọc một định dạng dạng HGLOBAL; không có thì `None`.
    pub fn doc(du_lieu: &IDataObject, cf: u16, lindex: i32) -> Option<Vec<u8>> {
        let fmt = dinh_dang(cf, lindex, TYMED_HGLOBAL.0 as u32);
        // SAFETY: valid FORMATETC; the returned STGMEDIUM is freed with ReleaseStgMedium.
        // SAFETY: FORMATETC hợp lệ; STGMEDIUM trả về được thả bằng ReleaseStgMedium.
        unsafe {
            let mut m = du_lieu.GetData(&fmt).ok()?;
            let v = if m.tymed == TYMED_HGLOBAL.0 as u32 { Some(doc_hglobal(m.u.hGlobal)) } else { None };
            ReleaseStgMedium(&mut m);
            v
        }
    }

    /// File list (CF_HDROP) of the data object.
    /// Danh sách tệp (CF_HDROP) của đối tượng dữ liệu.
    pub fn doc_tep(du_lieu: &IDataObject) -> Vec<PathBuf> {
        if let Some(v) = doc(du_lieu, CF_HDROP.0, -1) {
            return crate::bang_tam::doc_dropfiles(&v);
        }
        // Dragged from a phone (here or in File Explorer): item id lists only.
        // Kéo từ điện thoại (ở đây hay ở File Explorer): chỉ có danh sách định danh.
        doc(du_lieu, dang_ky("Shell IDList Array"), -1).map(|v| thiet_bi::tu_khoi_dinh_danh(&v)).unwrap_or_default()
    }

    /// A DWORD number (IsShowingLayered...).
    /// Một số DWORD (IsShowingLayered...).
    pub fn doc_so(du_lieu: &IDataObject, ten: &str) -> u32 {
        doc(du_lieu, dang_ky(ten), -1).filter(|v| v.len() >= 4).map(|v| u32::from_le_bytes([v[0], v[1], v[2], v[3]])).unwrap_or(0)
    }

    /// Writes a byte block into the data object (the object takes ownership of the memory).
    /// Ghi một khối byte vào đối tượng dữ liệu (đối tượng giữ luôn khối nhớ).
    pub fn ghi(du_lieu: &IDataObject, cf: u16, byte: &[u8]) -> bool {
        // SAFETY: freshly allocated memory, all bytes copied; SetData(fRelease = true) takes ownership.
        // SAFETY: khối nhớ cấp mới, chép đủ byte; SetData(fRelease = true) nhận quyền sở hữu.
        unsafe {
            let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, byte.len().max(1)) else { return false };
            let p = GlobalLock(h) as *mut u8;
            if p.is_null() {
                return false;
            }
            std::ptr::copy_nonoverlapping(byte.as_ptr(), p, byte.len());
            let _ = GlobalUnlock(h);
            let fmt = dinh_dang(cf, -1, TYMED_HGLOBAL.0 as u32);
            let m = STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: h }, pUnkForRelease: ManuallyDrop::new(None) };
            du_lieu.SetData(&fmt, &m, true).is_ok()
        }
    }

    /// Sets the caption next to the drag image ("Move to %1", %1 = `chen`); `None` removes it.
    /// Đặt câu cạnh hình kéo ("Di chuyển tới %1", %1 = `chen`); `None` là bỏ câu.
    pub fn dat_mo_ta(du_lieu: &IDataObject, kieu: Option<(KieuTha, &str)>) {
        // DROPDESCRIPTION (packed): i32 kind, caption and insert text, 260 UTF-16 chars each.
        // DROPDESCRIPTION (đóng gói): kiểu i32, câu và chữ chèn mỗi thứ 260 ký tự UTF-16.
        let (loai, cau, chen) = match kieu {
            Some((k, chen)) => (
                match k {
                    KieuTha::Chep => 1i32,
                    KieuTha::Chuyen => 2,
                    KieuTha::LoiTat => 4,
                    KieuTha::DinhKem => 1,
                    KieuTha::KhongDuoc => 0,
                },
                cau_tha(k),
                chen,
            ),
            None => (-1, "", ""),
        };
        let mut byte = Vec::with_capacity(std::mem::size_of::<DROPDESCRIPTION>());
        byte.extend_from_slice(&loai.to_le_bytes());
        for chu in [cau, chen] {
            let mut w: Vec<u16> = chu.encode_utf16().take(259).collect();
            w.resize(260, 0);
            byte.extend(w.iter().flat_map(|c| c.to_le_bytes()));
        }
        debug_assert_eq!(byte.len(), std::mem::size_of::<DROPDESCRIPTION>());
        ghi(du_lieu, dang_ky("DropDescription"), &byte);
    }

    /// Virtual files (FILEDESCRIPTORW) and each file's name; virtual folders are skipped.
    /// Số tệp ảo (FILEDESCRIPTORW) và tên từng tệp; thư mục ảo bị bỏ qua.
    pub fn doc_tep_ao(du_lieu: &IDataObject) -> Vec<(usize, String, Option<u64>)> {
        let Some(v) = doc(du_lieu, dang_ky("FileGroupDescriptorW"), -1) else { return Vec::new() };
        if v.len() < 4 {
            return Vec::new();
        }
        let so = u32::from_le_bytes([v[0], v[1], v[2], v[3]]) as usize;
        let co = std::mem::size_of::<FILEDESCRIPTORW>();
        let mut ra = Vec::new();
        for i in 0..so {
            let dau = 4 + i * co;
            if dau + co > v.len() {
                break;
            }
            // SAFETY: enough bytes for one FILEDESCRIPTORW (unaligned read).
            // SAFETY: đủ byte cho một FILEDESCRIPTORW (đọc không canh lề).
            let fd: FILEDESCRIPTORW = unsafe { std::ptr::read_unaligned(v[dau..].as_ptr() as *const FILEDESCRIPTORW) };
            const FD_ATTRIBUTES: u32 = 0x4;
            const FD_FILESIZE: u32 = 0x40;
            const LA_THU_MUC: u32 = 0x10;
            // Packed struct: copy each field into a variable before using it.
            // Cấu trúc đóng gói: chép từng trường ra biến rồi mới dùng.
            let (co_hieu, thuoc_tinh, cao, thap, ten_w) = ({ fd.dwFlags }, { fd.dwFileAttributes }, { fd.nFileSizeHigh }, { fd.nFileSizeLow }, { fd.cFileName });
            if co_hieu & FD_ATTRIBUTES != 0 && thuoc_tinh & LA_THU_MUC != 0 {
                continue;
            }
            let n = ten_w.iter().position(|&c| c == 0).unwrap_or(ten_w.len());
            let ten = String::from_utf16_lossy(&ten_w[..n]);
            // Name with a sub-path: keep only the file name.
            // Tên có đường dẫn con: chỉ lấy tên tệp.
            let ten = ten.rsplit(['\\', '/']).next().unwrap_or_default().to_string();
            let co_tep = (co_hieu & FD_FILESIZE != 0).then(|| ((cao as u64) << 32) | thap as u64);
            ra.push((i, ten, co_tep));
        }
        ra
    }

    /// Contents of virtual file `i` (FILECONTENTS, HGLOBAL or IStream).
    /// Nội dung tệp ảo thứ `i` (FILECONTENTS, HGLOBAL hoặc IStream).
    pub fn doc_noi_dung_ao(du_lieu: &IDataObject, i: usize, co: Option<u64>, toi_da: u64) -> Option<Vec<u8>> {
        let fmt = dinh_dang(dang_ky("FileContents"), i as i32, (TYMED_HGLOBAL.0 | TYMED_ISTREAM.0) as u32);
        // SAFETY: the returned STGMEDIUM is freed with ReleaseStgMedium; the stream is read to the end.
        // SAFETY: STGMEDIUM trả về được thả bằng ReleaseStgMedium; luồng đọc tới hết.
        unsafe {
            let mut m = du_lieu.GetData(&fmt).ok()?;
            let ra = if m.tymed == TYMED_HGLOBAL.0 as u32 {
                let mut v = doc_hglobal(m.u.hGlobal);
                if let Some(c) = co {
                    v.truncate(c as usize);
                }
                Some(v)
            } else if m.tymed == TYMED_ISTREAM.0 as u32 {
                (*m.u.pstm).as_ref().and_then(|s| {
                    let mut v = Vec::new();
                    let mut dem = vec![0u8; 1 << 16];
                    loop {
                        let mut doc_duoc = 0u32;
                        let hr = s.Read(dem.as_mut_ptr() as _, dem.len() as u32, Some(&mut doc_duoc));
                        if hr.is_err() {
                            return None;
                        }
                        if doc_duoc == 0 {
                            break;
                        }
                        v.extend_from_slice(&dem[..doc_duoc as usize]);
                        if v.len() as u64 > toi_da {
                            return None;
                        }
                    }
                    Some(v)
                })
            } else {
                None
            };
            ReleaseStgMedium(&mut m);
            ra
        }
    }

    /// Shell data object for the items (as Explorer does when dragging).
    /// Đối tượng dữ liệu của shell cho các mục (như Explorer khi kéo).
    pub fn tao_du_lieu(cac_muc: &[PathBuf]) -> Result<IDataObject, String> {
        use std::os::windows::ffi::OsStrExt;
        if thiet_bi::co_thiet_bi(cac_muc) {
            return thiet_bi::du_lieu(cac_muc);
        }
        let mut pidl: Vec<*mut ITEMIDLIST> = Vec::new();
        for p in cac_muc {
            let w: Vec<u16> = p.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
            // SAFETY: the string is null-terminated; the PIDL is freed with ILFree below.
            // SAFETY: chuỗi kết thúc bằng 0; PIDL thả bằng ILFree bên dưới.
            let id = unsafe { ILCreateFromPathW(PCWSTR(w.as_ptr())) };
            if id.is_null() {
                for id in &pidl {
                    // SAFETY: PIDL allocated by ILCreateFromPathW.
                    // SAFETY: PIDL do ILCreateFromPathW cấp.
                    unsafe { ILFree(Some(*id)) };
                }
                return Err(loi::trf!("Windows doesn't recognize “{}”", "Windows không nhận ra «{}»", p.display()));
            }
            pidl.push(id);
        }
        let hang: Vec<*const ITEMIDLIST> = pidl.iter().map(|p| *p as *const _).collect();
        // SAFETY: valid absolute PIDLs; the item array makes its own copies.
        // SAFETY: các PIDL tuyệt đối hợp lệ; mảng mục tự chép chúng.
        let kq = unsafe { SHCreateShellItemArrayFromIDLists(&hang) }
            .and_then(|m: IShellItemArray| unsafe { m.BindToHandler::<_, IDataObject>(None, &BHID_DataObject) });
        for id in &pidl {
            // SAFETY: PIDL allocated by ILCreateFromPathW, no longer used by anyone.
            // SAFETY: PIDL do ILCreateFromPathW cấp, không còn ai dùng.
            unsafe { ILFree(Some(*id)) };
        }
        kq.map_err(|e| loi::trf!("Couldn't create the drag data ({e})", "Không tạo được dữ liệu kéo ({e})"))
    }
}

/// Writes a DWORD format ("Preferred DropEffect") into a data object.
/// Ghi một định dạng DWORD ("Preferred DropEffect") vào đối tượng dữ liệu.
pub(crate) fn ghi_so_du_lieu(du_lieu: &windows::Win32::System::Com::IDataObject, ten: &str, so: u32) {
    ole::ghi(du_lieu, ole::dang_ky(ten), &so.to_le_bytes());
}

#[cfg(test)]
use ole::{doc_tep, tao_du_lieu};

#[cfg(test)]
pub(crate) fn thu_doc_tep(du_lieu: &windows::Win32::System::Com::IDataObject) -> Vec<PathBuf> {
    ole::doc_tep(du_lieu)
}

#[cfg(test)]
/// Analyzes a real-file drop (as `Drop` does): files in the data and the drop kind from keys.
/// `phim` is the OLE grfKeyState (MK_CONTROL 8, MK_SHIFT 4, MK_ALT 0x20).
/// Phân tích một lần thả tệp thật (như `Drop` làm): tệp trong dữ liệu và kiểu thả theo phím.
/// `phim` là grfKeyState của OLE (MK_CONTROL 8, MK_SHIFT 4, MK_ALT 0x20).
pub fn phan_tich_tha(du_lieu: &windows::Win32::System::Com::IDataObject, dich: &Path, phim: u32, cho_phep: u32) -> (Vec<PathBuf>, KieuTha) {
    let cac_muc = ole::doc_tep(du_lieu);
    let kieu = xet_tha(&cac_muc, dich, phim & 8 != 0, phim & 4 != 0, phim & 0x20 != 0, cho_phep);
    (cac_muc, kieu)
}

// ======================= Drop target (IDropTarget) =======================
// ======================= Nhận thả (IDropTarget) =======================

/// A drag currently over the window.
/// Một lần kéo đang ở trên cửa sổ.
struct PhienKeo {
    du_lieu: windows::Win32::System::Com::IDataObject,
    cac_muc: Vec<PathBuf>,
    /// Virtual files (only when there is no CF_HDROP): (index, name, size).
    /// Tệp ảo (chỉ khi không có CF_HDROP): (chỉ số, tên, cỡ).
    tep_ao: Vec<(usize, String, Option<u64>)>,
    cho_phep: u32,
    nut_phai: bool,
    dich: Option<DichTha>,
    kieu: KieuTha,
    /// Which tab is being hovered, since when.
    /// Đang rê trên tab nào, từ lúc nào.
    tab: Option<(usize, Instant)>,
    /// Caption currently set next to the drag image (to avoid resetting it on every move).
    /// Câu đang đặt cạnh hình kéo (để không đặt lại mỗi lần rê).
    mo_ta: Option<(KieuTha, String)>,
}

mod dich_ole {
    use super::*;
    use windows::Win32::Foundation::{HWND, POINT, POINTL};
    use windows::Win32::System::Com::IDataObject;
    use windows::Win32::System::Ole::{IDropTarget, IDropTarget_Impl, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, DROPEFFECT_NONE};
    use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
    use windows::Win32::UI::Shell::IDropTargetHelper;
    use windows_core::Ref;

    /// Hovering over a tab this long switches to that tab.
    /// Rê trên tab bấy lâu thì chuyển sang tab đó.
    const CHO_TAB: Duration = Duration::from_millis(600);
    /// Virtual files larger than this are not read into memory.
    /// Tệp ảo lớn hơn thế này không đọc vào bộ nhớ.
    const TOI_DA_AO: u64 = 1 << 30;

    #[windows_core::implement(IDropTarget)]
    pub struct DichOle {
        pub hwnd: isize,
        pub tro_giup: Option<IDropTargetHelper>,
    }

    fn hieu_ung(k: KieuTha) -> DROPEFFECT {
        match k {
            KieuTha::Chep | KieuTha::DinhKem => DROPEFFECT_COPY,
            KieuTha::Chuyen => DROPEFFECT_MOVE,
            KieuTha::LoiTat => DROPEFFECT_LINK,
            KieuTha::KhongDuoc => DROPEFFECT_NONE,
        }
    }

    impl DichOle_Impl {
        fn diem(&self, pt: &POINTL) -> (i32, i32) {
            let mut p = windows_sys::Win32::Foundation::POINT { x: pt.x, y: pt.y };
            // SAFETY: hwnd is the app's window on this thread.
            // SAFETY: hwnd là cửa sổ của ứng dụng trên luồng này.
            unsafe { windows_sys::Win32::Graphics::Gdi::ScreenToClient(self.hwnd as _, &mut p) };
            (p.x, p.y)
        }

        /// Detects the drop spot, picks the kind, sets the drag caption; returns the effect.
        /// Dò chỗ thả, chọn kiểu, đặt câu cạnh hình kéo; trả hiệu ứng.
        fn xet(&self, phim: u32, pt: &POINTL) -> DROPEFFECT {
            let Some(bo) = bo_hien_tai() else { return DROPEFFECT_NONE };
            let Some(ui) = bo.ui() else { return DROPEFFECT_NONE };
            let (x, y) = self.diem(pt);
            let vung = do_vung(&ui, x, y);
            // Hovering over a tab: wait a moment then switch tabs (dropping on a tab does nothing).
            // Rê trên tab: chờ một chút rồi chuyển tab (thả vào tab thì không làm gì).
            let tab_rê = match &vung {
                Some(Vung::Tab(i)) => Some(*i),
                _ => None,
            };
            let doi_tab = PHIEN.with(|p| {
                let mut p = p.borrow_mut();
                let p = p.as_mut()?;
                match (tab_rê, p.tab) {
                    (Some(i), Some((j, luc))) if i == j => (luc.elapsed() >= CHO_TAB).then(|| {
                        p.tab = Some((i, Instant::now() + Duration::from_secs(3600)));
                        i
                    }),
                    (Some(i), _) => {
                        p.tab = Some((i, Instant::now()));
                        None
                    }
                    (None, _) => {
                        p.tab = None;
                        None
                    }
                }
            });
            if let Some(i) = doi_tab {
                if bo.trang_thai.borrow().vi_tri_tab() != i {
                    ui.global::<GD>().invoke_chon_tab(i as i32);
                }
            }
            let dich = vung.as_ref().and_then(|v| giai_vung(&bo, v));
            let vao_chat = vung == Some(Vung::Chat);
            PHIEN.with(|p| {
                let mut p = p.borrow_mut();
                let Some(p) = p.as_mut() else { return DROPEFFECT_NONE };
                let kieu = match &dich {
                    None if vao_chat && !p.cac_muc.is_empty() && !thiet_bi::co_thiet_bi(&p.cac_muc) && p.cho_phep & CHO_CHEP != 0 => KieuTha::DinhKem,
                    None => KieuTha::KhongDuoc,
                    Some(d) if !p.cac_muc.is_empty() => xet_tha(&p.cac_muc, &d.thu_muc, phim & 8 != 0, phim & 4 != 0, phim & 0x20 != 0, p.cho_phep),
                    Some(d) if !p.tep_ao.is_empty() && !thiet_bi::la(&d.thu_muc) && p.cho_phep & CHO_CHEP != 0 => KieuTha::Chep,
                    Some(_) => KieuTha::KhongDuoc,
                };
                p.dich = dich.clone();
                p.kieu = kieu;
                ui.global::<GD>().set_keo_vao_chat(kieu == KieuTha::DinhKem);
                let mo_ta = match &dich {
                    _ if kieu == KieuTha::DinhKem => Some((kieu, loi::ngon_ngu::tr("the conversation", "cuộc trò chuyện").to_string())),
                    d => d.as_ref().filter(|_| kieu != KieuTha::KhongDuoc).map(|d| (kieu, ten(&d.thu_muc))),
                };
                if mo_ta != p.mo_ta {
                    ole::dat_mo_ta(&p.du_lieu, mo_ta.as_ref().map(|(k, s)| (*k, s.as_str())));
                    p.mo_ta = mo_ta;
                }
                hieu_ung(kieu)
            })
        }

        fn don(&self) {
            PHIEN.with(|p| {
                if let Some(p) = p.borrow_mut().take() {
                    if p.mo_ta.is_some() {
                        ole::dat_mo_ta(&p.du_lieu, None);
                    }
                }
            });
            if let Some(ui) = bo_hien_tai().and_then(|b| b.ui()) {
                ui.global::<GD>().set_keo_vao_chat(false);
                ui.window().dispatch_event(slint::platform::WindowEvent::PointerExited);
            }
        }
    }

    impl IDropTarget_Impl for DichOle_Impl {
        fn DragEnter(&self, pdataobj: Ref<'_, IDataObject>, grfkeystate: MODIFIERKEYS_FLAGS, pt: &POINTL, pdweffect: *mut DROPEFFECT) -> windows::core::Result<()> {
            // SAFETY: OLE passes a valid effect pointer.
            // SAFETY: OLE đưa con trỏ hiệu ứng hợp lệ.
            let cho_phep = unsafe { pdweffect.as_ref() }.map(|e| e.0).unwrap_or(0);
            let Some(du_lieu) = pdataobj.as_ref().cloned() else {
                // SAFETY: as above.
                // SAFETY: như trên.
                unsafe { *pdweffect = DROPEFFECT_NONE };
                return Ok(());
            };
            let cac_muc = ole::doc_tep(&du_lieu);
            let tep_ao = if cac_muc.is_empty() { ole::doc_tep_ao(&du_lieu) } else { Vec::new() };
            PHIEN.with(|p| {
                *p.borrow_mut() = Some(PhienKeo {
                    du_lieu: du_lieu.clone(),
                    cac_muc,
                    tep_ao,
                    cho_phep,
                    nut_phai: grfkeystate.0 & 2 != 0,
                    dich: None,
                    kieu: KieuTha::KhongDuoc,
                    tab: None,
                    mo_ta: None,
                })
            });
            let hu = self.xet(grfkeystate.0, pt);
            // SAFETY: as above.
            // SAFETY: như trên.
            unsafe { *pdweffect = hu };
            if let Some(h) = &self.tro_giup {
                let p = POINT { x: pt.x, y: pt.y };
                // SAFETY: the window and data stay alive during the call.
                // SAFETY: cửa sổ và dữ liệu còn sống trong lời gọi.
                let _ = unsafe { h.DragEnter(HWND(self.hwnd as _), &du_lieu, &p, hu) };
            }
            Ok(())
        }

        fn DragOver(&self, grfkeystate: MODIFIERKEYS_FLAGS, pt: &POINTL, pdweffect: *mut DROPEFFECT) -> windows::core::Result<()> {
            let hu = self.xet(grfkeystate.0, pt);
            // SAFETY: OLE passes a valid effect pointer.
            // SAFETY: OLE đưa con trỏ hiệu ứng hợp lệ.
            unsafe { *pdweffect = hu };
            if let Some(h) = &self.tro_giup {
                let p = POINT { x: pt.x, y: pt.y };
                // SAFETY: within the drag session.
                // SAFETY: trong phiên kéo.
                let _ = unsafe { h.DragOver(&p, hu) };
            }
            Ok(())
        }

        fn DragLeave(&self) -> windows::core::Result<()> {
            if let Some(h) = &self.tro_giup {
                // SAFETY: within the drag session.
                // SAFETY: trong phiên kéo.
                let _ = unsafe { h.DragLeave() };
            }
            self.don();
            Ok(())
        }

        fn Drop(&self, pdataobj: Ref<'_, IDataObject>, grfkeystate: MODIFIERKEYS_FLAGS, pt: &POINTL, pdweffect: *mut DROPEFFECT) -> windows::core::Result<()> {
            let hu = self.xet(grfkeystate.0, pt);
            if let (Some(h), Some(d)) = (&self.tro_giup, pdataobj.as_ref()) {
                let p = POINT { x: pt.x, y: pt.y };
                // SAFETY: within the drag session.
                // SAFETY: trong phiên kéo.
                let _ = unsafe { h.Drop(d, &p, hu) };
            }
            let phien = PHIEN.with(|p| p.borrow_mut().take());
            let mut tra = DROPEFFECT_NONE;
            if let Some(p) = phien {
                if p.mo_ta.is_some() {
                    ole::dat_mo_ta(&p.du_lieu, None);
                }
                if p.kieu == KieuTha::DinhKem {
                    let cac_muc = p.cac_muc.clone();
                    sau(move |_| crate::agent_gd::dinh_kem(cac_muc));
                    tra = DROPEFFECT_COPY;
                }
                if let Some(dich) = p.dich.clone() {
                    let mut kieu = p.kieu;
                    if p.nut_phai && !p.cac_muc.is_empty() {
                        kieu = menu_tha(self.hwnd, &p.cac_muc, &dich.thu_muc, kieu, p.cho_phep);
                    }
                    if kieu != KieuTha::KhongDuoc {
                        if !p.cac_muc.is_empty() {
                            let (cac_muc, d) = (p.cac_muc.clone(), dich.clone());
                            sau(move |bo| thuc_hien(bo, cac_muc, d.thu_muc, d.ma, kieu));
                            // For a move the app does it itself ("optimized move"): report nothing to the source
                            // so it does not delete the originals.
                            // Chuyển thì ứng dụng tự làm ("chuyển tối ưu"): báo nguồn là không gì cả
                            // để nguồn không xoá bản gốc.
                            tra = if kieu == KieuTha::Chuyen { DROPEFFECT_NONE } else { hieu_ung(kieu) };
                            if kieu == KieuTha::Chuyen {
                                let _ = ole::ghi(&p.du_lieu, ole::dang_ky("Logical Performed DropEffect"), &2u32.to_le_bytes());
                            }
                        } else {
                            // Virtual files: read the contents now (the data only lives during the drop).
                            // Tệp ảo: đọc nội dung ngay (dữ liệu chỉ sống trong lúc thả).
                            let mut tep = Vec::new();
                            let mut bo_qua = 0usize;
                            for (i, ten_ao, co) in &p.tep_ao {
                                match ole::doc_noi_dung_ao(&p.du_lieu, *i, *co, TOI_DA_AO) {
                                    Some(v) => tep.push((ten_ao.clone(), v)),
                                    None => bo_qua += 1,
                                }
                            }
                            let d = dich.clone();
                            sau(move |bo| tha_tep_ao(bo, tep, bo_qua, d.thu_muc, d.ma));
                            tra = DROPEFFECT_COPY;
                        }
                    }
                }
            }
            if let Some(ui) = bo_hien_tai().and_then(|b| b.ui()) {
                ui.global::<GD>().set_keo_vao_chat(false);
                ui.window().dispatch_event(slint::platform::WindowEvent::PointerExited);
            }
            // SAFETY: OLE passes a valid effect pointer.
            // SAFETY: OLE đưa con trỏ hiệu ứng hợp lệ.
            unsafe { *pdweffect = tra };
            Ok(())
        }
    }
}

/// Creates the virtual files already read (attachments...) in the target folder, via `quy_tac`.
/// Tạo các tệp ảo đã đọc (tệp đính kèm...) trong thư mục đích, qua `quy_tac`.
fn tha_tep_ao(bo: &BoDieuKhien, tep: Vec<(String, Vec<u8>)>, bo_qua: usize, thu_muc: PathBuf, ma: u64) {
    if tep.is_empty() {
        return bo.bao(loi::ngon_ngu::tr("Couldn't read the dropped files (the source app didn't provide their contents).", "Không đọc được nội dung các tệp thả vào (ứng dụng nguồn không đưa nội dung)."));
    }
    let so = tep.len();
    let dau = tep.first().map(|(t, _)| t.clone()).unwrap_or_default();
    let kh = ke_hoach_tep_ao(&thu_muc, tep);
    let goi = if so == 1 { loi::trf!("“{dau}”", "«{dau}»") } else { loi::trf!("{so} files", "{so} tệp") };
    let them = match bo_qua {
        0 => String::new(),
        1 => loi::trf!(" Skipped {bo_qua} unreadable file.", " Bỏ qua {bo_qua} tệp không đọc được."),
        _ => loi::trf!(" Skipped {bo_qua} unreadable files.", " Bỏ qua {bo_qua} tệp không đọc được."),
    };
    let noi = ten(&thu_muc);
    let _ = ma;
    super::chay(bo, kh, loi::trf!("Drop {goi} into “{noi}”", "Thả {goi} vào «{noi}»"), loi::trf!("Dropped {goi} into “{noi}”.{them}", "Đã thả {goi} vào «{noi}».{them}"), thu_muc, None);
}

/// Menu after a right-button drop. Returns the kind the user picked (Cancel: KhongDuoc).
/// Bảng chọn sau khi thả bằng chuột phải. Trả kiểu người dùng chọn (Huỷ: KhongDuoc).
fn menu_tha(hwnd: isize, cac_muc: &[PathBuf], dich: &Path, mac_dinh: KieuTha, cho_phep: u32) -> KieuTha {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, SetMenuDefaultItem, TrackPopupMenuEx, MF_GRAYED, MF_SEPARATOR, MF_STRING,
        TPM_RETURNCMD, TPM_RIGHTBUTTON,
    };
    let vao_chinh_no = tha_vao_chinh_no(cac_muc, dich).is_some();
    let thiet_bi = thiet_bi::co_thiet_bi(cac_muc) || thiet_bi::la(dich);
    let muc = [
        (1u32, loi::ngon_ngu::tr("&Copy here", "Sao chép vào đây"), cho_phep & CHO_CHEP != 0 && !vao_chinh_no),
        (2, loi::ngon_ngu::tr("&Move here", "Di chuyển vào đây"), cho_phep & CHO_CHUYEN != 0 && !vao_chinh_no && !da_o_dich(cac_muc, dich)),
        (3, loi::ngon_ngu::tr("Create &shortcuts here", "Tạo lối tắt ở đây"), !thiet_bi),
    ];
    // SAFETY: the menu is created and destroyed in this function; null-terminated strings live until AppendMenuW returns.
    // SAFETY: bảng chọn tạo và huỷ trong hàm; chuỗi kết thúc bằng 0 sống tới khi AppendMenuW xong.
    unsafe {
        let m = CreatePopupMenu();
        if m.is_null() {
            return KieuTha::KhongDuoc;
        }
        for (id, chu, duoc) in muc {
            let w: Vec<u16> = chu.encode_utf16().chain(std::iter::once(0)).collect();
            AppendMenuW(m, MF_STRING | if duoc { 0 } else { MF_GRAYED }, id as usize, w.as_ptr());
        }
        AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null());
        let huy: Vec<u16> = loi::ngon_ngu::tr("Cancel", "Huỷ").encode_utf16().chain(std::iter::once(0)).collect();
        AppendMenuW(m, MF_STRING, 4, huy.as_ptr());
        let id_mac_dinh = match mac_dinh {
            KieuTha::Chep => 1,
            KieuTha::Chuyen => 2,
            KieuTha::LoiTat => 3,
            KieuTha::DinhKem | KieuTha::KhongDuoc => 4,
        };
        SetMenuDefaultItem(m, id_mac_dinh, 0);
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        let id = TrackPopupMenuEx(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, hwnd as _, std::ptr::null());
        DestroyMenu(m);
        match id {
            1 => KieuTha::Chep,
            2 => KieuTha::Chuyen,
            3 => KieuTha::LoiTat,
            _ => KieuTha::KhongDuoc,
        }
    }
}

// ======================= Drag out (IDropSource) =======================
// ======================= Kéo ra (IDropSource) =======================

mod nguon_ole {
    use windows::core::HRESULT;
    use windows::Win32::Foundation::{DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, S_OK};
    use windows::Win32::System::Com::IDataObject;
    use windows::Win32::System::Ole::{IDropSource, IDropSource_Impl, DROPEFFECT};
    use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;

    #[windows_core::implement(IDropSource)]
    pub struct NguonOle {
        pub phai: bool,
        pub du_lieu: IDataObject,
    }

    impl IDropSource_Impl for NguonOle_Impl {
        fn QueryContinueDrag(&self, fescapepressed: windows_core::BOOL, grfkeystate: MODIFIERKEYS_FLAGS) -> HRESULT {
            let (nut, khac) = if self.phai { (2, 1) } else { (1, 2) };
            if fescapepressed.as_bool() || grfkeystate.0 & khac != 0 {
                return DRAGDROP_S_CANCEL;
            }
            if grfkeystate.0 & nut == 0 {
                return DRAGDROP_S_DROP;
            }
            S_OK
        }

        fn GiveFeedback(&self, _dweffect: DROPEFFECT) -> HRESULT {
            // Layered drag image (with the "Move to X" caption): normal arrow cursor like Explorer.
            // Hình kéo có lớp (kèm câu "Di chuyển tới X"): con trỏ mũi tên thường như Explorer.
            if super::ole::doc_so(&self.du_lieu, "IsShowingLayered") != 0 {
                use windows_sys::Win32::UI::WindowsAndMessaging::{LoadCursorW, SetCursor, IDC_ARROW};
                // SAFETY: built-in system cursor.
                // SAFETY: con trỏ hệ thống có sẵn.
                unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_ARROW)) };
                return S_OK;
            }
            DRAGDROP_S_USEDEFAULTCURSORS
        }
    }
}

/// Starts dragging the selected items of pane `ngan` (selecting row `hang` first if not selected).
/// Bắt đầu kéo các mục đang chọn của ngăn `ngan` (chọn hàng `hang` trước nếu chưa chọn).
fn bat_dau_keo(hwnd: isize, x: i32, y: i32, phai: bool, ngan: usize, hang: usize) {
    // A drag is neither half of a double-click nor a slow click to rename.
    // Kéo không phải nửa lần bấm đúp, cũng không phải bấm chậm để đổi tên.
    crate::noi_day::quen_bam();
    use windows::Win32::Foundation::POINT;
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    use windows::Win32::System::Ole::{DoDragDrop, IDropSource, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE};
    use windows::Win32::UI::Shell::{CLSID_DragDropHelper, IDragSourceHelper2, DSH_ALLOWDROPDESCRIPTIONTEXT};
    let Some(bo) = bo_hien_tai() else { return };
    let Some(ui) = bo.ui() else { return };
    if ngan > 1 || (ngan == 0 && tim_ca_may::dang_hien()) {
        return;
    }
    if !bo.trang_thai.borrow().tab_hien().ngan[ngan].dang_chon(hang) {
        bo.doi_vung_chon(ngan, |n| n.bam_chon(hang, false, false));
    }
    let cac_muc: Vec<PathBuf> = {
        let t = bo.trang_thai.borrow();
        let n = &t.tab_hien().ngan[ngan];
        n.cac_hang_chon().iter().filter_map(|h| n.muc_hien(*h)).map(|m| n.duong_muc(m)).filter(|p| thiet_bi::la(p) || p.exists()).collect()
    };
    if cac_muc.is_empty() {
        return;
    }
    // Slint is holding the mouse on the row just pressed: release it first (the button is released inside OLE's loop).
    // Slint đang giữ chuột ở hàng vừa nhấn: thả ra trước (nút sẽ nhả trong vòng lặp của OLE).
    ui.window().dispatch_event(slint::platform::WindowEvent::PointerExited);
    let du_lieu = match ole::tao_du_lieu(&cac_muc) {
        Ok(d) => d,
        Err(e) => return bo.bao(&e),
    };
    // SAFETY: COM is already initialized on the UI thread (winit's OLE); objects are released on function exit.
    // SAFETY: COM của luồng giao diện đã có (OLE của winit); đối tượng thả khi ra khỏi hàm.
    unsafe {
        if let Ok(h) = CoCreateInstance::<_, IDragSourceHelper2>(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER) {
            let _ = h.SetFlags(DSH_ALLOWDROPDESCRIPTIONTEXT.0 as u32);
            let _ = h.InitializeFromWindow(None, Some(&POINT { x, y }), &du_lieu);
        }
    }
    let nguon: IDropSource = nguon_ole::NguonOle { phai, du_lieu: du_lieu.clone() }.into();
    let mut hu = DROPEFFECT(0);
    DANG_KEO.with(|d| d.set(true));
    // SAFETY: data and source live until the call ends; OLE's modal loop runs on this thread.
    // SAFETY: dữ liệu và nguồn sống tới hết lời gọi; vòng lặp modal của OLE chạy trên luồng này.
    let _ = unsafe { DoDragDrop(&du_lieu, &nguon, DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK, &mut hu) };
    DANG_KEO.with(|d| d.set(false));
    let _ = hwnd;
    // The target (Explorer, the desktop...) may have moved / deleted items: re-list.
    // Đích (Explorer, màn hình nền...) có thể đã chuyển / xoá mục: liệt kê lại.
    sau(|bo| bo.tai_lai_cac_ngan());
}

// ======================= Subclass and registration =======================
// ======================= Subclass và đăng ký =======================

const MA_SUBCLASS: usize = 0x4b45_4f54;

unsafe extern "system" fn xu_ly(hwnd: windows_sys::Win32::Foundation::HWND, msg: u32, wparam: usize, lparam: isize, _ma: usize, _dl: usize) -> isize {
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXDOUBLECLK, SM_CXDRAG, SM_CYDOUBLECLK, SM_CYDRAG, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCDESTROY, WM_RBUTTONDOWN, WM_RBUTTONUP,
    };
    let xy = || ((lparam & 0xffff) as i16 as i32, ((lparam >> 16) & 0xffff) as i16 as i32);
    match msg {
        WM_LBUTTONDOWN | WM_RBUTTONDOWN if !DANG_KEO.with(|d| d.get()) => {
            CHO_CHON.with(|c| c.set(None));
            let (x, y) = xy();
            // Second click of a double-click: do not probe rows (do not start a drag), since this click opens
            // the item (src/noi_day.rs, la_bam_dup); probing rows would also fire fake hover events into Slint.
            // Cú thứ hai của một lần bấm đúp: không dò hàng (không bắt đầu kéo), vì cú này mở
            // mục (src/noi_day.rs, la_bam_dup); dò hàng còn bắn sự kiện rê chuột giả vào Slint.
            if msg == WM_LBUTTONDOWN {
                let truoc = NHAN_TRUOC.with(|n| n.replace(Some((std::time::Instant::now(), x, y))));
                let thu_hai = truoc.is_some_and(|(luc, x0, y0)| {
                    luc.elapsed().as_millis() <= u128::from(windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime())
                        && (x - x0).abs() <= GetSystemMetrics(SM_CXDOUBLECLK)
                        && (y - y0).abs() <= GetSystemMetrics(SM_CYDOUBLECLK)
                });
                if thu_hai {
                    NHAN_TRUOC.with(|n| n.set(None));
                    NHAN.with(|n| n.set(None));
                    return DefSubclassProc(hwnd, msg, wparam, lparam);
                }
            }
            // Probe the row under the press before Slint receives it (afterwards Slint captures the mouse on the row).
            // Dò hàng dưới chỗ nhấn trước khi Slint nhận cú nhấn (sau đó Slint giữ chuột ở hàng).
            let vung = bo_hien_tai().and_then(|b| b.ui()).and_then(|ui| do_vung(&ui, x, y));
            let nhan = match vung {
                Some(Vung::Hang { ngan, hang }) => Some((x, y, msg == WM_RBUTTONDOWN, ngan, hang)),
                _ => None,
            };
            NHAN.with(|n| n.set(nhan));
        }
        WM_MOUSEMOVE => {
            if let Some((x0, y0, phai, ngan, hang)) = NHAN.with(|n| n.get()) {
                let nut = if phai { 0x2 } else { 0x1 };
                if wparam & nut == 0 {
                    NHAN.with(|n| n.set(None));
                } else {
                    let (x, y) = xy();
                    if (x - x0).abs() > GetSystemMetrics(SM_CXDRAG) || (y - y0).abs() > GetSystemMetrics(SM_CYDRAG) {
                        NHAN.with(|n| n.set(None));
                        // The press was on the empty part of a row: a drag-select (src/quet.rs).
                        // Cú nhấn vào phần trống của hàng: là quét chọn (src/quet.rs).
                        if !phai && crate::quet::dang_cho() {
                            return DefSubclassProc(hwnd, msg, wparam, lparam);
                        }
                        CHO_CHON.with(|c| c.set(None));
                        bat_dau_keo(hwnd as isize, x0, y0, phai, ngan, hang);
                        return 0;
                    }
                }
            }
        }
        WM_LBUTTONUP | WM_RBUTTONUP => {
            // Still set: the press was on a row and did not turn into a drag.
            // Còn đặt: cú nhấn nằm trên một hàng và không thành kéo.
            let tren_hang = NHAN.with(|n| n.take()).is_some_and(|(_, _, phai, _, _)| !phai);
            if msg == WM_LBUTTONUP {
                let kq = DefSubclassProc(hwnd, msg, wparam, lparam);
                if let Some((ngan, hang)) = CHO_CHON.with(|c| c.take()) {
                    sau(move |bo| bo.doi_vung_chon(ngan, |n| n.bam_chon(hang, false, false)));
                }
                // Folder Options ▸ Single-click to open (src/noi_day.rs).
                // Folder Options ▸ Bấm một lần để mở (src/noi_day.rs).
                sau(move |bo| crate::noi_day::nha_chuot_tren_hang(bo, tren_hang));
                return kq;
            }
        }
        WM_NCDESTROY => {
            RemoveWindowSubclass(hwnd, Some(xu_ly), MA_SUBCLASS);
            DA_GAN.with(|d| d.set(0));
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

/// Attaches drag and drop to the window once winit has created it: removes winit's drop target, registers
/// the app's own, and installs the subclass to start drags.
/// Gắn kéo thả vào cửa sổ khi winit đã tạo cửa sổ: bỏ bộ nhận thả của winit, đăng ký bộ của
/// ứng dụng, gắn subclass để bắt đầu kéo.
pub fn khoi_tao(bo: &BoDieuKhien) {
    let Some(ui) = bo.ui() else { return };
    let yeu = ui.as_weak();
    let _ = slint::spawn_local(async move {
        use slint::winit_030::WinitWindowAccessor;
        let Some(ui) = yeu.upgrade() else { return };
        if ui.window().winit_window().await.is_err() {
            return;
        }
        let Some(hwnd) = che_do::hwnd(&ui) else { return };
        if let Err(e) = gan(hwnd) {
            eprintln!("keo_tha: {e}");
        }
    });
}

fn gan(hwnd: isize) -> Result<(), String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    use windows::Win32::System::Ole::{IDropTarget, OleInitialize, RegisterDragDrop, RevokeDragDrop};
    use windows::Win32::UI::Shell::{CLSID_DragDropHelper, IDropTargetHelper};
    use windows_sys::Win32::UI::Shell::SetWindowSubclass;
    if DA_GAN.with(|d| d.get()) == hwnd {
        return Ok(());
    }
    // SAFETY: UI thread; OleInitialize is reference-counted (if winit already called it, it only bumps the count).
    // SAFETY: luồng giao diện; OleInitialize đếm tham chiếu (winit đã gọi thì chỉ tăng đếm).
    unsafe {
        let _ = OleInitialize(None);
        let _ = RevokeDragDrop(HWND(hwnd as _));
        let tro_giup: Option<IDropTargetHelper> = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok();
        let dich: IDropTarget = dich_ole::DichOle { hwnd, tro_giup }.into();
        RegisterDragDrop(HWND(hwnd as _), &dich).map_err(|e| format!("không đăng ký nhận thả được ({e})"))?;
        SetWindowSubclass(hwnd as _, Some(xu_ly), MA_SUBCLASS, 0);
    }
    DA_GAN.with(|d| d.set(hwnd));
    Ok(())
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    struct Tam(PathBuf);
    impl Tam {
        fn moi(ten: &str) -> Tam {
            let p = std::env::temp_dir().join(format!("qlt_keo_tha_{}_{ten}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            Tam(p)
        }
    }
    impl Drop for Tam {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const TAT_CA: u32 = CHO_CHEP | CHO_CHUYEN | CHO_LOI_TAT;

    #[test]
    fn chon_kieu_theo_o_va_phim() {
        use KieuTha::*;
        // No key: same drive moves, different drive copies.
        // Không phím: cùng ổ chuyển, khác ổ chép.
        assert_eq!(chon_kieu_tha(true, false, false, false, TAT_CA), Chuyen);
        assert_eq!(chon_kieu_tha(false, false, false, false, TAT_CA), Chep);
        // Ctrl copies, Shift moves (even across drives), Alt / Ctrl+Shift make a shortcut.
        // Ctrl chép, Shift chuyển (kể cả khác ổ), Alt / Ctrl+Shift lối tắt.
        assert_eq!(chon_kieu_tha(true, true, false, false, TAT_CA), Chep);
        assert_eq!(chon_kieu_tha(false, false, true, false, TAT_CA), Chuyen);
        assert_eq!(chon_kieu_tha(true, false, false, true, TAT_CA), LoiTat);
        assert_eq!(chon_kieu_tha(false, true, true, false, TAT_CA), LoiTat);
        // Source allows copy only: no key copies; forcing a move with Shift cannot drop.
        // Nguồn chỉ cho chép: không phím thì chép; ép chuyển bằng Shift thì không thả được.
        assert_eq!(chon_kieu_tha(true, false, false, false, CHO_CHEP), Chep);
        assert_eq!(chon_kieu_tha(true, false, true, false, CHO_CHEP), KhongDuoc);
        assert_eq!(chon_kieu_tha(true, false, false, false, 0), KhongDuoc);
    }

    #[test]
    fn khong_tha_vao_chinh_no() {
        let t = Tam::moi("chinh_no");
        let a = t.0.join("A");
        let con = a.join("con").join("chau");
        std::fs::create_dir_all(&con).unwrap();
        let b = t.0.join("B");
        std::fs::create_dir(&b).unwrap();
        let ds = vec![a.clone()];
        assert_eq!(tha_vao_chinh_no(&ds, &a), Some(&a));
        assert_eq!(tha_vao_chinh_no(&ds, &con), Some(&a));
        // A folder whose name starts the same ("A2") is not a subfolder.
        // Thư mục tên bắt đầu giống ("A2") không phải thư mục con.
        assert_eq!(tha_vao_chinh_no(&ds, &t.0.join("A2")), None);
        assert_eq!(xet_tha(&ds, &con, false, false, false, TAT_CA), KieuTha::KhongDuoc);
        assert_eq!(xet_tha(&ds, &con, true, false, false, TAT_CA), KieuTha::KhongDuoc);
        // A shortcut to itself is allowed (like Explorer).
        // Lối tắt tới chính nó thì được (như Explorer).
        assert_eq!(xet_tha(&ds, &con, false, false, true, TAT_CA), KieuTha::LoiTat);
        // Moving into its own containing folder: nothing to do; copying is allowed (keep both).
        // Chuyển vào chính thư mục đang chứa: không có gì để làm; chép thì được (giữ cả hai).
        assert_eq!(xet_tha(&ds, &t.0, false, false, false, TAT_CA), KieuTha::KhongDuoc);
        assert_eq!(xet_tha(&ds, &t.0, true, false, false, TAT_CA), KieuTha::Chep);
        assert_eq!(xet_tha(&ds, &b, false, false, false, TAT_CA), KieuTha::Chuyen);
    }

    /// Shell drag data for temp files, reads CF_HDROP back and runs the drop handling (no mouse:
    /// a real `DoDragDrop` cannot be tested automatically) and the plan via `quy_tac` with undo.
    /// Dữ liệu kéo của shell cho tệp tạm, đọc lại CF_HDROP rồi chạy phần xử lý thả (không chuột:
    /// `DoDragDrop` thật không kiểm được tự động) và kế hoạch qua `quy_tac` có hoàn tác.
    #[test]
    fn du_lieu_shell_va_xu_ly_tha() {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
        // SAFETY: initializes COM for the test thread.
        // SAFETY: khởi động COM cho luồng kiểm thử.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let t = Tam::moi("du_lieu");
        let nguon = t.0.join("nguon");
        let dich = t.0.join("dich");
        std::fs::create_dir_all(nguon.join("tm")).unwrap();
        std::fs::create_dir(&dich).unwrap();
        std::fs::write(nguon.join("a.txt"), b"aaa").unwrap();
        std::fs::write(nguon.join("tm").join("b.txt"), b"bb").unwrap();
        let ds = vec![nguon.join("a.txt"), nguon.join("tm")];
        let du_lieu = tao_du_lieu(&ds).expect("tạo dữ liệu shell");
        assert_eq!(doc_tep(&du_lieu), ds);
        // The drag caption can be written into the shell data.
        // Câu cạnh hình kéo ghi được vào dữ liệu shell.
        ole::dat_mo_ta(&du_lieu, Some((KieuTha::Chuyen, "dich")));
        assert!(ole::doc(&du_lieu, ole::dang_ky("DropDescription"), -1).is_some());
        // No key, same drive: move; Ctrl: copy; dropping into a subfolder of a dragged item: not allowed.
        // Không phím, cùng ổ: chuyển; Ctrl: chép; thả vào thư mục con của mục kéo: không được.
        assert_eq!(phan_tich_tha(&du_lieu, &dich, 0, TAT_CA).1, KieuTha::Chuyen);
        let (cac, kieu) = phan_tich_tha(&du_lieu, &dich, 8, TAT_CA);
        assert_eq!(kieu, KieuTha::Chep);
        assert_eq!(phan_tich_tha(&du_lieu, &nguon.join("tm"), 0, TAT_CA).1, KieuTha::KhongDuoc);
        // Copy as on drop (no name conflict): run through quy_tac then undo.
        // Chép như khi thả (không trùng tên): chạy qua quy_tac rồi hoàn tác.
        let kh = thao_tac::dan_giai(&cac, &dich, false, &|_| thao_tac::CachGiai::GiuCaHai);
        let nk = quy_tac::ap_dung(&kh);
        assert!(nk.tron_ven(), "{:?}", nk.loi);
        assert_eq!(std::fs::read(dich.join("tm").join("b.txt")).unwrap(), b"bb");
        assert!(quy_tac::hoan_tac(&nk).tron_ven());
        assert!(!dich.join("a.txt").exists() && !dich.join("tm").exists());
        // Shortcut (Alt).
        // Lối tắt (Alt).
        let (cac, kieu) = phan_tich_tha(&du_lieu, &dich, 0x20, TAT_CA);
        assert_eq!(kieu, KieuTha::LoiTat);
        let nk = quy_tac::ap_dung(&thao_tac::tao_loi_tat(&cac, &dich));
        assert!(nk.tron_ven(), "{:?}", nk.loi);
        assert!(std::fs::read_dir(&dich).unwrap().any(|m| m.unwrap().path().extension().is_some_and(|e| e == "lnk")));
    }

    #[test]
    fn tep_ao_thanh_tep_moi() {
        let t = Tam::moi("tep_ao");
        std::fs::write(t.0.join("thu.txt"), b"cu").unwrap();
        let kh = ke_hoach_tep_ao(&t.0, vec![("thu.txt".into(), b"moi".to_vec()), ("thu.txt".into(), b"hai".to_vec()), ("a:b?.msg".into(), b"x".to_vec())]);
        assert!(!kh.co_xung_dot());
        let nk = quy_tac::ap_dung(&kh);
        assert!(nk.tron_ven(), "{:?}", nk.loi);
        assert_eq!(std::fs::read(t.0.join("thu.txt")).unwrap(), b"cu");
        assert_eq!(std::fs::read(t.0.join("thu (2).txt")).unwrap(), b"moi");
        assert_eq!(std::fs::read(t.0.join("thu (3).txt")).unwrap(), b"hai");
        assert_eq!(std::fs::read(t.0.join("a_b_.msg")).unwrap(), b"x");
        assert!(quy_tac::hoan_tac(&nk).tron_ven());
        assert!(!t.0.join("thu (2).txt").exists());
    }
}
