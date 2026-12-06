//! In-memory index table of one NTFS drive, keyed by MFT record number.
//! Bảng chỉ mục trong bộ nhớ của một ổ NTFS, đánh theo số bản ghi MFT.
//!
//! - Per record (`idx` = low 48 bits of the file ID): sequence number
//!   (`seq`), flags (live, directory), primary entry, and extra entries if the file
//!   has several hard links (each link is a searchable entry, like Everything).
//! - Per entry (`e`): record, parent directory record, position of the original
//!   name (UTF-8) and the folded name (lowercase, diacritics removed) in two name blocks.
//! - New entries are always appended, so folded-name positions increase with `e`:
//!   search with memmem over the folded-name block, then map back to the entry by
//!   binary search. Removed entries are only marked (folded name becomes byte 1,
//!   never matches); `gon()` rebuilds when the dead part grows too large.
//! - Paths are built on demand, walking up parents to the root directory (record 5).
//! - Theo bản ghi (`idx` = 48 bit thấp của mã tệp): số thứ tự lần dùng
//!   (`seq`), cờ (sống, thư mục), mục chính, và các mục phụ nếu tệp có nhiều
//!   liên kết cứng (mỗi liên kết là một mục tìm được, như Everything).
//! - Theo mục (`e`): bản ghi, bản ghi thư mục cha, vị trí tên gốc (UTF-8) và
//!   tên đã gập (chữ thường, bỏ dấu) trong hai khối tên.
//! - Mục mới luôn nối vào cuối, nên vị trí tên đã gập tăng dần theo `e`: tìm
//!   bằng memmem trên khối tên gập rồi tra ngược ra mục bằng tìm nhị phân.
//!   Mục bỏ đi chỉ bị đánh dấu (tên gập thành byte 1, không bao giờ khớp);
//!   `gon()` dựng lại khi phần chết quá lớn.
//! - Đường dẫn dựng khi cần, đi ngược theo cha tới thư mục gốc (bản ghi 5).

use std::collections::HashMap;

use memchr::{memchr, memmem, memrchr};

pub const KHONG: u32 = u32::MAX;
/// Record of the root directory.
/// Bản ghi của thư mục gốc.
pub const GOC: u32 = 5;
/// Record of the $Extend system directory.
/// Bản ghi của thư mục hệ thống $Extend.
pub const EXTEND: u32 = 11;
/// Records below this number are NTFS system files, not indexed.
/// Bản ghi dưới số này là tệp hệ thống của NTFS, không đưa vào chỉ mục.
pub const SO_HE_THONG: u32 = 24;
pub const IDX: u64 = 0xFFFF_FFFF_FFFF;
/// Largest record number accepted (stops corrupt data from causing huge allocations).
/// Số bản ghi lớn nhất nhận (chặn dữ liệu hỏng làm cấp phát quá lớn).
pub const TRAN_BAN_GHI: u32 = 1 << 31;

/// High bit of `vt_ten`: the original name equals the folded name (lowercase, no
/// diacritics), so it is not stored separately but points into the folded block. Saves memory.
/// Bit cao của `vt_ten`: tên gốc trùng tên gập (chữ thường, không dấu), nên
/// không lưu riêng mà trỏ thẳng vào khối tên gập. Tiết kiệm bộ nhớ.
pub const TEN_O_GAP: u32 = 0x8000_0000;

pub const CO_SONG: u8 = 1;
pub const CO_TM: u8 = 2;

/// Quick filter (knows only the direct parent): drops system files and direct children of
/// $Extend. Used in the MFT parsing threads; the whole $Extend tree is dropped later by
/// `Bang::bo_cay_extend`. When applying the journal, use `Bang::nhan` (knows the whole tree).
/// Lọc nhanh (chỉ biết cha trực tiếp): bỏ tệp hệ thống và con trực tiếp của
/// $Extend. Dùng ở luồng phân tích MFT; cả cây $Extend được bỏ sau bằng
/// `Bang::bo_cay_extend`. Khi áp nhật ký, dùng `Bang::nhan` (biết cả cây).
pub fn nhan_ban_ghi(idx: u32, cha: u32) -> bool {
    idx >= SO_HE_THONG && cha != EXTEND && idx < TRAN_BAN_GHI
}

/// Fold name `ten` (UTF-8) and append it to `dich`, terminated by byte 0. Uses the core's
/// folding function (`loi::bo_dau::gap`) so results match the app's search box.
/// Gập tên `ten` (UTF-8) rồi thêm vào `dich`, kết thúc bằng byte 0. Dùng đúng
/// hàm gập của lõi (`loi::bo_dau::gap`) để kết quả giống ô tìm của ứng dụng.
pub fn gap_vao(dich: &mut Vec<u8>, ten: &[u8]) {
    if ten.is_ascii() {
        dich.extend(ten.iter().map(|b| b.to_ascii_lowercase()));
    } else {
        let s = String::from_utf8_lossy(ten);
        dich.extend_from_slice(loi::bo_dau::gap(&s).as_bytes());
    }
    dich.push(0);
}

/// Append a UTF-16 name to `dich` as UTF-8 (no trailing byte 0). A lone
/// surrogate half becomes U+FFFD, the same everywhere it is used.
/// Thêm tên UTF-16 vào `dich` dạng UTF-8 (không thêm byte 0). Nửa cặp
/// surrogate lẻ thành U+FFFD, giống nhau ở mọi nơi dùng.
pub fn utf16_vao(dich: &mut Vec<u8>, ten: &[u16]) {
    let mut buf = [0u8; 4];
    for c in char::decode_utf16(ten.iter().copied()) {
        let c = c.unwrap_or(char::REPLACEMENT_CHARACTER);
        if (c as u32) < 0x80 {
            dich.push(c as u8);
        } else {
            dich.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
        }
    }
}

pub fn utf16_sang_utf8(ten: &[u16]) -> Vec<u8> {
    let mut v = Vec::with_capacity(ten.len() + 4);
    utf16_vao(&mut v, ten);
    v
}

/// 64-bit FNV-1a hash (to compare names without keeping them).
/// Băm FNV-1a 64 bit (để đối chiếu tên mà không giữ tên).
pub fn bam(b: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &x in b {
        h ^= x as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

/// Index `i >= tu` such that `vt[i] == x` (`vt` strictly increasing), exponential search from `tu`.
/// Chỉ số `i >= tu` mà `vt[i] == x` (`vt` tăng ngặt), dò mũ từ `tu`.
fn tim_tu(vt: &[u32], tu: usize, x: u32) -> Option<usize> {
    let s = vt.get(tu..)?;
    let mut b = 1usize;
    while b < s.len() && s[b] < x {
        b *= 2;
    }
    let lo = b / 2;
    let hi = (b + 1).min(s.len());
    let i = lo + s.get(lo..hi)?.partition_point(|&v| v < x);
    (s.get(i) == Some(&x)).then_some(tu + i)
}

/// Split the query into folded words, dropping duplicates and words contained in others;
/// longest word first (used for scanning).
/// Tách truy vấn thành các từ đã gập, bỏ từ trùng và từ nằm trong từ khác;
/// từ dài nhất đi đầu (dùng để quét).
pub fn tach_tu(truy_van: &str) -> Vec<Vec<u8>> {
    let gap = loi::bo_dau::gap(truy_van);
    let mut tu: Vec<Vec<u8>> = Vec::new();
    for t in gap.split_whitespace() {
        let t = t.as_bytes().to_vec();
        if !tu.contains(&t) {
            tu.push(t);
        }
    }
    tu.sort_by_key(|t| std::cmp::Reverse(t.len()));
    let mut gon: Vec<Vec<u8>> = Vec::new();
    for t in tu {
        if !gon.iter().any(|g| memmem::find(g, &t).is_some()) {
            gon.push(t);
        }
    }
    gon
}

/// One entry for reconciliation (no name, only the name's hash).
/// Một mục để đối chiếu (không có tên, chỉ có băm của tên).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MucSo {
    /// Full file ID (seq << 48 | idx).
    /// Mã tệp đầy đủ (seq << 48 | idx).
    pub frn: u64,
    /// Record number of the parent directory.
    /// Số bản ghi của thư mục cha.
    pub cha: u64,
    pub bam_ten: u64,
    pub tm: bool,
}

#[derive(Clone, Default)]
pub struct Bang {
    /// Drive, e.g. "C:".
    /// Ổ, ví dụ "C:".
    pub o: String,
    /// USN journal ID and the position applied up to.
    /// Mã nhật ký USN và vị trí đã áp tới.
    pub ma_nk: u64,
    pub usn: i64,
    /// Drive serial number at build time.
    /// Số sê-ri của ổ lúc lập.
    pub seri: u32,
    // ---- per record ----
    // ---- theo bản ghi ----
    pub seq: Vec<u16>,
    pub co: Vec<u8>,
    /// Primary entry of the record; KHONG if the record is not live.
    /// Mục chính của bản ghi; KHONG nếu bản ghi không sống.
    pub dau: Vec<u32>,
    /// Entries of the additional hard links.
    /// Mục của các liên kết cứng thêm.
    pub phu: HashMap<u32, Vec<u32>>,
    // ---- per entry ----
    // ---- theo mục ----
    /// Record of the entry; KHONG = entry removed.
    /// Bản ghi của mục; KHONG = mục đã bỏ.
    pub m_bg: Vec<u32>,
    pub m_cha: Vec<u32>,
    pub vt_ten: Vec<u32>,
    pub vt_gap: Vec<u32>,
    pub ten: Vec<u8>,
    pub gap: Vec<u8>,
    // ---- counters ----
    // ---- đếm ----
    pub so_muc_song: u64,
    pub so_bg_song: u64,
    pub byte_chet: u64,
    /// Incremented on every table change (to know whether a save is needed).
    /// Tăng mỗi lần bảng đổi (để biết có cần lưu).
    pub so_lan_doi: u64,
    /// Directories in the $Extend tree (not counting $Extend itself): record -> sequence.
    /// Every record whose primary link lies under this tree is excluded from the index.
    /// Thư mục trong cây $Extend (không kể chính $Extend): bản ghi -> lần dùng.
    /// Mọi bản ghi có liên kết chính nằm dưới cây này bị bỏ khỏi chỉ mục.
    pub extend: HashMap<u32, u16>,
}

impl Bang {
    pub fn moi(o: &str) -> Bang {
        Bang { o: o.to_string(), ..Default::default() }
    }

    /// Reserve room for `n` records and about `muc` entries, `byte_ten` name bytes.
    /// Đặt sẵn chỗ cho `n` bản ghi và khoảng `muc` mục, `byte_ten` byte tên.
    pub fn dat_cho(&mut self, n: usize, muc: usize, byte_ten: usize) {
        self.dam_bao(n.saturating_sub(1) as u32);
        self.m_bg.reserve(muc);
        self.m_cha.reserve(muc);
        self.vt_ten.reserve(muc);
        self.vt_gap.reserve(muc);
        self.ten.reserve(byte_ten);
        self.gap.reserve(byte_ten);
    }

    /// Whether directory `cha` is $Extend or lies inside the $Extend tree.
    /// Thư mục `cha` có phải $Extend hoặc nằm trong cây $Extend không.
    pub fn trong_extend(&self, cha: u32) -> bool {
        cha == EXTEND || self.extend.contains_key(&cha)
    }

    /// Whether record `idx` with its primary link in directory `cha` should be
    /// indexed (excludes system files and the whole $Extend tree).
    /// Bản ghi `idx` có liên kết chính trong thư mục `cha` có được đưa vào
    /// chỉ mục không (bỏ tệp hệ thống và cả cây $Extend).
    pub fn nhan(&self, idx: u32, cha: u32) -> bool {
        idx >= SO_HE_THONG && idx < TRAN_BAN_GHI && !self.trong_extend(cha)
    }

    /// Record directory `idx` (sequence `seq`, primary link in `cha`):
    /// into the $Extend tree if its parent belongs to the tree, out of it if moved away.
    /// Ghi nhận thư mục `idx` (lần dùng `seq`, liên kết chính trong `cha`):
    /// vào cây $Extend nếu cha thuộc cây, ra khỏi cây nếu đã chuyển đi.
    pub fn ghi_nhan_thu_muc(&mut self, idx: u32, seq: u16, cha: u32) {
        if self.trong_extend(cha) {
            self.extend.insert(idx, seq);
        } else {
            self.extend.remove(&idx);
        }
    }

    /// Record `idx` (sequence `seq`) was deleted: remove it from the $Extend tree if present.
    /// Bản ghi `idx` (lần dùng `seq`) bị xoá: bỏ khỏi cây $Extend nếu có.
    pub fn bo_khoi_extend(&mut self, idx: u32, seq: u16) {
        if self.extend.get(&idx) == Some(&seq) {
            self.extend.remove(&idx);
        }
    }

    /// After building from the MFT: `goc` are the direct child directories of $Extend
    /// (already dropped by the parsing threads). Drop every record whose primary link lies
    /// deeper in the tree (e.g. under $Extend\$Deleted), record the tree's directories in
    /// `extend`. Returns the number of records dropped.
    /// Sau khi lập từ MFT: `goc` là các thư mục con trực tiếp của $Extend
    /// (đã bị luồng phân tích bỏ). Bỏ mọi bản ghi có liên kết chính nằm sâu hơn
    /// trong cây (vd. dưới $Extend\$Deleted), ghi các thư mục của cây vào
    /// `extend`. Trả số bản ghi bị bỏ.
    pub fn bo_cay_extend(&mut self, goc: &[(u32, u16)]) -> u64 {
        for &(i, s) in goc {
            self.extend.insert(i, s);
        }
        let mut bo = 0u64;
        loop {
            let mut doi = false;
            for idx in 0..self.seq.len() as u32 {
                if !self.song(idx) {
                    continue;
                }
                let cha = self.m_cha[self.dau[idx as usize] as usize];
                if self.trong_extend(cha) {
                    if self.la_tm(idx) {
                        self.extend.insert(idx, self.seq[idx as usize]);
                    }
                    self.bo_ban_ghi(idx);
                    bo += 1;
                    doi = true;
                }
            }
            if !doi {
                return bo;
            }
        }
    }

    /// Ensure the per-record arrays are long enough to hold `idx`.
    /// Bảo đảm mảng theo bản ghi đủ dài để chứa `idx`.
    pub fn dam_bao(&mut self, idx: u32) {
        let n = idx as usize + 1;
        if self.seq.len() < n {
            self.seq.resize(n, 0);
            self.co.resize(n, 0);
            self.dau.resize(n, KHONG);
        }
    }

    pub fn so_ban_ghi(&self) -> usize {
        self.seq.len()
    }

    pub fn song(&self, idx: u32) -> bool {
        (idx as usize) < self.co.len() && self.co[idx as usize] & CO_SONG != 0
    }

    /// Live and with the right sequence `seq`.
    /// Sống và đúng lần dùng `seq`.
    pub fn song_dung(&self, idx: u32, seq: u16) -> bool {
        self.song(idx) && self.seq[idx as usize] == seq
    }

    pub fn la_tm(&self, idx: u32) -> bool {
        self.song(idx) && self.co[idx as usize] & CO_TM != 0
    }

    pub fn nhieu_lien_ket(&self, idx: u32) -> bool {
        self.phu.contains_key(&idx)
    }

    pub fn ten_muc(&self, e: u32) -> &[u8] {
        let v = self.vt_ten[e as usize];
        let khoi = if v & TEN_O_GAP != 0 { &self.gap } else { &self.ten };
        let o = (v & !TEN_O_GAP) as usize;
        let j = memchr(0, &khoi[o..]).unwrap_or(khoi.len() - o);
        &khoi[o..o + j]
    }

    /// Store the original name for the entry whose folded name is at `g0`: if equal, point into the folded block.
    /// Ghi tên gốc cho mục vừa có tên gập tại `g0`: trùng thì trỏ vào khối gập.
    fn dat_ten_goc(&mut self, ten: &[u8], g0: usize) {
        let g = &self.gap[g0..self.gap.len() - 1];
        if g == ten && g0 < TEN_O_GAP as usize {
            self.vt_ten.push(g0 as u32 | TEN_O_GAP);
        } else {
            self.vt_ten.push(self.ten.len() as u32);
            self.ten.extend_from_slice(ten);
            self.ten.push(0);
        }
    }

    /// Live entries of the record (primary entry first).
    /// Các mục sống của bản ghi (mục chính trước).
    pub fn muc_cua(&self, idx: u32) -> Vec<u32> {
        let mut v = Vec::new();
        if !self.song(idx) {
            return v;
        }
        v.push(self.dau[idx as usize]);
        if let Some(p) = self.phu.get(&idx) {
            v.extend_from_slice(p);
        }
        v
    }

    /// Call `f` for each live entry of the record (primary entry first), without allocating.
    /// Gọi `f` cho từng mục sống của bản ghi (mục chính trước), không cấp phát.
    pub fn moi_muc(&self, idx: u32, mut f: impl FnMut(u32)) {
        if !self.song(idx) {
            return;
        }
        f(self.dau[idx as usize]);
        if let Some(p) = self.phu.get(&idx) {
            for &e in p {
                f(e);
            }
        }
    }

    /// Shrink the arrays' reserved capacity (after building from the MFT), leaving ~3 %.
    /// Thu gọn dung lượng dự trữ của các mảng (sau khi lập từ MFT), chừa ~3 %.
    pub fn thu_gon_bo_nho(&mut self) {
        fn gon<T>(v: &mut Vec<T>) {
            let n = v.len();
            v.shrink_to(n + n / 32 + 16);
        }
        gon(&mut self.seq);
        gon(&mut self.co);
        gon(&mut self.dau);
        gon(&mut self.m_bg);
        gon(&mut self.m_cha);
        gon(&mut self.vt_ten);
        gon(&mut self.vt_gap);
        gon(&mut self.ten);
        gon(&mut self.gap);
        self.phu.shrink_to_fit();
    }

    /// The (parent, name) links of the record.
    /// Các liên kết (cha, tên) của bản ghi.
    pub fn lien_ket(&self, idx: u32) -> Vec<(u32, &[u8])> {
        self.muc_cua(idx).into_iter().map(|e| (self.m_cha[e as usize], self.ten_muc(e))).collect()
    }

    fn them_muc(&mut self, bg: u32, cha: u32, ten: &[u8]) -> u32 {
        let e = self.m_bg.len() as u32;
        self.m_bg.push(bg);
        self.m_cha.push(cha);
        let g0 = self.gap.len();
        self.vt_gap.push(g0 as u32);
        gap_vao(&mut self.gap, ten);
        self.dat_ten_goc(ten, g0);
        self.so_muc_song += 1;
        e
    }

    /// Add an entry with an already-folded name (used when building from the MFT: folded in the parsing threads).
    /// Thêm mục với tên đã gập sẵn (dùng khi lập từ MFT: gập ở luồng phân tích).
    pub fn them_muc_da_gap(&mut self, bg: u32, cha: u32, ten: &[u8], gap: &[u8]) -> u32 {
        let e = self.m_bg.len() as u32;
        self.m_bg.push(bg);
        self.m_cha.push(cha);
        let g0 = self.gap.len();
        self.vt_gap.push(g0 as u32);
        self.gap.extend_from_slice(gap);
        self.gap.push(0);
        self.dat_ten_goc(ten, g0);
        self.so_muc_song += 1;
        e
    }

    fn giet_muc(&mut self, e: u32) {
        if self.m_bg[e as usize] == KHONG {
            return;
        }
        let rieng = if self.vt_ten[e as usize] & TEN_O_GAP != 0 { 0 } else { self.ten_muc(e).len() + 1 };
        let o = self.vt_gap[e as usize] as usize;
        let j = memchr(0, &self.gap[o..]).unwrap_or(0);
        for b in &mut self.gap[o..o + j] {
            *b = 1;
        }
        self.byte_chet += (j + 1 + rieng) as u64;
        self.m_bg[e as usize] = KHONG;
        self.so_muc_song -= 1;
    }

    /// Remove a record (all of its links).
    /// Bỏ một bản ghi (mọi liên kết của nó).
    pub fn bo_ban_ghi(&mut self, idx: u32) {
        if !self.song(idx) {
            return;
        }
        for e in self.muc_cua(idx) {
            self.giet_muc(e);
        }
        self.phu.remove(&idx);
        self.co[idx as usize] = 0;
        self.dau[idx as usize] = KHONG;
        self.so_bg_song -= 1;
        self.so_lan_doi += 1;
    }

    /// Set the full state of a record: sequence, directory or file, its
    /// links (parent, UTF-8 name). The first link is the primary entry. Returns true if anything changed.
    /// Đặt trạng thái đầy đủ của một bản ghi: lần dùng, thư mục hay tệp, các
    /// liên kết (cha, tên UTF-8). Liên kết đầu là mục chính. Trả true nếu có đổi.
    pub fn dat_lien_ket(&mut self, idx: u32, seq: u16, tm: bool, ds: &[(u32, &[u8])]) -> bool {
        if ds.is_empty() {
            let co = self.song(idx);
            self.bo_ban_ghi(idx);
            return co;
        }
        if idx >= TRAN_BAN_GHI {
            return false;
        }
        if self.song_dung(idx, seq) && self.la_tm(idx) == tm {
            let cu = self.lien_ket(idx);
            if cu.len() == ds.len() && cu.iter().zip(ds).all(|(a, b)| a.0 == b.0 && a.1 == b.1) {
                return false;
            }
        }
        self.dam_bao(idx);
        if self.song(idx) {
            for e in self.muc_cua(idx) {
                self.giet_muc(e);
            }
            self.phu.remove(&idx);
        } else {
            self.so_bg_song += 1;
        }
        let i = idx as usize;
        self.seq[i] = seq;
        self.co[i] = CO_SONG | if tm { CO_TM } else { 0 };
        self.dau[i] = self.them_muc(idx, ds[0].0, ds[0].1);
        if ds.len() > 1 {
            let p: Vec<u32> = ds[1..].iter().map(|&(c, t)| self.them_muc(idx, c, t)).collect();
            self.phu.insert(idx, p);
        }
        self.so_lan_doi += 1;
        true
    }

    /// Set a record with exactly one link.
    /// Đặt bản ghi có đúng một liên kết.
    pub fn dat_mot_lien_ket(&mut self, idx: u32, seq: u16, cha: u32, ten: &[u8], tm: bool) -> bool {
        self.dat_lien_ket(idx, seq, tm, &[(cha, ten)])
    }

    /// Full path of entry `e`; None if the upward walk is broken (parent no
    /// longer in the index) or too deep.
    /// Đường dẫn đầy đủ của mục `e`; None nếu đường đi ngược bị đứt (cha không
    /// còn trong chỉ mục) hoặc quá sâu.
    pub fn duong_dan(&self, e: u32) -> Option<String> {
        if self.m_bg[e as usize] == KHONG {
            return None;
        }
        let mut phan: Vec<&[u8]> = vec![self.ten_muc(e)];
        let mut p = self.m_cha[e as usize];
        let mut sau = 0;
        while p != GOC {
            sau += 1;
            if sau > 2048 || !self.song(p) || !self.la_tm(p) {
                return None;
            }
            let pe = self.dau[p as usize];
            phan.push(self.ten_muc(pe));
            p = self.m_cha[pe as usize];
        }
        let mut s = String::with_capacity(self.o.len() + phan.iter().map(|x| x.len() + 1).sum::<usize>());
        s.push_str(&self.o);
        for x in phan.iter().rev() {
            s.push('\\');
            s.push_str(&String::from_utf8_lossy(x));
        }
        Some(s)
    }

    /// All live entries whose name contains all the words (folded, longest first). Returns (sort key, entry).
    /// Mọi mục sống có tên chứa đủ các từ (đã gập, từ dài nhất đầu). Trả (khoá xếp, mục).
    pub fn quet(&self, tu: &[Vec<u8>]) -> Vec<(u64, u32)> {
        let mut ra = Vec::new();
        self.quet_voi(tu, |k, e| ra.push((k, e)));
        ra
    }

    /// Like `quet` but calls `f(sort key, entry)` for each matching entry, without collecting.
    /// Matching names are found in increasing position order in the folded block, so entries
    /// are looked up with a forward-moving cursor (exponential search) instead of binary search over the whole array:
    /// fewer `vt_gap` pages are touched when memory has just been trimmed while idle.
    /// Như `quet` nhưng gọi `f(khoá xếp, mục)` cho từng mục khớp, không gom.
    /// Tên khớp tìm thấy theo thứ tự vị trí tăng dần trong khối gập, nên mục
    /// được tra bằng con trỏ chạy tới (dò mũ) thay vì tìm nhị phân cả mảng:
    /// ít trang `vt_gap` bị chạm hơn khi bộ nhớ vừa bị đẩy ra lúc nghỉ.
    pub fn quet_voi(&self, tu: &[Vec<u8>], mut f: impl FnMut(u64, u32)) {
        let Some((dau, con)) = tu.split_first() else { return };
        if dau.is_empty() {
            return;
        }
        let tim_dau = memmem::Finder::new(dau);
        let tim_khac: Vec<memmem::Finder> = con.iter().map(|t| memmem::Finder::new(t)).collect();
        let g = &self.gap;
        let mut vt = 0usize;
        let mut con_tro = 0usize;
        while vt < g.len() {
            let Some(i) = tim_dau.find(&g[vt..]) else { break };
            let p = vt + i;
            let bd = memrchr(0, &g[..p]).map_or(0, |j| j + 1);
            let kt = memchr(0, &g[p..]).map_or(g.len(), |j| p + j);
            vt = kt + 1;
            let ten = &g[bd..kt];
            if !tim_khac.iter().all(|f| f.find(ten).is_some()) {
                continue;
            }
            let Some(e) = tim_tu(&self.vt_gap, con_tro, bd as u32) else { continue };
            con_tro = e + 1;
            let bg = self.m_bg[e];
            if bg == KHONG {
                continue;
            }
            let loai = if self.la_tm(bg) { 0u64 } else { 1u64 };
            f((loai << 32) | ten.len() as u64, e as u32);
        }
    }

    /// Search: (total matching entries, at most `gioi_han` top entries as (path, is directory)).
    /// Directories first, shorter names first. Entries with broken paths are left out of the returned list.
    /// Keeps only a small heap of top entries (does not collect every match into one large array).
    /// Tìm: (tổng số mục khớp, tối đa `gioi_han` mục đầu dạng (đường dẫn, là thư mục)).
    /// Thư mục trước, tên ngắn trước. Mục có đường dẫn đứt bị bỏ khỏi danh sách trả.
    /// Chỉ giữ một đống nhỏ các mục đầu (không gom mọi mục khớp vào một mảng lớn).
    pub fn tim(&self, truy_van: &str, gioi_han: usize) -> (u64, Vec<(String, bool)>) {
        self.tim_loc(truy_van, gioi_han, |_| true)
    }

    /// Directory record for `thu_muc` (e.g. `C:\Users\a` or `C:`), walking each
    /// component from the root, case-insensitive (like NTFS). `None` if the
    /// directory is not on this drive, has a "." / ".." component, or is not in the index.
    /// Bản ghi thư mục ứng với `thu_muc` (ví dụ `C:\Users\a` hay `C:`), đi từng
    /// thành phần từ gốc, không phân biệt hoa thường (như NTFS). `None` nếu
    /// thư mục không thuộc ổ này, có thành phần "." / "..", hoặc không có trong chỉ mục.
    pub fn tm_theo_duong(&self, thu_muc: &str) -> Option<u32> {
        let n = self.o.len();
        let dau = thu_muc.get(..n)?;
        if !dau.eq_ignore_ascii_case(&self.o) {
            return None;
        }
        let con = &thu_muc[n..];
        if !con.is_empty() && !con.starts_with(['\\', '/']) {
            return None;
        }
        let mut p = GOC;
        for phan in con.split(['\\', '/']).filter(|x| !x.is_empty()) {
            if phan == "." || phan == ".." {
                return None;
            }
            let thuong = phan.to_lowercase();
            let mut thay = None;
            for (e, &cha) in self.m_cha.iter().enumerate() {
                if cha != p {
                    continue;
                }
                let bg = self.m_bg[e];
                if bg == KHONG || !self.la_tm(bg) {
                    continue;
                }
                let ten = self.ten_muc(e as u32);
                let khop = if ten.is_ascii() && phan.is_ascii() {
                    ten.eq_ignore_ascii_case(phan.as_bytes())
                } else {
                    String::from_utf8_lossy(ten).to_lowercase() == thuong
                };
                if khop {
                    thay = Some(bg);
                    break;
                }
            }
            p = thay?;
        }
        Some(p)
    }

    /// Whether directory (record) `p` is `tren` or lies under `tren`. `nho`
    /// (as long as the record count; 0 unknown, 1 yes, 2 no) caches the results.
    /// Thư mục (bản ghi) `p` có phải `tren` hoặc nằm dưới `tren` không. `nho`
    /// (dài bằng số bản ghi; 0 chưa biết, 1 có, 2 không) giữ kết quả.
    fn nam_duoi(&self, p: u32, tren: u32, nho: &mut [u8]) -> bool {
        let mut chuoi: Vec<u32> = Vec::new();
        let mut y = p;
        let kq = loop {
            if y == tren {
                break true;
            }
            match nho.get(y as usize) {
                Some(1) => break true,
                Some(2) => break false,
                _ => {}
            }
            if y == GOC || chuoi.len() > 2048 || !self.la_tm(y) {
                break false;
            }
            chuoi.push(y);
            let e = self.dau[y as usize];
            if e == KHONG {
                break false;
            }
            y = self.m_cha[e as usize];
        };
        for z in chuoi {
            if let Some(o) = nho.get_mut(z as usize) {
                *o = if kq { 1 } else { 2 };
            }
        }
        kq
    }

    /// Like `tim` but only within directory (record) `tm` and all its subdirectories. Files
    /// with several hard links: each link under `tm` is one result.
    /// Như `tim` nhưng chỉ trong thư mục (bản ghi) `tm` và mọi thư mục con. Tệp
    /// có nhiều liên kết cứng: mỗi liên kết nằm dưới `tm` là một kết quả.
    pub fn tim_trong(&self, truy_van: &str, gioi_han: usize, tm: u32) -> (u64, Vec<(String, bool)>) {
        if tm == GOC {
            return self.tim(truy_van, gioi_han);
        }
        let mut nho = vec![0u8; self.co.len()];
        self.tim_loc(truy_van, gioi_han, |e| self.nam_duoi(self.m_cha[e as usize], tm, &mut nho))
    }

    /// Search, keeping only entries `e` for which `loc(e)` is true (the total also counts only those).
    /// Tìm, chỉ giữ mục `e` mà `loc(e)` đúng (tổng số cũng chỉ đếm các mục đó).
    fn tim_loc(&self, truy_van: &str, gioi_han: usize, mut loc: impl FnMut(u32) -> bool) -> (u64, Vec<(String, bool)>) {
        let tu = tach_tu(truy_van);
        if tu.is_empty() || gioi_han == 0 {
            return (0, Vec::new());
        }
        // Fetch a few extra to make up for entries with broken paths.
        // Lấy dư một chút để bù mục có đường dẫn đứt.
        let lay = gioi_han + gioi_han / 8 + 8;
        let mut tong = 0u64;
        let mut dong: std::collections::BinaryHeap<(u64, u32)> = std::collections::BinaryHeap::with_capacity(lay + 1);
        self.quet_voi(&tu, |k, e| {
            if !loc(e) {
                return;
            }
            tong += 1;
            if dong.len() < lay {
                dong.push((k, e));
            } else if dong.peek().is_some_and(|d| (k, e) < *d) {
                dong.pop();
                dong.push((k, e));
            }
        });
        let mut v = dong.into_vec();
        v.sort_unstable();
        let mut ra = Vec::with_capacity(gioi_han.min(v.len()));
        for (khoa, e) in v {
            if ra.len() >= gioi_han {
                break;
            }
            if let Some(d) = self.duong_dan(e) {
                ra.push((d, khoa >> 32 == 0));
            }
        }
        (tong, ra)
    }

    /// Whether the dead part is worth a rebuild yet.
    /// Phần chết đáng để dựng lại chưa.
    pub fn nen_gon(&self) -> bool {
        self.byte_chet > (8 << 20) && self.byte_chet * 4 > (self.ten.len() + self.gap.len()) as u64
    }

    /// Rebuild the per-entry arrays, dropping dead entries (order: by record number).
    /// Dựng lại các mảng theo mục, bỏ mục chết (thứ tự: theo số bản ghi).
    pub fn gon(&mut self) {
        let n = self.so_muc_song as usize;
        let byte = (self.ten.len() + self.gap.len()).saturating_sub(self.byte_chet as usize) / 2 + 16;
        let mut m = Bang {
            o: std::mem::take(&mut self.o),
            ma_nk: self.ma_nk,
            usn: self.usn,
            seri: self.seri,
            seq: std::mem::take(&mut self.seq),
            co: std::mem::take(&mut self.co),
            dau: vec![KHONG; self.dau.len()],
            extend: std::mem::take(&mut self.extend),
            ..Default::default()
        };
        m.m_bg.reserve(n + n / 32);
        m.m_cha.reserve(n + n / 32);
        m.vt_ten.reserve(n + n / 32);
        m.vt_gap.reserve(n + n / 32);
        m.ten.reserve(byte + byte / 32);
        m.gap.reserve(byte + byte / 32);
        for idx in 0..m.seq.len() as u32 {
            if m.co[idx as usize] & CO_SONG == 0 {
                continue;
            }
            let cu = self.muc_cua_tho(idx);
            let mut moi = Vec::with_capacity(cu.len());
            for e in cu {
                let t = self.ten_muc(e);
                let o = self.vt_gap[e as usize] as usize;
                let j = memchr(0, &self.gap[o..]).unwrap_or(0);
                moi.push(m.them_muc_da_gap(idx, self.m_cha[e as usize], t, &self.gap[o..o + j]));
            }
            m.dau[idx as usize] = moi[0];
            if moi.len() > 1 {
                m.phu.insert(idx, moi[1..].to_vec());
            }
        }
        m.so_bg_song = self.so_bg_song;
        m.so_lan_doi = self.so_lan_doi;
        *self = m;
    }

    /// Like `muc_cua` but without checking the live flag (used in `gon` once `co` has been moved out).
    /// Như `muc_cua` nhưng không kiểm cờ sống (dùng trong `gon` khi `co` đã chuyển đi).
    fn muc_cua_tho(&self, idx: u32) -> Vec<u32> {
        let mut v = vec![self.dau[idx as usize]];
        if let Some(p) = self.phu.get(&idx) {
            v.extend_from_slice(p);
        }
        v
    }

    /// Build the folded-name block from the original-name block (after loading the file, when all
    /// original names are still in `ten`), split across several threads.
    /// Dựng khối tên gập từ khối tên gốc (sau khi nạp tệp, khi mọi tên gốc
    /// còn nằm trong `ten`), chia nhiều luồng.
    pub fn dung_gap(&mut self) {
        debug_assert!(self.vt_ten.iter().all(|v| v & TEN_O_GAP == 0));
        let n = self.vt_ten.len();
        let so_luong = std::thread::available_parallelism().map(|v| v.get()).unwrap_or(4).clamp(1, 16);
        let khuc = n.div_ceil(so_luong).max(1 << 16);
        let ten = &self.ten;
        let vt_ten = &self.vt_ten;
        let phan: Vec<(Vec<u8>, Vec<u32>)> = std::thread::scope(|s| {
            let cac: Vec<_> = (0..n)
                .step_by(khuc)
                .map(|a| {
                    let b = (a + khuc).min(n);
                    s.spawn(move || {
                        let mut g = Vec::with_capacity(ten.len() / n.max(1) * (b - a) + 64);
                        let mut vt = Vec::with_capacity(b - a);
                        for &o in &vt_ten[a..b] {
                            vt.push(g.len() as u32);
                            let o = o as usize;
                            let j = memchr(0, &ten[o..]).unwrap_or(ten.len() - o);
                            gap_vao(&mut g, &ten[o..o + j]);
                        }
                        (g, vt)
                    })
                })
                .collect();
            cac.into_iter().map(|h| h.join().expect("luồng gập tên")).collect()
        });
        let tong: usize = phan.iter().map(|p| p.0.len()).sum();
        let mut gap = Vec::with_capacity(tong + tong / 32);
        let mut vt_gap = Vec::with_capacity(n + n / 32);
        for (g, vt) in phan {
            let nen = gap.len() as u32;
            vt_gap.extend(vt.into_iter().map(|v| v + nen));
            gap.extend_from_slice(&g);
        }
        self.gap = gap;
        self.vt_gap = vt_gap;
    }

    /// After `dung_gap` (when loading the file): if the original name equals the folded name, drop the
    /// separate copy and point into the folded block; the original-name block keeps only the other names.
    /// Sau `dung_gap` (khi nạp tệp): tên gốc trùng tên gập thì bỏ bản riêng,
    /// trỏ vào khối gập; khối tên gốc chỉ còn các tên khác.
    pub fn chia_se_ten(&mut self) {
        if self.gap.len() >= TEN_O_GAP as usize {
            return;
        }
        let mut moi: Vec<u8> = Vec::with_capacity(self.ten.len() / 2);
        for e in 0..self.vt_ten.len() {
            let v = self.vt_ten[e];
            if v & TEN_O_GAP != 0 {
                continue;
            }
            let o = v as usize;
            let j = memchr(0, &self.ten[o..]).unwrap_or(self.ten.len() - o);
            let t = &self.ten[o..o + j];
            let g0 = self.vt_gap[e] as usize;
            if self.gap.get(g0..g0 + j) == Some(t) && self.gap.get(g0 + j) == Some(&0) {
                self.vt_ten[e] = g0 as u32 | TEN_O_GAP;
            } else {
                self.vt_ten[e] = moi.len() as u32;
                moi.extend_from_slice(t);
                moi.push(0);
            }
        }
        moi.shrink_to_fit();
        self.ten = moi;
    }

    /// Bytes held for names (separate originals, folded).
    /// Byte đang giữ cho tên (gốc riêng, gập).
    pub fn byte_ten(&self) -> (usize, usize) {
        (self.ten.len(), self.gap.len())
    }

    /// List for reconciliation: the primary entry of every live record, and the
    /// secondary links (frn -> [(parent, name hash)]).
    /// Danh sách để đối chiếu: mục chính của mọi bản ghi sống, và các liên kết
    /// phụ (frn -> [(cha, băm tên)]).
    pub fn ds_so_khop(&self) -> (Vec<MucSo>, HashMap<u64, Vec<(u64, u64)>>) {
        let mut v = Vec::with_capacity(self.so_bg_song as usize);
        let mut phu = HashMap::new();
        for idx in 0..self.seq.len() as u32 {
            if !self.song(idx) {
                continue;
            }
            let frn = ((self.seq[idx as usize] as u64) << 48) | idx as u64;
            let e = self.dau[idx as usize];
            v.push(MucSo { frn, cha: self.m_cha[e as usize] as u64, bam_ten: bam(self.ten_muc(e)), tm: self.la_tm(idx) });
            if let Some(p) = self.phu.get(&idx) {
                phu.insert(frn, p.iter().map(|&e| (self.m_cha[e as usize] as u64, bam(self.ten_muc(e)))).collect());
            }
        }
        (v, phu)
    }

    /// Link set (parent, name hash) of record `idx` if it is live with the right sequence `seq`.
    /// Tập liên kết (cha, băm tên) của bản ghi `idx` nếu đang sống đúng lần dùng `seq`.
    pub fn tap_lien_ket(&self, idx: u32, seq: u16) -> Vec<(u64, u64)> {
        if !self.song_dung(idx, seq) {
            return Vec::new();
        }
        self.muc_cua(idx).into_iter().map(|e| (self.m_cha[e as usize] as u64, bam(self.ten_muc(e)))).collect()
    }

    /// Number of entries whose path is broken (parent not in the index). Used for reporting.
    /// Số mục mà đường dẫn bị đứt (cha không có trong chỉ mục). Dùng để báo cáo.
    pub fn dem_mo_coi(&self) -> u64 {
        let mut n = 0u64;
        for e in 0..self.m_bg.len() as u32 {
            if self.m_bg[e as usize] == KHONG {
                continue;
            }
            let p = self.m_cha[e as usize];
            if p != GOC && !self.la_tm(p) {
                n += 1;
            }
        }
        n
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    fn bang_mau() -> Bang {
        let mut b = Bang::moi("C:");
        b.dat_mot_lien_ket(30, 1, GOC, "Tài liệu".as_bytes(), true);
        b.dat_mot_lien_ket(31, 1, 30, "Báo cáo quý.docx".as_bytes(), false);
        b.dat_mot_lien_ket(32, 2, 30, b"bao cao nam.xlsx", false);
        b.dat_mot_lien_ket(33, 1, GOC, b"Windows", true);
        b
    }

    #[test]
    fn duong_dan_va_tim() {
        let b = bang_mau();
        assert_eq!(b.so_muc_song, 4);
        assert_eq!(b.duong_dan(b.dau[31]).unwrap(), "C:\\Tài liệu\\Báo cáo quý.docx");
        let (tong, ds) = b.tim("bao CAO", 10);
        assert_eq!(tong, 2);
        assert_eq!(ds.len(), 2);
        assert!(ds.iter().all(|(_, tm)| !tm));
        let (tong, ds) = b.tim("tai lieu", 10);
        assert_eq!((tong, ds), (1, vec![("C:\\Tài liệu".to_string(), true)]));
        assert_eq!(b.tim("   ", 10).0, 0);
        assert_eq!(b.tim("khongco", 10).0, 0);
    }

    #[test]
    fn tim_trong_thu_muc_va_con() {
        let mut b = bang_mau();
        b.dat_mot_lien_ket(34, 1, 30, "Con".as_bytes(), true);
        b.dat_mot_lien_ket(35, 1, 34, "bao cao sau.pdf".as_bytes(), false);
        b.dat_mot_lien_ket(36, 1, 33, "bao cao he thong.log".as_bytes(), false);
        // Same directory name (different case) in another branch: not mixed up.
        // Tên thư mục trùng (khác hoa thường) ở nhánh khác: không lẫn.
        b.dat_mot_lien_ket(37, 1, 33, "tài LIỆU".as_bytes(), true);
        b.dat_mot_lien_ket(38, 1, 37, b"bao cao gia.txt", false);
        // Hard link: one of the two links lies under "Tài liệu".
        // Liên kết cứng: một trong hai liên kết nằm dưới "Tài liệu".
        let ds: [(u32, &[u8]); 2] = [(34, b"bao cao chung.txt"), (33, b"bao cao chung.txt")];
        b.dat_lien_ket(39, 1, false, &ds);

        assert_eq!(b.tm_theo_duong("C:"), Some(GOC));
        assert_eq!(b.tm_theo_duong(r"c:\"), Some(GOC));
        assert_eq!(b.tm_theo_duong(r"C:\TÀI LIỆU"), Some(30));
        assert_eq!(b.tm_theo_duong(r"C:\tài liệu\con\"), Some(34));
        assert_eq!(b.tm_theo_duong("C:/Windows/Tài liệu"), Some(37));
        assert_eq!(b.tm_theo_duong(r"C:\Tài liệu\Báo cáo quý.docx"), None, "tệp không phải thư mục");
        assert_eq!(b.tm_theo_duong(r"C:\Không có"), None);
        assert_eq!(b.tm_theo_duong(r"D:\Tài liệu"), None, "ổ khác");
        assert_eq!(b.tm_theo_duong(r"C:\Windows\..\Tài liệu"), None);
        assert_eq!(b.tm_theo_duong("C:x"), None);

        let (tong, mut ds) = b.tim_trong("bao cao", 100, 30);
        ds.sort();
        assert_eq!(tong, 4, "{ds:?}");
        assert_eq!(
            ds.iter().map(|d| d.0.as_str()).collect::<Vec<_>>(),
            [r"C:\Tài liệu\Báo cáo quý.docx", r"C:\Tài liệu\Con\bao cao chung.txt", r"C:\Tài liệu\Con\bao cao sau.pdf", r"C:\Tài liệu\bao cao nam.xlsx"]
        );
        let (tong, ds) = b.tim_trong("bao cao", 100, 37);
        assert_eq!((tong, ds), (1, vec![(r"C:\Windows\tài LIỆU\bao cao gia.txt".to_string(), false)]));
        // Drive root: same as searching the whole drive.
        // Gốc ổ: như tìm cả ổ.
        assert_eq!(b.tim_trong("bao cao", 100, GOC).0, b.tim("bao cao", 100).0);
        // The limit still keeps the total correct.
        // Giới hạn vẫn giữ tổng đúng.
        let (tong, ds) = b.tim_trong("bao", 1, 30);
        assert_eq!((tong, ds.len()), (4, 1));
    }

    #[test]
    fn doi_ten_va_bo() {
        let mut b = bang_mau();
        assert!(b.dat_mot_lien_ket(31, 1, 33, b"moi.txt", false));
        assert_eq!(b.duong_dan(b.dau[31]).unwrap(), "C:\\Windows\\moi.txt");
        assert_eq!(b.tim("quy", 10).0, 0, "tên cũ không còn khớp");
        assert!(!b.dat_mot_lien_ket(31, 1, 33, b"moi.txt", false), "đặt lại y hệt thì không đổi");
        b.bo_ban_ghi(31);
        assert_eq!(b.tim("moi", 10).0, 0);
        assert_eq!(b.so_muc_song, 3);
        assert_eq!(b.so_bg_song, 3);
        // parent directory removed: the child becomes an orphan, not returned
        // thư mục cha bị bỏ: con thành mồ côi, không trả về
        b.bo_ban_ghi(30);
        assert_eq!(b.tim("nam", 10), (1, vec![]));
        assert_eq!(b.dem_mo_coi(), 1);
    }

    #[test]
    fn lien_ket_cung() {
        let mut b = bang_mau();
        let ds: [(u32, &[u8]); 2] = [(30, b"chung.dll"), (33, b"chung.dll")];
        b.dat_lien_ket(40, 3, false, &ds);
        assert!(b.nhieu_lien_ket(40));
        let (tong, mut ds) = b.tim("chung", 10);
        ds.sort();
        assert_eq!(tong, 2);
        assert_eq!(ds[0].0, "C:\\Tài liệu\\chung.dll");
        assert_eq!(ds[1].0, "C:\\Windows\\chung.dll");
        b.dat_mot_lien_ket(40, 3, 33, b"chung.dll", false);
        assert!(!b.nhieu_lien_ket(40));
        assert_eq!(b.tim("chung", 10).0, 1);
    }

    #[test]
    fn gon_giu_nguyen_ket_qua() {
        let mut b = bang_mau();
        for i in 0..200u32 {
            b.dat_mot_lien_ket(100 + i, 1, 30, format!("tep {i}.txt").as_bytes(), false);
        }
        for i in 0..150u32 {
            b.bo_ban_ghi(100 + i);
        }
        b.dat_mot_lien_ket(31, 1, 33, b"doi.txt", false);
        let truoc = b.tim("tep", 1000);
        let truoc2 = b.tim("doi", 10);
        b.gon();
        assert_eq!(b.byte_chet, 0);
        assert_eq!(b.so_muc_song as usize, b.m_bg.len());
        assert_eq!(b.tim("tep", 1000).0, truoc.0);
        assert_eq!(b.tim("doi", 10), truoc2);
        assert!(b.vt_gap.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn ten_thuong_dung_chung_khoi_gap() {
        let mut b = Bang::moi("C:");
        b.dat_mot_lien_ket(30, 1, GOC, b"thu muc", true);
        b.dat_mot_lien_ket(31, 1, 30, b"Hoa.TXT", false);
        b.dat_mot_lien_ket(32, 1, 30, "dấu.txt".as_bytes(), false);
        assert_eq!(b.ten, ["Hoa.TXT\0", "dấu.txt\0"].concat().as_bytes(), "chỉ tên khác tên gập mới lưu riêng");
        assert_eq!(b.duong_dan(b.dau[31]).unwrap(), "C:\\thu muc\\Hoa.TXT");
        assert_eq!(b.duong_dan(b.dau[32]).unwrap(), "C:\\thu muc\\dấu.txt");
        // reload: dung_gap then chia_se_ten gives the same result
        // nạp lại: dung_gap rồi chia_se_ten cho cùng kết quả
        let mut c = b.clone();
        let ten: Vec<u8> = (0..c.m_bg.len() as u32).flat_map(|e| c.ten_muc(e).iter().copied().chain([0u8])).collect();
        c.vt_ten = {
            let mut v = Vec::new();
            let mut o = 0u32;
            for e in 0..c.m_bg.len() as u32 {
                v.push(o);
                o += c.ten_muc(e).len() as u32 + 1;
            }
            v
        };
        c.ten = ten;
        c.gap.clear();
        c.vt_gap.clear();
        c.dung_gap();
        c.chia_se_ten();
        assert_eq!(c.ten, b.ten);
        assert_eq!(c.vt_ten, b.vt_ten);
        // remove and compact still correct
        // bỏ và dọn vẫn đúng
        b.bo_ban_ghi(31);
        b.gon();
        assert_eq!(b.tim("txt", 10).1, vec![("C:\\thu muc\\dấu.txt".to_string(), false)]);
    }

    #[test]
    fn bo_ca_cay_extend_sau_khi_lap() {
        // as after building from the MFT: $Extend\$Deleted (40) was already dropped by the parsing threads,
        // its children and grandchildren remain in the table as orphans
        // như sau khi lập từ MFT: $Extend\$Deleted (40) đã bị luồng phân tích bỏ,
        // con và cháu của nó còn trong bảng thành mồ côi
        let mut b = bang_mau();
        b.dat_mot_lien_ket(60, 1, 40, b"0000000000abcd", false);
        b.dat_mot_lien_ket(41, 2, 40, b"thu muc an", true);
        b.dat_mot_lien_ket(62, 1, 41, b"chau.bin", false);
        // the grandchild appears before its parent in record order
        // cháu xuất hiện trước cha trong thứ tự bản ghi
        b.dat_mot_lien_ket(25, 1, 63, b"chat.bin", false);
        b.dat_mot_lien_ket(63, 1, 41, b"sau hon", true);
        assert_eq!(b.dem_mo_coi(), 2);
        let truoc = b.so_bg_song;
        let bo = b.bo_cay_extend(&[(40, 3)]);
        assert_eq!(bo, 5);
        assert_eq!(b.so_bg_song, truoc - 5);
        assert_eq!(b.dem_mo_coi(), 0);
        assert!(b.trong_extend(40) && b.trong_extend(41) && b.trong_extend(63));
        assert!(!b.nhan(70, 63) && b.nhan(70, 30) && !b.nhan(70, EXTEND));
        assert_eq!(b.tim("bin", 10).0, 0);
        assert_eq!(b.tim("bao cao", 10).0, 2, "mục thường còn nguyên");
    }

    #[test]
    fn tim_dong_nho_giong_cach_gom_het() {
        // medium-sized table with dead entries and renames, compared with the old approach (collect all then pick)
        // bảng lớn vừa, có mục chết và đổi tên, so với cách cũ (gom hết rồi chọn)
        let mut b = bang_mau();
        for i in 0..3000u32 {
            let t = format!("{}tep_{}{}.txt", if i % 3 == 0 { "A" } else { "" }, i % 97, if i % 5 == 0 { "_e" } else { "" });
            b.dat_mot_lien_ket(100 + i, 1, if i % 4 == 0 { 30 } else { 33 }, t.as_bytes(), i % 11 == 0);
        }
        for i in (0..3000u32).step_by(7) {
            b.bo_ban_ghi(100 + i);
        }
        for i in (1..3000u32).step_by(13) {
            b.dat_mot_lien_ket(100 + i, 1, 30, format!("doi_{i}.e").as_bytes(), false);
        }
        for q in ["e", "tep", "a e", "1", "doi", "txt t", "zz"] {
            for gh in [1usize, 5, 100, 10_000] {
                let tu = tach_tu(q);
                let mut v = b.quet(&tu);
                let tong = v.len() as u64;
                let lay = (gh + gh / 8 + 8).min(v.len());
                if v.len() > lay && lay > 0 {
                    v.select_nth_unstable(lay - 1);
                    v.truncate(lay);
                }
                v.sort_unstable();
                let cu: Vec<(String, bool)> = v.into_iter().filter_map(|(k, e)| b.duong_dan(e).map(|d| (d, k >> 32 == 0))).take(gh).collect();
                assert_eq!(b.tim(q, gh), (tong, cu), "{q} {gh}");
            }
        }
        // exponential search: every position is found, unknown positions are not
        // dò mũ: mọi vị trí đều tìm được, vị trí lạ thì không
        let vt: Vec<u32> = (0..1000u32).map(|i| i * 3 + 1).collect();
        for tu in [0usize, 1, 17, 500, 999] {
            for (i, &x) in vt.iter().enumerate().skip(tu) {
                assert_eq!(tim_tu(&vt, tu, x), Some(i));
            }
            assert_eq!(tim_tu(&vt, tu, 0), None);
            assert_eq!(tim_tu(&vt, tu, 2), None);
        }
        assert_eq!(tim_tu(&vt, 1000, 1), None);
    }

    #[test]
    fn bo_he_thong() {
        assert!(!nhan_ban_ghi(5, 5));
        assert!(!nhan_ban_ghi(40, EXTEND));
        assert!(nhan_ban_ghi(40, GOC));
    }

    #[test]
    fn utf16_le() {
        let t = [0x0042u16, 0xD800, 0x0061];
        assert_eq!(utf16_sang_utf8(&t), "B\u{FFFD}a".as_bytes());
    }
}
