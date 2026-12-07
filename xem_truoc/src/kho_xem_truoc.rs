//! `KhoXemTruoc`: open the store, build the thread pools, fetch directly from the store, request background creation.
//! `KhoXemTruoc`: mở kho, dựng các bể luồng, lấy ngay từ kho, xin tạo ở nền.
use crate::cau_hinh::CauHinh;
use crate::ghi::{LenhGhi, LuongGhi};
use crate::hang_cho::{Hang, HangCho};
use crate::hinh::{HinhXong, KetQuaHinh, MaLo, UuTien};
use crate::loai::{cach_tao, CachTao};
use crate::tho::{self, Chung};
use crate::{doc, kho_sql, tep};
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Error when opening the store.
/// Lỗi khi mở kho.
#[derive(Debug, Clone)]
pub struct LoiKho(pub String);

impl std::fmt::Display for LoiKho {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let chi_tiet = &self.0;
        f.write_str(&loi::trf!("preview store: {chi_tiet}", "kho xem trước: {chi_tiet}"))
    }
}
impl std::error::Error for LoiKho {}

fn loi<E: std::fmt::Display>(e: E) -> LoiKho {
    LoiKho(e.to_string())
}

/// Store statistics.
/// Số liệu của kho.
#[derive(Debug, Clone, Copy, Default)]
pub struct ThongKeKho {
    /// Number of rows with an image.
    /// Số dòng có hình.
    pub so_hinh: u64,
    /// Number of rows remembering "no image".
    /// Số dòng ghi nhớ "không có hình".
    pub so_khong_hinh: u64,
    /// Used space (compared with the limit).
    /// Dung lượng đang dùng (so với giới hạn).
    pub byte_dung: u64,
    /// Size on disk: the store file plus the -wal file.
    /// Kích thước trên đĩa: tệp kho cộng tệp -wal.
    pub byte_tep: u64,
    /// Number of failed writes or cleanups since opening (images of a failed batch will be recreated next time).
    /// Số lần ghi hoặc dọn bị lỗi từ lúc mở (lô lỗi thì hình sẽ được tạo lại lần sau).
    pub so_loi_ghi: u64,
}

/// Thumbnail store. Create one for the whole app; every function takes `&self` and can be called from many threads.
/// Closing (drop) discards pending jobs, waits for in-progress jobs, finishes writing, then returns.
/// Kho hình thu nhỏ. Tạo một cái cho cả ứng dụng; mọi hàm nhận `&self` và gọi được từ nhiều luồng.
/// Đóng (drop) thì bỏ việc đang chờ, đợi việc đang làm xong, ghi nốt rồi mới trả về.
pub struct KhoXemTruoc {
    chung: Option<Arc<Chung>>,
    ghi: Option<Sender<LenhGhi>>,
    tho: Vec<JoinHandle<()>>,
    luong_ghi: Option<JoinHandle<()>>,
    doc: Mutex<Vec<Connection>>,
    lo_ke: AtomicU64,
    duong_kho: PathBuf,
    so_loi_ghi: Arc<AtomicU64>,
    cham_lai_sau: i64,
}

impl KhoXemTruoc {
    /// Open the store, with results delivered through a channel. Each `HinhXong` is one file at one size.
    /// Mở kho, kết quả trả qua kênh. Mỗi `HinhXong` là một tệp ở một cỡ.
    pub fn mo(cau_hinh: CauHinh) -> Result<(KhoXemTruoc, Receiver<HinhXong>), LoiKho> {
        let (gui, nhan) = channel();
        let kho = Self::mo_voi_ham(cau_hinh, move |h| {
            let _ = gui.send(h);
        })?;
        Ok((kho, nhan))
    }

    /// Open the store, with results delivered through a callback. The callback runs on a background thread (not the UI thread);
    /// with slint, hand over via `slint::invoke_from_event_loop`. The callback must be fast.
    /// Mở kho, kết quả trả qua hàm gọi lại. Hàm chạy trên luồng nền (không phải luồng giao diện);
    /// với slint thì chuyển về bằng `slint::invoke_from_event_loop`. Hàm phải nhanh.
    pub fn mo_voi_ham<F>(cau_hinh: CauHinh, ham: F) -> Result<KhoXemTruoc, LoiKho>
    where
        F: Fn(HinhXong) + Send + Sync + 'static,
    {
        let duong = match &cau_hinh.duong_dan_kho {
            Some(p) => tep::tuyet_doi(p),
            None => CauHinh::duong_dan_kho_mac_dinh().ok_or(LoiKho(loi::ngon_ngu::tr("%LOCALAPPDATA% is not set", "không có %LOCALAPPDATA%").into()))?,
        };
        if let Some(cha) = duong.parent() {
            std::fs::create_dir_all(cha).map_err(loi)?;
        }
        let kn_ghi = kho_sql::mo_ket_noi(&duong, 2048).map_err(loi)?;
        kho_sql::khoi_tao(&kn_ghi).map_err(loi)?;

        let (gui_ghi, nhan_ghi) = channel();
        let so_loi_ghi = Arc::new(AtomicU64::new(0));
        let luong_ghi = LuongGhi {
            kn: kn_ghi,
            nhan: nhan_ghi,
            gioi_han: cau_hinh.gioi_han_byte,
            cho_ranh: cau_hinh.cho_ranh_de_co,
            so_loi: so_loi_ghi.clone(),
        };
        let luong_ghi = std::thread::Builder::new()
            .name("xem_truoc_ghi".into())
            .spawn(move || luong_ghi.chay())
            .map_err(loi)?;

        let cham_lai_sau = cau_hinh.cham_lai_sau.as_secs() as i64;
        let chung = Arc::new(Chung {
            hang: HangCho::default(),
            tra: Box::new(ham),
            duong_kho: duong.clone(),
            chat_luong: cau_hinh.chat_luong_jpeg,
            cham_lai_sau,
        });
        let mut kho = KhoXemTruoc {
            chung: Some(chung.clone()),
            ghi: Some(gui_ghi.clone()),
            tho: Vec::new(),
            luong_ghi: Some(luong_ghi),
            doc: Mutex::new(Vec::new()),
            lo_ke: AtomicU64::new(1),
            duong_kho: duong,
            so_loi_ghi,
            cham_lai_sau,
        };
        let bang = [
            (Hang::Anh, cau_hinh.so_luong_anh_that(), "xem_truoc_anh"),
            (Hang::Pdf, 1, "xem_truoc_pdf"),
            (Hang::Vo, cau_hinh.so_luong_vo.max(1), "xem_truoc_vo"),
        ];
        for (hang, so, ten) in bang {
            for i in 0..so {
                let (c, g) = (chung.clone(), gui_ghi.clone());
                let t = std::thread::Builder::new()
                    .name(format!("{ten}_{i}"))
                    .spawn(move || tho::chay(c, g, hang))
                    .map_err(loi)?;
                kho.tho.push(t);
            }
        }
        Ok(kho)
    }

    fn chung(&self) -> &Chung {
        self.chung.as_ref().unwrap()
    }

    fn muon_ket_noi(&self) -> Option<Connection> {
        let co_san = self.doc.lock().unwrap().pop();
        co_san.or_else(|| kho_sql::mo_ket_noi(&self.duong_kho, 1024).ok())
    }

    fn tra_ket_noi(&self, kn: Connection) {
        self.doc.lock().unwrap().push(kn);
    }

    fn cham(&self, d: &kho_sql::Dong, bay_gio: i64) {
        if doc::can_cham(d, bay_gio, self.cham_lai_sau) {
            if let Some(g) = &self.ghi {
                let _ = g.send(LenhGhi::Cham(d.id));
            }
        }
    }

    /// Only read the store, never create. Returns the result if the store has it and the modified date (seconds since 1970,
    /// like `loi::MucTep::ngay_sua`) and size still match; on `None` call `yeu_cau`.
    /// Chỉ đọc kho, không tạo. Trả kết quả nếu kho có và ngày sửa (giây từ 1970,
    /// như `loi::MucTep::ngay_sua`) cùng kích thước còn khớp; `None` thì gọi `yeu_cau`.
    pub fn lay_ngay(&self, duong_dan: &Path, ngay_sua: i64, kich_thuoc: u64, co: u32) -> Option<KetQuaHinh> {
        let khoa = tep::khoa(&tep::tuyet_doi(duong_dan));
        let kn = self.muon_ket_noi()?;
        let d = doc::dong_hop_le(&kn, &khoa, co, ngay_sua, kich_thuoc);
        self.tra_ket_noi(kn);
        let d = d?;
        let kq = doc::giai_dong(&d)?;
        self.cham(&d, tep::bay_gio());
        Some(kq)
    }

    /// Like `lay_ngay` for many files at once: reads the store sequentially, decompresses in parallel.
    /// Each element is (path, modified date, size).
    /// Như `lay_ngay` cho nhiều tệp một lần: đọc kho tuần tự, giải nén song song.
    /// Mỗi phần tử là (đường dẫn, ngày sửa, kích thước).
    pub fn lay_ngay_nhieu(&self, ds: &[(PathBuf, i64, u64)], co: u32) -> Vec<Option<KetQuaHinh>> {
        let Some(kn) = self.muon_ket_noi() else {
            return ds.iter().map(|_| None).collect();
        };
        let dong: Vec<_> = ds
            .iter()
            .map(|(p, n, k)| doc::dong_hop_le(&kn, &tep::khoa(&tep::tuyet_doi(p)), co, *n, *k))
            .collect();
        self.tra_ket_noi(kn);
        let mut ra: Vec<Option<KetQuaHinh>> = ds.iter().map(|_| None).collect();
        let so_luong = (ds.len() / 12).clamp(1, 16);
        let phan = ds.len().div_ceil(so_luong).max(1);
        std::thread::scope(|s| {
            for (r, d) in ra.chunks_mut(phan).zip(dong.chunks(phan)) {
                s.spawn(move || {
                    for (r, d) in r.iter_mut().zip(d) {
                        *r = d.as_ref().and_then(doc::giai_dong);
                    }
                });
            }
        });
        let bay_gio = tep::bay_gio();
        dong.iter().flatten().for_each(|d| self.cham(d, bay_gio));
        ra
    }

    /// Queue thumbnail creation at size `co` (long side; 96 and 256 are the main sizes).
    /// Results arrive via the channel/callback, one `HinhXong` per file, including "no image".
    /// Files with a valid image in the store are answered straight from the store (source `Kho`).
    /// Đưa vào hàng chờ tạo hình ở cỡ `co` (cạnh dài; 96 và 256 là cỡ chính).
    /// Kết quả về qua kênh/hàm gọi lại, mỗi tệp một `HinhXong`, kể cả "không có hình".
    /// Tệp đã có hình đúng trong kho thì trả ngay từ kho (nguồn `Kho`).
    pub fn yeu_cau<I, P>(&self, ds: I, co: u32, uu_tien: UuTien) -> MaLo
    where
        I: IntoIterator<Item = P>,
        P: AsRef<Path>,
    {
        let lo = MaLo(self.lo_ke.fetch_add(1, Ordering::Relaxed));
        let viec: Vec<_> = ds
            .into_iter()
            .map(|p| {
                let p = tep::tuyet_doi(p.as_ref());
                let hang = match cach_tao(&p) {
                    CachTao::Wic | CachTao::Trang => Hang::Anh,
                    CachTao::Pdf => Hang::Pdf,
                    CachTao::Vo => Hang::Vo,
                };
                let khoa = tep::khoa(&p);
                (p, khoa, hang)
            })
            .collect();
        self.chung().hang.them(viec, co.clamp(16, 2048), lo, uu_tien);
        lo
    }

    /// Drop the pending jobs of a batch (in-progress jobs still finish and still return results).
    /// Bỏ các việc còn chờ của một lô (việc đang làm vẫn xong và vẫn trả kết quả).
    pub fn huy(&self, lo: MaLo) {
        self.chung().hang.huy(lo);
    }

    /// Drop every pending job of batches older than `lo` (e.g. when switching directories).
    /// Bỏ mọi việc còn chờ của các lô cũ hơn `lo` (ví dụ khi chuyển thư mục).
    pub fn huy_truoc(&self, lo: MaLo) {
        self.chung().hang.huy_truoc(lo);
    }

    /// Demote batches older than `lo` to the Background priority (e.g. when scrolling past: still done, but later).
    /// Hạ các lô cũ hơn `lo` xuống mức Nền (ví dụ khi cuộn qua: vẫn làm, nhưng sau).
    pub fn ha_uu_tien_truoc(&self, lo: MaLo) {
        self.chung().hang.ha_uu_tien_truoc(lo);
    }

    /// (pending job count, in-progress job count).
    /// (số việc đang chờ, số việc đang làm).
    pub fn so_viec(&self) -> (usize, usize) {
        self.chung().hang.so_viec()
    }

    /// Wait until no jobs remain and every image is written to the store. Returns false if `toi_da` is exceeded.
    /// Đợi tới khi hết việc và mọi hình đã ghi xuống kho. Trả false nếu quá `toi_da`.
    pub fn cho_ranh(&self, toi_da: Duration) -> bool {
        let t0 = Instant::now();
        if !self.chung().hang.cho_ranh(toi_da) {
            return false;
        }
        self.gui_va_cho(LenhGhi::Day, toi_da.saturating_sub(t0.elapsed()))
    }

    /// Finish writing, clean up per the limit and reclaim all free space now (without waiting for idle).
    /// Ghi nốt, dọn theo giới hạn và thu hồi hết chỗ trống ngay (không đợi lúc rảnh).
    pub fn don_ngay(&self) {
        self.gui_va_cho(LenhGhi::DonNgay, Duration::from_secs(600));
    }

    fn gui_va_cho(&self, lenh: fn(Sender<()>) -> LenhGhi, toi_da: Duration) -> bool {
        let (bao, doi) = channel();
        match &self.ghi {
            Some(g) if g.send(lenh(bao)).is_ok() => doi.recv_timeout(toi_da).is_ok(),
            _ => false,
        }
    }

    /// Store statistics.
    /// Số liệu kho.
    pub fn thong_ke(&self) -> ThongKeKho {
        let mut tk = ThongKeKho { so_loi_ghi: self.so_loi_ghi.load(Ordering::Relaxed), ..Default::default() };
        if let Some(kn) = self.muon_ket_noi() {
            let dem = kn.query_row(
                "SELECT COUNT(*), COALESCE(SUM(dang = 0), 0) FROM hinh",
                [],
                |h| Ok((h.get::<_, i64>(0)?, h.get::<_, i64>(1)?)),
            );
            if let Ok((tong, khong)) = dem {
                tk.so_hinh = (tong - khong) as u64;
                tk.so_khong_hinh = khong as u64;
            }
            tk.byte_dung = kho_sql::byte_dung(&kn).unwrap_or(0);
            self.tra_ket_noi(kn);
        }
        let co_tep = |p: PathBuf| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        let mut wal = self.duong_kho.clone().into_os_string();
        wal.push("-wal");
        tk.byte_tep = co_tep(self.duong_kho.clone()) + co_tep(PathBuf::from(wal));
        tk
    }

    /// Path of the store file in use.
    /// Đường dẫn tệp kho đang dùng.
    pub fn duong_dan_kho(&self) -> &Path {
        &self.duong_kho
    }

    /// Send a raw write command (tests only).
    /// Gửi lệnh ghi thô (chỉ dùng trong kiểm thử).
    #[cfg(test)]
    pub(crate) fn gui_ghi(&self, l: LenhGhi) {
        self.ghi.as_ref().unwrap().send(l).unwrap();
    }
}

impl Drop for KhoXemTruoc {
    fn drop(&mut self) {
        if let Some(c) = &self.chung {
            c.hang.dong();
        }
        for t in self.tho.drain(..) {
            let _ = t.join();
        }
        self.chung = None;
        self.ghi = None; // last sender: the writer thread finishes writing, then exits / bên gửi cuối cùng: luồng ghi ghi nốt rồi thoát
        self.doc.lock().unwrap().clear();
        if let Some(t) = self.luong_ghi.take() {
            let _ = t.join();
        }
    }
}
