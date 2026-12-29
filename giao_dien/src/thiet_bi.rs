//! Phones, tablets and cameras plugged in over USB (MTP / PTP).
//!
//! They have no drive letter and no file path: Windows only shows them through its shell, inside
//! This PC. Here each one gets a virtual path (`loi::vi_tri_ao::THIET_BI`), so panes, tabs, the
//! address bar and the folder tree treat it like any folder. Listing goes through the shell
//! (`IShellItem`), copy and move through `IFileOperation` (with Windows' own progress and name
//! conflict windows, like File Explorer); delete, rename and new folder go straight to the device.
//!
//! Plugging and unplugging: every 2 s the list of WPD device interfaces is compared (under 1 ms).
//! The shell is only asked, on a background thread, when that list changes.
//!
//! What a phone cannot do: Undo, the Recycle Bin, shortcuts, thumbnails. A file is opened from a
//! read-only copy in the temporary folder.
//!
//! Điện thoại, máy tính bảng, máy ảnh cắm qua USB (MTP / PTP).
//!
//! Chúng không có chữ ổ, cũng không có đường dẫn tệp: Windows chỉ cho thấy qua shell, bên trong Máy
//! này. Ở đây mỗi thiết bị có một đường dẫn ảo (`loi::vi_tri_ao::THIET_BI`), nên ngăn, tab, ô địa chỉ
//! và cây thư mục coi nó như thư mục thường. Liệt kê đi qua shell (`IShellItem`), chép và chuyển đi
//! qua `IFileOperation` (kèm cửa sổ tiến độ và cửa sổ trùng tên của chính Windows, như File
//! Explorer); xoá, đổi tên, thư mục mới gọi thẳng thiết bị.
//!
//! Cắm và rút: mỗi 2 giây so danh sách giao diện thiết bị WPD (dưới 1 ms). Chỉ khi danh sách đó đổi
//! mới hỏi shell, ở luồng nền.
//!
//! Điện thoại không làm được: Hoàn tác, Thùng rác, lối tắt, hình thu nhỏ. Tệp được mở từ một bản
//! sao chỉ đọc trong thư mục tạm.

use crate::dieu_khien::{bo_hien_tai, BoDieuKhien};
use crate::trang_ao::{ten_cua, tren_sta};
use loi::he_thong::{BieuTuongLoiTat, LoiTat, NhomLoiTat};
use loi::ngon_ngu::tr;
use loi::vi_tri_ao::{self, manh_thiet_bi, ten_tren_thiet_bi};
use loi::{LoiLietKe, MucTep, SapXep};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use windows::core::{Ref, Result as WinKq, GUID, HRESULT, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{ERROR_CANCELLED, ERROR_FILE_NOT_FOUND, PROPERTYKEY};
use windows::Win32::Devices::PortableDevices::{
    IPortableDevice, IPortableDeviceContent, IPortableDevicePropVariantCollection, IPortableDeviceValues, PortableDeviceFTM, PortableDevicePropVariantCollection,
    PortableDeviceValues, PORTABLE_DEVICE_DELETE_WITH_RECURSION, WPD_CLIENT_NAME, WPD_CONTENT_TYPE_FOLDER, WPD_OBJECT_CONTENT_TYPE, WPD_OBJECT_ID, WPD_OBJECT_NAME,
    WPD_OBJECT_ORIGINAL_FILE_NAME, WPD_OBJECT_PARENT_ID,
};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Variant::VT_ERROR;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, IDataObject, CLSCTX_ALL};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    FileOperation, IEnumShellItems, IFileOperation, IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem, IShellItem2, IShellItemArray, ILCombine, ILFree, ILGetSize, SHCreateItemFromIDList,
    SHCreateItemFromParsingName, SHCreateShellItemArrayFromIDLists, SHGetIDListFromObject, BHID_DataObject, BHID_EnumItems, FILEOPERATION_FLAGS,
    FOF_NOCONFIRMATION, FOF_NOCONFIRMMKDIR, FOF_NOERRORUI, FOF_RENAMEONCOLLISION, FOF_SILENT, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY,
};

use windows::Win32::System::SystemServices::{SFGAO_FILESYSTEM, SFGAO_FLAGS, SFGAO_FOLDER, SFGAO_HIDDEN, SFGAO_STREAM};

/// A folder with thousands of photos is slow over MTP; past this the phone is taken as not answering.
/// Thư mục hàng nghìn ảnh qua MTP rất chậm; quá chừng này thì coi như điện thoại không trả lời.
const CHO_DOC: Duration = Duration::from_secs(120);
/// Copies can last as long as they need. / Việc chép kéo dài bao lâu cũng được.
const CHO_LAM: Duration = Duration::from_secs(7 * 24 * 3600);
/// Remembered items at most (each takes a few hundred bytes).
/// Số mục nhớ tối đa (mỗi mục vài trăm byte).
const TOI_DA_NHO: usize = 60_000;
/// Copies opened for viewing are removed after this many days.
/// Bản sao mở để xem được dọn sau chừng này ngày.
const NGAY_GIU_BAN_SAO: u64 = 7;

/// "Cancel" pressed in a window of the copy. / Bấm "Huỷ" trong một cửa sổ của việc chép.
const COPYENGINE_E_USER_CANCELLED: HRESULT = HRESULT(0x8027_0000_u32 as i32);

/// Interfaces of ordinary USB drives: they already have a drive letter.
/// Giao diện của ổ USB thường: chúng đã có chữ ổ.
const O_USB: &str = r"\\?\swd#wpdbusenum#";
const GUID_WPD: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(0x6ac27878_a6fa_4155_ba85_f98f491d4f33);

const fn khoa_tt(fmtid: u128, pid: u32) -> PROPERTYKEY {
    PROPERTYKEY { fmtid: GUID::from_u128(fmtid), pid }
}
const TT_TEN_TEP: PROPERTYKEY = khoa_tt(0x41cf5ae0_f75a_4806_bd87_59c7d9248eb9, 100);
const TT_LOAI: PROPERTYKEY = khoa_tt(0x28636aa6_953d_11d2_b5d6_00c04fd918d0, 11);
const TT_CO: PROPERTYKEY = khoa_tt(0xb725f130_47ef_101a_a5f1_02608c9eebac, 12);
const TT_NGAY_SUA: PROPERTYKEY = khoa_tt(0xb725f130_47ef_101a_a5f1_02608c9eebac, 14);

/// One device now connected. / Một thiết bị đang nối.
#[derive(Clone, PartialEq)]
struct ThietBi {
    /// Name as one path segment, unique in the list. / Tên thành một mảnh đường dẫn, không trùng trong danh sách.
    ten: String,
    /// Parsing name of the shell. / Tên phân tích của shell.
    phan_tich: String,
    pidl: Vec<u8>,
}

impl ThietBi {
    fn duong(&self) -> PathBuf {
        PathBuf::from(format!("{}\\{}", vi_tri_ao::THIET_BI, self.ten))
    }
}

static DS: Mutex<Vec<ThietBi>> = Mutex::new(Vec::new());
/// Path (lower case) → item id list, filled while listing: finding an item again costs nothing.
/// Đường dẫn (chữ thường) → danh sách định danh, ghi lại lúc liệt kê: tìm lại một mục không tốn gì.
static NHO: Mutex<Option<HashMap<String, Vec<u8>>>> = Mutex::new(None);
static DANG_THAM: AtomicBool = AtomicBool::new(false);

type Xong = Box<dyn FnOnce(&BoDieuKhien, KetQua)>;

thread_local! {
    static GIAO_DIEN_CU: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static NHIP: Cell<u32> = const { Cell::new(0) };
    static CHO_XONG: RefCell<HashMap<u64, Xong>> = RefCell::new(HashMap::new());
    static SO_VIEC: Cell<u64> = const { Cell::new(0) };
}

/// How an operation ended. / Một thao tác kết thúc ra sao.
pub enum KetQua {
    Xong,
    /// Cancelled, or some items were skipped. / Bị huỷ, hoặc có mục bị bỏ qua.
    Dung,
    Loi(String),
}

/// `QLT_THU_THIET_BI=1`: USB drives are shown as devices too, to test without a phone.
/// `QLT_THU_THIET_BI=1`: ổ USB cũng hiện như thiết bị, để thử khi không có điện thoại.
pub fn che_do_thu() -> bool {
    static THU: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *THU.get_or_init(|| std::env::var_os("QLT_THU_THIET_BI").is_some_and(|v| v == "1"))
}

/// A device or something on it. / Một thiết bị hoặc thứ nằm trên nó.
pub fn la(duong: &Path) -> bool {
    vi_tri_ao::la_thiet_bi(duong)
}

pub fn co_thiet_bi(cac: &[PathBuf]) -> bool {
    cac.iter().any(|d| la(d))
}

/// A folder where files can be put: a storage or a folder inside one, not the device itself.
/// Thư mục đặt tệp vào được: một bộ nhớ hoặc thư mục trong đó, không phải chính thiết bị.
pub fn chua_duoc(duong: &Path) -> bool {
    la(duong) && !vi_tri_ao::la_goc_thiet_bi(duong)
}

fn khoa(duong: &Path) -> String {
    duong.to_string_lossy().trim_end_matches('\\').to_lowercase()
}

fn khoa_ds<T>(viec: impl FnOnce(&mut Vec<ThietBi>) -> T) -> T {
    viec(&mut DS.lock().unwrap_or_else(|e| e.into_inner()))
}

fn khoa_nho<T>(viec: impl FnOnce(&mut HashMap<String, Vec<u8>>) -> T) -> T {
    viec(NHO.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new))
}

/// Forgets `duong` and everything under it. / Quên `duong` và mọi thứ bên trong.
fn quen(duong: &Path) {
    let k = khoa(duong);
    let con = format!("{k}\\");
    khoa_nho(|n| n.retain(|x, _| *x != k && !x.starts_with(&con)));
}

// ----- Finding devices -----
// ----- Tìm thiết bị -----

/// WPD interfaces present now (drives with a letter left out). Cheap: no device is opened.
/// Các giao diện WPD đang có (bỏ ổ đã có chữ ổ). Rẻ: không mở thiết bị nào.
fn giao_dien() -> Vec<String> {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        CM_Get_Device_Interface_ListW, CM_Get_Device_Interface_List_SizeW, CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CR_SUCCESS,
    };
    let mut co = 0u32;
    // SAFETY: the GUID is a constant; the buffer has the size Windows asked for.
    // SAFETY: GUID là hằng; bộ đệm có đúng cỡ Windows yêu cầu.
    let dem = unsafe {
        if CM_Get_Device_Interface_List_SizeW(&mut co, &GUID_WPD, std::ptr::null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS || co <= 1 {
            return Vec::new();
        }
        let mut dem = vec![0u16; co as usize];
        if CM_Get_Device_Interface_ListW(&GUID_WPD, std::ptr::null(), dem.as_mut_ptr(), co, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return Vec::new();
        }
        dem
    };
    let mut ds: Vec<String> = dem.split(|c| *c == 0).filter(|m| !m.is_empty()).map(String::from_utf16_lossy).collect();
    if !che_do_thu() {
        ds.retain(|d| !la_o_usb(d));
    }
    ds.sort();
    ds
}

fn la_o_usb(giao_dien: &str) -> bool {
    giao_dien.get(..O_USB.len()).is_some_and(|d| d.eq_ignore_ascii_case(O_USB))
}

/// Names made unique: two identical phones become "Phone" and "Phone (2)".
/// Làm cho tên không trùng: hai điện thoại giống nhau thành "Phone" và "Phone (2)".
fn khong_trung(ten: &str, da_co: &[String]) -> String {
    let co = |t: &str| da_co.iter().any(|d| d.to_lowercase() == t.to_lowercase());
    if !co(ten) {
        return ten.to_string();
    }
    (2..).map(|i| format!("{ten} ({i})")).find(|t| !co(t)).unwrap_or_default()
}

/// Asks the shell for the devices of This PC (on an STA thread).
/// Hỏi shell các thiết bị ở Máy này (trên luồng STA).
fn quet() -> Vec<ThietBi> {
    let gd = giao_dien();
    if gd.is_empty() {
        return Vec::new();
    }
    let mut cac: Vec<IShellItem> = Vec::new();
    if gd.iter().any(|d| !la_o_usb(d)) {
        // SAFETY: COM is initialized on this thread; objects are released on drop.
        // SAFETY: COM đã khởi tạo trên luồng này; đối tượng tự thả.
        if let Ok(may) = unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(vi_tri_ao::MAY_NAY), None) } {
            for it in con_cua(&may).unwrap_or_default() {
                let tt = thuoc_tinh(&it);
                let ten = unsafe { ten_cua(&it, SIGDN_DESKTOPABSOLUTEPARSING) }.unwrap_or_default();
                if tt & SFGAO_FILESYSTEM.0 == 0 && tt & SFGAO_FOLDER.0 != 0 && ten.contains(r"\\?\") {
                    cac.push(it);
                }
            }
        }
    }
    for d in gd.iter().filter(|d| la_o_usb(d)) {
        // SAFETY: as above. / SAFETY: như trên.
        if let Ok(it) = unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(format!("{}\\{d}", vi_tri_ao::MAY_NAY)), None) } {
            cac.push(it);
        }
    }
    let mut ra: Vec<ThietBi> = Vec::new();
    let mut da_co: Vec<String> = Vec::new();
    for it in cac {
        // SAFETY: as above. / SAFETY: như trên.
        let (hien, phan_tich) = unsafe { (ten_cua(&it, SIGDN_NORMALDISPLAY), ten_cua(&it, SIGDN_DESKTOPABSOLUTEPARSING)) };
        let (Some(phan_tich), Some(pidl)) = (phan_tich, pidl_cua(&it)) else { continue };
        let ten = khong_trung(&ten_tren_thiet_bi(hien.as_deref().unwrap_or("").trim()), &da_co);
        da_co.push(ten.clone());
        ra.push(ThietBi { ten, phan_tich, pidl });
    }
    ra
}

/// Stores a fresh list; `true` when it changed (what was remembered of the items is then dropped).
/// Lưu danh sách mới; `true` khi có đổi (khi đó bỏ hết các mục đã nhớ).
fn dat_ds(moi: Vec<ThietBi>) -> bool {
    let doi = khoa_ds(|ds| {
        let doi = *ds != moi;
        if doi {
            *ds = moi;
        }
        doi
    });
    if doi {
        khoa_nho(|n| n.clear());
    }
    doi
}

/// Called every 2 s on the UI thread (`dieu_khien::theo_doi_o_dia`) and once at startup.
/// Gọi mỗi 2 giây ở luồng giao diện (`dieu_khien::theo_doi_o_dia`) và một lần lúc mở.
pub fn nhip(bo: &BoDieuKhien) {
    // Automated runs show no real device name, unless testing this very part.
    // Chế độ tự chạy không hiện tên thiết bị thật, trừ khi đang thử chính phần này.
    if !bo.cho_mo_tep && !che_do_thu() {
        return;
    }
    let nay = giao_dien();
    if GIAO_DIEN_CU.with(|c| *c.borrow() != nay) {
        GIAO_DIEN_CU.with(|c| *c.borrow_mut() = nay);
        // The shell learns about the device a little after the driver does: ask three times.
        // Shell biết tới thiết bị sau trình điều khiển một chút: hỏi ba lần.
        std::thread::spawn(|| {
            for cho in [0u64, 2, 4] {
                std::thread::sleep(Duration::from_secs(cho));
                if let Some(true) = tren_sta(CHO_DOC, || dat_ds(quet())) {
                    let _ = slint::invoke_from_event_loop(|| {
                        if let Some(bo) = bo_hien_tai() {
                            bo.dung_lai_loi_tat();
                            bo.tai_lai_noi(|d| la(d) || vi_tri_ao::cua(d) == Some(loi::ViTriAo::MayNay));
                        }
                    });
                }
            }
        });
        return;
    }
    // A locked phone shows no storage. Once the user unlocks it and allows the transfer, Windows
    // says nothing: look again every 4 s while its page is open and empty.
    // Điện thoại đang khoá thì chưa có bộ nhớ nào. Người dùng mở khoá và cho phép truyền tệp thì
    // Windows không báo gì: cứ 4 giây xem lại một lần khi trang của nó đang mở mà còn trống.
    let n = NHIP.with(|n| {
        n.set(n.get().wrapping_add(1));
        n.get()
    });
    if n % 2 != 0 {
        return;
    }
    let trong = {
        let t = bo.trang_thai.borrow();
        let tab = t.tab_hien();
        let so = if tab.chia_doi { 2 } else { 1 };
        tab.ngan[..so].iter().find(|n| vi_tri_ao::la_goc_thiet_bi(n.duong_dan()) && !n.dang_tai() && n.loi().is_some()).map(|n| n.duong_dan().to_path_buf())
    };
    let Some(d) = trong else { return };
    if DANG_THAM.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let co = liet_ke(&d, SapXep::default()).is_ok();
        DANG_THAM.store(false, Ordering::SeqCst);
        if co {
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(bo) = bo_hien_tai() {
                    bo.tai_lai_noi(|x| x == d);
                }
            });
        }
    });
}

/// The devices connected now, for This PC, the navigation pane and the folder tree.
/// Các thiết bị đang nối, cho Máy này, ngăn điều hướng và cây thư mục.
pub fn loi_tat() -> Vec<LoiTat> {
    khoa_ds(|ds| ds.iter().map(|t| LoiTat { ten: t.ten.clone(), duong_dan: t.duong(), bieu_tuong: BieuTuongLoiTat::ThietBi, nhom: NhomLoiTat::ODia }).collect())
}

// ----- Reading -----
// ----- Đọc -----

/// Copy of an id list as bytes, which can cross threads.
/// Bản chép của danh sách định danh thành byte, chuyển qua luồng khác được.
fn pidl_cua(it: &IShellItem) -> Option<Vec<u8>> {
    // SAFETY: the id list belongs to us and is freed after copying its ILGetSize bytes.
    // SAFETY: danh sách định danh thuộc về ta, thả sau khi chép đủ ILGetSize byte.
    unsafe {
        let p = SHGetIDListFromObject(it).ok()?;
        let v = byte_pidl(p);
        CoTaskMemFree(Some(p as *const _));
        Some(v)
    }
}

/// SAFETY: `p` is a valid id list. / SAFETY: `p` là danh sách định danh hợp lệ.
unsafe fn byte_pidl(p: *const ITEMIDLIST) -> Vec<u8> {
    std::slice::from_raw_parts(p as *const u8, ILGetSize(Some(p)) as usize).to_vec()
}

fn tu_pidl(v: &[u8]) -> Option<IShellItem> {
    // SAFETY: `v` was made by `byte_pidl`: a complete id list with its terminator.
    // SAFETY: `v` do `byte_pidl` tạo: danh sách định danh đủ, có phần kết thúc.
    unsafe { SHCreateItemFromIDList(v.as_ptr() as *const ITEMIDLIST).ok() }
}

fn thuoc_tinh(it: &IShellItem) -> u32 {
    let hoi = SFGAO_FLAGS(SFGAO_FOLDER.0 | SFGAO_STREAM.0 | SFGAO_HIDDEN.0 | SFGAO_FILESYSTEM.0);
    // SAFETY: plain COM call. / SAFETY: lời gọi COM thường.
    unsafe { it.GetAttributes(hoi) }.map(|t| t.0).unwrap_or(0)
}

/// Children of a shell folder. / Các con của một thư mục shell.
fn con_cua(goc: &IShellItem) -> windows::core::Result<Vec<IShellItem>> {
    let mut ra = Vec::new();
    // SAFETY: COM objects are owned by windows-rs and released on drop.
    // SAFETY: đối tượng COM do windows-rs giữ và tự thả.
    unsafe {
        let ds = goc.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems)?;
        loop {
            let mut mot = [None];
            let mut so = 0u32;
            ds.Next(&mut mot, Some(&mut so))?;
            let Some(it) = mot[0].take().filter(|_| so > 0) else { break };
            ra.push(it);
        }
    }
    Ok(ra)
}

fn chuoi_tt(it: &IShellItem2, k: &PROPERTYKEY) -> Option<String> {
    // SAFETY: the returned string is ours, freed after copying.
    // SAFETY: chuỗi trả về là của ta, thả sau khi chép.
    unsafe {
        let p = it.GetString(k).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.filter(|s| !s.is_empty())
    }
}

/// Real name of an item. The display name loses its extension when Windows hides extensions.
/// Tên thật của một mục. Tên hiển thị bị mất đuôi khi Windows đặt ẩn đuôi tệp.
fn ten_muc(it: &IShellItem, la_thu_muc: bool) -> String {
    use windows::core::Interface;
    let it2 = it.cast::<IShellItem2>().ok();
    if let Some(t) = it2.as_ref().and_then(|i| chuoi_tt(i, &TT_TEN_TEP)) {
        return ten_tren_thiet_bi(&t);
    }
    // SAFETY: plain COM call. / SAFETY: lời gọi COM thường.
    let mut ten = unsafe { ten_cua(it, SIGDN_NORMALDISPLAY) }.unwrap_or_default();
    if !la_thu_muc {
        if let Some(d) = it2.as_ref().and_then(|i| chuoi_tt(i, &TT_LOAI)).filter(|d| d.starts_with('.')) {
            if !ten.to_lowercase().ends_with(&d.to_lowercase()) {
                ten.push_str(&d);
            }
        }
    }
    ten_tren_thiet_bi(&ten)
}

fn la_thu_muc(tt: u32) -> bool {
    tt & SFGAO_FOLDER.0 != 0 && tt & SFGAO_STREAM.0 == 0
}

fn muc_tu(it: &IShellItem) -> MucTep {
    use windows::core::Interface;
    let tt = thuoc_tinh(it);
    let tm = la_thu_muc(tt);
    let ten = ten_muc(it, tm);
    let it2 = it.cast::<IShellItem2>().ok();
    // SAFETY: plain COM calls. / SAFETY: lời gọi COM thường.
    let (co, ngay) = unsafe {
        (
            it2.as_ref().filter(|_| !tm).and_then(|i| i.GetUInt64(&TT_CO).ok()).unwrap_or(0),
            it2.as_ref().and_then(|i| i.GetFileTime(&TT_NGAY_SUA).ok()).and_then(|f| giay_unix(((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64)),
        )
    };
    MucTep::moi(ten, tm, tt & SFGAO_HIDDEN.0 != 0, co, ngay)
}

/// FILETIME → Unix seconds; 0 and dates before 1970 mean "unknown".
/// FILETIME → giây Unix; 0 và ngày trước 1970 là "không rõ".
fn giay_unix(ft: u64) -> Option<i64> {
    let s = (ft / 10_000_000) as i64 - 11_644_473_600;
    (s > 0).then_some(s)
}

fn loi_khong_noi(ten: &str) -> String {
    loi::trf!("“{ten}” isn't connected any more. Plug it in again, then press F5.", "«{ten}» không còn kết nối. Cắm lại rồi bấm F5.")
}

/// Lists the children of `it` at `duong`, remembering where each one is.
/// Liệt kê các con của `it` ở `duong`, nhớ luôn chỗ của từng mục.
fn doc_con(it: &IShellItem, duong: &Path) -> windows::core::Result<Vec<(MucTep, IShellItem)>> {
    let ds: Vec<(MucTep, IShellItem)> = con_cua(it)?.into_iter().map(|c| (muc_tu(&c), c)).collect();
    khoa_nho(|n| {
        if n.len() + ds.len() > TOI_DA_NHO {
            n.clear();
        }
        for (m, c) in &ds {
            if let Some(p) = pidl_cua(c) {
                n.insert(khoa(&duong.join(&m.ten)), p);
            }
        }
    });
    Ok(ds)
}

/// The shell item at `duong`: remembered, otherwise found again name by name (COM thread).
/// Mục shell ở `duong`: đã nhớ sẵn, không thì dò lại từng tên (luồng COM).
fn muc_o(duong: &Path) -> Result<IShellItem, String> {
    let manh = manh_thiet_bi(duong).ok_or_else(|| loi::trf!("“{}” isn't on a device.", "«{}» không nằm trên thiết bị.", duong.display()))?;
    if let Some(it) = khoa_nho(|n| n.get(&khoa(duong)).cloned()).and_then(|p| tu_pidl(&p)) {
        return Ok(it);
    }
    let tim = || khoa_ds(|ds| ds.iter().find(|t| t.ten.to_lowercase() == manh[0].to_lowercase()).cloned());
    let tb = tim().or_else(|| {
        dat_ds(quet());
        tim()
    });
    let tb = tb.ok_or_else(|| loi_khong_noi(&manh[0]))?;
    let mut it = tu_pidl(&tb.pidl).ok_or_else(|| loi_khong_noi(&manh[0]))?;
    let mut d = tb.duong();
    for ten in &manh[1..] {
        let con = doc_con(&it, &d).map_err(|_| loi_khong_noi(&manh[0]))?;
        let (m, c) = con
            .into_iter()
            .find(|(m, _)| m.ten.to_lowercase() == ten.to_lowercase())
            .ok_or_else(|| loi::trf!("“{ten}” isn't on “{}” any more.", "Không còn «{ten}» trên «{}».", manh[0]))?;
        d.push(&m.ten);
        it = c;
    }
    Ok(it)
}

/// Contents of a folder on a device (called on a background thread).
/// Nội dung một thư mục trên thiết bị (gọi ở luồng nền).
pub fn liet_ke(duong: &Path, sap_xep: SapXep) -> Result<Vec<MucTep>, LoiLietKe> {
    let d = duong.to_path_buf();
    let goc = vi_tri_ao::la_goc_thiet_bi(duong);
    let ten = manh_thiet_bi(duong).and_then(|m| m.into_iter().next()).unwrap_or_default();
    let kq = tren_sta(CHO_DOC, move || {
        let it = muc_o(&d)?;
        match doc_con(&it, &d) {
            Ok(ds) => Ok(ds.into_iter().map(|(m, _)| m).collect::<Vec<_>>()),
            Err(_) => {
                // Remembered from before the phone was unplugged, perhaps: look for it once more.
                // Có thể là mục nhớ từ trước khi rút điện thoại: dò lại một lần.
                quen(&d);
                let it = muc_o(&d)?;
                doc_con(&it, &d).map(|ds| ds.into_iter().map(|(m, _)| m).collect()).map_err(|_| loi_khong_noi(&manh_thiet_bi(&d).unwrap_or_default().swap_remove(0)))
            }
        }
    });
    let mut ds = match kq {
        Some(Ok(ds)) => ds,
        Some(Err(e)) => return Err(LoiLietKe::Khac(e)),
        None => return Err(LoiLietKe::Khac(loi::trf!("“{ten}” didn't answer in time.", "«{ten}» không trả lời kịp."))),
    };
    if goc && ds.is_empty() {
        return Err(LoiLietKe::Khac(loi::trf!(
            "“{ten}” isn't sharing its files yet. Unlock it and choose “File transfer” in its USB notification (on iPhone: Trust).",
            "«{ten}» chưa cho xem tệp. Mở khoá máy rồi chọn «Truyền tệp» ở thông báo USB (iPhone: chọn Tin cậy)."
        )));
    }
    loi::sap_xep(&mut ds, sap_xep);
    Ok(ds)
}

/// Subfolders (visible ones) of a device folder: folder tree, address bar panels.
/// Thư mục con (đang hiện được) của một thư mục trên thiết bị: cây thư mục, bảng của ô địa chỉ.
pub fn thu_muc_con(duong: &Path, hien_an: bool) -> Vec<(String, PathBuf)> {
    liet_ke(duong, SapXep::default())
        .unwrap_or_default()
        .into_iter()
        .filter(|m| m.la_thu_muc && (hien_an || !m.an))
        .map(|m| {
            let d = duong.join(&m.ten);
            (m.ten, d)
        })
        .collect()
}

/// Id list of the device (or remembered item) at `duong`, for its Windows icon.
/// Danh sách định danh của thiết bị (hay mục đã nhớ) ở `duong`, để lấy biểu tượng Windows của nó.
pub fn pidl(duong: &Path) -> Option<Vec<u8>> {
    let k = khoa(duong);
    khoa_ds(|ds| ds.iter().find(|t| khoa(&t.duong()) == k).map(|t| t.pidl.clone())).or_else(|| khoa_nho(|n| n.get(&k).cloned()))
}

// ----- Clipboard and drag data -----
// ----- Dữ liệu bảng tạm và kéo thả -----

/// Shell data object for items of a device, or of a device and the disk (UI thread).
/// Đối tượng dữ liệu của shell cho các mục trên thiết bị, có thể lẫn mục trên đĩa (luồng giao diện).
pub fn du_lieu(cac: &[PathBuf]) -> Result<IDataObject, String> {
    let pidl: Vec<Vec<u8>> = cac
        .iter()
        .map(|d| muc_shell(d).and_then(|it| pidl_cua(&it).ok_or_else(|| loi::trf!("Windows doesn't recognize “{}”", "Windows không nhận ra «{}»", d.display()))))
        .collect::<Result<_, _>>()?;
    let con: Vec<*const ITEMIDLIST> = pidl.iter().map(|p| p.as_ptr() as *const ITEMIDLIST).collect();
    // SAFETY: absolute id lists alive during the call; the array keeps its own copies.
    // SAFETY: danh sách định danh tuyệt đối còn sống trong lời gọi; mảng giữ bản chép riêng.
    unsafe { SHCreateShellItemArrayFromIDLists(&con).and_then(|m: IShellItemArray| m.BindToHandler::<_, IDataObject>(None, &BHID_DataObject)) }
        .map_err(|e| loi::trf!("Couldn't prepare these items ({}).", "Không chuẩn bị được các mục này ({}).", e.message()))
}

/// Paths of the device items in a "Shell IDList Array" block (copied or dragged from File Explorer
/// or from this app). Empty when one of them is not on a device.
/// Đường dẫn của các mục trên thiết bị trong khối "Shell IDList Array" (chép hay kéo từ File Explorer
/// hoặc từ chính ứng dụng). Rỗng khi có mục không nằm trên thiết bị.
pub fn tu_khoi_dinh_danh(khoi: &[u8]) -> Vec<PathBuf> {
    let so_o = |i: usize| khoi.get(i * 4..i * 4 + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let Some(so) = so_o(0).filter(|n| *n > 0 && *n < 100_000) else { return Vec::new() };
    let Some(cha) = so_o(1).and_then(|v| pidl_trong(khoi, v)) else { return Vec::new() };
    let mut ra = Vec::with_capacity(so);
    for i in 0..so {
        let Some(con) = so_o(i + 2).and_then(|v| pidl_trong(khoi, v)) else { return Vec::new() };
        // SAFETY: both lists were checked to end inside the block; the combined one is freed.
        // SAFETY: đã kiểm cả hai danh sách kết thúc trong khối; danh sách ghép được thả.
        let it = unsafe {
            let p = ILCombine(Some(cha.as_ptr() as *const _), Some(con.as_ptr() as *const _));
            if p.is_null() {
                return Vec::new();
            }
            let it = SHCreateItemFromIDList::<IShellItem>(p).ok();
            ILFree(Some(p));
            it
        };
        match it.and_then(|it| duong_cua(&it)) {
            Some(d) => ra.push(d),
            None => return Vec::new(),
        }
    }
    ra
}

/// The id list starting at `tu`, if it ends inside the block (data from another program).
/// Danh sách định danh bắt đầu ở `tu`, nếu nó kết thúc trong khối (dữ liệu của chương trình khác).
fn pidl_trong(khoi: &[u8], tu: usize) -> Option<&[u8]> {
    let mut i = tu;
    loop {
        let cb = u16::from_le_bytes([*khoi.get(i)?, *khoi.get(i + 1)?]) as usize;
        if cb == 0 {
            return khoi.get(tu..i + 2);
        }
        if cb < 2 {
            return None;
        }
        i += cb;
    }
}

/// Virtual path of a shell item, by climbing to its device. `None`: not on a device.
/// Đường dẫn ảo của một mục shell, bằng cách leo lên tới thiết bị. `None`: không ở trên thiết bị.
fn duong_cua(it: &IShellItem) -> Option<PathBuf> {
    // SAFETY: plain COM calls. / SAFETY: lời gọi COM thường.
    let phan_tich = |i: &IShellItem| unsafe { ten_cua(i, SIGDN_DESKTOPABSOLUTEPARSING) }.unwrap_or_default();
    let dau = phan_tich(it);
    let trong_may = dau.get(..vi_tri_ao::MAY_NAY.len()).is_some_and(|d| d.eq_ignore_ascii_case(vi_tri_ao::MAY_NAY));
    if !trong_may || !dau.contains(r"\\?\") {
        return None;
    }
    let mut chuoi = vec![it.clone()];
    let goc = loop {
        let cuoi = chuoi.last()?;
        // SAFETY: as above. / SAFETY: như trên.
        let cha = unsafe { cuoi.GetParent() }.ok()?;
        if phan_tich(&cha).eq_ignore_ascii_case(vi_tri_ao::MAY_NAY) {
            break chuoi.pop()?;
        }
        if chuoi.len() > 64 {
            return None;
        }
        chuoi.push(cha);
    };
    let ma = phan_tich(&goc).to_lowercase();
    let tim = || khoa_ds(|ds| ds.iter().find(|t| t.phan_tich.to_lowercase() == ma).map(|t| t.duong()));
    let mut d = tim().or_else(|| {
        dat_ds(quet());
        tim()
    })?;
    for c in chuoi.iter().rev() {
        d.push(ten_muc(c, la_thu_muc(thuoc_tinh(c))));
        if let Some(p) = pidl_cua(c) {
            khoa_nho(|n| n.insert(khoa(&d), p));
        }
    }
    Some(d)
}

// ----- File operations -----
// ----- Thao tác tệp -----

/// Shell item of a path, on a device or on the disk. / Mục shell của một đường dẫn, trên thiết bị hay trên đĩa.
fn muc_shell(d: &Path) -> Result<IShellItem, String> {
    if la(d) {
        return muc_o(d);
    }
    // SAFETY: plain COM call. / SAFETY: lời gọi COM thường.
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(d.as_os_str()), None) }.map_err(|e| format!("{}: {}", ten(d), e.message()))
}

fn ten(d: &Path) -> String {
    d.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_else(|| d.to_string_lossy().into_owned())
}

/// "«a.jpg»" or "3 items". / "«a.jpg»" hoặc "3 mục".
fn goi(cac: &[PathBuf]) -> String {
    match cac {
        [d] => loi::trf!("“{}”", "«{}»", ten(d)),
        ds => crate::xem_gd::n_muc(ds.len(), &ds.len().to_string()),
    }
}

/// An item Windows failed to copy or move, as told by the operation itself.
/// Một mục Windows không chép hay chuyển được, do chính thao tác báo.
struct MucHong {
    nguon: IShellItem,
    dich: IShellItem,
    ten: String,
    chuyen: bool,
    ma: HRESULT,
}

/// What the operation reports, item by item. / Điều thao tác báo về, từng mục một.
#[windows_core::implement(IFileOperationProgressSink)]
struct Nghe(Rc<RefCell<Vec<MucHong>>>);

impl Nghe {
    fn ghi(&self, nguon: Option<&IShellItem>, dich: Option<&IShellItem>, ten: &PCWSTR, chuyen: bool, ma: HRESULT) {
        let (Some(nguon), Some(dich)) = (nguon, dich.filter(|_| ma.is_err())) else { return };
        // SAFETY: the name is NULL or a string of the caller, alive during the call.
        // SAFETY: tên là NULL hoặc chuỗi của bên gọi, còn sống trong lời gọi.
        let ten = if ten.is_null() { String::new() } else { unsafe { ten.to_string() }.unwrap_or_default() };
        let ten = if ten.is_empty() { ten_muc(nguon, la_thu_muc(thuoc_tinh(nguon))) } else { ten_tren_thiet_bi(&ten) };
        self.0.borrow_mut().push(MucHong { nguon: nguon.clone(), dich: dich.clone(), ten, chuyen, ma });
    }
}

#[allow(non_snake_case)]
impl IFileOperationProgressSink_Impl for Nghe_Impl {
    fn StartOperations(&self) -> WinKq<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> WinKq<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> WinKq<()> {
        Ok(())
    }
    fn PostRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> WinKq<()> {
        Ok(())
    }
    fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> WinKq<()> {
        Ok(())
    }
    fn PostMoveItem(&self, _: u32, it: Ref<IShellItem>, dich: Ref<IShellItem>, ten: &PCWSTR, ma: HRESULT, _: Ref<IShellItem>) -> WinKq<()> {
        self.ghi(it.as_ref(), dich.as_ref(), ten, true, ma);
        Ok(())
    }
    fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> WinKq<()> {
        Ok(())
    }
    fn PostCopyItem(&self, _: u32, it: Ref<IShellItem>, dich: Ref<IShellItem>, ten: &PCWSTR, ma: HRESULT, _: Ref<IShellItem>) -> WinKq<()> {
        self.ghi(it.as_ref(), dich.as_ref(), ten, false, ma);
        Ok(())
    }
    fn PreDeleteItem(&self, _: u32, _: Ref<IShellItem>) -> WinKq<()> {
        Ok(())
    }
    fn PostDeleteItem(&self, _: u32, _: Ref<IShellItem>, _: HRESULT, _: Ref<IShellItem>) -> WinKq<()> {
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> WinKq<()> {
        Ok(())
    }
    fn PostNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, _: HRESULT, _: Ref<IShellItem>) -> WinKq<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> WinKq<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> WinKq<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> WinKq<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> WinKq<()> {
        Ok(())
    }
}

/// Windows can create a folder on a device, then say "not found" and skip everything inside it.
/// When the folder is there, its contents are copied in a second operation, level by level.
/// Windows có thể tạo xong thư mục trên thiết bị rồi lại báo "không tìm thấy" và bỏ qua mọi thứ bên
/// trong. Khi thư mục đã có đó, nội dung của nó được chép bằng thao tác thứ hai, từng tầng một.
fn lam_not(hwnd: isize, co: FILEOPERATION_FLAGS, h: &MucHong) -> KetQua {
    let loi = || KetQua::Loi(format!("{}: {}", h.ten, h.ma.message()));
    let thu_muc_nguon = la_thu_muc(thuoc_tinh(&h.nguon));
    let tren_may = thuoc_tinh(&h.dich) & SFGAO_FILESYSTEM.0 != 0;
    if h.ma != ERROR_FILE_NOT_FOUND.to_hresult() || !thu_muc_nguon || tren_may {
        return loi();
    }
    let vao = con_cua(&h.dich).unwrap_or_default().into_iter().find(|c| la_thu_muc(thuoc_tinh(c)) && ten_muc(c, true) == h.ten);
    let Some(vao) = vao else { return loi() };
    let nguon = &h.nguon;
    // SAFETY: plain COM call. / SAFETY: lời gọi COM thường.
    let o_may = unsafe { ten_cua(nguon, SIGDN_FILESYSPATH) }.map(PathBuf::from);
    let con = match &o_may {
        // read_dir also gives hidden items. / read_dir cho cả mục ẩn.
        Some(d) => std::fs::read_dir(d).and_then(|r| r.collect::<Result<Vec<_>, _>>()).map_err(|e| e.to_string()).and_then(|r| r.iter().map(|m| muc_shell(&m.path())).collect()),
        None => con_cua(nguon).map_err(|e| e.message()),
    };
    let con: Vec<IShellItem> = match con {
        Ok(c) => c,
        Err(e) => return KetQua::Loi(format!("{}: {e}", h.ten)),
    };
    if !con.is_empty() {
        let kq = thuc_hien(hwnd, co, |viec| {
            for c in &con {
                // SAFETY: valid items. / SAFETY: các mục hợp lệ.
                unsafe { if h.chuyen { viec.MoveItem(c, &vao, PCWSTR::null(), None) } else { viec.CopyItem(c, &vao, PCWSTR::null(), None) } }.map_err(|e| e.message())?;
            }
            Ok(())
        });
        if !matches!(kq, KetQua::Xong) {
            return kq;
        }
    }
    if let Some(d) = o_may.filter(|_| h.chuyen) {
        // Only an empty folder can go this way. / Cách này chỉ xoá được thư mục đã rỗng.
        if let Err(e) = std::fs::remove_dir(&d) {
            return KetQua::Loi(format!("{}: {e}", h.ten));
        }
    }
    KetQua::Xong
}

/// Prepares and performs one `IFileOperation` on the current COM thread.
/// Chuẩn bị rồi thực hiện một `IFileOperation` trên luồng COM hiện tại.
fn thuc_hien(hwnd: isize, co: FILEOPERATION_FLAGS, chuan_bi: impl FnOnce(&IFileOperation) -> Result<(), String>) -> KetQua {
    let e = |e: windows::core::Error| e.message().trim_end_matches(['.', '\r', '\n', ' ']).to_string();
    // SAFETY: COM is initialized; every item outlives PerformOperations (the operation holds them).
    // SAFETY: COM đã khởi tạo; mọi mục sống tới hết PerformOperations (thao tác giữ chúng).
    unsafe {
        let viec: IFileOperation = match CoCreateInstance(&FileOperation, None, CLSCTX_ALL) {
            Ok(v) => v,
            Err(x) => return KetQua::Loi(e(x)),
        };
        let _ = viec.SetOperationFlags(FOF_NOCONFIRMMKDIR | co);
        if hwnd != 0 {
            let _ = viec.SetOwnerWindow(windows::Win32::Foundation::HWND(hwnd as _));
        }
        let hong = Rc::new(RefCell::new(Vec::new()));
        let nghe: IFileOperationProgressSink = Nghe(hong.clone()).into();
        let _ = viec.Advise(&nghe);
        if let Err(x) = chuan_bi(&viec) {
            return KetQua::Loi(x);
        }
        let kq = viec.PerformOperations();
        let hong = hong.take();
        // Items refused by the user or by Windows end here; the falsely refused ones are finished.
        // Mục bị người dùng hay Windows từ chối thì dừng ở đây; mục bị báo nhầm thì làm nốt.
        if kq.is_ok() && !hong.is_empty() {
            if hong.iter().any(|h| h.ma == ERROR_CANCELLED.to_hresult() || h.ma == COPYENGINE_E_USER_CANCELLED) {
                return KetQua::Dung;
            }
            for h in &hong {
                match lam_not(hwnd, co, h) {
                    KetQua::Xong => {}
                    khac => return khac,
                }
            }
            return KetQua::Xong;
        }
        if viec.GetAnyOperationsAborted().is_ok_and(|b| b.as_bool()) {
            return KetQua::Dung;
        }
        match kq {
            Ok(()) => KetQua::Xong,
            Err(x) => KetQua::Loi(e(x)),
        }
    }
}

// Delete, rename and new folder go straight to the device (Windows Portable Devices API): the shell
// was seen reporting errors for work that was done, while the device answers for each item.
// Xoá, đổi tên, thư mục mới gọi thẳng thiết bị (API Windows Portable Devices): shell từng
// báo lỗi cho việc đã làm xong, còn thiết bị thì trả lời rõ cho từng mục.

type KqChu<T> = Result<T, String>;

fn chu_loi(e: windows::core::Error) -> String {
    e.message().trim_end_matches(['.', '\r', '\n', ' ']).to_string()
}

fn ma_sang_kq(ma: HRESULT) -> KqChu<()> {
    ma.ok().map_err(chu_loi)
}

/// The device holding `duong`, opened (COM thread). / Thiết bị chứa `duong`, đã mở (luồng COM).
fn mo_wpd(duong: &Path) -> KqChu<IPortableDeviceContent> {
    let may = manh_thiet_bi(duong).and_then(|m| m.first().cloned()).unwrap_or_default();
    let phan_tich = khoa_ds(|ds| ds.iter().find(|t| t.ten.to_lowercase() == may.to_lowercase()).map(|t| t.phan_tich.clone())).ok_or_else(|| loi_khong_noi(&may))?;
    let id = phan_tich.find(r"\\?\").map(|i| &phan_tich[i..]).ok_or_else(|| loi_khong_noi(&may))?;
    // SAFETY: plain COM calls; strings live during the calls. / SAFETY: lời gọi COM thường; chuỗi sống trong lời gọi.
    unsafe {
        let ta = gia_tri()?;
        ta.SetStringValue(&WPD_CLIENT_NAME, &HSTRING::from("QuanLyTep")).map_err(chu_loi)?;
        let tb: IPortableDevice = CoCreateInstance(&PortableDeviceFTM, None, CLSCTX_ALL).map_err(chu_loi)?;
        tb.Open(&HSTRING::from(id), &ta).map_err(chu_loi)?;
        tb.Content().map_err(chu_loi)
    }
}

fn gia_tri() -> KqChu<IPortableDeviceValues> {
    // SAFETY: plain COM call. / SAFETY: lời gọi COM thường.
    unsafe { CoCreateInstance(&PortableDeviceValues, None, CLSCTX_ALL) }.map_err(chu_loi)
}

/// Id of an item on its device. / Định danh của một mục trên thiết bị.
fn ma_wpd(d: &Path) -> KqChu<String> {
    use windows::core::Interface;
    let it = muc_o(d)?.cast::<IShellItem2>().map_err(chu_loi)?;
    chuoi_tt(&it, &WPD_OBJECT_ID).ok_or_else(|| loi::trf!("“{}” can't be changed.", "Không thay đổi «{}» được.", ten(d)))
}

/// Renames, then says what the device answered. / Đổi tên, rồi trả đúng câu trả lời của thiết bị.
fn dat_ten(d: &Path, moi: &str) -> KqChu<()> {
    let ma = ma_wpd(d)?;
    let nd = mo_wpd(d)?;
    let gt = gia_tri()?;
    // SAFETY: plain COM calls. / SAFETY: lời gọi COM thường.
    unsafe {
        gt.SetStringValue(&WPD_OBJECT_ORIGINAL_FILE_NAME, &HSTRING::from(moi)).map_err(chu_loi)?;
        let (ma, tt) = (HSTRING::from(ma), nd.Properties().map_err(chu_loi)?);
        let kq = tt.SetValues(&ma, &gt).map_err(chu_loi)?;
        if let Ok(tra_loi) = kq.GetErrorValue(&WPD_OBJECT_ORIGINAL_FILE_NAME) {
            return ma_sang_kq(tra_loi);
        }
        // No answer about the name (seen on USB drives): only the name itself can tell.
        // Không có câu trả lời về tên (đã gặp ở ổ USB): chỉ còn cách đọc lại chính tên đó.
        let nay = tt.GetValues(&ma, None).and_then(|g| g.GetStringValue(&WPD_OBJECT_ORIGINAL_FILE_NAME)).ok().map(|p| {
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as *const _));
            s
        });
        if nay.as_deref() == Some(moi) { Ok(()) } else { Err(tr("the device doesn't allow renaming here", "thiết bị không cho đổi tên ở đây").to_string()) }
    }
}

/// Deletes one item with everything inside. / Xoá một mục cùng mọi thứ bên trong.
fn xoa_mot(d: &Path) -> KqChu<()> {
    let ma = ma_wpd(d)?;
    let nd = mo_wpd(d)?;
    // SAFETY: plain COM calls; the union is read only when its tag says "error code".
    // SAFETY: lời gọi COM thường; chỉ đọc hợp khi thẻ của nó ghi "mã lỗi".
    unsafe {
        let ds: IPortableDevicePropVariantCollection = CoCreateInstance(&PortableDevicePropVariantCollection, None, CLSCTX_ALL).map_err(chu_loi)?;
        ds.Add(&PROPVARIANT::from(ma.as_str())).map_err(chu_loi)?;
        let mut kq: Option<IPortableDevicePropVariantCollection> = None;
        nd.Delete(PORTABLE_DEVICE_DELETE_WITH_RECURSION.0 as u32, &ds, &mut kq).map_err(chu_loi)?;
        // "Partly done" is a success code: the answer for the item is in the list.
        // "Xong một phần" là mã thành công: câu trả lời cho mục nằm trong danh sách.
        let mut pv = PROPVARIANT::default();
        if kq.is_some_and(|k| k.GetAt(0, &mut pv).is_ok()) && pv.vt() == VT_ERROR {
            ma_sang_kq(HRESULT(pv.Anonymous.Anonymous.Anonymous.scode))?;
        }
        Ok(())
    }
}

fn tao_moi(cha: &Path, ten_moi: &str) -> KqChu<()> {
    let ma = ma_wpd(cha)?;
    let nd = mo_wpd(cha)?;
    let gt = gia_tri()?;
    let ten_moi = HSTRING::from(ten_moi);
    // SAFETY: plain COM calls; the new id is ours, freed at once.
    // SAFETY: lời gọi COM thường; định danh mới là của ta, thả ngay.
    unsafe {
        gt.SetStringValue(&WPD_OBJECT_PARENT_ID, &HSTRING::from(ma)).map_err(chu_loi)?;
        gt.SetStringValue(&WPD_OBJECT_NAME, &ten_moi).map_err(chu_loi)?;
        gt.SetStringValue(&WPD_OBJECT_ORIGINAL_FILE_NAME, &ten_moi).map_err(chu_loi)?;
        gt.SetGuidValue(&WPD_OBJECT_CONTENT_TYPE, &WPD_CONTENT_TYPE_FOLDER).map_err(chu_loi)?;
        let mut id = PWSTR::null();
        nd.CreateObjectWithPropertiesOnly(&gt, &mut id).map_err(chu_loi)?;
        CoTaskMemFree(Some(id.0 as *const _));
    }
    Ok(())
}

fn sang_ket_qua(kq: KqChu<()>) -> KetQua {
    kq.map_or_else(KetQua::Loi, |()| KetQua::Xong)
}

/// Runs an operation on its own COM thread, then `xong` on the UI thread.
/// Chạy một thao tác trên luồng COM riêng, xong thì gọi `xong` ở luồng giao diện.
fn lam_nen(bo: &BoDieuKhien, co: FILEOPERATION_FLAGS, chuan_bi: impl FnOnce(&IFileOperation) -> Result<(), String> + Send + 'static, xong: Xong) {
    chay_com(bo, move |hwnd, them| thuc_hien(hwnd, co | them, chuan_bi), xong);
}

/// `viec` receives the owner window and the extra flags of automated runs.
/// `viec` nhận cửa sổ chủ và các cờ thêm của chế độ tự chạy.
fn chay_com(bo: &BoDieuKhien, viec: impl FnOnce(isize, FILEOPERATION_FLAGS) -> KetQua + Send + 'static, xong: Xong) {
    // Automated runs have nobody to answer Windows' questions.
    // Chế độ tự chạy không có ai trả lời câu hỏi của Windows.
    let tu_dong = !bo.cho_mo_tep;
    let hwnd = if tu_dong { 0 } else { bo.ui().and_then(|ui| crate::che_do::hwnd(&ui)).unwrap_or(0) };
    let co = if tu_dong { FOF_SILENT | FOF_NOCONFIRMATION | FOF_NOERRORUI } else { FILEOPERATION_FLAGS(0) };
    let ma = SO_VIEC.with(|s| {
        s.set(s.get() + 1);
        s.get()
    });
    CHO_XONG.with(|c| c.borrow_mut().insert(ma, xong));
    // Closing the app waits for the transfer (Windows' own progress window stays until it is done).
    // Đóng ứng dụng thì chờ truyền xong (cửa sổ tiến độ của Windows vẫn ở đó tới lúc xong).
    let giu = crate::quy_tac_gd::GiuGhi::moi();
    std::thread::spawn(move || {
        let _giu = giu;
        let kq = tren_sta(CHO_LAM, move || viec(hwnd, co)).unwrap_or_else(|| KetQua::Loi(tr("the operation stopped", "thao tác bị dừng").to_string()));
        let _ = slint::invoke_from_event_loop(move || {
            let (Some(bo), Some(xong)) = (bo_hien_tai(), CHO_XONG.with(|c| c.borrow_mut().remove(&ma))) else { return };
            if !bo.cho_mo_tep {
                println!("[thiet_bi] xong={}", match &kq {
                    KetQua::Xong => "co",
                    KetQua::Dung => "dung",
                    KetQua::Loi(e) => e.as_str(),
                });
            }
            xong(&bo, kq);
        });
    });
}

/// The device itself and its storages cannot be moved, deleted or renamed.
/// Chính thiết bị và các bộ nhớ của nó không chuyển, xoá, đổi tên được.
fn cham_goc(bo: &BoDieuKhien, cac: &[PathBuf]) -> bool {
    let co = cac.iter().any(|d| manh_thiet_bi(d).is_some_and(|m| m.len() <= 2));
    if co {
        bo.bao(tr("A device or its storage can't be moved, deleted or renamed here.", "Không chuyển, xoá hay đổi tên chính thiết bị hoặc bộ nhớ của nó ở đây được."));
    }
    co
}

/// Commands that need real files (ZIP, rules, the Agent pane…) stop here with the reason.
/// Các lệnh cần tệp thật (ZIP, quy tắc, khung Agent…) dừng ở đây kèm lý do.
pub fn tu_choi(bo: &BoDieuKhien, cac: &[PathBuf]) -> bool {
    let co = co_thiet_bi(cac);
    if co {
        bo.bao(tr("This doesn't work on files still on the device: copy them to this PC first.", "Lệnh này không dùng được với tệp còn nằm trên thiết bị: hãy chép về máy trước."));
    }
    co
}

/// Copies or moves between the PC and a device, or inside a device. `sau_them` runs on success.
/// Chép hoặc chuyển giữa máy tính và thiết bị, hoặc trong thiết bị. `sau_them` chạy khi thành công.
pub fn chep_chuyen(bo: &BoDieuKhien, cac: &[PathBuf], dich: &Path, ma_dich: u64, chuyen: bool, sau_them: Option<Box<dyn FnOnce()>>) {
    if la(dich) && !chua_duoc(dich) {
        return bo.bao(tr("Open a storage of the device first, then paste there.", "Hãy mở một bộ nhớ của thiết bị trước, rồi dán vào đó."));
    }
    if chuyen && cham_goc(bo, cac) {
        return;
    }
    let tai_cho = cac.iter().any(|d| d.parent().is_some_and(|p| khoa(p) == khoa(dich)));
    if chuyen && tai_cho {
        return bo.bao(tr("The items are already in this folder.", "Các mục đã nằm sẵn trong thư mục này."));
    }
    let k_dich = format!("{}\\", khoa(dich));
    if cac.iter().any(|d| k_dich.starts_with(&format!("{}\\", khoa(d)))) {
        return bo.bao(tr("A folder can't be copied into itself.", "Không chép một thư mục vào chính nó được."));
    }
    let (goi, noi) = (goi(cac), ten(dich));
    bo.bao(&if chuyen { loi::trf!("Moving {goi} to “{noi}”…", "Đang chuyển {goi} vào «{noi}»…") } else { loi::trf!("Copying {goi} to “{noi}”…", "Đang chép {goi} vào «{noi}»…") });
    let co = if tai_cho { FOF_RENAMEONCOLLISION } else { FILEOPERATION_FLAGS(0) };
    let (cac2, dich2) = (cac.to_vec(), dich.to_path_buf());
    let dau = cac.first().map(|d| ten(d)).filter(|_| !tai_cho);
    let cac_nguon = cac.to_vec();
    lam_nen(
        bo,
        co,
        move |viec| {
            let vao = muc_shell(&dich2)?;
            for d in &cac2 {
                let it = muc_shell(d)?;
                // SAFETY: valid items; no progress sink. / SAFETY: các mục hợp lệ; không gắn bộ nhận tiến độ.
                unsafe { if chuyen { viec.MoveItem(&it, &vao, PCWSTR::null(), None) } else { viec.CopyItem(&it, &vao, PCWSTR::null(), None) } }
                    .map_err(|e| e.message())?;
            }
            Ok(())
        },
        Box::new(move |bo, kq| {
            if chuyen {
                cac_nguon.iter().for_each(|d| quen(d));
            }
            match kq {
                KetQua::Xong => {
                    if let Some(d) = dau {
                        crate::lenh_tep::chon_sau(bo, ma_dich, d);
                    }
                    bo.bao(&if chuyen { loi::trf!("Moved {goi} to “{noi}”.", "Đã chuyển {goi} vào «{noi}».") } else { loi::trf!("Copied {goi} to “{noi}”.", "Đã chép {goi} vào «{noi}».") });
                    if let Some(f) = sau_them {
                        f();
                    }
                }
                KetQua::Dung => bo.bao(tr("Stopped, or some items were skipped.", "Đã dừng, hoặc có mục bị bỏ qua.")),
                KetQua::Loi(e) => bo.bao(&loi::trf!("Couldn't copy: {e}.", "Không chép được: {e}.")),
            }
            bo.tai_lai_cac_ngan();
        }),
    );
}

/// Deletes for good, after asking (a phone has no Recycle Bin). `ke_ben`: item to select afterwards.
/// Xoá hẳn, sau khi hỏi (điện thoại không có Thùng rác). `ke_ben`: mục sẽ chọn sau đó.
pub fn xoa(bo: &BoDieuKhien, cac: Vec<PathBuf>, ma: u64, ke_ben: Option<String>) {
    if cham_goc(bo, &cac) {
        return;
    }
    let goi = goi(&cac);
    let may = manh_thiet_bi(&cac[0]).map(|m| m[0].clone()).unwrap_or_default();
    let cau = loi::trf!(
        "{goi} will be permanently deleted from “{may}”: a device has no Recycle Bin. This can't be undone.",
        "{goi} sẽ bị xoá hẳn khỏi «{may}», vì thiết bị không có Thùng rác. Việc này KHÔNG hoàn tác được."
    );
    let nut = tr("Delete permanently", "Xoá vĩnh viễn");
    crate::quy_tac_gd::hoi_roi_lam(
        bo,
        tr("Delete permanently?", "Xoá vĩnh viễn?"),
        &cau,
        nut,
        Box::new(move |bo| {
            let cac2 = cac.clone();
            chay_com(
                bo,
                move |_, _| sang_ket_qua(cac2.iter().try_for_each(|d| xoa_mot(d).map_err(|e| format!("{}: {e}", ten(d))))),
                Box::new(move |bo, kq| {
                    cac.iter().for_each(|d| quen(d));
                    if let Some(k) = ke_ben {
                        crate::lenh_tep::chon_sau(bo, ma, k);
                    }
                    bao_ket_qua(bo, kq, &loi::trf!("Permanently deleted {goi}.", "Đã xoá vĩnh viễn {goi}."));
                }),
            );
        }),
    );
}

fn bao_ket_qua(bo: &BoDieuKhien, kq: KetQua, xong: &str) {
    match kq {
        KetQua::Xong => bo.bao(xong),
        KetQua::Dung => bo.bao(tr("The device refused, or the operation was stopped.", "Thiết bị từ chối, hoặc thao tác bị dừng.")),
        KetQua::Loi(e) => bo.bao(&loi::trf!("Couldn't do it: {e}.", "Không làm được: {e}.")),
    }
    bo.tai_lai_cac_ngan();
}

pub fn doi_ten(bo: &BoDieuKhien, duong: PathBuf, moi: &str, ma: u64) {
    let moi = moi.trim().to_string();
    if moi.is_empty() || moi == ten(&duong) || cham_goc(bo, std::slice::from_ref(&duong)) {
        return;
    }
    let d = duong.clone();
    let moi2 = moi.clone();
    chay_com(
        bo,
        move |_, _| sang_ket_qua(dat_ten(&d, &moi2)),
        Box::new(move |bo, kq| {
            quen(&duong);
            crate::lenh_tep::chon_sau(bo, ma, moi.clone());
            bao_ket_qua(bo, kq, &loi::trf!("Renamed to “{moi}”.", "Đã đổi tên thành «{moi}»."));
        }),
    );
}

/// New folder with a free name; `sau` receives its path once it exists.
/// Thư mục mới với tên chưa có; `sau` nhận đường dẫn khi đã tạo xong.
pub fn tao_thu_muc(bo: &BoDieuKhien, cha: PathBuf, sau: impl FnOnce(&BoDieuKhien, PathBuf) + 'static) {
    let da_co: Vec<String> = {
        let t = bo.trang_thai.borrow();
        let n = t.ngan_hd();
        (0..n.so_hien()).filter_map(|i| n.muc_hien(i)).map(|m| m.ten.clone()).collect()
    };
    let ten_moi = khong_trung(tr("New folder", "Thư mục mới"), &da_co);
    let (cha2, ten2) = (cha.clone(), ten_moi.clone());
    chay_com(
        bo,
        move |_, _| sang_ket_qua(tao_moi(&cha2, &ten2)),
        Box::new(move |bo, kq| {
            if matches!(kq, KetQua::Xong) {
                sau(bo, cha.join(&ten_moi));
            }
            bao_ket_qua(bo, kq, &loi::trf!("Created “{ten_moi}”.", "Đã tạo «{ten_moi}»."));
        }),
    );
}

/// A fresh folder under [`thu_muc_tam`]. / Một thư mục mới tinh dưới [`thu_muc_tam`].
fn noi_tam() -> Result<PathBuf, String> {
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|t| t.as_nanos()).unwrap_or(0);
    let noi = thu_muc_tam().join(format!("{ms:x}"));
    std::fs::create_dir_all(&noi).map_err(|e| e.to_string())?;
    Ok(noi)
}

fn thu_muc_tam() -> PathBuf {
    std::env::temp_dir().join("QuanLyTep").join("thiet_bi")
}

/// Removes the viewing copies of past weeks. / Dọn các bản sao để xem từ các tuần trước.
fn don_ban_sao() {
    let Ok(doc) = std::fs::read_dir(thu_muc_tam()) else { return };
    for m in doc.flatten() {
        let cu = m.metadata().and_then(|t| t.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t.as_secs() > NGAY_GIU_BAN_SAO * 86_400);
        if cu {
            let _ = std::fs::remove_dir_all(m.path());
        }
    }
}

/// Copies one file into a fresh temporary folder, marked read-only (COM thread).
/// Chép một tệp vào một thư mục tạm mới, đặt chỉ đọc (luồng COM).
fn ban_sao(hwnd: isize, co: FILEOPERATION_FLAGS, d: &Path) -> Result<Option<PathBuf>, String> {
    let noi = noi_tam()?;
    let kq = thuc_hien(hwnd, co | FOF_NOCONFIRMATION, |viec| {
        // SAFETY: valid items. / SAFETY: các mục hợp lệ.
        unsafe { viec.CopyItem(&muc_shell(d)?, &muc_shell(&noi)?, PCWSTR::null(), None) }.map_err(|e| e.message())
    });
    match kq {
        KetQua::Xong => {}
        KetQua::Dung => return Ok(None),
        KetQua::Loi(e) => return Err(e),
    }
    // The name on disk is the one Windows gave it. / Tên trên đĩa là tên Windows đã đặt.
    let tep = std::fs::read_dir(&noi).ok().and_then(|mut r| r.next()).and_then(|m| m.ok()).map(|m| m.path());
    let tep = tep.ok_or_else(|| tr("the device sent nothing", "thiết bị không gửi gì").to_string())?;
    if let Ok(t) = std::fs::metadata(&tep) {
        let mut q = t.permissions();
        q.set_readonly(true);
        let _ = std::fs::set_permissions(&tep, q);
    }
    Ok(Some(tep))
}

/// Opens a file of a device with its usual app, from a read-only copy.
/// Mở một tệp trên thiết bị bằng ứng dụng quen của nó, từ một bản sao chỉ đọc.
pub fn mo_tep(bo: &BoDieuKhien, duong: PathBuf) {
    if !bo.cho_mo_tep {
        return bo.bao(tr("Test mode: the file was not opened.", "Chế độ tự thử: không mở tệp."));
    }
    let hwnd = bo.ui().and_then(|ui| crate::che_do::hwnd(&ui)).unwrap_or(0);
    let goi = goi(std::slice::from_ref(&duong));
    bo.bao(&loi::trf!("Opening a read-only copy of {goi}…", "Đang mở bản sao chỉ đọc của {goi}…"));
    std::thread::spawn(move || {
        don_ban_sao();
        let kq = tren_sta(CHO_LAM, move || ban_sao(hwnd, FILEOPERATION_FLAGS(0), &duong)).unwrap_or(Ok(None));
        let loi_mo = match kq {
            Ok(Some(tep)) => loi::he_thong::mo_bang_ung_dung_mac_dinh(&tep).err(),
            Ok(None) => None,
            Err(e) => Some(loi::trf!("Couldn't open {goi}: {e}.", "Không mở được {goi}: {e}.")),
        };
        if let Some(e) = loi_mo {
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(bo) = bo_hien_tai() {
                    bo.bao(&e);
                }
            });
        }
    });
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn ten_khong_trung() {
        let da = ["Phone".to_string(), "phone (2)".to_string()];
        assert_eq!(khong_trung("PHONE", &da), "PHONE (3)");
        assert_eq!(khong_trung("Tab", &da), "Tab");
    }

    #[test]
    fn ngay_va_o_usb() {
        assert_eq!(giay_unix(0), None);
        assert_eq!(giay_unix((1_700_000_000 + 11_644_473_600) * 10_000_000), Some(1_700_000_000));
        assert!(la_o_usb(r"\\?\SWD#WPDBUSENUM#{18d0f0ad}#0"));
        assert!(!la_o_usb(r"\\?\usb#vid_0fce&pid_020d&ms_comp_mtp#5&1"));
    }

    /// Damaged clipboard data must be refused, never read past its end.
    /// Dữ liệu bảng tạm hỏng phải bị từ chối, không bao giờ đọc quá cuối khối.
    #[test]
    fn khoi_dinh_danh_hong() {
        assert!(tu_khoi_dinh_danh(&[]).is_empty());
        assert!(tu_khoi_dinh_danh(&[1, 0, 0, 0]).is_empty());
        assert!(tu_khoi_dinh_danh(&[1, 0, 0, 0, 12, 0, 0, 0, 200, 0, 0, 0, 0, 0]).is_empty());
        assert!(tu_khoi_dinh_danh(&[0xff; 64]).is_empty());
        assert_eq!(pidl_trong(&[0, 0], 0), Some(&[0u8, 0][..]));
        assert_eq!(pidl_trong(&[4, 0, 9, 9], 0), None);
        assert_eq!(pidl_trong(&[1, 0, 0, 0], 0), None);
    }

    fn xong(kq: KetQua) {
        match kq {
            KetQua::Xong => {}
            KetQua::Dung => panic!("bị dừng"),
            KetQua::Loi(e) => panic!("{e}"),
        }
    }

    /// Whole path with a USB drive opened as a portable device, no phone needed:
    /// `QLT_THU_THIET_BI=1 QLT_O_THU=F: cargo test -p quan-ly-tep thiet_bi_that -- --ignored --nocapture`.
    /// Writes only inside `_qlt_thu_mtp_tam` on that drive, then removes it.
    /// Cả đường đi với một ổ USB mở như thiết bị di động, không cần điện thoại. Chỉ ghi trong
    /// `_qlt_thu_mtp_tam` trên ổ đó, rồi xoá đi.
    #[test]
    #[ignore]
    fn thiet_bi_that() {
        let o = std::env::var("QLT_O_THU").expect("QLT_O_THU");
        let tam = PathBuf::from(format!("{o}\\_qlt_thu_mtp_tam"));
        assert!(!tam.exists(), "{tam:?} đã có sẵn");
        std::fs::create_dir(&tam).unwrap();
        std::fs::write(tam.join("Ảnh số 1.jpg"), vec![7u8; 1234]).unwrap();
        std::fs::create_dir(tam.join("hộp")).unwrap();
        let nguon = std::env::temp_dir().join("qlt_thu_nguon.txt");
        std::fs::write(&nguon, "xin chào").unwrap();
        let ra = std::env::temp_dir().join(format!("qlt_thu_ra_{}", std::process::id()));
        std::fs::create_dir_all(&ra).unwrap();
        let (tam2, ra2, nguon2) = (tam.clone(), ra.clone(), nguon.clone());
        let kq = std::panic::catch_unwind(move || {
            assert!(tren_sta(CHO_DOC, || dat_ds(quet())).unwrap());
            let ds = loi_tat();
            println!("thiết bị: {:?}", ds.iter().map(|t| &t.ten).collect::<Vec<_>>());
            // The storage named after the drive letter. / Bộ nhớ mang tên chữ ổ.
            let kho = ds
                .iter()
                .flat_map(|t| liet_ke(&t.duong_dan, SapXep::default()).unwrap_or_default().into_iter().map(|m| t.duong_dan.join(m.ten)).collect::<Vec<_>>())
                .inspect(|d| println!("bộ nhớ: {}", vi_tri_ao::chu_thiet_bi(d).unwrap()))
                .find(|d| ten(d).starts_with(&o[..1]))
                .expect("không thấy bộ nhớ của ổ thử");
            let tm = kho.join("_qlt_thu_mtp_tam");
            let ten_cac = |d: &Path| liet_ke(d, SapXep::default()).unwrap().into_iter().map(|m| m.ten).collect::<Vec<_>>();
            let ds = liet_ke(&tm, SapXep::default()).unwrap();
            println!("{ds:?}");
            let anh = ds.iter().find(|m| m.ten == "Ảnh số 1.jpg").expect("thiếu ảnh");
            assert!(!anh.la_thu_muc && anh.kich_thuoc == 1234 && anh.ngay_sua.is_some());
            assert!(ds.iter().any(|m| m.ten == "hộp" && m.la_thu_muc));

            // Found again from nothing, and an error for what is missing.
            // Dò lại được khi chưa nhớ gì, và báo lỗi với thứ không có.
            khoa_nho(|n| n.clear());
            assert_eq!(ten_cac(&tm).len(), 2);
            assert!(liet_ke(&tm.join("khong co"), SapXep::default()).is_err());

            let im = FOF_SILENT | FOF_NOCONFIRMATION | FOF_NOERRORUI;
            let lam = |viec: &str, f: Box<dyn FnOnce(&IFileOperation) -> Result<(), String> + Send>| {
                println!("làm: {viec}");
                xong(tren_sta(CHO_DOC, move || thuc_hien(0, im, f)).unwrap())
            };
            // Phone → PC. / Điện thoại → máy tính.
            let (a, b) = (tm.join("Ảnh số 1.jpg"), ra2.clone());
            lam("chép ra", Box::new(move |v| unsafe { v.CopyItem(&muc_shell(&a)?, &muc_shell(&b)?, PCWSTR::null(), None) }.map_err(|e| e.message())));
            assert_eq!(std::fs::read(ra2.join("Ảnh số 1.jpg")).unwrap(), vec![7u8; 1234]);
            // PC → phone. / Máy tính → điện thoại.
            let (a, b) = (nguon2.clone(), tm.join("hộp"));
            lam("chép vào", Box::new(move |v| unsafe { v.CopyItem(&muc_shell(&a)?, &muc_shell(&b)?, PCWSTR::null(), None) }.map_err(|e| e.message())));
            assert_eq!(std::fs::read_to_string(tam2.join("hộp").join("qlt_thu_nguon.txt")).unwrap(), "xin chào");
            // Rename, new folder. / Đổi tên, thư mục mới.
            assert_eq!(ten_cac(&tm.join("hộp")), ["qlt_thu_nguon.txt"]);
            let a = tm.join("hộp").join("qlt_thu_nguon.txt");
            let ten_moi = "đã đổi.txt";
            tren_sta(CHO_DOC, move || dat_ten(&a, ten_moi)).unwrap().unwrap();
            assert!(tam2.join("hộp").join(ten_moi).exists());
            assert_eq!(ten_cac(&tm.join("hộp")), [ten_moi]);
            // "con" is a reserved name: the USB drive driver silently ignores a rename inside it, which
            // must be reported. / "con" là tên dành riêng: trình điều khiển ổ USB lặng lẽ bỏ qua việc
            // đổi tên bên trong nó, và điều đó phải được báo ra.
            std::fs::create_dir(tam2.join("con")).unwrap();
            std::fs::write(tam2.join("con").join("x.txt"), "x").unwrap();
            let a = tm.join("con").join("x.txt");
            assert!(tren_sta(CHO_DOC, move || dat_ten(&a, "y.txt")).unwrap().is_err());
            std::fs::remove_dir_all(tam2.join("con")).unwrap();
            for (cu, moi) in [("Ảnh số 1.jpg", "Đã đổi.jpg"), ("Đã đổi.jpg", "Ảnh số 1.jpg"), ("hộp", "hộp 2"), ("hộp 2", "hộp")] {
                let a = tm.join(cu);
                tren_sta(CHO_DOC, move || dat_ten(&a, moi)).unwrap().unwrap();
                quen(&tm.join(cu));
                assert!(tam2.join(moi).exists() && !tam2.join(cu).exists());
                assert!(ten_cac(&tm).contains(&moi.to_string()), "{:?}", ten_cac(&tm));
            }
            let a = tm.join("khong co");
            assert!(tren_sta(CHO_DOC, move || dat_ten(&a, "x")).unwrap().is_err());
            let a = tm.clone();
            tren_sta(CHO_DOC, move || tao_moi(&a, "Thư mục mới")).unwrap().unwrap();
            assert!(tam2.join("Thư mục mới").is_dir());
            // Whole trees, copied then moved: nothing inside may be lost.
            // Cả cây thư mục, chép rồi chuyển: không được mất gì bên trong.
            let cay = ra2.join("cây");
            std::fs::create_dir_all(cay.join("tầng 2").join("tầng 3")).unwrap();
            std::fs::create_dir(cay.join("rỗng")).unwrap();
            let cac_tep = ["a.txt", "tầng 2/b.txt", "tầng 2/tầng 3/c.txt", "tầng 2/tầng 3/d.txt"];
            cac_tep.iter().for_each(|t| std::fs::write(cay.join(t), t).unwrap());
            for (chuyen, noi) in [(false, "hộp"), (true, "Thư mục mới")] {
                let (a, b) = (cay.clone(), tm.join(noi));
                let viec = if chuyen { "chuyển cây" } else { "chép cây" };
                lam(viec, Box::new(move |v| unsafe { let (a, b) = (muc_shell(&a)?, muc_shell(&b)?); if chuyen { v.MoveItem(&a, &b, PCWSTR::null(), None) } else { v.CopyItem(&a, &b, PCWSTR::null(), None) } }.map_err(|e| e.message())));
                let toi = tam2.join(noi).join("cây");
                cac_tep.iter().for_each(|t| assert_eq!(std::fs::read_to_string(toi.join(t)).unwrap(), *t));
                assert!(toi.join("rỗng").is_dir());
                assert_eq!(cay.exists(), !chuyen);
            }
            // And back to the PC. / Và chép ngược về máy.
            let (a, b) = (tm.join("hộp").join("cây"), ra2.clone());
            lam("chép cây ra", Box::new(move |v| unsafe { v.CopyItem(&muc_shell(&a)?, &muc_shell(&b)?, PCWSTR::null(), None) }.map_err(|e| e.message())));
            cac_tep.iter().for_each(|t| assert_eq!(std::fs::read_to_string(cay.join(t)).unwrap(), *t));
            // Viewing copy: read-only, right contents. / Bản sao để xem: chỉ đọc, đúng nội dung.
            let a = tm.join("hộp").join(ten_moi);
            let tep = tren_sta(CHO_DOC, move || ban_sao(0, im, &a)).unwrap().unwrap().unwrap();
            assert_eq!(std::fs::read_to_string(&tep).unwrap(), "xin chào");
            assert!(std::fs::metadata(&tep).unwrap().permissions().readonly() && tep.starts_with(thu_muc_tam()));
            std::fs::remove_dir_all(tep.parent().unwrap()).unwrap();
            // Data object → id lists → the same paths, even with nothing remembered.
            // Đối tượng dữ liệu → danh sách định danh → đúng các đường dẫn đó, kể cả khi chưa nhớ gì.
            let cac = vec![tm.join("Ảnh số 1.jpg"), tm.join("hộp")];
            let c2 = cac.clone();
            let ve = tren_sta(CHO_DOC, move || {
                let dl = du_lieu(&c2).unwrap();
                khoa_nho(|n| n.clear());
                crate::lenh_tep::keo_tha::thu_doc_tep(&dl)
            });
            assert_eq!(ve.unwrap(), cac);
            // Delete. / Xoá.
            let a = tm.join("hộp");
            tren_sta(CHO_DOC, move || xoa_mot(&a)).unwrap().unwrap();
            assert!(!tam2.join("hộp").exists());
            assert_eq!(ten_cac(&tm), ["Thư mục mới", "Ảnh số 1.jpg"]);
        });
        let _ = std::fs::remove_dir_all(&tam);
        let _ = std::fs::remove_dir_all(&ra);
        let _ = std::fs::remove_file(&nguon);
        if let Err(e) = kq {
            std::panic::resume_unwind(e);
        }
        assert!(!tam.exists());
    }
}
