//! Single window like Chrome / Edge: running `quanlytep.exe <path>` again while
//! an instance of the same user is already running makes the running instance open that path
//! as a new tab (and bring its window forward if the user just launched it), and the
//! new instance exits immediately.
//!
//! The mechanism stays inside the user's session, no service, no registry:
//! - a named mutex `Local\<name>-<user>` (the logon session's namespace)
//!   tells whether a primary instance exists;
//! - the primary listens on the named pipe `\\.\pipe\<name>-<session>-<user>`
//!   (this machine only: `PIPE_REJECT_REMOTE_CLIENTS`; the pipe's default ACL only
//!   lets the user, administrators and SYSTEM write);
//! - the new instance sends a short command line and waits for "ok". So the primary can bring its
//!   window forward, the new instance (which holds foreground rights since the user just started it)
//!   calls `AllowSetForegroundWindow` for the primary's process before sending.
//!
//! A folder asked for this way goes to the tab already showing it, in any window of the app
//! (`mo_tu_ngoai`); only a folder open nowhere gets a new tab.
//!
//! Self-test modes (`--tu-chup`, `--kich-ban`, `--do-*`, `--ngam`) are always
//! standalone: no sending, no mutex, no listening on the real-name pipe. Only with
//! `--ten-phien <name>` (a test-only name) does a self-test instance listen
//! on that name's pipe, and a sender using a test name never asks to bring a window forward.
//! Một cửa sổ như Chrome / Edge: mở `quanlytep.exe <đường dẫn>` lần nữa khi
//! đã có một bản đang chạy của cùng người dùng thì bản đang chạy mở đường dẫn
//! đó thành tab mới (và tự đưa cửa sổ lên nếu chính người dùng vừa mở), còn
//! bản mới thoát ngay.
//!
//! Cơ chế chỉ trong phiên của người dùng, không dịch vụ, không registry:
//! - mutex có tên `Local\<tên>-<người dùng>` (vùng tên của phiên đăng nhập)
//!   cho biết đã có bản chính chưa;
//! - bản chính nghe trên named pipe `\\.\pipe\<tên>-<phiên>-<người dùng>`
//!   (chỉ máy này: `PIPE_REJECT_REMOTE_CLIENTS`; quyền mặc định của pipe chỉ
//!   cho chính người dùng, quản trị và SYSTEM ghi vào);
//! - bản mới gửi một dòng lệnh ngắn rồi chờ "ok". Muốn bản chính được đưa cửa
//!   sổ lên trước, bản mới (đang có quyền tiền cảnh vì người dùng vừa mở nó)
//!   gọi `AllowSetForegroundWindow` cho tiến trình bản chính trước khi gửi.
//!
//! Thư mục được nhờ mở theo cách này thì tới tab đang mở sẵn nó, ở bất kỳ cửa sổ nào của ứng dụng
//! (`mo_tu_ngoai`); chưa mở ở đâu thì mới có tab mới.
//!
//! Chế độ tự chạy (`--tu-chup`, `--kich-ban`, `--do-*`, `--ngam`) luôn là bản
//! độc lập: không gửi, không giữ mutex, không nghe pipe với tên thật. Chỉ khi
//! có `--ten-phien <tên>` (tên riêng cho thử nghiệm) thì bản tự chạy mới nghe
//! trên pipe của tên đó, và bản gửi với tên thử không bao giờ xin đưa cửa sổ lên.

use crate::dieu_khien::BoDieuKhien;
use crate::{che_do, do_luong};
use slint::{ComponentHandle, Timer, TimerMode};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, FILETIME, GENERIC_READ, GENERIC_WRITE,
    HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FlushFileBuffers, ReadFile, WriteFile, FILE_FLAG_FIRST_PIPE_INSTANCE, OPEN_EXISTING, PIPE_ACCESS_DUPLEX,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeServerProcessId, WaitNamedPipeW, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentProcess, GetProcessTimes};

/// Header of every message (changes when the format changes).
/// Đầu mỗi lời gửi (đổi khi đổi định dạng).
const DAU: &str = "QLT1";

/// Name used for the mutex and pipe.
/// Tên dùng cho mutex và pipe.
#[derive(Debug, Clone)]
pub struct TenPhien {
    goc: String,
    /// Test-only name (`--ten-phien`).
    /// Tên riêng cho thử nghiệm (`--ten-phien`).
    pub thu: bool,
}

/// Keeps only digits, ASCII letters, '-' and '_' (system object names).
/// Chỉ giữ chữ số, chữ cái ASCII, '-' và '_' (tên đối tượng hệ thống).
fn sach(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect()
}

impl TenPhien {
    pub fn tu(thu: Option<&str>) -> TenPhien {
        match thu {
            Some(t) => TenPhien { goc: format!("QuanLyTep-thu-{}", sach(t)), thu: true },
            None => TenPhien { goc: "QuanLyTep".into(), thu: false },
        }
    }

    fn nguoi_dung() -> String {
        sach(&std::env::var("USERNAME").unwrap_or_default())
    }

    fn mutex(&self) -> String {
        format!(r"Local\{}-{}", self.goc, Self::nguoi_dung())
    }

    /// Mutex held by the separate job window (src/viec_ngoai.rs).
    /// Mutex do cửa sổ việc tách rời giữ (src/viec_ngoai.rs).
    pub fn mutex_viec(&self) -> String {
        format!(r"Local\{}-viec-{}", self.goc, Self::nguoi_dung())
    }

    fn pipe(&self) -> String {
        let mut phien = 0u32;
        // SAFETY: pointer to a local variable.
        // SAFETY: con trỏ tới biến cục bộ.
        unsafe { ProcessIdToSessionId(std::process::id(), &mut phien) };
        format!(r"\\.\pipe\{}-{}-{}", self.goc, phien, Self::nguoi_dung())
    }
}

fn rong(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn so_filetime(f: &FILETIME) -> u64 {
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}

/// When Windows created this process (FILETIME, 100 ns).
/// Lúc Windows tạo tiến trình này (FILETIME, 100 ns).
fn luc_tao_tien_trinh() -> u64 {
    let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut tao, mut a, mut b, mut c) = (z, z, z, z);
    // SAFETY: pointers to local variables; the pseudo process handle needs no closing.
    // SAFETY: con trỏ tới biến cục bộ; tay nắm tiến trình giả không cần đóng.
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut tao, &mut a, &mut b, &mut c) };
    so_filetime(&tao)
}

/// Now (FILETIME, 100 ns), same clock as the process creation time.
/// Bây giờ (FILETIME, 100 ns), cùng đồng hồ với lúc tạo tiến trình.
fn bay_gio() -> u64 {
    let mut f = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    // SAFETY: pointer to a local variable.
    // SAFETY: con trỏ tới biến cục bộ.
    unsafe { windows_sys::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime(&mut f) };
    so_filetime(&f)
}

/// A request to open a folder, sent from a new instance to the primary.
/// Một yêu cầu mở thư mục gửi từ bản mới sang bản chính.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YeuCau {
    /// Asks the primary to bring its window forward (only when a real user launched it).
    /// Xin bản chính đưa cửa sổ lên trước (chỉ khi người dùng thật mở).
    pub dua_len: bool,
    /// When the sender was created (to measure the time until the new tab shows).
    /// Lúc bản gửi được tạo (để đo thời gian tới khi tab mới hiện).
    pub luc_goi: u64,
    /// Path to open; empty means the default folder for a new tab.
    /// Đường dẫn cần mở; trống là thư mục mặc định của tab mới.
    pub duong_dan: Option<PathBuf>,
}

impl YeuCau {
    fn ma_hoa(&self) -> String {
        let duong = self.duong_dan.as_ref().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
        format!("{DAU}\n{}\n{}\n{duong}\n", u8::from(self.dua_len), self.luc_goi)
    }

    fn giai_ma(chu: &str) -> Option<YeuCau> {
        let mut dong = chu.split('\n');
        if dong.next()? != DAU {
            return None;
        }
        let dua_len = dong.next()? == "1";
        let luc_goi = dong.next()?.parse().ok()?;
        let duong = dong.next()?.trim();
        Some(YeuCau { dua_len, luc_goi, duong_dan: (!duong.is_empty()).then(|| PathBuf::from(duong)) })
    }
}

/// Keeps the mutex alive until the process ends (Windows closes it on exit).
/// Giữ mutex sống tới hết tiến trình (Windows tự đóng khi thoát).
static MUTEX: std::sync::OnceLock<usize> = std::sync::OnceLock::new();

/// Creates the named mutex. Returns `true` if this is the first instance (holds the mutex).
/// Tạo mutex có tên. Trả `true` nếu đây là bản đầu tiên (giữ mutex).
pub fn la_ban_dau(ten: &TenPhien) -> bool {
    let ten_mutex = rong(&ten.mutex());
    // SAFETY: the string is null-terminated; no custom security attributes.
    // SAFETY: chuỗi kết thúc bằng 0; không có thuộc tính bảo mật riêng.
    let (h, loi) = unsafe { (CreateMutexW(std::ptr::null(), 0, ten_mutex.as_ptr()), GetLastError()) };
    if h.is_null() {
        return false;
    }
    if loi == ERROR_ALREADY_EXISTS {
        // SAFETY: handle just opened.
        // SAFETY: tay nắm vừa mở.
        unsafe { CloseHandle(h) };
        return false;
    }
    let _ = MUTEX.set(h as usize);
    true
}

/// Name shared by the windows that may trade tabs (keo_tab.rs): those of the same session.
/// Automated windows without a test session name never take part.
/// Tên chung của các cửa sổ trao đổi được tab (keo_tab.rs): các cửa sổ cùng phiên. Cửa sổ tự chạy
/// không có tên phiên thử thì không tham gia.
pub fn ten_trao_tab() -> Option<String> {
    let ch = CAU_HINH.with(|c| c.borrow().clone());
    (!ch.tu_dong || ch.ten_phien.is_some()).then(|| format!("{}-tab", TenPhien::tu(ch.ten_phien.as_deref()).goc))
}

/// After another window joined this one: if it was the primary, this window takes over listening
/// for "open this folder" once the other process has gone (tries for a few seconds).
/// Sau khi một cửa sổ khác nhập vào cửa sổ này: nếu đó là bản chính thì cửa sổ này nghe thay yêu
/// cầu "mở thư mục này" khi tiến trình kia đã thoát (thử trong vài giây).
pub fn thu_len_chinh() {
    thread_local! {
        static HEN: Timer = Timer::default();
    }
    if MUTEX.get().is_some() {
        return;
    }
    let ten = CAU_HINH.with(|c| TenPhien::tu(c.borrow().ten_phien.as_deref()));
    let con = std::cell::Cell::new(20);
    HEN.with(|h| {
        h.start(TimerMode::Repeated, Duration::from_millis(500), move || {
            con.set(con.get() - 1);
            let duoc = la_ban_dau(&ten);
            if duoc {
                nghe(&ten);
                if CAU_HINH.with(|c| c.borrow().tu_dong) {
                    println!("[len_chinh]");
                }
            }
            if duoc || con.get() <= 0 {
                HEN.with(|h| h.stop());
            }
        })
    });
}

/// Sends the request to the running instance. `Ok(())` means the other one received it.
/// Gửi yêu cầu sang bản đang chạy. `Ok(())` là bản kia đã nhận.
pub fn gui(ten: &TenPhien, duong_dan: Option<&Path>, dua_len: bool) -> Result<(), String> {
    let yc = YeuCau { dua_len: dua_len && !ten.thu, luc_goi: luc_tao_tien_trinh(), duong_dan: duong_dan.map(Path::to_path_buf) };
    let ten_pipe = rong(&ten.pipe());
    let het_gio = std::time::Instant::now() + Duration::from_secs(3);
    let h: HANDLE = loop {
        // SAFETY: the string is null-terminated; opens an existing pipe for read/write.
        // SAFETY: chuỗi kết thúc bằng 0; mở một pipe có sẵn để đọc ghi.
        let h = unsafe {
            CreateFileW(ten_pipe.as_ptr(), GENERIC_READ | GENERIC_WRITE, 0, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut())
        };
        if h != INVALID_HANDLE_VALUE {
            break h;
        }
        if std::time::Instant::now() >= het_gio {
            return Err("Bản đang chạy không trả lời.".into());
        }
        // Busy: wait for the pipe to be free; not there yet: the primary may still be starting, retry.
        // SAFETY: the string is null-terminated.
        // Bận: chờ pipe rảnh; chưa có: bản chính có thể đang khởi động, thử lại.
        // SAFETY: chuỗi kết thúc bằng 0.
        if unsafe { GetLastError() } == ERROR_PIPE_BUSY {
            unsafe { WaitNamedPipeW(ten_pipe.as_ptr(), 1000) };
        } else {
            std::thread::sleep(Duration::from_millis(30));
        }
    };
    let ket_qua = (|| {
        if yc.dua_len {
            let mut pid = 0u32;
            // SAFETY: h is the pipe just opened; pointer to a local variable.
            // SAFETY: h là pipe vừa mở; con trỏ tới biến cục bộ.
            if unsafe { GetNamedPipeServerProcessId(h, &mut pid) } != 0 {
                unsafe { windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(pid) };
            }
        }
        let thu = yc.ma_hoa();
        let mut da_ghi = 0u32;
        // SAFETY: buffer and length match; h is still open.
        // SAFETY: bộ đệm và độ dài khớp nhau; h còn mở.
        if unsafe { WriteFile(h, thu.as_ptr(), thu.len() as u32, &mut da_ghi, std::ptr::null_mut()) } == 0 {
            return Err("Không gửi được sang bản đang chạy.".to_string());
        }
        let mut tra_loi = [0u8; 16];
        let mut da_doc = 0u32;
        // SAFETY: the local buffer is as large as declared.
        // SAFETY: bộ đệm cục bộ đủ chỗ như đã khai.
        let ok = unsafe { ReadFile(h, tra_loi.as_mut_ptr(), tra_loi.len() as u32, &mut da_doc, std::ptr::null_mut()) };
        if ok == 0 || &tra_loi[..da_doc as usize] != b"ok" {
            return Err("Bản đang chạy không nhận đường dẫn.".to_string());
        }
        Ok(())
    })();
    // SAFETY: closes the handle opened above.
    // SAFETY: đóng tay nắm đã mở ở trên.
    unsafe { CloseHandle(h) };
    ket_qua
}

/// Reads a whole request (the sender writes once, then waits for the reply).
/// Đọc trọn một yêu cầu (bên gửi ghi một lần rồi chờ trả lời).
fn doc_yeu_cau(h: HANDLE) -> Option<YeuCau> {
    let mut du_lieu = Vec::new();
    let mut bo_dem = [0u8; 4096];
    while du_lieu.iter().filter(|b| **b == b'\n').count() < 4 && du_lieu.len() < 65536 {
        let mut da_doc = 0u32;
        // SAFETY: the local buffer is as large as declared; h is a connected pipe.
        // SAFETY: bộ đệm cục bộ đủ chỗ như đã khai; h là pipe đã nối.
        let ok = unsafe { ReadFile(h, bo_dem.as_mut_ptr(), bo_dem.len() as u32, &mut da_doc, std::ptr::null_mut()) };
        if ok == 0 || da_doc == 0 {
            break;
        }
        du_lieu.extend_from_slice(&bo_dem[..da_doc as usize]);
    }
    YeuCau::giai_ma(&String::from_utf8_lossy(&du_lieu))
}

/// Primary: listens for requests on a background thread; each request is handed to the UI thread.
/// Bản chính: nghe yêu cầu ở luồng nền; mỗi yêu cầu chuyển về luồng giao diện.
pub fn nghe(ten: &TenPhien) {
    // The same instance also takes the folders of programs that start File Explorer themselves.
    // Cũng bản này nhận thư mục của các chương trình tự gọi File Explorer.
    crate::bat_explorer::khoi_dong(ten.thu);
    let ten_pipe = rong(&ten.pipe());
    std::thread::spawn(move || {
        let mut lan_dau = true;
        loop {
            let co = PIPE_ACCESS_DUPLEX | if lan_dau { FILE_FLAG_FIRST_PIPE_INSTANCE } else { 0 };
            // SAFETY: the string is null-terminated; no custom security attributes (by default only
            // this user, administrators and SYSTEM may write).
            // SAFETY: chuỗi kết thúc bằng 0; không có thuộc tính bảo mật riêng (mặc định chỉ
            // người dùng này, quản trị và SYSTEM được ghi).
            let h = unsafe {
                CreateNamedPipeW(
                    ten_pipe.as_ptr(),
                    co,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                    PIPE_UNLIMITED_INSTANCES,
                    4096,
                    4096,
                    0,
                    std::ptr::null(),
                )
            };
            if h == INVALID_HANDLE_VALUE {
                if lan_dau {
                    // The name is already taken (another instance is listening): stop listening.
                    // Tên đã có chủ (một bản khác đang nghe): không nghe nữa.
                    eprintln!("Không nghe được yêu cầu mở thư mục: pipe đã có bản khác giữ.");
                    return;
                }
                std::thread::sleep(Duration::from_millis(200));
                continue;
            }
            lan_dau = false;
            // SAFETY: h is the pipe just created.
            // SAFETY: h là pipe vừa tạo.
            let noi = unsafe { ConnectNamedPipe(h, std::ptr::null_mut()) } != 0 || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
            if noi {
                let yc = doc_yeu_cau(h);
                let mut da_ghi = 0u32;
                if yc.is_some() && crate::quy_tac_gd::dang_thoat() {
                    // Window already closed, only finishing a disk write: the sender opens its own.
                    // Cửa sổ đã đóng, chỉ còn làm nốt việc ghi đĩa: bên gửi tự mở cửa sổ mới.
                    // SAFETY: constant buffer; h is still open. / SAFETY: bộ đệm hằng; h còn mở.
                    unsafe {
                        WriteFile(h, b"ban".as_ptr(), 3, &mut da_ghi, std::ptr::null_mut());
                        FlushFileBuffers(h);
                    }
                } else if let Some(yc) = yc {
                    // SAFETY: constant buffer; h is still open.
                    // SAFETY: bộ đệm hằng; h còn mở.
                    unsafe {
                        WriteFile(h, b"ok".as_ptr(), 2, &mut da_ghi, std::ptr::null_mut());
                        FlushFileBuffers(h);
                    }
                    let _ = slint::invoke_from_event_loop(move || nhan(yc));
                }
            }
            // SAFETY: disconnects and closes the pipe of this connection.
            // SAFETY: ngắt và đóng pipe của lần nối này.
            unsafe {
                DisconnectNamedPipe(h);
                CloseHandle(h);
            }
        }
    });
}

/// Shared info about this run (to open new windows, to know whether to bring the window forward).
/// Thông tin chung của lần chạy này (để mở cửa sổ mới, để biết có đưa cửa sổ lên không).
#[derive(Debug, Clone, Default)]
pub struct CauHinh {
    pub tu_dong: bool,
    pub ten_phien: Option<String>,
    pub du_lieu: Option<PathBuf>,
}

thread_local! {
    static CAU_HINH: RefCell<CauHinh> = RefCell::new(CauHinh::default());
    /// Timer measuring the time until the new tab finishes listing.
    /// Bộ hẹn giờ đo thời gian tới khi tab mới liệt kê xong.
    static HEN_DO: RefCell<Option<Rc<Timer>>> = const { RefCell::new(None) };
}

/// This run's shared info. / Thông tin chung của lần chạy này.
pub fn cau_hinh() -> CauHinh {
    CAU_HINH.with(|c| c.borrow().clone())
}

pub fn dat_cau_hinh(ch: CauHinh) {
    CAU_HINH.with(|c| *c.borrow_mut() = ch);
}

fn ms_tu(luc: u64) -> f64 {
    bay_gio().saturating_sub(luc) as f64 / 10_000.0
}

/// A path from outside: a file means its folder with that file selected.
/// Đường dẫn từ ngoài đưa vào: tệp thì là thư mục chứa nó, kèm chọn tệp đó.
pub fn tach_tep(d: &Path) -> (PathBuf, Option<String>) {
    match d.parent() {
        Some(cha) if loi::vi_tri_ao::cua(d).is_none() && d.is_file() && !loi::vi_tri_ao::la_thu_vien(d) => {
            (cha.to_path_buf(), d.file_name().map(|t| t.to_string_lossy().into_owned()))
        }
        _ => (d.to_path_buf(), None),
    }
}

/// Where a folder asked for from outside ended up.
/// Thư mục mà bên ngoài nhờ mở đã mở ở đâu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiMo {
    TabDangMo,
    CuaSoKhac,
    TabMoi,
    CuaSoMoi,
}

/// Goes to the tab of this window that already shows the folder. `false` when there is none.
/// Tới tab của cửa sổ này đang mở sẵn thư mục đó. `false` khi không có.
fn toi_tab_dang_mo(bo: &BoDieuKhien, thu_muc: &Path, chon: Option<String>) -> bool {
    let Some(cho) = bo.trang_thai.borrow().tim_tab_dang_mo(thu_muc) else { return false };
    let yeu_cau = bo.sua(|t| t.toi_tab_dang_mo(cho, chon));
    if let Some(yc) = yeu_cau {
        bo.chay(yc);
    }
    thoat_tim_ca_may(bo);
    bo.dat_lai_hang();
    bo.dong_bo();
    true
}

/// Whole-PC results cover the left pane: leave them so the folder can be seen.
/// Kết quả tìm cả máy che ngăn trái: thoát ra để thấy thư mục vừa mở.
fn thoat_tim_ca_may(bo: &BoDieuKhien) {
    if crate::tim_ca_may::dang_hien() {
        crate::tim_ca_may::dat_truy_van(bo, "");
    }
}

/// Opens a folder another program (or Windows) asked for: goes to the tab that already shows it, in
/// this window or another one of the app, and only otherwise opens a new tab (a new window when
/// `cua_so_moi`). The same folder in several tabs is only ever the user's own doing inside the app
/// (Ctrl+T, duplicate tab, middle-click…), which doesn't come through here.
/// Mở thư mục mà chương trình khác (hoặc Windows) nhờ mở: tới tab đang mở sẵn nó, ở cửa sổ này hay
/// cửa sổ khác của ứng dụng; không có thì mới mở tab mới (cửa sổ mới khi `cua_so_moi`). Cùng một
/// thư mục ở nhiều tab chỉ có khi chính người dùng mở trong ứng dụng (Ctrl+T, nhân đôi tab, bấm
/// chuột giữa…), những đường đó không đi qua đây.
fn mo_tu_ngoai(bo: &BoDieuKhien, thu_muc: PathBuf, chon: Option<String>, dua_len: bool, cua_so_moi: bool) -> NoiMo {
    if toi_tab_dang_mo(bo, &thu_muc, chon.clone()) {
        return NoiMo::TabDangMo;
    }
    if crate::keo_tab::nho_cua_so_khac(&thu_muc, chon.as_deref(), dua_len) {
        return NoiMo::CuaSoKhac;
    }
    if cua_so_moi {
        mo_cua_so_tai(bo, &thu_muc);
        return NoiMo::CuaSoMoi;
    }
    let yeu_cau = bo.sua(|t| {
        let yc = t.them_tab(thu_muc);
        if let Some(ten) = chon {
            t.ngan_hd_mut().chon_khi_tai_xong(ten);
        }
        yc
    });
    bo.chay(yeu_cau);
    thoat_tim_ca_may(bo);
    bo.dat_lai_hang();
    bo.dong_bo();
    NoiMo::TabMoi
}

/// Another window of the app found this one showing the folder (src/keo_tab.rs).
/// Một cửa sổ khác của ứng dụng thấy cửa sổ này đang mở thư mục đó (src/keo_tab.rs).
pub fn nhan_tu_cua_so_khac(thu_muc: &Path, chon: Option<String>, dua_len: bool) {
    let Some(bo) = crate::dieu_khien::bo_hien_tai() else { return };
    let co = toi_tab_dang_mo(&bo, thu_muc, chon);
    if crate::che_do::la_tu_dong() {
        println!("[nho_mo] co_tab={co} hien={}", bo.trang_thai.borrow().vi_tri_tab());
    } else if dua_len {
        dua_len_ung_dung(&bo, false);
    }
}

/// A folder caught from a File Explorer window (src/bat_explorer.rs). `o_truoc`: that window is in
/// front, so this one takes its place. `false` when the app can't take the folder.
/// Thư mục bắt được từ một cửa sổ File Explorer (src/bat_explorer.rs). `o_truoc`: cửa sổ đó đang ở
/// trước, nên cửa sổ này thay chỗ nó. `false` khi ứng dụng không nhận được.
pub fn mo_tu_explorer(thu_muc: PathBuf, o_truoc: bool) -> bool {
    let Some(bo) = crate::dieu_khien::bo_hien_tai() else { return false };
    let tu_dong = CAU_HINH.with(|c| c.borrow().tu_dong);
    let cua_so_moi = bo.ui().is_some_and(|ui| ui.global::<crate::GD>().get_mo_cua_so_moi());
    let noi_mo = mo_tu_ngoai(&bo, thu_muc, None, o_truoc && !tu_dong, cua_so_moi);
    if tu_dong {
        let t = bo.trang_thai.borrow();
        println!("[tu_explorer] noi={noi_mo:?} so_tab={} hien={}", t.so_tab(), t.vi_tri_tab());
    } else if matches!(noi_mo, NoiMo::TabDangMo | NoiMo::TabMoi) {
        dua_len_ung_dung(&bo, o_truoc);
    }
    true
}

/// Selects `ten` in the tab showing `thu_muc`, without changing tabs (the user may have moved on).
/// Chọn `ten` trong tab đang mở `thu_muc`, không đổi tab (người dùng có thể đã sang việc khác).
pub fn chon_o_tab(thu_muc: &Path, ten: String) {
    let Some(bo) = crate::dieu_khien::bo_hien_tai() else { return };
    let cho = bo.trang_thai.borrow().tim_tab_dang_mo(thu_muc);
    let Some((tab, ngan)) = cho else {
        crate::keo_tab::nho_cua_so_khac(thu_muc, Some(&ten), false);
        return;
    };
    if tab != bo.trang_thai.borrow().vi_tri_tab() {
        return;
    }
    let yeu_cau = bo.sua(|t| {
        let n = &mut t.tab_hien_mut().ngan[ngan];
        n.chon_khi_tai_xong(ten);
        n.lam_moi_ngam()
    });
    if let Some(yc) = yeu_cau {
        bo.chay(yc);
    }
}

fn dua_len_ung_dung(bo: &BoDieuKhien, thay_cho: bool) {
    if let Some(h) = bo.ui().and_then(|ui| che_do::hwnd(&ui)) {
        dua_len(h, thay_cho);
    }
}

/// Primary receives a request (UI thread): goes to the tab already showing the folder or opens a
/// new one, brings the window forward if asked.
/// Bản chính nhận yêu cầu (luồng giao diện): tới tab đang mở sẵn thư mục hoặc mở tab mới, đưa cửa
/// sổ lên nếu được xin.
fn nhan(yc: YeuCau) {
    let Some(bo) = crate::dieu_khien::bo_hien_tai() else { return };
    let tu_dong = CAU_HINH.with(|c| c.borrow().tu_dong);
    let (thu_muc, chon) = match &yc.duong_dan {
        Some(d) => tach_tep(d),
        None => (bo.thu_muc_tab_moi(), None),
    };
    let noi_mo = mo_tu_ngoai(&bo, thu_muc, chon, yc.dua_len && !tu_dong, false);
    let ms_tab = ms_tu(yc.luc_goi);
    if yc.dua_len && !tu_dong && noi_mo != NoiMo::CuaSoKhac {
        dua_len_ung_dung(&bo, false);
    }
    if tu_dong {
        // Measure: from when the second instance was launched until the new tab has its list and is painted.
        // Đo: từ lúc bản thứ hai được gọi tới lúc tab mới có danh sách và đã vẽ.
        let (luc, so_tab) = (yc.luc_goi, bo.trang_thai.borrow().so_tab());
        let hen = Rc::new(Timer::default());
        let yeu = Rc::downgrade(&bo);
        hen.start(TimerMode::Repeated, Duration::from_millis(2), move || {
            let Some(bo) = yeu.upgrade() else { return };
            if bo.trang_thai.borrow().dang_tai() {
                return;
            }
            HEN_DO.with(|h| h.borrow_mut().take());
            let ten = bo.trang_thai.borrow().tab_hien().tieu_de();
            // 0 ms timer: runs after the pending frame is painted.
            // Hẹn 0 ms: sau khi khung hình đang chờ được vẽ.
            Timer::single_shot(Duration::ZERO, move || {
                println!(
                    "[mo_lan_hai] noi={noi_mo:?} tab={so_tab} thu_muc=«{ten}» tab_them_ms={ms_tab:.1} tab_hien_ms={:.1} dua_len_xin={} tien_canh=[{}]",
                    ms_tu(luc),
                    yc.dua_len,
                    do_luong::mo_ta_tien_canh()
                );
            });
        });
        HEN_DO.with(|h| *h.borrow_mut() = Some(hen));
    }
}

/// Brings the primary's window forward (restoring it if minimized). Only called
/// when the user-launched sender has allowed it (`AllowSetForegroundWindow`).
/// Đưa cửa sổ của bản chính lên trước (khôi phục nếu đang thu nhỏ). Chỉ gọi
/// khi bản gửi do người dùng mở đã cho phép (`AllowSetForegroundWindow`).
///
/// `thay_cho`: take the place of the File Explorer window in front, opened for the user a moment
/// ago. Nobody passed on the right to come forward, so this thread joins that window's input for
/// the length of the call.
/// `thay_cho`: thay chỗ cửa sổ File Explorer đang ở trước, vừa được mở cho người dùng. Không ai
/// chuyển quyền lên trước, nên luồng này ghép hàng nhập với cửa sổ đó trong đúng lời gọi.
fn dua_len(hwnd: isize, thay_cho: bool) {
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId, IsHungAppWindow, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE,
    };
    let h = hwnd as windows_sys::Win32::Foundation::HWND;
    // SAFETY: h is the app's own window, still alive.
    // SAFETY: h là cửa sổ của chính ứng dụng, còn sống.
    unsafe {
        if IsIconic(h) != 0 {
            ShowWindow(h, SW_RESTORE);
        }
        let truoc = GetForegroundWindow();
        let mut ghep = None;
        if thay_cho && !truoc.is_null() && truoc != h && IsHungAppWindow(truoc) == 0 {
            let (toi, kia) = (GetCurrentThreadId(), GetWindowThreadProcessId(truoc, std::ptr::null_mut()));
            if kia != 0 && kia != toi && AttachThreadInput(toi, kia, 1) != 0 {
                ghep = Some((toi, kia));
            }
        }
        SetForegroundWindow(h);
        if let Some((toi, kia)) = ghep {
            AttachThreadInput(toi, kia, 0);
        }
    }
}

/// Ctrl+N: opens a new window (new process, not sent to this instance) at the current folder.
/// Ctrl+N: mở một cửa sổ mới (tiến trình mới, không gửi sang bản này) ở thư mục đang mở.
pub fn mo_cua_so_moi(bo: &BoDieuKhien) {
    let thu_muc = bo.trang_thai.borrow().ngan_hd().duong_dan().to_path_buf();
    mo_cua_so_tai(bo, &thu_muc);
}

/// Opens a new window (new process) at `thu_muc`. / Mở một cửa sổ mới (tiến trình mới) ở `thu_muc`.
pub fn mo_cua_so_tai(bo: &BoDieuKhien, thu_muc: &Path) {
    let ch = CAU_HINH.with(|c| c.borrow().clone());
    if ch.tu_dong {
        println!("[cua_so_moi] se_mo thu_muc=«{}» (che do tu thu: khong mo)", thu_muc.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default());
        bo.bao(loi::ngon_ngu::tr("Test mode: no new window was opened.", "Chế độ tự thử: không mở cửa sổ mới."));
        return;
    }
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => return bo.bao(&loi::trf!("Couldn't open a new window: {e}", "Không mở được cửa sổ mới: {e}")),
    };
    let mut lenh = std::process::Command::new(exe);
    lenh.arg("--cua-so-moi").arg("--thu-muc").arg(thu_muc);
    if let Some(d) = &ch.du_lieu {
        lenh.arg("--du-lieu").arg(d);
    }
    if let Some(t) = &ch.ten_phien {
        lenh.arg("--ten-phien").arg(t);
    }
    if let Err(e) = lenh.spawn() {
        bo.bao(&loi::trf!("Couldn't open a new window: {e}", "Không mở được cửa sổ mới: {e}"));
    }
}

/// Tears tab `vi_tri` off into a window of its own (like File Explorer 11): the tab's folders, split
/// view and active pane go to a session file that a new window (new process) opens at the drop
/// point `(x, y)` (screen, physical pixels), then the tab closes here. Returns the new process, `None`
/// if the tab stays (0 in test mode, where nothing is opened).
/// Tách tab `vi_tri` ra cửa sổ riêng (như File Explorer 11): thư mục, chia đôi và ngăn hoạt động của
/// tab ghi vào một tệp phiên, cửa sổ mới (tiến trình mới) mở tệp đó ở chỗ thả `(x, y)` (màn hình,
/// điểm ảnh thật), rồi tab đóng ở đây. Trả về tiến trình mới, `None` nếu tab ở lại (0 ở chế độ tự
/// thử, không mở gì).
pub fn tach_tab(bo: &BoDieuKhien, vi_tri: usize, (x, y): (i32, i32), kich_thuoc: (f32, f32)) -> Option<u32> {
    let ch = CAU_HINH.with(|c| c.borrow().clone());
    let (ds, _) = bo.trang_thai.borrow().phien();
    if ds.len() <= 1 || vi_tri >= ds.len() {
        return None;
    }
    let tab = ds[vi_tri].clone();
    // Test sessions may really open the window (hidden desktop): it closes itself after a while.
    // Phiên thử được mở cửa sổ thật (desktop ẩn): cửa sổ đó tự đóng sau một lúc.
    let thu_that = ch.tu_dong && ch.ten_phien.is_some() && std::env::var_os("QLT_THU_TACH").is_some();
    if ch.tu_dong && !thu_that {
        println!(
            "[tach_tab] vi_tri={vi_tri} thu_muc=«{}» chia_doi={} x={x} y={y} (che do tu thu: khong mo)",
            tab.trai.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_else(|| tab.trai.to_string_lossy().into_owned()),
            tab.phai.is_some()
        );
        return Some(0);
    }
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => {
            bo.bao(&loi::trf!("Couldn't open a new window: {e}", "Không mở được cửa sổ mới: {e}"));
            return None;
        }
    };
    let mut lenh = std::process::Command::new(exe);
    lenh.arg("--cua-so-moi");
    // With a data folder the whole tab travels in a session file; without one only its folder.
    // Có thư mục dữ liệu thì cả tab đi qua tệp phiên; không có thì chỉ thư mục của nó.
    let tep = crate::du_lieu::duong("phien").and_then(|thu_muc| {
        std::fs::create_dir_all(&thu_muc).ok()?;
        let tep = thu_muc.join(format!("tach_{}_{}.txt", bay_gio(), std::process::id()));
        std::fs::write(&tep, crate::phien::chuoi_phien(std::slice::from_ref(&tab), 0)).ok()?;
        Some(tep)
    });
    match &tep {
        Some(t) => lenh.arg("--mo-phien").arg(t),
        None => lenh.arg("--thu-muc").arg(&tab.trai),
    };
    lenh.arg("--vi-tri").arg(format!("{x},{y}"));
    lenh.arg("--kich-thuoc").arg(format!("{}x{}", kich_thuoc.0.round(), kich_thuoc.1.round()));
    if let Some(d) = &ch.du_lieu {
        lenh.arg("--du-lieu").arg(d);
    }
    if let Some(t) = &ch.ten_phien {
        lenh.arg("--ten-phien").arg(t);
    }
    if thu_that {
        lenh.arg("--kich-ban").arg("cho:4000");
    }
    match lenh.spawn() {
        Ok(con) => Some(con.id()),
        Err(e) => {
            if let Some(t) = tep {
                let _ = std::fs::remove_file(t);
            }
            bo.bao(&loi::trf!("Couldn't open a new window: {e}", "Không mở được cửa sổ mới: {e}"));
            None
        }
    }
}

/// Reopens another window from last time (new process) from its session file.
/// Mở lại một cửa sổ khác của lần trước (tiến trình mới) từ tệp phiên của nó.
pub fn mo_cua_so_phien(bo: &BoDieuKhien, tep: &Path) {
    let ch = CAU_HINH.with(|c| c.borrow().clone());
    if ch.tu_dong {
        println!("[cua_so_moi] se_mo_phien (che do tu thu: khong mo)");
        let _ = std::fs::remove_file(tep);
        return;
    }
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => return bo.bao(&loi::trf!("Couldn't reopen the window: {e}", "Không mở lại được cửa sổ: {e}")),
    };
    let mut lenh = std::process::Command::new(exe);
    lenh.arg("--cua-so-moi").arg("--mo-phien").arg(tep);
    if let Some(d) = &ch.du_lieu {
        lenh.arg("--du-lieu").arg(d);
    }
    if let Some(t) = &ch.ten_phien {
        lenh.arg("--ten-phien").arg(t);
    }
    if let Err(e) = lenh.spawn() {
        bo.bao(&loi::trf!("Couldn't reopen the window: {e}", "Không mở lại được cửa sổ: {e}"));
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn ma_hoa_giai_ma_yeu_cau() {
        let yc = YeuCau { dua_len: true, luc_goi: 1234, duong_dan: Some(PathBuf::from(r"X:\Dự án\Bản vẽ")) };
        assert_eq!(YeuCau::giai_ma(&yc.ma_hoa()), Some(yc));
        let yc = YeuCau { dua_len: false, luc_goi: 1, duong_dan: None };
        assert_eq!(YeuCau::giai_ma(&yc.ma_hoa()), Some(yc));
        assert_eq!(YeuCau::giai_ma("khac\n1\n2\n\n"), None);
    }

    #[test]
    fn ten_thu_khac_ten_that() {
        let that = TenPhien::tu(None);
        let thu = TenPhien::tu(Some("thu 1/2"));
        assert!(!that.thu && thu.thu);
        assert_ne!(that.pipe(), thu.pipe());
        assert_ne!(that.mutex(), thu.mutex());
        assert!(thu.pipe().contains("QuanLyTep-thu-thu_1_2"));
        assert!(that.mutex().starts_with(r"Local\QuanLyTep-"));
    }
}
