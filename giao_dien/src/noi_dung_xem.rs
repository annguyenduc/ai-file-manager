//! Content shown in the "Preview" pane beyond the thumbnail: any page of a document (Word, Excel,
//! PowerPoint, PDF), the text of a text file, the entries of a zip file or a folder.
//!
//! One background thread does the reading and drawing; only the newest request counts, so moving
//! quickly through a list does not pile up work. Files are read from a copy or closed at once: a
//! previewed file can still be renamed or deleted. Files that live only in the cloud are not read
//! (that would download them).
//! Nội dung hiện ở khung "Xem trước" ngoài hình thu nhỏ: mọi trang của tài liệu (Word, Excel,
//! PowerPoint, PDF), chữ của tệp văn bản, danh sách mục trong tệp zip hay thư mục.
//!
//! Một luồng nền lo đọc và vẽ; chỉ yêu cầu mới nhất được tính, nên lướt nhanh qua danh sách không
//! dồn việc. Tệp đọc từ bản chép hoặc đóng ngay: tệp đang xem vẫn đổi tên, xoá được. Tệp chỉ nằm
//! trên đám mây thì không đọc (đọc là tải về).

use crate::{bieu_tuong_tep, hinh_xem, MucXemGD};
use loi::MucTep;
use slint::{Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Condvar, Mutex, OnceLock};

/// At most this many bytes and lines of text shown. / Hiện tối đa chừng này byte và dòng chữ.
const CHU_TOI_DA: usize = 48 * 1024;
const DONG_TOI_DA: usize = 1200;
/// At most this many entries of a zip file or folder. / Tối đa chừng này mục của tệp zip hay thư mục.
const MUC_TOI_DA: usize = 200;

/// File types shown as text right away. / Loại tệp hiện chữ ngay.
const DUOI_CHU: &[&str] = &[
    "txt", "md", "markdown", "log", "csv", "tsv", "json", "jsonl", "json5", "xml", "yaml", "yml", "toml", "ini", "cfg", "conf", "config", "env", "properties", "editorconfig", "gitignore",
    "gitattributes", "bat", "cmd", "ps1", "psm1", "vbs", "reg", "inf", "sh", "bash", "py", "pyw", "ipynb", "js", "mjs", "cjs", "jsx", "ts", "tsx", "vue", "svelte", "html", "htm", "css", "scss",
    "less", "rs", "slint", "c", "h", "cc", "cpp", "hpp", "cs", "csproj", "sln", "java", "kt", "go", "php", "rb", "lua", "pl", "r", "swift", "dart", "sql", "po", "pot", "srt", "vtt", "ass", "lsp",
    "scr", "tex", "bib", "rst", "geojson", "gpx", "kml", "prj", "wkt", "lock", "diff", "patch", "eml", "ics", "vcf", "nfo",
];
/// Zip packages shown as a list. / Gói zip hiện thành danh sách.
const DUOI_ZIP: &[&str] = &["zip", "jar", "apk", "nupkg", "vsix", "whl", "cbz", "kmz", "skill", "mcpb"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kieu {
    Trang,
    Chu,
    Zip,
    ThuMuc,
}

/// File identity: path, modified date, size. / Danh tính tệp: đường dẫn, ngày sửa, cỡ.
type Khoa = (PathBuf, i64, u64);

#[derive(Clone, PartialEq)]
struct Viec {
    khoa: Khoa,
    kieu: Kieu,
    trang: u32,
    o: (u32, u32),
}

struct DongMuc {
    ten: String,
    la_thu_muc: bool,
    phu: String,
}

enum KetQua {
    Trang { hinh: SharedPixelBuffer<Rgba8Pixel>, so_trang: u32, ten: String },
    Chu { chu: String, con: bool },
    Muc { cac: Vec<DongMuc>, tong: usize },
    DamMay,
    Khong,
}

#[derive(Default)]
struct TrangThai {
    khoa: Option<Khoa>,
    /// Page wanted and page shown. / Trang muốn xem và trang đang hiện.
    trang: u32,
    trang_hien: u32,
    so_trang: u32,
    ten_trang: SharedString,
    hinh: Option<Image>,
    chu: SharedString,
    chu_them: SharedString,
    cac: Vec<DongMuc>,
    khong: bool,
    xin: Option<Viec>,
    mo_hinh: Rc<VecModel<MucXemGD>>,
}

thread_local! {
    static TT: RefCell<TrangThai> = RefCell::default();
}

/// What the pane shows for the selected item. / Những gì khung hiện cho mục đang chọn.
#[derive(Default)]
pub struct NoiDung {
    pub hinh: Option<Image>,
    /// 1-based; `so_trang` 0: not a document with pages. / Đếm từ 1; `so_trang` 0: không phải tài liệu có trang.
    pub trang: i32,
    pub so_trang: i32,
    pub ten_trang: SharedString,
    pub chu: SharedString,
    pub cac: ModelRc<MucXemGD>,
    pub chu_them: SharedString,
}

fn duoi(ten: &str) -> String {
    ten.rsplit_once('.').map(|(_, d)| d.to_lowercase()).unwrap_or_default()
}

/// Folder Options ▸ Show preview handlers in preview pane: off leaves only the picture or icon.
/// Folder Options ▸ Hiện phần xem trước ở khung xem trước: tắt thì chỉ còn hình hoặc biểu tượng.
fn bat() -> bool {
    crate::tuy_chon::bat(crate::tuy_chon::TuyChon::XemTruocTaiLieu)
}

fn kieu_cua(duong: &Path, muc: &MucTep, khong_hinh: bool) -> Option<Kieu> {
    if !bat() {
        return None;
    }
    let d = duoi(&muc.ten);
    if muc.la_thu_muc {
        return (!crate::menu_phai::la_ao(duong)).then_some(Kieu::ThuMuc);
    }
    if xem_truoc::co_trang(duong) {
        return Some(Kieu::Trang);
    }
    if DUOI_ZIP.contains(&d.as_str()) {
        return Some(Kieu::Zip);
    }
    (DUOI_CHU.contains(&d.as_str()) || khong_hinh).then_some(Kieu::Chu)
}

/// Whether this file shows its text, so no thumbnail is asked for.
/// Tệp này hiện chữ, nên không xin hình thu nhỏ.
/// The extension (lower case, no dot) is one shown as text. / Đuôi (chữ thường, không chấm) là loại hiện chữ.
pub fn la_duoi_chu(duoi: &str) -> bool {
    DUOI_CHU.contains(&duoi)
}

pub fn hien_chu(duong: &Path, muc: &MucTep) -> bool {
    bat() && !muc.la_thu_muc && DUOI_CHU.contains(&duoi(&muc.ten).as_str()) && !TT.with(|t| {
        let t = t.borrow();
        t.khong && t.khoa.as_ref().is_some_and(|k| k.0 == duong)
    })
}

/// Content for `muc` (at `duong`); asks the background thread for what is missing. `khong_hinh`: the
/// file has no thumbnail, so try its text.
/// Nội dung cho `muc` (ở `duong`); còn thiếu thì xin luồng nền. `khong_hinh`: tệp không có hình thu
/// nhỏ, nên thử phần chữ.
pub fn cua(duong: &Path, muc: &MucTep, khong_hinh: bool) -> NoiDung {
    let khoa: Khoa = (duong.to_path_buf(), muc.ngay_sua.unwrap_or(0), muc.kich_thuoc);
    TT.with(|t| {
        let mut t = t.borrow_mut();
        if t.khoa.as_ref() != Some(&khoa) {
            // The same document saved again keeps its page. / Cùng tài liệu vừa lưu lại thì giữ trang.
            let trang = if t.khoa.as_ref().is_some_and(|k| k.0 == khoa.0) { t.trang } else { 0 };
            let mo_hinh = t.mo_hinh.clone();
            mo_hinh.set_vec(Vec::new());
            *t = TrangThai { khoa: Some(khoa.clone()), trang, mo_hinh, ..Default::default() };
        }
        let Some(kieu) = kieu_cua(duong, muc, khong_hinh) else { return NoiDung::default() };
        let o = if kieu == Kieu::Trang { hinh_xem::o_tai_lieu() } else { (0, 0) };
        let viec = Viec { khoa, kieu, trang: t.trang, o };
        if t.xin.as_ref() != Some(&viec) && (kieu != Kieu::Trang || o.0 > 0) {
            t.xin = Some(viec.clone());
            gui(viec);
        }
        if !t.cac.is_empty() {
            let moi: Vec<MucXemGD> =
                t.cac.iter().map(|m| MucXemGD { ten: m.ten.as_str().into(), phu: m.phu.as_str().into(), hinh: bieu_tuong_tep::theo_muc(&m.ten, m.la_thu_muc, false) }).collect();
            if t.mo_hinh.row_count() != moi.len() || t.mo_hinh.iter().zip(&moi).any(|(a, b)| a != *b) {
                t.mo_hinh.set_vec(moi);
            }
        }
        NoiDung {
            hinh: t.hinh.clone(),
            trang: t.trang_hien as i32 + 1,
            so_trang: t.so_trang as i32,
            ten_trang: t.ten_trang.clone(),
            chu: t.chu.clone(),
            cac: ModelRc::from(t.mo_hinh.clone()),
            chu_them: t.chu_them.clone(),
        }
    })
}

/// `GD.lat_trang`: turns `buoc` pages. / `GD.lat_trang`: lật `buoc` trang.
pub fn lat_trang(buoc: i32) {
    TT.with(|t| {
        let mut t = t.borrow_mut();
        t.trang = (i64::from(t.trang) + i64::from(buoc)).clamp(0, i64::from(t.so_trang.max(1)) - 1) as u32;
    });
    hinh_xem::goi_ve(true);
}

// ----- Background thread -----
// ----- Luồng nền -----

fn gui(viec: Viec) {
    static CHO: OnceLock<&'static (Mutex<Option<Viec>>, Condvar)> = OnceLock::new();
    let cho = CHO.get_or_init(|| {
        let cho: &'static (Mutex<Option<Viec>>, Condvar) = Box::leak(Box::default());
        let _ = std::thread::Builder::new().name("noi-dung-xem".into()).stack_size(8 << 20).spawn(move || {
            // SAFETY: COM for this thread, kept until the app exits. / SAFETY: COM của luồng này, giữ tới khi thoát.
            let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
            let mut mo: Option<(Khoa, xem_truoc::TaiLieu)> = None;
            loop {
                let viec = {
                    let Ok(mut g) = cho.0.lock() else { return };
                    loop {
                        match g.take() {
                            Some(v) => break v,
                            None => match cho.1.wait(g) {
                                Ok(x) => g = x,
                                Err(_) => return,
                            },
                        }
                    }
                };
                // A fatal error in one file only drops that file. / Lỗi nặng ở một tệp chỉ bỏ tệp đó.
                let kq = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| lam(&viec, &mut mo))).unwrap_or(KetQua::Khong);
                let _ = slint::invoke_from_event_loop(move || nhan(viec, kq));
            }
        });
        cho
    });
    if let Ok(mut g) = cho.0.lock() {
        *g = Some(viec);
        cho.1.notify_one();
    }
}

fn lam(v: &Viec, mo: &mut Option<(Khoa, xem_truoc::TaiLieu)>) -> KetQua {
    let duong = &v.khoa.0;
    if mo.as_ref().is_some_and(|(k, _)| *k != v.khoa) {
        *mo = None;
    }
    if v.kieu != Kieu::ThuMuc && std::fs::metadata(duong).is_ok_and(|m| xem_truoc::chi_o_dam_may(&m)) {
        return KetQua::DamMay;
    }
    match v.kieu {
        Kieu::Trang => {
            // Taken out while in use, so a crash does not leave a half-broken document behind.
            // Lấy ra khi dùng, để lỗi nặng không để lại một tài liệu dở dang.
            let tl = match mo.take() {
                Some((_, tl)) => tl,
                None => match xem_truoc::TaiLieu::mo(duong) {
                    Ok(tl) => tl,
                    Err(_) => return KetQua::Khong,
                },
            };
            let kq = tl.ve(v.trang.min(tl.so_trang().saturating_sub(1)), v.o);
            *mo = Some((v.khoa.clone(), tl));
            match kq {
                Ok(t) => KetQua::Trang { hinh: SharedPixelBuffer::clone_from_slice(&t.hinh.rgba, t.hinh.rong, t.hinh.cao), so_trang: t.so_trang, ten: t.ten },
                Err(_) => KetQua::Khong,
            }
        }
        Kieu::Chu => doc_chu(duong),
        Kieu::Zip => match xem_truoc::muc_zip(duong, MUC_TOI_DA) {
            Ok((cac, tong)) => KetQua::Muc {
                cac: cac.into_iter().map(|(ten, la_thu_muc, co)| DongMuc { ten, la_thu_muc, phu: if la_thu_muc { String::new() } else { loi::dinh_dang::kich_thuoc(co) } }).collect(),
                tong,
            },
            Err(_) => KetQua::Khong,
        },
        Kieu::ThuMuc => liet_ke(duong),
    }
}

fn doc_chu(duong: &Path) -> KetQua {
    // Old Office files and packages: the text Windows Search would read; others: the start of the file.
    // Tệp Office cũ và gói tài liệu: chữ mà Windows Search đọc; còn lại: phần đầu của tệp.
    const QUA_LOC: &[&str] = &["doc", "dot", "xls", "xlt", "ppt", "pps", "pot", "rtf", "odt", "ods", "odp", "xps"];
    let d = duoi(&duong.to_string_lossy());
    let kq = if QUA_LOC.contains(&d.as_str()) {
        tim::noi_dung::doc_chu(duong).map(|c| (c, false))
    } else {
        tim::noi_dung::doc_dau(duong, CHU_TOI_DA)
    };
    match kq {
        Some((c, con)) => {
            let (chu, cat) = cat_chu(&c);
            if chu.trim().is_empty() {
                return KetQua::Khong;
            }
            KetQua::Chu { chu, con: con || cat }
        }
        None => KetQua::Khong,
    }
}

/// Text made fit to show: one line ending, no control characters, size and line limits; and whether
/// it was cut.
/// Chữ chỉnh cho hợp để hiện: một kiểu xuống dòng, không ký tự điều khiển, giới hạn cỡ và số dòng; và
/// có bị cắt không.
fn cat_chu(c: &str) -> (String, bool) {
    let mut ra = String::with_capacity(c.len().min(CHU_TOI_DA));
    let mut dong = 1;
    let mut truoc = '\0';
    for goc in c.chars() {
        let sau_cr = std::mem::replace(&mut truoc, goc) == '\r';
        let k = match goc {
            '\n' if sau_cr => continue,
            '\r' => '\n',
            '\n' | '\t' => goc,
            _ if goc.is_control() => continue,
            _ => goc,
        };
        if k == '\n' {
            dong += 1;
        }
        if ra.len() + k.len_utf8() > CHU_TOI_DA || dong > DONG_TOI_DA {
            return (ra, true);
        }
        ra.push(k);
    }
    ra.truncate(ra.trim_end().len());
    (ra, false)
}

fn liet_ke(duong: &Path) -> KetQua {
    let Ok(mut cac) = loi::liet_ke::liet_ke(duong) else { return KetQua::Khong };
    cac.retain(|m| !m.an);
    let tong = cac.len();
    cac.sort_by(|a, b| b.la_thu_muc.cmp(&a.la_thu_muc).then_with(|| loi::sap_xep::so_tu_nhien(&a.khoa, &b.khoa)));
    cac.truncate(MUC_TOI_DA);
    KetQua::Muc {
        cac: cac.into_iter().map(|m| DongMuc { phu: if m.la_thu_muc { String::new() } else { loi::dinh_dang::kich_thuoc(m.kich_thuoc) }, la_thu_muc: m.la_thu_muc, ten: m.ten }).collect(),
        tong,
    }
}

fn nhan(viec: Viec, kq: KetQua) {
    let dung = TT.with(|t| {
        let mut t = t.borrow_mut();
        if t.xin.as_ref() != Some(&viec) {
            return false;
        }
        match kq {
            KetQua::Trang { hinh, so_trang, ten } => {
                t.hinh = Some(Image::from_rgba8(hinh));
                t.so_trang = so_trang;
                t.trang = viec.trang.min(so_trang.saturating_sub(1));
                t.trang_hien = t.trang;
                t.ten_trang = ten.into();
                // The page may have been clamped: not a new request. / Trang có thể đã bị kẹp: không phải yêu cầu mới.
                let trang = t.trang;
                if let Some(x) = &mut t.xin {
                    x.trang = trang;
                }
            }
            KetQua::Chu { chu, con } => {
                t.chu = chu.into();
                if con {
                    t.chu_them = loi::ngon_ngu::tr("Only the beginning is shown. Open the file to see the rest.", "Chỉ hiện phần đầu. Mở tệp để xem tiếp.").into();
                }
            }
            KetQua::Muc { cac, tong } => {
                t.chu_them = if tong == 0 {
                    loi::ngon_ngu::tr("Empty", "Trống").into()
                } else if tong > cac.len() {
                    loi::trf!("The first {} of {tong} items", "{} mục đầu trong {tong} mục", cac.len()).into()
                } else {
                    crate::xem_gd::n_muc(tong, &tong.to_string()).into()
                };
                t.cac = cac;
            }
            KetQua::DamMay => t.chu_them = loi::ngon_ngu::tr("This file is only in the cloud. Open it to download it.", "Tệp này chỉ nằm trên đám mây. Mở tệp để tải về.").into(),
            KetQua::Khong => t.khong = true,
        }
        true
    });
    if dung {
        hinh_xem::goi_ve(true);
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn chu_bi_cat_va_chuan_hoa() {
        assert_eq!(cat_chu("a\r\nb\rc\n\u{0}d\te\n\n"), ("a\nb\nc\nd\te".to_string(), false));
        let (c, cat) = cat_chu(&"ữ\n".repeat(5000));
        assert!(cat && c.lines().count() <= DONG_TOI_DA);
        let (c, cat) = cat_chu(&"ữ".repeat(CHU_TOI_DA));
        assert!(cat && c.len() <= CHU_TOI_DA);
    }

    #[test]
    fn chon_dung_kieu() {
        let m = |ten: &str, la_thu_muc: bool| MucTep::moi(ten.into(), la_thu_muc, false, 1, Some(1));
        let k = |ten: &str, tm: bool, kh: bool| kieu_cua(&Path::new("C:\\x").join(ten), &m(ten, tm), kh);
        assert_eq!(k("a.docx", false, false), Some(Kieu::Trang));
        assert_eq!(k("a.PDF", false, false), Some(Kieu::Trang));
        assert_eq!(k("a.md", false, false), Some(Kieu::Chu));
        assert_eq!(k("a.zip", false, false), Some(Kieu::Zip));
        assert_eq!(k("a.jpg", false, false), None);
        assert_eq!(k("a.doc", false, true), Some(Kieu::Chu));
        assert_eq!(k("a", true, false), Some(Kieu::ThuMuc));
    }
}
