//! Auto-refresh: watches the open folder of each visible pane with
//! `ReadDirectoryChangesW` (overlapped, one background thread per folder). A burst of
//! changes (extracting, copying many files) is coalesced: wait for [`LANG_MS`] of quiet
//! before reporting, but never more than [`TOI_DA_MS`] after the first change, so the
//! list still advances gradually during a long write. Reports to the UI thread
//! by pane id; the UI re-lists silently, keeping the selection and scroll position.
//!
//! The list of folders to watch is recomputed by `dieu_khien::dong_bo` each time
//! (the visible real-folder panes); [`cap_nhat`] compares with the previous one, stops
//! threads no longer needed (moved to another folder, tab closed, split turned off) and starts new ones.
//! Tự làm mới: theo dõi thư mục đang mở của mỗi ngăn đang hiện bằng
//! `ReadDirectoryChangesW` (overlapped, một luồng nền mỗi thư mục). Một đợt
//! thay đổi dồn dập (giải nén, chép nhiều tệp) gộp lại: chờ yên [`LANG_MS`]
//! rồi mới báo, nhưng không chờ quá [`TOI_DA_MS`] kể từ thay đổi đầu, để
//! danh sách vẫn nhích dần khi một việc ghi kéo dài. Báo về luồng giao diện
//! bằng mã ngăn; giao diện liệt kê lại ngầm, giữ vùng chọn và chỗ cuộn.
//!
//! Danh sách thư mục cần theo dõi do `dieu_khien::dong_bo` tính lại mỗi lần
//! (các ngăn thư mục thật đang hiện); [`cap_nhat`] so với lần trước, dừng
//! luồng không còn cần (sang thư mục khác, đóng tab, tắt chia đôi) và mở luồng mới.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long it must stay quiet for a burst of changes to count as finished.
/// Yên bao lâu thì coi một đợt thay đổi đã xong.
pub const LANG_MS: u64 = 150;
/// Longest wait since the first change of a burst (long writes are still reported).
/// Chờ lâu nhất kể từ thay đổi đầu của một đợt (việc ghi kéo dài vẫn được báo).
pub const TOI_DA_MS: u64 = 1000;

/// Coalesces a burst of changes (pure, testable without a file system).
/// Gộp một đợt thay đổi (thuần, để thử không cần hệ thống tệp).
#[derive(Debug, Default, Clone, Copy)]
pub struct Gop {
    dau: Option<Instant>,
    cuoi: Option<Instant>,
}

impl Gop {
    /// Records a change at time `luc`.
    /// Ghi nhận một thay đổi lúc `luc`.
    pub fn co_doi(&mut self, luc: Instant) {
        if self.dau.is_none() {
            self.dau = Some(luc);
        }
        self.cuoi = Some(luc);
    }

    /// How much longer to wait before reporting; `None` when nothing is pending.
    /// Còn phải chờ bao lâu nữa mới báo; `None` khi không có gì đang chờ.
    pub fn con_cho(&self, luc: Instant) -> Option<Duration> {
        let (dau, cuoi) = (self.dau?, self.cuoi?);
        let han = (cuoi + Duration::from_millis(LANG_MS)).min(dau + Duration::from_millis(TOI_DA_MS));
        Some(han.saturating_duration_since(luc))
    }

    /// Whether it is time to report; if so, clears the burst (returns `true` once).
    /// Tới hạn báo chưa; tới rồi thì xoá đợt (trả `true` một lần).
    pub fn den_han(&mut self, luc: Instant) -> bool {
        if self.con_cho(luc) == Some(Duration::ZERO) {
            *self = Gop::default();
            true
        } else {
            false
        }
    }
}

/// Callback run when the folder of pane `ma` changes (runs on a background thread).
/// Việc gọi khi thư mục của ngăn `ma` đổi (chạy ở luồng nền).
pub type KhiDoi = Arc<dyn Fn(u64) + Send + Sync>;

struct Luong {
    duong: PathBuf,
    /// Stop event (HANDLE as a number so it can live in thread_local); the thread closes it itself.
    /// Sự kiện dừng (HANDLE dạng số để giữ được trong thread_local); luồng tự đóng nó.
    dung: usize,
}

thread_local! {
    static DANG_THEO: RefCell<HashMap<u64, Luong>> = RefCell::new(HashMap::new());
    static KHI_DOI: RefCell<Option<KhiDoi>> = const { RefCell::new(None) };
}

/// Sets the callback for changes (once at startup).
/// Đặt việc gọi khi có thay đổi (một lần lúc khởi động).
pub fn dat_khi_doi(viec: KhiDoi) {
    KHI_DOI.with(|k| *k.borrow_mut() = Some(viec));
}

/// Watches exactly the folders in `muon` (pane id, path); stops the remaining threads.
/// Theo dõi đúng các thư mục `muon` (mã ngăn, đường dẫn); dừng những luồng còn lại.
pub fn cap_nhat(muon: &[(u64, PathBuf)]) {
    let Some(khi_doi) = KHI_DOI.with(|k| k.borrow().clone()) else { return };
    DANG_THEO.with(|d| {
        let mut d = d.borrow_mut();
        d.retain(|ma, l| {
            let giu = muon.iter().any(|(m, p)| m == ma && *p == l.duong);
            if !giu {
                he_thong::dung(l.dung);
            }
            giu
        });
        for (ma, duong) in muon {
            if d.contains_key(ma) {
                continue;
            }
            if let Some(dung) = he_thong::bat_dau(*ma, duong, khi_doi.clone()) {
                d.insert(*ma, Luong { duong: duong.clone(), dung });
            }
        }
    });
}

/// Number of folders being watched (for self-test scripts).
/// Số thư mục đang theo dõi (cho kịch bản tự thử).
#[allow(dead_code)]
pub fn so_dang_theo() -> usize {
    DANG_THEO.with(|d| d.borrow().len())
}

#[cfg(windows)]
mod he_thong {
    use super::{Gop, KhiDoi};
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ACCESS_DENIED, ERROR_BAD_NET_NAME, ERROR_INVALID_HANDLE, ERROR_NETNAME_DELETED, ERROR_OPERATION_ABORTED, HANDLE,
        INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, ReadDirectoryChangesW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED, FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_ATTRIBUTES,
        FILE_NOTIFY_CHANGE_CREATION, FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE,
        FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::Threading::{CreateEventW, ResetEvent, SetEvent, WaitForMultipleObjects, INFINITE};
    use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

    /// Opens the folder and runs the watcher thread; returns the stop event.
    /// Mở thư mục và chạy luồng theo dõi; trả sự kiện dừng.
    pub fn bat_dau(ma: u64, duong: &Path, khi_doi: KhiDoi) -> Option<usize> {
        let ten: Vec<u16> = duong.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        // SAFETY: the name is NUL-terminated; handles are checked and closed by the thread below.
        // SAFETY: tên kết thúc bằng 0; các handle được kiểm và do luồng dưới đóng.
        unsafe {
            let thu_muc = CreateFileW(
                ten.as_ptr(),
                FILE_LIST_DIRECTORY,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
                std::ptr::null_mut(),
            );
            if thu_muc == INVALID_HANDLE_VALUE {
                return None;
            }
            let dung = CreateEventW(std::ptr::null(), 1, 0, std::ptr::null());
            let co_doi = CreateEventW(std::ptr::null(), 1, 0, std::ptr::null());
            if dung.is_null() || co_doi.is_null() {
                CloseHandle(thu_muc);
                if !dung.is_null() {
                    CloseHandle(dung);
                }
                if !co_doi.is_null() {
                    CloseHandle(co_doi);
                }
                return None;
            }
            let (a, b, c) = (thu_muc as usize, dung as usize, co_doi as usize);
            let tao = std::thread::Builder::new()
                .name("theo_doi".into())
                .spawn(move || chay(ma, a as HANDLE, b as HANDLE, c as HANDLE, khi_doi));
            if tao.is_err() {
                CloseHandle(thu_muc);
                CloseHandle(dung);
                CloseHandle(co_doi);
                return None;
            }
            Some(b)
        }
    }

    /// Signals the thread to stop (the thread cancels its read and closes every handle).
    /// Báo luồng dừng (luồng tự huỷ lệnh đọc và đóng mọi handle).
    pub fn dung(dung: usize) {
        // SAFETY: the handle stays alive until the thread sees it signaled.
        // SAFETY: handle còn sống tới khi luồng thấy nó được bật.
        unsafe {
            SetEvent(dung as HANDLE);
        }
    }

    fn chay(ma: u64, thu_muc: HANDLE, dung: HANDLE, co_doi: HANDLE, khi_doi: KhiDoi) {
        // Buffer DWORD-aligned as the function requires; its contents need not be read (every change
        // leads to a re-list), and a buffer overflow also just means "something changed".
        // Bộ đệm căn theo DWORD như hàm yêu cầu; nội dung không cần đọc (mọi thay đổi
        // đều dẫn tới liệt kê lại), tràn bộ đệm cũng chỉ là "có thay đổi".
        let mut dem = vec![0u32; 4096];
        let loc = FILE_NOTIFY_CHANGE_FILE_NAME
            | FILE_NOTIFY_CHANGE_DIR_NAME
            | FILE_NOTIFY_CHANGE_ATTRIBUTES
            | FILE_NOTIFY_CHANGE_SIZE
            | FILE_NOTIFY_CHANGE_LAST_WRITE
            | FILE_NOTIFY_CHANGE_CREATION;
        let mut gop = Gop::default();
        // SAFETY: the OVERLAPPED and buffer live until the read completes or is cancelled and waited on.
        // SAFETY: OVERLAPPED và bộ đệm sống tới khi lệnh đọc xong hoặc đã huỷ và chờ xong.
        unsafe {
            let mut ov: OVERLAPPED = std::mem::zeroed();
            let mut dang_doc = false;
            loop {
                if !dang_doc {
                    ov = std::mem::zeroed();
                    ov.hEvent = co_doi;
                    ResetEvent(co_doi);
                    let ok = ReadDirectoryChangesW(
                        thu_muc,
                        dem.as_mut_ptr().cast(),
                        (dem.len() * 4) as u32,
                        0,
                        loc,
                        std::ptr::null_mut(),
                        &mut ov,
                        None,
                    );
                    if ok == 0 {
                        // The folder is gone (deleted, drive removed): report one last time and stop.
                        // Thư mục đã mất (bị xoá, ổ rút ra): báo lần cuối rồi thôi.
                        khi_doi(ma);
                        break;
                    }
                    dang_doc = true;
                }
                let cho = gop.con_cho(Instant::now()).map_or(INFINITE, |d| {
                    if d.is_zero() { 0 } else { d.as_millis().max(1).min(u32::MAX as u128 - 1) as u32 }
                });
                let cac = [co_doi, dung];
                let kq = WaitForMultipleObjects(2, cac.as_ptr(), 0, cho);
                if kq == WAIT_OBJECT_0 {
                    let mut so: u32 = 0;
                    let ok = GetOverlappedResult(thu_muc, &ov, &mut so, 0);
                    dang_doc = false;
                    if ok == 0 {
                        let err = GetLastError();
                        if matches!(
                            err,
                            ERROR_OPERATION_ABORTED | ERROR_ACCESS_DENIED | ERROR_INVALID_HANDLE | ERROR_NETNAME_DELETED | ERROR_BAD_NET_NAME
                        ) {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                        continue;
                    }
                    gop.co_doi(Instant::now());
                } else if kq == WAIT_OBJECT_0 + 1 {
                    break;
                } else if kq == WAIT_TIMEOUT {
                    if gop.den_han(Instant::now()) {
                        khi_doi(ma);
                    }
                } else {
                    break;
                }
            }
            if dang_doc {
                CancelIoEx(thu_muc, &ov);
                let mut so: u32 = 0;
                GetOverlappedResult(thu_muc, &ov, &mut so, 1);
            }
            CloseHandle(thu_muc);
            CloseHandle(co_doi);
            CloseHandle(dung);
        }
    }
}

#[cfg(not(windows))]
mod he_thong {
    use super::KhiDoi;
    use std::path::Path;
    pub fn bat_dau(_: u64, _: &Path, _: KhiDoi) -> Option<usize> {
        None
    }
    pub fn dung(_: usize) {}
}

/// Whether the path can be watched (a real folder that exists on disk).
/// Đường dẫn có theo dõi được không (thư mục thật, có trên đĩa).
pub fn theo_duoc(duong: &Path) -> bool {
    !duong.as_os_str().is_empty() && duong.is_dir()
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn gop_dot_thay_doi() {
        let t0 = Instant::now();
        let ms = |n: u64| t0 + Duration::from_millis(n);
        let mut g = Gop::default();
        assert_eq!(g.con_cho(t0), None);
        assert!(!g.den_han(ms(5000)));
        // One change: report after 150 ms of quiet.
        // Một thay đổi: báo sau 150 ms yên.
        g.co_doi(t0);
        assert_eq!(g.con_cho(t0), Some(Duration::from_millis(LANG_MS)));
        assert!(!g.den_han(ms(100)));
        assert!(g.den_han(ms(150)));
        assert_eq!(g.con_cho(ms(150)), None);
        // A burst every 100 ms: no report midway, but not more than 1 second.
        // Đợt dồn dập mỗi 100 ms: không báo giữa chừng, nhưng không quá 1 giây.
        let mut g = Gop::default();
        let mut bao = Vec::new();
        for n in (0..1500).step_by(100) {
            if g.den_han(ms(n)) {
                bao.push(n);
            }
            g.co_doi(ms(n));
        }
        assert_eq!(bao, vec![1000]);
        // Last change at 1400: report at 1550.
        // Thay đổi cuối lúc 1400: báo lúc 1550.
        assert!(!g.den_han(ms(1500)));
        assert!(g.den_han(ms(1550)));
    }

    #[test]
    fn theo_doi_thu_muc_that() {
        use std::sync::mpsc;
        let goc = std::env::temp_dir().join(format!("qlt_theo_doi_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&goc);
        std::fs::create_dir_all(&goc).unwrap();
        let (gui, nhan) = mpsc::channel::<u64>();
        let gui = std::sync::Mutex::new(gui);
        let khi_doi: KhiDoi = Arc::new(move |ma| {
            let _ = gui.lock().unwrap().send(ma);
        });
        let dung = he_thong::bat_dau(7, &goc, khi_doi).expect("mở được thư mục");
        std::thread::sleep(Duration::from_millis(50));
        for i in 0..5 {
            std::fs::write(goc.join(format!("tep_{i}.txt")), b"x").unwrap();
        }
        // Five files in a row coalesce into one report.
        // Năm tệp liền nhau gộp thành một lần báo.
        assert_eq!(nhan.recv_timeout(Duration::from_secs(3)), Ok(7));
        assert!(nhan.recv_timeout(Duration::from_millis(400)).is_err());
        he_thong::dung(dung);
        std::thread::sleep(Duration::from_millis(50));
        std::fs::write(goc.join("sau_khi_dung.txt"), b"x").unwrap();
        assert!(nhan.recv_timeout(Duration::from_millis(400)).is_err());
        let _ = std::fs::remove_dir_all(&goc);
    }
}
