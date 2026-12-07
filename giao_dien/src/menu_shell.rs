//! Commands Windows and other apps add to the right-click menu (IContextMenu), read into plain data
//! so the app draws them in its own menu (src/menu_moi.rs).
//!
//! Each menu opening gets its own STA thread: a slow or stuck extension cannot freeze the window. The
//! thread keeps the real (never shown) Win32 menu alive to fill submenus when they open and to run the
//! chosen command by its ID; after a command it keeps pumping messages while windows it opened remain.
//! Lệnh Windows và ứng dụng khác thêm vào bảng chuột phải (IContextMenu), đọc ra thành dữ liệu thường
//! để ứng dụng vẽ trong bảng của mình (src/menu_moi.rs).
//!
//! Mỗi lần mở bảng có một luồng STA riêng: phần mở rộng chậm hay treo không làm đứng cửa sổ. Luồng giữ
//! bảng Win32 thật (không bao giờ hiện) để lấp bảng con lúc mở và chạy lệnh được chọn theo mã; chạy xong
//! thì còn bơm thông điệp chừng nào cửa sổ lệnh mở ra vẫn còn.

use crate::menu_phai::{bo_dau_tat, shell, Menu, ID_SHELL_CUOI, ID_SHELL_DAU};
use slint::{Rgba8Pixel, SharedPixelBuffer};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::WindowsAndMessaging::HMENU;

/// After a command, the thread lives at least this long. / Sau một lệnh, luồng sống ít nhất chừng này.
const SONG_SAU_LENH: Duration = Duration::from_secs(60);

/// One item read from the Windows menu. / Một mục đọc từ bảng của Windows.
#[derive(Clone, Debug, Default)]
pub struct MucShell {
    pub ten: String,
    /// Canonical verb, lowercase ("" if none). / Động từ chuẩn, chữ thường ("" nếu không có).
    pub dong_tu: String,
    /// Command offset (None: submenu or separator). / Độ lệch mã lệnh (None: bảng con hay vạch).
    pub lech: Option<u32>,
    /// Submenu number for [`Phien::mo_con`]. / Số bảng con cho [`Phien::mo_con`].
    pub con: Option<usize>,
    pub hinh: Option<SharedPixelBuffer<Rgba8Pixel>>,
    pub duoc: bool,
    pub chon: bool,
    pub vach: bool,
}

/// What to build the menu for. / Dựng bảng cho cái gì.
#[derive(Clone, Debug)]
pub struct DeTai {
    /// Items of one folder; empty: the background of `nen`. / Các mục cùng thư mục; rỗng: nền của `nen`.
    pub cac: Vec<PathBuf>,
    pub nen: Option<PathBuf>,
    pub hwnd: isize,
    pub doi_ten: bool,
    /// Shift held: extended verbs. / Giữ Shift: động từ mở rộng.
    pub mo_rong: bool,
}

/// Sent back to the UI (on the worker thread). / Gửi về giao diện (trên luồng phụ).
pub enum TuShell {
    Muc(Result<Vec<MucShell>, String>),
    Con(usize, Vec<MucShell>),
    /// The command ended: error to report. / Lệnh đã xong: lỗi cần báo.
    Xong(Option<String>),
}

enum Lenh {
    Con(usize),
    Goi { lech: u32, diem: (i32, i32), shift: bool, ctrl: bool },
}

/// The Windows part of one open menu; dropping it ends the thread.
/// Phần Windows của một bảng đang mở; bỏ nó thì luồng kết thúc.
pub struct Phien {
    gui: Sender<Lenh>,
    luong: Arc<AtomicU32>,
}

impl Phien {
    /// `tra` is called on the worker thread. / `tra` được gọi trên luồng phụ.
    pub fn moi(dt: DeTai, tra: impl Fn(TuShell) + Send + 'static) -> Option<Phien> {
        let (gui, nhan) = std::sync::mpsc::channel();
        let luong = Arc::new(AtomicU32::new(0));
        let l = luong.clone();
        std::thread::Builder::new()
            .name("menu-shell".into())
            .spawn(move || {
                // SAFETY: own thread ID, so `Phien` can wake the message loop. / SAFETY: mã của luồng này, để `Phien` đánh thức vòng thông điệp.
                l.store(unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() }, Ordering::Release);
                chay(dt, nhan, tra);
            })
            .ok()?;
        Some(Phien { gui, luong })
    }

    fn lam(&self, l: Lenh) {
        if self.gui.send(l).is_ok() {
            self.danh_thuc();
        }
    }

    fn danh_thuc(&self) {
        let id = self.luong.load(Ordering::Acquire);
        if id != 0 {
            // SAFETY: an empty message to our own thread; failing is harmless. / SAFETY: thông điệp rỗng tới luồng của ta; hỏng cũng vô hại.
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW(id, 0, 0, 0) };
        }
    }

    pub fn mo_con(&self, so: usize) {
        self.lam(Lenh::Con(so));
    }

    /// Runs a command; the result comes back as [`TuShell::Xong`]. / Chạy một lệnh; kết quả về bằng [`TuShell::Xong`].
    pub fn goi(&self, lech: u32, diem: (i32, i32), shift: bool, ctrl: bool) {
        // The command may bring its own window to the front. / Lệnh có thể đưa cửa sổ của nó lên trước.
        // SAFETY: plain call, any process may take the foreground. / SAFETY: lời gọi thường, cho tiến trình bất kỳ lên trước.
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(u32::MAX) };
        self.lam(Lenh::Goi { lech, diem, shift, ctrl });
    }
}

fn chay(dt: DeTai, nhan: Receiver<Lenh>, tra: impl Fn(TuShell)) {
    // SAFETY: OLE (STA) for this thread: extensions put and read data objects. / SAFETY: OLE (STA) cho luồng này: phần mở rộng dùng đối tượng dữ liệu.
    if unsafe { windows::Win32::System::Ole::OleInitialize(None) }.is_err() {
        return tra(TuShell::Muc(Err(String::new())));
    }
    let da_goi = phuc_vu(&dt, &nhan, &tra);
    if da_goi {
        con_lai(Instant::now());
    }
    // SAFETY: balances OleInitialize. / SAFETY: cân với OleInitialize.
    unsafe { windows::Win32::System::Ole::OleUninitialize() };
}

/// One build of the Windows menu. Offsets and submenu numbers given out carry the build's number in
/// the high half, so a click always reaches the menu it was read from. Fields drop in this order.
/// Một lần dựng bảng của Windows. Độ lệch và số bảng con đưa ra mang số lần dựng ở nửa cao, nên cú bấm
/// luôn tới đúng bảng đã đọc ra nó. Các trường được bỏ theo thứ tự này.
struct Dot {
    ct: shell::ChuyenTiep,
    menu: Menu,
    cm: windows::Win32::UI::Shell::IContextMenu,
    /// (submenu, position in its parent). / (bảng con, vị trí trong bảng cha).
    con: Vec<(isize, u32)>,
    so: u32,
}

impl Dot {
    fn dung(dt: &DeTai, so: u32) -> Result<Dot, String> {
        let cm = match &dt.nen {
            Some(d) if dt.cac.is_empty() => shell::menu_nen(dt.hwnd, d)?,
            _ => shell::menu_muc(dt.hwnd, &dt.cac)?,
        };
        let menu = Menu::moi().ok_or_else(String::new)?;
        shell::hoi(&cm, menu.0, 0, dt.doi_ten, dt.mo_rong)?;
        Ok(Dot { ct: shell::ChuyenTiep::tu(&cm), menu, cm, con: Vec::new(), so })
    }

    fn doc(&mut self, h: HMENU) -> Vec<MucShell> {
        let mut muc = doc(&self.cm, &self.ct, h, &mut self.con);
        for m in &mut muc {
            m.lech = m.lech.map(|l| l | self.so << 16);
            m.con = m.con.map(|c| c | (self.so as usize) << 16);
        }
        muc
    }
}

/// When the last menu was built. / Lần dựng bảng gần nhất.
static LAN_CUOI: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
/// After this long without a menu, Windows 11 "packaged" commands (WinRAR, Terminal…) start cold and
/// are left out of the first answer: the menu is asked again after these delays.
/// Lâu chừng này không mở bảng thì các lệnh dạng "gói" của Windows 11 (WinRAR, Terminal…) khởi động
/// nguội và vắng trong câu trả lời đầu: hỏi lại bảng sau các khoảng này.
const NGUOI: Duration = Duration::from_secs(30);
const HOI_LAI: [Duration; 2] = [Duration::from_millis(350), Duration::from_millis(1500)];

/// Serves one menu until it is closed or a command has run (`true`).
/// Phục vụ một bảng tới khi bảng đóng hoặc đã chạy một lệnh (`true`).
fn phuc_vu(dt: &DeTai, nhan: &Receiver<Lenh>, tra: &impl Fn(TuShell)) -> bool {
    let nguoi = LAN_CUOI.lock().map(|mut l| l.replace(Instant::now())).ok().flatten().is_none_or(|l| l.elapsed() > NGUOI);
    let mut dot = match Dot::dung(dt, 0) {
        Ok(d) => vec![d],
        Err(e) => {
            tra(TuShell::Muc(Err(e)));
            return false;
        }
    };
    let h = dot[0].menu.0;
    let muc = dot[0].doc(h);
    let mut so_muc = muc.len();
    tra(TuShell::Muc(Ok(muc)));
    let luc = Instant::now();
    let mut hoi_lai = if nguoi { &HOI_LAI[..] } else { &[] };
    loop {
        bom();
        match nhan.try_recv() {
            Ok(Lenh::Con(so)) => {
                // A submenu is being used: the list no longer changes. / Đang dùng bảng con: danh sách thôi không đổi nữa.
                hoi_lai = &[];
                let Some(d) = dot.get_mut(so >> 16) else { continue };
                let Some(&(h, vt)) = d.con.get(so & 0xFFFF) else { continue };
                d.ct.chuyen(windows_sys::Win32::UI::WindowsAndMessaging::WM_INITMENUPOPUP, h as usize, vt as isize);
                let muc = d.doc(h as HMENU);
                tra(TuShell::Con(so, muc));
            }
            Ok(Lenh::Goi { lech, diem, shift, ctrl }) => {
                let Some(d) = dot.get((lech >> 16) as usize) else { continue };
                let thu_muc = dt.nen.clone().or_else(|| dt.cac.first().and_then(|d| d.parent()).map(PathBuf::from));
                let kq = shell::goi(&d.cm, dt.hwnd, lech & 0xFFFF, thu_muc.as_deref(), diem, shift, ctrl);
                tra(TuShell::Xong(kq.err()));
                return true;
            }
            Err(TryRecvError::Disconnected) => return false,
            Err(TryRecvError::Empty) => match hoi_lai.split_first() {
                Some((khi, con_lai)) if luc.elapsed() >= *khi => {
                    hoi_lai = con_lai;
                    if let Ok(mut d) = Dot::dung(dt, dot.len() as u32) {
                        let h = d.menu.0;
                        let muc = d.doc(h);
                        if muc.len() > so_muc {
                            so_muc = muc.len();
                            dot.push(d);
                            tra(TuShell::Muc(Ok(muc)));
                        }
                    }
                }
                _ => cho(100),
            },
        }
    }
}

/// Keeps pumping after a command, while it may still need this thread.
/// Bơm tiếp sau một lệnh, chừng nào lệnh còn có thể cần luồng này.
fn con_lai(tu: Instant) {
    loop {
        bom();
        if tu.elapsed() > SONG_SAU_LENH && !co_cua_so() {
            return;
        }
        cho(500);
    }
}

fn co_cua_so() -> bool {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumThreadWindows, IsWindowVisible};
    unsafe extern "system" fn xet(h: HWND, l: LPARAM) -> i32 {
        if IsWindowVisible(h) != 0 {
            *(l as *mut bool) = true;
            return 0;
        }
        1
    }
    let mut co = false;
    // SAFETY: enumerates this thread's windows; `co` outlives the call. / SAFETY: duyệt cửa sổ của luồng này; `co` sống hết lời gọi.
    unsafe { EnumThreadWindows(windows_sys::Win32::System::Threading::GetCurrentThreadId(), Some(xet), &mut co as *mut bool as LPARAM) };
    co
}

/// Dispatches waiting window messages. / Phát các thông điệp cửa sổ đang chờ.
fn bom() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE};
    // SAFETY: standard message pump of this thread. / SAFETY: vòng bơm thông điệp chuẩn của luồng này.
    unsafe {
        let mut m: MSG = std::mem::zeroed();
        while PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}

/// Waits for a message, at most `ms`. / Chờ một thông điệp, tối đa `ms`.
fn cho(ms: u32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MsgWaitForMultipleObjectsEx, MWMO_INPUTAVAILABLE, QS_ALLINPUT};
    // SAFETY: no handles, only this thread's queue. / SAFETY: không có handle, chỉ hàng đợi của luồng này.
    unsafe { MsgWaitForMultipleObjectsEx(0, std::ptr::null(), ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
}

/// Reads the items of one menu level; submenus are added to `con`.
/// Đọc các mục của một tầng bảng chọn; bảng con thêm vào `con`.
fn doc(cm: &windows::Win32::UI::Shell::IContextMenu, ct: &shell::ChuyenTiep, h: HMENU, con: &mut Vec<(isize, u32)>) -> Vec<MucShell> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetMenuItemCount, GetMenuItemInfoW, MENUITEMINFOW, MFS_CHECKED, MFS_DISABLED, MFT_OWNERDRAW, MFT_SEPARATOR, MIIM_BITMAP, MIIM_DATA, MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_STRING, MIIM_SUBMENU,
    };
    let mut ra = Vec::new();
    // SAFETY: the menu is alive on this thread; structs carry their size, the text buffer holds cch + 1 characters.
    // SAFETY: bảng chọn còn sống trên luồng này; cấu trúc ghi đúng cỡ, bộ đệm chữ chứa cch + 1 ký tự.
    unsafe {
        for i in 0..GetMenuItemCount(h).max(0) as u32 {
            let mut m: MENUITEMINFOW = std::mem::zeroed();
            m.cbSize = std::mem::size_of::<MENUITEMINFOW>() as u32;
            m.fMask = MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_SUBMENU | MIIM_STRING | MIIM_BITMAP | MIIM_DATA;
            if GetMenuItemInfoW(h, i, 1, &mut m) == 0 {
                continue;
            }
            if m.fType & MFT_SEPARATOR != 0 {
                ra.push(MucShell { vach: true, ..Default::default() });
                continue;
            }
            let mut ten = String::new();
            if m.cch > 0 {
                let mut dem = vec![0u16; m.cch as usize + 1];
                let mut m2: MENUITEMINFOW = std::mem::zeroed();
                m2.cbSize = m.cbSize;
                m2.fMask = MIIM_STRING;
                m2.dwTypeData = dem.as_mut_ptr();
                m2.cch = m.cch + 1;
                if GetMenuItemInfoW(h, i, 1, &mut m2) != 0 {
                    ten = String::from_utf16_lossy(&dem[..dem.iter().position(|&c| c == 0).unwrap_or(0)]);
                }
            }
            let ten = bo_dau_tat(ten.split('\t').next().unwrap_or("")).trim().to_string();
            let cua_shell = (ID_SHELL_DAU..=ID_SHELL_CUOI).contains(&m.wID);
            let lech = cua_shell.then(|| m.wID - ID_SHELL_DAU);
            let dong_tu = lech.and_then(|l| shell::dong_tu(cm, l)).unwrap_or_default().to_lowercase();
            // An item an extension draws itself and gives no text for: its help text, else left out.
            // Mục phần mở rộng tự vẽ mà không có chữ: lấy câu giải thích, không có thì bỏ.
            let ten = if ten.is_empty() && m.fType & MFT_OWNERDRAW != 0 { lech.and_then(|l| shell::giai_thich(cm, l)).unwrap_or_default() } else { ten };
            if ten.is_empty() {
                continue;
            }
            let hinh = match m.hbmpItem as isize {
                // HBMMENU_CALLBACK: the extension draws the icon when asked. / HBMMENU_CALLBACK: phần mở rộng vẽ biểu tượng khi được hỏi.
                -1 => ve_bieu_tuong(ct, h, m.wID, m.dwItemData),
                0..=11 => None,
                b => doc_hinh(b),
            };
            let la_con = !m.hSubMenu.is_null();
            if la_con {
                con.push((m.hSubMenu as isize, i));
            }
            ra.push(MucShell {
                ten,
                dong_tu,
                lech: lech.filter(|_| !la_con),
                con: la_con.then(|| con.len() - 1),
                hinh,
                duoc: m.fState & MFS_DISABLED == 0,
                chon: m.fState & MFS_CHECKED != 0,
                vach: false,
            });
        }
    }
    ra
}

/// Premultiplied BGRA rows → the UI's straight RGBA; a picture with no alpha at all is opaque.
/// Các hàng BGRA nhân sẵn → RGBA thẳng của giao diện; hình hoàn toàn không có alpha thì coi là đặc.
fn vao_dem(bgra: &[u8], w: u32, h: u32) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let co_alpha = bgra.chunks_exact(4).any(|p| p[3] != 0);
    if !co_alpha && bgra.chunks_exact(4).all(|p| p[0] | p[1] | p[2] == 0) {
        return None;
    }
    let mut ra = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
    for (d, p) in ra.make_mut_slice().iter_mut().zip(bgra.chunks_exact(4)) {
        let a = if co_alpha { u32::from(p[3]) } else { 255 };
        let thang = |v: u8| (u32::from(v) * 255).checked_div(a).unwrap_or(0).min(255) as u8;
        *d = Rgba8Pixel { r: thang(p[2]), g: thang(p[1]), b: thang(p[0]), a: a as u8 };
    }
    Some(ra)
}

fn doc_hinh(hinh: isize) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    use windows_sys::Win32::Graphics::Gdi::*;
    // SAFETY: the bitmap belongs to the extension and lives as long as the menu; the buffer is w × h × 4 bytes.
    // SAFETY: hình của phần mở rộng, sống cùng bảng chọn; bộ đệm đúng w × h × 4 byte.
    unsafe {
        let mut bm: BITMAP = std::mem::zeroed();
        if GetObjectW(hinh as _, std::mem::size_of::<BITMAP>() as i32, &mut bm as *mut _ as *mut _) == 0 {
            return None;
        }
        let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
        if !(1..=256).contains(&w) || !(1..=256).contains(&h) {
            return None;
        }
        let mut bi = thong_tin(w, h);
        let mut d = vec![0u8; (w * h * 4) as usize];
        let dc = GetDC(std::ptr::null_mut());
        let n = GetDIBits(dc, hinh as _, 0, h as u32, d.as_mut_ptr() as *mut _, &mut bi, DIB_RGB_COLORS);
        ReleaseDC(std::ptr::null_mut(), dc);
        if n == 0 {
            return None;
        }
        if bm.bmBitsPixel < 32 {
            d.chunks_exact_mut(4).for_each(|p| p[3] = 0);
        }
        vao_dem(&d, w as u32, h as u32)
    }
}

fn thong_tin(w: i32, h: i32) -> windows_sys::Win32::Graphics::Gdi::BITMAPINFO {
    use windows_sys::Win32::Graphics::Gdi::{BITMAPINFO, BITMAPINFOHEADER};
    // SAFETY: a plain struct, zero is valid. / SAFETY: cấu trúc thường, giá trị 0 hợp lệ.
    let mut bi: BITMAPINFO = unsafe { std::mem::zeroed() };
    bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bi.bmiHeader.biWidth = w;
    bi.bmiHeader.biHeight = -h;
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    bi
}

/// Asks the extension to draw its icon (as the real menu would), once on black and once on white: the
/// difference gives the transparency.
/// Nhờ phần mở rộng vẽ biểu tượng của nó (như bảng thật sẽ làm), một lần trên nền đen và một lần trên
/// nền trắng: chênh lệch cho độ trong suốt.
fn ve_bieu_tuong(ct: &shell::ChuyenTiep, menu: HMENU, id: u32, du_lieu: usize) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODA_DRAWENTIRE, ODT_MENU};
    use windows_sys::Win32::UI::WindowsAndMessaging::{WM_DRAWITEM, WM_MEASUREITEM};
    const O: i32 = 64;
    // SAFETY: messages with valid structs, drawn into our own 64 × 64 bitmap, everything freed at the end.
    // SAFETY: thông điệp với cấu trúc hợp lệ, vẽ vào hình 64 × 64 của ta, cuối cùng giải phóng hết.
    unsafe {
        let mut mi: MEASUREITEMSTRUCT = std::mem::zeroed();
        mi.CtlType = ODT_MENU;
        mi.itemID = id;
        mi.itemData = du_lieu;
        ct.chuyen(WM_MEASUREITEM, 0, &mut mi as *mut _ as isize)?;
        let (w, h) = ((mi.itemWidth as i32).clamp(0, O), (mi.itemHeight as i32).clamp(0, O));
        if w < 8 || h < 8 {
            return None;
        }
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &thong_tin(w, h), DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if bmp.is_null() {
            DeleteDC(dc);
            return None;
        }
        let cu = SelectObject(dc, bmp as _);
        let n = (w * h * 4) as usize;
        let ve = |nen: u8| -> Vec<u8> {
            std::ptr::write_bytes(bits as *mut u8, nen, n);
            let mut di: DRAWITEMSTRUCT = std::mem::zeroed();
            di.CtlType = ODT_MENU;
            di.itemID = id;
            di.itemAction = ODA_DRAWENTIRE;
            di.hwndItem = menu as _;
            di.hDC = dc;
            di.rcItem = RECT { left: 0, top: 0, right: w, bottom: h };
            di.itemData = du_lieu;
            ct.chuyen(WM_DRAWITEM, 0, &mut di as *mut _ as isize);
            GdiFlush();
            std::slice::from_raw_parts(bits as *const u8, n).to_vec()
        };
        let (den, trang) = (ve(0), ve(255));
        SelectObject(dc, cu);
        DeleteObject(bmp as _);
        DeleteDC(dc);
        let mut d = den.clone();
        for (p, t) in d.chunks_exact_mut(4).zip(trang.chunks_exact(4)) {
            let lech = (0..3).map(|k| i32::from(t[k]) - i32::from(p[k])).min().unwrap_or(255).clamp(0, 255);
            p[3] = 255 - lech as u8;
        }
        d.chunks_exact(4).any(|p| p[3] != 0).then(|| vao_dem(&d, w as u32, h as u32))?
    }
}

/// Builds the menu on its own thread and waits for it (tests, checks). Runs no command.
/// Dựng bảng trên luồng riêng rồi chờ (kiểm thử). Không chạy lệnh nào.
#[cfg(test)]
pub fn dung_cho(dt: DeTai, han: Duration) -> Option<(Phien, Vec<MucShell>, Receiver<TuShell>)> {
    let (tx, rx) = std::sync::mpsc::channel();
    let p = Phien::moi(dt, move |t| {
        let _ = tx.send(t);
    })?;
    match rx.recv_timeout(han) {
        Ok(TuShell::Muc(Ok(m))) => Some((p, m, rx)),
        Ok(_) | Err(_) => None,
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn hinh_khong_alpha_la_dac() {
        let d = vao_dem(&[10, 20, 30, 0, 0, 0, 0, 0], 2, 1).unwrap();
        assert_eq!(d.as_slice()[0], Rgba8Pixel { r: 30, g: 20, b: 10, a: 255 });
        assert!(vao_dem(&[0; 8], 2, 1).is_none());
        let d = vao_dem(&[0, 0, 64, 128, 0, 0, 0, 0], 2, 1).unwrap();
        assert_eq!(d.as_slice()[0], Rgba8Pixel { r: 127, g: 0, b: 0, a: 128 });
        assert_eq!(d.as_slice()[1].a, 0);
    }

    /// Lists the real menus of temporary items (never shown, no command run).
    /// Run: cargo test -p giao_dien menu_shell -- --ignored --nocapture
    /// Liệt kê bảng thật của vài mục tạm (không hiện, không chạy lệnh).
    #[test]
    #[ignore = "nạp phần mở rộng shell của máy; chạy tay"]
    fn liet_ke_bang_that() {
        let goc = std::env::temp_dir().join(format!("qlt_menu_shell_{}", std::process::id()));
        std::fs::create_dir_all(goc.join("thu_muc")).unwrap();
        for t in ["a.docx", "a.txt", "a.zip", "a.png", "a.exe", "b.txt"] {
            std::fs::write(goc.join(t), "a").unwrap();
        }
        let muc = |cac: &[&str]| DeTai { cac: cac.iter().map(|t| goc.join(t)).collect(), nen: None, hwnd: 0, doi_ten: true, mo_rong: false };
        let nen = DeTai { cac: vec![], nen: Some(goc.clone()), hwnd: 0, doi_ten: false, mo_rong: false };
        for (ten, dt) in [("docx", muc(&["a.docx"])), ("hai txt", muc(&["a.txt", "b.txt"])), ("zip", muc(&["a.zip"])), ("png", muc(&["a.png"])), ("exe", muc(&["a.exe"])), ("thư mục", muc(&["thu_muc"])), ("nền", nen)] {
            let t = Instant::now();
            let (p, cac, rx) = dung_cho(dt, Duration::from_secs(20)).unwrap();
            println!("== {ten} {:?}", t.elapsed());
            for m in &cac {
                println!("{} [{}] lech={:?} hinh={:?} duoc={}", if m.vach { "—" } else { &m.ten }, m.dong_tu, m.lech, m.hinh.as_ref().map(|h| h.width()), m.duoc);
                if let Some(c) = m.con {
                    p.mo_con(c);
                    if let Ok(TuShell::Con(_, ds)) = rx.recv_timeout(Duration::from_secs(10)) {
                        for m in ds {
                            println!("    {} [{}] con={:?} hinh={:?}", if m.vach { "—" } else { &m.ten }, m.dong_tu, m.con, m.hinh.as_ref().map(|h| h.width()));
                        }
                    }
                }
            }
        }
        let _ = std::fs::remove_dir_all(&goc);
    }
}
