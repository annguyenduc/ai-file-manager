//! Một vòng cập nhật cây theo nhật ký USN, trong khi luồng khác vẫn tìm.
//!
//! Phần chậm (đọc nhật ký, mở và liệt kê thư mục) chạy KHÔNG giữ khoá; chỉ
//! phần sửa cây trong bộ nhớ mới giữ khoá ghi, mỗi lần vài mili giây. Luồng
//! nền là nơi duy nhất ghi vào cây, nên số thứ tự thư mục tra được dưới khoá
//! đọc vẫn đúng tới lúc sửa dưới khoá ghi.

use std::collections::HashSet;
use std::sync::RwLock;

use crate::ap_dung::{ket_thuc, so_khop, NguCanh};
use crate::cay::{Cay, CHET};
use crate::liet_ke::liet_ke_nhieu;
use crate::nhat_ky::{self, NhatKy};

pub(crate) fn doc_khoa(c: &RwLock<Cay>) -> std::sync::RwLockReadGuard<'_, Cay> {
    c.read().unwrap_or_else(|p| p.into_inner())
}
pub(crate) fn ghi_khoa(c: &RwLock<Cay>) -> std::sync::RwLockWriteGuard<'_, Cay> {
    c.write().unwrap_or_else(|p| p.into_inner())
}

#[derive(Default, Debug)]
pub struct KqCapNhat {
    pub so_ban_ghi: u64,
    pub so_liet_ke: u64,
    pub so_them: u64,
    pub so_bot: u64,
    pub so_chuyen: u64,
    /// Thư mục không mở lại được: (số thứ tự thư mục, mã tệp, mã lỗi Windows).
    pub tm_loi: Vec<(u32, u64, u32)>,
    /// Cây có đổi (cần lưu lại).
    pub co_doi: bool,
}

#[derive(Debug)]
pub enum LoiCapNhat {
    /// Không đọc được nhật ký từ vị trí đã giữ: phải duyệt lại cả gốc.
    MatDau(String),
    /// Số thư mục đổi vượt mức trần: duyệt lại cả gốc thì rẻ hơn.
    QuaTran(usize),
}

/// Đọc nhật ký từ vị trí cây đang giữ, liệt kê lại các thư mục có đổi (kèm
/// các thư mục trong hàng chờ thử lại `thu_lai`), sửa cây.
pub fn cap_nhat(
    cay: &RwLock<Cay>,
    nk: &NhatKy,
    goi_y: isize,
    dem: &mut [u8],
    thu_lai: &[(u32, u64)],
    tran: usize,
    so_luong: usize,
) -> Result<KqCapNhat, LoiCapNhat> {
    let mut kq = KqCapNhat::default();
    let (ma_nk, usn) = {
        let c = doc_khoa(cay);
        (c.ma_nk, c.usn)
    };
    if ma_nk != nk.ma {
        return Err(LoiCapNhat::MatDau(format!("mã nhật ký đổi (0x{ma_nk:016X} -> 0x{:016X})", nk.ma)));
    }
    let doc = nhat_ky::doc(nk, usn, dem).map_err(|ma| LoiCapNhat::MatDau(format!("đọc nhật ký báo mã lỗi Windows {ma}")))?;
    kq.so_ban_ghi = doc.so_ban_ghi;
    if doc.cha_doi.is_empty() && thu_lai.is_empty() {
        if doc.ke != usn {
            ghi_khoa(cay).usn = doc.ke;
        }
        return Ok(kq);
    }

    // Tra mã thư mục cha ra số thứ tự thư mục (dưới khoá đọc). Mã lạ là thư mục
    // nằm ngoài gốc (hoặc tệp tạm đã mất), bỏ qua.
    let mut biet: Vec<(u32, u64)> = Vec::new();
    {
        let c = doc_khoa(cay);
        let mut da: HashSet<u32> = HashSet::new();
        for &f in &doc.cha_doi {
            if let Some(x) = c.tim_frn(f) {
                if da.insert(x) {
                    biet.push((x, f));
                }
            }
        }
        for &(x, f) in thu_lai {
            if (x as usize) < c.d_muc.len() && c.d_muc[x as usize] != CHET && c.d_frn[x as usize] == f && da.insert(x) {
                biet.push((x, f));
            }
        }
    }
    if biet.len() > tran {
        return Err(LoiCapNhat::QuaTran(biet.len()));
    }

    let mut nc = NguCanh::default();
    let mut lop = biet;
    while !lop.is_empty() {
        // Liệt kê không giữ khoá.
        let frns: Vec<u64> = lop.iter().map(|p| p.1).collect();
        let kqs = liet_ke_nhieu(goi_y, &frns, so_luong);
        // Sửa cây dưới khoá ghi.
        let mut c = ghi_khoa(cay);
        for (i, r) in kqs.into_iter().enumerate() {
            let (x, f) = lop[i];
            if x != 0 && c.d_muc[x as usize] == CHET {
                continue;
            }
            match r {
                Ok(lk) => {
                    kq.so_liet_ke += 1;
                    so_khop(&mut c, x, &lk, true, &mut nc);
                }
                Err(ma) => kq.tm_loi.push((x, f, ma)),
            }
        }
        drop(c);
        // Thư mục mới xuất hiện: lớp kế tiếp.
        lop = std::mem::take(&mut nc.cho);
    }
    let mut c = ghi_khoa(cay);
    ket_thuc(&mut c, &mut nc);
    c.usn = doc.ke;
    drop(c);
    kq.so_them = nc.so_them;
    kq.so_bot = nc.so_bot;
    kq.so_chuyen = nc.so_chuyen;
    kq.co_doi = kq.so_them + kq.so_bot + kq.so_chuyen > 0;
    Ok(kq)
}
