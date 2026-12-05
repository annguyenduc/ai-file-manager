//! Hai trang ảo của ngăn, như File Explorer của Windows 11:
//!
//! - **Trang chủ**: khối "Truy cập nhanh" là đúng Truy cập nhanh của Windows
//!   (liệt kê thư mục ảo `shell:::{679f85cb-…}` bằng IShellItem: thư mục đã
//!   ghim và thư mục hay dùng), khối "Gần đây" là các tệp mở gần đây (lối tắt
//!   `.lnk` trong `%APPDATA%\Microsoft\Windows\Recent`, giải bằng IShellLinkW,
//!   mới nhất trước, bỏ tệp không còn, tối đa 50). Mục "Yêu thích" của Explorer
//!   không có API công khai đáng tin nên không làm.
//! - **Máy này**: khối "Thư mục" (sáu thư mục quen có thật) và khối "Ổ đĩa và
//!   thiết bị" (ổ đĩa kèm thanh dung lượng, "x GB trống / y GB").
//!
//! Mọi lời gọi COM chạy trên một luồng STA riêng có hạn giờ (Windows treo thì
//! trang vẫn hiện phần đọc được). Ghim / bỏ ghim gọi đúng động từ của Windows
//! ("pintohome" / "unpinfromhome") qua IContextMenu.
//!
//! Chế độ tự chạy (tự chụp hình): không bao giờ hiện tên tệp gần đây hay tên
//! thư mục đã ghim thật; thay bằng mục mẫu không có đường dẫn.

use loi::he_thong::{self, BieuTuongLoiTat, LoiTat, NhomLoiTat};
use loi::{MucTep, ViTriAo};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, SystemTime};
use windows::core::{Interface, HSTRING, PCSTR, PSTR, PWSTR};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ};
use windows::Win32::UI::Shell::PropertiesSystem::PSGetPropertyKeyFromName;
use windows::Win32::UI::Shell::{
    IContextMenu, IEnumShellItems, IShellItem, IShellItem2, IShellLinkW, SHCreateItemFromParsingName, ShellLink, BHID_EnumItems, BHID_SFUIObject,
    CMF_NORMAL, CMINVOKECOMMANDINFO, GCS_VERBW, SIGDN, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY,
};
use windows::Win32::UI::WindowsAndMessaging::{CreatePopupMenu, DestroyMenu, GetMenuItemCount, GetMenuItemID, SW_SHOWNORMAL};

/// Truy cập nhanh của Windows (Trang chủ của Windows 11 liệt kê thư mục này).
const TRUY_CAP_NHANH: &str = "shell:::{679f85cb-0220-4080-b29b-5540cc05aab6}";
/// Chờ Windows trả lời tối đa bấy nhiêu.
const CHO_COM: Duration = Duration::from_secs(5);
const TOI_DA_GAN_DAY: usize = 50;
const CMIC_MASK_FLAG_NO_UI: u32 = 0x0000_0400;
/// Khối của trang: khối đầu (Truy cập nhanh / Thư mục), khối sau (Gần đây / Ổ đĩa).
pub const KHOI_DAU: u8 = 0;
pub const KHOI_SAU: u8 = 1;

/// Một mục của Truy cập nhanh.
#[derive(Debug, Clone)]
pub struct MucQa {
    pub ten: String,
    pub duong: PathBuf,
    /// Đã ghim (không ghim là thư mục hay dùng do Windows tự thêm).
    pub ghim: bool,
}

/// Danh sách của một trang ảo, kèm thư mục đã ghim (cho ngăn điều hướng) khi đọc được.
pub struct KetQuaAo {
    pub muc: Vec<MucTep>,
    pub ghim: Option<Vec<LoiTat>>,
}

/// Chạy `viec` trên một luồng STA riêng, chờ tối đa `cho`.
fn tren_sta<T: Send + 'static>(cho: Duration, viec: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("trang-ao-com".into())
        .spawn(move || {
            // SAFETY: khởi tạo COM cho luồng mới này; mọi đối tượng COM tạo trong
            // `viec` đã được thả trước CoUninitialize.
            let ok = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
            let kq = viec();
            let _ = tx.send(kq);
            if ok {
                unsafe { CoUninitialize() };
            }
        })
        .ok()?;
    rx.recv_timeout(cho).ok()
}

/// Chuỗi do Windows cấp (CoTaskMemAlloc) sang String, rồi giải phóng.
unsafe fn lay_chuoi(p: PWSTR) -> Option<String> {
    if p.is_null() {
        return None;
    }
    let s = unsafe { p.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(p.0 as *const _)) };
    s
}

unsafe fn ten_cua(it: &IShellItem, kieu: SIGDN) -> Option<String> {
    unsafe { it.GetDisplayName(kieu).ok().and_then(|p| lay_chuoi(p)) }
}

/// Động từ (verb) trong bảng chọn của Windows cho mục `it`.
unsafe fn cac_dong_tu(it: &IShellItem) -> Vec<String> {
    let mut ra = Vec::new();
    unsafe {
        let Ok(cm) = it.BindToHandler::<_, IContextMenu>(None, &BHID_SFUIObject) else { return ra };
        let Ok(hm) = CreatePopupMenu() else { return ra };
        if cm.QueryContextMenu(hm, 0, 1, 0x7FFF, CMF_NORMAL).is_ok() {
            for i in 0..GetMenuItemCount(Some(hm)).max(0) {
                let id = GetMenuItemID(hm, i);
                if !(1..=0x7FFF).contains(&id) {
                    continue;
                }
                let mut buf = [0u16; 128];
                if cm.GetCommandString((id - 1) as usize, GCS_VERBW, None, PSTR(buf.as_mut_ptr() as *mut u8), buf.len() as u32).is_ok() {
                    let n = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
                    ra.push(String::from_utf16_lossy(&buf[..n]));
                }
            }
        }
        let _ = DestroyMenu(hm);
    }
    ra
}

/// Khoá thuộc tính "đã ghim vào Trang chủ" (Windows 11); `None` nếu Windows không có.
fn khoa_ghim() -> Option<PROPERTYKEY> {
    let mut k = PROPERTYKEY::default();
    // SAFETY: tên là chuỗi hằng kết thúc bằng 0, `k` là biến cục bộ.
    unsafe { PSGetPropertyKeyFromName(&HSTRING::from("System.Home.IsPinned"), &mut k) }.ok().map(|_| k)
}

/// Đọc Truy cập nhanh của Windows (gọi trên luồng STA). Mục không có đường dẫn
/// thật (thư viện, ổ mạng ảo...) bị bỏ.
fn doc_truy_cap_nhanh() -> Vec<MucQa> {
    let mut ra = Vec::new();
    let khoa = khoa_ghim();
    // SAFETY: mọi con trỏ do windows-rs quản lý; chuỗi trả về được giải phóng ở `lay_chuoi`.
    unsafe {
        let Ok(goc) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(TRUY_CAP_NHANH), None) else { return ra };
        let Ok(ds) = goc.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else { return ra };
        while ra.len() < 200 {
            let mut mot = [None];
            let mut so = 0u32;
            if ds.Next(&mut mot, Some(&mut so)).is_err() || so == 0 {
                break;
            }
            let Some(it) = mot[0].take() else { break };
            let Some(duong) = ten_cua(&it, SIGDN_FILESYSPATH) else { continue };
            let duong = PathBuf::from(duong);
            let ten = ten_cua(&it, SIGDN_NORMALDISPLAY).unwrap_or_else(|| duong.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default());
            let ghim = khoa
                .as_ref()
                .and_then(|k| it.cast::<IShellItem2>().ok().and_then(|i2| i2.GetBool(k).ok()))
                .map(|b| b.as_bool())
                .unwrap_or_else(|| cac_dong_tu(&it).iter().any(|v| v.eq_ignore_ascii_case("unpinfromhome")));
            ra.push(MucQa { ten, duong, ghim });
        }
    }
    ra
}

/// Truy cập nhanh của Windows; `None` nếu Windows không trả lời kịp.
pub fn truy_cap_nhanh() -> Option<Vec<MucQa>> {
    tren_sta(CHO_COM, doc_truy_cap_nhanh)
}

/// Tệp mở gần đây (gọi trên luồng STA): (đích, giờ của lối tắt), mới nhất trước.
fn doc_gan_day(toi_da: usize) -> Vec<PathBuf> {
    let Some(appdata) = std::env::var_os("APPDATA") else { return Vec::new() };
    let thu_muc = PathBuf::from(appdata).join(r"Microsoft\Windows\Recent");
    let Ok(doc) = std::fs::read_dir(&thu_muc) else { return Vec::new() };
    let mut lnk: Vec<(SystemTime, PathBuf)> = doc
        .flatten()
        .filter(|m| m.path().extension().is_some_and(|d| d.eq_ignore_ascii_case("lnk")))
        .filter_map(|m| Some((m.metadata().ok()?.modified().ok()?, m.path())))
        .collect();
    lnk.sort_by(|a, b| b.0.cmp(&a.0));
    let mut ra: Vec<PathBuf> = Vec::new();
    // SAFETY: đối tượng COM do windows-rs quản lý; bộ đệm là mảng cục bộ.
    unsafe {
        let Ok(sl) = CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER) else { return ra };
        let Ok(pf) = sl.cast::<IPersistFile>() else { return ra };
        for (_, p) in lnk.into_iter().take(toi_da * 4) {
            if ra.len() >= toi_da {
                break;
            }
            if pf.Load(&HSTRING::from(p.as_os_str()), STGM_READ).is_err() {
                continue;
            }
            let mut buf = [0u16; 1024];
            if sl.GetPath(&mut buf, std::ptr::null_mut(), 0).is_err() {
                continue;
            }
            let n = buf.iter().position(|c| *c == 0).unwrap_or(0);
            if n == 0 {
                continue;
            }
            let dich = PathBuf::from(String::from_utf16_lossy(&buf[..n]));
            // Ổ mạng có thể bắt chờ lâu: bỏ qua. Thư mục thuộc Truy cập nhanh, không phải "Gần đây".
            if dich.as_os_str().to_string_lossy().starts_with(r"\\") || !dich.is_file() {
                continue;
            }
            if !ra.iter().any(|d| d.as_os_str().eq_ignore_ascii_case(dich.as_os_str())) {
                ra.push(dich);
            }
        }
    }
    ra
}

/// Ghim (`ghim` = true) hoặc bỏ ghim thư mục `duong` ở Truy cập nhanh của
/// Windows, bằng đúng động từ của Windows. Trả câu lỗi để báo người dùng.
pub fn doi_ghim(duong: &Path, ghim: bool) -> Result<(), String> {
    let duong = duong.to_path_buf();
    let dong_tu: &'static [u8] = if ghim { b"pintohome\0" } else { b"unpinfromhome\0" };
    tren_sta(Duration::from_secs(15), move || {
        // SAFETY: động từ là chuỗi ANSI hằng kết thúc bằng 0, sống suốt lời gọi.
        unsafe {
            // Bỏ ghim: động từ chỉ có trên mục lấy từ chính Truy cập nhanh (kể cả
            // khi thư mục đích đã mất); ghim: trên mục của thư mục thật.
            let tu_qa = if ghim { None } else { muc_qa_theo_duong(&duong) };
            let it: IShellItem = match tu_qa {
                Some(it) => it,
                None => SHCreateItemFromParsingName(&HSTRING::from(duong.as_os_str()), None).map_err(|e| e.message())?,
            };
            let cm: IContextMenu = it.BindToHandler(None, &BHID_SFUIObject).map_err(|e| e.message())?;
            let hm = CreatePopupMenu().map_err(|e| e.message())?;
            let _ = cm.QueryContextMenu(hm, 0, 1, 0x7FFF, CMF_NORMAL);
            let ci = CMINVOKECOMMANDINFO {
                cbSize: std::mem::size_of::<CMINVOKECOMMANDINFO>() as u32,
                fMask: CMIC_MASK_FLAG_NO_UI,
                lpVerb: PCSTR(dong_tu.as_ptr()),
                nShow: SW_SHOWNORMAL.0,
                ..Default::default()
            };
            let r = cm.InvokeCommand(&ci).map_err(|e| e.message());
            let _ = DestroyMenu(hm);
            r
        }
    })
    .unwrap_or_else(|| Err(loi::ngon_ngu::tr("Windows didn't respond in time.", "Windows không trả lời kịp.").into()))
}

/// Mục của Truy cập nhanh trỏ tới `duong` (gọi trên luồng STA).
unsafe fn muc_qa_theo_duong(duong: &Path) -> Option<IShellItem> {
    unsafe {
        let goc = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(TRUY_CAP_NHANH), None).ok()?;
        let ds = goc.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems).ok()?;
        for _ in 0..200 {
            let mut mot = [None];
            let mut so = 0u32;
            if ds.Next(&mut mot, Some(&mut so)).is_err() || so == 0 {
                return None;
            }
            let it = mot[0].take()?;
            if ten_cua(&it, SIGDN_FILESYSPATH).is_some_and(|d| cung_duong(Path::new(&d), duong)) {
                return Some(it);
            }
        }
        None
    }
}

/// So hai đường dẫn không phân biệt hoa thường, bỏ `\` cuối.
fn cung_duong(a: &Path, b: &Path) -> bool {
    let g = |p: &Path| p.to_string_lossy().trim_end_matches('\\').to_lowercase();
    g(a) == g(b)
}

/// Thư mục đã ghim cho ngăn điều hướng: bỏ sáu thư mục quen (đã có chỗ riêng).
pub fn ghim_dieu_huong(qa: &[MucQa], quen: &[LoiTat]) -> Vec<LoiTat> {
    qa.iter()
        .filter(|m| m.ghim && !quen.iter().any(|q| cung_duong(&q.duong_dan, &m.duong)))
        .map(|m| LoiTat { ten: m.ten.clone(), duong_dan: m.duong.clone(), bieu_tuong: BieuTuongLoiTat::ThuMuc, nhom: NhomLoiTat::Ghim })
        .collect()
}

fn muc_ao(ten: String, la_thu_muc: bool, duong: PathBuf, vi_tri: String, khoi: u8, ky_hieu: BieuTuongLoiTat) -> MucTep {
    let mut m = MucTep::moi(ten, la_thu_muc, false, 0, None).voi_duong(duong, vi_tri);
    if let Some(p) = m.phu.as_mut() {
        p.khoi = khoi;
        p.ky_hieu = ky_hieu as i8;
    }
    m
}

/// "120 GB trống / 476 GB" (số nhỏ có một chữ số lẻ, dấu phẩy).
pub fn cau_dung_luong(trong: u64, tong: u64) -> String {
    let vi = loi::ngon_ngu::la_tieng_viet();
    let gb = |b: u64| {
        let x = b as f64 / (1024.0 * 1024.0 * 1024.0);
        if x < 10.0 {
            // Vietnamese uses a decimal comma, English a decimal point.
            // Tiếng Việt dùng dấu phẩy thập phân, tiếng Anh dùng dấu chấm.
            if vi { format!("{x:.1}").replace('.', ",") } else { format!("{x:.1}") }
        } else {
            format!("{x:.0}")
        }
    };
    loi::trf!("{} GB free of {} GB", "{} GB trống / {} GB", gb(trong), gb(tong))
}

/// Trang "Máy này": Thư mục (thứ tự như Explorer) rồi Ổ đĩa và thiết bị.
fn may_nay(rieng_tu: bool) -> Vec<MucTep> {
    let thu_tu = [BieuTuongLoiTat::ManHinhNen, BieuTuongLoiTat::TaiLieu, BieuTuongLoiTat::TaiVe, BieuTuongLoiTat::Nhac, BieuTuongLoiTat::Anh, BieuTuongLoiTat::Video];
    let quen = he_thong::thu_muc_quen_thuoc();
    let mut ra: Vec<MucTep> = thu_tu
        .iter()
        .filter_map(|bt| quen.iter().find(|q| q.bieu_tuong == *bt))
        .map(|q| muc_ao(q.ten.clone(), true, q.duong_dan.clone(), String::new(), KHOI_DAU, q.bieu_tuong))
        .collect();
    for o in he_thong::o_dia(!rieng_tu) {
        let mut m = muc_ao(o.ten, true, o.duong_dan.clone(), String::new(), KHOI_SAU, BieuTuongLoiTat::ODia);
        if let (Some(p), Some((trong, tong))) = (m.phu.as_mut(), crate::dung_luong::so_lieu(&o.duong_dan)) {
            p.da_dung = (1.0 - trong as f64 / tong as f64) as f32;
            p.mo_ta = cau_dung_luong(trong, tong);
        }
        ra.push(m);
    }
    ra
}

/// Trang chủ: Truy cập nhanh rồi Gần đây.
fn trang_chu(rieng_tu: bool) -> KetQuaAo {
    let quen = he_thong::thu_muc_quen_thuoc();
    if rieng_tu {
        // Chỉ thư mục quen (tên chung) và tệp mẫu không có đường dẫn.
        let mut muc: Vec<MucTep> = quen.iter().map(|q| muc_ao(q.ten.clone(), true, q.duong_dan.clone(), loi::ngon_ngu::tr("This PC", "Máy này").into(), KHOI_DAU, q.bieu_tuong)).collect();
        for (ten, ngay) in [
            (loi::ngon_ngu::tr("Sample report.docx", "Báo cáo mẫu.docx"), 1_764_000_000),
            (loi::ngon_ngu::tr("Sample workbook.xlsx", "Bảng tính mẫu.xlsx"), 1_763_900_000),
            (loi::ngon_ngu::tr("Sample drawing.dwg", "Bản vẽ mẫu.dwg"), 1_763_800_000),
            (loi::ngon_ngu::tr("Sample photo.jpg", "Ảnh mẫu.jpg"), 1_763_700_000),
        ] {
            let mut m = MucTep::moi(ten.into(), false, false, 0, Some(ngay)).voi_duong(PathBuf::new(), loi::ngon_ngu::tr("Documents", "Tài liệu").into());
            if let Some(p) = m.phu.as_mut() {
                p.khoi = KHOI_SAU;
            }
            muc.push(m);
        }
        return KetQuaAo { muc, ghim: Some(Vec::new()) };
    }
    let (qa, gan_day) = tren_sta(CHO_COM, || (doc_truy_cap_nhanh(), doc_gan_day(TOI_DA_GAN_DAY))).unzip();
    let mut muc = Vec::new();
    match &qa {
        Some(qa) => {
            for m in qa {
                let ky = quen.iter().find(|q| cung_duong(&q.duong_dan, &m.duong)).map_or(BieuTuongLoiTat::ThuMuc, |q| q.bieu_tuong);
                let vi_tri = m.duong.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                let la_tm = m.duong.is_dir();
                // Khối "Truy cập nhanh" chỉ gồm thư mục; tệp đã có ở "Gần đây".
                if !la_tm && m.duong.is_file() {
                    continue;
                }
                let mut x = muc_ao(m.ten.clone(), la_tm, m.duong.clone(), vi_tri, KHOI_DAU, ky);
                if let Some(p) = x.phu.as_mut() {
                    p.ghim = m.ghim;
                }
                muc.push(x);
            }
        }
        // Windows không trả lời: hiện sáu thư mục quen.
        None => muc.extend(quen.iter().map(|q| muc_ao(q.ten.clone(), true, q.duong_dan.clone(), loi::ngon_ngu::tr("This PC", "Máy này").into(), KHOI_DAU, q.bieu_tuong))),
    }
    for d in gan_day.unwrap_or_default() {
        use std::os::windows::fs::MetadataExt;
        let Ok(tt) = std::fs::metadata(&d) else { continue };
        let ten = d.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
        let ngay = tt.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|x| x.as_secs() as i64);
        let vi_tri = d.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let mut m = MucTep::moi(ten, false, tt.file_attributes() & 0x2 != 0, tt.len(), ngay).voi_duong(d.clone(), vi_tri);
        if let Some(p) = m.phu.as_mut() {
            p.khoi = KHOI_SAU;
        }
        // Tệp gần đây luôn hiện, kể cả tệp ẩn (Explorer cũng vậy).
        m.an = false;
        muc.push(m);
    }
    KetQuaAo { ghim: qa.map(|qa| ghim_dieu_huong(&qa, &quen)), muc }
}

/// Liệt kê một trang ảo (gọi ở luồng nền). `rieng_tu`: chế độ tự chụp.
pub fn liet_ke(vt: ViTriAo, rieng_tu: bool) -> KetQuaAo {
    match vt {
        ViTriAo::MayNay => KetQuaAo { muc: may_nay(rieng_tu), ghim: None },
        ViTriAo::TrangChu => trang_chu(rieng_tu),
    }
}

/// Thư mục đã ghim cho ngăn điều hướng (gọi ở luồng nền). `None`: không đọc được.
pub fn ghim_hien_tai(rieng_tu: bool) -> Option<Vec<LoiTat>> {
    if rieng_tu {
        return Some(Vec::new());
    }
    let quen = he_thong::thu_muc_quen_thuoc();
    truy_cap_nhanh().map(|qa| ghim_dieu_huong(&qa, &quen))
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn cau_dung_luong_de_doc() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        let g = 1024u64 * 1024 * 1024;
        assert_eq!(cau_dung_luong(120 * g, 476 * g), "120 GB trống / 476 GB");
        assert_eq!(cau_dung_luong(g / 2, 32 * g), "0,5 GB trống / 32 GB");
        // English on this thread only.
        // Tiếng Anh chỉ trên luồng này.
        loi::ngon_ngu::dat_cho_luong(Some(loi::ngon_ngu::NgonNgu::En));
        assert_eq!(cau_dung_luong(g / 2, 32 * g), "0.5 GB free of 32 GB");
        loi::ngon_ngu::dat_cho_luong(None);
    }

    #[test]
    fn ghim_bo_thu_muc_quen() {
        let quen = vec![LoiTat { ten: "Tải về".into(), duong_dan: PathBuf::from(r"C:\U\Downloads"), bieu_tuong: BieuTuongLoiTat::TaiVe, nhom: NhomLoiTat::QuenThuoc }];
        let qa = vec![
            MucQa { ten: "Tải về".into(), duong: PathBuf::from(r"c:\u\downloads\"), ghim: true },
            MucQa { ten: "Dự án".into(), duong: PathBuf::from(r"D:\Du an"), ghim: true },
            MucQa { ten: "Hay dùng".into(), duong: PathBuf::from(r"D:\Hay dung"), ghim: false },
        ];
        let g = ghim_dieu_huong(&qa, &quen);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].ten, "Dự án");
        assert_eq!(g[0].nhom, NhomLoiTat::Ghim);
    }

    #[test]
    fn rieng_tu_khong_co_ten_that() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        let kq = liet_ke(ViTriAo::TrangChu, true);
        let sau: Vec<_> = kq.muc.iter().filter(|m| m.phu.as_ref().unwrap().khoi == KHOI_SAU).collect();
        assert!(!sau.is_empty());
        assert!(sau.iter().all(|m| m.phu.as_ref().unwrap().duong.as_os_str().is_empty() && m.ten.contains("mẫu")));
        assert_eq!(kq.ghim.unwrap().len(), 0);
        let may = liet_ke(ViTriAo::MayNay, true);
        assert!(may.muc.iter().any(|m| m.phu.as_ref().unwrap().khoi == KHOI_SAU && m.phu.as_ref().unwrap().duong.to_string_lossy().ends_with(":\\")));
        // Khối đầu luôn đứng trước khối sau (giao diện xếp ô theo thứ tự này).
        let khoi: Vec<u8> = may.muc.iter().map(|m| m.phu.as_ref().unwrap().khoi).collect();
        assert!(khoi.windows(2).all(|w| w[0] <= w[1]));
    }

    /// Chạy tay (không in tên nào): `cargo test -p giao_dien trang_ao -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn do_truy_cap_nhanh_that() {
        let t = std::time::Instant::now();
        let qa = truy_cap_nhanh().expect("Windows trả lời");
        println!(
            "khoa_ghim={} so_muc={} so_ghim={} ms={}",
            tren_sta(CHO_COM, || khoa_ghim().is_some()).unwrap_or(false),
            qa.len(),
            qa.iter().filter(|m| m.ghim).count(),
            t.elapsed().as_millis()
        );
        let t = std::time::Instant::now();
        let dong_tu = tren_sta(CHO_COM, || {
            let qa = doc_truy_cap_nhanh();
            let _ = qa;
            // So hai cách: động từ "unpinfromhome" trên từng mục.
            unsafe {
                let goc = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(TRUY_CAP_NHANH), None).unwrap();
                let ds = goc.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems).unwrap();
                let mut n = 0;
                loop {
                    let mut mot = [None];
                    let mut so = 0u32;
                    if ds.Next(&mut mot, Some(&mut so)).is_err() || so == 0 {
                        break;
                    }
                    if let Some(it) = mot[0].take() {
                        if cac_dong_tu(&it).iter().any(|v| v.eq_ignore_ascii_case("unpinfromhome")) {
                            n += 1;
                        }
                    }
                }
                n
            }
        });
        println!("ghim_theo_dong_tu={dong_tu:?} ms={}", t.elapsed().as_millis());
        let gd = tren_sta(CHO_COM, || doc_gan_day(TOI_DA_GAN_DAY)).unwrap_or_default();
        println!("gan_day={}", gd.len());
    }

    /// Ghim rồi bỏ ghim ngay một thư mục tạm (không đụng mục ghim nào khác).
    /// Chạy tay: `cargo test -p giao_dien ghim_thu_muc_tam -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn ghim_thu_muc_tam() {
        // Dọn thư mục tạm của lần chạy trước còn ghim (chỉ của kiểm thử này).
        for m in truy_cap_nhanh().unwrap_or_default() {
            if m.ghim && m.duong.file_name().is_some_and(|t| t.to_string_lossy().starts_with("qlt_thu_ghim_")) {
                println!("don_cu={}", doi_ghim(&m.duong, false).is_ok());
            }
        }
        let tm = std::env::temp_dir().join(format!("qlt_thu_ghim_{}", std::process::id()));
        std::fs::create_dir_all(&tm).unwrap();
        let co = |tm: &Path| truy_cap_nhanh().unwrap_or_default().iter().any(|m| m.ghim && cung_duong(&m.duong, tm));
        let ghim = doi_ghim(&tm, true);
        std::thread::sleep(Duration::from_millis(800));
        let sau_ghim = co(&tm);
        let bo = doi_ghim(&tm, false);
        std::thread::sleep(Duration::from_millis(800));
        let sau_bo = co(&tm);
        let _ = std::fs::remove_dir(&tm);
        println!("ghim_ok={} thay_ghim={} bo_ok={} con_ghim={}", ghim.is_ok(), sau_ghim, bo.is_ok(), sau_bo);
        assert!(ghim.is_ok() && sau_ghim && bo.is_ok() && !sau_bo);
    }
}
