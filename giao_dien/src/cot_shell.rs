//! Windows property columns, like File Explorer: Authors, Title, Tags, Dimensions, Length, Date
//! taken, Pages are always offered; any other property Windows knows (Album, Camera model...) can
//! be added in the "Choose details" dialog (`chon_chi_tiet.rs`). They serve as Details columns and
//! for sorting and grouping. Values are read on one background STA thread: first the rows on screen
//! (newest requests first), then the batches a sort or grouping needs; formatted by Windows
//! (`PSFormatForDisplayAlloc`) and cached.
//! Cột thuộc tính Windows, như File Explorer: Tác giả, Tiêu đề, Thẻ, Kích thước ảnh, Thời lượng,
//! Ngày chụp, Số trang luôn có sẵn; mọi thuộc tính khác Windows biết (Album, Kiểu máy ảnh...) thêm
//! được ở hộp "Chọn chi tiết" (`chon_chi_tiet.rs`). Dùng làm cột Chi tiết, để sắp xếp và nhóm. Giá
//! trị đọc trên một luồng STA nền: trước hết là các hàng trên màn hình (yêu cầu mới nhất trước),
//! rồi tới các lô mà sắp xếp hay nhóm cần; Windows định dạng (`PSFormatForDisplayAlloc`), giữ trong
//! bộ đệm.

use loi::{GiaTriThem, MucTep};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};

/// Id of the first property column (`CotGD.ma`); ids 0…6 are the app's own columns.
/// Mã của cột thuộc tính đầu tiên (`CotGD.ma`); mã 0…6 là cột riêng của ứng dụng.
pub const MA_DAU: i32 = loi::sap_xep::MA_THEM_DAU;
/// Number of property columns that are always offered.
/// Số cột thuộc tính luôn có sẵn.
pub const SO: usize = 7;

/// Canonical Windows property names of those, in column order.
/// Tên chuẩn của các thuộc tính đó, theo thứ tự cột.
const THUOC_TINH: [&str; SO] = [
    "System.Author",
    "System.Title",
    "System.Keywords",
    "System.Image.Dimensions",
    "System.Media.Duration",
    "System.Photo.DateTaken",
    "System.Document.PageCount",
];
/// Column names (English, Vietnamese), same order.
/// Tên cột (tiếng Anh, tiếng Việt), cùng thứ tự.
const TEN: [(&str, &str); SO] = [
    ("Authors", "Tác giả"),
    ("Title", "Tiêu đề"),
    ("Tags", "Thẻ"),
    ("Dimensions", "Kích thước ảnh"),
    ("Length", "Thời lượng"),
    ("Date taken", "Ngày chụp"),
    ("Pages", "Số trang"),
];
/// Vietnamese names of the other Windows properties (`name without "System."|Vietnamese`).
/// Tên tiếng Việt của các thuộc tính Windows khác (`tên bỏ "System."|tiếng Việt`).
const TEN_VI: &str = include_str!("ten_thuoc_tinh.txt");

/// At most this many files kept in the cache.
/// Tối đa chừng này tệp trong bộ đệm.
const TOI_DA_DEM: usize = 20_000;
/// Requests waiting beyond this are dropped, oldest first (scrolled past; asked again when shown).
/// Yêu cầu chờ quá số này thì bỏ, cũ trước (đã cuộn qua; hiện lại thì hỏi lại).
const TOI_DA_CHO: usize = 256;
/// Files per batch when a sort or grouping reads a whole folder.
/// Số tệp mỗi lô khi sắp xếp hay nhóm phải đọc cả thư mục.
pub const CO_LO: usize = 64;
/// Offline, recall on open, recall on data access: the content is in the cloud, so only the
/// properties Windows has at hand are read (nothing gets downloaded).
/// Ngoại tuyến, gọi về khi mở, gọi về khi đọc: nội dung ở trên mây, nên chỉ đọc các thuộc tính
/// Windows có sẵn (không tải gì về).
const TREN_MAY: u32 = 0x1000 | 0x4_0000 | 0x40_0000;

/// Values of one file, by column id.
/// Các giá trị của một tệp, theo mã cột.
pub type GiaTri = Vec<(i32, GiaTriThem)>;

/// One file to read.
/// Một tệp cần đọc.
struct Viec {
    khoa: String,
    duong: PathBuf,
    nhanh: bool,
    cot: Vec<(i32, String)>,
}

enum YeuCau {
    Mot(Viec),
    Lo(Vec<Viec>),
}

#[derive(Default)]
struct TrangThai {
    /// Canonical names of the added properties: column id `MA_DAU + SO + index`. Only ever appended
    /// to, so the ids saved in the settings stay valid.
    /// Tên chuẩn của các thuộc tính đã thêm: mã cột `MA_DAU + SO + chỉ số`. Chỉ thêm vào cuối, để
    /// các mã đã lưu trong cài đặt luôn đúng.
    them: Vec<String>,
    /// Names given by Windows, by canonical name.
    /// Tên do Windows đặt, theo tên chuẩn.
    ten_win: HashMap<String, String>,
    da: HashMap<String, GiaTri>,
    dang: HashMap<String, Vec<i32>>,
}

thread_local! {
    static TT: RefCell<TrangThai> = RefCell::new(TrangThai::default());
    /// A pane waits for values to sort or group by.
    /// Có ngăn đang chờ giá trị để sắp xếp hay nhóm.
    static CHO_NAP: Cell<bool> = const { Cell::new(false) };
}

/// Added properties saved in the settings (`cot_them`, separated by commas).
/// Các thuộc tính đã thêm, lưu trong cài đặt (`cot_them`, ngăn bằng dấu phẩy).
pub fn dat_them(chu: &str) {
    let them = chu.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
    TT.with(|t| t.borrow_mut().them = them);
}

/// Column id of a property, added (and saved) if it is new.
/// Mã cột của một thuộc tính; chưa có thì thêm vào (và lưu lại).
pub fn ma_cua_hoac_them(ten: &str) -> i32 {
    if let Some(ma) = ma_cua(ten) {
        return ma;
    }
    let (ma, chu) = TT.with(|t| {
        let mut t = t.borrow_mut();
        t.them.push(ten.to_string());
        (MA_DAU + (SO + t.them.len() - 1) as i32, t.them.join(","))
    });
    crate::cai_dat::luu("cot_them", &chu);
    ma
}

/// Column id of a property that already has one.
/// Mã cột của một thuộc tính đã có mã.
pub fn ma_cua(ten: &str) -> Option<i32> {
    let i = THUOC_TINH.iter().position(|t| *t == ten).or_else(|| TT.with(|t| t.borrow().them.iter().position(|t| t == ten).map(|i| SO + i)))?;
    Some(MA_DAU + i as i32)
}

fn ten_chuan(ma: i32) -> Option<String> {
    let i = usize::try_from(ma - MA_DAU).ok()?;
    match THUOC_TINH.get(i) {
        Some(t) => Some(t.to_string()),
        None => TT.with(|t| t.borrow().them.get(i - SO).cloned()),
    }
}

/// Is `ma` a property column?
/// `ma` có phải cột thuộc tính không?
pub fn la_cot(ma: i32) -> bool {
    ten_chuan(ma).is_some()
}

/// Always-offered column (not one the user added)?
/// Cột luôn có sẵn (không phải cột người dùng thêm)?
pub fn co_san(ma: i32) -> bool {
    (MA_DAU..MA_DAU + SO as i32).contains(&ma)
}

/// Column name in the current language.
/// Tên cột theo ngôn ngữ hiện tại.
pub fn ten_cot(ma: i32) -> String {
    ten_chuan(ma).map(|t| ten_hien(&t)).unwrap_or_default()
}

/// Vietnamese name of a property, from the table above.
/// Tên tiếng Việt của một thuộc tính, theo bảng ở trên.
fn ten_vi(ten: &str) -> Option<&'static str> {
    let gon = ten.strip_prefix("System.")?;
    TEN_VI.lines().find_map(|d| d.split_once('|').filter(|(t, _)| *t == gon).map(|(_, vi)| vi.trim()))
}

/// Name of a property in the current language (in English: the name Windows gives it).
/// Tên một thuộc tính theo ngôn ngữ hiện tại (tiếng Anh: tên do Windows đặt).
pub fn ten_hien(ten: &str) -> String {
    if let Some(i) = THUOC_TINH.iter().position(|t| *t == ten) {
        return loi::ngon_ngu::tr(TEN[i].0, TEN[i].1).to_string();
    }
    if loi::ngon_ngu::hien_tai() == loi::ngon_ngu::NgonNgu::Vi {
        if let Some(vi) = ten_vi(ten) {
            return vi.to_string();
        }
    }
    ten_windows(ten)
}

/// Name Windows gives a property; the last part of its canonical name when Windows has none (the
/// app that registered it was removed).
/// Tên Windows đặt cho một thuộc tính; Windows không có thì lấy phần cuối của tên chuẩn (ứng dụng
/// đăng ký thuộc tính đó đã bị gỡ).
pub fn ten_windows(ten: &str) -> String {
    if let Some(t) = TT.with(|t| t.borrow().ten_win.get(ten).cloned()) {
        return t;
    }
    let win = hoi_ten(ten).filter(|t| !t.is_empty()).unwrap_or_else(|| ten.rsplit('.').next().unwrap_or(ten).to_string());
    TT.with(|t| t.borrow_mut().ten_win.insert(ten.to_string(), win.clone()));
    win
}

/// Cache key: lowercase path + modified time + size (a changed file is read again).
/// Khoá bộ đệm: đường dẫn chữ thường + giờ sửa + cỡ (tệp đã đổi thì đọc lại).
fn khoa(duong: &Path, muc: &MucTep) -> String {
    format!("{}|{}|{}", duong.to_string_lossy().to_lowercase(), muc.ngay_sua.unwrap_or(0), muc.kich_thuoc)
}

/// Text of one column already read for a file, without asking.
/// Chữ của một cột đã đọc của một tệp, không hỏi thêm.
pub fn da_co(thu_muc: &Path, muc: &MucTep, ma: i32) -> Option<String> {
    let k = khoa(&thu_muc.join(&muc.ten), muc);
    TT.with(|t| t.borrow().da.get(&k)?.iter().find(|(m, _)| *m == ma).map(|(_, g)| g.chu.clone()))
}

/// Values of columns `cot` when all are known.
/// Giá trị của các cột `cot` khi đã biết đủ.
pub fn du(thu_muc: &Path, muc: &MucTep, cot: &[i32]) -> Option<GiaTri> {
    let k = khoa(&thu_muc.join(&muc.ten), muc);
    TT.with(|t| {
        let t = t.borrow();
        let da = t.da.get(&k)?;
        cot.iter().map(|c| da.iter().find(|(m, _)| m == c).cloned()).collect()
    })
}

/// The read request for the columns of `cot` neither known nor being read (`None`: nothing to ask).
/// Yêu cầu đọc các cột của `cot` chưa biết và chưa đang đọc (`None`: không cần hỏi gì).
fn can_doc(t: &mut TrangThai, duong: PathBuf, muc: &MucTep, cot: &[i32]) -> Option<Viec> {
    let k = khoa(&duong, muc);
    let thieu: Vec<i32> = cot
        .iter()
        .copied()
        .filter(|c| !t.da.get(&k).is_some_and(|d| d.iter().any(|(m, _)| m == c)) && !t.dang.get(&k).is_some_and(|d| d.contains(c)))
        .collect();
    if thieu.is_empty() {
        return None;
    }
    t.dang.entry(k.clone()).or_default().extend(&thieu);
    let ten = |ma: i32| {
        let i = (ma - MA_DAU).max(0) as usize;
        THUOC_TINH.get(i).map(|t| t.to_string()).or_else(|| t.them.get(i.saturating_sub(SO)).cloned()).unwrap_or_default()
    };
    Some(Viec { khoa: k, duong, nhanh: muc.thuoc_tinh & TREN_MAY != 0, cot: thieu.into_iter().map(|c| (c, ten(c))).collect() })
}

/// Values of a row for the list: what the cache has; the rest is asked on the background thread
/// (the lists redraw when it arrives). Folders have none.
/// Giá trị của một hàng cho danh sách: phần bộ đệm đã có; phần còn lại hỏi ở luồng nền (danh sách
/// vẽ lại khi có). Thư mục thì không có.
pub fn cua(thu_muc: &Path, muc: &MucTep, cot: &[i32]) -> GiaTri {
    if muc.la_thu_muc || cot.is_empty() || crate::thiet_bi::la(thu_muc) {
        return Vec::new();
    }
    let duong = thu_muc.join(&muc.ten);
    let k = khoa(&duong, muc);
    let (co, viec) = TT.with(|t| {
        let mut t = t.borrow_mut();
        let viec = can_doc(&mut t, duong, muc, cot);
        (t.da.get(&k).cloned().unwrap_or_default(), viec)
    });
    if let Some(v) = viec {
        gui(YeuCau::Mot(v));
    }
    co
}

/// Reads a batch of files for a sort or grouping (empty: no pane waits any more); the panes are
/// asked again (`xem_gd::nap_thuoc_tinh`) when it is done.
/// Đọc một lô tệp cho việc sắp xếp hay nhóm (rỗng: không còn ngăn nào chờ); xong thì hỏi lại các
/// ngăn (`xem_gd::nap_thuoc_tinh`).
pub fn hoi_lo(mut cac: Vec<(PathBuf, MucTep)>, cot: &[i32]) {
    cac.retain(|(d, _)| !crate::thiet_bi::la(d));
    let lo: Vec<Viec> = TT.with(|t| {
        let mut t = t.borrow_mut();
        cac.into_iter().filter_map(|(d, m)| can_doc(&mut t, d.join(&m.ten), &m, cot)).collect()
    });
    if !lo.is_empty() {
        gui(YeuCau::Lo(lo));
    }
}

pub fn dat_cho_nap(cho: bool) {
    CHO_NAP.with(|c| c.set(cho));
}

/// Sends a request to the background thread (started the first time).
/// Gửi yêu cầu cho luồng nền (khởi động lần đầu).
fn gui(yc: YeuCau) {
    static GUI: OnceLock<Mutex<Sender<YeuCau>>> = OnceLock::new();
    let gui = GUI.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<YeuCau>();
        let _ = std::thread::Builder::new().name("cot-shell".into()).spawn(move || {
            #[cfg(windows)]
            // SAFETY: initializes COM once for this thread, which lives as long as the app.
            // SAFETY: khởi tạo COM một lần cho luồng này, luồng sống suốt ứng dụng.
            let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
            let mut khoa_tt = KhoaTT::default();
            let mut cho: Vec<Viec> = Vec::new();
            let mut lo: VecDeque<Vec<Viec>> = VecDeque::new();
            loop {
                let dau = if cho.is_empty() && lo.is_empty() {
                    match rx.recv() {
                        Ok(v) => Some(v),
                        Err(_) => return,
                    }
                } else {
                    None
                };
                for yc in dau.into_iter().chain(rx.try_iter()) {
                    match yc {
                        YeuCau::Mot(v) => cho.push(v),
                        YeuCau::Lo(v) => lo.push_back(v),
                    }
                }
                // Too many waiting: drop the oldest (they are asked again if still shown).
                // Chờ quá nhiều: bỏ yêu cầu cũ nhất (còn hiện thì sẽ được hỏi lại).
                let bo: Vec<Viec> = if cho.len() > TOI_DA_CHO { cho.drain(..cho.len() - TOI_DA_CHO).collect() } else { Vec::new() };
                // Newest first: the rows on screen now; then the batches.
                // Mới nhất trước: các hàng đang trên màn hình; rồi tới các lô.
                let cac = match cho.pop() {
                    Some(v) => vec![v],
                    None => lo.pop_front().unwrap_or_default(),
                };
                let xong: Vec<(Viec, GiaTri)> = cac
                    .into_iter()
                    .map(|v| {
                        let g = doc(&v, &mut khoa_tt);
                        (v, g)
                    })
                    .collect();
                let _ = slint::invoke_from_event_loop(move || nhan(xong, bo));
            }
        });
        Mutex::new(tx)
    });
    if let Ok(g) = gui.lock() {
        let _ = g.send(yc);
    }
}

fn nhan(xong: Vec<(Viec, GiaTri)>, bo: Vec<Viec>) {
    TT.with(|t| {
        let mut t = t.borrow_mut();
        for v in bo.iter().chain(xong.iter().map(|(v, _)| v)) {
            if let Some(d) = t.dang.get_mut(&v.khoa) {
                d.retain(|c| !v.cot.iter().any(|(m, _)| m == c));
                if d.is_empty() {
                    t.dang.remove(&v.khoa);
                }
            }
        }
        if t.da.len() >= TOI_DA_DEM {
            t.da.clear();
        }
        for (v, g) in xong {
            let co = t.da.entry(v.khoa).or_default();
            co.retain(|(m, _)| !g.iter().any(|(n, _)| n == m));
            co.extend(g);
        }
    });
    crate::hinh_xem::goi_ve(false);
    if CHO_NAP.with(|c| c.get()) {
        if let Some(b) = crate::dieu_khien::bo_hien_tai() {
            if crate::xem_gd::nap_thuoc_tinh(&b) {
                b.dong_bo();
            }
        }
    }
}

/// Property keys already looked up on the background thread, by canonical name.
/// Khoá thuộc tính đã tra trên luồng nền, theo tên chuẩn.
#[cfg(windows)]
type KhoaTT = HashMap<String, Option<windows::Win32::Foundation::PROPERTYKEY>>;
#[cfg(not(windows))]
type KhoaTT = ();

/// Windows marks reading direction with invisible characters (U+200E, U+200F...): drop them.
/// Windows đánh dấu chiều đọc bằng ký tự ẩn (U+200E, U+200F...): bỏ đi.
fn bo_dau_an(chu: &str) -> String {
    chu.chars().filter(|c| !matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}')).collect::<String>().trim().to_string()
}

/// Copies a string allocated by Windows, then frees it.
/// Chép một chuỗi do Windows cấp, rồi giải phóng nó.
#[cfg(windows)]
fn chuoi(p: windows::core::PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: `p` is a NUL-terminated string allocated with CoTaskMemAlloc, used only here.
    // SAFETY: `p` là chuỗi kết thúc bằng 0, cấp bằng CoTaskMemAlloc, chỉ dùng ở đây.
    unsafe {
        let s = p.to_string().unwrap_or_default();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

/// Reads the wanted values of a file (on the background STA thread). Every wanted column gets an
/// entry, empty when the file has no value, so it is not asked again.
/// Đọc các giá trị cần của một tệp (trên luồng STA nền). Cột nào cần cũng có một dòng, rỗng khi tệp
/// không có giá trị, để không hỏi lại.
#[cfg(windows)]
fn doc(viec: &Viec, khoa_tt: &mut KhoaTT) -> GiaTri {
    use loi::KhoaThem;
    use windows::core::HSTRING;
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::System::Com::StructuredStorage::PropVariantToFileTime;
    use windows::Win32::System::Variant::{PSTF_UTC, VT_EMPTY, VT_FILETIME, VT_LPWSTR, VT_VECTOR};
    use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, PSFormatForDisplayAlloc, PSGetPropertyKeyFromName, GPS_BESTEFFORT, GPS_FASTPROPERTIESONLY, PDFF_DEFAULT};
    use windows::Win32::UI::Shell::{IShellItem2, SHCreateItemFromParsingName};

    // SAFETY: every COM object is owned by windows-rs and released on drop; out pointers are valid
    // for their call; strings allocated by Windows are freed in `chuoi`.
    // SAFETY: mọi đối tượng COM do windows-rs giữ và thả khi ra khỏi phạm vi; con trỏ ra hợp lệ
    // trong lời gọi; chuỗi do Windows cấp được giải phóng ở `chuoi`.
    unsafe {
        let kho = SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(viec.duong.as_os_str()), None)
            .and_then(|m| m.GetPropertyStore::<IPropertyStore>(if viec.nhanh { GPS_FASTPROPERTIESONLY } else { GPS_BESTEFFORT }));
        let mut mot = |ten: &str| -> Option<GiaTriThem> {
            let kho = kho.as_ref().ok()?;
            let k = (*khoa_tt.entry(ten.to_string()).or_insert_with(|| {
                let mut k = PROPERTYKEY::default();
                PSGetPropertyKeyFromName(&HSTRING::from(ten), &mut k).ok().map(|_| k)
            }))?;
            let gia = kho.GetValue(&k).ok()?;
            let vt = gia.vt();
            if vt == VT_EMPTY {
                return None;
            }
            let chu = bo_dau_an(&chuoi(PSFormatForDisplayAlloc(&k, &gia, PDFF_DEFAULT).ok()?));
            if chu.is_empty() {
                return None;
            }
            let khoa = if vt == VT_FILETIME {
                PropVariantToFileTime(&gia, PSTF_UTC).ok().map(|f| KhoaThem::Ngay(((u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime)) / 10_000_000) as i64 - 11_644_473_600))
            } else if vt != VT_LPWSTR && vt.0 & VT_VECTOR.0 == 0 {
                f64::try_from(&gia).ok().map(KhoaThem::So)
            } else {
                None
            };
            Some(GiaTriThem { khoa: Some(khoa.unwrap_or_else(|| KhoaThem::Chu(loi::bo_dau::gap(&chu)))), chu })
        };
        viec.cot.iter().map(|(ma, ten)| (*ma, mot(ten).unwrap_or_default())).collect()
    }
}

#[cfg(not(windows))]
fn doc(viec: &Viec, _: &mut KhoaTT) -> GiaTri {
    viec.cot.iter().map(|(ma, _)| (*ma, GiaTriThem::default())).collect()
}

#[cfg(windows)]
fn hoi_ten(ten: &str) -> Option<String> {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyDescription, PSGetPropertyDescriptionByName};
    // SAFETY: the returned pointer is an owned IPropertyDescription, released on drop.
    // SAFETY: con trỏ trả về là một IPropertyDescription ta sở hữu, thả khi ra khỏi phạm vi.
    unsafe {
        let mut p = std::ptr::null_mut();
        PSGetPropertyDescriptionByName(&HSTRING::from(ten), &IPropertyDescription::IID, &mut p).ok()?;
        let mo_ta = IPropertyDescription::from_raw(p);
        mo_ta.GetDisplayName().ok().map(|p| bo_dau_an(&chuoi(p)))
    }
}

#[cfg(not(windows))]
fn hoi_ten(_: &str) -> Option<String> {
    None
}

/// Properties the app already shows in columns of its own (or a second name for one listed).
/// Thuộc tính ứng dụng đã có cột riêng (hoặc là tên thứ hai của một thuộc tính đã có).
const DA_CO_COT: [&str; 7] = [
    "System.ItemNameDisplay",
    "System.DateModified",
    "System.ItemTypeText",
    "System.Size",
    "System.DateCreated",
    "System.FileAttributes",
    "System.ItemPathDisplayNarrow",
];

/// Every property Windows can show as a column (canonical names), apps' own included; those without
/// a display name are internal and left out, like in File Explorer.
/// Mọi thuộc tính Windows hiện được thành cột (tên chuẩn), gồm cả của các ứng dụng; thuộc tính không
/// có tên hiển thị là đồ nội bộ nên bỏ qua, như File Explorer.
pub fn tat_ca() -> Vec<String> {
    let mut ra = liet_ke_windows();
    ra.retain(|t| !DA_CO_COT.contains(&t.as_str()));
    for t in THUOC_TINH {
        if !ra.iter().any(|r| r == t) {
            ra.push(t.to_string());
        }
    }
    ra
}

#[cfg(windows)]
fn liet_ke_windows() -> Vec<String> {
    use windows::core::Interface;
    use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyDescription, IPropertyDescriptionList, PSEnumeratePropertyDescriptions, PDEF_COLUMN};
    let mut ra = Vec::new();
    // SAFETY: the returned pointer is an owned IPropertyDescriptionList, released on drop.
    // SAFETY: con trỏ trả về là một IPropertyDescriptionList ta sở hữu, thả khi ra khỏi phạm vi.
    unsafe {
        let mut p = std::ptr::null_mut();
        if PSEnumeratePropertyDescriptions(PDEF_COLUMN, &IPropertyDescriptionList::IID, &mut p).is_err() {
            return ra;
        }
        let ds = IPropertyDescriptionList::from_raw(p);
        for i in 0..ds.GetCount().unwrap_or(0) {
            let Ok(mo_ta) = ds.GetAt::<IPropertyDescription>(i) else { continue };
            let Ok(ten) = mo_ta.GetCanonicalName().map(chuoi) else { continue };
            let hien = mo_ta.GetDisplayName().map(|p| bo_dau_an(&chuoi(p))).unwrap_or_default();
            if ten.is_empty() || ten.contains(',') || hien.is_empty() {
                continue;
            }
            TT.with(|t| t.borrow_mut().ten_win.insert(ten.clone(), hien));
            ra.push(ten);
        }
    }
    ra
}

#[cfg(not(windows))]
fn liet_ke_windows() -> Vec<String> {
    Vec::new()
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn ma_va_ten_cot() {
        assert!(la_cot(MA_DAU) && la_cot(MA_DAU + SO as i32 - 1));
        assert!(!la_cot(6) && !la_cot(MA_DAU + SO as i32));
        // Added properties take the next ids, in saved order.
        // Thuộc tính đã thêm lấy các mã kế tiếp, theo thứ tự đã lưu.
        dat_them("System.Music.AlbumTitle, System.Photo.CameraModel");
        assert_eq!(ma_cua("System.Photo.CameraModel"), Some(15));
        assert_eq!(ma_cua("System.Author"), Some(7));
        assert!(la_cot(15) && !la_cot(16) && !co_san(15) && co_san(13));
        assert_eq!(ten_vi("System.Photo.CameraModel"), Some("Kiểu máy ảnh"));
        assert!(TEN_VI.lines().all(|d| d.split('|').count() == 2 && !d.ends_with('|')));
        dat_them("");
    }

    /// Windows lists hundreds of properties, the usual ones among them.
    /// Windows liệt kê hàng trăm thuộc tính, có đủ những cái thường dùng.
    #[test]
    #[cfg(windows)]
    fn liet_ke_du_thuoc_tinh() {
        // SAFETY: COM for this test thread; in the app the UI thread already has it.
        // SAFETY: COM cho luồng thử này; trong ứng dụng luồng giao diện đã có sẵn.
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
        let ds = tat_ca();
        assert!(ds.len() > 200, "{}", ds.len());
        for t in ["System.Music.AlbumTitle", "System.Photo.CameraModel", "System.FileOwner", "System.Author"] {
            assert!(ds.iter().any(|d| d == t), "{t}");
        }
        assert!(!ds.iter().any(|d| d == "System.Size"));
    }

    /// A real picture of Windows: its Dimensions and Width columns are filled (run by hand: `--ignored`).
    /// Một ảnh thật của Windows: cột Kích thước ảnh và Chiều rộng có giá trị (chạy tay: `--ignored`).
    #[test]
    #[ignore]
    #[cfg(windows)]
    fn doc_anh_that() {
        // SAFETY: COM for this test thread.
        // SAFETY: COM cho luồng thử này.
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
        let cot = vec![(10, "System.Image.Dimensions".to_string()), (14, "System.Image.HorizontalSize".to_string()), (15, "Khong.Co".to_string())];
        let viec = Viec { khoa: String::new(), duong: r"C:\Windows\Web\Screen\img100.jpg".into(), nhanh: false, cot };
        let g = doc(&viec, &mut KhoaTT::default());
        println!("{g:?}");
        assert!(!g[0].1.chu.is_empty() && matches!(g[1].1.khoa, Some(loi::KhoaThem::So(n)) if n > 100.0) && g[2].1.khoa.is_none(), "{g:?}");
    }
}
