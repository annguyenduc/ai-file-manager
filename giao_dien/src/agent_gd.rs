//! Agent pane: a formatted command-line window wired straight to the real CLI (Claude Code
//! `claude` or Antigravity `agy`, crate `agent_lon`).
//!
//! - ONE CLI process stays open for the whole conversation (two-way stream-json), running in the
//!   folder of the pane that was active when the session opened. Each typed message is one line
//!   sent to stdin; every event the CLI prints (streaming text, tools, results, denials, turn end)
//!   goes into [`BanGhi`] and is drawn as blocks (ui/khung_agent.slint, ui/agent_tt.slint).
//! - Folder: the session runs at the project root (nearest folder holding a brain: `.agents`...,
//!   [`agent_lon::du_an`]) once the user trusts it, else in the folder being viewed. With no
//!   conversation yet it follows the folder being viewed. Once there is one, the session keeps its
//!   folder, the pane shows "Viewing: …" and only `/cd` switches: the conversation is put aside and
//!   comes back when switching back. Older ones are in the list ([`agent_lon::hoi_thoai`]).
//! - Brain: read-only. Claude Code asks before every write; Antigravity is blocked until the user
//!   allows one turn. Antigravity's shell commands cannot be filtered, so Full access there needs a
//!   confirmation that says so.
//! - Permission level (Read only / Allow file edits / Full access) becomes CLI flags when the
//!   process opens ([`CauHinh::co_quyen`]); changing the level reopens the process and resumes the
//!   conversation. Full access is never saved; it asks again every time it is turned on.
//! - Stop (button, Esc, Ctrl+C, `/dung`): kills the whole process tree (Job object); the next
//!   message reopens the process and resumes the conversation.
//! - Turns with file-editing / command-running tools: reload the file list when the turn ends.
//! Khung Agent: một cửa sổ dòng lệnh đã định dạng, nối thẳng với CLI thật (Claude Code
//! `claude` hoặc Antigravity `agy`, crate `agent_lon`).
//!
//! - MỘT tiến trình CLI giữ mở cho cả cuộc trò chuyện (stream-json hai chiều), chạy trong thư mục
//!   của ngăn đang hoạt động lúc mở phiên. Mỗi câu gõ là một dòng gửi vào stdin; mọi sự kiện CLI
//!   in ra (chữ chạy dần, công cụ, kết quả, từ chối, kết thúc lượt) đổ vào [`BanGhi`] rồi vẽ
//!   thành các khối (ui/khung_agent.slint, ui/agent_tt.slint).
//! - Thư mục: phiên chạy ở gốc dự án (thư mục gần nhất có bộ não: `.agents`..., [`agent_lon::du_an`])
//!   khi người dùng đã tin, không thì ở thư mục đang xem. Chưa có cuộc trò chuyện thì theo thư mục
//!   đang xem. Đã có thì phiên giữ thư mục của nó, khung báo "Đang xem: …" và `/cd` mới chuyển: cuộc
//!   đang dở được cất, chuyển về thì hiện lại. Các cuộc cũ nằm ở danh sách ([`agent_lon::hoi_thoai`]).
//! - Bộ não: chỉ đọc. Claude Code hỏi trước mỗi lần ghi; Antigravity bị chặn cho tới khi người dùng
//!   cho ghi một lượt. Lệnh shell của Antigravity không lọc được, nên Toàn quyền ở đó cần một lần xác
//!   nhận có nói rõ điều này.
//! - Mức quyền (Chỉ đọc / Cho sửa tệp / Toàn quyền) thành cờ của CLI lúc mở tiến trình
//!   ([`CauHinh::co_quyen`]); đổi mức thì mở lại tiến trình, nối tiếp cuộc trò chuyện.
//!   Toàn quyền không bao giờ lưu, mỗi lần bật đều hỏi lại.
//! - Dừng (nút, Esc, Ctrl+C, `/dung`): giết cả cây tiến trình (Job object); câu sau mở lại tiến
//!   trình và nối tiếp cuộc trò chuyện.
//! - Lượt có công cụ sửa tệp / chạy lệnh: xong lượt thì tải lại danh sách tệp.

use crate::cai_dat::CaiDat;
use crate::dieu_khien::{bo_hien_tai, BoDieuKhien};
use crate::{CuaSo, DoanGD, HoiThoaiGD, KhoiGD, TepGD, AG, GD};
use loi::ngon_ngu::tr;
use agent_lon::dinh_dang::{chu_thuong, tach_doan};
use agent_lon::du_an::{nao_trong, ngu_canh, tim_du_an};
use agent_lon::hoi_thoai::{self, HoiThoai, DAU_YEU_CAU};
use agent_lon::lenh::{la_mac_dinh, tro_giup};
use agent_lon::loi::phan_loai;
use agent_lon::noi_chay::{co_the_doi_tep, huong_dan_cai, tim, NO_LUC};
use agent_lon::{doc_lenh, BanGhi, BaoPhien, CauHinh, ChuongTrinh, KetThuc, Khoi, KieuKhoi, LenhCuc, LoiAgent, MucQuyen, NhanBao, NoiChay, Phien, SuKien};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Returned to `AG.lich_su` when the input box is not changed (arrow keys behave as usual).
/// Trả về cho `AG.lich_su` khi không đổi ô nhập (phím mũi tên đi như thường).
const KHONG_DOI: &str = "\u{1}";

// Phase (as in `AG.pha`).
// Pha (như `AG.pha`).
const TAT: i32 = 0;
const CHUA_MO: i32 = 1;
const SAN_SANG: i32 = 3;
const DANG_CHAY: i32 = 4;
const LOI: i32 = 5;

/// Command-line flags related to the big agent.
/// Cờ dòng lệnh liên quan tới agent lớn.
pub struct KhoiTao {
    pub tu_dong: bool,
    pub ep_noi: Option<String>,
    pub chuong_trinh: Option<PathBuf>,
    pub muc: Option<String>,
}

/// Attachments kept at once.
/// Số mục đính kèm giữ cùng lúc.
const TOI_DA_DINH_KEM: usize = 100;

/// Where a session for a viewed folder runs.
/// Nơi chạy phiên cho một thư mục đang xem.
#[derive(Clone, Default, PartialEq)]
struct Dich {
    thu_muc: PathBuf,
    /// Project root, when the folder belongs to a project with a brain.
    /// Gốc dự án, khi thư mục thuộc một dự án có bộ não.
    goc: Option<PathBuf>,
    nao: Option<PathBuf>,
    /// The user's answer to "Trust this folder?"; `None`: not asked yet.
    /// Câu trả lời "Tin thư mục này?"; `None`: chưa hỏi.
    tin: Option<bool>,
}

impl Dich {
    fn cua(xem: &Path) -> Dich {
        let Some((goc, nao)) = tim_du_an(xem, &loi::he_thong::thu_muc_nha()) else {
            return Dich { thu_muc: xem.to_path_buf(), ..Dich::default() };
        };
        let tin = crate::cai_dat::tin_nao(&goc);
        // Not used: the session runs in the viewed folder like any other.
        // Không dùng: phiên chạy ở thư mục đang xem như mọi thư mục khác.
        let thu_muc = if tin == Some(false) { xem.to_path_buf() } else { goc.clone() };
        Dich { thu_muc, goc: Some(goc), nao: Some(nao), tin }
    }

    fn cho_tin(&self) -> bool {
        self.nao.is_some() && self.tin.is_none()
    }
}

/// A conversation put aside while the session works in another folder.
/// Cuộc trò chuyện được cất khi phiên làm ở thư mục khác.
struct Cuoc {
    chon: i32,
    ma_phien: Option<String>,
    so_luot: u32,
    ban_ghi: BanGhi,
    tep_them: Vec<PathBuf>,
    cau_cuoi: Option<String>,
}

#[derive(Default)]
struct SoDo {
    giay_luot: Vec<f64>,
    so_lan_mo: u32,
    ram_dinh: u64,
}

struct TT {
    da_do: bool,
    co_claude: Option<ChuongTrinh>,
    co_agy: Option<ChuongTrinh>,
    chuong_trinh_ep: Option<PathBuf>,
    tu_dong: bool,
    /// 0 Claude Code, 1 Antigravity, 2 Off (as in the segmented control in Settings).
    /// 0 Claude Code, 1 Antigravity, 2 Tắt (như phân đoạn trong Cài đặt).
    chon: i32,
    quyen: MucQuyen,
    /// Preset from the `--agent-muc` test argument: 0 CLI default, 1 fast, 2 thorough (used only
    /// while no model is chosen for the CLI).
    /// Mức đặt sẵn từ tham số thử `--agent-muc`: 0 mặc định của CLI, 1 nhanh, 2 kỹ (chỉ dùng khi
    /// chưa chọn mô hình cho CLI).
    muc: i32,
    /// Model typed with `/model` (overrides `muc`).
    /// Mô hình gõ bằng `/model` (đè `muc`).
    mo_hinh_ep: Option<String>,
    /// Model chosen on the CLI's card in Settings (0 Claude Code, 1 Antigravity); empty: the CLI's default.
    /// Mô hình chọn trên thẻ của CLI trong Cài đặt (0 Claude Code, 1 Antigravity); rỗng: mặc định của CLI.
    mo_hinh_rieng: [String; 2],
    /// Reasoning effort chosen on the CLI's card: 0 the CLI's default, 1.. index + 1 into `NO_LUC`.
    /// Mức suy luận chọn trên thẻ của CLI: 0 mặc định của CLI, 1.. là vị trí + 1 trong `NO_LUC`.
    no_luc: [i32; 2],
    /// The user turned the agent off on purpose (no setup strip then).
    /// Người dùng chủ động tắt agent (khi đó không hiện dải thiết lập).
    tu_tat: bool,
    /// Model the CLI reports at startup (shown when using the default).
    /// Mô hình CLI báo khi khởi động (để hiện khi dùng mặc định).
    mo_hinh_that: String,
    phien: Option<Phien>,
    /// Incremented each time a process opens / closes: messages from an old process are dropped.
    /// Tăng mỗi khi mở / đóng tiến trình: tin của tiến trình cũ bị bỏ.
    the_he: u64,
    /// Conversation id for resuming (`--resume` / `--conversation`).
    /// Mã cuộc trò chuyện để nối tiếp (`--resume` / `--conversation`).
    ma_phien: Option<String>,
    /// Working folder and brain of the session (or of the session about to open).
    /// Thư mục làm việc và bộ não của phiên (hoặc của phiên sắp mở).
    phien_o: Option<Dich>,
    /// The same for the folder being viewed.
    /// Cũng vậy, cho thư mục đang xem.
    xem_o: Option<Dich>,
    /// Viewed folder the model was last told about.
    /// Thư mục đang xem đã báo cho mô hình lần gần nhất.
    xem_da_bao: Option<PathBuf>,
    /// agy may write to the brain in the next turn; the confirmation is showing.
    /// agy được ghi vào bộ não ở lượt tới; đang hiện phần xác nhận.
    cho_ghi_nao: bool,
    hoi_ghi_nao: bool,
    /// Full access was confirmed with the note that agy's commands can reach the brain.
    /// Toàn quyền đã được xác nhận kèm lời báo lệnh của agy có thể chạm vào bộ não.
    toan_quyen_nao: bool,
    /// Attached, not sent yet / sent and outside the working folder.
    /// Đã đính kèm, chưa gửi / đã gửi và nằm ngoài thư mục làm việc.
    dinh_kem: Vec<PathBuf>,
    tep_them: Vec<PathBuf>,
    /// Past conversations of `ht_goc`; `ht_the_he` drops late background results.
    /// Hội thoại cũ của `ht_goc`; `ht_the_he` để bỏ kết quả nền về muộn.
    hoi_thoai: Vec<HoiThoai>,
    ht_goc: Option<PathBuf>,
    ht_the_he: u64,
    /// Conversation ids this window ran itself.
    /// Mã các cuộc trò chuyện chính cửa sổ này đã chạy.
    ma_cua_toi: Vec<String>,
    cat: Vec<(PathBuf, Cuoc)>,
    /// Folder the active pane is viewing (a real folder; `None` is a virtual location).
    /// Thư mục ngăn đang hoạt động đang xem (thư mục thật; `None` là vị trí ảo).
    dang_xem: Option<PathBuf>,
    /// Number of turns sent in the current conversation.
    /// Số lượt đã gửi trong cuộc trò chuyện hiện tại.
    so_luot: u32,
    /// agy: the next message carries a permission-level note (agy has no system-prompt flag).
    /// agy: câu gửi kế tiếp kèm ghi chú mức quyền (agy không có cờ lời nhắc hệ thống).
    can_ghi_chu: bool,
    /// Model / level changed during a turn: reopen the process when the turn ends.
    /// Đổi mô hình / mức trong lúc chạy lượt: mở lại tiến trình khi lượt xong.
    mo_lai_sau_luot: bool,
    pha: i32,
    bat_dau: Option<Instant>,
    ban_ghi: BanGhi,
    lich_su: Vec<String>,
    vi_tri_ls: Option<usize>,
    nhap_do: String,
    co_doi_tep: bool,
    cau_cuoi: Option<String>,
    loi_ra: String,
    hoi_toan_quyen: bool,
    so_do: SoDo,
}

impl Default for TT {
    fn default() -> Self {
        TT {
            da_do: false,
            co_claude: None,
            co_agy: None,
            chuong_trinh_ep: None,
            tu_dong: false,
            chon: 2,
            quyen: MucQuyen::ChiDoc,
            muc: 0,
            mo_hinh_ep: None,
            mo_hinh_rieng: Default::default(),
            no_luc: [0; 2],
            tu_tat: false,
            mo_hinh_that: String::new(),
            phien: None,
            the_he: 0,
            ma_phien: None,
            phien_o: None,
            xem_o: None,
            xem_da_bao: None,
            cho_ghi_nao: false,
            hoi_ghi_nao: false,
            toan_quyen_nao: false,
            dinh_kem: Vec::new(),
            tep_them: Vec::new(),
            hoi_thoai: Vec::new(),
            ht_goc: None,
            ht_the_he: 0,
            ma_cua_toi: Vec::new(),
            cat: Vec::new(),
            dang_xem: None,
            so_luot: 0,
            can_ghi_chu: false,
            mo_lai_sau_luot: false,
            pha: TAT,
            bat_dau: None,
            ban_ghi: BanGhi::moi(),
            lich_su: Vec::new(),
            vi_tri_ls: None,
            nhap_do: String::new(),
            co_doi_tep: false,
            cau_cuoi: None,
            loi_ra: String::new(),
            hoi_toan_quyen: false,
            so_do: SoDo::default(),
        }
    }
}

thread_local! {
    static TT_: RefCell<TT> = RefCell::new(TT::default());
    static UI: RefCell<Option<slint::Weak<CuaSo>>> = const { RefCell::new(None) };
    static KHOI: Rc<VecModel<KhoiGD>> = Rc::new(VecModel::default());
    static HEN_VE: Timer = Timer::default();
    static HEN_GIO: Timer = Timer::default();
    static HEN_THU_MUC: Timer = Timer::default();
}

fn voi<R>(f: impl FnOnce(&mut TT) -> R) -> R {
    TT_.with(|t| f(&mut t.borrow_mut()))
}

fn ui() -> Option<CuaSo> {
    UI.with(|u| u.borrow().as_ref().and_then(|w| w.upgrade()))
}

impl TT {
    fn noi(&self) -> Option<NoiChay> {
        match self.chon {
            0 => Some(NoiChay::ClaudeCode),
            1 => Some(NoiChay::Antigravity),
            _ => None,
        }
    }

    fn chuong_trinh(&self, noi: NoiChay) -> Option<ChuongTrinh> {
        match (&self.chuong_trinh_ep, noi) {
            (Some(p), _) => Some(ChuongTrinh::don(p.clone())),
            (None, NoiChay::ClaudeCode) => self.co_claude.clone(),
            (None, NoiChay::Antigravity) => self.co_agy.clone(),
        }
    }

    fn mo_hinh(&self, noi: NoiChay) -> Option<String> {
        let rieng = Some(self.mo_hinh_rieng[so_cli(noi)].clone()).filter(|m| !m.is_empty());
        self.mo_hinh_ep.clone().or(rieng).or_else(|| noi.mo_hinh_muc(self.muc).map(str::to_string))
    }

    /// Setup strip of the pane (see `AG.can_cai`).
    /// Dải thiết lập của khung (xem `AG.can_cai`).
    fn can_cai(&self) -> i32 {
        if !self.da_do || self.chuong_trinh_ep.is_some() {
            return 0;
        }
        match self.noi() {
            Some(noi) if self.chuong_trinh(noi).is_none() => so_cli(noi) as i32 + 1,
            None if !self.tu_tat && !self.tu_dong && self.co_claude.is_none() && self.co_agy.is_none() => 3,
            _ => 0,
        }
    }

    fn co_cuoc(&self) -> bool {
        self.so_luot > 0 || self.ma_phien.is_some()
    }

    fn cau_hinh(&self, noi: NoiChay, ct: ChuongTrinh, thu_muc: &Path) -> CauHinh {
        let mut ch = CauHinh::moi(noi, ct, thu_muc.to_path_buf());
        ch.quyen = self.quyen;
        ch.mo_hinh = self.mo_hinh(noi);
        // The level the card shows, lowered to one the model accepts when the CLI listed them.
        // Mức thẻ đang hiện, hạ xuống mức mô hình nhận khi CLI có liệt kê các mức.
        let i = so_cli(noi);
        ch.no_luc = crate::cai_cli::no_luc_gui(i, ch.mo_hinh.as_deref().unwrap_or_default(), self.no_luc[i]);
        ch.tiep_tuc = self.ma_phien.clone();
        if let Some(d) = &self.phien_o {
            ch.nao = d.nao.clone();
            ch.kem_nao = d.tin == Some(true);
        }
        ch.cho_ghi_nao = self.cho_ghi_nao;
        ch.tep_them = self.tep_them.clone();
        ch
    }

    fn thu_muc_phien(&self) -> Option<PathBuf> {
        self.phien_o.as_ref().map(|d| d.thu_muc.clone())
    }

    /// Brain of the session (used or not).
    /// Bộ não của phiên (có dùng hay không).
    fn nao(&self) -> Option<&PathBuf> {
        self.phien_o.as_ref()?.nao.as_ref()
    }

    /// The session cannot open before the user answers "Trust this folder?".
    /// Phiên chưa mở được khi người dùng chưa trả lời "Tin thư mục này?".
    fn cho_tin(&self) -> bool {
        self.noi().is_some() && !self.co_cuoc() && self.phien_o.as_ref().is_some_and(Dich::cho_tin)
    }

    /// Updates the viewed folder; with no conversation yet the session follows it.
    /// Cập nhật thư mục đang xem; chưa có cuộc trò chuyện thì phiên theo luôn.
    fn dat_xem(&mut self, xem: Option<PathBuf>) {
        self.xem_o = xem.as_deref().map(Dich::cua);
        self.dang_xem = xem;
        if !self.co_cuoc() && self.pha != DANG_CHAY {
            self.theo_xem();
        }
    }

    fn theo_xem(&mut self) {
        if self.xem_o.is_some() && self.phien_o != self.xem_o {
            dong_phien(self);
            self.phien_o = self.xem_o.clone();
            self.cho_ghi_nao = false;
            self.hoi_ghi_nao = false;
            self.pha = self.pha_nghi();
            self.giu_muc();
        }
    }

    /// agy at Full access next to a brain needs its own confirmation: otherwise drop one level.
    /// agy ở mức Toàn quyền cạnh một bộ não cần xác nhận riêng: chưa có thì hạ một mức.
    fn giu_muc(&mut self) {
        let can = self.quyen == MucQuyen::ToanQuyen && self.noi() == Some(NoiChay::Antigravity) && self.nao().is_some();
        if can && !self.toan_quyen_nao {
            dong_phien(self);
            self.quyen = MucQuyen::SuaTep;
            self.ban_ghi.thong_bao(
                &loi::trf!("Permission level: {}", "Mức quyền: {}", self.quyen.ten()),
                tr(
                    "This project has a brain. Antigravity's commands at Full access could write to it, so the level was lowered. Turn Full access on again to confirm.",
                    "Dự án này có bộ não. Lệnh của Antigravity ở mức Toàn quyền có thể ghi vào đó, nên mức đã được hạ. Bật lại Toàn quyền để xác nhận.",
                ),
            );
        }
    }

    fn pha_nghi(&self) -> i32 {
        if self.noi().is_none() {
            TAT
        } else if self.phien.is_some() {
            SAN_SANG
        } else {
            CHUA_MO
        }
    }
}

/// The user answered the permission prompt in block `i` (0 deny, 1 allow, 2 whole session):
/// send the answer to the CLI as when pressing the answer key in a terminal.
/// Người dùng bấm trả lời câu hỏi xin phép ở khối `i` (0 từ chối, 1 cho phép, 2 cả phiên):
/// gửi câu trả lời cho CLI như khi bấm phím trả lời trong terminal.
fn tra_loi_quyen(t: &mut TT, i: usize, chon: i32) {
    let Some(dong) = t.ban_ghi.tra_loi_quyen(i, chon > 0, chon == 2) else { return };
    let gui = t.phien.as_ref().map(|p| p.gui_dong(&dong));
    if !matches!(gui, Some(Ok(()))) {
        t.ban_ghi.thong_bao(tr("Couldn't send the answer", "Không gửi được câu trả lời"), tr("The CLI session has closed; send the prompt again to open a new session.", "Phiên CLI đã đóng; gửi lại câu lệnh để mở phiên mới."));
    }
}

/// Closes the process (kills the whole tree), drops every message still in flight. Keeps the
/// conversation id.
/// Đóng tiến trình (giết cả cây), bỏ mọi tin còn trên đường về. Giữ mã cuộc trò chuyện.
fn dong_phien(t: &mut TT) {
    t.the_he += 1;
    t.phien = None;
}

/// Drops the conversation (CLI change, `/moi`, `/cd`).
/// Bỏ cuộc trò chuyện (đổi CLI, `/moi`, `/cd`).
fn bo_cuoc(t: &mut TT) {
    dong_phien(t);
    t.ma_phien = None;
    t.so_luot = 0;
    t.xem_da_bao = None;
    t.cho_ghi_nao = false;
    t.hoi_ghi_nao = false;
    t.tep_them.clear();
    t.mo_hinh_that.clear();
    t.mo_lai_sau_luot = false;
}

/// The one-turn permission to write to the brain is over.
/// Hết lượt được ghi vào bộ não.
fn het_ghi_nao(t: &mut TT) {
    if std::mem::take(&mut t.cho_ghi_nao) {
        dong_phien(t);
    }
}

/// Opens the CLI process in `thu_muc`. On error, writes an error / install-guide block to the log.
/// Mở tiến trình CLI trong `thu_muc`. Lỗi thì ghi khối lỗi / hướng dẫn cài vào bản ghi.
fn mo_phien(t: &mut TT, thu_muc: &Path, hien_lenh: bool) -> bool {
    let Some(noi) = t.noi() else {
        t.ban_ghi.thong_bao(tr("Agent is off", "Agent đang tắt"), tr("Type `/claude` or `/anti` to turn it on, or choose in Settings › Agent.", "Gõ `/claude` hoặc `/anti` để bật, hoặc chọn trong Cài đặt › Agent."));
        t.pha = TAT;
        return false;
    };
    let Some(ct) = t.chuong_trinh(noi) else {
        t.ban_ghi.thong_bao(&loi::trf!("{} isn't installed", "Chưa có {}", noi.ten()), &huong_dan_cai(noi));
        t.pha = LOI;
        return false;
    };
    // Antigravity loads the brain by itself when it runs where the brain is.
    // Antigravity tự nạp bộ não khi chạy ở đúng thư mục chứa nó.
    if noi == NoiChay::Antigravity && t.phien_o.as_ref().is_some_and(|d| d.tin != Some(true)) && nao_trong(thu_muc).is_some() && thu_muc != loi::he_thong::thu_muc_nha() {
        if hien_lenh {
            t.ban_ghi.thong_bao(
                tr("Antigravity can't run here without the brain", "Antigravity không chạy được ở đây mà bỏ bộ não"),
                tr("It always loads the brain of the folder it runs in. Choose to use the brain (the brain line above), or switch to Claude Code.", "Nó luôn tự nạp bộ não của thư mục nó chạy. Hãy chọn dùng bộ não (dòng bộ não phía trên), hoặc chuyển sang Claude Code."),
            );
        }
        return false;
    }
    let ch = t.cau_hinh(noi, ct, thu_muc);
    t.the_he += 1;
    let the_he = t.the_he;
    let bao: NhanBao = Arc::new(move |b| {
        let _ = slint::invoke_from_event_loop(move || nhan(the_he, b));
    });
    match Phien::mo(&ch, bao) {
        Ok(p) => {
            if hien_lenh {
                let tieu_de = if ch.tiep_tuc.is_some() { tr("Session reopened (continued)", "Mở lại phiên (nối tiếp)") } else { tr("New session", "Phiên mới") };
                t.ban_ghi.thong_bao(tieu_de, &format!("```\n{}\n```", ch.dong_lenh_hien()));
                if let Some(nhac) = ch.nhac_cap_nhat() {
                    t.ban_ghi.thong_bao(tr("Claude Code should be updated", "Nên cập nhật Claude Code"), &nhac);
                }
            }
            t.phien = Some(p);
            t.can_ghi_chu = noi == NoiChay::Antigravity;
            t.loi_ra.clear();
            t.so_do.so_lan_mo += 1;
            if t.pha != DANG_CHAY {
                t.pha = SAN_SANG;
            }
            true
        }
        Err(LoiAgent::KhongThay(_)) => {
            t.ban_ghi.thong_bao(&loi::trf!("Couldn't run {}", "Không chạy được {}", noi.ten()), &huong_dan_cai(noi));
            t.pha = LOI;
            false
        }
        Err(e) => {
            t.ban_ghi.loi(&loi::trf!("Couldn't open {}", "Không mở được {}", noi.ten()), &e.to_string());
            t.pha = LOI;
            false
        }
    }
}

/// Folder of the active pane (real folders only).
/// Thư mục ngăn đang hoạt động (chỉ thư mục thật).
fn thu_muc_dang_xem() -> Option<PathBuf> {
    let bo = bo_hien_tai()?;
    let p = bo.trang_thai.borrow().ngan_hd().duong_dan().to_path_buf();
    p.is_dir().then_some(p)
}

/// Path for display: the home folder becomes "~".
/// Đường dẫn để hiện: thư mục nhà thành "~".
fn hien_duong(p: &Path) -> String {
    let s = p.to_string_lossy().into_owned();
    let nha = loi::he_thong::thu_muc_nha().to_string_lossy().into_owned();
    match s.get(..nha.len()).zip(s.get(nha.len()..)) {
        Some((dau, sau)) if !nha.is_empty() && dau.eq_ignore_ascii_case(&nha) && (sau.is_empty() || sau.starts_with('\\')) => format!("~{sau}"),
        _ => s,
    }
}

/// Shortened path for the pane header: the last two levels.
/// Đường dẫn rút gọn cho đầu khung: hai cấp cuối.
fn hien_ngan(p: &Path) -> String {
    let day_du = hien_duong(p);
    let phan: Vec<&str> = day_du.split('\\').filter(|s| !s.is_empty()).collect();
    if phan.len() <= 3 {
        day_du
    } else {
        format!("…\\{}\\{}", phan[phan.len() - 2], phan[phan.len() - 1])
    }
}

fn gio_bay_gio() -> String {
    let giay = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    loi::he_thong::gio_dia_phuong(giay).map(|(_, _, _, gio, phut)| format!("{gio:02}:{phut:02}")).unwrap_or_default()
}

/// List of items in the folder (for agy at levels without shell commands: agy has no folder-listing
/// tool that works when commands are forbidden).
/// Danh sách mục của thư mục (cho agy ở mức không có lệnh shell: agy không có công cụ liệt kê
/// thư mục nào chạy được khi cấm lệnh).
fn liet_ke(thu_muc: &Path) -> String {
    let Ok(doc) = std::fs::read_dir(thu_muc) else { return String::new() };
    let mut ds: Vec<String> = doc
        .flatten()
        .map(|m| {
            let ten = m.file_name().to_string_lossy().into_owned();
            if m.file_type().is_ok_and(|k| k.is_dir()) {
                format!("{ten}\\")
            } else {
                ten
            }
        })
        .collect();
    ds.sort_by_key(|s| s.to_lowercase());
    let tong = ds.len();
    ds.truncate(200);
    let mut s = ds.join("\n");
    if tong > 200 {
        s.push_str(&format!("\n… (còn {} mục)", tong - 200));
    }
    s
}

// ---------------------------------------------------------------- drawing
// ---------------------------------------------------------------- vẽ

fn doan_cua(md: &str) -> Vec<DoanGD> {
    tach_doan(md)
        .into_iter()
        .map(|d| {
            if d.ma {
                DoanGD { ma: true, chu: Default::default(), tho: d.chu.trim_end_matches('\n').into(), ngon_ngu: d.ngon_ngu.into() }
            } else {
                // `tach_doan` has already fixed the text segment for StyledText (md_an_toan); if broken, show plain text.
                // `tach_doan` đã sửa đoạn chữ cho StyledText (md_an_toan); hỏng thì hiện chữ thường.
                let chu = slint::StyledText::from_markdown(&d.chu)
                    .unwrap_or_else(|_| slint::StyledText::from_plain_text(chu_thuong(&d.chu).replace(r"\<", "<").trim()));
                DoanGD { ma: false, chu, tho: SharedString::new(), ngon_ngu: SharedString::new() }
            }
        })
        .collect()
}

fn sang_gd(k: &Khoi) -> KhoiGD {
    let (ket_qua, con_an) = match k.kieu {
        KieuKhoi::CongCu => k.ket_qua_hien(),
        KieuKhoi::Loi | KieuKhoi::TuChoi | KieuKhoi::XinPhep => (k.noi_dung.clone(), 0),
        _ => (String::new(), 0),
    };
    let doan = match k.kieu {
        KieuKhoi::TraLoi | KieuKhoi::ThongBao => doan_cua(&k.noi_dung),
        _ => Vec::new(),
    };
    let muc = k.muc_can();
    KhoiGD {
        kieu: k.kieu as i32,
        tieu_de: k.tieu_de.as_str().into(),
        tom_tat: k.tom_tat.as_str().into(),
        doan: ModelRc::new(VecModel::from(doan)),
        ket_qua: ket_qua.into(),
        con_an: con_an as i32,
        loi: k.loi,
        dang_chay: k.dang_chay,
        mo_rong: k.mo_rong,
        cat_bot: k.cat_bot,
        muc_can: muc.so(),
        ten_muc_can: muc.ten().into(),
        tra_loi: k.tra_loi.as_str().into(),
        // agy's own write tool refused on a brain file.
        // Công cụ ghi của agy bị từ chối ở một tệp của bộ não.
        nao: k.kieu == KieuKhoi::TuChoi
            && k.ten_goc == "write_file"
            && k.tom_tat.split(['\\', '/']).any(|p| agent_lon::du_an::TEN_NAO.iter().any(|t| t.eq_ignore_ascii_case(p))),
    }
}

/// Schedules a redraw of the log (batches text fragments arriving within 40 ms).
/// Hẹn vẽ lại bản ghi (gộp các mẩu chữ đến dồn trong 40 ms).
fn hen_ve() {
    HEN_VE.with(|h| {
        if !h.running() {
            h.start(TimerMode::SingleShot, Duration::from_millis(40), ve);
        }
    });
}

/// Pushes the changed part of the log to the UI model.
/// Đẩy phần bản ghi đã đổi sang mô hình của giao diện.
fn ve() {
    enum Doi {
        CaDay(Vec<KhoiGD>),
        Hang(Vec<(usize, KhoiGD)>),
    }
    let doi = voi(|t| {
        let td = t.ban_ghi.lay_thay_doi();
        if td.cau_truc {
            Doi::CaDay(t.ban_ghi.khoi.iter().map(sang_gd).collect())
        } else {
            Doi::Hang(td.chi_so.iter().filter_map(|&i| t.ban_ghi.khoi.get(i).map(|k| (i, sang_gd(k)))).collect())
        }
    });
    let co_doi = KHOI.with(|m| match doi {
        Doi::CaDay(v) => {
            m.set_vec(v);
            true
        }
        Doi::Hang(ds) => {
            let co = !ds.is_empty();
            let mut lech = false;
            for (i, k) in ds {
                let n = m.row_count();
                if i < n {
                    m.set_row_data(i, k);
                } else if i == n {
                    m.push(k);
                } else {
                    lech = true;
                }
            }
            if lech {
                let v: Vec<KhoiGD> = voi(|t| t.ban_ghi.khoi.iter().map(sang_gd).collect());
                m.set_vec(v);
            }
            co
        }
    });
    if co_doi {
        if let Some(ui) = ui() {
            let ag = ui.global::<AG>();
            ag.set_nhip(ag.get_nhip().wrapping_add(1));
        }
    }
    cap_nhat();
}

/// Pushes the state (pane header) to the UI.
/// Đẩy trạng thái (đầu khung) sang giao diện.
pub fn cap_nhat() {
    let Some(ui) = ui() else { return };
    let ag = ui.global::<AG>();
    let (pha, ten, trang_thai, quyen, mo_hinh, thu_muc, xem, chon, co_c, co_a, hoi, can_cai) = voi(|t| {
        let noi = t.noi();
        let ten = noi.map(|n| n.ten()).unwrap_or("");
        let giay = t.bat_dau.map(|b| b.elapsed().as_secs()).unwrap_or(0);
        let trang_thai = match t.pha {
            TAT => tr("off", "tắt").to_string(),
            CHUA_MO if t.co_cuoc() => tr("waiting for a prompt (continued)", "chờ lệnh (nối tiếp)").to_string(),
            CHUA_MO => tr("not running", "chưa chạy").to_string(),
            SAN_SANG => tr("ready", "sẵn sàng").to_string(),
            DANG_CHAY => loi::trf!("running… {giay} s", "đang chạy… {giay} giây"),
            _ => tr("error", "lỗi").to_string(),
        };
        let trang_thai = if t.da_do || t.pha != TAT { trang_thai } else { tr("looking for the CLI…", "đang tìm CLI…").to_string() };
        let mo_hinh = noi.and_then(|n| t.mo_hinh(n)).unwrap_or_else(|| t.mo_hinh_that.clone());
        let thu_muc = t.thu_muc_phien().or_else(|| t.dang_xem.clone());
        let xem = match (&t.xem_o, &t.phien_o) {
            (Some(x), Some(p)) if t.co_cuoc() && x.thu_muc != p.thu_muc => Some(x.thu_muc.clone()),
            _ => None,
        };
        let co_ep = t.chuong_trinh_ep.is_some();
        (t.pha, ten, trang_thai, t.quyen.so(), mo_hinh, thu_muc, xem, t.chon, co_ep || t.co_claude.is_some(), co_ep || t.co_agy.is_some(), t.hoi_toan_quyen, t.can_cai())
    });
    ag.set_can_cai(can_cai);
    ag.set_pha(pha);
    ag.set_ten(ten.into());
    ag.set_trang_thai(trang_thai.into());
    ag.set_quyen(quyen);
    ag.set_mo_hinh(mo_hinh.into());
    ag.set_thu_muc(thu_muc.as_deref().map(hien_ngan).unwrap_or_else(|| tr("(no real folder yet)", "(chưa có thư mục thật)").into()).into());
    ag.set_thu_muc_day_du(thu_muc.as_deref().map(hien_duong).unwrap_or_default().into());
    ag.set_thu_muc_xem(xem.as_deref().map(hien_ngan).unwrap_or_default().into());
    ag.set_chon(chon);
    ag.set_co_claude(co_c);
    ag.set_co_agy(co_a);
    ag.set_hoi_toan_quyen(hoi);
    let (nao, kieu, tin, ghi, nhac, so) = voi(|t| {
        let nao = t.nao().and_then(|n| n.file_name()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let kieu = match t.phien_o.as_ref().and_then(|d| d.tin) {
            Some(true) if t.cho_ghi_nao => 2,
            Some(true) => 1,
            Some(false) => 0,
            None => 3,
        };
        (nao, kieu, t.cho_tin(), t.hoi_ghi_nao, t.hoi_toan_quyen && t.chon == 1 && t.nao().is_some(), t.hoi_thoai.len())
    });
    ag.set_nao(nao.into());
    ag.set_kieu_nao(kieu);
    ag.set_hoi_tin(tin);
    ag.set_hoi_ghi_nao(ghi);
    ag.set_nhac_nao(nhac);
    ag.set_so_hoi_thoai(so as i32);
    tai_hoi_thoai(false);
    HEN_GIO.with(|h| {
        if pha == DANG_CHAY && !h.running() {
            h.start(TimerMode::Repeated, Duration::from_millis(500), cap_nhat);
        } else if pha != DANG_CHAY {
            h.stop();
        }
    });
}

// ---------------------------------------------------------------- CLI messages
// ---------------------------------------------------------------- tin của CLI

fn loi_de_hieu(loi: &str, loi_ra: &str) -> String {
    match phan_loai(&format!("{loi}\n{loi_ra}"), LoiAgent::Khac(String::new())) {
        LoiAgent::Khac(_) => tr("The CLI reported an error", "CLI báo lỗi").into(),
        l => l.to_string(),
    }
}

/// Receives one message from the process (on the UI thread).
/// Nhận một tin của tiến trình (ở luồng giao diện).
fn nhan(the_he: u64, b: BaoPhien) {
    let mut tai_lai = false;
    let mut xong = false;
    let con = voi(|t| {
        if the_he != t.the_he {
            return false;
        }
        match b {
            BaoPhien::SuKien(SuKien::Init { phien, mo_hinh, .. }) => {
                if let Some(p) = phien {
                    t.ma_cua_toi.push(p.clone());
                    t.ma_phien = Some(p);
                }
                if !mo_hinh.is_empty() {
                    t.mo_hinh_that = mo_hinh;
                }
            }
            BaoPhien::SuKien(SuKien::XongLuot(k)) => {
                if let Some(p) = &k.phien {
                    t.ma_phien = Some(p.clone());
                }
                let giay = t.bat_dau.map(|b| b.elapsed().as_secs_f64()).unwrap_or(0.0);
                let loi = (!k.thanh_cong).then(|| loi_de_hieu(&k.loi, &t.loi_ra));
                t.ban_ghi.xong_luot(&k, &gio_bay_gio(), giay, loi);
                t.so_do.giay_luot.push(giay);
                if let Some((ws, _)) = t.phien.as_ref().and_then(|p| p.bo_nho()) {
                    t.so_do.ram_dinh = t.so_do.ram_dinh.max(ws);
                }
                t.bat_dau = None;
                xong = true;
                het_ghi_nao(t);
                tai_lai = std::mem::take(&mut t.co_doi_tep);
                if std::mem::take(&mut t.mo_lai_sau_luot) {
                    dong_phien(t);
                }
                t.pha = t.pha_nghi();
            }
            BaoPhien::SuKien(SuKien::YeuCauLa { ma, loai }) => {
                // The CLI waits for an answer to every control request: reply "unsupported" so it carries on.
                // CLI chờ trả lời mọi yêu cầu điều khiển: báo không hỗ trợ để nó đi tiếp.
                if let Some(p) = &t.phien {
                    let _ = p.gui_dong(&agent_lon::su_kien::dong_bao_loi_yeu_cau(&ma, &loai));
                }
            }
            BaoPhien::SuKien(sk) => {
                if let SuKien::CongCu { ten_goc, .. } = &sk {
                    if co_the_doi_tep(ten_goc) {
                        t.co_doi_tep = true;
                    }
                }
                t.ban_ghi.ap(&sk);
            }
            BaoPhien::LoiRa(dong) => {
                t.loi_ra.push_str(&dong);
                t.loi_ra.push('\n');
                if t.loi_ra.len() > 8000 {
                    let mut cat = t.loi_ra.len() - 6000;
                    while !t.loi_ra.is_char_boundary(cat) {
                        cat += 1;
                    }
                    t.loi_ra.drain(..cat);
                }
            }
            BaoPhien::BoDong(n) => {
                t.ban_ghi.thong_bao(
                    tr("Skipped a line that was too large", "Bỏ qua một dòng quá lớn"),
                    &loi::trf!(
                        "The CLI sent a {:.1} MB line; the app skipped it to avoid freezing.",
                        "CLI gửi một dòng {:.1} MB; ứng dụng bỏ qua dòng đó để khỏi treo.",
                        n as f64 / 1_048_576.0
                    ),
                );
            }
            BaoPhien::Thoat { ma, loi_ra, da_dung } => {
                t.phien = None;
                t.cho_ghi_nao = false;
                if da_dung {
                    return true;
                }
                let dang_chay = t.pha == DANG_CHAY;
                let chi_tiet = if loi_ra.trim().is_empty() { t.loi_ra.clone() } else { loi_ra };
                let chi_tiet = chi_tiet.trim().to_string();
                if dang_chay || ma != Some(0) || !chi_tiet.is_empty() {
                    let mac_dinh = LoiAgent::DungGiuaChung(ma.map(|m| loi::trf!("exit code {m}", "mã thoát {m}")).unwrap_or_default());
                    let loai = phan_loai(&chi_tiet, mac_dinh);
                    t.ban_ghi.dung_het();
                    t.ban_ghi.loi(&loai.to_string(), &chi_tiet);
                    t.pha = LOI;
                    tai_lai = std::mem::take(&mut t.co_doi_tep);
                } else {
                    t.pha = t.pha_nghi();
                }
                t.bat_dau = None;
            }
        }
        true
    });
    if !con {
        return;
    }
    hen_ve();
    if xong {
        tai_hoi_thoai(true);
    }
    if tai_lai {
        if let Some(bo) = bo_hien_tai() {
            bo.tai_lai_cac_ngan();
        }
    }
}

// ---------------------------------------------------------------- brain, conversations, attachments
// ---------------------------------------------------------------- bộ não, hội thoại, đính kèm

/// Answer to "Trust this folder?", or a change of mind from the brain line.
/// Trả lời "Tin thư mục này?", hoặc đổi ý ở dòng bộ não.
fn tra_loi_tin(tin: bool) {
    voi(|t| {
        if dang_chay_thi_bao(t) {
            return;
        }
        let Some(goc) = t.phien_o.as_ref().and_then(|d| d.goc.clone()) else { return };
        if t.phien_o.as_ref().and_then(|d| d.tin) == Some(tin) {
            return;
        }
        crate::cai_dat::luu_tin_nao(&goc, tin);
        // The brain is part of the conversation from its start: begin a new one.
        // Bộ não là một phần của cuộc trò chuyện từ đầu: mở cuộc mới.
        if t.co_cuoc() {
            bo_cuoc(t);
            t.ban_ghi.xoa();
        }
        // Being away from the project: keep working on it, not on the viewed folder.
        // Đang xem nơi khác: vẫn làm với dự án này, không nhảy sang thư mục đang xem.
        let trong = t.dang_xem.clone().filter(|x| x.starts_with(&goc)).unwrap_or(goc);
        dong_phien(t);
        t.phien_o = Some(Dich::cua(&trong));
        t.xem_o = t.dang_xem.as_deref().map(Dich::cua);
        t.pha = t.pha_nghi();
        t.giu_muc();
    });
    hen_ve();
    cap_nhat();
}

/// Brain line menu: 0 don't use, 1 use read-only, 2 let Antigravity write in the next turn (asks first).
/// Bảng chọn ở dòng bộ não: 0 không dùng, 1 dùng chỉ đọc, 2 cho Antigravity ghi ở lượt tới (hỏi lại).
fn dat_nao(kieu: i32) {
    match kieu {
        2 => voi(|t| t.hoi_ghi_nao = t.chon == 1 && t.phien_o.as_ref().is_some_and(|d| d.tin == Some(true)) && !dang_chay_thi_bao(t)),
        1 if voi(|t| t.cho_ghi_nao) => voi(|t| {
            if !dang_chay_thi_bao(t) {
                het_ghi_nao(t);
                t.pha = t.pha_nghi();
            }
        }),
        k => return tra_loi_tin(k == 1),
    }
    hen_ve();
    cap_nhat();
}

fn xac_nhan_ghi_nao(dong_y: bool) {
    voi(|t| {
        t.hoi_ghi_nao = false;
        if dong_y && t.quyen == MucQuyen::ChiDoc {
            t.ban_ghi.thong_bao(
                tr("The session is read-only", "Phiên đang ở mức Chỉ đọc"),
                tr("Switch to Edit files first, then allow writing to the brain.", "Chuyển sang Cho sửa tệp trước, rồi cho ghi vào bộ não."),
            );
        } else if dong_y && t.pha != DANG_CHAY {
            dong_phien(t);
            t.cho_ghi_nao = true;
            t.pha = t.pha_nghi();
        }
    });
    hen_ve();
    cap_nhat();
}

/// Loads the conversation list of the session folder on a background thread (when the folder
/// changed, or always with `lai`).
/// Nạp danh sách hội thoại của thư mục phiên ở luồng nền (khi đổi thư mục, hoặc luôn nạp với `lai`).
fn tai_hoi_thoai(lai: bool) {
    let viec = voi(|t| {
        let goc = t.thu_muc_phien()?;
        let doi = t.ht_goc.as_ref() != Some(&goc);
        if !doi && !lai {
            return None;
        }
        if doi {
            t.hoi_thoai.clear();
        }
        t.ht_goc = Some(goc.clone());
        t.ht_the_he += 1;
        Some((goc, t.ht_the_he, doi))
    });
    let Some((goc, the_he, doi)) = viec else { return };
    if doi {
        ve_hoi_thoai();
    }
    std::thread::spawn(move || {
        let ds = hoi_thoai::liet_ke(&goc, &loi::he_thong::thu_muc_nha());
        let _ = slint::invoke_from_event_loop(move || {
            if voi(|t| t.ht_the_he == the_he && { t.hoi_thoai = ds; true }) {
                ve_hoi_thoai();
            }
        });
    });
}

fn ngay_gio(giay: i64) -> String {
    let nay = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let Some((nam, thang, ngay, gio, phut)) = loi::he_thong::gio_dia_phuong(giay) else { return String::new() };
    match loi::he_thong::gio_dia_phuong(nay) {
        Some((n, t, d, ..)) if (n, t, d) == (nam, thang, ngay) => format!("{gio:02}:{phut:02}"),
        Some((n, ..)) if n == nam => format!("{ngay:02}/{thang:02} {gio:02}:{phut:02}"),
        _ => format!("{ngay:02}/{thang:02}/{nam}"),
    }
}

fn ve_hoi_thoai() {
    let Some(ui) = ui() else { return };
    let ag = ui.global::<AG>();
    let ds: Vec<HoiThoaiGD> = voi(|t| {
        t.hoi_thoai
            .iter()
            .map(|h| HoiThoaiGD { ten: h.ten.as_str().into(), phu: format!("{} · {}", ngay_gio(h.luc), h.noi.ten()).into(), dang_mo: t.ma_phien.as_ref() == Some(&h.ma) })
            .collect()
    });
    ag.set_so_hoi_thoai(ds.len() as i32);
    ag.set_hoi_thoai(ModelRc::new(VecModel::from(ds)));
}

/// Opens past conversation `i` of the list: shows its last messages; the next prompt continues it.
/// Mở hội thoại cũ thứ `i` trong danh sách: hiện các lời cuối; câu gửi tiếp theo nối tiếp nó.
pub fn mo_hoi_thoai(i: i32) {
    voi(|t| {
        let (Some(h), Some(goc)) = (usize::try_from(i).ok().and_then(|i| t.hoi_thoai.get(i)).cloned(), t.ht_goc.clone()) else { return };
        if t.ma_phien.as_ref() == Some(&h.ma) || t.cho_tin() || dang_chay_thi_bao(t) {
            return;
        }
        bo_cuoc(t);
        t.ban_ghi.xoa();
        let chon = if h.noi == NoiChay::ClaudeCode { 0 } else { 1 };
        if t.chon != chon {
            t.chon = chon;
            t.mo_hinh_ep = None;
        }
        t.giu_muc();
        for l in hoi_thoai::doc_lai(&h, &goc, &loi::he_thong::thu_muc_nha()) {
            if l.nguoi {
                t.ban_ghi.nguoi(&l.chu);
            } else {
                t.ban_ghi.tra_loi_cu(&l.chu);
            }
        }
        if hoi_thoai::vua_dung(&h) && !t.ma_cua_toi.contains(&h.ma) {
            t.ban_ghi.thong_bao(
                tr("This conversation was active moments ago", "Hội thoại này vừa có hoạt động"),
                tr("It may still be open in another window. Continue it in one place only.", "Có thể nó đang mở ở cửa sổ khác. Chỉ nên làm tiếp ở một nơi."),
            );
        }
        t.ma_phien = Some(h.ma);
        t.pha = t.pha_nghi();
    });
    ve_hoi_thoai();
    hen_ve();
    cap_nhat();
}

/// Attaches files and folders to the next prompt (drop on the pane, "+ n selected"). Nothing is copied.
/// Đính kèm tệp, thư mục vào câu gửi tới (thả vào khung, "+ n mục đã chọn"). Không chép gì.
pub fn dinh_kem(ds: Vec<PathBuf>) {
    let bo = voi(|t| {
        for p in ds {
            if !t.dinh_kem.contains(&p) {
                t.dinh_kem.push(p);
            }
        }
        let bo = t.dinh_kem.len().saturating_sub(TOI_DA_DINH_KEM);
        t.dinh_kem.truncate(TOI_DA_DINH_KEM);
        bo
    });
    if bo > 0 {
        if let Some(b) = bo_hien_tai() {
            b.bao(&loi::trf!("Only {TOI_DA_DINH_KEM} items can be attached; {bo} left out. Attach their folder instead.", "Chỉ đính kèm được {TOI_DA_DINH_KEM} mục; bỏ lại {bo}. Hãy đính kèm cả thư mục."));
        }
    }
    ve_dinh_kem();
}

fn ve_dinh_kem() {
    let Some(ui) = ui() else { return };
    let ds: Vec<TepGD> = voi(|t| {
        t.dinh_kem.iter().map(|p| TepGD { ten: ten_muc(p).into(), duong_dan: hien_duong(p).into(), thu_muc: p.is_dir() }).collect()
    });
    ui.global::<AG>().set_dinh_kem(ModelRc::new(VecModel::from(ds)));
}

fn ten_muc(p: &Path) -> String {
    p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())
}

// ---------------------------------------------------------------- sending, local commands
// ---------------------------------------------------------------- gửi, lệnh tại chỗ

/// Message typed in the input box (Enter / send button).
/// Câu gõ ở ô nhập (Enter / nút gửi).
pub fn gui_cau(cau: &str) {
    let cau = cau.trim().to_string();
    if cau.is_empty() {
        return;
    }
    if doc_lenh(&cau).is_none() {
        let dang_xem = thu_muc_dang_xem();
        // Not answered yet, or a turn is running: the prompt waits in the box.
        // Chưa trả lời, hoặc đang chạy lượt: câu lệnh chờ trong ô nhập.
        let cho = voi(|t| {
            t.dat_xem(dang_xem);
            t.cho_tin() || (t.noi().is_some() && t.pha == DANG_CHAY && !t.dinh_kem.is_empty())
        });
        if cho {
            if let Some(ui) = ui() {
                ui.global::<AG>().set_nhap(cau.into());
            }
            if let (true, Some(b)) = (ban(), bo_hien_tai()) {
                b.bao(tr("The previous turn hasn't finished", "Lượt trước chưa xong"));
            }
            cap_nhat();
            return;
        }
    }
    voi(|t| {
        if t.lich_su.last() != Some(&cau) {
            t.lich_su.push(cau.clone());
            if t.lich_su.len() > 200 {
                t.lich_su.remove(0);
            }
        }
        t.vi_tri_ls = None;
        t.nhap_do.clear();
    });
    if let Some(ui) = ui() {
        ui.global::<AG>().set_nhap(SharedString::new());
    }
    match doc_lenh(&cau) {
        Some(l) => lenh_cuc(l, &cau),
        None => gui_cli(cau),
    }
    hen_ve();
    cap_nhat();
}

fn gui_cli(cau: String) {
    voi(|t| {
        if t.pha == DANG_CHAY {
            t.ban_ghi.thong_bao(tr("The previous turn hasn't finished", "Lượt trước chưa xong"), tr("Wait for the turn to finish, or press Stop (Esc) and send again.", "Chờ lượt xong, hoặc bấm Dừng (Esc) rồi gửi lại."));
            return;
        }
        let kem = t.dinh_kem.clone();
        let hien = match kem.len() {
            0 => cau.clone(),
            _ => format!("{cau}\n[{}]", kem.iter().map(|p| ten_muc(p)).collect::<Vec<_>>().join(", ")),
        };
        t.ban_ghi.nguoi(&hien);
        if t.noi().is_none() {
            t.ban_ghi.thong_bao(tr("Agent is off", "Agent đang tắt"), tr("Type `/claude` or `/anti` to turn it on, or choose in Settings › Agent.", "Gõ `/claude` hoặc `/anti` để bật, hoặc chọn trong Cài đặt › Agent."));
            return;
        }
        let Some(thu_muc) = t.thu_muc_phien() else {
            t.ban_ghi.thong_bao(tr("No working folder yet", "Chưa có thư mục làm việc"), tr("Open a real folder (not Home or This PC), then send again.", "Mở một thư mục thật (không phải Trang chủ hay Máy này) rồi gửi lại."));
            return;
        };
        if t.phien.as_ref().is_some_and(|p| !p.con_song()) {
            t.phien = None;
        }
        // Files outside the working folder: Claude Code gets to read exactly these, set when it opens.
        // Tệp ngoài thư mục làm việc: Claude Code được đọc đúng các tệp này, đặt lúc mở.
        let moi: Vec<PathBuf> = kem.iter().filter(|p| !p.starts_with(&thu_muc) && !t.tep_them.contains(p)).cloned().collect();
        if !moi.is_empty() {
            t.tep_them.extend(moi);
            if t.noi() == Some(NoiChay::ClaudeCode) {
                dong_phien(t);
            }
        }
        let hien_lenh = !t.co_cuoc();
        if t.phien.is_none() && !mo_phien(t, &thu_muc, hien_lenh) {
            return;
        }
        let mut noi_dung = String::new();
        if std::mem::take(&mut t.can_ghi_chu) {
            noi_dung.push_str(t.quyen.ghi_chu(NoiChay::Antigravity));
            noi_dung.push_str("\n\n");
            // agy reads the rules itself at the project root; the index and the write state come from here.
            // agy tự đọc quy tắc ở gốc dự án; mục lục và trạng thái ghi thì đưa từ đây.
            if let Some(d) = t.phien_o.as_ref().filter(|d| d.tin == Some(true)) {
                if let Some(n) = &d.nao {
                    noi_dung.push_str(&ngu_canh(n, false, t.cho_ghi_nao));
                    noi_dung.push_str("\n\n");
                }
            }
        }
        // Viewing a subfolder of the project: "here" means that folder.
        // Đang xem thư mục con của dự án: "ở đây" là thư mục đó.
        let xem = t.dang_xem.clone().filter(|x| x.starts_with(&thu_muc)).unwrap_or_else(|| thu_muc.clone());
        let doi_thu_muc = t.xem_da_bao.as_ref().unwrap_or(&thu_muc) != &xem;
        if doi_thu_muc {
            noi_dung.push_str(&format!("Người dùng đang mở thư mục: {}\n\n", xem.display()));
        }
        t.xem_da_bao = Some(xem.clone());
        if !kem.is_empty() {
            let ds: Vec<String> = kem.iter().map(|p| format!("{}{}", p.display(), if p.is_dir() { " (thư mục)" } else { "" })).collect();
            noi_dung.push_str(&format!("Người dùng đính kèm (làm trên tệp gốc, không tự tạo bản sao):\n{}\n\n", ds.join("\n")));
        }
        // agy cannot list folders when commands are forbidden: send the listing along on the first turn.
        // agy không liệt kê được thư mục khi cấm lệnh: gửi kèm danh sách ở lượt đầu.
        if t.noi() == Some(NoiChay::Antigravity) && t.quyen != MucQuyen::ToanQuyen && (t.so_luot == 0 || doi_thu_muc) {
            let ds = liet_ke(&xem);
            if !ds.is_empty() {
                noi_dung.push_str(&format!("Các mục trong thư mục đang mở (trình quản lý tệp liệt kê sẵn):\n{ds}\n\n"));
            }
        }
        if !noi_dung.is_empty() {
            noi_dung.push_str(DAU_YEU_CAU);
        }
        noi_dung.push_str(&cau);
        let gui = t.phien.as_ref().map(|p| p.gui(&noi_dung)).unwrap_or(Err(LoiAgent::DungGiuaChung(String::new())));
        match gui {
            Ok(()) => {
                t.pha = DANG_CHAY;
                t.bat_dau = Some(Instant::now());
                t.so_luot += 1;
                t.co_doi_tep = false;
                t.cau_cuoi = Some(cau);
                t.dinh_kem.clear();
            }
            Err(e) => {
                t.ban_ghi.loi(tr("Couldn't send to the CLI", "Không gửi được cho CLI"), &e.to_string());
                dong_phien(t);
                t.pha = LOI;
            }
        }
    });
    ve_dinh_kem();
}

fn dang_chay_thi_bao(t: &mut TT) -> bool {
    if t.pha == DANG_CHAY {
        t.ban_ghi.thong_bao(tr("A turn is running", "Đang chạy lượt"), tr("Stop the turn (Esc or `/dung`), then try again.", "Dừng lượt (Esc hoặc `/dung`) rồi làm lại."));
        return true;
    }
    false
}

fn lenh_cuc(l: LenhCuc, cau: &str) {
    if l != LenhCuc::Xoa {
        voi(|t| t.ban_ghi.nguoi(cau));
    }
    match l {
        LenhCuc::Claude => chon_noi(0),
        LenhCuc::Anti => chon_noi(1),
        LenhCuc::Moi => voi(|t| {
            if dang_chay_thi_bao(t) {
                return;
            }
            bo_cuoc(t);
            t.ban_ghi.xoa();
            t.theo_xem();
            t.pha = t.pha_nghi();
            t.ban_ghi.thong_bao(tr("New conversation", "Hội thoại mới"), tr("The previous one is in Conversations.", "Cuộc trước nằm trong mục Hội thoại."));
        }),
        LenhCuc::Dung => {
            if !dung_luot() {
                voi(|t| t.ban_ghi.thong_bao(tr("No turn is running", "Không có lượt nào đang chạy"), ""));
            }
        }
        LenhCuc::Quyen(None) => voi(|t| {
            let noi = t.noi().unwrap_or(NoiChay::ClaudeCode);
            let co = CauHinh::co_quyen(noi, t.quyen).join(" ");
            t.ban_ghi.thong_bao(
                &loi::trf!("Permission level: {}", "Mức quyền: {}", t.quyen.ten()),
                &loi::trf!(
                    "Flags for {}:\n```\n{co}\n```\nChange: `/quyen chi-doc`, `/quyen sua-tep`, `/quyen toan-quyen`.",
                    "Cờ của {}:\n```\n{co}\n```\nĐổi: `/quyen chi-doc`, `/quyen sua-tep`, `/quyen toan-quyen`.",
                    noi.ten()
                ),
            );
        }),
        LenhCuc::Quyen(Some(k)) => match MucQuyen::tu_khoa(&k) {
            Some(m) => dat_quyen(m.so()),
            None => voi(|t| t.ban_ghi.thong_bao(tr("No such level", "Không có mức này"), tr("Type `/quyen chi-doc`, `/quyen sua-tep` or `/quyen toan-quyen`.", "Gõ `/quyen chi-doc`, `/quyen sua-tep` hoặc `/quyen toan-quyen`."))),
        },
        LenhCuc::MoHinh(None) => voi(|t| {
            let hien = t.noi().and_then(|n| t.mo_hinh(n));
            let chu = match hien {
                Some(m) => loi::trf!("Using `{m}`.", "Đang dùng `{m}`."),
                None if !t.mo_hinh_that.is_empty() => loi::trf!("The CLI's default (`{}`).", "Mặc định của CLI (`{}`).", t.mo_hinh_that),
                None => tr("The CLI's default.", "Mặc định của CLI.").into(),
            };
            t.ban_ghi.thong_bao(
                tr("Model", "Mô hình"),
                &loi::trf!(
                    "{chu}\n\nChange: `/model <name>`; back to default: `/model mac-dinh`. The model for every conversation is chosen on the CLI's card in Settings › Agent.",
                    "{chu}\n\nĐổi: `/model <tên>`; về mặc định: `/model mac-dinh`. Mô hình dùng cho mọi cuộc trò chuyện được chọn trên thẻ của CLI trong Cài đặt › Agent."
                ),
            );
        }),
        LenhCuc::MoHinh(Some(ten)) => voi(|t| {
            if dang_chay_thi_bao(t) {
                return;
            }
            t.mo_hinh_ep = if la_mac_dinh(&ten) { None } else { Some(ten.clone()) };
            if la_mac_dinh(&ten) {
                t.muc = 0;
            }
            t.mo_hinh_that.clear();
            dong_phien(t);
            t.pha = t.pha_nghi();
            // Without a `/model` name the choice on the CLI's card applies again.
            // Không còn tên từ `/model` thì lựa chọn trên thẻ của CLI lại có hiệu lực.
            let chu = t.noi().and_then(|n| t.mo_hinh(n)).map(|m| format!("`{m}`")).unwrap_or_else(|| tr("the CLI's default", "mặc định của CLI").into());
            t.ban_ghi.thong_bao(
                tr("Model changed", "Đổi mô hình"),
                &loi::trf!(
                    "Model: {chu}. The next prompt reopens the CLI (continuing the conversation).",
                    "Mô hình: {chu}. Câu gửi tiếp theo mở lại CLI (nối tiếp cuộc trò chuyện)."
                ),
            );
        }),
        LenhCuc::Cd => chuyen_thu_muc(),
        LenhCuc::Xoa => voi(|t| t.ban_ghi.xoa()),
        LenhCuc::Giup => voi(|t| {
            let noi = t.noi();
            t.ban_ghi.thong_bao(tr("Help", "Trợ giúp"), &tro_giup(noi));
        }),
    }
}

/// Switches CLI via Settings (saves the choice).
/// Đổi CLI qua Cài đặt (ghi lại lựa chọn).
fn chon_noi(chon: i32) {
    if voi(dang_chay_thi_bao) {
        return;
    }
    match ui() {
        Some(ui) => ui.global::<GD>().invoke_doi_cai_dat("agent_lon".into(), chon),
        None => doi_noi_trong(chon),
    }
}

fn doi_noi_trong(chon: i32) {
    voi(|t| {
        let chon = chon.clamp(0, 2);
        let cung = t.chon == chon;
        if !cung {
            bo_cuoc(t);
            t.mo_hinh_ep = None;
        }
        t.chon = chon;
        t.tu_tat = chon == 2;
        if !cung {
            t.theo_xem();
            t.giu_muc();
        }
        t.pha = t.pha_nghi();
        match t.noi() {
            None => t.ban_ghi.thong_bao(tr("Agent turned off", "Đã tắt agent"), tr("Type `/claude` or `/anti` to turn it back on.", "Gõ `/claude` hoặc `/anti` để bật lại.")),
            Some(noi) if t.da_do && t.chuong_trinh(noi).is_none() => {
                t.ban_ghi.thong_bao(&loi::trf!("{} isn't installed", "Chưa có {}", noi.ten()), &huong_dan_cai(noi));
                t.pha = LOI;
            }
            Some(noi) if cung => t.ban_ghi.thong_bao(&loi::trf!("Using {}", "Đang dùng {}", noi.ten()), ""),
            Some(noi) => t.ban_ghi.thong_bao(
                &loi::trf!("Switched to {}", "Đã chuyển sang {}", noi.ten()),
                tr("The next prompt starts a new conversation.", "Câu gửi tiếp theo mở một cuộc trò chuyện mới."),
            ),
        }
    });
}

/// Sets the permission level (0..2). Level 2 asks for confirmation first.
/// Đặt mức quyền (0..2). Mức 2 hỏi xác nhận trước.
fn dat_quyen(muc: i32) {
    let m = MucQuyen::tu_so(muc);
    voi(|t| {
        if m == MucQuyen::ToanQuyen && t.quyen != MucQuyen::ToanQuyen {
            t.hoi_toan_quyen = true;
        } else {
            t.hoi_toan_quyen = false;
            doi_quyen(t, m);
        }
    });
    hen_ve();
    cap_nhat();
}

fn doi_quyen(t: &mut TT, m: MucQuyen) {
    if t.quyen == m {
        t.ban_ghi.thong_bao(&loi::trf!("Already at {}", "Đang ở mức {}", m.ten()), "");
        return;
    }
    if dang_chay_thi_bao(t) {
        return;
    }
    t.quyen = m;
    let co_tien_trinh = t.phien.is_some();
    dong_phien(t);
    t.pha = t.pha_nghi();
    let noi = t.noi().unwrap_or(NoiChay::ClaudeCode);
    let co = CauHinh::co_quyen(noi, m).join(" ");
    let sau = if t.co_cuoc() || co_tien_trinh {
        tr("The next prompt reopens the CLI with the new flags, continuing the conversation.", "Câu gửi tiếp theo mở lại CLI với cờ mới, nối tiếp cuộc trò chuyện.")
    } else {
        ""
    };
    t.ban_ghi.thong_bao(&loi::trf!("Permission level: {}", "Mức quyền: {}", m.ten()), &format!("```\n{co}\n```\n{sau}"));
}

fn xac_nhan_toan_quyen(dong_y: bool) {
    voi(|t| {
        t.hoi_toan_quyen = false;
        if dong_y {
            t.toan_quyen_nao = t.chon == 1 && t.nao().is_some();
            doi_quyen(t, MucQuyen::ToanQuyen);
        }
    });
    hen_ve();
    cap_nhat();
}

/// `/cd`, "Switch": moves the session to the folder being viewed. The current conversation is put
/// aside; the one put aside for that folder, if any, comes back.
/// `/cd`, "Chuyển": phiên sang thư mục đang xem. Cuộc đang dở được cất; cuộc đã cất của thư mục đó,
/// nếu có, hiện lại.
fn chuyen_thu_muc() {
    let dang_xem = thu_muc_dang_xem();
    voi(|t| {
        t.xem_o = dang_xem.as_deref().map(Dich::cua);
        t.dang_xem = dang_xem;
        let Some(x) = t.xem_o.clone() else {
            t.ban_ghi.thong_bao(
                tr("Couldn't switch", "Không chuyển được"),
                tr("The active pane isn't a real folder (Home, This PC...).", "Ngăn đang hoạt động không phải thư mục thật (Trang chủ, Máy này...)."),
            );
            return;
        };
        let cu = t.thu_muc_phien();
        if cu.as_ref() == Some(&x.thu_muc) {
            t.ban_ghi.thong_bao(tr("The session is already in this folder", "Phiên đã ở thư mục này"), &format!("`{}`", hien_duong(&x.thu_muc)));
            return;
        }
        if dang_chay_thi_bao(t) {
            return;
        }
        if let (true, Some(cu)) = (t.co_cuoc(), cu) {
            let cuoc = Cuoc {
                chon: t.chon,
                ma_phien: t.ma_phien.clone(),
                so_luot: t.so_luot,
                ban_ghi: std::mem::take(&mut t.ban_ghi),
                tep_them: t.tep_them.clone(),
                cau_cuoi: t.cau_cuoi.take(),
            };
            t.cat.retain(|(g, _)| *g != cu);
            t.cat.push((cu, cuoc));
        }
        bo_cuoc(t);
        t.ban_ghi.xoa();
        let hien = hien_duong(&x.thu_muc);
        t.theo_xem();
        if let Some(i) = t.cat.iter().position(|(g, _)| *g == x.thu_muc) {
            let (_, c) = t.cat.remove(i);
            t.ban_ghi = c.ban_ghi;
            t.ban_ghi.ve_lai();
            // The CLI put aside with it (not when the agent was turned off meanwhile).
            // CLI cất cùng nó (trừ khi agent đã bị tắt trong lúc đó).
            if t.chon != 2 {
                if t.chon != c.chon {
                    t.mo_hinh_ep = None;
                }
                t.chon = c.chon;
            }
            t.ma_phien = c.ma_phien;
            t.so_luot = c.so_luot;
            t.tep_them = c.tep_them;
            t.cau_cuoi = c.cau_cuoi;
            t.giu_muc();
        }
        t.pha = t.pha_nghi();
        t.ban_ghi.thong_bao(tr("Working folder", "Thư mục làm việc"), &format!("`{hien}`"));
    });
    ve_hoi_thoai();
    hen_ve();
    cap_nhat();
}

/// Stops the running turn: kills the whole process tree; the next message resumes the conversation.
/// Dừng lượt đang chạy: giết cả cây tiến trình; câu sau nối tiếp cuộc trò chuyện.
fn dung_luot() -> bool {
    let tai_lai = voi(|t| {
        if t.pha != DANG_CHAY {
            return None;
        }
        let giay = t.bat_dau.map(|b| b.elapsed().as_secs_f64()).unwrap_or(0.0);
        dong_phien(t);
        t.cho_ghi_nao = false;
        let k = KetThuc { thanh_cong: true, bi_ngat: true, ..KetThuc::default() };
        t.ban_ghi.xong_luot(&k, &gio_bay_gio(), giay, None);
        t.bat_dau = None;
        t.pha = t.pha_nghi();
        Some(std::mem::take(&mut t.co_doi_tep))
    });
    let Some(tai_lai) = tai_lai else { return false };
    if tai_lai {
        if let Some(bo) = bo_hien_tai() {
            bo.tai_lai_cac_ngan();
        }
    }
    hen_ve();
    cap_nhat();
    true
}

fn lich_su(huong: i32, dang_go: &str) -> String {
    voi(|t| {
        let n = t.lich_su.len();
        if n == 0 {
            return KHONG_DOI.into();
        }
        match (t.vi_tri_ls, huong < 0) {
            (None, true) => {
                if dang_go.contains('\n') {
                    return KHONG_DOI.into();
                }
                t.nhap_do = dang_go.to_string();
                t.vi_tri_ls = Some(n - 1);
                t.lich_su[n - 1].clone()
            }
            (Some(0), true) => KHONG_DOI.into(),
            (Some(i), true) => {
                t.vi_tri_ls = Some(i - 1);
                t.lich_su[i - 1].clone()
            }
            (None, false) => KHONG_DOI.into(),
            (Some(i), false) if i + 1 < n => {
                t.vi_tri_ls = Some(i + 1);
                t.lich_su[i + 1].clone()
            }
            (Some(_), false) => {
                t.vi_tri_ls = None;
                std::mem::take(&mut t.nhap_do)
            }
        }
    })
}

fn sao_chep(i: i32) {
    let (chu, tu_dong) = voi(|t| (usize::try_from(i).ok().and_then(|i| t.ban_ghi.khoi.get(i)).map(Khoi::chu_chep), t.tu_dong));
    let (Some(chu), Some(ui)) = (chu, ui()) else { return };
    let bo = bo_hien_tai();
    // Automated mode does not write to the user's clipboard.
    // Chế độ tự chạy không ghi bảng tạm của người dùng.
    let kq = if tu_dong { Ok(()) } else { crate::bang_tam::ghi_chu(&chu, crate::che_do::hwnd(&ui).unwrap_or(0)) };
    if let Some(bo) = bo {
        match kq {
            Ok(()) => bo.bao(tr("Copied to the clipboard.", "Đã chép vào bảng tạm.")),
            Err(e) => bo.bao(&loi::trf!("Couldn't copy: {e}", "Không chép được: {e}")),
        }
    }
}

// ---------------------------------------------------------------- init, API for other modules
// ---------------------------------------------------------------- khởi tạo, API cho nơi khác

/// Sets the initial config, wires the pane's callbacks; looks for `claude` / `agy` on a background
/// thread (only checks files, runs nothing).
/// Đặt cấu hình ban đầu, nối lời gọi của khung; tìm `claude` / `agy` ở luồng nền (chỉ xem tệp,
/// không chạy gì).
pub fn khoi_tao(ui: &CuaSo, cd: &CaiDat, kt: KhoiTao) {
    UI.with(|u| *u.borrow_mut() = Some(ui.as_weak()));
    let ag = ui.global::<AG>();
    KHOI.with(|m| ag.set_khoi(ModelRc::from(m.clone())));
    voi(|t| {
        t.muc = match kt.muc.as_deref() {
            Some("nhanh") => 1,
            Some("ky") => 2,
            _ => 0,
        };
        t.quyen = MucQuyen::tu_so(cd.agent_quyen.clamp(0, 1));
        t.chuong_trinh_ep = kt.chuong_trinh.clone();
        t.tu_dong = kt.tu_dong;
        t.tu_tat = cd.agent == Some(2);
        // CLI options kept outside `CaiDat`, one of each per CLI: the model (`--model`) and the
        // reasoning level (mac_dinh | low … max). A file written before each CLI had its own:
        // `agent_no_luc` was one level for both, `agent_muc` (nhanh | ky) one preset for both.
        // Tuỳ chọn CLI nằm ngoài `CaiDat`, mỗi CLI một bộ: mô hình (`--model`) và mức suy luận
        // (mac_dinh | low … max). Tệp ghi từ trước khi mỗi CLI có bộ riêng: `agent_no_luc` là
        // một mức cho cả hai, `agent_muc` (nhanh | ky) là một mức đặt sẵn cho cả hai.
        let doc = crate::du_lieu::doc_cai_dat;
        for (i, noi) in [NoiChay::ClaudeCode, NoiChay::Antigravity].into_iter().enumerate() {
            t.no_luc[i] = doc(KHOA_NO_LUC[i]).or_else(|| doc("agent_no_luc")).and_then(|v| NO_LUC.iter().position(|n| *n == v.trim())).map_or(0, |i| i as i32 + 1);
            t.mo_hinh_rieng[i] = match doc(KHOA_MO_HINH[i]) {
                Some(v) => ten_mo_hinh_hop_le(&v).unwrap_or_default(),
                None if kt.muc.is_none() => noi.mo_hinh_muc(cd.agent_muc).map(str::to_string).unwrap_or_default(),
                None => String::new(),
            };
        }
        t.dat_xem(thu_muc_dang_xem());
    });

    ag.on_gui(|cau| gui_cau(cau.as_str()));
    ag.on_dung(|| {
        dung_luot();
    });
    ag.on_lich_su(|huong, dang_go| lich_su(huong, dang_go.as_str()).into());
    ag.on_sao_chep(sao_chep);
    ag.on_tra_loi_quyen(|i, chon| {
        if let Ok(i) = usize::try_from(i) {
            voi(|t| tra_loi_quyen(t, i, chon));
            hen_ve();
        }
    });
    ag.on_dao_mo_rong(|i| {
        if let Ok(i) = usize::try_from(i) {
            voi(|t| t.ban_ghi.dao_mo_rong(i));
            hen_ve();
        }
    });
    ag.on_doi_noi(|i| {
        chon_noi(i);
        hen_ve();
        cap_nhat();
    });
    ag.on_dat_quyen(dat_quyen);
    ag.on_xac_nhan_toan_quyen(xac_nhan_toan_quyen);
    ag.on_chuyen_thu_muc(chuyen_thu_muc);
    ag.on_tra_loi_tin(tra_loi_tin);
    ag.on_dat_nao(dat_nao);
    ag.on_xac_nhan_ghi_nao(xac_nhan_ghi_nao);
    ag.on_tai_hoi_thoai(|| tai_hoi_thoai(true));
    ag.on_mo_hoi_thoai(mo_hoi_thoai);
    ag.on_bo_dinh_kem(|i| {
        voi(|t| {
            if let Some(i) = usize::try_from(i).ok().filter(|i| *i < t.dinh_kem.len()) {
                t.dinh_kem.remove(i);
            }
        });
        ve_dinh_kem();
    });
    ag.on_mo_san_phien(mo_san);

    let ep = kt.ep_noi.clone();
    let tu_dong = kt.tu_dong;
    let chon_cai_dat = cd.agent;
    let mo_khi_mo = cd.agent_mo_san && !tu_dong;
    let co_ep_ct = kt.chuong_trinh.is_some();
    std::thread::spawn(move || {
        let (claude, agy) = (tim(NoiChay::ClaudeCode), tim(NoiChay::Antigravity));
        let _ = slint::invoke_from_event_loop(move || {
            crate::cai_cli::da_tim(claude.clone(), agy.clone());
            voi(|t| {
                t.da_do = true;
                t.co_claude = claude;
                t.co_agy = agy;
                let co = |t: &TT, i: i32| co_ep_ct || if i == 0 { t.co_claude.is_some() } else { t.co_agy.is_some() };
                let chon = match ep.as_deref().and_then(|e| if e == "tat" { None } else { Some(NoiChay::tu_khoa(e)) }) {
                    Some(Some(NoiChay::ClaudeCode)) => 0,
                    Some(Some(NoiChay::Antigravity)) => 1,
                    Some(None) => 2,
                    None if ep.is_some() => 2,
                    // Automated mode without --agent: off (spends no usage while testing).
                    // Chế độ tự chạy không có --agent: tắt (không tốn lượt dùng khi thử).
                    None if tu_dong => 2,
                    None => match chon_cai_dat {
                        Some(i) => i.clamp(0, 2),
                        None if co(t, 0) => 0,
                        None if co(t, 1) => 1,
                        None => 2,
                    },
                };
                t.chon = chon;
                t.pha = t.pha_nghi();
                if let Some(noi) = t.noi() {
                    if t.chuong_trinh(noi).is_none() {
                        t.ban_ghi.thong_bao(&loi::trf!("{} isn't installed", "Chưa có {}", noi.ten()), &huong_dan_cai(noi));
                        t.pha = LOI;
                    }
                } else if chon_cai_dat.is_none() && ep.is_none() && !tu_dong {
                    t.ban_ghi.thong_bao(
                        tr("No CLI found", "Không tìm thấy CLI nào"),
                        &format!("{}\n\n{}", huong_dan_cai(NoiChay::ClaudeCode), huong_dan_cai(NoiChay::Antigravity)),
                    );
                }
            });
            hen_ve();
            cap_nhat();
            if mo_khi_mo {
                mo_san();
            }
        });
    });

    // Tracks the folder being viewed (cheap: only reads in-memory state and one is_dir).
    // Theo dõi thư mục đang xem (rẻ: chỉ đọc trạng thái trong bộ nhớ và một lần is_dir).
    HEN_THU_MUC.with(|h| h.start(TimerMode::Repeated, Duration::from_millis(600), theo_doi_thu_muc));
    cap_nhat();
}

fn theo_doi_thu_muc() {
    let dang_xem = thu_muc_dang_xem();
    let doi = voi(|t| {
        if t.dang_xem == dang_xem {
            return false;
        }
        t.dat_xem(dang_xem);
        true
    });
    if doi {
        hen_ve();
        cap_nhat();
    }
}

/// Pre-opens the process (on clicking the input box, or at startup if enabled in Settings).
/// Mở sẵn tiến trình (bấm vào ô nhập, hoặc khi khởi động nếu bật trong Cài đặt).
pub fn mo_san() {
    let dang_xem = thu_muc_dang_xem();
    let mo = voi(|t| {
        if t.phien.is_some() || t.pha == DANG_CHAY || !t.da_do {
            return false;
        }
        let Some(noi) = t.noi() else { return false };
        if t.chuong_trinh(noi).is_none() {
            return false;
        }
        t.dat_xem(dang_xem);
        if t.cho_tin() {
            return true;
        }
        let Some(thu_muc) = t.thu_muc_phien() else { return false };
        mo_phien(t, &thu_muc, false);
        true
    });
    if mo {
        hen_ve();
        cap_nhat();
    }
}

/// Sends a message to the agent from elsewhere (Ctrl+Enter in the command box, unrecognized rule):
/// opens the Agent section and sends it as if typed in the pane.
/// Gửi một câu cho agent từ nơi khác (Ctrl+Enter ở ô ra lệnh, quy tắc không hiểu): mở mục Agent
/// rồi gửi như gõ trong khung.
pub fn hoi(bo: &BoDieuKhien, cau: &str) {
    if let Some(ui) = bo.ui() {
        let gd = ui.global::<GD>();
        gd.set_hien_khung_phai(true);
        gd.set_muc_khung_phai(1);
    }
    gui_cau(cau);
}

/// Stops the running turn.
/// Answers the most recent pending permission prompt (0 deny, 1 allow, 2 whole session). For test scripts.
/// Dừng lượt đang chạy.
/// Trả lời câu hỏi xin phép đang chờ gần nhất (0 từ chối, 1 cho phép, 2 cả phiên). Cho kịch bản thử.
pub fn tra_loi_dang_cho(chon: i32) {
    voi(|t| {
        if let Some(i) = t.ban_ghi.xin_phep_dang_cho() {
            tra_loi_quyen(t, i, chon);
        }
    });
    hen_ve();
}

pub fn dung(bo: &BoDieuKhien) {
    if dung_luot() {
        bo.bao(tr("Agent stopped. The next prompt continues the conversation.", "Đã dừng agent. Câu sau nối tiếp cuộc trò chuyện."));
    }
}

/// Resends the last message.
/// Gửi lại câu vừa rồi.
pub fn thu_lai(bo: &BoDieuKhien) {
    if let Some(c) = voi(|t| t.cau_cuoi.clone()) {
        hoi(bo, &c);
    }
}

/// Language changed: redraw the header and every block (labels made in Rust follow the new language).
/// Đổi ngôn ngữ: vẽ lại đầu khung và mọi khối (nhãn do Rust tạo theo ngôn ngữ mới).
pub fn doi_ngon_ngu(_ui: &CuaSo) {
    let v: Vec<KhoiGD> = voi(|t| t.ban_ghi.khoi.iter().map(sang_gd).collect());
    KHOI.with(|m| m.set_vec(v));
    cap_nhat();
}

/// Switches CLI in Settings (0 Claude Code, 1 Antigravity, 2 Off).
/// Đổi CLI trong Cài đặt (0 Claude Code, 1 Antigravity, 2 Tắt).
pub fn doi_noi(_ui: &CuaSo, chon: i32) {
    doi_noi_trong(chon);
    hen_ve();
    cap_nhat();
}

/// Changes the model in Settings (0 default, 1 fast, 2 thorough): applies from the next CLI launch (resuming).
/// Đổi mô hình trong Cài đặt (0 mặc định, 1 nhanh, 2 kỹ): áp từ lần mở CLI sau (nối tiếp).
pub fn doi_muc(_ui: &CuaSo, muc: i32) {
    voi(|t| {
        t.muc = muc.clamp(0, 2);
        t.mo_hinh_ep = None;
        mo_lai_vi_doi_mo_hinh(t);
    });
    cap_nhat();
}

/// Index of a CLI in two-element tables (0 Claude Code, 1 Antigravity).
/// Vị trí của một CLI trong các bảng hai phần tử (0 Claude Code, 1 Antigravity).
pub fn so_cli(noi: NoiChay) -> usize {
    match noi {
        NoiChay::ClaudeCode => 0,
        NoiChay::Antigravity => 1,
    }
}

/// Keys of the model chosen for each CLI in `cai_dat.txt`, by [`so_cli`].
/// Khoá của mô hình đã chọn cho từng CLI trong `cai_dat.txt`, theo [`so_cli`].
pub const KHOA_MO_HINH: [&str; 2] = ["agent_mo_hinh_claude", "agent_mo_hinh_agy"];

/// A model name that may go after `--model`: one word of letters, digits and `- _ . : / @ [ ]`,
/// not starting with `-` (the CLI would read that as another flag). Returns it trimmed.
/// Tên mô hình được phép đứng sau `--model`: một từ gồm chữ, số và `- _ . : / @ [ ]`, không
/// bắt đầu bằng `-` (CLI sẽ hiểu đó là một cờ khác). Trả về tên đã bỏ khoảng trắng hai đầu.
pub fn ten_mo_hinh_hop_le(ten: &str) -> Option<String> {
    let ten = ten.trim();
    let dung = !ten.is_empty()
        && ten.len() <= 100
        && !ten.starts_with('-')
        && ten.chars().all(|c| c.is_ascii_alphanumeric() || "-_.:/@[]".contains(c));
    dung.then(|| ten.to_string())
}

/// Something about the model changed in Settings: applies from the next CLI launch (resuming).
/// Có gì đó về mô hình vừa đổi trong Cài đặt: áp từ lần mở CLI sau (nối tiếp).
fn mo_lai_vi_doi_mo_hinh(t: &mut TT) {
    t.mo_hinh_that.clear();
    if t.pha == DANG_CHAY {
        t.mo_lai_sau_luot = true;
    } else {
        dong_phien(t);
        t.pha = t.pha_nghi();
    }
}

/// Keys of the reasoning levels in `cai_dat.txt`, by [`so_cli`].
/// Khoá của mức suy luận trong `cai_dat.txt`, theo [`so_cli`].
pub const KHOA_NO_LUC: [&str; 2] = ["agent_no_luc_claude", "agent_no_luc_agy"];

/// Changes the reasoning effort of one CLI (0 the CLI's default, 1 low … 5 max).
/// Đổi mức suy luận của một CLI (0 mặc định của CLI, 1 low … 5 max).
pub fn doi_no_luc(cli: usize, muc: i32) {
    voi(|t| {
        if let Some(o) = t.no_luc.get_mut(cli) {
            *o = muc.clamp(0, NO_LUC.len() as i32);
            // Only the CLI in use has a process to restart.
            // Chỉ CLI đang dùng mới có tiến trình cần mở lại.
            if t.noi().map(so_cli) == Some(cli) {
                mo_lai_vi_doi_mo_hinh(t);
            }
        }
    });
    cap_nhat();
}

/// Model ("" is the CLI's default) and reasoning level (0 the CLI's default) chosen for one CLI.
/// Mô hình ("" là mặc định của CLI) và mức suy luận (0 là mặc định của CLI) đã chọn cho một CLI.
pub fn lua_chon(cli: usize) -> (String, i32) {
    voi(|t| (t.mo_hinh_rieng.get(cli).cloned().unwrap_or_default(), t.no_luc.get(cli).copied().unwrap_or(0)))
}

/// Program forced with `--agent-chuong-trinh` (tests: the fake CLI stands in for both CLIs).
/// Chương trình bị ép bằng `--agent-chuong-trinh` (kiểm thử: CLI giả đứng thay cả hai CLI).
pub fn chuong_trinh_ep() -> Option<PathBuf> {
    voi(|t| t.chuong_trinh_ep.clone())
}

/// Sets the model of one CLI (a name already checked; empty: the CLI's default).
/// Đặt mô hình của một CLI (tên đã kiểm; rỗng: mặc định của CLI).
pub fn doi_mo_hinh_rieng(cli: usize, ten: &str) {
    voi(|t| {
        if let Some(o) = t.mo_hinh_rieng.get_mut(cli) {
            *o = ten.to_string();
            if t.noi().map(so_cli) == Some(cli) {
                t.mo_hinh_ep = None;
                mo_lai_vi_doi_mo_hinh(t);
            }
        }
    });
    cap_nhat();
}

/// The programs were looked for again (Settings › Agent, or after an installer window): a CLI
/// that has just appeared clears the "isn't installed" error, one that is gone closes its session.
/// Vừa tìm lại các chương trình (Cài đặt › Agent, hoặc sau cửa sổ cài đặt): CLI vừa xuất hiện
/// thì bỏ lỗi "chưa có", CLI vừa mất thì đóng phiên của nó.
pub fn dat_chuong_trinh(claude: Option<ChuongTrinh>, agy: Option<ChuongTrinh>) {
    let doi = voi(|t| {
        if !t.da_do || (t.co_claude == claude && t.co_agy == agy) {
            return false;
        }
        let truoc = t.noi().and_then(|n| t.chuong_trinh(n));
        t.co_claude = claude;
        t.co_agy = agy;
        let sau = t.noi().and_then(|n| t.chuong_trinh(n));
        // A turn in flight keeps its process; the next launch sees the new state.
        // Lượt đang chạy giữ tiến trình của nó; lần mở sau sẽ thấy trạng thái mới.
        if let (Some(noi), true) = (t.noi(), truoc != sau && t.pha != DANG_CHAY) {
            dong_phien(t);
            match sau {
                Some(_) => {
                    t.pha = t.pha_nghi();
                    t.ban_ghi.thong_bao(
                        &loi::trf!("{} is ready", "Đã có {}", noi.ten()),
                        tr("If you haven't signed in yet, press Sign in in Settings › Agent. Then type your request.", "Nếu chưa đăng nhập, bấm Đăng nhập trong Cài đặt › Agent. Sau đó gõ yêu cầu."),
                    );
                }
                None => {
                    t.ban_ghi.thong_bao(&loi::trf!("{} isn't installed", "Chưa có {}", noi.ten()), &huong_dan_cai(noi));
                    t.pha = LOI;
                }
            }
        }
        true
    });
    if doi {
        hen_ve();
        cap_nhat();
    }
}

/// CLI chosen for the pane (0 Claude Code, 1 Antigravity, 2 Off).
/// CLI đang chọn cho khung (0 Claude Code, 1 Antigravity, 2 Tắt).
pub fn dang_chon() -> i32 {
    voi(|t| t.chon)
}

/// Changes the default permission level in Settings: applies immediately if there is no conversation yet.
/// Đổi mức quyền mặc định trong Cài đặt: chưa có cuộc trò chuyện thì áp luôn.
pub fn doi_quyen_mac_dinh(_ui: &CuaSo, muc: i32) {
    voi(|t| {
        if !t.co_cuoc() && t.pha != DANG_CHAY && t.quyen != MucQuyen::ToanQuyen {
            t.quyen = MucQuyen::tu_so(muc.clamp(0, 1));
            dong_phien(t);
            t.pha = t.pha_nghi();
        }
    });
    cap_nhat();
}

/// App exit: closes the process (the Job object also kills the tree when this process dies).
/// Thoát ứng dụng: đóng tiến trình (Job object cũng tự giết cây khi tiến trình này chết).
pub fn dong() {
    voi(dong_phien);
}

/// A turn is running (for automated mode to wait on).
/// Đang chạy lượt (cho chế độ tự chạy chờ).
pub fn ban() -> bool {
    voi(|t| t.pha == DANG_CHAY)
}

fn mot_dong(s: &str, n: usize) -> String {
    agent_lon::su_kien::mot_dong(s, n)
}

/// One summary line for automated mode (paths shortened).
/// Một dòng tóm tắt cho chế độ tự chạy (đường dẫn đã rút gọn).
pub fn dong_in(_ui: &CuaSo) -> String {
    voi(|t| {
        let goc = t.thu_muc_phien().unwrap_or_default();
        let rg = |s: &str| crate::quy_tac_gd::rut_gon(s, &goc);
        let luot: Vec<String> = t.so_do.giay_luot.iter().map(|g| format!("{g:.2}")).collect();
        let khoi: Vec<String> = t
            .ban_ghi
            .khoi
            .iter()
            .map(|k| {
                let than = match k.kieu {
                    KieuKhoi::TraLoi | KieuKhoi::ThongBao => format!("{} {}", k.tieu_de, k.noi_dung),
                    KieuKhoi::CongCu | KieuKhoi::TuChoi => format!("{}: {} => {}", k.tieu_de, k.tom_tat, k.noi_dung),
                    KieuKhoi::Loi => format!("{}: {}", k.tieu_de, k.noi_dung),
                    KieuKhoi::XinPhep => format!("Xin phép {}: {} [{}]", k.tieu_de, k.tom_tat, if k.tra_loi.is_empty() { "đang chờ" } else { &k.tra_loi }),
                    _ => k.tieu_de.clone(),
                };
                format!("  [{}] {}", k.kieu as i32, rg(&mot_dong(&than, 160)))
            })
            .collect();
        format!(
            "pha={} noi=«{}» quyen={} so_luot={} so_lan_mo={} giay_luot=[{}] ram_dinh_mb={:.1} co_phien={} o=«{}» nao=«{}» tin={:?} cho_tin={} ghi_nao={} hoi_thoai={} dinh_kem={}\n{}",
            t.pha,
            t.noi().map(|n| n.ten()).unwrap_or(""),
            t.quyen.khoa(),
            t.so_luot,
            t.so_do.so_lan_mo,
            luot.join(","),
            t.so_do.ram_dinh as f64 / 1_048_576.0,
            t.ma_phien.is_some(),
            ten_muc(&goc),
            t.nao().map(|n| ten_muc(n)).unwrap_or_default(),
            t.phien_o.as_ref().and_then(|d| d.tin),
            t.cho_tin(),
            t.cho_ghi_nao,
            t.hoi_thoai.len(),
            t.dinh_kem.len(),
            khoi.join("\n"),
        )
    })
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn lich_su_len_xuong() {
        voi(|t| {
            t.lich_su = vec!["a".into(), "b".into()];
            t.vi_tri_ls = None;
        });
        assert_eq!(lich_su(1, "dang go"), KHONG_DOI);
        assert_eq!(lich_su(-1, "dang go"), "b");
        assert_eq!(lich_su(-1, "b"), "a");
        assert_eq!(lich_su(-1, "a"), KHONG_DOI);
        assert_eq!(lich_su(1, "a"), "b");
        assert_eq!(lich_su(1, "b"), "dang go");
        assert_eq!(lich_su(1, "dang go"), KHONG_DOI);
        // Typing multiple lines: ↑ moves the caret as usual.
        // Đang gõ nhiều dòng: ↑ di con trỏ như thường.
        assert_eq!(lich_su(-1, "x\ny"), KHONG_DOI);
    }

    #[test]
    fn hien_duong_ngan() {
        // Just a string, does not touch the disk.
        // Chỉ là chuỗi, không đụng ổ đĩa.
        let p = PathBuf::from(r"X:\a\b\c\d");
        assert_eq!(hien_ngan(&p), r"…\c\d");
        assert_eq!(hien_ngan(Path::new(r"X:\a")), r"X:\a");
    }

    #[test]
    fn doan_ma_va_chu() {
        let d = doan_cua("# Tiêu đề\nchữ **đậm**\n```rust\nfn main() {}\n```\n- một\n");
        assert_eq!(d.len(), 3);
        assert!(!d[0].ma && d[1].ma && !d[2].ma);
        assert_eq!(d[1].tho.as_str(), "fn main() {}");
        assert_eq!(d[1].ngon_ngu.as_str(), "rust");
        // Lists and the escaped "<" are readable as StyledText, not falling back to plain text.
        // Danh sách và dấu "<" (đã thoát) đọc được bằng StyledText, không rơi về chữ thường.
        for x in tach_doan("- một\n- hai <xong>\n## Tiêu đề\n> trích") {
            assert!(slint::StyledText::from_markdown(&x.chu).is_ok(), "{:?}", x.chu);
        }
    }
}
