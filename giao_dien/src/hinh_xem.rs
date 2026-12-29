//! Preview images (crate `xem_truoc`): ONE `KhoXemTruoc` for the whole app.
//!
//! - The store opens on a background thread after the first frame (does not slow startup).
//! - "Large icons" view: opening a folder takes the 96 images already in the store right away
//!   (`lay_ngay_nhieu`, synchronous), requests the missing ones in the background (`yeu_cau`,
//!   High priority for the top of the list), then `huy_truoc` to drop the old folder's work.
//! - "Preview" pane: the 256 image of the selected file (taken right away, otherwise
//!   requested at High priority).
//! - Results arrive on the store's background thread: converted to a pixel buffer right
//!   there, moved to the UI thread via `invoke_from_event_loop`, filtered by batch
//!   and by the pending list, many results merged into one redraw.
//! Hình xem trước (crate `xem_truoc`): MỘT `KhoXemTruoc` cho cả ứng dụng.
//!
//! - Kho mở ở luồng nền sau khung hình đầu (không làm chậm khởi động).
//! - Kiểu "Hình lớn": mở thư mục thì lấy ngay từ kho các hình 96 đã có
//!   (`lay_ngay_nhieu`, đồng bộ), phần còn thiếu xin tạo ở nền (`yeu_cau`,
//!   ưu tiên Cao cho đầu danh sách), rồi `huy_truoc` để bỏ việc của thư mục cũ.
//! - Khung "Xem trước": hình 256 của tệp đang chọn (lấy ngay, không có thì
//!   xin tạo ưu tiên Cao).
//! - Kết quả về trên luồng nền của kho: đổi thành bộ đệm điểm ảnh ngay tại
//!   đó, chuyển về luồng giao diện bằng `invoke_from_event_loop`, lọc theo lô
//!   và theo danh sách đang chờ, gộp nhiều kết quả thành một lần vẽ lại.

use loi::{MucTep, TrangThai};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer, Timer, TimerMode};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use xem_truoc::{CauHinh, HinhXong, KetQuaHinh, KhoXemTruoc, Nguon, UuTien, CO_LON, CO_NHO};

/// Number of 256 images kept in memory (preview pane).
/// Số hình 256 giữ trong bộ nhớ (khung xem trước).
const GIU_LON: usize = 16;
/// Number of files at the top of the list requested at High priority (visible on screen).
/// Số tệp đầu danh sách được xin ưu tiên Cao (đang thấy trên màn hình).
const SO_UU_TIEN_CAO: usize = 64;
/// At most this many 256 images loaded for the extra large icons grid.
/// Lưới biểu tượng rất lớn nạp tối đa chừng này hình 256.
const TOI_DA_256: usize = 400;
/// Images kept in memory for search results (asked for as rows come into view), and how long to
/// gather rows before asking.
/// Số hình giữ trong bộ nhớ cho kết quả tìm (xin khi hàng vào tầm nhìn), và thời gian gom các hàng
/// trước khi xin.
const GIU_TIM: usize = 400;
const GOM_TIM: Duration = Duration::from_millis(30);
/// Store sizes the sharp preview image is made from (the smallest one covering the box).
/// Các cỡ kho để làm hình xem trước nét (cỡ nhỏ nhất phủ đủ ô).
const CO_NET: [u32; 3] = [512, 1024, 2048];
/// Number of sharp preview images kept in memory.
/// Số hình xem trước nét giữ trong bộ nhớ.
const GIU_NET: usize = 6;
/// Pane being resized: make the sharp image once the width settles.
/// Đang kéo rộng hẹp khung: chờ đứng yên mới làm hình nét.
const CHO_O_XEM: Duration = Duration::from_millis(150);
/// Preview box in physical pixels (read by the store's threads).
/// Ô xem trước theo điểm thật (luồng của kho đọc).
static O_XEM: Mutex<(u32, u32)> = Mutex::new((0, 0));
/// Height of the same box for documents (they may be taller than pictures).
/// Chiều cao của ô đó cho tài liệu (được cao hơn ảnh).
static CAO_TAI_LIEU: Mutex<u32> = Mutex::new(0);

/// Box for a document page, in physical pixels. / Ô cho một trang tài liệu, theo điểm thật.
pub fn o_tai_lieu() -> (u32, u32) {
    (o_xem().0, CAO_TAI_LIEU.lock().map(|c| *c).unwrap_or_default())
}

fn o_xem() -> (u32, u32) {
    O_XEM.lock().map(|o| *o).unwrap_or_default()
}
/// A file that was busy (still being written, locked) is tried again after these waits; the count
/// starts over whenever the list changes or is refreshed.
/// Tệp đang bận (còn đang ghi, bị khoá) được thử lại sau các khoảng chờ này; đếm lại từ đầu mỗi khi
/// danh sách đổi hay được làm mới.
const CHO_THU_LAI: [u64; 5] = [600, 1200, 2500, 5000, 10_000];
/// More remembered file versions than this: forget those not on screen.
/// Nhớ quá ngần này phiên bản tệp thì quên những tệp không còn trên màn hình.
const TOI_DA_DAU: usize = 60_000;
/// Merges results arriving close together into one redraw.
/// Gộp các kết quả về gần nhau thành một lần vẽ lại.
const GOP_VE: Duration = Duration::from_millis(40);

/// A result already moved to the UI thread.
/// Một kết quả đã chuyển về luồng giao diện.
struct Ve {
    lo: u64,
    khoa: String,
    co: u32,
    /// Box the image was fitted to (sharp preview only).
    /// Ô mà hình được thu vừa (chỉ hình xem trước nét).
    o: (u32, u32),
    bo_dem: Option<SharedPixelBuffer<Rgba8Pixel>>,
    /// The file type really has no image (remembered in the store).
    /// Loại tệp thật sự không có hình (đã ghi nhớ trong kho).
    khong_co: bool,
    /// Transient error (file locked...): not remembered, request again later.
    /// Lỗi nhất thời (tệp bị khoá...): không ghi nhớ, xin lại sau.
    tam_loi: bool,
}

/// Measurements for self-measure mode.
/// Số đo cho chế độ tự đo.
#[derive(Default, Clone)]
pub struct SoDo {
    /// Last grid load: file count, number taken right away from the store, ms to take them, number newly generated, ms until all images present.
    /// Lần nạp lưới gần nhất: số tệp, số lấy ngay từ kho, ms lấy ngay, số tạo mới, ms tới khi đủ hình.
    pub luoi_so: usize,
    pub luoi_tu_kho: usize,
    pub luoi_ms_lay_ngay: f64,
    pub luoi_tao: usize,
    pub luoi_ms_xong: Option<f64>,
    /// Last 256 image: ms from selection to image ready; whether it was taken right away from the store.
    /// Hình 256 gần nhất: ms từ lúc chọn tới lúc có hình; có lấy ngay từ kho không.
    pub lon_ms: Option<f64>,
    pub lon_tu_kho: bool,
}

#[derive(Default)]
struct TrangThaiHinh {
    kho: Option<Arc<KhoXemTruoc>>,
    /// Message when there is no store (off in self-test mode, store failed to open...).
    /// Câu báo khi không có kho (tắt ở chế độ tự thử, lỗi mở kho...).
    vi_sao_khong_kho: Option<String>,
    nho: HashMap<String, Image>,
    lon: HashMap<String, Image>,
    thu_tu_lon: VecDeque<String>,
    /// Sharp preview images: (file, box they fit, image), newest last.
    /// Hình xem trước nét: (tệp, ô nó vừa, hình), mới nhất ở cuối.
    net: VecDeque<(String, (u32, u32), Image)>,
    /// Known to have no image (per size).
    /// Đã biết là không có hình (theo cỡ).
    khong: HashSet<(String, u32)>,
    /// Transient error on the previous attempt: do not request again until the folder changes.
    /// Lỗi nhất thời ở lần thử trước: không xin lại tới khi đổi thư mục.
    tam_loi: HashSet<(String, u32)>,
    /// Version of each file (modified date, size) its images were asked for: when it changes, every
    /// image and "no image" of the old version is out of date.
    /// Phiên bản (ngày sửa, kích thước) của từng tệp lúc xin hình: đổi thì mọi hình và ghi nhớ
    /// "không có hình" của bản cũ đều hết đúng.
    dau: HashMap<String, (i64, u64)>,
    /// Grid images made from an older version, kept on screen until the new one arrives.
    /// Hình lưới làm từ bản cũ của tệp, giữ trên màn hình tới khi có hình mới.
    cu: HashSet<String>,
    /// Retries done for busy files, and the last file asked for by the preview pane.
    /// Số lần đã thử lại cho tệp bận, và tệp mà khung xem trước xin gần nhất.
    lan_thu: usize,
    tep_lon: String,
    /// Awaiting a result.
    /// Đang chờ kết quả.
    dang_xin: HashSet<(String, u32)>,
    /// Batch of the last grid load: 96 results from an older batch that are no longer
    /// in the pending list are dropped.
    /// Lô của lần nạp lưới gần nhất: kết quả 96 của lô cũ hơn mà không còn
    /// trong danh sách chờ thì bỏ.
    moc_nho: u64,
    /// Folder and item count of the last grid load.
    /// Thư mục và số mục của lần nạp lưới gần nhất.
    khoa_nap: String,
    /// Search result images: files whose rows were just drawn without one, and the files loaded that
    /// way (oldest first).
    /// Hình của kết quả tìm: các tệp mà hàng vừa vẽ còn thiếu hình, và các tệp đã nạp theo cách đó
    /// (cũ nhất trước).
    can_tim: Vec<(PathBuf, i64, u64)>,
    thu_tu_tim: VecDeque<String>,
    nap_luc: Option<Instant>,
    lon_xin: Option<(String, Instant)>,
    so_do: SoDo,
    cho_ve: bool,
}

thread_local! {
    static TT: RefCell<TrangThaiHinh> = RefCell::new(TrangThaiHinh::default());
    static HEN_VE: Timer = Timer::default();
    static HEN_MO: Timer = Timer::default();
    static HEN_O_XEM: Timer = Timer::default();
    static HEN_THU: Timer = Timer::default();
    static HEN_TIM: Timer = Timer::default();
    static LUOI: Cell<bool> = const { Cell::new(false) };
    static CHI_BIEU_TUONG: Cell<bool> = const { Cell::new(false) };
    static CO_LUOI: Cell<u32> = const { Cell::new(CO_NHO) };
    static KHI_DOI: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
}

/// Path matching key, normalized the same way as the store (`tuyet_doi` then lowercase).
/// Khoá so khớp đường dẫn, giống cách kho chuẩn hoá (`tuyet_doi` rồi chữ thường).
fn khoa(p: &Path) -> String {
    std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy().replace('/', "\\").to_lowercase()
}

fn anh(h: &xem_truoc::Hinh) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&h.rgba, h.rong, h.cao))
}

/// Sets the callback invoked when new images arrive (redraws the list and the preview pane).
/// Đặt việc gọi khi có hình mới (vẽ lại danh sách và khung xem trước).
pub fn dat_khi_doi(viec: Rc<dyn Fn()>) {
    KHI_DOI.with(|k| *k.borrow_mut() = Some(viec));
}

/// Opens the store on a background thread after `tre` (so the first frame draws first). `None`: this
/// run does not use the store (self-test mode has no data folder).
/// Mở kho ở luồng nền, sau `tre` (để khung hình đầu vẽ trước). `None`: lần
/// chạy này không dùng kho (chế độ tự thử không có thư mục dữ liệu).
pub fn mo(tep_kho: Option<PathBuf>, tre: Duration) {
    let Some(tep_kho) = tep_kho else {
        TT.with(|t| t.borrow_mut().vi_sao_khong_kho = Some(loi::ngon_ngu::tr("Previews are off in this test run", "Hình xem trước tắt ở lần chạy thử này").into()));
        return;
    };
    HEN_MO.with(|h| {
        h.start(TimerMode::SingleShot, tre, move || {
            let tep_kho = tep_kho.clone();
            std::thread::spawn(move || {
                let cau_hinh = CauHinh { duong_dan_kho: Some(tep_kho), ..Default::default() };
                let kq = KhoXemTruoc::mo_voi_ham(cau_hinh, tra_ve).map(Arc::new);
                let _ = slint::invoke_from_event_loop(move || {
                    TT.with(|t| {
                        let mut t = t.borrow_mut();
                        match kq {
                            Ok(kho) => t.kho = Some(kho),
                            Err(e) => t.vi_sao_khong_kho = Some(loi::trf!("Couldn't open the preview store ({e})", "Không mở được kho hình xem trước ({e})")),
                        }
                        // Reload the grid with the freshly opened store.
                        // Nạp lại lưới với kho vừa mở.
                        t.khoa_nap.clear();
                    });
                    goi_ve(true);
                });
            });
        });
    });
}

/// Whether the store is open.
/// Kho đã mở chưa.
pub fn da_mo() -> bool {
    TT.with(|t| t.borrow().kho.is_some())
}

/// Closes the store on exit: waits for in-progress work and flushes the rest to disk.
/// Đóng kho lúc thoát: đợi việc đang làm xong và ghi nốt xuống đĩa.
pub fn dong() {
    let kho = TT.with(|t| t.borrow_mut().kho.take());
    drop(kho);
}

/// The store's callback, runs on the store's background thread: must be fast.
/// Hàm gọi lại của kho, chạy trên luồng nền của kho: phải nhanh.
fn tra_ve(mut h: HinhXong) {
    let mut o = (0, 0);
    if CO_NET.contains(&h.co) {
        o = o_xem();
        if let KetQuaHinh::Co(hinh) = h.ket_qua {
            h.ket_qua = hinh.vua_o(o.0, o.1).map_or(KetQuaHinh::KhongCoHinh, KetQuaHinh::Co);
        }
    }
    let (bo_dem, khong_co) = match &h.ket_qua {
        KetQuaHinh::Co(hinh) => (Some(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&hinh.rgba, hinh.rong, hinh.cao)), false),
        KetQuaHinh::KhongCoHinh => (None, !matches!(h.nguon, Nguon::TamLoi | Nguon::KhongTao)),
    };
    let ve = Ve { lo: h.lo.0, khoa: khoa(&h.duong_dan), co: h.co, o, bo_dem, khong_co, tam_loi: h.nguon == Nguon::TamLoi };
    let _ = slint::invoke_from_event_loop(move || nhan(ve));
}

/// Notes the version of a file about to be shown; a different version drops what was made from the
/// old one (the grid image stays until its replacement arrives).
/// Ghi phiên bản của tệp sắp hiện; khác bản trước thì bỏ những gì làm từ bản cũ (hình lưới vẫn giữ
/// tới khi có hình thay).
fn ghi_dau(t: &mut TrangThaiHinh, k: &str, dau: (i64, u64)) {
    if t.dau.get(k) == Some(&dau) {
        return;
    }
    t.dau.insert(k.to_string(), dau);
    if t.nho.contains_key(k) {
        t.cu.insert(k.to_string());
    }
    if t.lon.remove(k).is_some() {
        t.thu_tu_lon.retain(|x| x != k);
    }
    t.net.retain(|(x, _, _)| x != k);
    if !t.khong.is_empty() {
        let mut khoa_co = (k.to_string(), 0);
        for co in [CO_NHO, 144, 192, CO_LON].into_iter().chain(CO_NET) {
            khoa_co.1 = co;
            t.khong.remove(&khoa_co);
        }
    }
}

/// A file was busy: try again shortly (without waiting for the user to refresh).
/// Có tệp đang bận: lát nữa thử lại (không đợi người dùng làm mới).
fn hen_thu_lai() {
    let Some(cho) = TT.with(|t| CHO_THU_LAI.get(t.borrow().lan_thu).copied()) else { return };
    HEN_THU.with(|h| {
        if !h.running() {
            h.start(TimerMode::SingleShot, Duration::from_millis(cho), thu_lai);
        }
    });
}

fn thu_lai() {
    let co = co_luoi();
    let (kho, ds) = TT.with(|t| {
        let mut t = t.borrow_mut();
        t.lan_thu += 1;
        let ban = std::mem::take(&mut t.tam_loi);
        let ds: Vec<String> = ban.into_iter().filter(|(_, c)| *c == co && luoi()).map(|(k, _)| k).collect();
        t.dang_xin.extend(ds.iter().map(|k| (k.clone(), co)));
        (t.kho.clone(), ds)
    });
    if let (Some(kho), false) = (kho, ds.is_empty()) {
        kho.yeu_cau(ds.iter().map(PathBuf::from), co, UuTien::Cao);
    }
    // The preview pane asks for its own image again while redrawing.
    // Khung xem trước tự xin lại hình của nó khi vẽ lại.
    goi_ve(false);
}

fn nhan(ve: Ve) {
    let mut ban = false;
    let can_ve = TT.with(|t| {
        let mut t = t.borrow_mut();
        let k = (ve.khoa.clone(), ve.co);
        // Filter: accept only pending results; 96 results from an old batch (old folder) are dropped.
        // Lọc: chỉ nhận kết quả đang chờ; kết quả 96 của lô cũ (thư mục cũ) thì bỏ.
        let dang_cho = t.dang_xin.remove(&k);
        let co_luoi = co_luoi();
        if !dang_cho && (ve.co != co_luoi || ve.lo < t.moc_nho) {
            return false;
        }
        match ve.bo_dem {
            Some(bo_dem) => {
                let anh = Image::from_rgba8(bo_dem);
                if ve.co == co_luoi && luoi() {
                    t.nho.insert(ve.khoa.clone(), anh.clone());
                    t.cu.remove(&ve.khoa);
                    t.so_do.luoi_tao += 1;
                }
                t.khong.remove(&k);
                if CO_NET.contains(&ve.co) {
                    t.net.retain(|(k, _, _)| *k != ve.khoa);
                    t.net.push_back((ve.khoa.clone(), ve.o, anh));
                    while t.net.len() > GIU_NET {
                        t.net.pop_front();
                    }
                } else if ve.co == CO_LON {
                    them_lon(&mut t, ve.khoa.clone(), anh);
                }
            }
            None if ve.khong_co => {
                if ve.co == co_luoi && t.cu.remove(&ve.khoa) {
                    t.nho.remove(&ve.khoa);
                }
                t.khong.insert(k);
            }
            None if ve.tam_loi => {
                t.tam_loi.insert(k);
                ban = true;
            }
            None => {}
        }
        if ve.co == CO_LON {
            if let Some((kh, luc)) = &t.lon_xin {
                if *kh == ve.khoa {
                    t.so_do.lon_ms = Some(luc.elapsed().as_secs_f64() * 1000.0);
                    t.so_do.lon_tu_kho = false;
                    t.lon_xin = None;
                }
            }
        }
        if ve.co == co_luoi && t.so_do.luoi_ms_xong.is_none() && !t.dang_xin.iter().any(|(_, c)| *c == co_luoi) {
            if let Some(luc) = t.nap_luc {
                t.so_do.luoi_ms_xong = Some(luc.elapsed().as_secs_f64() * 1000.0);
            }
        }
        true
    });
    if ban {
        hen_thu_lai();
    }
    if can_ve {
        goi_ve(false);
    }
}

fn them_lon(t: &mut TrangThaiHinh, k: String, anh: Image) {
    if t.lon.insert(k.clone(), anh).is_none() {
        t.thu_tu_lon.push_back(k);
    }
    while t.thu_tu_lon.len() > GIU_LON {
        if let Some(cu) = t.thu_tu_lon.pop_front() {
            t.lon.remove(&cu);
        }
    }
}

/// Schedules a redraw (merging results that arrive close together). `ngay`: draw on the next event loop turn.
/// Hẹn vẽ lại (gộp các kết quả về sát nhau). `ngay`: vẽ ở vòng sự kiện kế.
pub(crate) fn goi_ve(ngay: bool) {
    let da_hen = TT.with(|t| std::mem::replace(&mut t.borrow_mut().cho_ve, true));
    if da_hen && !ngay {
        return;
    }
    HEN_VE.with(|h| {
        h.start(TimerMode::SingleShot, if ngay { Duration::ZERO } else { GOP_VE }, || {
            TT.with(|t| t.borrow_mut().cho_ve = false);
            let viec = KHI_DOI.with(|k| k.borrow().clone());
            if let Some(viec) = viec {
                viec();
            }
        });
    });
}

/// Toggles the "Large icons" view (the list asks for a 96 image for each tile).
/// Bật tắt kiểu "Hình lớn" (danh sách hỏi hình 96 cho từng ô).
pub fn dat_luoi(bat: bool) {
    LUOI.with(|l| l.set(bat));
    if bat {
        TT.with(|t| t.borrow_mut().khoa_nap.clear());
    }
}

pub fn luoi() -> bool {
    LUOI.with(|l| l.get())
}

/// "Always show icons, never thumbnails" (Settings › Files and folders).
/// "Luôn hiện biểu tượng, không hiện hình thu nhỏ" (Cài đặt › Tệp và thư mục).
pub fn chi_bieu_tuong() -> bool {
    CHI_BIEU_TUONG.with(|c| c.get())
}

pub fn dat_chi_bieu_tuong(bat: bool) {
    CHI_BIEU_TUONG.with(|c| c.set(bat));
}

/// Image size of the grid (`co_theo_ti_le`): 96 for large icons at 100 %, up to 256 for extra
/// large icons on a high-DPI screen.
/// Cỡ hình của lưới (`co_theo_ti_le`): 96 cho biểu tượng lớn ở 100 %, tới 256 cho biểu tượng rất
/// lớn trên màn hình DPI cao.
pub fn co_luoi() -> u32 {
    CO_LUOI.with(|c| c.get())
}

/// Store size for a tile `logic` pixels wide at scale `ti_le`: the smallest of 96, 144, 192, 256
/// that covers its real pixels (a few fixed sizes, so the store is not filled with one per scale).
/// Cỡ kho cho một ô rộng `logic` điểm ở hệ số `ti_le`: cỡ nhỏ nhất trong 96, 144, 192, 256 phủ đủ
/// số điểm ảnh thật của ô (vài cỡ cố định, kho không bị đầy mỗi hệ số một cỡ).
pub fn co_theo_ti_le(logic: f32, ti_le: f32) -> u32 {
    let can = (logic * ti_le).round() as u32;
    [CO_NHO, 144, 192].into_iter().find(|c| *c >= can).unwrap_or(CO_LON)
}

/// Changes the grid image size: images of the old size are dropped and the grid loads again.
/// Đổi cỡ hình của lưới: hình cỡ cũ bị bỏ, lưới nạp lại.
pub fn dat_co_luoi(co: u32) {
    if CO_LUOI.with(|c| c.replace(co)) == co {
        return;
    }
    TT.with(|t| {
        let mut t = t.borrow_mut();
        t.nho.clear();
        t.khoa_nap.clear();
    });
}

/// The grid image of an item (96, or 256 for extra large icons), if available.
/// Hình 96 của một mục cho ô lưới, nếu đã có.
pub fn hinh_nho(thu_muc: &Path, muc: &MucTep) -> Option<Image> {
    if muc.la_thu_muc {
        return None;
    }
    let k = khoa(&thu_muc.join(&muc.ten));
    TT.with(|t| t.borrow().nho.get(&k).cloned())
}

/// Loads 96 images for the visible panes in grid view, when the folder or list
/// changes or is refreshed. Called after every sync; returns immediately if nothing changed.
/// Nạp hình 96 cho các ngăn đang hiện ở kiểu lưới, khi thư mục hoặc danh sách
/// đổi hoặc được làm mới. Gọi sau mỗi lần đồng bộ; không đổi gì thì về ngay.
pub fn nap_luoi(trang_thai: &TrangThai) {
    if !luoi() {
        return;
    }
    let tab = trang_thai.tab_hien();
    let so_ngan = if tab.chia_doi { 2 } else { 1 };
    let mut khoa_nap = String::new();
    let mut co_tim = false;
    for ngan in &tab.ngan[..so_ngan] {
        if ngan.dang_tai() {
            return;
        }
        // Search results ask for their own images as they are drawn (`can_hinh`).
        // Kết quả tìm tự xin hình khi được vẽ (`can_hinh`).
        if ngan.dang_o_tim() {
            co_tim = true;
            khoa_nap.push_str(&format!("{}|tim|", ngan.ma()));
            continue;
        }
        // The rebuild count, not the item count: a refresh, or a temporary file renamed to its final
        // name, changes the list without changing how many items it has.
        // Số lần dựng danh sách, không phải số mục: làm mới, hay tệp tạm được đổi sang tên thật, làm
        // danh sách đổi mà số mục vẫn vậy.
        khoa_nap.push_str(&format!("{}|{}|", ngan.ma(), ngan.lan_dung()));
    }
    let kho = TT.with(|t| {
        let t = t.borrow();
        if t.khoa_nap == khoa_nap {
            None
        } else {
            t.kho.clone()
        }
    });
    let Some(kho) = kho else { return };

    let bat_dau = Instant::now();
    let co = co_luoi();
    // 192 and 256 images take 144 to 256 KB each in memory: those grids load at most `TOI_DA_256`
    // of them (the rest show the large icon).
    // Hình 192 và 256 chiếm 144 tới 256 KB mỗi hình trong bộ nhớ: các lưới đó nạp tối đa
    // `TOI_DA_256` hình (phần còn lại hiện biểu tượng lớn).
    let toi_da = if co > 144 { TOI_DA_256 } else { usize::MAX };
    let mut ds: Vec<(PathBuf, i64, u64)> = Vec::new();
    for ngan in tab.ngan[..so_ngan].iter().filter(|n| !n.dang_o_tim() && !crate::thiet_bi::la(n.duong_dan())) {
        // Folders of a real folder show their first picture (`dai_dien`): asked on its background
        // thread, loaded here once found.
        // Thư mục con của một thư mục thật hiện ảnh đầu tiên của nó (`dai_dien`): hỏi ở luồng nền
        // của nó, nạp ở đây khi đã tìm thấy.
        let co_dai_dien = ngan.vi_tri_ao().is_none();
        for i in 0..ngan.so_hien() {
            if ds.len() >= toi_da {
                break;
            }
            let Some(m) = ngan.muc_hien(i) else { continue };
            let thu_muc = ngan.thu_muc_cua(m);
            let k = if m.la_thu_muc { co_dai_dien.then(|| crate::dai_dien::cua(&thu_muc, m)).flatten() } else { xem_truoc::khoa_muc(&thu_muc, m) };
            if let Some(k) = k {
                ds.push(k);
            }
        }
    }
    let cac_khoa: Vec<String> = ds.iter().map(|(p, _, _)| khoa(p)).collect();

    TT.with(|t| {
        let mut t = t.borrow_mut();
        t.khoa_nap = khoa_nap;
        for (k, (_, ngay, kich)) in cac_khoa.iter().zip(&ds) {
            ghi_dau(&mut t, k, (*ngay, *kich));
        }
        if !co_tim {
            t.thu_tu_tim.clear();
            t.can_tim.clear();
        }
        let cua_tim: Vec<String> = t.thu_tu_tim.iter().cloned().collect();
        let can: HashSet<&String> = cac_khoa.iter().chain(&cua_tim).collect();
        t.nho.retain(|k, _| can.contains(k));
        t.cu.retain(|k| can.contains(k));
        if t.dau.len() > TOI_DA_DAU.max(2 * can.len()) {
            let TrangThaiHinh { dau, lon, khong, .. } = &mut *t;
            dau.retain(|k, _| can.contains(k) || lon.contains_key(k));
            khong.retain(|(k, _)| can.contains(k));
        }
        t.lan_thu = 0;
        t.dang_xin.retain(|(_, c)| *c != co);
        t.tam_loi.clear();
    });

    // Take the images already in the store right away (synchronous, about 15 ms for 200 files).
    // Lấy ngay từ kho các hình đã có (đồng bộ, khoảng 15 ms cho 200 tệp).
    let can_lay: Vec<usize> = TT.with(|t| {
        let t = t.borrow();
        let thieu = |k: &String| (!t.nho.contains_key(k) || t.cu.contains(k)) && !t.khong.contains(&(k.clone(), co));
        (0..ds.len()).filter(|&i| thieu(&cac_khoa[i])).collect()
    });
    let hoi: Vec<(PathBuf, i64, u64)> = can_lay.iter().map(|&i| ds[i].clone()).collect();
    let ket_qua = kho.lay_ngay_nhieu(&hoi, co);
    let mut thieu: Vec<usize> = Vec::new();
    let mut tu_kho = 0;
    TT.with(|t| {
        let mut t = t.borrow_mut();
        for (j, kq) in ket_qua.into_iter().enumerate() {
            let i = can_lay[j];
            match kq {
                Some(KetQuaHinh::Co(h)) => {
                    t.nho.insert(cac_khoa[i].clone(), anh(&h));
                    t.cu.remove(&cac_khoa[i]);
                    tu_kho += 1;
                }
                Some(KetQuaHinh::KhongCoHinh) => {
                    if t.cu.remove(&cac_khoa[i]) {
                        t.nho.remove(&cac_khoa[i]);
                    }
                    t.khong.insert((cac_khoa[i].clone(), co));
                    tu_kho += 1;
                }
                None => thieu.push(i),
            }
        }
    });
    let ms_lay_ngay = bat_dau.elapsed().as_secs_f64() * 1000.0;

    // The missing ones: top of the list at High priority, the rest Normal; then drop the
    // pending work of old batches (previous folder).
    // Phần còn thiếu: đầu danh sách ưu tiên Cao, còn lại Thường; rồi bỏ việc
    // còn chờ của các lô cũ (thư mục trước).
    let (dau, sau) = thieu.split_at(thieu.len().min(SO_UU_TIEN_CAO));
    let lo = kho.yeu_cau(dau.iter().map(|&i| &ds[i].0), co, UuTien::Cao);
    if !sau.is_empty() {
        kho.yeu_cau(sau.iter().map(|&i| &ds[i].0), co, UuTien::Thuong);
    }
    kho.huy_truoc(lo);
    // Pending 256 images are cancelled too: request them again in the new batch.
    // Hình 256 đang chờ cũng bị huỷ theo: xin lại ở lô mới.
    let lon_cho: Vec<(String, u32)> = TT.with(|t| t.borrow().dang_xin.iter().filter(|(_, c)| *c == CO_LON || CO_NET.contains(c)).cloned().collect());
    for (k, c) in lon_cho.into_iter().filter(|(_, c)| *c != co) {
        kho.yeu_cau([PathBuf::from(k)], c, UuTien::Cao);
    }

    TT.with(|t| {
        let mut t = t.borrow_mut();
        t.moc_nho = lo.0;
        for &i in &thieu {
            t.dang_xin.insert((cac_khoa[i].clone(), co));
        }
        t.nap_luc = Some(bat_dau);
        t.so_do.luoi_so = ds.len();
        t.so_do.luoi_tu_kho = tu_kho;
        t.so_do.luoi_ms_lay_ngay = ms_lay_ngay;
        t.so_do.luoi_tao = 0;
        t.so_do.luoi_ms_xong = thieu.is_empty().then_some(ms_lay_ngay);
    });
}

/// A search result row is being drawn: asks for its image if there is none yet. Rows drawn together
/// are gathered into one request; a folder uses its first picture. Called while the core state is
/// borrowed, so nothing is redrawn from here.
/// Một hàng kết quả tìm đang được vẽ: xin hình của nó nếu chưa có. Các hàng vẽ cùng lúc gom thành
/// một lần xin; thư mục thì dùng ảnh đầu tiên bên trong. Được gọi lúc lõi đang bị mượn, nên không
/// vẽ lại gì từ đây.
pub fn can_hinh(thu_muc: &Path, muc: &MucTep) {
    if crate::thiet_bi::la(thu_muc) {
        return;
    }
    let tep = if muc.la_thu_muc { crate::dai_dien::cua(thu_muc, muc) } else { xem_truoc::khoa_muc(thu_muc, muc) };
    let Some(tep) = tep else { return };
    let k = khoa(&tep.0);
    let co = co_luoi();
    let thieu = TT.with(|t| {
        let mut t = t.borrow_mut();
        ghi_dau(&mut t, &k, (tep.1, tep.2));
        let khoa_co = (k, co);
        if (t.nho.contains_key(&khoa_co.0) && !t.cu.contains(&khoa_co.0)) || t.khong.contains(&khoa_co) || t.tam_loi.contains(&khoa_co) || t.dang_xin.contains(&khoa_co) {
            return false;
        }
        t.can_tim.push(tep);
        true
    });
    if thieu {
        HEN_TIM.with(|h| {
            if !h.running() {
                h.start(TimerMode::SingleShot, GOM_TIM, nap_tim);
            }
        });
    }
}

/// Loads the images gathered by `can_hinh`: from the store right away, the others made in the background.
/// Nạp các hình `can_hinh` đã gom: có trong kho thì lấy ngay, còn lại tạo ở nền.
fn nap_tim() {
    let co = co_luoi();
    let (kho, mut ds) = TT.with(|t| {
        let mut t = t.borrow_mut();
        (t.kho.clone(), std::mem::take(&mut t.can_tim))
    });
    // The store is not open yet: the rows ask again when it opens (everything is redrawn then).
    // Kho chưa mở: các hàng xin lại khi kho mở (lúc đó mọi thứ được vẽ lại).
    let Some(kho) = kho else { return };
    let mut da = HashSet::new();
    ds.retain(|(p, _, _)| da.insert(khoa(p)));
    if ds.is_empty() || !luoi() {
        return;
    }
    let ket_qua = kho.lay_ngay_nhieu(&ds, co);
    let mut thieu: Vec<&PathBuf> = Vec::new();
    let mut co_moi = false;
    TT.with(|t| {
        let mut t = t.borrow_mut();
        for ((p, _, _), kq) in ds.iter().zip(ket_qua) {
            let k = khoa(p);
            t.thu_tu_tim.retain(|x| *x != k);
            t.thu_tu_tim.push_back(k.clone());
            match kq {
                Some(KetQuaHinh::Co(h)) => {
                    t.cu.remove(&k);
                    t.nho.insert(k, anh(&h));
                    co_moi = true;
                }
                Some(KetQuaHinh::KhongCoHinh) => {
                    if t.cu.remove(&k) {
                        t.nho.remove(&k);
                        co_moi = true;
                    }
                    t.khong.insert((k, co));
                }
                None => {
                    t.dang_xin.insert((k, co));
                    thieu.push(p);
                }
            }
        }
        while t.thu_tu_tim.len() > GIU_TIM {
            if let Some(k) = t.thu_tu_tim.pop_front() {
                t.nho.remove(&k);
                t.cu.remove(&k);
            }
        }
    });
    if !thieu.is_empty() {
        kho.yeu_cau(thieu, co, UuTien::Cao);
    }
    if co_moi {
        goi_ve(true);
    }
}

/// Thumbnail already loaded for a file (a folder's representative picture).
/// Hình thu nhỏ đã nạp của một tệp (ảnh đại diện của thư mục).
pub fn hinh_cua(duong: &Path) -> Option<Image> {
    let k = khoa(duong);
    TT.with(|t| t.borrow().nho.get(&k).cloned())
}

/// A folder's representative picture was just found: the next sync loads the grid again.
/// Vừa tìm thấy ảnh đại diện của một thư mục: lần đồng bộ sau nạp lại lưới.
pub fn nap_lai_luoi() {
    TT.with(|t| t.borrow_mut().khoa_nap.clear());
    goi_ve(false);
}

/// `GD.dat_o_xem`: the preview box changed (physical pixels).
/// `GD.dat_o_xem`: ô xem trước đổi cỡ (điểm thật).
pub fn dat_o_xem(rong: i32, cao: i32, cao_tai_lieu: i32) {
    let o = (rong.clamp(0, 4096) as u32, cao.clamp(0, 4096) as u32);
    let dat = move || {
        if o.0 < 16 || o.1 < 16 {
            return;
        }
        if let Ok(mut x) = O_XEM.lock() {
            *x = o;
        }
        if let Ok(mut x) = CAO_TAI_LIEU.lock() {
            *x = cao_tai_lieu.clamp(16, 4096) as u32;
        }
        // Also when the pane has just been opened (same size): its content is asked for now.
        // Cả khi khung vừa được mở (cùng cỡ): giờ mới xin nội dung.
        goi_ve(false);
    };
    if o_xem() == (0, 0) {
        dat();
    } else {
        HEN_O_XEM.with(|h| h.start(TimerMode::SingleShot, CHO_O_XEM, dat));
    }
}

/// Image for the preview pane: (image, whether there is an image, caption, being generated). The
/// 256 image comes first, then one made for exactly the size of the box.
/// Hình cho khung xem trước: (hình, có hình không, dòng chú, đang tạo). Hình 256 trước, rồi tới
/// hình làm đúng cỡ ô.
fn hinh_lon(thu_muc: &Path, muc: &MucTep, net: bool) -> (Image, bool, String, bool) {
    let (hinh, co_hinh, chu) = hinh_256(thu_muc, muc);
    if !co_hinh {
        let dang_tao = xem_truoc::khoa_muc(thu_muc, muc).is_some_and(|(d, _, _)| TT.with(|t| t.borrow().dang_xin.contains(&(khoa(&d), CO_LON))));
        return (hinh, false, chu, dang_tao);
    }
    let net = xem_truoc::khoa_muc(thu_muc, muc).filter(|_| net).and_then(|(d, _, _)| hinh_net(&d, &hinh));
    (net.unwrap_or(hinh), true, chu, false)
}

/// Preview pane content of one item: picture, document page, text or list. `hien`: the pane is open.
/// Nội dung khung xem trước của một mục: hình, trang tài liệu, chữ hay danh sách. `hien`: khung đang mở.
pub fn xem_mot(duong: &Path, muc: &MucTep, hien: bool) -> crate::XemTruocGD {
    use crate::noi_dung_xem as nd;
    // On a phone: nothing is downloaded just to preview it.
    // Trên điện thoại: không tải tệp về chỉ để xem trước.
    if crate::thiet_bi::la(duong) {
        return crate::XemTruocGD { co_chon: true, so_chon: 1, ..Default::default() };
    }
    let thu_muc = duong.parent().unwrap_or(duong);
    let (mut hinh, mut co_hinh, mut chu_hinh, mut dang_tao) = Default::default();
    let co_trang = !muc.la_thu_muc && xem_truoc::co_trang(duong);
    let hien_chu = hien && nd::hien_chu(duong, muc);
    if !hien_chu {
        // Document pages come at full size from `noi_dung_xem`: the small picture is enough meanwhile.
        // Trang tài liệu cỡ đủ lấy từ `noi_dung_xem`: trong lúc chờ, hình nhỏ là đủ.
        (hinh, co_hinh, chu_hinh, dang_tao) = hinh_lon(thu_muc, muc, !co_trang);
    }
    let mut xem = crate::XemTruocGD { co_chon: true, so_chon: 1, tai_lieu: co_trang, ..Default::default() };
    if hien {
        let n = nd::cua(duong, muc, !co_hinh && !dang_tao);
        if let Some(h) = n.hinh {
            (hinh, co_hinh) = (h, true);
        }
        xem.trang = n.trang;
        xem.so_trang = n.so_trang;
        xem.ten_trang = n.ten_trang;
        xem.chu = n.chu;
        xem.cac_muc = n.cac;
        xem.chu_them = n.chu_them;
    }
    xem.hinh = hinh;
    xem.co_hinh = co_hinh;
    xem.chu_hinh = chu_hinh.into();
    xem.dang_tao = dang_tao || (hien_chu && xem.chu.is_empty());
    xem
}

/// The sharp image of a file; asks for it when the one at hand was made for another box.
/// Hình nét của một tệp; hình đang có làm cho ô cỡ khác thì xin lại.
fn hinh_net(duong: &Path, nho: &Image) -> Option<Image> {
    let o = o_xem();
    if o.0 == 0 {
        return None;
    }
    let k = khoa(duong);
    TT.with(|t| {
        let mut t = t.borrow_mut();
        let co_san = t.net.iter().find(|(x, _, _)| *x == k).map(|(_, o, h)| (*o, h.clone()));
        if co_san.as_ref().is_some_and(|(x, _)| *x == o) {
            return co_san.map(|(_, h)| h);
        }
        let s = nho.size();
        let canh = xem_truoc::canh_vua_o((s.width, s.height), o);
        let co = CO_NET.into_iter().find(|c| *c >= canh).unwrap_or(CO_NET[CO_NET.len() - 1]);
        let khoa_co = (k, co);
        if !t.khong.contains(&khoa_co) && !t.tam_loi.contains(&khoa_co) && !t.dang_xin.contains(&khoa_co) {
            if let Some(kho) = t.kho.clone() {
                kho.yeu_cau([duong], co, UuTien::Cao);
                t.dang_xin.insert(khoa_co);
            }
        }
        co_san.map(|(_, h)| h)
    })
}

/// 256 image of a file: (image, whether there is an image, caption).
/// Hình 256 của một tệp: (hình, có hình không, dòng chú).
fn hinh_256(thu_muc: &Path, muc: &MucTep) -> (Image, bool, String) {
    if muc.la_thu_muc {
        return (Image::default(), false, loi::ngon_ngu::tr("Folder", "Thư mục").into());
    }
    let Some((duong, ngay_sua, kich_thuoc)) = xem_truoc::khoa_muc(thu_muc, muc) else {
        return (Image::default(), false, loi::ngon_ngu::tr("Couldn't read the file's modified date", "Không đọc được ngày sửa của tệp").into());
    };
    let k = khoa(&duong);
    TT.with(|t| {
        let mut t = t.borrow_mut();
        ghi_dau(&mut t, &k, (ngay_sua, kich_thuoc));
        if t.tep_lon != k {
            t.tep_lon = k.clone();
            t.lan_thu = 0;
        }
        if let Some(anh) = t.lon.get(&k) {
            return (anh.clone(), true, String::new());
        }
        let khoa_co = (k.clone(), CO_LON);
        if t.khong.contains(&khoa_co) {
            return (Image::default(), false, loi::ngon_ngu::tr("No preview for this file type", "Loại tệp này không có hình xem trước").into());
        }
        if t.tam_loi.contains(&khoa_co) {
            return (Image::default(), false, loi::ngon_ngu::tr("The file is busy (locked); couldn't make a preview yet", "Tệp đang bận (bị khoá), chưa tạo được hình").into());
        }
        let Some(kho) = t.kho.clone() else {
            let cau = t.vi_sao_khong_kho.clone().unwrap_or_else(|| loi::ngon_ngu::tr("Opening the preview store…", "Đang mở kho hình xem trước…").into());
            return (Image::default(), false, cau);
        };
        if t.dang_xin.contains(&khoa_co) {
            return (Image::default(), false, loi::ngon_ngu::tr("Generating preview…", "Đang tạo hình xem trước…").into());
        }
        let bat_dau = Instant::now();
        match kho.lay_ngay(&duong, ngay_sua, kich_thuoc, CO_LON) {
            Some(KetQuaHinh::Co(h)) => {
                let anh = anh(&h);
                them_lon(&mut t, k, anh.clone());
                t.so_do.lon_ms = Some(bat_dau.elapsed().as_secs_f64() * 1000.0);
                t.so_do.lon_tu_kho = true;
                (anh, true, String::new())
            }
            Some(KetQuaHinh::KhongCoHinh) => {
                t.khong.insert(khoa_co);
                (Image::default(), false, loi::ngon_ngu::tr("No preview for this file type", "Loại tệp này không có hình xem trước").into())
            }
            None => {
                kho.yeu_cau([&duong], CO_LON, UuTien::Cao);
                t.dang_xin.insert(khoa_co);
                t.lon_xin = Some((k, bat_dau));
                t.so_do.lon_ms = None;
                (Image::default(), false, loi::ngon_ngu::tr("Generating preview…", "Đang tạo hình xem trước…").into())
            }
        }
    })
}

/// Latest measurements (for self-measure mode).
/// Số đo gần nhất (cho chế độ tự đo).
pub fn so_do() -> SoDo {
    TT.with(|t| t.borrow().so_do.clone())
}

/// Grid images held in memory right now.
/// Số hình lưới đang giữ trong bộ nhớ.
pub fn so_hinh_nho() -> usize {
    TT.with(|t| t.borrow().nho.len())
}

/// Whether any images are still pending (per size).
/// Còn hình nào đang chờ không (theo cỡ).
pub fn con_cho(co: u32) -> usize {
    TT.with(|t| t.borrow().dang_xin.iter().filter(|(_, c)| *c == co).count())
}

/// Store statistics (image count, "no image" count) if open.
/// Thống kê kho (số hình, số "không có hình") nếu đã mở.
pub fn thong_ke() -> Option<xem_truoc::ThongKeKho> {
    let kho = TT.with(|t| t.borrow().kho.clone())?;
    Some(kho.thong_ke())
}

/// Waits for the store to finish writing everything to disk (used before measuring a reopen).
/// Đợi kho ghi xong hết xuống đĩa (dùng trước khi đo lần mở lại).
pub fn cho_ranh(toi_da: Duration) -> bool {
    match TT.with(|t| t.borrow().kho.clone()) {
        Some(kho) => kho.cho_ranh(toi_da),
        None => false,
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn co_luoi_theo_ti_le() {
        assert_eq!(co_theo_ti_le(96.0, 1.0), CO_NHO);
        assert_eq!(co_theo_ti_le(96.0, 1.25), 144);
        assert_eq!(co_theo_ti_le(96.0, 1.5), 144);
        assert_eq!(co_theo_ti_le(96.0, 2.0), 192);
        assert_eq!(co_theo_ti_le(192.0, 1.0), 192);
        assert_eq!(co_theo_ti_le(192.0, 1.5), CO_LON);
    }
}
