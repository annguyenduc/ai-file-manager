//! Pop-up description of a folder (Folder Options ▸ "Display file size information in folder tips"):
//! when the pointer rests on a folder, a background thread adds up what is inside (with a time and
//! entry budget) and the tooltip gets two more lines. Files need nothing from here: their type, size
//! and date are already in the row (ui/hang_tep.slint, `MoTaMuc`).
//! Mô tả khi rê chuột của một thư mục (Folder Options ▸ "Hiện dung lượng trong mô tả của thư mục"):
//! khi con trỏ dừng trên một thư mục, một luồng nền cộng những gì bên trong (có giới hạn thời gian
//! và số mục) rồi tooltip có thêm hai dòng. Tệp thì không cần gì ở đây: loại, dung lượng và ngày
//! đã có sẵn trong hàng (ui/hang_tep.slint, `MoTaMuc`).

use crate::dieu_khien::BoDieuKhien;
use crate::tuy_chon::{bat, TuyChon};
use crate::{CuaSo, GoiY, GD};
use slint::ComponentHandle;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Budget of one measurement: beyond it the tooltip says "more than".
/// Giới hạn của một lần đo: quá thì tooltip ghi "hơn".
const HAN: Duration = Duration::from_millis(2500);
const TRAN_MUC: u64 = 200_000;

/// Number of the newest request; an older walk stops as soon as it sees a newer one.
/// Số của yêu cầu mới nhất; lần đo cũ dừng ngay khi thấy có yêu cầu mới hơn.
static LAN: AtomicU64 = AtomicU64::new(0);

/// What a walk found. `du`: the whole folder was read.
/// Kết quả một lần đo. `du`: đã đọc hết thư mục.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct KetQua {
    pub byte: u64,
    pub tep: u64,
    pub thu_muc: u64,
    pub du: bool,
}

/// Adds up the files under `goc` without following links; stops at the budget or when `con` says no.
/// Cộng các tệp dưới `goc`, không đi theo liên kết; dừng khi hết giới hạn hoặc khi `con` trả false.
pub fn do_thu_muc(goc: &Path, han: Duration, tran_muc: u64, con: impl Fn() -> bool) -> Option<KetQua> {
    let bat_dau = Instant::now();
    let mut kq = KetQua::default();
    let mut cho = vec![goc.to_path_buf()];
    while let Some(tm) = cho.pop() {
        let Ok(doc) = std::fs::read_dir(&tm) else { continue };
        for muc in doc.flatten() {
            if !con() {
                return None;
            }
            if kq.tep + kq.thu_muc >= tran_muc || bat_dau.elapsed() > han {
                return Some(kq);
            }
            let Ok(kieu) = muc.file_type() else { continue };
            if kieu.is_symlink() {
                continue;
            }
            if kieu.is_dir() {
                kq.thu_muc += 1;
                cho.push(muc.path());
            } else {
                kq.tep += 1;
                kq.byte += muc.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
    }
    kq.du = true;
    Some(kq)
}

/// The two extra tooltip lines.
/// Hai dòng thêm của tooltip.
pub fn cau(kq: &KetQua) -> String {
    let co = loi::dinh_dang::kich_thuoc(kq.byte);
    let (tep, tm) = (kq.tep, kq.thu_muc);
    if kq.du {
        if tep + tm == 0 {
            return loi::ngon_ngu::tr("Empty folder", "Thư mục trống").to_string();
        }
        loi::trf!("Size: {co}\nContains: {tep} files, {tm} folders", "Dung lượng: {co}\nChứa: {tep} tệp, {tm} thư mục")
    } else {
        loi::trf!("Size: more than {co}\nContains: more than {tep} files, {tm} folders", "Dung lượng: hơn {co}\nChứa: hơn {tep} tệp, {tm} thư mục")
    }
}

/// Drives that answer slowly or not at all (network, empty readers) are not measured.
/// Ổ trả lời chậm hoặc không trả lời (mạng, đầu đọc trống) thì không đo.
fn do_duoc(duong: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    let s = duong.to_string_lossy();
    let b = s.as_bytes();
    if b.len() < 3 || b[1] != b':' || !b[0].is_ascii_alphabetic() {
        return false;
    }
    let goc: Vec<u16> = std::ffi::OsStr::new(&s[..3]).encode_wide().chain(std::iter::once(0)).collect();
    // SAFETY: `goc` is a null-terminated UTF-16 string.
    // SAFETY: `goc` là chuỗi UTF-16 kết thúc bằng 0.
    let kieu = unsafe { GetDriveTypeW(goc.as_ptr()) };
    // DRIVE_REMOVABLE, DRIVE_FIXED, DRIVE_RAMDISK.
    matches!(kieu, 2 | 3 | 6)
}

/// The tooltip `goc_chu` just started for the folder named `ten` (in the pane, or under `vi_tri` for
/// search results): measure it and add the lines if that tooltip is still the one on screen.
/// Tooltip `goc_chu` vừa bắt đầu cho thư mục tên `ten` (trong ngăn, hoặc dưới `vi_tri` với kết quả
/// tìm): đo rồi thêm dòng nếu tooltip đó vẫn là cái đang hiện.
fn bat_dau(bo: &BoDieuKhien, ui: &CuaSo, ten: &str, vi_tri: &str, goc_chu: String) {
    let lan = LAN.fetch_add(1, Ordering::SeqCst) + 1;
    if !bat(TuyChon::GoiYMuc) || !bat(TuyChon::CoTrongGoiY) || crate::che_do::la_tu_dong() && crate::du_lieu::thu_muc().is_none() {
        return;
    }
    let Some(duong) = crate::dieu_huong::thu_muc_cua_hang(bo, ten, vi_tri).filter(|d| do_duoc(d)) else { return };
    let yeu = ui.as_weak();
    std::thread::spawn(move || {
        let Some(kq) = do_thu_muc(&duong, HAN, TRAN_MUC, || LAN.load(Ordering::Relaxed) == lan) else { return };
        let them = cau(&kq);
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = yeu.upgrade() else { return };
            let gy = ui.global::<GoiY>();
            if LAN.load(Ordering::Relaxed) == lan && gy.get_chu() == goc_chu.as_str() && (gy.get_cho() || gy.get_hien()) {
                gy.set_them(them.into());
            }
        });
    });
}

pub fn noi(ui: &CuaSo, bo: &Rc<BoDieuKhien>) {
    let (b, yeu) = (bo.clone(), ui.as_weak());
    ui.global::<GD>().on_do_thu_muc(move |ten, vi_tri, goc_chu| {
        if let Some(ui) = yeu.upgrade() {
            bat_dau(&b, &ui, ten.as_str(), vi_tri.as_str(), goc_chu.to_string());
        }
    });
}

#[cfg(test)]
mod kiem_thu {
    use super::*;
    use std::path::PathBuf;

    fn tam(ten: &str) -> PathBuf {
        let g = std::env::temp_dir().join(format!("qlt_goi_y_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&g);
        std::fs::create_dir_all(g.join(r"a\b")).unwrap();
        g
    }

    #[test]
    fn do_het_va_dung_khi_qua_gioi_han() {
        let g = tam("do");
        std::fs::write(g.join("1.txt"), "12345").unwrap();
        std::fs::write(g.join(r"a\2.txt"), "123").unwrap();
        std::fs::write(g.join(r"a\b\3.txt"), "").unwrap();
        let kq = do_thu_muc(&g, HAN, TRAN_MUC, || true).unwrap();
        assert_eq!(kq, KetQua { byte: 8, tep: 3, thu_muc: 2, du: true });
        // Entry budget reached: partial numbers, flagged as not complete.
        // Chạm giới hạn số mục: số liệu dở dang, có cờ chưa đủ.
        let kq = do_thu_muc(&g, HAN, 2, || true).unwrap();
        assert!(!kq.du && kq.tep + kq.thu_muc == 2);
        // A newer request cancels the walk.
        // Có yêu cầu mới hơn thì bỏ lần đo.
        assert_eq!(do_thu_muc(&g, HAN, TRAN_MUC, || false), None);
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn cau_mo_ta() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        assert_eq!(cau(&KetQua { du: true, ..Default::default() }), "Thư mục trống");
        assert_eq!(cau(&KetQua { byte: 2 * 1024 * 1024, tep: 3, thu_muc: 1, du: true }), "Dung lượng: 2,0 MB\nChứa: 3 tệp, 1 thư mục");
        assert!(cau(&KetQua { byte: 1024, tep: 9, thu_muc: 1, du: false }).starts_with("Dung lượng: hơn 1 KB"));
    }
}
