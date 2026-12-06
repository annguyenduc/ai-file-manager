//! Unit tests on a fake in-memory tree: matching, save/load, applying changes.
//! Does not touch real drives, except the temp save file in `ung_dung/thu_nghiem/tam_kiem_thu/tim/`.
//! Kiểm thử đơn vị trên cây giả trong bộ nhớ: so khớp, lưu nạp, áp thay đổi.
//! Không đụng tới ổ đĩa thật, trừ tệp lưu tạm trong `ung_dung/thu_nghiem/tam_kiem_thu/tim/`.

use crate::ap_dung::{ket_thuc, so_khop, NguCanh};
use crate::cay::Cay;
use crate::gap::tach_tu;
use crate::liet_ke::LietKe;
use crate::tim_kiem::{chon_dau, quet};

/// A fake folder: (name, is folder, file ID, children).
/// Một thư mục giả: (tên, là thư mục, mã tệp, con).
struct Nut(&'static str, bool, u64, Vec<Nut>);

fn lk_cua(con: &[Nut]) -> LietKe {
    let mut lk = LietKe::default();
    for n in con {
        lk.them(n.0, n.1, false, n.2);
    }
    lk
}

/// Build the tree from a description via the real update path (so_khop layer by layer).
/// Dựng cây từ mô tả bằng đúng đường cập nhật (so_khop từng lớp).
fn dung(goc: Vec<Nut>) -> Cay {
    let mut c = Cay::moi("X:\\gia", 1);
    let mut nc = NguCanh::default();
    so_khop(&mut c, 0, &lk_cua(&goc), true, &mut nc);
    // Walk layer by layer: pair new folders with the description by file ID.
    // Duyệt theo lớp: ghép thư mục mới với mô tả theo mã tệp.
    let mut tat_ca: Vec<&Nut> = Vec::new();
    fn gom<'a>(v: &'a [Nut], ra: &mut Vec<&'a Nut>) {
        for n in v {
            ra.push(n);
            gom(&n.3, ra);
        }
    }
    gom(&goc, &mut tat_ca);
    while !nc.cho.is_empty() {
        for (x, frn) in std::mem::take(&mut nc.cho) {
            let nut = tat_ca.iter().find(|n| n.1 && n.2 == frn).expect("mã tệp có trong mô tả");
            so_khop(&mut c, x, &lk_cua(&nut.3), true, &mut nc);
        }
    }
    ket_thuc(&mut c, &mut nc);
    c.xay_lai()
}

fn mau() -> Cay {
    dung(vec![
        Nut("Báo cáo", true, 10, vec![
            Nut("Báo cáo tiến độ 2026.docx", false, 0, vec![]),
            Nut("bien ban.pdf", false, 0, vec![]),
            Nut("Ảnh", true, 11, vec![Nut("IMG_0001.JPG", false, 0, vec![])]),
        ]),
        Nut("README.md", false, 0, vec![]),
        Nut("Tài liệu", true, 12, vec![Nut("Tiến độ tổng.xlsx", false, 0, vec![])]),
    ])
}

fn tim(c: &Cay, q: &str) -> Vec<String> {
    let v = chon_dau(quet(c, &tach_tu(q)), 100);
    v.iter().map(|t| c.duong_cua_muc(t.e)).collect()
}

#[test]
fn so_khop_khong_phan_biet_hoa_thuong_va_dau() {
    let c = mau();
    assert_eq!(c.so_song, 8);
    assert_eq!(tim(&c, "readme"), vec!["X:\\gia\\README.md"]);
    assert_eq!(tim(&c, "ẢNH"), vec!["X:\\gia\\Báo cáo\\Ảnh"]);
    // "tien do" matches both files, shorter name first.
    // "tien do" khớp cả hai tệp, tên ngắn trước.
    assert_eq!(
        tim(&c, "TIEN DO"),
        vec!["X:\\gia\\Tài liệu\\Tiến độ tổng.xlsx", "X:\\gia\\Báo cáo\\Báo cáo tiến độ 2026.docx"]
    );
    assert!(tim(&c, "không có").is_empty());
    assert!(tim(&c, "   ").is_empty());
}

#[test]
fn nhieu_tu_phai_du_va_thu_muc_truoc() {
    let c = mau();
    assert_eq!(tim(&c, "2026 tiến"), vec!["X:\\gia\\Báo cáo\\Báo cáo tiến độ 2026.docx"]);
    assert!(tim(&c, "tiến 2027").is_empty());
    // "bao" matches folder "Báo cáo" and file "Báo cáo tiến độ..."; the folder ranks first even though file "bien ban" does not match.
    // "bao" khớp thư mục "Báo cáo" và tệp "Báo cáo tiến độ..."; thư mục đứng đầu dù tệp "bien ban" không khớp.
    let r = tim(&c, "bao");
    assert_eq!(r[0], "X:\\gia\\Báo cáo");
    assert_eq!(r.len(), 2);
}

#[test]
fn gioi_han_va_tong_so() {
    let c = mau();
    let v = quet(&c, &tach_tu("."));
    assert_eq!(v.len(), 5); // 5 files with a dot / 5 tệp có dấu chấm
    assert_eq!(chon_dau(v.clone(), 2).len(), 2);
    assert!(chon_dau(v, 0).is_empty());
}

#[test]
fn luu_roi_nap_giu_nguyen() {
    let c = mau();
    let thu_muc = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("thu_nghiem").join("tam_kiem_thu").join("tim").join("don_vi");
    std::fs::create_dir_all(&thu_muc).unwrap();
    let tep = thu_muc.join("luu_nap.tim");
    let mut c2 = c.clone();
    c2.ma_nk = 0xABCD;
    c2.usn = 123456;
    crate::luu::ghi(&c2, &tep).unwrap();
    let n = crate::luu::nap(&tep).unwrap();
    assert_eq!(n.goc, "X:\\gia");
    assert_eq!((n.ma_nk, n.usn, n.so_song), (0xABCD, 123456, 8));
    assert_eq!(n.blob, c.blob);
    assert_eq!(n.gap, c.gap);
    assert_eq!(n.vt_gap, c.vt_gap);
    assert_eq!(tim(&n, "tien do"), tim(&c, "tien do"));
    assert_eq!(n.tim_frn(11), c.tim_frn(11));
    // A truncated file or wrong signature reports an error, no crash.
    // Tệp cụt hoặc sai dấu thì báo lỗi, không đổ.
    let byte = std::fs::read(&tep).unwrap();
    std::fs::write(&tep, &byte[..byte.len() - 3]).unwrap();
    assert!(crate::luu::nap(&tep).is_err());
    let mut hong = byte.clone();
    hong[0] = b'Z';
    std::fs::write(&tep, &hong).unwrap();
    assert!(crate::luu::nap(&tep).is_err());
    // Out-of-range index: must be caught.
    // Chỉ số trỏ ra ngoài: phải bị bắt.
    let mut hong = byte;
    let vt_cha = 64 + 8 + 8 * 4; // signature + header + root string "X:\gia" padded to 8 + vt_ten of 8 entries / dấu + đầu + chuỗi gốc "X:\gia" đệm 8 + vt_ten của 8 mục
    hong[vt_cha..vt_cha + 4].copy_from_slice(&999u32.to_le_bytes());
    std::fs::write(&tep, &hong).unwrap();
    assert!(crate::luu::nap(&tep).is_err());
    std::fs::remove_file(&tep).unwrap();
}

/// Re-list one folder with a new listing, as when the journal reports that folder changed.
/// Liệt kê lại một thư mục với danh sách mới, như khi nhật ký báo thư mục đó có đổi.
fn ap(c: &mut Cay, ds: Vec<(u32, LietKe)>) -> NguCanh {
    let mut nc = NguCanh::default();
    for (x, lk) in &ds {
        so_khop(c, *x, lk, true, &mut nc);
    }
    let cho = std::mem::take(&mut nc.cho);
    for (x, _) in cho {
        so_khop(c, x, &LietKe::default(), true, &mut nc); // new empty folder / thư mục mới rỗng
    }
    ket_thuc(c, &mut nc);
    nc
}

#[test]
fn ap_tao_xoa_doi_ten_tep() {
    let mut c = mau();
    let x_tl = c.tim_frn(12).unwrap();
    // Create a new file, rename "Tiến độ tổng.xlsx".
    // Tạo tệp mới, đổi tên "Tiến độ tổng.xlsx".
    let mut lk = LietKe::default();
    lk.them("Tiến độ tổng (bản 2).xlsx", false, false, 0);
    lk.them("ghi chú.txt", false, false, 0);
    let nc = ap(&mut c, vec![(x_tl, lk)]);
    assert_eq!((nc.so_them, nc.so_bot), (2, 1));
    assert_eq!(tim(&c, "ghi chu"), vec!["X:\\gia\\Tài liệu\\ghi chú.txt"]);
    assert_eq!(tim(&c, "tong"), vec!["X:\\gia\\Tài liệu\\Tiến độ tổng (bản 2).xlsx"]);
    // Delete everything.
    // Xoá hết.
    ap(&mut c, vec![(x_tl, LietKe::default())]);
    assert!(tim(&c, "ghi chu").is_empty());
    assert!(tim(&c, "tong").is_empty());
    assert_eq!(c.so_song, c.dem_song().0);
}

#[test]
fn ap_doi_ten_va_chuyen_thu_muc_giu_nhanh() {
    let mut c = mau();
    // Rename "Báo cáo" (ID 10) to "Bao cao cu": re-list the root.
    // Đổi tên "Báo cáo" (mã 10) thành "Bao cao cu": liệt kê lại gốc.
    let mut lk = LietKe::default();
    lk.them("Bao cao cu", true, false, 10);
    lk.them("README.md", false, false, 0);
    lk.them("Tài liệu", true, false, 12);
    let nc = ap(&mut c, vec![(0, lk)]);
    assert_eq!(nc.so_chuyen, 1);
    assert_eq!(tim(&c, "img_0001"), vec!["X:\\gia\\Bao cao cu\\Ảnh\\IMG_0001.JPG"]);
    // Move "Ảnh" (ID 11) into "Tài liệu": both old and new parents have records.
    // Chuyển "Ảnh" (mã 11) sang "Tài liệu": cả cha cũ và cha mới đều có bản ghi.
    let x_bc = c.tim_frn(10).unwrap();
    let x_tl = c.tim_frn(12).unwrap();
    let mut cu = LietKe::default();
    cu.them("Báo cáo tiến độ 2026.docx", false, false, 0);
    cu.them("bien ban.pdf", false, false, 0);
    let mut moi = LietKe::default();
    moi.them("Tiến độ tổng.xlsx", false, false, 0);
    moi.them("Ảnh", true, false, 11);
    ap(&mut c, vec![(x_bc, cu), (x_tl, moi)]);
    assert_eq!(tim(&c, "img"), vec!["X:\\gia\\Tài liệu\\Ảnh\\IMG_0001.JPG"]);
    assert_eq!(tim(&c, "anh"), vec!["X:\\gia\\Tài liệu\\Ảnh"]);
    // The compacted copy gives the same results after many changes.
    // Bản gọn sau nhiều thay đổi vẫn cho cùng kết quả.
    let g = c.xay_lai();
    assert_eq!(tim(&g, "img"), tim(&c, "img"));
    assert_eq!(g.so_song, c.so_song);
}

#[test]
fn ap_xoa_thu_muc_bo_ca_nhanh() {
    let mut c = mau();
    let mut lk = LietKe::default();
    lk.them("README.md", false, false, 0);
    lk.them("Tài liệu", true, false, 12);
    let nc = ap(&mut c, vec![(0, lk)]);
    // "Báo cáo" + 3 children + 1 grandchild = 5 entries removed.
    // "Báo cáo" + 3 mục con + 1 cháu = 5 mục bị bỏ.
    assert_eq!(nc.so_bot, 5);
    assert!(tim(&c, "img").is_empty());
    assert!(tim(&c, "bao cao").is_empty());
    assert_eq!(c.so_song, 3);
    assert_eq!(c.tim_frn(10), None);
    assert_eq!(c.tim_frn(11), None);
}

#[test]
fn ap_thu_muc_thanh_lien_ket_thi_rong() {
    let mut c = mau();
    let mut lk = LietKe::default();
    lk.them("Báo cáo", true, true, 10); // now a junction / nay là junction
    lk.them("README.md", false, false, 0);
    lk.them("Tài liệu", true, false, 12);
    ap(&mut c, vec![(0, lk)]);
    assert_eq!(tim(&c, "bao cao"), vec!["X:\\gia\\Báo cáo"]);
    assert!(tim(&c, "img").is_empty());
}

#[test]
fn ten_tep_luu() {
    assert_eq!(crate::nen::ten_tep("C:"), "o_C.tim");
    let a = crate::nen::ten_tep("C:\\Du An");
    assert_eq!(a, crate::nen::ten_tep("c:\\du an"));
    assert!(a.starts_with("thu_muc_") && a.ends_with(".tim"));
}

#[test]
fn goc_ca_o_khong_bi_doi_thanh_thu_muc_hien_hanh() {
    use crate::chi_muc::la_ca_o;
    for s in ["C:", "d:", "C:\\", "C:/"] {
        assert!(la_ca_o(s), "{s}");
    }
    for s in ["C:\\a", "C", ":\\", "1:", "\\\\may\\chia"] {
        assert!(!la_ca_o(s), "{s}");
    }
    // After normalizing, a drive root gives the drive's correct save file name.
    // Sau chuẩn hoá, gốc ổ cho đúng tên tệp lưu của ổ.
    assert_eq!(crate::nen::ten_tep(&crate::o_dia::chuan_hoa("C:\\")), "o_C.tim");
}

#[test]
fn tim_trong_thu_muc_va_thu_muc_con() {
    use crate::chi_muc::tim_trong_cay;
    let c = mau();
    let duong = |phan: &[&str], q: &str, bo: bool| -> Option<Vec<String>> {
        tim_trong_cay(&c, q, 100, phan, bo).map(|kq| kq.muc.iter().map(|m| m.duong_dan.to_string_lossy().into_owned()).collect())
    };
    // Find a folder component by component, case-insensitively.
    // Tìm thư mục theo từng thành phần, không phân biệt hoa thường.
    assert!(c.tm_theo_duong(&["BÁO CÁO", "ảnh"]).is_some());
    assert!(c.tm_theo_duong(&["Báo cáo", "không có"]).is_none());
    assert!(c.tm_theo_duong(&["README.md"]).is_none(), "tệp không phải thư mục");
    // Only within "Báo cáo" and its subfolders: does not include "Tiến độ tổng.xlsx" in "Tài liệu".
    // Chỉ trong "Báo cáo" và thư mục con: không lấy "Tiến độ tổng.xlsx" ở "Tài liệu".
    assert_eq!(duong(&["báo cáo"], "tien do", false).unwrap(), vec![r"X:\gia\Báo cáo\Báo cáo tiến độ 2026.docx"]);
    assert_eq!(duong(&["Báo cáo"], "img", false).unwrap(), vec![r"X:\gia\Báo cáo\Ảnh\IMG_0001.JPG"]);
    // Skip entries directly in the folder: entries in subfolders remain.
    // Bỏ mục ngay trong thư mục: còn mục ở thư mục con.
    assert!(duong(&["Báo cáo"], "tien do", true).unwrap().is_empty());
    assert_eq!(duong(&["Báo cáo"], "img", true).unwrap().len(), 1);
    // Tree root: every entry.
    // Gốc cây: mọi mục.
    assert_eq!(duong(&[], "tien do", false).unwrap().len(), 2);
    assert_eq!(duong(&[], "tien do", true).unwrap().len(), 2);
    assert_eq!(duong(&[], "readme", true).unwrap().len(), 0);
    // Folder not in the tree: None so the caller walks directly.
    // Thư mục không có trong cây: None để bên gọi duyệt thẳng.
    assert!(duong(&["Không có"], "a", false).is_none());
    // Same folder name in two branches: "Ảnh" under "Báo cáo" belongs only to that branch.
    // Trùng tên thư mục ở hai nhánh: "Ảnh" dưới "Báo cáo" chỉ là của nhánh đó.
    let tm_anh = c.tm_theo_duong(&["Báo cáo", "Ảnh"]).unwrap();
    let mut nho = vec![0u8; c.d_muc.len()];
    let tm_tl = c.tm_theo_duong(&["Tài liệu"]).unwrap();
    assert!(!c.nam_duoi(tm_tl, tm_anh, &mut nho));
    assert!(c.nam_duoi(tm_anh, c.tm_theo_duong(&["Báo cáo"]).unwrap(), &mut nho));
    assert!(c.nam_duoi(tm_anh, 0, &mut nho));
}
