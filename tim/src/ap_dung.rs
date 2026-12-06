//! Apply the result of re-listing one folder to the tree (pure data, no system
//! calls, so it can be tested with fake listings). Takes `so_khop` and the tail
//! of `cap_nhat` from the phase-1 measurement code.
//! Áp kết quả liệt kê lại một thư mục lên cây (thuần dữ liệu, không gọi hệ
//! thống, nên kiểm thử được bằng danh sách giả). Lấy lại `so_khop` và phần
//! cuối của `cap_nhat` trong mã đo pha 1.
//!
//! Order of use: call `so_khop` for each re-listed folder; list the new folders
//! in `NguCanh::cho` and call `so_khop` again, repeating until none remain;
//! finally call `ket_thuc` to handle folders that were moved, renamed or truly gone.
//! Thứ tự dùng: gọi `so_khop` cho từng thư mục đã liệt kê lại; liệt kê các
//! thư mục mới trong `NguCanh::cho` rồi lại `so_khop`, lặp tới khi hết; cuối
//! cùng gọi `ket_thuc` để xử lý thư mục đổi chỗ, đổi tên hay mất hẳn.

use std::collections::HashMap;
use std::collections::HashSet;

use crate::cay::{Cay, CHET, KHONG};
use crate::liet_ke::LietKe;

#[derive(Default)]
pub struct NguCanh {
    /// (entry, folder) that disappeared from its parent, pending the final step (may just be a move).
    /// (mục, thư mục) biến mất khỏi thư mục cha, chờ xử lý cuối (có thể chỉ là đổi chỗ).
    xoa_tm: Vec<(u32, u32)>,
    /// (known folder, new parent, new name, is link): folder moved or renamed.
    /// (thư mục đã biết, cha mới, tên mới, là liên kết): thư mục đổi chỗ hoặc đổi tên.
    chuyen: Vec<(u32, u32, Vec<u8>, bool)>,
    /// New folders waiting to be listed: (folder index, file ID).
    /// Thư mục mới, chờ liệt kê vào trong: (số thứ tự thư mục, mã tệp).
    pub cho: Vec<(u32, u64)>,
    pub so_them: u64,
    pub so_bot: u64,
    pub so_chuyen: u64,
}

/// Compare the old child list of folder `d` with the new listing `lk` and fix the tree.
/// `co_ma` = true when file IDs are available (NTFS): detects moved folders to keep their subtree.
/// So danh sách mục con cũ của thư mục `d` với kết quả liệt kê mới `lk`, sửa cây.
/// `co_ma` = true khi có mã tệp (NTFS): nhận ra thư mục đổi chỗ để giữ nguyên nhánh.
pub fn so_khop(c: &mut Cay, d: u32, lk: &LietKe, co_ma: bool, nc: &mut NguCanh) {
    let mut moi: HashMap<&[u8], usize> = HashMap::with_capacity(lk.muc.len());
    for j in 0..lk.muc.len() {
        moi.insert(lk.ten(j), j);
    }
    let mut khop = vec![false; lk.muc.len()];
    for e in c.con_cua(d) {
        let t = c.tm[e as usize];
        let cu_tm = t != KHONG;
        let mut giu = false;
        let mut lam_rong = false;
        if let Some(&j) = moi.get(c.ten_cua(e)) {
            let m = &lk.muc[j];
            if !khop[j] && cu_tm == m.la_tm && (!cu_tm || !co_ma || c.d_frn[t as usize] == m.frn) {
                khop[j] = true;
                giu = true;
                lam_rong = cu_tm && m.la_lk;
            }
        }
        if giu {
            if lam_rong && c.d_muc[t as usize] == e {
                nc.so_bot += c.xoa_nhanh(t, true);
            }
            continue;
        }
        if cu_tm {
            nc.xoa_tm.push((e, t));
        } else {
            c.giet_muc(e);
            nc.so_bot += 1;
        }
    }
    for (j, m) in lk.muc.iter().enumerate() {
        if khop[j] {
            continue;
        }
        let ten = lk.ten(j);
        if !m.la_tm {
            c.them_muc(d, ten, KHONG);
            nc.so_them += 1;
            continue;
        }
        if co_ma {
            if let Some(x) = c.tim_frn(m.frn) {
                if x != 0 {
                    nc.chuyen.push((x, d, ten.to_vec(), m.la_lk));
                    continue;
                }
            }
        }
        let x = c.tao_tm(if co_ma { m.frn } else { 0 });
        let e = c.them_muc(d, ten, x);
        c.d_muc[x as usize] = e;
        nc.so_them += 1;
        if !m.la_lk {
            nc.cho.push((x, m.frn));
        }
    }
}

/// Final step: a moved or renamed folder keeps its subtree; a folder that is truly
/// gone has its whole subtree removed.
/// Bước cuối: thư mục đổi chỗ hoặc đổi tên thì giữ nguyên nhánh; thư mục mất
/// hẳn thì bỏ cả nhánh.
pub fn ket_thuc(c: &mut Cay, nc: &mut NguCanh) {
    let mut da_chuyen: HashSet<u32> = HashSet::new();
    for (x, p, ten, la_lk) in std::mem::take(&mut nc.chuyen) {
        if !da_chuyen.insert(x) {
            continue;
        }
        let eo = c.d_muc[x as usize];
        if eo != KHONG && eo != CHET {
            c.giet_muc(eo);
        }
        let e = c.them_muc(p, &ten, x);
        c.d_muc[x as usize] = e;
        nc.so_chuyen += 1;
        if la_lk {
            nc.so_bot += c.xoa_nhanh(x, true);
        }
    }
    for (e, x) in std::mem::take(&mut nc.xoa_tm) {
        if da_chuyen.contains(&x) || c.d_muc[x as usize] != e {
            continue;
        }
        nc.so_bot += c.xoa_nhanh(x, false) + 1;
        c.giet_muc(e);
    }
}
