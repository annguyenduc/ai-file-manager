//! Programs that start File Explorer themselves. "Open folders with AI File Manager" only covers
//! folders opened through Windows (the default verb, see `tich_hop::mo_thu_muc`). Many programs
//! run `explorer.exe /select,<file>` or `explorer.exe <folder>` ("Show in folder", "Open with File
//! Explorer"…): nothing in the registry redirects that. So the running app notices the File
//! Explorer window such a program has just opened, opens the same folder here (selecting the same
//! file) and closes that window.
//!
//! What is left alone, on purpose:
//! - windows opened while File Explorer or this app was in front: the user is using File Explorer
//!   deliberately (a new window or tab there, the Windows verb in our own right-click menu);
//! - anything that is not a folder on disk: Home (Win+E, the taskbar button), Control Panel,
//!   the Recycle Bin, ZIP contents, search results;
//! - every window when the option or "Open folders with AI File Manager" is off, or when the app
//!   can't take the folder: File Explorer then simply stays open.
//!
//! Two background threads: one only receives window events (`SetWinEventHook`, out of context:
//! nothing is injected into other programs), the other talks to File Explorer (`IShellWindows`).
//! Chương trình tự gọi File Explorer. "Mở thư mục bằng Quản lý tệp" chỉ lo được thư mục mở qua
//! Windows (động từ mặc định, xem `tich_hop::mo_thu_muc`). Nhiều chương trình chạy thẳng
//! `explorer.exe /select,<tệp>` hoặc `explorer.exe <thư mục>` ("Hiện trong thư mục", "Open with
//! File Explorer"…): không có khoá registry nào chuyển hướng được. Nên ứng dụng đang chạy nhận ra
//! cửa sổ File Explorer mà chương trình đó vừa mở, mở đúng thư mục ấy ở đây (chọn đúng tệp ấy) rồi
//! đóng cửa sổ kia.
//!
//! Những gì cố ý để yên:
//! - cửa sổ mở ra khi File Explorer hoặc chính ứng dụng này đang ở trước: người dùng chủ động dùng
//!   File Explorer (cửa sổ, tab mới ở đó, lệnh của Windows trong menu chuột phải của mình);
//! - những gì không phải thư mục trên đĩa: Trang chủ (Win+E, nút trên thanh tác vụ), Control
//!   Panel, Thùng rác, bên trong tệp ZIP, kết quả tìm;
//! - mọi cửa sổ khi tuỳ chọn này hay "Mở thư mục bằng Quản lý tệp" đang tắt, hoặc khi ứng dụng
//!   không nhận được thư mục: File Explorer cứ mở như thường.
//!
//! Hai luồng nền: một luồng chỉ nhận sự kiện cửa sổ (`SetWinEventHook` ngoài tiến trình: không cài
//! gì vào chương trình khác), luồng kia hỏi File Explorer (`IShellWindows`).

use crate::{lien_ket, mot_cua_so, tuy_chon};
use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows::core::Interface;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IServiceProvider, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::{
    IFolderView, IPersistFolder2, IShellBrowser, IShellItemArray, IShellWindows, IWebBrowserApp, SHGetNameFromIDList, SID_STopLevelBrowser,
    ShellWindows, SIGDN, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_FILESYSPATH, SVGIO_SELECTION,
};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EnumWindows, FindWindowExW, GetAncestor, GetClassNameW, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId,
    IsWindow, IsWindowVisible, PostMessageW, ShowWindowAsync, EVENT_OBJECT_SHOW, EVENT_SYSTEM_FOREGROUND, GA_ROOT, MSG, SW_HIDE, SW_SHOWNA,
    WINEVENT_OUTOFCONTEXT, WM_COMMAND,
};

const LOP_CUA_SO: &str = "CabinetWClass";
const LOP_TAB: &str = "ShellTabWindowClass";
/// File Explorer's own "close this tab" command.
/// Lệnh "đóng tab này" của chính File Explorer.
const LENH_DONG_TAB: usize = 0xA021;
/// Wait at most this long for the new window to know its folder.
/// Chờ cửa sổ mới biết thư mục của nó lâu nhất chừng này.
const CHO_THU_MUC: Duration = Duration::from_secs(4);
/// Still on Home after this long: opened on purpose (a preloaded window may start on Home).
/// Quá ngần này mà vẫn ở Trang chủ: người dùng chủ động mở (cửa sổ nạp sẵn có thể bắt đầu ở Trang chủ).
const CHO_O_AO: Duration = Duration::from_millis(700);
/// The selected file shows up a little after the folder.
/// Tệp đang chọn có sau thư mục một chút.
const CHO_CHON: Duration = Duration::from_millis(1500);
const CHO_CHON_IT_NHAT: Duration = Duration::from_millis(500);
const NHIP: Duration = Duration::from_millis(25);
/// A window that came to the front this recently is the one just opened, not one in use.
/// Cửa sổ mới lên trước trong khoảng này là cửa sổ vừa mở ra, không phải cửa sổ đang dùng.
const VUA_LEN: Duration = Duration::from_millis(1500);

/// Who owns a window that was in front.
/// Cửa sổ từng ở trước là của ai.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Loai {
    Explorer,
    Minh,
    Khac,
}

struct NenTruoc {
    cua_so: isize,
    loai: Loai,
    luc: Instant,
}

/// A File Explorer tab that just appeared.
/// Một tab File Explorer vừa hiện ra.
struct Viec {
    cua_so: isize,
    tab: isize,
}

thread_local! {
    /// Windows that were in front, oldest first. / Các cửa sổ từng ở trước, cũ nhất ở đầu.
    static TRUOC: RefCell<Vec<NenTruoc>> = const { RefCell::new(Vec::new()) };
    static DA_XET: RefCell<HashSet<isize>> = RefCell::new(HashSet::new());
    static GUI: RefCell<Option<Sender<Viec>>> = const { RefCell::new(None) };
}

/// Test runs only: catch just the folders under this path (nothing else of the user's).
/// Chỉ khi chạy thử: chỉ bắt thư mục nằm dưới đường dẫn này (không đụng gì khác của người dùng).
fn gioi_han_thu() -> Option<&'static Path> {
    static G: OnceLock<Option<PathBuf>> = OnceLock::new();
    G.get_or_init(|| std::env::var_os("QLT_THU_BAT_EXPLORER").map(PathBuf::from)).as_deref()
}

/// Starts watching (once). `thu`: a test session, which only watches when a test folder is given.
/// Bắt đầu theo dõi (một lần). `thu`: phiên thử, chỉ theo dõi khi có thư mục thử.
pub fn khoi_dong(thu: bool) {
    static DA: OnceLock<()> = OnceLock::new();
    if (thu && gioi_han_thu().is_none()) || DA.set(()).is_err() {
        return;
    }
    let (gui, nhan) = channel();
    let _ = std::thread::Builder::new().name("bat-explorer-nghe".into()).spawn(move || nghe(gui));
    let _ = std::thread::Builder::new().name("bat-explorer".into()).spawn(move || lam(nhan));
}

// ----- Window events -----
// ----- Sự kiện cửa sổ -----

fn lop(h: HWND) -> String {
    let mut b = [0u16; 64];
    // SAFETY: the buffer is as long as declared; any window handle may be asked.
    // SAFETY: bộ đệm dài đúng như khai; hỏi tay nắm cửa sổ nào cũng được.
    let n = unsafe { GetClassNameW(h, b.as_mut_ptr(), b.len() as i32) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

fn cac_tab(cua_so: HWND) -> Vec<HWND> {
    let ten: Vec<u16> = LOP_TAB.encode_utf16().chain([0]).collect();
    let mut ra = Vec::new();
    let mut h = std::ptr::null_mut();
    loop {
        // SAFETY: null-terminated class name; a dead parent only gives null.
        // SAFETY: tên lớp kết thúc bằng 0; cửa sổ cha đã mất thì chỉ trả null.
        h = unsafe { FindWindowExW(cua_so, h, ten.as_ptr(), std::ptr::null()) };
        if h.is_null() {
            return ra;
        }
        ra.push(h);
    }
}

unsafe extern "system" fn ghi_san_co(h: HWND, _: isize) -> i32 {
    if IsWindowVisible(h) != 0 && lop(h) == LOP_CUA_SO {
        DA_XET.with(|d| d.borrow_mut().extend(cac_tab(h).into_iter().map(|t| t as isize)));
    }
    1
}

/// Test runs only: prints what was seen and decided. / Chỉ khi chạy thử: in ra điều đã thấy và đã quyết.
fn ghi_thu(chu: impl FnOnce() -> String) {
    if gioi_han_thu().is_some() {
        println!("[bat_explorer] {}", chu());
    }
}

fn nghe(gui: Sender<Viec>) {
    GUI.with(|g| *g.borrow_mut() = Some(gui));
    // SAFETY: the callbacks run on this thread, inside GetMessageW; the hooks live as long as it.
    // SAFETY: hàm gọi lại chạy trên chính luồng này, trong GetMessageW; hook sống cùng luồng.
    unsafe {
        // Windows already open are not ours to take.
        // Cửa sổ đang mở sẵn thì không bắt.
        EnumWindows(Some(ghi_san_co), 0);
        ghi_truoc(GetForegroundWindow());
        for ma in [EVENT_SYSTEM_FOREGROUND, EVENT_OBJECT_SHOW] {
            SetWinEventHook(ma, ma, std::ptr::null_mut(), Some(su_kien), 0, 0, WINEVENT_OUTOFCONTEXT);
        }
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {
            DispatchMessageW(&m);
        }
    }
}

unsafe extern "system" fn su_kien(_: HWINEVENTHOOK, ma: u32, h: HWND, doi_tuong: i32, con: i32, _: u32, _: u32) {
    // The window itself, not a part of it.
    // Chính cửa sổ, không phải một phần của nó.
    if h.is_null() || doi_tuong != 0 || con != 0 {
        return;
    }
    if ma == EVENT_SYSTEM_FOREGROUND {
        return ghi_truoc(h);
    }
    match lop(h).as_str() {
        LOP_CUA_SO => cac_tab(h).into_iter().for_each(|t| xet(h, t)),
        LOP_TAB => {
            let goc = GetAncestor(h, GA_ROOT);
            if lop(goc) == LOP_CUA_SO {
                xet(goc, h);
            }
        }
        _ => {}
    }
}

fn ghi_truoc(h: HWND) {
    let loai = match lop(h).as_str() {
        // Passing windows of Windows itself (switching, Alt+Tab): not where the user was.
        // Cửa sổ thoáng qua của chính Windows (lúc chuyển, Alt+Tab): không phải nơi người dùng đang ở.
        "" | "ForegroundStaging" | "XamlExplorerHostIslandWindow" | "MultitaskingViewFrame" => return,
        LOP_CUA_SO => Loai::Explorer,
        _ => {
            let mut pid = 0;
            // SAFETY: pointer to a local variable.
            // SAFETY: con trỏ tới biến cục bộ.
            unsafe { GetWindowThreadProcessId(h, &mut pid) };
            if pid == std::process::id() || crate::keo_tab::cung_phien(h as isize) {
                Loai::Minh
            } else {
                Loai::Khac
            }
        }
    };
    TRUOC.with(|t| {
        let mut t = t.borrow_mut();
        t.push(NenTruoc { cua_so: h as isize, loai, luc: Instant::now() });
        if t.len() > 8 {
            t.remove(0);
        }
    });
}

/// Was another program in front when the File Explorer window `cua_so` showed a new tab?
/// Lúc cửa sổ File Explorer `cua_so` hiện tab mới thì có phải chương trình khác đang ở trước?
fn do_chuong_trinh_khac(truoc: &[NenTruoc], cua_so: isize, bay_gio: Instant) -> bool {
    for t in truoc.iter().rev() {
        if t.cua_so == cua_so {
            if bay_gio.saturating_duration_since(t.luc) < VUA_LEN {
                continue;
            }
            return false;
        }
        return t.loai == Loai::Khac;
    }
    true
}

fn xet(cua_so: HWND, tab: HWND) {
    // Built in the background (File Explorer preloads a window): wait until it really shows.
    // Được dựng ngầm (File Explorer nạp sẵn một cửa sổ): đợi tới khi nó hiện thật.
    // SAFETY: plain query. / SAFETY: chỉ hỏi thông tin.
    if unsafe { IsWindowVisible(cua_so) } == 0 {
        return;
    }
    let moi = DA_XET.with(|d| {
        let mut d = d.borrow_mut();
        if d.len() > 256 {
            // SAFETY: plain query. / SAFETY: chỉ hỏi thông tin.
            d.retain(|h| unsafe { IsWindow(*h as HWND) } != 0);
        }
        d.insert(tab as isize)
    });
    let bat = moi
        && TRUOC.with(|t| {
            let mut t = t.borrow_mut();
            // Windows does not always tell who comes forward after a window goes away: one that is
            // closed or hidden (the File Explorer window just taken over) says nothing about where
            // the user is now.
            // Windows không phải lúc nào cũng báo ai lên trước sau khi một cửa sổ mất đi: cửa sổ đã
            // đóng hay đã ẩn (cửa sổ File Explorer vừa nhận thay) không cho biết người dùng đang ở đâu.
            // SAFETY: plain query; a dead handle only answers no.
            // SAFETY: chỉ hỏi thông tin; tay nắm đã mất thì chỉ trả lời không.
            t.retain(|n| unsafe { IsWindowVisible(n.cua_so as HWND) } != 0);
            do_chuong_trinh_khac(&t, cua_so as isize, Instant::now())
        });
    ghi_thu(|| format!("thay cua_so={:x} tab={:x} moi={moi} bat={bat}", cua_so as isize, tab as isize));
    if bat {
        GUI.with(|g| {
            if let Some(g) = g.borrow().as_ref() {
                let _ = g.send(Viec { cua_so: cua_so as isize, tab: tab as isize });
            }
        });
    }
}

// ----- Talking to File Explorer -----
// ----- Hỏi File Explorer -----

fn lam(nhan: Receiver<Viec>) {
    while let Ok(v) = nhan.recv() {
        if gioi_han_thu().is_none() && !(tuy_chon::bat(tuy_chon::TuyChon::BatExplorer) && lien_ket::trang_thai().bat) {
            continue;
        }
        // A single-threaded apartment: from a multithreaded one, Windows refuses IShellBrowser's
        // GetWindow across processes (RPC_E_CANTCALLOUT_ININPUTSYNCCALL). Only while working, so no
        // apartment is left without a message loop during the wait.
        // Căn hộ đơn luồng: từ căn hộ đa luồng, Windows từ chối GetWindow của IShellBrowser qua tiến
        // trình khác (RPC_E_CANTCALLOUT_ININPUTSYNCCALL). Chỉ trong lúc làm, để không có căn hộ nào
        // thiếu vòng thông điệp trong lúc chờ.
        // SAFETY: every COM object made by xu_ly is dropped before it returns.
        // SAFETY: mọi đối tượng COM do xu_ly tạo ra đều được thả trước khi nó trả về.
        unsafe {
            let ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            xu_ly(&v);
            if ok {
                CoUninitialize();
            }
        }
    }
}

/// Where a File Explorer tab is.
/// Một tab File Explorer đang ở đâu.
enum Noi {
    ThuMuc(PathBuf),
    /// Not a folder on disk (Home, Control Panel…). / Không phải thư mục trên đĩa (Trang chủ, Control Panel…).
    Ao,
}

struct TabExplorer {
    trinh: IWebBrowserApp,
    duyet: IShellBrowser,
}

impl TabExplorer {
    /// Finds the tab among the open File Explorer windows; `None` while it is not registered yet.
    /// Tìm tab trong các cửa sổ File Explorer đang mở; `None` khi nó chưa được ghi vào danh sách.
    fn tim(ds: &IShellWindows, v: &Viec) -> Option<TabExplorer> {
        // SAFETY: plain COM calls on valid interfaces.
        // SAFETY: lời gọi COM thường trên giao diện hợp lệ.
        unsafe {
            for i in (0..ds.Count().ok()?).rev() {
                let Ok(trinh) = ds.Item(&VARIANT::from(i)).and_then(|d| d.cast::<IWebBrowserApp>()) else { continue };
                if trinh.HWND().map(|h| h.0 as isize) != Ok(v.cua_so) {
                    continue;
                }
                let duyet = trinh.cast::<IServiceProvider>().and_then(|s| s.QueryService::<IShellBrowser>(&SID_STopLevelBrowser));
                let Ok(duyet) = duyet else { continue };
                if duyet.GetWindow().map(|h| h.0 as isize) == Ok(v.tab) {
                    return Some(TabExplorer { trinh, duyet });
                }
            }
        }
        None
    }

    fn xem(&self) -> windows::core::Result<IFolderView> {
        // SAFETY: plain COM call. / SAFETY: lời gọi COM thường.
        unsafe { self.duyet.QueryActiveShellView()?.cast() }
    }

    fn noi(&self) -> Option<Noi> {
        // SAFETY: the item list is freed after both names are read.
        // SAFETY: danh sách định danh được giải phóng sau khi đọc xong hai tên.
        unsafe {
            let id = self.xem().ok()?.GetFolder::<IPersistFolder2>().ok()?.GetCurFolder().ok()?;
            let ten = |kieu: SIGDN| {
                let p = SHGetNameFromIDList(id, kieu).ok()?;
                let s = p.to_string().ok();
                CoTaskMemFree(Some(p.0 as _));
                s.filter(|s| !s.is_empty())
            };
            let noi = match ten(SIGDN_FILESYSPATH) {
                Some(d) => Some(Noi::ThuMuc(PathBuf::from(d))),
                None => ten(SIGDN_DESKTOPABSOLUTEPARSING).map(|_| Noi::Ao),
            };
            CoTaskMemFree(Some(id as _));
            noi
        }
    }

    /// Name on disk of the first selected entry. / Tên trên đĩa của mục đầu tiên đang chọn.
    fn dang_chon(&self) -> Option<String> {
        // SAFETY: the returned text is freed after copying.
        // SAFETY: chữ trả về được giải phóng sau khi chép.
        unsafe {
            let ds: IShellItemArray = self.xem().ok()?.Items(SVGIO_SELECTION).ok()?;
            let p = ds.GetItemAt(0).ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as _));
            Some(Path::new(&s?).file_name()?.to_string_lossy().into_owned())
        }
    }

    fn dang_nap(&self) -> bool {
        // SAFETY: plain COM call. / SAFETY: lời gọi COM thường.
        unsafe { self.trinh.Busy() }.is_ok_and(|b| b.as_bool())
    }
}

/// Runs `viec` on the UI thread and waits for its answer. `None`: the UI didn't answer in time.
/// Chạy `viec` ở luồng giao diện và chờ câu trả lời. `None`: giao diện không trả lời kịp.
fn o_giao_dien<R: Send + 'static>(viec: impl FnOnce() -> R + Send + 'static) -> Option<R> {
    let (gui, nhan) = sync_channel(1);
    slint::invoke_from_event_loop(move || {
        let _ = gui.send(viec());
    })
    .ok()?;
    nhan.recv_timeout(Duration::from_secs(3)).ok()
}

fn xu_ly(v: &Viec) {
    let dau = Instant::now();
    // SAFETY: plain COM activation of Windows' list of open folder windows.
    // SAFETY: tạo đối tượng COM thường: danh sách cửa sổ thư mục đang mở của Windows.
    let Ok(ds) = (unsafe { CoCreateInstance::<_, IShellWindows>(&ShellWindows, None, CLSCTX_LOCAL_SERVER) }) else { return };
    let mut tab: Option<TabExplorer> = None;
    let duong = loop {
        if tab.is_none() {
            tab = TabExplorer::tim(&ds, v);
        }
        match tab.as_ref().and_then(TabExplorer::noi) {
            Some(Noi::ThuMuc(d)) => break d,
            Some(Noi::Ao) if dau.elapsed() > CHO_O_AO => return ghi_thu(|| "de yen: khong phai thu muc".into()),
            _ if dau.elapsed() > CHO_THU_MUC => return ghi_thu(|| format!("de yen: het gio, thay_tab={}", tab.is_some())),
            _ => std::thread::sleep(NHIP),
        }
    };
    let Some(tab) = tab else { return };
    // Inside a ZIP file Windows also gives a path, but it is not a folder.
    // Bên trong tệp ZIP, Windows cũng đưa ra đường dẫn, nhưng đó không phải thư mục.
    if !duong.is_dir() || gioi_han_thu().is_some_and(|g| !duong.starts_with(g)) {
        return;
    }
    let cua_so = v.cua_so as HWND;
    // SAFETY: plain query. / SAFETY: chỉ hỏi thông tin.
    let o_truoc = unsafe { GetForegroundWindow() } == cua_so;
    let d = duong.clone();
    if o_giao_dien(move || mot_cua_so::mo_tu_explorer(d, o_truoc)) != Some(true) {
        return;
    }
    let ms_mo = dau.elapsed().as_millis();
    // The folder is open here: take the other window off the screen while reading its selection.
    // Thư mục đã mở ở đây: cất cửa sổ kia khỏi màn hình trong lúc đọc mục đang chọn.
    let mot_tab = cac_tab(cua_so).len() <= 1;
    if mot_tab {
        // SAFETY: only posts a request to that window's thread.
        // SAFETY: chỉ gửi yêu cầu sang luồng của cửa sổ đó.
        unsafe { ShowWindowAsync(cua_so, SW_HIDE) };
    }
    let luc = Instant::now();
    let chon = loop {
        let chon = tab.dang_chon();
        if chon.is_some() || luc.elapsed() > CHO_CHON || (luc.elapsed() > CHO_CHON_IT_NHAT && !tab.dang_nap()) {
            break chon;
        }
        std::thread::sleep(NHIP);
    };
    if let Some(ten) = chon.clone() {
        let d = duong.clone();
        o_giao_dien(move || mot_cua_so::chon_o_tab(&d, ten));
    }
    // SAFETY: closing the window (or tab) this program caught; on failure it is shown again.
    // SAFETY: đóng đúng cửa sổ (hoặc tab) vừa bắt; không đóng được thì cho hiện lại.
    unsafe {
        if !mot_tab {
            PostMessageW(v.tab as HWND, WM_COMMAND, LENH_DONG_TAB, 0);
        } else if tab.trinh.Quit().is_err() && IsWindow(cua_so) != 0 {
            ShowWindowAsync(cua_so, SW_SHOWNA);
        }
    }
    if gioi_han_thu().is_some() {
        println!(
            "[bat_explorer] thu_muc=«{}» chon={chon:?} o_truoc={o_truoc} mot_tab={mot_tab} ms_mo={ms_mo} ms_xong={}",
            duong.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default(),
            dau.elapsed().as_millis()
        );
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    fn nen(ds: &[(isize, Loai, u64)], bay_gio: Instant) -> Vec<NenTruoc> {
        ds.iter().map(|(h, loai, ms)| NenTruoc { cua_so: *h, loai: *loai, luc: bay_gio - Duration::from_millis(*ms) }).collect()
    }

    #[test]
    fn chi_bat_cua_so_do_chuong_trinh_khac_mo() {
        let t = Instant::now() + Duration::from_secs(60);
        let bat = |ds: &[(isize, Loai, u64)]| do_chuong_trinh_khac(&nen(ds, t), 9, t);
        // Another program in front, the new window (9) already on top or not yet.
        // Chương trình khác ở trước, cửa sổ mới (9) đã lên trên hoặc chưa.
        assert!(bat(&[(1, Loai::Khac, 5000)]));
        assert!(bat(&[(1, Loai::Khac, 5000), (9, Loai::Explorer, 80)]));
        assert!(bat(&[]));
        // The user was in File Explorer, or in this app.
        // Người dùng đang ở File Explorer, hoặc ở chính ứng dụng này.
        assert!(!bat(&[(1, Loai::Khac, 9000), (2, Loai::Explorer, 5000), (9, Loai::Explorer, 80)]));
        assert!(!bat(&[(3, Loai::Minh, 5000), (9, Loai::Explorer, 80)]));
        // A new tab in the File Explorer window being used.
        // Tab mới trong chính cửa sổ File Explorer đang dùng.
        assert!(!bat(&[(1, Loai::Khac, 9000), (9, Loai::Explorer, 4000)]));
    }
}
