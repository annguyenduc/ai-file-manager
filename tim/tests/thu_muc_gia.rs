//! Tests with a real fake folder on disk, in `ung_dung/thu_nghiem/tam_kiem_thu/tim/`:
//! first walk, following the journal while open (create, rename, delete files and
//! folders), saving on close, loading then catching up with changes made while closed.
//! Requires the `thu_nghiem` folder to be on an NTFS drive (drive C:).
//! Kiểm thử với thư mục giả thật trên ổ đĩa, trong `ung_dung/thu_nghiem/tam_kiem_thu/tim/`:
//! duyệt lần đầu, theo nhật ký khi đang mở (tạo, đổi tên, xoá tệp và thư
//! mục), lưu khi đóng, nạp rồi bắt kịp thay đổi xảy ra lúc đóng.
//! Cần thư mục `thu_nghiem` nằm trên ổ NTFS (ổ C:).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tim::{CauHinh, ChiMuc, TrangThai};

fn thu_muc_thu(ten: &str) -> PathBuf {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("thu_nghiem").join("tam_kiem_thu").join("tim").join(format!("{ten}_{}", std::process::id()));
    let p = std::path::absolute(&p).unwrap();
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

fn mo(goc: &Path, luu: &Path) -> ChiMuc {
    let ch = CauHinh {
        cac_goc: vec![goc.to_path_buf()],
        thu_muc_luu: luu.to_path_buf(),
        chu_ky_theo_doi: Duration::from_millis(100),
        ..CauHinh::default()
    };
    let cm = ChiMuc::mo(ch);
    assert!(cm.doi_san_sang(Duration::from_secs(60)), "không sẵn sàng: {:?}", cm.trang_thai());
    cm
}

/// Wait until `dk` holds for the search result of `q`, up to 10 seconds. Returns the wait time.
/// Chờ tới khi `dk` đúng với kết quả tìm `q`, tối đa 10 giây. Trả thời gian chờ.
fn cho(cm: &ChiMuc, q: &str, dk: impl Fn(&tim::KetQuaTim) -> bool) -> Duration {
    let t = Instant::now();
    loop {
        let kq = cm.tim(q, 50);
        if dk(&kq) {
            return t.elapsed();
        }
        assert!(t.elapsed() < Duration::from_secs(10), "quá 10 giây chờ '{q}': {kq:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn duoi(kq: &tim::KetQuaTim, i: usize, goc: &Path) -> String {
    kq.muc[i].duong_dan.strip_prefix(goc).unwrap().to_string_lossy().into_owned()
}

#[test]
fn duyet_theo_doi_luu_nap() {
    let goc = thu_muc_thu("gia");
    let luu = thu_muc_thu("luu");
    fs::create_dir_all(goc.join("Báo cáo")).unwrap();
    fs::write(goc.join("Báo cáo").join("Tiến độ tháng 11.docx"), b"x").unwrap();
    fs::create_dir_all(goc.join("a").join("b").join("c")).unwrap();
    fs::write(goc.join("a").join("b").join("c").join("Tệp sâu.txt"), b"x").unwrap();
    fs::write(goc.join("README.md"), b"x").unwrap();

    // 1. First build by walking.
    // 1. Lập lần đầu bằng duyệt.
    let cm = mo(&goc, &luu);
    match cm.trang_thai() {
        TrangThai::SanSang { so_muc, .. } => assert_eq!(so_muc, 7),
        t => panic!("trạng thái {t:?}"),
    }
    let kq = cm.tim("TIEN DO", 10);
    assert_eq!(kq.tong_so, 1);
    assert_eq!(duoi(&kq, 0, &goc), "Báo cáo\\Tiến độ tháng 11.docx");
    assert!(!kq.muc[0].la_thu_muc);
    let kq = cm.tim("bao", 10);
    assert!(kq.muc[0].la_thu_muc);

    // 2. Follow the journal while open.
    // 2. Theo nhật ký khi đang mở.
    fs::write(goc.join("Mới tạo.txt"), b"x").unwrap();
    let tre = cho(&cm, "moi tao", |k| k.tong_so == 1);
    eprintln!("độ trễ tạo tệp -> tìm thấy: {:.3} giây", tre.as_secs_f64());
    fs::rename(goc.join("Mới tạo.txt"), goc.join("Đã đổi tên.txt")).unwrap();
    cho(&cm, "da doi ten", |k| k.tong_so == 1);
    assert_eq!(cm.tim("moi tao", 10).tong_so, 0);
    fs::remove_file(goc.join("Đã đổi tên.txt")).unwrap();
    cho(&cm, "da doi ten", |k| k.tong_so == 0);

    // New folder with a file inside (created first, then the file written into it).
    // Thư mục mới có tệp bên trong (tạo rồi mới ghi tệp vào).
    fs::create_dir_all(goc.join("thư mục mới").join("con")).unwrap();
    fs::write(goc.join("thư mục mới").join("con").join("cháu.bin"), b"x").unwrap();
    let kq_dk = |k: &tim::KetQuaTim| k.tong_so == 1;
    cho(&cm, "chau.bin", kq_dk);

    // Rename a folder with a subtree: the subtree follows.
    // Đổi tên thư mục có nhánh con: nhánh đi theo.
    fs::rename(goc.join("a"), goc.join("a2")).unwrap();
    cho(&cm, "tep sau", |k| k.tong_so == 1 && duoi(k, 0, &goc).starts_with("a2\\"));
    // Move a folder elsewhere.
    // Chuyển thư mục sang chỗ khác.
    fs::rename(goc.join("a2").join("b"), goc.join("Báo cáo").join("b")).unwrap();
    cho(&cm, "tep sau", |k| k.tong_so == 1 && duoi(k, 0, &goc) == "Báo cáo\\b\\c\\Tệp sâu.txt");
    // Delete a whole subtree.
    // Xoá cả nhánh.
    fs::remove_dir_all(goc.join("Báo cáo").join("b")).unwrap();
    cho(&cm, "tep sau", |k| k.tong_so == 0);
    assert_eq!(cm.tim("c", 50).muc.iter().filter(|m| m.duong_dan.ends_with("c")).count(), 0);

    // 3. Close: save to disk.
    // 3. Đóng: lưu xuống đĩa.
    cm.dong();
    assert_eq!(cm.trang_thai(), TrangThai::DaDong);
    let so_tep = fs::read_dir(&luu).unwrap().filter(|e| e.as_ref().unwrap().path().extension().is_some_and(|x| x == "tim")).count();
    assert_eq!(so_tep, 1);
    drop(cm);

    // 4. Changes while closed, reopen: load the file and catch up from the journal.
    // 4. Thay đổi lúc đóng, mở lại: nạp tệp và bắt kịp theo nhật ký.
    fs::write(goc.join("Tạo lúc đóng.txt"), b"x").unwrap();
    fs::remove_file(goc.join("README.md")).unwrap();
    let cm = mo(&goc, &luu);
    assert_eq!(cm.tim("tao luc dong", 10).tong_so, 1);
    assert_eq!(cm.tim("readme", 10).tong_so, 0);
    assert_eq!(cm.tim("tien do", 10).tong_so, 1);
    cm.dong();
    drop(cm);

    let _ = fs::remove_dir_all(&goc);
    let _ = fs::remove_dir_all(&luu);
}

#[test]
fn tim_tu_luong_khac_trong_luc_cap_nhat() {
    let goc = thu_muc_thu("song_song");
    let luu = thu_muc_thu("luu_song_song");
    for i in 0..200 {
        fs::write(goc.join(format!("cu_{i}.txt")), b"x").unwrap();
    }
    let cm = std::sync::Arc::new(mo(&goc, &luu));
    let cm2 = cm.clone();
    let tim_luong = std::thread::spawn(move || {
        let mut lan = 0;
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(2) {
            let kq = cm2.tim("cu_", 5);
            assert_eq!(kq.tong_so, 200);
            lan += 1;
        }
        lan
    });
    for i in 0..300 {
        fs::write(goc.join(format!("moi_{i}.txt")), b"x").unwrap();
    }
    cho(&cm, "moi_", |k| k.tong_so == 300);
    assert!(tim_luong.join().unwrap() > 10);
    cm.dong();
    let _ = fs::remove_dir_all(&goc);
    let _ = fs::remove_dir_all(&luu);
}
