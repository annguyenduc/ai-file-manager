//! Libraries (`::{031E4825-…}`, like File Explorer with "Show libraries" on): the page lists the
//! user's libraries (the `.library-ms` files of `%APPDATA%\Microsoft\Windows\Libraries`); a library
//! opens as the items of all its folders merged, each item keeping its real path (open, rename,
//! delete work as in a folder; new and paste do not, since a library is not one folder).
//! Thư viện (`::{031E4825-…}`, như File Explorer khi bật "Show libraries"): trang liệt kê các thư
//! viện của người dùng (các tệp `.library-ms` trong `%APPDATA%\Microsoft\Windows\Libraries`); mở
//! một thư viện là các mục của mọi thư mục của nó gộp lại, mỗi mục giữ đường dẫn thật (mở, đổi tên,
//! xoá như trong thư mục; tạo mới và dán thì không, vì thư viện không phải một thư mục).

use loi::{LoiLietKe, MucTep};
use std::path::{Path, PathBuf};

/// Folder holding the libraries. Test hook: the environment variable QLT_GOC_THU_VIEN_MS replaces it
/// (sample libraries for screenshots, allowed in privacy mode since they are not the user's).
/// Thư mục chứa các thư viện. Móc để thử: biến môi trường QLT_GOC_THU_VIEN_MS thay cho nó (thư viện
/// mẫu để chụp màn hình, được dùng ở chế độ riêng tư vì không phải của người dùng).
fn thu_muc_goc() -> (Option<PathBuf>, bool) {
    if let Some(mau) = std::env::var_os("QLT_GOC_THU_VIEN_MS") {
        return (Some(PathBuf::from(mau)), true);
    }
    (std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Libraries")), false)
}

/// Items of the Libraries page: one folder per library, by name (empty in privacy mode).
/// Mục của trang Thư viện: mỗi thư viện một thư mục, theo tên (rỗng ở chế độ riêng tư).
pub fn muc_trang(rieng_tu: bool) -> Vec<MucTep> {
    let (Some(goc), mau) = thu_muc_goc() else { return Vec::new() };
    if rieng_tu && !mau {
        return Vec::new();
    }
    let Ok(ds) = std::fs::read_dir(&goc) else { return Vec::new() };
    let mut ra: Vec<MucTep> = ds
        .flatten()
        .map(|e| e.path())
        .filter(|p| loi::vi_tri_ao::la_thu_vien(p))
        .map(|p| MucTep::moi(loi::vi_tri_ao::ten_thu_vien(&p), true, false, 0, None).voi_duong(p, String::new()))
        .collect();
    ra.sort_by(|a, b| a.khoa.cmp(&b.khoa));
    ra
}

/// Folders of a library, in its order: the `<url>` of each location, a `knownfolder:{id}` asked
/// from Windows. Folders that no longer exist are dropped.
/// Các thư mục của một thư viện, theo thứ tự của nó: `<url>` của từng vị trí, `knownfolder:{mã}`
/// thì hỏi Windows. Thư mục không còn thì bỏ.
pub fn thu_muc_cua(tep: &Path) -> Vec<PathBuf> {
    let Ok(chu) = std::fs::read_to_string(tep) else { return Vec::new() };
    let mut ra: Vec<PathBuf> = Vec::new();
    for phan in chu.split("<url>").skip(1) {
        let Some((url, _)) = phan.split_once("</url>") else { continue };
        let url = url.trim().replace("&amp;", "&").replace("&apos;", "'").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">");
        let duong = match url.strip_prefix("knownfolder:") {
            Some(ma) => loi::he_thong::thu_muc_quen_theo_ma(ma),
            None => Some(PathBuf::from(&url)).filter(|p| p.is_dir()),
        };
        if let Some(d) = duong {
            if !ra.iter().any(|c| c.as_os_str().eq_ignore_ascii_case(d.as_os_str())) {
                ra.push(d);
            }
        }
    }
    ra
}

/// Contents of a library: the items of each of its folders, with their real path and the folder
/// they are in (column "Location").
/// Nội dung một thư viện: các mục của từng thư mục của nó, kèm đường dẫn thật và thư mục chứa
/// (cột "Vị trí").
pub fn noi_dung(tep: &Path, rieng_tu: bool) -> Result<Vec<MucTep>, LoiLietKe> {
    let mau = std::env::var_os("QLT_GOC_THU_VIEN_MS").is_some_and(|g| tep.starts_with(g));
    if rieng_tu && !mau {
        return Ok(Vec::new());
    }
    if !tep.is_file() {
        return Err(LoiLietKe::KhongTonTai);
    }
    let mut ra = Vec::new();
    for thu_muc in thu_muc_cua(tep) {
        let Ok(ds) = loi::liet_ke::liet_ke(&thu_muc) else { continue };
        let vi_tri = thu_muc.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_else(|| thu_muc.display().to_string());
        ra.extend(ds.into_iter().map(|m| {
            let duong = thu_muc.join(&m.ten);
            m.voi_duong(duong, vi_tri.clone())
        }));
    }
    Ok(ra)
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    /// A library with a plain folder location and a missing one: the page names it, its contents
    /// are the folder's items with their real path; the missing folder is skipped.
    /// Một thư viện có một vị trí thư mục thường và một vị trí không còn: trang hiện tên nó, nội
    /// dung là các mục của thư mục kèm đường dẫn thật; thư mục không còn thì bỏ qua.
    #[test]
    fn doc_thu_vien_va_gop_thu_muc() {
        let goc = std::env::temp_dir().join(format!("qlt_thu_vien_{}", std::process::id()));
        let a = goc.join("Bản vẽ A");
        let b = goc.join("Hồ sơ & B");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(b.join("con")).unwrap();
        std::fs::write(a.join("mat_bang.dwg"), b"x").unwrap();
        std::fs::write(b.join("hop_dong.pdf"), b"xy").unwrap();
        let xml = format!(
            "<?xml version=\"1.0\"?><libraryDescription><name>Dự án</name><searchConnectorDescriptionList>\
             <searchConnectorDescription><simpleLocation><url>{}</url></simpleLocation></searchConnectorDescription>\
             <searchConnectorDescription><simpleLocation><url>{}</url></simpleLocation></searchConnectorDescription>\
             <searchConnectorDescription><simpleLocation><url>{}</url></simpleLocation></searchConnectorDescription>\
             </searchConnectorDescriptionList></libraryDescription>",
            a.display(),
            b.display().to_string().replace('&', "&amp;"),
            goc.join("khong_con").display()
        );
        let tep = goc.join("Dự án.library-ms");
        std::fs::write(&tep, xml).unwrap();
        assert_eq!(thu_muc_cua(&tep), vec![a.clone(), b.clone()]);
        let mut ds = noi_dung(&tep, false).unwrap();
        ds.sort_by(|x, y| x.ten.cmp(&y.ten));
        let ten: Vec<&str> = ds.iter().map(|m| m.ten.as_str()).collect();
        assert_eq!(ten, ["con", "hop_dong.pdf", "mat_bang.dwg"]);
        let mb = ds.iter().find(|m| m.ten == "mat_bang.dwg").unwrap().phu.as_ref().unwrap();
        assert_eq!((mb.duong.clone(), mb.vi_tri.as_str()), (a.join("mat_bang.dwg"), "Bản vẽ A"));
        assert!(ds.iter().find(|m| m.ten == "con").unwrap().la_thu_muc);
        // Privacy mode shows nothing of a real library.
        // Chế độ riêng tư không hiện gì của một thư viện thật.
        assert!(noi_dung(&tep, true).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&goc);
    }

    /// The user's real libraries resolve their known folders (Documents → a real folder).
    /// Các thư viện thật của người dùng tìm ra thư mục quen (Tài liệu → một thư mục thật).
    #[test]
    #[cfg(windows)]
    fn thu_vien_that_tim_ra_thu_muc_quen() {
        let (Some(goc), false) = thu_muc_goc() else { return };
        let tep = goc.join("Documents.library-ms");
        if tep.is_file() {
            assert!(thu_muc_cua(&tep).iter().all(|d| d.is_dir()));
            assert!(!thu_muc_cua(&tep).is_empty());
        }
    }
}
