//! Orchestrates the background indexing process: startup (load / catch up / read MFT),
//! following the journal, saving, answering over the pipe, clean shutdown on logoff or power-off.
//! Điều phối tiến trình chỉ mục nền: khởi động (nạp / bắt kịp / đọc MFT),
//! theo nhật ký, lưu, trả lời qua ống, dừng gọn khi đăng xuất hay tắt máy.
//!
//! Each startup writes measurement lines to `nhat_ky.txt`:
//! BAT_DAU (process creation time, time of main's first line, minutes since boot),
//! ONG, TRANG_THAI_LUU (MiB of journal elapsed, open / read / build of the index file), CACH
//! (bat_kip or doc_mft and the reason, record re-reads by error kind), SAN_SANG,
//! KHOI_DONG (every startup step: start time and duration, in ms since
//! process creation). While running: TIM (each search: process-side time,
//! result count; no search string), LUU, THEO_DOI, SO_KHOP, DUNG.
//! Mỗi lần khởi động ghi các dòng đo vào `nhat_ky.txt`:
//! BAT_DAU (giờ tạo tiến trình, giờ dòng đầu của main, phút từ lúc bật máy),
//! ONG, TRANG_THAI_LUU (MiB nhật ký trôi, mở / đọc / dựng tệp chỉ mục), CACH
//! (bat_kip hoặc doc_mft và lý do, đọc lại bản ghi theo loại lỗi), SAN_SANG,
//! KHOI_DONG (mọi bước khởi động: lúc bắt đầu và thời gian, tính bằng ms từ
//! lúc tạo tiến trình). Khi chạy: TIM (mỗi lần tìm: thời gian phía tiến
//! trình, số kết quả; không có chuỗi tìm), LUU, THEO_DOI, SO_KHOP, DUNG.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::time::{Duration, Instant};

use tim::ong_chi_muc::giao_thuc::{self, Ma, YeuCau};

use crate::bang::{bam, Bang, IDX};
use crate::ghi_log::NhatKyChay;
use crate::luu::{self, Moc};
use crate::mft;
use crate::nhat_ky::{self, ApDung, Jd, NguonFsctl, ThongKeLamMoi};
use crate::ong::{self, DemOng, XuLy};
use crate::so_khop::{self, KetQuaSoKhop};
use crate::win::*;

const MIB: f64 = 1048576.0;
/// After idling this long, prefetch memory when a client connects.
/// Nghỉ quá lâu chừng này thì nạp trước bộ nhớ khi có khách kết nối.
const NGHI_NAP_TRUOC: Duration = Duration::from_secs(60);

/// Configuration of one run.
/// Cấu hình một lần chạy.
#[derive(Clone, Debug)]
pub struct CauHinhChay {
    /// Drive to index, e.g. "C:".
    /// Ổ cần lập chỉ mục, ví dụ "C:".
    pub o: String,
    /// Directory holding the index, checkpoint and run log.
    /// Thư mục giữ chỉ mục, mốc và nhật ký chạy.
    pub thu_muc: PathBuf,
    /// Pipe name suffix (only used for test runs).
    /// Hậu tố tên ống (chỉ dùng khi chạy thử).
    pub hau_to_ong: Option<String>,
    /// Whether to save the table to disk (test runs on another drive: real file names are not saved).
    /// Có lưu bảng xuống đĩa không (chạy thử trên ổ khác: không lưu tên tệp thật).
    pub luu_bang: bool,
    /// Prefetch memory (PrefetchVirtualMemory) when a client connects after idling.
    /// Nạp trước bộ nhớ (PrefetchVirtualMemory) khi khách kết nối sau lúc nghỉ.
    pub nap_truoc: bool,
    /// FILETIME taken at the first line of `main` (0 if absent).
    /// FILETIME lấy ở dòng đầu của `main` (0 nếu không có).
    pub luc_main_ft: u64,
    pub chu_ky_theo_doi: Duration,
    pub chu_ky_moc: Duration,
    pub chu_ky_luu: Duration,
}

impl CauHinhChay {
    pub fn mac_dinh(o: &str, thu_muc: PathBuf) -> CauHinhChay {
        CauHinhChay {
            o: o.to_string(),
            thu_muc,
            hau_to_ong: None,
            luu_bang: true,
            nap_truoc: true,
            luc_main_ft: 0,
            chu_ky_theo_doi: Duration::from_millis(500),
            chu_ky_moc: Duration::from_secs(30),
            // Drive C: table is 100+ MiB: save rarely to spare the SSD; journal position checkpoint every 30 seconds.
            // Bảng C: cỡ 100+ MiB: lưu định kỳ thưa để đỡ ghi SSD; mốc vị trí ghi 30 giây một lần.
            chu_ky_luu: Duration::from_secs(30 * 60),
        }
    }

    fn chu(&self) -> char {
        self.o.chars().next().unwrap_or('X')
    }

    pub fn tep_bang(&self) -> PathBuf {
        self.thu_muc.join(format!("chi_muc_{}.bin", self.chu()))
    }

    pub fn tep_moc(&self) -> PathBuf {
        self.thu_muc.join(format!("moc_{}.txt", self.chu()))
    }
}

/// Startup timestamps (FILETIME UTC).
/// Các mốc khởi động (FILETIME UTC).
#[derive(Default)]
pub struct MocKhoiDong {
    pub tao: u64,
    pub main: u64,
    /// (step name, start time, end time)
    /// (tên bước, lúc bắt đầu, lúc xong)
    pub buoc: Vec<(&'static str, u64, u64)>,
}

impl MocKhoiDong {
    /// One "key=value" line: ms since process creation.
    /// Một dòng "khoá=giá trị": ms tính từ lúc tạo tiến trình.
    pub fn van_ban(&self) -> String {
        let ms = |ft: u64| (ft as i64 - self.tao as i64) as f64 / 1e4;
        let mut s = format!("tao_tien_trinh={} dau_main={} dau_main_ms={:.1}", gio_cua_ft(self.tao), gio_cua_ft(self.main), if self.main == 0 { -1.0 } else { ms(self.main) });
        for (ten, bd, kt) in &self.buoc {
            s.push_str(&format!(" {ten}_bd_ms={:.1} {ten}_ms={:.1}", ms(*bd), (*kt as i64 - *bd as i64) as f64 / 1e4));
        }
        s
    }
}

/// Search counters (no search strings).
/// Số đếm các lần tìm (không có chuỗi tìm).
#[derive(Default)]
struct DemTim {
    lan: u64,
    cuoi: Option<Instant>,
    nap_truoc_cuoi: Option<Instant>,
    /// TIM lines waiting for the watcher thread to write (no file writes while answering).
    /// Dòng TIM chờ luồng theo dõi ghi (không ghi tệp trong lúc trả lời).
    cho_ghi: Vec<String>,
}

/// State shared between threads.
/// Trạng thái dùng chung giữa các luồng.
pub struct Chung {
    pub ch: CauHinhChay,
    pub log: NhatKyChay,
    pub bang: RwLock<Bang>,
    pub dung: Arc<AtomicBool>,
    pub san_sang: AtomicBool,
    pub da_dung: AtomicBool,
    pub cach: Mutex<String>,
    pub bat_dau: Instant,
    pub dem_ong: Arc<DemOng>,
    pub so_ban_ghi_nk: AtomicU64,
    pub luu_cuoi: Mutex<(u64, String)>,
    pub moc: Mutex<MocKhoiDong>,
    /// Record re-reads (hard links): during catch-up at startup, and accumulated while watching.
    /// Đọc lại bản ghi (liên kết cứng): lúc bắt kịp khi khởi động, và cộng dồn khi theo dõi.
    pub lam_moi_khoi_dong: Mutex<ThongKeLamMoi>,
    pub lam_moi_theo_doi: Mutex<ThongKeLamMoi>,
    dang_luu: AtomicBool,
    tim: Mutex<DemTim>,
    khoa_luu: Mutex<()>,
    // reconciliation: (requested, result), signalled via condvar
    // đối chiếu: (có yêu cầu, kết quả), báo bằng condvar
    so_khop: Mutex<(bool, Option<(Instant, String)>)>,
    bao_so_khop: Condvar,
    nghi: Mutex<()>,
    bao_nghi: Condvar,
    pub sid_che: Mutex<String>,
}

fn ty_le(a: i64) -> f64 {
    a as f64 / MIB
}

impl Chung {
    pub fn moi(ch: CauHinhChay) -> Arc<Chung> {
        let log = NhatKyChay::moi(&ch.thu_muc);
        let o = ch.o.clone();
        let moc = MocKhoiDong { tao: luc_tao_tien_trinh(), main: ch.luc_main_ft, buoc: Vec::new() };
        Arc::new(Chung {
            ch,
            log,
            bang: RwLock::new(Bang::moi(&o)),
            dung: Arc::new(AtomicBool::new(false)),
            san_sang: AtomicBool::new(false),
            da_dung: AtomicBool::new(false),
            cach: Mutex::new(String::new()),
            bat_dau: Instant::now(),
            dem_ong: Arc::new(DemOng::default()),
            so_ban_ghi_nk: AtomicU64::new(0),
            luu_cuoi: Mutex::new((0, String::new())),
            moc: Mutex::new(moc),
            lam_moi_khoi_dong: Mutex::new(ThongKeLamMoi::default()),
            lam_moi_theo_doi: Mutex::new(ThongKeLamMoi::default()),
            dang_luu: AtomicBool::new(false),
            tim: Mutex::new(DemTim::default()),
            khoa_luu: Mutex::new(()),
            so_khop: Mutex::new((false, None)),
            bao_so_khop: Condvar::new(),
            nghi: Mutex::new(()),
            bao_nghi: Condvar::new(),
            sid_che: Mutex::new(String::new()),
        })
    }

    fn doc(&self) -> std::sync::RwLockReadGuard<'_, Bang> {
        self.bang.read().unwrap_or_else(|e| e.into_inner())
    }

    fn ghi_bang(&self) -> std::sync::RwLockWriteGuard<'_, Bang> {
        self.bang.write().unwrap_or_else(|e| e.into_inner())
    }

    /// Record a startup step that started at `bd` (FILETIME) and finished now.
    /// Ghi một bước khởi động bắt đầu lúc `bd` (FILETIME), xong lúc này.
    fn buoc(&self, ten: &'static str, bd: u64) {
        let kt = gio_ft();
        self.moc.lock().unwrap_or_else(|e| e.into_inner()).buoc.push((ten, bd, kt));
    }

    fn buoc_tu(&self, ten: &'static str, bd: u64, giay: f64) -> u64 {
        let kt = bd + (giay * 1e7) as u64;
        self.moc.lock().unwrap_or_else(|e| e.into_inner()).buoc.push((ten, bd, kt));
        kt
    }

    fn ngu(&self, t: Duration) {
        let g = self.nghi.lock().unwrap_or_else(|e| e.into_inner());
        if self.dung.load(Ordering::SeqCst) {
            return;
        }
        let _ = self.bao_nghi.wait_timeout(g, t);
    }

    fn danh_thuc(&self) {
        let _g = self.nghi.lock().unwrap_or_else(|e| e.into_inner());
        self.bao_nghi.notify_all();
    }

    /// Write the journal position checkpoint (small, fast).
    /// Ghi mốc vị trí nhật ký (nhỏ, nhanh).
    pub fn ghi_moc(&self, ly_do: &str) {
        let (ma, usn) = {
            let b = self.doc();
            (b.ma_nk, b.usn)
        };
        if ma == 0 {
            return;
        }
        let m = Moc { ma_nk: ma, usn, luc_ft: gio_ft(), ly_do: ly_do.into() };
        if let Err(e) = luu::ghi_moc(&m, &self.ch.tep_moc()) {
            self.log.dong(&format!("LOI buoc=ghi_moc ma={}", e.raw_os_error().unwrap_or(-1)));
        }
    }

    /// Save the table if it changed since the last save (or `ep`). The read lock is held only
    /// while building the file image in memory; the disk write and sync happen after releasing
    /// the lock, so applying the journal never waits on the disk.
    /// Lưu bảng nếu có đổi từ lần lưu trước (hoặc `ep`). Khoá đọc chỉ giữ
    /// trong lúc dựng ảnh tệp trong bộ nhớ; ghi đĩa và sync làm sau khi nhả
    /// khoá, nên việc áp nhật ký không phải chờ đĩa.
    pub fn luu_bang(&self, ly_do: &str, ep: bool) {
        if !self.ch.luu_bang || !self.san_sang.load(Ordering::SeqCst) {
            return;
        }
        let _k = self.khoa_luu.lock().unwrap_or_else(|e| e.into_inner());
        let t = Instant::now();
        let lt0 = so_loi_trang();
        let (anh, doi, usn) = {
            let b = self.doc();
            let doi = b.so_lan_doi;
            {
                let l = self.luu_cuoi.lock().unwrap_or_else(|e| e.into_inner());
                if !ep && l.0 == doi && !l.1.is_empty() {
                    return;
                }
            }
            (luu::ma_hoa(&b), doi, b.usn)
        };
        let giu_khoa = t.elapsed().as_secs_f64();
        let loi_trang = so_loi_trang().saturating_sub(lt0);
        let t2 = Instant::now();
        let kq = luu::ghi_tep(&anh, &self.ch.tep_bang());
        let mib = anh.len() as f64 / MIB;
        drop(anh);
        match kq {
            Ok(_) => {
                let s = format!(
                    "LUU ly_do={ly_do} thoi_gian={:.3}s giu_khoa_doc={giu_khoa:.3}s loi_trang_luc_dung_anh={loi_trang} ghi_va_sync={:.3}s mib={mib:.1} usn={usn}",
                    t.elapsed().as_secs_f64(),
                    t2.elapsed().as_secs_f64()
                );
                self.log.dong(&s);
                *self.luu_cuoi.lock().unwrap_or_else(|e| e.into_inner()) = (doi, gio_dia_phuong());
            }
            Err(e) => {
                self.log.dong(&format!("LOI buoc=luu_bang ma={}", e.raw_os_error().unwrap_or(-1)));
            }
        }
    }

    /// Periodic save on a separate thread (the watcher thread carries on immediately).
    /// Lưu định kỳ ở luồng riêng (luồng theo dõi đi tiếp ngay).
    fn luu_nen(self: &Arc<Self>, ly_do: &'static str) {
        if self.dang_luu.swap(true, Ordering::SeqCst) {
            return;
        }
        let c = self.clone();
        let r = std::thread::Builder::new().name("luu".into()).spawn(move || {
            c.luu_bang(ly_do, false);
            c.dang_luu.store(false, Ordering::SeqCst);
        });
        if r.is_err() {
            self.dang_luu.store(false, Ordering::SeqCst);
            self.luu_bang(ly_do, false);
        }
    }

    /// Clean shutdown (callable many times, from any thread): save the table, write the checkpoint, write the DUNG line.
    /// Dừng gọn (gọi được nhiều lần, từ mọi luồng): lưu bảng, ghi mốc, ghi dòng DUNG.
    pub fn dung_lai(&self, ly_do: &str) {
        if ly_do == "query_endsession" {
            self.ghi_moc("query_endsession");
            self.log.dong("BAO_KET_THUC_PHIEN");
            return;
        }
        if self.da_dung.swap(true, Ordering::SeqCst) {
            return;
        }
        let t = Instant::now();
        self.dung.store(true, Ordering::SeqCst);
        self.danh_thuc();
        self.luu_bang(ly_do, false);
        self.ghi_moc(ly_do);
        let usn = self.doc().usn;
        let lm = self.lam_moi_theo_doi.lock().unwrap_or_else(|e| e.into_inner()).van_ban();
        self.ghi_tim_cho();
        self.log.dong(&format!(
            "DUNG ly_do={ly_do} luu_va_moc={:.3}s usn={usn} chay_duoc_phut={:.1} gio_dung={} theo_doi_{lm}",
            t.elapsed().as_secs_f64(),
            self.bat_dau.elapsed().as_secs_f64() / 60.0,
            gio_cua_ft(gio_ft())
        ));
    }

    /// Write pending TIM lines.
    /// Ghi các dòng TIM đang chờ.
    fn ghi_tim_cho(&self) {
        let ds = std::mem::take(&mut self.tim.lock().unwrap_or_else(|e| e.into_inner()).cho_ghi);
        for d in ds {
            self.log.dong(&d);
        }
    }

    /// A client just connected: if idle for long, ask Windows to prefetch the arrays
    /// a search will scan (large, parallel reads) instead of faulting page by page.
    /// Khách vừa kết nối: nếu đã nghỉ lâu, nhờ Windows nạp trước các mảng
    /// tìm sẽ quét (đọc lớn, song song) thay vì lỗi trang từng trang.
    fn khi_ket_noi(&self) {
        if !self.ch.nap_truoc || !self.san_sang.load(Ordering::SeqCst) {
            return;
        }
        {
            let mut g = self.tim.lock().unwrap_or_else(|e| e.into_inner());
            let nghi = |x: Option<Instant>| x.map(|t| t.elapsed() >= NGHI_NAP_TRUOC).unwrap_or(true);
            if !nghi(g.cuoi) || !nghi(g.nap_truoc_cuoi) {
                return;
            }
            g.nap_truoc_cuoi = Some(Instant::now());
        }
        let b = self.doc();
        fn v<T>(x: &[T]) -> (*const u8, usize) {
            (x.as_ptr() as *const u8, std::mem::size_of_val(x))
        }
        let vung = [v(&b.gap), v(&b.vt_gap), v(&b.m_bg), v(&b.co), v(&b.dau), v(&b.m_cha), v(&b.vt_ten), v(&b.ten), v(&b.seq)];
        let t = Instant::now();
        let ok = nap_truoc(&vung);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        drop(b);
        self.tim.lock().unwrap_or_else(|e| e.into_inner()).cho_ghi.push(format!("NAP_TRUOC luc={} ms={ms:.1} ok={}", crate::win::gio_cua_ft(crate::win::gio_ft()), if ok { "CO" } else { "KHONG" }));
    }

    /// Search the whole drive (`thu_muc` = None) or within one directory and all its subdirectories.
    /// Directory not on this drive or not in the index: `YeuCauSai`
    /// (the app walks it itself). The log never records queries or paths.
    /// Tìm cả ổ (`thu_muc` = None) hoặc trong một thư mục và mọi thư mục con.
    /// Thư mục không thuộc ổ này hay không có trong chỉ mục: `YeuCauSai`
    /// (bên ứng dụng tự duyệt). Nhật ký không ghi truy vấn hay đường dẫn.
    fn tim(&self, truy_van: &str, gioi_han: u32, thu_muc: Option<&str>) -> (Ma, Vec<u8>) {
        if !self.san_sang.load(Ordering::SeqCst) {
            return (Ma::ChuaSanSang, Vec::new());
        }
        let nghi = self.tim.lock().unwrap_or_else(|e| e.into_inner()).cuoi.map(|t| t.elapsed().as_secs_f64());
        let luc = crate::win::gio_cua_ft(crate::win::gio_ft());
        let lt0 = so_loi_trang();
        let t = Instant::now();
        let b = self.doc();
        let (tong, ds) = match thu_muc {
            None => b.tim(truy_van, gioi_han as usize),
            Some(tm) => match b.tm_theo_duong(tm) {
                Some(x) => b.tim_trong(truy_van, gioi_han as usize, x),
                None => return (Ma::YeuCauSai, Vec::new()),
            },
        };
        drop(b);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let loi_trang = so_loi_trang().saturating_sub(lt0);
        let tra = giao_thuc::ma_hoa_ket_qua_tim(tong, ds.iter().map(|(d, t)| (d.as_str(), *t)));
        let mut g = self.tim.lock().unwrap_or_else(|e| e.into_inner());
        g.lan += 1;
        g.cuoi = Some(Instant::now());
        let dong = format!(
            "{} luc={luc} lan={} ms={ms:.2} tong={tong} tra={} gioi_han={gioi_han} so_ky_tu={} nghi_truoc_s={} loi_trang={loi_trang}",
            if thu_muc.is_some() { "TIM_TRONG" } else { "TIM" },
            g.lan,
            ds.len(),
            truy_van.chars().count(),
            nghi.map(|x| format!("{x:.0}")).unwrap_or_else(|| "lan_dau".into())
        );
        if g.cho_ghi.len() < 1000 {
            g.cho_ghi.push(dong);
        }
        (Ma::Duoc, tra)
    }

    fn trang_thai(&self) -> String {
        let b = self.doc();
        let (ws, dinh, rieng) = bo_nho_mib();
        let l = self.luu_cuoi.lock().unwrap_or_else(|e| e.into_inner()).1.clone();
        let tre = mo_o(&self.ch.o, 0).ok().and_then(|h| nhat_ky::hoi(&h).ok()).map(|j| if j.id == b.ma_nk { format!("{:.3}", ty_le(j.next - b.usn)) } else { "ma_khac".into() });
        let lm_kd = self.lam_moi_khoi_dong.lock().unwrap_or_else(|e| e.into_inner()).van_ban();
        let lm_td = self.lam_moi_theo_doi.lock().unwrap_or_else(|e| e.into_inner()).van_ban();
        let so_tim = self.tim.lock().unwrap_or_else(|e| e.into_inner()).lan;
        let kd = self.moc.lock().unwrap_or_else(|e| e.into_inner()).van_ban();
        format!(
            "phien_ban={}\no={}\nsan_sang={}\ncach={}\nquyen_cao={}\nso_muc={}\nso_ban_ghi={}\nthu_muc_cay_extend={}\nma_nk=0x{:x}\nusn={}\ntre_nhat_ky_mib={}\nban_ghi_nhat_ky_da_ap={}\nbo_nho_mib={:.1}\ndinh_bo_nho_mib={:.1}\nbo_nho_rieng_mib={:.1}\nchay_duoc_phut={:.1}\nluu_cuoi={}\nket_noi={}\nyeu_cau={}\nyeu_cau_sai={}\ntu_choi_khac_phien={}\nluu_bang={}\nso_lan_tim={so_tim}\nkhoi_dong: {kd}\ndoc_lai_luc_bat_kip: {lm_kd}\ndoc_lai_khi_theo_doi: {lm_td}\n",
            env!("CARGO_PKG_VERSION"),
            self.ch.o,
            if self.san_sang.load(Ordering::SeqCst) { "CO" } else { "KHONG" },
            self.cach.lock().unwrap_or_else(|e| e.into_inner()),
            if quyen_cao() { "CO" } else { "KHONG" },
            b.so_muc_song,
            b.so_bg_song,
            b.extend.len(),
            b.ma_nk,
            b.usn,
            tre.unwrap_or_else(|| "khong_hoi_duoc".into()),
            self.so_ban_ghi_nk.load(Ordering::Relaxed),
            ws,
            dinh,
            rieng,
            self.bat_dau.elapsed().as_secs_f64() / 60.0,
            if l.is_empty() { "chua".into() } else { l },
            self.dem_ong.ket_noi.load(Ordering::Relaxed),
            self.dem_ong.yeu_cau.load(Ordering::Relaxed),
            self.dem_ong.yeu_cau_sai.load(Ordering::Relaxed),
            self.dem_ong.tu_choi_phien.load(Ordering::Relaxed),
            if self.ch.luu_bang { "CO" } else { "KHONG" },
        )
    }

    /// Request reconciliation (from the pipe thread); wait for the watcher thread to finish it.
    /// Xin đối chiếu (từ luồng ống); chờ luồng theo dõi làm xong.
    fn xin_so_khop(&self) -> (Ma, Vec<u8>) {
        let mut g = self.so_khop.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((luc, kq)) = &g.1 {
            if luc.elapsed() < Duration::from_secs(60) {
                return (Ma::Duoc, format!("ket_qua_cu_tu_giay_truoc={:.0}\n{kq}", luc.elapsed().as_secs_f64()).into_bytes());
            }
        }
        g.0 = true;
        let truoc = g.1.as_ref().map(|x| x.0);
        drop(g);
        self.danh_thuc();
        let het = Instant::now() + Duration::from_secs(280);
        let mut g = self.so_khop.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some((luc, kq)) = &g.1 {
                if Some(*luc) != truoc {
                    return (Ma::Duoc, kq.clone().into_bytes());
                }
            }
            let con = het.saturating_duration_since(Instant::now());
            if con.is_zero() || self.dung.load(Ordering::SeqCst) {
                return (Ma::Ban, Vec::new());
            }
            g = self.bao_so_khop.wait_timeout(g, con.min(Duration::from_secs(1))).unwrap_or_else(|e| e.into_inner()).0;
        }
    }
}

struct XuLyChung(Arc<Chung>);

impl XuLy for XuLyChung {
    fn khi_ket_noi(&self) {
        self.0.khi_ket_noi();
    }

    fn tra_loi(&self, y: YeuCau) -> (Ma, Vec<u8>) {
        match y {
            YeuCau::TrangThai => (Ma::Duoc, self.0.trang_thai().into_bytes()),
            YeuCau::Tim { truy_van, gioi_han } => self.0.tim(&truy_van, gioi_han, None),
            YeuCau::TimTrong { truy_van, gioi_han, thu_muc } => self.0.tim(&truy_van, gioi_han, Some(&thu_muc)),
            YeuCau::SoKhop => {
                if !self.0.san_sang.load(Ordering::SeqCst) {
                    return (Ma::ChuaSanSang, Vec::new());
                }
                self.0.xin_so_khop()
            }
        }
    }
}

/// Minutes since boot (GetTickCount64, including sleep) and actual running time (excluding sleep/hibernation).
/// Phút kể từ lúc bật máy (GetTickCount64, gồm cả lúc ngủ) và thời gian chạy thật (không gồm ngủ/ngủ đông).
fn phut_tu_khi_bat_may() -> (f64, f64) {
    let t = unsafe { GetTickCount64() } as f64 / 60000.0;
    let mut u = 0u64;
    unsafe { QueryUnbiasedInterruptTime(&mut u) };
    (t, u as f64 / 6e8)
}

/// Mutex named per drive and pipe: only one indexing process per drive, per user.
/// Mutex tên theo ổ và ống: chỉ một tiến trình chỉ mục cho mỗi ổ, mỗi người dùng.
fn giu_mot_ban(ch: &CauHinhChay) -> Result<H, ()> {
    let ten = w(&format!("Local\\QuanLyTep.ChiMuc.{}.{}", ch.chu(), ch.hau_to_ong.as_deref().unwrap_or("chinh")));
    let h = unsafe { CreateMutexW(std::ptr::null_mut(), 1, ten.as_ptr()) };
    if h == 0 || loi_cuoi() == ERROR_ALREADY_EXISTS {
        if h != 0 {
            unsafe { CloseHandle(h) };
        }
        return Err(());
    }
    Ok(H(h))
}

/// Start up: build `Chung`, open the pipe, run the startup + watcher thread. Returns
/// immediately; the calling thread runs the hidden window loop and then calls `dung_lai`.
/// Khởi động: dựng `Chung`, mở ống, chạy luồng khởi động + theo dõi. Trả về
/// ngay; luồng gọi chạy vòng cửa sổ ẩn rồi gọi `dung_lai`.
pub fn khoi_dong(ch: CauHinhChay) -> Result<(Arc<Chung>, H), i32> {
    let t_thu_muc = gio_ft();
    let _ = std::fs::create_dir_all(&ch.thu_muc);
    let chung = Chung::moi(ch.clone());
    chung.buoc("tao_thu_muc", t_thu_muc);
    let t = gio_ft();
    let khoa = match giu_mot_ban(&ch) {
        Ok(h) => h,
        Err(()) => {
            chung.log.dong("DA_CO_BAN_DANG_CHAY: thoat");
            return Err(2);
        }
    };
    chung.buoc("mutex", t);
    let (phut, phut_that) = phut_tu_khi_bat_may();
    let t = gio_ft();
    let tao = luc_tao_tien_trinh();
    let dang_nhap = luc_dang_nhap();
    chung.buoc("hoi_gio_dang_nhap", t);
    let dang_nhap_s = dang_nhap.map(|d| format!("{:.1}", (tao as i64 - d as i64) as f64 / 1e7)).unwrap_or_else(|| "khong_doc_duoc".into());
    let main = ch.luc_main_ft;
    let t_log = gio_ft();
    chung.log.dong(&format!(
        "BAT_DAU o={} pid={} phien={} quyen_cao={} phut_tu_khi_bat_may={phut:.1} phut_may_chay_that={phut_that:.1} tao_tien_trinh={} dau_main={} dang_nhap={} tien_trinh_tao_sau_dang_nhap_s={dang_nhap_s} dau_main_sau_tao_ms={:.1} dong_nay_sau_tao_ms={:.1} luu_bang={} nap_truoc={} phien_ban={}",
        ch.o,
        unsafe { GetCurrentProcessId() },
        phien_hien_tai(),
        if quyen_cao() { "CO" } else { "KHONG" },
        gio_cua_ft(tao),
        if main == 0 { "khong_co".to_string() } else { gio_cua_ft(main) },
        dang_nhap.map(gio_cua_ft).unwrap_or_else(|| "khong_doc_duoc".into()),
        if main == 0 { -1.0 } else { (main as i64 - tao as i64) as f64 / 1e4 },
        (t_log as i64 - tao as i64) as f64 / 1e4,
        if ch.luu_bang { "CO" } else { "KHONG" },
        if ch.nap_truoc { "CO" } else { "KHONG" },
        env!("CARGO_PKG_VERSION"),
    ));
    chung.buoc("ghi_log_dau", t_log);
    // Pipe opened early: answers "not ready" while building, and detects name squatters.
    // Ống mở sớm: trả "chưa sẵn sàng" trong lúc lập, và phát hiện kẻ chiếm tên.
    let t_ong = gio_ft();
    let sid = tim::ong_chi_muc::sid_nguoi_dung().unwrap_or_default();
    *chung.sid_che.lock().unwrap() = sid.clone();
    chung.buoc("hoi_sid", t_ong);
    let ten_ong = match tim::ong_chi_muc::ten_ong(ch.hau_to_ong.as_deref()) {
        Ok(t) => t,
        Err(e) => {
            chung.log.dong(&format!("LOI buoc=ten_ong {e:?}"));
            return Err(3);
        }
    };
    let t = gio_ft();
    match ong::tao(&ten_ong, &sid) {
        Ok(o) => {
            let tao_ms = (gio_ft() - t) as f64 / 1e4;
            let sddl = o.sddl_thuc.clone();
            let (so, loi) = (o.cac_tay.len(), o.loi_phien_ban_them);
            let _ = ong::phuc_vu(o, Arc::new(XuLyChung(chung.clone())), chung.dung.clone(), chung.dem_ong.clone());
            chung.buoc("tao_ong", t);
            chung.log.dong(&format!("ONG so_phien_ban={so} loi_phien_ban_them={loi} hoi_sid_va_tao_ong_ms={:.1} tao_ong_ms={tao_ms:.1} acl={sddl}", (gio_ft() - t_ong) as f64 / 1e4));
        }
        Err(e) => {
            chung.log.dong(&format!("LOI buoc=tao_ong {e} (co the da co tien trinh khac giu ten ong)"));
            return Err(3);
        }
    }
    let c2 = chung.clone();
    let _ = std::thread::Builder::new().name("chi-muc".into()).spawn(move || {
        let c3 = c2.clone();
        if let Err(e) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || luong_chinh(&c3))) {
            let s = e.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| e.downcast_ref::<String>().cloned()).unwrap_or_default();
            // Panic message set by our own code, contains no file names.
            // Thông điệp panic do mã của ta đặt, không chứa tên tệp.
            c2.log.dong(&format!("LOI buoc=luong_chi_muc panic={}", s.chars().take(120).collect::<String>()));
        }
    });
    Ok((chung, khoa))
}

/// Build the table at startup: load + catch up, or read the MFT.
/// Lập bảng lúc khởi động: nạp + bắt kịp, hoặc đọc MFT.
fn luong_chinh(c: &Arc<Chung>) {
    let o = c.ch.o.clone();
    let t = gio_ft();
    let hv = match mo_o(&o, 0) {
        Ok(h) => h,
        Err(e) => {
            c.log.dong(&format!("LOI buoc=mo_o ma={e} (5 = thieu quyen: tien trinh can chay quyen cao)"));
            *c.cach.lock().unwrap() = format!("loi_mo_o_{e}");
            return;
        }
    };
    c.buoc("mo_o", t);
    let t = gio_ft();
    let jd = match nhat_ky::hoi(&hv) {
        Ok(j) => j,
        Err(e) => {
            c.log.dong(&format!("LOI buoc=hoi_nhat_ky ma={e} (o khong co nhat ky USN: chi doc MFT, khong theo doi)"));
            Jd::default()
        }
    };
    let seri = so_seri(&o);
    c.buoc("hoi_nhat_ky", t);
    // ---- saved state ----
    // ---- trạng thái đã lưu ----
    let t_nap_ft = gio_ft();
    let t_nap = Instant::now();
    let lt0 = so_loi_trang();
    let nap = if c.ch.luu_bang { luu::nap(&c.ch.tep_bang(), &o) } else { Err(std::io::Error::new(std::io::ErrorKind::NotFound, "khong_luu")) };
    let t_nap = t_nap.elapsed().as_secs_f64();
    let loi_trang_nap = so_loi_trang().saturating_sub(lt0);
    let tg = match &nap {
        Ok((_, tg)) => tg.clone(),
        Err(_) => luu::ThoiGianNap::default(),
    };
    if nap.is_ok() {
        let x = c.buoc_tu("mo_tep", t_nap_ft, tg.mo);
        let x = c.buoc_tu("doc_tep", x, tg.doc);
        c.buoc_tu("dung_bang", x, tg.dung);
    } else {
        c.buoc("nap_tep_khong_duoc", t_nap_ft);
    }
    let moc = luu::doc_moc(&c.ch.tep_moc());
    let troi_moc = moc.as_ref().filter(|m| m.ma_nk == jd.id).map(|m| format!("{:.3}", ty_le(jd.next - m.usn))).unwrap_or_else(|| "khong_co".into());
    let moc_luc = moc.as_ref().map(|m| format!("{:.1}", (gio_ft().saturating_sub(m.luc_ft)) as f64 / 6e8)).unwrap_or_else(|| "khong_co".into());
    let moc_ly_do = moc.as_ref().map(|m| m.ly_do.clone()).unwrap_or_default();
    let (ly_do, bang_cu) = match nap {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => ("chua_co_tep_chi_muc".to_string(), None),
        Err(e) => (format!("tep_chi_muc_hong({})", e.to_string().chars().take(48).collect::<String>()), None),
        Ok((b, _)) => {
            let r = if jd.id == 0 {
                "o_khong_co_nhat_ky".to_string()
            } else if b.seri != seri {
                "so_seri_o_khac".to_string()
            } else if b.ma_nk != jd.id {
                "ma_nhat_ky_khac".to_string()
            } else if b.usn < jd.first {
                "vi_tri_da_bi_xoa_khoi_nhat_ky".to_string()
            } else if b.usn > jd.next {
                "vi_tri_vuot_nhat_ky".to_string()
            } else {
                "nhat_ky_lien_mach".to_string()
            };
            (r, Some(b))
        }
    };
    let troi_luu = bang_cu.as_ref().filter(|b| b.ma_nk == jd.id).map(|b| format!("{:.3}", ty_le(jd.next - b.usn))).unwrap_or_else(|| "khong_tinh_duoc".into());
    c.log.dong(&format!(
        "TRANG_THAI_LUU co_tep={} nap_tep={t_nap:.3}s mo_tep={:.3}s doc_tep={:.3}s dung_bang={:.3}s tep_mib={:.1} loi_trang_luc_nap={loi_trang_nap} ma_nk_nay=0x{:x} first_usn={} next_usn={} nhat_ky_dang_giu_mib={:.2} nhat_ky_toi_da_mib={:.0} troi_tu_chi_muc_luu_mib={troi_luu} troi_tu_moc_cuoi_mib={troi_moc} moc_cuoi_cach_phut={moc_luc} moc_cuoi_ly_do={moc_ly_do} ly_do={ly_do}",
        if bang_cu.is_some() { "CO" } else { "KHONG" },
        tg.mo,
        tg.doc,
        tg.dung,
        tg.byte as f64 / MIB,
        jd.id,
        jd.first,
        jd.next,
        ty_le(jd.next - jd.first),
        jd.max_size as f64 / MIB,
    ));
    let mut dem = vec![0u8; 1 << 20];
    let mut bang: Option<Bang> = None;
    let cach: String;
    if let (Some(mut b), "nhat_ky_lien_mach") = (bang_cu, ly_do.as_str()) {
        let t = Instant::now();
        let t_ft = gio_ft();
        let mut ng = NguonFsctl::moi(&hv);
        match nhat_ky::bat_kip(&mut b, &hv, &mut dem, &mut ng) {
            Ok(tk) => {
                c.buoc("bat_kip", t_ft);
                c.log.dong(&format!(
                    "CACH=bat_kip ly_do={ly_do} nap_tep={t_nap:.3}s bat_kip={:.3}s ban_ghi={} mib={:.3} doi={} {} tong={:.3}s",
                    t.elapsed().as_secs_f64(),
                    tk.so_ban_ghi,
                    tk.byte as f64 / MIB,
                    tk.so_doi,
                    tk.lam_moi.van_ban(),
                    t_nap + t.elapsed().as_secs_f64()
                ));
                *c.lam_moi_khoi_dong.lock().unwrap() = tk.lam_moi.clone();
                c.so_ban_ghi_nk.fetch_add(tk.so_ban_ghi, Ordering::Relaxed);
                cach = "bat_kip".into();
                bang = Some(b);
                let _ = &cach;
            }
            Err(e) => {
                c.log.dong(&format!("BAT_KIP_THAT_BAI ma={e} -> doc lai MFT"));
                cach = format!("mat_dau_khi_bat_kip_{e}");
            }
        }
    } else {
        cach = ly_do.clone();
    }
    let tu_mft = bang.is_none();
    if tu_mft {
        let t = gio_ft();
        match lap_moi(c, &hv, &mut dem, &cach) {
            Some(b) => bang = Some(b),
            None => {
                *c.cach.lock().unwrap() = "loi_doc_mft".into();
                return;
            }
        }
        c.buoc("doc_mft_va_bat_kip", t);
    }
    let b = bang.unwrap();
    let (so_muc, so_bg, usn) = (b.so_muc_song, b.so_bg_song, b.usn);
    let (bt_rieng, bt_gap) = b.byte_ten();
    *c.ghi_bang() = b;
    c.san_sang.store(true, Ordering::SeqCst);
    let t_san_sang = gio_ft();
    c.buoc("san_sang", t_san_sang);
    *c.cach.lock().unwrap() = if tu_mft { "doc_mft".into() } else { "bat_kip".into() };
    let (ws, dinh, rieng) = bo_nho_mib();
    let tao = luc_tao_tien_trinh();
    let tu_dang_nhap = luc_dang_nhap().map(|d| format!("{:.3}s", (t_san_sang as i64 - d as i64) as f64 / 1e7)).unwrap_or_else(|| "khong_doc_duoc".into());
    c.log.dong(&format!(
        "SAN_SANG cach={} sau_khi_bat_dau={:.3}s tu_luc_tao_tien_trinh={:.3}s tu_luc_dang_nhap={tu_dang_nhap} so_muc={so_muc} so_ban_ghi={so_bg} usn={usn} ten_rieng_mib={:.1} ten_gap_mib={:.1} bo_nho_mib={ws:.1} dinh_bo_nho_mib={dinh:.1} bo_nho_rieng_mib={rieng:.1} cpu={:.2}s loi_trang={}",
        if tu_mft { "doc_mft" } else { "bat_kip" },
        c.bat_dau.elapsed().as_secs_f64(),
        (t_san_sang.saturating_sub(tao)) as f64 / 1e7,
        bt_rieng as f64 / MIB,
        bt_gap as f64 / MIB,
        cpu_giay(),
        so_loi_trang()
    ));
    let kd = c.moc.lock().unwrap().van_ban();
    c.log.dong(&format!("KHOI_DONG {kd}"));
    c.ghi_moc("san_sang");
    if tu_mft {
        c.luu_bang("sau_doc_mft", true);
    } else {
        // mark: the table matches the loaded file + the caught-up part; save next cycle if changed
        // đánh dấu: bảng đúng với tệp đã nạp + phần bắt kịp; lưu ở chu kỳ sau nếu có đổi
        let doi = c.doc().so_lan_doi;
        *c.luu_cuoi.lock().unwrap() = (if doi == 0 { 0 } else { u64::MAX }, gio_dia_phuong());
    }
    if jd.id != 0 {
        theo_doi(c, &hv, &mut dem);
    }
}

/// Read the MFT and catch up on changes made while reading. Writes the DOC_MFT line.
/// Đọc MFT và bắt kịp phần đổi trong lúc đọc. Ghi dòng DOC_MFT.
fn lap_moi(c: &Chung, hv: &H, dem: &mut [u8], ly_do: &str) -> Option<Bang> {
    let jd = nhat_ky::hoi(hv).unwrap_or_default();
    let u0 = jd.next;
    let r = mft::lap_tu_mft(&c.ch.o);
    let (mut b, tk) = match r {
        Ok(x) => x,
        Err(e) => {
            c.log.dong(&format!("LOI buoc=doc_mft {e}"));
            return None;
        }
    };
    c.log.dong(&format!(
        "CACH=doc_mft ly_do={ly_do} chuan_bi={:.3}s (mo_o={:.3}s boot={:.3}s ban_ghi_0_va_data_run={:.3}s) doc={:.3}s phan_tich={:.3}s ({} luong, cong don) ghep={:.3}s tong={:.3}s mib_doc={:.0} ban_ghi_mft={} doan={} fixup_hong={} ten_o_ban_ghi_phu={} cay_extend_thu_muc={} cay_extend_bo={}",
        tk.chuan_bi, tk.mo_o, tk.boot, tk.ban_ghi_0, tk.doc, tk.phan_tich, tk.so_luong_phan_tich, tk.ghep, tk.tong, tk.byte_doc as f64 / MIB, tk.so_ban_ghi, tk.so_doan, tk.fixup_hong, tk.ban_ghi_phu_co_ten, tk.cay_extend_thu_muc, tk.cay_extend_bo
    ));
    b.ma_nk = jd.id;
    b.usn = u0;
    b.seri = so_seri(&c.ch.o);
    if jd.id != 0 {
        let t = Instant::now();
        let mut ng = NguonFsctl::moi(hv);
        match nhat_ky::bat_kip(&mut b, hv, dem, &mut ng) {
            Ok(k) => {
                c.log.dong(&format!("BAT_KIP_SAU_DOC_MFT ban_ghi={} mib={:.3} doi={} thoi_gian={:.3}s {}", k.so_ban_ghi, k.byte as f64 / MIB, k.so_doi, t.elapsed().as_secs_f64(), k.lam_moi.van_ban()));
                c.lam_moi_khoi_dong.lock().unwrap_or_else(|e| e.into_inner()).cong(&k.lam_moi);
            }
            Err(e) => {
                c.log.dong(&format!("LOI buoc=bat_kip_sau_doc_mft ma={e}"));
            }
        }
    }
    b.so_lan_doi = 1;
    Some(b)
}

/// Follow the journal continuously until stopped.
/// Theo nhật ký liên tục tới khi dừng.
fn theo_doi(c: &Arc<Chung>, hv: &H, dem: &mut [u8]) {
    let mut lan_moc = Instant::now();
    let mut lan_luu = Instant::now();
    let mut lan_bao = Instant::now();
    let mut ap_tu_lan_bao = 0u64;
    let mut lm_gio = ThongKeLamMoi::default();
    let mut ng = NguonFsctl::moi(hv);
    while !c.dung.load(Ordering::SeqCst) {
        c.ghi_tim_cho();
        // ---- read the new journal part (read outside the lock, apply under the write lock) ----
        // ---- đọc phần nhật ký mới (đọc ngoài khoá, áp trong khoá ghi) ----
        let (ma, mut usn) = {
            let b = c.doc();
            (b.ma_nk, b.usn)
        };
        let mut mat_dau: Option<u32> = None;
        loop {
            match nhat_ky::doc_lo(hv, ma, usn, dem) {
                Ok((ke, ds, _)) => {
                    if !ds.is_empty() {
                        let mut lm = ThongKeLamMoi::default();
                        {
                            let mut b = c.ghi_bang();
                            let mut a = ApDung::default();
                            for r in &ds {
                                nhat_ky::ap_dung(&mut b, r, &mut a);
                            }
                            for idx in a.can_lam_moi {
                                nhat_ky::lam_moi(&mut b, idx, &mut ng, &mut lm);
                            }
                            if ke > b.usn {
                                b.usn = ke;
                            }
                            c.so_ban_ghi_nk.fetch_add(a.so_ban_ghi, Ordering::Relaxed);
                            ap_tu_lan_bao += a.so_ban_ghi;
                        }
                        if lm.tong() > 0 {
                            lm_gio.cong(&lm);
                            c.lam_moi_theo_doi.lock().unwrap_or_else(|e| e.into_inner()).cong(&lm);
                        }
                    }
                    if ds.is_empty() && ke > usn {
                        // no records but the position advanced: record it to avoid re-reading
                        // không có bản ghi nhưng vị trí đã tiến: ghi nhận để khỏi đọc lại
                        let mut b = c.ghi_bang();
                        if ke > b.usn {
                            b.usn = ke;
                        }
                    }
                    if ds.is_empty() || ke <= usn {
                        break;
                    }
                    usn = ke;
                }
                Err(e) => {
                    mat_dau = Some(e);
                    break;
                }
            }
        }
        if let Some(e) = mat_dau {
            if matches!(e, ERROR_JOURNAL_ENTRY_DELETED | ERROR_JOURNAL_NOT_ACTIVE | ERROR_JOURNAL_DELETE_IN_PROGRESS | 87) {
                c.log.dong(&format!("MAT_DAU_NHAT_KY ma={e} -> doc lai MFT (van tim tren bang cu trong luc doc)"));
                std::thread::sleep(Duration::from_secs(2));
                if let Some(b) = lap_moi(c, hv, dem, &format!("mat_dau_khi_theo_doi_{e}")) {
                    *c.ghi_bang() = b;
                    c.luu_bang("sau_doc_mft", true);
                }
            } else {
                c.log.dong(&format!("LOI buoc=doc_nhat_ky ma={e}"));
                c.ngu(Duration::from_secs(5));
            }
            continue;
        }
        // ---- compact the table when the dead part is large ----
        // ---- dọn bảng khi phần chết lớn ----
        if c.doc().nen_gon() {
            let t = Instant::now();
            c.ghi_bang().gon();
            c.log.dong(&format!("GON thoi_gian={:.3}s", t.elapsed().as_secs_f64()));
        }
        // ---- on-demand reconciliation ----
        // ---- đối chiếu theo yêu cầu ----
        let can_so_khop = c.so_khop.lock().unwrap_or_else(|e| e.into_inner()).0;
        if can_so_khop {
            let kq = lam_so_khop(c, hv, dem);
            let mut g = c.so_khop.lock().unwrap_or_else(|e| e.into_inner());
            g.0 = false;
            g.1 = Some((Instant::now(), kq));
            c.bao_so_khop.notify_all();
            continue;
        }
        // ---- checkpoint, save, periodic report ----
        // ---- mốc, lưu, báo định kỳ ----
        if lan_moc.elapsed() >= c.ch.chu_ky_moc {
            c.ghi_moc("dinh_ky");
            lan_moc = Instant::now();
        }
        if lan_luu.elapsed() >= c.ch.chu_ky_luu {
            c.luu_nen("dinh_ky");
            lan_luu = Instant::now();
        }
        if lan_bao.elapsed() >= Duration::from_secs(3600) {
            let (ws, dinh, _) = bo_nho_mib();
            let b = c.doc();
            c.log.dong(&format!(
                "THEO_DOI ban_ghi_nhat_ky_1h={ap_tu_lan_bao} so_muc={} bo_nho_mib={ws:.1} dinh_bo_nho_mib={dinh:.1} cpu={:.1}s doc_lai_1h: {}",
                b.so_muc_song,
                cpu_giay(),
                lm_gio.van_ban()
            ));
            drop(b);
            ap_tu_lan_bao = 0;
            lm_gio = ThongKeLamMoi::default();
            lan_bao = Instant::now();
        }
        c.ngu(c.ch.chu_ky_theo_doi);
    }
}

/// The index's link sets for file IDs `khoa`.
/// Tập liên kết của chỉ mục cho các mã tệp `khoa`.
fn tap_chi_muc(b: &Bang, khoa: impl Iterator<Item = u64>) -> HashMap<u64, Vec<(u64, u64)>> {
    khoa.map(|f| (f, b.tap_lien_ket((f & IDX) as u32, (f >> 48) as u16))).collect()
}

/// Reconcile full hard-link sets against the raw-read MFT (ENUM gives only one name per
/// record). `mft_lk`: result of `mft::lien_ket_nhieu`. Mismatched records are re-read
/// via FSCTL (latest copy): if that matches the index, the disk just had not been written yet.
/// Đối chiếu đủ tập liên kết cứng với MFT đọc thô (ENUM chỉ cho một tên mỗi
/// bản ghi). `mft_lk`: kết quả `mft::lien_ket_nhieu`. Bản ghi lệch được đọc
/// lại bằng FSCTL (bản mới nhất): nếu khớp chỉ mục thì là đĩa chưa ghi kịp.
fn dien_lien_ket(b: &Bang, hv: &H, mft_lk: &HashMap<u64, Vec<(u64, u64)>>, bo_qua: &HashSet<u64>, kq: &mut KetQuaSoKhop) {
    let khoa: Vec<u64> = b.phu.keys().map(|&i| ((b.seq[i as usize] as u64) << 48) | i as u64).chain(mft_lk.keys().copied()).collect();
    let cm = tap_chi_muc(b, khoa.into_iter());
    let (so, bq, lech) = so_khop::so_sanh_lien_ket(&cm, mft_lk, bo_qua);
    kq.lk_nguon = "mft".into();
    kq.lk_ban_ghi_so = so;
    kq.lk_bo_qua_doi_trong_luc_chup = bq;
    let mut ng = NguonFsctl::moi(hv);
    let mut tk = ThongKeLamMoi::default();
    for (f, thua, thieu) in lech {
        let idx = (f & IDX) as u32;
        let cua_cm = cm.get(&f).cloned().unwrap_or_default();
        let moi = match nhat_ky::doc_lien_ket(b, idx, &mut ng, &mut tk) {
            Ok(Some(lk)) if (((lk.seq as u64) << 48) | idx as u64) == f => Some(lk.ds.iter().map(|(c, t)| (*c as u64, bam(t))).collect::<Vec<_>>()),
            Ok(_) => Some(Vec::new()),
            Err(_) => None,
        };
        if let Some(m) = moi {
            if so_khop::hieu_tap(&cua_cm, &m) == (0, 0) {
                kq.lk_khop_sau_doc_lai += 1;
                continue;
            }
        }
        kq.lk_ban_ghi_lech += 1;
        kq.lk_thua += thua;
        kq.lk_thieu += thieu;
    }
}

/// Reconcile the table (caught up to u0) with an ENUM snapshot taken right after, and
/// the full hard-link sets with the raw-read MFT.
/// Đối chiếu bảng (đã bắt kịp tới u0) với một lần ENUM chụp ngay sau đó, và
/// đủ tập liên kết cứng với MFT đọc thô.
fn lam_so_khop(c: &Chung, hv: &H, dem: &mut [u8]) -> String {
    let t = Instant::now();
    let (ma, u0, giu, ext) = {
        let b = c.doc();
        (b.ma_nk, b.usn, b.phu.keys().copied().collect::<HashSet<u32>>(), b.extend.clone())
    };
    let (en, t_enum) = match so_khop::chup_enum(hv) {
        Ok(x) => x,
        Err(e) => {
            c.log.dong(&format!("SO_KHOP loi_enum={e}"));
            return format!("loi_enum={e}\n");
        }
    };
    let trong = |x: u32| x == crate::bang::EXTEND || ext.contains_key(&x);
    let (mft_lk, t_mft) = match mft::lien_ket_nhieu(&c.ch.o, &giu, trong) {
        Ok(x) => (Some(x.0), x.1),
        Err(e) => {
            c.log.dong(&format!("SO_KHOP loi_doc_mft_lien_ket={e}"));
            (None, 0.0)
        }
    };
    let (cham, u1) = match nhat_ky::cham_toi(hv, ma, u0, dem) {
        Ok(x) => x,
        Err(e) => {
            c.log.dong(&format!("SO_KHOP loi_nhat_ky={e}"));
            return format!("loi_nhat_ky={e}\n");
        }
    };
    let b = c.doc();
    let (cm, phu) = b.ds_so_khop();
    let mut kq = so_khop::so_sanh(cm, &phu, en, &cham, |x| b.trong_extend((x & IDX).min(u32::MAX as u64) as u32));
    if let Some(m) = &mft_lk {
        dien_lien_ket(&b, hv, m, &cham, &mut kq);
    }
    let mo_coi = b.dem_mo_coi();
    drop(b);
    c.log.dong(&format!(
        "SO_KHOP tong_lech={} ty_le_lech={:.4}% chi_chi_muc={} chi_enum={} (he_thong={} cay_extend={}) lech_ten={} lech_cha={} lech_ca_hai={} lech_tm={} khop_lien_ket_phu={} bo_qua_doi_trong_luc_chup={} lk_nguon={} lk_ban_ghi_so={} lk_ban_ghi_lech={} lk_thua={} lk_thieu={} lk_khop_sau_doc_lai={} tong_enum={} tong_chi_muc={} muc_mo_coi={mo_coi} enum={t_enum:.3}s doc_mft_lien_ket={t_mft:.3}s tong={:.3}s nhat_ky_trong_luc_chup_mib={:.3}",
        kq.tong_lech(),
        kq.ty_le_lech(),
        kq.chi_chi_muc,
        kq.chi_enum,
        kq.chi_enum_he_thong,
        kq.chi_enum_extend,
        kq.lech_ten,
        kq.lech_cha,
        kq.lech_ca_hai,
        kq.lech_tm,
        kq.khop_lien_ket_phu,
        kq.bo_qua_doi_trong_luc_chup,
        kq.lk_nguon,
        kq.lk_ban_ghi_so,
        kq.lk_ban_ghi_lech,
        kq.lk_thua,
        kq.lk_thieu,
        kq.lk_khop_sau_doc_lai,
        kq.tong_enum,
        kq.tong_chi_muc,
        t.elapsed().as_secs_f64(),
        ty_le(u1 - u0),
    ));
    format!(
        "luc={}\no={}\nthoi_gian_enum_s={t_enum:.3}\nthoi_gian_doc_mft_lien_ket_s={t_mft:.3}\nthoi_gian_tong_s={:.3}\nmuc_mo_coi={mo_coi}\n{}",
        gio_dia_phuong(),
        c.ch.o,
        t.elapsed().as_secs_f64(),
        kq.van_ban()
    )
}

/// Reconciliation run inside the process (not over the pipe): read the MFT, catch up,
/// snapshot ENUM, read the MFT for link sets, compare. Needs drive read access. Returns a text of counts.
/// Đối chiếu chạy ngay trong tiến trình (không qua ống): đọc MFT, bắt kịp,
/// chụp ENUM, đọc MFT lấy tập liên kết, so. Cần quyền đọc ổ. Trả văn bản số đếm.
pub fn so_khop_tai_cho(o: &str) -> Result<String, String> {
    let hv = mo_o(o, 0).map_err(|e| format!("mo_o loi={e}"))?;
    let jd = nhat_ky::hoi(&hv).map_err(|e| format!("hoi_nhat_ky loi={e}"))?;
    let (mut b, tk) = mft::lap_tu_mft(o)?;
    b.ma_nk = jd.id;
    b.usn = jd.next;
    let mut dem = vec![0u8; 1 << 20];
    let mut ng = NguonFsctl::moi(&hv);
    let bk = nhat_ky::bat_kip(&mut b, &hv, &mut dem, &mut ng).map_err(|e| format!("bat_kip loi={e}"))?;
    let u0 = b.usn;
    let (en, t_enum) = so_khop::chup_enum(&hv).map_err(|e| format!("enum loi={e}"))?;
    let giu: HashSet<u32> = b.phu.keys().copied().collect();
    let (mft_lk, t_mft) = mft::lien_ket_nhieu(o, &giu, |x| b.trong_extend(x))?;
    let (cham, _) = nhat_ky::cham_toi(&hv, jd.id, u0, &mut dem).map_err(|e| format!("nhat_ky loi={e}"))?;
    let (cm, phu) = b.ds_so_khop();
    let mut kq = so_khop::so_sanh(cm, &phu, en, &cham, |x| b.trong_extend((x & IDX).min(u32::MAX as u64) as u32));
    dien_lien_ket(&b, &hv, &mft_lk, &cham, &mut kq);
    let (ws, dinh, rieng) = bo_nho_mib();
    Ok(format!(
        "o={o}\nquyen_cao={}\ndoc_mft_chuan_bi_s={:.3}\ndoc_mft_doc_s={:.3}\ndoc_mft_phan_tich_s={:.3}\ndoc_mft_tong_s={:.3}\nban_ghi_mft={}\ncay_extend_thu_muc={}\ncay_extend_bo={}\nbat_kip_ban_ghi={}\nbat_kip_{}\nthoi_gian_enum_s={t_enum:.3}\nthoi_gian_doc_mft_lien_ket_s={t_mft:.3}\nso_muc={}\nlien_ket_phu={}\nmuc_mo_coi={}\nbo_nho_mib={ws:.1}\ndinh_bo_nho_mib={dinh:.1}\nbo_nho_rieng_mib={rieng:.1}\n{}",
        if quyen_cao() { "CO" } else { "KHONG" },
        tk.chuan_bi,
        tk.doc,
        tk.phan_tich,
        tk.tong,
        tk.so_ban_ghi,
        tk.cay_extend_thu_muc,
        tk.cay_extend_bo,
        bk.so_ban_ghi,
        bk.lam_moi.van_ban(),
        b.so_muc_song,
        b.phu.values().map(|v| v.len()).sum::<usize>(),
        b.dem_mo_coi(),
        kq.van_ban()
    ))
}

/// Test record re-reading (FSCTL_GET_NTFS_FILE_RECORD) on drive `o`: for
/// up to `toi_da` records, compare the FSCTL copy with the raw on-disk read, count
/// USA forms, count reads succeeding the old / new way, names equal / different. Counts only.
/// Kiểm cách đọc lại bản ghi (FSCTL_GET_NTFS_FILE_RECORD) trên ổ `o`: với
/// tối đa `toi_da` bản ghi, so bản FSCTL trả với bản đọc thô trên đĩa, đếm
/// dạng USA, đếm cách cũ / cách mới đọc được, tên giống / khác. Chỉ số đếm.
pub fn kiem_doc_lai(o: &str, toi_da: usize) -> Result<String, String> {
    use crate::ntfs::{dang_usa, parse_record, parse_record_fsctl, parse_record_linh_hoat, DangUsa};
    let t = Instant::now();
    let hv = mo_o(o, 0).map_err(|e| format!("mo_o loi={e}"))?;
    let hs = mo_o(o, NO_BUF).map_err(|e| format!("mo_o_tho loi={e}"))?;
    let mut tkm = mft::ThongKeMft::default();
    let bc = mft::bo_cuc(&hs, &mut tkm)?;
    let n = ((bc.tong / bc.rs as u64) as usize).min(toi_da);
    let mut ng = NguonFsctl::moi(&hv);
    use crate::nhat_ky::NguonBanGhi;
    let mut dem: HashMap<&'static str, u64> = HashMap::new();
    let mut loi_ma: std::collections::BTreeMap<u32, u64> = Default::default();
    let mut cong = |k: &'static str| *dem.entry(k).or_default() += 1;
    for idx in 0..n as u64 {
        match ng.doc(idx) {
            Err(e) => {
                *loi_ma.entry(e).or_default() += 1;
                continue;
            }
            Ok(None) => {
                cong("khong_dung");
                continue;
            }
            Ok(Some(r)) => {
                cong("fsctl_doc_duoc");
                match dang_usa(&r) {
                    Ok(DangUsa::Tho) => cong("dang_tho"),
                    Ok(DangUsa::DaApKhop) => cong("dang_da_ap_usa_khop"),
                    Ok(DangUsa::DaApUsaCu) => cong("dang_da_ap_usa_cu"),
                    Err(_) => cong("usa_ngoai_pham_vi"),
                }
                let mut a = r.clone();
                let cu = parse_record_linh_hoat(&mut a, idx);
                let mut m = r.clone();
                let (moi, _) = parse_record_fsctl(&mut m, idx);
                cong(if cu.ok { "cach_cu_doc_duoc" } else { "cach_cu_khong_doc" });
                cong(if moi.ok { "cach_moi_doc_duoc" } else { "cach_moi_khong_doc" });
                if let Some(vo) = bc.vi_tri(idx) {
                    if let Ok(mut tho) = doc_tai(&hs, vo, bc.rs) {
                        let d = parse_record(&mut tho, idx);
                        if d.ok && moi.ok {
                            cong(if d.names == moi.names && d.seq == moi.seq { "ten_giong_ban_tren_dia" } else { "ten_khac_ban_tren_dia" });
                        }
                    }
                }
                if moi.ok && moi.names.iter().filter(|x| x.ns != crate::ntfs::NS_DOS).count() >= 2 {
                    cong("nhieu_lien_ket");
                }
            }
        }
    }
    let mut k: Vec<_> = dem.into_iter().collect();
    k.sort();
    let mut s = format!("o={o}\nquyen_cao={}\nso_ban_ghi_thu={n}\n", if quyen_cao() { "CO" } else { "KHONG" });
    for (a, b) in k {
        s.push_str(&format!("{a}={b}\n"));
    }
    s.push_str(&format!("loi_fsctl_ma={}\n", if loi_ma.is_empty() { "-".to_string() } else { loi_ma.iter().map(|(a, b)| format!("{a}:{b}")).collect::<Vec<_>>().join(",") }));
    s.push_str(&format!("thoi_gian_s={:.3}\n", t.elapsed().as_secs_f64()));
    Ok(s)
}

/// Default data directory: next to the executable.
/// Thư mục dữ liệu mặc định: cạnh tệp chạy.
pub fn thu_muc_mac_dinh() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(std::env::temp_dir).join("chi_muc_du_lieu")
}
