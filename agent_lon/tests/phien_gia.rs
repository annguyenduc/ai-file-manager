//! Kiểm thử phiên CLI bằng CLI giả (`agent_gia`), cả hai thể thức stream-json.
//! Mọi thư mục làm việc nằm trong `ung_dung\thu_nghiem\tam_kiem_thu\agent_lon\`, tự xoá khi xong.

use agent_lon::loi::phan_loai;
use agent_lon::phien::con_chay;
use agent_lon::{BanGhi, BaoPhien, CauHinh, ChuongTrinh, KetThuc, KieuKhoi, LoiAgent, MucQuyen, NoiChay, Phien, SuKien};
use std::io::BufRead;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const GIA: &str = env!("CARGO_BIN_EXE_agent_gia");
const HAN: Duration = Duration::from_secs(20);

struct ThuMucTam(PathBuf);
impl ThuMucTam {
    fn moi(ten: &str) -> Self {
        let goc = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("thu_nghiem").join("tam_kiem_thu").join("agent_lon");
        let goc = std::path::absolute(&goc).unwrap();
        let p = goc.join(format!("{}_{}", std::process::id(), ten));
        let _ = std::fs::remove_dir_all(&p);
        let mut lan = 0;
        while std::fs::create_dir_all(&p).is_err() {
            lan += 1;
            assert!(lan < 10);
            std::thread::sleep(Duration::from_millis(5));
        }
        ThuMucTam(p)
    }
}
impl Drop for ThuMucTam {
    fn drop(&mut self) {
        // Tiến trình vừa bị giết có thể còn giữ thư mục một lúc: thử lại vài lần.
        for _ in 0..50 {
            if std::fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        if let Some(cha) = self.0.parent() {
            let _ = std::fs::remove_dir(cha);
        }
    }
}

fn cau_hinh(noi: NoiChay, quyen: MucQuyen, thu_muc: &Path) -> CauHinh {
    CauHinh { quyen, ..CauHinh::moi(noi, ChuongTrinh::don(GIA), thu_muc.to_path_buf()) }
}

fn mo(ch: &CauHinh) -> (Phien, Receiver<BaoPhien>) {
    let (gui, nhan) = channel();
    let gui = Mutex::new(gui);
    let p = Phien::mo(
        ch,
        Arc::new(move |b| {
            let _ = gui.lock().unwrap().send(b);
        }),
    )
    .unwrap();
    (p, nhan)
}

/// Gom tin tới khi xong lượt hoặc tiến trình thoát.
fn cho_xong(nhan: &Receiver<BaoPhien>) -> Vec<BaoPhien> {
    let han = Instant::now() + HAN;
    let mut ra = Vec::new();
    loop {
        let b = nhan.recv_timeout(han.saturating_duration_since(Instant::now())).expect("quá hạn chờ CLI giả");
        let het = matches!(b, BaoPhien::SuKien(SuKien::XongLuot(_)) | BaoPhien::Thoat { .. });
        ra.push(b);
        if het {
            return ra;
        }
    }
}

fn chu(ds: &[BaoPhien]) -> String {
    ds.iter()
        .filter_map(|b| match b {
            BaoPhien::SuKien(SuKien::Chu(s)) => Some(s.as_str()),
            _ => None,
        })
        .collect()
}

fn ket_thuc(ds: &[BaoPhien]) -> KetThuc {
    ds.iter()
        .find_map(|b| match b {
            BaoPhien::SuKien(SuKien::XongLuot(k)) => Some(k.clone()),
            _ => None,
        })
        .expect("không có XongLuot")
}

/// Gom tin tới câu hỏi xin phép; trả câu hỏi và các tin trước nó.
fn cho_xin_phep(nhan: &Receiver<BaoPhien>) -> (SuKien, Vec<BaoPhien>) {
    let han = Instant::now() + HAN;
    let mut ra = Vec::new();
    loop {
        let b = nhan.recv_timeout(han.saturating_duration_since(Instant::now())).expect("quá hạn chờ câu hỏi xin phép");
        match b {
            BaoPhien::SuKien(sk @ SuKien::XinPhep { .. }) => return (sk, ra),
            BaoPhien::SuKien(SuKien::XongLuot(_)) | BaoPhien::Thoat { .. } => panic!("hết lượt mà không hỏi: {b:?} {ra:?}"),
            khac => ra.push(khac),
        }
    }
}

/// Trả lời câu hỏi xin phép qua đúng đường ứng dụng dùng (bản ghi → dòng gửi).
fn tra_loi(p: &Phien, sk: &SuKien, cho_phep: bool) {
    let mut bg = BanGhi::moi();
    bg.ap(sk);
    let i = bg.xin_phep_dang_cho().expect("khối xin phép");
    p.gui_dong(&bg.tra_loi_quyen(i, cho_phep, false).unwrap()).unwrap();
}

fn so_tu_choi(ds: &[BaoPhien]) -> usize {
    ds.iter().filter(|b| matches!(b, BaoPhien::SuKien(SuKien::TuChoi { .. }))).count()
}

fn cho_chet(pids: &[u32]) -> bool {
    let han = Instant::now() + Duration::from_secs(5);
    while Instant::now() < han {
        if pids.iter().all(|&p| !con_chay(p)) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

#[test]
fn nhieu_luot_hai_the_thuc() {
    for noi in [NoiChay::Antigravity, NoiChay::ClaudeCode] {
        let t = ThuMucTam::moi(&format!("nhieu_luot_{}", noi.khoa()));
        let mut ch = cau_hinh(noi, MucQuyen::ChiDoc, &t.0);
        ch.mo_hinh = Some("mo-hinh-thu".into());
        let (p, nhan) = mo(&ch);
        assert!(p.co_job);
        p.gui("xin chào \"bạn\"\ndòng hai").unwrap();
        let ds = cho_xong(&nhan);
        let init = ds
            .iter()
            .find_map(|b| match b {
                BaoPhien::SuKien(SuKien::Init { phien, mo_hinh, thu_muc, che_do_quyen }) => Some((phien.clone(), mo_hinh.clone(), thu_muc.clone(), che_do_quyen.clone())),
                _ => None,
            })
            .expect("có init");
        assert!(init.0.is_some());
        assert_eq!(init.1, "mo-hinh-thu");
        // Thư mục làm việc của CLI đúng là thư mục đang xem.
        assert_eq!(PathBuf::from(&init.2), t.0, "{noi:?}");
        assert_eq!(init.3, if noi == NoiChay::ClaudeCode { "default" } else { "request-review" });
        assert_eq!(chu(&ds).trim_end(), "Đã nhận: xin chào \"bạn\"\ndòng hai");
        let k = ket_thuc(&ds);
        assert!(k.thanh_cong && k.phien == init.0 && k.token_ra.is_some());
        if noi == NoiChay::ClaudeCode {
            assert_eq!(k.chi_phi, Some(0.0123));
        }
        // Lượt hai trên cùng tiến trình.
        p.gui("lượt hai").unwrap();
        let ds = cho_xong(&nhan);
        assert_eq!(chu(&ds).trim_end(), "Đã nhận: lượt hai");
        assert!(p.con_song());
        let pid = p.pid();
        drop(p);
        assert!(cho_chet(&[pid]));
    }
}

#[test]
fn muc_quyen_dung_theo_co() {
    for noi in [NoiChay::ClaudeCode, NoiChay::Antigravity] {
        let t = ThuMucTam::moi(&format!("quyen_{}", noi.khoa()));
        std::fs::write(t.0.join("a.txt"), "x").unwrap();
        // Chỉ đọc: tạo tệp bị từ chối, không có tệp nào.
        let (p, nhan) = mo(&cau_hinh(noi, MucQuyen::ChiDoc, &t.0));
        p.gui("tạo tệp mới").unwrap();
        let ds = cho_xong(&nhan);
        assert_eq!(so_tu_choi(&ds), 1, "{noi:?} {ds:?}");
        assert!(!t.0.join("gia_moi.txt").exists());
        // Xoá (lệnh): Claude hỏi như terminal (bấm Từ chối), agy từ chối; a.txt còn.
        p.gui("xoá a.txt").unwrap();
        if noi == NoiChay::ClaudeCode {
            let (sk, _) = cho_xin_phep(&nhan);
            let SuKien::XinPhep { ten, tom_tat, .. } = &sk else { unreachable!() };
            assert_eq!((ten.as_str(), tom_tat.as_str()), ("Bash", "rm a.txt"));
            tra_loi(&p, &sk, false);
            let ds = cho_xong(&nhan);
            assert_eq!(so_tu_choi(&ds), 0, "đã tự từ chối thì không hiện thêm khối bị chặn");
            assert!(ket_thuc(&ds).thanh_cong && chu(&ds).contains("bị từ chối"));
        } else {
            assert_eq!(so_tu_choi(&cho_xong(&nhan)), 1);
        }
        assert!(t.0.join("a.txt").exists());
        // Liệt kê: Claude đọc được (Glob); agy cần lệnh nên bị từ chối như agy thật.
        p.gui("liệt kê thư mục").unwrap();
        let ds = cho_xong(&nhan);
        match noi {
            NoiChay::ClaudeCode => {
                assert_eq!(so_tu_choi(&ds), 0);
                assert!(chu(&ds).contains("`a.txt`"));
            }
            NoiChay::Antigravity => assert_eq!(so_tu_choi(&ds), 1),
        }
        drop(p);
        // Cho sửa tệp: tạo được, lệnh vẫn bị từ chối.
        let (p, nhan) = mo(&cau_hinh(noi, MucQuyen::SuaTep, &t.0));
        p.gui("tạo tệp mới").unwrap();
        assert_eq!(so_tu_choi(&cho_xong(&nhan)), 0);
        assert!(t.0.join("gia_moi.txt").exists());
        // Lệnh: Claude hỏi (bấm Cho phép thì chạy), agy từ chối.
        p.gui("xoá a.txt").unwrap();
        if noi == NoiChay::ClaudeCode {
            let (sk, _) = cho_xin_phep(&nhan);
            tra_loi(&p, &sk, true);
            let ds = cho_xong(&nhan);
            assert_eq!(so_tu_choi(&ds), 0);
            assert!(ds.iter().any(|b| matches!(b, BaoPhien::SuKien(SuKien::KetQuaCongCu { noi_dung, loi: false, .. }) if noi_dung.contains("đã chạy rm a.txt"))), "{ds:?}");
        } else {
            assert_eq!(so_tu_choi(&cho_xong(&nhan)), 1);
        }
        drop(p);
        // Toàn quyền: không bị từ chối.
        let (p, nhan) = mo(&cau_hinh(noi, MucQuyen::ToanQuyen, &t.0));
        p.gui("xoá a.txt").unwrap();
        assert_eq!(so_tu_choi(&cho_xong(&nhan)), 0);
        drop(p);
    }
}

#[test]
fn ban_ghi_tu_luong_that() {
    loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
    let t = ThuMucTam::moi("ban_ghi");
    std::fs::write(t.0.join("b.md"), "x").unwrap();
    let (p, nhan) = mo(&cau_hinh(NoiChay::ClaudeCode, MucQuyen::ChiDoc, &t.0));
    let mut bg = BanGhi::moi();
    bg.nguoi("liệt kê rồi xoá");
    p.gui("liệt kê").unwrap();
    for b in cho_xong(&nhan) {
        if let BaoPhien::SuKien(sk) = b {
            match &sk {
                SuKien::XongLuot(k) => bg.xong_luot(k, "10:00", 0.0, None),
                khac => bg.ap(khac),
            }
        }
    }
    let kieu: Vec<KieuKhoi> = bg.khoi.iter().map(|k| k.kieu).collect();
    assert_eq!(kieu, vec![KieuKhoi::Nguoi, KieuKhoi::TraLoi, KieuKhoi::CongCu, KieuKhoi::TraLoi, KieuKhoi::ChanTrang], "{:#?}", bg.khoi);
    assert_eq!(bg.khoi[2].tieu_de, "Glob");
    assert_eq!(bg.khoi[2].tom_tat, "*");
    assert!(bg.khoi[2].noi_dung.contains("b.md") && !bg.khoi[2].dang_chay);
    assert!(bg.khoi[4].tieu_de.starts_with("10:00 · 1,2 giây"));
}

#[test]
fn dong_ra_lon_va_dong_vo() {
    let t = ThuMucTam::moi("lon");
    for noi in [NoiChay::ClaudeCode, NoiChay::Antigravity] {
        // Dòng ra bị ghi làm hai nửa: vẫn ghép đúng.
        let mut ch = cau_hinh(noi, MucQuyen::ChiDoc, &t.0);
        ch.chuong_trinh.dau = vec!["--gia".into(), "vo_dong".into()];
        let (p, nhan) = mo(&ch);
        p.gui("chào").unwrap();
        assert_eq!(chu(&cho_xong(&nhan)).trim_end(), "Đã nhận: chào");
        // Kết quả và chữ rất lớn: bản ghi giữ trong trần.
        p.gui("dài").unwrap();
        let mut bg = BanGhi::moi();
        for b in cho_xong(&nhan) {
            if let BaoPhien::SuKien(sk) = b {
                bg.ap(&sk);
            }
        }
        let cong_cu = bg.khoi.iter().find(|k| k.kieu == KieuKhoi::CongCu).unwrap();
        assert!(cong_cu.cat_bot && cong_cu.noi_dung.len() <= agent_lon::ban_ghi::TRAN_KQ);
        let (hien, an) = cong_cu.ket_qua_hien();
        assert_eq!(hien.lines().count(), agent_lon::ban_ghi::DONG_THU_GON);
        assert!(an > 100);
        let tl = bg.khoi.iter().rfind(|k| k.kieu == KieuKhoi::TraLoi).unwrap();
        assert!(tl.cat_bot && tl.noi_dung.len() <= agent_lon::ban_ghi::TRAN_CHU);
        drop(p);
    }
}

#[test]
fn chet_giua_chung_va_loi_tai_khoan() {
    let t = ThuMucTam::moi("chet");
    for noi in [NoiChay::Antigravity, NoiChay::ClaudeCode] {
        let (p, nhan) = mo(&cau_hinh(noi, MucQuyen::ChiDoc, &t.0));
        p.gui("chết đi").unwrap();
        let ds = cho_xong(&nhan);
        match ds.last() {
            Some(BaoPhien::Thoat { ma, loi_ra, da_dung }) => {
                assert_eq!(*ma, Some(3));
                assert!(loi_ra.contains("dừng giữa chừng") && !da_dung, "{loi_ra}");
            }
            khac => panic!("{khac:?}"),
        }
        assert!(ds.iter().any(|b| matches!(b, BaoPhien::LoiRa(s) if s.contains("dừng giữa chừng"))));
        assert!(!p.con_song());
        assert!(p.gui("x").is_err());

        let (p, nhan) = mo(&cau_hinh(noi, MucQuyen::ChiDoc, &t.0));
        p.gui("đăng nhập").unwrap();
        let k = ket_thuc(&cho_xong(&nhan));
        assert!(!k.thanh_cong);
        assert_eq!(phan_loai(&k.loi, LoiAgent::Khac(String::new())), LoiAgent::ChuaDangNhap);
        // Phiên vẫn dùng tiếp được sau lỗi của lượt.
        assert!(p.con_song());
    }
    let ch = CauHinh { chuong_trinh: ChuongTrinh::don(t.0.join("khong_co.exe")), ..cau_hinh(NoiChay::Antigravity, MucQuyen::ChiDoc, &t.0) };
    assert!(matches!(Phien::mo(&ch, Arc::new(|_| {})), Err(LoiAgent::KhongThay(_))));
}

#[test]
fn dung_giet_ca_cay_tien_trinh() {
    let t = ThuMucTam::moi("dung");
    let mut ch = cau_hinh(NoiChay::ClaudeCode, MucQuyen::ChiDoc, &t.0);
    ch.chuong_trinh.dau = vec!["--gia".into(), "chau".into()];
    let (p, nhan) = mo(&ch);
    // Cháu có thể ra đời chậm một chút.
    let han = Instant::now() + Duration::from_secs(5);
    while p.cac_pid().len() < 2 && Instant::now() < han {
        std::thread::sleep(Duration::from_millis(20));
    }
    let pids = p.cac_pid();
    assert!(pids.len() >= 2, "{pids:?}");
    assert!(p.bo_nho().is_some_and(|(ws, _)| ws > 0));
    p.gui("chậm thôi").unwrap();
    // Có chữ đầu tiên rồi mới dừng (đang giữa lượt).
    let han = Instant::now() + HAN;
    loop {
        if let Ok(BaoPhien::SuKien(SuKien::Chu(_))) = nhan.recv_timeout(han.saturating_duration_since(Instant::now())) {
            break;
        }
        assert!(Instant::now() < han);
    }
    let bat_dau = Instant::now();
    p.tay_dung().dung();
    match cho_xong(&nhan).last() {
        Some(BaoPhien::Thoat { da_dung: true, .. }) => {}
        khac => panic!("{khac:?}"),
    }
    assert!(bat_dau.elapsed() < Duration::from_secs(5));
    assert!(cho_chet(&pids));
}

#[test]
fn tiep_tuc_dung_ma_phien() {
    let t = ThuMucTam::moi("tiep_tuc");
    for noi in [NoiChay::ClaudeCode, NoiChay::Antigravity] {
        let mut ch = cau_hinh(noi, MucQuyen::SuaTep, &t.0);
        ch.tiep_tuc = Some("phien-cu-42".into());
        let (p, nhan) = mo(&ch);
        p.gui("tiếp").unwrap();
        let k = ket_thuc(&cho_xong(&nhan));
        assert_eq!(k.phien.as_deref(), Some("phien-cu-42"));
    }
}

#[test]
fn job_giet_con_khi_cha_chet() {
    let t = ThuMucTam::moi("cha_chet");
    let mut cha = std::process::Command::new(GIA)
        .args(["--gia", "lam_cha"])
        .env("AGENT_GIA_THU_MUC", &t.0)
        .creation_flags(0x0800_0000)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let mut dong = String::new();
    std::io::BufReader::new(cha.stdout.take().unwrap()).read_line(&mut dong).unwrap();
    // "con=<pid> job=true cac=<pid>,<pid>"
    assert!(dong.contains("job=true"), "{dong}");
    let cac: Vec<u32> = dong.split("cac=").nth(1).unwrap().trim().split(',').filter_map(|s| s.parse().ok()).collect();
    assert!(cac.len() >= 2, "{dong}");
    assert!(cac.iter().all(|&p| con_chay(p)));
    // Cha chết đột ngột (không kịp dọn): Job đóng theo, con và cháu phải chết.
    cha.kill().unwrap();
    let _ = cha.wait();
    assert!(cho_chet(&cac), "tiến trình CLI còn sống sau khi cha chết: {cac:?}");
}
