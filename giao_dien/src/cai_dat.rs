//! Settings panel: reads `cai_dat.txt` at startup, applies changes immediately whenever the user
//! changes something (no restart needed) and writes the file back.
//!
//! Keys (one `key=value` per line, same file as the whole-PC search drive settings):
//! - `che_do_mau`: he_thong | sang | toi (System follows Windows light/dark switching live)
//! - `chat_lieu`: mica | mica_dam | acrylic | dac
//! - `mat_do`: thuong | gon_danh_sach | gon_ca_ung_dung
//! - `vien_chon`: chuyen_mau | mot_mau
//! - `mau_nhan`: windows | ehd
//! - `mo_thu_muc_moi`: tab | cua_so
//! - `mo_tai`: trang_chu | may_nay (where the app, new tabs and Win+E open)
//! - `agent_lon`: claude | antigravity | tat (CLI of the Agent pane; no key: Claude Code if
//!   found, else Antigravity, neither found means off)
//! - `agent_muc`: mac_dinh | nhanh | ky (old files only: one model preset for both CLIs; read
//!   once at startup for a CLI that has no `agent_mo_hinh_*` key yet, never written)
//! - `agent_quyen`: chi_doc | sua_tep (permission level on open; Full access is never saved)
//! - `agent_mo_san`: khong | co (start the CLI at launch; default no)
//! - `agent_no_luc_claude`, `agent_no_luc_agy`: mac_dinh | low | medium | high | xhigh | max
//!   (`--effort` per CLI; read in `agent_gd`; `agent_no_luc` is the old single key, read when
//!   the per-CLI key is missing)
//! - `agent_mo_hinh_claude`, `agent_mo_hinh_agy`: model per CLI (`--model`; empty: the CLI's default)
//! - `agent_no_luc_gui_claude`, `agent_no_luc_gui_agy_2`: `model:level chosen:level sent`, what
//!   the CLI's card last worked out (`cai_cli`)
//! - `agent_dau_cli_claude`, `agent_dau_cli_agy`: path|size|time of the CLI's program file; a
//!   change means the CLI was updated (`cai_cli::da_tim`)
//! - `agent_lui_claude`, `agent_lui_agy`: lines of `model<TAB>level<TAB>1|2`, the fallback that
//!   worked after the CLI refused that choice (`agent_gd`; cleared when the CLI is updated)
//! - `ngan_hieu_nang`, `ngan_cong_cu`: co | khong (navigation pane, Quick access mode: the
//!   Performance and System tools sections are open; default yes)
//! - `hien_an`, `o_danh_dau`: khong | co (View ▸ Show ▸ Hidden items, Item check boxes; default no)
//! - `hien_duoi`: co | khong (View ▸ Show ▸ File name extensions; default yes)
//! - `kieu_xem`: default layout for folders without a remembered view (`xem_gd::TEN_KIEU`)
//! - `cot_chi_tiet`: Details columns `code:on:width,...` (parsed in `xem_gd.rs`)
//! - `cot_them`: Windows properties added as columns, by canonical name (`cot_shell.rs`)
//! - `ngon_ngu`: tu_dong | en | vi (UI language; Auto follows Windows)
//! - `chi_bieu_tuong`: khong | co (always show icons, never thumbnails; default no)
//! - `cay_mo_rong`: co | khong (the tree expands to the open folder; default yes)
//! - `hien_thu_vien`: khong | co (Libraries in the navigation pane; default no, like File Explorer)
//!
//! Per-folder views are remembered in a separate file `xem_thu_muc.txt` (`xem_gd.rs`).
//!
//! "Open folders with File Manager" (UI key `mo_thu_muc`) is not written to this
//! file: the real state lives in the HKCU registry (`lien_ket.rs`, crate `tich_hop`).
//! Bảng Cài đặt: đọc `cai_dat.txt` lúc mở, áp ngay mỗi khi người dùng đổi
//! (không cần mở lại ứng dụng) và ghi lại tệp.
//!
//! Các khoá (mỗi dòng `khoá=giá trị`, cùng tệp với cài đặt ổ đĩa tìm cả máy):
//! - `che_do_mau`: he_thong | sang | toi (Theo hệ thống theo dõi Windows đổi sáng/tối ngay lúc chạy)
//! - `chat_lieu`: mica | mica_dam | acrylic | dac
//! - `mat_do`: thuong | gon_danh_sach | gon_ca_ung_dung
//! - `vien_chon`: chuyen_mau | mot_mau
//! - `mau_nhan`: windows | ehd
//! - `mo_thu_muc_moi`: tab | cua_so
//! - `mo_tai`: trang_chu | may_nay (nơi mở ứng dụng, tab mới, Win+E)
//! - `agent_lon`: claude | antigravity | tat (CLI của khung Agent; không có khoá: Claude Code nếu
//!   tìm thấy, không thì Antigravity, không có cả hai thì tắt)
//! - `agent_muc`: mac_dinh | nhanh | ky (chỉ còn trong tệp cũ: một mức mô hình đặt sẵn cho cả hai
//!   CLI; đọc một lần lúc khởi động cho CLI chưa có khoá `agent_mo_hinh_*`, không bao giờ ghi)
//! - `agent_quyen`: chi_doc | sua_tep (mức quyền khi mở; Toàn quyền không bao giờ lưu)
//! - `agent_mo_san`: khong | co (chạy sẵn CLI khi khởi động; mặc định không)
//! - `agent_no_luc_claude`, `agent_no_luc_agy`: mac_dinh | low | medium | high | xhigh | max
//!   (`--effort` theo từng CLI; đọc trong `agent_gd`; `agent_no_luc` là khoá chung kiểu cũ, đọc
//!   khi thiếu khoá riêng)
//! - `agent_mo_hinh_claude`, `agent_mo_hinh_agy`: mô hình theo từng CLI (`--model`; rỗng: mặc định của CLI)
//! - `agent_no_luc_gui_claude`, `agent_no_luc_gui_agy_2`: `mô hình:mức đã chọn:mức gửi đi`, kết
//!   quả thẻ của CLI tính được lần gần nhất (`cai_cli`)
//! - `agent_dau_cli_claude`, `agent_dau_cli_agy`: đường dẫn|cỡ|thời điểm của tệp chương trình
//!   CLI; đổi nghĩa là CLI vừa cập nhật (`cai_cli::da_tim`)
//! - `agent_lui_claude`, `agent_lui_agy`: các dòng `mô hình<TAB>mức<TAB>1|2`, mức lùi đã chạy
//!   được sau khi CLI từ chối lựa chọn đó (`agent_gd`; xoá khi CLI cập nhật)
//! - `ngan_hieu_nang`, `ngan_cong_cu`: co | khong (ngăn điều hướng, chế độ Truy cập nhanh: khối
//!   Hiệu năng và khối Công cụ hệ thống đang mở; mặc định có)
//! - `hien_an`, `o_danh_dau`: khong | co (Xem ▸ Hiện ▸ Mục ẩn, Ô đánh dấu; mặc định không)
//! - `hien_duoi`: co | khong (Xem ▸ Hiện ▸ Đuôi tên tệp; mặc định có)
//! - `kieu_xem`: bố cục mặc định của thư mục chưa nhớ kiểu xem (`xem_gd::TEN_KIEU`)
//! - `cot_chi_tiet`: cột Chi tiết `mã:bật:rộng,...` (đọc ở `xem_gd.rs`)
//! - `cot_them`: thuộc tính Windows đã thêm làm cột, theo tên chuẩn (`cot_shell.rs`)
//! - `ngon_ngu`: tu_dong | en | vi (UI language; Auto follows Windows / ngôn ngữ giao diện; Tự động theo Windows)
//! - `chi_bieu_tuong`: khong | co (luôn hiện biểu tượng, không hiện hình thu nhỏ; mặc định không)
//! - `cay_mo_rong`: co | khong (cây tự mở tới thư mục đang mở; mặc định có)
//! - `hien_thu_vien`: khong | co (Thư viện ở ngăn điều hướng; mặc định không, như File Explorer)
//!
//! Kiểu xem nhớ theo thư mục nằm ở tệp riêng `xem_thu_muc.txt` (`xem_gd.rs`).
//!
//! "Mở thư mục bằng Quản lý tệp" (khoá giao diện `mo_thu_muc`) không ghi vào tệp
//! này: trạng thái thật nằm ở registry HKCU (`lien_ket.rs`, crate `tich_hop`).

use crate::{agent_gd, cua_so_khung, du_lieu, he_thong_mau, lien_ket, nen_he_thong, CuaSo, Token, AG, GD};
use loi::ngon_ngu::{self, LuaChon};
use slint::ComponentHandle;

/// Color mode: 0 follow system, 1 light, 2 dark (same as `Token.che_do_mau`).
/// Chế độ màu: 0 theo hệ thống, 1 sáng, 2 tối (giống `Token.che_do_mau`).
const CHE_DO_MAU: [&str; 3] = ["he_thong", "sang", "toi"];
const MAT_DO: [&str; 3] = ["thuong", "gon_danh_sach", "gon_ca_ung_dung"];
const VIEN: [&str; 2] = ["chuyen_mau", "mot_mau"];
const NHAN: [&str; 2] = ["windows", "ehd"];
const MO_MOI: [&str; 2] = ["tab", "cua_so"];
const MO_TAI: [&str; 2] = ["trang_chu", "may_nay"];
/// Same order as the segments in the Settings panel: 0 Claude Code, 1 Antigravity, 2 Off.
/// Thứ tự giống phân đoạn trong bảng Cài đặt: 0 Claude Code, 1 Antigravity, 2 Tắt.
pub const AGENT: [&str; 3] = ["claude", "antigravity", "tat"];
/// Model: 0 CLI default, 1 fast, 2 thorough.
/// Mô hình: 0 mặc định của CLI, 1 nhanh, 2 kỹ.
const AGENT_MUC: [&str; 3] = ["mac_dinh", "nhanh", "ky"];
/// Permission level on open: 0 read-only, 1 allow file edits.
/// Mức quyền khi mở: 0 chỉ đọc, 1 cho sửa tệp.
const AGENT_QUYEN: [&str; 2] = ["chi_doc", "sua_tep"];
const CO_KHONG: [&str; 2] = ["khong", "co"];

/// Default material: Mica (the direction the user chose; machines without
/// backdrop support fall back to solid color).
/// Chất liệu mặc định: Mica (người dùng chọn hướng này; máy không có
/// backdrop thì tự về màu đặc).
pub const CHAT_LIEU_MAC_DINH: i32 = nen_he_thong::MICA;

/// Loaded settings.
/// Cài đặt đã đọc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaiDat {
    pub che_do_mau: i32,
    pub chat_lieu: i32,
    pub mat_do: i32,
    pub vien_mot_mau: bool,
    pub nhan_ehd: bool,
    pub cua_so_moi: bool,
    /// Open the app (and new tabs) at This PC instead of Home.
    /// Mở ứng dụng (và tab mới) tại Máy này thay vì Trang chủ.
    pub mo_may_nay: bool,
    /// Agent the user picked (index into [`AGENT`]); `None` means not chosen (auto-pick).
    /// Agent lớn người dùng đã chọn (vị trí trong [`AGENT`]); `None` là chưa chọn (tự chọn).
    pub agent: Option<i32>,
    /// Index into [`AGENT_MUC`].
    /// Vị trí trong [`AGENT_MUC`].
    pub agent_muc: i32,
    /// Index into [`AGENT_QUYEN`].
    /// Vị trí trong [`AGENT_QUYEN`].
    pub agent_quyen: i32,
    pub agent_mo_san: bool,
    pub hien_an: bool,
    pub hien_duoi: bool,
    pub o_danh_dau: bool,
    /// Default layout (`loi::xem::kieu`).
    /// Bố cục mặc định (`loi::xem::kieu`).
    pub kieu_xem: u8,
    /// UI language choice (Auto, English, Vietnamese).
    /// Lựa chọn ngôn ngữ giao diện (Tự động, tiếng Anh, tiếng Việt).
    pub ngon_ngu: LuaChon,
    /// Always show icons, never thumbnails (Folder Options › View).
    /// Luôn hiện biểu tượng, không hiện hình thu nhỏ (Folder Options › View).
    pub chi_bieu_tuong: bool,
    /// The folder tree expands to the open folder (Folder Options › Navigation pane).
    /// Cây thư mục tự mở tới thư mục đang mở (Folder Options › Navigation pane).
    pub cay_mo_rong: bool,
    /// Libraries shown in the navigation pane (Folder Options › Navigation pane › Show libraries).
    /// Hiện Thư viện ở ngăn điều hướng (Folder Options › Navigation pane › Show libraries).
    pub hien_thu_vien: bool,
}

/// Libraries shown in the navigation pane (read when its entries are built).
/// Hiện Thư viện ở ngăn điều hướng (đọc khi dựng các mục của ngăn).
static HIEN_THU_VIEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether Libraries is shown in the navigation pane.
/// Có hiện Thư viện ở ngăn điều hướng không.
pub fn hien_thu_vien() -> bool {
    HIEN_THU_VIEN.load(std::sync::atomic::Ordering::Relaxed)
}

/// Order of the Quick access group in runs without a data folder (self-test).
/// Thứ tự cụm Truy cập nhanh ở lần chạy không có thư mục dữ liệu (tự thử).
static THU_TU_TAM: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Order the user dragged for the Quick access group (`he_thong::khoa_loi_tat` keys); empty: default.
/// Thứ tự người dùng đã kéo cho cụm Truy cập nhanh (khoá `he_thong::khoa_loi_tat`); rỗng: mặc định.
pub fn thu_tu_loi_tat() -> Vec<String> {
    let chu = match du_lieu::thu_muc() {
        Some(_) => du_lieu::doc_cai_dat("thu_tu_truy_cap_nhanh").unwrap_or_default(),
        None => THU_TU_TAM.lock().map(|t| t.clone()).unwrap_or_default(),
    };
    // "|" cannot appear in a path.
    // "|" không thể có trong đường dẫn.
    chu.split('|').filter(|s| !s.is_empty()).map(str::to_string).collect()
}

pub fn luu_thu_tu_loi_tat(thu_tu: &[String]) {
    let chu = thu_tu.join("|");
    ghi("thu_tu_truy_cap_nhanh", &chu);
    if let Ok(mut t) = THU_TU_TAM.lock() {
        *t = chu;
    }
}

/// Answers to "Trust this folder?" in runs without a data folder (self-test).
/// Câu trả lời "Tin thư mục này?" ở lần chạy không có thư mục dữ liệu (tự thử).
static TIN_TAM: std::sync::Mutex<Vec<(String, bool)>> = std::sync::Mutex::new(Vec::new());

fn ds_nao(tin: bool) -> Vec<String> {
    let chu = du_lieu::doc_cai_dat(if tin { "nao_tin" } else { "nao_khong_dung" }).unwrap_or_default();
    chu.split('|').filter(|s| !s.is_empty()).map(str::to_string).collect()
}

/// The user's answer for the brain of project `goc`; `None`: not asked yet.
/// Câu trả lời của người dùng cho bộ não của dự án `goc`; `None`: chưa hỏi.
pub fn tin_nao(goc: &std::path::Path) -> Option<bool> {
    let k = goc.to_string_lossy().to_lowercase();
    if du_lieu::thu_muc().is_none() {
        return TIN_TAM.lock().ok()?.iter().rev().find(|(g, _)| *g == k).map(|(_, t)| *t);
    }
    [true, false].into_iter().find(|t| ds_nao(*t).contains(&k))
}

pub fn luu_tin_nao(goc: &std::path::Path, tin: bool) {
    let k = goc.to_string_lossy().to_lowercase();
    if du_lieu::thu_muc().is_none() {
        if let Ok(mut t) = TIN_TAM.lock() {
            t.push((k, tin));
        }
        return;
    }
    for t in [true, false] {
        let mut ds = ds_nao(t);
        ds.retain(|g| *g != k);
        if t == tin {
            ds.push(k.clone());
        }
        ghi(if t { "nao_tin" } else { "nao_khong_dung" }, &ds.join("|"));
    }
}

impl Default for CaiDat {
    fn default() -> Self {
        CaiDat {
            che_do_mau: 0,
            chat_lieu: CHAT_LIEU_MAC_DINH,
            mat_do: 0,
            vien_mot_mau: false,
            nhan_ehd: false,
            cua_so_moi: false,
            mo_may_nay: false,
            agent: None,
            agent_muc: 0,
            agent_quyen: 0,
            agent_mo_san: false,
            hien_an: false,
            hien_duoi: true,
            o_danh_dau: false,
            kieu_xem: 0,
            ngon_ngu: LuaChon::TuDong,
            chi_bieu_tuong: false,
            cay_mo_rong: true,
            hien_thu_vien: false,
        }
    }
}

fn vi_tri(bang: &[&str], gia_tri: Option<String>) -> Option<i32> {
    let gia_tri = gia_tri?;
    bang.iter().position(|t| *t == gia_tri).map(|i| i as i32)
}

impl CaiDat {
    /// Builds from a key-reading function (so tests need no file).
    /// Dựng từ một hàm đọc khoá (để thử không cần tệp).
    pub fn tu(doc: impl Fn(&str) -> Option<String>) -> CaiDat {
        let mac_dinh = CaiDat::default();
        CaiDat {
            che_do_mau: vi_tri(&CHE_DO_MAU, doc("che_do_mau")).unwrap_or(mac_dinh.che_do_mau),
            chat_lieu: vi_tri(&nen_he_thong::TEN, doc("chat_lieu")).unwrap_or(mac_dinh.chat_lieu),
            mat_do: vi_tri(&MAT_DO, doc("mat_do")).unwrap_or(mac_dinh.mat_do),
            vien_mot_mau: vi_tri(&VIEN, doc("vien_chon")) == Some(1),
            nhan_ehd: vi_tri(&NHAN, doc("mau_nhan")) == Some(1),
            cua_so_moi: vi_tri(&MO_MOI, doc("mo_thu_muc_moi")) == Some(1),
            mo_may_nay: vi_tri(&MO_TAI, doc("mo_tai")) == Some(1),
            agent: vi_tri(&AGENT, doc("agent_lon")),
            agent_muc: vi_tri(&AGENT_MUC, doc("agent_muc")).unwrap_or(0),
            agent_quyen: vi_tri(&AGENT_QUYEN, doc("agent_quyen")).unwrap_or(0),
            agent_mo_san: vi_tri(&CO_KHONG, doc("agent_mo_san")) == Some(1),
            hien_an: vi_tri(&CO_KHONG, doc("hien_an")) == Some(1),
            hien_duoi: vi_tri(&CO_KHONG, doc("hien_duoi")) != Some(0),
            o_danh_dau: vi_tri(&CO_KHONG, doc("o_danh_dau")) == Some(1),
            kieu_xem: vi_tri(&crate::xem_gd::TEN_KIEU, doc("kieu_xem")).unwrap_or(0) as u8,
            ngon_ngu: LuaChon::tu_ten(doc("ngon_ngu").as_deref()),
            chi_bieu_tuong: vi_tri(&CO_KHONG, doc("chi_bieu_tuong")) == Some(1),
            cay_mo_rong: vi_tri(&CO_KHONG, doc("cay_mo_rong")) != Some(0),
            hien_thu_vien: vi_tri(&CO_KHONG, doc("hien_thu_vien")) == Some(1),
        }
    }

    /// Reads from the data folder (defaults if absent).
    /// Đọc từ thư mục dữ liệu (không có thì là mặc định).
    pub fn doc() -> CaiDat {
        CaiDat::tu(du_lieu::doc_cai_dat)
    }

    /// Where the app, new tabs and Win+E open: Home or This PC.
    /// Nơi mở ứng dụng, tab mới và Win+E: Trang chủ hoặc Máy này.
    pub fn mo_dau(&self) -> std::path::PathBuf {
        if self.mo_may_nay { loi::ViTriAo::MayNay.duong() } else { loi::ViTriAo::TrangChu.duong() }
    }
}

/// Pushes settings into the UI before the window shows (the material is actually applied
/// once the Win32 window exists, see [`khi_co_cua_so`]).
/// Đặt cài đặt vào giao diện trước khi cửa sổ hiện (chất liệu thật sự áp khi
/// cửa sổ Win32 đã có, xem [`khi_co_cua_so`]).
pub fn ap_dung_dau(ui: &CuaSo, cd: &CaiDat) {
    let token = ui.global::<Token>();
    token.set_che_do_mau(cd.che_do_mau);
    token.set_chat_lieu(cd.chat_lieu);
    token.set_mat_do(cd.mat_do);
    token.set_vien_mot_mau(cd.vien_mot_mau);
    cua_so_khung::dat_cao_tieu_de(token.get_cao_tieu_de());
    let gd = ui.global::<GD>();
    gd.set_nhan_ehd(cd.nhan_ehd);
    gd.set_mo_cua_so_moi(cd.cua_so_moi);
    gd.set_mo_tai_may_nay(cd.mo_may_nay);
    let ag = ui.global::<AG>();
    ag.set_quyen_mac_dinh(cd.agent_quyen);
    ag.set_mo_san(cd.agent_mo_san);
    // Not stored in cai_dat.txt: the real state is the registry (only read here).
    // Không nằm trong cai_dat.txt: trạng thái thật là registry (chỉ đọc ở đây).
    let tt = lien_ket::trang_thai();
    gd.set_mo_thu_muc_bat(tt.bat);
    gd.set_mo_thu_muc_duoc(tt.dung_duoc);
    gd.set_ghi_chu_win_e(lien_ket::ghi_chu_win_e(lien_ket::ban_windows()).into());
    gd.set_ngon_ngu(cd.ngon_ngu.so());
    gd.set_ngon_ngu_windows(ngon_ngu::cua_windows().ten_rieng().into());
    gd.set_phien_ban(env!("CARGO_PKG_VERSION").into());
    gd.set_chi_bieu_tuong(cd.chi_bieu_tuong);
    crate::hinh_xem::dat_chi_bieu_tuong(cd.chi_bieu_tuong);
    gd.set_cay_mo_rong(cd.cay_mo_rong);
    gd.set_hien_thu_vien(cd.hien_thu_vien);
    HIEN_THU_VIEN.store(cd.hien_thu_vien, std::sync::atomic::Ordering::Relaxed);
    gd.set_kieu_mac_dinh(cd.kieu_xem as i32);
    ap_bo_cuc(ui);
}

/// Pane layout the user dragged / toggled (widths in logical pixels; `None` keeps the default).
/// Bố cục ngăn người dùng đã kéo / bật tắt (bề rộng theo điểm logic; `None` là giữ mặc định).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BoCuc {
    pub rong_ngan_trai: Option<f32>,
    pub rong_khung_phai: Option<f32>,
    pub rong_khung_agent: Option<f32>,
    pub cao_nhap_agent: Option<f32>,
    pub hien_ngan_trai: bool,
    pub ngan_trai_gon: bool,
    pub thu_khoi_dau: bool,
    pub thu_khoi_sau: bool,
    // Navigation pane: 0 Quick access, 1 Tree.
    // Ngăn điều hướng: 0 Truy cập nhanh, 1 Cây thư mục.
    pub che_do_ngan: i32,
    // Quick access mode: the System tools and Performance sections are open.
    // Chế độ Truy cập nhanh: khối Công cụ hệ thống và khối Hiệu năng đang mở.
    pub mo_cong_cu: bool,
    pub mo_hieu_nang: bool,
    // Quick access mode: the Pinned, Personal and Cloud clusters are closed.
    // Chế độ Truy cập nhanh: các cụm Đã ghim, Cá nhân, Đám mây đang thu gọn.
    pub thu_ghim: bool,
    pub thu_ca_nhan: bool,
    pub thu_dam_may: bool,
}

/// Widths outside this range are ignored (a damaged file must not make a pane vanish or eat the window).
/// Bề rộng ngoài khoảng này bị bỏ qua (tệp hỏng không được làm ngăn biến mất hay chiếm cả cửa sổ).
const RONG_HOP_LE: std::ops::RangeInclusive<f32> = 40.0..=2000.0;

impl BoCuc {
    /// Builds from a key-reading function (testable without a file).
    /// Dựng từ một hàm đọc khoá (thử được không cần tệp).
    pub fn tu(doc: impl Fn(&str) -> Option<String>) -> BoCuc {
        let rong = |k: &str| doc(k).and_then(|v| v.parse::<f32>().ok()).filter(|v| RONG_HOP_LE.contains(v));
        BoCuc {
            rong_ngan_trai: rong("rong_ngan_trai"),
            rong_khung_phai: rong("rong_khung_phai"),
            rong_khung_agent: rong("rong_khung_agent"),
            cao_nhap_agent: rong("cao_nhap_agent"),
            hien_ngan_trai: vi_tri(&CO_KHONG, doc("hien_ngan_trai")) != Some(0),
            ngan_trai_gon: vi_tri(&CO_KHONG, doc("ngan_trai_gon")) == Some(1),
            thu_khoi_dau: vi_tri(&CO_KHONG, doc("thu_khoi_dau")) == Some(1),
            thu_khoi_sau: vi_tri(&CO_KHONG, doc("thu_khoi_sau")) == Some(1),
            // Quick access is the default; the old "cay" value (Tree as default, before 1.2.0) is not kept.
            // Truy cập nhanh là mặc định; giá trị "cay" cũ (Cây là mặc định, trước 1.2.0) không giữ.
            che_do_ngan: i32::from(doc("che_do_ngan").as_deref() == Some("cay_thu_muc")),
            mo_cong_cu: vi_tri(&CO_KHONG, doc("ngan_cong_cu")) != Some(0),
            mo_hieu_nang: vi_tri(&CO_KHONG, doc("ngan_hieu_nang")) != Some(0),
            thu_ghim: vi_tri(&CO_KHONG, doc("ngan_da_ghim")) == Some(0),
            thu_ca_nhan: vi_tri(&CO_KHONG, doc("ngan_ca_nhan")) == Some(0),
            thu_dam_may: vi_tri(&CO_KHONG, doc("ngan_dam_may")) == Some(0),
        }
    }
}

/// Restores the pane layout (widths, navigation pane shown / collapsed).
/// Khôi phục bố cục ngăn (bề rộng, ngăn điều hướng hiện / thu gọn).
pub fn ap_bo_cuc(ui: &CuaSo) {
    let bc = BoCuc::tu(du_lieu::doc_cai_dat);
    let gd = ui.global::<GD>();
    if let Some(v) = bc.rong_ngan_trai {
        gd.set_rong_ngan_trai(v);
    }
    if let Some(v) = bc.rong_khung_phai {
        gd.set_rong_khung_phai(v);
    }
    if let Some(v) = bc.rong_khung_agent {
        gd.set_rong_khung_agent(v);
    }
    if let Some(v) = bc.cao_nhap_agent {
        gd.set_cao_nhap_agent(v);
    }
    gd.set_hien_ngan_trai(bc.hien_ngan_trai);
    gd.set_ngan_trai_gon(bc.ngan_trai_gon);
    gd.set_thu_khoi_dau(bc.thu_khoi_dau);
    gd.set_thu_khoi_sau(bc.thu_khoi_sau);
    gd.set_che_do_ngan(bc.che_do_ngan);
    gd.set_mo_cong_cu_ngan(bc.mo_cong_cu);
    gd.set_mo_hieu_nang_ngan(bc.mo_hieu_nang);
    gd.set_mo_ghim_ngan(!bc.thu_ghim);
    gd.set_mo_ca_nhan_ngan(!bc.thu_ca_nhan);
    gd.set_mo_dam_may_ngan(!bc.thu_dam_may);
    if bc.che_do_ngan == 1 {
        crate::cay_thu_muc::khi_bat();
    }
}

/// Saves the pane layout (called when a splitter is released or a pane is toggled).
/// Lưu bố cục ngăn (gọi khi nhả thanh chia hay bật tắt một ngăn).
fn luu_bo_cuc(ui: &CuaSo) {
    let gd = ui.global::<GD>();
    ghi("rong_ngan_trai", &format!("{}", gd.get_rong_ngan_trai().round()));
    ghi("rong_khung_phai", &format!("{}", gd.get_rong_khung_phai().round()));
    ghi("rong_khung_agent", &format!("{}", gd.get_rong_khung_agent().round()));
    ghi("cao_nhap_agent", &format!("{}", gd.get_cao_nhap_agent().round()));
    ghi("hien_ngan_trai", CO_KHONG[gd.get_hien_ngan_trai() as usize]);
    ghi("ngan_trai_gon", CO_KHONG[gd.get_ngan_trai_gon() as usize]);
    ghi("thu_khoi_dau", CO_KHONG[gd.get_thu_khoi_dau() as usize]);
    ghi("thu_khoi_sau", CO_KHONG[gd.get_thu_khoi_sau() as usize]);
    ghi("che_do_ngan", if gd.get_che_do_ngan() == 1 { "cay_thu_muc" } else { "nhanh" });
    ghi("ngan_cong_cu", CO_KHONG[gd.get_mo_cong_cu_ngan() as usize]);
    ghi("ngan_hieu_nang", CO_KHONG[gd.get_mo_hieu_nang_ngan() as usize]);
    ghi("ngan_da_ghim", CO_KHONG[gd.get_mo_ghim_ngan() as usize]);
    ghi("ngan_ca_nhan", CO_KHONG[gd.get_mo_ca_nhan_ngan() as usize]);
    ghi("ngan_dam_may", CO_KHONG[gd.get_mo_dam_may_ngan() as usize]);
}

/// Sets the language for Rust texts and for the Slint @tr texts (call after the window exists).
/// Đặt ngôn ngữ cho chữ phía Rust và chữ @tr của Slint (gọi khi đã có cửa sổ).
pub fn ap_ngon_ngu(lua_chon: LuaChon) {
    let n = lua_chon.giai();
    ngon_ngu::dat(n);
    if let Err(loi) = slint::select_bundled_translation(n.ma_slint()) {
        eprintln!("[ngon_ngu] {loi}");
    }
}

/// Language changed in Settings: switch now and rebuild texts made on the Rust side.
/// Đổi ngôn ngữ trong Cài đặt: đổi ngay và dựng lại các chữ do Rust tạo.
fn doi_ngon_ngu(ui: &CuaSo, lua_chon: LuaChon) {
    ap_ngon_ngu(lua_chon);
    let gd = ui.global::<GD>();
    gd.set_ngon_ngu(lua_chon.so());
    gd.set_ghi_chu_win_e(lien_ket::ghi_chu_win_e(lien_ket::ban_windows()).into());
    crate::phim_tat::khoi_tao(ui);
    crate::tuy_chon::len_giao_dien(ui);
    crate::dieu_huong::dat_ten_bo_loc(ui);
    agent_gd::doi_ngon_ngu(ui);
    crate::cai_cli::doi_ngon_ngu();
    crate::cong_cu::doi_ngon_ngu();
    crate::hieu_nang::doi_ngon_ngu();
    if let Some(bo) = crate::dieu_khien::bo_hien_tai() {
        // Navigation pane, column names and group rows, then reload the panes (types, status bar, Home, This PC).
        // Ngăn điều hướng, tên cột và dòng nhóm, rồi tải lại các ngăn (loại tệp, thanh trạng thái, Trang chủ, Máy này).
        bo.dung_lai_loi_tat();
        crate::xem_gd::doi_ngon_ngu(&bo.trang_thai.borrow());
        bo.tai_lai_cac_ngan();
    }
}

/// Turns "Open folders with File Manager" on / off from the Settings panel (writes the HKCU
/// registry via crate `tich_hop`, not cai_dat.txt). Self-test mode does not touch the registry.
/// Bật / tắt "Mở thư mục bằng Quản lý tệp" từ bảng Cài đặt (ghi registry HKCU
/// qua crate `tich_hop`, không ghi cai_dat.txt). Chế độ tự chạy không đụng registry.
fn doi_mo_thu_muc(ui: &CuaSo, bat: bool) {
    let gd = ui.global::<GD>();
    let bao = |cau: &str| {
        if let Some(bo) = crate::dieu_khien::bo_hien_tai() {
            bo.bao(cau);
        }
    };
    if crate::che_do::la_tu_dong() {
        println!("[cai_dat] mo_thu_muc={} (che do tu thu: khong ghi registry)", u8::from(bat));
        bao(loi::ngon_ngu::tr("Test mode: folder opening is not changed.", "Chế độ tự thử: không đổi cách mở thư mục."));
        return;
    }
    bao(&lien_ket::dat(bat).unwrap_or_else(|loi| loi));
    let tt = lien_ket::trang_thai();
    gd.set_mo_thu_muc_bat(tt.bat);
    gd.set_mo_thu_muc_duoc(tt.dung_duoc);
}

/// The Win32 window was just created: set the backdrop from the material and color mode.
/// Cửa sổ Win32 vừa được tạo: đặt backdrop theo chất liệu và chế độ màu.
pub fn khi_co_cua_so(ui: &CuaSo, hwnd: isize) {
    crate::ti_le::ap(ui);
    crate::bieu_tuong_tep::dat_ti_le(ui.window().scale_factor());
    crate::che_do::khi_tao_cua_so(hwnd);
    nen_he_thong::gan(hwnd);
    ap_chat_lieu(ui);
}

/// Applies the selected material to the window; tells the UI whether the machine supports backdrops.
/// Áp chất liệu đang chọn lên cửa sổ; báo cho giao diện máy có backdrop không.
fn ap_chat_lieu(ui: &CuaSo) {
    let token = ui.global::<Token>();
    let co = nen_he_thong::dat(token.get_chat_lieu(), token.get_toi());
    token.set_co_nen_he_thong(co);
}

/// Writes one key (used by other modules, e.g. the view mode).
/// Ghi một khoá (dùng cho các mô-đun khác, ví dụ kiểu xem).
pub fn luu(khoa: &str, gia_tri: &str) {
    ghi(khoa, gia_tri);
}

fn ghi(khoa: &str, gia_tri: &str) {
    // Runs without a data folder (self-test without --du-lieu): do not write.
    // Lần chạy không có thư mục dữ liệu (tự thử không có --du-lieu): không ghi.
    if du_lieu::thu_muc().is_some() {
        if let Err(loi) = du_lieu::ghi_cai_dat(khoa, gia_tri) {
            eprintln!("Không ghi được cài đặt {khoa}: {loi}");
        }
    }
}

/// Applies one change from the Settings panel.
/// Áp một thay đổi của bảng Cài đặt.
pub fn doi(ui: &CuaSo, khoa: &str, gia_tri: i32) {
    let token = ui.global::<Token>();
    let gd = ui.global::<GD>();
    match khoa {
        "che_do_mau" => {
            let v = gia_tri.clamp(0, 2);
            token.set_che_do_mau(v);
            ap_chat_lieu(ui);
            ghi(khoa, CHE_DO_MAU[v as usize]);
        }
        "chat_lieu" => {
            let v = gia_tri.clamp(0, 3);
            token.set_chat_lieu(v);
            ap_chat_lieu(ui);
            ghi(khoa, nen_he_thong::TEN[v as usize]);
        }
        // Interface scale (src/ti_le.rs): applied to the open window at once.
        // Tỷ lệ giao diện (src/ti_le.rs): áp ngay cho cửa sổ đang mở.
        "ti_le" => ghi(khoa, &crate::ti_le::doi(ui, gia_tri)),
        "mat_do" => {
            let v = gia_tri.clamp(0, 2);
            token.set_mat_do(v);
            cua_so_khung::dat_cao_tieu_de(token.get_cao_tieu_de());
            ghi(khoa, MAT_DO[v as usize]);
        }
        "vien_chon" => {
            token.set_vien_mot_mau(gia_tri == 1);
            ghi(khoa, VIEN[(gia_tri == 1) as usize]);
        }
        "mau_nhan" => {
            gd.set_nhan_ehd(gia_tri == 1);
            he_thong_mau::ap_dung(ui, gia_tri == 1);
            ghi(khoa, NHAN[(gia_tri == 1) as usize]);
        }
        "mo_thu_muc_moi" => {
            gd.set_mo_cua_so_moi(gia_tri == 1);
            ghi(khoa, MO_MOI[(gia_tri == 1) as usize]);
        }
        "mo_thu_muc" => doi_mo_thu_muc(ui, gia_tri == 1),
        // "On reopen" (src/phien.rs): 1 restores the previous tabs, 0 Home.
        // "Khi mở lại" (src/phien.rs): 1 mở lại các tab lần trước, 0 Trang chủ.
        "mo_lai" => crate::phien::doi_cai_dat(ui, gia_tri),
        "mo_tai" => {
            let may_nay = gia_tri == 1;
            gd.set_mo_tai_may_nay(may_nay);
            if let Some(bo) = crate::dieu_khien::bo_hien_tai() {
                bo.dat_thu_muc_tab_moi(CaiDat { mo_may_nay: may_nay, ..CaiDat::default() }.mo_dau());
            }
            ghi(khoa, MO_TAI[may_nay as usize]);
        }
        "agent_lon" => {
            let v = gia_tri.clamp(0, 2);
            agent_gd::doi_noi(ui, v);
            ghi(khoa, AGENT[v as usize]);
        }
        // Test scripts only (no control in Settings since each CLI has its own model): a preset
        // for the CLIs that have no model chosen. Not written to disk.
        // Chỉ cho kịch bản thử (không còn điều khiển trong Cài đặt từ khi mỗi CLI có mô hình
        // riêng): mức đặt sẵn cho CLI chưa chọn mô hình. Không ghi xuống đĩa.
        "agent_muc" => agent_gd::doi_muc(ui, gia_tri.clamp(0, 2)),
        "agent_quyen" => {
            let v = gia_tri.clamp(0, 1);
            ui.global::<AG>().set_quyen_mac_dinh(v);
            agent_gd::doi_quyen_mac_dinh(ui, v);
            ghi(khoa, AGENT_QUYEN[v as usize]);
        }
        // Reasoning effort (`--effort`) of both CLIs at once: 0 the CLI's default, then the values
        // of `NO_LUC`. The cards in Settings set it per CLI (`AG.dat_no_luc`).
        // Mức suy luận (`--effort`) của cả hai CLI cùng lúc: 0 mặc định của CLI, sau đó là các giá
        // trị của `NO_LUC`. Các thẻ trong Cài đặt đặt riêng cho từng CLI (`AG.dat_no_luc`).
        "agent_no_luc" => {
            let muc = agent_lon::noi_chay::NO_LUC;
            let v = gia_tri.clamp(0, muc.len() as i32);
            for (i, k) in agent_gd::KHOA_NO_LUC.iter().enumerate() {
                agent_gd::doi_no_luc(i, v);
                ghi(k, if v == 0 { "mac_dinh" } else { muc[v as usize - 1] });
            }
            crate::cai_cli::doi_lua_chon();
        }
        "agent_mo_san" => {
            ui.global::<AG>().set_mo_san(gia_tri == 1);
            ghi(khoa, CO_KHONG[(gia_tri == 1) as usize]);
        }
        "ngon_ngu" => {
            let lua_chon = LuaChon::tu_so(gia_tri);
            doi_ngon_ngu(ui, lua_chon);
            ghi(khoa, lua_chon.ten());
        }
        "chi_bieu_tuong" => {
            let bat = gia_tri == 1;
            gd.set_chi_bieu_tuong(bat);
            crate::hinh_xem::dat_chi_bieu_tuong(bat);
            ghi(khoa, CO_KHONG[bat as usize]);
            if let Some(bo) = crate::dieu_khien::bo_hien_tai() {
                bo.dat_lai_hang();
                bo.dong_bo();
            }
        }
        "cay_mo_rong" => {
            let bat = gia_tri == 1;
            gd.set_cay_mo_rong(bat);
            ghi(khoa, CO_KHONG[bat as usize]);
        }
        "hien_thu_vien" => {
            let bat = gia_tri == 1;
            gd.set_hien_thu_vien(bat);
            HIEN_THU_VIEN.store(bat, std::sync::atomic::Ordering::Relaxed);
            ghi(khoa, CO_KHONG[bat as usize]);
            if let Some(bo) = crate::dieu_khien::bo_hien_tai() {
                bo.dung_lai_loi_tat();
            }
        }
        // Default layout for folders without a remembered view (`loi::xem::kieu`).
        // Bố cục mặc định cho thư mục chưa nhớ kiểu xem (`loi::xem::kieu`).
        "kieu_xem" => {
            let k = gia_tri.clamp(0, crate::xem_gd::TEN_KIEU.len() as i32 - 1);
            crate::xem_gd::dat_kieu_mac_dinh(k as u8);
            gd.set_kieu_mac_dinh(k);
        }
        // Navigation pane: 0 Quick access, 1 Tree.
        // Ngăn điều hướng: 0 Truy cập nhanh, 1 Cây thư mục.
        "che_do_ngan" => {
            let v = gia_tri.clamp(0, 1);
            gd.set_che_do_ngan(v);
            if v == 1 {
                crate::cay_thu_muc::khi_bat();
            }
            luu_bo_cuc(ui);
        }
        khac => eprintln!("Không có cài đặt «{khac}»"),
    }
}

/// Commands of the Settings page that are not a choice: "dat_lai_kieu_xem" (forget every folder's
/// view), "dat_lai_bo_cuc" (pane widths back to default), "mo_du_lieu" (open the data folder),
/// "trang_chu:<lệnh>" (Home switches / Clear history, see `BoDieuKhien::lenh_trang_chu`),
/// "tuy_chon_mac_dinh" (folder options back to default, `tuy_chon.rs`).
/// Lệnh của trang Cài đặt không phải lựa chọn: "dat_lai_kieu_xem" (quên kiểu xem của mọi thư mục),
/// "dat_lai_bo_cuc" (bề rộng các ngăn về mặc định), "mo_du_lieu" (mở thư mục dữ liệu),
/// "trang_chu:<lệnh>" (công tắc Trang chủ / Xoá lịch sử, xem `BoDieuKhien::lenh_trang_chu`).
pub fn lenh(ui: &CuaSo, lenh: &str) {
    let tr = loi::ngon_ngu::tr;
    let bo = crate::dieu_khien::bo_hien_tai();
    let bao = |cau: &str| {
        if let Some(bo) = &bo {
            bo.bao(cau);
        }
    };
    match lenh {
        "dat_lai_kieu_xem" => {
            crate::xem_gd::quen_kieu_xem();
            if let Some(bo) = &bo {
                bo.tai_lai_cac_ngan();
            }
            bao(tr("Folder views were reset.", "Đã đặt lại kiểu xem của các thư mục."));
        }
        "dat_lai_bo_cuc" => {
            let gd = ui.global::<GD>();
            let token = ui.global::<Token>();
            gd.set_rong_ngan_trai(token.get_rong_ngan_trai());
            gd.set_rong_khung_phai(token.get_rong_khung_phai());
            gd.set_rong_khung_agent(token.get_rong_khung_agent());
            gd.set_cao_nhap_agent(token.get_cao_nhap_mac_dinh());
            gd.set_hien_ngan_trai(true);
            gd.set_ngan_trai_gon(false);
            luu_bo_cuc(ui);
            bao(tr("Pane layout was reset.", "Đã đặt lại bố cục các ngăn."));
        }
        "tuy_chon_mac_dinh" => {
            crate::tuy_chon::ve_mac_dinh(ui);
            bao(tr("Folder options are back to their defaults.", "Các tuỳ chọn thư mục đã về mặc định."));
        }
        "mo_du_lieu" => match du_lieu::thu_muc() {
            Some(tm) if !crate::che_do::la_tu_dong() => {
                if let Some(bo) = &bo {
                    bo.mo_tab_moi(&tm);
                }
            }
            Some(_) => bao(tr("Test mode: the data folder was not opened.", "Chế độ tự thử: không mở thư mục dữ liệu.")),
            None => bao(tr("This copy has no data folder.", "Bản này không có thư mục dữ liệu.")),
        },
        khac => {
            if let (Some(lenh_tc), Some(bo)) = (khac.strip_prefix("trang_chu:"), &bo) {
                bo.lenh_trang_chu(lenh_tc);
                dat_cong_tac_trang_chu(ui);
            } else {
                eprintln!("Không có lệnh cài đặt «{khac}»");
            }
        }
    }
}

/// Pushes Explorer's Home switches (Recent files, Frequent folders, Office.com files) to the UI.
/// Đẩy các công tắc Trang chủ của Explorer (tệp gần đây, thư mục hay dùng, tệp Office.com) lên giao diện.
pub fn dat_cong_tac_trang_chu(ui: &CuaSo) {
    use crate::trang_ao::{cong_tac, CONG_TAC_GAN_DAY, CONG_TAC_HAY_DUNG, CONG_TAC_OFFICE};
    let gd = ui.global::<GD>();
    gd.set_tc_gan_day(cong_tac(CONG_TAC_GAN_DAY));
    gd.set_tc_hay_dung(cong_tac(CONG_TAC_HAY_DUNG));
    gd.set_tc_office(cong_tac(CONG_TAC_OFFICE));
}

/// Whether one setting matches the Settings page search: every word of the query appears in
/// the setting's text, ignoring case and Vietnamese diacritics.
/// Một cài đặt có khớp ô tìm của trang Cài đặt không: mọi từ của câu tìm đều có trong chữ
/// của cài đặt, không phân biệt hoa thường và dấu tiếng Việt.
pub fn khop(chu: &str, tim: &str) -> bool {
    let chu = loi::bo_dau::gap(chu);
    loi::bo_dau::gap(tim).split_whitespace().all(|tu| chu.contains(tu))
}

/// Wires the Settings panel callbacks and the light / dark mode change.
/// Nối các lời gọi lại của bảng Cài đặt và của việc đổi chế độ sáng / tối.
pub fn noi(ui: &CuaSo) {
    let gd = ui.global::<GD>();
    let yeu = ui.as_weak();
    gd.on_doi_cai_dat(move |khoa, gia_tri| {
        if let Some(ui) = yeu.upgrade() {
            doi(&ui, khoa.as_str(), gia_tri);
        }
    });
    let yeu = ui.as_weak();
    gd.on_lenh_cai_dat(move |l| {
        if let Some(ui) = yeu.upgrade() {
            lenh(&ui, l.as_str());
        }
    });
    gd.on_cai_dat_khop(|chu, tim| khop(chu.as_str(), tim.as_str()));
    let yeu = ui.as_weak();
    gd.on_luu_bo_cuc(move || {
        if let Some(ui) = yeu.upgrade() {
            luu_bo_cuc(&ui);
        }
    });
    // Light / dark mode changed: the backdrop follows (light or dark Mica).
    // Chế độ sáng / tối đổi: backdrop đổi theo (Mica sáng hay tối).
    let yeu = ui.as_weak();
    gd.on_doi_toi(move |_| {
        if let Some(ui) = yeu.upgrade() {
            ap_chat_lieu(&ui);
        }
    });
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn bo_cuc_doc_va_bo_gia_tri_hong() {
        let bc = BoCuc::tu(|_| None);
        // No file yet: the navigation pane is shown as Quick access, the two Quick access sections are open.
        // Chưa có tệp: ngăn điều hướng hiện ở chế độ Truy cập nhanh, hai khối của chế độ Truy cập nhanh đang mở.
        assert_eq!(bc, BoCuc { hien_ngan_trai: true, che_do_ngan: 0, mo_cong_cu: true, mo_hieu_nang: true, ..BoCuc::default() });
        assert_eq!(BoCuc::tu(|k| (k == "che_do_ngan").then(|| "cay_thu_muc".to_string())).che_do_ngan, 1);
        // The pre-1.2.0 value "cay" falls back to Quick access. / Giá trị "cay" trước 1.2.0 về Truy cập nhanh.
        assert_eq!(BoCuc::tu(|k| (k == "che_do_ngan").then(|| "cay".to_string())).che_do_ngan, 0);
        let bc = BoCuc::tu(|k| match k {
            "rong_ngan_trai" => Some("300".into()),
            "rong_khung_phai" => Some("abc".into()),
            "rong_khung_agent" => Some("99999".into()),
            "hien_ngan_trai" => Some("khong".into()),
            "ngan_trai_gon" => Some("co".into()),
            "ngan_cong_cu" | "ngan_ca_nhan" => Some("khong".into()),
            _ => None,
        });
        assert!(!bc.mo_cong_cu && bc.mo_hieu_nang);
        assert!(bc.thu_ca_nhan && !bc.thu_dam_may && !bc.thu_ghim);
        assert_eq!(bc.rong_ngan_trai, Some(300.0));
        assert_eq!(bc.rong_khung_phai, None);
        assert_eq!(bc.rong_khung_agent, None);
        assert!(!bc.hien_ngan_trai);
        assert!(bc.ngan_trai_gon);
    }

    #[test]
    fn doc_cai_dat_va_mac_dinh() {
        let cd = CaiDat::tu(|_| None);
        assert_eq!(cd, CaiDat::default());
        assert_eq!(cd.chat_lieu, nen_he_thong::MICA);
        assert_eq!((cd.agent, cd.agent_muc, cd.agent_quyen, cd.agent_mo_san), (None, 0, 0, false));
        assert_eq!(cd.che_do_mau, 0, "mặc định theo hệ thống");
        let bang = [
            ("che_do_mau", "toi"),
            ("chat_lieu", "acrylic"),
            ("mat_do", "gon_ca_ung_dung"),
            ("vien_chon", "mot_mau"),
            ("mau_nhan", "ehd"),
            ("mo_thu_muc_moi", "cua_so"),
            ("mo_tai", "may_nay"),
            ("agent_lon", "antigravity"),
            ("agent_muc", "ky"),
            ("agent_quyen", "sua_tep"),
            ("agent_mo_san", "co"),
            ("hien_an", "co"),
            ("hien_duoi", "khong"),
            ("o_danh_dau", "co"),
            ("kieu_xem", "danh_sach"),
            ("ngon_ngu", "en"),
            ("chi_bieu_tuong", "co"),
            ("cay_mo_rong", "khong"),
            ("hien_thu_vien", "co"),
        ];
        let cd = CaiDat::tu(|k| bang.iter().find(|(a, _)| *a == k).map(|(_, v)| v.to_string()));
        assert_eq!(
            cd,
            CaiDat {
                che_do_mau: 2,
                chat_lieu: 2,
                mat_do: 2,
                vien_mot_mau: true,
                nhan_ehd: true,
                cua_so_moi: true,
                mo_may_nay: true,
                agent: Some(1),
                agent_muc: 2,
                agent_quyen: 1,
                agent_mo_san: true,
                hien_an: true,
                hien_duoi: false,
                o_danh_dau: true,
                kieu_xem: 3,
                ngon_ngu: LuaChon::En,
                chi_bieu_tuong: true,
                cay_mo_rong: false,
                hien_thu_vien: true,
            }
        );
        // Defaults: show file name extensions, hide hidden items, Details layout.
        // Mặc định: hiện đuôi tên tệp, không hiện mục ẩn, bố cục Chi tiết.
        let cd = CaiDat::tu(|_| None);
        assert_eq!((cd.hien_an, cd.hien_duoi, cd.o_danh_dau, cd.kieu_xem), (false, true, false, 0));
        let cd = CaiDat::tu(|k| (k == "agent_lon").then(|| "tat".to_string()));
        assert_eq!(cd.agent, Some(2));
        // Old versions only had nhanh | ky: still readable.
        // Bản cũ chỉ có nhanh | ky: vẫn đọc được.
        assert_eq!(CaiDat::tu(|k| (k == "agent_muc").then(|| "nhanh".to_string())).agent_muc, 1);
        // Unknown values fall back to the default.
        // Giá trị lạ thì về mặc định.
        let cd = CaiDat::tu(|k| (k == "chat_lieu").then(|| "kinh_mau".to_string()));
        assert_eq!(cd.chat_lieu, CHAT_LIEU_MAC_DINH);
        // Language: missing or unknown is Auto.
        // Ngôn ngữ: không có hoặc lạ thì là Tự động.
        assert_eq!(CaiDat::tu(|_| None).ngon_ngu, LuaChon::TuDong);
        assert_eq!(CaiDat::tu(|k| (k == "ngon_ngu").then(|| "vi".to_string())).ngon_ngu, LuaChon::Vi);
        assert_eq!(CaiDat::tu(|k| (k == "ngon_ngu").then(|| "fr".to_string())).ngon_ngu, LuaChon::TuDong);
        // Thumbnails shown and the tree expanding are the defaults (like File Explorer).
        // Mặc định hiện hình thu nhỏ và cây tự mở rộng (như File Explorer).
        assert_eq!((cd_mac_dinh().chi_bieu_tuong, cd_mac_dinh().cay_mo_rong), (false, true));
        // Libraries hidden by default (like File Explorer 11).
        // Mặc định ẩn Thư viện (như File Explorer 11).
        assert!(!cd_mac_dinh().hien_thu_vien);
    }

    fn cd_mac_dinh() -> CaiDat {
        CaiDat::tu(|_| None)
    }

    #[test]
    fn tim_cai_dat_bo_dau_va_moi_tu() {
        assert!(khop("Đặt lại kiểu xem thư mục", "dat lai"));
        assert!(khop("Đặt lại kiểu xem thư mục", "THƯ  xem"));
        assert!(khop("Reset folder views", "reset"));
        assert!(!khop("Đặt lại bố cục ngăn", "dat lai thu muc"));
        assert!(khop("Bất kỳ", ""));
    }
}
