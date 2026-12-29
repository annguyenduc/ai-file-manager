//! Dragging tabs between windows, like File Explorer 11: a tab pulled out of the strip follows the
//! mouse as a card (the_bay.rs); dropped on empty space it becomes a window, dropped on the tab
//! strip of another window it joins that window. A window with a single tab, dragged by that tab,
//! joins the same way.
//!
//! Every window is its own process. Windows of the same session carry a window property
//! ([`danh_dau`]); the source finds the one under the mouse, posts a registered message while
//! hovering (the target opens a gap between its tabs) and hands the tab over with `WM_COPYDATA`.
//! The source closes its tab only after the target has accepted it.
//! Kéo tab giữa các cửa sổ, như File Explorer 11: tab kéo khỏi dải đi theo chuột thành một thẻ
//! (the_bay.rs); thả ở chỗ trống thì thành cửa sổ, thả lên dải tab của cửa sổ khác thì nhập vào cửa
//! sổ đó. Cửa sổ chỉ có một tab, kéo bằng chính tab đó, cũng nhập được như vậy.
//!
//! Mỗi cửa sổ là một tiến trình. Cửa sổ cùng phiên mang một thuộc tính cửa sổ ([`danh_dau`]); bên
//! kéo tìm cửa sổ dưới chuột, gửi một thông điệp đã đăng ký trong lúc rê (bên nhận mở khe giữa các
//! tab) và trao tab bằng `WM_COPYDATA`. Bên kéo chỉ đóng tab của mình khi bên kia đã nhận.

use crate::dieu_khien::{bo_hien_tai, BoDieuKhien};
use crate::the_bay::{Anh, BoAnh, Hinh, The};
use crate::{che_do, cua_so_khung, mot_cua_so, phien, CuaSo, Token, DH, GD};
use loi::TabPhien;
use slint::{ComponentHandle, Timer, TimerMode};
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, IsWindowEnabled, VK_ESCAPE, VK_LBUTTON, VK_RBUTTON};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, EnumWindows, GetAncestor, GetClientRect, GetCursorPos, GetDesktopWindow, GetPropW, GetSystemMetrics, GetWindowLongPtrW, GetWindowPlacement,
    GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed, KillTimer, PostMessageW, RegisterWindowMessageW,
    RemovePropW, SendMessageTimeoutW, SetForegroundWindow, SetPropW, SetTimer, ShowWindow, WindowFromPoint, GA_ROOT, GWL_EXSTYLE, SMTO_ABORTIFHUNG,
    SM_SWAPBUTTON, SW_HIDE, WINDOWPLACEMENT, WM_COPYDATA, WS_EX_TRANSPARENT,
};

/// Where the mouse lands inside a torn-off window (logical): on its first tab.
/// Chuột nằm ở đâu trong cửa sổ vừa tách (lô-gíc): trên tab đầu của nó.
const LECH: (f32, f32) = (60.0, 20.0);
/// Size of the card compared to the window.
/// Cỡ của thẻ so với cửa sổ.
const CO_THE: f32 = 0.4;
/// Marks our `WM_COPYDATA`, and the first line of its text.
/// Dấu của `WM_COPYDATA` mình gửi, và dòng đầu của chữ gửi kèm.
const MA_GUI: usize = 0x514c_5442;
const DAU: &str = "QLT-TAB 1";
/// Same for "do you show this folder? then go to it" (folders opened from outside, src/mot_cua_so.rs).
/// Tương tự cho "có đang mở thư mục này không? có thì tới đó" (thư mục mở từ ngoài, src/mot_cua_so.rs).
const MA_NHO: usize = 0x514c_544d;
const DAU_NHO: &str = "QLT-MO 1";
const TOI_DA_BYTE: usize = 1 << 20;
/// The gap closes when the source stops reporting for this long.
/// Khe tự khép khi bên kéo ngừng báo quá ngần này.
const HET_RE: Duration = Duration::from_millis(400);
const NHAC_RE: Duration = Duration::from_millis(100);
/// Win32 timer repeating the hover report while Windows moves the window (Slint timers may pause).
/// Hẹn giờ Win32 nhắc lại việc rê lúc Windows dời cửa sổ (hẹn giờ của Slint có thể dừng).
const MA_HEN: usize = 0x5154_4e48;

/// This window gave its only tab away: its tabs must not be saved for next time.
/// Cửa sổ này đã trao tab duy nhất đi: không ghi tab của nó cho lần mở sau.
static DA_NHAP: AtomicBool = AtomicBool::new(false);

pub fn da_nhap() -> bool {
    DA_NHAP.load(Ordering::Relaxed)
}

#[derive(PartialEq)]
enum Pha {
    /// Following the mouse.
    /// Đang theo chuột.
    Theo,
    /// Waiting for the window of process `.0` to show, until `.1`.
    /// Chờ cửa sổ của tiến trình `.0` hiện ra, tới `.1`.
    Cho(u32, Instant),
    /// Finishing the last change; `true` quits the app afterwards.
    /// Đang đổi dạng lần cuối; `true` thì sau đó thoát ứng dụng.
    Het(bool),
}

struct Keo {
    the: The,
    pha: Pha,
    tab: Hinh,
    nha_tu: Option<Instant>,
}

thread_local! {
    static KEO: RefCell<Option<Keo>> = const { RefCell::new(None) };
    static NHIP: Timer = Timer::default();
    static HEN_KHE: Timer = Timer::default();
    /// Window being hovered, mouse position and time of the last report.
    /// Cửa sổ đang rê tới, vị trí chuột và lúc báo lần cuối.
    static DICH: Cell<(isize, (i32, i32), Option<Instant>)> = const { Cell::new((0, (0, 0), None)) };
    /// Dragging the window by its only tab: asked for, and really moving.
    /// Kéo cửa sổ bằng tab duy nhất: đã xin, và đang dời thật.
    static CS_XIN: Cell<bool> = const { Cell::new(false) };
    static CS_DANG: Cell<bool> = const { Cell::new(false) };
    static CS_DA_DOI: Cell<bool> = const { Cell::new(false) };
    static CHUOT_THU: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
}

fn rong(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Name of the window property of this session (`None`: this run never trades tabs).
/// Tên thuộc tính cửa sổ của phiên này (`None`: lần chạy này không trao đổi tab).
fn ten_dau() -> Option<&'static [u16]> {
    static TEN: OnceLock<Option<Vec<u16>>> = OnceLock::new();
    TEN.get_or_init(|| mot_cua_so::ten_trao_tab().map(|t| rong(&t))).as_deref()
}

/// Registered message: the mouse hovers (wparam 1) or left (0); lparam is the screen point.
/// Thông điệp đã đăng ký: chuột đang rê (wparam 1) hay đã rời (0); lparam là điểm trên màn hình.
fn ma_re() -> u32 {
    static MA: OnceLock<u32> = OnceLock::new();
    // SAFETY: null-terminated name.
    // SAFETY: tên kết thúc bằng 0.
    *MA.get_or_init(|| unsafe { RegisterWindowMessageW(rong("QuanLyTep.ReTab").as_ptr()) })
}

fn goi_diem((x, y): (i32, i32)) -> LPARAM {
    ((x as u32 as u64) | ((y as u32 as u64) << 32)) as LPARAM
}

fn mo_diem(l: LPARAM) -> (i32, i32) {
    (l as u64 as u32 as i32, ((l as u64) >> 32) as u32 as i32)
}

/// Lets other windows of this session find this one.
/// Để các cửa sổ khác cùng phiên tìm thấy cửa sổ này.
pub fn danh_dau(hwnd: isize) {
    if let Some(ten) = ten_dau() {
        // SAFETY: own window, null-terminated name; removed in `bo_dau`.
        // SAFETY: cửa sổ của mình, tên kết thúc bằng 0; gỡ ở `bo_dau`.
        unsafe { SetPropW(hwnd as HWND, ten.as_ptr(), 1 as _) };
    }
}

pub fn bo_dau(hwnd: HWND) {
    if let Some(ten) = ten_dau() {
        // SAFETY: own window, being destroyed.
        // SAFETY: cửa sổ của mình, đang bị huỷ.
        unsafe { RemovePropW(hwnd, ten.as_ptr()) };
    }
}

fn co_dau(hwnd: HWND) -> bool {
    // SAFETY: reading a property of any window handle is harmless.
    // SAFETY: đọc thuộc tính của tay nắm cửa sổ bất kỳ là vô hại.
    ten_dau().is_some_and(|ten| !unsafe { GetPropW(hwnd, ten.as_ptr()) }.is_null())
}

/// Is `h` a window of this app (any process of the same session)?
/// `h` có phải cửa sổ của ứng dụng này không (tiến trình nào cùng phiên cũng tính)?
pub fn cung_phien(h: isize) -> bool {
    co_dau(h as HWND)
}

unsafe extern "system" fn gom_cua_so(h: HWND, l: LPARAM) -> i32 {
    let ds = &mut *(l as *mut Vec<(HWND, u32)>);
    let mut pid = 0;
    if co_dau(h) && GetWindowThreadProcessId(h, &mut pid) != 0 && pid != std::process::id() {
        ds.push((h, pid));
    }
    1
}

/// Asks the app's other windows whether one of them shows `thu_muc`; that one goes to its tab,
/// selects `chon` and comes forward if `dua_len`. `false`: none does.
/// Hỏi các cửa sổ khác của ứng dụng xem có cửa sổ nào đang mở `thu_muc`; cửa sổ đó tới đúng tab,
/// chọn `chon` và lên trước nếu `dua_len`. `false`: không có.
pub fn nho_cua_so_khac(thu_muc: &Path, chon: Option<&str>, dua_len: bool) -> bool {
    if ten_dau().is_none() {
        return false;
    }
    let mut ds: Vec<(HWND, u32)> = Vec::new();
    // SAFETY: `ds` outlives the synchronous enumeration.
    // SAFETY: `ds` sống lâu hơn lần duyệt (chạy ngay tại chỗ).
    unsafe { EnumWindows(Some(gom_cua_so), &mut ds as *mut Vec<(HWND, u32)> as LPARAM) };
    let chu = ma_hoa_nho(thu_muc, chon, dua_len);
    let goi = COPYDATASTRUCT { dwData: MA_NHO, cbData: chu.len() as u32, lpData: chu.as_ptr() as _ };
    ds.into_iter().any(|(h, pid)| {
        let mut tra = 0usize;
        // SAFETY: Windows copies the text during the call; `chu` outlives it.
        // SAFETY: Windows chép chữ trong lúc gọi; `chu` sống lâu hơn lời gọi.
        unsafe {
            if dua_len {
                AllowSetForegroundWindow(pid);
            }
            SendMessageTimeoutW(h, WM_COPYDATA, 0, &goi as *const COPYDATASTRUCT as LPARAM, SMTO_ABORTIFHUNG, 1000, &mut tra) != 0 && tra == 1
        }
    })
}

/// The text of that question: bring forward, entry to select, folder.
/// Chữ của câu hỏi đó: có đưa lên trước, mục cần chọn, thư mục.
fn ma_hoa_nho(thu_muc: &Path, chon: Option<&str>, dua_len: bool) -> String {
    format!("{DAU_NHO}\n{}\n{}\n{}", u8::from(dua_len), chon.unwrap_or_default(), thu_muc.to_string_lossy())
}

fn giai_ma_nho(chu: &str) -> Option<(bool, Option<String>, PathBuf)> {
    let mut p = chu.splitn(4, '\n');
    if p.next()? != DAU_NHO {
        return None;
    }
    let dua_len = p.next()? == "1";
    let chon = Some(p.next()?.to_string()).filter(|c| !c.is_empty());
    let thu_muc = p.next().filter(|d| !d.is_empty())?;
    Some((dua_len, chon, PathBuf::from(thu_muc)))
}

fn vi_tri_chuot() -> (i32, i32) {
    if let Some(p) = CHUOT_THU.with(|c| c.get()) {
        return p;
    }
    let mut p = POINT { x: 0, y: 0 };
    // SAFETY: `p` is a valid out pointer.
    // SAFETY: `p` là con trỏ ra hợp lệ.
    unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}

fn ra_man_hinh(hwnd: HWND, x: i32, y: i32) -> (i32, i32) {
    let mut p = POINT { x, y };
    // SAFETY: `p` is a valid in/out pointer.
    // SAFETY: `p` là con trỏ vào ra hợp lệ.
    unsafe { ClientToScreen(hwnd, &mut p) };
    (p.x, p.y)
}

/// Screen rectangle of the title strip of a window (the part with the tabs).
/// Khung trên màn hình của dải tiêu đề một cửa sổ (phần có các tab).
fn dai_tieu_de(hwnd: HWND) -> RECT {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    // SAFETY: `r` is a valid out pointer.
    // SAFETY: `r` là con trỏ ra hợp lệ.
    let dpi = unsafe {
        GetClientRect(hwnd, &mut r);
        GetDpiForWindow(hwnd).max(96)
    };
    let (x, y) = ra_man_hinh(hwnd, 0, 0);
    RECT { left: x, top: y, right: x + r.right, bottom: y + (cua_so_khung::cao_tieu_de() * crate::ti_le::dang_ve(dpi as f64 / 96.0)).round() as i32 }
}

fn trong(r: &RECT, (x, y): (i32, i32)) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

struct TimCuaSo {
    diem: (i32, i32),
    toi: HWND,
    thay: HWND,
}

/// Topmost window covering the point, skipping this window and everything the mouse ignores.
/// Cửa sổ trên cùng che điểm đó, bỏ qua cửa sổ này và mọi thứ mà chuột xuyên qua.
unsafe extern "system" fn xet_cua_so(h: HWND, l: LPARAM) -> i32 {
    let t = &mut *(l as *mut TimCuaSo);
    if h == t.toi || IsWindowVisible(h) == 0 || IsIconic(h) != 0 || GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT != 0 {
        return 1;
    }
    let mut an = 0u32;
    DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, &mut an as *mut u32 as _, 4);
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    if an != 0 || GetWindowRect(h, &mut r) == 0 || !trong(&r, t.diem) {
        return 1;
    }
    t.thay = h;
    0
}

/// The window whose tab strip is under the point. `bo_qua_toi`: this window itself is being
/// moved, so look below it; otherwise this window hides what is behind it.
/// Cửa sổ có dải tab nằm dưới điểm đó. `bo_qua_toi`: chính cửa sổ này đang được dời nên nhìn
/// xuống dưới nó; không thì cửa sổ này che những gì ở sau nó.
fn tim_dich(toi: HWND, diem: (i32, i32), bo_qua_toi: bool) -> Option<HWND> {
    ten_dau()?;
    // SAFETY: plain queries; `t` outlives the synchronous enumeration.
    // SAFETY: chỉ hỏi thông tin; `t` sống lâu hơn lần duyệt (chạy ngay tại chỗ).
    unsafe {
        let duoi = WindowFromPoint(POINT { x: diem.0, y: diem.1 });
        let mut h = if duoi.is_null() { duoi } else { GetAncestor(duoi, GA_ROOT) };
        if h == toi && !bo_qua_toi {
            return None;
        }
        if h.is_null() || h == toi || h == GetDesktopWindow() {
            let mut t = TimCuaSo { diem, toi: if bo_qua_toi { toi } else { std::ptr::null_mut() }, thay: std::ptr::null_mut() };
            EnumWindows(Some(xet_cua_so), &mut t as *mut TimCuaSo as LPARAM);
            h = t.thay;
        }
        (!h.is_null() && h != toi && co_dau(h) && IsWindowEnabled(h) != 0 && trong(&dai_tieu_de(h), diem)).then_some(h)
    }
}

/// Reports hovering to the target (and leaving to the previous one).
/// Báo cho cửa sổ đích là đang rê tới (và báo cửa sổ trước là đã rời).
fn bao_re(dich: Option<HWND>, diem: (i32, i32)) {
    let moi = dich.map_or(0, |h| h as isize);
    let (cu, diem_cu, luc) = DICH.with(|d| d.get());
    // SAFETY: posting to a window that may be gone only fails.
    // SAFETY: gửi tới cửa sổ có thể đã mất thì chỉ báo lỗi.
    unsafe {
        if cu != 0 && cu != moi {
            PostMessageW(cu as HWND, ma_re(), 0, 0);
        }
        if moi != 0 && (cu != moi || diem != diem_cu || luc.is_none_or(|l| l.elapsed() >= NHAC_RE)) {
            PostMessageW(moi as HWND, ma_re(), 1, goi_diem(diem));
            return DICH.with(|d| d.set((moi, diem, Some(Instant::now()))));
        }
    }
    if moi == 0 {
        DICH.with(|d| d.set((0, (0, 0), None)));
    }
}

fn ma_hoa((x, y): (i32, i32), ds: &[TabPhien]) -> String {
    format!("{DAU}\n{x}\t{y}\n{}", phien::chuoi_phien(ds, 0))
}

fn giai_ma(chu: &str) -> Option<((i32, i32), Vec<TabPhien>)> {
    let (dau, con) = chu.split_once('\n')?;
    let (diem, con) = con.split_once('\n')?;
    let (x, y) = diem.split_once('\t')?;
    let ds = phien::doc_phien(con).0;
    (dau == DAU && !ds.is_empty()).then_some(((x.parse().ok()?, y.parse().ok()?), ds))
}

/// Hands tabs to another window. `true` only when it accepted them.
/// Trao tab cho cửa sổ khác. Chỉ `true` khi bên đó đã nhận.
fn gui_tab(toi: HWND, dich: HWND, diem: (i32, i32), ds: &[TabPhien]) -> bool {
    let chu = ma_hoa(diem, ds);
    let goi = COPYDATASTRUCT { dwData: MA_GUI, cbData: chu.len() as u32, lpData: chu.as_ptr() as _ };
    let mut tra = 0usize;
    // SAFETY: Windows copies the text during the call; `chu` outlives it.
    // SAFETY: Windows chép chữ trong lúc gọi; `chu` sống lâu hơn lời gọi.
    let ok = unsafe {
        SendMessageTimeoutW(dich, WM_COPYDATA, toi as WPARAM, &goi as *const COPYDATASTRUCT as LPARAM, SMTO_ABORTIFHUNG, 2000, &mut tra)
    };
    DICH.with(|d| d.set((0, (0, 0), None)));
    if ok != 0 && tra == 1 {
        if !che_do::la_tu_dong() {
            // SAFETY: this process has the foreground, so it may pass it on.
            // SAFETY: tiến trình này đang ở tiền cảnh nên được chuyển cho cửa sổ khác.
            unsafe { SetForegroundWindow(dich) };
        }
        return true;
    }
    // SAFETY: as in `bao_re`.
    // SAFETY: như ở `bao_re`.
    unsafe { PostMessageW(dich, ma_re(), 0, 0) };
    false
}

// ----- The window receiving a tab -----
// ----- Cửa sổ nhận tab -----

fn dat_re(ui: &CuaSo, hwnd: HWND, diem: (i32, i32)) {
    let ti_le = ui.window().scale_factor();
    let dh = ui.global::<DH>();
    dh.set_nhap_tuc(false);
    dh.set_nhap_rong(ui.window().size().width as f32 / ti_le);
    dh.set_nhap_x((diem.0 - ra_man_hinh(hwnd, 0, 0).0) as f32 / ti_le);
    dh.set_nhap_bat(true);
}

fn nhan_re(ui: &CuaSo, hwnd: HWND, re: bool, diem: (i32, i32)) {
    if !re {
        HEN_KHE.with(|h| h.stop());
        return ui.global::<DH>().set_nhap_bat(false);
    }
    dat_re(ui, hwnd, diem);
    let yeu = ui.as_weak();
    HEN_KHE.with(|h| {
        h.start(TimerMode::SingleShot, HET_RE, move || {
            if let Some(ui) = yeu.upgrade() {
                ui.global::<DH>().set_nhap_bat(false);
            }
        })
    });
}

fn nhan_tab(ui: &CuaSo, hwnd: HWND, diem: (i32, i32), ds: &[TabPhien]) {
    let Some(bo) = bo_hien_tai() else { return };
    dat_re(ui, hwnd, diem);
    let dh = ui.global::<DH>();
    let cho = dh.get_cho_chen().max(0) as usize;
    // The real tab replaces the gap: close it without animation.
    // Tab thật thay chỗ cái khe: khép khe ngay, không hoạt cảnh.
    HEN_KHE.with(|h| h.stop());
    dh.set_nhap_tuc(true);
    dh.set_nhap_bat(false);
    for (i, t) in ds.iter().enumerate() {
        for yc in bo.sua(|tt| tt.chen_tab(cho + i, t)) {
            bo.chay(yc);
        }
    }
    bo.dat_lai_hang();
    bo.dong_bo();
    mot_cua_so::thu_len_chinh();
    if che_do::la_tu_dong() {
        println!("[nhap_tab] cho={cho} so_tab={}", bo.trang_thai.borrow().so_tab());
    }
}

/// Window messages of tab dragging (called from the subclass in cua_so_khung.rs). `Some` is the
/// answer to return; `None` lets the message go on.
/// Thông điệp cửa sổ của việc kéo tab (gọi từ subclass ở cua_so_khung.rs). `Some` là câu trả lời;
/// `None` thì thông điệp đi tiếp.
///
/// # Safety
/// `hwnd` is this app's window and the parameters come from Windows.
/// `hwnd` là cửa sổ của ứng dụng và tham số do Windows đưa tới.
pub unsafe fn thong_diep(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<isize> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_MOVING, WM_TIMER};
    let tay_nam = hwnd as isize;
    match msg {
        WM_COPYDATA => {
            let goi = (lparam as *const COPYDATASTRUCT).as_ref()?;
            if goi.dwData == MA_NHO && !goi.lpData.is_null() && goi.cbData as usize <= TOI_DA_BYTE {
                let byte = std::slice::from_raw_parts(goi.lpData as *const u8, goi.cbData as usize);
                let Some((dua_len, chon, thu_muc)) = std::str::from_utf8(byte).ok().and_then(giai_ma_nho) else { return Some(0) };
                let co = bo_hien_tai().is_some_and(|b| b.trang_thai.try_borrow().is_ok_and(|t| t.tim_tab_dang_mo(&thu_muc).is_some()));
                return Some((co && cua_so_khung::dat_sau(move |_| mot_cua_so::nhan_tu_cua_so_khac(&thu_muc, chon, dua_len))) as isize);
            }
            if goi.dwData != MA_GUI {
                return None;
            }
            if goi.lpData.is_null() || goi.cbData as usize > TOI_DA_BYTE || !co_dau(wparam as HWND) {
                return Some(0);
            }
            let byte = std::slice::from_raw_parts(goi.lpData as *const u8, goi.cbData as usize);
            let Some((diem, ds)) = std::str::from_utf8(byte).ok().and_then(giai_ma) else { return Some(0) };
            Some(cua_so_khung::dat_sau(move |ui| nhan_tab(ui, tay_nam as HWND, diem, &ds)) as isize)
        }
        WM_ENTERSIZEMOVE => {
            CS_DANG.with(|c| c.set(CS_XIN.with(|x| x.replace(false))));
            CS_DA_DOI.with(|c| c.set(false));
            if CS_DANG.with(|c| c.get()) {
                SetTimer(hwnd, MA_HEN, NHAC_RE.as_millis() as u32, None);
            }
            None
        }
        WM_MOVING if CS_DANG.with(|c| c.get()) => {
            CS_DA_DOI.with(|c| c.set(true));
            let diem = vi_tri_chuot();
            let dich = tim_dich(hwnd, diem, true);
            bao_re(dich, diem);
            // Over another window's tabs: hang just below them, so the gap stays in sight.
            // Đang ở trên tab của cửa sổ khác: treo ngay dưới dải tab, để vẫn thấy cái khe.
            let (dich, khung) = (dich?, (lparam as *mut RECT).as_mut()?);
            let cao = khung.bottom - khung.top;
            khung.top = dai_tieu_de(dich).bottom + 8;
            khung.bottom = khung.top + cao;
            Some(1)
        }
        WM_TIMER if wparam == MA_HEN => {
            if CS_DANG.with(|c| c.get()) && CS_DA_DOI.with(|c| c.get()) {
                let diem = vi_tri_chuot();
                bao_re(tim_dich(hwnd, diem, true), diem);
            }
            Some(0)
        }
        WM_EXITSIZEMOVE => {
            if CS_DANG.with(|c| c.replace(false)) {
                KillTimer(hwnd, MA_HEN);
                let diem = vi_tri_chuot();
                // Esc puts the window back: the button is still held down then.
                // Esc trả cửa sổ về chỗ cũ: lúc đó nút chuột vẫn đang giữ.
                let huy = CHUOT_THU.with(|c| c.get()).is_none() && (dang_nhan(VK_ESCAPE) || dang_nhan(nut_trai()));
                let dich = tim_dich(hwnd, diem, true).filter(|_| !huy && CS_DA_DOI.with(|c| c.get()));
                match dich.map(|h| h as isize) {
                    Some(d) => {
                        cua_so_khung::dat_sau(move |ui| nhap_ca_cua_so(ui, tay_nam as HWND, d as HWND, diem));
                    }
                    None => bao_re(None, diem),
                }
            }
            None
        }
        _ if msg == ma_re() && msg != 0 => {
            let (re, diem) = (wparam == 1, mo_diem(lparam));
            cua_so_khung::dat_sau(move |ui| nhan_re(ui, tay_nam as HWND, re, diem));
            Some(0)
        }
        _ => None,
    }
}

// ----- The window being dragged from -----
// ----- Cửa sổ có tab bị kéo -----

fn dang_nhan(phim: u16) -> bool {
    // SAFETY: only reads a key state.
    // SAFETY: chỉ đọc trạng thái phím.
    unsafe { GetAsyncKeyState(phim as i32) as u16 & 0x8000 != 0 }
}

/// The physical button acting as the left one.
/// Nút vật lý đang làm nút trái.
fn nut_trai() -> u16 {
    // SAFETY: only reads a setting.
    // SAFETY: chỉ đọc một cài đặt.
    if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0 { VK_RBUTTON } else { VK_LBUTTON }
}

/// Size (physical) the torn-off window will have: this window's, restored if it is maximized.
/// Cỡ (điểm ảnh thật) của cửa sổ sắp tách: bằng cửa sổ này, đang phóng to thì lấy cỡ khôi phục.
fn co_cua_so_moi(ui: &CuaSo, hwnd: HWND) -> (f32, f32) {
    // SAFETY: `p` is a valid, sized out structure.
    // SAFETY: `p` là cấu trúc ra hợp lệ, đã ghi cỡ.
    unsafe {
        if IsZoomed(hwnd) != 0 || ui.window().is_fullscreen() {
            let mut p: WINDOWPLACEMENT = std::mem::zeroed();
            p.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
            let r = if GetWindowPlacement(hwnd, &mut p) != 0 { p.rcNormalPosition } else { std::mem::zeroed() };
            if r.right - r.left > 100 && r.bottom - r.top > 100 {
                return ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
            }
        }
    }
    let co = ui.window().size();
    (co.width as f32, co.height as f32)
}

/// Shapes relative to the mouse: the card and the new window (the mouse stays on its first tab).
/// Các dạng so với chuột: thẻ và cửa sổ mới (chuột vẫn nằm trên tab đầu của nó).
fn hinh_cua_so(ti_le: f32, (rong, cao): (f32, f32), k: f32, mo: f32) -> Hinh {
    Hinh { x: -LECH.0 * ti_le * k, y: -LECH.1 * ti_le * k, rong: rong * k, cao: cao * k, t: 1.0, mo }
}

/// Photographs the window (`co`: size of the window the card stands for) as it will look with tab
/// `vi_tri` alone, and that tab.
/// Chụp cửa sổ (`co`: cỡ cửa sổ mà thẻ đại diện) như khi chỉ còn tab `vi_tri`, và cái tab đó.
fn chup(ui: &CuaSo, vi_tri: i32, co: (f32, f32)) -> Option<(BoAnh, Hinh)> {
    let ti_le = ui.window().scale_factor();
    ui.global::<DH>().set_chup_tab(vi_tri);
    let hinh = ui.window().take_snapshot();
    ui.global::<DH>().set_chup_tab(-1);
    let hinh = hinh.ok()?;
    ui.window().request_redraw();
    let nen = ui.global::<Token>().get_nen();
    let nen = (nen.red() as u32) << 16 | (nen.green() as u32) << 8 | nen.blue() as u32;
    let goc = Anh::tu_rgba(hinh.as_bytes(), hinh.width() as usize, hinh.height() as usize, nen);
    let dh = ui.global::<DH>();
    let px = |v: f32| (v * ti_le).round().max(0.0) as usize;
    // Hidden tabs keep their spacing, so the tab sits a little further right.
    // Các tab ẩn vẫn còn khoảng cách, nên tab nằm lệch phải một chút.
    let token = ui.global::<Token>();
    let x_tab = token.get_k2() + token.get_k1() * vi_tri as f32;
    let tab = goc.cat(px(x_tab), px(dh.get_nhan_tab_y()), px(token.get_rong_tab_toi_da()), px(dh.get_nhan_tab_cao()));
    let h_tab =
        Hinh { x: -dh.get_nhan_x() * ti_le, y: -dh.get_nhan_y() * ti_le, rong: tab.rong.max(8) as f32, cao: tab.cao.max(8) as f32, t: 0.0, mo: 1.0 };
    // Same proportions as the new window, from the top left corner: nothing looks stretched.
    // Cùng tỉ lệ với cửa sổ mới, tính từ góc trên trái: hình không bị kéo dãn.
    let (w, h) = (goc.rong as f32, goc.cao as f32);
    let k = (w / co.0).min(h / co.1);
    let cua_so = goc.cat(0, 0, (co.0 * k).round() as usize, (co.1 * k).round() as usize);
    let nho = cua_so.thu_nho((co.0 * CO_THE).round() as usize, (co.1 * CO_THE).round() as usize);
    Some((BoAnh { cua_so, nho, tab, bo_goc: 8.0 * ti_le }, h_tab))
}

fn bat_nhip(ui: &CuaSo) {
    let yeu = ui.as_weak();
    NHIP.with(|n| {
        n.start(TimerMode::Repeated, Duration::from_millis(10), move || {
            if let Some(ui) = yeu.upgrade() {
                nhip(&ui);
            }
        })
    });
}

fn nhip(ui: &CuaSo) {
    let mut huy = false;
    let mut thoat = false;
    let het = KEO.with(|k| {
        let mut k = k.borrow_mut();
        let Some(keo) = k.as_mut() else { return true };
        keo.the.nhip();
        match keo.pha {
            Pha::Theo => {
                let (dich, diem, _) = DICH.with(|d| d.get());
                if dich != 0 {
                    bao_re(Some(dich as HWND), diem);
                }
                // Esc, or the button released without Slint hearing about it: drop the drag.
                // Esc, hay nút đã nhả mà Slint không biết: bỏ lượt kéo.
                if !che_do::la_tu_dong() {
                    keo.nha_tu = if dang_nhan(nut_trai()) { None } else { keo.nha_tu.or(Some(Instant::now())) };
                    huy = dang_nhan(VK_ESCAPE) || keo.nha_tu.is_some_and(|l| l.elapsed() > Duration::from_millis(300));
                }
                false
            }
            Pha::Cho(pid, han) => {
                if pid != 0 && cua_so_da_hien(pid) {
                    // Visible: leave it a moment to paint its first frames under the card.
                    // Đã hiện: chừa một lát để nó vẽ xong mấy khung đầu dưới tấm thẻ.
                    if che_do::la_tu_dong() {
                        println!("[cua_so_moi_hien]");
                    }
                    keo.pha = Pha::Cho(0, han.min(Instant::now() + Duration::from_millis(200)));
                } else if keo.the.xong() && Instant::now() > han {
                    let h = keo.the.hien();
                    keo.the.doi(Hinh { mo: 0.0, ..h });
                    keo.pha = Pha::Het(false);
                }
                false
            }
            Pha::Het(sau_do_thoat) => {
                thoat = sau_do_thoat && keo.the.xong();
                keo.the.xong()
            }
        }
    });
    if huy {
        let dh = ui.global::<DH>();
        dh.set_keo_huy(true);
        dh.set_keo_ra(false);
        dh.set_keo_tab(-1);
        dh.set_keo_toi(-1);
        bo_keo();
    }
    if het {
        NHIP.with(|n| n.stop());
        KEO.with(|k| k.borrow_mut().take());
    }
    if thoat {
        let _ = slint::quit_event_loop();
    }
}

/// The window of process `pid` is on screen.
/// Cửa sổ của tiến trình `pid` đã hiện trên màn hình.
fn cua_so_da_hien(pid: u32) -> bool {
    unsafe extern "system" fn xet(h: HWND, l: LPARAM) -> i32 {
        let t = &mut *(l as *mut (u32, bool));
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        t.1 = pid == t.0 && IsWindowVisible(h) != 0 && co_dau(h);
        i32::from(!t.1)
    }
    let mut t = (pid, false);
    // SAFETY: `t` outlives the synchronous enumeration.
    // SAFETY: `t` sống lâu hơn lần duyệt (chạy ngay tại chỗ).
    unsafe { EnumWindows(Some(xet), &mut t as *mut (u32, bool) as LPARAM) };
    t.1
}

/// Ends the drag without moving anything: the card shrinks back into the tab.
/// Kết thúc lượt kéo mà không dời gì: thẻ thu về thành tab rồi tan.
fn bo_keo() {
    bao_re(None, (0, 0));
    KEO.with(|k| {
        if let Some(keo) = k.borrow_mut().as_mut().filter(|k| k.pha == Pha::Theo) {
            keo.the.doi(Hinh { mo: 0.0, ..keo.tab });
            keo.pha = Pha::Het(false);
        }
    });
}

/// The dragged tab moved to `(x, y)` (logical, in the window). `ngoai`: outside its own strip.
/// Returns whether the tab is out: in a card of its own, or over another window.
/// Tab đang kéo tới `(x, y)` (lô-gíc, trong cửa sổ). `ngoai`: đã ra khỏi dải của nó. Trả về tab có
/// đang ở ngoài không: thành thẻ riêng, hay ở trên cửa sổ khác.
fn keo_di(ui: &CuaSo, vi_tri: i32, x: f32, y: f32, ngoai: bool) -> bool {
    let Some(hwnd) = che_do::hwnd(ui).map(|h| h as HWND) else { return ngoai };
    let ti_le = ui.window().scale_factor();
    let diem = ra_man_hinh(hwnd, (x * ti_le).round() as i32, (y * ti_le).round() as i32);
    let dich = tim_dich(hwnd, diem, false);
    let ra = ngoai || dich.is_some();
    bao_re(dich, diem);
    let dang_theo = KEO.with(|k| k.borrow().as_ref().is_some_and(|k| k.pha == Pha::Theo));
    let co = co_cua_so_moi(ui, hwnd);
    if ra && !dang_theo {
        if ui.global::<GD>().get_tab_hien() != vi_tri {
            ui.global::<GD>().invoke_chon_tab(vi_tri);
        }
        KEO.with(|k| k.borrow_mut().take());
        let giam = ui.global::<Token>().get_giam_hieu_ung();
        if let Some((anh, tab)) = chup(ui, vi_tri, co) {
            if let Some(the) = The::moi(anh, diem, tab, giam) {
                KEO.with(|k| *k.borrow_mut() = Some(Keo { the, pha: Pha::Theo, tab, nha_tu: None }));
                bat_nhip(ui);
            }
        }
    }
    KEO.with(|k| {
        if let Some(keo) = k.borrow_mut().as_mut().filter(|k| k.pha == Pha::Theo) {
            keo.the.dat_neo(diem);
            keo.the.doi(match (dich, ra) {
                (Some(_), _) => keo.tab,
                (None, true) => hinh_cua_so(ti_le, co, CO_THE, 0.94),
                (None, false) => Hinh { mo: 0.0, ..keo.tab },
            });
        }
    });
    ra
}

/// The tab was dropped outside its strip: it joins the window under the mouse, or opens its own.
/// Tab được thả ngoài dải của nó: nhập vào cửa sổ dưới chuột, hay mở cửa sổ riêng.
fn tha(ui: &CuaSo, bo: &BoDieuKhien, vi_tri: i32) {
    let Some(hwnd) = che_do::hwnd(ui).map(|h| h as HWND) else { return bo_keo() };
    let ti_le = ui.window().scale_factor();
    let diem = KEO.with(|k| k.borrow().as_ref().map(|k| k.the.neo())).unwrap_or_else(vi_tri_chuot);
    if let Some(dich) = tim_dich(hwnd, diem, false) {
        let ds = bo.trang_thai.borrow().phien().0;
        let Some(tab) = ds.get(vi_tri as usize) else { return bo_keo() };
        if gui_tab(hwnd, dich, diem, std::slice::from_ref(tab)) {
            ui.global::<GD>().invoke_dong_tab(vi_tri);
        } else {
            bao_khong_nhap(bo);
        }
        return bo_keo();
    }
    let co = co_cua_so_moi(ui, hwnd);
    let goc = (diem.0 - (LECH.0 * ti_le) as i32, diem.1 - (LECH.1 * ti_le) as i32);
    match mot_cua_so::tach_tab(bo, vi_tri as usize, goc, (co.0 / ti_le, co.1 / ti_le)) {
        None => bo_keo(),
        Some(pid) => {
            ui.global::<GD>().invoke_dong_tab(vi_tri);
            bao_re(None, diem);
            KEO.with(|k| {
                if let Some(keo) = k.borrow_mut().as_mut() {
                    keo.the.doi(hinh_cua_so(ti_le, co, 1.0, 1.0));
                    keo.pha = Pha::Cho(pid, Instant::now() + Duration::from_secs(if pid == 0 { 0 } else { 4 }));
                }
            });
        }
    }
}

fn bao_khong_nhap(bo: &BoDieuKhien) {
    bo.bao(loi::ngon_ngu::tr("The other window didn't accept the tab, so it stays here.", "Cửa sổ kia không nhận tab nên tab vẫn ở lại đây."));
}

/// This window (one tab) was dropped on another window's tabs: hand the tab over, then close.
/// Cửa sổ này (một tab) được thả lên dải tab của cửa sổ khác: trao tab rồi đóng.
fn nhap_ca_cua_so(ui: &CuaSo, hwnd: HWND, dich: HWND, diem: (i32, i32)) {
    let Some(bo) = bo_hien_tai() else { return bao_re(None, diem) };
    if crate::quy_tac_gd::dang_chay() || crate::quy_tac_gd::so_viec_ngoai() > 0 || crate::agent_gd::ban() {
        bao_re(None, diem);
        return bo.bao(loi::ngon_ngu::tr(
            "This window is still working. Wait for it to finish, then drag it again.",
            "Cửa sổ này đang chạy dở việc. Đợi xong rồi kéo lại.",
        ));
    }
    let ds = bo.trang_thai.borrow().phien().0;
    let co = ui.window().size();
    let hinh = chup(ui, 0, (co.width as f32, co.height as f32));
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    // SAFETY: own window, valid out pointer.
    // SAFETY: cửa sổ của mình, con trỏ ra hợp lệ.
    unsafe { GetWindowRect(hwnd, &mut r) };
    if !gui_tab(hwnd, dich, diem, &ds) {
        return bao_khong_nhap(&bo);
    }
    DA_NHAP.store(true, Ordering::Relaxed);
    let giam = ui.global::<Token>().get_giam_hieu_ung();
    let keo = hinh.and_then(|(anh, tab)| {
        let dau = Hinh {
            x: (r.left - diem.0) as f32,
            y: (r.top - diem.1) as f32,
            rong: (r.right - r.left) as f32,
            cao: (r.bottom - r.top) as f32,
            t: 1.0,
            mo: 1.0,
        };
        let mut the = The::moi(anh, diem, dau, giam)?;
        the.doi(Hinh { mo: 0.3, ..tab });
        Some(Keo { the, pha: Pha::Het(true), tab, nha_tu: None })
    });
    // The card now shows the window's picture: the window itself can go.
    // Thẻ đã hiện hình của cửa sổ: cửa sổ thật ẩn đi được rồi.
    // SAFETY: own window.
    // SAFETY: cửa sổ của mình.
    unsafe { ShowWindow(hwnd, SW_HIDE) };
    if keo.is_none() {
        let _ = slint::quit_event_loop();
        return;
    }
    KEO.with(|k| *k.borrow_mut() = keo);
    bat_nhip(ui);
}

/// A window drag starts; `bang_tab`: by its only tab (only then can it join another window).
/// Bắt đầu kéo cửa sổ; `bang_tab`: kéo bằng tab duy nhất (chỉ khi đó mới nhập được vào cửa sổ khác).
pub fn xin_keo_cua_so(bang_tab: bool) {
    CS_XIN.with(|c| c.set(bang_tab));
}

pub fn noi(ui: &CuaSo, bo: &std::rc::Rc<BoDieuKhien>) {
    let dh = ui.global::<DH>();
    let yeu = ui.as_weak();
    dh.on_keo_di(move |vi_tri, x, y, ngoai| yeu.upgrade().map_or(ngoai, |ui| keo_di(&ui, vi_tri, x, y, ngoai)));
    let (yeu, b) = (ui.as_weak(), bo.clone());
    dh.on_tach_tab(move |vi_tri| {
        if let Some(ui) = yeu.upgrade().filter(|_| vi_tri >= 0) {
            tha(&ui, &b, vi_tri);
        }
    });
    dh.on_keo_xong(bo_keo);
    let (yeu, b) = (ui.as_weak(), bo.clone());
    dh.on_keo_cua_so_tab(move || {
        if let Some(ui) = yeu.upgrade() {
            ui.global::<GD>().invoke_keo_cua_so();
            xin_keo_cua_so(b.trang_thai.borrow().so_tab() == 1);
        }
    });
}

/// Test steps (kich_ban.rs): `keo-cua-so-tab:x,y` plays the messages Windows sends while a window
/// is dragged to the screen point; `the:<file>` prints the card and saves its picture.
/// Bước thử (kich_ban.rs): `keo-cua-so-tab:x,y` phát lại các thông điệp Windows gửi khi kéo cửa sổ
/// tới điểm đó trên màn hình; `the:<tệp>` in thông tin thẻ và lưu hình của nó.
pub fn thu_keo_cua_so(ui: &CuaSo, diem: (i32, i32), tha_ra: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageW, WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_MOVING};
    let Some(hwnd) = che_do::hwnd(ui).map(|h| h as HWND) else { return };
    CHUOT_THU.with(|c| c.set(Some(diem)));
    let dh = ui.global::<DH>();
    dh.set_nhan_tab_y(4.0);
    dh.set_nhan_tab_cao(32.0);
    dh.set_nhan_x(60.0);
    dh.set_nhan_y(16.0);
    // SAFETY: own window on this thread; `r` outlives the call.
    // SAFETY: cửa sổ của mình trên luồng này; `r` sống lâu hơn lời gọi.
    unsafe {
        if !CS_DANG.with(|c| c.get()) {
            xin_keo_cua_so(true);
            SendMessageW(hwnd, WM_ENTERSIZEMOVE, 0, 0);
        }
        let mut r = RECT { left: diem.0 - 100, top: diem.1 - 30, right: diem.0 + 500, bottom: diem.1 + 400 };
        SendMessageW(hwnd, WM_MOVING, 0, &mut r as *mut RECT as LPARAM);
        println!("[keo_cua_so] dich={} tren={}", DICH.with(|d| d.get().0) != 0, r.top - diem.1);
        if tha_ra {
            SendMessageW(hwnd, WM_EXITSIZEMOVE, 0, 0);
        }
    }
}

pub fn thu_the(tep: &str) {
    KEO.with(|k| match k.borrow().as_ref() {
        None => println!("[the] khong_co"),
        Some(keo) => {
            let (diem, rong, cao) = keo.the.khung_rgba();
            println!("[the] hinh={:?} neo={:?}", keo.the.hien(), keo.the.neo());
            if !tep.is_empty() {
                if let Err(e) = crate::chup::ghi_png(std::path::Path::new(tep), &diem, rong as u32, cao as u32) {
                    eprintln!("{e}");
                }
            }
        }
    });
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn hoi_cua_so_khac_di_ve() {
        let d = PathBuf::from(r"X:\Dự án\Bản vẽ");
        assert_eq!(giai_ma_nho(&ma_hoa_nho(&d, Some("mặt bằng.dwg"), true)), Some((true, Some("mặt bằng.dwg".into()), d.clone())));
        assert_eq!(giai_ma_nho(&ma_hoa_nho(&d, None, false)), Some((false, None, d)));
        assert_eq!(giai_ma_nho("QLT-MO 1\n1\n\n"), None);
        assert_eq!(giai_ma_nho("khac\n1\n\nX:\\a"), None);
    }

    #[test]
    fn goi_diem_giu_so_am() {
        for d in [(0, 0), (-1920, 35), (3000, -700), (i32::MIN, i32::MAX)] {
            assert_eq!(mo_diem(goi_diem(d)), d);
        }
    }

    #[test]
    fn ma_hoa_tab_di_ve() {
        let t = TabPhien { trai: PathBuf::from(r"X:\Dự án"), phai: Some(PathBuf::from(r"X:\b")), hoat_dong: 1 };
        let (diem, ds) = giai_ma(&ma_hoa((-5, 12), std::slice::from_ref(&t))).unwrap();
        assert_eq!(diem, (-5, 12));
        assert_eq!((ds.len(), &ds[0].trai, &ds[0].phai, ds[0].hoat_dong), (1, &t.trai, &t.phai, 1));
        assert!(giai_ma("khac\n1\t2\n").is_none());
        assert!(giai_ma(&ma_hoa((1, 2), &[])).is_none());
    }

    #[test]
    fn the_va_cua_so_cung_diem_chuot() {
        // The mouse sits on the same relative point of the card and of the new window.
        // Chuột nằm ở cùng một điểm tương đối trên thẻ và trên cửa sổ mới.
        let (a, b) = (hinh_cua_so(1.5, (1500.0, 900.0), CO_THE, 1.0), hinh_cua_so(1.5, (1500.0, 900.0), 1.0, 1.0));
        assert!((a.x / a.rong - b.x / b.rong).abs() < 1e-5 && (a.y / a.cao - b.y / b.cao).abs() < 1e-5);
    }
}
