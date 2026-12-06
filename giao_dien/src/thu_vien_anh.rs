//! Gallery page (`::{e88865ea-…}`, like File Explorer 11): every picture and video in the Pictures
//! folder and its subfolders, newest first, grouped by date, as large thumbnails. The items are the
//! real files (Copy, Delete, Open, drag work as in a search result); the page remembers its own
//! view like a folder (`xem_gd::truoc_dong_bo`).
//! Trang Thư viện ảnh (`::{e88865ea-…}`, như File Explorer 11): mọi ảnh và video trong thư mục Ảnh
//! và các thư mục con, mới nhất trước, nhóm theo ngày, dạng hình thu nhỏ lớn. Các mục là tệp thật
//! (Chép, Xoá, Mở, kéo thả như kết quả tìm); trang nhớ kiểu xem riêng như một thư mục
//! (`xem_gd::truoc_dong_bo`).

use loi::he_thong::{self, BieuTuongLoiTat};
use loi::MucTep;
use std::path::{Path, PathBuf};

/// At most this many files (a huge photo library still opens quickly).
/// Tối đa chừng này tệp (thư viện ảnh rất lớn vẫn mở nhanh).
const TOI_DA: usize = 5000;
/// Subfolder depth read under Pictures.
/// Độ sâu thư mục con đọc dưới Ảnh.
const SAU_TOI_DA: usize = 8;

/// Picture and video extensions shown in the Gallery.
/// Đuôi ảnh và video hiện trong Thư viện ảnh.
const DUOI: [&str; 22] = [
    "jpg", "jpeg", "png", "gif", "bmp", "webp", "heic", "heif", "tif", "tiff", "avif", "jxl", "dng", "cr2", "nef", "arw", "mp4", "mov", "m4v", "mkv", "wmv", "avi",
];

pub fn la_anh_video(duong: &Path) -> bool {
    duong.extension().and_then(|e| e.to_str()).is_some_and(|e| DUOI.iter().any(|d| e.eq_ignore_ascii_case(d)))
}

/// Folders the Gallery reads: Pictures (and OneDrive's Pictures if it is elsewhere).
/// Các thư mục Thư viện ảnh đọc: Ảnh (và Ảnh của OneDrive nếu nằm chỗ khác).
fn cac_goc() -> Vec<PathBuf> {
    let mut ra: Vec<PathBuf> = he_thong::thu_muc_quen_thuoc().into_iter().filter(|q| q.bieu_tuong == BieuTuongLoiTat::Anh).map(|q| q.duong_dan).collect();
    if let Some(od) = he_thong::thu_muc_onedrive().map(|d| d.join("Pictures")).filter(|d| d.is_dir()) {
        if !ra.iter().any(|r| od.starts_with(r) || r.starts_with(&od)) {
            ra.push(od);
        }
    }
    ra
}

/// Collects pictures and videos under `goc` (hidden and dot folders skipped).
/// Gom ảnh và video dưới `goc` (bỏ thư mục ẩn và thư mục bắt đầu bằng dấu chấm).
pub fn gom(goc: &Path, ra: &mut Vec<MucTep>) {
    let mut ngan_xep = vec![(goc.to_path_buf(), 0usize)];
    while let Some((thu_muc, sau)) = ngan_xep.pop() {
        let Ok(doc) = std::fs::read_dir(&thu_muc) else { continue };
        for e in doc.flatten() {
            if ra.len() >= TOI_DA {
                return;
            }
            let Ok(meta) = e.metadata() else { continue };
            let ten = e.file_name().to_string_lossy().into_owned();
            let an = an_cua(&meta);
            if meta.is_dir() {
                if !an && !ten.starts_with('.') && sau < SAU_TOI_DA {
                    ngan_xep.push((e.path(), sau + 1));
                }
                continue;
            }
            let duong = e.path();
            if an || !la_anh_video(&duong) {
                continue;
            }
            let ngay = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64);
            let vi_tri = thu_muc.strip_prefix(goc.parent().unwrap_or(goc)).unwrap_or(&thu_muc).display().to_string();
            ra.push(MucTep::moi(ten, false, false, meta.len(), ngay).voi_duong(duong, vi_tri));
        }
    }
}

#[cfg(windows)]
fn an_cua(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    // FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM.
    meta.file_attributes() & 0x6 != 0
}

#[cfg(not(windows))]
fn an_cua(_: &std::fs::Metadata) -> bool {
    false
}

/// Items of the page (empty in privacy mode: screenshots must not show the user's photos).
/// Mục của trang (rỗng ở chế độ riêng tư: ảnh chụp màn hình không được lộ ảnh của người dùng).
pub fn muc_trang(rieng_tu: bool) -> Vec<MucTep> {
    // Test hook: the environment variable QLT_GOC_THU_VIEN replaces the Pictures folders (sample photos
    // for screenshots, allowed in privacy mode since they are not the user's).
    // Móc để thử: biến môi trường QLT_GOC_THU_VIEN thay cho thư mục Ảnh (ảnh mẫu để chụp màn hình,
    // được dùng ở chế độ riêng tư vì không phải ảnh của người dùng).
    let mau = std::env::var_os("QLT_GOC_THU_VIEN").map(PathBuf::from);
    if rieng_tu && mau.is_none() {
        return Vec::new();
    }
    let mut ra = Vec::new();
    for goc in mau.map(|m| vec![m]).unwrap_or_else(cac_goc) {
        gom(&goc, &mut ra);
    }
    ra
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn gom_anh_video_bo_tep_khac_va_thu_muc_an() {
        let goc = std::env::temp_dir().join(format!("qlt_thu_vien_anh_{}", std::process::id())).join("Anh");
        std::fs::create_dir_all(goc.join("2024").join("Tet")).unwrap();
        std::fs::create_dir_all(goc.join(".cache")).unwrap();
        for t in ["a.JPG", "2024/b.png", "2024/Tet/c.mp4", "ghi_chu.txt", ".cache/d.jpg"] {
            std::fs::write(goc.join(t), b"x").unwrap();
        }
        let mut ra = Vec::new();
        gom(&goc, &mut ra);
        let mut ten: Vec<&str> = ra.iter().map(|m| m.ten.as_str()).collect();
        ten.sort();
        assert_eq!(ten, ["a.JPG", "b.png", "c.mp4"]);
        let c = ra.iter().find(|m| m.ten == "c.mp4").unwrap();
        assert_eq!(c.phu.as_ref().unwrap().vi_tri, Path::new("Anh").join("2024").join("Tet").display().to_string());
        let _ = std::fs::remove_dir_all(goc.parent().unwrap());
    }
}
