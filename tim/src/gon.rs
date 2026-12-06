//! Rebuild a compact copy of the tree: drop dead entries, keep each folder's children
//! contiguous, name positions increasing. Used before saving and to reclaim memory.
//! Takes `xay_lai` from the phase-1 measurement code, adding a copy of folded names (no re-folding).
//! Dựng lại bản gọn của cây: bỏ mục đã chết, mục con của mỗi thư mục nằm
//! liền nhau, vị trí tên tăng dần. Dùng trước khi lưu và để thu hồi bộ nhớ.
//! Lấy lại `xay_lai` của mã đo pha 1, thêm phần chép tên đã gập (không gập lại).

use memchr::memchr;

use crate::cay::{Cay, KHONG};

impl Cay {
    pub fn xay_lai(&self) -> Cay {
        let (so_muc, so_tm) = self.dem_song();
        let mut m = Cay::moi(&self.goc, self.d_frn[0]);
        m.ma_nk = self.ma_nk;
        m.usn = self.usn;
        // Reserve about 1/32 for entries added later (avoids a doubling reallocation).
        // Chừa khoảng 1/32 cho các mục thêm sau (tránh cấp phát lại gấp đôi).
        m.blob.reserve(self.blob.len() + self.blob.len() / 32);
        m.gap.reserve(self.gap.len() + self.gap.len() / 32);
        let n = so_muc as usize + so_muc as usize / 32 + 1024;
        m.vt_ten.reserve(n);
        m.vt_gap.reserve(n);
        m.cha.reserve(n);
        m.tm.reserve(n);
        let nd = so_tm as usize + 1;
        m.d_muc.reserve(nd);
        m.d_dau.reserve(nd);
        m.d_so.reserve(nd);
        m.d_frn.reserve(nd);
        // hang[new folder index] = old folder index (KHONG = empty folder with no remaining content)
        // hang[số thư mục mới] = số thư mục cũ (KHONG = thư mục rỗng không còn nội dung)
        let mut hang: Vec<u32> = Vec::with_capacity(nd);
        hang.push(0);
        let mut i = 0usize;
        while i < hang.len() {
            let cu = hang[i];
            let dau = m.vt_ten.len() as u32;
            if cu != KHONG {
                let d = self.d_dau[cu as usize];
                let so = self.d_so[cu as usize];
                let khoi = (d..d + so).chain(self.them.get(&cu).into_iter().flatten().copied());
                for e in khoi {
                    if !self.song(e) {
                        continue;
                    }
                    let moi_e = m.vt_ten.len() as u32;
                    m.vt_ten.push(m.blob.len() as u32);
                    m.blob.extend_from_slice(self.ten_cua(e));
                    m.blob.push(0);
                    let og = self.vt_gap[e as usize] as usize;
                    let jg = memchr(0, &self.gap[og..]).unwrap_or(0);
                    m.vt_gap.push(m.gap.len() as u32);
                    m.gap.extend_from_slice(&self.gap[og..og + jg]);
                    m.gap.push(0);
                    m.cha.push(i as u32);
                    let t = self.tm[e as usize];
                    if t != KHONG {
                        let moi_t = m.d_muc.len() as u32;
                        m.d_muc.push(moi_e);
                        m.d_dau.push(0);
                        m.d_so.push(0);
                        m.tm.push(moi_t);
                        if self.d_muc[t as usize] == e {
                            m.d_frn.push(self.d_frn[t as usize]);
                            hang.push(t);
                        } else {
                            // The folder entry is no longer where that folder currently lives: write it as an empty folder.
                            // Mục thư mục không còn là chỗ ở hiện tại của thư mục đó: ghi như thư mục rỗng.
                            m.d_frn.push(0);
                            hang.push(KHONG);
                        }
                    } else {
                        m.tm.push(KHONG);
                    }
                }
            }
            m.d_dau[i] = dau;
            m.d_so[i] = m.vt_ten.len() as u32 - dau;
            i += 1;
        }
        m.so_song = m.vt_ten.len() as u64;
        m.tinh_s_tm();
        m
    }
}
