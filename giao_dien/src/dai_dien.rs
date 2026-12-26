//! Representative picture of a folder, for the folder tiles of the icon views (like File Explorer
//! 11, which shows a picture of the folder's content in front of the folder): the first picture in
//! the folder in name order. Found on one background thread (folders on slow drives never block the
//! UI), kept per folder and its modified time, then the grid loads that picture's thumbnail along
//! with the others.
//! Ảnh đại diện của một thư mục, cho ô thư mục ở các kiểu biểu tượng (như File Explorer 11, hiện
//! hình nội dung thư mục trước thư mục): ảnh đầu tiên trong thư mục theo thứ tự tên. Tìm trên một
//! luồng nền (thư mục trên ổ chậm không làm treo giao diện), giữ theo thư mục và giờ sửa của nó,
//! rồi lưới nạp hình thu nhỏ của ảnh đó cùng các hình khác.

use loi::MucTep;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::UNIX_EPOCH;

/// (path, modified time in seconds since 1970, size): the key the thumbnail store asks for.
/// (đường dẫn, giờ sửa tính bằng giây từ 1970, cỡ): khoá kho hình cần.
pub type Anh = (PathBuf, i64, u64);

/// At most this many entries of a folder are looked at (huge folders stay quick).
/// Tối đa chừng này mục của một thư mục được xem (thư mục rất lớn vẫn nhanh).
const TOI_DA_MUC: usize = 2000;
/// At most this many folders kept in the cache.
/// Tối đa chừng này thư mục trong bộ đệm.
const TOI_DA_DEM: usize = 4000;
/// Hidden or system files are never chosen.
/// Không bao giờ chọn tệp ẩn hay tệp hệ thống.
const AN_HE_THONG: u32 = 0x2 | 0x4;

#[derive(Default)]
struct TrangThai {
    da: HashMap<String, Option<Anh>>,
    dang: HashSet<String>,
}

thread_local! {
    static TT: RefCell<TrangThai> = RefCell::new(TrangThai::default());
}

fn khoa(duong: &Path, muc: &MucTep) -> String {
    format!("{}|{}", duong.to_string_lossy().to_lowercase(), muc.ngay_sua.unwrap_or(0))
}

/// Representative picture of folder `muc` (in `thu_muc`): from the cache, or looked for on the
/// background thread (the lists redraw when it is found).
/// Ảnh đại diện của thư mục `muc` (trong `thu_muc`): từ bộ đệm, hoặc tìm ở luồng nền (danh sách
/// vẽ lại khi tìm xong).
pub fn cua(thu_muc: &Path, muc: &MucTep) -> Option<Anh> {
    if !muc.la_thu_muc || crate::thiet_bi::la(thu_muc) {
        return None;
    }
    let duong = thu_muc.join(&muc.ten);
    let k = khoa(&duong, muc);
    TT.with(|t| {
        let mut t = t.borrow_mut();
        if let Some(a) = t.da.get(&k) {
            return a.clone();
        }
        if t.dang.insert(k.clone()) {
            hoi(k, duong);
        }
        None
    })
}

/// Already known (without asking): for the grid loader, which only needs found pictures.
/// Đã biết (không hỏi thêm): cho phần nạp lưới, chỉ cần các ảnh đã tìm thấy.
pub fn da_co(thu_muc: &Path, muc: &MucTep) -> Option<Anh> {
    if !muc.la_thu_muc {
        return None;
    }
    let k = khoa(&thu_muc.join(&muc.ten), muc);
    TT.with(|t| t.borrow().da.get(&k).cloned().flatten())
}

fn hoi(k: String, duong: PathBuf) {
    static GUI: OnceLock<Mutex<Sender<(String, PathBuf)>>> = OnceLock::new();
    let gui = GUI.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<(String, PathBuf)>();
        let _ = std::thread::Builder::new().name("dai-dien".into()).spawn(move || {
            let mut cho: Vec<(String, PathBuf)> = Vec::new();
            loop {
                if cho.is_empty() {
                    match rx.recv() {
                        Ok(v) => cho.push(v),
                        Err(_) => return,
                    }
                }
                cho.extend(rx.try_iter());
                // Newest first: the folders on screen now.
                // Mới nhất trước: các thư mục đang trên màn hình.
                let Some((k, duong)) = cho.pop() else { continue };
                let anh = tim(&duong);
                let _ = slint::invoke_from_event_loop(move || nhan(k, anh));
            }
        });
        Mutex::new(tx)
    });
    if let Ok(g) = gui.lock() {
        let _ = g.send((k, duong));
    }
}

fn nhan(k: String, anh: Option<Anh>) {
    let co = anh.is_some();
    TT.with(|t| {
        let mut t = t.borrow_mut();
        t.dang.remove(&k);
        if t.da.len() >= TOI_DA_DEM {
            t.da.clear();
        }
        t.da.insert(k, anh);
    });
    if co {
        crate::hinh_xem::nap_lai_luoi();
    }
}

/// The first picture of a folder in name order (pictures Windows decodes directly: JPEG, PNG…).
/// Ảnh đầu tiên của một thư mục theo thứ tự tên (ảnh Windows giải mã thẳng: JPEG, PNG…).
pub fn tim(duong: &Path) -> Option<Anh> {
    let mut ung_vien: Vec<(String, std::fs::Metadata, PathBuf)> = Vec::new();
    for m in std::fs::read_dir(duong).ok()?.flatten().take(TOI_DA_MUC) {
        let p = m.path();
        if xem_truoc::cach_tao(&p) != xem_truoc::CachTao::Wic {
            continue;
        }
        let Ok(tt) = m.metadata() else { continue };
        if !tt.is_file() || tt.file_attributes() & AN_HE_THONG != 0 || tt.len() == 0 {
            continue;
        }
        ung_vien.push((m.file_name().to_string_lossy().into_owned(), tt, p));
    }
    let (_, tt, p) = ung_vien.into_iter().min_by(|a, b| loi::sap_xep::so_tu_nhien(&a.0, &b.0))?;
    let giay = tt.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    Some((p, giay, tt.len()))
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn chon_anh_dau_theo_ten_bo_an_va_khac_loai() {
        let goc = std::env::temp_dir().join(format!("qlt_dai_dien_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&goc);
        std::fs::create_dir_all(goc.join("con.jpg")).unwrap();
        std::fs::write(goc.join("a.txt"), b"x").unwrap();
        std::fs::write(goc.join("anh10.jpg"), b"x").unwrap();
        std::fs::write(goc.join("anh9.png"), b"x").unwrap();
        std::fs::write(goc.join("rong.jpg"), b"").unwrap();
        let a = tim(&goc).unwrap();
        assert_eq!(a.0.file_name().unwrap(), "anh9.png");
        assert_eq!(a.2, 1);
        std::fs::remove_file(goc.join("anh9.png")).unwrap();
        std::fs::remove_file(goc.join("anh10.jpg")).unwrap();
        assert!(tim(&goc).is_none());
        let _ = std::fs::remove_dir_all(&goc);
    }
}
