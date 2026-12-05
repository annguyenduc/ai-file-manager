//! Kiểm thử áp dụng và hoàn tác trên thư mục giả `ung_dung\thu_nghiem\tam_kiem_thu\quy_tac\<mã>_<tên>\`.
//! Chỉ một kiểm thử (`thung_rac_roi_khoi_phuc`) đưa tệp vào Thùng rác: đúng 2 tệp giả,
//! rồi khôi phục chúng (động từ "undelete" của shell) và kiểm rằng Thùng rác không còn mục nào của chúng.
//! (`duong_dan_dai_khong_vao_thung_rac_thi_khong_xoa` thử đưa 1 tệp giả đường dẫn dài vào: trên máy
//! thử Windows từ chối và tệp còn nguyên; nếu Windows nhận thì kiểm thử khôi phục ngay.)
//! Hai kiểm thử này có lưới an toàn `KhoiPhucKhiHong`: hỏng giữa chừng vẫn khôi phục tệp giả.
mod chung;

use std::fs;
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::time::SystemTime;

use chung::{doc, ds_ten, ngay, tao_tep, ThuMucTam};
use quy_tac::ap_dung::thung_rac::tim_ban_trong_thung;
use quy_tac::ap_dung::BanTrongThung;
use quy_tac::*;

#[test]
fn doi_ten_chuyen_tao_thu_muc_roi_hoan_tac() {
    loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
    let tam = ThuMucTam::moi("ap_dung_co_ban");
    let a = tao_tep(&tam, "BAO CAO TIEN DO t9-final.docx", b"a", Some(ngay("2026-09-30")));
    let b = tao_tep(&tam, "Mặt_bằng_tầng_2 (1).DWG", b"b", Some(ngay("2026-11-26")));
    tao_tep(&tam, "x.pdf", b"p", None);
    tao_tep(&tam, "y.pdf", b"q", None);
    let truoc = ds_ten(&tam.0);

    let kh = chuan_hoa_ten(&[doc(&a), doc(&b)]);
    let nk = ap_dung(&kh);
    assert!(nk.tron_ven(), "{:?}", nk.loi);
    assert!(tam.p("2026-09 Bao cao tien do.docx").exists());
    assert!(tam.p("2026-11 Mặt bằng tầng 2.dwg").exists());

    let nc = NguCanh {
        thu_muc: tam.0.clone(),
        tep_trong_thu_muc: fs::read_dir(&tam.0).unwrap().flatten().map(|m| doc(&m.path())).collect(),
        ..Default::default()
    };
    let kh2 = hieu_lenh("gom các tệp pdf vào thư mục Hồ sơ", &nc).unwrap();
    let nk2 = ap_dung(&kh2);
    assert!(nk2.tron_ven(), "{:?}", nk2.loi);
    assert!(tam.p("Hồ sơ").join("x.pdf").exists());

    // Hoàn tác theo thứ tự ngược: gom trước, đổi tên sau.
    let kq2 = hoan_tac(&nk2);
    assert!(kq2.tron_ven(), "{:?}", kq2);
    let kq = hoan_tac(&nk);
    assert!(kq.tron_ven(), "{:?}", kq);
    assert_eq!(ds_ten(&tam.0), truoc);
}

#[test]
fn dung_o_buoc_hong_khong_lam_tiep() {
    loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
    let tam = ThuMucTam::moi("dung_buoc_hong");
    let ds: Vec<PathBuf> = ["a final.txt", "b final.txt", "c final.txt"]
        .iter()
        .map(|t| tao_tep(&tam, t, b"x", Some(ngay("2026-10-01"))))
        .collect();
    let kh = chuan_hoa_ten(&ds.iter().map(|p| doc(p)).collect::<Vec<_>>());
    assert_eq!(kh.buoc.len(), 3);
    // Khoá tệp thứ hai (mở không chia sẻ) để bước 2 hỏng lúc làm.
    let khoa = fs::OpenOptions::new().read(true).share_mode(0).open(&ds[1]).unwrap();
    let nk = ap_dung(&kh);
    drop(khoa);
    assert_eq!(nk.da_lam.len(), 1);
    assert_eq!(nk.loi.as_ref().unwrap().chi_so, 1);
    assert!(tam.p("2026-10 A.txt").exists());
    assert!(ds[2].exists(), "bước sau bước hỏng không được làm");
    let kq = hoan_tac(&nk);
    assert!(kq.tron_ven());
    assert!(ds[0].exists());
}

#[test]
fn doi_cheo_ten_va_doi_hoa_thuong() {
    let tam = ThuMucTam::moi("doi_cheo");
    let a = tao_tep(&tam, "a.txt", b"A", None);
    let b = tao_tep(&tam, "b.txt", b"B", None);
    let mut kh = KeHoach::moi(LoaiViec::DongBoTen);
    kh.buoc.push(Buoc::moi(HanhDong::DoiTen { tu: a.clone(), den: b.clone() }, "thử", false));
    kh.buoc.push(Buoc::moi(HanhDong::DoiTen { tu: b.clone(), den: a.clone() }, "thử", false));
    quy_tac::kiem_tra::hoan_thien(&mut kh);
    assert!(!kh.co_xung_dot(), "{kh}");
    let nk = ap_dung(&kh);
    assert!(nk.tron_ven(), "{:?}", nk.loi);
    assert_eq!(fs::read(&a).unwrap(), b"B");
    assert_eq!(fs::read(&b).unwrap(), b"A");
    assert!(hoan_tac(&nk).tron_ven());
    assert_eq!(fs::read(&a).unwrap(), b"A");

    // Chỉ đổi hoa thường.
    let mut kh = KeHoach::moi(LoaiViec::ChuanHoaTen);
    kh.buoc.push(Buoc::moi(HanhDong::DoiTen { tu: a.clone(), den: tam.p("A.TXT") }, "thử", false));
    quy_tac::kiem_tra::hoan_thien(&mut kh);
    let nk = ap_dung(&kh);
    assert!(nk.tron_ven(), "{:?}", nk.loi);
    assert!(ds_ten(&tam.0).contains(&"A.TXT".to_string()));
    assert!(hoan_tac(&nk).tron_ven());
    assert!(ds_ten(&tam.0).contains(&"a.txt".to_string()));
}

#[test]
fn hoan_tac_bao_ro_khi_khong_khoi_phuc_duoc() {
    loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
    let tam = ThuMucTam::moi("khong_khoi_phuc");
    let nk = NhatKy {
        da_lam: vec![ViecDaLam::VaoThungRac { duong: tam.p("khong_co.tmp"), trong_thung: None }],
        loi: None,
        so_buoc: 1,
        da_huy: false,
    };
    let kq = hoan_tac(&nk);
    assert!(!kq.tron_ven());
    assert_eq!(kq.can_tu_khoi_phuc, [tam.p("khong_co.tmp")]);
    assert!(kq.viec[0].thong_bao.contains("tự khôi phục"));
    // Thư mục đã tạo nhưng không còn rỗng thì giữ lại và báo.
    fs::create_dir(tam.p("moi")).unwrap();
    fs::write(tam.p("moi").join("f.txt"), b"x").unwrap();
    let kq = hoan_tac(&NhatKy { da_lam: vec![ViecDaLam::TaoThuMuc { duong: tam.p("moi") }], loi: None, so_buoc: 1, da_huy: false });
    assert!(!kq.tron_ven() && tam.p("moi").is_dir());
}

#[test]
fn nhat_ky_ghi_doc_van_ban() {
    let nk = NhatKy {
        da_lam: vec![
            ViecDaLam::DoiTen { tu: "C:\\a\\x.txt".into(), den: "C:\\a\\y.txt".into() },
            ViecDaLam::TaoThuMuc { duong: "C:\\a\\Hồ sơ".into() },
            ViecDaLam::VaoThungRac { duong: "C:\\a\\z.tmp".into(), trong_thung: None },
        ],
        loi: None,
        so_buoc: 3,
        da_huy: false,
    };
    assert_eq!(NhatKy::doc_van_ban(&nk.ghi_van_ban()), Some(nk));

    // Có vị trí trong Thùng rác: ghi thành cột FILETIME=<số>.
    let nk = NhatKy {
        da_lam: vec![ViecDaLam::VaoThungRac {
            duong: r"C:\a\z.tmp".into(),
            trong_thung: Some(BanTrongThung { luc_xoa: 134_095_123_456_789_012 }),
        }],
        loi: None,
        so_buoc: 1,
        da_huy: false,
    };
    let vb = nk.ghi_van_ban();
    assert_eq!(vb, "SO_BUOC\t1\nTHUNG_RAC\tC:\\a\\z.tmp\tFILETIME=134095123456789012\n");
    assert_eq!(NhatKy::doc_van_ban(&vb), Some(nk));

    // Dòng dạng cũ ($R/$I) vẫn đọc được, thành trong_thung: None.
    let cu = "SO_BUOC\t1\nTHUNG_RAC\tC:\\a\\z.tmp\tC:\\$Recycle.Bin\\S-1-5-21\\$RAB12CD.tmp\tC:\\$Recycle.Bin\\S-1-5-21\\$IAB12CD.tmp\n";
    let nk = NhatKy::doc_van_ban(cu).unwrap();
    assert_eq!(nk.da_lam, [ViecDaLam::VaoThungRac { duong: r"C:\a\z.tmp".into(), trong_thung: None }]);
    // Cột FILETIME hỏng: cả nhật ký hỏng.
    assert!(NhatKy::doc_van_ban("THUNG_RAC\tC:\\a\\z.tmp\tFILETIME=abc\n").is_none());
}

/// Đường dẫn tệp trên 300 ký tự: đổi tên, tạo thư mục, chuyển rồi hoàn tác qua ap_dung/hoan_tac.
#[test]
fn duong_dan_dai_doi_ten_chuyen_hoan_tac() {
    let tam = ThuMucTam::moi("duong_dan_dai");
    let mut sau = tam.0.clone();
    for i in 0..4 {
        sau.push(format!("{}_{}", i, "thu_muc_rat_dai_".repeat(4)));
    }
    fs::create_dir_all(&sau).unwrap();
    let tep = sau.join("tep_goc_co_ten_dai_de_vuot_qua_gioi_han_cu.txt");
    fs::write(&tep, b"noi dung dai").unwrap();
    assert!(quy_tac::kiem_tra::do_dai(&tep) > 300, "{}", quy_tac::kiem_tra::do_dai(&tep));
    let doi = sau.join("tep_da_doi_ten_cung_rat_dai_de_vuot_qua_gioi_han_cu.txt");
    let thu_muc_moi = sau.join("thu_muc_moi_trong_cay_dai");
    let chuyen = thu_muc_moi.join("tep_da_doi_ten_cung_rat_dai_de_vuot_qua_gioi_han_cu.txt");
    let mut kh = KeHoach::moi(LoaiViec::GomVaoThuMuc);
    kh.buoc.push(Buoc::moi(HanhDong::DoiTen { tu: tep.clone(), den: doi.clone() }, "thử", false));
    kh.buoc.push(Buoc::moi(HanhDong::TaoThuMuc { duong: thu_muc_moi.clone() }, "thử", false));
    kh.buoc.push(Buoc::moi(HanhDong::Chuyen { tu: doi.clone(), den: chuyen.clone() }, "thử", false));
    kiem_tra(&mut kh);
    assert!(!kh.co_xung_dot(), "{kh}");
    let nk = ap_dung(&kh);
    assert!(nk.tron_ven(), "{:?}", nk.loi);
    assert!(!tep.exists() && !doi.exists());
    assert_eq!(fs::read(&chuyen).unwrap(), b"noi dung dai");
    // Nhật ký qua văn bản vẫn hoàn tác được.
    let nk = NhatKy::doc_van_ban(&nk.ghi_van_ban()).unwrap();
    let kq = hoan_tac(&nk);
    assert!(kq.tron_ven(), "{:?}", kq);
    assert_eq!(fs::read(&tep).unwrap(), b"noi dung dai");
    assert!(!thu_muc_moi.exists() && !doi.exists());
}

/// Lưới an toàn: kiểm thử hỏng giữa chừng thì vẫn khôi phục những tệp giả đã đưa vào Thùng rác
/// (chạy trước khi thư mục giả bị xoá, vì biến này khai báo sau `ThuMucTam`).
struct KhoiPhucKhiHong(Option<NhatKy>);

impl Drop for KhoiPhucKhiHong {
    fn drop(&mut self) {
        if let Some(nk) = self.0.take() {
            let kq = hoan_tac(&nk);
            eprintln!("Kiểm thử hỏng: đã thử khôi phục tệp giả từ Thùng rác: {kq:?}");
        }
    }
}

#[test]
fn thung_rac_roi_khoi_phuc() {
    loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
    let tam = ThuMucTam::moi("thung_rac");
    let r1 = tao_tep(&tam, "~$quy_tac_thu_nghiem.docx", b"tep gia 1", None);
    let r2 = tao_tep(&tam, "quy_tac_thu_nghiem.tmp", b"tep gia 2", None);
    tao_tep(&tam, "giu_lai.docx", b"khong phai rac", None);
    let kh = don_rac(&tam.0).unwrap();
    assert_eq!(kh.buoc.len(), 2, "{kh}");
    let luc = SystemTime::now();
    let nk = ap_dung(&kh);
    let mut luoi = KhoiPhucKhiHong(Some(nk.clone()));
    assert!(nk.tron_ven(), "{:?}", nk.loi);
    assert!(!r1.exists() && !r2.exists());
    for v in &nk.da_lam {
        let ViecDaLam::VaoThungRac { duong, trong_thung } = v else { panic!("{v:?}") };
        assert!(trong_thung.is_some(), "không tìm lại được trong Thùng rác: {v:?}");
        // Tìm lại độc lập ra đúng mục đã ghi (cùng thời điểm xoá).
        assert_eq!(tim_ban_trong_thung(duong, luc), *trong_thung);
    }
    // Hoàn tác từ nhật ký đã lưu thành văn bản (như ứng dụng tắt rồi mở lại).
    let vb = nk.ghi_van_ban();
    assert!(vb.contains("\tFILETIME="), "{vb}");
    let nk = NhatKy::doc_van_ban(&vb).unwrap();
    let kq = hoan_tac(&nk);
    assert!(kq.tron_ven(), "{:?}", kq);
    assert!(kq.can_tu_khoi_phuc.is_empty());
    luoi.0 = None;
    assert_eq!(fs::read(&r1).unwrap(), b"tep gia 1");
    assert_eq!(fs::read(&r2).unwrap(), b"tep gia 2");
    // Thùng rác không còn mục nào của hai tệp giả.
    assert!(tim_ban_trong_thung(&std::path::absolute(&r1).unwrap(), luc).is_none());
    assert!(tim_ban_trong_thung(&std::path::absolute(&r2).unwrap(), luc).is_none());
    // Hoàn tác lần nữa: chỗ cũ đã có tệp, báo rõ từng mục, không đoán.
    let kq = hoan_tac(&nk);
    assert!(!kq.tron_ven() && kq.can_tu_khoi_phuc.len() == 2, "{kq:?}");
    assert!(kq.viec.iter().all(|v| v.thong_bao.contains("chỗ cũ đã có tệp")), "{kq:?}");
}

/// Không tìm thấy mục trong Thùng rác (thời điểm xoá không khớp mục nào): báo rõ, không đoán.
#[test]
fn khoi_phuc_khong_thay_trong_thung_rac() {
    loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
    let tam = ThuMucTam::moi("khong_thay_thung_rac");
    let nk = NhatKy {
        da_lam: vec![ViecDaLam::VaoThungRac {
            duong: tam.p("khong_co_trong_thung.tmp"),
            trong_thung: Some(BanTrongThung { luc_xoa: 1 }),
        }],
        loi: None,
        so_buoc: 1,
        da_huy: false,
    };
    let kq = hoan_tac(&nk);
    assert!(!kq.tron_ven());
    assert_eq!(kq.can_tu_khoi_phuc, [tam.p("khong_co_trong_thung.tmp")]);
    assert!(kq.viec[0].thong_bao.contains("không tìm thấy tệp trong Thùng rác"), "{kq:?}");
    assert!(kq.viec[0].thong_bao.contains("tự khôi phục"), "{kq:?}");
}

/// Đường dẫn trên 400 ký tự đưa vào Thùng rác: trên máy thử (Windows 11 10.0.26340) Windows định
/// xoá hẳn (PreDeleteItem không có cờ TSF_DELETE_RECYCLE_IF_POSSIBLE), bộ canh chặn lại: báo lỗi,
/// tệp còn nguyên, Thùng rác không có gì. Nếu bản Windows khác nhận vào Thùng rác thì phải khôi
/// phục được ngay (lưới an toàn bảo đảm không để sót tệp giả trong Thùng rác).
#[test]
fn duong_dan_dai_khong_vao_thung_rac_thi_khong_xoa() {
    loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
    let tam = ThuMucTam::moi("thung_rac_dai");
    let mut sau = tam.0.clone();
    for i in 0..4 {
        sau.push(format!("{}_{}", i, "thu_muc_rat_dai_".repeat(4)));
    }
    // Workspace path length varies (it moved to a shorter path): add levels until over 400 characters.
    // Độ dài đường dẫn workspace thay đổi (đã chuyển sang đường ngắn hơn): thêm cấp tới khi quá 400 ký tự.
    let mut i = 4;
    while quy_tac::kiem_tra::do_dai(&sau.join("quy_tac_thu_nghiem_dai.tmp")) <= 400 {
        sau.push(format!("{}_{}", i, "thu_muc_rat_dai_".repeat(4)));
        i += 1;
    }
    fs::create_dir_all(&sau).unwrap();
    let tep = sau.join("quy_tac_thu_nghiem_dai.tmp");
    fs::write(&tep, b"tep gia dai").unwrap();
    assert!(quy_tac::kiem_tra::do_dai(&tep) > 400);
    let mut kh = KeHoach::moi(LoaiViec::DonRac);
    kh.buoc.push(Buoc::moi(HanhDong::VaoThungRac { duong: tep.clone() }, "thử", false));
    kiem_tra(&mut kh);
    assert!(!kh.co_xung_dot(), "{kh}");
    let luc = SystemTime::now();
    let nk = ap_dung(&kh);
    let mut luoi = KhoiPhucKhiHong(Some(nk.clone()));
    if nk.da_lam.is_empty() {
        // Nhánh đã thấy trên máy thử: không vào được Thùng rác thì không xoá.
        let loi = nk.loi.as_ref().expect("phải báo lỗi");
        assert!(loi.thong_bao.contains("tệp còn nguyên"), "{loi:?}");
        assert_eq!(fs::read(&tep).unwrap(), b"tep gia dai");
        assert!(tim_ban_trong_thung(&tep, luc).is_none());
    } else {
        // Bản Windows nhận đường dẫn dài vào Thùng rác: phải khôi phục được.
        let kq = hoan_tac(&nk);
        assert!(kq.tron_ven(), "{kq:?}");
        assert_eq!(fs::read(&tep).unwrap(), b"tep gia dai");
        assert!(tim_ban_trong_thung(&tep, luc).is_none());
    }
    luoi.0 = None;
}

/// Hoàn tác bước Chép = đưa bản chép vào Thùng rác. Kiểm thử lấy lại đúng mục đó từ Thùng rác
/// (để Thùng rác của máy không thêm mục nào), rồi tự xoá tệp giả của mình.
#[test]
fn chep_roi_hoan_tac_vao_thung_rac() {
    let tam = ThuMucTam::moi("chep_hoan_tac");
    let a = tao_tep(&tam, "ban_goc.txt", b"noi dung chep", None);
    let kh = quy_tac::thao_tac::dan(&[a.clone()], &tam.0, false);
    let ban_chep = tam.p("ban_goc (2).txt");
    assert_eq!(kh.buoc[0].hanh_dong.dich(), Some(&ban_chep));
    let nk = ap_dung(&kh);
    assert!(nk.tron_ven(), "{:?}", nk.loi);
    assert_eq!(fs::read(&ban_chep).unwrap(), b"noi dung chep");
    let luc = SystemTime::now();
    let kq = hoan_tac(&nk);
    assert!(kq.tron_ven(), "{kq:?}");
    assert!(!ban_chep.exists() && a.exists());
    // Lấy lại bản chép từ Thùng rác rồi xoá hẳn (tệp giả của kiểm thử).
    let ban = tim_ban_trong_thung(&std::path::absolute(&ban_chep).unwrap(), luc).expect("bản chép phải nằm trong Thùng rác");
    quy_tac::ap_dung::thung_rac::khoi_phuc(&ban, &ban_chep).unwrap();
    assert_eq!(fs::read(&ban_chep).unwrap(), b"noi dung chep");
    fs::remove_file(&ban_chep).unwrap();
    assert!(tim_ban_trong_thung(&std::path::absolute(&ban_chep).unwrap(), luc).is_none());
}
