//! thu_xem_truoc <directory> <store file> [--co N] [--xoa-kho] [--chi-lay] [--theo-duoi] [--gioi-han-mb N] [--chi-duoi jpg]
//! thu_xem_truoc <thư mục> <tệp kho> [--co N] [--xoa-kho] [--chi-lay] [--theo-duoi] [--gioi-han-mb N] [--chi-duoi jpg]
//!
//! Create thumbnails for the files in a directory (non-recursive) and print measurements. Prints only numbers
//! (and file extensions with --theo-duoi), never file names.
//!   --xoa-kho   delete the store before opening (measure a true first run)
//!   --chi-lay   do not create, only open the store and fetch (measure a first run in a fresh process)
//! Tạo hình cho các tệp trong một thư mục (không đệ quy) rồi in số đo. Chỉ in số
//! (và đuôi tệp khi có --theo-duoi), không in tên tệp.
//!   --xoa-kho   xoá kho trước khi mở (đo lần đầu thật sự)
//!   --chi-lay   không tạo, chỉ mở kho và lấy (đo lần đầu trong tiến trình mới)
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use xem_truoc::{khoa_muc, CauHinh, KetQuaHinh, KhoXemTruoc, Nguon, UuTien};

fn main() {
    let ts: Vec<String> = std::env::args().collect();
    if ts.len() < 3 {
        eprintln!("cách dùng: thu_xem_truoc <thư mục> <tệp kho> [--co N] [--xoa-kho] [--chi-lay] [--theo-duoi] [--gioi-han-mb N]");
        std::process::exit(2);
    }
    let thu_muc = PathBuf::from(&ts[1]);
    let duong_kho = PathBuf::from(&ts[2]);
    let co_ten = |t: &str| ts.iter().any(|x| x == t);
    let so_sau = |t: &str| ts.iter().position(|x| x == t).and_then(|i| ts.get(i + 1)).and_then(|v| v.parse::<u64>().ok());
    let co = so_sau("--co").unwrap_or(256) as u32;
    if co_ten("--xoa-kho") {
        for duoi in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{duoi}", duong_kho.display()));
        }
    }

    // List using the app core, as the UI will.
    // Liệt kê bằng lõi ứng dụng, như giao diện sẽ làm.
    let muc = loi::liet_ke(&thu_muc).expect("liệt kê thư mục");
    let mut ds: Vec<(PathBuf, i64, u64)> = muc.iter().filter_map(|m| khoa_muc(&thu_muc, m)).collect();
    if let Some(i) = ts.iter().position(|x| x == "--chi-duoi") {
        let d = ts[i + 1].to_lowercase();
        ds.retain(|x| x.0.extension().is_some_and(|e| e.to_string_lossy().to_lowercase() == d));
    }
    ds.sort();
    println!("so_tep={}", ds.len());

    let mut ch = CauHinh { duong_dan_kho: Some(duong_kho.clone()), ..Default::default() };
    if let Some(mb) = so_sau("--gioi-han-mb") {
        ch.gioi_han_byte = mb * 1024 * 1024;
    }
    let t_mo = Instant::now();
    let (kho, rx) = KhoXemTruoc::mo(ch).expect("mở kho");
    println!("giay_mo_kho={:.4}", t_mo.elapsed().as_secs_f64());

    if !co_ten("--chi-lay") {
        tao(&kho, &rx, &ds, co, co_ten("--theo-duoi"));
    }

    // Fetch the whole directory back from the store (one call, as when reopening a directory).
    // Lấy lại cả thư mục từ kho (một lần gọi, như khi mở lại thư mục).
    for lan in 1..=3 {
        let t = Instant::now();
        let kq = kho.lay_ngay_nhieu(&ds, co);
        let s = t.elapsed().as_secs_f64();
        let co_hinh = kq.iter().filter(|k| matches!(k, Some(KetQuaHinh::Co(_)))).count();
        let khong = kq.iter().filter(|k| matches!(k, Some(KetQuaHinh::KhongCoHinh))).count();
        println!("lay_lai lan={lan} giay={s:.4} co_hinh={co_hinh} khong_hinh={khong} chua_co={}", kq.len() - co_hinh - khong);
    }

    kho.cho_ranh(Duration::from_secs(60));
    let tk = kho.thong_ke();
    println!(
        "kho so_hinh={} so_khong_hinh={} kb_dung={} kb_tep={} so_loi_ghi={}",
        tk.so_hinh, tk.so_khong_hinh, tk.byte_dung / 1024, tk.byte_tep / 1024, tk.so_loi_ghi
    );
    // Let the thread pools go fully idle, then measure memory.
    // Để các bể luồng rảnh hẳn rồi đo bộ nhớ.
    std::thread::sleep(Duration::from_secs(2));
    let (ws, rieng) = bo_nho();
    println!("bo_nho_khi_ranh mb_working_set={:.1} mb_private={:.1}", ws, rieng);
    drop(kho);
}

fn tao(kho: &KhoXemTruoc, rx: &std::sync::mpsc::Receiver<xem_truoc::HinhXong>, ds: &[(PathBuf, i64, u64)], co: u32, theo_duoi: bool) {
    let t0 = Instant::now();
    kho.yeu_cau(ds.iter().map(|x| &x.0), co, UuTien::Cao);
    let mut theo_nguon: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut duoi: BTreeMap<String, (usize, usize, String)> = BTreeMap::new();
    let mut ms_pdf = Vec::new();
    let mut giay_anh_xong = 0.0;
    for _ in 0..ds.len() {
        let x = rx.recv_timeout(Duration::from_secs(300)).expect("kết quả");
        let co_hinh = matches!(x.ket_qua, KetQuaHinh::Co(_));
        let e = theo_nguon.entry(format!("{:?}", x.nguon)).or_default();
        e.0 += 1;
        e.1 += co_hinh as usize;
        if x.nguon == Nguon::Wic {
            giay_anh_xong = t0.elapsed().as_secs_f64();
        }
        if x.nguon == Nguon::Pdf {
            ms_pdf.push(x.thoi_gian.as_secs_f64() * 1e3);
        }
        if theo_duoi {
            let d = x.duong_dan.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            let e = duoi.entry(d).or_default();
            e.0 += 1;
            e.1 += co_hinh as usize;
            e.2 = format!("{:?}", x.nguon);
        }
    }
    println!("lan_dau giay_tat_ca={:.4} giay_anh_wic_xong={:.4}", t0.elapsed().as_secs_f64(), giay_anh_xong);
    for (n, (so, co_hinh)) in &theo_nguon {
        println!("nguon={n} so={so} co_hinh={co_hinh}");
    }
    if !ms_pdf.is_empty() {
        let tb = ms_pdf.iter().sum::<f64>() / ms_pdf.len() as f64;
        let max = ms_pdf.iter().cloned().fold(0.0, f64::max);
        let min = ms_pdf.iter().cloned().fold(f64::MAX, f64::min);
        println!("pdf so={} ms_min={min:.1} ms_tb={tb:.1} ms_max={max:.1}", ms_pdf.len());
        let theo_thu_tu: Vec<String> = ms_pdf.iter().map(|m| format!("{m:.1}")).collect();
        println!("pdf ms_theo_thu_tu_xong={}", theo_thu_tu.join(","));
    }
    for (d, (so, co_hinh, nguon)) in &duoi {
        println!("duoi={d} so={so} co_hinh={co_hinh} nguon={nguon}");
    }
    let t = Instant::now();
    kho.cho_ranh(Duration::from_secs(120));
    println!("giay_ghi_kho_xong_sau_do={:.4}", t.elapsed().as_secs_f64());
}

/// (MB working set, MB private memory) of this process.
/// (MB working set, MB bộ nhớ riêng) của tiến trình này.
fn bo_nho() -> (f64, f64) {
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
    use windows::Win32::System::Threading::GetCurrentProcess;
    let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
    let cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    let ok = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, cb) };
    if ok.is_err() {
        return (0.0, 0.0);
    }
    let mb = |b: usize| b as f64 / 1048576.0;
    (mb(m.WorkingSetSize), mb(m.PrivateUsage))
}
