//! Reconcile the held index with a freshly taken FSCTL_ENUM_USN_DATA snapshot.
//! Counts only, never keeps or prints names: names are compared by hash.
//! Đối chiếu chỉ mục đang giữ với một lần FSCTL_ENUM_USN_DATA mới chụp.
//! Chỉ đếm, không giữ hay in tên: tên được so bằng băm.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use crate::bang::{bam, utf16_sang_utf8, MucSo, IDX, SO_HE_THONG};
use crate::nhat_ky::{tach_lo, TT_THU_MUC};
use crate::win::*;

/// Snapshot ENUM_USN_DATA for the whole drive (needs drive read access). Returns the list and the time (seconds).
/// Chụp ENUM_USN_DATA cả ổ (cần quyền đọc ổ). Trả danh sách và thời gian (giây).
pub fn chup_enum(h: &H) -> Result<(Vec<MucSo>, f64), u32> {
    let t = Instant::now();
    let mut vao = [0u8; 24];
    vao[16..24].copy_from_slice(&i64::MAX.to_le_bytes());
    let mut dem = Dem::moi(1 << 20);
    let mut ra = Vec::with_capacity(1 << 20);
    loop {
        let n = match ioctl(h, FSCTL_ENUM_USN_DATA, &vao, dem.b()) {
            Ok(n) => n,
            Err(ERROR_HANDLE_EOF) => break,
            Err(e) => return Err(e),
        };
        if n <= 8 {
            break;
        }
        let (ke, ds) = tach_lo(&dem.b()[..n]);
        for r in ds {
            ra.push(MucSo { frn: r.frn, cha: r.cha & IDX, bam_ten: bam(&utf16_sang_utf8(&r.ten)), tm: r.thuoc_tinh & TT_THU_MUC != 0 });
        }
        vao[0..8].copy_from_slice(&ke.to_le_bytes());
    }
    Ok((ra, t.elapsed().as_secs_f64()))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KetQuaSoKhop {
    pub tong_chi_muc: u64,
    pub tong_enum: u64,
    pub chung: u64,
    pub chi_chi_muc: u64,
    pub chi_enum: u64,
    /// In `chi_enum`: system records (< 24) and entries in the $Extend tree (deliberately left out of the index).
    /// Trong `chi_enum`: bản ghi hệ thống (< 24) và mục thuộc cây $Extend (chỉ mục cố ý bỏ).
    pub chi_enum_he_thong: u64,
    pub chi_enum_extend: u64,
    pub lech_ten: u64,
    pub lech_cha: u64,
    pub lech_ca_hai: u64,
    pub lech_tm: u64,
    /// ENUM returns a hard link other than the index's primary link, but it is still in the index.
    /// ENUM trả một liên kết cứng khác liên kết chính của chỉ mục nhưng vẫn có trong chỉ mục.
    pub khop_lien_ket_phu: u64,
    /// Files changed during the snapshot (in the journal between start and finish), not compared.
    /// Tệp đổi trong lúc chụp (có trong nhật ký giữa lúc bắt đầu và lúc xong), không đem ra so.
    pub bo_qua_doi_trong_luc_chup: u64,
    /// Full hard-link set reconciliation (ENUM gives only one name per record, so
    /// compared against the raw-read MFT). Source: "mft" or "khong_so".
    /// Đối chiếu đủ tập liên kết cứng (ENUM chỉ cho một tên mỗi bản ghi, nên
    /// so với MFT đọc thô). Nguồn: "mft" hoặc "khong_so".
    pub lk_nguon: String,
    /// Number of records with >= 2 links (in the index or the MFT) whose link sets were compared.
    /// Số bản ghi có >= 2 liên kết (ở chỉ mục hoặc MFT) đã so tập liên kết.
    pub lk_ban_ghi_so: u64,
    pub lk_ban_ghi_lech: u64,
    /// Links in the index that the MFT does not have.
    /// Liên kết có trong chỉ mục mà MFT không có.
    pub lk_thua: u64,
    /// Links in the MFT that the index does not have.
    /// Liên kết có trong MFT mà chỉ mục không có.
    pub lk_thieu: u64,
    /// Differs from the on-disk MFT but matches the newest record (FSCTL): the disk was not yet written, not counted as a mismatch.
    /// Lệch so với MFT trên đĩa nhưng khớp bản ghi mới nhất (FSCTL): đĩa chưa ghi kịp, không tính lệch.
    pub lk_khop_sau_doc_lai: u64,
    pub lk_bo_qua_doi_trong_luc_chup: u64,
}

impl KetQuaSoKhop {
    /// Total real mismatches (excluding what the index deliberately leaves out). Includes
    /// directory/file mismatches and extra/missing hard links (one record may count several times).
    /// Tổng số lệch thật (không tính phần chỉ mục cố ý bỏ). Gồm cả lệch thư
    /// mục/tệp và liên kết cứng thừa/thiếu (một bản ghi có thể góp nhiều lần).
    pub fn tong_lech(&self) -> u64 {
        self.chi_chi_muc + (self.chi_enum - self.chi_enum_he_thong - self.chi_enum_extend) + self.lech_ten + self.lech_cha + self.lech_ca_hai + self.lech_tm + self.lk_thua + self.lk_thieu
    }

    pub fn ty_le_lech(&self) -> f64 {
        if self.tong_enum == 0 {
            0.0
        } else {
            self.tong_lech() as f64 * 100.0 / self.tong_enum as f64
        }
    }

    /// "key=value" text (no file names).
    /// Văn bản "khoá=giá trị" (không có tên tệp).
    pub fn van_ban(&self) -> String {
        let pt = |n: u64| if self.tong_enum == 0 { 0.0 } else { n as f64 * 100.0 / self.tong_enum as f64 };
        format!(
            "tong_chi_muc={}\ntong_enum={}\nchung={}\nchi_trong_chi_muc={} ({:.4}%)\nchi_trong_enum={} ({:.4}%; trong do he_thong<24={} cay_$Extend={})\nlech_ten={} ({:.4}%)\nlech_cha={} ({:.4}%)\nlech_ca_ten_va_cha={}\nlech_thu_muc_hay_tep={}\nkhop_qua_lien_ket_cung_khac={}\nbo_qua_vi_doi_trong_luc_chup={}\nlien_ket_cung_nguon_so={}\nlien_ket_cung_ban_ghi_da_so={}\nlien_ket_cung_ban_ghi_lech={}\nlien_ket_cung_thua_trong_chi_muc={}\nlien_ket_cung_thieu_trong_chi_muc={}\nlien_ket_cung_khop_sau_doc_lai_fsctl={}\nlien_ket_cung_bo_qua_vi_doi={}\nTONG_LECH={} ({:.4}% so voi ENUM; gom lech_thu_muc_hay_tep va lien_ket_cung thua+thieu)\n",
            self.tong_chi_muc,
            self.tong_enum,
            self.chung,
            self.chi_chi_muc,
            pt(self.chi_chi_muc),
            self.chi_enum,
            pt(self.chi_enum),
            self.chi_enum_he_thong,
            self.chi_enum_extend,
            self.lech_ten,
            pt(self.lech_ten),
            self.lech_cha,
            pt(self.lech_cha),
            self.lech_ca_hai,
            self.lech_tm,
            self.khop_lien_ket_phu,
            self.bo_qua_doi_trong_luc_chup,
            if self.lk_nguon.is_empty() { "khong_so" } else { &self.lk_nguon },
            self.lk_ban_ghi_so,
            self.lk_ban_ghi_lech,
            self.lk_thua,
            self.lk_thieu,
            self.lk_khop_sau_doc_lai,
            self.lk_bo_qua_doi_trong_luc_chup,
            self.tong_lech(),
            self.ty_le_lech()
        )
    }
}

/// Compare two lists by file ID. `phu`: the index's secondary hard links.
/// `bo_qua`: file IDs changed during the snapshot. `trong_extend(cha)`: directory in the
/// $Extend tree (the index deliberately leaves out everything under this tree).
/// So hai danh sách theo mã tệp. `phu`: các liên kết cứng phụ của chỉ mục.
/// `bo_qua`: mã tệp đổi trong lúc chụp. `trong_extend(cha)`: thư mục thuộc cây
/// $Extend (chỉ mục cố ý bỏ mọi mục dưới cây này).
pub fn so_sanh(mut cm: Vec<MucSo>, phu: &HashMap<u64, Vec<(u64, u64)>>, mut en: Vec<MucSo>, bo_qua: &HashSet<u64>, trong_extend: impl Fn(u64) -> bool) -> KetQuaSoKhop {
    cm.sort_unstable_by_key(|m| m.frn);
    cm.dedup_by_key(|m| m.frn);
    en.sort_unstable_by_key(|m| m.frn);
    en.dedup_by_key(|m| m.frn);
    let mut k = KetQuaSoKhop::default();
    let bo = |f: u64| bo_qua.contains(&f);
    let bo_cm = cm.iter().filter(|m| bo(m.frn)).count() as u64;
    let bo_en = en.iter().filter(|m| bo(m.frn) && cm.binary_search_by_key(&m.frn, |x| x.frn).is_err()).count() as u64;
    k.bo_qua_doi_trong_luc_chup = bo_cm + bo_en;
    cm.retain(|m| !bo(m.frn));
    en.retain(|m| !bo(m.frn));
    k.tong_chi_muc = cm.len() as u64;
    k.tong_enum = en.len() as u64;
    let (mut i, mut j) = (0usize, 0usize);
    while i < cm.len() || j < en.len() {
        let a = cm.get(i);
        let b = en.get(j);
        match (a, b) {
            (Some(x), Some(y)) if x.frn == y.frn => {
                k.chung += 1;
                if x.tm != y.tm {
                    k.lech_tm += 1;
                }
                if !(x.cha == y.cha && x.bam_ten == y.bam_ten) {
                    if phu.get(&x.frn).is_some_and(|p| p.iter().any(|&(c, h)| c == y.cha && h == y.bam_ten)) {
                        k.khop_lien_ket_phu += 1;
                    } else if x.cha == y.cha {
                        k.lech_ten += 1;
                    } else if x.bam_ten == y.bam_ten {
                        k.lech_cha += 1;
                    } else {
                        k.lech_ca_hai += 1;
                    }
                }
                i += 1;
                j += 1;
            }
            (Some(x), Some(y)) if x.frn < y.frn => {
                k.chi_chi_muc += 1;
                i += 1;
            }
            (Some(_), None) => {
                k.chi_chi_muc += 1;
                i += 1;
            }
            (_, Some(y)) => {
                k.chi_enum += 1;
                if (y.frn & IDX) < SO_HE_THONG as u64 {
                    k.chi_enum_he_thong += 1;
                } else if trong_extend(y.cha) {
                    k.chi_enum_extend += 1;
                }
                j += 1;
            }
            (None, None) => break,
        }
    }
    k
}

/// Link-set mismatch of one record: (file ID, extra count in the index, missing count).
/// Lệch tập liên kết của một bản ghi: (mã tệp, số thừa trong chỉ mục, số thiếu).
pub type LechLienKet = (u64, u64, u64);

/// Compare link sets (parent, name hash) by file ID: `cm` from the index, `mft` from the raw
/// read. A key present on one side but not the other counts as an empty set on the other side.
/// Returns (records compared, records skipped because they changed during the snapshot, mismatched records).
/// So tập liên kết (cha, băm tên) theo mã tệp: `cm` của chỉ mục, `mft` đọc
/// thô. Khoá có ở một bên mà không có ở bên kia coi như tập rỗng ở bên kia.
/// Trả (số bản ghi đã so, số bỏ qua vì đổi trong lúc chụp, các bản ghi lệch).
pub fn so_sanh_lien_ket(cm: &HashMap<u64, Vec<(u64, u64)>>, mft: &HashMap<u64, Vec<(u64, u64)>>, bo_qua: &HashSet<u64>) -> (u64, u64, Vec<LechLienKet>) {
    let mut khoa: Vec<u64> = cm.keys().chain(mft.keys()).copied().collect();
    khoa.sort_unstable();
    khoa.dedup();
    let rong = Vec::new();
    let (mut so, mut bo) = (0u64, 0u64);
    let mut lech = Vec::new();
    for f in khoa {
        if bo_qua.contains(&f) {
            bo += 1;
            continue;
        }
        so += 1;
        let (a, b) = (cm.get(&f).unwrap_or(&rong), mft.get(&f).unwrap_or(&rong));
        let (thua, thieu) = hieu_tap(a, b);
        if thua + thieu > 0 {
            lech.push((f, thua, thieu));
        }
    }
    (so, bo, lech)
}

/// (number of elements of `a` not in `b`, number of elements of `b` not in `a`).
/// (số phần tử của `a` không có trong `b`, số phần tử của `b` không có trong `a`).
pub fn hieu_tap(a: &[(u64, u64)], b: &[(u64, u64)]) -> (u64, u64) {
    let thua = a.iter().filter(|x| !b.contains(x)).count() as u64;
    let thieu = b.iter().filter(|x| !a.contains(x)).count() as u64;
    (thua, thieu)
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    fn m(idx: u64, seq: u64, cha: u64, ten: &str, tm: bool) -> MucSo {
        MucSo { frn: (seq << 48) | idx, cha, bam_ten: bam(ten.as_bytes()), tm }
    }

    #[test]
    fn dem_dung_cac_loai_lech() {
        let cm = vec![
            m(30, 1, 5, "a", true),
            m(31, 1, 30, "b.txt", false),
            m(32, 1, 30, "c.txt", false), // only in the index / chỉ trong chỉ mục
            m(33, 1, 30, "d.txt", false), // name mismatch / lệch tên
            m(34, 1, 30, "e.txt", false), // parent mismatch / lệch cha
            m(35, 1, 30, "x.dll", false), // ENUM returns a secondary link / ENUM trả liên kết phụ
            m(36, 2, 30, "doi.txt", false), // changed during the snapshot / đổi trong lúc chụp
        ];
        let en = vec![
            m(30, 1, 5, "a", true),
            m(31, 1, 30, "b.txt", false),
            m(33, 1, 30, "D.txt", false),
            m(34, 1, 5, "e.txt", false),
            m(35, 1, 40, "y.dll", false),
            m(36, 2, 5, "khac.txt", false),
            m(37, 1, 30, "moi.txt", false), // only in ENUM / chỉ trong ENUM
            m(9, 9, 5, "$Secure", false),   // system / hệ thống
            m(50, 1, 11, "$UsnJrnl", false), // under $Extend / dưới $Extend
            m(51, 1, 40, "000000001234", false), // deep in the $Extend tree ($Extend\$Deleted) / sâu trong cây $Extend ($Extend\$Deleted)
        ];
        let mut phu = HashMap::new();
        phu.insert((1u64 << 48) | 35, vec![(40u64, bam(b"y.dll"))]);
        let bo: HashSet<u64> = [(2u64 << 48) | 36].into_iter().collect();
        let k = so_sanh(cm, &phu, en, &bo, |c| c == 11 || c == 40);
        assert_eq!(k.tong_chi_muc, 6);
        assert_eq!(k.tong_enum, 9);
        assert_eq!(k.chung, 5);
        assert_eq!(k.chi_chi_muc, 1);
        assert_eq!(k.chi_enum, 4);
        assert_eq!(k.chi_enum_he_thong, 1);
        assert_eq!(k.chi_enum_extend, 2);
        assert_eq!(k.lech_ten, 1);
        assert_eq!(k.lech_cha, 1);
        assert_eq!(k.khop_lien_ket_phu, 1);
        assert_eq!(k.bo_qua_doi_trong_luc_chup, 1);
        assert_eq!(k.tong_lech(), 4);
        let v = k.van_ban();
        assert!(v.contains("TONG_LECH=4"));
        assert!(!v.contains(".txt"), "không có tên tệp trong báo cáo");
    }

    #[test]
    fn lech_thu_muc_tinh_vao_tong() {
        let cm = vec![m(30, 1, 5, "a", true)];
        let en = vec![m(30, 1, 5, "a", false)];
        let k = so_sanh(cm, &HashMap::new(), en, &HashSet::new(), |_| false);
        assert_eq!(k.lech_tm, 1);
        assert_eq!(k.tong_lech(), 1);
        assert!(k.van_ban().contains("TONG_LECH=1 "));
    }

    #[test]
    fn so_du_tap_lien_ket_cung() {
        let l = |c: u64, t: &str| (c, bam(t.as_bytes()));
        let f = |idx: u64| (1u64 << 48) | idx;
        let mut cm = HashMap::new();
        let mut mft = HashMap::new();
        // full match, different order
        // khớp đủ, khác thứ tự
        cm.insert(f(100), vec![l(30, "x.dll"), l(40, "y.dll")]);
        mft.insert(f(100), vec![l(40, "y.dll"), l(30, "x.dll")]);
        // index missing one link (keeps only the primary link)
        // chỉ mục thiếu một liên kết (chỉ giữ liên kết chính)
        cm.insert(f(101), vec![l(30, "a.dll")]);
        mft.insert(f(101), vec![l(30, "a.dll"), l(41, "a.dll"), l(42, "b.dll")]);
        // index still has a removed link
        // chỉ mục còn liên kết đã gỡ
        cm.insert(f(102), vec![l(30, "c.dll"), l(43, "c.dll")]);
        mft.insert(f(102), vec![l(30, "c.dll")]);
        // record no longer in the MFT: every link in the index is extra
        // bản ghi không còn trong MFT: mọi liên kết của chỉ mục là thừa
        cm.insert(f(103), vec![l(30, "d.dll"), l(44, "d.dll")]);
        // changed during the snapshot: skipped
        // đổi trong lúc chụp: bỏ qua
        cm.insert(f(104), vec![l(30, "e.dll"), l(45, "e.dll")]);
        let bo: HashSet<u64> = [f(104)].into_iter().collect();
        let (so, bq, lech) = so_sanh_lien_ket(&cm, &mft, &bo);
        assert_eq!((so, bq), (4, 1));
        let thua: u64 = lech.iter().map(|x| x.1).sum();
        let thieu: u64 = lech.iter().map(|x| x.2).sum();
        assert_eq!(lech.len(), 3);
        assert_eq!((thua, thieu), (3, 2));
        let mut k = KetQuaSoKhop { lk_thua: thua, lk_thieu: thieu, lk_nguon: "mft".into(), ..Default::default() };
        assert_eq!(k.tong_lech(), 5);
        k.tong_enum = 10;
        let v = k.van_ban();
        assert!(v.contains("lien_ket_cung_thua_trong_chi_muc=3") && v.contains("lien_ket_cung_thieu_trong_chi_muc=2"));
        assert!(!v.contains(".dll"));
    }

    #[test]
    fn trung_khop_hoan_toan() {
        let a = vec![m(30, 1, 5, "a", true), m(31, 3, 30, "b", false)];
        let k = so_sanh(a.clone(), &HashMap::new(), a, &HashSet::new(), |_| false);
        assert_eq!(k.tong_lech(), 0);
        assert_eq!(k.ty_le_lech(), 0.0);
    }
}
