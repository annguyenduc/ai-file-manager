//! Guided setup of the two CLIs behind the Agent pane (Claude Code, Antigravity CLI), all inside
//! the cards of Settings › Agent: finds them, asks each one about itself (version, signed-in
//! account, models with their reasoning levels, remaining quota, its own settings) and runs the
//! official install / sign-in / update commands in the background, their output shown in the card
//! line by line. No terminal window is opened; signing in can still be done in a visible
//! PowerShell window when the background way does not get through. Nothing here runs with
//! administrator rights, and nothing is downloaded until the user presses a button.
//!
//! The model and the reasoning level are chosen per CLI on its own card (the choice is sent as
//! `--model` / `--effort` when the Agent pane starts that CLI).
//!
//! In unattended mode (tests, screenshots) no real CLI is asked about the account and nothing
//! is installed: the command line that would run is printed. With `--agent-chuong-trinh` the
//! cards talk to that program instead (the fake CLI answers with made-up data).
//!
//! Thiết lập có hướng dẫn cho hai CLI đứng sau khung Agent (Claude Code, Antigravity CLI), tất cả
//! nằm trong các thẻ của Cài đặt › Agent: tìm chúng, hỏi từng CLI về chính nó (phiên bản, tài
//! khoản đang đăng nhập, các mô hình kèm mức suy luận, hạn mức còn lại, cài đặt của chính nó) và
//! chạy ngầm lệnh cài / đăng nhập / cập nhật chính thức, đầu ra hiện từng dòng ngay trong thẻ.
//! Không mở cửa sổ dòng lệnh nào; riêng đăng nhập vẫn làm được trong một cửa sổ PowerShell nhìn
//! thấy khi cách chạy ngầm không qua được. Không gì ở đây chạy với quyền quản trị, và không gì
//! được tải về cho tới khi người dùng bấm nút.
//!
//! Mô hình và mức suy luận được chọn riêng cho từng CLI ngay trên thẻ của nó (lựa chọn được gửi
//! bằng `--model` / `--effort` khi khung Agent mở CLI đó).
//!
//! Ở chế độ tự chạy (kiểm thử, chụp ảnh) không CLI thật nào bị hỏi về tài khoản và không cài gì:
//! chỉ in ra dòng lệnh lẽ ra chạy. Có `--agent-chuong-trinh` thì các thẻ nói chuyện với chương
//! trình đó (CLI giả trả lời bằng dữ liệu bịa).

use crate::agent_gd::{self, so_cli, KHOA_MO_HINH, KHOA_NO_LUC};
use crate::{cai_dat, che_do, du_lieu, CliGD, CuaSo, HanMucGD, MoHinhGD, AG, GD};
use agent_lon::chay_ngam::{lien_ket_trong, BaoViec, ViecNgam};
use agent_lon::noi_chay::{ban_chu, da_dang_nhap, doi_so_dang_nhap, lenh_cai, tep_cai_dat, tim, NO_LUC};
use agent_lon::thong_tin::{self, HanMuc, KyHan, ThongTin};
use agent_lon::{ChuongTrinh, NoiChay};
use loi::ngon_ngu::tr;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

const CAC_NOI: [NoiChay; 2] = [NoiChay::ClaudeCode, NoiChay::Antigravity];
const TEN: [&str; 2] = ["Claude Code", "Antigravity CLI"];

/// Settings › Agent is group 6 of the Settings page (`ui/trang_cai_dat.slint`).
/// Cài đặt › Agent là nhóm 6 của trang Cài đặt (`ui/trang_cai_dat.slint`).
const NHOM_AGENT: i32 = 6;

/// The cards ask for a check each time they appear; one check per this long is enough (asking
/// a CLI about its quota talks to its server).
/// Các thẻ xin kiểm tra mỗi lần hiện ra; mỗi khoảng này kiểm một lần là đủ (hỏi CLI về hạn mức
/// là có nói chuyện với máy chủ của nó).
const NGHI_GIUA_HAI_LAN_DO: Duration = Duration::from_secs(180);

/// Lines of a background command kept for the card (older ones are dropped).
/// Số dòng của một lệnh chạy ngầm được giữ cho thẻ (dòng cũ hơn bị bỏ).
const GIU_DONG: usize = 200;
/// Lines of it the card shows.
/// Số dòng trong đó mà thẻ hiện.
const HIEN_DONG: usize = 14;

/// Keys of the reasoning level last worked out for each CLI, `model:level chosen:level sent`
/// (the model is empty for the CLI's default). The Agent pane starts a CLI before the card has
/// asked it which levels its models accept; this keeps what is sent equal to what the card said.
/// Khoá của mức suy luận tính được gần nhất cho từng CLI, `mô hình:mức đã chọn:mức gửi đi` (mô
/// hình rỗng là mặc định của CLI). Khung Agent mở CLI trước khi thẻ kịp hỏi nó các mô hình nhận
/// những mức nào; khoá này giữ cho thứ gửi đi đúng như thẻ đã ghi.
/// (`_2`: from 1.2.1 Antigravity models are folded by level, what was worked out before is dropped.)
/// (`_2`: từ 1.2.1 mô hình Antigravity được gộp theo mức, kết quả tính trước đó bị bỏ.)
const KHOA_MUC_GUI: [&str; 2] = ["agent_no_luc_gui_claude", "agent_no_luc_gui_agy_2"];

/// Model, level chosen (1 low … 5 max), level sent ("": nothing is sent).
/// Mô hình, mức đã chọn (1 low … 5 max), mức gửi đi ("": không gửi gì).
type MucDaTinh = (String, i32, String);

fn doc_muc_da_tinh(v: &str) -> Option<MucDaTinh> {
    let mut p = v.trim().rsplitn(3, ':');
    let gui = p.next()?;
    let muc = p.next()?.parse().ok()?;
    let mo_hinh = p.next()?;
    (gui.is_empty() || NO_LUC.contains(&gui)).then(|| (mo_hinh.to_string(), muc, gui.to_string()))
}

/// A PowerShell window left open is watched for at most this long.
/// Một cửa sổ PowerShell để mở được theo dõi nhiều nhất chừng này.
const HAN_THEO_DOI: Duration = Duration::from_secs(30 * 60);

/// A command of a card.
/// Một lệnh của thẻ.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Viec {
    Cai,
    DangNhap,
    CapNhat,
}

#[derive(Default)]
struct TinhTrang {
    ct: Option<ChuongTrinh>,
    ban: Option<String>,
    dang_nhap: Option<bool>,
    /// What the CLI told about itself the last time it was asked.
    /// Những gì CLI tự cho biết ở lần hỏi gần nhất.
    tt: ThongTin,
    /// See [`KHOA_MUC_GUI`].
    /// Xem [`KHOA_MUC_GUI`].
    muc_da_tinh: Option<MucDaTinh>,
    /// A background thread is asking the CLI about itself right now.
    /// Một luồng nền đang hỏi CLI về chính nó.
    dang_hoi: bool,
    /// A PowerShell window opened from the card is still being watched.
    /// Một cửa sổ PowerShell mở từ thẻ còn đang được theo dõi.
    cho: bool,
    /// Screenshot scripts only: show the CLI as missing whatever the disk says.
    /// Chỉ cho kịch bản chụp ảnh: coi CLI là chưa có, bất kể trên đĩa thế nào.
    gia_thieu: bool,
    /// The command running in the background (or the last one), its printed lines, the last web
    /// address among them; `the_he` drops lines of a command that was replaced.
    /// Lệnh đang chạy ngầm (hoặc lệnh gần nhất), các dòng nó in ra, địa chỉ web gần nhất trong
    /// đó; `the_he` để bỏ dòng của một lệnh đã bị thay.
    viec: Option<Viec>,
    viec_ngam: Option<ViecNgam>,
    nhat_ky: Vec<String>,
    /// The line each pipe of the command has not ended yet (0 stdout, 1 stderr): a prompt.
    /// Dòng mà mỗi ống của lệnh chưa kết thúc (0 stdout, 1 stderr): một câu hỏi đang chờ.
    do_dang: [String; 2],
    lien_ket: String,
    the_he: u64,
}

thread_local! {
    static TT: RefCell<[TinhTrang; 2]> = RefCell::new(Default::default());
    static HANG: Rc<VecModel<CliGD>> = Rc::new(VecModel::default());
    static MO_HINH: [Rc<VecModel<MoHinhGD>>; 2] = Default::default();
    static HAN_MUC: [Rc<VecModel<HanMucGD>>; 2] = Default::default();
    static UI: RefCell<Option<slint::Weak<CuaSo>>> = const { RefCell::new(None) };
    static LAN_DO: Cell<Option<Instant>> = const { Cell::new(None) };
}

fn ui() -> Option<CuaSo> {
    UI.with(|u| u.borrow().as_ref().and_then(|w| w.upgrade()))
}

fn bao(cau: &str) {
    if let Some(bo) = crate::dieu_khien::bo_hien_tai() {
        bo.bao(cau);
    }
}

/// Wires the cards and the setup strip.
/// Nối các thẻ và dải thiết lập.
pub fn noi(ui: &CuaSo) {
    UI.with(|u| *u.borrow_mut() = Some(ui.as_weak()));
    TT.with(|t| {
        for (o, khoa) in t.borrow_mut().iter_mut().zip(KHOA_MUC_GUI) {
            o.muc_da_tinh = du_lieu::doc_cai_dat(khoa).and_then(|v| doc_muc_da_tinh(&v));
        }
    });
    let ag = ui.global::<AG>();
    HANG.with(|m| ag.set_cli(ModelRc::from(m.clone())));
    MO_HINH.with(|m| {
        ag.set_mo_hinh_0(ModelRc::from(m[0].clone()));
        ag.set_mo_hinh_1(ModelRc::from(m[1].clone()));
    });
    HAN_MUC.with(|m| {
        ag.set_han_muc_0(ModelRc::from(m[0].clone()));
        ag.set_han_muc_1(ModelRc::from(m[1].clone()));
    });
    ag.on_lenh_cli(|viec, cli| lenh(viec.as_str(), cli));
    ag.on_dat_mo_hinh(|cli, ten| dat_mo_hinh(cli, ten.as_str()));
    ag.on_dat_no_luc(dat_no_luc);
    ag.on_gui_dong_cli(|cli, dong| gui_dong(cli, dong.as_str()));
    ve();
}

/// The model or the reasoning level of a CLI changed somewhere else (`/model` does not count: it
/// lasts one conversation).
/// Mô hình hoặc mức suy luận của một CLI vừa đổi ở nơi khác (`/model` không tính: nó chỉ có hiệu
/// lực trong một cuộc trò chuyện).
pub fn doi_lua_chon() {
    ve();
}

/// The Agent pane has just looked for the programs at startup (files only, nothing was run).
/// Khung Agent vừa tìm các chương trình lúc khởi động (chỉ xem tệp, không chạy gì).
pub fn da_tim(claude: Option<ChuongTrinh>, agy: Option<ChuongTrinh>) {
    let ep = agent_gd::chuong_trinh_ep().map(ChuongTrinh::don);
    let ct: Vec<Option<ChuongTrinh>> = TT.with(|t| {
        let mut t = t.borrow_mut();
        t[0].ct = ep.clone().or(claude);
        t[1].ct = ep.or(agy);
        t.iter().map(|o| o.ct.clone()).collect()
    });
    // A CLI updated since the last run may take other models and levels: what was worked out
    // for the old one is dropped and the cards ask the new one again.
    // CLI được cập nhật từ lần chạy trước có thể nhận mô hình và mức khác: những gì đã tính cho
    // bản cũ bị bỏ và các thẻ hỏi lại bản mới.
    let mut doi = Vec::new();
    for (i, c) in ct.iter().enumerate() {
        let Some(dau) = c.as_ref().and_then(dau_cli) else { continue };
        let cu = du_lieu::doc_cai_dat(KHOA_DAU[i]).unwrap_or_default();
        if cu != dau {
            cai_dat::luu(KHOA_DAU[i], &dau);
            if !cu.is_empty() {
                doi.push(i);
            }
        }
    }
    for &i in &doi {
        TT.with(|t| t.borrow_mut()[i].muc_da_tinh = None);
        cai_dat::luu(KHOA_MUC_GUI[i], "");
        agent_gd::quen_lui(i);
    }
    ve();
    if !doi.is_empty() {
        do_lai(true);
    }
}

/// Keys of the mark of each CLI's program file, see [`dau_cli`].
/// Khoá của dấu tệp chương trình của từng CLI, xem [`dau_cli`].
const KHOA_DAU: [&str; 2] = ["agent_dau_cli_claude", "agent_dau_cli_agy"];

/// Path, size and time of a CLI's program file (`cli.js` for the npm Claude Code): it changes
/// when the CLI is updated. Only the file is looked at, nothing is run.
/// Đường dẫn, cỡ và thời điểm của tệp chương trình một CLI (`cli.js` với Claude Code bản npm):
/// đổi khi CLI được cập nhật. Chỉ xem tệp, không chạy gì.
fn dau_cli(ct: &ChuongTrinh) -> Option<String> {
    let tep = ct.dau.first().map(PathBuf::from).filter(|p| p.is_file()).unwrap_or_else(|| ct.exe.clone());
    let md = std::fs::metadata(&tep).ok()?;
    let gio = md.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    Some(format!("{}|{}|{}", tep.display(), md.len(), gio))
}

/// Language changed: the cards' texts are made here.
/// Đổi ngôn ngữ: chữ trên các thẻ được tạo ở đây.
pub fn doi_ngon_ngu() {
    ve();
}

/// Path with the home folder written as `%USERPROFILE%` (short, and still pastes into Explorer).
/// Đường dẫn với thư mục nhà ghi là `%USERPROFILE%` (ngắn, mà vẫn dán được vào Explorer).
fn duong_hien(p: &Path) -> String {
    let s = p.to_string_lossy().into_owned();
    let nha = loi::he_thong::thu_muc_nha().to_string_lossy().into_owned();
    match s.get(..nha.len()).zip(s.get(nha.len()..)) {
        Some((dau, sau)) if !nha.is_empty() && dau.eq_ignore_ascii_case(&nha) && sau.starts_with('\\') => format!("%USERPROFILE%{sau}"),
        _ => s,
    }
}

/// Texts of one card: the status line and the line under it.
/// Chữ của một thẻ: dòng trạng thái và dòng bên dưới.
fn chu_the(noi: NoiChay, t: &TinhTrang) -> (String, String) {
    if t.cho {
        return (
            tr("Waiting for the PowerShell window…", "Đang chờ cửa sổ PowerShell…").to_string(),
            tr("The app checks again by itself when that window is done or closed.", "Ứng dụng tự kiểm tra lại khi cửa sổ đó làm xong hoặc được đóng.").to_string(),
        );
    }
    let Some(ct) = t.ct.as_ref().filter(|_| !t.gia_thieu) else {
        let dau = if t.dang_hoi { tr("Checking…", "Đang kiểm tra…") } else { tr("Not installed on this PC", "Chưa cài trên máy này") };
        return (
            dau.to_string(),
            loi::trf!(
                "Install runs the official command in the background, without administrator rights; what it prints shows up here:\n{}",
                "Nút Cài đặt chạy ngầm lệnh chính thức, không cần quyền quản trị; những gì lệnh in ra hiện ngay tại đây:\n{}",
                lenh_cai(noi)
            ),
        );
    };
    let mut phan = vec![tr("Installed", "Đã cài").to_string()];
    if let Some(b) = &t.ban {
        phan.push(loi::trf!("version {}", "bản {}", b));
    }
    match t.dang_nhap {
        Some(true) => phan.push(tr("signed in", "đã đăng nhập").to_string()),
        Some(false) => phan.push(tr("not signed in", "chưa đăng nhập").to_string()),
        None => {}
    }
    if t.dang_hoi {
        phan.push(tr("checking…", "đang kiểm tra…").to_string());
    }
    // The npm build is node + cli.js: the script is the part that tells the builds apart.
    // Bản npm là node + cli.js: tệp script mới là phần phân biệt các bản.
    let duong = duong_hien(ct.dau.first().map(Path::new).unwrap_or(&ct.exe));
    let them = match (noi, t.dang_nhap) {
        (_, Some(true)) => "",
        (NoiChay::Antigravity, _) => tr(
            "Sign in runs agy's own sign-in in the background (a Google account, in the browser); follow the lines that appear below.",
            "Nút Đăng nhập chạy ngầm lệnh đăng nhập của agy (tài khoản Google, trong trình duyệt); làm theo các dòng hiện ra bên dưới.",
        ),
        (NoiChay::ClaudeCode, Some(false)) => tr(
            "Press Sign in and finish in the browser. A Claude Pro, Max, Team or Enterprise plan, or a Console account, is required.",
            "Bấm Đăng nhập rồi làm tiếp trong trình duyệt. Cần gói Claude Pro, Max, Team hoặc Enterprise, hoặc tài khoản Console.",
        ),
        _ => "",
    };
    (phan.join(" · "), if them.is_empty() { duong } else { format!("{duong}\n{them}") })
}

/// Name of a usage limit, the share left and the text beside its bar.
/// Tên một hạn mức, phần còn lại và chữ đứng cạnh thanh của nó.
fn hang_han_muc(h: &HanMuc) -> HanMucGD {
    let ky = match &h.ky {
        KyHan::NamGio => tr("5-hour window", "Kỳ 5 giờ").to_string(),
        KyHan::Tuan => tr("Weekly", "Tuần").to_string(),
        KyHan::Khac(s) => s.clone(),
    };
    let ten = if h.pham_vi.is_empty() { ky } else { format!("{ky} · {}", h.pham_vi) };
    let mut chu = loi::trf!("{}% left", "còn {}%", (h.con_lai * 100.0).round() as i32);
    if let Some((nam, thang, ngay, gio, phut)) = h.dat_lai.and_then(loi::he_thong::gio_dia_phuong) {
        chu.push_str(&loi::trf!(" · resets {}", " · tính lại {}", loi::dinh_dang::ngay_gio(nam, thang, ngay, gio, phut)));
    }
    HanMucGD { ten: ten.into(), con_lai: h.con_lai, chu: chu.into() }
}

/// The model a choice stands for ("" is the CLI's default: the model of its own settings).
/// Mô hình mà một lựa chọn ứng với ("" là mặc định của CLI: mô hình trong cài đặt của chính nó).
fn mo_hinh_dang_dung<'a>(tt: &'a ThongTin, chon: &str) -> Option<&'a thong_tin::MoHinh> {
    let ma = if !chon.is_empty() {
        chon
    } else if !tt.mo_hinh_cai_dat.is_empty() {
        &tt.mo_hinh_cai_dat
    } else {
        "default"
    };
    tt.tim_mo_hinh(ma)
}

/// How the card writes the chosen model.
/// Cách thẻ ghi mô hình đang chọn.
fn ten_mo_hinh(tt: &ThongTin, chon: &str) -> String {
    if !chon.is_empty() {
        return match tt.tim_mo_hinh(chon) {
            Some(m) if m.ten != m.ma => format!("{} ({})", m.ten, m.ma),
            _ => chon.to_string(),
        };
    }
    let mac = tr("The CLI's default", "Mặc định của CLI");
    match (mo_hinh_dang_dung(tt, ""), tt.mo_hinh_cai_dat.is_empty()) {
        (Some(m), false) if m.ten != m.ma => format!("{mac}: {} ({})", m.ten, m.ma),
        (_, false) => format!("{mac}: {}", tt.mo_hinh_cai_dat),
        (Some(m), true) if !m.that.is_empty() => format!("{mac}: {}", m.that),
        _ => mac.to_string(),
    }
}

/// `--effort` for the level chosen on the card (0: the CLI's default, nothing is sent): the level
/// itself, or the nearest one the model accepts (lower first) when the CLI listed its levels.
/// `--effort` cho mức chọn trên thẻ (0: mặc định của CLI, không gửi gì): chính mức đó, hoặc mức
/// gần nhất mà mô hình nhận (ưu tiên mức thấp hơn) khi CLI có liệt kê các mức.
fn muc_gui(tt: &ThongTin, chon: &str, muc: i32) -> Option<&'static str> {
    let i = usize::try_from(muc - 1).ok().filter(|i| *i < NO_LUC.len())?;
    if mo_hinh_dang_dung(tt, chon).is_some_and(|m| m.khong_no_luc) {
        return None;
    }
    let Some(nhan) = mo_hinh_dang_dung(tt, chon).map(|m| &m.no_luc).filter(|l| !l.is_empty()) else { return Some(NO_LUC[i]) };
    let duoc = |j: &usize| nhan.iter().any(|x| x == NO_LUC[*j]);
    (0..=i).rev().find(duoc).or_else(|| (i..NO_LUC.len()).find(duoc)).map(|j| NO_LUC[j])
}

/// `--effort` to start a CLI with, for the model and level in use (see [`muc_gui`]).
/// `--effort` để mở một CLI, theo mô hình và mức đang dùng (xem [`muc_gui`]).
pub fn no_luc_gui(cli: usize, mo_hinh: &str, muc: i32) -> Option<String> {
    TT.with(|t| {
        let t = t.borrow();
        let o = t.get(cli)?;
        // The CLI has not been asked in this run: what the card worked out the last time.
        // Lần chạy này chưa hỏi CLI: dùng kết quả thẻ đã tính ở lần trước.
        if o.tt.mo_hinh.is_empty() {
            if let Some((_, _, gui)) = o.muc_da_tinh.as_ref().filter(|(m, c, _)| m == mo_hinh && *c == muc) {
                return (!gui.is_empty()).then(|| gui.clone());
            }
        }
        muc_gui(&o.tt, mo_hinh, muc).map(str::to_string)
    })
}

/// Remembers the level the cards have just worked out (only when the CLI listed its models).
/// Ghi nhớ mức mà các thẻ vừa tính được (chỉ khi CLI có liệt kê mô hình).
fn nho_muc_gui() {
    let lua_chon: Vec<(String, i32)> = (0..CAC_NOI.len()).map(agent_gd::lua_chon).collect();
    let ghi: Vec<(usize, String)> = TT.with(|t| {
        let mut t = t.borrow_mut();
        let mut ghi = Vec::new();
        for (i, (chon, muc)) in lua_chon.into_iter().enumerate() {
            let o = &mut t[i];
            if o.tt.mo_hinh.is_empty() {
                continue;
            }
            let moi = Some((chon.clone(), muc, muc_gui(&o.tt, &chon, muc).unwrap_or_default().to_string()));
            if moi != o.muc_da_tinh {
                ghi.push((i, moi.as_ref().map(|(m, c, g)| format!("{m}:{c}:{g}")).unwrap_or_default()));
                o.muc_da_tinh = moi;
            }
        }
        ghi
    });
    for (i, v) in ghi {
        cai_dat::luu(KHOA_MUC_GUI[i], &v);
    }
}

/// The note under the reasoning levels of a card.
/// Dòng chú dưới các mức suy luận của một thẻ.
fn chu_no_luc(noi: NoiChay, tt: &ThongTin, chon: &str, muc: i32) -> String {
    let mut c = if muc != 0 {
        tr("Sent to the CLI as --effort. Higher levels think longer, answer slower and use more of your plan.", "Gửi cho CLI bằng --effort. Mức cao suy luận lâu hơn, trả lời chậm hơn và tốn hạn mức hơn.").to_string()
    } else if tt.no_luc_cai_dat.is_empty() {
        tr("The CLI decides how hard the model thinks (its own settings apply).", "CLI tự quyết mô hình suy luận kỹ tới đâu (theo cài đặt của chính nó).").to_string()
    } else {
        loi::trf!("The CLI's own setting applies: {}.", "Dùng cài đặt của chính CLI: {}.", tt.no_luc_cai_dat)
    };
    if muc != 0 && mo_hinh_dang_dung(tt, chon).is_some_and(|m| m.khong_no_luc) {
        return tr("This model takes no reasoning level: nothing is sent, the CLI decides.", "Mô hình này không nhận mức suy luận: không gửi gì, CLI tự quyết.").to_string();
    }
    let nhan = mo_hinh_dang_dung(tt, chon).map(|m| m.no_luc.as_slice()).unwrap_or_default();
    if !nhan.is_empty() && nhan.len() < NO_LUC.len() {
        c.push_str(&loi::trf!(" This model accepts: {}.", " Mô hình này nhận: {}.", nhan.join(", ")));
        if let (Some(gui), Some(chon_muc)) = (muc_gui(tt, chon, muc), usize::try_from(muc - 1).ok().and_then(|i| NO_LUC.get(i))) {
            if gui != *chon_muc {
                c.push_str(&loi::trf!(" {} is sent instead.", " Sẽ gửi {} thay thế.", gui));
            }
        }
    }
    if noi == NoiChay::Antigravity && muc != 0 {
        c.push_str(tr(
            " Antigravity model names already carry a level (…-high): leave this on Default when you choose by name.",
            " Tên mô hình của Antigravity đã kèm mức (…-high): hãy để Mặc định khi đã chọn theo tên.",
        ));
    }
    c
}

/// What the CLI's own settings say about the model.
/// Cài đặt của chính CLI ghi gì về mô hình.
fn chu_cai_dat(tt: &ThongTin) -> String {
    let mut p = Vec::new();
    if !tt.mo_hinh_cai_dat.is_empty() {
        p.push(format!("model = {}", tt.mo_hinh_cai_dat));
    }
    if !tt.no_luc_cai_dat.is_empty() {
        p.push(format!("effortLevel = {}", tt.no_luc_cai_dat));
    }
    if p.is_empty() {
        tr("No model is set there: the CLI picks one for your account.", "Trong đó chưa ghi mô hình nào: CLI tự chọn theo tài khoản của bạn.").to_string()
    } else {
        p.join(" · ")
    }
}

fn ten_viec(viec: Viec) -> &'static str {
    match viec {
        Viec::Cai => tr("Install", "Cài đặt"),
        Viec::DangNhap => tr("Sign in", "Đăng nhập"),
        Viec::CapNhat => tr("Update", "Cập nhật"),
    }
}

fn dat_neu_khac<T: Clone + PartialEq + 'static>(m: &VecModel<T>, moi: Vec<T>) {
    if m.row_count() != moi.len() || m.iter().zip(moi.iter()).any(|(a, b)| a != *b) {
        m.set_vec(moi);
    }
}

fn ve() {
    nho_muc_gui();
    type Hang = (CliGD, Vec<MoHinhGD>, Vec<HanMucGD>);
    let hang: Vec<Hang> = TT.with(|t| {
        let t = t.borrow();
        CAC_NOI
            .iter()
            .enumerate()
            .map(|(i, &noi)| {
                let o = &t[i];
                let (trang_thai, chi_tiet) = chu_the(noi, o);
                let (chon, muc) = agent_gd::lua_chon(i);
                let tai_khoan = match (o.tt.tai_khoan.is_empty(), o.tt.goi.is_empty()) {
                    (false, false) => loi::trf!("{} · {} plan", "{} · gói {}", o.tt.tai_khoan, o.tt.goi),
                    (false, true) => o.tt.tai_khoan.clone(),
                    (true, false) => loi::trf!("{} plan", "gói {}", o.tt.goi),
                    (true, true) => String::new(),
                };
                let dau = o.nhat_ky.len().saturating_sub(HIEN_DONG);
                let mut nhat_ky: Vec<&str> = o.nhat_ky[dau..].iter().map(String::as_str).collect();
                nhat_ky.extend(o.do_dang.iter().map(String::as_str).filter(|d| !d.is_empty()));
                let gd = CliGD {
                    ten: TEN[i].into(),
                    co: o.ct.is_some() && !o.gia_thieu,
                    trang_thai: trang_thai.into(),
                    chi_tiet: chi_tiet.into(),
                    dang_nhap: match o.dang_nhap {
                        Some(true) => 1,
                        Some(false) => 2,
                        None => 0,
                    },
                    cho: o.cho,
                    tai_khoan: tai_khoan.into(),
                    ten_mo_hinh: ten_mo_hinh(&o.tt, &chon).into(),
                    chu_no_luc: chu_no_luc(noi, &o.tt, &chon, muc).into(),
                    // An agy id saved with its level on the end marks the model it was folded into.
                    // Mã agy được lưu kèm mức ở cuối thì đánh dấu mô hình mà nó được gộp vào.
                    mo_hinh_chon: match o.tt.tim_mo_hinh(&chon) {
                        Some(m) if noi == NoiChay::Antigravity => m.ma.as_str().into(),
                        _ => chon.as_str().into(),
                    },
                    no_luc: muc,
                    cai_dat_cli: chu_cai_dat(&o.tt).into(),
                    tep_cai_dat: duong_hien(&tep_cai_dat(noi, &loi::he_thong::thu_muc_nha())).into(),
                    dang_hoi: o.dang_hoi,
                    dang_chay: o.viec_ngam.as_ref().is_some_and(|v| v.con_song()),
                    ten_viec: o.viec.map(ten_viec).unwrap_or_default().into(),
                    nhat_ky: nhat_ky.join("\n").into(),
                    lien_ket: o.lien_ket.as_str().into(),
                };
                // First row: the CLI's default ("" sends no --model), described by what the CLI
                // says its default is; the CLI's own "default" entry is that same row.
                // Hàng đầu: mặc định của CLI ("" là không gửi --model), mô tả bằng chính lời CLI
                // nói về mặc định của nó; mục "default" của CLI chính là hàng này.
                let mac = mo_hinh_dang_dung(&o.tt, "");
                let mut mo_hinh = vec![MoHinhGD {
                    ma: "".into(),
                    ten: tr("The CLI's default", "Mặc định của CLI").into(),
                    mo_ta: mac.map(|m| if m.mo_ta.is_empty() { m.that.as_str() } else { m.mo_ta.as_str() }).unwrap_or_default().into(),
                }];
                mo_hinh.extend(o.tt.mo_hinh.iter().filter(|m| m.ma != "default").map(|m| MoHinhGD { ma: m.ma.as_str().into(), ten: m.ten.as_str().into(), mo_ta: m.mo_ta.as_str().into() }));
                (gd, mo_hinh, o.tt.han_muc.iter().map(hang_han_muc).collect())
            })
            .collect()
    });
    let mut cli = Vec::with_capacity(hang.len());
    for (i, (gd, mo_hinh, han_muc)) in hang.into_iter().enumerate() {
        MO_HINH.with(|m| dat_neu_khac(&m[i], mo_hinh));
        HAN_MUC.with(|m| dat_neu_khac(&m[i], han_muc));
        cli.push(gd);
    }
    HANG.with(|m| {
        if m.row_count() == cli.len() {
            for (i, h) in cli.into_iter().enumerate() {
                if m.row_data(i).as_ref() != Some(&h) {
                    m.set_row_data(i, h);
                }
            }
        } else {
            m.set_vec(cli);
        }
    });
}

/// The program a card talks to: the one forced on the command line (tests), else the one found.
/// Chương trình mà một thẻ nói chuyện: chương trình bị ép ở dòng lệnh (kiểm thử), không thì
/// chương trình tìm được.
fn tim_ct(noi: NoiChay, ep: Option<&PathBuf>) -> Option<ChuongTrinh> {
    ep.map(|p| ChuongTrinh::don(p.clone())).or_else(|| tim(noi))
}

/// Looks for both CLIs again and asks each about itself, one background thread per CLI (version,
/// sign-in, models, quota, its settings: a few hidden runs, several seconds). `ep`: also when a
/// check has just been done.
/// Tìm lại cả hai CLI và hỏi từng cái về chính nó, mỗi CLI một luồng nền (phiên bản, đăng nhập,
/// mô hình, hạn mức, cài đặt của nó: vài lần chạy ẩn, mất mấy giây). `ep`: làm cả khi vừa kiểm
/// tra xong.
pub fn do_lai(ep: bool) {
    let dang_hoi = TT.with(|t| t.borrow().iter().any(|o| o.dang_hoi));
    if dang_hoi || (!ep && LAN_DO.get().is_some_and(|l| l.elapsed() < NGHI_GIUA_HAI_LAN_DO)) {
        return;
    }
    LAN_DO.set(Some(Instant::now()));
    // A self-test without a data folder runs no outside program at all. Other unattended runs
    // ask a real CLI only for its version and sign-in state: no account data on a screenshot.
    // Lần tự thử không có thư mục dữ liệu thì không chạy chương trình ngoài nào. Các lần tự chạy
    // khác chỉ hỏi CLI thật phiên bản và trạng thái đăng nhập: không đưa dữ liệu tài khoản lên ảnh chụp.
    let ct_ep = agent_gd::chuong_trinh_ep();
    let tu_dong = che_do::la_tu_dong();
    let muc_hoi = match (tu_dong, du_lieu::thu_muc().is_some(), ct_ep.is_some()) {
        (true, false, _) => 0,
        (true, true, false) => 1,
        _ => 2,
    };
    TT.with(|t| t.borrow_mut().iter_mut().for_each(|o| o.dang_hoi = true));
    ve();
    let nha = loi::he_thong::thu_muc_nha();
    for (i, &noi) in CAC_NOI.iter().enumerate() {
        let (ct_ep, nha) = (ct_ep.clone(), nha.clone());
        std::thread::spawn(move || {
            let ct = tim_ct(noi, ct_ep.as_ref());
            let (ban, tt) = match (&ct, muc_hoi) {
                (Some(c), 2) => (ban_chu(c), thong_tin::hoi(noi, c, &nha)),
                (Some(c), 1) => (ban_chu(c), ThongTin { dang_nhap: da_dang_nhap(noi, c), ..ThongTin::default() }),
                _ => (None, ThongTin::default()),
            };
            let _ = slint::invoke_from_event_loop(move || {
                let ct: Vec<Option<ChuongTrinh>> = TT.with(|t| {
                    let mut t = t.borrow_mut();
                    let o = &mut t[i];
                    o.dang_hoi = false;
                    let co = ct.is_some() && !o.gia_thieu;
                    o.ct = ct.filter(|_| co);
                    o.ban = ban.filter(|_| co);
                    o.dang_nhap = tt.dang_nhap.filter(|_| co);
                    o.tt = if co { tt } else { ThongTin::default() };
                    t.iter().map(|x| x.ct.clone()).collect()
                });
                agent_gd::dat_chuong_trinh(ct[0].clone(), ct[1].clone());
                ve();
            });
        });
    }
}

/// Screenshot scripts: show one CLI as not installed (the pane and the cards follow).
/// Kịch bản chụp ảnh: coi một CLI là chưa cài (khung và các thẻ đổi theo).
pub fn gia_thieu(cli: usize) {
    let ct: Option<Vec<Option<ChuongTrinh>>> = TT.with(|t| {
        let mut t = t.borrow_mut();
        let o = t.get_mut(cli)?;
        o.gia_thieu = true;
        o.ct = None;
        o.ban = None;
        o.dang_nhap = None;
        o.tt = ThongTin::default();
        Some(t.iter().map(|x| x.ct.clone()).collect())
    });
    if let Some(ct) = ct {
        agent_gd::dat_chuong_trinh(ct[0].clone(), ct[1].clone());
        ve();
    }
}

// ---------------------------------------------------------------- commands run in the background
// ---------------------------------------------------------------- lệnh chạy ngầm

/// Program and arguments of a card's command, and the line the card shows for it. `None`: the
/// command needs the CLI and it is not installed.
/// Chương trình và đối số của một lệnh của thẻ, và dòng mà thẻ hiện cho lệnh đó. `None`: lệnh cần
/// CLI mà CLI chưa cài.
pub fn lenh_ngam(noi: NoiChay, viec: Viec, ct: Option<&ChuongTrinh>) -> Option<(PathBuf, Vec<OsString>, String)> {
    let cua_cli = |doi_so: &[&str]| {
        let ct = ct?;
        let ds: Vec<OsString> = ct.dau.iter().cloned().chain(doi_so.iter().map(OsString::from)).collect();
        Some((ct.exe.clone(), ds, format!("{} {}", noi.lenh(), doi_so.join(" "))))
    };
    match (viec, noi) {
        (Viec::Cai, _) => {
            let goc = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
            let exe = goc.join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe");
            // UTF-8 output and no progress bar: the lines are read through a pipe, not a console.
            // Đầu ra UTF-8 và không thanh tiến độ: các dòng được đọc qua ống, không qua cửa sổ dòng lệnh.
            let lenh = format!("[Console]::OutputEncoding = [Text.Encoding]::UTF8; $ProgressPreference = 'SilentlyContinue'; {}", lenh_cai(noi));
            Some((exe, ["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", &lenh].iter().map(OsString::from).collect(), lenh_cai(noi).to_string()))
        }
        (Viec::DangNhap, NoiChay::ClaudeCode) => cua_cli(&["auth", "login"]),
        // agy signs in on its first interactive run; `acp --login` is its sign-in without the full-screen UI.
        // agy đăng nhập ở lần chạy tương tác đầu tiên; `acp --login` là lệnh đăng nhập của nó không cần giao diện toàn màn hình.
        (Viec::DangNhap, NoiChay::Antigravity) => cua_cli(&["acp", "--login"]),
        (Viec::CapNhat, _) => cua_cli(&["update"]),
    }
}

fn them_dong(o: &mut TinhTrang, dong: String) {
    if let Some(lk) = lien_ket_trong(&dong) {
        o.lien_ket = lk.to_string();
    }
    o.nhat_ky.push(dong);
    if o.nhat_ky.len() > GIU_DONG {
        let thua = o.nhat_ky.len() - GIU_DONG;
        o.nhat_ky.drain(..thua);
    }
}

/// Runs one command of a card in the background; its lines go to the card.
/// Chạy ngầm một lệnh của thẻ; các dòng nó in ra đi vào thẻ.
fn chay_ngam(noi: NoiChay, viec: Viec) {
    let i = so_cli(noi);
    let (ban, ct) = TT.with(|t| {
        let t = t.borrow();
        (t[i].cho || t[i].viec_ngam.as_ref().is_some_and(|v| v.con_song()), t[i].ct.clone().filter(|_| !t[i].gia_thieu))
    });
    if ban {
        bao(tr("A command of this CLI is still running. Wait for it or press Stop.", "Một lệnh của CLI này còn đang chạy. Hãy chờ nó xong hoặc bấm Dừng."));
        return;
    }
    if viec == Viec::Cai && ct.is_some() {
        bao(&loi::trf!("{} is already installed.", "{} đã được cài rồi.", TEN[i]));
        do_lai(true);
        return;
    }
    let Some((exe, doi_so, hien)) = lenh_ngam(noi, viec, ct.as_ref()) else {
        bao(&loi::trf!("{} isn't installed yet. Press Install first.", "Chưa cài {}. Hãy bấm Cài đặt trước.", TEN[i]));
        return;
    };
    // Unattended: nothing is installed, and a real CLI is never signed in or updated.
    // Tự chạy: không cài gì, và không bao giờ đăng nhập hay cập nhật một CLI thật.
    if che_do::la_tu_dong() && (viec == Viec::Cai || agent_gd::chuong_trinh_ep().is_none()) {
        println!("[cai_cli] {:?} {}: {}", viec, TEN[i], hien);
        return;
    }
    let the_he = TT.with(|t| {
        let mut t = t.borrow_mut();
        let o = &mut t[i];
        o.the_he += 1;
        o.viec = Some(viec);
        o.viec_ngam = None;
        o.lien_ket.clear();
        o.do_dang = Default::default();
        o.nhat_ky = vec![format!("> {hien}")];
        o.the_he
    });
    let nhan = Arc::new(move |b: BaoViec| {
        let _ = slint::invoke_from_event_loop(move || nhan_viec(noi, viec, the_he, b));
    });
    match ViecNgam::mo(&exe, &doi_so, &loi::he_thong::thu_muc_nha(), nhan) {
        Ok(v) => TT.with(|t| t.borrow_mut()[i].viec_ngam = Some(v)),
        Err(e) => {
            TT.with(|t| them_dong(&mut t.borrow_mut()[i], loi::trf!("Couldn't start: {}", "Không chạy được: {}", e)));
            bao(&loi::trf!("Couldn't run {}: {}", "Không chạy được {}: {}", hien, e));
        }
    }
    ve();
}

/// A line or the end of the command started by [`chay_ngam`].
/// Một dòng hoặc lúc kết thúc của lệnh do [`chay_ngam`] mở.
fn nhan_viec(noi: NoiChay, viec: Viec, the_he: u64, b: BaoViec) {
    let i = so_cli(noi);
    let xong = TT.with(|t| {
        let mut t = t.borrow_mut();
        let o = &mut t[i];
        if o.the_he != the_he {
            return None;
        }
        match b {
            BaoViec::Dong(d) => {
                them_dong(o, d);
                Some(None)
            }
            BaoViec::DoDang { ong, chu } => {
                if let Some(lk) = lien_ket_trong(&chu) {
                    o.lien_ket = lk.to_string();
                }
                if let Some(d) = o.do_dang.get_mut(ong as usize) {
                    *d = chu;
                }
                Some(None)
            }
            BaoViec::Thoat { ma, da_dung } => {
                o.viec_ngam = None;
                o.do_dang = Default::default();
                let cuoi = match (da_dung, ma) {
                    (true, _) => tr("Stopped.", "Đã dừng.").to_string(),
                    (false, Some(0)) => tr("Done.", "Xong.").to_string(),
                    (false, Some(m)) => loi::trf!("Ended with an error (code {}).", "Kết thúc có lỗi (mã {}).", m),
                    (false, None) => tr("Ended.", "Đã kết thúc.").to_string(),
                };
                them_dong(o, cuoi);
                Some(Some((ma == Some(0) && !da_dung, da_dung)))
            }
        }
    });
    match xong {
        None => {}
        Some(None) => ve(),
        Some(Some((tot, da_dung))) => {
            match (viec, tot) {
                _ if da_dung => {}
                (Viec::Cai, true) => {
                    // First CLI on a PC that had none: the pane starts using it.
                    // CLI đầu tiên trên máy chưa có cái nào: khung bắt đầu dùng nó.
                    if tim(noi).is_some() && agent_gd::dang_chon() == 2 {
                        if let Some(ui) = ui() {
                            cai_dat::doi(&ui, "agent_lon", i as i32);
                        }
                    }
                    bao(&loi::trf!("{} finished installing. Next step: press Sign in.", "Đã cài xong {}. Bước tiếp theo: bấm Đăng nhập.", TEN[i]));
                }
                (Viec::DangNhap, true) => bao(&loi::trf!("{}: the sign-in command finished.", "{}: lệnh đăng nhập đã chạy xong.", TEN[i])),
                (Viec::CapNhat, true) => bao(&loi::trf!("{}: the update command finished.", "{}: lệnh cập nhật đã chạy xong.", TEN[i])),
                (_, false) => bao(&loi::trf!(
                    "{}: the command ended with an error. Read its lines on the card.",
                    "{}: lệnh kết thúc có lỗi. Hãy đọc các dòng của nó trên thẻ.",
                    TEN[i]
                )),
            }
            ve();
            do_lai(true);
        }
    }
}

/// Stops the card's running command.
/// Dừng lệnh đang chạy của thẻ.
fn dung_viec(cli: usize) {
    TT.with(|t| {
        if let Some(v) = t.borrow().get(cli).and_then(|o| o.viec_ngam.as_ref()) {
            v.dung();
        }
    });
}

/// Writes a line typed on the card to the running command (a pasted sign-in code). The line
/// itself is not copied into the card.
/// Ghi một dòng gõ trên thẻ vào lệnh đang chạy (mã đăng nhập dán vào). Chính dòng đó không được
/// chép lên thẻ.
fn gui_dong(cli: i32, dong: &str) {
    let Some(i) = usize::try_from(cli).ok().filter(|i| *i < CAC_NOI.len()) else { return };
    let dong = dong.trim();
    if dong.is_empty() {
        return;
    }
    let da_gui = TT.with(|t| {
        let mut t = t.borrow_mut();
        let ok = t[i].viec_ngam.as_ref().is_some_and(|v| v.gui_dong(dong));
        if ok {
            them_dong(&mut t[i], tr("» (sent what you typed)", "» (đã gửi dòng bạn gõ)").to_string());
        }
        ok
    });
    if da_gui {
        ve();
    } else {
        bao(tr("No command is running on this card.", "Thẻ này không có lệnh nào đang chạy."));
    }
}

/// Clears the output of a finished command.
/// Xoá đầu ra của một lệnh đã xong.
fn an_nhat_ky(cli: usize) {
    TT.with(|t| {
        let mut t = t.borrow_mut();
        if let Some(o) = t.get_mut(cli).filter(|o| o.viec_ngam.as_ref().is_none_or(|v| !v.con_song())) {
            o.nhat_ky.clear();
            o.do_dang = Default::default();
            o.lien_ket.clear();
            o.viec = None;
            o.viec_ngam = None;
        }
    });
    ve();
}

/// Opens the web address the running command printed (the sign-in page) in the default browser.
/// Mở địa chỉ web mà lệnh đang chạy in ra (trang đăng nhập) bằng trình duyệt mặc định.
fn mo_lien_ket(cli: usize) {
    let lk = TT.with(|t| t.borrow().get(cli).map(|o| o.lien_ket.clone()).unwrap_or_default());
    if !(lk.starts_with("https://") || lk.starts_with("http://")) {
        return;
    }
    if che_do::la_tu_dong() {
        println!("[cai_cli] lien_ket {lk}");
        return;
    }
    if let Err(e) = loi::he_thong::chay_shell(&lk, "", "open", None) {
        bao(&e);
    }
}

// ---------------------------------------------------------------- sign-in in a visible window
// ---------------------------------------------------------------- đăng nhập trong cửa sổ nhìn thấy

/// `'…'` for PowerShell (a quote inside is doubled).
/// `'…'` cho PowerShell (dấu nháy bên trong được viết đôi).
fn nhay(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// Calls the program by its full path: the PATH of this app may be older than the installation.
/// Gọi chương trình bằng đường dẫn đầy đủ: PATH của ứng dụng này có thể cũ hơn lần cài.
fn goi(ct: &ChuongTrinh, doi_so: &[&str]) -> String {
    let mut p = vec![format!("& {}", nhay(&ct.exe.to_string_lossy()))];
    p.extend(ct.dau.iter().map(|d| nhay(&d.to_string_lossy())));
    p.extend(doi_so.iter().map(|d| nhay(d)));
    p.join(" ")
}

/// The line the user reads first in the PowerShell window, and the one after the command.
/// Dòng người dùng đọc đầu tiên trong cửa sổ PowerShell, và dòng sau khi lệnh chạy xong.
fn loi_dan(noi: NoiChay, viec: Viec) -> (String, String) {
    let ten = TEN[so_cli(noi)];
    let dong = tr("Done. You can close this window.", "Xong. Bạn có thể đóng cửa sổ này.").to_string();
    match (viec, noi) {
        (Viec::Cai, _) => (
            loi::trf!("Installing {ten} with the official command: {}", "Đang cài {ten} bằng lệnh chính thức: {}", lenh_cai(noi)),
            tr(
                "Finished. If there is no error above, go back to the app and press Sign in. You can close this window.",
                "Đã chạy xong. Nếu phía trên không báo lỗi, hãy quay lại ứng dụng và bấm Đăng nhập. Bạn có thể đóng cửa sổ này.",
            )
            .to_string(),
        ),
        (Viec::DangNhap, NoiChay::ClaudeCode) => (
            tr("Signing in to Claude Code: finish in the browser page that opens, then come back here.", "Đăng nhập Claude Code: làm tiếp ở trang trình duyệt vừa mở, rồi quay lại đây.").to_string(),
            dong,
        ),
        (Viec::DangNhap, NoiChay::Antigravity) => (
            tr(
                "Starting agy. On its first run it opens the browser to sign in with your Google account. When agy shows its prompt you are signed in: type /exit or close this window.",
                "Đang mở agy. Ở lần chạy đầu nó mở trình duyệt để đăng nhập tài khoản Google. Khi agy hiện ô nhập là đã đăng nhập xong: gõ /exit hoặc đóng cửa sổ này.",
            )
            .to_string(),
            dong,
        ),
        (Viec::CapNhat, _) => (loi::trf!("Updating {ten}…", "Đang cập nhật {ten}…"), dong),
    }
}

/// The whole PowerShell script of one job, or `None` when the job needs the program and it is
/// not installed. Uses single quotes only (it travels inside one double-quoted argument).
/// Toàn bộ đoạn PowerShell của một việc, hoặc `None` khi việc đó cần chương trình mà chưa cài.
/// Chỉ dùng nháy đơn (nó đi trong một đối số bọc nháy kép).
pub fn dong_lenh(noi: NoiChay, viec: Viec, ct: Option<&ChuongTrinh>) -> Option<String> {
    let chinh = match viec {
        Viec::Cai => lenh_cai(noi).to_string(),
        Viec::DangNhap => goi(ct?, doi_so_dang_nhap(noi)),
        Viec::CapNhat => goi(ct?, &["update"]),
    };
    let (dau, cuoi) = loi_dan(noi, viec);
    let tieu_de = format!("{} · {}", TEN[so_cli(noi)], tr("File Manager", "Quản lý tệp"));
    let lenh = format!(
        "$Host.UI.RawUI.WindowTitle = {}; Write-Host {} -ForegroundColor Cyan; Write-Host ''; {chinh}; Write-Host ''; Write-Host {} -ForegroundColor Cyan",
        nhay(&tieu_de),
        nhay(&dau),
        nhay(&cuoi)
    );
    // A double quote would end the argument early; no path or text here can hold one.
    // Một dấu nháy kép sẽ kết thúc đối số sớm; không đường dẫn hay câu chữ nào ở đây chứa được nó.
    (!lenh.contains('"')).then_some(lenh)
}

/// A process started in its own console window.
/// Một tiến trình được mở trong cửa sổ dòng lệnh riêng.
struct TienTrinh(windows_sys::Win32::Foundation::HANDLE);

// The handle is only waited on and closed, from one thread at a time.
// Handle chỉ được chờ và đóng, mỗi lúc từ một luồng.
unsafe impl Send for TienTrinh {}

impl TienTrinh {
    fn da_thoat(&self) -> bool {
        use windows_sys::Win32::Foundation::WAIT_TIMEOUT;
        use windows_sys::Win32::System::Threading::WaitForSingleObject;
        // SAFETY: the handle is a live process handle owned by this value.
        // SAFETY: handle là handle tiến trình còn sống do giá trị này giữ.
        unsafe { WaitForSingleObject(self.0, 0) != WAIT_TIMEOUT }
    }
}

impl Drop for TienTrinh {
    fn drop(&mut self) {
        // SAFETY: closes the handle this value owns, once.
        // SAFETY: đóng handle do giá trị này giữ, một lần.
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

/// Opens Windows PowerShell in a new console window running `lenh`, the window staying open
/// afterwards so the result can be read. `CreateProcessW` is called directly: the child must
/// get the new console's own input and output, never handles inherited from this process.
/// Mở Windows PowerShell trong một cửa sổ dòng lệnh mới chạy `lenh`, xong vẫn để cửa sổ mở cho
/// người dùng đọc kết quả. Gọi thẳng `CreateProcessW`: tiến trình con phải dùng đầu vào, đầu ra
/// của chính cửa sổ mới, không bao giờ là handle thừa hưởng từ tiến trình này.
fn mo_terminal(lenh: &str, giu_mo: bool) -> Result<TienTrinh, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{CreateProcessW, CREATE_NEW_CONSOLE, CREATE_UNICODE_ENVIRONMENT, PROCESS_INFORMATION, STARTUPINFOW};
    let goc = std::env::var_os("SystemRoot").map(std::path::PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
    let exe = goc.join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe");
    if !exe.is_file() {
        return Err(loi::trf!("{} is missing", "thiếu {}", exe.display()));
    }
    let rong = |s: &std::ffi::OsStr| s.encode_wide().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let mut dong = rong(std::ffi::OsStr::new(&format!("\"{}\" -NoLogo{} -Command \"{lenh}\"", exe.display(), if giu_mo { " -NoExit" } else { "" })));
    let exe_rong = rong(exe.as_os_str());
    let nha = rong(loi::he_thong::thu_muc_nha().as_os_str());
    // SAFETY: every pointer is a NUL-terminated buffer that outlives the call; the two structs
    // are plain data, zeroed as the API expects, with `cb` set.
    // SAFETY: mọi con trỏ là vùng đệm kết thúc bằng NUL sống lâu hơn lời gọi; hai cấu trúc là
    // dữ liệu thuần, để 0 như API yêu cầu, có đặt `cb`.
    unsafe {
        let mut si: STARTUPINFOW = std::mem::zeroed();
        si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
        let ok = CreateProcessW(
            exe_rong.as_ptr(),
            dong.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            CREATE_NEW_CONSOLE | CREATE_UNICODE_ENVIRONMENT,
            std::ptr::null(),
            nha.as_ptr(),
            &si,
            &mut pi,
        );
        if ok == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        CloseHandle(pi.hThread);
        Ok(TienTrinh(pi.hProcess))
    }
}

/// Test scripts only (hidden desktop): runs `lenh` the way the cards do, except that the window
/// closes by itself, and tells whether PowerShell finished within 20 seconds.
/// Chỉ cho kịch bản thử (màn hình ẩn): chạy `lenh` đúng như các thẻ, chỉ khác là cửa sổ tự đóng,
/// và cho biết PowerShell có xong trong 20 giây không.
pub fn thu_terminal(lenh: &str) -> Result<bool, String> {
    let tt = mo_terminal(lenh, false)?;
    let han = Instant::now() + Duration::from_secs(20);
    while !tt.da_thoat() && Instant::now() < han {
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(tt.da_thoat())
}

/// Runs one job of a card in a visible PowerShell window and watches for its result (the way
/// to sign in when the background command does not get through).
/// Chạy một việc của thẻ trong cửa sổ PowerShell nhìn thấy và theo dõi kết quả (cách đăng nhập
/// khi lệnh chạy ngầm không qua được).
fn chay_cua_so(noi: NoiChay, viec: Viec) {
    let i = so_cli(noi);
    let (cho, ct, da_dang_nhap_truoc) = TT.with(|t| {
        let t = t.borrow();
        (t[i].cho || t[i].viec_ngam.as_ref().is_some_and(|v| v.con_song()), t[i].ct.clone().filter(|_| !t[i].gia_thieu), t[i].dang_nhap == Some(true))
    });
    if cho {
        bao(tr("A command of this CLI is still running. Wait for it or press Stop.", "Một lệnh của CLI này còn đang chạy. Hãy chờ nó xong hoặc bấm Dừng."));
        return;
    }
    if viec == Viec::Cai && ct.is_some() {
        bao(&loi::trf!("{} is already installed.", "{} đã được cài rồi.", TEN[i]));
        do_lai(true);
        return;
    }
    let Some(lenh) = dong_lenh(noi, viec, ct.as_ref()) else {
        bao(&loi::trf!("{} isn't installed yet. Press Install first.", "Chưa cài {}. Hãy bấm Cài đặt trước.", TEN[i]));
        return;
    };
    if che_do::la_tu_dong() {
        println!("[cai_cli] {:?} {}: {}", viec, TEN[i], lenh.replace(&loi::he_thong::thu_muc_nha().to_string_lossy().into_owned(), "~"));
        return;
    }
    let tien_trinh = match mo_terminal(&lenh, true) {
        Ok(t) => t,
        Err(e) => {
            bao(&loi::trf!("Couldn't open PowerShell: {}", "Không mở được PowerShell: {}", e));
            return;
        }
    };
    TT.with(|t| t.borrow_mut()[i].cho = true);
    ve();
    // Signing in again while signed in: the state cannot tell when it is done, wait for the window.
    // Đăng nhập lại khi đang đăng nhập: trạng thái không cho biết lúc nào xong, nên chờ cửa sổ.
    let hoi_dang_nhap = viec == Viec::DangNhap && noi == NoiChay::ClaudeCode && !da_dang_nhap_truoc;
    std::thread::spawn(move || {
        let han = Instant::now() + HAN_THEO_DOI;
        let mut dem = 0u32;
        let thay = loop {
            std::thread::sleep(Duration::from_secs(2));
            dem += 1;
            let het = tien_trinh.da_thoat();
            let thay = match viec {
                Viec::Cai => tim(noi).is_some(),
                // A hidden run every 6 seconds, and once more when the window closes.
                // Một lần chạy ẩn mỗi 6 giây, và thêm một lần khi cửa sổ đóng.
                Viec::DangNhap if hoi_dang_nhap && (dem % 3 == 0 || het) => tim(noi).and_then(|c| da_dang_nhap(noi, &c)) == Some(true),
                _ => false,
            };
            if thay || het || Instant::now() > han {
                break thay;
            }
        };
        // Looked up here, off the UI thread (a PATH entry may be a slow network folder).
        // Tìm ở đây, ngoài luồng giao diện (một mục trong PATH có thể là thư mục mạng chậm).
        let ct = [tim(NoiChay::ClaudeCode), tim(NoiChay::Antigravity)];
        let _ = slint::invoke_from_event_loop(move || xong(noi, viec, thay, ct));
    });
}

/// The watched window finished (or what it was opened for is visible on disk).
/// Cửa sổ đang theo dõi đã xong (hoặc việc nó làm đã thấy được trên đĩa).
fn xong(noi: NoiChay, viec: Viec, thay: bool, ct: [Option<ChuongTrinh>; 2]) {
    let i = so_cli(noi);
    // The pane learns about the programs first, so switching to a CLI installed a moment ago
    // does not report it as missing.
    // Khung biết về các chương trình trước, để việc chuyển sang CLI vừa cài không báo là chưa có.
    let ct: Vec<Option<ChuongTrinh>> = TT.with(|t| {
        let mut t = t.borrow_mut();
        t[i].cho = false;
        for (o, c) in t.iter_mut().zip(ct) {
            o.ct = c.filter(|_| !o.gia_thieu);
        }
        t.iter().map(|x| x.ct.clone()).collect()
    });
    agent_gd::dat_chuong_trinh(ct[0].clone(), ct[1].clone());
    match (viec, thay) {
        (Viec::Cai, true) => {
            // First CLI on a PC that had none: the pane starts using it.
            // CLI đầu tiên trên máy chưa có cái nào: khung bắt đầu dùng nó.
            if agent_gd::dang_chon() == 2 {
                if let Some(ui) = ui() {
                    cai_dat::doi(&ui, "agent_lon", i as i32);
                }
            }
            bao(&loi::trf!("{} is installed. Next step: press Sign in.", "Đã cài {}. Bước tiếp theo: bấm Đăng nhập.", TEN[i]));
        }
        (Viec::Cai, false) => bao(&loi::trf!(
            "{} still wasn't found. Read the PowerShell window, then press Refresh.",
            "Vẫn chưa thấy {}. Hãy đọc cửa sổ PowerShell, rồi bấm Làm mới.",
            TEN[i]
        )),
        (Viec::DangNhap, true) => bao(&loi::trf!("{} is signed in.", "{} đã đăng nhập.", TEN[i])),
        _ => {}
    }
    do_lai(true);
}

/// Opens the CLI's own settings file in Notepad.
/// Mở tệp cài đặt của chính CLI bằng Notepad.
fn mo_tep(noi: NoiChay) {
    let tep = tep_cai_dat(noi, &loi::he_thong::thu_muc_nha());
    if !tep.is_file() {
        bao(&loi::trf!(
            "{} doesn't exist yet. The CLI creates it the first time you change one of its settings.",
            "Chưa có {}. CLI tạo tệp này khi bạn đổi một cài đặt của nó lần đầu.",
            duong_hien(&tep)
        ));
        return;
    }
    if che_do::la_tu_dong() {
        println!("[cai_cli] tep {}", duong_hien(&tep));
        return;
    }
    if let Err(e) = std::process::Command::new("notepad.exe").arg(&tep).spawn() {
        bao(&loi::trf!("Couldn't open {}: {}", "Không mở được {}: {}", duong_hien(&tep), e));
    }
}

fn lenh(viec: &str, cli: i32) {
    let Some(&noi) = usize::try_from(cli).ok().and_then(|i| CAC_NOI.get(i)) else { return };
    match viec {
        "do" => do_lai(false),
        "do_lai" => do_lai(true),
        "mo_cai_dat" => {
            if let Some(ui) = ui() {
                let gd = ui.global::<GD>();
                gd.set_nhom_cai_dat(NHOM_AGENT);
                gd.invoke_mo_trang_cai_dat();
            }
        }
        "tep" => mo_tep(noi),
        "cai" => chay_ngam(noi, Viec::Cai),
        "dang_nhap" => chay_ngam(noi, Viec::DangNhap),
        "cap_nhat" => chay_ngam(noi, Viec::CapNhat),
        "dung" => dung_viec(so_cli(noi)),
        "an_nhat_ky" => an_nhat_ky(so_cli(noi)),
        "mo_lien_ket" => mo_lien_ket(so_cli(noi)),
        "terminal" => chay_cua_so(noi, Viec::DangNhap),
        khac => eprintln!("Không biết lệnh CLI «{khac}»"),
    }
}

/// The model of one CLI was chosen on its card, or typed there (empty: the CLI's default).
/// Vừa chọn mô hình của một CLI trên thẻ của nó, hoặc gõ tên tại đó (rỗng: mặc định của CLI).
fn dat_mo_hinh(cli: i32, ten: &str) {
    let Some(i) = usize::try_from(cli).ok().filter(|i| *i < CAC_NOI.len()) else { return };
    let ten = ten.trim();
    let moi = if ten.is_empty() { Some(String::new()) } else { agent_gd::ten_mo_hinh_hop_le(ten) };
    let Some(moi) = moi else {
        bao(tr(
            "That isn't a model name: use one word of letters, digits and - _ . : / @ [ ].",
            "Đó không phải tên mô hình: chỉ dùng một từ gồm chữ, số và - _ . : / @ [ ].",
        ));
        return;
    };
    if agent_gd::lua_chon(i).0 == moi {
        return;
    }
    agent_gd::doi_mo_hinh_rieng(i, &moi);
    cai_dat::luu(KHOA_MO_HINH[i], &moi);
    ve();
    if moi.is_empty() {
        bao(&loi::trf!("{} will use its own default model from the next prompt.", "{} sẽ dùng mô hình mặc định của chính nó từ câu gửi tiếp theo.", TEN[i]));
    } else {
        bao(&loi::trf!("{} will use the model {} from the next prompt.", "{} sẽ dùng mô hình {} từ câu gửi tiếp theo.", TEN[i], moi));
    }
}

/// The reasoning level of one CLI was chosen on its card (0: the CLI's default, 1 low … 5 max).
/// Vừa chọn mức suy luận của một CLI trên thẻ của nó (0: mặc định của CLI, 1 low … 5 max).
fn dat_no_luc(cli: i32, muc: i32) {
    let Some(i) = usize::try_from(cli).ok().filter(|i| *i < CAC_NOI.len()) else { return };
    let muc = muc.clamp(0, NO_LUC.len() as i32);
    if agent_gd::lua_chon(i).1 == muc {
        return;
    }
    agent_gd::doi_no_luc(i, muc);
    cai_dat::luu(KHOA_NO_LUC[i], if muc == 0 { "mac_dinh" } else { NO_LUC[muc as usize - 1] });
    ve();
}

#[cfg(test)]
mod kiem_thu {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn dong_lenh_goi_bang_duong_dan_day_du() {
        let ct = ChuongTrinh::don(PathBuf::from(r"C:\Users\O'Neil\.local\bin\claude.exe"));
        let l = dong_lenh(NoiChay::ClaudeCode, Viec::DangNhap, Some(&ct)).unwrap();
        // The quote in the path is doubled; the call uses the full path, not PATH.
        // Dấu nháy trong đường dẫn được viết đôi; lời gọi dùng đường dẫn đầy đủ, không qua PATH.
        assert!(l.contains(r"& 'C:\Users\O''Neil\.local\bin\claude.exe' 'auth' 'login';"), "{l}");
        assert!(!l.contains('"'));
        let npm = ChuongTrinh { exe: PathBuf::from(r"C:\n\node.exe"), dau: vec![r"C:\n\cli.js".into()] };
        let l = dong_lenh(NoiChay::ClaudeCode, Viec::CapNhat, Some(&npm)).unwrap();
        assert!(l.contains(r"& 'C:\n\node.exe' 'C:\n\cli.js' 'update';"), "{l}");
        let agy = ChuongTrinh::don(PathBuf::from(r"C:\a\agy.exe"));
        assert!(dong_lenh(NoiChay::Antigravity, Viec::DangNhap, Some(&agy)).unwrap().contains(r"& 'C:\a\agy.exe';"));
    }

    #[test]
    fn cai_khong_can_chuong_trinh_con_lai_thi_can() {
        for noi in CAC_NOI {
            let l = dong_lenh(noi, Viec::Cai, None).unwrap();
            assert!(l.contains(&format!("; {}; ", lenh_cai(noi))), "{l}");
            for viec in [Viec::DangNhap, Viec::CapNhat] {
                assert_eq!(dong_lenh(noi, viec, None), None);
            }
        }
    }

    fn thong_tin_mau() -> ThongTin {
        let mo_hinh = |ma: &str, ten: &str, that: &str, no_luc: &[&str]| thong_tin::MoHinh {
            ma: ma.into(),
            ten: ten.into(),
            mo_ta: String::new(),
            that: that.into(),
            no_luc: no_luc.iter().map(|s| s.to_string()).collect(),
            khong_no_luc: ma == "dieu-phoi",
        };
        ThongTin {
            mo_hinh: vec![
                mo_hinh("default", "Default", "lon-2", &["low", "medium", "high", "xhigh", "max"]),
                mo_hinh("vua", "Vừa 2", "vua-2", &["low", "medium", "high"]),
                mo_hinh("nho", "nho", "nho-1", &[]),
                mo_hinh("dieu-phoi", "Điều phối", "", &[]),
            ],
            ..ThongTin::default()
        }
    }

    #[test]
    fn muc_gui_ha_xuong_muc_mo_hinh_nhan() {
        let tt = thong_tin_mau();
        // 0 is the CLI's default: nothing is sent, whatever the model.
        // 0 là mặc định của CLI: không gửi gì, bất kể mô hình nào.
        assert_eq!(muc_gui(&tt, "vua", 0), None);
        assert_eq!(muc_gui(&tt, "", 5), Some("max"));
        // xhigh on a model that stops at high: the nearest lower level.
        // xhigh trên mô hình chỉ tới high: lấy mức thấp hơn gần nhất.
        assert_eq!(muc_gui(&tt, "vua", 4), Some("high"));
        assert_eq!(muc_gui(&tt, "vua", 2), Some("medium"));
        // The CLI listed no level for the model, or does not know the model: sent as chosen.
        // CLI không liệt kê mức cho mô hình, hoặc không biết mô hình: gửi đúng mức đã chọn.
        assert_eq!(muc_gui(&tt, "nho", 4), Some("xhigh"));
        assert_eq!(muc_gui(&tt, "ten-la", 5), Some("max"));
        assert_eq!(muc_gui(&ThongTin::default(), "", 3), Some("high"));
        assert_eq!(muc_gui(&tt, "vua", 9), None);
        // A model that takes no level (agy's orchestrator): nothing is sent.
        // Mô hình không nhận mức (orchestrator của agy): không gửi gì.
        assert_eq!(muc_gui(&tt, "dieu-phoi", 4), None);
    }

    #[test]
    fn ten_mo_hinh_tren_the() {
        let mut tt = thong_tin_mau();
        assert_eq!(ten_mo_hinh(&tt, "vua"), "Vừa 2 (vua)");
        assert_eq!(ten_mo_hinh(&tt, "nho"), "nho");
        assert_eq!(ten_mo_hinh(&tt, "ten-la"), "ten-la");
        // The CLI's default: named after what the CLI resolves it to, or after its own setting.
        // Mặc định của CLI: gọi theo mô hình mà CLI quy về, hoặc theo cài đặt của chính nó.
        assert!(ten_mo_hinh(&tt, "").ends_with(": lon-2"), "{}", ten_mo_hinh(&tt, ""));
        tt.mo_hinh_cai_dat = "vua".into();
        assert!(ten_mo_hinh(&tt, "").ends_with(": Vừa 2 (vua)"), "{}", ten_mo_hinh(&tt, ""));
        assert!(!ten_mo_hinh(&ThongTin::default(), "").contains(':'));
    }

    #[test]
    fn han_muc_tren_the() {
        let h = hang_han_muc(&HanMuc { ky: KyHan::Tuan, pham_vi: "Mẫu Lớn".into(), con_lai: 0.058, dat_lai: None });
        assert!(h.ten.ends_with(" · Mẫu Lớn"), "{}", h.ten);
        assert!(h.chu.contains("6%") && !h.chu.contains('·'), "{}", h.chu);
        assert!((h.con_lai - 0.058).abs() < 1e-6);
        let h = hang_han_muc(&HanMuc { ky: KyHan::NamGio, pham_vi: String::new(), con_lai: 1.0, dat_lai: Some(1_900_000_000) });
        assert!(!h.ten.contains('·'), "{}", h.ten);
        assert!(h.chu.contains("100%") && h.chu.contains('·'), "{}", h.chu);
    }

    #[test]
    fn lenh_ngam_cua_tung_viec() {
        let ct = ChuongTrinh { exe: PathBuf::from(r"C:\n\node.exe"), dau: vec![r"C:\n\cli.js".into()] };
        let (exe, ds, hien) = lenh_ngam(NoiChay::ClaudeCode, Viec::DangNhap, Some(&ct)).unwrap();
        assert_eq!(exe, ct.exe);
        assert_eq!(ds, [r"C:\n\cli.js", "auth", "login"].map(OsString::from));
        assert_eq!(hien, "claude auth login");
        let (_, ds, hien) = lenh_ngam(NoiChay::Antigravity, Viec::DangNhap, Some(&ct)).unwrap();
        assert_eq!(ds[1..], ["acp", "--login"].map(OsString::from));
        assert_eq!(hien, "agy acp --login");
        assert_eq!(lenh_ngam(NoiChay::Antigravity, Viec::CapNhat, Some(&ct)).unwrap().2, "agy update");
        for noi in CAC_NOI {
            // Installing needs no CLI: hidden PowerShell runs the official command.
            // Cài thì không cần CLI: PowerShell ẩn chạy lệnh chính thức.
            let (exe, ds, hien) = lenh_ngam(noi, Viec::Cai, None).unwrap();
            assert!(exe.ends_with("powershell.exe"));
            assert!(ds.iter().any(|d| d == "-NonInteractive"));
            assert!(ds.last().unwrap().to_string_lossy().ends_with(lenh_cai(noi)));
            assert_eq!(hien, lenh_cai(noi));
            for viec in [Viec::DangNhap, Viec::CapNhat] {
                assert!(lenh_ngam(noi, viec, None).is_none());
            }
        }
    }

    #[test]
    fn muc_da_tinh_doc_lai_duoc() {
        assert_eq!(doc_muc_da_tinh("vua:4:high"), Some(("vua".into(), 4, "high".into())));
        assert_eq!(doc_muc_da_tinh(":5:max"), Some((String::new(), 5, "max".into())));
        // A model name may hold colons: the two last fields are split off from the right.
        // Tên mô hình có thể chứa dấu hai chấm: hai trường cuối được tách từ bên phải.
        assert_eq!(doc_muc_da_tinh("a:b[1m]:2:medium"), Some(("a:b[1m]".into(), 2, "medium".into())));
        assert_eq!(doc_muc_da_tinh(""), None);
        assert_eq!(doc_muc_da_tinh("vua:4:rat-cao"), None);
        assert_eq!(doc_muc_da_tinh("vua:x:high"), None);
    }

    #[test]
    fn chu_tren_the() {
        let mut t = TinhTrang::default();
        let (dau, duoi) = chu_the(NoiChay::ClaudeCode, &t);
        assert!(duoi.ends_with(lenh_cai(NoiChay::ClaudeCode)), "{duoi}");
        assert!(!dau.is_empty());
        t.ct = Some(ChuongTrinh::don(PathBuf::from(r"X:\bin\claude.exe")));
        t.ban = Some("2.1.337".into());
        t.dang_nhap = Some(true);
        let (dau, duoi) = chu_the(NoiChay::ClaudeCode, &t);
        assert!(dau.contains("2.1.337"), "{dau}");
        assert_eq!(duoi, r"X:\bin\claude.exe");
        t.dang_nhap = Some(false);
        assert!(chu_the(NoiChay::ClaudeCode, &t).1.contains('\n'));
        t.gia_thieu = true;
        assert!(chu_the(NoiChay::ClaudeCode, &t).1.ends_with(lenh_cai(NoiChay::ClaudeCode)));
    }
}
