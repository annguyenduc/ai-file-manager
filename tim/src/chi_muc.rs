//! `ChiMuc`: the public face of the crate. Holds each root's tree in an
//! `RwLock`; the background thread is the only writer, all other threads search under the read lock.
//! `ChiMuc`: mặt công khai của crate. Giữ cây của từng gốc trong một
//! `RwLock`; luồng nền là nơi duy nhất ghi, mọi luồng khác tìm dưới khoá đọc.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use crate::cap_nhat::doc_khoa;
use crate::cau_hinh::{CauHinh, KetQuaTim, MucTimThay, TrangThai};
use crate::cay::Cay;
use crate::gap::tach_tu;
use crate::o_dia;
use crate::tim_kiem::{chon_dau, quet};

/// Phase of a root (set by the background thread).
/// Pha của một gốc (do luồng nền đặt).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Pha {
    DangNap,
    LapLanDau,
    SanSang,
    DuyetLai,
    Loi(String),
}

pub(crate) struct Goc {
    /// Normalized root path ("C:" or "C:\Du an").
    /// Đường dẫn gốc đã chuẩn hoá ("C:" hoặc "C:\Du an").
    pub ten: String,
    pub cay: RwLock<Cay>,
    pub pha: Mutex<(Pha, Option<SystemTime>)>,
    /// Number of entries counted in the walk in progress.
    /// Số mục đã đếm trong lần duyệt đang chạy.
    pub tien_do: AtomicU64,
}

pub(crate) struct Chung {
    pub cac_goc: Vec<Goc>,
    pub cau_hinh: CauHinh,
    pub dung: AtomicBool,
    /// Counts status changes; used with `bao` for waiting and for the background thread to sleep.
    /// Đếm số lần đổi trạng thái; dùng cùng `bao` để chờ và để luồng nền ngủ.
    pub su_kien: Mutex<u64>,
    pub bao: Condvar,
}

impl Chung {
    pub fn dat_pha(&self, i: usize, pha: Pha) {
        {
            let mut p = self.cac_goc[i].pha.lock().unwrap_or_else(|e| e.into_inner());
            if pha == Pha::SanSang {
                p.1 = Some(SystemTime::now());
            }
            p.0 = pha;
        }
        self.bao_tin();
    }

    pub fn danh_dau_cap_nhat(&self, i: usize) {
        let mut p = self.cac_goc[i].pha.lock().unwrap_or_else(|e| e.into_inner());
        p.1 = Some(SystemTime::now());
    }

    pub fn bao_tin(&self) {
        *self.su_kien.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        self.bao.notify_all();
    }

    /// Sleep up to `t`, waking early on a stop request.
    /// Ngủ tối đa `t`, thức sớm khi có lệnh dừng.
    pub fn ngu(&self, t: Duration) {
        let g = self.su_kien.lock().unwrap_or_else(|e| e.into_inner());
        if self.dung.load(Ordering::SeqCst) {
            return;
        }
        let _ = self.bao.wait_timeout(g, t);
    }

    fn trang_thai_goc(&self, g: &Goc) -> TrangThai {
        let (pha, luc) = g.pha.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let so_muc = || doc_khoa(&g.cay).so_song;
        match pha {
            Pha::DangNap => TrangThai::DangNap,
            Pha::LapLanDau => TrangThai::DangLapLanDau { so_muc_da_dem: g.tien_do.load(Ordering::Relaxed) },
            Pha::SanSang => TrangThai::SanSang { so_muc: so_muc(), cap_nhat_luc: luc.unwrap_or_else(SystemTime::now) },
            Pha::DuyetLai => TrangThai::DangDuyetLai { so_muc: so_muc(), so_muc_da_dem: g.tien_do.load(Ordering::Relaxed) },
            Pha::Loi(l) => TrangThai::Loi(l),
        }
    }
}

/// "C:", "C:\" or "C:/": the root is a whole drive.
/// "C:", "C:\" hoặc "C:/": gốc là cả ổ đĩa.
pub(crate) fn la_ca_o(s: &str) -> bool {
    let b = s.as_bytes();
    (b.len() == 2 || (b.len() == 3 && (b[2] == b'\\' || b[2] == b'/'))) && b[0].is_ascii_alphabetic() && b[1] == b':'
}

/// File name index of one or more roots. Can be shared between threads
/// (`Send + Sync`): wrap it in an `Arc` and call `tim` from the UI thread.
/// Chỉ mục tên tệp của một hoặc nhiều gốc. Dùng chung được giữa các luồng
/// (`Send + Sync`): bọc trong `Arc` rồi gọi `tim` từ luồng giao diện.
pub struct ChiMuc {
    chung: Arc<Chung>,
    luong: Mutex<Option<JoinHandle<()>>>,
}

impl ChiMuc {
    /// Open the index and start the background thread: load the saved file and catch up from the
    /// journal, or build anew if there is none; then follow the journal continuously and save itself.
    /// Returns immediately; check progress with `trang_thai()`.
    /// Mở chỉ mục và chạy luồng nền: nạp tệp đã lưu rồi cập nhật theo nhật ký,
    /// hoặc lập mới nếu chưa có; sau đó theo nhật ký liên tục và tự lưu.
    /// Hàm trả về ngay; xem tiến độ bằng `trang_thai()`.
    pub fn mo(cau_hinh: CauHinh) -> ChiMuc {
        let mut ten_goc: Vec<String> = if cau_hinh.cac_goc.is_empty() {
            o_dia::cac_o_co_dinh()
        } else {
            // Absolute path cleaned up ("a\..\b" becomes "b") before normalizing.
            // A whole-drive root ("C:" or "C:\") is kept as is: absolute("C:") is the
            // current directory on drive C, not the drive root.
            // Đường dẫn tuyệt đối đã gọn ("a\..\b" thành "b") trước khi chuẩn hoá.
            // Gốc là cả ổ ("C:" hay "C:\") thì giữ nguyên: absolute("C:") là
            // thư mục hiện hành trên ổ C chứ không phải gốc ổ.
            cau_hinh
                .cac_goc
                .iter()
                .map(|p| {
                    let s = p.to_string_lossy();
                    if la_ca_o(&s) {
                        o_dia::chuan_hoa(&s)
                    } else {
                        o_dia::chuan_hoa(&std::path::absolute(p).unwrap_or_else(|_| p.clone()).to_string_lossy())
                    }
                })
                .collect()
        };
        ten_goc.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        let cac_goc = ten_goc
            .into_iter()
            .map(|ten| Goc {
                cay: RwLock::new(Cay::moi(&ten, 0)),
                ten,
                pha: Mutex::new((Pha::DangNap, None)),
                tien_do: AtomicU64::new(0),
            })
            .collect();
        let chung = Arc::new(Chung {
            cac_goc,
            cau_hinh,
            dung: AtomicBool::new(false),
            su_kien: Mutex::new(0),
            bao: Condvar::new(),
        });
        let c2 = chung.clone();
        let luong = std::thread::Builder::new()
            .name("tim-nen".into())
            .spawn(move || {
                // A fatal error (panic) in the background thread only stops the index and reports
                // `TrangThai::Loi`; the application keeps running (the release profile uses unwind).
                // Lỗi nặng (panic) trong luồng nền chỉ làm chỉ mục ngừng và báo
                // `TrangThai::Loi`; cả ứng dụng vẫn chạy (profile release là unwind).
                let c3 = c2.clone();
                if let Err(e) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || crate::nen::chay(c3))) {
                    let ly_do = e
                        .downcast_ref::<&str>()
                        .map(|s| s.to_string())
                        .or_else(|| e.downcast_ref::<String>().cloned())
                        .unwrap_or_else(|| loi::ngon_ngu::tr("unknown error", "lỗi không rõ").into());
                    for i in 0..c2.cac_goc.len() {
                        c2.dat_pha(i, Pha::Loi(loi::trf!("the index background thread stopped with an error: {ly_do}", "luồng nền của chỉ mục dừng vì lỗi: {ly_do}")));
                    }
                }
            })
            .ok();
        if luong.is_none() {
            for i in 0..chung.cac_goc.len() {
                chung.dat_pha(i, Pha::Loi(loi::ngon_ngu::tr("couldn't create the background thread", "không tạo được luồng nền").into()));
            }
        }
        ChiMuc { chung, luong: Mutex::new(luong) }
    }

    /// Status merged over all roots.
    /// Trạng thái gộp mọi gốc.
    pub fn trang_thai(&self) -> TrangThai {
        if self.chung.dung.load(Ordering::SeqCst) {
            return TrangThai::DaDong;
        }
        let ds: Vec<TrangThai> = self.chung.cac_goc.iter().map(|g| self.chung.trang_thai_goc(g)).collect();
        gop(&ds)
    }

    /// Status of each root: (root path, status).
    /// Trạng thái từng gốc: (đường dẫn gốc, trạng thái).
    pub fn trang_thai_tung_goc(&self) -> Vec<(String, TrangThai)> {
        self.chung.cac_goc.iter().map(|g| (g.ten.clone(), self.chung.trang_thai_goc(g))).collect()
    }

    /// Wait until every root is searchable (or failed), up to `toi_da`. Returns true if searchable.
    /// Chờ tới khi mọi gốc tìm được (hoặc lỗi), tối đa `toi_da`. Trả true nếu tìm được.
    pub fn doi_san_sang(&self, toi_da: Duration) -> bool {
        let het = Instant::now() + toi_da;
        loop {
            // Read the event count first, compute the status WITHOUT holding the event lock
            // (avoids lock-order deadlock with the tree lock), then sleep only if nothing new happened.
            // Đọc số sự kiện trước, tính trạng thái KHÔNG giữ khoá sự kiện
            // (tránh khoá chéo với khoá cây), rồi chỉ ngủ nếu chưa có gì mới.
            let so = *self.chung.su_kien.lock().unwrap_or_else(|e| e.into_inner());
            match self.trang_thai() {
                TrangThai::SanSang { .. } | TrangThai::DangDuyetLai { .. } => return true,
                TrangThai::Loi(_) | TrangThai::DaDong => return false,
                _ => {}
            }
            let con = het.saturating_duration_since(Instant::now());
            if con.is_zero() {
                return false;
            }
            let g = self.chung.su_kien.lock().unwrap_or_else(|e| e.into_inner());
            if *g == so {
                let _ = self.chung.bao.wait_timeout(g, con.min(Duration::from_millis(200)));
            }
        }
    }

    /// Find entries whose names contain every word in `truy_van` (separated by
    /// whitespace), ignoring case and Vietnamese diacritics. Returns at most
    /// `gioi_han` entries (folders first, shorter names first) and the total match count.
    /// Callable from any thread, even while the background thread is updating.
    /// Tìm mục có tên chứa đủ mọi từ trong `truy_van` (cách nhau bằng khoảng
    /// trắng), không phân biệt hoa thường và dấu tiếng Việt. Trả tối đa
    /// `gioi_han` mục (thư mục trước, tên ngắn trước) và tổng số mục khớp.
    /// Gọi được từ bất kỳ luồng nào, kể cả khi luồng nền đang cập nhật.
    pub fn tim(&self, truy_van: &str, gioi_han: usize) -> KetQuaTim {
        let bat_dau = Instant::now();
        let tu = tach_tu(truy_van);
        let mut kq = KetQuaTim::default();
        if tu.is_empty() {
            return kq;
        }
        let mut gom: Vec<(u64, usize, u32, MucTimThay)> = Vec::new();
        for (gi, goc) in self.chung.cac_goc.iter().enumerate() {
            let c = doc_khoa(&goc.cay);
            let v = quet(&c, &tu);
            kq.tong_so += v.len();
            for t in chon_dau(v, gioi_han) {
                let m = MucTimThay { duong_dan: PathBuf::from(c.duong_cua_muc(t.e)), la_thu_muc: t.la_thu_muc() };
                gom.push((t.khoa, gi, t.e, m));
            }
        }
        gom.sort_unstable_by_key(|g| (g.0, g.1, g.2));
        gom.truncate(gioi_han);
        kq.muc = gom.into_iter().map(|g| g.3).collect();
        kq.thoi_gian = bat_dau.elapsed();
        kq
    }

    /// Like `tim` but only within folder `thu_muc` and all its subfolders
    /// (`bo_cap_dau`: skip entries directly in `thu_muc`). `None` when no root
    /// covers this folder, that root is not built yet, or the tree lacks that folder: the
    /// caller falls back to walking directly.
    /// Như `tim` nhưng chỉ trong thư mục `thu_muc` và mọi thư mục con của nó
    /// (`bo_cap_dau`: bỏ mục nằm ngay trong `thu_muc`). `None` khi không gốc nào
    /// phủ thư mục này, gốc đó chưa lập xong, hoặc cây chưa có thư mục đó: bên
    /// gọi chuyển sang duyệt thẳng.
    pub fn tim_trong(&self, truy_van: &str, gioi_han: usize, thu_muc: &std::path::Path, bo_cap_dau: bool) -> Option<KetQuaTim> {
        let bat_dau = Instant::now();
        let s = thu_muc.to_str()?.trim_end_matches(['\\', '/']);
        let goc = self
            .chung
            .cac_goc
            .iter()
            .filter(|g| {
                let n = g.ten.len();
                s.get(..n).is_some_and(|dau| dau.to_lowercase() == g.ten.to_lowercase()) && (s.len() == n || s.as_bytes()[n] == b'\\')
            })
            .max_by_key(|g| g.ten.len())?;
        if !matches!(goc.pha.lock().unwrap_or_else(|e| e.into_inner()).0, Pha::SanSang | Pha::DuyetLai) {
            return None;
        }
        let phan: Vec<&str> = s[goc.ten.len()..].split('\\').filter(|p| !p.is_empty()).collect();
        let c = doc_khoa(&goc.cay);
        let mut kq = tim_trong_cay(&c, truy_van, gioi_han, &phan, bo_cap_dau)?;
        kq.thoi_gian = bat_dau.elapsed();
        Some(kq)
    }

    /// Save and stop the background thread (waits for it to finish). Safe to call multiple times.
    /// Lưu và dừng luồng nền (chờ luồng nền xong). Gọi nhiều lần không sao.
    pub fn dong(&self) {
        self.chung.dung.store(true, Ordering::SeqCst);
        self.chung.bao_tin();
        let h = self.luong.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(h) = h {
            let _ = h.join();
        }
    }
}

impl Drop for ChiMuc {
    fn drop(&mut self) {
        self.dong();
    }
}

/// Search one tree, only within folder `phan` (components from the tree root)
/// and all subfolders. `None` if the tree has no such folder.
/// Tìm trên một cây, chỉ trong thư mục `phan` (thành phần tính từ gốc cây)
/// và mọi thư mục con. `None` nếu cây không có thư mục đó.
pub(crate) fn tim_trong_cay(c: &Cay, truy_van: &str, gioi_han: usize, phan: &[&str], bo_cap_dau: bool) -> Option<KetQuaTim> {
    let x = c.tm_theo_duong(phan)?;
    let tu = tach_tu(truy_van);
    let mut kq = KetQuaTim::default();
    if tu.is_empty() {
        return Some(kq);
    }
    let mut nho = vec![0u8; c.d_muc.len()];
    let v: Vec<_> = quet(c, &tu)
        .into_iter()
        .filter(|t| {
            let p = c.cha[t.e as usize];
            !(bo_cap_dau && p == x) && (x == 0 || c.nam_duoi(p, x, &mut nho))
        })
        .collect();
    kq.tong_so = v.len();
    kq.muc = chon_dau(v, gioi_han)
        .into_iter()
        .map(|t| MucTimThay { duong_dan: PathBuf::from(c.duong_cua_muc(t.e)), la_thu_muc: t.la_thu_muc() })
        .collect();
    Some(kq)
}

/// Merge the statuses of the roots into one.
/// Gộp trạng thái các gốc thành một.
fn gop(ds: &[TrangThai]) -> TrangThai {
    if ds.is_empty() {
        return TrangThai::Loi(loi::ngon_ngu::tr("no root to index", "không có gốc nào để lập chỉ mục").into());
    }
    let mut so_muc = 0u64;
    let mut dem_lap = 0u64; // first-build progress (plus the entry counts of roots already done) / tiến độ lập lần đầu (cộng cả số mục các gốc đã xong)
    let mut dem_duyet = 0u64; // progress of roots being re-walked / tiến độ các gốc đang duyệt lại
    let mut co_nap = false;
    let mut co_lap = false;
    let mut co_duyet = false;
    let mut so_loi = 0usize;
    let mut loi = Vec::new();
    let mut luc: Option<SystemTime> = None;
    for t in ds {
        match t {
            TrangThai::DangNap => co_nap = true,
            TrangThai::DangLapLanDau { so_muc_da_dem } => {
                co_lap = true;
                dem_lap += so_muc_da_dem;
            }
            TrangThai::SanSang { so_muc: s, cap_nhat_luc } => {
                so_muc += s;
                dem_lap += s;
                luc = Some(luc.map_or(*cap_nhat_luc, |l| l.min(*cap_nhat_luc)));
            }
            TrangThai::DangDuyetLai { so_muc: s, so_muc_da_dem } => {
                co_duyet = true;
                so_muc += s;
                dem_lap += s;
                dem_duyet += so_muc_da_dem;
            }
            TrangThai::Loi(l) => {
                so_loi += 1;
                loi.push(l.clone());
            }
            TrangThai::DaDong => return TrangThai::DaDong,
        }
    }
    if co_lap {
        TrangThai::DangLapLanDau { so_muc_da_dem: dem_lap }
    } else if co_nap {
        TrangThai::DangNap
    } else if co_duyet {
        TrangThai::DangDuyetLai { so_muc, so_muc_da_dem: dem_duyet }
    } else if so_loi == ds.len() {
        TrangThai::Loi(loi.join("; "))
    } else {
        TrangThai::SanSang { so_muc, cap_nhat_luc: luc.unwrap_or_else(SystemTime::now) }
    }
}
