//! Name tree of one root (a drive or a folder): names, parent-child links, file IDs
//! of folders. Takes the `Cay` structure from the phase-1 measurement code and adds a
//! block of folded names for case- and diacritic-insensitive search.
//! Cây tên của một gốc (một ổ hoặc một thư mục): tên, quan hệ cha con, mã
//! tệp của thư mục. Lấy lại cấu trúc `Cay` của mã đo pha 1, thêm khối tên đã
//! gập để tìm không phân biệt hoa thường và dấu.
//!
//! Each entry (file or folder) has an index `e`; each folder also has a folder
//! index `x` (the root folder is `x = 0`, with no entry). The children of a folder
//! sit contiguously in a block `d_dau..d_dau + d_so`; entries added after building
//! live in `them`. Removed entries are only marked (`vt_ten = KHONG`) and are truly
//! gone only at the next compaction (`gon.rs`).
//! Mỗi mục (tệp hoặc thư mục) có số thứ tự `e`; mỗi thư mục còn có số thứ tự
//! thư mục `x` (thư mục gốc là `x = 0`, không có mục). Mục con của một thư mục
//! nằm liền nhau trong một khối `d_dau..d_dau + d_so`; mục thêm sau khi lập
//! nằm trong `them`. Mục bị bỏ chỉ bị đánh dấu (`vt_ten = KHONG`), tới lần
//! dựng gọn (`gon.rs`) mới thật sự mất.

use std::collections::HashMap;

use memchr::memchr;

use crate::gap::gap_vao;

/// "None": the entry is not a folder, or the entry was removed.
/// "Không có": mục không phải thư mục, hoặc mục đã bị bỏ.
pub const KHONG: u32 = u32::MAX;
/// Folder removed from the tree.
/// Thư mục đã bị bỏ khỏi cây.
pub const CHET: u32 = u32::MAX - 1;

#[derive(Clone, Default)]
pub struct Cay {
    /// Root path without a trailing `\`, e.g. `C:` or `C:\Du an`.
    /// Đường dẫn gốc không có `\` cuối, ví dụ `C:` hoặc `C:\Du an`.
    pub goc: String,
    /// USN journal ID and journal position the tree is in sync with (0 if not following a journal).
    /// Mã nhật ký USN và vị trí nhật ký mà cây khớp tới (0 nếu không theo nhật ký).
    pub ma_nk: u64,
    pub usn: i64,
    /// Original names as UTF-8, each terminated by a 0 byte.
    /// Tên gốc dạng UTF-8, mỗi tên kết thúc bằng byte 0.
    pub blob: Vec<u8>,
    /// Folded names, same order; removed names have their bytes set to 1 (never match).
    /// Tên đã gập, cùng thứ tự; tên bị bỏ thì các byte thành 1 (không bao giờ khớp).
    pub gap: Vec<u8>,
    /// Per entry: name position in `blob`; KHONG = removed entry.
    /// Theo mục: vị trí tên trong `blob`; KHONG = mục đã bỏ.
    pub vt_ten: Vec<u32>,
    /// Per entry: name position in `gap`; always increasing with the entry index.
    /// Theo mục: vị trí tên trong `gap`; luôn tăng dần theo số thứ tự mục.
    pub vt_gap: Vec<u32>,
    /// Per entry: index of the parent folder.
    /// Theo mục: số thứ tự thư mục cha.
    pub cha: Vec<u32>,
    /// Per entry: folder index if it is a folder, KHONG if it is a file.
    /// Theo mục: số thứ tự thư mục nếu là thư mục, KHONG nếu là tệp.
    pub tm: Vec<u32>,
    /// Per folder: its entry (root = KHONG, removed = CHET).
    /// Theo thư mục: mục của nó (gốc = KHONG, đã bỏ = CHET).
    pub d_muc: Vec<u32>,
    pub d_dau: Vec<u32>,
    pub d_so: Vec<u32>,
    /// Per folder: file ID (FRN); 0 if unknown.
    /// Theo thư mục: mã tệp (FRN); 0 nếu không biết.
    pub d_frn: Vec<u64>,
    /// Folder indexes sorted by ascending file ID, for binary search.
    /// Số thứ tự thư mục xếp theo mã tệp tăng dần, để tìm nhị phân.
    pub s_tm: Vec<u32>,
    /// Child entries added after building or loading.
    /// Mục con thêm sau khi lập hoặc nạp.
    pub them: HashMap<u32, Vec<u32>>,
    /// Folders added after building or loading, looked up by file ID.
    /// Thư mục thêm sau khi lập hoặc nạp, tra theo mã tệp.
    pub frn_moi: HashMap<u64, u32>,
    /// Number of live entries (kept up to date by each operation).
    /// Số mục còn sống (giữ tăng giảm theo từng thao tác).
    pub so_song: u64,
}

impl Cay {
    /// Empty tree: only the root folder.
    /// Cây rỗng: chỉ có thư mục gốc.
    pub fn moi(goc: &str, frn_goc: u64) -> Cay {
        Cay {
            goc: goc.trim_end_matches('\\').to_string(),
            d_muc: vec![KHONG],
            d_dau: vec![0],
            d_so: vec![0],
            d_frn: vec![frn_goc],
            s_tm: vec![0],
            ..Default::default()
        }
    }

    pub fn song(&self, e: u32) -> bool {
        self.vt_ten[e as usize] != KHONG
    }

    pub fn la_thu_muc(&self, e: u32) -> bool {
        self.tm[e as usize] != KHONG
    }

    /// Original name of entry `e` (a live entry).
    /// Tên gốc của mục `e` (mục còn sống).
    pub fn ten_cua(&self, e: u32) -> &[u8] {
        let o = self.vt_ten[e as usize] as usize;
        let j = memchr(0, &self.blob[o..]).unwrap_or(self.blob.len() - o);
        &self.blob[o..o + j]
    }

    /// Live child entries of folder `x`.
    /// Mục con còn sống của thư mục `x`.
    pub fn con_cua(&self, x: u32) -> Vec<u32> {
        let d = self.d_dau[x as usize];
        let n = self.d_so[x as usize];
        let mut v = Vec::with_capacity(n as usize);
        for e in d..d + n {
            if self.song(e) {
                v.push(e);
            }
        }
        if let Some(t) = self.them.get(&x) {
            v.extend(t.iter().copied().filter(|&e| self.song(e)));
        }
        v
    }

    /// Remove one entry (does not touch the subtree if it is a folder).
    /// Bỏ một mục (không đụng tới cây con nếu là thư mục).
    pub fn giet_muc(&mut self, e: u32) {
        if !self.song(e) {
            return;
        }
        let o = self.vt_gap[e as usize] as usize;
        let j = memchr(0, &self.gap[o..]).unwrap_or(0);
        for b in &mut self.gap[o..o + j] {
            *b = 1;
        }
        self.vt_ten[e as usize] = KHONG;
        self.so_song -= 1;
    }

    /// Add an entry named `ten` (UTF-8) to folder `p`; `tm` = folder index or KHONG.
    /// Thêm mục tên `ten` (UTF-8) vào thư mục `p`; `tm` = số thứ tự thư mục hoặc KHONG.
    pub fn them_muc(&mut self, p: u32, ten: &[u8], tm: u32) -> u32 {
        let e = self.vt_ten.len() as u32;
        self.vt_ten.push(self.blob.len() as u32);
        self.blob.extend_from_slice(ten);
        self.blob.push(0);
        self.vt_gap.push(self.gap.len() as u32);
        gap_vao(&mut self.gap, ten);
        self.cha.push(p);
        self.tm.push(tm);
        self.them.entry(p).or_default().push(e);
        self.so_song += 1;
        e
    }

    /// Create a new folder index (not yet attached to an entry).
    /// Tạo một số thứ tự thư mục mới (chưa gắn mục).
    pub fn tao_tm(&mut self, frn: u64) -> u32 {
        let x = self.d_muc.len() as u32;
        self.d_muc.push(KHONG);
        self.d_dau.push(0);
        self.d_so.push(0);
        self.d_frn.push(frn);
        if frn != 0 {
            self.frn_moi.insert(frn, x);
        }
        x
    }

    /// Live folder with file ID `frn`.
    /// Thư mục còn sống có mã tệp `frn`.
    pub fn tim_frn(&self, frn: u64) -> Option<u32> {
        if frn == 0 {
            return None;
        }
        if let Some(&x) = self.frn_moi.get(&frn) {
            if self.d_muc[x as usize] != CHET && self.d_frn[x as usize] == frn {
                return Some(x);
            }
        }
        let i = self.s_tm.binary_search_by_key(&frn, |&x| self.d_frn[x as usize]).ok()?;
        let x = self.s_tm[i];
        (self.d_muc[x as usize] != CHET).then_some(x)
    }

    /// Full path of folder `x`.
    /// Đường dẫn đầy đủ của thư mục `x`.
    pub fn duong_cua_tm(&self, x: u32) -> String {
        let mut phan: Vec<&[u8]> = Vec::new();
        let mut y = x;
        let mut gioi_han = 0;
        while y != 0 && gioi_han < 4096 {
            let e = self.d_muc[y as usize];
            if e == KHONG || e == CHET || !self.song(e) {
                break;
            }
            phan.push(self.ten_cua(e));
            y = self.cha[e as usize];
            gioi_han += 1;
        }
        let mut s = self.goc.clone();
        for p in phan.iter().rev() {
            s.push('\\');
            s.push_str(&String::from_utf8_lossy(p));
        }
        if x == 0 && s.len() == 2 {
            s.push('\\'); // "C:" -> "C:\"
        }
        s
    }

    /// Full path of entry `e`.
    /// Đường dẫn đầy đủ của mục `e`.
    pub fn duong_cua_muc(&self, e: u32) -> String {
        let mut s = self.duong_cua_tm(self.cha[e as usize]);
        if !s.ends_with('\\') {
            s.push('\\');
        }
        s.push_str(&String::from_utf8_lossy(self.ten_cua(e)));
        s
    }

    /// Folder matching the path components `phan` from the tree root (case-insensitive,
    /// like NTFS). `None` if it is not in the tree.
    /// Thư mục ứng với các thành phần đường dẫn `phan` tính từ gốc cây (không
    /// phân biệt hoa thường, như NTFS). `None` nếu không có trong cây.
    pub fn tm_theo_duong(&self, phan: &[&str]) -> Option<u32> {
        let mut x = 0u32;
        for p in phan {
            let p = p.to_lowercase();
            let e = self.con_cua(x).into_iter().find(|&e| self.la_thu_muc(e) && String::from_utf8_lossy(self.ten_cua(e)).to_lowercase() == p)?;
            x = self.tm[e as usize];
        }
        Some(x)
    }

    /// Whether folder `x` is `tren` or lies under `tren`. `nho` (as long as the number
    /// of folders; 0 unknown, 1 yes, 2 no) caches results for later queries.
    /// Thư mục `x` có phải `tren` hoặc nằm dưới `tren` không. `nho` (dài bằng
    /// số thư mục, 0 chưa biết, 1 có, 2 không) giữ kết quả cho lần hỏi sau.
    pub fn nam_duoi(&self, x: u32, tren: u32, nho: &mut [u8]) -> bool {
        let mut chuoi: Vec<u32> = Vec::new();
        let mut y = x;
        let ket_qua = loop {
            if y == tren {
                break true;
            }
            match nho.get(y as usize) {
                Some(1) => break true,
                Some(2) => break false,
                _ => {}
            }
            if y == 0 || chuoi.len() >= 4096 {
                break false;
            }
            chuoi.push(y);
            let e = self.d_muc[y as usize];
            if e == KHONG || e == CHET || !self.song(e) {
                break false;
            }
            y = self.cha[e as usize];
        };
        for z in chuoi {
            if let Some(o) = nho.get_mut(z as usize) {
                *o = if ket_qua { 1 } else { 2 };
            }
        }
        ket_qua
    }

    /// Entry for folded-name position `off` (binary search, since `vt_gap` is increasing).
    /// Mục ứng với vị trí tên đã gập `off` (tìm nhị phân, vì `vt_gap` tăng dần).
    pub fn muc_tai_vt_gap(&self, off: u32) -> Option<u32> {
        self.vt_gap.binary_search(&off).ok().map(|i| i as u32)
    }

    /// Remove every entry under folder `x`. Returns the number of entries removed.
    /// With `giu_goc = true`, `x` itself stays (just emptied).
    /// Bỏ mọi mục nằm dưới thư mục `x`. Trả về số mục đã bỏ.
    /// `giu_goc = true` thì `x` vẫn còn (chỉ rỗng đi).
    pub fn xoa_nhanh(&mut self, x: u32, giu_goc: bool) -> u64 {
        let mut ngan = vec![x];
        let mut dem = 0u64;
        let mut dau = true;
        while let Some(y) = ngan.pop() {
            if self.d_muc[y as usize] == CHET {
                continue;
            }
            for e in self.con_cua(y) {
                let t = self.tm[e as usize];
                if t != KHONG && self.d_muc[t as usize] == e {
                    ngan.push(t);
                }
                self.giet_muc(e);
                dem += 1;
            }
            self.them.remove(&y);
            self.d_so[y as usize] = 0;
            if !(dau && giu_goc) {
                self.d_muc[y as usize] = CHET;
            }
            dau = false;
        }
        dem
    }

    /// Recount live entries and folders (for checks; normally use `so_song`).
    /// Đếm lại số mục và số thư mục còn sống (kiểm tra; bình thường dùng `so_song`).
    pub fn dem_song(&self) -> (u64, u64) {
        let mut muc = 0u64;
        let mut tm = 0u64;
        for i in 0..self.vt_ten.len() {
            if self.vt_ten[i] != KHONG {
                muc += 1;
                if self.tm[i] != KHONG {
                    tm += 1;
                }
            }
        }
        (muc, tm)
    }

    /// Re-sort the folder lookup table by file ID and clear the table of folders added later.
    /// Xếp lại bảng tra thư mục theo mã tệp và xoá bảng thư mục thêm sau.
    pub fn tinh_s_tm(&mut self) {
        let f = &self.d_frn;
        let mut v: Vec<u32> = (0..f.len() as u32).filter(|&x| f[x as usize] != 0).collect();
        v.sort_unstable_by_key(|&x| f[x as usize]);
        self.s_tm = v;
        self.frn_moi.clear();
    }
}
