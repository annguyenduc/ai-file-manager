//! Mở lại các tab lần trước. Mỗi cửa sổ (một tiến trình) khi đóng ghi tab
//! của nó vào `<dữ liệu>\phien\cua_so_<ms>_<pid>.txt`; lần mở sau không có
//! thư mục truyền vào thì đọc nhóm tệp đóng cùng lúc (cách tệp mới nhất không
//! quá vài giây): tệp mới nhất mở lại ở cửa sổ này, các tệp khác mở cửa sổ
//! riêng (`--cua-so-moi --mo-phien <tệp>`). Thư mục không còn thì bỏ qua;
//! vị trí ảo (Trang chủ, Máy này) luôn giữ. Tệp đã đọc thì xoá.
//!
//! Cài đặt "Khi mở lại" (`mo_lai` trong `cai_dat.txt`): `tab_cu` (mặc định)
//! hoặc `trang_chu`.

use crate::dieu_khien::BoDieuKhien;
use crate::{du_lieu, CuaSo, DH};
use loi::vi_tri_ao;
use loi::TabPhien;
use slint::ComponentHandle;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const THU_MUC: &str = "phien";
const KHOA: &str = "mo_lai";
/// Các cửa sổ đóng cách nhau không quá ngần này (ms) thì coi là cùng một lần.
const CUNG_LUC_MS: u64 = 15_000;
const DAU: &str = "quanlytep-phien 1";

/// Ghi tab của một cửa sổ thành văn bản (mỗi tab một dòng, cột cách bằng Tab;
/// tên tệp Windows không chứa Tab, xuống dòng).
pub fn chuoi_phien(ds: &[TabPhien], hien: usize) -> String {
    let mut s = format!("{DAU}\nhien\t{hien}\n");
    for t in ds {
        let phai = t.phai.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        s.push_str(&format!("tab\t{}\t{}\t{}\n", t.hoat_dong, t.trai.to_string_lossy(), phai));
    }
    s
}

/// Đọc lại văn bản của [`chuoi_phien`]. Dòng hỏng thì bỏ.
pub fn doc_phien(van_ban: &str) -> (Vec<TabPhien>, usize) {
    let mut ds = Vec::new();
    let mut hien = 0;
    let mut dong = van_ban.lines();
    if dong.next().map(str::trim) != Some(DAU) {
        return (ds, 0);
    }
    for d in dong {
        let cot: Vec<&str> = d.split('\t').collect();
        match cot.as_slice() {
            ["hien", so] => hien = so.trim().parse().unwrap_or(0),
            ["tab", hd, trai, phai @ ..] if !trai.is_empty() => ds.push(TabPhien {
                trai: PathBuf::from(trai),
                phai: phai.first().filter(|p| !p.is_empty()).map(PathBuf::from),
                hoat_dong: hd.trim().parse::<usize>().unwrap_or(0).min(1),
            }),
            _ => {}
        }
    }
    (ds, hien)
}

/// Bỏ tab có thư mục không còn (ngăn phải không còn thì tắt chia đôi); vị trí
/// ảo luôn giữ. Tab đang xem bị bỏ thì xem tab đứng trước nó.
pub fn bo_thu_muc_mat(ds: Vec<TabPhien>, hien: usize, con: impl Fn(&Path) -> bool) -> (Vec<TabPhien>, usize) {
    let giu = |d: &Path| vi_tri_ao::cua(d).is_some() || con(d);
    let mut ra = Vec::new();
    let mut hien_moi = 0;
    for (i, mut t) in ds.into_iter().enumerate() {
        if !giu(&t.trai) {
            continue;
        }
        if t.phai.as_deref().is_some_and(|p| !giu(p)) {
            t.phai = None;
            t.hoat_dong = 0;
        }
        if i <= hien {
            hien_moi = ra.len();
        }
        ra.push(t);
    }
    (ra, hien_moi)
}

/// Tên tệp phiên: thời điểm đóng (ms) và số tiến trình.
fn ten_tep(ms: u64, pid: u32) -> String {
    format!("cua_so_{ms:013}_{pid}.txt")
}

fn ms_cua(ten: &str) -> Option<u64> {
    ten.strip_prefix("cua_so_")?.split('_').next()?.parse().ok()
}

/// Nhóm tệp đóng cùng lúc với tệp mới nhất (mới nhất đứng đầu).
pub fn nhom_moi_nhat(mut cac: Vec<(u64, PathBuf)>) -> Vec<PathBuf> {
    cac.sort_by(|a, b| b.0.cmp(&a.0));
    let Some(&(moi, _)) = cac.first() else { return Vec::new() };
    cac.into_iter().take_while(|(ms, _)| moi - ms <= CUNG_LUC_MS).map(|(_, d)| d).collect()
}

fn bay_gio_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Cài đặt "Khi mở lại": true là mở lại các tab lần trước.
pub fn mo_lai_tab() -> bool {
    du_lieu::doc_cai_dat(KHOA).as_deref() != Some("trang_chu")
}

/// Đổi cài đặt từ bảng Cài đặt (1 = mở lại tab cũ, 0 = Trang chủ).
pub fn doi_cai_dat(ui: &CuaSo, gia_tri: i32) {
    let bat = gia_tri != 0;
    ui.global::<DH>().set_mo_lai_tab(bat);
    if let Err(e) = du_lieu::ghi_cai_dat(KHOA, if bat { "tab_cu" } else { "trang_chu" }) {
        eprintln!("phien: không ghi được cài đặt: {e}");
    }
}

/// Ghi tab của cửa sổ này khi đóng (chỉ khi có thư mục dữ liệu).
pub fn luu(bo: &BoDieuKhien) {
    let Some(thu_muc) = du_lieu::duong(THU_MUC) else { return };
    let (ds, hien) = bo.trang_thai.borrow().phien();
    if ds.is_empty() {
        return;
    }
    let tep = thu_muc.join(ten_tep(bay_gio_ms(), std::process::id()));
    let ket_qua = std::fs::create_dir_all(&thu_muc).and_then(|_| std::fs::write(&tep, chuoi_phien(&ds, hien)));
    if let Err(e) = ket_qua {
        eprintln!("phien: không ghi được {}: {e}", tep.display());
    }
}

/// Áp một tệp phiên vào cửa sổ này (bỏ thư mục không còn). Trả số tab đã mở.
pub fn ap_tep(bo: &BoDieuKhien, tep: &Path) -> usize {
    let Ok(van_ban) = std::fs::read_to_string(tep) else { return 0 };
    let _ = std::fs::remove_file(tep);
    let (ds, hien) = doc_phien(&van_ban);
    let (ds, hien) = bo_thu_muc_mat(ds, hien, Path::is_dir);
    if ds.is_empty() {
        return 0;
    }
    let cac_yeu_cau = bo.sua(|t| t.ap_phien(&ds, hien));
    for yc in cac_yeu_cau {
        bo.chay(yc);
    }
    bo.dat_lai_hang();
    bo.dong_bo();
    ds.len()
}

/// Lần mở đầu không có thư mục truyền vào: mở lại tab của lần trước (nếu cài
/// đặt cho phép). Các cửa sổ khác cùng lần đóng thì mở thành cửa sổ riêng.
pub fn khoi_phuc(bo: &BoDieuKhien) {
    if !mo_lai_tab() {
        return;
    }
    let Some(thu_muc) = du_lieu::duong(THU_MUC) else { return };
    let Ok(doc) = std::fs::read_dir(&thu_muc) else { return };
    let cac: Vec<(u64, PathBuf)> = doc
        .filter_map(Result::ok)
        .filter_map(|m| {
            let ten = m.file_name().to_string_lossy().into_owned();
            ms_cua(&ten).map(|ms| (ms, m.path()))
        })
        .collect();
    let nhom = nhom_moi_nhat(cac.clone());
    // Tệp cũ hơn nhóm (lần đóng trước nữa) không dùng tới: xoá cho gọn.
    for (_, d) in &cac {
        if !nhom.contains(d) {
            let _ = std::fs::remove_file(d);
        }
    }
    let Some((dau, con)) = nhom.split_first() else { return };
    ap_tep(bo, dau);
    for tep in con {
        crate::mot_cua_so::mo_cua_so_phien(bo, tep);
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    fn tab(trai: &str, phai: Option<&str>, hd: usize) -> TabPhien {
        TabPhien { trai: PathBuf::from(trai), phai: phai.map(PathBuf::from), hoat_dong: hd }
    }

    #[test]
    fn ghi_doc_hai_chieu() {
        let ds = vec![
            tab(r"C:\Dự án\Bản vẽ", None, 0),
            tab(&vi_tri_ao::MAY_NAY.to_string(), Some(r"\\may\chia se"), 1),
            tab(r"D:\a b", None, 0),
        ];
        let s = chuoi_phien(&ds, 1);
        assert_eq!(doc_phien(&s), (ds, 1));
        assert_eq!(doc_phien("rác\ntab\t0\tC:\\x\t\n"), (Vec::new(), 0));
        assert_eq!(doc_phien(&format!("{DAU}\nhien\t0\ntab\t0\t\t\nhong\n")), (Vec::new(), 0));
    }

    #[test]
    fn bo_thu_muc_khong_con() {
        let con = |d: &Path| !d.to_string_lossy().contains("mat");
        let ds = vec![tab(r"C:\a", None, 0), tab(r"C:\mat", None, 0), tab(r"C:\b", Some(r"C:\mat2"), 1), tab(vi_tri_ao::TRANG_CHU, None, 0)];
        let (ra, hien) = bo_thu_muc_mat(ds.clone(), 1, con);
        assert_eq!(ra, vec![tab(r"C:\a", None, 0), tab(r"C:\b", None, 0), tab(vi_tri_ao::TRANG_CHU, None, 0)]);
        // Tab đang xem bị bỏ: xem tab đứng trước nó.
        assert_eq!(hien, 0);
        assert_eq!(bo_thu_muc_mat(ds.clone(), 2, con).1, 1);
        assert_eq!(bo_thu_muc_mat(ds, 3, con).1, 2);
        assert_eq!(bo_thu_muc_mat(vec![tab(r"C:\mat", None, 0)], 0, con), (Vec::new(), 0));
    }

    #[test]
    fn nhom_cua_so_dong_cung_luc() {
        let tep = |ms: u64| (ms, PathBuf::from(ten_tep(ms, 7)));
        assert_eq!(ms_cua(&ten_tep(1234, 99)), Some(1234));
        assert_eq!(ms_cua("khac.txt"), None);
        let nhom = nhom_moi_nhat(vec![tep(1_000), tep(100_000), tep(95_000), tep(80_000)]);
        assert_eq!(nhom, vec![PathBuf::from(ten_tep(100_000, 7)), PathBuf::from(ten_tep(95_000, 7))]);
        assert!(nhom_moi_nhat(Vec::new()).is_empty());
    }

    #[test]
    fn luu_va_doc_tren_dia() {
        // Thư mục tạm riêng, không đụng dữ liệu thật của ứng dụng.
        let goc = std::env::temp_dir().join(format!("qlt_phien_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&goc);
        std::fs::create_dir_all(goc.join("con")).unwrap();
        let ds = vec![tab(&goc.join("con").to_string_lossy(), None, 0), tab(&goc.join("da_xoa").to_string_lossy(), None, 0)];
        let tep = goc.join(ten_tep(5, 1));
        std::fs::write(&tep, chuoi_phien(&ds, 1)).unwrap();
        let (doc, hien) = doc_phien(&std::fs::read_to_string(&tep).unwrap());
        let (doc, hien) = bo_thu_muc_mat(doc, hien, Path::is_dir);
        assert_eq!(doc, vec![ds[0].clone()]);
        assert_eq!(hien, 0);
        let _ = std::fs::remove_dir_all(&goc);
    }
}
