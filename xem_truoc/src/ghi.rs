//! The process's single writer thread: batches new images, usage updates and delete commands,
//! each batch in one IMMEDIATE transaction. After each batch the size limit is checked;
//! when idle, free space is reclaimed so the file shrinks.
//! Luồng ghi duy nhất của tiến trình: gom hình mới, lần dùng, lệnh xoá thành
//! lô, mỗi lô một giao dịch IMMEDIATE. Sau mỗi lô thì kiểm giới hạn dung lượng;
//! khi rảnh thì thu hồi chỗ trống để tệp co lại.
use crate::don;
use crate::ma_hoa::Dang;
use rusqlite::Connection;
use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Collect a batch for at most this long since the first job in it.
/// Gom lô tối đa bấy nhiêu thời gian kể từ việc đầu tiên trong lô.
const GOP: Duration = Duration::from_millis(40);
/// Or write immediately once this many images are collected.
/// Hoặc tới bấy nhiêu hình thì ghi ngay.
const LO_TOI_DA: usize = 128;
/// Usage updates are batched longer, since they are not urgent.
/// Lần dùng gom lâu hơn, vì không gấp.
const GOP_CHAM: Duration = Duration::from_secs(2);
/// Reclaim this many pages per step (4 KiB per page) so the lock is not held long.
/// Mỗi bước thu hồi bấy nhiêu trang (4 KiB mỗi trang) để không giữ khoá lâu.
const BUOC_THU_HOI: i64 = 4096;

pub(crate) struct DongMoi {
    pub khoa: String,
    pub co: u32,
    pub ngay_sua: i64,
    pub kich_thuoc: u64,
    pub dang: Dang,
    pub du_lieu: Option<Vec<u8>>,
}

pub(crate) enum LenhGhi {
    Ghi(DongMoi),
    /// Rewrite the last-used time of the row with this id.
    /// Ghi lại thời điểm dùng của dòng có id này.
    Cham(i64),
    /// The source file is gone: drop all of its sizes.
    /// Tệp gốc không còn: bỏ mọi cỡ của nó.
    XoaKhoa(String),
    /// Write everything collected, then signal.
    /// Ghi hết phần đang gom rồi báo.
    Day(Sender<()>),
    /// Write everything, clean up per the limit, reclaim all free space, then signal.
    /// Ghi hết, dọn theo giới hạn, thu hồi hết chỗ trống rồi báo.
    DonNgay(Sender<()>),
}

pub(crate) struct LuongGhi {
    pub kn: Connection,
    pub nhan: Receiver<LenhGhi>,
    pub gioi_han: u64,
    pub cho_ranh: Duration,
    pub so_loi: Arc<AtomicU64>,
}

#[derive(Default)]
struct Gom {
    ghi: Vec<DongMoi>,
    cham: HashSet<i64>,
    xoa: Vec<String>,
    dau: Option<Instant>,
}

impl LuongGhi {
    pub fn chay(self) {
        let mut g = Gom::default();
        let mut can_thu_hoi = true;
        let mut lan_cuoi = Instant::now();
        loop {
            let cho = if let Some(dau) = g.dau {
                GOP.saturating_sub(dau.elapsed())
            } else if !g.cham.is_empty() {
                GOP_CHAM
            } else if can_thu_hoi {
                self.cho_ranh.saturating_sub(lan_cuoi.elapsed())
            } else {
                Duration::from_secs(3600)
            };
            match self.nhan.recv_timeout(cho) {
                Ok(lenh) => {
                    lan_cuoi = Instant::now();
                    match lenh {
                        LenhGhi::Ghi(d) => {
                            g.ghi.push(d);
                            g.dau.get_or_insert_with(Instant::now);
                            if g.ghi.len() >= LO_TOI_DA {
                                can_thu_hoi |= self.ghi_lo(&mut g);
                            }
                        }
                        LenhGhi::Cham(id) => {
                            g.cham.insert(id);
                        }
                        LenhGhi::XoaKhoa(k) => {
                            g.xoa.push(k);
                            g.dau.get_or_insert_with(Instant::now);
                        }
                        LenhGhi::Day(bao) => {
                            can_thu_hoi |= self.ghi_lo(&mut g);
                            let _ = bao.send(());
                        }
                        LenhGhi::DonNgay(bao) => {
                            self.ghi_lo(&mut g);
                            self.ghi_nho_loi(don::theo_gioi_han(&self.kn, self.gioi_han).map(|_| ()));
                            for _ in 0..100_000 {
                                if !matches!(don::thu_hoi(&self.kn, BUOC_THU_HOI), Ok(true)) {
                                    break;
                                }
                            }
                            can_thu_hoi = false;
                            let _ = bao.send(());
                        }
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    if g.dau.is_some() || !g.cham.is_empty() {
                        can_thu_hoi |= self.ghi_lo(&mut g);
                    } else if can_thu_hoi && lan_cuoi.elapsed() >= self.cho_ranh {
                        // Idle: reclaim step by step, still accepting new commands between steps.
                        // Rảnh: thu hồi từng bước, giữa các bước vẫn nhận lệnh mới.
                        can_thu_hoi = match don::thu_hoi(&self.kn, BUOC_THU_HOI) {
                            Ok(con) => con,
                            Err(_) => {
                                self.so_loi.fetch_add(1, Ordering::Relaxed);
                                false
                            }
                        };
                    }
                }
                Err(RecvTimeoutError::Disconnected) => {
                    self.ghi_lo(&mut g);
                    // Store closed: checkpoint the WAL into the main file and truncate the WAL to 0, so the store file
                    // holds all data even if the final close could not delete the WAL.
                    // Kho đóng: chép WAL về tệp chính và cắt WAL về 0, để tệp kho tự đủ
                    // dữ liệu dù lần đóng cuối không xoá được WAL.
                    let _ = self.kn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
                    break;
                }
            }
        }
    }

    fn ghi_nho_loi(&self, kq: rusqlite::Result<()>) {
        if kq.is_err() {
            self.so_loi.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Write the collected part in one transaction, then clean up if over the limit.
    /// Returns true if free pages may have been created (to reclaim when idle).
    /// Ghi phần đang gom trong một giao dịch, rồi dọn nếu vượt giới hạn.
    /// Trả true nếu có thể đã sinh trang trống (cần thu hồi khi rảnh).
    fn ghi_lo(&self, g: &mut Gom) -> bool {
        if g.ghi.is_empty() && g.cham.is_empty() && g.xoa.is_empty() {
            g.dau = None;
            return false;
        }
        let co_ghi = !g.ghi.is_empty();
        let co_xoa = !g.xoa.is_empty();
        // If another process holds the lock beyond the timeout, retry a few times.
        // Tiến trình khác giữ khoá quá thời gian chờ thì thử lại vài lần.
        let mut kq = Err(rusqlite::Error::InvalidQuery);
        for _ in 0..3 {
            kq = self.giao_dich(g);
            if kq.is_ok() {
                break;
            }
        }
        self.ghi_nho_loi(kq);
        *g = Gom::default();
        let mut bo = 0;
        if co_ghi {
            match don::theo_gioi_han(&self.kn, self.gioi_han) {
                Ok(n) => bo = n,
                Err(_) => self.ghi_nho_loi(Err(rusqlite::Error::InvalidQuery)),
            }
        }
        bo > 0 || co_xoa
    }

    fn giao_dich(&self, g: &Gom) -> rusqlite::Result<()> {
        let kn = &self.kn;
        kn.execute_batch("BEGIN IMMEDIATE;")?;
        let kq = (|| {
            let bay_gio = crate::tep::bay_gio();
            let mut them = kn.prepare_cached(
                "INSERT INTO hinh (khoa, co, ngay_sua, kich_thuoc, dang, dung_luc, du_lieu)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(khoa, co) DO UPDATE SET ngay_sua = excluded.ngay_sua,
                   kich_thuoc = excluded.kich_thuoc, dang = excluded.dang,
                   dung_luc = excluded.dung_luc, du_lieu = excluded.du_lieu",
            )?;
            for d in &g.ghi {
                them.execute(rusqlite::params![
                    d.khoa, d.co, d.ngay_sua, d.kich_thuoc as i64, d.dang as i64, bay_gio, d.du_lieu
                ])?;
            }
            let mut cham = kn.prepare_cached("UPDATE hinh SET dung_luc = ?2 WHERE id = ?1")?;
            for id in &g.cham {
                cham.execute(rusqlite::params![id, bay_gio])?;
            }
            let mut xoa = kn.prepare_cached("DELETE FROM hinh WHERE khoa = ?1")?;
            for k in &g.xoa {
                xoa.execute([k])?;
            }
            Ok(())
        })();
        match kq {
            Ok(()) => kn.execute_batch("COMMIT;"),
            Err(e) => {
                let _ = kn.execute_batch("ROLLBACK;");
                Err(e)
            }
        }
    }
}
