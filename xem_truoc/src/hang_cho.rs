//! Priority queue shared by the three thread pools (images, PDF, Windows shell).
//! Hàng chờ ưu tiên dùng chung cho ba bể luồng (ảnh, PDF, vỏ Windows).
//!
//! Pick order: higher priority first; same priority, newer batch first; same batch,
//! in list order. A (file, size) has only one pending job: requesting it again
//! gives that job the new batch and priority. Cancelling and demoting are "lazy": old entries stay
//! in the heap but are skipped when popped because the version number does not match.
//! Thứ tự lấy: mức ưu tiên cao trước; cùng mức thì lô mới trước; cùng lô thì
//! theo thứ tự trong danh sách. Một (tệp, cỡ) chỉ có một việc đang chờ: xin lại
//! thì việc đó mang lô và mức mới. Huỷ, hạ mức làm "lười": mục cũ trong đống vẫn
//! nằm đó nhưng bị bỏ qua khi lấy ra vì số phiên không khớp.
use crate::hinh::{MaLo, UuTien};
use std::cmp::{Ordering, Reverse};
use std::collections::{BinaryHeap, HashMap};
use std::path::PathBuf;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hang {
    Anh = 0,
    Pdf = 1,
    Vo = 2,
}

/// A job taken out to be worked on.
/// Một việc lấy ra để làm.
#[derive(Clone, Debug)]
pub(crate) struct Viec {
    pub duong_dan: PathBuf,
    pub khoa: String,
    pub co: u32,
    pub lo: MaLo,
    pub uu_tien: UuTien,
}

struct Cho {
    phien: u64,
    hang: Hang,
    lo: MaLo,
    uu_tien: UuTien,
    thu_tu: u32,
    duong_dan: PathBuf,
}

#[derive(PartialEq, Eq)]
struct Muc {
    uu_tien: UuTien,
    lo: MaLo,
    thu_tu: Reverse<u32>,
    phien: u64,
    khoa: (String, u32),
}

impl Ord for Muc {
    fn cmp(&self, o: &Self) -> Ordering {
        (self.uu_tien, self.lo, self.thu_tu, self.phien).cmp(&(o.uu_tien, o.lo, o.thu_tu, o.phien))
    }
}
impl PartialOrd for Muc {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

#[derive(Default)]
struct TrangThai {
    dong: [BinaryHeap<Muc>; 3],
    cho: HashMap<(String, u32), Cho>,
    dang_lam: usize,
    phien: u64,
    da_dong: bool,
}

impl TrangThai {
    fn day(&mut self, khoa: (String, u32), c: Cho) {
        let h = c.hang as usize;
        self.dong[h].push(Muc { uu_tien: c.uu_tien, lo: c.lo, thu_tu: Reverse(c.thu_tu), phien: c.phien, khoa: khoa.clone() });
        self.cho.insert(khoa, c);
        // When the heap is full of dropped entries, rebuild it compactly.
        // (This queue's live jobs ≤ total pending jobs, so comparing with the total is enough.)
        // Đống đầy mục đã bỏ thì dựng lại cho gọn.
        // (Số việc sống của hàng này ≤ tổng số việc chờ, nên so với tổng là đủ.)
        if self.dong[h].len() > 2 * self.cho.len() + 1024 {
            self.dong[h].retain(|m| self.cho.get(&m.khoa).is_some_and(|c| c.phien == m.phien));
        }
    }
}

#[derive(Default)]
pub(crate) struct HangCho {
    tt: Mutex<TrangThai>,
    co_viec: [Condvar; 3],
    ranh: Condvar,
}

impl HangCho {
    /// Add or update jobs. `ds` = (path, key, queue).
    /// Thêm hoặc cập nhật việc. `ds` = (đường dẫn, khoá, hàng).
    pub fn them(&self, ds: Vec<(PathBuf, String, Hang)>, co: u32, lo: MaLo, uu_tien: UuTien) {
        let mut tt = self.tt.lock().unwrap();
        let mut bao = [false; 3];
        for (i, (duong_dan, khoa, hang)) in ds.into_iter().enumerate() {
            tt.phien += 1;
            let phien = tt.phien;
            bao[hang as usize] = true;
            tt.day((khoa, co), Cho { phien, hang, lo, uu_tien, thu_tu: i as u32, duong_dan });
        }
        drop(tt);
        for (h, b) in bao.iter().enumerate() {
            if *b {
                self.co_viec[h].notify_all();
            }
        }
    }

    /// Wait for and take the next job of a queue. `None` when the queue is closed.
    /// Chờ và lấy việc kế tiếp của một hàng. `None` khi hàng đã đóng.
    pub fn lay(&self, hang: Hang) -> Option<Viec> {
        let h = hang as usize;
        let mut tt = self.tt.lock().unwrap();
        loop {
            if tt.da_dong {
                return None;
            }
            while let Some(m) = tt.dong[h].pop() {
                let dung = tt.cho.get(&m.khoa).is_some_and(|c| c.phien == m.phien);
                if dung {
                    let c = tt.cho.remove(&m.khoa).unwrap();
                    tt.dang_lam += 1;
                    return Some(Viec { duong_dan: c.duong_dan, khoa: m.khoa.0, co: m.khoa.1, lo: c.lo, uu_tien: c.uu_tien });
                }
            }
            tt = self.co_viec[h].wait(tt).unwrap();
        }
    }

    /// Report a taken job as done.
    /// Báo xong một việc đã lấy.
    pub fn xong(&self) {
        let mut tt = self.tt.lock().unwrap();
        tt.dang_lam -= 1;
        if tt.dang_lam == 0 && tt.cho.is_empty() {
            self.ranh.notify_all();
        }
    }

    /// Move an in-progress job to another queue (e.g. WIC failed → Windows shell).
    /// The caller must still call `xong()` for the old job.
    /// Chuyển một việc đang làm sang hàng khác (ví dụ WIC thất bại → vỏ Windows).
    /// Người gọi vẫn phải gọi `xong()` cho việc cũ.
    pub fn chuyen(&self, v: Viec, hang: Hang) {
        let mut tt = self.tt.lock().unwrap();
        let khoa = (v.khoa, v.co);
        if tt.cho.contains_key(&khoa) {
            return; // someone requested it again, the new job will run / đã có người xin lại, việc mới sẽ làm
        }
        tt.phien += 1;
        let phien = tt.phien;
        tt.day(khoa, Cho { phien, hang, lo: v.lo, uu_tien: v.uu_tien, thu_tu: 0, duong_dan: v.duong_dan });
        drop(tt);
        self.co_viec[hang as usize].notify_all();
    }

    /// Drop pending jobs whose batch satisfies the condition.
    /// Bỏ các việc còn chờ thoả điều kiện theo lô.
    fn bo_neu(&self, dk: impl Fn(MaLo) -> bool) {
        let mut tt = self.tt.lock().unwrap();
        tt.cho.retain(|_, c| !dk(c.lo));
        if tt.dang_lam == 0 && tt.cho.is_empty() {
            self.ranh.notify_all();
        }
    }

    pub fn huy(&self, lo: MaLo) {
        self.bo_neu(|l| l == lo);
    }

    pub fn huy_truoc(&self, lo: MaLo) {
        self.bo_neu(|l| l < lo);
    }

    /// Demote every job of batches older than `lo` to the Background priority.
    /// Hạ mọi việc của các lô cũ hơn `lo` xuống mức Nền.
    pub fn ha_uu_tien_truoc(&self, lo: MaLo) {
        let mut tt = self.tt.lock().unwrap();
        let khoa: Vec<_> = tt.cho.iter().filter(|(_, c)| c.lo < lo && c.uu_tien > UuTien::Nen).map(|(k, _)| k.clone()).collect();
        for k in khoa {
            let mut c = tt.cho.remove(&k).unwrap();
            tt.phien += 1;
            c.phien = tt.phien;
            c.uu_tien = UuTien::Nen;
            tt.day(k, c);
        }
    }

    /// Number of pending and in-progress jobs.
    /// Số việc đang chờ và đang làm.
    pub fn so_viec(&self) -> (usize, usize) {
        let tt = self.tt.lock().unwrap();
        (tt.cho.len(), tt.dang_lam)
    }

    /// Wait until no jobs remain (or the timeout expires). Returns true if idle.
    /// Chờ tới khi không còn việc (hoặc hết thời gian). Trả true nếu đã rảnh.
    pub fn cho_ranh(&self, toi_da: Duration) -> bool {
        let het = Instant::now() + toi_da;
        let mut tt = self.tt.lock().unwrap();
        while tt.dang_lam > 0 || !tt.cho.is_empty() {
            let con = het.saturating_duration_since(Instant::now());
            if con.is_zero() {
                return false;
            }
            tt = self.ranh.wait_timeout(tt, con).unwrap().0;
        }
        true
    }

    /// Close the queue: waiting threads exit.
    /// Đóng hàng: các luồng đang chờ thoát ra.
    pub fn dong(&self) {
        let mut tt = self.tt.lock().unwrap();
        tt.da_dong = true;
        tt.cho.clear();
        drop(tt);
        self.co_viec.iter().for_each(|c| c.notify_all());
        self.ranh.notify_all();
    }
}
