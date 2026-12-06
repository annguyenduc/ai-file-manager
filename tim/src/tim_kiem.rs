//! Search one tree: scan the folded-name block with memmem for the longest word, then
//! check the remaining words on just the matched name. Removed names are already 1 bytes so
//! they never match. Each name is counted only once.
//! Tìm trên một cây: quét khối tên đã gập bằng memmem với từ dài nhất, rồi
//! kiểm các từ còn lại trên đúng tên vừa khớp. Tên bị bỏ đã thành byte 1 nên
//! không bao giờ khớp. Một tên chỉ được đếm một lần.

use memchr::{memchr, memmem, memrchr};

use crate::cay::Cay;

/// One match: sort key (folders first, shorter names first) and entry index.
/// Một mục khớp: khoá xếp (thư mục trước, tên ngắn trước) và số thứ tự mục.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Trung {
    pub khoa: u64,
    pub e: u32,
}

impl Trung {
    pub fn la_thu_muc(&self) -> bool {
        self.khoa >> 32 == 0
    }
}

/// Every live entry whose (folded) name contains all words `tu` (folded, longest word first).
/// Mọi mục còn sống có tên (đã gập) chứa đủ các từ `tu` (đã gập, từ dài nhất đầu).
pub fn quet(c: &Cay, tu: &[Vec<u8>]) -> Vec<Trung> {
    let mut ra = Vec::new();
    let Some((dau, con_lai)) = tu.split_first() else {
        return ra;
    };
    if dau.is_empty() {
        return ra;
    }
    let tim_dau = memmem::Finder::new(dau);
    let tim_khac: Vec<memmem::Finder> = con_lai.iter().map(|t| memmem::Finder::new(t)).collect();
    let g = &c.gap;
    let mut vt = 0usize;
    while vt < g.len() {
        let Some(i) = tim_dau.find(&g[vt..]) else {
            break;
        };
        let p = vt + i;
        let bat_dau = memrchr(0, &g[..p]).map_or(0, |j| j + 1);
        let ket_thuc = memchr(0, &g[p..]).map_or(g.len(), |j| p + j);
        vt = ket_thuc + 1;
        let ten = &g[bat_dau..ket_thuc];
        if !tim_khac.iter().all(|f| f.find(ten).is_some()) {
            continue;
        }
        let Some(e) = c.muc_tai_vt_gap(bat_dau as u32) else {
            continue;
        };
        if !c.song(e) {
            continue;
        }
        let loai = if c.la_thu_muc(e) { 0u64 } else { 1u64 };
        ra.push(Trung { khoa: (loai << 32) | ten.len() as u64, e });
    }
    ra
}

/// Keep the top `gioi_han` entries in sort order, sorted.
/// Giữ `gioi_han` mục đứng đầu theo thứ tự xếp, đã xếp.
pub fn chon_dau(mut v: Vec<Trung>, gioi_han: usize) -> Vec<Trung> {
    if gioi_han == 0 {
        return Vec::new();
    }
    if v.len() > gioi_han {
        v.select_nth_unstable(gioi_han - 1);
        v.truncate(gioi_han);
    }
    v.sort_unstable();
    v
}
