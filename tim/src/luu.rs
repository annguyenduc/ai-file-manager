//! Save and load the tree to/from a binary file (format TIMCAY01).
//! Lưu và nạp cây xuống một tệp nhị phân (định dạng TIMCAY01).
//!
//! Layout (little-endian integers, like the phase-1 DSCAY001 file, plus the length of
//! the by-ID lookup table):
//!   8-byte signature + 7 u64 values (entry count, folder count, name block bytes, journal ID,
//!   journal position, root string bytes, by-ID lookup table length)
//!   + root string padded to 8 bytes
//!   + vt_ten, cha, tm (u32 x entry count) + d_muc, d_dau, d_so (u32 x folder count)
//!   + name block + d_frn (u64 x folder count) + s_tm (u32 x element count)
//! Bố cục (số nguyên little-endian, giống tệp DSCAY001 của pha 1, thêm độ dài
//! bảng tra theo mã):
//!   8 byte dấu + 7 số u64 (số mục, số thư mục, số byte khối tên, mã nhật ký,
//!   vị trí nhật ký, số byte chuỗi gốc, số phần tử bảng tra theo mã)
//!   + chuỗi gốc đệm tròn 8 byte
//!   + vt_ten, cha, tm (u32 x số mục) + d_muc, d_dau, d_so (u32 x số thư mục)
//!   + khối tên + d_frn (u64 x số thư mục) + s_tm (u32 x số phần tử)
//!
//! The folded-name block is NOT saved: it is rebuilt on load (multi-threaded) to keep the file small.
//! Writes to a temp file then renames it over the old file, so a power loss midway does not
//! corrupt the existing file.
//! Khối tên đã gập KHÔNG lưu: dựng lại lúc nạp (nhiều luồng) để tệp nhỏ hơn.
//! Ghi ra tệp tạm rồi đổi tên đè lên tệp cũ, nên mất điện giữa chừng không
//! làm hỏng tệp đang có.

use std::io::{Read, Write};
use std::path::Path;

use crate::cay::{Cay, CHET, KHONG};
use crate::win::u64_tai;

const DAU_TEP: &[u8; 8] = b"TIMCAY01";
const DAI_DAU: usize = 64;

fn nhu_byte<T: Copy>(v: &[T]) -> &[u8] {
    // Safety: T is a plain integer (u32/u64) with no padding bytes.
    // An toàn: T là số nguyên thuần (u32/u64), không có byte đệm.
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(v)) }
}

/// Read `n` elements into a Vec with extra room reserved (about 1/32) for entries
/// added after loading, so the first add does not trigger a doubling reallocation.
/// Đọc `n` phần tử vào một Vec có chừa thêm chỗ (khoảng 1/32) cho các mục
/// thêm sau khi nạp, để lần thêm đầu tiên không phải cấp phát lại gấp đôi.
fn doc_mang<T: Copy + Default, R: Read>(f: &mut R, n: usize) -> std::io::Result<Vec<T>> {
    let mut v: Vec<T> = Vec::with_capacity(n + n / 32 + 1024);
    v.resize(n, T::default());
    // Safety: T is a plain integer, every byte sequence is a valid value.
    // An toàn: T là số nguyên thuần, mọi dãy byte đều là giá trị hợp lệ.
    let b = unsafe { std::slice::from_raw_parts_mut(v.as_mut_ptr() as *mut u8, n * std::mem::size_of::<T>()) };
    f.read_exact(b)?;
    Ok(v)
}

fn sai(lo: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, format!("tệp chỉ mục hỏng: {lo}"))
}

/// Write the tree (must be compacted: no `them`, `frn_moi`) to `duong`.
/// Ghi cây (phải là bản gọn: không có `them`, `frn_moi`) ra `duong`.
pub fn ghi(c: &Cay, duong: &Path) -> std::io::Result<u64> {
    debug_assert!(c.them.is_empty());
    let tam = duong.with_extension("tam");
    {
        let f = std::fs::File::create(&tam)?;
        let mut f = std::io::BufWriter::with_capacity(1 << 20, f);
        let g = c.goc.as_bytes();
        f.write_all(DAU_TEP)?;
        for v in [
            c.vt_ten.len() as u64,
            c.d_muc.len() as u64,
            c.blob.len() as u64,
            c.ma_nk,
            c.usn as u64,
            g.len() as u64,
            c.s_tm.len() as u64,
        ] {
            f.write_all(&v.to_le_bytes())?;
        }
        f.write_all(g)?;
        f.write_all(&[0u8; 8][..(8 - g.len() % 8) % 8])?;
        f.write_all(nhu_byte(&c.vt_ten))?;
        f.write_all(nhu_byte(&c.cha))?;
        f.write_all(nhu_byte(&c.tm))?;
        f.write_all(nhu_byte(&c.d_muc))?;
        f.write_all(nhu_byte(&c.d_dau))?;
        f.write_all(nhu_byte(&c.d_so))?;
        f.write_all(&c.blob)?;
        f.write_all(nhu_byte(&c.d_frn))?;
        f.write_all(nhu_byte(&c.s_tm))?;
        let f = f.into_inner().map_err(|e| e.into_error())?;
        f.sync_all()?;
    }
    std::fs::rename(&tam, duong)?;
    Ok(std::fs::metadata(duong).map(|m| m.len()).unwrap_or(0))
}

/// Load the tree from `duong`, validate it, build the folded-name block.
/// Nạp cây từ `duong`, kiểm tính hợp lệ, dựng khối tên đã gập.
pub fn nap(duong: &Path) -> std::io::Result<Cay> {
    let dai_tep = std::fs::metadata(duong)?.len();
    let mut f = std::io::BufReader::with_capacity(1 << 16, std::fs::File::open(duong)?);
    let mut dau = [0u8; DAI_DAU];
    f.read_exact(&mut dau)?;
    if &dau[..8] != DAU_TEP {
        return Err(sai("sai dấu tệp"));
    }
    let n = u64_tai(&dau, 8) as usize;
    let nd = u64_tai(&dau, 16) as usize;
    let nb = u64_tai(&dau, 24) as usize;
    let ng = u64_tai(&dau, 48) as usize;
    let ns = u64_tai(&dau, 56) as usize;
    let ng_tron = ng.div_ceil(8) * 8;
    let du_kien = (DAI_DAU + ng_tron) as u128 + (n as u128) * 12 + (nd as u128) * 20 + nb as u128 + (ns as u128) * 4;
    if du_kien != dai_tep as u128 || nd == 0 || nb > u32::MAX as usize || n >= CHET as usize {
        return Err(sai("độ dài không khớp"));
    }
    let mut g = vec![0u8; ng_tron];
    f.read_exact(&mut g)?;
    let goc = String::from_utf8(g[..ng].to_vec()).map_err(|_| sai("chuỗi gốc"))?;
    let mut c = Cay::moi(&goc, 0);
    c.ma_nk = u64_tai(&dau, 32);
    c.usn = u64_tai(&dau, 40) as i64;
    c.vt_ten = doc_mang(&mut f, n)?;
    c.cha = doc_mang(&mut f, n)?;
    c.tm = doc_mang(&mut f, n)?;
    c.d_muc = doc_mang(&mut f, nd)?;
    c.d_dau = doc_mang(&mut f, nd)?;
    c.d_so = doc_mang(&mut f, nd)?;
    c.blob = doc_mang(&mut f, nb)?;
    c.d_frn = doc_mang(&mut f, nd)?;
    c.s_tm = doc_mang(&mut f, ns)?;
    kiem(&c)?;
    c.so_song = n as u64;
    c.dung_gap();
    Ok(c)
}

/// Check every index is in bounds, so a corrupt file cannot crash the background thread.
/// Kiểm mọi chỉ số nằm trong giới hạn, để tệp hỏng không làm luồng nền đổ.
fn kiem(c: &Cay) -> std::io::Result<()> {
    let n = c.vt_ten.len();
    let nd = c.d_muc.len();
    if c.blob.last().is_some_and(|&b| b != 0) || (n > 0 && c.blob.is_empty()) {
        return Err(sai("khối tên"));
    }
    let mut truoc: i64 = -1;
    for e in 0..n {
        let o = c.vt_ten[e];
        if o as i64 <= truoc || o as usize >= c.blob.len() {
            return Err(sai("vị trí tên"));
        }
        truoc = o as i64;
        if c.cha[e] as usize >= nd || (c.tm[e] != KHONG && c.tm[e] as usize >= nd) {
            return Err(sai("chỉ số thư mục"));
        }
    }
    if c.d_muc[0] != KHONG {
        return Err(sai("thư mục gốc"));
    }
    for x in 0..nd {
        let m = c.d_muc[x];
        if x > 0 && (m as usize >= n || c.tm[m as usize] != x as u32) {
            return Err(sai("mục của thư mục"));
        }
        if c.d_dau[x] as u64 + c.d_so[x] as u64 > n as u64 {
            return Err(sai("khối mục con"));
        }
    }
    let mut truoc = 0u64;
    for &x in &c.s_tm {
        if x as usize >= nd || c.d_frn[x as usize] < truoc {
            return Err(sai("bảng tra theo mã"));
        }
        truoc = c.d_frn[x as usize];
    }
    Ok(())
}
