//! Một phiên CLI: MỘT tiến trình con ẩn (CREATE_NO_WINDOW, không chớp cửa sổ dòng lệnh), gắn
//! vào một Job object có JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE (ứng dụng đóng hay chết là cả cây
//! tiến trình CLI chết theo), stdin / stdout / stderr nối ống, UTF-8.
//!
//! Ba luồng nền: đọc stdout (từng dòng, có trần độ dài mỗi dòng, hiểu bằng [`BoDoc`]), đọc
//! stderr (từng dòng), và chờ tiến trình thoát (báo [`BaoPhien::Thoat`] SAU khi hai luồng đọc
//! đã xong, nên không mất dòng cuối). Ghi stdin qua một luồng nền riêng để giao diện không bao
//! giờ bị chặn. Không có hạn chờ mỗi lượt (việc dài là bình thường); Dừng giết cả cây.
//!
//! Tiến trình con được tạo ở trạng thái treo (CREATE_SUSPENDED), gắn vào Job rồi mới chạy, nên
//! không tiến trình cháu nào kịp ra đời ngoài Job.

use crate::loi::LoiAgent;
use crate::noi_chay::CauHinh;
use crate::su_kien::{dong_gui, BoDoc, SuKien};
use std::ffi::c_void;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectBasicProcessIdList, JobObjectExtendedLimitInformation, QueryInformationJobObject,
    SetInformationJobObject, TerminateJobObject, JOBOBJECT_BASIC_PROCESS_ID_LIST, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, OpenThread, ResumeThread, CREATE_NO_WINDOW, CREATE_SUSPENDED, PROCESS_QUERY_LIMITED_INFORMATION, THREAD_SUSPEND_RESUME,
};

/// Một dòng stdout dài hơn mức này thì bỏ (kèm một lời báo), để một kết quả công cụ khổng
/// lồ không làm phình bộ nhớ. Dòng stream-json thường dưới vài trăm KB.
pub const TRAN_DONG: usize = 8 * 1024 * 1024;
/// Giữ bấy nhiêu byte cuối của stderr (để nhận ra lỗi đăng nhập, hết lượt khi thoát).
const GIU_LOI: usize = 8000;
const STILL_ACTIVE: u32 = 259;

/// Job object; đóng tay nắm cuối cùng là mọi tiến trình trong Job bị giết.
pub(crate) struct Job(HANDLE);

// SAFETY: tay nắm Job dùng được từ mọi luồng; các hàm Win32 gọi trên nó an toàn đồng thời.
unsafe impl Send for Job {}
unsafe impl Sync for Job {}

impl Job {
    pub(crate) fn moi() -> Option<Job> {
        // SAFETY: tham số rỗng hợp lệ; cấu trúc toàn số nên để 0 là hợp lệ; kích thước khai đúng.
        unsafe {
            let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if h.is_null() {
                return None;
            }
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let ok = SetInformationJobObject(
                h,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            if ok == 0 {
                CloseHandle(h);
                return None;
            }
            Some(Job(h))
        }
    }

    pub(crate) fn gan(&self, tien_trinh: HANDLE) -> bool {
        // SAFETY: hai tay nắm còn sống (tiến trình con chưa được đợi xong).
        unsafe { AssignProcessToJobObject(self.0, tien_trinh) != 0 }
    }

    fn giet(&self) {
        // SAFETY: tay nắm Job còn sống tới khi Drop.
        unsafe {
            TerminateJobObject(self.0, 1);
        }
    }

    /// Mã các tiến trình đang ở trong Job (tối đa 256).
    fn cac_pid(&self) -> Vec<u32> {
        const TOI_DA: usize = 256;
        // Bộ đệm usize: phần đầu (hai u32) chiếm đúng một usize trên 64 bit.
        let mut dem = vec![0usize; 1 + TOI_DA];
        // SAFETY: bộ đệm đủ chỗ cho phần đầu và TOI_DA mã; kích thước khai đúng số byte.
        let ok = unsafe {
            QueryInformationJobObject(
                self.0,
                JobObjectBasicProcessIdList,
                dem.as_mut_ptr() as *mut c_void,
                (dem.len() * std::mem::size_of::<usize>()) as u32,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Vec::new();
        }
        // SAFETY: Windows đã điền cấu trúc ở đầu bộ đệm.
        let ds = unsafe { &*(dem.as_ptr() as *const JOBOBJECT_BASIC_PROCESS_ID_LIST) };
        let n = (ds.NumberOfProcessIdsInList as usize).min(TOI_DA);
        let dau = std::mem::offset_of!(JOBOBJECT_BASIC_PROCESS_ID_LIST, ProcessIdList) / std::mem::size_of::<usize>();
        dem[dau..dau + n].iter().map(|&p| p as u32).collect()
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: tay nắm của chính Job này.
        unsafe {
            CloseHandle(self.0);
        }
    }
}

/// Chạy tiếp mọi luồng của một tiến trình vừa tạo ở trạng thái treo.
pub(crate) fn chay_tiep(pid: u32) {
    // SAFETY: ảnh chụp luồng là tay nắm riêng, đóng ở cuối; cấu trúc khai đúng dwSize.
    unsafe {
        let anh = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if anh.is_null() || anh as isize == -1 {
            return;
        }
        let mut te: THREADENTRY32 = std::mem::zeroed();
        te.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
        let mut co = Thread32First(anh, &mut te) != 0;
        while co {
            if te.th32OwnerProcessID == pid {
                let h = OpenThread(THREAD_SUSPEND_RESUME, 0, te.th32ThreadID);
                if !h.is_null() {
                    ResumeThread(h);
                    CloseHandle(h);
                }
            }
            co = Thread32Next(anh, &mut te) != 0;
        }
        CloseHandle(anh);
    }
}

/// Bộ nhớ (working set, private) của một tiến trình, byte.
fn bo_nho_cua(pid: u32) -> Option<(u64, u64)> {
    // SAFETY: tay nắm mở rồi đóng trong hàm; cấu trúc khai đúng cb.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut dem: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        dem.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let ok = K32GetProcessMemoryInfo(h, &mut dem as *mut _ as *mut PROCESS_MEMORY_COUNTERS, dem.cb);
        CloseHandle(h);
        (ok != 0).then_some((dem.WorkingSetSize as u64, dem.PrivateUsage as u64))
    }
}

/// Tiến trình có mã `pid` còn chạy không (để kiểm thử và tự kiểm).
pub fn con_chay(pid: u32) -> bool {
    // SAFETY: tay nắm mở rồi đóng trong hàm.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return false;
        }
        let mut ma = 0u32;
        let ok = GetExitCodeProcess(h, &mut ma);
        CloseHandle(h);
        ok != 0 && ma == STILL_ACTIVE
    }
}


/// Tay để dừng phiên từ luồng khác (nút Dừng, Esc): giết cả cây tiến trình CLI.
#[derive(Clone)]
pub struct TayDung {
    job: Option<Arc<Job>>,
    pid: u32,
    da_dung: Arc<AtomicBool>,
}

impl TayDung {
    /// Handle for a process started elsewhere in this crate (`chay_ngam`).
    /// Tay dừng cho một tiến trình mở ở chỗ khác trong crate này (`chay_ngam`).
    pub(crate) fn moi(job: Option<Arc<Job>>, pid: u32, da_dung: Arc<AtomicBool>) -> TayDung {
        TayDung { job, pid, da_dung }
    }

    /// The user asked for the stop.
    /// Việc dừng là do người dùng yêu cầu.
    pub fn da_dung(&self) -> bool {
        self.da_dung.load(Ordering::SeqCst)
    }

    pub fn dung(&self) {
        self.da_dung.store(true, Ordering::SeqCst);
        match &self.job {
            Some(j) => j.giet(),
            None => {
                // Không có Job (máy không cho tạo): giết riêng tiến trình con.
                // SAFETY: tay nắm mở rồi đóng trong hàm.
                unsafe {
                    use windows_sys::Win32::System::Threading::{TerminateProcess, PROCESS_TERMINATE};
                    let h = OpenProcess(PROCESS_TERMINATE, 0, self.pid);
                    if !h.is_null() {
                        TerminateProcess(h, 1);
                        CloseHandle(h);
                    }
                }
            }
        }
    }
}

/// Tin một phiên gửi lên (từ các luồng nền của nó).
#[derive(Debug, Clone, PartialEq)]
pub enum BaoPhien {
    SuKien(SuKien),
    /// Một dòng của luồng lỗi (stderr).
    LoiRa(String),
    /// Một dòng stdout quá [`TRAN_DONG`] byte đã bị bỏ.
    BoDong(usize),
    /// Tiến trình đã thoát; mọi dòng đã đọc xong. `da_dung`: do người dùng dừng.
    Thoat { ma: Option<i32>, loi_ra: String, da_dung: bool },
}

/// Hàm nhận tin của phiên (gọi từ luồng nền).
pub type NhanBao = Arc<dyn Fn(BaoPhien) + Send + Sync>;

/// Đọc một dòng (tới '\n') vào `dem`, không giữ quá `tran` byte. Trả `None` khi hết luồng,
/// `Some(Ok(()))` khi có dòng, `Some(Err(n))` khi dòng dài `n` byte bị bỏ.
pub fn doc_dong_co_tran(r: &mut impl BufRead, dem: &mut Vec<u8>, tran: usize) -> Option<Result<(), usize>> {
    dem.clear();
    let mut qua = 0usize;
    let mut co_du_lieu = false;
    loop {
        let buf = match r.fill_buf() {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => &[],
        };
        if buf.is_empty() {
            return match (co_du_lieu, qua) {
                (false, _) => None,
                (true, 0) => Some(Ok(())),
                (true, n) => Some(Err(n)),
            };
        }
        co_du_lieu = true;
        let (phan, het_dong) = match buf.iter().position(|&b| b == b'\n') {
            Some(i) => (i, true),
            None => (buf.len(), false),
        };
        if qua == 0 && dem.len() + phan <= tran {
            dem.extend_from_slice(&buf[..phan]);
        } else {
            qua = qua.max(dem.len()) + phan;
            dem.clear();
        }
        r.consume(phan + usize::from(het_dong));
        if het_dong {
            return Some(if qua == 0 { Ok(()) } else { Err(qua) });
        }
    }
}

/// Một phiên CLI đang chạy.
pub struct Phien {
    pid: u32,
    ghi: Option<Sender<String>>,
    job: Option<Arc<Job>>,
    da_dung: Arc<AtomicBool>,
    song: Arc<AtomicBool>,
    noi: crate::noi_chay::NoiChay,
    /// Mở được Job có KILL_ON_JOB_CLOSE và gắn được tiến trình vào đó.
    pub co_job: bool,
}

impl Phien {
    /// Mở tiến trình CLI ẩn trong thư mục làm việc của cấu hình. Mọi tin (sự kiện, dòng lỗi,
    /// thoát) đi qua `bao`, gọi từ luồng nền.
    pub fn mo(ch: &CauHinh, bao: NhanBao) -> Result<Phien, LoiAgent> {
        let ten = ch.noi.ten().to_string();
        if !ch.thu_muc.is_dir() {
            let thu_muc = ch.thu_muc.display();
            return Err(LoiAgent::Khac(::loi::trf!("the working folder no longer exists: {thu_muc}", "thư mục làm việc không còn: {thu_muc}")));
        }
        let mut lenh = Command::new(&ch.chuong_trinh.exe);
        lenh.args(ch.doi_so())
            .envs(ch.bien_moi_truong())
            .current_dir(&ch.thu_muc)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED);
        let mut con = lenh.spawn().map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound | std::io::ErrorKind::PermissionDenied => LoiAgent::KhongThay(ten.clone()),
            _ => LoiAgent::Khac(::loi::trf!("couldn't run {ten}: {e}", "không chạy được {ten}: {e}")),
        })?;
        let job = Job::moi().map(Arc::new);
        let co_job = job.as_ref().is_some_and(|j| j.gan(con.as_raw_handle() as HANDLE));
        chay_tiep(con.id());
        let pid = con.id();
        let da_dung = Arc::new(AtomicBool::new(false));
        let song = Arc::new(AtomicBool::new(true));

        // Luồng đọc stdout: từng dòng, hiểu thành sự kiện.
        let (xong_gui, xong_nhan) = channel::<()>();
        let stdout = con.stdout.take().expect("đã nối ống stdout");
        let noi = ch.noi;
        {
            let bao = bao.clone();
            let xong = xong_gui.clone();
            std::thread::Builder::new()
                .name("cli_doc".into())
                .spawn(move || {
                    let mut doc = BufReader::with_capacity(64 * 1024, stdout);
                    let mut bo_doc = BoDoc::moi(noi);
                    let mut dem = Vec::new();
                    while let Some(kq) = doc_dong_co_tran(&mut doc, &mut dem, TRAN_DONG) {
                        match kq {
                            Ok(()) => {
                                let dong = String::from_utf8_lossy(&dem);
                                for sk in bo_doc.doc(&dong) {
                                    bao(BaoPhien::SuKien(sk));
                                }
                            }
                            Err(n) => bao(BaoPhien::BoDong(n)),
                        }
                    }
                    let _ = xong.send(());
                })
                .map_err(|e| LoiAgent::Khac(e.to_string()))?;
        }
        // Luồng đọc stderr: từng dòng; giữ phần cuối để báo lỗi khi thoát.
        let loi_ra = Arc::new(Mutex::new(String::new()));
        if let Some(stderr) = con.stderr.take() {
            let giu = loi_ra.clone();
            let bao = bao.clone();
            let xong = xong_gui.clone();
            let _ = std::thread::Builder::new().name("cli_loi".into()).spawn(move || {
                let mut doc = BufReader::new(stderr);
                let mut dem = Vec::new();
                while let Some(kq) = doc_dong_co_tran(&mut doc, &mut dem, 64 * 1024) {
                    let dong = match kq {
                        Ok(()) => String::from_utf8_lossy(&dem).trim_end().to_string(),
                        Err(n) => ::loi::trf!("(an error line of {n} bytes was dropped)", "(một dòng lỗi dài {n} byte đã bỏ)"),
                    };
                    if dong.trim().is_empty() {
                        continue;
                    }
                    if let Ok(mut g) = giu.lock() {
                        g.push_str(&dong);
                        g.push('\n');
                        if g.len() > GIU_LOI {
                            let mut cat = g.len() - GIU_LOI;
                            while !g.is_char_boundary(cat) {
                                cat += 1;
                            }
                            g.drain(..cat);
                        }
                    }
                    bao(BaoPhien::LoiRa(dong));
                }
                let _ = xong.send(());
            });
        } else {
            let _ = xong_gui.send(());
        }
        drop(xong_gui);
        // Luồng ghi stdin.
        let (ghi, nhan_ghi) = channel::<String>();
        if let Some(mut stdin) = con.stdin.take() {
            let _ = std::thread::Builder::new().name("cli_ghi".into()).spawn(move || {
                for dong in nhan_ghi {
                    if stdin.write_all(dong.as_bytes()).and_then(|_| stdin.flush()).is_err() {
                        break;
                    }
                }
                // Kênh đóng: stdin đóng theo, CLI tự thoát êm.
            });
        }
        // Luồng chờ thoát: báo sau khi hai luồng đọc xong (chờ tối đa 3 giây, phòng tiến
        // trình cháu còn giữ ống).
        {
            let song = song.clone();
            let da_dung = da_dung.clone();
            let _ = std::thread::Builder::new().name("cli_cho".into()).spawn(move || {
                let ma = con.wait().ok().and_then(|t| t.code());
                song.store(false, Ordering::SeqCst);
                for _ in 0..2 {
                    if xong_nhan.recv_timeout(Duration::from_secs(3)).is_err() {
                        break;
                    }
                }
                let loi = loi_ra.lock().map(|g| g.trim().to_string()).unwrap_or_default();
                bao(BaoPhien::Thoat { ma, loi_ra: loi, da_dung: da_dung.load(Ordering::SeqCst) });
            });
        }
        Ok(Phien { pid, ghi: Some(ghi), job, da_dung, song, noi, co_job })
    }

    /// Gửi một lời nhắn của người dùng (một dòng stream-json).
    pub fn gui(&self, noi_dung: &str) -> Result<(), LoiAgent> {
        self.gui_dong(&dong_gui(self.noi, noi_dung))
    }

    /// Gửi một dòng stream-json đã dựng sẵn (ví dụ câu trả lời xin phép).
    pub fn gui_dong(&self, dong: &str) -> Result<(), LoiAgent> {
        if !self.con_song() {
            return Err(LoiAgent::DungGiuaChung(::loi::ngon_ngu::tr("the session is closed", "phiên đã đóng").into()));
        }
        let dong = format!("{dong}\n");
        match &self.ghi {
            Some(g) => g.send(dong).map_err(|_| LoiAgent::DungGiuaChung(::loi::ngon_ngu::tr("couldn't write to the CLI", "không ghi được vào CLI").into())),
            None => Err(LoiAgent::DungGiuaChung(::loi::ngon_ngu::tr("stdin is closed", "stdin đã đóng").into())),
        }
    }

    /// Tiến trình còn chạy không.
    pub fn con_song(&self) -> bool {
        self.song.load(Ordering::SeqCst)
    }

    pub fn tay_dung(&self) -> TayDung {
        TayDung { job: if self.co_job { self.job.clone() } else { None }, pid: self.pid, da_dung: self.da_dung.clone() }
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// Mã mọi tiến trình của cây CLI (tiến trình con và cháu trong Job).
    pub fn cac_pid(&self) -> Vec<u32> {
        match &self.job {
            Some(j) if self.co_job => j.cac_pid(),
            _ => vec![self.pid],
        }
    }

    /// Tổng bộ nhớ (working set, private) của cả cây tiến trình, byte.
    pub fn bo_nho(&self) -> Option<(u64, u64)> {
        let ds: Vec<(u64, u64)> = self.cac_pid().into_iter().filter_map(bo_nho_cua).collect();
        (!ds.is_empty()).then(|| ds.iter().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1)))
    }
}

impl Drop for Phien {
    fn drop(&mut self) {
        // Đóng stdin trước, rồi giết cả cây cho chắc (đánh dấu là dừng chủ ý).
        self.ghi.take();
        if self.con_song() {
            self.tay_dung().dung();
        }
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn doc_dong_co_tran_dung() {
        let du_lieu = b"ab\nxxxxxxxxxx\n\ncd".to_vec();
        let mut r = BufReader::with_capacity(3, &du_lieu[..]);
        let mut dem = Vec::new();
        assert_eq!(doc_dong_co_tran(&mut r, &mut dem, 5), Some(Ok(())));
        assert_eq!(dem, b"ab");
        assert_eq!(doc_dong_co_tran(&mut r, &mut dem, 5), Some(Err(10)));
        assert_eq!(doc_dong_co_tran(&mut r, &mut dem, 5), Some(Ok(())));
        assert!(dem.is_empty());
        assert_eq!(doc_dong_co_tran(&mut r, &mut dem, 5), Some(Ok(())));
        assert_eq!(dem, b"cd");
        assert_eq!(doc_dong_co_tran(&mut r, &mut dem, 5), None);
    }
}
