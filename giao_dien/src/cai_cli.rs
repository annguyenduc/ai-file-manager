//! Guided setup of the two CLIs behind the Agent pane (Claude Code, Antigravity CLI): finds them,
//! shows version and sign-in state on the cards of Settings › Agent, and runs the official
//! install / sign-in / update commands in a visible PowerShell window, so a new user never has
//! to type a command. Nothing here runs with administrator rights, and nothing is downloaded
//! until the user presses a button that shows the command first.
//!
//! In unattended mode (tests, screenshots) no window is ever opened: the command line that would
//! run is printed instead.
//!
//! Thiết lập có hướng dẫn cho hai CLI đứng sau khung Agent (Claude Code, Antigravity CLI): tìm
//! chúng, hiện phiên bản và trạng thái đăng nhập trên các thẻ của Cài đặt › Agent, và chạy lệnh
//! cài / đăng nhập / cập nhật chính thức trong một cửa sổ PowerShell nhìn thấy được, để người mới
//! không phải gõ lệnh nào. Không gì ở đây chạy với quyền quản trị, và không gì được tải về cho
//! tới khi người dùng bấm một nút đã ghi rõ lệnh.
//!
//! Ở chế độ tự chạy (kiểm thử, chụp ảnh) không bao giờ mở cửa sổ: chỉ in ra dòng lệnh lẽ ra chạy.

use crate::agent_gd::{self, so_cli, KHOA_MO_HINH};
use crate::{cai_dat, che_do, du_lieu, CliGD, CuaSo, AG, GD};
use agent_lon::noi_chay::{ban_chu, da_dang_nhap, doi_so_dang_nhap, lenh_cai, tep_cai_dat, tim};
use agent_lon::{ChuongTrinh, NoiChay};
use loi::ngon_ngu::tr;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

const CAC_NOI: [NoiChay; 2] = [NoiChay::ClaudeCode, NoiChay::Antigravity];
const TEN: [&str; 2] = ["Claude Code", "Antigravity CLI"];

/// Settings › Agent is group 6 of the Settings page (`ui/trang_cai_dat.slint`).
/// Cài đặt › Agent là nhóm 6 của trang Cài đặt (`ui/trang_cai_dat.slint`).
const NHOM_AGENT: i32 = 6;

/// The cards ask for a check each time they appear; one check per this long is enough.
/// Các thẻ xin kiểm tra mỗi lần hiện ra; mỗi khoảng này kiểm một lần là đủ.
const NGHI_GIUA_HAI_LAN_DO: Duration = Duration::from_secs(30);

/// A PowerShell window left open is watched for at most this long.
/// Một cửa sổ PowerShell để mở được theo dõi nhiều nhất chừng này.
const HAN_THEO_DOI: Duration = Duration::from_secs(30 * 60);

/// What a PowerShell window is opened for.
/// Việc mà một cửa sổ PowerShell được mở ra để làm.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Viec {
    Cai,
    DangNhap,
    CapNhat,
    /// `agy models`: the names that fit "Exact model name".
    /// `agy models`: các tên điền được vào "Tên mô hình chính xác".
    MoHinh,
}

#[derive(Clone, Default)]
struct TinhTrang {
    ct: Option<ChuongTrinh>,
    ban: Option<String>,
    dang_nhap: Option<bool>,
    /// A PowerShell window opened from the card is still being watched.
    /// Một cửa sổ PowerShell mở từ thẻ còn đang được theo dõi.
    cho: bool,
    /// Screenshot scripts only: show the CLI as missing whatever the disk says.
    /// Chỉ cho kịch bản chụp ảnh: coi CLI là chưa có, bất kể trên đĩa thế nào.
    gia_thieu: bool,
}

thread_local! {
    static TT: RefCell<[TinhTrang; 2]> = RefCell::new(Default::default());
    static HANG: Rc<VecModel<CliGD>> = Rc::new(VecModel::default());
    static UI: RefCell<Option<slint::Weak<CuaSo>>> = const { RefCell::new(None) };
    static LAN_DO: Cell<Option<Instant>> = const { Cell::new(None) };
    static DANG_DO: Cell<bool> = const { Cell::new(false) };
}

fn ui() -> Option<CuaSo> {
    UI.with(|u| u.borrow().as_ref().and_then(|w| w.upgrade()))
}

fn bao(cau: &str) {
    if let Some(bo) = crate::dieu_khien::bo_hien_tai() {
        bo.bao(cau);
    }
}

/// Wires the cards and the setup strip.
/// Nối các thẻ và dải thiết lập.
pub fn noi(ui: &CuaSo) {
    UI.with(|u| *u.borrow_mut() = Some(ui.as_weak()));
    let ag = ui.global::<AG>();
    HANG.with(|m| ag.set_cli(ModelRc::from(m.clone())));
    ag.on_lenh_cli(|viec, cli| lenh(viec.as_str(), cli));
    ag.on_dat_mo_hinh(|cli, ten| dat_mo_hinh(cli, ten.as_str()));
    ve();
}

/// The Agent pane has just looked for the programs at startup (files only, nothing was run).
/// Khung Agent vừa tìm các chương trình lúc khởi động (chỉ xem tệp, không chạy gì).
pub fn da_tim(claude: Option<ChuongTrinh>, agy: Option<ChuongTrinh>) {
    TT.with(|t| {
        let mut t = t.borrow_mut();
        t[0].ct = claude;
        t[1].ct = agy;
    });
    ve();
}

/// Language changed: the cards' texts are made here.
/// Đổi ngôn ngữ: chữ trên các thẻ được tạo ở đây.
pub fn doi_ngon_ngu() {
    ve();
}

/// Path with the home folder written as `%USERPROFILE%` (short, and still pastes into Explorer).
/// Đường dẫn với thư mục nhà ghi là `%USERPROFILE%` (ngắn, mà vẫn dán được vào Explorer).
fn duong_hien(p: &Path) -> String {
    let s = p.to_string_lossy().into_owned();
    let nha = loi::he_thong::thu_muc_nha().to_string_lossy().into_owned();
    match s.get(..nha.len()).zip(s.get(nha.len()..)) {
        Some((dau, sau)) if !nha.is_empty() && dau.eq_ignore_ascii_case(&nha) && sau.starts_with('\\') => format!("%USERPROFILE%{sau}"),
        _ => s,
    }
}

/// Texts of one card: the status line and the line under it.
/// Chữ của một thẻ: dòng trạng thái và dòng bên dưới.
fn chu_the(noi: NoiChay, t: &TinhTrang, dang_do: bool) -> (String, String) {
    if t.cho {
        return (
            tr("Waiting for the PowerShell window…", "Đang chờ cửa sổ PowerShell…").to_string(),
            tr("The app checks again by itself when that window is done or closed.", "Ứng dụng tự kiểm tra lại khi cửa sổ đó làm xong hoặc được đóng.").to_string(),
        );
    }
    let Some(ct) = t.ct.as_ref().filter(|_| !t.gia_thieu) else {
        let dau = if dang_do { tr("Checking…", "Đang kiểm tra…") } else { tr("Not installed on this PC", "Chưa cài trên máy này") };
        return (
            dau.to_string(),
            loi::trf!(
                "Install runs the official command in a PowerShell window, without administrator rights:\n{}",
                "Nút Cài đặt chạy lệnh chính thức trong một cửa sổ PowerShell, không cần quyền quản trị:\n{}",
                lenh_cai(noi)
            ),
        );
    };
    let mut phan = vec![tr("Installed", "Đã cài").to_string()];
    if let Some(b) = &t.ban {
        phan.push(loi::trf!("version {}", "bản {}", b));
    }
    match t.dang_nhap {
        Some(true) => phan.push(tr("signed in", "đã đăng nhập").to_string()),
        Some(false) => phan.push(tr("not signed in", "chưa đăng nhập").to_string()),
        None => {}
    }
    if dang_do {
        phan.push(tr("checking…", "đang kiểm tra…").to_string());
    }
    // The npm build is node + cli.js: the script is the part that tells the builds apart.
    // Bản npm là node + cli.js: tệp script mới là phần phân biệt các bản.
    let duong = duong_hien(ct.dau.first().map(Path::new).unwrap_or(&ct.exe));
    let them = match (noi, t.dang_nhap) {
        (NoiChay::Antigravity, _) => tr(
            "Sign in starts agy; on its first run it signs in with your Google account in the browser.",
            "Nút Đăng nhập mở agy; ở lần chạy đầu nó đăng nhập bằng tài khoản Google trong trình duyệt.",
        ),
        (NoiChay::ClaudeCode, Some(false)) => tr(
            "Press Sign in and finish in the browser. A Claude Pro, Max, Team or Enterprise plan, or a Console account, is required.",
            "Bấm Đăng nhập rồi làm tiếp trong trình duyệt. Cần gói Claude Pro, Max, Team hoặc Enterprise, hoặc tài khoản Console.",
        ),
        _ => "",
    };
    (phan.join(" · "), if them.is_empty() { duong } else { format!("{duong}\n{them}") })
}

fn ve() {
    let dang_do = DANG_DO.get();
    let hang: Vec<CliGD> = TT.with(|t| {
        let t = t.borrow();
        CAC_NOI
            .iter()
            .enumerate()
            .map(|(i, &noi)| {
                let (trang_thai, chi_tiet) = chu_the(noi, &t[i], dang_do);
                CliGD {
                    ten: TEN[i].into(),
                    co: t[i].ct.is_some() && !t[i].gia_thieu,
                    trang_thai: trang_thai.into(),
                    chi_tiet: chi_tiet.into(),
                    dang_nhap: match t[i].dang_nhap {
                        Some(true) => 1,
                        Some(false) => 2,
                        None => 0,
                    },
                    cho: t[i].cho,
                }
            })
            .collect()
    });
    HANG.with(|m| {
        if m.row_count() == hang.len() {
            for (i, h) in hang.into_iter().enumerate() {
                if m.row_data(i).as_ref() != Some(&h) {
                    m.set_row_data(i, h);
                }
            }
        } else {
            m.set_vec(hang);
        }
    });
}

/// Looks for both CLIs again on a background thread and asks each for its version and sign-in
/// state (two short hidden runs per CLI). `ep`: also when a check has just been done.
/// Tìm lại cả hai CLI ở luồng nền và hỏi từng cái phiên bản, trạng thái đăng nhập (hai lần chạy
/// ẩn ngắn cho mỗi CLI). `ep`: làm cả khi vừa kiểm tra xong.
pub fn do_lai(ep: bool) {
    if DANG_DO.get() || (!ep && LAN_DO.get().is_some_and(|l| l.elapsed() < NGHI_GIUA_HAI_LAN_DO)) {
        return;
    }
    LAN_DO.set(Some(Instant::now()));
    DANG_DO.set(true);
    ve();
    // A self-test without a data folder runs no outside program at all.
    // Lần tự thử không có thư mục dữ liệu thì không chạy chương trình ngoài nào.
    let hoi_that = !(che_do::la_tu_dong() && du_lieu::thu_muc().is_none());
    std::thread::spawn(move || {
        let kq: Vec<(Option<ChuongTrinh>, Option<String>, Option<bool>)> = CAC_NOI
            .iter()
            .map(|&noi| {
                let ct = tim(noi);
                match (&ct, hoi_that) {
                    (Some(c), true) => (ct.clone(), ban_chu(c), da_dang_nhap(noi, c)),
                    _ => (ct, None, None),
                }
            })
            .collect();
        let _ = slint::invoke_from_event_loop(move || {
            DANG_DO.set(false);
            let ct: Vec<Option<ChuongTrinh>> = TT.with(|t| {
                let mut t = t.borrow_mut();
                for (i, (ct, ban, dang_nhap)) in kq.into_iter().enumerate() {
                    t[i].ct = ct.filter(|_| !t[i].gia_thieu);
                    t[i].ban = ban;
                    t[i].dang_nhap = dang_nhap;
                }
                t.iter().map(|x| x.ct.clone()).collect()
            });
            agent_gd::dat_chuong_trinh(ct[0].clone(), ct[1].clone());
            ve();
        });
    });
}

/// Screenshot scripts: show one CLI as not installed (the pane and the cards follow).
/// Kịch bản chụp ảnh: coi một CLI là chưa cài (khung và các thẻ đổi theo).
pub fn gia_thieu(cli: usize) {
    let ct: Option<Vec<Option<ChuongTrinh>>> = TT.with(|t| {
        let mut t = t.borrow_mut();
        let o = t.get_mut(cli)?;
        o.gia_thieu = true;
        o.ct = None;
        o.ban = None;
        o.dang_nhap = None;
        Some(t.iter().map(|x| x.ct.clone()).collect())
    });
    if let Some(ct) = ct {
        agent_gd::dat_chuong_trinh(ct[0].clone(), ct[1].clone());
        ve();
    }
}

/// `'…'` for PowerShell (a quote inside is doubled).
/// `'…'` cho PowerShell (dấu nháy bên trong được viết đôi).
fn nhay(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// Calls the program by its full path: the PATH of this app may be older than the installation.
/// Gọi chương trình bằng đường dẫn đầy đủ: PATH của ứng dụng này có thể cũ hơn lần cài.
fn goi(ct: &ChuongTrinh, doi_so: &[&str]) -> String {
    let mut p = vec![format!("& {}", nhay(&ct.exe.to_string_lossy()))];
    p.extend(ct.dau.iter().map(|d| nhay(&d.to_string_lossy())));
    p.extend(doi_so.iter().map(|d| nhay(d)));
    p.join(" ")
}

/// The line the user reads first in the PowerShell window, and the one after the command.
/// Dòng người dùng đọc đầu tiên trong cửa sổ PowerShell, và dòng sau khi lệnh chạy xong.
fn loi_dan(noi: NoiChay, viec: Viec) -> (String, String) {
    let ten = TEN[so_cli(noi)];
    let dong = tr("Done. You can close this window.", "Xong. Bạn có thể đóng cửa sổ này.").to_string();
    match (viec, noi) {
        (Viec::Cai, _) => (
            loi::trf!("Installing {ten} with the official command: {}", "Đang cài {ten} bằng lệnh chính thức: {}", lenh_cai(noi)),
            tr(
                "Finished. If there is no error above, go back to the app and press Sign in. You can close this window.",
                "Đã chạy xong. Nếu phía trên không báo lỗi, hãy quay lại ứng dụng và bấm Đăng nhập. Bạn có thể đóng cửa sổ này.",
            )
            .to_string(),
        ),
        (Viec::DangNhap, NoiChay::ClaudeCode) => (
            tr("Signing in to Claude Code: finish in the browser page that opens, then come back here.", "Đăng nhập Claude Code: làm tiếp ở trang trình duyệt vừa mở, rồi quay lại đây.").to_string(),
            dong,
        ),
        (Viec::DangNhap, NoiChay::Antigravity) => (
            tr(
                "Starting agy. On its first run it opens the browser to sign in with your Google account. When agy shows its prompt you are signed in: type /exit or close this window.",
                "Đang mở agy. Ở lần chạy đầu nó mở trình duyệt để đăng nhập tài khoản Google. Khi agy hiện ô nhập là đã đăng nhập xong: gõ /exit hoặc đóng cửa sổ này.",
            )
            .to_string(),
            dong,
        ),
        (Viec::CapNhat, _) => (loi::trf!("Updating {ten}…", "Đang cập nhật {ten}…"), dong),
        (Viec::MoHinh, _) => (
            tr("Model names for Settings › Agent › Exact model name (first column):", "Tên mô hình để điền vào Cài đặt › Agent › Tên mô hình chính xác (cột đầu):").to_string(),
            dong,
        ),
    }
}

/// The whole PowerShell script of one job, or `None` when the job needs the program and it is
/// not installed. Uses single quotes only (it travels inside one double-quoted argument).
/// Toàn bộ đoạn PowerShell của một việc, hoặc `None` khi việc đó cần chương trình mà chưa cài.
/// Chỉ dùng nháy đơn (nó đi trong một đối số bọc nháy kép).
pub fn dong_lenh(noi: NoiChay, viec: Viec, ct: Option<&ChuongTrinh>) -> Option<String> {
    let chinh = match viec {
        Viec::Cai => lenh_cai(noi).to_string(),
        Viec::DangNhap => goi(ct?, doi_so_dang_nhap(noi)),
        Viec::CapNhat => goi(ct?, &["update"]),
        Viec::MoHinh => goi(ct?, &["models"]),
    };
    let (dau, cuoi) = loi_dan(noi, viec);
    let tieu_de = format!("{} · {}", TEN[so_cli(noi)], tr("File Manager", "Quản lý tệp"));
    let lenh = format!(
        "$Host.UI.RawUI.WindowTitle = {}; Write-Host {} -ForegroundColor Cyan; Write-Host ''; {chinh}; Write-Host ''; Write-Host {} -ForegroundColor Cyan",
        nhay(&tieu_de),
        nhay(&dau),
        nhay(&cuoi)
    );
    // A double quote would end the argument early; no path or text here can hold one.
    // Một dấu nháy kép sẽ kết thúc đối số sớm; không đường dẫn hay câu chữ nào ở đây chứa được nó.
    (!lenh.contains('"')).then_some(lenh)
}

/// A process started in its own console window.
/// Một tiến trình được mở trong cửa sổ dòng lệnh riêng.
struct TienTrinh(windows_sys::Win32::Foundation::HANDLE);

// The handle is only waited on and closed, from one thread at a time.
// Handle chỉ được chờ và đóng, mỗi lúc từ một luồng.
unsafe impl Send for TienTrinh {}

impl TienTrinh {
    fn da_thoat(&self) -> bool {
        use windows_sys::Win32::Foundation::WAIT_TIMEOUT;
        use windows_sys::Win32::System::Threading::WaitForSingleObject;
        // SAFETY: the handle is a live process handle owned by this value.
        // SAFETY: handle là handle tiến trình còn sống do giá trị này giữ.
        unsafe { WaitForSingleObject(self.0, 0) != WAIT_TIMEOUT }
    }
}

impl Drop for TienTrinh {
    fn drop(&mut self) {
        // SAFETY: closes the handle this value owns, once.
        // SAFETY: đóng handle do giá trị này giữ, một lần.
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

/// Opens Windows PowerShell in a new console window running `lenh`, the window staying open
/// afterwards so the result can be read. `CreateProcessW` is called directly: the child must
/// get the new console's own input and output, never handles inherited from this process.
/// Mở Windows PowerShell trong một cửa sổ dòng lệnh mới chạy `lenh`, xong vẫn để cửa sổ mở cho
/// người dùng đọc kết quả. Gọi thẳng `CreateProcessW`: tiến trình con phải dùng đầu vào, đầu ra
/// của chính cửa sổ mới, không bao giờ là handle thừa hưởng từ tiến trình này.
fn mo_terminal(lenh: &str, giu_mo: bool) -> Result<TienTrinh, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{CreateProcessW, CREATE_NEW_CONSOLE, CREATE_UNICODE_ENVIRONMENT, PROCESS_INFORMATION, STARTUPINFOW};
    let goc = std::env::var_os("SystemRoot").map(std::path::PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
    let exe = goc.join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe");
    if !exe.is_file() {
        return Err(loi::trf!("{} is missing", "thiếu {}", exe.display()));
    }
    let rong = |s: &std::ffi::OsStr| s.encode_wide().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let mut dong = rong(std::ffi::OsStr::new(&format!("\"{}\" -NoLogo{} -Command \"{lenh}\"", exe.display(), if giu_mo { " -NoExit" } else { "" })));
    let exe_rong = rong(exe.as_os_str());
    let nha = rong(loi::he_thong::thu_muc_nha().as_os_str());
    // SAFETY: every pointer is a NUL-terminated buffer that outlives the call; the two structs
    // are plain data, zeroed as the API expects, with `cb` set.
    // SAFETY: mọi con trỏ là vùng đệm kết thúc bằng NUL sống lâu hơn lời gọi; hai cấu trúc là
    // dữ liệu thuần, để 0 như API yêu cầu, có đặt `cb`.
    unsafe {
        let mut si: STARTUPINFOW = std::mem::zeroed();
        si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
        let ok = CreateProcessW(
            exe_rong.as_ptr(),
            dong.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            CREATE_NEW_CONSOLE | CREATE_UNICODE_ENVIRONMENT,
            std::ptr::null(),
            nha.as_ptr(),
            &si,
            &mut pi,
        );
        if ok == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        CloseHandle(pi.hThread);
        Ok(TienTrinh(pi.hProcess))
    }
}

/// Test scripts only (hidden desktop): runs `lenh` the way the cards do, except that the window
/// closes by itself, and tells whether PowerShell finished within 20 seconds.
/// Chỉ cho kịch bản thử (màn hình ẩn): chạy `lenh` đúng như các thẻ, chỉ khác là cửa sổ tự đóng,
/// và cho biết PowerShell có xong trong 20 giây không.
pub fn thu_terminal(lenh: &str) -> Result<bool, String> {
    let tt = mo_terminal(lenh, false)?;
    let han = Instant::now() + Duration::from_secs(20);
    while !tt.da_thoat() && Instant::now() < han {
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(tt.da_thoat())
}

/// Runs one job of a card in a PowerShell window and watches for its result.
/// Chạy một việc của thẻ trong cửa sổ PowerShell và theo dõi kết quả.
fn chay(noi: NoiChay, viec: Viec) {
    let i = so_cli(noi);
    let (cho, ct, da_dang_nhap_truoc) = TT.with(|t| {
        let t = t.borrow();
        (t[i].cho, t[i].ct.clone().filter(|_| !t[i].gia_thieu), t[i].dang_nhap == Some(true))
    });
    if cho {
        bao(tr("A PowerShell window for this CLI is still open. Finish there first.", "Một cửa sổ PowerShell của CLI này còn đang mở. Hãy làm xong ở đó trước."));
        return;
    }
    if viec == Viec::Cai && ct.is_some() {
        bao(&loi::trf!("{} is already installed.", "{} đã được cài rồi.", TEN[i]));
        do_lai(true);
        return;
    }
    let Some(lenh) = dong_lenh(noi, viec, ct.as_ref()) else {
        bao(&loi::trf!("{} isn't installed yet. Press Install first.", "Chưa cài {}. Hãy bấm Cài đặt trước.", TEN[i]));
        return;
    };
    if che_do::la_tu_dong() {
        println!("[cai_cli] {:?} {}: {}", viec, TEN[i], lenh.replace(&loi::he_thong::thu_muc_nha().to_string_lossy().into_owned(), "~"));
        return;
    }
    let tien_trinh = match mo_terminal(&lenh, true) {
        Ok(t) => t,
        Err(e) => {
            bao(&loi::trf!("Couldn't open PowerShell: {}", "Không mở được PowerShell: {}", e));
            return;
        }
    };
    TT.with(|t| t.borrow_mut()[i].cho = true);
    ve();
    // Signing in again while signed in: the state cannot tell when it is done, wait for the window.
    // Đăng nhập lại khi đang đăng nhập: trạng thái không cho biết lúc nào xong, nên chờ cửa sổ.
    let hoi_dang_nhap = viec == Viec::DangNhap && noi == NoiChay::ClaudeCode && !da_dang_nhap_truoc;
    std::thread::spawn(move || {
        let han = Instant::now() + HAN_THEO_DOI;
        let mut dem = 0u32;
        let thay = loop {
            std::thread::sleep(Duration::from_secs(2));
            dem += 1;
            let het = tien_trinh.da_thoat();
            let thay = match viec {
                Viec::Cai => tim(noi).is_some(),
                // A hidden run every 6 seconds, and once more when the window closes.
                // Một lần chạy ẩn mỗi 6 giây, và thêm một lần khi cửa sổ đóng.
                Viec::DangNhap if hoi_dang_nhap && (dem % 3 == 0 || het) => tim(noi).and_then(|c| da_dang_nhap(noi, &c)) == Some(true),
                _ => false,
            };
            if thay || het || Instant::now() > han {
                break thay;
            }
        };
        // Looked up here, off the UI thread (a PATH entry may be a slow network folder).
        // Tìm ở đây, ngoài luồng giao diện (một mục trong PATH có thể là thư mục mạng chậm).
        let ct = [tim(NoiChay::ClaudeCode), tim(NoiChay::Antigravity)];
        let _ = slint::invoke_from_event_loop(move || xong(noi, viec, thay, ct));
    });
}

/// The watched window finished (or what it was opened for is visible on disk).
/// Cửa sổ đang theo dõi đã xong (hoặc việc nó làm đã thấy được trên đĩa).
fn xong(noi: NoiChay, viec: Viec, thay: bool, ct: [Option<ChuongTrinh>; 2]) {
    let i = so_cli(noi);
    // The pane learns about the programs first, so switching to a CLI installed a moment ago
    // does not report it as missing.
    // Khung biết về các chương trình trước, để việc chuyển sang CLI vừa cài không báo là chưa có.
    let ct: Vec<Option<ChuongTrinh>> = TT.with(|t| {
        let mut t = t.borrow_mut();
        t[i].cho = false;
        for (o, c) in t.iter_mut().zip(ct) {
            o.ct = c.filter(|_| !o.gia_thieu);
        }
        t.iter().map(|x| x.ct.clone()).collect()
    });
    agent_gd::dat_chuong_trinh(ct[0].clone(), ct[1].clone());
    match (viec, thay) {
        (Viec::Cai, true) => {
            // First CLI on a PC that had none: the pane starts using it.
            // CLI đầu tiên trên máy chưa có cái nào: khung bắt đầu dùng nó.
            if agent_gd::dang_chon() == 2 {
                if let Some(ui) = ui() {
                    cai_dat::doi(&ui, "agent_lon", i as i32);
                }
            }
            bao(&loi::trf!("{} is installed. Next step: press Sign in.", "Đã cài {}. Bước tiếp theo: bấm Đăng nhập.", TEN[i]));
        }
        (Viec::Cai, false) => bao(&loi::trf!(
            "{} still wasn't found. Read the PowerShell window, then press Check again.",
            "Vẫn chưa thấy {}. Hãy đọc cửa sổ PowerShell, rồi bấm Kiểm tra lại.",
            TEN[i]
        )),
        (Viec::DangNhap, true) => bao(&loi::trf!("{} is signed in.", "{} đã đăng nhập.", TEN[i])),
        _ => {}
    }
    do_lai(true);
}

/// Opens the CLI's own settings file in Notepad.
/// Mở tệp cài đặt của chính CLI bằng Notepad.
fn mo_tep(noi: NoiChay) {
    let tep = tep_cai_dat(noi, &loi::he_thong::thu_muc_nha());
    if !tep.is_file() {
        bao(&loi::trf!(
            "{} doesn't exist yet. The CLI creates it the first time you change one of its settings.",
            "Chưa có {}. CLI tạo tệp này khi bạn đổi một cài đặt của nó lần đầu.",
            duong_hien(&tep)
        ));
        return;
    }
    if che_do::la_tu_dong() {
        println!("[cai_cli] tep {}", duong_hien(&tep));
        return;
    }
    if let Err(e) = std::process::Command::new("notepad.exe").arg(&tep).spawn() {
        bao(&loi::trf!("Couldn't open {}: {}", "Không mở được {}: {}", duong_hien(&tep), e));
    }
}

fn lenh(viec: &str, cli: i32) {
    let Some(&noi) = usize::try_from(cli).ok().and_then(|i| CAC_NOI.get(i)) else { return };
    match viec {
        "do" => do_lai(false),
        "do_lai" => do_lai(true),
        "mo_cai_dat" => {
            if let Some(ui) = ui() {
                let gd = ui.global::<GD>();
                gd.set_nhom_cai_dat(NHOM_AGENT);
                gd.invoke_mo_trang_cai_dat();
            }
        }
        "tep" => mo_tep(noi),
        "cai" => chay(noi, Viec::Cai),
        "dang_nhap" => chay(noi, Viec::DangNhap),
        "cap_nhat" => chay(noi, Viec::CapNhat),
        "mo_hinh" => chay(noi, Viec::MoHinh),
        khac => eprintln!("Không biết lệnh CLI «{khac}»"),
    }
}

/// "Exact model name" of one CLI was entered (empty clears it).
/// Vừa nhập "Tên mô hình chính xác" của một CLI (rỗng là bỏ).
fn dat_mo_hinh(cli: i32, ten: &str) {
    let Some(i) = usize::try_from(cli).ok().filter(|i| *i < CAC_NOI.len()) else { return };
    let ten = ten.trim();
    let moi = if ten.is_empty() { Some(String::new()) } else { agent_gd::ten_mo_hinh_hop_le(ten) };
    let Some(moi) = moi else {
        bao(tr(
            "That isn't a model name: use one word of letters, digits and - _ . : / @ [ ].",
            "Đó không phải tên mô hình: chỉ dùng một từ gồm chữ, số và - _ . : / @ [ ].",
        ));
        return;
    };
    agent_gd::doi_mo_hinh_rieng(i, &moi);
    cai_dat::luu(KHOA_MO_HINH[i], &moi);
    if let Some(ui) = ui() {
        let ag = ui.global::<AG>();
        if i == 0 {
            ag.set_mo_hinh_claude(moi.as_str().into());
        } else {
            ag.set_mo_hinh_agy(moi.as_str().into());
        }
    }
    if moi.is_empty() {
        bao(tr("Model name cleared: the Model choice applies again.", "Đã bỏ tên mô hình: lựa chọn Mô hình được dùng lại."));
    } else {
        bao(&loi::trf!("{} will use the model {} from the next prompt.", "{} sẽ dùng mô hình {} từ câu gửi tiếp theo.", TEN[i], moi));
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn dong_lenh_goi_bang_duong_dan_day_du() {
        let ct = ChuongTrinh::don(PathBuf::from(r"C:\Users\O'Neil\.local\bin\claude.exe"));
        let l = dong_lenh(NoiChay::ClaudeCode, Viec::DangNhap, Some(&ct)).unwrap();
        // The quote in the path is doubled; the call uses the full path, not PATH.
        // Dấu nháy trong đường dẫn được viết đôi; lời gọi dùng đường dẫn đầy đủ, không qua PATH.
        assert!(l.contains(r"& 'C:\Users\O''Neil\.local\bin\claude.exe' 'auth' 'login';"), "{l}");
        assert!(!l.contains('"'));
        let npm = ChuongTrinh { exe: PathBuf::from(r"C:\n\node.exe"), dau: vec![r"C:\n\cli.js".into()] };
        let l = dong_lenh(NoiChay::ClaudeCode, Viec::CapNhat, Some(&npm)).unwrap();
        assert!(l.contains(r"& 'C:\n\node.exe' 'C:\n\cli.js' 'update';"), "{l}");
        let agy = ChuongTrinh::don(PathBuf::from(r"C:\a\agy.exe"));
        assert!(dong_lenh(NoiChay::Antigravity, Viec::DangNhap, Some(&agy)).unwrap().contains(r"& 'C:\a\agy.exe';"));
        assert!(dong_lenh(NoiChay::Antigravity, Viec::MoHinh, Some(&agy)).unwrap().contains(r"& 'C:\a\agy.exe' 'models';"));
    }

    #[test]
    fn cai_khong_can_chuong_trinh_con_lai_thi_can() {
        for noi in CAC_NOI {
            let l = dong_lenh(noi, Viec::Cai, None).unwrap();
            assert!(l.contains(&format!("; {}; ", lenh_cai(noi))), "{l}");
            for viec in [Viec::DangNhap, Viec::CapNhat, Viec::MoHinh] {
                assert_eq!(dong_lenh(noi, viec, None), None);
            }
        }
    }

    #[test]
    fn chu_tren_the() {
        let mut t = TinhTrang::default();
        let (dau, duoi) = chu_the(NoiChay::ClaudeCode, &t, false);
        assert!(duoi.ends_with(lenh_cai(NoiChay::ClaudeCode)), "{duoi}");
        assert!(!dau.is_empty());
        t.ct = Some(ChuongTrinh::don(PathBuf::from(r"X:\bin\claude.exe")));
        t.ban = Some("2.1.337".into());
        t.dang_nhap = Some(true);
        let (dau, duoi) = chu_the(NoiChay::ClaudeCode, &t, false);
        assert!(dau.contains("2.1.337"), "{dau}");
        assert_eq!(duoi, r"X:\bin\claude.exe");
        t.dang_nhap = Some(false);
        assert!(chu_the(NoiChay::ClaudeCode, &t, false).1.contains('\n'));
        t.gia_thieu = true;
        assert!(chu_the(NoiChay::ClaudeCode, &t, false).1.ends_with(lenh_cai(NoiChay::ClaudeCode)));
    }
}
