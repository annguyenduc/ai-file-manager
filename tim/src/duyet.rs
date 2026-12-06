//! Walk the whole folder tree with many threads to build the tree the first time (or re-walk
//! after losing track of the journal). Does not follow junctions/symlinks. Takes `duyet2` from
//! the phase-1 measurement code (measured 12 to 15 seconds for drive C: with about 3.5 million
//! entries), adding a progress counter and a stop flag.
//! Duyệt cả cây thư mục bằng nhiều luồng để lập cây lần đầu (hoặc duyệt lại
//! khi mất dấu nhật ký). Không đi theo junction/symlink. Lấy lại `duyet2` của
//! mã đo pha 1 (đo 12 tới 15 giây cho ổ C: khoảng 3.5 triệu mục), thêm bộ đếm
//! tiến độ và cờ dừng.
//!
//! Two ways to list: NTFS uses GetFileInformationByHandleEx (gives folder file IDs,
//! needed for journal-based updates); other drives (FAT32, exFAT...) use
//! FindFirstFileExW, which has no file IDs.
//! Hai cách liệt kê: NTFS dùng GetFileInformationByHandleEx (có mã tệp của
//! thư mục, cần cho cập nhật theo nhật ký); ổ khác (FAT32, exFAT...) dùng
//! FindFirstFileExW, không có mã tệp.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Instant;

use crate::cay::{Cay, KHONG};
use crate::liet_ke::liet_ke_tay;
use crate::win::*;

struct MucTam {
    ten: u32,
    cha: u32,
    tm: u32,
    frn: u64,
}

#[derive(Default)]
struct KqLuong {
    blob: Vec<u8>,
    muc: Vec<MucTam>,
    khoi: Vec<(u32, u32, u32)>, // (folder, first child, child count) in this thread's list / (thư mục, mục con đầu, số mục con) trong danh sách của luồng
    tm_loi: Vec<(u32, u32)>,    // (folder, error code) that could not be opened / (thư mục, mã lỗi) không mở được
    lien_ket: u64,
}

struct Chung<'a> {
    hang_doi: Mutex<Vec<(Vec<u16>, u32)>>,
    bao: Condvar,
    con_lai: AtomicUsize,
    dem_tm: AtomicU32,
    co_ma: bool,
    tien_do: &'a AtomicU64,
    dung: &'a AtomicBool,
}

/// Side results of one walk.
/// Kết quả phụ của một lần duyệt.
#[derive(Default, Debug, Clone)]
pub struct ThongKeDuyet {
    pub giay: f64,
    pub so_muc: u64,
    pub lien_ket: u64,
    /// Folders that could not be opened: (folder index, Windows error code).
    /// Thư mục không mở được: (số thứ tự thư mục, mã lỗi Windows).
    pub tm_loi: Vec<(u32, u32)>,
    /// Stopped midway (stop flag set): the tree is incomplete, do not use it.
    /// Bị dừng giữa chừng (cờ dừng bật): cây không đầy đủ, đừng dùng.
    pub bi_dung: bool,
}

fn ghi_muc(kq: &mut KqLuong, con: &mut Vec<(Vec<u16>, u32)>, chung: &Chung, thu_muc: &[u16], id: u32, ten: &[u16], attrs: u32, the: u32, frn: u64) {
    let off = kq.blob.len() as u32;
    them_ten(&mut kq.blob, ten);
    let mut tm = KHONG;
    if attrs & FILE_ATTRIBUTE_DIRECTORY != 0 {
        tm = chung.dem_tm.fetch_add(1, Ordering::Relaxed);
        if attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0 && the & THE_BI_DANH != 0 {
            kq.lien_ket += 1;
        } else {
            let mut p = Vec::with_capacity(thu_muc.len() + 1 + ten.len());
            p.extend_from_slice(thu_muc);
            p.push(b'\\' as u16);
            p.extend_from_slice(ten);
            con.push((p, tm));
        }
    }
    kq.muc.push(MucTam { ten: off, cha: id, tm, frn });
}

/// List one folder through a handle (NTFS, with file IDs).
/// Liệt kê một thư mục bằng tay cầm (NTFS, có mã tệp).
fn duyet_mot_ma(thu_muc: &[u16], id: u32, kq: &mut KqLuong, con: &mut Vec<(Vec<u16>, u32)>, dem: &mut [u64], chung: &Chung) {
    let tay = match mo_thu_muc(thu_muc) {
        Ok(t) => t,
        Err(ma) => {
            kq.tm_loi.push((id, ma));
            return;
        }
    };
    let dau = kq.muc.len() as u32;
    let r = liet_ke_tay(tay.0, dem, |ten, attrs, the, frn| ghi_muc(kq, con, chung, thu_muc, id, ten, attrs, the, frn));
    if let Err((ma, true)) = r {
        kq.tm_loi.push((id, ma));
    }
    kq.khoi.push((id, dau, kq.muc.len() as u32 - dau));
}

/// List one folder with FindFirstFileExW (non-NTFS drive, no file IDs).
/// Liệt kê một thư mục bằng FindFirstFileExW (ổ không NTFS, không có mã tệp).
fn duyet_mot_find(thu_muc: &[u16], id: u32, kq: &mut KqLuong, con: &mut Vec<(Vec<u16>, u32)>, mau: &mut Vec<u16>, chung: &Chung) {
    mau.clear();
    mau.extend_from_slice(thu_muc);
    mau.extend_from_slice(&[b'\\' as u16, b'*' as u16, 0]);
    let mut fd: FindData = unsafe { std::mem::zeroed() };
    let h = unsafe { FindFirstFileExW(mau.as_ptr(), FIND_EX_INFO_BASIC, &mut fd, 0, std::ptr::null_mut(), FIND_FIRST_EX_LARGE_FETCH) };
    if h == INVALID_HANDLE {
        kq.tm_loi.push((id, loi_cuoi()));
        return;
    }
    let dau = kq.muc.len() as u32;
    loop {
        let dai = fd.name.iter().position(|&c| c == 0).unwrap_or(260);
        let ten = &fd.name[..dai];
        if ten != [b'.' as u16] && ten != [b'.' as u16, b'.' as u16] {
            ghi_muc(kq, con, chung, thu_muc, id, ten, fd.attrs, fd.reserved0, 0);
        }
        if unsafe { FindNextFileW(h, &mut fd) } == 0 {
            break;
        }
    }
    unsafe { FindClose(h) };
    kq.khoi.push((id, dau, kq.muc.len() as u32 - dau));
}

fn tho(chung: &Chung) -> KqLuong {
    let mut kq = KqLuong::default();
    let mut dem = vec![0u64; 8192]; // 64 KB
    let mut con: Vec<(Vec<u16>, u32)> = Vec::new();
    let mut mau: Vec<u16> = Vec::with_capacity(1024);
    loop {
        let mut hien_tai = {
            let mut q = chung.hang_doi.lock().unwrap_or_else(|p| p.into_inner());
            loop {
                if let Some(d) = q.pop() {
                    break Some(d);
                }
                if chung.con_lai.load(Ordering::SeqCst) == 0 {
                    break None;
                }
                q = chung.bao.wait(q).unwrap_or_else(|p| p.into_inner());
            }
        };
        if hien_tai.is_none() {
            chung.bao.notify_all();
            return kq;
        }
        while let Some((d, id)) = hien_tai.take() {
            con.clear();
            let truoc = kq.muc.len();
            if !chung.dung.load(Ordering::Relaxed) {
                if chung.co_ma {
                    duyet_mot_ma(&d, id, &mut kq, &mut con, &mut dem, chung);
                } else {
                    duyet_mot_find(&d, id, &mut kq, &mut con, &mut mau, chung);
                }
            }
            chung.tien_do.fetch_add((kq.muc.len() - truoc) as u64, Ordering::Relaxed);
            if !con.is_empty() {
                chung.con_lai.fetch_add(con.len(), Ordering::SeqCst);
                hien_tai = con.pop();
                if !con.is_empty() {
                    let n = con.len();
                    let mut q = chung.hang_doi.lock().unwrap_or_else(|p| p.into_inner());
                    q.append(&mut con);
                    drop(q);
                    if n == 1 {
                        chung.bao.notify_one();
                    } else {
                        chung.bao.notify_all();
                    }
                }
            }
            if chung.con_lai.fetch_sub(1, Ordering::SeqCst) == 1 {
                let _g = chung.hang_doi.lock().unwrap_or_else(|p| p.into_inner());
                chung.bao.notify_all();
            }
        }
    }
}

/// Walk the whole tree from `goc` (e.g. `C:` or `C:\Du an`). `co_ma` = true fetches
/// file IDs (NTFS). `tien_do` accumulates the number of entries counted; set `dung` to stop early.
/// Duyệt cả cây từ `goc` (ví dụ `C:` hoặc `C:\Du an`). `co_ma` = true thì lấy
/// mã tệp (NTFS). `tien_do` được cộng dần số mục đã đếm; bật `dung` để dừng sớm.
pub fn duyet(goc: &str, so_luong: usize, co_ma: bool, tien_do: &AtomicU64, dung: &AtomicBool) -> (Cay, ThongKeDuyet) {
    let goc_gon = goc.trim_end_matches('\\');
    let dau: Vec<u16> = format!("\\\\?\\{goc_gon}").encode_utf16().collect();
    let frn_goc = if co_ma { ma_tep_cua_duong(&dau) } else { 0 };
    let chung = Chung {
        hang_doi: Mutex::new(vec![(dau, 0)]),
        bao: Condvar::new(),
        con_lai: AtomicUsize::new(1),
        dem_tm: AtomicU32::new(1),
        co_ma,
        tien_do,
        dung,
    };
    let bat_dau = Instant::now();
    let cac: Vec<KqLuong> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..so_luong.max(1)).map(|_| s.spawn(|| tho(&chung))).collect();
        hs.into_iter().map(|h| h.join().unwrap_or_default()).collect()
    });
    // Merge the threads' results into one tree.
    // Gộp kết quả các luồng thành một cây.
    let n: usize = cac.iter().map(|k| k.muc.len()).sum();
    let nb: usize = cac.iter().map(|k| k.blob.len()).sum();
    let nd = chung.dem_tm.load(Ordering::SeqCst) as usize;
    let mut c = Cay::moi(goc_gon, frn_goc);
    // Reserve about 1/32 for entries added later, avoiding a doubling reallocation on the first add.
    // Chừa khoảng 1/32 cho các mục thêm sau, tránh cấp phát lại gấp đôi ở lần thêm đầu.
    c.blob.reserve_exact(nb + nb / 32 + 4096);
    c.vt_ten.reserve_exact(n + n / 32 + 1024);
    c.cha.reserve_exact(n + n / 32 + 1024);
    c.tm.reserve_exact(n + n / 32 + 1024);
    c.d_muc = vec![KHONG; nd];
    c.d_dau = vec![0; nd];
    c.d_so = vec![0; nd];
    c.d_frn = vec![0; nd];
    c.d_frn[0] = frn_goc;
    let mut tk = ThongKeDuyet::default();
    for k in cac {
        tk.tm_loi.extend_from_slice(&k.tm_loi);
        tk.lien_ket += k.lien_ket;
        let nen_blob = c.blob.len() as u32;
        let nen_muc = c.vt_ten.len() as u32;
        c.blob.extend_from_slice(&k.blob);
        for m in &k.muc {
            let e = c.vt_ten.len() as u32;
            c.vt_ten.push(nen_blob + m.ten);
            c.cha.push(m.cha);
            c.tm.push(m.tm);
            if m.tm != KHONG {
                c.d_muc[m.tm as usize] = e;
                c.d_frn[m.tm as usize] = m.frn;
            }
        }
        for &(id, d, so) in &k.khoi {
            c.d_dau[id as usize] = nen_muc + d;
            c.d_so[id as usize] = so;
        }
    }
    c.so_song = c.vt_ten.len() as u64;
    c.tinh_s_tm();
    c.dung_gap();
    tk.so_muc = c.so_song;
    tk.bi_dung = dung.load(Ordering::SeqCst);
    tk.giay = bat_dau.elapsed().as_secs_f64();
    (c, tk)
}
