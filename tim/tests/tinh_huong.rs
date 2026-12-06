//! Hard cases on a fake folder in `ung_dung/thu_nghiem/tam_kiem_thu/tim/`:
//! lost journal track (background re-walk), unopenable folder (retry
//! queue), root without a journal (periodic re-walk).
//! Các tình huống khó trên thư mục giả trong `ung_dung/thu_nghiem/tam_kiem_thu/tim/`:
//! mất dấu nhật ký (duyệt lại ở nền), thư mục không mở được (hàng chờ thử
//! lại), gốc không có nhật ký (duyệt định kỳ).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use tim::{CauHinh, ChiMuc, TrangThai};

fn thu_muc_thu(ten: &str) -> PathBuf {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("thu_nghiem").join("tam_kiem_thu").join("tim").join(format!("{ten}_{}", std::process::id()));
    let p = std::path::absolute(&p).unwrap();
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

fn cau_hinh(goc: &Path, luu: &Path) -> CauHinh {
    CauHinh {
        cac_goc: vec![goc.to_path_buf()],
        thu_muc_luu: luu.to_path_buf(),
        chu_ky_theo_doi: Duration::from_millis(100),
        ..CauHinh::default()
    }
}

fn cho(cm: &ChiMuc, q: &str, can: usize, toi_da: u64) -> Duration {
    let t = Instant::now();
    loop {
        let kq = cm.tim(q, 10);
        if kq.tong_so == can {
            return t.elapsed();
        }
        assert!(t.elapsed() < Duration::from_secs(toi_da), "quá {toi_da} giây chờ '{q}' = {can}: {kq:?} {:?}", cm.trang_thai());
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn tep_luu(luu: &Path) -> PathBuf {
    fs::read_dir(luu).unwrap().map(|e| e.unwrap().path()).find(|p| p.extension().is_some_and(|x| x == "tim")).unwrap()
}

#[test]
fn mat_dau_nhat_ky_thi_duyet_lai_o_nen() {
    let goc = thu_muc_thu("mat_dau");
    let luu = thu_muc_thu("luu_mat_dau");
    fs::write(goc.join("có sẵn.txt"), b"x").unwrap();
    let cm = ChiMuc::mo(cau_hinh(&goc, &luu));
    assert!(cm.doi_san_sang(Duration::from_secs(60)));
    cm.dong();
    drop(cm);
    // Corrupt the journal ID in the save file (bytes 32..40): the next open treats it as lost track.
    // Làm hỏng mã nhật ký trong tệp lưu (byte 32..40): lần mở sau coi như mất dấu.
    let tep = tep_luu(&luu);
    let mut b = fs::read(&tep).unwrap();
    b[32..40].copy_from_slice(&0x1234_5678_9ABC_DEF0u64.to_le_bytes());
    fs::write(&tep, &b).unwrap();
    fs::write(goc.join("tạo lúc đóng.txt"), b"x").unwrap();

    let cm = ChiMuc::mo(cau_hinh(&goc, &luu));
    assert!(cm.doi_san_sang(Duration::from_secs(60)));
    // The old list is usable right away; after the re-walk the new file is there too.
    // Danh sách cũ dùng được ngay; sau khi duyệt lại thì có cả tệp mới.
    assert_eq!(cm.tim("co san", 10).tong_so, 1);
    cho(&cm, "tao luc dong", 1, 20);
    let t = Instant::now();
    while !matches!(cm.trang_thai(), TrangThai::SanSang { .. }) {
        assert!(t.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(20));
    }
    // After the re-walk the journal is still followed normally.
    // Sau khi duyệt lại vẫn theo nhật ký bình thường.
    fs::write(goc.join("sau duyet lai.txt"), b"x").unwrap();
    cho(&cm, "sau duyet lai", 1, 10);
    cm.dong();
    drop(cm);
    let _ = fs::remove_dir_all(&goc);
    let _ = fs::remove_dir_all(&luu);
}

/// Remove the permission block when going out of scope, even if the test fails midway.
/// Gỡ quyền chặn khi ra khỏi tầm, kể cả khi kiểm thử hỏng giữa chừng.
struct ChanQuyen(PathBuf, String);
impl Drop for ChanQuyen {
    fn drop(&mut self) {
        let _ = Command::new("icacls").arg(&self.0).args(["/remove:d", &self.1]).output();
    }
}

#[test]
fn thu_muc_bi_chan_vao_hang_cho_thu_lai() {
    let goc = thu_muc_thu("chan");
    let luu = thu_muc_thu("luu_chan");
    let bi_chan = goc.join("bi_chan");
    fs::create_dir_all(&bi_chan).unwrap();
    fs::write(bi_chan.join("an trong.txt"), b"x").unwrap();
    let nguoi = std::env::var("USERNAME").unwrap();
    // Block the user's own list permission (RD) on the test folder.
    // Chặn quyền liệt kê (RD) của chính người dùng trên thư mục thử.
    let ra = Command::new("icacls").arg(&bi_chan).args(["/deny", &format!("{nguoi}:(RD)")]).output().unwrap();
    assert!(ra.status.success());
    let chan = ChanQuyen(bi_chan.clone(), nguoi);

    let cm = ChiMuc::mo(cau_hinh(&goc, &luu));
    assert!(cm.doi_san_sang(Duration::from_secs(60)));
    assert_eq!(cm.tim("bi_chan", 10).tong_so, 1);
    assert_eq!(cm.tim("an trong", 10).tong_so, 0);
    // Unblock: changing permissions does not produce a rename record in the journal, so only
    // the retry queue can bring the files inside into the index.
    // Gỡ chặn: đổi quyền không sinh bản ghi đổi tên trong nhật ký, nên chỉ
    // hàng chờ thử lại mới đưa được tệp bên trong vào.
    drop(chan);
    let tre = cho(&cm, "an trong", 1, 15);
    eprintln!("thấy tệp trong thư mục vừa gỡ chặn sau {:.1} giây", tre.as_secs_f64());
    cm.dong();
    drop(cm);
    let _ = fs::remove_dir_all(&goc);
    let _ = fs::remove_dir_all(&luu);
}

#[test]
fn goc_khong_nhat_ky_duyet_dinh_ky() {
    let goc = thu_muc_thu("khong_nk");
    let luu = thu_muc_thu("luu_khong_nk");
    fs::create_dir_all(goc.join("Thư mục")).unwrap();
    fs::write(goc.join("Thư mục").join("Tệp đầu.txt"), b"x").unwrap();
    let ch = CauHinh { ep_khong_nhat_ky: true, chu_ky_duyet_khong_nhat_ky: Duration::from_secs(1), ..cau_hinh(&goc, &luu) };
    let cm = ChiMuc::mo(ch.clone());
    assert!(cm.doi_san_sang(Duration::from_secs(60)));
    assert_eq!(cm.tim("tep dau", 10).tong_so, 1);
    fs::write(goc.join("Thư mục").join("Tệp sau.txt"), b"x").unwrap();
    fs::remove_file(goc.join("Thư mục").join("Tệp đầu.txt")).unwrap();
    cho(&cm, "tep sau", 1, 10);
    cho(&cm, "tep dau", 0, 10);
    cm.dong();
    drop(cm);
    // Reopen: the saved list is usable right away, then re-walked in the background.
    // Mở lại: danh sách đã lưu dùng được ngay, rồi duyệt lại ở nền.
    fs::write(goc.join("lúc đóng.txt"), b"x").unwrap();
    let cm = ChiMuc::mo(ch);
    assert!(cm.doi_san_sang(Duration::from_secs(60)));
    assert_eq!(cm.tim("tep sau", 10).tong_so, 1);
    cho(&cm, "luc dong", 1, 10);
    cm.dong();
    drop(cm);
    let _ = fs::remove_dir_all(&goc);
    let _ = fs::remove_dir_all(&luu);
}
