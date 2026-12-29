//! Real Windows icons per file type, like File Explorer: asks
//! `SHGetFileInfoW` by extension (see `hicon.rs`), cached per extension.
//!
//! Querying Windows runs on ONE background thread: the first load of the Windows
//! shell takes tens of milliseconds and must not block the first frame. When not
//! yet cached, the function returns an empty image and sends a request; when the result
//! arrives the cache is filled on the UI thread and `khi_co` is called so the list redraws.
//!
//! Slot for thumbnails: `theo_muc` is the only place where the list and the preview pane
//! get an item's image; the thumbnail agent plugs in here (returns the thumbnail
//! once available, the file-type icon until then).
//! Biểu tượng thật của Windows theo loại tệp, như File Explorer: hỏi
//! `SHGetFileInfoW` theo đuôi tệp (xem `hicon.rs`), lưu đệm theo đuôi.
//!
//! Việc hỏi Windows chạy ở MỘT luồng nền: lần đầu nạp phần shell của
//! Windows mất vài chục mili giây, không được chặn khung hình đầu. Khi chưa
//! có trong đệm, hàm trả hình trống và gửi yêu cầu; có kết quả thì đệm được
//! bổ sung trên luồng giao diện rồi gọi `khi_co` để danh sách vẽ lại.
//!
//! Chỗ cho hình thu nhỏ: `theo_muc` là nơi duy nhất danh sách và khung xem
//! trước lấy hình của một mục; tác tử hình thu nhỏ thay ở đây (trả hình thu
//! nhỏ khi đã có, biểu tượng loại tệp khi chưa).

use crate::hicon::{self, DiemAnh, NguonBieuTuong};
use slint::Image;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};

/// Icon size: the small list icon, the large 48 icon, or the tile of the "Large icons" (96) and
/// "Extra large icons" (192) grids, where File Explorer draws the icon as big as a thumbnail.
/// Cỡ biểu tượng: biểu tượng nhỏ của danh sách, biểu tượng lớn 48, hay ô của lưới "Biểu tượng lớn"
/// (96) và "Biểu tượng rất lớn" (192), nơi File Explorer vẽ biểu tượng to bằng hình thu nhỏ.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Co {
    Nho,
    Lon,
    Luoi,
    LuoiRatLon,
}

impl From<bool> for Co {
    fn from(lon: bool) -> Co {
        if lon {
            Co::Lon
        } else {
            Co::Nho
        }
    }
}

/// Cache key: what the icon is of (extension, folder, or one real item), and its size.
/// Khoá đệm: biểu tượng của cái gì (đuôi tệp, thư mục, hay một mục thật), và cỡ.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Loai {
    /// Lowercase extension ("" = no extension).
    /// Đuôi viết thường ("" = không đuôi).
    Duoi(String),
    ThuMuc,
    /// One real item: full path + modification time (a rebuilt .exe gets its new icon).
    /// Một mục thật: đường dẫn đủ + thời điểm sửa (exe dựng lại thì có biểu tượng mới).
    Duong(PathBuf, i64),
}
type Khoa = (Loai, Co);

thread_local! {
    static DEM: RefCell<HashMap<Khoa, Image>> = RefCell::new(HashMap::new());
    static DANG_CHO: RefCell<HashSet<Khoa>> = RefCell::new(HashSet::new());
    static THAT_BAI: RefCell<HashSet<Khoa>> = RefCell::new(HashSet::new());
    static GUI: RefCell<Option<Sender<Khoa>>> = const { RefCell::new(None) };
    static KHI_CO: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
}

/// Per-item icons kept at most (a folder of thousands of .exe must not grow memory without bound).
/// Số biểu tượng theo từng mục giữ tối đa (thư mục hàng nghìn .exe không được làm bộ nhớ tăng mãi).
const TOI_DA_THEO_DUONG: usize = 1500;

/// Window scale factor × 1000 (large icons are made at the physical pixel size, sharp at 150 %, 200 %).
/// Hệ số phóng của cửa sổ × 1000 (biểu tượng lớn dựng đúng số điểm ảnh thật, nét ở 150 %, 200 %).
static TI_LE: AtomicU32 = AtomicU32::new(1000);
/// Logical size of large icons (tiles, Home, preview pane).
/// Cỡ logic của biểu tượng lớn (ô, Trang chủ, khung xem trước).
const CO_LON_LOGIC: f32 = 48.0;

/// Extensions whose icon belongs to each file, not to the type (File Explorer asks the file itself).
/// Các đuôi mà biểu tượng thuộc về từng tệp, không thuộc loại (File Explorer hỏi chính tệp).
const DUOI_RIENG: [&str; 12] = ["exe", "lnk", "url", "ico", "cur", "ani", "msc", "cpl", "scr", "appref-ms", "website", "theme"];

/// FILE_ATTRIBUTE_READONLY / SYSTEM on a folder mark a customized folder (desktop.ini icon), like Explorer reads it.
/// FILE_ATTRIBUTE_READONLY / SYSTEM trên thư mục đánh dấu thư mục tuỳ biến (biểu tượng desktop.ini), như Explorer đọc.
const TT_TUY_BIEN: u32 = 0x1 | 0x4;
/// Cloud placeholder attributes (OneDrive, Google Drive…): the status overlay is per item.
/// Thuộc tính tệp giữ chỗ đám mây (OneDrive, Google Drive…): lớp phủ trạng thái theo từng mục.
const TT_DAM_MAY: u32 = 0x0040_0000 | 0x0008_0000 | 0x0010_0000 | 0x1000;

fn duoi_cua(ten: &str) -> String {
    match ten.rfind('.') {
        Some(vi_tri) if vi_tri > 0 && vi_tri + 1 < ten.len() => ten[vi_tri + 1..].to_lowercase(),
        _ => String::new(),
    }
}

/// Decides whether an item needs its own icon (ask Windows by path) or shares its type's icon.
/// Quyết định một mục cần biểu tượng riêng (hỏi Windows theo đường dẫn) hay dùng chung theo loại.
fn loai_cua(duong: Option<&Path>, ten: &str, la_thu_muc: bool, thuoc_tinh: u32, ngay_sua: i64) -> Loai {
    let rieng = match duong {
        None => false,
        // On a phone: its storages have their own icon, everything else the icon of its type.
        // Trên điện thoại: các bộ nhớ có biểu tượng riêng, còn lại dùng biểu tượng theo loại.
        Some(d) if crate::thiet_bi::la(d) => loi::vi_tri_ao::manh_thiet_bi(d).is_some_and(|m| m.len() <= 2),
        Some(d) => {
            // Drive roots ("C:\") always: each drive has its own icon.
            // Gốc ổ đĩa ("C:\") luôn: mỗi ổ có biểu tượng riêng.
            let la_o = d.parent().is_none();
            la_o || thuoc_tinh & TT_DAM_MAY != 0
                || (la_thu_muc && thuoc_tinh & TT_TUY_BIEN != 0)
                || (!la_thu_muc && DUOI_RIENG.contains(&duoi_cua(ten).as_str()))
        }
    };
    match (rieng, duong) {
        (true, Some(d)) => Loai::Duong(d.to_path_buf(), ngay_sua),
        _ if la_thu_muc => Loai::ThuMuc,
        _ => Loai::Duoi(duoi_cua(ten)),
    }
}

/// Sets the action called when new icons land in the cache (redraws the list).
/// Đặt việc gọi khi có thêm biểu tượng mới trong đệm (vẽ lại danh sách).
pub fn dat_khi_co(viec: Rc<dyn Fn()>) {
    KHI_CO.with(|k| *k.borrow_mut() = Some(viec));
}

/// Sets the window scale factor (called once the window exists, and when it moves to another DPI).
/// Đặt hệ số phóng của cửa sổ (gọi khi đã có cửa sổ, và khi cửa sổ sang màn hình DPI khác).
pub fn dat_ti_le(ti_le: f32) {
    let moi = (ti_le.clamp(0.5, 4.0) * 1000.0) as u32;
    if TI_LE.swap(moi, Ordering::Relaxed) != moi {
        // Large icons were made for the old size: drop them, they will be asked again.
        // Biểu tượng lớn đã dựng theo cỡ cũ: bỏ đi, sẽ hỏi lại.
        DEM.with(|d| d.borrow_mut().retain(|(_, co), _| *co == Co::Nho));
        THAT_BAI.with(|t| t.borrow_mut().retain(|(_, co)| *co == Co::Nho));
    }
}

/// Window scale factor (1.0 = 100 %).
/// Hệ số phóng của cửa sổ (1.0 = 100 %).
pub fn ti_le() -> f32 {
    TI_LE.load(Ordering::Relaxed) as f32 / 1000.0
}

/// Pixel size of a large icon size (the system list holds at most 256: larger is drawn scaled up).
/// Số điểm ảnh của một cỡ lớn (danh sách hệ thống có tối đa 256: lớn hơn thì vẽ phóng lên).
fn px_lon(co: Co) -> u32 {
    let logic = match co {
        Co::Luoi => 96.0,
        Co::LuoiRatLon => 192.0,
        _ => CO_LON_LOGIC,
    };
    ((logic * TI_LE.load(Ordering::Relaxed) as f32 / 1000.0).round() as u32).min(256)
}

/// Starts the background thread and pre-fetches the folder icon (called at startup).
/// Bắt đầu luồng nền và hỏi sẵn biểu tượng thư mục (gọi lúc khởi động).
pub fn khoi_dong() {
    gui((Loai::ThuMuc, Co::Nho));
}

/// Image for an item by name only (shared type icon). If not available yet, returns
/// an empty image and sends a request to the background thread.
/// Hình của một mục chỉ theo tên (biểu tượng chung theo loại). Chưa có thì trả
/// hình trống và gửi yêu cầu cho luồng nền.
pub fn theo_muc(ten: &str, la_thu_muc: bool, co: impl Into<Co>) -> Image {
    lay((loai_cua(None, ten, la_thu_muc, 0, 0), co.into()))
}

/// Image for a real item at `duong`: its own icon and overlays when it has one (`.exe`, `.lnk`,
/// customized folders, drives, cloud files), otherwise the shared type icon.
/// Hình của một mục thật ở `duong`: biểu tượng riêng và lớp phủ nếu có (`.exe`, `.lnk`,
/// thư mục tuỳ biến, ổ đĩa, tệp đám mây), không thì biểu tượng chung theo loại.
pub fn cua_muc(duong: &Path, muc: &loi::MucTep, co: impl Into<Co>) -> Image {
    let loai = loai_cua(Some(duong), &muc.ten, muc.la_thu_muc, muc.thuoc_tinh, muc.ngay_sua.unwrap_or(0));
    lay((loai, co.into()))
}

/// Same as [`cua_muc`] for an item shown in a pane (its path comes from the pane or from the item itself).
/// Như [`cua_muc`] cho một mục đang hiện trong ngăn (đường dẫn lấy từ ngăn hoặc từ chính mục).
pub fn trong_ngan(ngan: &loi::Ngan, muc: &loi::MucTep, co: impl Into<Co>) -> Image {
    let co = co.into();
    match &muc.phu {
        // Screenshot placeholder without a path: type icon only.
        // Mục mẫu khi tự chụp, không có đường dẫn: chỉ biểu tượng loại.
        Some(p) if p.duong.as_os_str().is_empty() => theo_muc(&muc.ten, muc.la_thu_muc, co),
        // Tiles of Home and This PC (known folders, pinned folders, drives): always the item's own
        // Windows icon (Desktop, Downloads… have one), like File Explorer; a handful of items at most.
        // Ô của Trang chủ và Máy này (thư mục quen, thư mục ghim, ổ đĩa): luôn lấy biểu tượng riêng
        // của Windows (Màn hình nền, Tải về… có biểu tượng riêng), như File Explorer; nhiều nhất vài mục.
        Some(p) if muc.la_thu_muc && p.ky_hieu >= 0 => lay((Loai::Duong(p.duong.clone(), 0), co)),
        Some(p) => cua_muc(&p.duong, muc, co),
        None => cua_muc(&ngan.duong_dan().join(&muc.ten), muc, co),
    }
}

/// The own Windows icon of a navigation entry (Home, This PC, a known folder, a drive…), or
/// `None` while Windows has not answered yet: the caller keeps drawing its glyph meanwhile, and
/// asks again when new icons arrive ([`dat_khi_co`]).
/// Biểu tượng riêng của Windows cho một mục điều hướng (Trang chủ, Máy này, thư mục quen, ổ đĩa…),
/// hoặc `None` khi Windows chưa trả lời: bên gọi vẫn vẽ ký tự của nó, và hỏi lại khi có thêm
/// biểu tượng mới ([`dat_khi_co`]).
pub fn rieng_cua(duong: &Path) -> Option<Image> {
    if duong.as_os_str().is_empty() {
        return None;
    }
    let k = (Loai::Duong(duong.to_path_buf(), 0), Co::Nho);
    let co_san = DEM.with(|d| d.borrow().get(&k).cloned());
    if co_san.is_none() {
        gui(k);
    }
    co_san
}

fn lay(k: Khoa) -> Image {
    if let Some(hinh) = DEM.with(|d| d.borrow().get(&k).cloned()) {
        return hinh;
    }
    // While an item's own icon is coming, show the type icon (no blank flash).
    // Trong lúc biểu tượng riêng đang về, hiện biểu tượng loại (không chớp trống).
    let tam = match &k.0 {
        Loai::Duong(d, _) => {
            let ten = d.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
            let thay = if d.extension().is_none() && d.parent().is_some() && !ten.contains('.') { Loai::ThuMuc } else { Loai::Duoi(duoi_cua(&ten)) };
            DEM.with(|dm| dm.borrow().get(&(thay, k.1)).cloned())
        }
        _ => None,
    };
    gui(k);
    tam.unwrap_or_default()
}

fn gui(k: Khoa) {
    if THAT_BAI.with(|t| t.borrow().contains(&k)) {
        return;
    }
    if !DANG_CHO.with(|d| d.borrow_mut().insert(k.clone())) {
        return;
    }
    GUI.with(|g| {
        let mut g = g.borrow_mut();
        let gui = g.get_or_insert_with(|| {
            let (gui, nhan) = channel();
            if std::thread::Builder::new().name("bieu_tuong_tep".into()).spawn(move || luong_nen(nhan)).is_err() {
                let (gui2, nhan2) = channel();
                std::thread::spawn(move || luong_nen(nhan2));
                return gui2;
            }
            gui
        });
        let _ = gui.send(k);
    });
}

/// Background thread: receives requests in batches, asks Windows, sends pixels back to the UI thread.
/// Luồng nền: nhận yêu cầu theo lô, hỏi Windows, gửi điểm ảnh về luồng giao diện.
fn luong_nen(nhan: Receiver<Khoa>) {
    // SAFETY: initializes COM for this thread (SHGetFileInfoW, SHGetImageList need it), once.
    // SAFETY: khởi tạo COM cho luồng này (SHGetFileInfoW, SHGetImageList cần), một lần.
    unsafe {
        windows_sys::Win32::System::Com::CoInitializeEx(
            std::ptr::null(),
            windows_sys::Win32::System::Com::COINIT_APARTMENTTHREADED as u32,
        );
    }
    while let Ok(dau) = nhan.recv() {
        let mut lo = vec![dau];
        lo.extend(nhan.try_iter());
        // Type icons first (one answer serves many rows), then per-item icons.
        // Biểu tượng loại trước (một lần hỏi dùng cho nhiều hàng), rồi tới biểu tượng từng mục.
        lo.sort_by_key(|(loai, _)| matches!(loai, Loai::Duong(..)));
        for phan in lo.chunks(64) {
            let ket_qua: Vec<(Khoa, Option<DiemAnh>)> = phan
                .iter()
                .map(|k| {
                    let (lon, px) = (k.1 != Co::Nho, px_lon(k.1));
                    let diem = match &k.0 {
                        Loai::Duoi(duoi) => hicon::lay_he_thong(NguonBieuTuong::Duoi { duoi, la_thu_muc: false }, lon, px),
                        Loai::ThuMuc => hicon::lay_he_thong(NguonBieuTuong::Duoi { duoi: "", la_thu_muc: true }, lon, px),
                        Loai::Duong(d, _) => hicon::lay_he_thong(NguonBieuTuong::Duong(d), lon, px),
                    }
                    // Older Windows without the image lists: the plain SHGetFileInfoW path.
                    // Windows cũ không có danh sách hình: đường SHGetFileInfoW thường.
                    .or_else(|| match &k.0 {
                        Loai::Duoi(duoi) => hicon::lay(duoi, false, lon),
                        Loai::ThuMuc => hicon::lay("", true, lon),
                        Loai::Duong(..) => None,
                    });
                    (k.clone(), diem)
                })
                .collect();
            let _ = slint::invoke_from_event_loop(move || nhan_ket_qua(ket_qua));
        }
    }
}

fn nhan_ket_qua(ket_qua: Vec<(Khoa, Option<DiemAnh>)>) {
    let mut co_moi = false;
    DEM.with(|d| {
        let mut d = d.borrow_mut();
        if d.len() > TOI_DA_THEO_DUONG {
            d.retain(|(loai, _), _| !matches!(loai, Loai::Duong(..)));
        }
        DANG_CHO.with(|c| {
            let mut c = c.borrow_mut();
            THAT_BAI.with(|tb| {
                let mut tb = tb.borrow_mut();
                for (k, diem) in ket_qua {
                    c.remove(&k);
                    match diem {
                        Some(diem) => {
                            d.insert(k, Image::from_rgba8(diem));
                            co_moi = true;
                        }
                        // Windows had no answer: per-item falls back to the type icon; never cache an empty
                        // image for a type (it would stay blank until restart).
                        // Windows không trả lời: theo mục thì về biểu tượng loại; không bao giờ lưu hình trống
                        // cho một loại (sẽ trống mãi tới khi mở lại).
                        // (A virtual location, "::{CLSID}", has no type icon: its caller keeps its glyph.)
                        // (Vị trí ảo, "::{CLSID}", không có biểu tượng loại: bên gọi giữ ký tự của nó.)
                        None => {
                            let mut da_thay = false;
                            if let Some(duong) = match &k.0 {
                                Loai::Duong(duong, _) if !duong.as_os_str().to_string_lossy().starts_with("::") => Some(duong),
                                _ => None,
                            } {
                                let ten = duong.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
                                let thay = (Loai::Duoi(duoi_cua(&ten)), k.1);
                                if let Some(h) = d.get(&thay).cloned() {
                                    d.insert(k.clone(), h);
                                    co_moi = true;
                                    da_thay = true;
                                }
                            }
                            if !da_thay {
                                if tb.len() > TOI_DA_THEO_DUONG {
                                    tb.retain(|(loai, _)| !matches!(loai, Loai::Duong(..)));
                                }
                                tb.insert(k);
                            }
                        }
                    }
                }
            });
        });
    });
    if co_moi {
        let viec = KHI_CO.with(|k| k.borrow().clone());
        if let Some(viec) = viec {
            viec();
        }
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn chon_bieu_tuong_rieng_hay_theo_loai() {
        let d = Path::new(r"C:\a\b.exe");
        assert!(matches!(loai_cua(Some(d), "b.exe", false, 0, 1), Loai::Duong(..)));
        assert!(matches!(loai_cua(Some(Path::new(r"C:\a\x.LNK")), "x.LNK", false, 0, 1), Loai::Duong(..)));
        assert_eq!(loai_cua(Some(Path::new(r"C:\a\b.docx")), "b.docx", false, 0x20, 1), Loai::Duoi("docx".into()));
        assert_eq!(loai_cua(Some(Path::new(r"C:\a\thu")), "thu", true, 0x10, 1), Loai::ThuMuc);
        // Customized folder (read-only attribute), drive root, cloud placeholder.
        // Thư mục tuỳ biến (thuộc tính chỉ đọc), gốc ổ đĩa, tệp giữ chỗ đám mây.
        assert!(matches!(loai_cua(Some(Path::new(r"C:\a\thu")), "thu", true, 0x11, 1), Loai::Duong(..)));
        assert!(matches!(loai_cua(Some(Path::new(r"D:\")), "D:", true, 0x10, 0), Loai::Duong(..)));
        assert!(matches!(loai_cua(Some(Path::new(r"C:\a\b.docx")), "b.docx", false, 0x0040_0000, 1), Loai::Duong(..)));
        // No path: always by type.
        // Không có đường dẫn: luôn theo loại.
        assert_eq!(loai_cua(None, "b.exe", false, 0, 0), Loai::Duoi("exe".into()));
    }
}
