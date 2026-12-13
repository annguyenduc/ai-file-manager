//! Gói tệp nối sau tệp chạy của bộ cài.
//!
//! `QuanLyTep-1.2.2-setup.exe` = `bo_cai.exe` (tệp PE bình thường, có biểu tượng,
//! tài nguyên phiên bản, manifest requireAdministrator) + gói nén + đuôi 40 byte:
//!
//! ```text
//! [bo_cai.exe][deflate(gói)][đuôi]
//! đuôi = "QLTGOI01" | vị trí đầu gói (u64) | độ dài nén (u64) | độ dài gốc (u64) | crc32 gốc (u32) | 0 (u32)
//! gói  = lặp lại: độ dài tên (u16) | tên UTF-8 | độ dài (u64) | nội dung
//! ```
//!
//! Phần trước gói chính là bộ gỡ: bộ cài chép đúng phần đó vào thư mục cài
//! thành `go_cai_dat.exe` (không kéo theo gói nén).

use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::{Compression, Crc};
use std::io::{Read, Write};

pub const DAU: &[u8; 8] = b"QLTGOI01";
pub const DUOI: usize = 40;

/// Chỉ những tệp này được vào gói (chương trình, chỉ mục nhanh và công cụ kiểm
/// của nó, hướng dẫn, giấy phép). Không bao giờ có tệp .tim, chỉ mục hay dữ liệu thử.
pub const TEP_DUOC_GOI: [&str; 5] = ["quanlytep.exe", "quanlytep_chimuc.exe", "quanlytep_chimuc_kiem.exe", "DOC_TRUOC.txt", "GIAY_PHEP_BEN_THU_BA.txt"];

/// Bộ cài đã đọc từ đĩa, có gói.
pub struct Goi {
    exe: Vec<u8>,
    dau_goi: usize,
    do_dai_nen: usize,
    do_dai_goc: u64,
    crc: u32,
}

fn so(b: &[u8]) -> u64 {
    u64::from_le_bytes(b.try_into().unwrap())
}

/// Tách gói khỏi tệp chạy. `Ok(None)` là tệp không có gói (bộ gỡ).
pub fn tach(exe: Vec<u8>) -> Result<Option<Goi>, String> {
    if exe.len() < DUOI || &exe[exe.len() - DUOI..exe.len() - DUOI + 8] != DAU {
        return Ok(None);
    }
    let d = &exe[exe.len() - DUOI..];
    let (dau_goi, do_dai_nen, do_dai_goc) = (so(&d[8..16]) as usize, so(&d[16..24]) as usize, so(&d[24..32]));
    let crc = u32::from_le_bytes(d[32..36].try_into().unwrap());
    if dau_goi.checked_add(do_dai_nen) != Some(exe.len() - DUOI) {
        return Err(loi::ngon_ngu::tr("The setup file is damaged (package length mismatch). Download the setup file again.", "Tệp cài bị hỏng (gói không khớp độ dài). Tải lại tệp cài.").into());
    }
    Ok(Some(Goi { exe, dau_goi, do_dai_nen, do_dai_goc, crc }))
}

impl Goi {
    /// Tổng dung lượng các tệp sẽ cài (chưa nén), cộng bộ gỡ.
    pub fn dung_luong_cai(&self) -> u64 {
        self.do_dai_goc + self.dau_goi as u64
    }

    /// Phần tệp chạy trước gói: bộ gỡ.
    pub fn ban_go(&self) -> &[u8] {
        &self.exe[..self.dau_goi]
    }

    /// Giải nén, kiểm crc, trả danh sách (tên, nội dung).
    pub fn giai_nen(&self) -> Result<Vec<(String, Vec<u8>)>, String> {
        let hong = || loi::ngon_ngu::tr("The setup file is damaged (couldn't extract it). Download the setup file again.", "Tệp cài bị hỏng (giải nén không được). Tải lại tệp cài.").to_string();
        let mut goc = Vec::with_capacity(self.do_dai_goc as usize);
        DeflateDecoder::new(&self.exe[self.dau_goi..self.dau_goi + self.do_dai_nen]).read_to_end(&mut goc).map_err(|_| hong())?;
        let mut crc = Crc::new();
        crc.update(&goc);
        if goc.len() as u64 != self.do_dai_goc || crc.sum() != self.crc {
            return Err(hong());
        }
        let mut ra = Vec::new();
        let mut i = 0usize;
        while i < goc.len() {
            let dai_ten = u16::from_le_bytes(goc.get(i..i + 2).ok_or_else(hong)?.try_into().unwrap()) as usize;
            i += 2;
            let ten = String::from_utf8(goc.get(i..i + dai_ten).ok_or_else(hong)?.to_vec()).map_err(|_| hong())?;
            i += dai_ten;
            let dai = so(goc.get(i..i + 8).ok_or_else(hong)?) as usize;
            i += 8;
            let noi_dung = goc.get(i..i + dai).ok_or_else(hong)?.to_vec();
            i += dai;
            if !TEP_DUOC_GOI.contains(&ten.as_str()) {
                return Err(hong());
            }
            ra.push((ten, noi_dung));
        }
        Ok(ra)
    }
}

/// Dựng bộ cài: `ban_go` + gói nén các tệp + đuôi.
pub fn dong_goi(ban_go: &[u8], tep: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let mut goc = Vec::new();
    for (ten, noi_dung) in tep {
        if !TEP_DUOC_GOI.contains(&ten.as_str()) {
            return Err(format!("Không gói tệp «{ten}»: chỉ được {TEP_DUOC_GOI:?}."));
        }
        goc.extend_from_slice(&(ten.len() as u16).to_le_bytes());
        goc.extend_from_slice(ten.as_bytes());
        goc.extend_from_slice(&(noi_dung.len() as u64).to_le_bytes());
        goc.extend_from_slice(noi_dung);
    }
    let mut crc = Crc::new();
    crc.update(&goc);
    let mut nen = DeflateEncoder::new(Vec::new(), Compression::best());
    nen.write_all(&goc).map_err(|e| e.to_string())?;
    let nen = nen.finish().map_err(|e| e.to_string())?;
    let mut ra = Vec::with_capacity(ban_go.len() + nen.len() + DUOI);
    ra.extend_from_slice(ban_go);
    ra.extend_from_slice(&nen);
    ra.extend_from_slice(DAU);
    ra.extend_from_slice(&(ban_go.len() as u64).to_le_bytes());
    ra.extend_from_slice(&(nen.len() as u64).to_le_bytes());
    ra.extend_from_slice(&(goc.len() as u64).to_le_bytes());
    ra.extend_from_slice(&crc.sum().to_le_bytes());
    ra.extend_from_slice(&0u32.to_le_bytes());
    Ok(ra)
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn dong_goi_roi_tach_lai() {
        let ban_go = b"MZ...bo go gia".to_vec();
        let tep = vec![("quanlytep.exe".to_string(), vec![7u8; 100_000]), ("DOC_TRUOC.txt".to_string(), "Đọc trước".as_bytes().to_vec())];
        let cai = dong_goi(&ban_go, &tep).unwrap();
        assert!(cai.len() < 2000, "nén được");
        let goi = tach(cai.clone()).unwrap().unwrap();
        assert_eq!(goi.ban_go(), &ban_go[..]);
        assert_eq!(goi.giai_nen().unwrap(), tep);
        // Bộ gỡ (không gói) và gói hỏng.
        assert!(tach(ban_go.clone()).unwrap().is_none());
        let mut hong = cai.clone();
        hong[ban_go.len() + 3] ^= 0xff;
        assert!(tach(hong).unwrap().unwrap().giai_nen().is_err());
        let mut cat = cai;
        cat.remove(5);
        assert!(tach(cat).is_err());
        assert!(dong_goi(&ban_go, &[("du_lieu.tim".to_string(), vec![])]).is_err());
        assert!(dong_goi(&ban_go, &[("chi_muc_C.bin".to_string(), vec![])]).is_err());
        assert!(dong_goi(&ban_go, &[("quanlytep_chimuc.exe".to_string(), vec![1])]).is_ok());
    }
}
