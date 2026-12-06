//! Measure the first indexing of one root and split the time per phase via the public API:
//! walk (progress counter still rising), merge + build folded names + sort lookup table (until
//! ready), save (until the .tim file appears). Read entry and folder counts from the header of
//! the .tim file. Also reports process CPU and whole-machine CPU during the measurement.
//! ONLY prints counts and timings, NEVER file names or paths.
//! Đo lập chỉ mục lần đầu một gốc và tách thời gian từng pha qua API công khai:
//! duyệt (bộ đếm tiến độ còn tăng), gộp + dựng gập + xếp bảng tra (tới lúc sẵn
//! sàng), lưu (tới lúc tệp .tim xuất hiện). Đọc số mục và số thư mục ở phần đầu
//! tệp .tim. Kèm CPU của tiến trình và CPU cả máy trong lúc đo.
//! CHỈ in số đếm và thời gian, KHÔNG in tên tệp hay đường dẫn.
//!
//! Usage: `cargo run --release --example do_lap -- --luu <NEW save folder> [--goc C:] [--luong N] [--find]`
//! `--find` = force the FindFirstFileExW branch (treat the root as a drive without a journal).
//! Dùng: `cargo run --release --example do_lap -- --luu <thư mục lưu MỚI> [--goc C:] [--luong N] [--find]`
//! `--find` = ép nhánh FindFirstFileExW (coi gốc như ổ không có nhật ký).

use std::io::Read;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use tim::{CauHinh, ChiMuc, TrangThai};

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> isize;
    fn GetProcessTimes(h: isize, tao: *mut u64, thoat: *mut u64, nhan: *mut u64, user: *mut u64) -> i32;
    fn GetSystemTimes(idle: *mut u64, nhan: *mut u64, user: *mut u64) -> i32;
}

/// (process CPU, machine idle, machine busy) in seconds.
/// (CPU tiến trình, idle cả máy, bận cả máy) tính bằng giây.
fn cpu() -> (f64, f64, f64) {
    let (mut a, mut b, mut k, mut u) = (0u64, 0u64, 0u64, 0u64);
    let (mut si, mut sk, mut su) = (0u64, 0u64, 0u64);
    unsafe {
        GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u);
        GetSystemTimes(&mut si, &mut sk, &mut su);
    }
    // System kernel time already includes idle.
    // Thời gian nhân của hệ thống đã gồm cả idle.
    ((k + u) as f64 / 1e7, si as f64 / 1e7, (sk + su - si) as f64 / 1e7)
}

fn main() {
    let mut luu: Option<PathBuf> = None;
    let mut goc = PathBuf::from("C:");
    let mut ch = CauHinh::default();
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--luu" => luu = it.next().map(PathBuf::from),
            "--goc" => goc = it.next().map(PathBuf::from).unwrap_or(goc),
            "--luong" => ch.so_luong = it.next().and_then(|s| s.parse().ok()).unwrap_or(ch.so_luong),
            "--find" => ch.ep_khong_nhat_ky = true,
            _ => {}
        }
    }
    let Some(luu) = luu else {
        println!("Thiếu --luu <thư mục lưu mới>");
        return;
    };
    if std::fs::read_dir(&luu).is_ok_and(|mut d| d.next().is_some()) {
        println!("Thư mục lưu phải trống (đo lập lần đầu)");
        return;
    }
    ch.thu_muc_luu = luu.clone();
    ch.cac_goc = vec![goc];
    let so_luong = ch.so_luong;
    let find = ch.ep_khong_nhat_ky;

    let c0 = cpu();
    let t0 = Instant::now();
    let cm = ChiMuc::mo(ch);
    let mut dem_cu = 0u64;
    let mut luc_doi_cuoi = 0.0f64; // last time the progress counter was still rising / lần cuối bộ đếm tiến độ còn tăng
    let mut moc_dem: Vec<(f64, u64)> = Vec::new();
    let mut lan_moc = 0.0;
    let giay_san_sang;
    let so_muc;
    loop {
        std::thread::sleep(Duration::from_millis(10));
        let t = t0.elapsed().as_secs_f64();
        match cm.trang_thai() {
            TrangThai::DangLapLanDau { so_muc_da_dem } => {
                if so_muc_da_dem != dem_cu {
                    dem_cu = so_muc_da_dem;
                    luc_doi_cuoi = t;
                }
                if t - lan_moc >= 5.0 {
                    moc_dem.push((t, so_muc_da_dem));
                    lan_moc = t;
                }
            }
            TrangThai::SanSang { so_muc: s, .. } => {
                giay_san_sang = t;
                so_muc = s;
                break;
            }
            TrangThai::Loi(l) => {
                println!("Lỗi: {} ký tự", l.chars().count());
                return;
            }
            _ => {}
        }
        if t > 900.0 {
            println!("Quá 900 giây chưa sẵn sàng");
            return;
        }
    }
    let c1 = cpu();
    // Wait for the .tim file to appear (the background thread saves right after reporting ready).
    // Chờ tệp .tim xuất hiện (luồng nền lưu ngay sau khi báo sẵn sàng).
    let tep_tim = || {
        std::fs::read_dir(&luu).ok().and_then(|rd| rd.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "tim")))
    };
    let tep = loop {
        if let Some(p) = tep_tim() {
            break Some(p);
        }
        if t0.elapsed().as_secs_f64() - giay_san_sang > 120.0 {
            break None;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let giay_luu_xong = t0.elapsed().as_secs_f64();
    let c2 = cpu();
    let t_dong = Instant::now();
    cm.dong();
    let giay_dong = t_dong.elapsed().as_secs_f64();

    let (mut n, mut nd, mut nb, mut dai) = (0u64, 0u64, 0u64, 0u64);
    if let Some(p) = &tep {
        let mut dau = [0u8; 64];
        if let Ok(mut f) = std::fs::File::open(p) {
            if f.read_exact(&mut dau).is_ok() {
                let u = |i: usize| u64::from_le_bytes(dau[i..i + 8].try_into().unwrap());
                n = u(8);
                nd = u(16);
                nb = u(24);
            }
        }
        dai = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
    }
    let so_lp = std::thread::available_parallelism().map(|v| v.get()).unwrap_or(0) as f64;
    let pct = |a: (f64, f64, f64), b: (f64, f64, f64)| {
        let bus = b.2 - a.2;
        let idle = b.1 - a.1;
        (100.0 * bus / (bus + idle).max(1e-9), b.0 - a.0)
    };
    let (may1, tt1) = pct(c0, c1);
    let (may2, tt2) = pct(c1, c2);
    println!("Cách liệt kê: {}; số luồng duyệt: {so_luong}; số luồng logic của máy: {so_lp}", if find { "FindFirstFileExW" } else { "GetFileInformationByHandleEx (lớp 19)" });
    println!("Số mục: {so_muc} (tệp lưu: {n} mục, {} thư mục kể cả gốc, khối tên {:.1} MB, tệp {:.1} MB)", nd, nb as f64 / 1048576.0, dai as f64 / 1048576.0);
    println!("Duyệt (tới lần cuối bộ đếm tăng, sai số 10 ms): {luc_doi_cuoi:.2} giây");
    println!("Gộp cây + xếp bảng tra + dựng gập (tới sẵn sàng): {:.2} giây", giay_san_sang - luc_doi_cuoi);
    println!("Sẵn sàng sau: {giay_san_sang:.2} giây kể từ ChiMuc::mo");
    println!("Lưu tệp (sẵn sàng -> tệp .tim có mặt): {:.2} giây; đóng: {giay_dong:.3} giây", giay_luu_xong - giay_san_sang);
    println!("CPU tiến trình tới sẵn sàng: {tt1:.1} giây ({:.1} lõi trung bình); CPU cả máy bận {may1:.1}%", tt1 / giay_san_sang.max(1e-9));
    println!("CPU tiến trình trong lúc lưu: {tt2:.2} giây; CPU cả máy bận {may2:.1}%");
    let moc: Vec<String> = moc_dem.iter().map(|(t, d)| format!("{t:.0}s:{d}")).collect();
    println!("Mốc tiến độ (giây:số mục): {}", moc.join(" "));
}
