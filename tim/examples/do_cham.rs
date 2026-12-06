//! Slow-walk diagnosis: walk a whole root with many threads like `duyet.rs` (CreateFileW
//! + GetFileInformationByHandleEx class 19, not following junctions/symlinks), time
//! each folder, print the slowest folders.
//! Does NOT print paths: each level is printed only if it is a well-known system name on
//! the allowlist, otherwise `*`. Includes attributes, reparse tag, entry count, error code.
//! Chẩn đoán duyệt chậm: duyệt cả gốc nhiều luồng giống `duyet.rs` (CreateFileW
//! + GetFileInformationByHandleEx lớp 19, không đi theo junction/symlink), bấm
//! giờ từng thư mục, in các thư mục chậm nhất.
//! KHÔNG in đường dẫn: mỗi tầng chỉ in nếu là tên hệ thống quen thuộc trong danh
//! sách trắng, còn lại in `*`. Kèm thuộc tính, thẻ reparse, số mục, mã lỗi.
//!
//! Usage: `cargo run --release --example do_cham -- [--goc C:] [--luong N] [--nguong-ms 200]`
//! Dùng: `cargo run --release --example do_cham -- [--goc C:] [--luong N] [--nguong-ms 200]`

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Instant;

#[link(name = "kernel32")]
extern "system" {
    fn CreateFileW(ten: *const u16, access: u32, share: u32, sec: *mut c_void, disp: u32, flags: u32, mau: isize) -> isize;
    fn CloseHandle(h: isize) -> i32;
    fn GetLastError() -> u32;
    fn GetFileInformationByHandleEx(h: isize, lop: u32, dem: *mut c_void, kich: u32) -> i32;
}

const TRANG: &[&str] = &[
    "Windows", "Program Files", "Program Files (x86)", "ProgramData", "Users", "$Recycle.Bin", "System Volume Information",
    "AppData", "Local", "LocalLow", "Roaming", "Microsoft", "Packages", "Temp", "WinSxS", "System32", "SysWOW64", "Default",
    "Public", "Documents", "Desktop", "Downloads", "OneDrive", "Windows Defender", "Package Cache", "Installer", "assembly",
    "WindowsApps", "Google", "Mozilla", "Programs", "node_modules", ".git", "target", "Cache", "Code Cache", "INetCache",
    "Edge", "Chrome", "User Data", "CrashDumps", "Logs", "servicing", "SoftwareDistribution", "Prefetch", "WER",
    "$WinREAgent", "Recovery", "PerfLogs", "inetpub", "Config.Msi", "Docker", "wsl", "WSL", ".cargo", ".rustup", "registry",
    "toolchains", ".vscode", "extensions", "Claude", "AnthropicClaude", "claude", ".claude", "Temporary Internet Files",
    "IdentityCRL", "Caches", "History", "Explorer", "Cookies", "Speech", "Diagnosis", "LiveKernelReports", "Fonts", "OneDriveTemp",
];

struct Viec {
    duong: Vec<u16>,
    hien: Vec<String>, // name masked by the allowlist / tên đã che theo danh sách trắng
    sau: u32,
    attrs: u32,
    the: u32,
}

struct Cham {
    ms_mo: f64,
    ms_liet_ke: f64,
    luc: f64,
    so_muc: usize,
    so_tm: usize,
    hien: String,
    sau: u32,
    attrs: u32,
    the: u32,
    loi: u32,
}

fn che(ten: &[u16]) -> String {
    let s = String::from_utf16_lossy(ten);
    if TRANG.iter().any(|t| t.eq_ignore_ascii_case(&s)) {
        s
    } else {
        "*".into()
    }
}

fn main() {
    let mut goc = "C:".to_string();
    let mut so_luong = std::thread::available_parallelism().map(|v| v.get()).unwrap_or(8).clamp(4, 32);
    let mut nguong = 200.0f64;
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--goc" => goc = it.next().unwrap_or(goc),
            "--luong" => so_luong = it.next().and_then(|s| s.parse().ok()).unwrap_or(so_luong),
            "--nguong-ms" => nguong = it.next().and_then(|s| s.parse().ok()).unwrap_or(nguong),
            _ => {}
        }
    }
    let dau: Vec<u16> = format!("\\\\?\\{}", goc.trim_end_matches('\\')).encode_utf16().collect();
    let hang = Mutex::new(vec![Viec { duong: dau, hien: vec![], sau: 0, attrs: 0x10, the: 0 }]);
    let bao = Condvar::new();
    let con_lai = AtomicUsize::new(1);
    let tong_muc = AtomicUsize::new(0);
    let tong_tm = AtomicUsize::new(0);
    let so_loi = AtomicUsize::new(0);
    let t0 = Instant::now();
    let cham: Mutex<Vec<Cham>> = Mutex::new(Vec::new());
    let tong_ms_theo_the: Mutex<std::collections::HashMap<u32, (usize, f64)>> = Mutex::new(Default::default());
    // Per ~5-second window: (entry count, folder count, summed ms across threads).
    // Theo khoảng 5 giây: (số mục, số thư mục, ms cộng dồn của các luồng).
    let dong_thoi_gian: Mutex<Vec<(usize, usize, f64)>> = Mutex::new(Vec::new());
    // Per masked top-4 levels: (folder count, entry count, summed ms).
    // Theo 4 tầng đầu đã che: (số thư mục, số mục, ms cộng dồn).
    let theo_nhanh: Mutex<std::collections::HashMap<String, (usize, usize, f64)>> = Mutex::new(Default::default());
    std::thread::scope(|s| {
        for _ in 0..so_luong {
            s.spawn(|| {
                let mut dem = vec![0u64; 8192];
                loop {
                    let viec = {
                        let mut q = hang.lock().unwrap();
                        loop {
                            if let Some(v) = q.pop() {
                                break Some(v);
                            }
                            if con_lai.load(Ordering::SeqCst) == 0 {
                                break None;
                            }
                            q = bao.wait(q).unwrap();
                        }
                    };
                    let Some(v) = viec else {
                        bao.notify_all();
                        return;
                    };
                    let mut con: Vec<Viec> = Vec::new();
                    let bd = Instant::now();
                    let mut p = v.duong.clone();
                    p.extend_from_slice(&[b'\\' as u16, 0]);
                    let h = unsafe { CreateFileW(p.as_ptr(), 0x0010_0001, 7, std::ptr::null_mut(), 3, 0x0220_0000, 0) };
                    let ms_mo = bd.elapsed().as_secs_f64() * 1000.0;
                    let mut so_muc = 0usize;
                    let mut loi = 0u32;
                    if h == -1 {
                        loi = unsafe { GetLastError() };
                        so_loi.fetch_add(1, Ordering::Relaxed);
                    } else {
                        let goc_b = dem.as_mut_ptr() as *mut u8;
                        loop {
                            let ok = unsafe { GetFileInformationByHandleEx(h, 19, goc_b as *mut c_void, 65536) };
                            if ok == 0 {
                                let ma = unsafe { GetLastError() };
                                if ma != 18 {
                                    loi = ma;
                                }
                                break;
                            }
                            let mut vt = 0usize;
                            loop {
                                let (ke, attrs, ten, the) = unsafe {
                                    let q = goc_b.add(vt);
                                    let ke = *(q as *const u32) as usize;
                                    let attrs = *(q.add(56) as *const u32);
                                    let dai = *(q.add(60) as *const u32) as usize / 2;
                                    let the = *(q.add(68) as *const u32);
                                    (ke, attrs, std::slice::from_raw_parts(q.add(88) as *const u16, dai), the)
                                };
                                if ten != [46] && ten != [46, 46] {
                                    so_muc += 1;
                                    if attrs & 0x10 != 0 && !(attrs & 0x400 != 0 && the & 0x2000_0000 != 0) {
                                        let mut d = v.duong.clone();
                                        d.push(b'\\' as u16);
                                        d.extend_from_slice(ten);
                                        let mut hien = v.hien.clone();
                                        if hien.len() < 6 {
                                            hien.push(che(ten));
                                        }
                                        con.push(Viec { duong: d, hien, sau: v.sau + 1, attrs, the: if attrs & 0x400 != 0 { the } else { 0 } });
                                    }
                                }
                                if ke == 0 {
                                    break;
                                }
                                vt += ke;
                            }
                        }
                        unsafe { CloseHandle(h) };
                    }
                    let ms = bd.elapsed().as_secs_f64() * 1000.0;
                    tong_muc.fetch_add(so_muc, Ordering::Relaxed);
                    tong_tm.fetch_add(1, Ordering::Relaxed);
                    {
                        let mut m = tong_ms_theo_the.lock().unwrap();
                        let e = m.entry(v.the).or_insert((0, 0.0));
                        e.0 += 1;
                        e.1 += ms;
                    }
                    {
                        let o = (t0.elapsed().as_secs_f64() / 5.0) as usize;
                        let mut d = dong_thoi_gian.lock().unwrap();
                        if d.len() <= o {
                            d.resize(o + 1, (0, 0, 0.0));
                        }
                        d[o].0 += so_muc;
                        d[o].1 += 1;
                        d[o].2 += ms;
                        let k = v.hien.iter().take(4).cloned().collect::<Vec<_>>().join("\\");
                        let mut n = theo_nhanh.lock().unwrap();
                        let e = n.entry(k).or_insert((0, 0, 0.0));
                        e.0 += 1;
                        e.1 += so_muc;
                        e.2 += ms;
                    }
                    if ms >= nguong {
                        cham.lock().unwrap().push(Cham {
                            ms_mo,
                            ms_liet_ke: ms - ms_mo,
                            luc: t0.elapsed().as_secs_f64(),
                            so_muc,
                            so_tm: con.len(),
                            hien: v.hien.join("\\"),
                            sau: v.sau,
                            attrs: v.attrs,
                            the: v.the,
                            loi,
                        });
                    }
                    if !con.is_empty() {
                        con_lai.fetch_add(con.len(), Ordering::SeqCst);
                        hang.lock().unwrap().append(&mut con);
                        bao.notify_all();
                    }
                    if con_lai.fetch_sub(1, Ordering::SeqCst) == 1 {
                        let _g = hang.lock().unwrap();
                        bao.notify_all();
                    }
                }
            });
        }
    });
    let giay = t0.elapsed().as_secs_f64();
    println!(
        "Duyệt chẩn đoán: {} luồng, {} mục, {} thư mục đã mở thử, {} không mở được, {:.2} giây",
        so_luong,
        tong_muc.load(Ordering::SeqCst),
        tong_tm.load(Ordering::SeqCst),
        so_loi.load(Ordering::SeqCst),
        giay
    );
    let mut v = cham.into_inner().unwrap();
    v.sort_by(|a, b| (b.ms_mo + b.ms_liet_ke).partial_cmp(&(a.ms_mo + a.ms_liet_ke)).unwrap());
    let tong_cham: f64 = v.iter().map(|c| c.ms_mo + c.ms_liet_ke).sum();
    println!("Thư mục chậm hơn {nguong} ms: {} cái, cộng {:.1} giây", v.len(), tong_cham / 1000.0);
    for c in v.iter().take(40) {
        println!(
            "  {:>8.0} ms (mở {:.0}, liệt kê {:.0}) lúc {:>6.1}s, {} mục, {} tm con, sâu {}, thuộc tính 0x{:x}, thẻ 0x{:x}, lỗi {} | {}",
            c.ms_mo + c.ms_liet_ke,
            c.ms_mo,
            c.ms_liet_ke,
            c.luc,
            c.so_muc,
            c.so_tm,
            c.sau,
            c.attrs,
            c.the,
            c.loi,
            c.hien
        );
    }
    let mut m: Vec<(u32, (usize, f64))> = tong_ms_theo_the.into_inner().unwrap().into_iter().collect();
    m.sort_by(|a, b| b.1 .1.partial_cmp(&a.1 .1).unwrap());
    println!("Tổng thời gian theo thẻ reparse của thư mục (0 = thư mục thường):");
    for (the, (so, ms)) in m {
        println!("  thẻ 0x{the:x}: {so} thư mục, {:.1} giây cộng dồn", ms / 1000.0);
    }
    println!("Theo khoảng 5 giây (số mục, số thư mục, số luồng bận trung bình):");
    for (i, (m, d, ms)) in dong_thoi_gian.into_inner().unwrap().iter().enumerate() {
        println!("  {:>4}-{:<4}s: {m} mục, {d} thư mục, {:.1} luồng bận", i * 5, i * 5 + 5, ms / 5000.0);
    }
    let mut n: Vec<(String, (usize, usize, f64))> = theo_nhanh.into_inner().unwrap().into_iter().collect();
    n.sort_by(|a, b| b.1 .2.partial_cmp(&a.1 .2).unwrap());
    println!("15 nhánh (4 tầng đầu, đã che) tốn nhiều thời gian nhất:");
    for (k, (d, m, ms)) in n.iter().take(15) {
        println!("  {:.1} giây cộng dồn, {d} thư mục, {m} mục | {}", ms / 1000.0, if k.is_empty() { "(gốc)" } else { k });
    }
}
