//! Hands copy / move / delete jobs to the separate job window (src/cua_so_viec.rs), a second
//! process of the same program, so closing the app never stops a job.
//!
//! The two sides talk through small files in `<data>\viec`, one job = one id:
//! - `<id>.viec`: the job, written by the app (as `.tam`, then renamed: never read half written);
//!   the job window renames it to `.dang` when it takes it;
//! - `<id>.tt`: progress, rewritten a few times per second while the job runs;
//! - `<id>.xong`: the result, with the undo log;
//! - `<id>.huy`, `<id>.tam_dung`, `<id>.hien`: empty files, the app's requests (cancel, pause or
//!   resume, bring the window up).
//!
//! Whether a job window is running is told by a named mutex. The app writes the job BEFORE looking
//! at the mutex, the job window releases the mutex BEFORE its last look at the folder: a job is
//! always seen by one side.
//! Giao việc chép / chuyển / xoá cho cửa sổ việc tách rời (src/cua_so_viec.rs), một tiến trình thứ
//! hai của cùng chương trình, nên đóng ứng dụng không bao giờ làm dừng việc.
//!
//! Hai bên nói chuyện qua các tệp nhỏ trong `<dữ liệu>\viec`, mỗi việc một mã:
//! - `<mã>.viec`: việc, do ứng dụng ghi (ghi vào `.tam` rồi đổi tên: không bao giờ đọc phải tệp
//!   dở); cửa sổ việc nhận thì đổi thành `.dang`;
//! - `<mã>.tt`: tiến độ, ghi lại vài lần mỗi giây khi việc đang chạy;
//! - `<mã>.xong`: kết quả, kèm nhật ký để hoàn tác;
//! - `<mã>.huy`, `<mã>.tam_dung`, `<mã>.hien`: tệp rỗng, lời nhờ của ứng dụng (huỷ, tạm dừng hay
//!   tiếp tục, đưa cửa sổ lên).
//!
//! Có cửa sổ việc đang chạy hay không thì xem một mutex có tên. Ứng dụng ghi việc TRƯỚC rồi mới xem
//! mutex, cửa sổ việc nhả mutex TRƯỚC rồi mới nhìn thư mục lần cuối: việc nào cũng có bên thấy.

use crate::{du_lieu, mot_cua_so};
use quy_tac::ap_dung::goi_viec;
use quy_tac::{HanhDong, KeHoach, NhatKy};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows_sys::Win32::System::Threading::{CreateMutexW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};

const DAU: &str = "QLTV1";
const DAU_XONG: &str = "QLTX1";
const NGAN: &str = "\n---\n";

/// A job handed over. / Một việc được giao.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoiViec {
    pub mo_ta: String,
    pub cau_xong: String,
    pub thu_muc: PathBuf,
    pub ke_hoach: KeHoach,
}

/// What came out of it. / Kết quả của việc đó.
#[derive(Debug, Clone, Default)]
pub struct KetQuaViec {
    pub nhat_ky: NhatKy,
    /// (step number, message) of the step that stopped the job.
    /// (số bước, câu báo) của bước làm dừng việc.
    pub loi: Option<(usize, String)>,
    pub so_bo_qua: usize,
    /// Saved undo log. / Nhật ký hoàn tác đã lưu.
    pub tep_nhat_ky: Option<PathBuf>,
}

/// Progress as last written. / Tiến độ ghi gần nhất.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TinhTrang {
    /// Process of the job window. / Tiến trình của cửa sổ việc.
    pub pid: u32,
    pub cho: bool,
    pub tam_dung: bool,
    pub byte: (u64, u64),
    pub muc: (u64, u64),
}

fn mot_dong(s: &str) -> String {
    s.replace(['\t', '\r', '\n'], " ")
}

impl GoiViec {
    /// `None`: this plan cannot be handed over exactly. / `None`: kế hoạch này không giao đúng được.
    pub fn ghi(&self) -> Option<String> {
        let thu_muc = self.thu_muc.to_str()?;
        Some(format!("{DAU}\n{}\n{}\n{}{NGAN}{}", mot_dong(&self.mo_ta), mot_dong(&self.cau_xong), mot_dong(thu_muc), goi_viec::ghi(&self.ke_hoach)?))
    }

    pub fn doc(s: &str) -> Option<GoiViec> {
        let (dau, than) = s.split_once(NGAN)?;
        let mut d = dau.split('\n');
        if d.next()? != DAU {
            return None;
        }
        let (mo_ta, cau_xong, thu_muc) = (d.next()?.to_string(), d.next()?.to_string(), PathBuf::from(d.next()?));
        Some(GoiViec { mo_ta, cau_xong, thu_muc, ke_hoach: goi_viec::doc(than)? })
    }
}

impl KetQuaViec {
    pub fn ghi(&self) -> String {
        let (buoc, loi) = self.loi.as_ref().map(|(i, l)| (i.to_string(), mot_dong(l))).unwrap_or_default();
        let tep = self.tep_nhat_ky.as_ref().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
        format!("{DAU_XONG}\n{}\n{buoc}\n{loi}\n{}\n{tep}{NGAN}{}", u8::from(self.nhat_ky.da_huy), self.so_bo_qua, self.nhat_ky.ghi_van_ban())
    }

    pub fn doc(s: &str) -> Option<KetQuaViec> {
        let (dau, than) = s.split_once(NGAN)?;
        let mut d = dau.split('\n');
        if d.next()? != DAU_XONG {
            return None;
        }
        let da_huy = d.next()? == "1";
        let (buoc, loi) = (d.next()?, d.next()?);
        let so_bo_qua = d.next()?.parse().ok()?;
        let tep = d.next()?;
        let mut nhat_ky = NhatKy::doc_van_ban(than)?;
        nhat_ky.da_huy = da_huy;
        Some(KetQuaViec {
            nhat_ky,
            loi: buoc.parse().ok().map(|i| (i, loi.to_string())),
            so_bo_qua,
            tep_nhat_ky: (!tep.is_empty()).then(|| PathBuf::from(tep)),
        })
    }
}

impl TinhTrang {
    pub fn ghi(&self) -> String {
        format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\n", self.pid, u8::from(self.cho), u8::from(self.tam_dung), self.byte.0, self.byte.1, self.muc.0, self.muc.1)
    }

    /// `None` when the file was caught half written. / `None` khi gặp lúc tệp đang ghi dở.
    pub fn doc(s: &str) -> Option<TinhTrang> {
        let so: Vec<u64> = s.strip_suffix('\n')?.split('\t').map(|c| c.parse().ok()).collect::<Option<_>>()?;
        let [pid, cho, tam_dung, a, b, c, d] = so[..] else { return None };
        Some(TinhTrang { pid: pid as u32, cho: cho == 1, tam_dung: tam_dung == 1, byte: (a, b), muc: (c, d) })
    }
}

/// Folder of the job files. / Thư mục các tệp việc.
pub fn thu_muc() -> Option<PathBuf> {
    du_lieu::duong("viec")
}

/// Whether this run may hand jobs over: needs a data folder, and automated runs only with a test
/// session name (the other tests keep everything in one process).
/// Lần chạy này có được giao việc không: phải có thư mục dữ liệu, và chế độ tự chạy chỉ khi có tên
/// phiên thử (các bài thử khác giữ mọi việc trong một tiến trình).
pub fn dung_duoc() -> bool {
    let ch = mot_cua_so::cau_hinh();
    (!ch.tu_dong || ch.ten_phien.is_some()) && du_lieu::thu_muc().is_some()
}

/// Copy, move or delete steps only make sense there; everything else is quick and stays here.
/// Chỉ việc có chép, chuyển, xoá mới giao; việc khác làm nhanh, ở lại đây.
pub fn la_viec_tep(kh: &KeHoach) -> bool {
    kh.buoc.iter().any(|b| matches!(b.hanh_dong, HanhDong::Chep { .. } | HanhDong::Chuyen { .. } | HanhDong::VaoThungRac { .. } | HanhDong::XoaVinhVien { .. }))
}

/// Above this a job goes to the job window; below it is done before a window could even show.
/// Quá mức này thì giao cho cửa sổ việc; dưới mức thì xong trước khi cửa sổ kịp hiện.
const BYTE_NHO: u64 = 48 << 20;
const TEP_NHO: u64 = 200;

/// Whether the job is big enough for the job window. Stops counting at the limit, so it is quick
/// even on a huge folder. Drives other than fixed disks (USB sticks, cards, network) are slow:
/// their limit is 16 times smaller.
/// Việc có đủ lớn để giao không. Đếm tới mức là dừng, nên nhanh cả với thư mục khổng lồ. Ổ không
/// phải ổ cố định (USB, thẻ nhớ, mạng) thì chậm: mức nhỏ hơn 16 lần.
pub fn nang(kh: &KeHoach) -> bool {
    let mut byte = 0u64;
    let mut tep = 0u64;
    for b in &kh.buoc {
        let (b_, t_) = match &b.hanh_dong {
            HanhDong::Chep { tu, den } => dem_gioi_han(tu, he_so(tu).max(he_so(den))),
            HanhDong::Chuyen { tu, den } if !quy_tac::ap_dung::cung_o(tu, den) => dem_gioi_han(tu, he_so(tu).max(he_so(den))),
            HanhDong::XoaVinhVien { duong } => (0, dem_gioi_han(duong, he_so(duong)).1),
            // One call to Windows per item, whatever its size. / Mỗi mục một lời gọi Windows, lớn nhỏ như nhau.
            HanhDong::VaoThungRac { .. } => (0, TEP_NHO / 20),
            _ => (0, 0),
        };
        byte += b_;
        tep += t_;
        if byte > BYTE_NHO || tep > TEP_NHO {
            return true;
        }
    }
    false
}

fn he_so(p: &Path) -> u64 {
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    const DRIVE_FIXED: u32 = 3;
    let Some(o) = p.to_str().filter(|s| s.as_bytes().get(1) == Some(&b':')).map(|s| s[..2].to_string()) else { return 16 };
    let goc: Vec<u16> = format!("{o}\\").encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: the string ends with 0. / SAFETY: chuỗi kết thúc bằng 0.
    if unsafe { GetDriveTypeW(goc.as_ptr()) } == DRIVE_FIXED { 1 } else { 16 }
}

fn dem_gioi_han(p: &Path, he_so: u64) -> (u64, u64) {
    let mut cho = vec![p.to_path_buf()];
    let (mut byte, mut tep) = (0u64, 0u64);
    while let Some(p) = cho.pop() {
        let Ok(md) = std::fs::symlink_metadata(&p) else { continue };
        tep += he_so;
        if md.is_dir() {
            cho.extend(std::fs::read_dir(&p).into_iter().flatten().flatten().map(|m| m.path()));
        } else {
            byte += md.len() * he_so;
        }
        if byte > BYTE_NHO || tep > TEP_NHO {
            break;
        }
    }
    (byte, tep)
}

fn rong(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn ten_mutex() -> Vec<u16> {
    rong(&mot_cua_so::TenPhien::tu(mot_cua_so::cau_hinh().ten_phien.as_deref()).mutex_viec())
}

/// A job window is running. / Đang có cửa sổ việc chạy.
pub fn dang_mo() -> bool {
    let ten = ten_mutex();
    // SAFETY: the string ends with 0; the handle is closed right away.
    // SAFETY: chuỗi kết thúc bằng 0; tay nắm đóng ngay.
    unsafe {
        let h = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, ten.as_ptr());
        if h.is_null() {
            return false;
        }
        CloseHandle(h);
    }
    true
}

/// Held while this process is the job window. / Giữ khi tiến trình này là cửa sổ việc.
pub struct GiuViec(HANDLE);

impl GiuViec {
    /// `None`: another job window is already running. / `None`: đã có cửa sổ việc khác chạy.
    pub fn moi() -> Option<GiuViec> {
        let ten = ten_mutex();
        // SAFETY: the string ends with 0. / SAFETY: chuỗi kết thúc bằng 0.
        let (h, loi) = unsafe { (CreateMutexW(std::ptr::null(), 0, ten.as_ptr()), GetLastError()) };
        if h.is_null() {
            return None;
        }
        let giu = GiuViec(h);
        (loi != ERROR_ALREADY_EXISTS).then_some(giu)
    }
}

impl Drop for GiuViec {
    fn drop(&mut self) {
        // SAFETY: handle opened in `moi`. / SAFETY: tay nắm mở trong `moi`.
        unsafe { CloseHandle(self.0) };
    }
}

/// Writes a file so that nobody ever reads it half written.
/// Ghi tệp sao cho không ai đọc phải bản dở.
pub fn ghi_tron(tep: &Path, chu: &str) -> std::io::Result<()> {
    let tam = tep.with_extension("tam");
    std::fs::write(&tam, chu)?;
    std::fs::rename(&tam, tep)
}

/// What the app needs to start the job window (read on the UI thread, used on any thread).
/// Những gì cần để mở cửa sổ việc (đọc ở luồng giao diện, dùng ở luồng nào cũng được).
#[derive(Clone)]
pub struct CachGui {
    thu_muc: PathBuf,
    ten_mutex: Vec<u16>,
    tham_so: Vec<std::ffi::OsString>,
}

pub fn cach_gui() -> Option<CachGui> {
    let ch = mot_cua_so::cau_hinh();
    let mut tham_so: Vec<std::ffi::OsString> = vec!["--cua-so-viec".into()];
    if let Some(d) = &ch.du_lieu {
        tham_so.extend(["--du-lieu".into(), d.into()]);
    }
    if let Some(t) = &ch.ten_phien {
        tham_so.extend(["--ten-phien".into(), t.into()]);
    }
    if ch.tu_dong {
        tham_so.push("--ngam".into());
        // Tests: where the job window saves its pictures. / Bài thử: nơi cửa sổ việc lưu ảnh chụp.
        if let Some(t) = std::env::var_os("QLT_THU_CHUP_VIEC") {
            tham_so.extend(["--tu-chup".into(), t]);
        }
    }
    Some(CachGui { thu_muc: thu_muc()?, ten_mutex: ten_mutex(), tham_so })
}

/// Hands the job over and makes sure a job window is running. Returns the job's id.
/// Giao việc và bảo đảm có cửa sổ việc đang chạy. Trả mã của việc.
pub fn gui(cach: &CachGui, goi: &GoiViec) -> Result<String, String> {
    static SO: AtomicU32 = AtomicU32::new(0);
    let chu = goi.ghi().ok_or("plan")?;
    let ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let ma = format!("{ms:015}-{}-{}", std::process::id(), SO.fetch_add(1, Ordering::Relaxed));
    std::fs::create_dir_all(&cach.thu_muc).map_err(|e| e.to_string())?;
    let tep = cach.thu_muc.join(format!("{ma}.viec"));
    ghi_tron(&tep, &chu).map_err(|e| e.to_string())?;
    // SAFETY: the string ends with 0; the handle is closed right away.
    // SAFETY: chuỗi kết thúc bằng 0; tay nắm đóng ngay.
    let co = unsafe {
        let h = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, cach.ten_mutex.as_ptr());
        if !h.is_null() {
            CloseHandle(h);
        }
        !h.is_null()
    };
    if co {
        return Ok(ma);
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string());
    let mo = exe.and_then(|exe| {
        use std::process::{Command, Stdio};
        let thu_muc = exe.parent().map(Path::to_path_buf).unwrap_or_default();
        Command::new(exe).args(&cach.tham_so).current_dir(thu_muc).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())
    });
    match mo {
        Ok(_) => Ok(ma),
        // Taking the job back works only if nobody took it meanwhile; if someone did, it is running.
        // Rút việc về chỉ được khi chưa ai nhận; đã có bên nhận thì việc đang chạy rồi.
        Err(e) => match std::fs::remove_file(&tep) {
            Ok(()) => Err(e),
            Err(_) => Ok(ma),
        },
    }
}

/// A request to the job window: "huy", "tam_dung", "hien".
/// Lời nhờ gửi cửa sổ việc: "huy", "tam_dung", "hien".
pub fn nho(ma: &str, viec: &str) {
    if let Some(tm) = thu_muc() {
        let _ = std::fs::write(tm.join(format!("{ma}.{viec}")), b"");
    }
}

pub fn doc_tinh_trang(ma: &str) -> Option<TinhTrang> {
    TinhTrang::doc(&std::fs::read_to_string(thu_muc()?.join(format!("{ma}.tt"))).ok()?)
}

/// Takes the result (and removes its file). / Lấy kết quả (và xoá tệp của nó).
pub fn lay_ket_qua(ma: &str) -> Option<KetQuaViec> {
    let tep = thu_muc()?.join(format!("{ma}.xong"));
    let kq = KetQuaViec::doc(&std::fs::read_to_string(&tep).ok()?);
    let _ = std::fs::remove_file(&tep);
    Some(kq.unwrap_or_else(|| KetQuaViec { loi: Some((0, loi::ngon_ngu::tr("the result couldn't be read", "không đọc được kết quả").into())), ..Default::default() }))
}

/// Job files in the folder with this extension, oldest first: (id, path).
/// Các tệp việc có đuôi này, cũ trước: (mã, đường dẫn).
pub fn cac_tep(duoi: &str) -> Vec<(String, PathBuf)> {
    let Some(tm) = thu_muc() else { return Vec::new() };
    let mut ds: Vec<(String, PathBuf)> = std::fs::read_dir(tm)
        .into_iter()
        .flatten()
        .flatten()
        .map(|m| m.path())
        .filter(|p| p.extension().is_some_and(|d| d == duoi))
        .filter_map(|p| Some((p.file_stem()?.to_str()?.to_string(), p)))
        .collect();
    ds.sort();
    ds
}

/// App start: jobs still running from an app that was closed (to show them again), and the names of
/// the jobs cut short by a crash or a power loss (their files are cleaned up).
/// Lúc mở ứng dụng: các việc còn chạy của lần mở trước (để hiện lại), và tên các việc bị đứt ngang
/// vì treo máy hay mất điện (dọn tệp của chúng).
pub fn xem_lai() -> (Vec<(String, GoiViec)>, Vec<String>) {
    let doc = |p: &Path| GoiViec::doc(&std::fs::read_to_string(p).ok()?);
    if dang_mo() {
        // Only jobs whose sender is gone; the other windows of the app follow their own.
        // Chỉ các việc mà bên gửi đã đóng; cửa sổ khác của ứng dụng tự theo việc của nó.
        let ds = cac_tep("dang").into_iter().chain(cac_tep("viec")).filter(|(ma, _)| !ben_gui_con_song(ma));
        return (ds.filter_map(|(ma, p)| Some((ma, doc(&p)?))).collect(), Vec::new());
    }
    let mut dut = Vec::new();
    for (ma, p) in cac_tep("dang") {
        if ben_gui_con_song(&ma) {
            continue;
        }
        if let Some(g) = doc(&p) {
            dut.push(g.mo_ta);
        }
        don(&ma);
    }
    for (ma, _) in cac_tep("xong") {
        if !ben_gui_con_song(&ma) {
            don(&ma);
        }
    }
    (Vec::new(), dut)
}

/// The process that sent this job is still running. / Tiến trình gửi việc này còn chạy.
pub fn ben_gui_con_song(ma: &str) -> bool {
    use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
    let Some(pid) = ma.split('-').nth(1).and_then(|p| p.parse::<u32>().ok()) else { return false };
    // SAFETY: only opens the process to see whether it has ended; closed right away.
    // SAFETY: chỉ mở tiến trình để xem đã kết thúc chưa; đóng ngay.
    unsafe {
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if h.is_null() {
            return false;
        }
        let con = WaitForSingleObject(h, 0) != 0;
        CloseHandle(h);
        con
    }
}

/// Removes every file of a job. / Xoá mọi tệp của một việc.
pub fn don(ma: &str) {
    let Some(tm) = thu_muc() else { return };
    for duoi in ["viec", "dang", "tt", "xong", "huy", "tam_dung", "hien", "tam"] {
        let _ = std::fs::remove_file(tm.join(format!("{ma}.{duoi}")));
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;
    use quy_tac::{Buoc, LoaiViec, ViecDaLam};

    #[test]
    fn goi_viec_ket_qua_tinh_trang_doc_lai_dung() {
        let mut ke_hoach = KeHoach::moi(LoaiViec::ThaoTacTep);
        ke_hoach.buoc.push(Buoc::moi(HanhDong::Chep { tu: r"D:\Phim\Tập 1.mkv".into(), den: r"F:\Tập 1.mkv".into() }, "", false));
        let g = GoiViec { mo_ta: "Chép «Tập 1.mkv»\nvào «F:»".into(), cau_xong: "Đã chép.".into(), thu_muc: r"F:\".into(), ke_hoach };
        let lai = GoiViec::doc(&g.ghi().unwrap()).unwrap();
        assert_eq!((lai.mo_ta.as_str(), &lai.thu_muc, &lai.ke_hoach), ("Chép «Tập 1.mkv» vào «F:»", &g.thu_muc, &g.ke_hoach));
        assert!(GoiViec::doc("QLTV0\na\nb\nc\n---\n").is_none());

        let nhat_ky = NhatKy { da_lam: vec![ViecDaLam::Chep { tu: r"D:\a".into(), den: r"F:\a".into() }], loi: None, so_buoc: 2, da_huy: true };
        let k = KetQuaViec { nhat_ky, loi: Some((1, "hỏng\nở đây".into())), so_bo_qua: 3, tep_nhat_ky: Some(r"C:\x.nhat_ky".into()) };
        let lai = KetQuaViec::doc(&k.ghi()).unwrap();
        assert_eq!((lai.nhat_ky, lai.loi, lai.so_bo_qua, lai.tep_nhat_ky), (k.nhat_ky, Some((1, "hỏng ở đây".into())), 3, k.tep_nhat_ky));
        assert!(KetQuaViec::doc(&KetQuaViec::default().ghi()).unwrap().loi.is_none());

        let t = TinhTrang { pid: 7, cho: false, tam_dung: true, byte: (5, 10), muc: (1, 2) };
        assert_eq!(TinhTrang::doc(&t.ghi()), Some(t));
        // Caught half written. / Gặp lúc đang ghi dở.
        assert_eq!(TinhTrang::doc("7\t0\t1\t5"), None);
        assert_eq!(TinhTrang::doc("7\t0\t1\t5\t10\t1\t"), None);
    }

    #[test]
    fn viec_nho_lam_ngay_viec_lon_giao_di() {
        let tam = std::env::temp_dir().join(format!("qlt_nang_{}", std::process::id()));
        std::fs::create_dir_all(tam.join("nhieu")).unwrap();
        std::fs::write(tam.join("nho.txt"), b"a").unwrap();
        let f = std::fs::File::create(tam.join("lon.bin")).unwrap();
        f.set_len(BYTE_NHO + 1).unwrap();
        for i in 0..=TEP_NHO {
            std::fs::write(tam.join("nhieu").join(format!("{i}")), b"").unwrap();
        }
        let kh = |hd: Vec<HanhDong>| {
            let mut kh = KeHoach::moi(LoaiViec::ThaoTacTep);
            kh.buoc = hd.into_iter().map(|h| Buoc::moi(h, "", false)).collect();
            kh
        };
        let chep = |t: &str| HanhDong::Chep { tu: tam.join(t), den: tam.join("dich") };
        assert!(!nang(&kh(vec![chep("nho.txt")])));
        assert!(nang(&kh(vec![chep("lon.bin")])));
        assert!(nang(&kh(vec![chep("nhieu")])));
        assert!(nang(&kh(vec![HanhDong::XoaVinhVien { duong: tam.join("nhieu") }])));
        assert!(!nang(&kh(vec![HanhDong::XoaVinhVien { duong: tam.join("lon.bin") }])));
        // Same drive: only a rename. / Cùng ổ: chỉ là đổi tên.
        assert!(!nang(&kh(vec![HanhDong::Chuyen { tu: tam.join("lon.bin"), den: tam.join("dich") }])));
        let rac = |n: usize| kh((0..n).map(|_| HanhDong::VaoThungRac { duong: tam.join("nho.txt") }).collect());
        assert!(!nang(&rac(3)) && nang(&rac(40)));
        std::fs::remove_dir_all(&tam).unwrap();
    }
}
