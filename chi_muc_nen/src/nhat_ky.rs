//! USN change journal read with elevated rights (FSCTL_READ_USN_JOURNAL): each record
//! has the file ID, the parent directory ID, the reason and the file NAME, so it is applied directly to the table
//! without re-listing directories.
//! Nhật ký thay đổi USN đọc bằng quyền cao (FSCTL_READ_USN_JOURNAL): mỗi bản
//! ghi có mã tệp, mã thư mục cha, lý do và TÊN tệp, nên áp thẳng vào bảng mà
//! không phải liệt kê lại thư mục.
//!
//! Apply rules (in journal order; later records are always newer):
//! - Has FILE_DELETE: remove the record if the sequence (seq) matches; ignore on sequence mismatch.
//! - Files with several hard links (or with HARD_LINK_CHANGE): the journal gives only one
//!   name, so mark the record to be re-read from the MFT (FSCTL_GET_NTFS_FILE_RECORD)
//!   at the end of each batch.
//! - Only RENAME_OLD_NAME (no NEW_NAME yet): the old name, wait for the new-name record.
//! - Everything else (create, rename to new, data change...): set the record to exactly one link
//!   (parent, name) as in the record. Applying repeatedly gives the same result, so catching
//!   up from before the MFT read is safe.
//! Quy tắc áp (theo thứ tự trong nhật ký; bản ghi sau luôn mới hơn):
//! - Có FILE_DELETE: bỏ bản ghi nếu đúng lần dùng (seq); lệch lần dùng thì bỏ qua.
//! - Tệp nhiều liên kết cứng (hoặc có HARD_LINK_CHANGE): nhật ký chỉ cho một
//!   tên, nên đánh dấu để đọc lại đúng bản ghi MFT (FSCTL_GET_NTFS_FILE_RECORD)
//!   khi xong mỗi lô.
//! - Chỉ có RENAME_OLD_NAME (chưa có NEW_NAME): tên cũ, chờ bản ghi tên mới.
//! - Còn lại (tạo, đổi tên mới, đổi dữ liệu...): đặt bản ghi đúng một liên kết
//!   (cha, tên) như trong bản ghi. Áp nhiều lần cũng ra cùng kết quả, nên bắt
//!   kịp từ trước lúc đọc MFT là an toàn.

use std::collections::HashSet;

use crate::bang::{utf16_sang_utf8, Bang, IDX, SO_HE_THONG};
use crate::ntfs::{al_fn_ngoai, parse_hdr, parse_record_fsctl, DangUsa, RecInfo, NS_DOS, NS_POSIX, NS_WIN32, NS_WIN32_DOS};
use crate::win::*;

pub const LD_TAO: u32 = 0x0000_0100;
pub const LD_XOA: u32 = 0x0000_0200;
pub const LD_TEN_CU: u32 = 0x0000_1000;
pub const LD_TEN_MOI: u32 = 0x0000_2000;
pub const LD_LIEN_KET: u32 = 0x0001_0000;
pub const LD_DONG: u32 = 0x8000_0000;
pub const TT_THU_MUC: u32 = 0x10;

/// Journal information of the drive (FSCTL_QUERY_USN_JOURNAL).
/// Thông tin nhật ký của ổ (FSCTL_QUERY_USN_JOURNAL).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Jd {
    pub id: u64,
    pub first: i64,
    pub next: i64,
    pub lowest: i64,
    pub max_size: u64,
}

pub fn hoi(h: &H) -> Result<Jd, u32> {
    let mut o = [0u8; 80];
    let n = ioctl(h, FSCTL_QUERY_USN_JOURNAL, &[], &mut o)?;
    if n < 56 {
        return Err(0xFFFF);
    }
    Ok(Jd { id: u64a(&o, 0), first: u64a(&o, 8) as i64, next: u64a(&o, 16) as i64, lowest: u64a(&o, 24) as i64, max_size: u64a(&o, 40) })
}

/// One parsed journal record.
/// Một bản ghi nhật ký đã tách.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BanGhiUsn {
    pub frn: u64,
    pub cha: u64,
    pub usn: i64,
    pub ly_do: u32,
    pub thuoc_tinh: u32,
    pub ten: Vec<u16>,
}

/// Parse a buffer returned by READ_USN_JOURNAL / ENUM_USN_DATA: the first 8 bytes are the
/// next position, followed by V2/V3 records. Corrupt data stops parsing, without panicking.
/// Tách một vùng trả về của READ_USN_JOURNAL / ENUM_USN_DATA: 8 byte đầu là
/// vị trí kế, sau đó là các bản ghi V2/V3. Dữ liệu hỏng thì dừng, không hoảng.
pub fn tach_lo(buf: &[u8]) -> (i64, Vec<BanGhiUsn>) {
    if buf.len() < 8 {
        return (0, Vec::new());
    }
    let ke = i64::from_le_bytes(buf[0..8].try_into().unwrap());
    let mut ra = Vec::new();
    let mut o = 8usize;
    while o + 8 <= buf.len() {
        let dai = u32a(buf, o) as usize;
        if dai < 8 || o + dai > buf.len() {
            break;
        }
        let r = &buf[o..o + dai];
        o += (dai + 7) & !7;
        let (frn, cha, usn, ly_do, tt, nl, no) = match u16a(r, 4) {
            2 if dai >= 60 => (u64a(r, 8), u64a(r, 16), u64a(r, 24) as i64, u32a(r, 40), u32a(r, 52), u16a(r, 56) as usize, u16a(r, 58) as usize),
            3 if dai >= 76 => (u64a(r, 8), u64a(r, 24), u64a(r, 40) as i64, u32a(r, 56), u32a(r, 68), u16a(r, 72) as usize, u16a(r, 74) as usize),
            _ => continue,
        };
        if no + nl > dai || nl % 2 != 0 {
            continue;
        }
        let ten = (0..nl / 2).map(|i| u16a(r, no + i * 2)).collect();
        ra.push(BanGhiUsn { frn, cha, usn, ly_do, thuoc_tinh: tt, ten });
    }
    (ke, ra)
}

/// One journal read from `tu` (READ_USN_JOURNAL_DATA_V0, no waiting).
/// Một lần đọc nhật ký từ `tu` (READ_USN_JOURNAL_DATA_V0, không chờ).
pub fn doc_lo(h: &H, ma: u64, tu: i64, dem: &mut [u8]) -> Result<(i64, Vec<BanGhiUsn>, usize), u32> {
    let mut vao = [0u8; 40];
    vao[0..8].copy_from_slice(&tu.to_le_bytes());
    vao[8..12].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
    vao[32..40].copy_from_slice(&ma.to_le_bytes());
    let n = ioctl(h, FSCTL_READ_USN_JOURNAL, &vao, dem)?;
    if n < 8 {
        return Ok((tu, Vec::new(), n));
    }
    let (ke, ds) = tach_lo(&dem[..n]);
    Ok((ke, ds, n))
}

/// State collected within one apply batch.
/// Trạng thái gom trong một lô áp.
#[derive(Default, Debug)]
pub struct ApDung {
    /// Records to re-read from the MFT (several hard links).
    /// Bản ghi cần đọc lại từ MFT (nhiều liên kết cứng).
    pub can_lam_moi: HashSet<u32>,
    pub so_ban_ghi: u64,
    pub so_doi: u64,
    pub so_bo_qua: u64,
}

/// Apply one journal record to the table (pure, testable).
/// Áp một bản ghi nhật ký vào bảng (thuần, kiểm thử được).
pub fn ap_dung(b: &mut Bang, r: &BanGhiUsn, a: &mut ApDung) {
    a.so_ban_ghi += 1;
    let idx64 = r.frn & IDX;
    if idx64 >= crate::bang::TRAN_BAN_GHI as u64 {
        a.so_bo_qua += 1;
        return;
    }
    let idx = idx64 as u32;
    let seq = (r.frn >> 48) as u16;
    let cha = (r.cha & IDX).min(u32::MAX as u64 - 1) as u32;
    if idx < SO_HE_THONG {
        a.so_bo_qua += 1;
        return;
    }
    if r.ly_do & LD_XOA != 0 {
        if b.song_dung(idx, seq) {
            b.bo_ban_ghi(idx);
            a.so_doi += 1;
        }
        b.bo_khoi_extend(idx, seq);
        a.can_lam_moi.remove(&idx);
        return;
    }
    let tm = r.thuoc_tinh & TT_THU_MUC != 0;
    let chi_ten_cu = r.ly_do & LD_TEN_CU != 0 && r.ly_do & LD_TEN_MOI == 0;
    if tm && !chi_ten_cu {
        // keep the $Extend tree correct (directories created or moved into / out of the tree)
        // giữ cây $Extend đúng (thư mục tạo hay chuyển vào / ra khỏi cây)
        b.ghi_nhan_thu_muc(idx, seq, cha);
    }
    if r.ly_do & LD_LIEN_KET != 0 || (b.song_dung(idx, seq) && b.nhieu_lien_ket(idx)) {
        if !b.song_dung(idx, seq) && !chi_ten_cu && b.nhan(idx, cha) {
            let t = utf16_sang_utf8(&r.ten);
            b.dat_mot_lien_ket(idx, seq, cha, &t, tm);
            a.so_doi += 1;
        }
        a.can_lam_moi.insert(idx);
        return;
    }
    if chi_ten_cu {
        return;
    }
    if !b.nhan(idx, cha) {
        if b.song_dung(idx, seq) {
            b.bo_ban_ghi(idx);
            a.so_doi += 1;
        }
        return;
    }
    let t = utf16_sang_utf8(&r.ten);
    if b.dat_mot_lien_ket(idx, seq, cha, &t, tm) {
        a.so_doi += 1;
    }
}

/// Source of MFT records for re-reading one file (real: FSCTL_GET_NTFS_FILE_RECORD).
/// Nguồn bản ghi MFT để đọc lại một tệp (thật: FSCTL_GET_NTFS_FILE_RECORD).
pub trait NguonBanGhi {
    /// The record with exactly number `idx` as FSCTL_GET_NTFS_FILE_RECORD returns it (the
    /// cached copy, usually with the USN markers already removed); `Ok(None)` if the record is no
    /// longer in use. Errors: a Windows code, or `LOI_NGAN` when the result is too short.
    /// Bản ghi của đúng số `idx` như FSCTL_GET_NTFS_FILE_RECORD trả (bản
    /// trong bộ nhớ đệm, thường đã bỏ dấu USN); `Ok(None)` nếu bản ghi không
    /// còn dùng. Lỗi: mã Windows, hoặc `LOI_NGAN` khi kết quả quá ngắn.
    fn doc(&mut self, idx: u64) -> Result<Option<Vec<u8>>, u32>;
    /// Non-resident data (clusters per data runs, truncated to `dai` bytes), used
    /// for a non-resident $ATTRIBUTE_LIST. Default: not supported.
    /// Dữ liệu không thường trú (cụm theo data runs, cắt còn `dai` byte), dùng
    /// cho $ATTRIBUTE_LIST không thường trú. Mặc định: không hỗ trợ.
    fn doc_vung(&mut self, _runs: &[(Option<u64>, u64)], _dai: u64) -> Result<Vec<u8>, u32> {
        Err(LOI_KHONG_HO_TRO)
    }
}

/// Private error code (outside the range of common Windows codes).
/// Mã lỗi riêng (ngoài dải mã Windows thường gặp).
pub const LOI_NGAN: u32 = 0xFFFE;
pub const LOI_KHONG_HO_TRO: u32 = 0xFFFD;

/// Read an MFT record via FSCTL_GET_NTFS_FILE_RECORD (needs drive read access).
/// Đọc bản ghi MFT bằng FSCTL_GET_NTFS_FILE_RECORD (cần quyền đọc ổ).
pub struct NguonFsctl<'a> {
    pub h: &'a H,
    dem: Dem,
    cum: u64,
}

impl<'a> NguonFsctl<'a> {
    pub fn moi(h: &'a H) -> NguonFsctl<'a> {
        NguonFsctl { h, dem: Dem::moi(16 + 8192), cum: 0 }
    }
}

impl NguonBanGhi for NguonFsctl<'_> {
    fn doc(&mut self, idx: u64) -> Result<Option<Vec<u8>>, u32> {
        let vao = idx.to_le_bytes();
        let n = ioctl(self.h, FSCTL_GET_NTFS_FILE_RECORD, &vao, self.dem.b())?;
        let b = self.dem.b();
        if n < 12 {
            return Err(LOI_NGAN);
        }
        // Record not in use: Windows returns the nearest in-use record below it.
        // Bản ghi không dùng: Windows trả bản ghi đang dùng gần nhất phía dưới.
        if u64a(b, 0) & IDX != idx {
            return Ok(None);
        }
        let l = (u32a(b, 8) as usize).min(n - 12);
        Ok(Some(b[12..12 + l].to_vec()))
    }

    fn doc_vung(&mut self, runs: &[(Option<u64>, u64)], dai: u64) -> Result<Vec<u8>, u32> {
        if self.cum == 0 {
            // NTFS_VOLUME_DATA_BUFFER: BytesPerCluster at byte 44
            // NTFS_VOLUME_DATA_BUFFER: BytesPerCluster ở byte 44
            let mut o = [0u8; 128];
            let n = ioctl(self.h, FSCTL_GET_NTFS_VOLUME_DATA, &[], &mut o)?;
            if n < 48 {
                return Err(LOI_NGAN);
            }
            self.cum = u32a(&o, 44) as u64;
        }
        if dai > 16 << 20 || self.cum == 0 {
            return Err(LOI_KHONG_HO_TRO);
        }
        let mut v = Vec::with_capacity(dai as usize);
        for &(lcn, so) in runs {
            if v.len() as u64 >= dai {
                break;
            }
            let can = (so * self.cum).min(dai - v.len() as u64) as usize;
            match lcn {
                Some(l) => v.extend(doc_tai(self.h, l * self.cum, can)?),
                None => v.resize(v.len() + can, 0),
            }
        }
        v.truncate(dai as usize);
        Ok(v)
    }
}

fn hang(ns: u8) -> u8 {
    match ns {
        NS_WIN32_DOS | NS_WIN32 => 0,
        NS_POSIX => 1,
        _ => 2,
    }
}

/// Why a record could not be re-read.
/// Vì sao không đọc lại được một bản ghi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoiDoc {
    /// FSCTL_GET_NTFS_FILE_RECORD failed, with the Windows code.
    /// FSCTL_GET_NTFS_FILE_RECORD lỗi, kèm mã Windows.
    Fsctl(u32),
    /// The result is not a FILE record.
    /// Kết quả không phải bản ghi FILE.
    KhongPhaiFile,
    /// USA array outside the record, or raw form whose fixup does not match.
    /// Mảng USA ngoài phạm vi bản ghi, hoặc dạng thô mà fixup không khớp.
    Usa,
    /// Could not read an extension record or a non-resident $ATTRIBUTE_LIST
    /// (the record in the table is kept as is, no incomplete link set is stored).
    /// Không đọc được bản ghi phụ hoặc $ATTRIBUTE_LIST không thường trú
    /// (giữ nguyên bản ghi trong bảng, không đặt tập liên kết thiếu).
    BanGhiPhu(u32),
}

/// Result of re-reading one record.
/// Kết quả đọc lại một bản ghi.
#[derive(Debug, PartialEq, Eq)]
pub enum LamMoi {
    DaDat,
    DaBo,
    KhongDoc(LoiDoc),
}

/// Statistics of record re-reads (no names). "usa_cu" is the number of cached
/// records with a stale USA: the old way rejected them (the main cause of high
/// lam_moi_khong_doc), the new way accepts them since they are the newest data.
/// Thống kê các lần đọc lại bản ghi (không có tên). Số "usa_cu" là số bản ghi
/// trong bộ nhớ đệm có USA cũ: cách cũ từ chối chúng (nguyên nhân chính của
/// lam_moi_khong_doc cao), cách mới nhận vì đó là dữ liệu mới nhất.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ThongKeLamMoi {
    pub dat: u64,
    pub bo: u64,
    pub loi_fsctl: std::collections::BTreeMap<u32, u64>,
    pub loi_khong_phai_file: u64,
    pub loi_usa: u64,
    pub loi_ban_ghi_phu: u64,
    pub dang_tho: u64,
    pub dang_khop: u64,
    pub usa_cu: u64,
    pub ds_khong_thuong_tru: u64,
}

impl ThongKeLamMoi {
    pub fn khong_doc(&self) -> u64 {
        self.loi_fsctl.values().sum::<u64>() + self.loi_khong_phai_file + self.loi_usa + self.loi_ban_ghi_phu
    }

    pub fn tong(&self) -> u64 {
        self.dat + self.bo + self.khong_doc()
    }

    pub fn ghi(&mut self, k: &LamMoi) {
        match k {
            LamMoi::DaDat => self.dat += 1,
            LamMoi::DaBo => self.bo += 1,
            LamMoi::KhongDoc(LoiDoc::Fsctl(e)) => *self.loi_fsctl.entry(*e).or_default() += 1,
            LamMoi::KhongDoc(LoiDoc::KhongPhaiFile) => self.loi_khong_phai_file += 1,
            LamMoi::KhongDoc(LoiDoc::Usa) => self.loi_usa += 1,
            LamMoi::KhongDoc(LoiDoc::BanGhiPhu(_)) => self.loi_ban_ghi_phu += 1,
        }
    }

    pub fn cong(&mut self, o: &ThongKeLamMoi) {
        self.dat += o.dat;
        self.bo += o.bo;
        for (k, v) in &o.loi_fsctl {
            *self.loi_fsctl.entry(*k).or_default() += v;
        }
        self.loi_khong_phai_file += o.loi_khong_phai_file;
        self.loi_usa += o.loi_usa;
        self.loi_ban_ghi_phu += o.loi_ban_ghi_phu;
        self.dang_tho += o.dang_tho;
        self.dang_khop += o.dang_khop;
        self.usa_cu += o.usa_cu;
        self.ds_khong_thuong_tru += o.ds_khong_thuong_tru;
    }

    /// "key=value" on one line.
    /// "khoá=giá trị" trên một dòng.
    pub fn van_ban(&self) -> String {
        let ma: Vec<String> = self.loi_fsctl.iter().map(|(k, v)| format!("{k}:{v}")).collect();
        format!(
            "lam_moi={} lam_moi_dat={} lam_moi_bo={} lam_moi_khong_doc={} (loi_fsctl_ma={} khong_phai_file={} usa_hong={} ban_ghi_phu={}) dang_usa_tho={} dang_usa_khop={} dang_usa_cu_nay_nhan={} ds_thuoc_tinh_khong_thuong_tru={}",
            self.tong(),
            self.dat,
            self.bo,
            self.khong_doc(),
            if ma.is_empty() { "-".to_string() } else { ma.join(",") },
            self.loi_khong_phai_file,
            self.loi_usa,
            self.loi_ban_ghi_phu,
            self.dang_tho,
            self.dang_khop,
            self.usa_cu,
            self.ds_khong_thuong_tru
        )
    }
}

/// Read one record via `nguon` and parse it; record the USA form in `tk`.
/// Đọc một bản ghi bằng `nguon` và phân tích; ghi dạng USA vào `tk`.
fn doc_phan_tich(nguon: &mut dyn NguonBanGhi, idx: u64, tk: &mut ThongKeLamMoi) -> Result<Option<RecInfo>, LoiDoc> {
    let mut rec = match nguon.doc(idx) {
        Ok(Some(r)) => r,
        Ok(None) => return Ok(None),
        Err(e) => return Err(LoiDoc::Fsctl(e)),
    };
    let (info, dang) = parse_record_fsctl(&mut rec, idx);
    match dang {
        Some(DangUsa::Tho) => tk.dang_tho += 1,
        Some(DangUsa::DaApKhop) => tk.dang_khop += 1,
        Some(DangUsa::DaApUsaCu) => tk.usa_cu += 1,
        None => {}
    }
    if !info.ok {
        return Err(if parse_hdr(&rec).is_none() { LoiDoc::KhongPhaiFile } else { LoiDoc::Usa });
    }
    Ok(Some(info))
}

/// Current link set of the record according to the MFT (the cached copy).
/// Tập liên kết hiện tại của bản ghi theo MFT (bản trong bộ nhớ đệm).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LienKetMft {
    pub seq: u16,
    pub tm: bool,
    /// (parent, UTF-8 name), primary link first; empty if the record is excluded from the index.
    /// (cha, tên UTF-8), liên kết chính đầu; rỗng nếu bản ghi bị loại khỏi chỉ mục.
    pub ds: Vec<(u32, Vec<u8>)>,
}

/// Read record `idx` (and its extension records) and pick the links as when
/// building from the MFT. `Ok(None)`: the record is no longer in use (or is an extension record).
/// Đọc bản ghi `idx` (và bản ghi phụ của nó) rồi chọn các liên kết như lúc
/// lập từ MFT. `Ok(None)`: bản ghi không còn dùng (hoặc là bản ghi phụ).
pub fn doc_lien_ket(b: &Bang, idx: u32, nguon: &mut dyn NguonBanGhi, tk: &mut ThongKeLamMoi) -> Result<Option<LienKetMft>, LoiDoc> {
    let Some(info) = doc_phan_tich(nguon, idx as u64, tk)? else { return Ok(None) };
    if !info.in_use || info.base != 0 {
        return Ok(None);
    }
    let mut ten = info.names.clone();
    let frn_goc = ((info.seq as u64) << 48) | idx as u64;
    let mut phu = info.al_fn_records.clone();
    if let Some((runs, dai)) = &info.al_nonres {
        tk.ds_khong_thuong_tru += 1;
        let v = nguon.doc_vung(runs, *dai).map_err(LoiDoc::BanGhiPhu)?;
        phu = al_fn_ngoai(&v, idx as u64);
    } else if info.attr_list_nonres {
        return Err(LoiDoc::BanGhiPhu(LOI_KHONG_HO_TRO));
    }
    for p in phu {
        match doc_phan_tich(nguon, p & IDX, tk) {
            Ok(Some(i2)) => {
                if i2.in_use && i2.base == frn_goc {
                    ten.extend(i2.names.into_iter().filter(|n| n.ns != NS_DOS));
                }
            }
            Ok(None) => {}
            Err(LoiDoc::Fsctl(e)) => return Err(LoiDoc::BanGhiPhu(e)),
            Err(_) => return Err(LoiDoc::BanGhiPhu(LOI_NGAN)),
        }
    }
    let co_khac_dos = ten.iter().any(|n| n.ns != NS_DOS);
    let mut chon: Vec<(u8, u32, Vec<u8>)> = ten
        .iter()
        .filter(|n| !(co_khac_dos && n.ns == NS_DOS))
        .map(|n| (hang(n.ns), (n.parent & IDX).min(u32::MAX as u64 - 1) as u32, utf16_sang_utf8(&n.name)))
        .collect();
    chon.sort_by_key(|c| c.0);
    let mut ds: Vec<(u32, Vec<u8>)> = Vec::new();
    for (_, c, t) in chon {
        if ds.is_empty() && !b.nhan(idx, c) {
            break;
        }
        if !ds.iter().any(|(c2, t2)| *c2 == c && *t2 == t) {
            ds.push((c, t));
        }
    }
    Ok(Some(LienKetMft { seq: info.seq, tm: info.dir, ds }))
}

/// Re-read record `idx` from the MFT and set all of its links. On error the table
/// is left unchanged. The result is added into `tk`.
/// Đọc lại bản ghi `idx` từ MFT và đặt đủ mọi liên kết của nó. Lỗi thì giữ
/// nguyên bảng. Kết quả được cộng vào `tk`.
pub fn lam_moi(b: &mut Bang, idx: u32, nguon: &mut dyn NguonBanGhi, tk: &mut ThongKeLamMoi) -> LamMoi {
    let kq = match doc_lien_ket(b, idx, nguon, tk) {
        Err(e) => LamMoi::KhongDoc(e),
        Ok(None) => {
            b.bo_ban_ghi(idx);
            LamMoi::DaBo
        }
        Ok(Some(lk)) => {
            if lk.tm && !lk.ds.is_empty() {
                b.ghi_nhan_thu_muc(idx, lk.seq, lk.ds[0].0);
            }
            let r: Vec<(u32, &[u8])> = lk.ds.iter().map(|(c, t)| (*c, t.as_slice())).collect();
            b.dat_lien_ket(idx, lk.seq, lk.tm, &r);
            if r.is_empty() {
                LamMoi::DaBo
            } else {
                LamMoi::DaDat
            }
        }
    };
    tk.ghi(&kq);
    kq
}

/// Statistics of one catch-up (no names).
/// Thống kê một lần bắt kịp (không có tên).
#[derive(Debug, Default, Clone)]
pub struct ThongKeBatKip {
    pub so_ban_ghi: u64,
    pub so_doi: u64,
    pub byte: u64,
    pub so_lan_goi: u64,
    pub lam_moi: ThongKeLamMoi,
}

/// Read the journal from `b.usn` to the end and apply it to the table. Errors return a Windows code (1181 =
/// the position has been purged from the journal: the MFT must be re-read).
/// Đọc nhật ký từ `b.usn` tới hết và áp vào bảng. Lỗi trả mã Windows (1181 =
/// vị trí đã bị xoá khỏi nhật ký: phải đọc lại MFT).
pub fn bat_kip(b: &mut Bang, h: &H, dem: &mut [u8], nguon: &mut dyn NguonBanGhi) -> Result<ThongKeBatKip, u32> {
    let mut tk = ThongKeBatKip::default();
    loop {
        let (ke, ds, n) = doc_lo(h, b.ma_nk, b.usn, dem)?;
        tk.so_lan_goi += 1;
        tk.byte += n as u64;
        let mut a = ApDung::default();
        for r in &ds {
            ap_dung(b, r, &mut a);
        }
        tk.so_ban_ghi += a.so_ban_ghi;
        tk.so_doi += a.so_doi;
        for idx in a.can_lam_moi {
            lam_moi(b, idx, nguon, &mut tk.lam_moi);
        }
        let xong = ds.is_empty() || ke <= b.usn;
        if ke > b.usn {
            b.usn = ke;
        }
        if xong {
            return Ok(tk);
        }
    }
}

/// File IDs of every journal record in [tu, end) (not applied). Used during
/// reconciliation: files changed while the ENUM snapshot was taken are not compared.
/// Mã tệp của mọi bản ghi nhật ký trong [tu, hết) (không áp). Dùng khi đối
/// chiếu: tệp đổi trong lúc chụp ENUM không đem ra so.
pub fn cham_toi(h: &H, ma: u64, tu: i64, dem: &mut [u8]) -> Result<(HashSet<u64>, i64), u32> {
    let mut s = HashSet::new();
    let mut usn = tu;
    loop {
        let (ke, ds, _) = doc_lo(h, ma, usn, dem)?;
        for r in &ds {
            s.insert(r.frn);
        }
        if ds.is_empty() || ke <= usn {
            return Ok((s, usn.max(ke)));
        }
        usn = ke;
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;
    use crate::bang::GOC;

    fn bg(idx: u64, seq: u16, cha: u64, ly_do: u32, tm: bool, ten: &str) -> BanGhiUsn {
        BanGhiUsn {
            frn: ((seq as u64) << 48) | idx,
            cha: (1u64 << 48) | cha,
            usn: 0,
            ly_do,
            thuoc_tinh: if tm { TT_THU_MUC } else { 0x20 },
            ten: ten.encode_utf16().collect(),
        }
    }

    fn ap(b: &mut Bang, ds: &[BanGhiUsn]) -> ApDung {
        let mut a = ApDung::default();
        for r in ds {
            ap_dung(b, r, &mut a);
        }
        a
    }

    #[test]
    fn tao_doi_ten_xoa() {
        let mut b = Bang::moi("C:");
        ap(&mut b, &[bg(100, 1, GOC as u64, LD_TAO, true, "Du an"), bg(100, 1, GOC as u64, LD_TAO | LD_DONG, true, "Du an")]);
        ap(&mut b, &[bg(101, 4, 100, LD_TAO, false, "ghi chú.txt"), bg(101, 4, 100, LD_TAO | 0x2 | LD_DONG, false, "ghi chú.txt")]);
        assert_eq!(b.tim("ghi chu", 5).1, vec![("C:\\Du an\\ghi chú.txt".to_string(), false)]);
        // rename + move: the old-name record (ignored) and then the new name
        // đổi tên + chuyển thư mục: bản ghi tên cũ (bị bỏ qua) rồi tên mới
        ap(
            &mut b,
            &[
                bg(101, 4, 100, LD_TEN_CU, false, "ghi chú.txt"),
                bg(101, 4, GOC as u64, LD_TEN_CU | LD_TEN_MOI, false, "ban moi.txt"),
                bg(101, 4, GOC as u64, LD_TEN_CU | LD_TEN_MOI | LD_DONG, false, "ban moi.txt"),
            ],
        );
        assert_eq!(b.tim("ghi chu", 5).0, 0);
        assert_eq!(b.tim("ban moi", 5).1, vec![("C:\\ban moi.txt".to_string(), false)]);
        // directory rename: child paths follow
        // đổi tên thư mục: đường dẫn con đổi theo
        ap(&mut b, &[bg(102, 1, 100, LD_TAO | LD_DONG, false, "con.txt"), bg(100, 1, GOC as u64, LD_TEN_CU | LD_TEN_MOI, true, "Du an 2")]);
        assert_eq!(b.tim("con.txt", 5).1[0].0, "C:\\Du an 2\\con.txt");
        // delete
        // xoá
        ap(&mut b, &[bg(101, 4, GOC as u64, LD_XOA | LD_DONG, false, "ban moi.txt")]);
        assert_eq!(b.tim("ban moi", 5).0, 0);
        assert_eq!(b.so_bg_song, 2);
    }

    #[test]
    fn xoa_lech_lan_dung_bi_bo_qua() {
        let mut b = Bang::moi("C:");
        ap(&mut b, &[bg(200, 7, GOC as u64, LD_TAO, false, "moi.txt")]);
        // a late delete record from an old sequence (seq 6): must not delete the new file
        // bản ghi xoá của lần dùng cũ (seq 6) tới muộn: không được xoá tệp mới
        ap(&mut b, &[bg(200, 6, GOC as u64, LD_XOA | LD_DONG, false, "cu.txt")]);
        assert!(b.song_dung(200, 7));
        // record number reused (seq 8): the old file is replaced
        // số bản ghi được dùng lại (seq 8): tệp cũ bị thay
        ap(&mut b, &[bg(200, 8, GOC as u64, LD_TAO, false, "khac.txt")]);
        assert_eq!(b.tim("moi", 5).0, 0);
        assert_eq!(b.tim("khac", 5).0, 1);
    }

    #[test]
    fn ap_lai_khong_doi_ket_qua() {
        // catching up from before the MFT read: old records applied over an already up-to-date table
        // bắt kịp từ trước lúc đọc MFT: các bản ghi cũ áp lên bảng đã mới
        let ds = vec![
            bg(300, 1, GOC as u64, LD_TAO, false, "a.txt"),
            bg(300, 1, GOC as u64, LD_TEN_CU, false, "a.txt"),
            bg(300, 1, GOC as u64, LD_TEN_CU | LD_TEN_MOI, false, "b.txt"),
            bg(301, 1, GOC as u64, LD_TAO, false, "tam.txt"),
            bg(301, 1, GOC as u64, LD_XOA | LD_DONG, false, "tam.txt"),
        ];
        let mut b1 = Bang::moi("C:");
        ap(&mut b1, &ds);
        let mut b2 = b1.clone();
        ap(&mut b2, &ds);
        assert_eq!(b1.tim("txt", 10), b2.tim("txt", 10));
        assert_eq!(b2.tim("txt", 10).1, vec![("C:\\b.txt".to_string(), false)]);
    }

    #[test]
    fn he_thong_va_extend_bi_bo() {
        let mut b = Bang::moi("C:");
        let a = ap(&mut b, &[bg(9, 9, GOC as u64, LD_TAO, false, "$Secure"), bg(400, 1, crate::bang::EXTEND as u64, LD_TAO, false, "$UsnJrnl")]);
        assert_eq!(b.so_bg_song, 0);
        assert_eq!(a.so_bo_qua, 1);
    }

    #[test]
    fn cay_extend_bi_bo_ca_cay() {
        use crate::bang::EXTEND;
        let mut b = Bang::moi("C:");
        // $Extend\$Deleted (direct child directory), then a file and a deeper subdirectory
        // $Extend\$Deleted (thư mục con trực tiếp) rồi một tệp và một thư mục con sâu hơn
        ap(&mut b, &[bg(40, 3, EXTEND as u64, LD_TAO, true, "$Deleted")]);
        assert!(b.trong_extend(40));
        let a = ap(&mut b, &[bg(600, 1, 40, LD_TAO, false, "0000000000001234"), bg(601, 1, 40, LD_TAO, true, "con"), bg(602, 1, 601, LD_TAO, false, "sau.bin")]);
        assert_eq!(a.so_doi, 0);
        assert_eq!(b.so_bg_song, 0, "không mục nào của cây $Extend vào chỉ mục");
        assert!(b.trong_extend(601));
        assert_eq!(b.dem_mo_coi(), 0);
        // an indexed file moved into $Extend\$Deleted (POSIX-style delete): removed
        // tệp đang có trong chỉ mục bị chuyển vào $Extend\$Deleted (xoá kiểu POSIX): bỏ
        ap(&mut b, &[bg(700, 2, GOC as u64, LD_TAO, false, "dang_mo.txt")]);
        assert_eq!(b.so_bg_song, 1);
        ap(&mut b, &[bg(700, 2, 40, LD_TEN_CU | LD_TEN_MOI, false, "0000000000000700")]);
        assert_eq!(b.so_bg_song, 0);
        // a directory in the tree deleted with the right sequence: leaves the tree; wrong sequence: kept
        // thư mục trong cây bị xoá đúng lần dùng: ra khỏi cây; lệch lần dùng: giữ
        ap(&mut b, &[bg(601, 9, 40, LD_XOA, true, "con")]);
        assert!(b.trong_extend(601));
        ap(&mut b, &[bg(601, 1, 40, LD_XOA, true, "con")]);
        assert!(!b.trong_extend(601));
        // record number reused for a normal directory: no longer considered inside the tree
        // số bản ghi dùng lại cho thư mục thường: không còn bị coi là trong cây
        ap(&mut b, &[bg(40, 4, GOC as u64, LD_TAO, true, "Du an")]);
        assert!(!b.trong_extend(40));
        assert_eq!(b.so_bg_song, 1);
    }

    struct NguonGia {
        bg: std::collections::HashMap<u64, Vec<u8>>,
        loi: std::collections::HashMap<u64, u32>,
        vung: Option<Vec<u8>>,
    }
    impl NguonGia {
        fn moi() -> NguonGia {
            NguonGia { bg: Default::default(), loi: Default::default(), vung: None }
        }
    }
    impl NguonBanGhi for NguonGia {
        fn doc(&mut self, idx: u64) -> Result<Option<Vec<u8>>, u32> {
            if let Some(e) = self.loi.get(&idx) {
                return Err(*e);
            }
            Ok(self.bg.get(&idx).cloned())
        }
        fn doc_vung(&mut self, _runs: &[(Option<u64>, u64)], dai: u64) -> Result<Vec<u8>, u32> {
            let mut v = self.vung.clone().ok_or(LOI_KHONG_HO_TRO)?;
            v.truncate(dai as usize);
            Ok(v)
        }
    }

    /// Build a 1024-byte FILE record with the given resident attributes,
    /// in the "fixup applied, USA matches" form (as FSCTL returns for an unchanged record).
    /// Dựng bản ghi FILE 1024 byte với các thuộc tính thường trú cho trước,
    /// dạng "đã áp fixup, USA khớp" (như FSCTL trả cho bản ghi chưa đổi).
    fn ban_ghi_tt(seq: u16, tm: bool, base: u64, tt: &[(u32, Vec<u8>)]) -> Vec<u8> {
        let mut r = vec![0u8; 1024];
        r[0..4].copy_from_slice(b"FILE");
        r[4..6].copy_from_slice(&48u16.to_le_bytes());
        r[6..8].copy_from_slice(&3u16.to_le_bytes());
        r[16..18].copy_from_slice(&seq.to_le_bytes());
        r[20..22].copy_from_slice(&56u16.to_le_bytes());
        r[22..24].copy_from_slice(&(1u16 | if tm { 2 } else { 0 }).to_le_bytes());
        r[32..40].copy_from_slice(&base.to_le_bytes());
        let mut o = 56usize;
        for (typ, v) in tt {
            let len = (24 + v.len() + 7) & !7;
            r[o..o + 4].copy_from_slice(&typ.to_le_bytes());
            r[o + 4..o + 8].copy_from_slice(&(len as u32).to_le_bytes());
            r[o + 16..o + 20].copy_from_slice(&(v.len() as u32).to_le_bytes());
            r[o + 20..o + 22].copy_from_slice(&24u16.to_le_bytes());
            r[o + 24..o + 24 + v.len()].copy_from_slice(v);
            o += len;
        }
        r[o..o + 4].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        r[24..28].copy_from_slice(&((o + 8) as u32).to_le_bytes());
        // "applied" fixup: the USA holds exactly the last bytes of each sector
        // fixup "đã áp": USA chứa đúng byte cuối mỗi sector
        r[48..50].copy_from_slice(&0x0707u16.to_le_bytes());
        for i in 1..3 {
            let end = i * 512 - 2;
            let (a, b2) = (r[end], r[end + 1]);
            r[48 + i * 2] = a;
            r[49 + i * 2] = b2;
        }
        r
    }

    fn fn_tt(cha: u64, ns: u8, t: &str) -> (u32, Vec<u8>) {
        let n: Vec<u16> = t.encode_utf16().collect();
        let mut v = vec![0u8; 66 + n.len() * 2];
        v[0..8].copy_from_slice(&cha.to_le_bytes());
        v[64] = n.len() as u8;
        v[65] = ns;
        for (i, c) in n.iter().enumerate() {
            v[66 + i * 2..68 + i * 2].copy_from_slice(&c.to_le_bytes());
        }
        (0x30, v)
    }

    fn ban_ghi(seq: u16, tm: bool, ten: &[(u64, u8, &str)]) -> Vec<u8> {
        let tt: Vec<_> = ten.iter().map(|&(c, ns, t)| fn_tt(c, ns, t)).collect();
        ban_ghi_tt(seq, tm, 0, &tt)
    }

    fn lam(b: &mut Bang, idx: u32, ng: &mut NguonGia) -> (LamMoi, ThongKeLamMoi) {
        let mut tk = ThongKeLamMoi::default();
        let k = lam_moi(b, idx, ng, &mut tk);
        (k, tk)
    }

    #[test]
    fn lien_ket_cung_doc_lai_tu_mft() {
        let mut b = Bang::moi("C:");
        ap(&mut b, &[bg(100, 1, GOC as u64, LD_TAO, true, "A"), bg(101, 1, GOC as u64, LD_TAO, true, "B")]);
        // add a second hard link: the journal gives only the new name -> mark for re-read
        // thêm liên kết cứng thứ hai: nhật ký chỉ cho tên mới -> đánh dấu đọc lại
        let a = ap(&mut b, &[bg(500, 2, 100, LD_TAO, false, "x.dll"), bg(500, 2, 101, LD_LIEN_KET, false, "y.dll")]);
        assert!(a.can_lam_moi.contains(&500));
        let mut ng = NguonGia::moi();
        ng.bg.insert(500, ban_ghi(2, false, &[(100, NS_WIN32, "x.dll"), (101, NS_WIN32, "y.dll"), (101, NS_DOS, "Y~1.DLL")]));
        assert_eq!(lam(&mut b, 500, &mut ng).0, LamMoi::DaDat);
        let mut kq = b.tim("dll", 10).1;
        kq.sort();
        assert_eq!(kq, vec![("C:\\A\\x.dll".to_string(), false), ("C:\\B\\y.dll".to_string(), false)]);
        // record already has several links: every event triggers a re-read
        // bản ghi đã nhiều liên kết: mọi sự kiện đều đọc lại
        let a = ap(&mut b, &[bg(500, 2, 100, 0x2 | LD_DONG, false, "x.dll")]);
        assert!(a.can_lam_moi.contains(&500));
        // record no longer in use
        // bản ghi không còn dùng
        ng.bg.remove(&500);
        let (k, tk) = lam(&mut b, 500, &mut ng);
        assert_eq!(k, LamMoi::DaBo);
        assert_eq!((tk.bo, tk.khong_doc()), (1, 0));
        assert_eq!(b.tim("dll", 10).0, 0);
    }

    /// The real cause of high lam_moi_khong_doc: a just-changed record sits in NTFS's
    /// cache with the USN markers removed but the USA not yet recomputed (only recomputed when
    /// written to disk). The old way treated it as "fixup mismatch" -> KhongDoc.
    /// Nguyên nhân thật của lam_moi_khong_doc cao: bản ghi vừa đổi nằm trong bộ
    /// nhớ đệm của NTFS, đã bỏ dấu USN nhưng USA chưa tính lại (chỉ tính lúc
    /// ghi xuống đĩa). Cách cũ coi là "fixup không khớp" -> KhongDoc.
    #[test]
    fn ban_ghi_trong_bo_nho_dem_usa_cu_van_doc_duoc() {
        let mut b = Bang::moi("C:");
        ap(&mut b, &[bg(100, 1, GOC as u64, LD_TAO, true, "A"), bg(101, 1, GOC as u64, LD_TAO, true, "B")]);
        // enough names to go past byte 510 (end of sector 1), like a real file with many hard links
        // đủ nhiều tên để vượt byte 510 (cuối sector 1), như tệp nhiều liên kết cứng thật
        let ten: Vec<(u64, u8, String)> = (0..6).map(|i| (if i % 2 == 0 { 100 } else { 101 }, NS_WIN32, format!("lien_ket_cung_so_{i}.dll"))).collect();
        let ten2: Vec<(u64, u8, &str)> = ten.iter().map(|(c, n, t)| (*c, *n, t.as_str())).collect();
        let mut r = ban_ghi(5, false, &ten2);
        assert!(u32a(&r, 24) > 512, "bản ghi phải vượt sector đầu");
        // NTFS changed the record in memory (attributes shifted) without writing it: stale USA
        // NTFS đổi bản ghi trong bộ nhớ (dịch thuộc tính) mà chưa ghi: USA cũ
        r[50] ^= 0x5A;
        r[51] ^= 0xA5;
        assert_eq!(crate::ntfs::dang_usa(&r), Ok(DangUsa::DaApUsaCu));
        let mut cu = r.clone();
        assert!(!crate::ntfs::parse_record_linh_hoat(&mut cu, 500).ok, "cách cũ từ chối");
        ap(&mut b, &[bg(500, 5, 100, LD_LIEN_KET, false, "lien_ket_cung_so_0.dll")]);
        let mut ng = NguonGia::moi();
        ng.bg.insert(500, r);
        let (k, tk) = lam(&mut b, 500, &mut ng);
        assert_eq!(k, LamMoi::DaDat);
        assert_eq!((tk.usa_cu, tk.dat, tk.khong_doc()), (1, 1, 0));
        assert_eq!(b.tim("lien ket cung", 10).0, 6);
        // raw form (as on disk, every sector end equals the USN): fixup still applied correctly
        // dạng thô (như trên đĩa, mọi cuối sector bằng USN): vẫn áp fixup đúng
        let mut tho = ban_ghi(5, false, &ten2);
        for i in 1..3 {
            let end = i * 512 - 2;
            tho[end..end + 2].copy_from_slice(&0x0707u16.to_le_bytes());
        }
        assert_eq!(crate::ntfs::dang_usa(&tho), Ok(DangUsa::Tho));
        ng.bg.insert(500, tho);
        let (k, tk) = lam(&mut b, 500, &mut ng);
        assert_eq!(k, LamMoi::DaDat);
        assert_eq!(tk.dang_tho, 1);
        assert_eq!(b.tim("lien ket cung", 10).0, 6);
    }

    #[test]
    fn loi_doc_lai_dem_theo_loai_va_giu_nguyen_bang() {
        let mut b = Bang::moi("C:");
        ap(&mut b, &[bg(100, 1, GOC as u64, LD_TAO, true, "A"), bg(500, 2, 100, LD_TAO, false, "x.dll"), bg(500, 2, 100, LD_LIEN_KET, false, "y.dll")]);
        let truoc = b.lien_ket(500).len();
        let mut ng = NguonGia::moi();
        // FSCTL error: code recorded, table unchanged
        // lỗi FSCTL: ghi mã, bảng không đổi
        ng.loi.insert(500, 5);
        let (k, tk) = lam(&mut b, 500, &mut ng);
        assert_eq!(k, LamMoi::KhongDoc(LoiDoc::Fsctl(5)));
        assert_eq!(tk.loi_fsctl.get(&5), Some(&1));
        assert_eq!(b.lien_ket(500).len(), truoc);
        assert!(tk.van_ban().contains("loi_fsctl_ma=5:1"));
        // not a FILE record
        // không phải bản ghi FILE
        ng.loi.clear();
        ng.bg.insert(500, vec![0u8; 1024]);
        assert_eq!(lam(&mut b, 500, &mut ng).0, LamMoi::KhongDoc(LoiDoc::KhongPhaiFile));
        // raw form with a torn sector (end of sector 2 differs from the USN, sector 1 equals the USN): bad USA
        // dạng thô mà một sector rách (cuối sector 2 khác USN, sector 1 bằng USN): USA hỏng
        let mut rach = ban_ghi(2, false, &[(100, NS_WIN32, "x.dll")]);
        rach[48..50].copy_from_slice(&0x0909u16.to_le_bytes());
        rach[510..512].copy_from_slice(&0x0909u16.to_le_bytes());
        rach[50..52].copy_from_slice(&0x1111u16.to_le_bytes());
        rach[1022..1024].copy_from_slice(&0x0909u16.to_le_bytes());
        rach[52..54].copy_from_slice(&0x2222u16.to_le_bytes());
        rach[1022] = 0x55;
        // end of sector 2 differs from both the USN and the USA: treated as applied with a stale USA -> still read
        // cuối sector 2 khác cả USN lẫn USA: coi là đã áp với USA cũ -> vẫn đọc
        assert_eq!(crate::ntfs::dang_usa(&rach), Ok(DangUsa::DaApUsaCu));
        // USA outside the record: USA error
        // USA ngoài phạm vi bản ghi: lỗi USA
        let mut ngoai = ban_ghi(2, false, &[(100, NS_WIN32, "x.dll")]);
        ngoai[4..6].copy_from_slice(&1020u16.to_le_bytes());
        ng.bg.insert(500, ngoai);
        let (k, tk) = lam(&mut b, 500, &mut ng);
        assert_eq!(k, LamMoi::KhongDoc(LoiDoc::Usa));
        assert_eq!(tk.loi_usa, 1);
        assert_eq!(b.lien_ket(500).len(), truoc);
    }

    #[test]
    fn ten_o_ban_ghi_phu_va_danh_sach_khong_thuong_tru() {
        fn al(rec: u64) -> Vec<u8> {
            let mut e = vec![0u8; 32];
            e[0..4].copy_from_slice(&0x30u32.to_le_bytes());
            e[4..6].copy_from_slice(&32u16.to_le_bytes());
            e[16..24].copy_from_slice(&rec.to_le_bytes());
            e
        }
        let mut b = Bang::moi("C:");
        ap(&mut b, &[bg(100, 1, GOC as u64, LD_TAO, true, "A"), bg(101, 1, GOC as u64, LD_TAO, true, "B")]);
        ap(&mut b, &[bg(800, 3, 100, LD_LIEN_KET, false, "goc.dll")]);
        let frn_goc = (3u64 << 48) | 800;
        let mut ng = NguonGia::moi();
        // resident $ATTRIBUTE_LIST pointing to extension record 801, which has one more name
        // $ATTRIBUTE_LIST thường trú trỏ sang bản ghi phụ 801 có thêm một tên
        ng.bg.insert(800, ban_ghi_tt(3, false, 0, &[(0x20, al((1u64 << 48) | 801)), fn_tt(100, NS_WIN32, "goc.dll")]));
        ng.bg.insert(801, ban_ghi_tt(1, false, frn_goc, &[fn_tt(101, NS_WIN32, "phu.dll"), fn_tt(101, NS_DOS, "PHU~1.DLL")]));
        assert_eq!(lam(&mut b, 800, &mut ng).0, LamMoi::DaDat);
        assert_eq!(b.lien_ket(800).len(), 2);
        // extension record unreadable: table left unchanged, counted separately
        // bản ghi phụ không đọc được: giữ nguyên bảng, đếm riêng
        ng.loi.insert(801, 1);
        let (k, tk) = lam(&mut b, 800, &mut ng);
        assert_eq!(k, LamMoi::KhongDoc(LoiDoc::BanGhiPhu(1)));
        assert_eq!(tk.loi_ban_ghi_phu, 1);
        assert_eq!(b.lien_ket(800).len(), 2);
        ng.loi.clear();
        // non-resident $ATTRIBUTE_LIST: read the clusters, then follow the extension record
        // $ATTRIBUTE_LIST không thường trú: đọc cụm rồi theo bản ghi phụ
        let mut nr = vec![0u8; 72];
        nr[0..4].copy_from_slice(&0x20u32.to_le_bytes());
        nr[4..8].copy_from_slice(&72u32.to_le_bytes());
        nr[8] = 1;
        nr[32..34].copy_from_slice(&64u16.to_le_bytes());
        nr[48..56].copy_from_slice(&32u64.to_le_bytes());
        nr[64..68].copy_from_slice(&[0x11, 0x01, 0x10, 0x00]);
        let mut r = ban_ghi_tt(3, false, 0, &[fn_tt(100, NS_WIN32, "goc.dll")]);
        // insert a non-resident attribute before FILE_NAME
        // chèn thuộc tính không thường trú trước FILE_NAME
        let mut moi = r[..56].to_vec();
        moi.extend_from_slice(&nr);
        moi.extend_from_slice(&r[56..1024 - 72]);
        r = moi;
        let used = u32a(&r, 24) + 72;
        r[24..28].copy_from_slice(&used.to_le_bytes());
        ng.bg.insert(800, r);
        ng.vung = Some(al((1u64 << 48) | 801));
        let (k, tk) = lam(&mut b, 800, &mut ng);
        assert_eq!(k, LamMoi::DaDat);
        assert_eq!(tk.ds_khong_thuong_tru, 1);
        assert_eq!(b.lien_ket(800).len(), 2);
        // clusters unreadable: left unchanged
        // không đọc được cụm: giữ nguyên
        ng.vung = None;
        assert_eq!(lam(&mut b, 800, &mut ng).0, LamMoi::KhongDoc(LoiDoc::BanGhiPhu(LOI_KHONG_HO_TRO)));
    }

    #[test]
    fn tach_lo_du_lieu_hong() {
        // build two valid V2 records, then corrupt them step by step
        // dựng hai bản ghi V2 hợp lệ rồi phá dần
        fn v2(frn: u64, ten: &str) -> Vec<u8> {
            let n: Vec<u16> = ten.encode_utf16().collect();
            let dai = (60 + n.len() * 2 + 7) & !7;
            let mut r = vec![0u8; dai];
            r[0..4].copy_from_slice(&(dai as u32).to_le_bytes());
            r[4..6].copy_from_slice(&2u16.to_le_bytes());
            r[8..16].copy_from_slice(&frn.to_le_bytes());
            r[56..58].copy_from_slice(&((n.len() * 2) as u16).to_le_bytes());
            r[58..60].copy_from_slice(&60u16.to_le_bytes());
            for (i, c) in n.iter().enumerate() {
                r[60 + i * 2..62 + i * 2].copy_from_slice(&c.to_le_bytes());
            }
            r
        }
        let mut buf = 777i64.to_le_bytes().to_vec();
        buf.extend(v2(30, "a"));
        buf.extend(v2(31, "bb"));
        let (ke, ds) = tach_lo(&buf);
        assert_eq!(ke, 777);
        assert_eq!(ds.len(), 2);
        assert_eq!(String::from_utf16_lossy(&ds[1].ten), "bb");
        for n in 0..buf.len() {
            let _ = tach_lo(&buf[..n]); // no panic / không hoảng
        }
        let mut x = buf.clone();
        x[8 + 58] = 250; // name offset past the record / vị trí tên vượt bản ghi
        assert_eq!(tach_lo(&x).1.len(), 1);
        let mut y = buf.clone();
        y[8..12].copy_from_slice(&3u32.to_le_bytes()); // length < 8 / độ dài < 8
        assert!(tach_lo(&y).1.is_empty());
    }
}
