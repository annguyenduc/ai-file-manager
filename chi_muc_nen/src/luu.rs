//! Save and load the table, and the journal position checkpoint file.
//! Lưu và nạp bảng, và tệp mốc vị trí nhật ký.
//!
//! Current format CMNEN002 (little-endian), 128-byte header = 8-byte signature +
//! 15 u64 values: format version (2), record count, entry count, byte size of the separate
//! name block, byte size of the folded-name block, $Extend tree directory count, journal ID, journal
//! position, drive serial, drive letter, body hash, 4 reserved. Body (each part padded to a multiple of
//! 8 bytes): seq (u16 x records), flags (u8 x records), entry record (u32 x
//! entries), entry parent (u32 x entries), "original name equals folded name" bitmap (1 bit x
//! entries), $Extend tree ((u32 record, u32 sequence) x directory count), separate name block
//! (only names differing from the folded name, in entry order), folded-name block (all entries, in entry
//! order). Each name ends with byte 0.
//! Định dạng hiện hành CMNEN002 (little-endian), đầu 128 byte = dấu 8 byte +
//! 15 số u64: phiên bản định dạng (2), số bản ghi, số mục, số byte khối tên
//! riêng, số byte khối tên gập, số thư mục cây $Extend, mã nhật ký, vị trí
//! nhật ký, sê-ri ổ, chữ ổ, băm thân, 4 số dự phòng. Thân (mỗi phần đệm tròn
//! 8 byte): seq (u16 x bản ghi), cờ (u8 x bản ghi), bản ghi của mục (u32 x
//! mục), cha của mục (u32 x mục), bitmap "tên gốc trùng tên gập" (1 bit x
//! mục), cây $Extend ((u32 bản ghi, u32 lần dùng) x số thư mục), khối tên riêng
//! (chỉ tên khác tên gập, theo thứ tự mục), khối tên gập (mọi mục, theo thứ tự
//! mục). Mỗi tên kết thúc bằng byte 0.
//!
//! The whole folded-name block is saved, so loading just reads sequentially and scans for byte 0, without
//! refolding 3.7 million names. Files with a wrong signature, wrong version (including the old CMNEN001), wrong
//! length, wrong hash or bad structure are all rejected: the process re-reads the MFT.
//! Lưu cả khối tên gập nên lúc nạp chỉ đọc tuần tự rồi dò byte 0, không phải
//! gập lại 3,7 triệu tên. Tệp sai dấu, sai phiên bản (kể cả CMNEN001 cũ), sai
//! độ dài, sai băm hay sai cấu trúc đều bị từ chối: tiến trình đọc lại MFT.
//!
//! Writing: build the file image in memory (the caller holds the read lock meanwhile),
//! then write to a temp file, sync, and rename over the old one (without the lock). A power loss midway
//! does not corrupt the old file. Dead entries are not written (the file is always compact).
//! Ghi: dựng ảnh tệp trong bộ nhớ (người gọi giữ khoá đọc trong lúc này),
//! rồi ghi ra tệp tạm, sync, đổi tên đè (không giữ khoá). Mất điện giữa chừng
//! không làm hỏng tệp cũ. Mục chết không được ghi (tệp luôn là bản gọn).

use std::io::{Read, Write};
use std::path::Path;
use std::time::Instant;

use memchr::{memchr, memchr_iter};

use crate::bang::{Bang, CO_SONG, KHONG, TEN_O_GAP, TRAN_BAN_GHI};

const DAU: &[u8; 8] = b"CMNEN002";
const DAU_CU: &[u8; 8] = b"CMNEN001";
const PHIEN_BAN: u64 = 2;
const DAI_DAU: usize = 128;

fn sai(lo: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, format!("tep_chi_muc_hong:{lo}"))
}

fn nhu_byte<T: Copy>(v: &[T]) -> &[u8] {
    // Safe: only used for u8/u16/u32 (no padding bytes).
    // An toàn: chỉ dùng cho u8/u16/u32 (không có byte đệm).
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(v)) }
}

fn tron8(x: usize) -> usize {
    x.div_ceil(8) * 8
}

/// 64-bit hash over 8-byte words, independent of how writes/reads are chunked.
/// Băm 64 bit theo từng 8 byte, không phụ thuộc cách chia khúc khi ghi/đọc.
#[derive(Clone)]
struct Bam {
    h: u64,
    du: [u8; 8],
    n: usize,
    tong: u64,
}

impl Bam {
    fn moi() -> Bam {
        Bam { h: 0x9E37_79B9_7F4A_7C15, du: [0; 8], n: 0, tong: 0 }
    }
    fn tron(&mut self, w: u64) {
        self.h = (self.h ^ w).wrapping_mul(0xFF51_AFD7_ED55_8CCD).rotate_left(29);
    }
    fn them(&mut self, mut b: &[u8]) {
        self.tong += b.len() as u64;
        if self.n > 0 {
            let k = (8 - self.n).min(b.len());
            self.du[self.n..self.n + k].copy_from_slice(&b[..k]);
            self.n += k;
            b = &b[k..];
            if self.n < 8 {
                return;
            }
            let w = u64::from_le_bytes(self.du);
            self.tron(w);
            self.n = 0;
        }
        let mut c = b.chunks_exact(8);
        for x in &mut c {
            self.tron(u64::from_le_bytes(x.try_into().unwrap()));
        }
        let r = c.remainder();
        self.du[..r.len()].copy_from_slice(r);
        self.n = r.len();
    }
    fn xong(mut self) -> u64 {
        let mut d = [0u8; 8];
        d[..self.n].copy_from_slice(&self.du[..self.n]);
        self.tron(u64::from_le_bytes(d));
        let t = self.tong;
        self.tron(t);
        self.h
    }
}

/// Folded name of entry `e` (without byte 0).
/// Tên gập của mục `e` (không có byte 0).
fn gap_muc(b: &Bang, e: u32) -> &[u8] {
    let o = b.vt_gap[e as usize] as usize;
    let j = memchr(0, &b.gap[o..]).unwrap_or(b.gap.len() - o);
    &b.gap[o..o + j]
}

/// Call `f(idx, e, chia_se, new folded position)` for every live entry in write order.
/// `chia_se`: the original name equals the folded name (not stored separately).
/// Gọi `f(idx, e, chia_se, vị trí gập mới)` cho mọi mục sống theo thứ tự ghi.
/// `chia_se`: tên gốc trùng tên gập (không lưu riêng).
fn moi_muc_ghi(b: &Bang, mut f: impl FnMut(u32, u32, bool, usize)) {
    let mut g0 = 0usize;
    for idx in 0..b.seq.len() as u32 {
        b.moi_muc(idx, |e| {
            let g = gap_muc(b, e);
            let chia_se = g0 < TEN_O_GAP as usize && b.ten_muc(e) == g;
            f(idx, e, chia_se, g0);
            g0 += g.len() + 1;
        });
    }
}

/// Build the table's CMNEN002 file image in memory (exact size, a single allocation,
/// two passes over the entries: measure sizes, then fill all parts at once).
/// Dựng ảnh tệp CMNEN002 của bảng trong bộ nhớ (đúng cỡ, một lần cấp phát,
/// hai lượt qua các mục: đếm cỡ rồi điền mọi phần cùng lúc).
pub fn ma_hoa(b: &Bang) -> Vec<u8> {
    let nb = b.seq.len();
    let (mut nm, mut n_ten, mut n_gap) = (0usize, 0usize, 0usize);
    moi_muc_ghi(b, |_, e, chia_se, _| {
        nm += 1;
        n_gap += gap_muc(b, e).len() + 1;
        if !chia_se {
            n_ten += b.ten_muc(e).len() + 1;
        }
    });
    let mut ext: Vec<(u32, u16)> = b.extend.iter().map(|(&i, &s)| (i, s)).collect();
    ext.sort_unstable();
    // positions of the parts
    // vị trí các phần
    let o_seq = DAI_DAU;
    let o_co = o_seq + tron8(nb * 2);
    let o_bg = o_co + tron8(nb);
    let o_cha = o_bg + tron8(nm * 4);
    let o_chia = o_cha + tron8(nm * 4);
    let o_ext = o_chia + tron8(nm.div_ceil(8));
    let o_ten = o_ext + ext.len() * 8;
    let o_gap = o_ten + tron8(n_ten);
    let tong = o_gap + tron8(n_gap);
    let mut v: Vec<u8> = vec![0u8; tong];
    v[o_seq..o_seq + nb * 2].copy_from_slice(nhu_byte(&b.seq));
    for (d, &c) in v[o_co..o_co + nb].iter_mut().zip(&b.co) {
        *d = if c & CO_SONG != 0 { c } else { 0 };
    }
    for (k, (i, s)) in ext.iter().enumerate() {
        v[o_ext + k * 8..o_ext + k * 8 + 4].copy_from_slice(&i.to_le_bytes());
        v[o_ext + k * 8 + 4..o_ext + k * 8 + 8].copy_from_slice(&(*s as u32).to_le_bytes());
    }
    let (mut k, mut pt, mut pg) = (0usize, o_ten, o_gap);
    moi_muc_ghi(b, |idx, e, chia_se, _| {
        v[o_bg + k * 4..o_bg + k * 4 + 4].copy_from_slice(&idx.to_le_bytes());
        v[o_cha + k * 4..o_cha + k * 4 + 4].copy_from_slice(&b.m_cha[e as usize].to_le_bytes());
        if chia_se {
            v[o_chia + k / 8] |= 1 << (k % 8);
        } else {
            let t = b.ten_muc(e);
            v[pt..pt + t.len()].copy_from_slice(t);
            pt += t.len() + 1;
        }
        let g = gap_muc(b, e);
        v[pg..pg + g.len()].copy_from_slice(g);
        pg += g.len() + 1;
        k += 1;
    });
    debug_assert_eq!((k, pt, pg), (nm, o_ten + n_ten, o_gap + n_gap));
    let mut h = Bam::moi();
    h.them(&v[DAI_DAU..]);
    let bam = h.xong();
    let so_o = b.o.as_bytes().first().copied().unwrap_or(0) as u64;
    let mut dau = Vec::with_capacity(DAI_DAU);
    dau.extend_from_slice(DAU);
    for x in [PHIEN_BAN, nb as u64, nm as u64, n_ten as u64, n_gap as u64, ext.len() as u64, b.ma_nk, b.usn as u64, b.seri as u64, so_o, bam, 0, 0, 0, 0] {
        dau.extend_from_slice(&x.to_le_bytes());
    }
    v[..DAI_DAU].copy_from_slice(&dau);
    v
}

/// Write the file image to `duong` (temp file, sync, rename over). Returns the byte count.
/// Ghi ảnh tệp ra `duong` (tệp tạm, sync, đổi tên đè). Trả số byte.
pub fn ghi_tep(anh: &[u8], duong: &Path) -> std::io::Result<u64> {
    let tam = duong.with_extension("tam");
    {
        let mut f = std::fs::File::create(&tam)?;
        f.write_all(anh)?;
        f.sync_all()?;
    }
    std::fs::rename(&tam, duong)?;
    Ok(anh.len() as u64)
}

/// Write the table to `duong`. Returns the file's byte count.
/// Ghi bảng ra `duong`. Trả số byte của tệp.
pub fn ghi(b: &Bang, duong: &Path) -> std::io::Result<u64> {
    ghi_tep(&ma_hoa(b), duong)
}

/// Durations of the load steps (seconds) and byte count.
/// Thời gian các bước nạp (giây) và số byte.
#[derive(Clone, Debug, Default)]
pub struct ThoiGianNap {
    /// Open the file (including antivirus scanning time, if any).
    /// Mở tệp (gồm cả thời gian quét của phần mềm diệt virus nếu có).
    pub mo: f64,
    /// Read the whole file sequentially into the arrays.
    /// Đọc tuần tự toàn bộ tệp vào các mảng.
    pub doc: f64,
    /// Verify the hash, build name positions, primary/secondary entries, check the structure.
    /// Kiểm băm, dựng vị trí tên, mục chính/phụ, kiểm cấu trúc.
    pub dung: f64,
    pub byte: u64,
}

/// Read exactly `n` elements of T, then skip the padding to a multiple of 8; feed into the hash.
/// Đọc đúng `n` phần tử T rồi đọc bỏ phần đệm tròn 8; cộng vào băm.
fn doc_mang<T: Copy + Default, R: Read>(f: &mut R, n: usize, them: usize, bam: &mut Bam) -> std::io::Result<Vec<T>> {
    let mut v: Vec<T> = Vec::with_capacity(n + them);
    v.resize(n, T::default());
    // Safe: T is a plain integer, every byte sequence is valid.
    // An toàn: T là số nguyên thuần, mọi dãy byte đều hợp lệ.
    let b = unsafe { std::slice::from_raw_parts_mut(v.as_mut_ptr() as *mut u8, n * std::mem::size_of::<T>()) };
    f.read_exact(b)?;
    bam.them(b);
    let du = tron8(b.len()) - b.len();
    let mut d = [0u8; 8];
    f.read_exact(&mut d[..du])?;
    bam.them(&d[..du]);
    Ok(v)
}

/// Load the table from `duong` for drive `o`. One sequential pass, no name refolding.
/// Nạp bảng từ `duong` cho ổ `o`. Đọc tuần tự một lượt, không gập lại tên.
pub fn nap(duong: &Path, o: &str) -> std::io::Result<(Bang, ThoiGianNap)> {
    use std::os::windows::fs::OpenOptionsExt;
    let mut tg = ThoiGianNap::default();
    let t = Instant::now();
    // FILE_FLAG_SEQUENTIAL_SCAN: aggressive read-ahead, pages not kept long in the cache
    // FILE_FLAG_SEQUENTIAL_SCAN: đọc trước mạnh, không giữ trang lâu trong bộ đệm
    let f = std::fs::OpenOptions::new().read(true).custom_flags(0x0800_0000).open(duong)?;
    let dai = f.metadata()?.len();
    tg.mo = t.elapsed().as_secs_f64();
    let b = nap_tu(f, dai, o, &mut tg)?;
    Ok((b, tg))
}

/// Load from a sequential reader of `dai` bytes (file or memory).
/// Nạp từ một nguồn đọc tuần tự dài `dai` byte (tệp hoặc bộ nhớ).
pub fn nap_tu<R: Read>(mut f: R, dai: u64, o: &str, tg: &mut ThoiGianNap) -> std::io::Result<Bang> {
    let t = Instant::now();
    tg.byte = dai;
    let mut d = [0u8; DAI_DAU];
    if dai < 8 {
        return Err(sai("ngan"));
    }
    f.read_exact(&mut d[..8])?;
    if &d[..8] == DAU_CU {
        return Err(sai("phien_ban_cu_CMNEN001"));
    }
    if &d[..8] != DAU {
        return Err(sai("dau"));
    }
    if dai < DAI_DAU as u64 {
        return Err(sai("ngan"));
    }
    f.read_exact(&mut d[8..])?;
    let u = |i: usize| u64::from_le_bytes(d[8 + i * 8..16 + i * 8].try_into().unwrap());
    if u(0) != PHIEN_BAN {
        return Err(sai("phien_ban"));
    }
    let (nb, nm, nt, ng, ne) = (u(1), u(2), u(3), u(4), u(5));
    if nb > TRAN_BAN_GHI as u64 || nm > u32::MAX as u64 - 1 || nt >= TEN_O_GAP as u64 || ng > u32::MAX as u64 - 1 || ne > nb {
        return Err(sai("do_dai"));
    }
    let (nb, nm, nt, ng, ne) = (nb as usize, nm as usize, nt as usize, ng as usize, ne as usize);
    let tr = |x: u128| x.div_ceil(8) * 8;
    let du_kien = DAI_DAU as u128 + tr(nb as u128 * 2) + tr(nb as u128) + 2 * tr(nm as u128 * 4) + tr((nm as u128).div_ceil(8)) + ne as u128 * 8 + tr(nt as u128) + tr(ng as u128);
    if du_kien != dai as u128 {
        return Err(sai("do_dai"));
    }
    if u(9) != o.as_bytes().first().copied().unwrap_or(0) as u64 {
        return Err(sai("o_khac"));
    }
    let mut bam = Bam::moi();
    let mut b = Bang::moi(o);
    b.ma_nk = u(6);
    b.usn = u(7) as i64;
    b.seri = u(8) as u32;
    let du_them = nm / 32 + 1024;
    b.seq = doc_mang(&mut f, nb, nb / 64, &mut bam)?;
    b.co = doc_mang(&mut f, nb, nb / 64, &mut bam)?;
    b.m_bg = doc_mang(&mut f, nm, du_them, &mut bam)?;
    b.m_cha = doc_mang(&mut f, nm, du_them, &mut bam)?;
    let chia: Vec<u8> = doc_mang(&mut f, nm.div_ceil(8), 0, &mut bam)?;
    let ext: Vec<u32> = doc_mang(&mut f, ne * 2, 0, &mut bam)?;
    b.ten = doc_mang(&mut f, nt, nt / 32 + 4096, &mut bam)?;
    b.gap = doc_mang(&mut f, ng, ng / 32 + 4096, &mut bam)?;
    tg.doc = t.elapsed().as_secs_f64();
    let t = Instant::now();
    if bam.xong() != u(10) {
        return Err(sai("bam"));
    }
    // folded-name positions: scan for byte 0
    // vị trí tên gập: dò byte 0
    let mut vt_gap = Vec::with_capacity(nm + du_them);
    let mut bd = 0usize;
    for z in memchr_iter(0, &b.gap) {
        vt_gap.push(bd as u32);
        bd = z + 1;
    }
    if vt_gap.len() != nm || bd != ng {
        return Err(sai("khoi_gap"));
    }
    // original-name positions: if equal to the folded name point into the folded block, otherwise take the next one in the separate block
    // vị trí tên gốc: trùng tên gập thì trỏ vào khối gập, không thì lần lượt trong khối riêng
    let mut vt_ten = Vec::with_capacity(nm + du_them);
    let mut rieng = memchr_iter(0, &b.ten);
    let mut bd_ten = 0usize;
    for (e, &g) in vt_gap.iter().enumerate() {
        if chia[e / 8] & (1 << (e % 8)) != 0 {
            if g >= TEN_O_GAP {
                return Err(sai("chia_se"));
            }
            vt_ten.push(g | TEN_O_GAP);
        } else {
            let Some(z) = rieng.next() else { return Err(sai("khoi_ten")) };
            vt_ten.push(bd_ten as u32);
            bd_ten = z + 1;
        }
    }
    if rieng.next().is_some() || bd_ten != nt {
        return Err(sai("khoi_ten"));
    }
    b.vt_gap = vt_gap;
    b.vt_ten = vt_ten;
    // primary and secondary entries; check indices
    // mục chính, mục phụ; kiểm chỉ số
    b.dau = vec![KHONG; nb];
    for e in 0..nm {
        let bg = b.m_bg[e];
        if bg as usize >= nb || b.co[bg as usize] & CO_SONG == 0 {
            return Err(sai("ban_ghi_cua_muc"));
        }
        if b.dau[bg as usize] == KHONG {
            b.dau[bg as usize] = e as u32;
        } else {
            b.phu.entry(bg).or_default().push(e as u32);
        }
    }
    let mut song = 0u64;
    for idx in 0..nb {
        if b.co[idx] & CO_SONG != 0 {
            if b.dau[idx] == KHONG {
                return Err(sai("ban_ghi_khong_co_ten"));
            }
            song += 1;
        }
    }
    for c in ext.chunks_exact(2) {
        if c[0] as usize >= nb || c[1] > u16::MAX as u32 {
            return Err(sai("cay_extend"));
        }
        b.extend.insert(c[0], c[1] as u16);
    }
    b.so_bg_song = song;
    b.so_muc_song = nm as u64;
    tg.dung = t.elapsed().as_secs_f64();
    Ok(b)
}

/// Old CMNEN001 format (folded names not stored; loading must refold every name).
/// Kept only for comparison timing (the test tool's `do-nap` command); `nap` rejects it.
/// Định dạng cũ CMNEN001 (không lưu tên gập; lúc nạp phải gập lại mọi tên).
/// Chỉ giữ để đo so sánh (lệnh `do-nap` của công cụ kiểm); `nap` từ chối nó.
pub mod cu {
    use super::*;

    const DAI_DAU_CU: usize = 80;

    struct Ghi<W: Write> {
        w: W,
        bam: Bam,
    }

    impl<W: Write> Ghi<W> {
        fn ghi(&mut self, b: &[u8]) -> std::io::Result<()> {
            self.bam.them(b);
            self.w.write_all(b)
        }
        fn dem8(&mut self, da: u64) -> std::io::Result<()> {
            let k = ((8 - da % 8) % 8) as usize;
            self.ghi(&[0u8; 8][..k])
        }
    }

    /// CMNEN001 file image in memory.
    /// Ảnh tệp CMNEN001 trong bộ nhớ.
    pub fn ma_hoa(b: &Bang) -> Vec<u8> {
        let nb = b.seq.len();
        let mut ds_bg: Vec<u32> = Vec::with_capacity(b.so_muc_song as usize);
        let mut ds_cha: Vec<u32> = Vec::with_capacity(b.so_muc_song as usize);
        let mut dai_ten = 0u64;
        for idx in 0..nb as u32 {
            b.moi_muc(idx, |e| {
                ds_bg.push(idx);
                ds_cha.push(b.m_cha[e as usize]);
                dai_ten += b.ten_muc(e).len() as u64 + 1;
            });
        }
        let mut f: Vec<u8> = vec![0u8; DAI_DAU_CU];
        {
            let mut g = Ghi { w: &mut f, bam: Bam::moi() };
            g.ghi(nhu_byte(&b.seq)).unwrap();
            g.dem8(nb as u64 * 2).unwrap();
            // only keep flags of live records (dead records write 0)
            // chỉ giữ cờ của bản ghi sống (bản ghi chết ghi 0)
            let co: Vec<u8> = b.co.iter().map(|&c| if c & CO_SONG != 0 { c } else { 0 }).collect();
            g.ghi(&co).unwrap();
            g.dem8(nb as u64).unwrap();
            g.ghi(nhu_byte(&ds_bg)).unwrap();
            g.dem8(ds_bg.len() as u64 * 4).unwrap();
            g.ghi(nhu_byte(&ds_cha)).unwrap();
            g.dem8(ds_cha.len() as u64 * 4).unwrap();
            for idx in 0..nb as u32 {
                b.moi_muc(idx, |e| {
                    g.ghi(b.ten_muc(e)).unwrap();
                    g.ghi(&[0]).unwrap();
                });
            }
            g.dem8(dai_ten).unwrap();
            let bam = g.bam.clone().xong();
            drop(g);
            let so_o = b.o.as_bytes().first().copied().unwrap_or(0) as u64;
            let mut dau = Vec::with_capacity(DAI_DAU_CU);
            dau.extend_from_slice(DAU_CU);
            for v in [nb as u64, ds_bg.len() as u64, dai_ten, b.ma_nk, b.usn as u64, b.seri as u64, so_o, bam, 0] {
                dau.extend_from_slice(&v.to_le_bytes());
            }
            f[..DAI_DAU_CU].copy_from_slice(&dau);
        }
        f
    }

    fn doc_mang_cu<T: Copy + Default, R: Read>(f: &mut R, n: usize, bam: &mut Bam, them: usize) -> std::io::Result<Vec<T>> {
        let mut v: Vec<T> = Vec::with_capacity(n + them);
        v.resize(n, T::default());
        // Safe: T is a plain integer, every byte sequence is valid.
        // An toàn: T là số nguyên thuần, mọi dãy byte đều hợp lệ.
        let b = unsafe { std::slice::from_raw_parts_mut(v.as_mut_ptr() as *mut u8, n * std::mem::size_of::<T>()) };
        f.read_exact(b)?;
        bam.them(b);
        let du = (8 - b.len() % 8) % 8;
        let mut d = [0u8; 8];
        f.read_exact(&mut d[..du])?;
        bam.them(&d[..du]);
        Ok(v)
    }

    /// Load a CMNEN001 image (old way: rebuild the folded-name block with `dung_gap`).
    /// Nạp ảnh CMNEN001 (cách cũ: dựng lại khối tên gập bằng `dung_gap`).
    pub fn nap(anh: &[u8], o: &str) -> std::io::Result<Bang> {
        let dai_tep = anh.len() as u64;
        let mut f = anh;
        let mut d = [0u8; DAI_DAU_CU];
        f.read_exact(&mut d)?;
        if &d[..8] != DAU_CU {
            return Err(sai("dau"));
        }
        let u = |i: usize| u64::from_le_bytes(d[8 + i * 8..16 + i * 8].try_into().unwrap());
        let (nb, nm, nt) = (u(0) as usize, u(1) as usize, u(2) as usize);
        if nb > TRAN_BAN_GHI as usize || nm > u32::MAX as usize - 1 || nt > u32::MAX as usize - 1 {
            return Err(sai("do_dai"));
        }
        let tron = |x: u128| x.div_ceil(8) * 8;
        let (nb2, nm2, nt2) = (nb as u128, nm as u128, nt as u128);
        let du_kien = DAI_DAU_CU as u128 + tron(nb2 * 2) + tron(nb2) + 2 * tron(nm2 * 4) + tron(nt2);
        if du_kien != dai_tep as u128 {
            return Err(sai("do_dai"));
        }
        if u(6) != o.as_bytes().first().copied().unwrap_or(0) as u64 {
            return Err(sai("o_khac"));
        }
        let mut bam = Bam::moi();
        let mut b = Bang::moi(o);
        b.ma_nk = u(3);
        b.usn = u(4) as i64;
        b.seri = u(5) as u32;
        let du_them = nm / 32 + 1024;
        b.seq = doc_mang_cu(&mut f, nb, &mut bam, nb / 64)?;
        b.co = doc_mang_cu(&mut f, nb, &mut bam, nb / 64)?;
        b.m_bg = doc_mang_cu(&mut f, nm, &mut bam, du_them)?;
        b.m_cha = doc_mang_cu(&mut f, nm, &mut bam, du_them)?;
        b.ten = doc_mang_cu(&mut f, nt, &mut bam, nt / 32 + 4096)?;
        if bam.xong() != u(7) {
            return Err(sai("bam"));
        }
        // name positions
        // vị trí tên
        let mut vt = Vec::with_capacity(nm + du_them);
        let mut bat_dau = 0u32;
        for z in memchr_iter(0, &b.ten) {
            vt.push(bat_dau);
            bat_dau = z as u32 + 1;
        }
        if vt.len() != nm || bat_dau as usize != nt {
            return Err(sai("khoi_ten"));
        }
        b.vt_ten = vt;
        // primary and secondary entries; check indices
        // mục chính, mục phụ; kiểm chỉ số
        b.dau = vec![KHONG; nb];
        for e in 0..nm {
            let bg = b.m_bg[e];
            if bg as usize >= nb || b.co[bg as usize] & CO_SONG == 0 {
                return Err(sai("ban_ghi_cua_muc"));
            }
            if b.dau[bg as usize] == KHONG {
                b.dau[bg as usize] = e as u32;
            } else {
                b.phu.entry(bg).or_default().push(e as u32);
            }
        }
        let mut song = 0u64;
        for idx in 0..nb {
            if b.co[idx] & CO_SONG != 0 {
                if b.dau[idx] == KHONG {
                    return Err(sai("ban_ghi_khong_co_ten"));
                }
                song += 1;
            }
        }
        b.so_bg_song = song;
        b.so_muc_song = nm as u64;
        b.dung_gap();
        b.chia_se_ten();
        Ok(b)
    }
}

/// Journal position checkpoint written periodically (to measure how much journal elapsed during shutdown).
/// Mốc vị trí nhật ký ghi định kỳ (để đo lượng nhật ký trôi qua lúc tắt máy).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moc {
    pub ma_nk: u64,
    pub usn: i64,
    pub luc_ft: u64,
    pub ly_do: String,
}

pub fn ghi_moc(m: &Moc, duong: &Path) -> std::io::Result<()> {
    let tam = duong.with_extension("tam");
    let s = format!("ma_nk={}\r\nusn={}\r\nluc_ft={}\r\nly_do={}\r\n", m.ma_nk, m.usn, m.luc_ft, m.ly_do);
    {
        let mut f = std::fs::File::create(&tam)?;
        f.write_all(s.as_bytes())?;
        f.sync_all()?;
    }
    std::fs::rename(&tam, duong)
}

pub fn doc_moc(duong: &Path) -> Option<Moc> {
    let s = std::fs::read_to_string(duong).ok()?;
    if s.len() > 4096 {
        return None;
    }
    let lay = |k: &str| s.lines().find_map(|l| l.strip_prefix(k).and_then(|v| v.strip_prefix('=')).map(|v| v.trim().to_string()));
    Some(Moc { ma_nk: lay("ma_nk")?.parse().ok()?, usn: lay("usn")?.parse().ok()?, luc_ft: lay("luc_ft")?.parse().ok()?, ly_do: lay("ly_do").unwrap_or_default() })
}

#[cfg(test)]
mod kiem_thu {
    use super::*;
    use crate::bang::GOC;

    fn thu_muc_thu(ten: &str) -> std::path::PathBuf {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("thu_nghiem").join("tam_kiem_thu").join(ten);
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn bang_mau() -> Bang {
        let mut b = Bang::moi("E:");
        b.ma_nk = 0x1234;
        b.usn = 987654;
        b.seri = 77;
        b.dat_mot_lien_ket(30, 1, GOC, "Thư mục".as_bytes(), true);
        for i in 0..500u32 {
            b.dat_mot_lien_ket(100 + i, (i % 7) as u16, 30, format!("tệp số {i}.txt").as_bytes(), false);
        }
        for i in 0..300u32 {
            b.dat_mot_lien_ket(700 + i, 2, 30, format!("thuong_{i}.log").as_bytes(), false);
        }
        let ds: [(u32, &[u8]); 2] = [(30, b"lk.dll"), (GOC, b"LK.dll")];
        b.dat_lien_ket(50, 3, false, &ds);
        for i in 0..100u32 {
            b.bo_ban_ghi(100 + i * 2);
        }
        b.extend.insert(40, 3);
        b.extend.insert(41, 9);
        b
    }

    fn giong(a: &Bang, c: &Bang) {
        assert_eq!((c.ma_nk, c.usn, c.seri), (a.ma_nk, a.usn, a.seri));
        assert_eq!(c.so_bg_song, a.so_bg_song);
        assert_eq!(c.so_muc_song, a.so_muc_song);
        assert_eq!(c.byte_chet, 0);
        assert_eq!(c.seq, a.seq);
        assert_eq!(c.extend, a.extend);
        for idx in 0..a.seq.len() as u32 {
            assert_eq!(c.song(idx), a.song(idx));
            assert_eq!(c.la_tm(idx), a.la_tm(idx));
            assert_eq!(c.lien_ket(idx), a.lien_ket(idx), "bản ghi {idx}");
        }
        for q in ["tep so", "thuong", "lk", "muc", "t"] {
            let mut x = a.tim(q, 10000);
            let mut y = c.tim(q, 10000);
            x.1.sort();
            y.1.sort();
            assert_eq!(x, y, "truy vấn {q}");
        }
        assert!(c.vt_gap.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn ghi_roi_nap_lai() {
        let d = thu_muc_thu("chi_muc_nen_luu");
        let p = d.join("chi_muc_E.bin");
        let b = bang_mau();
        assert!(b.byte_chet > 0, "bảng mẫu có mục chết");
        let n = ghi(&b, &p).unwrap();
        assert_eq!(n, std::fs::metadata(&p).unwrap().len());
        let (c, tg) = nap(&p, "E:").unwrap();
        assert_eq!(tg.byte, n);
        giong(&b, &c);
        assert!(c.nhieu_lien_ket(50));
        // original names equal to folded names still share the folded block after loading
        // tên gốc trùng tên gập vẫn dùng chung khối gập sau khi nạp
        assert!(c.ten.len() < b.ten.len() + 1 && c.ten.len() > 0);
        // re-save the just-loaded table: identical image
        // ghi lại bảng vừa nạp: ảnh y hệt
        assert_eq!(ma_hoa(&c), ma_hoa(&b));
        // different drive: rejected
        // ổ khác: từ chối
        assert!(nap(&p, "C:").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn nap_tu_bo_nho_va_dinh_dang_cu_cho_cung_ket_qua() {
        let b = bang_mau();
        let anh = ma_hoa(&b);
        let mut tg = ThoiGianNap::default();
        let c = nap_tu(&anh[..], anh.len() as u64, "E:", &mut tg).unwrap();
        giong(&b, &c);
        let cu = cu::ma_hoa(&b);
        let mut c2 = cu::nap(&cu, "E:").unwrap();
        c2.extend = b.extend.clone();
        giong(&b, &c2);
    }

    #[test]
    fn tep_cu_hoac_hong_bi_tu_choi() {
        let d = thu_muc_thu("chi_muc_nen_hong");
        let p = d.join("chi_muc_E.bin");
        // old CMNEN001 format: rejected with a clear reason (the process will re-read the MFT)
        // định dạng cũ CMNEN001: từ chối rõ lý do (tiến trình sẽ đọc lại MFT)
        std::fs::write(&p, cu::ma_hoa(&bang_mau())).unwrap();
        let e = nap(&p, "E:").err().unwrap();
        assert!(e.to_string().contains("phien_ban_cu"), "{e}");
        ghi(&bang_mau(), &p).unwrap();
        let goc = std::fs::read(&p).unwrap();
        // change one byte in every body region: hash mismatch
        // đổi một byte ở mọi vùng thân: băm lệch
        for k in [DAI_DAU + 3, goc.len() / 3, goc.len() / 2, goc.len() - 20] {
            let mut x = goc.clone();
            x[k] ^= 0x40;
            std::fs::write(&p, &x).unwrap();
            assert!(nap(&p, "E:").is_err(), "byte {k}");
        }
        // truncated
        // cắt cụt
        std::fs::write(&p, &goc[..goc.len() - 8]).unwrap();
        assert!(nap(&p, "E:").is_err());
        std::fs::write(&p, &goc[..60]).unwrap();
        assert!(nap(&p, "E:").is_err());
        std::fs::write(&p, b"").unwrap();
        assert!(nap(&p, "E:").is_err());
        // lying length
        // độ dài nói dối
        let mut y = goc.clone();
        y[16..24].copy_from_slice(&u64::MAX.to_le_bytes());
        std::fs::write(&p, &y).unwrap();
        assert!(nap(&p, "E:").is_err());
        // unknown format version
        // phiên bản định dạng lạ
        let mut z = goc.clone();
        z[8..16].copy_from_slice(&3u64.to_le_bytes());
        std::fs::write(&p, &z).unwrap();
        assert!(nap(&p, "E:").err().unwrap().to_string().contains("phien_ban"));
        // correct hash but bad structure (folded-name block missing a byte 0): recompute the hash to match
        // băm đúng nhưng cấu trúc sai (khối tên gập mất một byte 0): tính lại băm cho khớp
        let mut w = goc.clone();
        let ng = u64::from_le_bytes(w[8 + 4 * 8..8 + 5 * 8].try_into().unwrap()) as usize;
        let bd = w.len() - tron8(ng);
        let z = bd + memchr(0, &w[bd..]).unwrap();
        w[z] = b'x';
        let mut h = Bam::moi();
        h.them(&w[DAI_DAU..]);
        let bam = h.xong();
        w[8 + 10 * 8..8 + 11 * 8].copy_from_slice(&bam.to_le_bytes());
        std::fs::write(&p, &w).unwrap();
        assert!(nap(&p, "E:").err().unwrap().to_string().contains("khoi_gap"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn moc_di_ve() {
        let d = thu_muc_thu("chi_muc_nen_moc");
        let p = d.join("moc.txt");
        let m = Moc { ma_nk: 5, usn: -1, luc_ft: 133, ly_do: "dinh_ky".into() };
        ghi_moc(&m, &p).unwrap();
        assert_eq!(doc_moc(&p), Some(m));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn bam_khong_phu_thuoc_cach_chia() {
        let du_lieu: Vec<u8> = (0..1000u32).map(|i| (i * 7) as u8).collect();
        let mut a = Bam::moi();
        a.them(&du_lieu);
        let mut b = Bam::moi();
        for c in du_lieu.chunks(3) {
            b.them(c);
        }
        assert_eq!(a.xong(), b.xong());
    }
}
