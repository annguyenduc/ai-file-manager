//! What the two CLIs tell about themselves without running a turn (nothing is charged): the
//! signed-in account, the models they offer with the reasoning levels each accepts, how much of
//! the plan is left, and the model named in their own settings.
//!
//! - Claude Code 2.1.337: one hidden `claude -p` stream-json process that is sent three control
//!   requests and no prompt (`initialize`, `get_usage`, `get_settings`). `initialize` is the
//!   Agent SDK's documented handshake; the other two are what the CLI's own `/usage` and
//!   `/status` screens use and are not documented, so every field is optional here and a missing
//!   answer only leaves that part of the card empty.
//! - Antigravity CLI 1.5.25: `agy models` (one `id<TAB>name` per line) and `agy usage --json`.
//!
//! Những gì hai CLI tự cho biết mà không chạy lượt nào (không tốn lượt dùng): tài khoản đang đăng
//! nhập, các mô hình kèm mức suy luận từng mô hình nhận, hạn mức còn lại, và mô hình ghi trong
//! cài đặt của chính CLI.
//!
//! - Claude Code 2.1.337: một tiến trình `claude -p` stream-json ẩn, được gửi ba yêu cầu điều
//!   khiển và không có lời nhắn nào (`initialize`, `get_usage`, `get_settings`). `initialize` là
//!   bước bắt tay có trong tài liệu Agent SDK; hai yêu cầu kia là thứ màn hình `/usage` và
//!   `/status` của chính CLI dùng, không có trong tài liệu, nên mọi trường ở đây đều tuỳ có và
//!   thiếu câu trả lời thì chỉ phần đó của thẻ để trống.
//! - Antigravity CLI 1.5.25: `agy models` (mỗi dòng một `mã<TAB>tên`) và `agy usage --json`.

use crate::noi_chay::{chay_an, chay_an_vao, da_dang_nhap, tep_cai_dat, ChuongTrinh, NoiChay, NO_LUC};
use serde_json::Value;
use std::path::Path;

/// One model a CLI offers.
/// Một mô hình CLI cho chọn.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MoHinh {
    /// What goes after `--model`.
    /// Chữ đứng sau `--model`.
    pub ma: String,
    pub ten: String,
    pub mo_ta: String,
    /// Full model id behind an alias (Claude Code: `opus` → `claude-opus-5-5`); empty when the same.
    /// Mã đầy đủ đứng sau một bí danh (Claude Code: `opus` → `claude-opus-5-5`); rỗng khi trùng.
    pub that: String,
    /// Reasoning levels the model accepts, as [`NO_LUC`] spells them; empty: not known.
    /// Các mức suy luận mô hình nhận, viết như [`NO_LUC`]; rỗng: không biết.
    pub no_luc: Vec<String>,
    /// The CLI refuses `--effort` for this model (Antigravity: a model listed without levels).
    /// CLI từ chối `--effort` với mô hình này (Antigravity: mô hình được liệt kê không kèm mức).
    pub khong_no_luc: bool,
}

/// Window of a usage limit.
/// Kỳ của một hạn mức.
#[derive(Debug, Clone, PartialEq)]
pub enum KyHan {
    NamGio,
    Tuan,
    Khac(String),
}

/// One usage limit: how much is left and when it starts over.
/// Một hạn mức: còn lại bao nhiêu và khi nào tính lại.
#[derive(Debug, Clone, PartialEq)]
pub struct HanMuc {
    pub ky: KyHan,
    /// What the limit covers ("Fable", "Gemini Models"); empty: everything.
    /// Phạm vi của hạn mức ("Fable", "Gemini Models"); rỗng: mọi thứ.
    pub pham_vi: String,
    /// Share still available, 0..1.
    /// Phần còn dùng được, 0..1.
    pub con_lai: f32,
    /// When it resets (seconds since 1970, UTC); `None`: not running or not told.
    /// Lúc tính lại (giây từ 1970, UTC); `None`: chưa chạy hoặc không cho biết.
    pub dat_lai: Option<i64>,
}

/// Everything read from one CLI.
/// Mọi thứ đọc được từ một CLI.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ThongTin {
    pub dang_nhap: Option<bool>,
    pub tai_khoan: String,
    pub goi: String,
    pub mo_hinh: Vec<MoHinh>,
    pub han_muc: Vec<HanMuc>,
    /// Model and reasoning level in the CLI's own settings (what "the CLI's default" means).
    /// Mô hình và mức suy luận trong cài đặt của chính CLI (nghĩa của "mặc định của CLI").
    pub mo_hinh_cai_dat: String,
    pub no_luc_cai_dat: String,
}

impl ThongTin {
    /// The model with this `--model` text (an alias or a full id).
    /// Mô hình ứng với chữ `--model` này (bí danh hoặc mã đầy đủ).
    pub fn tim_mo_hinh(&self, ma: &str) -> Option<&MoHinh> {
        let ma = ma.trim();
        let tim = |ma: &str| self.mo_hinh.iter().find(|m| m.ma.eq_ignore_ascii_case(ma)).or_else(|| self.mo_hinh.iter().find(|m| !m.that.is_empty() && m.that.eq_ignore_ascii_case(ma)));
        // An Antigravity id with its level on the end (`claude-opus-5-5-medium`, saved by an
        // older version) stands for the model it was split from.
        // Mã Antigravity có mức ở cuối (`claude-opus-5-5-medium`, do bản cũ lưu) ứng với mô hình
        // được tách ra từ nó.
        tim(ma).or_else(|| tach_muc(ma).1.and_then(|_| tim(tach_muc(ma).0)))
    }
}

/// An Antigravity model id split into the model and the reasoning level on its end:
/// `claude-opus-5-5-medium` → (`claude-opus-5-5`, Some("medium")); no level → (the id, None).
/// Tách mã mô hình Antigravity thành mô hình và mức suy luận ở cuối:
/// `claude-opus-5-5-medium` → (`claude-opus-5-5`, Some("medium")); không có mức → (mã đó, None).
pub fn tach_muc(ma: &str) -> (&str, Option<&'static str>) {
    for muc in NO_LUC {
        if let Some(goc) = ma.strip_suffix(muc).and_then(|g| g.strip_suffix('-')).filter(|g| !g.is_empty()) {
            return (goc, Some(muc));
        }
    }
    (ma, None)
}

fn chu(v: &Value) -> String {
    v.as_str().unwrap_or_default().trim().to_string()
}

/// "2026-12-14T07:00:00.158468+00:00" / "2026-12-13T02:11:59Z" as seconds since 1970 (UTC).
/// "2026-12-14T07:00:00.158468+00:00" / "2026-12-13T02:11:59Z" thành giây từ 1970 (UTC).
pub fn doc_gio_iso(s: &str) -> Option<i64> {
    let (ngay, gio) = s.trim().split_once('T')?;
    let mut p = ngay.split('-').map(|x| x.parse::<i64>().ok());
    let (nam, thang, ngay) = (p.next()??, p.next()??, p.next()??);
    let (gio, lech) = match gio.strip_suffix(['Z', 'z']) {
        Some(g) => (g, 0),
        None => match gio.rfind(['+', '-']) {
            Some(i) => {
                let (g, mui) = gio.split_at(i);
                let dau = if mui.starts_with('-') { -1 } else { 1 };
                let mut q = mui[1..].split(':').map(|x| x.parse::<i64>().ok());
                (g, dau * (q.next()?? * 3600 + q.next().flatten().unwrap_or(0) * 60))
            }
            None => (gio, 0),
        },
    };
    let mut q = gio.split(':');
    let h = q.next()?.parse::<i64>().ok()?;
    let phut = q.next()?.parse::<i64>().ok()?;
    let giay = q.next().and_then(|x| x.split('.').next()).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
    if !(1..=12).contains(&thang) || !(1..=31).contains(&ngay) || !(0..24).contains(&h) || !(0..60).contains(&phut) {
        return None;
    }
    // Days from the civil date (proleptic Gregorian calendar).
    // Số ngày tính từ ngày dương lịch.
    let y = if thang <= 2 { nam - 1 } else { nam };
    let ky = y.div_euclid(400);
    let nam_trong_ky = y - ky * 400;
    let ngay_trong_nam = (153 * (thang + if thang > 2 { -3 } else { 9 }) + 2) / 5 + ngay - 1;
    let ngay_trong_ky = nam_trong_ky * 365 + nam_trong_ky / 4 - nam_trong_ky / 100 + ngay_trong_nam;
    Some((ky * 146_097 + ngay_trong_ky - 719_468) * 86_400 + h * 3600 + phut * 60 + giay - lech)
}

/// Reset time of a limit; the year 1970 means the window has not started.
/// Lúc tính lại của một hạn mức; năm 1970 nghĩa là kỳ chưa bắt đầu.
fn gio_dat_lai(v: &Value) -> Option<i64> {
    doc_gio_iso(v.as_str()?).filter(|g| *g > 86_400)
}

// ---------------------------------------------------------------- Claude Code

/// The three control requests, one JSON per line.
/// Ba yêu cầu điều khiển, mỗi dòng một JSON.
pub const HOI_CLAUDE: &str = "{\"type\":\"control_request\",\"request_id\":\"qlt-1\",\"request\":{\"subtype\":\"initialize\"}}\n\
{\"type\":\"control_request\",\"request_id\":\"qlt-2\",\"request\":{\"subtype\":\"get_usage\"}}\n\
{\"type\":\"control_request\",\"request_id\":\"qlt-3\",\"request\":{\"subtype\":\"get_settings\"}}\n";

/// Flags of that hidden process: no prompt, no MCP servers, nothing saved to the session history,
/// only the user's own settings (so "default" is the user's default, not a project's).
/// Cờ của tiến trình ẩn đó: không lời nhắn, không máy chủ MCP, không lưu gì vào lịch sử phiên,
/// chỉ cài đặt của chính người dùng (để "mặc định" là mặc định của người dùng, không phải của dự án).
pub const CO_HOI_CLAUDE: [&str; 10] =
    ["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--no-session-persistence", "--strict-mcp-config", "--setting-sources", "user"];

/// Reads the answers of [`HOI_CLAUDE`] out of everything the process printed.
/// Đọc các câu trả lời của [`HOI_CLAUDE`] trong mọi thứ tiến trình đã in.
pub fn doc_claude(ra: &str) -> ThongTin {
    let mut tt = ThongTin::default();
    for dong in ra.lines() {
        let Ok(v) = serde_json::from_str::<Value>(dong.trim()) else { continue };
        if v["type"] != "control_response" || v["response"]["subtype"] != "success" {
            continue;
        }
        let than = &v["response"]["response"];
        match v["response"]["request_id"].as_str() {
            Some("qlt-1") => doc_khoi_tao(than, &mut tt),
            Some("qlt-2") => tt.han_muc = doc_han_muc_claude(than),
            Some("qlt-3") => {
                tt.mo_hinh_cai_dat = chu(&than["effective"]["model"]);
                tt.no_luc_cai_dat = chu(&than["effective"]["effortLevel"]);
            }
            _ => {}
        }
        // The settings name a level per model: take the one of the model in use.
        // Cài đặt ghi mức theo từng mô hình: lấy mức của mô hình đang dùng.
        if tt.no_luc_cai_dat.is_empty() && v["response"]["request_id"] == "qlt-3" {
            let ma = if tt.mo_hinh_cai_dat.is_empty() { "default" } else { tt.mo_hinh_cai_dat.as_str() };
            let that = tt.tim_mo_hinh(ma).map(|m| if m.that.is_empty() { m.ma.clone() } else { m.that.clone() }).unwrap_or_else(|| ma.to_string());
            tt.no_luc_cai_dat = chu(&than["effective"]["modelSettings"][that.as_str()]["effortLevel"]);
        }
    }
    tt
}

fn doc_khoi_tao(than: &Value, tt: &mut ThongTin) {
    tt.tai_khoan = chu(&than["account"]["email"]);
    tt.goi = chu(&than["account"]["subscriptionType"]);
    tt.mo_hinh = than["models"]
        .as_array()
        .map(|ds| {
            ds.iter()
                .filter_map(|m| {
                    let ma = chu(&m["value"]);
                    let that = chu(&m["resolvedModel"]);
                    (!ma.is_empty()).then(|| MoHinh {
                        ten: Some(chu(&m["displayName"])).filter(|t| !t.is_empty()).unwrap_or_else(|| ma.clone()),
                        mo_ta: chu(&m["description"]),
                        that: if that == ma { String::new() } else { that },
                        no_luc: m["supportedEffortLevels"].as_array().map(|l| l.iter().map(chu).filter(|x| NO_LUC.contains(&x.as_str())).collect()).unwrap_or_default(),
                        ma,
                        khong_no_luc: false,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
}

/// `rate_limits` of `get_usage`: the `limits` list when present (weekly, per model…), otherwise
/// the two fixed windows. The CLI reports the share used; the card shows what is left.
/// `rate_limits` của `get_usage`: danh sách `limits` nếu có (tuần, theo mô hình…), không thì hai
/// kỳ cố định. CLI báo phần đã dùng; thẻ hiện phần còn lại.
fn doc_han_muc_claude(than: &Value) -> Vec<HanMuc> {
    let rl = &than["rate_limits"];
    let con = |da_dung: &Value| da_dung.as_f64().map(|p| (1.0 - p / 100.0).clamp(0.0, 1.0) as f32);
    let mut ra = Vec::new();
    if let Some(c) = con(&rl["five_hour"]["utilization"]) {
        ra.push(HanMuc { ky: KyHan::NamGio, pham_vi: String::new(), con_lai: c, dat_lai: gio_dat_lai(&rl["five_hour"]["resets_at"]) });
    }
    match rl["limits"].as_array().filter(|l| !l.is_empty()) {
        Some(ds) => {
            for l in ds {
                let Some(c) = con(&l["percent"]) else { continue };
                let loai = chu(&l["kind"]);
                let nhom = chu(&l["group"]);
                let ky = if nhom == "weekly" || loai.starts_with("weekly") {
                    KyHan::Tuan
                } else if nhom == "session" || loai.contains("five_hour") || loai.starts_with("session") {
                    KyHan::NamGio
                } else {
                    KyHan::Khac(loai.replace('_', " "))
                };
                if ky == KyHan::NamGio && ra.iter().any(|h: &HanMuc| h.ky == KyHan::NamGio) {
                    continue;
                }
                ra.push(HanMuc { ky, pham_vi: chu(&l["scope"]["model"]["display_name"]), con_lai: c, dat_lai: gio_dat_lai(&l["resets_at"]) });
            }
        }
        None => {
            if let Some(c) = con(&rl["seven_day"]["utilization"]) {
                ra.push(HanMuc { ky: KyHan::Tuan, pham_vi: String::new(), con_lai: c, dat_lai: gio_dat_lai(&rl["seven_day"]["resets_at"]) });
            }
        }
    }
    ra
}

/// Asks Claude Code about itself (about six seconds, hidden). Not signed in: only that is told.
/// Hỏi Claude Code về chính nó (khoảng sáu giây, chạy ẩn). Chưa đăng nhập: chỉ báo điều đó.
pub fn hoi_claude(ct: &ChuongTrinh) -> ThongTin {
    let dang_nhap = da_dang_nhap(NoiChay::ClaudeCode, ct);
    if dang_nhap == Some(false) {
        return ThongTin { dang_nhap, ..ThongTin::default() };
    }
    let mut tt = chay_an_vao(ct, &CO_HOI_CLAUDE, HOI_CLAUDE, 40).map(|ra| doc_claude(&ra)).unwrap_or_default();
    tt.dang_nhap = dang_nhap;
    tt
}

// ---------------------------------------------------------------- Antigravity CLI

/// `agy models`: lines of `id<TAB>name`; anything else ("Fetching available models...") is skipped.
/// Since 1.5.29 every reasoning level is its own line (`claude-opus-5-5-low`, `-medium`, …), and
/// agy refuses `--model claude-opus-5-5-medium --effort high`. The levels are folded back into
/// one model (`claude-opus-5-5`, levels low/medium/high), which agy takes with `--effort`; a model
/// listed without levels takes no `--effort` at all.
/// `agy models`: các dòng `mã<TAB>tên`; dòng khác ("Fetching available models...") thì bỏ qua.
/// Từ 1.5.29 mỗi mức suy luận là một dòng riêng (`claude-opus-5-5-low`, `-medium`, …), và agy từ
/// chối `--model claude-opus-5-5-medium --effort high`. Các mức được gộp lại thành một mô hình
/// (`claude-opus-5-5`, các mức low/medium/high), agy nhận mô hình đó kèm `--effort`; mô hình
/// được liệt kê không kèm mức thì không nhận `--effort`.
pub fn doc_mo_hinh_agy(ra: &str) -> Vec<MoHinh> {
    let mut ds: Vec<MoHinh> = Vec::new();
    for d in ra.lines() {
        let Some((ma, ten)) = d.split_once('\t') else { continue };
        let (ma, ten) = (ma.trim(), ten.trim());
        if ma.is_empty() || ma.contains(' ') {
            continue;
        }
        let ten = if ten.is_empty() { ma } else { ten };
        let (goc, muc) = tach_muc(ma);
        let Some(muc) = muc else {
            ds.push(MoHinh { ma: ma.to_string(), ten: ten.to_string(), khong_no_luc: true, ..MoHinh::default() });
            continue;
        };
        // "Claude Opus 5.5 (Medium)" → "Claude Opus 5.5".
        let ten_goc = ten.rsplit_once(" (").filter(|(_, b)| b.ends_with(')')).map_or(ten, |(a, _)| a.trim());
        match ds.iter_mut().find(|m| m.ma == goc) {
            Some(m) => {
                m.khong_no_luc = false;
                if !m.no_luc.iter().any(|x| x == muc) {
                    m.no_luc.push(muc.to_string());
                }
            }
            None => ds.push(MoHinh { ma: goc.to_string(), ten: ten_goc.to_string(), no_luc: vec![muc.to_string()], ..MoHinh::default() }),
        }
    }
    for m in &mut ds {
        m.no_luc.sort_by_key(|x| NO_LUC.iter().position(|n| n == x));
    }
    ds
}

fn ky_agy(cua_so: &str, ten: &str) -> KyHan {
    let c = cua_so.to_lowercase();
    let t = ten.to_lowercase();
    if c == "weekly" || t.contains("weekly") {
        KyHan::Tuan
    } else if c == "5h" || t.contains("five hour") || t.contains("5-hour") {
        KyHan::NamGio
    } else {
        KyHan::Khac(if cua_so.is_empty() { ten.to_string() } else { cua_so.to_string() })
    }
}

/// `agy usage --json`: the structured groups when present, otherwise the tab-separated text
/// (`group<TAB>limit<TAB>32%<TAB>reset time`). `None`: not an answer about quota at all.
/// `agy usage --json`: các nhóm có cấu trúc nếu có, không thì chữ phân cách bằng tab
/// (`nhóm<TAB>hạn mức<TAB>32%<TAB>lúc tính lại`). `None`: không phải câu trả lời về hạn mức.
pub fn doc_han_muc_agy(ra: &str) -> Option<Vec<HanMuc>> {
    let v = ra.lines().filter_map(|d| serde_json::from_str::<Value>(d.trim()).ok()).find(|v| v.get("status").is_some() || v.get("command").is_some())?;
    if v["status"].as_str().is_some_and(|s| s != "SUCCESS") {
        return None;
    }
    if let Some(nhom) = v["command"]["data"]["groups"].as_array() {
        return Some(
            nhom.iter()
                .flat_map(|g| {
                    let pham_vi = chu(&g["name"]);
                    g["buckets"].as_array().cloned().unwrap_or_default().into_iter().filter_map(move |b| {
                        Some(HanMuc {
                            ky: ky_agy(&chu(&b["window"]), &chu(&b["name"])),
                            pham_vi: pham_vi.clone(),
                            con_lai: (b["remaining_fraction"].as_f64()? as f32).clamp(0.0, 1.0),
                            dat_lai: gio_dat_lai(&b["reset_time"]),
                        })
                    })
                })
                .collect(),
        );
    }
    Some(
        v["response"]
            .as_str()?
            .lines()
            .filter_map(|d| {
                let mut o = d.split('\t');
                let (pham_vi, ten, phan) = (o.next()?, o.next()?, o.next()?);
                Some(HanMuc {
                    ky: ky_agy("", ten),
                    pham_vi: pham_vi.trim().to_string(),
                    con_lai: (phan.trim().trim_end_matches('%').parse::<f32>().ok()? / 100.0).clamp(0.0, 1.0),
                    dat_lai: o.next().and_then(|g| doc_gio_iso(g)).filter(|g| *g > 86_400),
                })
            })
            .collect(),
    )
}

/// `"model"` of agy's own `settings.json` (empty when the file or the key is missing).
/// `"model"` trong `settings.json` của chính agy (rỗng khi thiếu tệp hoặc thiếu khoá).
pub fn mo_hinh_cai_dat_agy(nha: &Path) -> String {
    std::fs::read_to_string(tep_cai_dat(NoiChay::Antigravity, nha))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(s.trim_start_matches('\u{feff}')).ok())
        .map(|v| chu(&v["model"]))
        .unwrap_or_default()
}

/// Asks Antigravity CLI about itself (two hidden runs that talk to its server). An answer about
/// quota means it is signed in; a refusal that mentions signing in means it is not.
/// Hỏi Antigravity CLI về chính nó (hai lần chạy ẩn có nói chuyện với máy chủ của nó). Có câu trả
/// lời về hạn mức nghĩa là đã đăng nhập; lời từ chối có nhắc tới đăng nhập nghĩa là chưa.
pub fn hoi_agy(ct: &ChuongTrinh, nha: &Path) -> ThongTin {
    let mut tt = ThongTin { mo_hinh_cai_dat: mo_hinh_cai_dat_agy(nha), ..ThongTin::default() };
    let han = chay_an(ct, &["usage", "--json"], 25);
    match han.as_deref().and_then(doc_han_muc_agy) {
        Some(h) => {
            tt.dang_nhap = Some(true);
            tt.han_muc = h;
        }
        None => {
            let t = han.unwrap_or_default().to_lowercase();
            if ["sign in", "signed in", "log in", "logged in", "authenticat", "login"].iter().any(|k| t.contains(k)) {
                tt.dang_nhap = Some(false);
            }
        }
    }
    if tt.dang_nhap != Some(false) {
        tt.mo_hinh = chay_an(ct, &["models"], 25).map(|ra| doc_mo_hinh_agy(&ra)).unwrap_or_default();
    }
    tt
}

/// Everything one CLI tells about itself.
/// Mọi thứ một CLI tự cho biết.
pub fn hoi(noi: NoiChay, ct: &ChuongTrinh, nha: &Path) -> ThongTin {
    match noi {
        NoiChay::ClaudeCode => hoi_claude(ct),
        NoiChay::Antigravity => hoi_agy(ct, nha),
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn gio_iso() {
        assert_eq!(doc_gio_iso("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(doc_gio_iso("2000-03-01T00:00:00Z"), Some(951_868_800));
        assert_eq!(doc_gio_iso("2026-12-13T02:11:59Z"), Some(1_797_127_919));
        // The same instant written with a zone and fractions.
        // Cùng thời điểm, viết kèm múi giờ và phần lẻ.
        assert_eq!(doc_gio_iso("2026-12-13T09:11:59.158468+07:00"), Some(1_797_127_919));
        assert_eq!(doc_gio_iso("2026-12-12T21:11:59-05:00"), Some(1_797_127_919));
        assert_eq!(doc_gio_iso("hôm nay"), None);
        assert_eq!(doc_gio_iso("2026-13-01T00:00:00Z"), None);
    }

    // Shapes recorded from Claude Code 2.1.337 (account and paths replaced).
    // Dạng ghi lại từ Claude Code 2.1.337 (đã thay tài khoản và đường dẫn).
    const RA_CLAUDE: &str = r#"{"type":"control_response","response":{"subtype":"success","request_id":"qlt-1","response":{"commands":[],"models":[{"value":"default","resolvedModel":"claude-opus-5-5","displayName":"Default (recommended)","description":"Opus 5.5 · Best for everyday, complex tasks","supportsEffort":true,"supportedEffortLevels":["low","medium","high","xhigh","max"]},{"value":"fable","resolvedModel":"claude-fable-5-2","displayName":"Fable 5.2","description":"For your toughest challenges","supportedEffortLevels":["low","medium","high","xhigh","max"]},{"value":"claude-haiku-4-5-20251001","resolvedModel":"claude-haiku-4-5-20251001","displayName":"Haiku 4.5","description":"Fastest for quick answers","overflow":true},{"value":"claude-opus-4-6","resolvedModel":"claude-opus-4-6","displayName":"Opus 4.6","description":"x","supportedEffortLevels":["low","medium","high","max"]}],"account":{"email":"ban@vi-du.vn","organization":"Tổ chức mẫu","subscriptionType":"max","apiProvider":"firstParty"}}}}
{"type":"control_response","response":{"subtype":"success","request_id":"qlt-2","response":{"subscription_type":"max","rate_limits_available":true,"rate_limits":{"five_hour":{"utilization":8,"resets_at":"2026-12-07T18:36:58Z"},"seven_day":{"utilization":15,"resets_at":"2026-12-14T07:00:00.158468+00:00"},"limits":[{"kind":"weekly_all","group":"weekly","percent":15,"resets_at":"2026-12-14T07:00:00.158468+00:00","scope":null},{"kind":"weekly_scoped","group":"weekly","percent":29,"resets_at":"2026-12-14T07:00:00.158582+00:00","scope":{"model":{"id":null,"display_name":"Fable"},"surface":null}}]}}}}
không phải JSON
{"type":"control_response","response":{"subtype":"success","request_id":"qlt-3","response":{"effective":{"model":"fable","modelSettings":{"claude-fable-5-2":{"effortLevel":"high"},"claude-opus-5-5":{"effortLevel":"medium"}}}}}}
"#;

    #[test]
    fn doc_tra_loi_claude() {
        let tt = doc_claude(RA_CLAUDE);
        assert_eq!((tt.tai_khoan.as_str(), tt.goi.as_str()), ("ban@vi-du.vn", "max"));
        assert_eq!(tt.mo_hinh.len(), 4);
        assert_eq!((tt.mo_hinh[1].ma.as_str(), tt.mo_hinh[1].ten.as_str(), tt.mo_hinh[1].that.as_str()), ("fable", "Fable 5.2", "claude-fable-5-2"));
        // A full id is its own resolved model; a model without effort levels has none.
        // Mã đầy đủ thì chính nó là mô hình thật; mô hình không có mức suy luận thì để trống.
        assert!(tt.mo_hinh[2].that.is_empty() && tt.mo_hinh[2].no_luc.is_empty());
        assert_eq!(tt.mo_hinh[3].no_luc, ["low", "medium", "high", "max"]);
        assert_eq!(tt.tim_mo_hinh("claude-fable-5-2").map(|m| m.ma.as_str()), Some("fable"));
        // 5 hours first, then the weekly ones; "used" becomes "left".
        // Kỳ 5 giờ trước, rồi các kỳ tuần; "đã dùng" đổi thành "còn lại".
        assert_eq!(tt.han_muc.len(), 3);
        assert_eq!((tt.han_muc[0].ky.clone(), (tt.han_muc[0].con_lai * 100.0).round() as i32), (KyHan::NamGio, 92));
        assert_eq!((tt.han_muc[1].ky.clone(), tt.han_muc[1].pham_vi.as_str(), (tt.han_muc[1].con_lai * 100.0).round() as i32), (KyHan::Tuan, "", 85));
        assert_eq!((tt.han_muc[2].pham_vi.as_str(), (tt.han_muc[2].con_lai * 100.0).round() as i32), ("Fable", 71));
        assert_eq!(tt.han_muc[1].dat_lai, doc_gio_iso("2026-12-14T07:00:00Z"));
        // The level comes from the settings of the model in use.
        // Mức lấy từ cài đặt của mô hình đang dùng.
        assert_eq!((tt.mo_hinh_cai_dat.as_str(), tt.no_luc_cai_dat.as_str()), ("fable", "high"));
    }

    #[test]
    fn claude_thieu_tra_loi_thi_de_trong() {
        let tt = doc_claude("{\"type\":\"control_response\",\"response\":{\"subtype\":\"error\",\"request_id\":\"qlt-2\",\"error\":\"unknown\"}}\n");
        assert_eq!(tt, ThongTin::default());
        // Without the `limits` list the two fixed windows are used.
        // Không có danh sách `limits` thì dùng hai kỳ cố định.
        let h = doc_han_muc_claude(&serde_json::json!({"rate_limits":{"five_hour":null,"seven_day":{"utilization":40,"resets_at":"2026-12-14T07:00:00Z"}}}));
        assert_eq!(h.len(), 1);
        assert_eq!((h[0].ky.clone(), (h[0].con_lai * 100.0).round() as i32), (KyHan::Tuan, 60));
    }

    #[test]
    fn doc_agy() {
        // Shape recorded from agy 1.5.29: one line per level.
        // Dạng ghi lại từ agy 1.5.29: mỗi mức một dòng.
        let m = doc_mo_hinh_agy("Fetching available models...\ngemini-4-neon-high\tGemini 4 Neon (High)\ngemini-4-neon-xhigh\tGemini 4 Neon (XHigh)\ngemini-4-neon-low\tGemini 4 Neon (Low)\ngemini-pro-orchestrator\tOrchestrator (Carbon)\nclaude-opus-5-5-medium\tClaude Opus 5.5 (Medium)\nclaude-opus-5-5-low\tClaude Opus 5.5 (Low)\n\n");
        assert_eq!(m.len(), 3);
        assert_eq!((m[0].ma.as_str(), m[0].ten.as_str(), m[0].no_luc.clone()), ("gemini-4-neon", "Gemini 4 Neon", vec!["low".to_string(), "high".into(), "xhigh".into()]));
        assert!(!m[0].khong_no_luc);
        assert_eq!((m[1].ma.as_str(), m[1].ten.as_str(), m[1].khong_no_luc), ("gemini-pro-orchestrator", "Orchestrator (Carbon)", true));
        assert_eq!((m[2].ma.as_str(), m[2].no_luc.clone()), ("claude-opus-5-5", vec!["low".to_string(), "medium".into()]));
        assert_eq!(tach_muc("claude-opus-5-5-xhigh"), ("claude-opus-5-5", Some("xhigh")));
        assert_eq!(tach_muc("gemini-pro-orchestrator"), ("gemini-pro-orchestrator", None));
        assert_eq!(tach_muc("-high"), ("-high", None));
        let tt = ThongTin { mo_hinh: m, ..ThongTin::default() };
        assert_eq!(tt.tim_mo_hinh("claude-opus-5-5-medium").map(|m| m.ma.as_str()), Some("claude-opus-5-5"));

        // Shape recorded from agy 1.5.25.
        // Dạng ghi lại từ agy 1.5.25.
        let ra = r#"{"conversation_id":"","status":"SUCCESS","response":"Gemini Models\tWeekly Limit Remaining\t32%\t2026-12-13T02:11:59Z\n","command":{"name":"usage","data":{"groups":[{"name":"Gemini Models","buckets":[{"id":"gemini-weekly","window":"weekly","remaining_fraction":0.3229,"reset_time":"2026-12-13T02:11:59Z"},{"id":"gemini-5h","window":"5h","remaining_fraction":0.9167,"reset_time":"2026-12-07T18:36:58Z"}]},{"name":"Claude and GPT models","buckets":[{"id":"3p-5h","window":"5h","remaining_fraction":1,"reset_time":"1970-01-01T00:00:00Z"}]}]}}}"#;
        let h = doc_han_muc_agy(ra).unwrap();
        assert_eq!(h.len(), 3);
        assert_eq!((h[0].ky.clone(), h[0].pham_vi.as_str(), (h[0].con_lai * 100.0).round() as i32), (KyHan::Tuan, "Gemini Models", 32));
        assert_eq!(h[1].ky, KyHan::NamGio);
        // 1970: the window has not started, there is no reset time to show.
        // 1970: kỳ chưa bắt đầu, không có lúc tính lại để hiện.
        assert_eq!((h[2].dat_lai, h[2].con_lai), (None, 1.0));

        // Older shape: only the text.
        // Dạng cũ: chỉ có chữ.
        let h = doc_han_muc_agy(r#"{"status":"SUCCESS","response":"Gemini Models\tFive Hour Limit Remaining\t92%\t2026-12-07T18:36:58Z\n"}"#).unwrap();
        assert_eq!((h[0].ky.clone(), (h[0].con_lai * 100.0).round() as i32), (KyHan::NamGio, 92));
        assert_eq!(doc_han_muc_agy(r#"{"status":"ERROR","error":"Not authenticated"}"#), None);
        assert_eq!(doc_han_muc_agy("không phải JSON"), None);
    }
}
