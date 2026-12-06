//! Build the index by reading $MFT raw (needs drive read access: administrator on the
//! system drive). Taken from the measurement code `do5\src\bin\do_mft.rs`, reorganised into three parts:
//! Lập chỉ mục bằng cách đọc thô $MFT (cần quyền đọc ổ: quyền quản trị trên
//! ổ hệ thống). Lấy từ mã đo `do5\src\bin\do_mft.rs`, sắp lại thành ba phần:
//!
//! 1. Preparation: open the drive, read the boot sector, record 0 of $MFT, the data run extents
//!    (including extents stored in extension records when $MFT is heavily fragmented).
//! 2. One thread reads sequentially with OVERLAPPED + NO_BUFFERING (up to 16 pending 4 MiB
//!    requests at once), several parsing threads (fixup, FILE_NAME, name folding).
//! 3. The main thread merges results into `Bang` in exact chunk order.
//! 1. Chuẩn bị: mở ổ, đọc boot sector, bản ghi 0 của $MFT, các đoạn data run
//!    (kể cả đoạn nằm ở bản ghi phụ khi $MFT phân mảnh nhiều).
//! 2. Một luồng đọc tuần tự bằng OVERLAPPED + NO_BUFFERING (tối đa 16 yêu cầu
//!    4 MiB treo cùng lúc), vài luồng phân tích (fixup, FILE_NAME, gập tên).
//! 3. Luồng chính ghép kết quả theo đúng thứ tự khối vào `Bang`.
//!
//! Read-only. Writes nothing to the drive.
//! Chỉ đọc. Không ghi gì lên ổ.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::c_void;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::bang::{bam, gap_vao, nhan_ban_ghi, utf16_sang_utf8, utf16_vao, Bang, CO_SONG, CO_TM, EXTEND, IDX, KHONG, SO_HE_THONG, TRAN_BAN_GHI};
use crate::ntfs::*;
use crate::win::*;

const KHUC: usize = 8 << 20;
const MANH: u64 = 4 << 20;
const SO_DEM: usize = 6;

/// Timings and counts of one MFT read (no file names).
/// Thời gian và số đếm của một lần đọc MFT (không có tên tệp).
#[derive(Clone, Debug, Default)]
pub struct ThongKeMft {
    pub mo_o: f64,
    pub boot: f64,
    pub ban_ghi_0: f64,
    /// Total preparation time (open drive + boot + record 0 + data runs).
    /// Tổng khúc chuẩn bị (mở ổ + boot + bản ghi 0 + data run).
    pub chuan_bi: f64,
    /// Time the reader thread spent waiting on the disk.
    /// Thời gian luồng đọc bận chờ đĩa.
    pub doc: f64,
    /// Total busy time of the parsing threads.
    /// Tổng thời gian bận của các luồng phân tích.
    pub phan_tich: f64,
    pub so_luong_phan_tich: usize,
    /// Time spent merging into the table (main thread).
    /// Thời gian ghép vào bảng (luồng chính).
    pub ghep: f64,
    /// From opening the drive until the table is done.
    /// Từ lúc mở ổ tới lúc bảng xong.
    pub tong: f64,
    pub byte_doc: u64,
    pub so_ban_ghi: u64,
    pub so_doan: usize,
    pub fixup_hong: u64,
    pub ban_ghi_phu_co_ten: u64,
    /// Directories in the $Extend tree and the number of records dropped for lying deep in the tree.
    /// Thư mục trong cây $Extend và số bản ghi bị bỏ vì nằm sâu trong cây.
    pub cay_extend_thu_muc: u64,
    pub cay_extend_bo: u64,
}

#[derive(Clone, Copy, Debug)]
struct Run {
    vcn: u64,
    lcn: Option<u64>,
    len: u64,
}

fn runs_from(mp: &[u8], start_vcn: u64) -> Vec<Run> {
    let mut v = start_vcn;
    decode_runs(mp)
        .into_iter()
        .map(|(lcn, len)| {
            let r = Run { vcn: v, lcn, len };
            v += len;
            r
        })
        .collect()
}

/// Logical range [off, off+len) of $MFT -> extents (position on the drive or None if sparse, length).
/// Đoạn logic [off, off+len) của $MFT -> các đoạn (vị trí trên ổ hoặc None nếu thưa, độ dài).
fn map_range(runs: &[Run], cl: u64, off: u64, len: u64) -> Vec<(Option<u64>, u64)> {
    let mut out = vec![];
    let (mut o, end) = (off, off + len);
    for r in runs {
        let rs = r.vcn * cl;
        let re = rs + r.len * cl;
        if re <= o || rs >= end {
            continue;
        }
        let a = o.max(rs);
        let b = end.min(re);
        out.push((r.lcn.map(|l| l * cl + (a - rs)), b - a));
        o = b;
        if o >= end {
            break;
        }
    }
    out
}

/// Layout of $MFT on the drive.
/// Bố cục $MFT trên ổ.
pub struct BoCucMft {
    runs: Vec<Run>,
    pub cl: u64,
    pub rs: usize,
    /// Number of valid bytes of $MFT.
    /// Số byte hợp lệ của $MFT.
    pub tong: u64,
}

impl BoCucMft {
    /// Drive position of record `idx` (None if outside $MFT).
    /// Vị trí trên ổ của bản ghi `idx` (None nếu ngoài $MFT).
    pub fn vi_tri(&self, idx: u64) -> Option<u64> {
        let off = idx.checked_mul(self.rs as u64)?;
        if off + self.rs as u64 > self.tong {
            return None;
        }
        match map_range(&self.runs, self.cl, off, self.rs as u64).first() {
            Some((Some(v), n)) if *n == self.rs as u64 => Some(*v),
            _ => None,
        }
    }
}

/// Preparation step: boot sector, record 0, data runs of $MFT.
/// Bước chuẩn bị: boot sector, bản ghi 0, data run của $MFT.
pub fn bo_cuc(hs: &H, tk: &mut ThongKeMft) -> Result<BoCucMft, String> {
    let t = Instant::now();
    let boot = doc_tai(hs, 0, 512).map_err(|e| format!("doc_boot loi={e}")).and_then(|b| parse_boot(&b).map_err(|e| format!("boot {e}")))?;
    tk.boot = t.elapsed().as_secs_f64();
    let t = Instant::now();
    let cl = boot.cluster as u64;
    let rs = boot.record_size as usize;
    let mut r0 = doc_tai(hs, boot.mft_lcn * cl, rs).map_err(|e| format!("doc_ban_ghi_0 loi={e}"))?;
    apply_fixup(&mut r0).map_err(|e| format!("ban_ghi_0 {e}"))?;
    let mut runs: Vec<Run> = vec![];
    let (mut data_size, mut init_size) = (0u64, 0u64);
    let mut al_mft: Option<Vec<AlEntry>> = None;
    for at in attrs(&r0) {
        if at.typ == ATTR_DATA && at.name_len == 0 {
            if let Some((lv, ds, is, mp)) = at.nonres_info() {
                if lv == 0 {
                    data_size = ds;
                    init_size = is;
                }
                runs.extend(runs_from(mp, lv));
            }
        }
        if at.typ == ATTR_ATTRIBUTE_LIST {
            al_mft = Some(if let Some(v) = at.value() {
                parse_attr_list(v)
            } else if let Some((_, ds, _, mp)) = at.nonres_info() {
                let mut v = vec![];
                for r in runs_from(mp, 0) {
                    if let Some(l) = r.lcn {
                        if let Ok(b) = doc_tai(hs, l * cl, (r.len * cl) as usize) {
                            v.extend(b);
                        }
                    }
                }
                v.truncate(ds as usize);
                parse_attr_list(&v)
            } else {
                vec![]
            });
        }
    }
    if let Some(al) = &al_mft {
        let mut seen = HashSet::new();
        for e in al.iter().filter(|e| e.typ == ATTR_DATA && e.name_len == 0 && (e.record & IDX) != 0) {
            let ri = e.record & IDX;
            if !seen.insert(ri) {
                continue;
            }
            if let Some((Some(vo), _)) = map_range(&runs, cl, ri * rs as u64, rs as u64).first() {
                if let Ok(mut b) = doc_tai(hs, *vo, rs) {
                    if apply_fixup(&mut b).is_ok() {
                        for at in attrs(&b) {
                            if at.typ == ATTR_DATA && at.name_len == 0 {
                                if let Some((lv, _, _, mp)) = at.nonres_info() {
                                    if lv > 0 {
                                        runs.extend(runs_from(mp, lv));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        runs.sort_by_key(|r| r.vcn);
    }
    tk.ban_ghi_0 = t.elapsed().as_secs_f64();
    tk.so_doan = runs.iter().filter(|r| r.lcn.is_some()).count();
    let tong = init_size.min(data_size);
    if tong == 0 || runs.is_empty() {
        return Err("mft_rong".into());
    }
    Ok(BoCucMft { runs, cl, rs, tong })
}

struct Khuc {
    so: usize,
    buf: DemCan,
    off: u64,
    len: usize,
}

/// One name in a chunk's results: position within the chunk's name block.
/// Một tên trong kết quả khối: vị trí trong khối tên của khối.
#[derive(Clone, Copy)]
struct TenMau {
    cha: u32,
    ten_o: u32,
    ten_d: u32,
    gap_o: u32,
    gap_d: u32,
}

struct BgMau {
    idx: u32,
    seq: u16,
    tm: bool,
    dau_ten: u32,
    so_ten: u16,
}

struct TenNgoai {
    goc: u32,
    goc_seq: u16,
    cha: u32,
    hang: u8,
    ten: Vec<u8>,
}

#[derive(Default)]
struct KhucKq {
    bg: Vec<BgMau>,
    ds_ten: Vec<TenMau>,
    ten: Vec<u8>,
    gap: Vec<u8>,
    ngoai: Vec<TenNgoai>,
    /// Direct child directories of $Extend (record, sequence).
    /// Thư mục con trực tiếp của $Extend (bản ghi, lần dùng).
    extend_con: Vec<(u32, u16)>,
    fixup_hong: u64,
    ban: f64,
}

fn hang_ten(ns: u8) -> u8 {
    match ns {
        NS_WIN32_DOS | NS_WIN32 => 0,
        NS_POSIX => 1,
        _ => 2,
    }
}

/// Parse one chunk of records.
/// Phân tích một khối bản ghi.
fn phan_tich_khuc(s: &[u8], off: u64, len: usize, rs: usize, n_rec: usize) -> KhucKq {
    let t = Instant::now();
    let mut kq = KhucKq { bg: Vec::with_capacity(len / rs), ten: Vec::with_capacity(len / 32), gap: Vec::with_capacity(len / 32), ..Default::default() };
    let mut tmp = vec![0u8; rs];
    let mut o = 0usize;
    while o + rs <= len {
        let idx = (off as usize + o) / rs;
        if idx >= n_rec {
            break;
        }
        tmp.copy_from_slice(&s[o..o + rs]);
        o += rs;
        let r = parse_record(&mut tmp, idx as u64);
        if r.bad_fixup {
            kq.fixup_hong += 1;
        }
        if !r.ok || !r.in_use {
            continue;
        }
        if r.base != 0 {
            // Extension record: the name belongs to the base record.
            // Bản ghi phụ: tên thuộc về bản ghi gốc.
            for n in r.names.iter().filter(|n| n.ns != NS_DOS) {
                let mut t = Vec::with_capacity(n.name.len());
                utf16_vao(&mut t, &n.name);
                kq.ngoai.push(TenNgoai { goc: (r.base & IDX) as u32, goc_seq: (r.base >> 48) as u16, cha: (n.parent & IDX) as u32, hang: hang_ten(n.ns), ten: t });
            }
            continue;
        }
        let dau_ten = kq.ds_ten.len() as u32;
        let mut chon: Vec<(u8, u32, &FName)> = Vec::with_capacity(r.names.len());
        let co_khac_dos = r.names.iter().any(|n| n.ns != NS_DOS);
        for n in &r.names {
            if co_khac_dos && n.ns == NS_DOS {
                continue;
            }
            chon.push((hang_ten(n.ns), (n.parent & IDX) as u32, n));
        }
        chon.sort_by_key(|c| c.0);
        let mut so_ten = 0u16;
        for &(_, cha, n) in &chon {
            if so_ten == 0 && !nhan_ban_ghi(idx as u32, cha) {
                if cha == EXTEND && r.dir && idx as u32 >= SO_HE_THONG {
                    kq.extend_con.push((idx as u32, r.seq));
                }
                break; // primary entry under $Extend or a system file: drop the whole record / mục chính dưới $Extend hoặc tệp hệ thống: bỏ cả bản ghi
            }
            let ten_o = kq.ten.len() as u32;
            utf16_vao(&mut kq.ten, &n.name);
            let ten_d = kq.ten.len() as u32 - ten_o;
            // drop duplicate links (same parent, same name)
            // bỏ liên kết trùng (cùng cha, cùng tên)
            let moi = &kq.ten[ten_o as usize..];
            let trung = kq.ds_ten[dau_ten as usize..].iter().any(|x| x.cha == cha && &kq.ten[x.ten_o as usize..(x.ten_o + x.ten_d) as usize] == moi);
            if trung || so_ten == u16::MAX {
                kq.ten.truncate(ten_o as usize);
                continue;
            }
            let gap_o = kq.gap.len() as u32;
            gap_vao(&mut kq.gap, &kq.ten[ten_o as usize..]);
            kq.gap.pop(); // drop byte 0 (the table adds it itself) / bỏ byte 0 (bảng tự thêm)
            let gap_d = kq.gap.len() as u32 - gap_o;
            kq.ds_ten.push(TenMau { cha, ten_o, ten_d, gap_o, gap_d });
            so_ten += 1;
        }
        // Also record base records without a name (the name may be in an extension record).
        // Ghi cả bản ghi gốc không có tên (tên có thể nằm ở bản ghi phụ).
        kq.bg.push(BgMau { idx: idx as u32, seq: r.seq, tm: r.dir, dau_ten, so_ten });
    }
    kq.ban = t.elapsed().as_secs_f64();
    kq
}

/// Read the $MFT of drive `o` raw and build the table. Needs drive read access.
/// Đọc thô $MFT của ổ `o` và dựng bảng. Cần quyền đọc ổ.
pub fn lap_tu_mft(o: &str) -> Result<(Bang, ThongKeMft), String> {
    let mut tk = ThongKeMft::default();
    let t0 = Instant::now();
    let hs = mo_o(o, NO_BUF).map_err(|e| format!("mo_o loi={e}"))?;
    tk.mo_o = t0.elapsed().as_secs_f64();
    let bc = bo_cuc(&hs, &mut tk)?;
    drop(hs);
    tk.chuan_bi = t0.elapsed().as_secs_f64();
    let (cl, rs, tong) = (bc.cl, bc.rs, bc.tong);
    let n_rec = ((tong / rs as u64) as usize).min(TRAN_BAN_GHI as usize);
    tk.so_ban_ghi = n_rec as u64;

    let so_pt = std::thread::available_parallelism().map(|v| v.get()).unwrap_or(4).clamp(2, 8) - 1;
    tk.so_luong_phan_tich = so_pt;
    let (tx_trong, rx_trong) = mpsc::channel::<DemCan>();
    let (tx_day, rx_day) = mpsc::channel::<Khuc>();
    let (tx_kq, rx_kq) = mpsc::channel::<(usize, KhucKq)>();
    for _ in 0..SO_DEM {
        let _ = tx_trong.send(DemCan::moi(KHUC));
    }
    let runs_r = bc.runs.clone();
    let o_r = o.to_string();
    // ---- reader thread ----
    // ---- luồng đọc ----
    let doc = std::thread::Builder::new()
        .name("mft-doc".into())
        .spawn(move || -> (f64, u64, Option<u32>) {
            let h = match mo_o(&o_r, NO_BUF | OVERLAPPED_FLAG) {
                Ok(h) => h,
                Err(e) => return (0.0, 0, Some(e)),
            };
            let evs: Vec<H> = (0..16).map(|_| H(unsafe { CreateEventW(std::ptr::null_mut(), 1, 0, std::ptr::null()) })).collect();
            let mut ovs: Vec<Box<Ov>> = (0..16).map(|i| Box::new(Ov::tai(0, evs[i].0))).collect();
            let (mut ban, mut byte) = (0f64, 0u64);
            let mut off = 0u64;
            let mut so = 0usize;
            while off < tong {
                let len = ((tong - off) as usize).min(KHUC);
                let len_r = len.div_ceil(cl as usize) * cl as usize;
                let len_r = len_r.min(KHUC);
                let Ok(mut buf) = rx_trong.recv() else { break };
                let t = Instant::now();
                let mut manh = vec![];
                let mut bo = 0u64;
                for (vo, n) in map_range(&runs_r, cl, off, len_r as u64) {
                    match vo {
                        None => buf.s()[bo as usize..(bo + n) as usize].fill(0),
                        Some(vo) => {
                            let mut k = 0;
                            while k < n {
                                let m = (n - k).min(MANH);
                                manh.push((vo + k, bo + k, m));
                                k += m;
                            }
                        }
                    }
                    bo += n;
                }
                for lo in manh.chunks(16) {
                    for (i, &(vo, b0, m)) in lo.iter().enumerate() {
                        *ovs[i] = Ov::tai(vo, evs[i].0);
                        let p = unsafe { buf.p.add(b0 as usize) };
                        let ok = unsafe { ReadFile(h.0, p as *mut c_void, m as u32, std::ptr::null_mut(), &mut *ovs[i]) };
                        if ok == 0 && loi_cuoi() != 997 {
                            let e = loi_cuoi();
                            // wait for the batch's submitted requests to finish before returning the buffer
                            // chờ các yêu cầu đã gửi trong lô xong trước khi trả vùng đệm
                            for ov in ovs.iter_mut().take(i) {
                                let mut r = 0u32;
                                unsafe { GetOverlappedResult(h.0, &mut **ov, &mut r, 1) };
                            }
                            return (ban, byte, Some(e));
                        }
                    }
                    let mut loi = None;
                    for ov in ovs.iter_mut().take(lo.len()) {
                        let mut r = 0u32;
                        if unsafe { GetOverlappedResult(h.0, &mut **ov, &mut r, 1) } == 0 {
                            loi = Some(loi_cuoi());
                        }
                        byte += r as u64;
                    }
                    if let Some(e) = loi {
                        return (ban, byte, Some(e));
                    }
                }
                ban += t.elapsed().as_secs_f64();
                if tx_day.send(Khuc { so, buf, off, len }).is_err() {
                    break;
                }
                so += 1;
                off += len as u64;
            }
            (ban, byte, None)
        })
        .map_err(|_| "khong_tao_duoc_luong_doc".to_string())?;

    // ---- parsing threads ----
    // ---- các luồng phân tích ----
    let rx_day = Arc::new(Mutex::new(rx_day));
    let mut cac_pt = Vec::new();
    for i in 0..so_pt {
        let rx = rx_day.clone();
        let tx_kq = tx_kq.clone();
        let tx_trong = tx_trong.clone();
        let h = std::thread::Builder::new()
            .name(format!("mft-pt{i}"))
            .spawn(move || loop {
                let k = {
                    let g = rx.lock().unwrap_or_else(|e| e.into_inner());
                    g.recv()
                };
                let Ok(mut k) = k else { break };
                let kq = phan_tich_khuc(k.buf.s(), k.off, k.len, rs, n_rec);
                let _ = tx_trong.send(k.buf);
                if tx_kq.send((k.so, kq)).is_err() {
                    break;
                }
            })
            .map_err(|_| "khong_tao_duoc_luong_phan_tich".to_string())?;
        cac_pt.push(h);
    }
    drop(tx_kq);
    drop(tx_trong);

    // ---- merge in chunk order ----
    // ---- ghép theo thứ tự khối ----
    let mut b = Bang::moi(o);
    let uoc = n_rec + n_rec / 16;
    b.dat_cho(n_rec, uoc, uoc * 24);
    let mut dung = vec![0u8; n_rec]; // base records in use: 1 file, 2 directory / bản ghi gốc đang dùng: 1 tệp, 2 thư mục
    let mut cho: BTreeMap<usize, KhucKq> = BTreeMap::new();
    let mut ke = 0usize;
    let mut ngoai: Vec<TenNgoai> = Vec::new();
    let mut extend_con: Vec<(u32, u16)> = Vec::new();
    let mut ghep = 0f64;
    for (so, kq) in rx_kq.iter() {
        cho.insert(so, kq);
        while let Some(kq) = cho.remove(&ke) {
            let t = Instant::now();
            tk.phan_tich += kq.ban;
            tk.fixup_hong += kq.fixup_hong;
            ghep_khuc(&mut b, &kq, &mut dung);
            ngoai.extend(kq.ngoai);
            extend_con.extend(kq.extend_con);
            ke += 1;
            ghep += t.elapsed().as_secs_f64();
        }
    }
    for h in cac_pt {
        let _ = h.join();
    }
    let (ban_doc, byte, loi) = doc.join().map_err(|_| "luong_doc_hong".to_string())?;
    tk.doc = ban_doc;
    tk.byte_doc = byte;
    if let Some(e) = loi {
        return Err(format!("doc_mft loi={e}"));
    }
    if !cho.is_empty() {
        return Err("thieu_khoi_mft".into());
    }
    let t = Instant::now();
    tk.ban_ghi_phu_co_ten = ngoai.len() as u64;
    ghep_ngoai(&mut b, ngoai, &dung);
    tk.cay_extend_bo = b.bo_cay_extend(&extend_con);
    tk.cay_extend_thu_muc = b.extend.len() as u64;
    ghep += t.elapsed().as_secs_f64();
    tk.ghep = ghep;
    b.so_lan_doi = 0;
    b.thu_gon_bo_nho();
    tk.tong = t0.elapsed().as_secs_f64();
    Ok((b, tk))
}

fn ghep_khuc(b: &mut Bang, kq: &KhucKq, dung: &mut [u8]) {
    for m in &kq.bg {
        let i = m.idx as usize;
        dung[i] = if m.tm { 2 } else { 1 };
        b.seq[i] = m.seq;
        if m.so_ten == 0 {
            b.co[i] = if m.tm { CO_TM } else { 0 };
            continue;
        }
        let mut dau = KHONG;
        let mut phu: Vec<u32> = Vec::new(); // no allocation when there is only one link / không cấp phát khi chỉ có một liên kết
        for t in &kq.ds_ten[m.dau_ten as usize..m.dau_ten as usize + m.so_ten as usize] {
            let ten = &kq.ten[t.ten_o as usize..(t.ten_o + t.ten_d) as usize];
            let gap = &kq.gap[t.gap_o as usize..(t.gap_o + t.gap_d) as usize];
            let e = b.them_muc_da_gap(m.idx, t.cha, ten, gap);
            if dau == KHONG {
                dau = e;
            } else {
                phu.push(e);
            }
        }
        b.co[i] = CO_SONG | if m.tm { CO_TM } else { 0 };
        b.dau[i] = dau;
        if !phu.is_empty() {
            b.phu.insert(m.idx, phu);
        }
        b.so_bg_song += 1;
    }
}

/// Names stored in extension records (files with very many hard links or attributes).
/// Tên nằm ở bản ghi phụ (tệp có rất nhiều liên kết cứng hoặc thuộc tính).
fn ghep_ngoai(b: &mut Bang, mut ngoai: Vec<TenNgoai>, dung: &[u8]) {
    if ngoai.is_empty() {
        return;
    }
    ngoai.sort_by_key(|n| (n.goc, n.hang));
    let mut theo: HashMap<u32, Vec<TenNgoai>> = HashMap::new();
    for n in ngoai {
        let g = n.goc as usize;
        if g >= dung.len() || dung[g] == 0 || b.seq[g] != n.goc_seq {
            continue; // base record no longer in use or its sequence changed: orphan / bản ghi gốc không còn dùng hoặc đã đổi lần dùng: mồ côi
        }
        theo.entry(n.goc).or_default().push(n);
    }
    let mut goc: Vec<u32> = theo.keys().copied().collect();
    goc.sort_unstable();
    for g in goc {
        let them = &theo[&g];
        let mut ds: Vec<(u32, Vec<u8>)> = b.lien_ket(g).into_iter().map(|(c, t)| (c, t.to_vec())).collect();
        for n in them {
            if ds.is_empty() && !nhan_ban_ghi(g, n.cha) {
                break;
            }
            if !ds.iter().any(|(c, t)| *c == n.cha && *t == n.ten) {
                ds.push((n.cha, n.ten.clone()));
            }
        }
        if ds.is_empty() {
            continue;
        }
        let seq = b.seq[g as usize];
        let tm = dung[g as usize] == 2;
        let r: Vec<(u32, &[u8])> = ds.iter().map(|(c, t)| (*c, t.as_slice())).collect();
        b.dat_lien_ket(g, seq, tm, &r);
    }
}

/// Hard-link sets according to the on-disk MFT, only for records with >= 2 links
/// (or present in `giu`): file ID -> [(parent, UTF-8 name hash)]. Reads sequentially on one
/// thread, without building a table (lightweight). Picks names the same way as when building (drops the DOS name when
/// another name exists, drops duplicates, names in extension records), and drops records whose primary link
/// lies in the $Extend tree according to `trong_extend`.
/// Tập liên kết cứng theo MFT trên đĩa, chỉ cho bản ghi có >= 2 liên kết
/// (hoặc có trong `giu`): mã tệp -> [(cha, băm tên UTF-8)]. Đọc tuần tự một
/// luồng, không dựng bảng (nhẹ). Chọn tên giống lúc lập (bỏ tên DOS khi có
/// tên khác, bỏ trùng, tên ở bản ghi phụ), và bỏ bản ghi có liên kết chính
/// thuộc cây $Extend theo `trong_extend`.
pub fn lien_ket_nhieu(o: &str, giu: &HashSet<u32>, trong_extend: impl Fn(u32) -> bool) -> Result<(HashMap<u64, Vec<(u64, u64)>>, f64), String> {
    let t0 = Instant::now();
    let hs = mo_o(o, NO_BUF).map_err(|e| format!("mo_o loi={e}"))?;
    let mut tk = ThongKeMft::default();
    let bc = bo_cuc(&hs, &mut tk)?;
    let rs = bc.rs;
    let n_rec = ((bc.tong / rs as u64) as usize).min(TRAN_BAN_GHI as usize);
    // base records to keep: idx -> (seq, [(rank, parent, hash)])
    // bản ghi gốc cần giữ: idx -> (seq, [(hạng, cha, băm)])
    let mut goc: HashMap<u32, (u16, Vec<(u8, u32, u64)>)> = HashMap::new();
    let mut ngoai: Vec<(u32, u16, u8, u32, u64)> = Vec::new();
    let mut off = 0u64;
    while off < bc.tong {
        let len = ((bc.tong - off) as usize).min(KHUC);
        let mut buf = vec![0u8; len];
        let mut bo = 0usize;
        for (vo, n) in map_range(&bc.runs, bc.cl, off, len as u64) {
            if let Some(vo) = vo {
                let mut k = 0u64;
                while k < n {
                    let m = (n - k).min(MANH);
                    let d = doc_tai(&hs, vo + k, m as usize).map_err(|e| format!("doc_mft loi={e}"))?;
                    buf[bo + k as usize..bo + (k + m) as usize].copy_from_slice(&d);
                    k += m;
                }
            }
            bo += n as usize;
        }
        let mut tmp = vec![0u8; rs];
        let mut p = 0usize;
        while p + rs <= len {
            let idx = (off as usize + p) / rs;
            if idx >= n_rec {
                break;
            }
            tmp.copy_from_slice(&buf[p..p + rs]);
            p += rs;
            let r = parse_record(&mut tmp, idx as u64);
            if !r.ok || !r.in_use {
                continue;
            }
            let ten: Vec<(u8, u32, u64)> = {
                let co_khac_dos = r.names.iter().any(|n| n.ns != NS_DOS);
                r.names
                    .iter()
                    .filter(|n| !(co_khac_dos && n.ns == NS_DOS))
                    .map(|n| (hang_ten(n.ns), (n.parent & IDX).min(u32::MAX as u64 - 1) as u32, bam(&utf16_sang_utf8(&n.name))))
                    .collect()
            };
            if r.base != 0 {
                for t in ten {
                    ngoai.push(((r.base & IDX) as u32, (r.base >> 48) as u16, t.0, t.1, t.2));
                }
                continue;
            }
            if ten.len() >= 2 || r.has_attr_list || giu.contains(&(idx as u32)) {
                goc.insert(idx as u32, (r.seq, ten));
            }
        }
        off += len as u64;
    }
    // DOS names in extension records are not taken (same as when building)
    // tên DOS ở bản ghi phụ không được lấy (giống lúc lập)
    for (g, s, h, c, b) in ngoai {
        if h == 2 {
            continue;
        }
        if let Some(x) = goc.get_mut(&g) {
            if x.0 == s {
                x.1.push((h, c, b));
            }
        }
    }
    let mut ra = HashMap::new();
    for (idx, (seq, mut ten)) in goc {
        ten.sort_by_key(|t| t.0);
        let mut ds: Vec<(u64, u64)> = Vec::new();
        for (_, c, b) in ten {
            if ds.is_empty() && (idx < SO_HE_THONG || trong_extend(c)) {
                break;
            }
            if !ds.contains(&(c as u64, b)) {
                ds.push((c as u64, b));
            }
        }
        if ds.len() >= 2 || (giu.contains(&idx) && !ds.is_empty()) {
            ra.insert(((seq as u64) << 48) | idx as u64, ds);
        }
    }
    Ok((ra, t0.elapsed().as_secs_f64()))
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn map_range_qua_hai_doan() {
        let runs = vec![Run { vcn: 0, lcn: Some(100), len: 2 }, Run { vcn: 2, lcn: None, len: 1 }, Run { vcn: 3, lcn: Some(50), len: 4 }];
        let cl = 4096;
        let m = map_range(&runs, cl, 4096, 4 * 4096);
        assert_eq!(m, vec![(Some(101 * 4096), 4096), (None, 4096), (Some(50 * 4096), 2 * 4096)]);
        let bc = BoCucMft { runs, cl, rs: 1024, tong: 7 * 4096 };
        assert_eq!(bc.vi_tri(0), Some(100 * 4096));
        assert_eq!(bc.vi_tri(9), None, "vùng thưa");
        assert_eq!(bc.vi_tri(12), Some(50 * 4096));
        assert_eq!(bc.vi_tri(28), None, "ngoài $MFT");
    }
}
