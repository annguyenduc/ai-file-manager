//! Shared parts of the measurement examples: time since process creation, memory, argument parsing.
//! Prints only measurements, never any file name or path.
//! Phần dùng chung của các ví dụ đo: giờ từ lúc tạo tiến trình, bộ nhớ, đọc tham số.
//! Chỉ in số đo, không in tên tệp hay đường dẫn nào.

#![allow(dead_code)]

use std::path::PathBuf;

#[repr(C)]
#[derive(Default)]
struct Pmc {
    cb: u32,
    page_fault_count: u32,
    peak_working_set: usize,
    working_set: usize,
    quota_peak_paged: usize,
    quota_paged: usize,
    quota_peak_nonpaged: usize,
    quota_nonpaged: usize,
    pagefile: usize,
    peak_pagefile: usize,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> isize;
    fn K32GetProcessMemoryInfo(h: isize, pmc: *mut Pmc, cb: u32) -> i32;
    fn GetProcessTimes(h: isize, tao: *mut u64, thoat: *mut u64, nhan: *mut u64, user: *mut u64) -> i32;
    fn GetSystemTimePreciseAsFileTime(t: *mut u64);
}

/// Seconds since Windows created this process.
/// Số giây từ lúc Windows tạo tiến trình này.
pub fn giay_tu_luc_tao() -> f64 {
    let (mut tao, mut a, mut b, mut c, mut nay) = (0u64, 0u64, 0u64, 0u64, 0u64);
    unsafe {
        GetProcessTimes(GetCurrentProcess(), &mut tao, &mut a, &mut b, &mut c);
        GetSystemTimePreciseAsFileTime(&mut nay);
    }
    (nay as f64 - tao as f64) / 1e7
}

/// (working set, peak, private bytes) in MB.
/// (bộ nhớ làm việc, cao nhất, bộ nhớ riêng) tính bằng MB.
pub fn bo_nho_mb() -> (f64, f64, f64) {
    let mut p = Pmc { cb: std::mem::size_of::<Pmc>() as u32, ..Default::default() };
    unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut p, p.cb) };
    let mb = |v: usize| v as f64 / 1048576.0;
    (mb(p.working_set), mb(p.peak_working_set), mb(p.pagefile))
}

/// Arguments: `--luu <folder>`, `--goc <root>` (repeatable), the rest are keywords.
/// Tham số: `--luu <thư mục>`, `--goc <gốc>` (lặp được), còn lại là từ khoá.
pub struct ThamSo {
    pub luu: Option<PathBuf>,
    pub goc: Vec<PathBuf>,
    pub tu_khoa: Vec<String>,
}

pub fn doc_tham_so() -> ThamSo {
    let mut ts = ThamSo { luu: None, goc: Vec::new(), tu_khoa: Vec::new() };
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--luu" => ts.luu = it.next().map(PathBuf::from),
            "--goc" => ts.goc.extend(it.next().map(PathBuf::from)),
            _ => ts.tu_khoa.push(a),
        }
    }
    ts
}

/// Total size of the index files (.tim) in the save folder.
/// Tổng kích thước các tệp chỉ mục (.tim) trong thư mục lưu.
pub fn kich_thuoc_luu(thu_muc: &std::path::Path) -> (usize, u64) {
    let mut so = 0;
    let mut tong = 0;
    if let Ok(rd) = std::fs::read_dir(thu_muc) {
        for e in rd.flatten() {
            if e.path().extension().is_some_and(|x| x == "tim") {
                so += 1;
                tong += e.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
    }
    (so, tong)
}
