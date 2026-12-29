//! The separate job window: a process of its own (`quanlytep.exe --cua-so-viec`) that runs the
//! copy / move / delete jobs the app hands over (src/viec_ngoai.rs) and shows them like TeraCopy or
//! Explorer's own dialog: speed, times, the current file, every file with its state, a question
//! when one fails. Closing the app leaves it running.
//!
//! - A quick job never shows the window; it appears once a job has run for a moment, or a file
//!   fails. It comes up without taking the keyboard from what the user is typing.
//! - Jobs touching the same drive run one after the other (two copies on one drive are slower than
//!   one at a time); "Start now" overrides. Jobs on different drives run together.
//! - The X button minimizes while something is still running; when all is done the window closes by
//!   itself after a few seconds, unless there were errors or "Keep open" is on.
//! Cửa sổ việc tách rời: một tiến trình riêng (`quanlytep.exe --cua-so-viec`) chạy các việc chép /
//! chuyển / xoá mà ứng dụng giao (src/viec_ngoai.rs) và hiện như TeraCopy hay hộp của Explorer: tốc
//! độ, thời gian, tệp đang làm, từng tệp với trạng thái, câu hỏi khi một tệp hỏng. Đóng ứng dụng thì
//! nó vẫn chạy.
//!
//! - Việc nhanh thì không hiện cửa sổ; cửa sổ chỉ hiện khi việc đã chạy một lúc, hoặc có tệp hỏng,
//!   và hiện lên mà không giành bàn phím của chỗ người dùng đang gõ.
//! - Các việc chạm cùng một ổ chạy lần lượt (hai việc chép trên một ổ thì chậm hơn làm từng việc);
//!   "Chạy luôn" thì khỏi chờ. Việc ở các ổ khác nhau chạy cùng lúc.
//! - Còn việc đang chạy thì nút X chỉ thu nhỏ; xong hết thì vài giây sau cửa sổ tự đóng, trừ khi có
//!   lỗi hoặc đang bật "Giữ cửa sổ khi xong".

use crate::tham_so::ThamSo;
use crate::viec_ngoai::{self, GiuViec, GoiViec, KetQuaViec, TinhTrang};
use crate::{cai_dat, che_do, chup, du_lieu, he_thong_mau, mot_cua_so, quy_tac_gd, ti_le, CuaSoViec, TepViecGD, Token, ViecGD, VG};
use loi::dinh_dang::{kich_thuoc, so_nhom};
use loi::ngon_ngu::tr;
use quy_tac::ap_dung::{cac_o, thung_rac};
use quy_tac::{HanhDong, KeHoach, NguoiNghe, Pha, TienDo, TraLoi};
use slint::winit_030::{winit, WinitWindowAccessor};
use slint::{ComponentHandle, Model, ModelNotify, ModelRc, ModelTracker, SharedString, Timer, TimerMode, VecModel};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const NHIP: Duration = Duration::from_millis(100);
/// A job shorter than this never shows the window. / Việc ngắn hơn chừng này không hiện cửa sổ.
const CHO_HIEN: Duration = Duration::from_millis(700);
/// The window stays this long after everything is done. / Xong hết thì cửa sổ còn ở lại chừng này.
const TU_DONG: Duration = Duration::from_secs(4);
/// The process waits this long for another job before leaving. / Tiến trình chờ thêm việc chừng này rồi thoát.
const CHO_VIEC: Duration = Duration::from_secs(20);
/// Speed samples kept for the chart (`VG.do_thi` draws 80). / Số mẫu tốc độ cho đồ thị (`VG.do_thi` vẽ 80).
const SO_MAU: usize = 80;
const MAU_MOI: Duration = Duration::from_millis(500);
/// Files listed at most; the rest are only counted. / Số tệp liệt kê tối đa; còn lại chỉ đếm.
const TEP_LIET_KE: usize = 200_000;

// ----- Listening to the working threads ----- / ----- Nghe các luồng đang làm -----

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TepTT {
    Cho,
    Dang,
    Xong,
    Hong,
}

#[derive(Debug)]
struct Tep {
    duong: PathBuf,
    co: u64,
    tt: TepTT,
    loi: String,
}

#[derive(Debug, Default)]
struct BenTrong {
    pha: Option<Pha>,
    ds: Vec<Tep>,
    /// File list entry by path hash (only for display). / Mục trong danh sách theo băm đường dẫn (chỉ để hiện).
    vi_tri: HashMap<u64, u32>,
    them: usize,
    /// Files being worked on: path, bytes done, size. / Các tệp đang làm: đường dẫn, byte xong, cỡ.
    dang: Vec<(PathBuf, u64, u64)>,
    /// Rows changed since the window last looked. / Các dòng đổi từ lần cửa sổ xem gần nhất.
    doi: Vec<u32>,
    moi_nhat: Option<u32>,
    so_loi: usize,
}

#[derive(Debug)]
struct CauHoi {
    tep: PathBuf,
    loi: String,
    tra_loi: Option<TraLoi>,
}

#[derive(Debug, Default)]
struct Nghe {
    trong: Mutex<BenTrong>,
    /// One question at a time. / Mỗi lúc một câu hỏi.
    luot: Mutex<()>,
    hoi: Mutex<Option<CauHoi>>,
    co_tra_loi: Condvar,
    bo_qua_het: AtomicBool,
}

fn khoa<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn bam(p: &Path) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    p.hash(&mut h);
    h.finish()
}

impl Nghe {
    fn dat_tt(&self, tep: &Path, tt: TepTT, loi: &str) {
        let mut t = khoa(&self.trong);
        let Some(&i) = t.vi_tri.get(&bam(tep)) else {
            t.so_loi += usize::from(tt == TepTT::Hong);
            return;
        };
        let cu = std::mem::replace(&mut t.ds[i as usize].tt, tt);
        t.ds[i as usize].loi = loi.to_string();
        match (cu == TepTT::Hong, tt == TepTT::Hong) {
            (false, true) => t.so_loi += 1,
            (true, false) => t.so_loi -= 1,
            _ => {}
        }
        t.doi.push(i);
        if tt == TepTT::Dang {
            t.moi_nhat = Some(i);
        }
    }

    fn tra_loi(&self, tl: TraLoi) {
        if let Some(h) = khoa(&self.hoi).as_mut() {
            h.tra_loi = Some(tl);
        }
        self.co_tra_loi.notify_all();
    }
}

impl NguoiNghe for Nghe {
    fn danh_sach(&self, mut tep: Vec<(PathBuf, u64)>) {
        let mut t = khoa(&self.trong);
        t.them = tep.len().saturating_sub(TEP_LIET_KE);
        tep.truncate(TEP_LIET_KE);
        t.vi_tri = tep.iter().enumerate().map(|(i, (p, _))| (bam(p), i as u32)).collect();
        t.ds = tep.into_iter().map(|(duong, co)| Tep { duong, co, tt: TepTT::Cho, loi: String::new() }).collect();
    }
    fn pha(&self, pha: Pha) {
        khoa(&self.trong).pha = Some(pha);
    }
    fn bat_dau(&self, tep: &Path, co: u64) {
        khoa(&self.trong).dang.push((tep.to_path_buf(), 0, co));
        self.dat_tt(tep, TepTT::Dang, "");
    }
    fn tien(&self, tep: &Path, xong: u64) {
        let mut t = khoa(&self.trong);
        match t.dang.iter_mut().find(|d| d.0 == tep) {
            Some(d) => d.1 = xong,
            // Comparing after the copy: the file is no longer listed as being copied.
            // So lại sau khi chép: tệp không còn trong các tệp đang chép.
            None => {
                let co = t.vi_tri.get(&bam(tep)).map(|&i| t.ds[i as usize].co).unwrap_or(0);
                t.dang = vec![(tep.to_path_buf(), xong, co)];
            }
        }
    }
    fn xong(&self, tep: &Path, loi: Option<&str>) {
        khoa(&self.trong).dang.retain(|d| d.0 != tep);
        match loi {
            None => self.dat_tt(tep, TepTT::Xong, ""),
            // Canceled by the user: not done, but not an error either.
            // Người dùng huỷ: chưa xong, nhưng cũng không phải lỗi.
            Some(l) if l == tr("canceled as requested", "đã huỷ theo yêu cầu") => self.dat_tt(tep, TepTT::Cho, ""),
            Some(l) => self.dat_tt(tep, TepTT::Hong, &loi_gon(l)),
        }
    }
    fn hoi_loi(&self, tep: &Path, loi: &str) -> TraLoi {
        let _luot = khoa(&self.luot);
        if self.bo_qua_het.load(Ordering::Relaxed) {
            return TraLoi::BoQua;
        }
        let mut h = khoa(&self.hoi);
        *h = Some(CauHoi { tep: tep.to_path_buf(), loi: loi.to_string(), tra_loi: None });
        loop {
            if let Some(tl) = h.as_ref().and_then(|c| c.tra_loi) {
                *h = None;
                return tl;
            }
            h = self.co_tra_loi.wait(h).unwrap_or_else(|e| e.into_inner());
        }
    }
}

/// Common Windows errors in plain words (Windows words them in its own language, with the full path
/// in front); any other error is kept as it is.
/// Các lỗi Windows hay gặp, nói bằng lời thường (câu của Windows theo ngôn ngữ của Windows, kèm cả
/// đường dẫn dài); lỗi khác thì giữ nguyên câu.
fn loi_gon(l: &str) -> String {
    let ma = l.rsplit_once("(os error ").and_then(|(_, s)| s.split(')').next()?.parse::<u32>().ok());
    match ma {
        Some(5) => tr("Windows denied access to it", "Windows không cho phép truy cập tệp này"),
        Some(32 | 33) => tr("it is open in another program; close it there, then try again", "tệp đang mở trong chương trình khác; đóng ở đó rồi thử lại"),
        Some(39 | 112) => tr("the destination drive is full", "ổ đích đã hết chỗ trống"),
        Some(223) => tr("the file is too large for the format of the destination drive", "tệp quá lớn so với định dạng của ổ đích"),
        Some(19) => tr("the drive is write-protected", "ổ đang khoá chống ghi"),
        Some(21 | 55 | 1167) => tr("the drive is not connected anymore", "ổ không còn kết nối"),
        Some(23 | 1117) => tr("the drive could not read or write this data; it may be failing", "ổ không đọc hay ghi được dữ liệu này; ổ có thể sắp hỏng"),
        Some(2 | 3) => tr("it is no longer there", "không còn ở chỗ cũ"),
        _ => return l.to_string(),
    }
    .to_string()
}

// ----- One job ----- / ----- Một việc -----

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrangThai {
    Cho,
    Chay,
    Xong,
}

struct ViecChay {
    ma: String,
    goi: GoiViec,
    loai: i32,
    tu: String,
    den: String,
    /// Common folder of the sources, to shorten the list. / Thư mục chung của nguồn, để danh sách gọn.
    goc: PathBuf,
    o: BTreeSet<String>,
    td: Arc<TienDo>,
    nghe: Arc<Nghe>,
    trang_thai: TrangThai,
    bat_dau: Option<Instant>,
    da_chay: Duration,
    ket_qua: Arc<Mutex<Option<KetQuaViec>>>,
    kq: Option<KetQuaViec>,
    /// Last 3 seconds, for the speed shown. / 3 giây gần nhất, cho tốc độ đang hiện.
    gan: VecDeque<(Instant, u64)>,
    toc_do: f64,
    /// Whole job, for the chart. / Cả việc, cho đồ thị.
    do_thi: Vec<f64>,
    moc: (Instant, u64),
    moi_mau: Duration,
}

/// 0 copy, 1 move, 2 delete. / 0 chép, 1 chuyển, 2 xoá.
fn loai(kh: &KeHoach) -> i32 {
    let co = |f: fn(&HanhDong) -> bool| kh.buoc.iter().any(|b| f(&b.hanh_dong));
    if co(|h| matches!(h, HanhDong::Chep { .. })) {
        0
    } else if co(|h| matches!(h, HanhDong::Chuyen { .. })) {
        1
    } else {
        2
    }
}

impl ViecChay {
    fn moi(ma: String, goi: GoiViec) -> ViecChay {
        let loai = loai(&goi.ke_hoach);
        // Sources of the steps that matter (not the replaced files sent to the Recycle Bin).
        // Nguồn của các bước chính (không tính tệp bị thay đưa vào Thùng rác).
        let nguon: Vec<&PathBuf> = goi
            .ke_hoach
            .buoc
            .iter()
            .filter_map(|b| match &b.hanh_dong {
                HanhDong::Chep { tu, .. } | HanhDong::Chuyen { tu, .. } => Some(tu),
                HanhDong::VaoThungRac { duong } | HanhDong::XoaVinhVien { duong } if loai == 2 => Some(duong),
                _ => None,
            })
            .collect();
        let goc = nguon.first().and_then(|p| p.parent()).map(Path::to_path_buf).unwrap_or_default();
        let mot_noi = nguon.iter().all(|p| p.parent() == Some(goc.as_path()));
        let tu = if mot_noi { goc.display().to_string() } else { loi::trf!("{} and other places", "{} và nơi khác", goc.display()) };
        let den = match loai {
            2 if goi.ke_hoach.buoc.iter().all(|b| matches!(b.hanh_dong, HanhDong::VaoThungRac { .. })) => tr("Recycle Bin", "Thùng rác").to_string(),
            2 => String::new(),
            _ => goi.thu_muc.display().to_string(),
        };
        let nghe = Arc::new(Nghe::default());
        let td = Arc::new(TienDo { nghe: Some(nghe.clone()), ..Default::default() });
        let gio = Instant::now();
        ViecChay {
            o: cac_o(&goi.ke_hoach),
            ma,
            goi,
            loai,
            tu,
            den,
            goc: if mot_noi { goc } else { PathBuf::new() },
            td,
            nghe,
            trang_thai: TrangThai::Cho,
            bat_dau: None,
            da_chay: Duration::ZERO,
            ket_qua: Default::default(),
            kq: None,
            gan: VecDeque::new(),
            toc_do: 0.0,
            do_thi: Vec::new(),
            moc: (gio, 0),
            moi_mau: MAU_MOI,
        }
    }

    fn so(&self) -> (u64, u64, u64, u64) {
        let doc = |a: &std::sync::atomic::AtomicU64| a.load(Ordering::Relaxed);
        (doc(&self.td.xong), doc(&self.td.tong), doc(&self.td.muc_xong), doc(&self.td.muc_tong))
    }

    /// Work done and in total, for the percentage, the speed and the time left: bytes copied and
    /// compared, or files when nothing is copied.
    /// Phần đã làm và tổng, để tính phần trăm, tốc độ, thời gian còn lại: byte chép và so lại, hoặc
    /// số tệp khi không chép gì.
    fn khoi(&self) -> (u64, u64) {
        let (xong, tong, muc, muc_tong) = self.so();
        if tong > 0 {
            (xong + self.td.kiem_xong.load(Ordering::Relaxed), tong + self.td.kiem_tong.load(Ordering::Relaxed))
        } else {
            (muc, muc_tong)
        }
    }

    fn phan(&self) -> f32 {
        let (xong, tong) = self.khoi();
        match (self.trang_thai, tong) {
            (TrangThai::Xong, _) if self.kq.as_ref().is_some_and(|k| k.loi.is_none()) => 1.0,
            (_, 0) => 0.0,
            _ => (xong as f64 / tong as f64).min(1.0) as f32,
        }
    }

    fn tam_dung(&self) -> bool {
        self.td.tam_dung.load(Ordering::Relaxed)
    }

    fn dang_hoi(&self) -> bool {
        khoa(&self.nghe.hoi).as_ref().is_some_and(|h| h.tra_loi.is_none())
    }

    /// Failed or skipped something (canceling is the user's own choice, not an error).
    /// Có hỏng hay bỏ qua gì không (huỷ là do người dùng chọn, không phải lỗi).
    fn co_loi(&self) -> bool {
        self.kq.as_ref().is_some_and(|k| k.so_bo_qua > 0 || (k.loi.is_some() && !k.nhat_ky.da_huy))
    }

    fn da_huy(&self) -> bool {
        self.kq.as_ref().is_some_and(|k| k.nhat_ky.da_huy)
    }

    /// 0 waiting, 1 running, 2 paused, 3 done, 4 needs attention, 5 canceled.
    fn trang_thai_gd(&self) -> i32 {
        match self.trang_thai {
            TrangThai::Cho => 0,
            TrangThai::Chay if self.dang_hoi() => 4,
            TrangThai::Chay if self.tam_dung() => 2,
            TrangThai::Chay => 1,
            TrangThai::Xong if self.co_loi() => 4,
            TrangThai::Xong if self.da_huy() => 5,
            TrangThai::Xong => 3,
        }
    }

    fn chu_tinh_trang(&self) -> String {
        match (self.trang_thai, self.trang_thai_gd()) {
            (TrangThai::Cho, _) => tr("Waiting", "Đang chờ").into(),
            (TrangThai::Chay, 4) => tr("Needs you", "Cần bạn chọn").into(),
            (TrangThai::Chay, 2) => tr("Paused", "Tạm dừng").into(),
            (TrangThai::Chay, _) => format!("{}%", (self.phan() * 100.0) as u32),
            (TrangThai::Xong, 4) => tr("Has errors", "Có lỗi").into(),
            (TrangThai::Xong, 5) => tr("Canceled", "Đã huỷ").into(),
            (TrangThai::Xong, _) => tr("Done", "Đã xong").into(),
        }
    }

    fn chay(&mut self) {
        self.trang_thai = TrangThai::Chay;
        let gio = Instant::now();
        self.bat_dau = Some(gio);
        self.moc = (gio, 0);
        let (kh, td, kq, mo_ta, ma) = (self.goi.ke_hoach.clone(), self.td.clone(), self.ket_qua.clone(), self.goi.mo_ta.clone(), self.ma.clone());
        let tm_nhat_ky = du_lieu::duong("nhat_ky");
        std::thread::spawn(move || {
            let nk = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| quy_tac::ap_dung_voi(&kh, &td)));
            let ra = match nk {
                Ok(nk) => {
                    let tep = if nk.hoan_tac_duoc() { tm_nhat_ky.and_then(|tm| quy_tac_gd::luu_nhat_ky(&tm, &nk, &mo_ta).ok()) } else { None };
                    KetQuaViec { loi: nk.loi.as_ref().map(|l| (l.chi_so, l.thong_bao.clone())), so_bo_qua: td.so_bo_qua(), tep_nhat_ky: tep, nhat_ky: nk }
                }
                Err(_) => KetQuaViec { loi: Some((0, tr("internal error", "lỗi bên trong chương trình").into())), ..Default::default() },
            };
            if let Some(tm) = viec_ngoai::thu_muc() {
                let _ = viec_ngoai::ghi_tron(&tm.join(format!("{ma}.xong")), &ra.ghi());
                for duoi in ["dang", "tt"] {
                    let _ = std::fs::remove_file(tm.join(format!("{ma}.{duoi}")));
                }
            }
            *khoa(&kq) = Some(ra);
        });
    }

    fn huy(&mut self) {
        self.td.huy.store(true, Ordering::Relaxed);
        self.td.tam_dung.store(false, Ordering::Relaxed);
        self.nghe.tra_loi(TraLoi::Dung);
        if self.trang_thai == TrangThai::Cho {
            // Never started: runs straight through as canceled, so the app still gets its answer.
            // Chưa bắt đầu: chạy thẳng qua ở dạng đã huỷ, để ứng dụng vẫn nhận được trả lời.
            self.chay();
        }
    }

    fn doi_tam_dung(&self) {
        if self.trang_thai == TrangThai::Chay {
            self.td.tam_dung.fetch_xor(true, Ordering::Relaxed);
        }
    }

    /// Measures; returns `true` when the job has just finished.
    /// Đo; trả `true` khi việc vừa xong.
    fn do_nhip(&mut self) -> bool {
        if self.trang_thai != TrangThai::Chay {
            return false;
        }
        let gio = Instant::now();
        self.da_chay = self.bat_dau.map(|b| gio - b).unwrap_or_default();
        let xong = self.khoi().0;
        if self.tam_dung() || self.dang_hoi() {
            self.gan.clear();
            self.toc_do = 0.0;
            self.moc = (gio, xong);
        } else {
            self.gan.push_back((gio, xong));
            while self.gan.front().is_some_and(|(l, _)| gio - *l > Duration::from_secs(3)) {
                self.gan.pop_front();
            }
            if let Some((l, x)) = self.gan.front() {
                let giay = (gio - *l).as_secs_f64();
                if giay >= 0.3 {
                    self.toc_do = xong.saturating_sub(*x) as f64 / giay;
                }
            }
            let qua = gio - self.moc.0;
            if qua >= self.moi_mau {
                self.do_thi.push(xong.saturating_sub(self.moc.1) as f64 / qua.as_secs_f64());
                self.moc = (gio, xong);
                if self.do_thi.len() >= SO_MAU {
                    // Full: halve the samples, so the chart always covers the whole job.
                    // Đầy: gộp đôi các mẫu, để đồ thị luôn phủ cả việc.
                    self.do_thi = self.do_thi.chunks(2).map(|c| c.iter().sum::<f64>() / c.len() as f64).collect();
                    self.moi_mau *= 2;
                }
            }
        }
        let kq = khoa(&self.ket_qua).take();
        let vua_xong = kq.is_some();
        if vua_xong {
            self.kq = kq;
            self.trang_thai = TrangThai::Xong;
        }
        vua_xong
    }

    fn tinh_trang(&self) -> TinhTrang {
        let (xong, tong, muc, muc_tong) = self.so();
        TinhTrang { pid: std::process::id(), cho: self.trang_thai == TrangThai::Cho, tam_dung: self.tam_dung(), byte: (xong.min(tong), tong), muc: (muc.min(muc_tong), muc_tong) }
    }

    fn tong_ket(&self) -> String {
        let Some(k) = &self.kq else { return String::new() };
        let (xong, _, muc, _) = self.so();
        let luc = if self.da_chay.as_secs() == 0 { tr("less than a second", "chưa đầy một giây").to_string() } else { dong_ho(self.da_chay.as_secs()) };
        let giay = self.da_chay.as_secs_f64().max(0.001);
        let lam = muc.saturating_sub(k.so_bo_qua as u64);
        let so = if lam == 1 { loi::trf!("1 file", "1 tệp") } else { loi::trf!("{} files", "{} tệp", so_nhom(lam)) };
        let mut cau = if k.nhat_ky.da_huy {
            loi::trf!("Canceled after {luc}. ", "Đã huỷ sau {luc}. ")
        } else if let Some((_, l)) = &k.loi {
            loi::trf!("Stopped: {}. ", "Đã dừng: {}. ", loi_gon(l))
        } else {
            let toc = kich_thuoc((xong as f64 / giay) as u64);
            match (self.loai, xong) {
                (0, _) => loi::trf!("Copied {so} ({}) in {luc}, {toc}/s on average. ", "Đã chép {so} ({}) trong {luc}, trung bình {toc}/giây. ", kich_thuoc(xong)),
                (1, 0) => loi::trf!("Moved {so} in {luc}. ", "Đã chuyển {so} trong {luc}. "),
                (1, _) => loi::trf!("Moved {so} ({}) in {luc}, {toc}/s on average. ", "Đã chuyển {so} ({}) trong {luc}, trung bình {toc}/giây. ", kich_thuoc(xong)),
                _ => loi::trf!("Deleted {so} in {luc}. ", "Đã xoá {so} trong {luc}. "),
            }
        };
        if k.so_bo_qua > 0 {
            cau += &loi::trf!("Skipped: {}. ", "Bỏ qua: {}. ", k.so_bo_qua);
            if self.loai == 1 && xong > 0 {
                cau += tr("Folders with a skipped file were copied but kept at the source. ", "Thư mục có tệp bị bỏ qua thì đã chép sang, bản ở chỗ cũ vẫn giữ nguyên. ");
            }
        }
        cau.trim_end().to_string()
    }
}

fn hoa_dau(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|d| d.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// 83 → "1:23", 3723 → "1:02:03".
fn dong_ho(giay: u64) -> String {
    let (g, p, s) = (giay / 3600, giay % 3600 / 60, giay % 60);
    if g > 0 { format!("{g}:{p:02}:{s:02}") } else { format!("{p}:{s:02}") }
}

/// Which waiting jobs may start now: in order, each only when no running job (nor an earlier
/// waiting one) uses a drive it needs. `viec`: (waiting, occupies its drives, drives).
/// Việc đang chờ nào được chạy ngay: theo thứ tự, mỗi việc chỉ chạy khi không việc đang chạy nào (hay
/// việc chờ đứng trước) dùng ổ nó cần. `viec`: (đang chờ, đang chiếm ổ, các ổ).
fn duoc_chay(viec: &[(bool, bool, &BTreeSet<String>)]) -> Vec<usize> {
    let mut ban: BTreeSet<&String> = viec.iter().filter(|v| v.1).flat_map(|v| v.2).collect();
    let mut ra = Vec::new();
    for (i, (cho, _, o)) in viec.iter().enumerate() {
        if *cho {
            if o.iter().all(|x| !ban.contains(x)) {
                ra.push(i);
            }
            ban.extend(o.iter());
        }
    }
    ra
}

// ----- File list, rows made on demand ----- / ----- Danh sách tệp, dòng nào hiện mới dựng dòng đó -----

#[derive(Default)]
struct DsTep {
    nguon: RefCell<Option<(Arc<Nghe>, PathBuf)>>,
    /// Only the failed files, by index (`None`: all). / Chỉ các tệp hỏng, theo chỉ số (`None`: tất cả).
    loc: RefCell<Option<Vec<u32>>>,
    so: Cell<usize>,
    bao: ModelNotify,
}

impl DsTep {
    fn dat(&self, nghe: Arc<Nghe>, goc: PathBuf, chi_loi: bool) {
        {
            let mut t = khoa(&nghe.trong);
            t.doi.clear();
            let loc = chi_loi.then(|| (0..t.ds.len() as u32).filter(|&i| t.ds[i as usize].tt == TepTT::Hong).collect::<Vec<_>>());
            self.so.set(loc.as_ref().map_or(t.ds.len(), Vec::len));
            *self.loc.borrow_mut() = loc;
        }
        *self.nguon.borrow_mut() = Some((nghe, goc));
        self.bao.reset();
    }

    /// Redraws only the rows that changed. / Chỉ vẽ lại các dòng đã đổi.
    fn cap_nhat(&self) {
        let Some((nghe, goc)) = self.nguon.borrow().clone() else { return };
        let (doi, so) = {
            let mut t = khoa(&nghe.trong);
            (std::mem::take(&mut t.doi), t.ds.len())
        };
        let chi_loi = self.loc.borrow().is_some();
        if chi_loi && !doi.is_empty() || !chi_loi && so != self.so.get() {
            return self.dat(nghe, goc, chi_loi);
        }
        for i in doi {
            self.bao.row_changed(i as usize);
        }
    }
}

impl Model for DsTep {
    type Data = TepViecGD;
    fn row_count(&self) -> usize {
        self.so.get()
    }
    fn row_data(&self, hang: usize) -> Option<TepViecGD> {
        let i = match self.loc.borrow().as_ref() {
            Some(l) => *l.get(hang)? as usize,
            None => hang,
        };
        let (nghe, goc) = self.nguon.borrow().clone()?;
        let t = khoa(&nghe.trong);
        let tep = t.ds.get(i)?;
        let cha = tep.duong.parent().unwrap_or(Path::new(""));
        let noi = if goc.as_os_str().is_empty() { cha } else { cha.strip_prefix(&goc).unwrap_or(cha) };
        Some(TepViecGD {
            ten: quy_tac_gd::ten(&tep.duong).into(),
            noi: noi.to_string_lossy().as_ref().into(),
            co: if tep.co > 0 { kich_thuoc(tep.co).into() } else { SharedString::new() },
            trang_thai: match tep.tt {
                TepTT::Cho => 0,
                TepTT::Dang => 1,
                TepTT::Xong => 2,
                TepTT::Hong => 3,
            },
            loi: tep.loi.as_str().into(),
        })
    }
    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.bao
    }
}

// ----- The window ----- / ----- Cửa sổ -----

struct BoViec {
    ui: CuaSoViec,
    giu: Option<GiuViec>,
    viec: Vec<ViecChay>,
    chon: usize,
    ds: Rc<DsTep>,
    dai: Rc<VecModel<ViecGD>>,
    chi_loi: bool,
    giu_mo: bool,
    hien: bool,
    ngam: bool,
    tep_chup: Option<PathBuf>,
    so_chup: u32,
    nhip: u64,
    /// Since when nothing has been running. / Từ lúc nào không còn việc nào chạy.
    ranh_tu: Instant,
    thuc: bool,
    /// Jobs waiting for the user or ended with errors. / Số việc chờ người dùng hoặc xong mà có lỗi.
    can_nguoi: usize,
    cao_gon: f32,
    thanh_tac_vu: Option<windows::Win32::UI::Shell::ITaskbarList3>,
}

thread_local! {
    static BO: RefCell<Option<BoViec>> = const { RefCell::new(None) };
}

fn voi(f: impl FnOnce(&mut BoViec)) {
    BO.with(|b| {
        if let Ok(mut b) = b.try_borrow_mut() {
            if let Some(b) = b.as_mut() {
                f(b);
            }
        }
    });
}

pub fn chay(tham_so: ThamSo) -> Result<(), String> {
    let ngam = tham_so.tu_dong();
    // Started by the app: the real data folder unless told otherwise.
    // Ứng dụng gọi: dùng thư mục dữ liệu thật, trừ khi được chỉ nơi khác.
    du_lieu::dat(tham_so.thu_muc_du_lieu());
    ti_le::khoi_dau();
    mot_cua_so::dat_cau_hinh(mot_cua_so::CauHinh { tu_dong: ngam, ten_phien: tham_so.ten_phien.clone(), du_lieu: tham_so.du_lieu.clone() });
    // Another job window is already there: it sees the new job by itself.
    // Đã có cửa sổ việc: nó tự thấy việc mới.
    let Some(giu) = GiuViec::moi() else { return Ok(()) };
    // Left over from a job window that was killed: never run them again by themselves.
    // Sót lại của một cửa sổ việc bị tắt ngang: không bao giờ tự chạy lại.
    che_do::chon_nen_viec(&tham_so)?;
    let ui = CuaSoViec::new().map_err(|e| format!("Không dựng được cửa sổ việc: {e}"))?;
    let vg = ui.global::<VG>();
    let co = |k: &str| du_lieu::doc_cai_dat(k).map(|v| v == "co");
    vg.set_mo_rong(co("viec_danh_sach").unwrap_or(true));
    let giu_mo = co("viec_giu_mo").unwrap_or(false);
    vg.set_giu_mo(giu_mo);
    let (ds, dai) = (Rc::new(DsTep::default()), Rc::new(VecModel::default()));
    vg.set_tep(ModelRc::from(ds.clone()));
    vg.set_viec(ModelRc::from(dai.clone()));
    ap_mau(&ui);

    vg.on_chon_viec(|i| voi(|b| b.dat_chon(i.max(0) as usize)));
    vg.on_tam_dung(|| voi(|b| if let Some(v) = b.viec.get(b.chon) { v.doi_tam_dung() }));
    vg.on_huy(|| voi(|b| { let i = b.chon; if let Some(v) = b.viec.get_mut(i) { v.huy() } }));
    vg.on_chay_luon(|| voi(|b| { let i = b.chon; if let Some(v) = b.viec.get_mut(i).filter(|v| v.trang_thai == TrangThai::Cho) { v.chay() } }));
    vg.on_tra_loi(|k| {
        voi(|b| {
            let Some(v) = b.viec.get(b.chon) else { return };
            if k == 2 {
                v.nghe.bo_qua_het.store(true, Ordering::Relaxed);
            }
            v.nghe.tra_loi(match k {
                0 => TraLoi::ThuLai,
                1 | 2 => TraLoi::BoQua,
                _ => TraLoi::Dung,
            });
        })
    });
    vg.on_doi_mo_rong(|| voi(BoViec::doi_mo_rong));
    vg.on_doi_giu_mo(|| {
        voi(|b| {
            b.giu_mo = !b.giu_mo;
            b.ui.global::<VG>().set_giu_mo(b.giu_mo);
            let _ = du_lieu::ghi_cai_dat("viec_giu_mo", if b.giu_mo { "co" } else { "khong" });
        })
    });
    vg.on_doi_chi_loi(|| voi(|b| { b.chi_loi = !b.chi_loi; b.dat_chon(b.chon) }));
    vg.on_mo_noi_den(|| voi(|b| b.mo_noi_den()));
    vg.on_dong(|| voi(BoViec::dong_viec));
    ui.window().on_close_requested(|| {
        voi(|b| {
            if b.con_viec() {
                // The jobs go on: stay on the taskbar, within reach.
                // Việc vẫn chạy tiếp: ở lại thanh tác vụ để còn mở ra xem được.
                b.ui.window().set_minimized(true);
            } else {
                b.thoat();
            }
        });
        slint::CloseRequestResponse::KeepWindowShown
    });

    BO.with(|b| {
        *b.borrow_mut() = Some(BoViec {
            ui,
            giu: Some(giu),
            viec: Vec::new(),
            chon: 0,
            ds,
            dai,
            chi_loi: false,
            giu_mo,
            hien: false,
            ngam,
            tep_chup: tham_so.tu_chup.clone(),
            so_chup: 0,
            nhip: 0,
            ranh_tu: Instant::now(),
            thuc: false,
            can_nguoi: 0,
            cao_gon: 0.0,
            thanh_tac_vu: None,
        })
    });
    let hen = Timer::default();
    hen.start(TimerMode::Repeated, NHIP, || voi(BoViec::nhip));
    voi(BoViec::nhip);
    let kq = slint::run_event_loop_until_quit().map_err(|e| format!("Vòng lặp cửa sổ việc dừng vì lỗi: {e}"));
    drop(hen);
    // Taken out first, so nothing runs while the window is being torn down.
    // Lấy ra trước, để không gì chạy trong lúc gỡ cửa sổ.
    let bo = BO.with(|b| b.borrow_mut().take());
    drop(bo);
    kq
}

/// Colors, fonts, language: the same choices as the app (solid background, since the frame is Windows').
/// Màu, phông, ngôn ngữ: đúng lựa chọn của ứng dụng (nền đặc, vì khung là của Windows).
fn ap_mau(ui: &CuaSoViec) {
    let cd = cai_dat::CaiDat::doc();
    cai_dat::ap_ngon_ngu(cd.ngon_ngu);
    let token = ui.global::<Token>();
    he_thong_mau::chon_phong_token(&token);
    token.set_che_do_mau(cd.che_do_mau);
    token.set_mat_do(cd.mat_do);
    token.set_vien_mot_mau(cd.vien_mot_mau);
    token.set_chat_lieu(3);
    he_thong_mau::ap_dung_token(&token, cd.nhan_ehd);
    he_thong_mau::ap_dung_tiep_can_token(&token);
    let toi = token.get_toi();
    ui.window().with_winit_window(|w| w.set_theme(Some(if toi { winit::window::Theme::Dark } else { winit::window::Theme::Light })));
}

impl BoViec {
    fn con_viec(&self) -> bool {
        self.viec.iter().any(|v| v.trang_thai != TrangThai::Xong)
    }

    fn dat_chon(&mut self, i: usize) {
        self.chon = i.min(self.viec.len().saturating_sub(1));
        if let Some(v) = self.viec.get(self.chon) {
            self.ds.dat(v.nghe.clone(), v.goc.clone(), self.chi_loi);
        }
        self.ve();
    }

    fn doi_mo_rong(&mut self) {
        let vg = self.ui.global::<VG>();
        let moi = !vg.get_mo_rong();
        vg.set_mo_rong(moi);
        let _ = du_lieu::ghi_cai_dat("viec_danh_sach", if moi { "co" } else { "khong" });
        self.dat_co(true);
    }

    /// Window height follows its content: exact without the list, at least enough with it.
    /// Chiều cao cửa sổ theo nội dung: vừa khít khi không có danh sách, có danh sách thì ít nhất đủ chỗ.
    fn dat_co(&mut self, ep: bool) {
        let gon = self.ui.get_cao_gon();
        let mo_rong = self.ui.global::<VG>().get_mo_rong();
        let cua_so = self.ui.window();
        if cua_so.is_maximized() || cua_so.is_minimized() || (!ep && (gon - self.cao_gon).abs() < 1.0) {
            return;
        }
        self.cao_gon = gon;
        let nay = cua_so.size().to_logical(cua_so.scale_factor());
        let cao = match (mo_rong, ep) {
            (false, _) => gon,
            (true, true) => gon + 130.0,
            (true, false) => nay.height.max(gon),
        };
        if (cao - nay.height).abs() >= 1.0 {
            cua_so.set_size(slint::LogicalSize::new(nay.width.max(1.0), cao));
        }
    }

    fn mo_noi_den(&self) {
        let Some(v) = self.viec.get(self.chon) else { return };
        let Ok(exe) = std::env::current_exe() else { return };
        let mut lenh = std::process::Command::new(exe);
        if let Some(d) = du_lieu::thu_muc().filter(|_| mot_cua_so::cau_hinh().du_lieu.is_some()) {
            lenh.arg("--du-lieu").arg(d);
        }
        let _ = lenh.arg(&v.goi.thu_muc).spawn();
    }

    /// "Close": drops the finished job; the last one closes the window.
    /// "Đóng": bỏ việc đã xong khỏi cửa sổ; việc cuối cùng thì đóng cửa sổ.
    fn dong_viec(&mut self) {
        if self.viec.get(self.chon).is_some_and(|v| v.trang_thai == TrangThai::Xong) {
            self.viec.remove(self.chon);
        }
        if self.viec.is_empty() {
            self.thoat();
        } else {
            self.dat_chon(self.chon);
        }
    }

    /// Leaves, unless a job arrived at the very last moment.
    /// Thoát, trừ khi có việc vừa tới đúng lúc này.
    fn thoat(&mut self) {
        self.giu = None;
        if !viec_ngoai::cac_tep("viec").is_empty() {
            self.giu = GiuViec::moi();
            if self.giu.is_some() {
                self.nhan_viec();
                return;
            }
        }
        if self.hien {
            let _ = self.ui.hide();
        }
        let _ = slint::quit_event_loop();
    }

    /// Takes the new jobs and the app's requests. / Nhận việc mới và lời nhờ của ứng dụng.
    fn nhan_viec(&mut self) {
        for (ma, tep) in viec_ngoai::cac_tep("viec") {
            let dang = tep.with_extension("dang");
            // Renamed first: the job is taken by exactly one side. / Đổi tên trước: việc chỉ có một bên nhận.
            if std::fs::rename(&tep, &dang).is_err() {
                continue;
            }
            let Some(goi) = std::fs::read_to_string(&dang).ok().and_then(|s| GoiViec::doc(&s)) else {
                let hong = KetQuaViec { loi: Some((0, tr("the job couldn't be read", "không đọc được việc").into())), ..Default::default() };
                let _ = viec_ngoai::ghi_tron(&dang.with_extension("xong"), &hong.ghi());
                let _ = std::fs::remove_file(&dang);
                continue;
            };
            let da_xong = self.viec.get(self.chon).is_none_or(|v| v.trang_thai == TrangThai::Xong);
            self.viec.push(ViecChay::moi(ma, goi));
            if da_xong {
                self.dat_chon(self.viec.len() - 1);
            }
        }
        let mut hien = false;
        let Some(tm) = viec_ngoai::thu_muc() else { return };
        for v in self.viec.iter_mut().filter(|v| v.trang_thai != TrangThai::Xong) {
            let co = |duoi: &str| std::fs::remove_file(tm.join(format!("{}.{duoi}", v.ma))).is_ok();
            let (huy, tam_dung) = (co("huy"), co("tam_dung"));
            hien |= co("hien");
            if tam_dung {
                v.doi_tam_dung();
            }
            if huy {
                v.huy();
            }
        }
        if hien {
            self.hien_len(true);
        }
    }

    fn nhip(&mut self) {
        self.nhip += 1;
        if self.nhip % 2 == 1 {
            self.nhan_viec();
        }
        let xep: Vec<_> = self
            .viec
            .iter()
            .map(|v| (v.trang_thai == TrangThai::Cho, v.trang_thai == TrangThai::Chay && !v.tam_dung(), &v.o))
            .collect();
        for i in duoc_chay(&xep) {
            self.viec[i].chay();
        }
        let mut can_hien = false;
        for i in 0..self.viec.len() {
            let vua_xong = self.viec[i].do_nhip();
            let v = &self.viec[i];
            can_hien |= v.dang_hoi() || (v.trang_thai == TrangThai::Chay && v.da_chay >= CHO_HIEN);
            if vua_xong && v.co_loi() {
                // The app asks by itself about items the Recycle Bin can't take.
                // Mục không vào được Thùng rác thì chính ứng dụng hỏi.
                let ung_dung_hoi = v.kq.as_ref().and_then(|k| k.loi.as_ref()).is_some_and(|(_, l)| thung_rac::la_bi_chan(l)) && viec_ngoai::ben_gui_con_song(&v.ma);
                can_hien |= !ung_dung_hoi;
            }
            if vua_xong && i == self.chon {
                if let Some(j) = self.viec.iter().position(|v| v.trang_thai == TrangThai::Chay) {
                    if !self.viec[i].co_loi() {
                        self.dat_chon(j);
                    }
                }
            }
        }
        // A question elsewhere is shown at once, unless the chosen job is asking too.
        // Việc khác đang hỏi thì hiện ngay, trừ khi việc đang chọn cũng đang hỏi.
        if self.viec.get(self.chon).is_some_and(|v| !v.dang_hoi()) {
            if let Some(j) = self.viec.iter().position(ViecChay::dang_hoi) {
                self.dat_chon(j);
            }
        }
        if self.nhip % 4 == 0 {
            if let Some(tm) = viec_ngoai::thu_muc() {
                for v in self.viec.iter().filter(|v| v.trang_thai != TrangThai::Xong) {
                    let _ = std::fs::write(tm.join(format!("{}.tt", v.ma)), v.tinh_trang().ghi());
                }
            }
        }
        let con = self.con_viec();
        self.giu_thuc(con);
        if con {
            self.ranh_tu = Instant::now();
        }
        if can_hien && !self.hien {
            self.hien_len(false);
        }
        // Minimized or behind other windows while it needs an answer: its taskbar button blinks.
        // Đang thu nhỏ hay nằm sau cửa sổ khác mà cần trả lời: nút trên thanh tác vụ nháy.
        let can_nguoi = self.viec.iter().filter(|v| v.dang_hoi() || v.co_loi()).count();
        if can_nguoi > self.can_nguoi && self.hien {
            self.nhay_nut();
        }
        self.can_nguoi = can_nguoi;
        if self.hien {
            if self.nhip % 20 == 0 {
                ap_mau(&self.ui);
            }
            self.ve();
            self.dat_co(false);
            self.chup_thu();
        }
        let ranh = self.ranh_tu.elapsed();
        let co_loi = self.viec.iter().any(ViecChay::co_loi);
        if !con && (if self.hien { !self.giu_mo && !co_loi && ranh >= TU_DONG } else { ranh >= CHO_VIEC }) {
            self.thoat();
        }
    }

    fn hwnd(&self) -> Option<windows_sys::Win32::Foundation::HWND> {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        self.ui
            .window()
            .with_winit_window(|w| match w.window_handle().ok()?.as_raw() {
                RawWindowHandle::Win32(h) => Some(h.hwnd.get() as windows_sys::Win32::Foundation::HWND),
                _ => None,
            })
            .flatten()
    }

    /// Shows the window. `goi`: the user asked for it, so it may take the foreground; otherwise it
    /// comes up above the others without taking the keyboard.
    /// Hiện cửa sổ. `goi`: người dùng bảo mở, nên được lên tiền cảnh; không thì chỉ nằm trên các cửa
    /// sổ khác mà không giành bàn phím.
    fn hien_len(&mut self, goi: bool) {
        let lan_dau = !self.hien;
        if lan_dau {
            self.hien = true;
            self.ve();
            if let Err(e) = self.ui.show() {
                eprintln!("Không hiện được cửa sổ việc: {e}");
            }
        }
        if goi {
            self.ui.window().set_minimized(false);
        }
        // The Win32 window exists only after the event loop has gone round once.
        // Cửa sổ Win32 chỉ có sau khi vòng lặp sự kiện chạy thêm một vòng.
        Timer::single_shot(Duration::from_millis(if lan_dau { 30 } else { 1 }), move || {
            voi(|b| {
                if lan_dau {
                    ap_mau(&b.ui);
                    b.dat_co(true);
                }
                if !b.ngam {
                    b.dua_len(lan_dau, goi);
                }
            })
        });
    }

    fn dua_len(&self, lan_dau: bool, goi: bool) {
        use windows_sys::Win32::Foundation::RECT;
        use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let Some(h) = self.hwnd() else { return };
        // SAFETY: our own window on this thread; pointers to local variables.
        // SAFETY: cửa sổ của mình trên luồng này; con trỏ tới biến cục bộ.
        unsafe {
            let mut co = SWP_NOACTIVATE | SWP_NOSIZE;
            let (mut x, mut y) = (0, 0);
            let z = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            let (mut r, mut mi) = (z, MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, rcMonitor: z, rcWork: z, dwFlags: 0 });
            // First time: middle of the screen the user is working on.
            // Lần đầu: giữa màn hình người dùng đang làm việc.
            if lan_dau && GetWindowRect(h, &mut r) != 0 && GetMonitorInfoW(MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY), &mut mi) != 0 {
                let w = mi.rcWork;
                x = w.left + (w.right - w.left - (r.right - r.left)).max(0) / 2;
                y = w.top + (w.bottom - w.top - (r.bottom - r.top)).max(0) / 2;
            } else {
                co |= SWP_NOMOVE;
            }
            // Topmost and back: above the current window, without activation.
            // Lên trên cùng rồi thôi: nằm trên cửa sổ đang dùng mà không kích hoạt.
            SetWindowPos(h, HWND_TOPMOST, x, y, 0, 0, co);
            SetWindowPos(h, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOMOVE);
            if goi {
                SetForegroundWindow(h);
            }
        }
    }

    fn nhay_nut(&self) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{FlashWindowEx, FLASHWINFO, FLASHW_TIMERNOFG, FLASHW_TRAY};
        if self.ngam {
            return;
        }
        let Some(hwnd) = self.hwnd() else { return };
        let tin = FLASHWINFO { cbSize: std::mem::size_of::<FLASHWINFO>() as u32, hwnd, dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG, uCount: 3, dwTimeout: 0 };
        // SAFETY: our own window, pointer to a local variable. / SAFETY: cửa sổ của mình, con trỏ tới biến cục bộ.
        unsafe { FlashWindowEx(&tin) };
    }

    /// The PC does not fall asleep in the middle of a job. / Máy không tự ngủ giữa lúc đang làm.
    fn giu_thuc(&mut self, bat: bool) {
        use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};
        if bat != self.thuc {
            self.thuc = bat;
            // SAFETY: only sets a flag for this thread. / SAFETY: chỉ đặt cờ cho luồng này.
            unsafe { SetThreadExecutionState(if bat { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS }) };
        }
    }

    /// Progress on the taskbar button. / Tiến độ trên nút ở thanh tác vụ.
    fn ve_thanh_tac_vu(&mut self, trang_thai: i32, phan: f32) {
        use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
        use windows::Win32::UI::Shell::{ITaskbarList3, TaskbarList, TBPF_ERROR, TBPF_NOPROGRESS, TBPF_NORMAL, TBPF_PAUSED};
        if self.ngam {
            return;
        }
        let Some(h) = self.hwnd() else { return };
        let h = windows::Win32::Foundation::HWND(h as _);
        // SAFETY: COM is initialized on this thread by winit; the window is ours.
        // SAFETY: winit đã khởi tạo COM trên luồng này; cửa sổ là của mình.
        unsafe {
            if self.thanh_tac_vu.is_none() {
                self.thanh_tac_vu = CoCreateInstance::<_, ITaskbarList3>(&TaskbarList, None, CLSCTX_INPROC_SERVER).ok().filter(|t| t.HrInit().is_ok());
            }
            let Some(t) = &self.thanh_tac_vu else { return };
            let _ = t.SetProgressState(h, match trang_thai { 4 => TBPF_ERROR, 2 => TBPF_PAUSED, 1 => TBPF_NORMAL, _ => TBPF_NOPROGRESS });
            if matches!(trang_thai, 1 | 2 | 4) {
                let _ = t.SetProgressValue(h, (phan * 1000.0) as u64, 1000);
            }
        }
    }

    /// Test runs: a picture every second. / Chạy thử: mỗi giây một ảnh.
    fn chup_thu(&mut self) {
        if let Some(tep) = self.tep_chup.clone().filter(|_| self.nhip % 10 == 0) {
            self.so_chup += 1;
            let ten = format!("{}_{:02}.png", tep.file_stem().unwrap_or_default().to_string_lossy(), self.so_chup);
            if let Err(e) = chup::chup_cua_so(self.ui.window(), &tep.with_file_name(ten), None) {
                eprintln!("{e}");
            }
        }
    }

    fn ve(&mut self) {
        for (i, v) in self.viec.iter().enumerate() {
            let m = ViecGD { loai: v.loai, ten: v.goi.mo_ta.as_str().into(), tinh_trang: v.chu_tinh_trang().into(), phan: v.phan(), trang_thai: v.trang_thai_gd() };
            match self.dai.row_data(i) {
                Some(cu) if cu == m => {}
                Some(_) => self.dai.set_row_data(i, m),
                None => self.dai.push(m),
            }
        }
        while self.dai.row_count() > self.viec.len() {
            self.dai.remove(self.dai.row_count() - 1);
        }
        self.ds.cap_nhat();
        let Some(v) = self.viec.get(self.chon) else { return };
        let vg = self.ui.global::<VG>();
        let tt = v.trang_thai_gd();
        let phan = v.phan();
        vg.set_chon(self.chon as i32);
        vg.set_loai(v.loai);
        vg.set_trang_thai(tt);
        vg.set_ten(v.goi.mo_ta.as_str().into());
        vg.set_tu(v.tu.as_str().into());
        vg.set_den(v.den.as_str().into());
        vg.set_co_noi_den(v.loai != 2);
        vg.set_phan(phan);
        let chu = v.chu_tinh_trang();
        vg.set_tieu_de(format!("{chu} · {}", v.goi.mo_ta).into());
        let phan_tram = if v.trang_thai == TrangThai::Chay { format!("{}%", (phan * 100.0) as u32) } else { chu };
        vg.set_phan_tram(phan_tram.into());

        let (xong, tong, muc, muc_tong) = v.so();
        let theo_byte = tong > 0;
        let toc = |v: f64| if theo_byte { loi::trf!("{}/s", "{}/giây", kich_thuoc(v as u64)) } else { loi::trf!("{} files/s", "{} tệp/giây", so_nhom(v.round() as u64)) };
        let cao_nhat = v.do_thi.iter().copied().fold(0.0, f64::max);
        // Two samples at least: a quick job has no chart. / Ít nhất hai mẫu: việc chớp nhoáng thì không vẽ.
        let ve_do_thi = v.do_thi.len() >= 2 && cao_nhat > 0.0;
        let do_thi: Vec<f32> = if ve_do_thi { v.do_thi.iter().map(|d| (d / cao_nhat) as f32).collect() } else { Vec::new() };
        vg.set_do_thi(ModelRc::new(VecModel::from(do_thi)));
        let trung_binh = v.khoi().0 as f64 / v.da_chay.as_secs_f64().max(0.001);
        vg.set_toc_do(match v.trang_thai {
            TrangThai::Xong if v.da_huy() => String::new(),
            TrangThai::Xong => loi::trf!("Average {}", "Trung bình {}", toc(trung_binh)),
            _ if tt == 2 => tr("Paused", "Đang tạm dừng").to_string(),
            _ => toc(v.toc_do),
        }.into());
        vg.set_toc_do_cao(loi::trf!("Peak {}", "Cao nhất {}", toc(cao_nhat)).into());
        vg.set_dung_luong(if theo_byte { format!("{} / {}", kich_thuoc(xong.min(tong)), kich_thuoc(tong)).into() } else { SharedString::new() });
        vg.set_so_tep(if muc_tong > 0 { format!("{} / {}", so_nhom(muc.min(muc_tong)), so_nhom(muc_tong)).into() } else { SharedString::new() });
        vg.set_da_chay(if v.trang_thai == TrangThai::Cho { SharedString::new() } else { dong_ho(v.da_chay.as_secs()).into() });
        let (lam, tat_ca) = v.khoi();
        // The first seconds are too jumpy to promise a time. / Vài giây đầu tốc độ còn nhảy, chưa hứa thời gian.
        let con_lai = (tt == 1 && v.toc_do >= 1.0 && v.da_chay >= Duration::from_secs(2)).then(|| (tat_ca.saturating_sub(lam) as f64 / v.toc_do).ceil() as u64);
        vg.set_con_lai(con_lai.map(dong_ho).unwrap_or_default().into());

        {
            let t = khoa(&v.nghe.trong);
            let dau = t.dang.last();
            let (chu, phu, phan_tep) = match (t.pha, dau) {
                _ if v.trang_thai != TrangThai::Chay => (String::new(), String::new(), -1.0),
                _ if v.dang_hoi() => (tr("Waiting for your choice below", "Đang chờ bạn chọn ở khung dưới").into(), String::new(), -1.0),
                (Some(Pha::Dem) | None, _) => (tr("Counting files…", "Đang đếm tệp…").into(), String::new(), -1.0),
                (Some(Pha::Don), _) => (tr("Cleaning up…", "Đang dọn…").into(), String::new(), -1.0),
                (Some(Pha::SoLai), Some((p, x, co))) if *co > 0 => {
                    (loi::trf!("Checking the copy: {}", "Đang so lại bản chép: {}", quy_tac_gd::ten(p)), format!("{} / {}", kich_thuoc(*x), kich_thuoc(*co)), *x as f32 / *co as f32)
                }
                (Some(Pha::SoLai), _) => (tr("Checking the copy…", "Đang so lại bản chép…").into(), String::new(), -1.0),
                (Some(Pha::Lam), Some((p, x, co))) => {
                    let phu = if t.dang.len() > 1 {
                        loi::trf!("and {} more at once", "cùng {} tệp nữa", t.dang.len() - 1)
                    } else if *co > 0 && theo_byte {
                        format!("{} / {}", kich_thuoc(*x), kich_thuoc(*co))
                    } else {
                        String::new()
                    };
                    (quy_tac_gd::ten(p), phu, if *co > 0 && t.dang.len() == 1 && theo_byte { *x as f32 / *co as f32 } else { -1.0 })
                }
                (Some(Pha::Lam), None) => (tr("Working…", "Đang làm…").into(), String::new(), -1.0),
            };
            vg.set_tep_dang(chu.into());
            vg.set_tep_dang_chu(phu.into());
            vg.set_tep_dang_phan(phan_tep);
            vg.set_tep_hien(if self.chi_loi { -1 } else { t.moi_nhat.map_or(-1, |i| i as i32) });
            vg.set_so_loi(t.so_loi as i32);
            vg.set_tep_them(if t.them > 0 { loi::trf!("…and {} more files", "…và {} tệp nữa", so_nhom(t.them as u64)) } else { String::new() }.into());
        }
        vg.set_chi_loi(self.chi_loi);
        {
            let h = khoa(&v.nghe.hoi);
            let (tep, noi, loi) = h
                .as_ref()
                .filter(|h| h.tra_loi.is_none())
                .map(|h| (quy_tac_gd::ten(&h.tep), h.tep.parent().map(|p| p.display().to_string()).unwrap_or_default(), hoa_dau(&loi_gon(&h.loi))))
                .unwrap_or_default();
            vg.set_hoi_tep(tep.into());
            vg.set_hoi_noi(noi.into());
            vg.set_hoi_loi(loi.into());
        }
        vg.set_tong_ket(v.tong_ket().into());
        vg.set_tong_ket_loi(v.co_loi());
        self.ve_thanh_tac_vu(tt, phan);
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn dong_ho_doc_duoc() {
        assert_eq!((dong_ho(0), dong_ho(83), dong_ho(3723)), ("0:00".into(), "1:23".into(), "1:02:03".into()));
    }

    #[test]
    fn loi_noi_bang_loi_thuong() {
        let l = loi_gon("không chép được sang \"F:\\a (os error x).txt\": The process cannot access the file. (os error 32)");
        assert_eq!(l, tr("it is open in another program; close it there, then try again", "tệp đang mở trong chương trình khác; đóng ở đó rồi thử lại"));
        assert_eq!(loi_gon("câu lạ"), "câu lạ");
        assert_eq!(hoa_dau("ổ đích"), "Ổ đích");
    }

    #[test]
    fn xep_hang_theo_o() {
        let o = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<BTreeSet<String>>();
        let (cd, d, ef, khong) = (o(&["c:", "d:"]), o(&["d:"]), o(&["e:", "f:"]), o(&[]));
        // D: is busy: the second waits, other drives and quick jobs start.
        // D: đang bận: việc thứ hai chờ, việc ở ổ khác và việc nhanh thì chạy.
        assert_eq!(duoc_chay(&[(false, true, &cd), (true, false, &d), (true, false, &ef), (true, false, &khong)]), [2, 3]);
        // A paused job leaves its drives free. / Việc tạm dừng không chiếm ổ.
        assert_eq!(duoc_chay(&[(false, false, &cd), (true, false, &d)]), [1]);
        // Nobody overtakes on the same drive. / Cùng ổ thì không ai vượt lên trước.
        assert_eq!(duoc_chay(&[(true, false, &cd), (true, false, &d)]), [0]);
    }

    #[test]
    fn hoi_loi_cho_tra_loi_va_bo_qua_het() {
        let n = Arc::new(Nghe::default());
        n.danh_sach(vec![(PathBuf::from(r"C:\a"), 5), (PathBuf::from(r"C:\b"), 6)]);
        let n2 = n.clone();
        let l = std::thread::spawn(move || n2.hoi_loi(Path::new(r"C:\a"), "hỏng"));
        while khoa(&n.hoi).is_none() {
            std::thread::sleep(Duration::from_millis(5));
        }
        n.bo_qua_het.store(true, Ordering::Relaxed);
        n.tra_loi(TraLoi::BoQua);
        assert_eq!(l.join().unwrap(), TraLoi::BoQua);
        assert_eq!(n.hoi_loi(Path::new(r"C:\b"), "hỏng"), TraLoi::BoQua);
        n.bat_dau(Path::new(r"C:\a"), 5);
        n.xong(Path::new(r"C:\a"), Some("hỏng"));
        n.xong(Path::new(r"C:\b"), Some("hỏng"));
        assert_eq!(khoa(&n.trong).so_loi, 2);
        n.xong(Path::new(r"C:\a"), None);
        assert_eq!(khoa(&n.trong).so_loi, 1);
    }
}
