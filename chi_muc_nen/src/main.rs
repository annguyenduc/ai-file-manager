//! quanlytep_chimuc.exe: background indexing process (no window, no console).
//! quanlytep_chimuc.exe: tiến trình chỉ mục nền (không có cửa sổ, không có console).
//!
//! quanlytep_chimuc.exe [--o C:] [--du-lieu <absolute directory>] [--ong <suffix>] [--khong-luu-bang]
//!   --o          drive to index (default C:)
//!   --du-lieu    where chi_muc_<drive>.bin, moc_<drive>.txt, nhat_ky.txt are kept
//!                (default: the chi_muc_du_lieu directory next to the executable)
//!   --ong        pipe name suffix, only for parallel test runs
//!   --khong-luu-bang  do not write the name table to disk (test runs on another drive)
//!   --khong-nap-truoc do not prefetch memory when a client arrives after idle (for comparison)
//! quanlytep_chimuc.exe [--o C:] [--du-lieu <thư mục tuyệt đối>] [--ong <hậu tố>] [--khong-luu-bang]
//!   --o          ổ cần lập chỉ mục (mặc định C:)
//!   --du-lieu    nơi giữ chi_muc_<ổ>.bin, moc_<ổ>.txt, nhat_ky.txt
//!                (mặc định: thư mục chi_muc_du_lieu cạnh tệp chạy)
//!   --ong        hậu tố tên ống, chỉ dùng khi chạy thử song song
//!   --khong-luu-bang  không ghi bảng tên xuống đĩa (chạy thử trên ổ khác)
//!   --khong-nap-truoc không nạp trước bộ nhớ khi có khách sau lúc nghỉ (để đo so sánh)
//!
//! Does not request elevation itself. Run by the "QuanLyTep ChiMuc" task (highest privileges)
//! registered by the user with thu_nghiem\dang_ky_chi_muc.ps1.
//! Không tự xin quyền. Chạy bằng tác vụ "QuanLyTep ChiMuc" (quyền cao nhất)
//! do người dùng đăng ký bằng thu_nghiem\dang_ky_chi_muc.ps1.
#![windows_subsystem = "windows"]

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use chi_muc_nen::dich_vu::{self, CauHinhChay};
use chi_muc_nen::{ket_thuc, win};

fn main() {
    // First timestamp, before anything else (parsing args, opening the log, creating directories).
    // Mốc đầu tiên, trước mọi việc khác (đọc tham số, mở nhật ký, tạo thư mục).
    let luc_main = win::gio_ft();
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut o = "C:".to_string();
    let mut du_lieu: Option<PathBuf> = None;
    let mut ong: Option<String> = None;
    let mut luu = true;
    let mut nap_truoc = true;
    let mut i = 0;
    while i < a.len() {
        match a[i].as_str() {
            "--o" if i + 1 < a.len() => {
                let Some(x) = win::chuan_o(&a[i + 1]) else { std::process::exit(1) };
                o = x;
                i += 2;
            }
            "--du-lieu" if i + 1 < a.len() => {
                let p = PathBuf::from(&a[i + 1]);
                if !p.is_absolute() || a[i + 1].len() > 1024 {
                    std::process::exit(1);
                }
                du_lieu = Some(p);
                i += 2;
            }
            "--ong" if i + 1 < a.len() => {
                if !tim::ong_chi_muc::hau_to_hop_le(&a[i + 1]) {
                    std::process::exit(1);
                }
                ong = Some(a[i + 1].clone());
                i += 2;
            }
            "--khong-luu-bang" => {
                luu = false;
                i += 1;
            }
            "--khong-nap-truoc" => {
                nap_truoc = false;
                i += 1;
            }
            _ => std::process::exit(1),
        }
    }
    let mut ch = CauHinhChay::mac_dinh(&o, du_lieu.unwrap_or_else(dich_vu::thu_muc_mac_dinh));
    ch.hau_to_ong = ong;
    ch.luu_bang = luu;
    ch.nap_truoc = nap_truoc;
    ch.luc_main_ft = luc_main;
    let (chung, _khoa) = match dich_vu::khoi_dong(ch) {
        Ok(x) => x,
        Err(ma) => std::process::exit(ma),
    };
    let c2 = chung.clone();
    let co_cua_so = ket_thuc::chay(Box::new(move |ly_do| c2.dung_lai(ly_do)));
    if !co_cua_so {
        chung.log.dong("LOI buoc=tao_cua_so_an (khong bat duoc dang xuat/tat may; van chay)");
        while !chung.dung.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
    chung.dung_lai("het_vong_thong_diep");
}
