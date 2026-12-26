//! The pane's two virtual pages, like Windows 11 File Explorer:
//!
//! - **Home**: the "Quick access" block is exactly Windows Quick access
//!   (listing the virtual folder `shell:::{679f85cb-…}` via IShellItem: pinned
//!   and frequent folders), the "Recent" block is recently opened files (shortcuts
//!   `.lnk` in `%APPDATA%\Microsoft\Windows\Recent`, resolved via IShellLinkW,
//!   newest first, skipping files that no longer exist, at most 50). Explorer's "Favorites"
//!   has no reliable public API so it is not implemented.
//! - **This PC**: the "Folders" block (the six known folders that exist) and the "Devices and
//!   drives" block (drives with a capacity bar, "x GB free of y GB").
//!
//! All COM calls run on a dedicated STA thread with a timeout (if Windows hangs the
//! page still shows what could be read). Pin / unpin invokes the exact Windows verbs
//! ("pintohome" / "unpinfromhome") via IContextMenu.
//!
//! Automated mode (self screenshots): never shows real recent file names or pinned
//! folder names; replaces them with sample items without paths.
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
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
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

/// Windows Quick access (the Windows 11 Home lists this folder).
/// Truy cập nhanh của Windows (Trang chủ của Windows 11 liệt kê thư mục này).
const TRUY_CAP_NHANH: &str = "shell:::{679f85cb-0220-4080-b29b-5540cc05aab6}";
/// Maximum time to wait for Windows to answer.
/// Chờ Windows trả lời tối đa bấy nhiêu.
const CHO_COM: Duration = Duration::from_secs(5);
/// Recent files shown at first and added by each "Show more" (Explorer shows about 20).
/// Số tệp gần đây hiện lúc đầu và thêm sau mỗi lần "Xem thêm" (Explorer hiện khoảng 20).
pub const BUOC_GAN_DAY: usize = 20;
/// Hard ceiling of Recent files (Windows keeps a few hundred shortcuts).
/// Trần cứng của tệp gần đây (Windows giữ vài trăm lối tắt).
const TRAN_GAN_DAY: usize = 400;
/// Frequent folders (not pinned) shown at most, after the pinned ones.
/// Số thư mục hay dùng (chưa ghim) hiện tối đa, sau các thư mục đã ghim.
pub const TOI_DA_HAY_DUNG: usize = 8;
/// Recent files currently asked for (grows with "Show more", back to BUOC_GAN_DAY when leaving Home).
/// Số tệp gần đây đang xin (tăng theo "Xem thêm", về BUOC_GAN_DAY khi rời Trang chủ).
pub static SO_GAN_DAY: AtomicUsize = AtomicUsize::new(BUOC_GAN_DAY);
/// Type filter of Recent (the chips under its title): 0 all, then the classes of `LOP_LOC`.
/// Bộ lọc loại của Gần đây (các nút dưới tiêu đề): 0 tất cả, rồi các lớp của `LOP_LOC`.
pub static LOC_GAN_DAY: AtomicUsize = AtomicUsize::new(0);
/// File extensions of each Recent filter (1 documents, 2 spreadsheets, 3 presentations, 4 PDF,
/// 5 pictures, 6 drawings).
/// Đuôi tệp của từng bộ lọc Gần đây (1 tài liệu, 2 bảng tính, 3 trình chiếu, 4 PDF, 5 hình ảnh,
/// 6 bản vẽ).
const LOP_LOC: [&[&str]; 6] = [
    &["doc", "docx", "docm", "dot", "dotx", "odt", "rtf", "txt", "md", "markdown", "hwp"],
    &["xls", "xlsx", "xlsm", "xlsb", "xlt", "xltx", "ods", "csv", "tsv"],
    &["ppt", "pptx", "pptm", "pps", "ppsx", "pot", "potx", "odp"],
    &["pdf"],
    &["jpg", "jpeg", "png", "gif", "bmp", "webp", "heic", "heif", "tif", "tiff", "svg", "ico", "avif", "raw", "cr2", "nef", "arw", "dng", "psd"],
    &["dwg", "dxf", "dgn", "rvt", "skp", "ifc", "3dm", "step", "stp", "kml", "kmz", "shp"],
];

/// `duong` passes Recent filter `loc` (0: every file).
/// `duong` lọt qua bộ lọc Gần đây `loc` (0: mọi tệp).
pub fn qua_loc(duong: &Path, loc: usize) -> bool {
    let Some(lop) = loc.checked_sub(1).and_then(|i| LOP_LOC.get(i)) else { return true };
    let duoi = duong.extension().map(|d| d.to_string_lossy().to_lowercase()).unwrap_or_default();
    lop.contains(&duoi.as_str())
}

/// The last Home listing had more Recent files than shown.
/// Lần liệt kê Trang chủ gần nhất còn tệp gần đây chưa hiện.
pub static CON_GAN_DAY: AtomicBool = AtomicBool::new(false);

/// File Explorer's own Home switches (Folder Options › Privacy), shared with it: 1 or absent = on.
/// Công tắc Trang chủ của chính File Explorer (Tuỳ chọn thư mục › Quyền riêng tư), dùng chung: 1 hoặc vắng = bật.
const KHOA_EXPLORER: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer";
pub const CONG_TAC_GAN_DAY: &str = "ShowRecent";
pub const CONG_TAC_HAY_DUNG: &str = "ShowFrequent";
pub const CONG_TAC_OFFICE: &str = "ShowCloudFilesInQuickAccess";

/// Reads one of Explorer's Home switches.
/// Đọc một công tắc Trang chủ của Explorer.
pub fn cong_tac(ten: &str) -> bool {
    crate::he_thong_mau::doc_dword(KHOA_EXPLORER, ten) != Some(0)
}

/// Writes one of Explorer's Home switches (File Explorer follows it too).
/// Ghi một công tắc Trang chủ của Explorer (File Explorer cũng theo).
pub fn dat_cong_tac(ten: &str, bat: bool) -> bool {
    crate::he_thong_mau::ghi_dword(KHOA_EXPLORER, ten, bat as u32)
}
const CMIC_MASK_FLAG_NO_UI: u32 = 0x0000_0400;
/// Page blocks: first block (Quick access / Folders), second block (Recent / Drives).
/// Khối của trang: khối đầu (Truy cập nhanh / Thư mục), khối sau (Gần đây / Ổ đĩa).
pub const KHOI_DAU: u8 = 0;
pub const KHOI_SAU: u8 = 1;

/// One Quick access item.
/// Một mục của Truy cập nhanh.
#[derive(Debug, Clone)]
pub struct MucQa {
    pub ten: String,
    pub duong: PathBuf,
    /// Pinned (unpinned means a frequent folder Windows added itself).
    /// Đã ghim (không ghim là thư mục hay dùng do Windows tự thêm).
    pub ghim: bool,
}

/// A virtual page's list, plus the pinned folders (for the navigation pane) when readable.
/// Danh sách của một trang ảo, kèm thư mục đã ghim (cho ngăn điều hướng) khi đọc được.
pub struct KetQuaAo {
    pub muc: Vec<MucTep>,
    pub ghim: Option<Vec<LoiTat>>,
}

/// Runs `viec` on a dedicated STA thread, waiting at most `cho`.
/// Chạy `viec` trên một luồng STA riêng, chờ tối đa `cho`.
pub(crate) fn tren_sta<T: Send + 'static>(cho: Duration, viec: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("trang-ao-com".into())
        .spawn(move || {
            // SAFETY: initializes COM for this new thread; every COM object created in
            // `viec` has been released before CoUninitialize.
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

/// Converts a Windows-allocated string (CoTaskMemAlloc) to String, then frees it.
/// Chuỗi do Windows cấp (CoTaskMemAlloc) sang String, rồi giải phóng.
unsafe fn lay_chuoi(p: PWSTR) -> Option<String> {
    if p.is_null() {
        return None;
    }
    let s = unsafe { p.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(p.0 as *const _)) };
    s
}

pub(crate) unsafe fn ten_cua(it: &IShellItem, kieu: SIGDN) -> Option<String> {
    unsafe { it.GetDisplayName(kieu).ok().and_then(|p| lay_chuoi(p)) }
}

/// Verbs in the Windows context menu for item `it`.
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

/// Property key "pinned to Home" (Windows 11); `None` if Windows does not have it.
/// Khoá thuộc tính "đã ghim vào Trang chủ" (Windows 11); `None` nếu Windows không có.
fn khoa_ghim() -> Option<PROPERTYKEY> {
    let mut k = PROPERTYKEY::default();
    // SAFETY: the name is a NUL-terminated constant string, `k` is a local variable.
    // SAFETY: tên là chuỗi hằng kết thúc bằng 0, `k` là biến cục bộ.
    unsafe { PSGetPropertyKeyFromName(&HSTRING::from("System.Home.IsPinned"), &mut k) }.ok().map(|_| k)
}

/// Reads Windows Quick access (called on the STA thread). Items without a real
/// path (libraries, virtual network drives...) are dropped.
/// Đọc Truy cập nhanh của Windows (gọi trên luồng STA). Mục không có đường dẫn
/// thật (thư viện, ổ mạng ảo...) bị bỏ.
fn doc_truy_cap_nhanh() -> Vec<MucQa> {
    let mut ra = Vec::new();
    let khoa = khoa_ghim();
    // SAFETY: all pointers are managed by windows-rs; returned strings are freed in `lay_chuoi`.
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

/// Windows Quick access; `None` if Windows does not answer in time.
/// Truy cập nhanh của Windows; `None` nếu Windows không trả lời kịp.
pub fn truy_cap_nhanh() -> Option<Vec<MucQa>> {
    tren_sta(CHO_COM, doc_truy_cap_nhanh)
}

/// Recently opened files (called on the STA thread): (target, shortcut time), newest first.
/// Tệp mở gần đây (gọi trên luồng STA): (đích, giờ của lối tắt), mới nhất trước.
fn doc_gan_day(toi_da: usize) -> Vec<PathBuf> {
    doc_gan_day_lnk(toi_da).into_iter().map(|(dich, _)| dich).collect()
}

/// Recent files with the Windows shortcut(s) pointing at each (to remove an item from Recent).
/// Tệp gần đây kèm (các) lối tắt của Windows trỏ tới từng tệp (để gỡ một mục khỏi Gần đây).
fn doc_gan_day_lnk(toi_da: usize) -> Vec<(PathBuf, Vec<PathBuf>)> {
    let Some(appdata) = std::env::var_os("APPDATA") else { return Vec::new() };
    let thu_muc = PathBuf::from(appdata).join(r"Microsoft\Windows\Recent");
    let Ok(doc) = std::fs::read_dir(&thu_muc) else { return Vec::new() };
    let mut lnk: Vec<(SystemTime, PathBuf)> = doc
        .flatten()
        .filter(|m| m.path().extension().is_some_and(|d| d.eq_ignore_ascii_case("lnk")))
        .filter_map(|m| Some((m.metadata().ok()?.modified().ok()?, m.path())))
        .collect();
    lnk.sort_by(|a, b| b.0.cmp(&a.0));
    let mut ra: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
    // SAFETY: COM objects are managed by windows-rs; the buffer is a local array.
    // SAFETY: đối tượng COM do windows-rs quản lý; bộ đệm là mảng cục bộ.
    unsafe {
        let Ok(sl) = CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER) else { return ra };
        let Ok(pf) = sl.cast::<IPersistFile>() else { return ra };
        for (_, p) in lnk.into_iter().take(toi_da.saturating_mul(4)) {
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
            // Network drives can stall for a long time: skip them. Folders belong to Quick access, not "Recent".
            // Ổ mạng có thể bắt chờ lâu: bỏ qua. Thư mục thuộc Truy cập nhanh, không phải "Gần đây".
            if dich.as_os_str().to_string_lossy().starts_with(r"\\") || !dich.is_file() {
                continue;
            }
            match ra.iter_mut().find(|(d, _)| d.as_os_str().eq_ignore_ascii_case(dich.as_os_str())) {
                Some((_, ds)) => ds.push(p),
                None => ra.push((dich, vec![p])),
            }
        }
    }
    ra
}

/// Removes files from Recent: their Windows shortcuts go to the Recycle Bin (restorable), File Explorer's
/// Recent follows. Returns how many files were removed.
/// Gỡ tệp khỏi Gần đây: lối tắt Windows của chúng vào Thùng rác (khôi phục được), Gần đây của
/// File Explorer cũng theo. Trả số tệp đã gỡ.
pub fn go_gan_day(cac_tep: &[PathBuf]) -> Result<usize, String> {
    let can: Vec<PathBuf> = cac_tep.to_vec();
    let ds = tren_sta(CHO_COM, || doc_gan_day_lnk(TRAN_GAN_DAY)).ok_or_else(|| loi::ngon_ngu::tr("Windows did not answer in time.", "Windows không trả lời kịp.").to_string())?;
    let mut so = 0;
    for (dich, lnk) in ds {
        if can.iter().any(|c| c.as_os_str().eq_ignore_ascii_case(dich.as_os_str())) {
            for l in lnk {
                quy_tac::ap_dung::thung_rac::dua_vao_thung_rac(&l)?;
            }
            so += 1;
        }
    }
    Ok(so)
}

/// Clears Recent like Folder Options › Clear: every shortcut in the Recent folder goes to the Recycle Bin.
/// Pinned folders are kept. Returns how many shortcuts were moved.
/// Xoá Gần đây như Tuỳ chọn thư mục › Xoá: mọi lối tắt trong thư mục Recent vào Thùng rác.
/// Thư mục đã ghim được giữ. Trả số lối tắt đã chuyển.
pub fn xoa_lich_su() -> Result<usize, String> {
    let appdata = std::env::var_os("APPDATA").ok_or("APPDATA")?;
    let thu_muc = PathBuf::from(appdata).join(r"Microsoft\Windows\Recent");
    let mut so = 0;
    for m in std::fs::read_dir(&thu_muc).map_err(|e| e.to_string())?.flatten() {
        let p = m.path();
        if p.extension().is_some_and(|d| d.eq_ignore_ascii_case("lnk")) {
            quy_tac::ap_dung::thung_rac::dua_vao_thung_rac(&p)?;
            so += 1;
        }
    }
    Ok(so)
}

/// Removes a frequent (not pinned) folder from Quick access with Windows' own verb
/// ("Remove from Quick access"; the verb name differs between Windows builds, so it is looked up).
/// Gỡ một thư mục hay dùng (chưa ghim) khỏi Truy cập nhanh bằng động từ của chính Windows
/// ("Gỡ khỏi Truy cập nhanh"; tên động từ khác nhau giữa các bản Windows nên phải dò).
pub fn go_hay_dung(duong: &Path) -> Result<(), String> {
    let duong = duong.to_path_buf();
    tren_sta(Duration::from_secs(15), move || unsafe {
        let it = muc_qa_theo_duong(&duong).ok_or_else(|| loi::ngon_ngu::tr("This folder is no longer in Quick access.", "Thư mục này không còn trong Truy cập nhanh.").to_string())?;
        let dong_tu = cac_dong_tu(&it);
        let ten = dong_tu
            .iter()
            .find(|v| {
                let v = v.to_ascii_lowercase();
                v == "removefromhome" || v == "remove_from_quick_access" || (v.contains("remove") && (v.contains("home") || v.contains("quick") || v.contains("frequent")))
            })
            .cloned()
            .ok_or_else(|| loi::ngon_ngu::tr("Windows offers no way to remove this folder.", "Windows không cho gỡ thư mục này.").to_string())?;
        goi_dong_tu(&it, &ten)
    })
    .unwrap_or_else(|| Err(loi::ngon_ngu::tr("Windows did not answer in time.", "Windows không trả lời kịp.").into()))
}

/// Pins (`ghim` = true) or unpins folder `duong` in Windows Quick access,
/// using the exact Windows verbs. Returns an error message to show the user.
/// Ghim (`ghim` = true) hoặc bỏ ghim thư mục `duong` ở Truy cập nhanh của
/// Windows, bằng đúng động từ của Windows. Trả câu lỗi để báo người dùng.
pub fn doi_ghim(duong: &Path, ghim: bool) -> Result<(), String> {
    let duong = duong.to_path_buf();
    let dong_tu: &'static [u8] = if ghim { b"pintohome\0" } else { b"unpinfromhome\0" };
    tren_sta(Duration::from_secs(15), move || {
        // SAFETY: the verb is a NUL-terminated constant ANSI string that lives for the whole call.
        // SAFETY: động từ là chuỗi ANSI hằng kết thúc bằng 0, sống suốt lời gọi.
        unsafe {
            // Unpin: the verb only exists on the item taken from Quick access itself (even
            // when the target folder is gone); pin: on the item of the real folder.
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

/// Invokes a context-menu verb by name on an item, without UI (called on the STA thread).
/// Gọi một động từ của bảng chọn theo tên trên một mục, không hiện giao diện (gọi trên luồng STA).
unsafe fn goi_dong_tu(it: &IShellItem, ten: &str) -> Result<(), String> {
    let dong_tu: Vec<u8> = ten.bytes().chain(std::iter::once(0)).collect();
    unsafe {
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
}

/// The Quick access item pointing to `duong` (called on the STA thread).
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

/// Compares two paths case-insensitively, ignoring a trailing `\`.
/// So hai đường dẫn không phân biệt hoa thường, bỏ `\` cuối.
fn cung_duong(a: &Path, b: &Path) -> bool {
    let g = |p: &Path| p.to_string_lossy().trim_end_matches('\\').to_lowercase();
    g(a) == g(b)
}

/// Every folder pinned to Quick access, the known folders (Downloads, Documents…) included: the
/// pin / unpin commands ask this list, so a known folder Windows has pinned is offered "Unpin".
/// Mọi thư mục đã ghim vào Truy cập nhanh, gồm cả thư mục quen (Tải về, Tài liệu…): lệnh ghim /
/// bỏ ghim hỏi danh sách này, nên thư mục quen mà Windows đã ghim thì được mời "Bỏ ghim".
pub fn ghim_cua(qa: &[MucQa]) -> Vec<LoiTat> {
    qa.iter()
        .filter(|m| m.ghim)
        .map(|m| LoiTat { ten: m.ten.clone(), duong_dan: m.duong.clone(), bieu_tuong: BieuTuongLoiTat::ThuMuc, nhom: NhomLoiTat::Ghim })
        .collect()
}

/// Pinned folders the navigation pane lists: without the known folders (they have their own place).
/// Thư mục đã ghim mà ngăn điều hướng liệt kê: bỏ các thư mục quen (đã có chỗ riêng).
pub fn ghim_dieu_huong(ghim: &[LoiTat], quen: &[LoiTat]) -> Vec<LoiTat> {
    ghim.iter().filter(|g| !quen.iter().any(|q| cung_duong(&q.duong_dan, &g.duong_dan))).cloned().collect()
}

/// Whether `duong` is among the pinned folders `ghim`.
/// `duong` có nằm trong các thư mục đã ghim `ghim` không.
pub fn co_ghim(ghim: &[LoiTat], duong: &Path) -> bool {
    ghim.iter().any(|g| cung_duong(&g.duong_dan, duong))
}

/// `ghim` after `duong` was pinned (`them`) or unpinned: what Windows will report a moment later.
/// `ghim` sau khi `duong` được ghim (`them`) hoặc bỏ ghim: điều Windows sẽ báo sau một chút.
pub fn ghim_sau_khi_doi(ghim: &[LoiTat], duong: &Path, them: bool) -> Vec<LoiTat> {
    let mut ds: Vec<LoiTat> = ghim.iter().filter(|g| !cung_duong(&g.duong_dan, duong)).cloned().collect();
    if them {
        let ten = duong.file_name().map_or_else(|| duong.to_string_lossy().into_owned(), |t| t.to_string_lossy().into_owned());
        ds.push(LoiTat { ten, duong_dan: duong.to_path_buf(), bieu_tuong: BieuTuongLoiTat::ThuMuc, nhom: NhomLoiTat::Ghim });
    }
    ds
}

fn muc_ao(ten: String, la_thu_muc: bool, duong: PathBuf, vi_tri: String, khoi: u8, ky_hieu: BieuTuongLoiTat) -> MucTep {
    let mut m = MucTep::moi(ten, la_thu_muc, false, 0, None).voi_duong(duong, vi_tri);
    if let Some(p) = m.phu.as_mut() {
        p.khoi = khoi;
        p.ky_hieu = ky_hieu as i8;
    }
    m
}

/// "120 GB free of 476 GB", the wording of File Explorer's drive tiles (small numbers get one decimal).
/// "Còn 120 GB trong 476 GB" (số nhỏ có một chữ số lẻ): ngắn hơn câu của File Explorer để ô hẹp vẫn hiện đủ cả tổng.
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
    loi::trf!("{} GB free of {} GB", "Còn {} GB trong {} GB", gb(trong), gb(tong))
}

/// This PC, like File Explorer 11: "Devices and drives" (local drives, first block) then "Network
/// locations" (mapped network drives, second block). The known folders are no longer listed here:
/// they live in Quick access on Home and in the navigation pane.
/// Máy này, như File Explorer 11: "Thiết bị và ổ đĩa" (ổ trên máy, khối đầu) rồi "Vị trí mạng" (ổ
/// mạng đã gán, khối sau). Các thư mục quen không còn liệt kê ở đây: chúng nằm ở Truy cập nhanh
/// của Trang chủ và ở ngăn điều hướng.
fn may_nay(rieng_tu: bool) -> Vec<MucTep> {
    let mut ra: Vec<MucTep> = Vec::new();
    for o in he_thong::o_dia(!rieng_tu) {
        let khoi = if he_thong::la_o_mang(&o.duong_dan) { KHOI_SAU } else { KHOI_DAU };
        let mut m = muc_ao(o.ten, true, o.duong_dan.clone(), String::new(), khoi, BieuTuongLoiTat::ODia);
        if let (Some(p), Some((trong, tong))) = (m.phu.as_mut(), crate::dung_luong::so_lieu(&o.duong_dan)) {
            p.da_dung = (1.0 - trong as f64 / tong as f64) as f32;
            p.mo_ta = cau_dung_luong(trong, tong);
        }
        ra.push(m);
    }
    // Phones and cameras, after the drives. / Điện thoại, máy ảnh, đứng sau các ổ đĩa.
    ra.extend(crate::thiet_bi::loi_tat().into_iter().map(|t| muc_ao(t.ten, true, t.duong_dan, String::new(), KHOI_DAU, BieuTuongLoiTat::ThietBi)));
    // The UI lays the first block out before the second (stable: drive letters keep their order).
    // Giao diện xếp khối đầu trước khối sau (ổn định: các chữ ổ giữ nguyên thứ tự).
    ra.sort_by_key(|m| m.phu.as_ref().map_or(KHOI_DAU, |p| p.khoi));
    ra
}

/// Home: frequent folders (the pinned and personal folders are shortcuts in the navigation pane,
/// so they are not repeated here), then Recent, filtered by type.
/// Trang chủ: thư mục hay dùng (thư mục ghim và thư mục cá nhân đã là lối tắt ở ngăn điều hướng,
/// nên không lặp lại ở đây), rồi Gần đây, lọc theo loại.
fn trang_chu(rieng_tu: bool) -> KetQuaAo {
    let quen = he_thong::thu_muc_quen_thuoc();
    if rieng_tu {
        // Sample folders and files with made-up paths (nothing real is shown).
        // Thư mục và tệp mẫu với đường dẫn giả (không hiện gì thật).
        let mut muc: Vec<MucTep> = [
            loi::ngon_ngu::tr("Sample project", "Dự án mẫu"),
            loi::ngon_ngu::tr("Quarterly reports", "Báo cáo quý"),
            loi::ngon_ngu::tr("Site photos", "Ảnh công trình"),
        ]
        .into_iter()
        .map(|ten| muc_ao(ten.into(), true, PathBuf::from(ten), loi::ngon_ngu::tr("Documents", "Tài liệu").into(), KHOI_DAU, BieuTuongLoiTat::ThuMuc))
        .collect();
        for (ten, ngay) in [
            (loi::ngon_ngu::tr("Sample report.docx", "Báo cáo mẫu.docx"), 1_764_000_000),
            (loi::ngon_ngu::tr("Sample workbook.xlsx", "Bảng tính mẫu.xlsx"), 1_763_900_000),
            (loi::ngon_ngu::tr("Sample drawing.dwg", "Bản vẽ mẫu.dwg"), 1_763_800_000),
            (loi::ngon_ngu::tr("Sample photo.jpg", "Ảnh mẫu.jpg"), 1_763_700_000),
        ] {
            // A distinct made-up path per sample, so selecting one does not match them all.
            // Mỗi tệp mẫu một đường dẫn giả riêng, để chọn một tệp không khớp cả bốn.
            if !qua_loc(Path::new(ten), LOC_GAN_DAY.load(Ordering::Relaxed)) {
                continue;
            }
            let mut m = MucTep::moi(ten.into(), false, false, 0, Some(ngay)).voi_duong(PathBuf::from(ten), loi::ngon_ngu::tr("Documents", "Tài liệu").into());
            if let Some(p) = m.phu.as_mut() {
                p.khoi = KHOI_SAU;
            }
            muc.push(m);
        }
        return KetQuaAo { muc, ghim: Some(Vec::new()) };
    }
    let hien_gan_day = cong_tac(CONG_TAC_GAN_DAY);
    let hien_hay_dung = cong_tac(CONG_TAC_HAY_DUNG);
    let so_gan_day = SO_GAN_DAY.load(Ordering::Relaxed).clamp(BUOC_GAN_DAY, TRAN_GAN_DAY);
    let loc = LOC_GAN_DAY.load(Ordering::Relaxed);
    // Filtered: read the whole history, then keep the files of that type.
    // Có lọc: đọc cả lịch sử, rồi giữ tệp thuộc loại đó.
    let can_doc = if loc == 0 { so_gan_day + 1 } else { TRAN_GAN_DAY };
    let (qa, gan_day) = tren_sta(CHO_COM, move || {
        let gd = if hien_gan_day { doc_gan_day(can_doc) } else { Vec::new() };
        (doc_truy_cap_nhanh(), gd)
    })
    .unzip();
    let mut gan_day = gan_day.unwrap_or_default();
    gan_day.retain(|d| qua_loc(d, loc));
    CON_GAN_DAY.store(gan_day.len() > so_gan_day, Ordering::Relaxed);
    gan_day.truncate(so_gan_day);
    let mut so_hay_dung = 0;
    let mut muc = Vec::new();
    match &qa {
        Some(qa) => {
            for m in qa {
                let ky = quen.iter().find(|q| cung_duong(&q.duong_dan, &m.duong)).map_or(BieuTuongLoiTat::ThuMuc, |q| q.bieu_tuong);
                let vi_tri = m.duong.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                let la_tm = m.duong.is_dir();
                // The "Quick access" block holds folders only; files are already in "Recent".
                // Khối "Truy cập nhanh" chỉ gồm thư mục; tệp đã có ở "Gần đây".
                if !la_tm && m.duong.is_file() {
                    continue;
                }
                // Pinned folders are shortcuts in the navigation pane. Frequent folders: only when
                // the switch is on, at most TOI_DA_HAY_DUNG, and not one of the personal folders.
                // Thư mục ghim đã là lối tắt ở ngăn điều hướng. Thư mục hay dùng: chỉ khi công tắc
                // bật, tối đa TOI_DA_HAY_DUNG, và không phải một thư mục cá nhân.
                if m.ghim || !hien_hay_dung || so_hay_dung >= TOI_DA_HAY_DUNG || quen.iter().any(|q| cung_duong(&q.duong_dan, &m.duong)) {
                    continue;
                }
                so_hay_dung += 1;
                let mut x = muc_ao(m.ten.clone(), la_tm, m.duong.clone(), vi_tri, KHOI_DAU, ky);
                if let Some(p) = x.phu.as_mut() {
                    p.ghim = m.ghim;
                }
                muc.push(x);
            }
        }
        // Windows did not answer: no frequent folders (the personal folders are in the navigation pane).
        // Windows không trả lời: không có thư mục hay dùng (thư mục cá nhân đã ở ngăn điều hướng).
        None => {}
    }
    for d in gan_day {
        use std::os::windows::fs::MetadataExt;
        let Ok(tt) = std::fs::metadata(&d) else { continue };
        let ten = d.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
        let ngay = tt.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|x| x.as_secs() as i64);
        let vi_tri = d.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let mut m = MucTep::moi(ten, false, tt.file_attributes() & 0x2 != 0, tt.len(), ngay).voi_duong(d.clone(), vi_tri);
        if let Some(p) = m.phu.as_mut() {
            p.khoi = KHOI_SAU;
        }
        // Recent files are always shown, even hidden ones (Explorer does the same).
        // Tệp gần đây luôn hiện, kể cả tệp ẩn (Explorer cũng vậy).
        m.an = false;
        muc.push(m);
    }
    KetQuaAo { ghim: qa.map(|qa| ghim_cua(&qa)), muc }
}

/// Lists a virtual page (called on a background thread). `rieng_tu`: self-screenshot mode.
/// Liệt kê một trang ảo (gọi ở luồng nền). `rieng_tu`: chế độ tự chụp.
pub fn liet_ke(vt: ViTriAo, rieng_tu: bool) -> KetQuaAo {
    match vt {
        ViTriAo::MayNay => KetQuaAo { muc: may_nay(rieng_tu), ghim: None },
        ViTriAo::TrangChu => trang_chu(rieng_tu),
        // The Settings page draws itself (ui/trang_cai_dat.slint): no items.
        // Trang Cài đặt tự vẽ (ui/trang_cai_dat.slint): không có mục nào.
        ViTriAo::CaiDat => KetQuaAo { muc: Vec::new(), ghim: Some(Vec::new()) },
        ViTriAo::ThungRac => KetQuaAo { muc: crate::thung_rac::muc_trang(rieng_tu), ghim: None },
        ViTriAo::Mang => KetQuaAo { muc: crate::mang::muc_trang(rieng_tu), ghim: None },
        ViTriAo::ThuVien => KetQuaAo { muc: crate::thu_vien::muc_trang(rieng_tu), ghim: None },
    }
}

/// Every pinned folder (called on a background thread). `None`: could not read.
/// Mọi thư mục đã ghim (gọi ở luồng nền). `None`: không đọc được.
pub fn ghim_hien_tai(rieng_tu: bool) -> Option<Vec<LoiTat>> {
    if rieng_tu {
        return Some(Vec::new());
    }
    truy_cap_nhanh().map(|qa| ghim_cua(&qa))
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn cau_dung_luong_de_doc() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        let g = 1024u64 * 1024 * 1024;
        assert_eq!(cau_dung_luong(120 * g, 476 * g), "Còn 120 GB trong 476 GB");
        assert_eq!(cau_dung_luong(g / 2, 32 * g), "Còn 0,5 GB trong 32 GB");
        // English on this thread only.
        // Tiếng Anh chỉ trên luồng này.
        loi::ngon_ngu::dat_cho_luong(Some(loi::ngon_ngu::NgonNgu::En));
        assert_eq!(cau_dung_luong(g / 2, 32 * g), "0.5 GB free of 32 GB");
        loi::ngon_ngu::dat_cho_luong(None);
    }

    #[test]
    fn loc_gan_day_theo_duoi() {
        assert!(qua_loc(Path::new(r"C:\a\x.bin"), 0));
        assert!(qua_loc(Path::new(r"C:\a\Bao Cao.DOCX"), 1));
        assert!(!qua_loc(Path::new(r"C:\a\bang.xlsx"), 1));
        assert!(qua_loc(Path::new(r"C:\a\bang.xlsx"), 2));
        assert!(qua_loc(Path::new(r"C:\a\h.pdf"), 4));
        assert!(qua_loc(Path::new(r"C:\a\anh.JPG"), 5));
        assert!(qua_loc(Path::new(r"C:\a\ban ve.dwg"), 6));
        assert!(!qua_loc(Path::new(r"C:\a\khong_duoi"), 3));
        assert!(qua_loc(Path::new(r"C:\a\x"), 99));
    }

    #[test]
    fn ghim_bo_thu_muc_quen() {
        let quen = vec![LoiTat { ten: "Tải về".into(), duong_dan: PathBuf::from(r"C:\U\Downloads"), bieu_tuong: BieuTuongLoiTat::TaiVe, nhom: NhomLoiTat::QuenThuoc }];
        let qa = vec![
            MucQa { ten: "Tải về".into(), duong: PathBuf::from(r"c:\u\downloads\"), ghim: true },
            MucQa { ten: "Dự án".into(), duong: PathBuf::from(r"D:\Du an"), ghim: true },
            MucQa { ten: "Hay dùng".into(), duong: PathBuf::from(r"D:\Hay dung"), ghim: false },
        ];
        // The full list keeps the pinned known folder: right-clicking Downloads must offer "Unpin".
        // Danh sách đầy đủ giữ thư mục quen đã ghim: chuột phải vào Tải về phải mời "Bỏ ghim".
        let tat_ca = ghim_cua(&qa);
        assert_eq!(tat_ca.len(), 2);
        assert!(co_ghim(&tat_ca, Path::new(r"C:\U\Downloads")));
        assert!(co_ghim(&tat_ca, Path::new(r"d:\du an\")));
        assert!(!co_ghim(&tat_ca, Path::new(r"D:\Hay dung")));
        let g = ghim_dieu_huong(&tat_ca, &quen);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].ten, "Dự án");
        assert_eq!(g[0].nhom, NhomLoiTat::Ghim);
    }

    #[test]
    fn ghim_sau_khi_doi_dung_ngay() {
        let co = vec![LoiTat { ten: "Dự án".into(), duong_dan: PathBuf::from(r"D:\Du an"), bieu_tuong: BieuTuongLoiTat::ThuMuc, nhom: NhomLoiTat::Ghim }];
        let them = ghim_sau_khi_doi(&co, Path::new(r"E:\Moi"), true);
        assert_eq!(them.len(), 2);
        assert_eq!(them[1].ten, "Moi");
        // Pinning twice keeps one entry; unpinning removes it whatever the letter case.
        // Ghim hai lần vẫn chỉ một mục; bỏ ghim thì gỡ, không phân biệt hoa thường.
        assert_eq!(ghim_sau_khi_doi(&them, Path::new(r"e:\moi\"), true).len(), 2);
        assert_eq!(ghim_sau_khi_doi(&them, Path::new(r"e:\moi"), false).len(), 1);
    }

    #[test]
    fn rieng_tu_khong_co_ten_that() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        let kq = liet_ke(ViTriAo::TrangChu, true);
        let sau: Vec<_> = kq.muc.iter().filter(|m| m.phu.as_ref().unwrap().khoi == KHOI_SAU).collect();
        assert!(!sau.is_empty());
        // Sample files carry only their own name as a (made-up) path: no real folder leaks.
        // Tệp mẫu chỉ mang chính tên nó làm đường dẫn (giả): không lộ thư mục thật nào.
        assert!(sau.iter().all(|m| {
            let d = &m.phu.as_ref().unwrap().duong;
            d.as_os_str() == m.ten.as_str() && d.parent().is_none_or(|p| p.as_os_str().is_empty()) && m.ten.contains("mẫu")
        }));
        assert_eq!(kq.ghim.unwrap().len(), 0);
        let may = liet_ke(ViTriAo::MayNay, true);
        // Only drives, the local ones in the first block (no known folders, like File Explorer 11).
        // Chỉ có ổ đĩa, ổ trên máy ở khối đầu (không còn thư mục quen, như File Explorer 11).
        assert!(may.muc.iter().all(|m| m.phu.as_ref().unwrap().duong.to_string_lossy().ends_with(":\\")));
        assert!(may.muc.iter().any(|m| m.phu.as_ref().unwrap().khoi == KHOI_DAU));
        // The first block always comes before the second (the UI lays out tiles in this order).
        // Khối đầu luôn đứng trước khối sau (giao diện xếp ô theo thứ tự này).
        let khoi: Vec<u8> = may.muc.iter().map(|m| m.phu.as_ref().unwrap().khoi).collect();
        assert!(khoi.windows(2).all(|w| w[0] <= w[1]));
    }

    /// Run manually (prints no names): `cargo test -p giao_dien trang_ao -- --ignored --nocapture`.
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
        // The pin / unpin menu asks the full list; the navigation pane lists it without the known folders.
        // Bảng ghim / bỏ ghim hỏi danh sách đầy đủ; ngăn điều hướng liệt kê nó trừ các thư mục quen.
        let quen = he_thong::thu_muc_quen_thuoc();
        let tat_ca = ghim_cua(&qa);
        println!(
            "ghim_tat_ca={} ghim_dieu_huong={} quen_da_ghim={}/{}",
            tat_ca.len(),
            ghim_dieu_huong(&tat_ca, &quen).len(),
            quen.iter().filter(|q| co_ghim(&tat_ca, &q.duong_dan)).count(),
            quen.len()
        );
        let t = std::time::Instant::now();
        let dong_tu = tren_sta(CHO_COM, || {
            let qa = doc_truy_cap_nhanh();
            let _ = qa;
            // Compare two approaches: the "unpinfromhome" verb on each item.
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
        let gd = tren_sta(CHO_COM, || doc_gan_day(BUOC_GAN_DAY)).unwrap_or_default();
        println!("gan_day={}", gd.len());
    }

    /// Pins and immediately unpins a temporary folder (touches no other pinned item).
    /// Run manually: `cargo test -p giao_dien ghim_thu_muc_tam -- --ignored --nocapture`.
    /// Ghim rồi bỏ ghim ngay một thư mục tạm (không đụng mục ghim nào khác).
    /// Chạy tay: `cargo test -p giao_dien ghim_thu_muc_tam -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn ghim_thu_muc_tam() {
        // Cleans up temp folders from previous runs that are still pinned (only this test's).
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
