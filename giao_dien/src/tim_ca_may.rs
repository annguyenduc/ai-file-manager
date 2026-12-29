//! Whole-PC search (crate `tim`): the second mode of the search box.
//!
//! - The index is opened only when the user first switches to "Whole PC" in the session
//!   (not opened at startup). The first time on a drive it must build the index (drive C:
//!   about 15 seconds): the left pane shows progress, then searches again automatically.
//! - Defaults to drive C: only; other drives are enabled in the settings panel (saved in `cai_dat.txt`
//!   in the data folder). The `--goc-tim` flag overrides settings (for testing on one folder).
//! - Results show in the left pane, with an extra "Location" column. Opening a result: a file goes
//!   to its containing folder with the file preselected; a folder opens that folder.
//! - Fast index: if the elevated process `quanlytep_chimuc.exe` (installed by the
//!   installer, run by a logon task) answers over a named pipe, the C: drive part
//!   is searched through it (`tim::ong_chi_muc`) and the normal-privilege index only handles the other
//!   drives. If it is absent, not ready or fails midway, quietly fall back to the
//!   normal-privilege index as before. All pipe queries run on a background thread; only
//!   one search runs at a time, queries typed meanwhile wait their turn (only the newest).
//!   Status shows in the drive menu and the status bar.
//! Tìm cả máy (crate `tim`): chế độ thứ hai của ô tìm.
//!
//! - Chỉ mục chỉ mở khi người dùng chuyển sang "Cả máy" lần đầu trong phiên
//!   (không mở lúc khởi động). Lần đầu trên một ổ phải lập chỉ mục (ổ C:
//!   khoảng 15 giây): ngăn trái hiện tiến độ, xong thì tự tìm lại.
//! - Mặc định chỉ ổ C:; ổ khác bật trong bảng cài đặt (lưu ở `cai_dat.txt`
//!   của thư mục dữ liệu). Cờ `--goc-tim` thay cài đặt (để thử trên một thư mục).
//! - Kết quả hiện ở ngăn trái, thêm cột "Vị trí". Mở một kết quả: tệp thì đi
//!   tới thư mục chứa nó và chọn sẵn tệp; thư mục thì vào thư mục đó.
//! - Chỉ mục nhanh: nếu tiến trình quyền cao `quanlytep_chimuc.exe` (cài bằng
//!   bộ cài, chạy bằng tác vụ lúc đăng nhập) trả lời qua ống có tên, phần ổ C:
//!   tìm qua nó (`tim::ong_chi_muc`) và chỉ mục quyền thường chỉ còn lo các ổ
//!   khác. Không có, chưa sẵn sàng hay hỏng giữa chừng thì lặng lẽ quay về chỉ
//!   mục quyền thường như trước. Mọi lần hỏi ống đều ở luồng nền; mỗi lúc chỉ
//!   một lần tìm chạy, câu gõ thêm trong lúc đó chờ lượt (chỉ câu mới nhất).
//!   Trạng thái hiện ở bảng chọn ổ và thanh trạng thái.

use crate::dieu_khien::BoDieuKhien;
use crate::{bieu_tuong_tep, du_lieu, hinh_xem, CuaSo, HangTep, NganGD, OTimGD, XemTruocGD, GD};
use loi::ngon_ngu::tr;
use loi::{dinh_dang, MucTep};
use slint::{ComponentHandle, Model, ModelNotify, ModelRc, ModelTracker, SharedString, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tim::{CauHinh, ChiMuc, TrangThai};

/// Maximum number of results shown.
/// Số kết quả tối đa hiện ra.
const GIOI_HAN: usize = 300;
/// How long after typing stops before searching.
/// Gõ xong bao lâu thì tìm.
const CHO_GO: Duration = Duration::from_millis(120);
/// Polling interval for indexing progress.
/// Chu kỳ xem tiến độ lập chỉ mục.
const CHU_KY_THEO_DOI: Duration = Duration::from_millis(250);
/// Interval for re-querying the fast index while it is not ready (in Whole PC mode).
/// Chu kỳ hỏi lại chỉ mục nhanh khi nó chưa sẵn sàng (đang ở chế độ Cả máy).
const CHU_KY_HOI_NHANH: Duration = Duration::from_secs(5);
/// Drive indexed by the fast index (the task runs `--o C:`).
/// Ổ mà chỉ mục nhanh lập (tác vụ chạy `--o C:`).
const O_NHANH: &str = "C:";

/// Fast index (elevated process) as of the last query.
/// Chỉ mục nhanh (tiến trình quyền cao) theo lần hỏi gần nhất.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Nhanh {
    #[default]
    ChuaHoi,
    KhongCo,
    DangLap,
    SanSang,
}

impl Nhanh {
    pub fn chu(self) -> &'static str {
        match self {
            Nhanh::ChuaHoi => tr("checking", "đang kiểm tra"),
            Nhanh::KhongCo => tr("not available", "không có"),
            Nhanh::DangLap => tr("building", "đang lập"),
            Nhanh::SanSang => tr("ready", "sẵn sàng"),
        }
    }

    /// Text for the drive menu.
    /// Câu cho bảng chọn ổ.
    fn cau_bang(self) -> String {
        let them = match self {
            Nhanh::ChuaHoi => "",
            Nhanh::KhongCo => tr(" Drive C: is searched with the regular index.", " Ổ C: tìm bằng chỉ mục thường."),
            Nhanh::DangLap => tr(" Meanwhile, drive C: is searched with the regular index.", " Trong lúc chờ, ổ C: tìm bằng chỉ mục thường."),
            Nhanh::SanSang => tr(" Drive C: is searched through the fast index.", " Ổ C: tìm qua chỉ mục nhanh."),
        };
        loi::trf!("Fast index: {}.{them}", "Chỉ mục nhanh: {}.{them}", self.chu())
    }
}

/// Reads the fast index's status reply.
/// Đọc trả lời trạng thái của chỉ mục nhanh.
fn nhanh_tu_trang_thai(tl: Result<String, tim::ong_chi_muc::LoiKhach>) -> Nhanh {
    match tl {
        Ok(s) if s.lines().any(|d| d.trim() == "san_sang=CO") => Nhanh::SanSang,
        Ok(_) => Nhanh::DangLap,
        Err(e) => nhanh_tu_loi(&e),
    }
}

/// A search via the fast index failed: if not ready, "building", otherwise "unavailable".
/// Lần tìm qua chỉ mục nhanh hỏng: chưa sẵn sàng thì "đang lập", còn lại là "không có".
fn nhanh_tu_loi(e: &tim::ong_chi_muc::LoiKhach) -> Nhanh {
    use tim::ong_chi_muc::{giao_thuc::Ma, LoiKhach};
    match e {
        LoiKhach::TraLoi(Ma::ChuaSanSang) => Nhanh::DangLap,
        _ => Nhanh::KhongCo,
    }
}

/// The path is on the fast index's drive.
/// Đường dẫn nằm trên ổ của chỉ mục nhanh.
fn tren_o_nhanh(p: &Path) -> bool {
    let s = p.to_string_lossy();
    s.get(..2).is_some_and(|o| o.eq_ignore_ascii_case(O_NHANH))
}

/// Merges results: the C: drive part from the fast index, then other drives from the
/// normal-privilege index (dropping its C: part if any). Returns (items, total matches, whether the fast index was used).
/// Gộp kết quả: phần ổ C: của chỉ mục nhanh, rồi các ổ khác của chỉ mục
/// quyền thường (bỏ phần ổ C: của nó nếu có). Trả (mục, tổng số khớp, có dùng chỉ mục nhanh).
fn gop(nhanh: Option<tim::KetQuaTim>, thuong: Option<tim::KetQuaTim>, thuong_co_c: bool, gioi_han: usize) -> (Vec<tim::MucTimThay>, usize, bool) {
    match (nhanh, thuong) {
        (Some(n), thuong) => {
            let (mut muc, mut tong) = (n.muc, n.tong_so);
            if let Some(c) = thuong {
                let khac: Vec<_> = c.muc.into_iter().filter(|m| !tren_o_nhanh(&m.duong_dan)).collect();
                tong += if thuong_co_c { khac.len() } else { c.tong_so };
                muc.extend(khac);
            }
            muc.truncate(gioi_han);
            (muc, tong, true)
        }
        (None, Some(c)) => (c.muc, c.tong_so, false),
        (None, None) => (Vec::new(), 0, false),
    }
}

/// A result with its attributes read.
/// Một kết quả đã đọc thuộc tính.
pub struct KetQuaMuc {
    pub duong_dan: PathBuf,
    pub muc: MucTep,
    pub vi_tri: String,
}

/// Measurements for self-measure mode.
/// Số đo cho chế độ tự đo.
#[derive(Default, Clone)]
pub struct SoDo {
    /// Memory (working set, private) right before and after opening the index, and when the index is ready.
    /// Bộ nhớ (working set, private) ngay trước và sau khi mở chỉ mục, và lúc chỉ mục sẵn sàng.
    pub ram_truoc: Option<(usize, usize)>,
    pub ram_sau_mo: Option<(usize, usize)>,
    pub ram_san_sang: Option<(usize, usize)>,
    /// Time from opening until searchable.
    /// Thời gian từ lúc mở tới lúc tìm được.
    pub ms_san_sang: Option<f64>,
    /// Last search: time in the index, time for the whole job (including reading attributes), result count, total matches.
    /// Lần tìm gần nhất: thời gian trong chỉ mục, thời gian cả việc (kể cả đọc thuộc tính), số kết quả, tổng số khớp.
    pub ms_tim: f64,
    pub ms_ca_viec: f64,
    pub so_ket_qua: usize,
    pub tong_so: usize,
    /// Number of completed searches.
    /// Số lần tìm đã xong.
    pub so_lan: u64,
}

#[derive(Default)]
struct TrangThaiTim {
    /// The search box is in Whole PC mode.
    /// Ô tìm đang ở chế độ Cả máy.
    bat: bool,
    truy_van: String,
    ket_qua: Vec<KetQuaMuc>,
    tong_so: usize,
    chon: Option<usize>,
    chi_muc: Option<Arc<ChiMuc>>,
    mo_luc: Option<Instant>,
    /// Incremented on each query change; stale results arriving late are dropped.
    /// Tăng mỗi lần đổi câu tìm; kết quả cũ về muộn thì bỏ.
    the_he: u64,
    /// Test roots from `--goc-tim` (instead of the drives in settings).
    /// Gốc thử từ `--goc-tim` (thay cho ổ trong cài đặt).
    goc_thu: Vec<PathBuf>,
    /// Drives enabled for search (e.g. "C:").
    /// Ổ đã bật để tìm (ví dụ "C:").
    o_bat: Vec<String>,
    /// All fixed drives of the machine.
    /// Mọi ổ cố định của máy.
    tat_ca_o: Vec<String>,
    /// Index progress or error message (empty when searchable).
    /// Câu tiến độ hoặc lỗi của chỉ mục (trống khi tìm được).
    cau_chi_muc: String,
    dang_tim: bool,
    so_do: SoDo,
    /// Fast index as of the last query.
    /// Chỉ mục nhanh theo lần hỏi gần nhất.
    nhanh: Nhanh,
    dang_hoi_nhanh: bool,
    /// Wait for the first fast index query to finish before opening the normal-privilege index.
    /// Chờ lần hỏi chỉ mục nhanh đầu tiên xong mới mở chỉ mục quyền thường.
    cho_mo: bool,
    /// The normal-privilege index has been opened (or deemed unnecessary) in this session.
    /// Đã mở chỉ mục quyền thường (hoặc đã quyết không cần) trong phiên này.
    da_mo: bool,
    /// Roots handled by the normal-privilege index.
    /// Các gốc chỉ mục quyền thường đang lo.
    goc_mo: Vec<PathBuf>,
    /// A search is running on a background thread; `tim_lai`: a new query is waiting its turn.
    /// Một lần tìm đang chạy ở luồng nền; `tim_lai`: có câu mới chờ lượt.
    luong_dang_tim: bool,
    tim_lai: bool,
    /// The results shown include a part from the fast index.
    /// Kết quả đang hiện có phần lấy từ chỉ mục nhanh.
    tu_nhanh: bool,
    /// Scroll position the list reported (`loi::Ngan::cuon_ve`).
    /// Vị trí cuộn danh sách đã báo (`loi::Ngan::cuon_ve`).
    cuon: Option<f32>,
    /// Results left by opening one of them, oldest first: Back returns to them.
    /// Các kết quả đã rời đi vì mở một mục trong đó, cũ nhất trước: Lùi thì quay lại.
    da_roi: Vec<DaRoi>,
}

/// Results remembered for Back.
/// Số lần kết quả được nhớ cho nút Lùi.
const GIU_DA_ROI: usize = 6;

/// Results left behind, and the place opened from them: pane, history position, path.
/// Kết quả đã rời đi, và nơi được mở từ đó: ngăn, vị trí trong lịch sử, đường dẫn.
#[derive(Default)]
struct DaRoi {
    ma: u64,
    vi_tri: usize,
    duong: PathBuf,
    /// Opening it added a step to the pane's history (not when that folder was already open).
    /// Việc mở có thêm một bước vào lịch sử của ngăn (không thêm khi thư mục đó đang mở sẵn).
    them_buoc: bool,
    truy_van: String,
    ket_qua: Vec<KetQuaMuc>,
    tong_so: usize,
    chon: Option<usize>,
    cuon: Option<f32>,
    dang_tim: bool,
    tu_nhanh: bool,
}

thread_local! {
    static TT: RefCell<TrangThaiTim> = RefCell::new(TrangThaiTim::default());
    static HEN_GO: Timer = Timer::default();
    static HEN_THEO_DOI: Timer = Timer::default();
    static HEN_NHANH: Timer = Timer::default();
    static MO_HINH: Rc<MoHinhTim> = Rc::new(MoHinhTim { bao: ModelNotify::default() });
    static O_GD: Rc<VecModel<OTimGD>> = Rc::new(VecModel::default());
}

/// Result model for Slint: reads directly from the search state.
/// Mô hình kết quả cho Slint: đọc thẳng từ trạng thái tìm.
pub struct MoHinhTim {
    bao: ModelNotify,
}

impl Model for MoHinhTim {
    type Data = HangTep;

    fn row_count(&self) -> usize {
        TT.with(|t| t.borrow().ket_qua.len())
    }

    fn row_data(&self, hang: usize) -> Option<HangTep> {
        TT.with(|t| {
            let t = t.borrow();
            let kq = t.ket_qua.get(hang)?;
            let muc = &kq.muc;
            Some(HangTep {
                ten: muc.ten.as_str().into(),
                ngay: dinh_dang::ngay_sua_muc(muc).into(),
                loai: muc.loai.as_str().into(),
                kich_thuoc: dinh_dang::kich_thuoc_muc(muc).into(),
                bieu_tuong: bieu_tuong_tep::cua_muc(&kq.duong_dan, muc, false),
                vi_tri: kq.vi_tri.as_str().into(),
                chon: t.chon == Some(hang),
                ..Default::default()
            })
        })
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.bao
    }
}

fn dat_lai_mo_hinh() {
    MO_HINH.with(|m| m.bao.reset());
}

/// Binds the model, reads the drive settings. Called at startup (does not open the index).
/// Gắn mô hình, đọc cài đặt ổ đĩa. Gọi lúc khởi động (không mở chỉ mục).
pub fn khoi_tao(ui: &CuaSo, goc_thu: Vec<PathBuf>) {
    let gd = ui.global::<GD>();
    gd.set_hang_tim(ModelRc::from(MO_HINH.with(|m| m.clone())));
    gd.set_o_tim(ModelRc::from(O_GD.with(|m| m.clone())));
    TT.with(|t| {
        let mut t = t.borrow_mut();
        t.goc_thu = goc_thu;
        t.o_bat = du_lieu::doc_cai_dat("o_tim")
            .map(|v| v.split(',').map(|o| o.trim().to_ascii_uppercase()).filter(|o| !o.is_empty()).collect())
            .unwrap_or_else(|| vec!["C:".to_string()]);
    });
    nap_o_dia();
}

/// Whether in Whole PC mode (so the search box shows the right text).
/// Đang ở chế độ Cả máy không (để ô tìm hiện đúng câu).
pub fn bat() -> bool {
    TT.with(|t| t.borrow().bat)
}

/// The query being typed in Whole PC mode.
/// Câu tìm đang gõ khi ở chế độ Cả máy.
pub fn truy_van() -> Option<String> {
    TT.with(|t| {
        let t = t.borrow();
        t.bat.then(|| t.truy_van.clone())
    })
}

/// The left pane is showing search results.
/// Ngăn trái đang hiện kết quả tìm.
pub fn dang_hien() -> bool {
    TT.with(|t| {
        let t = t.borrow();
        t.bat && !t.truy_van.trim().is_empty()
    })
}

pub fn so_do() -> SoDo {
    TT.with(|t| t.borrow().so_do.clone())
}

/// Current index progress message (empty means searchable).
/// Câu tiến độ chỉ mục hiện tại (trống là tìm được).
pub fn cau_chi_muc() -> String {
    TT.with(|t| t.borrow().cau_chi_muc.clone())
}

/// The normal-privilege index if opened in this session (the "Folder" search box reuses it for
/// folders inside one of its roots; see `tim_thu_muc.rs`).
/// Chỉ mục quyền thường nếu đã mở trong phiên (ô tìm "Thư mục" dùng lại cho
/// thư mục nằm trong một gốc của nó; xem `tim_thu_muc.rs`).
pub fn chi_muc_dang_mo() -> Option<Arc<ChiMuc>> {
    TT.with(|t| t.borrow().chi_muc.clone())
}

/// Combined index status, if opened.
/// Trạng thái gộp của chỉ mục, nếu đã mở.
pub fn trang_thai_chi_muc() -> Option<TrangThai> {
    let cm = TT.with(|t| t.borrow().chi_muc.clone())?;
    let tt = cm.trang_thai();
    ghi_luc_san_sang(&tt);
    Some(tt)
}

/// Records the time and memory when the index first becomes searchable (once).
/// Ghi thời gian và bộ nhớ lúc chỉ mục vừa tìm được (một lần).
fn ghi_luc_san_sang(tt: &TrangThai) {
    if !tt.tim_duoc() {
        return;
    }
    TT.with(|t| {
        let mut t = t.borrow_mut();
        if t.so_do.ms_san_sang.is_none() {
            t.so_do.ms_san_sang = t.mo_luc.map(|l| l.elapsed().as_secs_f64() * 1000.0);
            t.so_do.ram_san_sang = crate::do_luong::bo_nho();
        }
    });
}

/// Whether the current query has finished searching (for self-measure mode to wait).
/// Đã tìm xong câu hiện tại chưa (để chế độ tự đo chờ).
pub fn xong() -> bool {
    TT.with(|t| {
        let t = t.borrow();
        !t.dang_tim && t.cau_chi_muc.is_empty() && (t.chi_muc.is_some() || (dung_nhanh_duoc(&t) && t.nhanh == Nhanh::SanSang))
    })
}

/// Switches the search box mode: Folder (filter) ⇄ Whole PC.
/// Đổi chế độ ô tìm: Thư mục (lọc) ⇄ Cả máy.
pub fn doi_che_do(bo: &BoDieuKhien) {
    let bat = TT.with(|t| {
        let mut t = t.borrow_mut();
        t.bat = !t.bat;
        t.truy_van.clear();
        t.ket_qua.clear();
        t.chon = None;
        t.the_he += 1;
        t.bat
    });
    if bat {
        // Clear the open folder's filter: the search box is now the whole-PC search box.
        // Bỏ lọc của thư mục đang mở: ô tìm giờ là ô tìm cả máy.
        bo.sua(|t| t.ngan_hd_mut().dat_loc(""));
        bo.dat_lai_hang_hd();
        hoi_nhanh();
        HEN_NHANH.with(|h| h.start(TimerMode::Repeated, CHU_KY_HOI_NHANH, hoi_nhanh_dinh_ky));
        mo_chi_muc_neu_chua(bo);
    } else {
        HEN_NHANH.with(|h| h.stop());
    }
    dat_lai_mo_hinh();
    bo.dong_bo();
}

/// Roots to index: test roots if any, otherwise the enabled drives.
/// Các gốc sẽ lập chỉ mục: gốc thử nếu có, không thì các ổ đã bật.
fn cac_goc(t: &TrangThaiTim) -> Vec<PathBuf> {
    if !t.goc_thu.is_empty() {
        return t.goc_thu.clone();
    }
    t.o_bat.iter().map(PathBuf::from).collect()
}

/// Whether the C: part can go through the fast index (searching drives, not test roots, C: enabled).
/// Phần ổ C: đi qua chỉ mục nhanh được không (tìm trên ổ, không phải gốc thử, ổ C: đang bật).
fn dung_nhanh_duoc(t: &TrangThaiTim) -> bool {
    t.goc_thu.is_empty() && t.o_bat.iter().any(|o| o.eq_ignore_ascii_case(O_NHANH))
}

/// Queries the fast index status on a background thread (one query at a time).
/// Hỏi trạng thái chỉ mục nhanh ở luồng nền (một lần hỏi một lúc).
fn hoi_nhanh() {
    let duoc = TT.with(|t| {
        let mut t = t.borrow_mut();
        if t.dang_hoi_nhanh {
            return false;
        }
        t.dang_hoi_nhanh = true;
        true
    });
    if duoc {
        std::thread::spawn(|| {
            let n = nhanh_tu_trang_thai(tim::ong_chi_muc::trang_thai(None));
            let _ = slint::invoke_from_event_loop(move || nhan_nhanh(n));
        });
    }
}

/// Timer in Whole PC mode: re-query only while the fast index is not ready
/// (once ready, a search error will report it if it goes away).
/// Hẹn giờ ở chế độ Cả máy: chỉ hỏi lại khi chỉ mục nhanh chưa sẵn sàng
/// (đã sẵn sàng thì lỗi lúc tìm sẽ báo nếu nó mất).
fn hoi_nhanh_dinh_ky() {
    if TT.with(|t| t.borrow().nhanh != Nhanh::SanSang) {
        hoi_nhanh();
    }
}

/// A fast index query result arrived (UI thread).
/// Có kết quả hỏi chỉ mục nhanh (luồng giao diện).
fn nhan_nhanh(n: Nhanh) {
    let (cu, cho_mo) = TT.with(|t| {
        let mut t = t.borrow_mut();
        t.dang_hoi_nhanh = false;
        let cu = std::mem::replace(&mut t.nhanh, n);
        (cu, std::mem::take(&mut t.cho_mo))
    });
    dat_nhanh(n, cu);
    if let Some(bo) = crate::dieu_khien::bo_hien_tai() {
        if cho_mo {
            mo_chi_muc_that(&bo);
        }
        bo.dong_bo();
    }
}

/// Applies a new fast index status: shows it in the UI; if lost, reopen the
/// normal-privilege index for the whole C: drive; if just ready, re-run the typed query.
/// Áp trạng thái chỉ mục nhanh mới: hiện lên giao diện; mất thì mở lại chỉ
/// mục quyền thường cho cả ổ C:; vừa sẵn sàng thì tìm lại câu đang gõ.
fn dat_nhanh(n: Nhanh, cu: Nhanh) {
    TT.with(|t| t.borrow_mut().nhanh = n);
    if let Some(ui) = crate::dieu_khien::bo_hien_tai().and_then(|b| b.ui()) {
        ui.global::<GD>().set_chi_muc_nhanh(n.cau_bang().into());
    }
    let (can_mo_lai, can_tim) = TT.with(|t| {
        let t = t.borrow();
        let thieu_c = t.da_mo && dung_nhanh_duoc(&t) && !t.goc_mo.iter().any(|g| tren_o_nhanh(g));
        (n != Nhanh::SanSang && thieu_c, n == Nhanh::SanSang && cu != Nhanh::SanSang && t.bat && !t.truy_van.trim().is_empty())
    });
    if can_mo_lai {
        if let Some(bo) = crate::dieu_khien::bo_hien_tai() {
            mo_lai_chi_muc(&bo);
        }
    }
    if can_tim {
        chay_tim();
    }
    if n != Nhanh::SanSang && TT.with(|t| t.borrow().bat) {
        // Not ready: the re-query timer is running (restart it if stopped).
        // Chưa sẵn sàng: hẹn giờ hỏi lại đang chạy (bật lại nếu đã dừng).
        HEN_NHANH.with(|h| {
            if !h.running() {
                h.start(TimerMode::Repeated, CHU_KY_HOI_NHANH, hoi_nhanh_dinh_ky);
            }
        });
    }
}

/// Closes the open normal-privilege index (in the background) then reopens it for the current roots.
/// Đóng chỉ mục quyền thường đang mở (ở nền) rồi mở lại theo các gốc hiện tại.
fn mo_lai_chi_muc(bo: &BoDieuKhien) {
    let cu = TT.with(|t| {
        let mut t = t.borrow_mut();
        t.cau_chi_muc.clear();
        t.da_mo = false;
        t.goc_mo.clear();
        t.chi_muc.take()
    });
    if let Some(cu) = cu {
        // Saving to disk may take a moment.
        // Lưu xuống đĩa có thể mất một chút.
        std::thread::spawn(move || cu.dong());
    }
    if bat() {
        mo_chi_muc_neu_chua(bo);
        dat_lai_mo_hinh();
        bo.dong_bo();
    }
}

fn mo_chi_muc_neu_chua(bo: &BoDieuKhien) {
    let (da_mo, cho) = TT.with(|t| {
        let mut t = t.borrow_mut();
        if t.da_mo || t.chi_muc.is_some() {
            return (true, false);
        }
        // First time: learn whether the fast index exists before opening (to avoid indexing C: twice).
        // Lần đầu: biết chỉ mục nhanh có không đã rồi mới mở (để khỏi lập ổ C: hai lần).
        let cho = dung_nhanh_duoc(&t) && t.nhanh == Nhanh::ChuaHoi;
        t.cho_mo |= cho;
        (false, cho)
    });
    if da_mo {
        return;
    }
    if cho {
        hoi_nhanh();
        return;
    }
    mo_chi_muc_that(bo);
}

/// Opens the normal-privilege index for the needed roots (skipping C: when the fast index is ready).
/// Mở chỉ mục quyền thường cho các gốc cần (bỏ ổ C: khi chỉ mục nhanh sẵn sàng).
fn mo_chi_muc_that(bo: &BoDieuKhien) {
    if TT.with(|t| {
        let t = t.borrow();
        t.da_mo || t.chi_muc.is_some() || !t.bat
    }) {
        return;
    }
    let Some(thu_muc_luu) = du_lieu::duong("chi_muc") else {
        TT.with(|t| t.borrow_mut().cau_chi_muc = tr("This test run has no data folder, so no index is built.", "Lần chạy thử này không có thư mục dữ liệu nên không lập chỉ mục.").into());
        return;
    };
    let (goc, bo_c) = TT.with(|t| {
        let t = t.borrow();
        (cac_goc(&t), dung_nhanh_duoc(&t) && t.nhanh == Nhanh::SanSang)
    });
    if goc.is_empty() {
        TT.with(|t| t.borrow_mut().cau_chi_muc = tr("No drive is selected for search (click the gear button in the search box).", "Chưa chọn ổ đĩa nào để tìm (bấm nút bánh răng trong ô tìm).").into());
        return;
    }
    let goc: Vec<PathBuf> = goc.into_iter().filter(|g| !(bo_c && tren_o_nhanh(g))).collect();
    if goc.is_empty() {
        // Only C: and the fast index is ready: the normal-privilege index is not needed.
        // Chỉ ổ C: và chỉ mục nhanh đã sẵn sàng: không cần chỉ mục quyền thường.
        TT.with(|t| t.borrow_mut().da_mo = true);
        chay_tim();
        return;
    }
    let ram_truoc = crate::do_luong::bo_nho();
    let cau_hinh = CauHinh { cac_goc: goc.clone(), thu_muc_luu, ..Default::default() };
    let chi_muc = Arc::new(ChiMuc::mo(cau_hinh));
    let ram_sau = crate::do_luong::bo_nho();
    TT.with(|t| {
        let mut t = t.borrow_mut();
        t.chi_muc = Some(chi_muc);
        t.da_mo = true;
        t.goc_mo = goc;
        t.mo_luc = Some(Instant::now());
        t.so_do.ram_truoc = ram_truoc;
        t.so_do.ram_sau_mo = ram_sau;
        t.so_do.ram_san_sang = None;
        t.so_do.ms_san_sang = None;
    });
    HEN_THEO_DOI.with(|h| {
        h.start(TimerMode::Repeated, CHU_KY_THEO_DOI, || {
            if let Some(bo) = crate::dieu_khien::bo_hien_tai() {
                theo_doi(&bo);
            }
        })
    });
    theo_doi(bo);
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn so_co_dau_cham_nhom_nghin() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        assert_eq!(so_nhom_nghin(0), "0");
        assert_eq!(so_nhom_nghin(999), "999");
        assert_eq!(so_nhom_nghin(1000), "1.000");
        assert_eq!(so_nhom_nghin(1234567), "1.234.567");
        // English uses commas (this thread only).
        // Tiếng Anh dùng dấu phẩy (chỉ luồng này).
        loi::ngon_ngu::dat_cho_luong(Some(loi::ngon_ngu::NgonNgu::En));
        assert_eq!(so_nhom_nghin(1234567), "1,234,567");
        loi::ngon_ngu::dat_cho_luong(None);
    }

    fn kq(duong: &[&str], tong: usize) -> tim::KetQuaTim {
        tim::KetQuaTim {
            muc: duong.iter().map(|d| tim::MucTimThay { duong_dan: PathBuf::from(d), la_thu_muc: false }).collect(),
            tong_so: tong,
            thoi_gian: Duration::ZERO,
        }
    }

    #[test]
    fn gop_ket_qua_nhanh_va_thuong() {
        // The fast index handles C:, the normal index (without C:) handles D:.
        // Chỉ mục nhanh lo ổ C:, chỉ mục thường (không có C:) lo ổ D:.
        let (m, tong, nhanh) = gop(Some(kq(&[r"C:\a.txt"], 5)), Some(kq(&[r"D:\b.txt"], 2)), false, 300);
        assert_eq!((m.len(), tong, nhanh), (2, 7, true));
        // The normal index still has C: (opened while the fast index was not ready): drop its C: part.
        // Chỉ mục thường vẫn còn ổ C: (mở lúc chỉ mục nhanh chưa sẵn sàng): bỏ phần C: của nó.
        let (m, tong, _) = gop(Some(kq(&[r"C:\a.txt"], 1)), Some(kq(&[r"c:\a.txt", r"D:\b.txt"], 2)), true, 300);
        assert_eq!(m.iter().map(|x| x.duong_dan.to_string_lossy().into_owned()).collect::<Vec<_>>(), vec![r"C:\a.txt", r"D:\b.txt"]);
        assert_eq!(tong, 2);
        // No fast index: as before.
        // Không có chỉ mục nhanh: như cũ.
        let (m, tong, nhanh) = gop(None, Some(kq(&[r"C:\a.txt"], 9)), true, 300);
        assert_eq!((m.len(), tong, nhanh), (1, 9, false));
        assert_eq!(gop(None, None, false, 300).1, 0);
        // Item count limit.
        // Giới hạn số mục.
        assert_eq!(gop(Some(kq(&[r"C:\1", r"C:\2"], 2)), Some(kq(&[r"D:\3"], 1)), false, 2).0.len(), 2);
    }

    #[test]
    fn doc_trang_thai_chi_muc_nhanh() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        use tim::ong_chi_muc::{giao_thuc::Ma, LoiKhach};
        assert_eq!(nhanh_tu_trang_thai(Ok("phien_ban=1\nsan_sang=CO\n".into())), Nhanh::SanSang);
        assert_eq!(nhanh_tu_trang_thai(Ok("san_sang=KHONG\n".into())), Nhanh::DangLap);
        assert_eq!(nhanh_tu_trang_thai(Err(LoiKhach::KhongCoChiMucNen)), Nhanh::KhongCo);
        assert_eq!(nhanh_tu_loi(&LoiKhach::TraLoi(Ma::ChuaSanSang)), Nhanh::DangLap);
        assert_eq!(nhanh_tu_loi(&LoiKhach::HetGio), Nhanh::KhongCo);
        assert!(tren_o_nhanh(Path::new(r"c:\x")) && !tren_o_nhanh(Path::new(r"D:\x")));
        assert!(Nhanh::SanSang.cau_bang().starts_with("Chỉ mục nhanh: sẵn sàng"));
    }

    #[test]
    fn vi_tri_tinh_tu_cha_cua_goc_thu() {
        let goc = PathBuf::from(r"C:\a\thu_nghiem");
        let tep = Path::new(r"C:\a\thu_nghiem\du_an\x.docx");
        assert_eq!(vi_tri(tep, std::slice::from_ref(&goc)), r"thu_nghiem\du_an");
        // No test roots (searching drives): the full containing folder path.
        // Không có gốc thử (tìm trên ổ): cả đường dẫn thư mục chứa.
        assert_eq!(vi_tri(tep, &[]), r"C:\a\thu_nghiem\du_an");
    }
}

/// Number with dot thousands separators: 1.234.567.
/// Số có dấu chấm ngăn nhóm nghìn: 1.234.567.
fn so_nhom_nghin(so: u64) -> String {
    let chu = so.to_string();
    let mut ra = String::new();
    // Comma in English, dot in Vietnamese.
    // Dấu phẩy khi tiếng Anh, dấu chấm khi tiếng Việt.
    let ngan = if loi::ngon_ngu::la_tieng_viet() { '.' } else { ',' };
    for (i, c) in chu.chars().enumerate() {
        if i > 0 && (chu.len() - i) % 3 == 0 {
            ra.push(ngan);
        }
        ra.push(c);
    }
    ra
}

/// Reads index progress; once searchable, re-run the typed query.
/// Đọc tiến độ chỉ mục; vừa tìm được thì tìm lại câu đang gõ.
fn theo_doi(bo: &BoDieuKhien) {
    let Some(cm) = TT.with(|t| t.borrow().chi_muc.clone()) else { return };
    let tt = cm.trang_thai();
    let cau = match &tt {
        TrangThai::DangNap => tr("Loading the file name index…", "Đang nạp chỉ mục tên tệp…").to_string(),
        TrangThai::DangLapLanDau { so_muc_da_dem } => loi::trf!(
            "Building the index for the first time: {} items counted. Search runs when it's done.",
            "Đang lập chỉ mục lần đầu: đã đếm {} mục. Xong sẽ tự tìm.",
            so_nhom_nghin(*so_muc_da_dem)
        ),
        TrangThai::Loi(e) => loi::trf!("Couldn't build the index: {e}", "Không lập được chỉ mục: {e}"),
        TrangThai::DaDong => tr("The index is closed.", "Chỉ mục đã đóng.").to_string(),
        TrangThai::SanSang { .. } | TrangThai::DangDuyetLai { .. } => String::new(),
    };
    ghi_luc_san_sang(&tt);
    let (vua_xong, can_tim) = TT.with(|t| {
        let mut t = t.borrow_mut();
        let vua_xong = !t.cau_chi_muc.is_empty() && cau.is_empty();
        let doi = t.cau_chi_muc != cau;
        t.cau_chi_muc = cau;
        (doi, vua_xong && !t.truy_van.trim().is_empty())
    });
    if can_tim {
        chay_tim();
    }
    if vua_xong {
        bo.dong_bo();
    }
    // Searchable and nothing left to watch: stop the timer (the index updates itself in the background).
    // Đã tìm được và không còn gì để theo dõi thì thôi hẹn giờ (chỉ mục tự cập nhật ở nền).
    if tt.tim_duoc() || matches!(tt, TrangThai::Loi(_) | TrangThai::DaDong) {
        HEN_THEO_DOI.with(|h| h.stop());
    }
}

/// The user types in the search box in Whole PC mode.
/// Người dùng gõ vào ô tìm ở chế độ Cả máy.
pub fn dat_truy_van(bo: &BoDieuKhien, van_ban: &str) {
    TT.with(|t| {
        let mut t = t.borrow_mut();
        t.truy_van = van_ban.to_string();
        t.the_he += 1;
        t.chon = None;
        t.cuon = None;
        if van_ban.trim().is_empty() {
            t.ket_qua.clear();
            t.dang_tim = false;
        }
    });
    if van_ban.trim().is_empty() {
        dat_lai_mo_hinh();
    } else {
        // Results show in the left pane.
        // Kết quả hiện ở ngăn trái.
        bo.sua(|t| t.kich_hoat_ngan(0));
        HEN_GO.with(|h| h.start(TimerMode::SingleShot, CHO_GO, chay_tim));
    }
    bo.dong_bo();
}

/// F5 on whole-PC results: searches the same query again.
/// F5 ở kết quả tìm cả máy: tìm lại đúng câu đó.
pub fn tim_lai() {
    chay_tim();
}

/// Searches the current query on a background thread; results return to the UI thread. Only one
/// search runs at a time; queries typed meanwhile wait their turn (only the newest is searched).
/// Tìm câu hiện tại ở luồng nền; kết quả về luồng giao diện. Mỗi lúc chỉ một
/// lần tìm chạy; câu gõ thêm trong lúc đó chờ lượt (chỉ câu mới nhất được tìm).
fn chay_tim() {
    let viec = TT.with(|t| {
        let mut t = t.borrow_mut();
        if !t.bat || t.truy_van.trim().is_empty() {
            return None;
        }
        let nhanh = dung_nhanh_duoc(&t) && t.nhanh == Nhanh::SanSang;
        let cm = t.chi_muc.clone().filter(|cm| cm.trang_thai().tim_duoc());
        if !nhanh && cm.is_none() {
            return None;
        }
        if t.luong_dang_tim {
            t.tim_lai = true;
            return None;
        }
        t.luong_dang_tim = true;
        t.dang_tim = true;
        let cm_co_c = t.goc_mo.iter().any(|g| tren_o_nhanh(g));
        Some((cm, nhanh, cm_co_c, t.truy_van.clone(), t.the_he, t.goc_thu.clone()))
    });
    let Some((cm, nhanh, cm_co_c, cau, the_he, goc_thu)) = viec else { return };
    std::thread::spawn(move || {
        let bat_dau = Instant::now();
        let mut loi_nhanh = None;
        let kq_nhanh = if nhanh {
            match tim::ong_chi_muc::tim_chi_tiet(&cau, GIOI_HAN, None) {
                Ok(k) => Some(k),
                Err(e) => {
                    loi_nhanh = Some(nhanh_tu_loi(&e));
                    None
                }
            }
        } else {
            None
        };
        let kq_cm = cm.map(|cm| cm.tim(&cau, GIOI_HAN));
        let ms_tim = bat_dau.elapsed().as_secs_f64() * 1000.0;
        let (muc, tong_so, tu_nhanh) = gop(kq_nhanh, kq_cm, cm_co_c, GIOI_HAN);
        let ds: Vec<KetQuaMuc> = muc.iter().filter_map(|m| doc_muc(&m.duong_dan, m.la_thu_muc, &goc_thu)).collect();
        let ms_ca_viec = bat_dau.elapsed().as_secs_f64() * 1000.0;
        let _ = slint::invoke_from_event_loop(move || nhan(the_he, ds, tong_so, ms_tim, ms_ca_viec, tu_nhanh, loi_nhanh));
    });
}

/// Reads a result's attributes into a `MucTep` (files that have disappeared are skipped).
/// Đọc thuộc tính một kết quả thành `MucTep` (tệp đã mất thì bỏ).
fn doc_muc(duong: &Path, la_thu_muc: bool, goc_thu: &[PathBuf]) -> Option<KetQuaMuc> {
    let ten = duong.file_name()?.to_string_lossy().into_owned();
    let tt = std::fs::symlink_metadata(duong).ok();
    let (kich_thuoc, ngay_sua, an) = match &tt {
        Some(m) => {
            use std::os::windows::fs::MetadataExt;
            let ngay = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64);
            (m.len(), ngay, m.file_attributes() & 0x2 != 0)
        }
        None => return None,
    };
    let muc = MucTep::moi(ten, la_thu_muc, an, kich_thuoc, ngay_sua);
    Some(KetQuaMuc { vi_tri: vi_tri(duong, goc_thu), duong_dan: duong.to_path_buf(), muc })
}

/// "Location" column: the item's containing folder. When searching a (test) root folder, only
/// show the part starting from the root's parent folder, without revealing the path above it.
/// Cột "Vị trí": thư mục chứa mục. Khi tìm trên một thư mục gốc (thử), chỉ
/// hiện phần tính từ thư mục cha của gốc, không lộ đường dẫn phía trên.
fn vi_tri(duong: &Path, goc_thu: &[PathBuf]) -> String {
    let cha = duong.parent().unwrap_or(duong);
    for goc in goc_thu {
        let goc = std::path::absolute(goc).unwrap_or_else(|_| goc.clone());
        let tren = goc.parent().unwrap_or(&goc);
        if let Ok(phan) = cha.strip_prefix(tren) {
            return phan.to_string_lossy().into_owned();
        }
    }
    cha.to_string_lossy().into_owned()
}

#[allow(clippy::too_many_arguments)]
fn nhan(the_he: u64, ds: Vec<KetQuaMuc>, tong_so: usize, ms_tim: f64, ms_ca_viec: f64, tu_nhanh: bool, loi_nhanh: Option<Nhanh>) {
    let tim_lai = TT.with(|t| {
        let mut t = t.borrow_mut();
        t.luong_dang_tim = false;
        std::mem::take(&mut t.tim_lai) || t.the_he != the_he
    });
    if let Some(n) = loi_nhanh {
        // The fast index failed midway: fall back to the normal-privilege index (no error shown).
        // Chỉ mục nhanh hỏng giữa chừng: quay về chỉ mục quyền thường (không báo lỗi).
        let cu = TT.with(|t| t.borrow().nhanh);
        dat_nhanh(n, cu);
    }
    let hop_le = TT.with(|t| {
        let mut t = t.borrow_mut();
        if t.the_he != the_he || !t.bat || loi_nhanh.is_some() {
            if t.the_he == the_he {
                t.dang_tim = false;
            }
            return false;
        }
        t.tu_nhanh = tu_nhanh;
        t.so_do.ms_tim = ms_tim;
        t.so_do.ms_ca_viec = ms_ca_viec;
        t.so_do.so_ket_qua = ds.len();
        t.so_do.tong_so = tong_so;
        t.so_do.so_lan += 1;
        t.ket_qua = ds;
        t.tong_so = tong_so;
        t.chon = None;
        t.dang_tim = false;
        true
    });
    if hop_le {
        dat_lai_mo_hinh();
        if let Some(bo) = crate::dieu_khien::bo_hien_tai() {
            bo.dong_bo();
        }
    }
    if tim_lai || loi_nhanh.is_some() {
        chay_tim();
    }
}

/// Closes the index (on exit): saves and stops the background thread.
/// Đóng chỉ mục (lúc thoát): lưu và dừng luồng nền.
pub fn dong() {
    HEN_THEO_DOI.with(|h| h.stop());
    HEN_NHANH.with(|h| h.stop());
    let cm = TT.with(|t| t.borrow_mut().chi_muc.take());
    if let Some(cm) = cm {
        cm.dong();
    }
}

// ----- Select, open results -----
// ----- Chọn, mở kết quả -----

/// Changes the selected row of the search results and reports both rows (old, new) to the list to redraw.
/// Đổi hàng chọn của kết quả tìm và báo hai hàng (cũ, mới) cho danh sách vẽ lại.
fn dat_chon_tim(moi: Option<usize>) {
    let cu = TT.with(|t| std::mem::replace(&mut t.borrow_mut().chon, moi));
    if cu != moi {
        MO_HINH.with(|m| {
            for h in [cu, moi].into_iter().flatten() {
                m.bao.row_changed(h);
            }
        });
    }
}

pub fn chon(hang: Option<usize>) {
    let moi = TT.with(|t| hang.filter(|&h| h < t.borrow().ket_qua.len()));
    dat_chon_tim(moi);
}

pub fn doi_chon(buoc: isize) {
    let moi = TT.with(|t| {
        let t = t.borrow();
        let n = t.ket_qua.len();
        if n == 0 {
            return None;
        }
        Some(match t.chon {
            Some(c) => (c as isize + buoc).clamp(0, n as isize - 1) as usize,
            None if buoc >= 0 => 0,
            None => n - 1,
        })
    });
    if moi.is_some() {
        dat_chon_tim(moi);
    }
}

/// Path and is-folder flag of a result (the selected row if `None`),
/// for the context menu (src/menu_phai.rs).
/// Đường dẫn và có phải thư mục không của một kết quả (hàng đang chọn nếu `None`),
/// cho bảng chọn chuột phải (src/menu_phai.rs).
pub fn duong_ket_qua(hang: Option<usize>) -> Option<(PathBuf, bool)> {
    TT.with(|t| {
        let t = t.borrow();
        let kq = t.ket_qua.get(hang.or(t.chon)?)?;
        Some((kq.duong_dan.clone(), kq.muc.la_thu_muc))
    })
}

/// Opens a result: a file goes to its containing folder with it preselected, a folder is entered.
/// Mở một kết quả: tệp thì tới thư mục chứa nó và chọn sẵn, thư mục thì vào.
pub fn mo(bo: &BoDieuKhien, hang: Option<usize>) {
    let dich = TT.with(|t| {
        let t = t.borrow();
        let h = hang.or(t.chon)?;
        let kq = t.ket_qua.get(h)?;
        Some((kq.duong_dan.clone(), kq.muc.la_thu_muc))
    });
    let Some((duong, la_thu_muc)) = dich else { return };
    chon(hang.or_else(|| TT.with(|t| t.borrow().chon)));
    bo.sua(|t| t.kich_hoat_ngan(0));
    roi_ket_qua(bo, |ngan| {
        Some(match (la_thu_muc, duong.parent(), duong.file_name()) {
            (false, Some(cha), Some(ten)) => ngan.di_toi_chon(cha.to_path_buf(), ten.to_string_lossy().into_owned()),
            _ => ngan.di_toi(duong.clone()),
        })
    });
}

/// Leaves the results for the place `di` navigates the left pane to, keeping them for Back.
/// Rời kết quả tới nơi mà `di` điều hướng ngăn trái đến, và giữ chúng cho nút Lùi.
fn roi_ket_qua(bo: &BoDieuKhien, di: impl FnOnce(&mut loi::Ngan) -> Option<loi::YeuCauLietKe>) {
    let mut roi = TT.with(|t| {
        let mut t = t.borrow_mut();
        t.the_he += 1;
        DaRoi {
            truy_van: std::mem::take(&mut t.truy_van),
            ket_qua: std::mem::take(&mut t.ket_qua),
            tong_so: t.tong_so,
            chon: t.chon.take(),
            cuon: t.cuon.take(),
            dang_tim: std::mem::take(&mut t.dang_tim),
            tu_nhanh: t.tu_nhanh,
            ..Default::default()
        }
    });
    dat_lai_mo_hinh();
    let yeu_cau = bo.sua(|t| {
        let ngan = &mut t.tab_hien_mut().ngan[0];
        let truoc = ngan.lich_su().vi_tri();
        let yeu_cau = di(ngan);
        roi.ma = ngan.ma();
        roi.vi_tri = ngan.lich_su().vi_tri();
        roi.duong = ngan.duong_dan().to_path_buf();
        roi.them_buoc = roi.vi_tri != truoc;
        yeu_cau
    });
    TT.with(|t| {
        let ds = &mut t.borrow_mut().da_roi;
        // Later steps of this pane's history were dropped (or are replaced by this one).
        // Các bước sau trong lịch sử của ngăn này đã bị bỏ (hoặc được thay bằng bước này).
        ds.retain(|r| r.ma != roi.ma || r.vi_tri < roi.vi_tri);
        ds.push(roi);
        if ds.len() > GIU_DA_ROI {
            ds.remove(0);
        }
    });
    if let Some(yeu_cau) = yeu_cau {
        bo.chay(yeu_cau);
    }
    bo.dat_lai_hang();
    bo.dong_bo();
}

/// Index in `da_roi` of the results the place shown in `ngan` was opened from.
/// Chỉ số trong `da_roi` của kết quả mà nơi đang hiện ở `ngan` được mở ra từ đó.
fn da_roi_cua(ds: &[DaRoi], ngan: &loi::Ngan) -> Option<usize> {
    ds.iter().rposition(|r| r.ma == ngan.ma() && r.vi_tri == ngan.lich_su().vi_tri() && r.duong == ngan.duong_dan())
}

/// Back would return to Whole PC results from the place shown in `ngan`.
/// Từ nơi đang hiện ở `ngan`, Lùi sẽ về kết quả tìm cả máy.
pub fn co_the_ve(ngan: &loi::Ngan) -> bool {
    TT.with(|t| da_roi_cua(&t.borrow().da_roi, ngan).is_some())
}

/// Back / Forward of the left pane when Whole PC results are involved: Back from a place opened from
/// results returns to them, Back on the results closes them (the folder underneath shows), Forward
/// on them leaves again. Returns `false` when the pane's own history should be used.
/// Lùi / Tới của ngăn trái khi có kết quả tìm cả máy: Lùi từ nơi mở ra từ kết quả thì về kết quả, Lùi
/// khi đang ở kết quả thì đóng lại (hiện thư mục bên dưới), Tới thì rời đi lần nữa. Trả `false` khi
/// cần dùng lịch sử của chính ngăn.
pub fn di_lich_su(bo: &BoDieuKhien, lui: bool) -> bool {
    if dang_hien() {
        if lui {
            dat_truy_van(bo, "");
        } else if bo.trang_thai.borrow().tab_hien().ngan[0].co_the_toi() {
            roi_ket_qua(bo, |ngan| ngan.toi());
        }
        return true;
    }
    if !lui {
        return false;
    }
    let roi = {
        let tt = bo.trang_thai.borrow();
        let ngan = &tt.tab_hien().ngan[0];
        TT.with(|t| {
            let ds = &mut t.borrow_mut().da_roi;
            da_roi_cua(ds, ngan).map(|i| ds.remove(i))
        })
    };
    let Some(roi) = roi else { return false };
    if !bat() {
        doi_che_do(bo);
    }
    if roi.them_buoc {
        if let Some(yeu_cau) = bo.sua(|t| t.tab_hien_mut().ngan[0].lui()) {
            bo.chay(yeu_cau);
        }
    }
    let tim_tiep = roi.dang_tim;
    TT.with(|t| {
        let mut t = t.borrow_mut();
        t.the_he += 1;
        t.truy_van = roi.truy_van;
        t.ket_qua = roi.ket_qua;
        t.tong_so = roi.tong_so;
        t.chon = roi.chon;
        t.cuon = roi.cuon;
        t.tu_nhanh = roi.tu_nhanh;
        t.dang_tim = false;
    });
    dat_lai_mo_hinh();
    bo.dat_lai_hang();
    bo.dong_bo();
    if tim_tiep {
        chay_tim();
    }
    true
}

/// The list reports its scroll position; `false` when `noi` is not a Whole PC result list.
/// Danh sách báo vị trí cuộn; `false` khi `noi` không phải danh sách kết quả tìm cả máy.
pub fn dat_cuon(noi: &str, cuon: f32) -> bool {
    let Some(the_he) = noi.strip_prefix("tim:") else { return false };
    TT.with(|t| {
        let mut t = t.borrow_mut();
        if the_he.parse() == Ok(t.the_he) {
            t.cuon = Some(cuon.max(0.0));
        }
    });
    true
}

// ----- Sync to the UI -----
// ----- Đồng bộ sang giao diện -----

/// State of the results pane.
/// Trạng thái ngăn kết quả.
pub fn ngan_gd() -> NganGD {
    TT.with(|t| {
        let t = t.borrow();
        let cau_trong = if !t.cau_chi_muc.is_empty() {
            t.cau_chi_muc.clone()
        } else if t.dang_tim {
            tr("Searching…", "Đang tìm…").to_string()
        } else if t.ket_qua.is_empty() {
            tr("No files or folders match.", "Không có tệp hay thư mục nào khớp.").to_string()
        } else {
            String::new()
        };
        NganGD {
            tieu_de: tr("Search results", "Kết quả tìm").into(),
            duong_dan: format!("tim:{}", t.the_he).into(),
            noi: format!("tim:{}", t.the_he).into(),
            cuon_ve: t.cuon.unwrap_or(-1.0),
            chon: t.chon.map(|c| c as i32).unwrap_or(-1),
            so_hang: t.ket_qua.len() as i32,
            cot: -1,
            dang_loc: true,
            la_tim: true,
            cau_trong: cau_trong.into(),
            ..Default::default()
        }
    })
}

/// Status bar line while results are shown.
/// Dòng thanh trạng thái khi đang hiện kết quả.
pub fn dong_trang_thai() -> Vec<SharedString> {
    TT.with(|t| {
        let t = t.borrow();
        let nhanh: Option<SharedString> = dung_nhanh_duoc(&t).then(|| loi::trf!("Fast index: {}", "Chỉ mục nhanh: {}", t.nhanh.chu()).into());
        if t.ket_qua.is_empty() && (!t.cau_chi_muc.is_empty() || t.dang_tim) {
            return std::iter::once(tr("Whole PC search", "Tìm cả máy").into()).chain(nhanh).collect();
        }
        let so = t.ket_qua.len();
        let mut doan: Vec<SharedString> =
            vec![if so == 1 { tr("1 result", "1 kết quả").into() } else { loi::trf!("{so} results", "{so} kết quả").into() }];
        if t.tong_so > t.ket_qua.len() {
            doan.push(loi::trf!("{} items match, showing the first {}", "khớp {} mục, hiện {} mục đầu", t.tong_so, t.ket_qua.len()).into());
        }
        if t.chon.is_some() {
            doan.push(tr("1 item selected", "1 mục đã chọn").into());
        }
        doan.extend(nhanh);
        doan
    })
}

/// "Preview" pane for the selected result.
/// Khung "Xem trước" cho kết quả đang chọn.
/// Path of the selected result when it is a file (quick look). / Đường dẫn kết quả đang chọn nếu là tệp (xem nhanh).
pub fn duong_chon() -> Option<PathBuf> {
    TT.with(|t| {
        let t = t.borrow();
        let kq = t.ket_qua.get(t.chon?)?;
        (!kq.muc.la_thu_muc).then(|| kq.duong_dan.clone())
    })
}

pub fn xem_truoc(hien: bool) -> Option<XemTruocGD> {
    TT.with(|t| {
        let t = t.borrow();
        let kq = t.ket_qua.get(t.chon?)?;
        let muc = &kq.muc;
        Some(XemTruocGD {
            ten: muc.ten.as_str().into(),
            loai: muc.loai.as_str().into(),
            kich_thuoc: dinh_dang::kich_thuoc_muc(muc).into(),
            ngay: dinh_dang::ngay_sua_muc(muc).into(),
            bieu_tuong: bieu_tuong_tep::cua_muc(&kq.duong_dan, muc, true),
            ..hinh_xem::xem_mot(&kq.duong_dan, muc, hien)
        })
    })
}

// ----- Drive settings -----
// ----- Cài đặt ổ đĩa -----

/// Drive list for the settings panel (re-read each time the panel opens).
/// Danh sách ổ cho bảng cài đặt (đọc lại mỗi lần mở bảng).
pub fn nap_o_dia() {
    let tat_ca = tim::cac_o_co_dinh();
    let ds: Vec<OTimGD> = TT.with(|t| {
        let mut t = t.borrow_mut();
        t.tat_ca_o = tat_ca;
        t.tat_ca_o.iter().map(|o| OTimGD { ten: o.as_str().into(), bat: t.o_bat.iter().any(|b| b.eq_ignore_ascii_case(o)) }).collect()
    });
    O_GD.with(|m| m.set_vec(ds));
}

/// Toggles a drive; saves settings; if the index is open, reopens it with the new drives.
/// Bật tắt một ổ; lưu cài đặt; chỉ mục đang mở thì mở lại với các ổ mới.
pub fn bat_tat_o(bo: &BoDieuKhien, vi_tri: usize) {
    let doi = TT.with(|t| {
        let mut t = t.borrow_mut();
        let o = t.tat_ca_o.get(vi_tri)?.clone();
        if let Some(i) = t.o_bat.iter().position(|b| b.eq_ignore_ascii_case(&o)) {
            t.o_bat.remove(i);
        } else {
            t.o_bat.push(o);
        }
        t.o_bat.sort();
        Some(t.o_bat.join(","))
    });
    let Some(gia_tri) = doi else { return };
    if let Err(e) = du_lieu::ghi_cai_dat("o_tim", &gia_tri) {
        bo.bao(&loi::trf!("Couldn't save the setting: {e}", "Chưa lưu được cài đặt: {e}"));
    }
    nap_o_dia();
    // With test roots (--goc-tim), drive settings do not change the index in use.
    // Gốc thử (--goc-tim) thì cài đặt ổ không đổi chỉ mục đang dùng.
    let mo_lai = TT.with(|t| {
        let t = t.borrow();
        t.goc_thu.is_empty() && t.da_mo
    });
    if mo_lai {
        mo_lai_chi_muc(bo);
    }
}
