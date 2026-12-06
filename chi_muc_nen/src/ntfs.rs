//! Parsing of on-disk NTFS structures (read-only, pure functions, testable with hand-built data).
//! Boot sector, FILE records (fixup), attributes, data runs, FILE_NAME, $ATTRIBUTE_LIST.
//! Taken from the do5 measurement code (`do5/src/ntfs.rs`), with a "lenient" fixup added for records
//! fetched via FSCTL_GET_NTFS_FILE_RECORD (which may already have the fixup applied).
//! Phân tích cấu trúc NTFS trên đĩa (chỉ đọc, thuần hàm, kiểm thử được bằng dữ liệu tự dựng).
//! Boot sector, bản ghi FILE (fixup), thuộc tính, data runs, FILE_NAME, $ATTRIBUTE_LIST.
//! Lấy từ mã đo do5 (`do5/src/ntfs.rs`), thêm fixup "linh hoạt" cho bản ghi
//! lấy bằng FSCTL_GET_NTFS_FILE_RECORD (có thể đã được áp fixup sẵn).

pub const ATTR_ATTRIBUTE_LIST: u32 = 0x20;
pub const ATTR_FILE_NAME: u32 = 0x30;
pub const ATTR_DATA: u32 = 0x80;
pub const ATTR_END: u32 = 0xFFFF_FFFF;

pub const NS_POSIX: u8 = 0;
pub const NS_WIN32: u8 = 1;
pub const NS_DOS: u8 = 2;
pub const NS_WIN32_DOS: u8 = 3;

fn r16(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn r32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
fn r64(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(b[o..o + 8].try_into().unwrap())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Boot {
    pub bytes_per_sector: u32,
    pub cluster: u32,
    pub mft_lcn: u64,
    pub mftmirr_lcn: u64,
    pub record_size: u32,
    pub total_sectors: u64,
}

pub fn parse_boot(b: &[u8]) -> Result<Boot, &'static str> {
    if b.len() < 512 || &b[3..11] != b"NTFS    " {
        return Err("khong phai boot sector NTFS");
    }
    let bps = r16(b, 0x0B) as u32;
    let spc_raw = b[0x0D];
    let spc: u32 = if spc_raw > 0x80 { 1u32 << (256 - spc_raw as u32) } else { spc_raw as u32 };
    let cluster = bps * spc;
    let cpr = b[0x40] as i8;
    let record_size = if cpr < 0 { 1u32 << (-(cpr as i32)) } else { cpr as u32 * cluster };
    if bps == 0 || cluster == 0 || record_size < 512 || record_size % 512 != 0 {
        return Err("tham so boot sector bat thuong");
    }
    Ok(Boot { bytes_per_sector: bps, cluster, mft_lcn: r64(b, 0x30), mftmirr_lcn: r64(b, 0x38), record_size, total_sectors: r64(b, 0x28) })
}

/// Apply the fixup (update sequence array) in place. Fixed 512-byte sector stride.
/// Áp fixup (update sequence array) tại chỗ. Bước sector cố định 512 byte.
pub fn apply_fixup(rec: &mut [u8]) -> Result<(), &'static str> {
    if rec.len() < 48 {
        return Err("ngan");
    }
    let uo = r16(rec, 4) as usize;
    let uc = r16(rec, 6) as usize;
    if uc == 0 || uo + uc * 2 > rec.len() || (uc - 1) * 512 > rec.len() {
        return Err("usa ngoai pham vi");
    }
    let usn = [rec[uo], rec[uo + 1]];
    for i in 1..uc {
        let end = i * 512 - 2;
        if rec[end..end + 2] != usn {
            return Err("fixup khong khop");
        }
        rec[end] = rec[uo + i * 2];
        rec[end + 1] = rec[uo + i * 2 + 1];
    }
    Ok(())
}

/// Like `apply_fixup`, but also accepts a record with the fixup already applied (each sector end
/// already equals the value stored in the USA array). Applying it again changes nothing.
/// Như `apply_fixup`, nhưng nhận cả bản ghi đã áp fixup sẵn (cuối mỗi sector
/// đã bằng giá trị lưu trong mảng USA). Áp lại lần nữa cũng không đổi gì.
pub fn fixup_linh_hoat(rec: &mut [u8]) -> Result<(), &'static str> {
    if apply_fixup(rec).is_ok() {
        return Ok(());
    }
    if rec.len() < 48 {
        return Err("ngan");
    }
    let uo = r16(rec, 4) as usize;
    let uc = r16(rec, 6) as usize;
    if uc == 0 || uo + uc * 2 > rec.len() || (uc - 1) * 512 > rec.len() {
        return Err("usa ngoai pham vi");
    }
    for i in 1..uc {
        let end = i * 512 - 2;
        if rec[end..end + 2] != rec[uo + i * 2..uo + i * 2 + 2] {
            return Err("fixup khong khop");
        }
    }
    Ok(())
}

/// Form of a record's sector ends relative to the USA (update sequence array).
/// Dạng cuối sector của một bản ghi so với mảng USA (update sequence array).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DangUsa {
    /// As on disk: every sector end equals the USN, the real data is in the USA.
    /// Như trên đĩa: mọi cuối sector bằng số USN, dữ liệu thật nằm trong USA.
    Tho,
    /// Fixup applied and the USA still matches the sector-end data.
    /// Đã áp fixup và USA còn khớp dữ liệu cuối sector.
    DaApKhop,
    /// Fixup applied but the USA is stale: NTFS changed the record in its cache without
    /// writing it to disk (the USA is only recomputed on write). Not corruption.
    /// Đã áp fixup nhưng USA cũ: NTFS đổi bản ghi trong bộ nhớ đệm mà chưa
    /// ghi xuống đĩa (USA chỉ được tính lại lúc ghi). Không phải hỏng.
    DaApUsaCu,
}

/// Determine which form the record is in (changes nothing).
/// Xem bản ghi đang ở dạng nào (không đổi gì).
pub fn dang_usa(rec: &[u8]) -> Result<DangUsa, &'static str> {
    if rec.len() < 48 {
        return Err("ngan");
    }
    let uo = r16(rec, 4) as usize;
    let uc = r16(rec, 6) as usize;
    if uc < 2 || uo + uc * 2 > rec.len() || (uc - 1) * 512 > rec.len() {
        return Err("usa ngoai pham vi");
    }
    let cuoi = |i: usize| [rec[i * 512 - 2], rec[i * 512 - 1]];
    if (1..uc).all(|i| cuoi(i) == [rec[uo], rec[uo + 1]]) {
        return Ok(DangUsa::Tho);
    }
    if (1..uc).all(|i| cuoi(i) == [rec[uo + i * 2], rec[uo + i * 2 + 1]]) {
        return Ok(DangUsa::DaApKhop);
    }
    Ok(DangUsa::DaApUsaCu)
}

/// Fixup for records fetched via FSCTL_GET_NTFS_FILE_RECORD. Windows returns the copy
/// from NTFS's cache, with the USN markers at sector ends already removed; the USA array in the
/// record header is only recomputed when NTFS writes the record to disk. A just-changed record
/// (e.g. hard link added/removed, attributes moved) not yet written has sector ends
/// that differ from the USA: that is the NEWEST data, not a torn record. Only apply the
/// fixup when the record is still in raw form.
/// Fixup cho bản ghi lấy bằng FSCTL_GET_NTFS_FILE_RECORD. Windows trả bản
/// trong bộ nhớ đệm của NTFS, đã bỏ dấu USN ở cuối sector; mảng USA trong đầu
/// bản ghi chỉ được tính lại khi NTFS ghi bản ghi xuống đĩa. Bản ghi vừa đổi
/// (vd. thêm/bớt liên kết cứng, thuộc tính dịch chỗ) mà chưa ghi thì cuối
/// sector khác USA: đó là dữ liệu MỚI NHẤT, không phải bản ghi rách. Chỉ áp
/// fixup khi bản ghi còn ở dạng thô.
pub fn fixup_fsctl(rec: &mut [u8]) -> Result<DangUsa, &'static str> {
    let d = dang_usa(rec)?;
    if d == DangUsa::Tho {
        apply_fixup(rec)?;
    }
    Ok(d)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hdr {
    pub seq: u16,
    pub links: u16,
    pub attrs_off: u16,
    pub flags: u16,
    pub used: u32,
    pub base: u64,
    pub recno: u32,
}
pub const FL_IN_USE: u16 = 1;
pub const FL_DIR: u16 = 2;

pub fn parse_hdr(rec: &[u8]) -> Option<Hdr> {
    if rec.len() < 48 || &rec[0..4] != b"FILE" {
        return None;
    }
    Some(Hdr { seq: r16(rec, 16), links: r16(rec, 18), attrs_off: r16(rec, 20), flags: r16(rec, 22), used: r32(rec, 24), base: r64(rec, 32), recno: r32(rec, 44) })
}

#[derive(Debug, Clone, Copy)]
pub struct Attr<'a> {
    pub typ: u32,
    pub nonres: bool,
    pub name_len: u8,
    pub raw: &'a [u8],
}
impl<'a> Attr<'a> {
    /// Value of a resident attribute.
    /// Giá trị của thuộc tính thường trú.
    pub fn value(&self) -> Option<&'a [u8]> {
        if self.nonres || self.raw.len() < 24 {
            return None;
        }
        let l = r32(self.raw, 16) as usize;
        let o = r16(self.raw, 20) as usize;
        self.raw.get(o..o + l)
    }
    /// (lowest_vcn, data_size, initialized_size, mapping pairs) of a non-resident attribute.
    /// (lowest_vcn, data_size, initialized_size, mapping pairs) của thuộc tính không thường trú.
    pub fn nonres_info(&self) -> Option<(u64, u64, u64, &'a [u8])> {
        if !self.nonres || self.raw.len() < 64 {
            return None;
        }
        let mo = r16(self.raw, 32) as usize;
        Some((r64(self.raw, 16), r64(self.raw, 48), r64(self.raw, 56), self.raw.get(mo..)?))
    }
}

/// Iterate the attributes of a fixed-up record. Stops safely on corrupt data.
/// Duyệt thuộc tính của một bản ghi đã fixup. Dừng an toàn khi dữ liệu hỏng.
pub fn attrs(rec: &[u8]) -> Vec<Attr<'_>> {
    let mut v = vec![];
    let Some(h) = parse_hdr(rec) else { return v };
    let end = (h.used as usize).min(rec.len());
    let mut o = h.attrs_off as usize;
    while o + 16 <= end {
        let typ = r32(rec, o);
        if typ == ATTR_END {
            break;
        }
        let len = r32(rec, o + 4) as usize;
        if len < 16 || o + len > end {
            break;
        }
        v.push(Attr { typ, nonres: rec[o + 8] != 0, name_len: rec[o + 9], raw: &rec[o..o + len] });
        o += len;
    }
    v
}

/// Decode data runs -> list of (lcn, so_cluster); lcn = None is a sparse range.
/// Giải mã data runs -> danh sách (lcn, so_cluster); lcn = None là vùng thưa.
pub fn decode_runs(mp: &[u8]) -> Vec<(Option<u64>, u64)> {
    let mut v = vec![];
    let mut i = 0usize;
    let mut lcn: i64 = 0;
    while i < mp.len() {
        let h = mp[i];
        if h == 0 {
            break;
        }
        let ln = (h & 0x0F) as usize;
        let on = (h >> 4) as usize;
        if ln == 0 || ln > 8 || on > 8 || i + 1 + ln + on > mp.len() {
            break;
        }
        let mut len = 0u64;
        for k in 0..ln {
            len |= (mp[i + 1 + k] as u64) << (8 * k);
        }
        if on == 0 {
            v.push((None, len));
        } else {
            let mut d: i64 = 0;
            for k in 0..on {
                d |= (mp[i + 1 + ln + k] as i64) << (8 * k);
            }
            let sh = 64 - 8 * on as u32;
            d = (d << sh) >> sh; // sign extension / mở rộng dấu
            lcn += d;
            v.push((Some(lcn as u64), len));
        }
        i += 1 + ln + on;
    }
    v
}

#[derive(Debug, Clone, PartialEq)]
pub struct FName {
    pub parent: u64,
    pub ns: u8,
    pub flags: u32,
    pub name: Vec<u16>,
}

pub fn parse_file_name(v: &[u8]) -> Option<FName> {
    if v.len() < 66 {
        return None;
    }
    let n = v[64] as usize;
    if v.len() < 66 + n * 2 {
        return None;
    }
    let name = (0..n).map(|i| r16(v, 66 + i * 2)).collect();
    Some(FName { parent: r64(v, 0), ns: v[65], flags: r32(v, 56), name })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlEntry {
    pub typ: u32,
    pub lowest_vcn: u64,
    pub record: u64,
    pub name_len: u8,
}

/// Parse the contents of $ATTRIBUTE_LIST.
/// Phân tích nội dung $ATTRIBUTE_LIST.
pub fn parse_attr_list(v: &[u8]) -> Vec<AlEntry> {
    let mut out = vec![];
    let mut o = 0usize;
    while o + 26 <= v.len() {
        let typ = r32(v, o);
        let len = r16(v, o + 4) as usize;
        if len < 26 || o + len > v.len() || typ == 0 {
            break;
        }
        out.push(AlEntry { typ, lowest_vcn: r64(v, o + 8), record: r64(v, o + 16), name_len: v[o + 6] });
        o += len;
    }
    out
}

/// Result of parsing one FILE record.
/// Kết quả phân tích một bản ghi FILE.
#[derive(Debug, Clone, Default)]
pub struct RecInfo {
    pub ok: bool,
    pub bad_fixup: bool,
    pub in_use: bool,
    pub dir: bool,
    pub seq: u16,
    pub base: u64,
    pub names: Vec<FName>,
    pub has_attr_list: bool,
    pub attr_list_nonres: bool,
    /// FILE_NAME entries in $ATTRIBUTE_LIST pointing to other records (only when the list is resident).
    /// Các mục FILE_NAME trong $ATTRIBUTE_LIST trỏ sang bản ghi khác (chỉ khi danh sách thường trú).
    pub al_fn_other: u32,
    pub al_entries: u32,
    /// Extension records (48-bit number, with the sequence number in the high 16 bits) holding FILE_NAME per the resident $ATTRIBUTE_LIST.
    /// Bản ghi phụ (số thứ tự 48 bit, kèm số thứ tự lần dùng ở 16 bit cao) có FILE_NAME theo $ATTRIBUTE_LIST thường trú.
    pub al_fn_records: Vec<u64>,
    /// Non-resident $ATTRIBUTE_LIST: (data runs, data length).
    /// $ATTRIBUTE_LIST không thường trú: (data runs, độ dài dữ liệu).
    pub al_nonres: Option<(Vec<(Option<u64>, u64)>, u64)>,
}

/// Extension records holding FILE_NAME according to the $ATTRIBUTE_LIST contents `v` of record `idx`.
/// Các bản ghi phụ có FILE_NAME theo nội dung $ATTRIBUTE_LIST `v` của bản ghi `idx`.
pub fn al_fn_ngoai(v: &[u8], idx: u64) -> Vec<u64> {
    let mut ra = Vec::new();
    for e in parse_attr_list(v) {
        if e.typ == ATTR_FILE_NAME && (e.record & 0xFFFF_FFFF_FFFF) != idx && !ra.contains(&e.record) {
            ra.push(e.record);
        }
    }
    ra
}

/// Parse one FILE record (applying the fixup on the copy `rec`). `idx` is the record number.
/// Phân tích một bản ghi FILE (áp fixup trên bản sao chỗ `rec`). `idx` là số bản ghi.
pub fn parse_record(rec: &mut [u8], idx: u64) -> RecInfo {
    parse_record_voi(rec, idx, apply_fixup)
}

/// Like `parse_record`, also accepting a record with the fixup applied whose USA still matches (old way;
/// rejects cached records with a stale USA, see `parse_record_fsctl`).
/// Như `parse_record`, nhận cả bản ghi đã áp fixup mà USA còn khớp (cách cũ;
/// từ chối bản ghi trong bộ nhớ đệm có USA cũ, xem `parse_record_fsctl`).
pub fn parse_record_linh_hoat(rec: &mut [u8], idx: u64) -> RecInfo {
    parse_record_voi(rec, idx, fixup_linh_hoat)
}

/// Parse a record fetched via FSCTL_GET_NTFS_FILE_RECORD (see `fixup_fsctl`).
/// Also returns the USA form (None if not a FILE record or the USA is out of range).
/// Phân tích bản ghi lấy bằng FSCTL_GET_NTFS_FILE_RECORD (xem `fixup_fsctl`).
/// Trả thêm dạng USA (None nếu không phải bản ghi FILE hoặc USA ngoài phạm vi).
pub fn parse_record_fsctl(rec: &mut [u8], idx: u64) -> (RecInfo, Option<DangUsa>) {
    let mut dang = None;
    let info = parse_record_voi(rec, idx, |r| {
        let d = fixup_fsctl(r)?;
        dang = Some(d);
        Ok(())
    });
    (info, dang)
}

fn parse_record_voi(rec: &mut [u8], idx: u64, mut fixup: impl FnMut(&mut [u8]) -> Result<(), &'static str>) -> RecInfo {
    let mut r = RecInfo::default();
    let Some(h) = parse_hdr(rec) else { return r };
    if fixup(rec).is_err() {
        r.bad_fixup = true;
        return r;
    }
    r.ok = true;
    r.in_use = h.flags & FL_IN_USE != 0;
    r.dir = h.flags & FL_DIR != 0;
    r.seq = h.seq;
    r.base = h.base;
    if !r.in_use {
        return r;
    }
    for a in attrs(rec) {
        match a.typ {
            ATTR_FILE_NAME => {
                if let Some(fname) = a.value().and_then(parse_file_name) {
                    r.names.push(fname);
                }
            }
            ATTR_ATTRIBUTE_LIST => {
                r.has_attr_list = true;
                if a.nonres {
                    r.attr_list_nonres = true;
                    if let Some((0, ds, _, mp)) = a.nonres_info() {
                        r.al_nonres = Some((decode_runs(mp), ds));
                    }
                } else if let Some(v) = a.value() {
                    for e in parse_attr_list(v) {
                        r.al_entries += 1;
                        if e.typ == ATTR_FILE_NAME && (e.record & 0xFFFF_FFFF_FFFF) != idx {
                            r.al_fn_other += 1;
                            if !r.al_fn_records.contains(&e.record) {
                                r.al_fn_records.push(e.record);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    r
}

/// Pick the representative name: prefer Win32 / Win32&DOS, then POSIX; drop the DOS 8.3 name if another exists.
/// Returns the links (non-DOS names) in priority order.
/// Chọn tên đại diện: ưu tiên Win32 / Win32&DOS, rồi POSIX; bỏ tên DOS 8.3 nếu có tên khác.
/// Trả các liên kết (tên khác DOS) theo thứ tự ưu tiên.
pub fn links(names: &[FName]) -> Vec<&FName> {
    let mut v: Vec<&FName> = names.iter().filter(|n| n.ns != NS_DOS).collect();
    if v.is_empty() {
        v = names.iter().collect();
    }
    v.sort_by_key(|n| match n.ns {
        NS_WIN32_DOS | NS_WIN32 => 0,
        NS_POSIX => 1,
        _ => 2,
    });
    v
}

pub fn fnv(name: &[u16]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for c in name {
        for b in c.to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100_0000_01b3);
        }
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w16(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    /// Build a resident attribute.
    /// Dựng thuộc tính thường trú.
    fn res_attr(typ: u32, val: &[u8]) -> Vec<u8> {
        let vo = 24usize;
        let len = (vo + val.len() + 7) & !7;
        let mut a = vec![0u8; len];
        a[0..4].copy_from_slice(&typ.to_le_bytes());
        a[4..8].copy_from_slice(&(len as u32).to_le_bytes());
        a[16..20].copy_from_slice(&(val.len() as u32).to_le_bytes());
        a[20..22].copy_from_slice(&(vo as u16).to_le_bytes());
        a[vo..vo + val.len()].copy_from_slice(val);
        a
    }
    fn nonres_attr(typ: u32, runs: &[u8], size: u64) -> Vec<u8> {
        let mo = 64usize;
        let len = (mo + runs.len() + 7) & !7;
        let mut a = vec![0u8; len];
        a[0..4].copy_from_slice(&typ.to_le_bytes());
        a[4..8].copy_from_slice(&(len as u32).to_le_bytes());
        a[8] = 1;
        a[32..34].copy_from_slice(&(mo as u16).to_le_bytes());
        a[48..56].copy_from_slice(&size.to_le_bytes());
        a[56..64].copy_from_slice(&size.to_le_bytes());
        a[mo..mo + runs.len()].copy_from_slice(runs);
        a
    }
    fn fn_val(parent: u64, ns: u8, name: &str) -> Vec<u8> {
        let n = w16(name);
        let mut v = vec![0u8; 66 + n.len() * 2];
        v[0..8].copy_from_slice(&parent.to_le_bytes());
        v[64] = n.len() as u8;
        v[65] = ns;
        for (i, c) in n.iter().enumerate() {
            v[66 + i * 2..68 + i * 2].copy_from_slice(&c.to_le_bytes());
        }
        v
    }
    fn al_entry(typ: u32, rec: u64) -> Vec<u8> {
        let mut e = vec![0u8; 32];
        e[0..4].copy_from_slice(&typ.to_le_bytes());
        e[4..6].copy_from_slice(&32u16.to_le_bytes());
        e[16..24].copy_from_slice(&rec.to_le_bytes());
        e
    }

    /// Build a 1024-byte FILE record with fixup as on disk.
    /// Dựng bản ghi FILE 1024 byte có fixup như trên đĩa.
    fn record(flags: u16, seq: u16, base: u64, attrs_bytes: &[Vec<u8>], usn: u16) -> Vec<u8> {
        let mut r = vec![0u8; 1024];
        r[0..4].copy_from_slice(b"FILE");
        r[4..6].copy_from_slice(&48u16.to_le_bytes()); // usa offset
        r[6..8].copy_from_slice(&3u16.to_le_bytes()); // usa count = 1 + 2 sector
        r[16..18].copy_from_slice(&seq.to_le_bytes());
        r[20..22].copy_from_slice(&56u16.to_le_bytes());
        r[22..24].copy_from_slice(&flags.to_le_bytes());
        r[32..40].copy_from_slice(&base.to_le_bytes());
        let mut o = 56usize;
        for a in attrs_bytes {
            r[o..o + a.len()].copy_from_slice(a);
            o += a.len();
        }
        r[o..o + 4].copy_from_slice(&ATTR_END.to_le_bytes());
        o += 8;
        r[24..28].copy_from_slice(&(o as u32).to_le_bytes());
        r[28..32].copy_from_slice(&1024u32.to_le_bytes());
        // fixup: save the last 2 bytes of each sector into the usa, overwrite them with the usn
        // fixup: lưu 2 byte cuối mỗi sector vào usa, ghi usn đè lên
        r[48..50].copy_from_slice(&usn.to_le_bytes());
        for i in 1..3 {
            let end = i * 512 - 2;
            let (a, b) = (r[end], r[end + 1]);
            r[48 + i * 2] = a;
            r[49 + i * 2] = b;
            r[end..end + 2].copy_from_slice(&usn.to_le_bytes());
        }
        r
    }

    #[test]
    fn boot() {
        let mut b = vec![0u8; 512];
        b[3..11].copy_from_slice(b"NTFS    ");
        b[0x0B..0x0D].copy_from_slice(&512u16.to_le_bytes());
        b[0x0D] = 8;
        b[0x28..0x30].copy_from_slice(&1000u64.to_le_bytes());
        b[0x30..0x38].copy_from_slice(&786432u64.to_le_bytes());
        b[0x38..0x40].copy_from_slice(&2u64.to_le_bytes());
        b[0x40] = 0xF6; // -10 -> 1024
        let x = parse_boot(&b).unwrap();
        assert_eq!(x.cluster, 4096);
        assert_eq!(x.record_size, 1024);
        assert_eq!(x.mft_lcn, 786432);
        b[0x40] = 0xF4; // -12 -> 4096
        assert_eq!(parse_boot(&b).unwrap().record_size, 4096);
        b[0x0D] = 0xF4; // 2^12 sectors/cluster (large clusters) / 2^12 sector/cluster (cụm lớn)
        assert_eq!(parse_boot(&b).unwrap().cluster, 512 * 4096);
        b[3] = b'X';
        assert!(parse_boot(&b).is_err());
    }

    #[test]
    fn runs() {
        // 0x31: len 1 byte, off 3 bytes: len 0x40, lcn 0x0C0000 ; 0x21: len 0x10, off -0x100 (2 bytes) ; 0x01: sparse len 5
        // 0x31: len 1 byte, off 3 byte: len 0x40, lcn 0x0C0000 ; 0x21: len 0x10, off -0x100 (2 byte) ; 0x01: thưa len 5
        let mp = [0x31, 0x40, 0x00, 0x00, 0x0C, 0x21, 0x10, 0x00, 0xFF, 0x01, 0x05, 0x00];
        let r = decode_runs(&mp);
        assert_eq!(r, vec![(Some(0x0C0000), 0x40), (Some(0x0C0000 - 0x100), 0x10), (None, 5)]);
    }

    #[test]
    fn fixup_and_names() {
        let a1 = res_attr(ATTR_FILE_NAME, &fn_val((3u64 << 48) | 5, NS_WIN32, "Tai lieu dai.docx"));
        let a2 = res_attr(ATTR_FILE_NAME, &fn_val((3u64 << 48) | 5, NS_DOS, "TAILIE~1.DOC"));
        let a3 = res_attr(ATTR_FILE_NAME, &fn_val((7u64 << 48) | 900, NS_POSIX, "lien_ket_cung.docx"));
        let mut r = record(FL_IN_USE, 9, 0, &[a1, a2, a3], 0x1234);
        // real data at the end of sector 1 is hidden by the usn: must be restored
        // dữ liệu thật ở cuối sector 1 bị usn che: phải khôi phục
        assert_eq!(&r[510..512], &0x1234u16.to_le_bytes());
        let info = parse_record(&mut r, 100);
        assert!(info.ok && info.in_use && !info.dir && !info.bad_fixup);
        assert_eq!(info.seq, 9);
        assert_eq!(info.names.len(), 3);
        let l = links(&info.names);
        assert_eq!(l.len(), 2, "bo ten DOS");
        assert_eq!(l[0].ns, NS_WIN32);
        assert_eq!(l[0].name, w16("Tai lieu dai.docx"));
        assert_eq!(l[1].parent & 0xFFFF_FFFF_FFFF, 900);
    }

    #[test]
    fn fixup_linh_hoat_nhan_ban_da_ap() {
        let a1 = res_attr(ATTR_FILE_NAME, &fn_val(5, NS_WIN32, "abc.txt"));
        let mut r = record(FL_IN_USE, 3, 0, &[a1], 0x0202);
        let mut da_ap = r.clone();
        apply_fixup(&mut da_ap).unwrap();
        // applied copy: plain apply_fixup rejects it, the lenient version accepts it
        // bản đã áp: apply_fixup thường từ chối, bản linh hoạt nhận
        let mut x = da_ap.clone();
        assert!(apply_fixup(&mut x).is_err());
        let i1 = parse_record_linh_hoat(&mut da_ap, 7);
        let i2 = parse_record_linh_hoat(&mut r, 7);
        assert!(i1.ok && i2.ok);
        assert_eq!(i1.names, i2.names);
        // truly corrupt data is still rejected
        // dữ liệu hỏng thật vẫn bị từ chối
        let mut h = record(FL_IN_USE, 3, 0, &[res_attr(ATTR_FILE_NAME, &fn_val(5, NS_WIN32, "x"))], 0x0303);
        h[510] ^= 0x55;
        assert!(!parse_record_linh_hoat(&mut h, 7).ok);
    }

    #[test]
    fn fixup_hong() {
        let a1 = res_attr(ATTR_FILE_NAME, &fn_val(5, NS_WIN32, "x"));
        let mut r = record(FL_IN_USE, 1, 0, &[a1], 0x0101);
        r[1022] ^= 0xFF; // corrupt the end-of-sector-2 marker (torn write) / phá dấu cuối sector 2 (viết dở)
        let info = parse_record(&mut r, 1);
        assert!(info.bad_fixup && !info.ok);
    }

    #[test]
    fn dir_and_unused() {
        let a = res_attr(ATTR_FILE_NAME, &fn_val(5, NS_WIN32_DOS, "THUMUC"));
        let mut r = record(FL_IN_USE | FL_DIR, 2, 0, &[a.clone()], 7);
        let i = parse_record(&mut r, 50);
        assert!(i.dir && i.in_use);
        assert_eq!(links(&i.names).len(), 1);
        let mut r2 = record(0, 2, 0, &[a], 7);
        let i2 = parse_record(&mut r2, 51);
        assert!(i2.ok && !i2.in_use && i2.names.is_empty());
    }

    #[test]
    fn attribute_list_and_extension() {
        // base record 200 has $ATTRIBUTE_LIST: FILE_NAME in 200 and in extension record 201
        // bản ghi gốc 200 có $ATTRIBUTE_LIST: FILE_NAME ở 200 và ở bản ghi phụ 201
        let mut al = al_entry(ATTR_FILE_NAME, (4u64 << 48) | 200);
        al.extend(al_entry(ATTR_FILE_NAME, (1u64 << 48) | 201));
        al.extend(al_entry(ATTR_DATA, (1u64 << 48) | 201));
        let base_fn = res_attr(ATTR_FILE_NAME, &fn_val(5, NS_WIN32, "goc.txt"));
        let mut b = record(FL_IN_USE, 4, 0, &[res_attr(ATTR_ATTRIBUTE_LIST, &al), base_fn], 3);
        let ib = parse_record(&mut b, 200);
        assert!(ib.has_attr_list && !ib.attr_list_nonres);
        assert_eq!(ib.al_entries, 3);
        assert_eq!(ib.al_fn_other, 1);
        assert_eq!(ib.al_fn_records, vec![(1u64 << 48) | 201]);
        // extension record: base points back to 200 (seq 4), carries one more hard link
        // bản ghi phụ: base trỏ về 200 (seq 4), mang thêm một liên kết cứng
        let ext_fn = res_attr(ATTR_FILE_NAME, &fn_val(77, NS_WIN32, "lien_ket_2.txt"));
        let mut e = record(FL_IN_USE, 1, (4u64 << 48) | 200, &[ext_fn], 3);
        let ie = parse_record(&mut e, 201);
        assert_eq!(ie.base & 0xFFFF_FFFF_FFFF, 200);
        assert_eq!(ie.base >> 48, 4);
        assert_eq!(ie.names.len(), 1);
        // non-resident list
        // danh sách không thường trú
        let mut c = record(FL_IN_USE, 1, 0, &[nonres_attr(ATTR_ATTRIBUTE_LIST, &[0x11, 0x01, 0x10, 0x00], 4096)], 3);
        let ic = parse_record(&mut c, 300);
        assert!(ic.has_attr_list && ic.attr_list_nonres);
        let at: Vec<_> = { attrs(&c).into_iter().map(|a| (a.typ, a.nonres)).collect() };
        assert_eq!(at, vec![(ATTR_ATTRIBUTE_LIST, true)]);
        let a = attrs(&c)[0];
        let (_, size, _, mp) = a.nonres_info().unwrap();
        assert_eq!(size, 4096);
        assert_eq!(decode_runs(mp), vec![(Some(0x10), 1)]);
    }

    #[test]
    fn hong_khong_hoang() {
        // garbage data must not crash the program
        // dữ liệu rác không được làm chương trình hỏng
        let mut r = vec![0xAAu8; 1024];
        r[0..4].copy_from_slice(b"FILE");
        let _ = parse_record(&mut r, 1);
        let mut z = vec![0u8; 1024];
        assert!(!parse_record(&mut z, 1).ok);
        assert!(decode_runs(&[0x99, 1, 2]).is_empty());
        assert!(parse_attr_list(&[1, 2, 3]).is_empty());
    }

}
