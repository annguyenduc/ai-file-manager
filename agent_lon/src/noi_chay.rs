//! Hai nơi chạy (Claude Code `claude`, Antigravity `agy`), ba mức quyền và cờ dòng lệnh của
//! từng nơi.
//!
//! Cờ lấy từ `claude --help` (Claude Code 2.1.59) và `agy --help` (Antigravity 1.5.23), cùng
//! nhật ký thay đổi của agy (`~/.gemini/antigravity-cli/cache/CHANGELOG.md`) cho các khoá
//! `--settings` (`toolPermission`, `agentMode`, `permissions.deny`). Mức quyền của agy đã chạy
//! thử thật: `command(*)` và `write_file(*)` bị từ chối đúng như luật, đọc tệp được.
//!
//! Nguyên tắc: khung Agent là terminal được trình bày lại. Chọn CLI là chạy đúng lệnh CLI đó
//! như gõ trong terminal (giữ cài đặt, MCP, skill của người dùng); mức quyền chỉ là chế độ
//! quyền của chính CLI. Claude Code hỏi "Cho phép…?" qua `--permission-prompt-tool stdio`
//! (xem `su_kien::SuKien::XinPhep`); agy chưa có đường hỏi như thế nên công cụ ngoài mức bị
//! từ chối và báo lại (`su_kien::SuKien::TuChoi`).

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

/// Nơi chạy agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiChay {
    ClaudeCode,
    Antigravity,
}

impl NoiChay {
    pub fn ten(&self) -> &'static str {
        match self {
            NoiChay::ClaudeCode => "Claude Code",
            NoiChay::Antigravity => "Antigravity",
        }
    }

    /// Tên chương trình gõ ở dòng lệnh.
    pub fn lenh(&self) -> &'static str {
        match self {
            NoiChay::ClaudeCode => "claude",
            NoiChay::Antigravity => "agy",
        }
    }

    /// Khoá ghi trong `cai_dat.txt`.
    pub fn khoa(&self) -> &'static str {
        match self {
            NoiChay::ClaudeCode => "claude",
            NoiChay::Antigravity => "antigravity",
        }
    }

    pub fn tu_khoa(k: &str) -> Option<NoiChay> {
        match k.trim().to_lowercase().as_str() {
            "claude" | "claude_code" | "claude-code" => Some(NoiChay::ClaudeCode),
            "antigravity" | "agy" | "anti" => Some(NoiChay::Antigravity),
            _ => None,
        }
    }

    /// Mô hình của một mức chọn sẵn trong Cài đặt (1 Nhanh, 2 Kỹ); 0 là để CLI tự chọn.
    pub fn mo_hinh_muc(&self, muc: i32) -> Option<&'static str> {
        match (self, muc) {
            // `--model` nhận bí danh "sonnet" / "opus" (help ghi rõ).
            (NoiChay::ClaudeCode, 1) => Some("sonnet"),
            (NoiChay::ClaudeCode, 2) => Some("opus"),
            // Tên lấy từ `agy models`; sonnet-low là cấu hình nhanh đã đo ở pha 2.
            (NoiChay::Antigravity, 1) => Some("claude-sonnet-5-5-low"),
            (NoiChay::Antigravity, 2) => Some("claude-opus-5-5-medium"),
            _ => None,
        }
    }
}

/// Mức quyền của phiên (đặt bằng cờ lúc mở tiến trình).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, PartialOrd, Ord)]
pub enum MucQuyen {
    /// Chỉ đọc, tìm (mặc định).
    #[default]
    ChiDoc,
    /// Cho sửa tệp; lệnh thì CLI tự xét (chế độ `auto`): việc an toàn chạy luôn, việc rủi ro hỏi hoặc chặn.
    SuaTep,
    /// Mọi công cụ, kể cả chạy lệnh. Bật mỗi lần phải xác nhận.
    ToanQuyen,
}

impl MucQuyen {
    pub fn ten(&self) -> &'static str {
        match self {
            MucQuyen::ChiDoc => ::loi::ngon_ngu::tr("Read-only", "Chỉ đọc"),
            MucQuyen::SuaTep => ::loi::ngon_ngu::tr("Edit files", "Cho sửa tệp"),
            MucQuyen::ToanQuyen => ::loi::ngon_ngu::tr("Full access", "Toàn quyền"),
        }
    }

    /// Khoá dùng trong lệnh `/quyen` và `cai_dat.txt`.
    pub fn khoa(&self) -> &'static str {
        match self {
            MucQuyen::ChiDoc => "chi-doc",
            MucQuyen::SuaTep => "sua-tep",
            MucQuyen::ToanQuyen => "toan-quyen",
        }
    }

    pub fn tu_khoa(k: &str) -> Option<MucQuyen> {
        let k = k.trim().to_lowercase().replace('_', "-");
        match k.as_str() {
            "chi-doc" | "chidoc" | "doc" | "chỉ-đọc" | "read" | "0" => Some(MucQuyen::ChiDoc),
            "sua-tep" | "suatep" | "sua" | "sửa-tệp" | "edit" | "1" => Some(MucQuyen::SuaTep),
            "toan-quyen" | "toanquyen" | "toan" | "toàn-quyền" | "all" | "2" => Some(MucQuyen::ToanQuyen),
            _ => None,
        }
    }

    pub fn so(&self) -> i32 {
        *self as i32
    }

    pub fn tu_so(i: i32) -> MucQuyen {
        match i {
            1 => MucQuyen::SuaTep,
            2 => MucQuyen::ToanQuyen,
            _ => MucQuyen::ChiDoc,
        }
    }

    /// Một câu cho mô hình biết mức hiện tại (Claude: `--append-system-prompt`; agy không có
    /// cờ đó nên câu này đi đầu lời nhắn đầu tiên của phiên).
    pub fn ghi_chu(&self, noi: NoiChay) -> &'static str {
        match (self, noi) {
            (MucQuyen::ChiDoc, NoiChay::ClaudeCode) => {
                "Phiên chạy trong khung Agent của trình quản lý tệp (Windows), mức Chỉ đọc: không sửa tệp. Việc cần xin phép (lệnh shell, thư mục ngoài thư mục làm việc) thì cứ gọi công cụ, người dùng bấm Cho phép / Từ chối như trong terminal. Lệnh Windows thì chạy thẳng bằng công cụ PowerShell (nếu có), không ghi script ra tệp tạm chỉ để chạy lệnh."
            }
            (MucQuyen::SuaTep, NoiChay::ClaudeCode) => {
                "Phiên chạy trong khung Agent của trình quản lý tệp (Windows), mức Cho sửa tệp. Việc cần xin phép thì cứ gọi công cụ, người dùng bấm Cho phép / Từ chối như trong terminal. Lệnh Windows thì chạy thẳng bằng công cụ PowerShell (nếu có), không ghi script ra tệp tạm chỉ để chạy lệnh."
            }
            (MucQuyen::ToanQuyen, NoiChay::ClaudeCode) => {
                "Phiên này ở mức Toàn quyền do người dùng bật trong trình quản lý tệp. Vẫn hỏi lại bằng lời trước việc khó đảo ngược."
            }
            (MucQuyen::ChiDoc, NoiChay::Antigravity) => {
                "Ghi chú của trình quản lý tệp: phiên ở mức Chỉ đọc. Không chạy lệnh shell, không ghi tệp (sẽ bị từ chối); đọc tệp bằng công cụ đọc tệp. Cần hơn thì người dùng gõ /quyen sua-tep hoặc /quyen toan-quyen."
            }
            (MucQuyen::SuaTep, NoiChay::Antigravity) => {
                "Ghi chú của trình quản lý tệp: phiên ở mức Cho sửa tệp. Được đọc, ghi tệp và chạy lệnh trong thư mục làm việc (xoá, đổi tên, chuyển tệp, sửa shortcut .lnk…). Lệnh chạy trong vùng cách ly: đụng tới chỗ ngoài thư mục làm việc hay registry thì bị chặn (\"Access is denied\"). Sửa nội dung tệp ở ngoài thì dùng công cụ sửa tệp. Bị chặn thì dừng, nói rõ việc nào cần, để người dùng gõ /quyen toan-quyen."
            }
            (MucQuyen::ToanQuyen, NoiChay::Antigravity) => "Ghi chú của trình quản lý tệp: phiên ở mức Toàn quyền. Vẫn hỏi lại bằng lời trước việc khó đảo ngược.",
        }
    }
}

/// Chương trình để chạy: tệp chạy và các đối số đứng trước cờ (ví dụ `cli.js` khi chạy
/// Claude Code bản npm bằng node).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChuongTrinh {
    pub exe: PathBuf,
    pub dau: Vec<OsString>,
}

impl ChuongTrinh {
    pub fn don(exe: impl Into<PathBuf>) -> ChuongTrinh {
        ChuongTrinh { exe: exe.into(), dau: Vec::new() }
    }

    /// Phiên bản Claude Code: bản npm đọc `package.json` cạnh `cli.js`; bản gốc `claude.exe`
    /// hỏi `--version` (ẩn, có hạn 5 giây, nhớ theo đường dẫn). Chương trình khác: None.
    pub fn phien_ban(&self) -> Option<Ban> {
        if let Some(cli) = self.dau.first().map(Path::new).filter(|p| p.file_name().is_some_and(|n| n == "cli.js")) {
            let goi = std::fs::read_to_string(cli.with_file_name("package.json")).ok()?;
            let v: serde_json::Value = serde_json::from_str(&goi).ok()?;
            return doc_ban(v.get("version")?.as_str()?);
        }
        if !self.dau.is_empty() || !self.exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case("claude.exe")) {
            return None;
        }
        use std::collections::HashMap;
        use std::sync::{Mutex, OnceLock};
        static NHO: OnceLock<Mutex<HashMap<PathBuf, Option<Ban>>>> = OnceLock::new();
        let nho = NHO.get_or_init(Default::default);
        if let Some(b) = nho.lock().ok()?.get(&self.exe) {
            return *b;
        }
        let b = hoi_ban(&self.exe);
        nho.lock().ok()?.insert(self.exe.clone(), b);
        b
    }
}

/// Runs `<exe> --version` hidden, waiting at most 5 seconds.
/// Chạy `<exe> --version` ẩn, chờ tối đa 5 giây.
fn hoi_ban(exe: &Path) -> Option<Ban> {
    doc_ban(chay_an(&ChuongTrinh::don(exe), &["--version"], 5)?.trim())
}

/// Runs the CLI hidden (no console window) with `doi_so` and returns what it printed, or `None`
/// when it cannot start or is still running after `han_giay` seconds (it is killed then).
/// Chạy CLI ẩn (không cửa sổ dòng lệnh) với `doi_so` và trả về chữ nó in ra, hoặc `None` khi
/// không mở được hay sau `han_giay` giây vẫn chưa xong (lúc đó bị dừng).
pub fn chay_an(ct: &ChuongTrinh, doi_so: &[&str], han_giay: u64) -> Option<String> {
    chay_an_vao(ct, doi_so, "", han_giay)
}

/// Like [`chay_an`], and writes `vao` to the program's stdin first, then closes it (empty: no stdin).
/// Như [`chay_an`], và trước đó ghi `vao` vào stdin của chương trình rồi đóng lại (rỗng: không có stdin).
pub fn chay_an_vao(ct: &ChuongTrinh, doi_so: &[&str], vao: &str, han_giay: u64) -> Option<String> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut con = Command::new(&ct.exe)
        .args(&ct.dau)
        .args(doi_so)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(if vao.is_empty() { Stdio::null() } else { Stdio::piped() })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    if let Some(mut ong_vao) = con.stdin.take() {
        // Written on another thread: a program that reads late must not block the wait below.
        // Ghi ở luồng khác: chương trình đọc chậm không được chặn vòng chờ bên dưới.
        let vao = vao.to_string();
        std::thread::spawn(move || {
            let _ = std::io::Write::write_all(&mut ong_vao, vao.as_bytes());
        });
    }
    // Read on another thread: a full pipe would block the child and the wait below.
    // Đọc ở luồng khác: ống đầy sẽ chặn tiến trình con và vòng chờ bên dưới.
    let mut ong = con.stdout.take()?;
    let doc = std::thread::spawn(move || {
        let mut ra = Vec::new();
        let _ = std::io::Read::read_to_end(&mut ong, &mut ra);
        ra
    });
    let han = std::time::Instant::now() + std::time::Duration::from_secs(han_giay);
    loop {
        match con.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if std::time::Instant::now() < han => std::thread::sleep(std::time::Duration::from_millis(20)),
            _ => {
                let _ = con.kill();
                let _ = con.wait();
                return None;
            }
        }
    }
    Some(String::from_utf8_lossy(&doc.join().ok()?).into_owned())
}

/// Version text of the CLI ("2.1.337", "1.5.25"), asked from the program itself.
/// Chữ phiên bản của CLI ("2.1.337", "1.5.25"), hỏi chính chương trình.
pub fn ban_chu(ct: &ChuongTrinh) -> Option<String> {
    let ra = chay_an(ct, &["--version"], 5)?;
    let dau = ra.split_whitespace().next()?;
    dau.chars().next().is_some_and(|c| c.is_ascii_digit()).then(|| dau.to_string())
}

/// Whether the CLI is signed in. Only Claude Code can answer without starting a session
/// (`claude auth status --json`); `None` means unknown.
/// CLI đã đăng nhập chưa. Chỉ Claude Code trả lời được mà không phải mở phiên
/// (`claude auth status --json`); `None` là không biết.
pub fn da_dang_nhap(noi: NoiChay, ct: &ChuongTrinh) -> Option<bool> {
    if noi != NoiChay::ClaudeCode {
        return None;
    }
    doc_dang_nhap(&chay_an(ct, &["auth", "status", "--json"], 8)?)
}

/// Reads `loggedIn` out of `claude auth status --json`.
/// Đọc `loggedIn` trong kết quả `claude auth status --json`.
pub fn doc_dang_nhap(json: &str) -> Option<bool> {
    serde_json::from_str::<serde_json::Value>(json.trim()).ok()?.get("loggedIn")?.as_bool()
}

/// Mọi thứ cần để mở một tiến trình CLI.
#[derive(Debug, Clone)]
pub struct CauHinh {
    pub noi: NoiChay,
    pub chuong_trinh: ChuongTrinh,
    /// Thư mục làm việc: thư mục đang mở ở ngăn hoạt động lúc mở phiên.
    pub thu_muc: PathBuf,
    pub quyen: MucQuyen,
    /// Mô hình (`--model`); trống là để CLI tự chọn.
    pub mo_hinh: Option<String>,
    /// Mã phiên để nối tiếp (Claude: `--resume`; agy: `--conversation`).
    pub tiep_tuc: Option<String>,
    /// Store of the Antigravity conversation being continued: `Some("antigravity")` is a
    /// conversation of the Antigravity app/IDE, sent as the hidden global flag
    /// `--app_data_dir=antigravity` (agy 1.5.27, not in `--help`); `None` is the CLI's own store.
    /// Kho của hội thoại Antigravity đang nối tiếp: `Some("antigravity")` là hội thoại của app/IDE
    /// Antigravity, gửi bằng cờ toàn cục ẩn `--app_data_dir=antigravity` (agy 1.5.27, không có
    /// trong `--help`); `None` là kho riêng của CLI.
    pub kho_agy: Option<String>,
    /// Claude Code: continue a copy under a new id (`--fork-session`), because the conversation is
    /// open elsewhere (VS Code, Antigravity IDE, a terminal) and two writers would split it.
    /// Claude Code: nối tiếp một bản sao mang mã mới (`--fork-session`), vì hội thoại đang mở ở nơi
    /// khác (VS Code, Antigravity IDE, terminal) và hai bên cùng ghi sẽ làm nó rẽ nhánh.
    pub tach: bool,
    /// Files and folders the user attached that lie outside `thu_muc`: Claude Code may read
    /// exactly these (agy reads outside files anyway).
    /// Tệp, thư mục người dùng đính kèm nằm ngoài `thu_muc`: Claude Code được đọc đúng
    /// các mục này (agy vốn tự đọc được tệp ở ngoài).
    pub tep_them: Vec<PathBuf>,
    /// Brain of the project (`.agents`...), protected from writing.
    /// Bộ não của dự án (`.agents`...), được giữ không cho ghi.
    pub nao: Option<PathBuf>,
    /// The user allowed writing to the brain in this session (agy; Claude Code asks every time).
    /// Người dùng đã cho ghi vào bộ não trong phiên này (agy; Claude Code thì lần nào cũng hỏi).
    pub cho_ghi_nao: bool,
    /// Give the brain's rules and index to the CLI (the user trusts the folder).
    /// Đưa quy tắc và mục lục của bộ não cho CLI (người dùng đã tin thư mục).
    pub kem_nao: bool,
    /// Phiên bản Claude Code (đọc lúc tạo cấu hình; None là không biết, coi như bản mới).
    pub ban: Option<Ban>,
    /// Reasoning effort sent as `--effort` (one of [`NO_LUC`]); `None` leaves it to the CLI.
    /// Mức suy luận gửi bằng `--effort` (một trong [`NO_LUC`]); `None` là để CLI tự quyết.
    pub no_luc: Option<String>,
}

/// Stores of other Antigravity apps that agy may be pointed at with `--app_data_dir` (a name
/// under `~/.gemini`): only the Antigravity app/IDE.
/// Kho của ứng dụng Antigravity khác mà agy được chỉ vào bằng `--app_data_dir` (một tên dưới
/// `~/.gemini`): chỉ app/IDE Antigravity.
pub const KHO_AGY_NGOAI: [&str; 1] = ["antigravity"];

/// Values both CLIs accept for `--effort` (read from `claude --help` 2.1.337 and `agy --help` 1.5.25).
/// Các giá trị cả hai CLI nhận cho `--effort` (đọc từ `claude --help` 2.1.337 và `agy --help` 1.5.25).
pub const NO_LUC: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// Phiên bản CLI (lớn, nhỏ, vá).
pub type Ban = (u32, u32, u32);

/// Bản Claude Code đã kiểm có chế độ quyền `auto` và công cụ PowerShell (đọc `--help` và mã
/// của 2.1.336). Bản cũ hơn (ví dụ 2.1.59 của npm) chưa có: mức Cho sửa tệp lùi về acceptEdits.
pub const BAN_CO_AUTO: Ban = (2, 1, 336);

/// Đọc "2.1.59" / "2.1.336 (Claude Code)" thành bộ ba số.
pub fn doc_ban(s: &str) -> Option<Ban> {
    let dau = s.split_whitespace().next()?;
    let mut so = dau.split('.').map(|x| x.parse::<u32>().ok());
    Some((so.next()??, so.next()??, so.next()??))
}

impl CauHinh {
    pub fn moi(noi: NoiChay, chuong_trinh: ChuongTrinh, thu_muc: PathBuf) -> CauHinh {
        let ban = if noi == NoiChay::ClaudeCode { chuong_trinh.phien_ban() } else { None };
        CauHinh { noi, chuong_trinh, thu_muc, quyen: MucQuyen::ChiDoc, mo_hinh: None, tiep_tuc: None, kho_agy: None, tach: false, tep_them: Vec::new(), nao: None, cho_ghi_nao: false, kem_nao: false, ban, no_luc: None }
    }

    /// Cờ quyền của một nơi chạy ở một mức (không gồm cờ khác). Tách riêng để kiểm và để in
    /// trong `/giup`.
    pub fn co_quyen(noi: NoiChay, quyen: MucQuyen) -> Vec<String> {
        CauHinh::co_quyen_ban(noi, quyen, None)
    }

    /// Như [`CauHinh::co_quyen`] cho một phiên bản CLI cụ thể (bản cũ không có `auto`).
    pub fn co_quyen_ban(noi: NoiChay, quyen: MucQuyen, ban: Option<Ban>) -> Vec<String> {
        let v = |ds: &[&str]| ds.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let co_auto = ban.is_none_or(|b| b >= BAN_CO_AUTO);
        match (noi, quyen) {
            // Claude Code chạy đúng như gõ `claude` trong terminal: giữ nguyên cài đặt, MCP,
            // kết nối claude.ai, skill của người dùng. Chỗ terminal hỏi "Cho phép…?" thì CLI gửi
            // câu hỏi ra stdout (`--permission-prompt-tool stdio`, giao thức control_request
            // `can_use_tool` của chính Claude Code 2.1.59) và khung Agent hiện nút trả lời.
            // Mức chỉ chọn chế độ quyền của CLI như người dùng tự gõ cờ trong terminal.
            (NoiChay::ClaudeCode, MucQuyen::ChiDoc) => {
                v(&["--permission-mode", "default", "--permission-prompt-tool", "stdio", "--disallowedTools", "Edit,Write,NotebookEdit"])
            }
            // Cho sửa tệp = chế độ `auto` của Claude Code (user chốt 2026-12-05): CLI tự cho
            // qua việc an toàn (đọc, liệt kê, sửa tệp, lệnh xem), chỉ hỏi / chặn việc rủi ro.
            (NoiChay::ClaudeCode, MucQuyen::SuaTep) if co_auto => v(&["--permission-mode", "auto", "--permission-prompt-tool", "stdio"]),
            (NoiChay::ClaudeCode, MucQuyen::SuaTep) => v(&["--permission-mode", "acceptEdits", "--permission-prompt-tool", "stdio"]),
            (NoiChay::ClaudeCode, MucQuyen::ToanQuyen) => v(&["--dangerously-skip-permissions"]),
            // request-review: đọc trong thư mục làm việc tự được; ghi / lệnh phải xin phép, mà
            // không giao diện thì xin phép = bị từ chối. Thêm deny cho chắc, và đè agentMode /
            // toolPermission của settings.json người dùng (có thể là always-proceed).
            (NoiChay::Antigravity, MucQuyen::ChiDoc) => v(&["--sandbox", "--settings", SETTINGS_AGY_CHI_DOC]),
            (NoiChay::Antigravity, MucQuyen::SuaTep) => v(&["--mode", "auto", "--sandbox", "--settings", SETTINGS_AGY_SUA_TEP]),
            (NoiChay::Antigravity, MucQuyen::ToanQuyen) => v(&["--dangerously-skip-permissions"]),
        }
    }

    /// `--settings` of the session: permission level, brain protection and attachments. Tried for
    /// real (2026-12-07): Claude Code asks before every write into the brain, even with
    /// `--dangerously-skip-permissions` and through shell commands naming the folder; agy refuses
    /// `write_file` there (the rule must be the plain folder path with "/"), but no rule
    /// filters its shell commands by folder.
    /// `--settings` của phiên: mức quyền, giữ bộ não và mục đính kèm. Đã thử thật (2026-12-07): Claude
    /// Code hỏi trước mọi lần ghi vào bộ não, kể cả với `--dangerously-skip-permissions` và qua lệnh
    /// shell có tên thư mục đó; agy từ chối `write_file` ở đó (luật phải là đường dẫn thư mục trần, dấu "/"),
    /// nhưng không luật nào lọc được lệnh shell của nó theo thư mục.
    ///
    /// 2026-12-27, agy 1.6.4: a `command(regex:…)` deny rule does match on the command's text, multi-line
    /// too, so at the Edit files level commands naming the brain folder are refused (reading it still
    /// works with the file tools). It filters by text, not by what the command really touches.
    /// 2026-12-27, agy 1.6.4: luật cấm `command(regex:…)` xét được chữ của lệnh, cả lệnh nhiều dòng, nên
    /// ở mức Cho sửa tệp lệnh có tên thư mục bộ não bị từ chối (đọc thì vẫn được bằng công cụ đọc tệp).
    /// Luật này xét theo chữ, không theo thứ lệnh thật sự đụng tới.
    pub fn cai_dat_phien(&self) -> Option<String> {
        use serde_json::json;
        let xuoi = |p: &Path| p.to_string_lossy().replace('\\', "/");
        match self.noi {
            NoiChay::ClaudeCode => {
                // "//c/…": absolute path in Claude Code's rules.
                // "//c/…": đường dẫn tuyệt đối trong luật của Claude Code.
                let luat = |p: &Path| {
                    let s = xuoi(p);
                    match s.split_once(":/") {
                        Some((o, sau)) => format!("//{}/{sau}", o.to_lowercase()),
                        None => format!("/{s}"),
                    }
                };
                let hoi: Vec<String> = self.nao.iter().flat_map(|n| {
                    let ten = n.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
                    [format!("Edit({}/**)", luat(n)), format!("Bash(*{ten}*)"), format!("PowerShell(*{ten}*)")]
                }).collect();
                let cho: Vec<String> = self.tep_them.iter().map(|p| format!("Read({}{})", luat(p), if p.is_dir() { "/**" } else { "" })).collect();
                (!hoi.is_empty() || !cho.is_empty()).then(|| json!({"permissions": {"ask": hoi, "allow": cho}}).to_string())
            }
            NoiChay::Antigravity => {
                let mut v = match self.quyen {
                    MucQuyen::ChiDoc => serde_json::from_str(SETTINGS_AGY_CHI_DOC).unwrap_or_default(),
                    MucQuyen::SuaTep => serde_json::from_str(SETTINGS_AGY_SUA_TEP).unwrap_or_default(),
                    MucQuyen::ToanQuyen => json!({"permissions": {"deny": []}}),
                };
                if let (Some(n), false, Some(cam)) = (&self.nao, self.cho_ghi_nao, v["permissions"]["deny"].as_array_mut()) {
                    cam.push(json!(format!("write_file({})", xuoi(n))));
                    if self.quyen == MucQuyen::SuaTep {
                        let ten = n.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
                        let ten: String = ten.chars().flat_map(|c| (!c.is_alphanumeric() && c != '_').then_some('\\').into_iter().chain([c])).collect();
                        cam.push(json!(format!("command(regex:(?is).*{ten}.*)")));
                    }
                }
                let trong = self.quyen == MucQuyen::ToanQuyen && v["permissions"]["deny"].as_array().is_none_or(Vec::is_empty);
                (!trong).then(|| v.to_string())
            }
        }
    }

    /// Mọi đối số dòng lệnh (gồm cả phần `dau` của chương trình).
    pub fn doi_so(&self) -> Vec<OsString> {
        let mut a: Vec<OsString> = self.chuong_trinh.dau.clone();
        let mut them = |s: &str| a.push(OsString::from(s));
        match self.noi {
            NoiChay::ClaudeCode => {
                // -p + stream-json hai chiều; --verbose bắt buộc khi in stream-json;
                // --include-partial-messages để chữ chạy dần từng mẩu.
                for s in ["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--include-partial-messages"] {
                    them(s);
                }
            }
            NoiChay::Antigravity => {
                // A global flag: it goes before every other flag.
                // Cờ toàn cục: đứng trước mọi cờ khác.
                if let Some(k) = self.kho_agy.as_deref().filter(|k| KHO_AGY_NGOAI.contains(k)) {
                    them(&format!("--app_data_dir={k}"));
                }
                // agy: không kèm -p (agy hiểu chữ sau -p là lời nhắn); stream-json vào cần
                // stream-json ra (help ghi rõ).
                for s in ["--input-format", "stream-json", "--output-format", "stream-json"] {
                    them(s);
                }
            }
        }
        let cai_dat = self.cai_dat_phien();
        let mut co = CauHinh::co_quyen_ban(self.noi, self.quyen, self.ban);
        if let Some(i) = co.iter().position(|s| s == "--settings") {
            co.drain(i..(i + 2).min(co.len()));
        }
        // The question about the brain must reach the Agent pane at every level.
        // Câu hỏi về bộ não phải tới được khung Agent ở mọi mức.
        if self.noi == NoiChay::ClaudeCode && self.nao.is_some() && !co.iter().any(|s| s == "--permission-prompt-tool") {
            co.extend(["--permission-prompt-tool".to_string(), "stdio".to_string()]);
        }
        for s in co {
            them(&s);
        }
        if let Some(s) = cai_dat {
            them("--settings");
            them(&s);
        }
        // Only a known value goes on the command line; Claude Code older than the checked
        // build has no `--effort` and would refuse to start.
        // Chỉ giá trị đã biết mới lên dòng lệnh; Claude Code cũ hơn bản đã kiểm chưa có
        // `--effort` và sẽ không chịu chạy.
        let co_no_luc = self.noi == NoiChay::Antigravity || self.ban.is_none_or(|b| b >= BAN_CO_AUTO);
        let no_luc = self.no_luc.as_deref().map(str::trim).filter(|n| co_no_luc && NO_LUC.contains(n));
        if let Some(m) = self.mo_hinh.as_deref().map(str::trim).filter(|m| !m.is_empty()) {
            // agy refuses an id that carries its own level (`claude-opus-5-5-medium`) next to
            // another `--effort`: with a level to send, the id loses its level.
            // agy từ chối mã đã mang sẵn mức (`claude-opus-5-5-medium`) đi cùng một `--effort`
            // khác: khi có mức để gửi, mã được bỏ phần mức.
            let m = if self.noi == NoiChay::Antigravity && no_luc.is_some() { crate::thong_tin::tach_muc(m).0 } else { m };
            them("--model");
            them(m);
        }
        if let Some(n) = no_luc {
            them("--effort");
            them(n);
        }
        if let Some(id) = self.tiep_tuc.as_deref().filter(|s| !s.trim().is_empty()) {
            them(match self.noi {
                NoiChay::ClaudeCode => "--resume",
                NoiChay::Antigravity => "--conversation",
            });
            them(id.trim());
            if self.tach && self.noi == NoiChay::ClaudeCode {
                them("--fork-session");
            }
        }
        if self.noi == NoiChay::ClaudeCode {
            them("--append-system-prompt");
            match self.nao.as_ref().filter(|_| self.kem_nao) {
                Some(n) => them(&format!("{}\n\n{}", self.quyen.ghi_chu(self.noi), crate::du_an::ngu_canh(n, true, false))),
                None => them(self.quyen.ghi_chu(self.noi)),
            }
        }
        a
    }

    /// Biến môi trường thêm cho tiến trình CLI. Claude Code trên Windows: bật công cụ
    /// PowerShell (`CLAUDE_CODE_USE_POWERSHELL_TOOL=1`, user chốt 2026-12-05) để lệnh Windows
    /// chạy thẳng, không phải đi qua bash rồi hỏng vì `$_`; người dùng đã tự đặt biến thì giữ.
    pub fn bien_moi_truong(&self) -> Vec<(&'static str, &'static str)> {
        if self.noi == NoiChay::ClaudeCode && std::env::var_os("CLAUDE_CODE_USE_POWERSHELL_TOOL").is_none() {
            vec![("CLAUDE_CODE_USE_POWERSHELL_TOOL", "1")]
        } else {
            Vec::new()
        }
    }

    /// Lời nhắc cập nhật khi Claude Code quá cũ để có chế độ auto và công cụ PowerShell.
    pub fn nhac_cap_nhat(&self) -> Option<String> {
        let b = self.ban.filter(|b| self.noi == NoiChay::ClaudeCode && *b < BAN_CO_AUTO)?;
        let qua_npm = !self.chuong_trinh.dau.is_empty() || self.chuong_trinh.exe.components().any(|c| c.as_os_str() == "node_modules");
        let lenh = if qua_npm { "npm install -g @anthropic-ai/claude-code@latest" } else { "claude update" };
        Some(::loi::trf!(
            "Claude Code on this PC is version {}.{}.{}, which has no auto mode or PowerShell tool, so it asks for permission often and often fails with Windows commands. Update it in a command prompt: `{lenh}`, then type /moi.",
            "Claude Code trên máy là bản {}.{}.{}, chưa có chế độ auto và công cụ PowerShell, nên hỏi quyền nhiều và hay lỗi với lệnh Windows. Cập nhật trong cửa sổ dòng lệnh: `{lenh}`, rồi gõ /moi.",
            b.0, b.1, b.2
        ))
    }

    /// Dòng lệnh để hiện cho người dùng (rút gọn phần dài như ghi chú, settings).
    pub fn dong_lenh_hien(&self) -> String {
        let mut ra: Vec<String> = self.bien_moi_truong().iter().map(|(k, v)| format!("{k}={v}")).collect();
        ra.push(self.noi.lenh().to_string());
        let ds = self.doi_so();
        let mut i = self.chuong_trinh.dau.len();
        while i < ds.len() {
            let s = ds[i].to_string_lossy().into_owned();
            if s == "--append-system-prompt" || (s == "--settings" && self.nao.is_some()) {
                ra.push(s);
                ra.push("\"…\"".into());
                i += 2;
                continue;
            }
            if s.contains(' ') || s.contains('"') || s.is_empty() {
                ra.push(format!("'{s}'"));
            } else {
                ra.push(s);
            }
            i += 1;
        }
        ra.join(" ")
    }
}

/// Cài đặt riêng cho phiên agy mức Chỉ đọc (không lưu xuống đĩa).
pub const SETTINGS_AGY_CHI_DOC: &str = r#"{"agentMode":"","toolPermission":"request-review","permissions":{"deny":["command(*)","write_file(*)"]}}"#;
/// Mức Cho sửa tệp = chế độ `auto` của agy, như Claude Code (người dùng chốt 2026-12-27): xoá, đổi tên, sửa
/// .lnk đều phải chạy lệnh, nên cấm hết lệnh thì mức này không sửa được những việc đó. Lệnh chạy trong
/// vùng cách ly, không ghi được ngoài thư mục làm việc. `auto` hỏi (tức là bị từ chối khi không có giao diện)
/// trước khi ghi tệp ngoài thư mục làm việc, nên cho sẵn `write_file(*)` để giữ như trước.
pub const SETTINGS_AGY_SUA_TEP: &str = r#"{"agentMode":"auto","toolPermission":"request-review","permissions":{"allow":["read_file(*)","write_file(*)"],"deny":[]}}"#;

/// Công cụ có thể làm đổi tệp trên đĩa (để làm mới danh sách sau lượt).
pub fn co_the_doi_tep(ten_cong_cu: &str) -> bool {
    matches!(
        ten_cong_cu,
        // Claude Code
        "Bash" | "Edit" | "MultiEdit" | "Write" | "NotebookEdit"
        // Antigravity
        | "run_command" | "write_file" | "edit_file" | "write_to_file" | "replace_file_content" | "multi_replace_file_content" | "sed_file" | "notebook_edit" | "send_command_input"
    )
}

/// Mức thấp nhất cho phép một công cụ (để báo "cần mức ..." khi bị từ chối).
pub fn muc_can(ten_cong_cu: &str) -> MucQuyen {
    match ten_cong_cu {
        "Read" | "Glob" | "Grep" | "LS" | "read_file" | "view_file" | "list_dir" | "grep_search" | "find_by_name" => MucQuyen::ChiDoc,
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" | "write_file" | "edit_file" | "write_to_file" | "replace_file_content" | "multi_replace_file_content" | "sed_file" | "notebook_edit" => {
            MucQuyen::SuaTep
        }
        _ => MucQuyen::ToanQuyen,
    }
}

/// Các thư mục trong biến PATH.
fn cac_thu_muc(path: &OsStr) -> Vec<PathBuf> {
    std::env::split_paths(path).filter(|p| !p.as_os_str().is_empty()).collect()
}

/// Tìm chương trình của một nơi chạy trong PATH và các chỗ cài quen (không chạy gì cả).
pub fn tim(noi: NoiChay) -> Option<ChuongTrinh> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let nha = std::env::var_os("USERPROFILE").map(PathBuf::from);
    let mut them: Vec<PathBuf> = Vec::new();
    // Chỗ cài quen ngoài PATH: npm toàn cục của người dùng, node chính thức.
    if let Some(ad) = std::env::var_os("APPDATA") {
        them.push(PathBuf::from(ad).join("npm"));
    }
    if let Some(pf) = std::env::var_os("ProgramFiles") {
        them.push(PathBuf::from(pf).join("nodejs"));
    }
    // Where Antigravity's official installer puts `agy.exe`; a PATH changed by an installer
    // that ran after this app started is not visible here, so look in the folder itself.
    // Nơi bộ cài chính thức của Antigravity đặt `agy.exe`; PATH do bộ cài sửa sau khi ứng dụng
    // này đã mở thì ở đây không thấy, nên tìm thẳng trong thư mục.
    if let Some(la) = std::env::var_os("LOCALAPPDATA") {
        them.push(PathBuf::from(la).join("agy").join("bin"));
    }
    let mut ds = cac_thu_muc(&path);
    ds.extend(them);
    let path = std::env::join_paths(ds).unwrap_or(path);
    tim_trong(noi, &path, nha.as_deref())
}

/// Như [`tim`] nhưng nhận PATH và thư mục nhà (để thử).
pub fn tim_trong(noi: NoiChay, path: &OsStr, nha: Option<&Path>) -> Option<ChuongTrinh> {
    let thu_muc = cac_thu_muc(path);
    match noi {
        NoiChay::Antigravity => {
            let tren_path = thu_muc.iter().map(|d| d.join("agy.exe")).find(|p| p.is_file());
            let quen = nha.map(|n| n.join(".gemini").join("bin").join("agy.exe")).filter(|p| p.is_file());
            tren_path.or(quen).map(ChuongTrinh::don)
        }
        NoiChay::ClaudeCode => {
            // Bản cài gốc (claude.exe) trước, rồi bản npm (claude.cmd -> node cli.js).
            if let Some(p) = thu_muc.iter().map(|d| d.join("claude.exe")).find(|p| p.is_file()) {
                return Some(ChuongTrinh::don(p));
            }
            if let Some(p) = nha.map(|n| n.join(".local").join("bin").join("claude.exe")).filter(|p| p.is_file()) {
                return Some(ChuongTrinh::don(p));
            }
            for d in &thu_muc {
                if !d.join("claude.cmd").is_file() {
                    continue;
                }
                let goi = d.join("node_modules").join("@anthropic-ai").join("claude-code");
                // Bản npm mới (2.1.3xx): claude.cmd gọi thẳng bin\claude.exe trong gói.
                let exe = goi.join("bin").join("claude.exe");
                if exe.is_file() {
                    return Some(ChuongTrinh::don(exe));
                }
                let cli = goi.join("cli.js");
                if !cli.is_file() {
                    continue;
                }
                // claude.cmd của npm dùng node.exe cạnh nó nếu có, không thì node trên PATH.
                let node = Some(d.join("node.exe"))
                    .filter(|p| p.is_file())
                    .or_else(|| thu_muc.iter().map(|x| x.join("node.exe")).find(|p| p.is_file()))?;
                return Some(ChuongTrinh { exe: node, dau: vec![cli.into_os_string()] });
            }
            None
        }
    }
}

/// The official PowerShell command that installs the CLI (no administrator rights needed).
/// Checked 2026-12-07 against the install pages of Claude Code and Antigravity.
/// Lệnh PowerShell chính thức để cài CLI (không cần quyền quản trị).
/// Đã đối chiếu 2026-12-07 với trang cài đặt của Claude Code và Antigravity.
pub fn lenh_cai(noi: NoiChay) -> &'static str {
    match noi {
        NoiChay::ClaudeCode => "irm https://claude.ai/install.ps1 | iex",
        NoiChay::Antigravity => "irm https://antigravity.google/cli/install.ps1 | iex",
    }
}

/// Arguments that start the sign-in: Claude Code has a command for it, agy signs in on its
/// first interactive run (Google account, in the browser).
/// Đối số để bắt đầu đăng nhập: Claude Code có lệnh riêng, agy đăng nhập ở lần chạy tương tác
/// đầu tiên (tài khoản Google, trong trình duyệt).
pub fn doi_so_dang_nhap(noi: NoiChay) -> &'static [&'static str] {
    match noi {
        NoiChay::ClaudeCode => &["auth", "login"],
        NoiChay::Antigravity => &[],
    }
}

/// The CLI's own settings file (the same one it reads when run from a terminal).
/// Tệp cài đặt của chính CLI (đúng tệp nó đọc khi chạy trong terminal).
pub fn tep_cai_dat(noi: NoiChay, nha: &Path) -> PathBuf {
    match noi {
        NoiChay::ClaudeCode => nha.join(".claude").join("settings.json"),
        NoiChay::Antigravity => nha.join(".gemini").join("antigravity-cli").join("settings.json"),
    }
}

/// Guide shown in the Agent pane when the program is not found.
/// Lời hướng dẫn hiện trong khung Agent khi không tìm thấy chương trình.
pub fn huong_dan_cai(noi: NoiChay) -> String {
    let lenh = lenh_cai(noi);
    match noi {
        NoiChay::ClaudeCode => ::loi::trf!(
            "Claude Code (`claude`) wasn't found on this PC.\n\n\
            - Install: Settings › Agent › Claude Code › Install. It runs `{lenh}` in the background and shows its output on that card (no administrator rights needed).\n\
            - Sign in: press Sign in on the same card and finish in the browser. A Claude Pro, Max, Team or Enterprise plan, or a Console account, is required.\n\
            - Type `/claude` here to try again.",
            "Không tìm thấy Claude Code (`claude`) trên máy.\n\n\
            - Cài: Cài đặt › Agent › Claude Code › Cài đặt. Nút này chạy ngầm `{lenh}` và hiện kết quả ngay trên thẻ đó (không cần quyền quản trị).\n\
            - Đăng nhập: bấm Đăng nhập trên chính thẻ đó rồi làm tiếp trong trình duyệt. Cần gói Claude Pro, Max, Team hoặc Enterprise, hoặc tài khoản Console.\n\
            - Gõ `/claude` ở đây để thử lại."
        ),
        NoiChay::Antigravity => ::loi::trf!(
            "Antigravity CLI (`agy`) wasn't found on this PC.\n\n\
            - Install: Settings › Agent › Antigravity CLI › Install. It runs `{lenh}` in the background and shows its output on that card; the program goes to `%LOCALAPPDATA%\\agy\\bin`.\n\
            - Sign in: press Sign in on the same card; agy opens the browser for your Google account.\n\
            - Type `/anti` here to try again.",
            "Không tìm thấy Antigravity CLI (`agy`) trên máy.\n\n\
            - Cài: Cài đặt › Agent › Antigravity CLI › Cài đặt. Nút này chạy ngầm `{lenh}` và hiện kết quả ngay trên thẻ đó; chương trình nằm ở `%LOCALAPPDATA%\\agy\\bin`.\n\
            - Đăng nhập: bấm Đăng nhập trên chính thẻ đó; agy mở trình duyệt để đăng nhập tài khoản Google.\n\
            - Gõ `/anti` ở đây để thử lại."
        ),
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    fn cau_hinh(noi: NoiChay, quyen: MucQuyen) -> CauHinh {
        CauHinh { quyen, ..CauHinh::moi(noi, ChuongTrinh::don("x.exe"), PathBuf::from("t")) }
    }

    fn sau(a: &[OsString], co: &str) -> Option<String> {
        a.iter().position(|x| x == co).and_then(|i| a.get(i + 1)).map(|s| s.to_string_lossy().into_owned())
    }

    fn co(a: &[OsString], s: &str) -> bool {
        a.iter().any(|x| x == s)
    }

    #[test]
    fn co_claude_theo_muc() {
        let a = cau_hinh(NoiChay::ClaudeCode, MucQuyen::ChiDoc).doi_so();
        for s in ["-p", "stream-json", "--verbose", "--include-partial-messages", "--append-system-prompt"] {
            assert!(co(&a, s), "thiếu {s}");
        }
        assert_eq!(sau(&a, "--input-format").as_deref(), Some("stream-json"));
        // Như gõ `claude` trong terminal: không cắt công cụ, MCP, skill hay thư mục của người
        // dùng; câu hỏi xin phép đi ra stdout để khung Agent trả lời.
        assert_eq!(sau(&a, "--permission-mode").as_deref(), Some("default"));
        assert_eq!(sau(&a, "--permission-prompt-tool").as_deref(), Some("stdio"));
        assert_eq!(sau(&a, "--disallowedTools").as_deref(), Some("Edit,Write,NotebookEdit"));
        for cam in ["--tools", "--allowedTools", "--strict-mcp-config", "--disable-slash-commands", "--add-dir", "--mcp-config"] {
            assert!(!co(&a, cam), "không được tự thêm {cam}");
        }
        assert!(!co(&a, "--model") && !co(&a, "--resume") && !co(&a, "--dangerously-skip-permissions"));

        // Cho sửa tệp: chế độ auto (bản không rõ phiên bản coi như mới); bản cũ lùi về acceptEdits.
        let a = cau_hinh(NoiChay::ClaudeCode, MucQuyen::SuaTep).doi_so();
        assert_eq!(sau(&a, "--permission-mode").as_deref(), Some("auto"));
        let mut cu = cau_hinh(NoiChay::ClaudeCode, MucQuyen::SuaTep);
        cu.ban = Some((2, 1, 59));
        assert_eq!(sau(&cu.doi_so(), "--permission-mode").as_deref(), Some("acceptEdits"));
        assert!(cu.nhac_cap_nhat().is_some_and(|s| s.contains("2.1.59")));
        cu.ban = Some((2, 1, 337));
        assert!(cu.nhac_cap_nhat().is_none());
        assert_eq!(sau(&a, "--permission-prompt-tool").as_deref(), Some("stdio"));
        for cam in ["--tools", "--allowedTools", "--disallowedTools", "--strict-mcp-config", "--disable-slash-commands", "--add-dir"] {
            assert!(!co(&a, cam), "không được tự thêm {cam}");
        }

        let mut ch = cau_hinh(NoiChay::ClaudeCode, MucQuyen::ToanQuyen);
        ch.mo_hinh = Some("opus".into());
        ch.tiep_tuc = Some("abc-123".into());
        ch.nao = Some(PathBuf::from(r"D:\A b\.agents"));
        ch.kem_nao = true;
        ch.tep_them = vec![PathBuf::from(r"E:\x.txt")];
        let a = ch.doi_so();
        assert!(co(&a, "--dangerously-skip-permissions") && !co(&a, "--permission-mode"));
        assert!(!co(&a, "--tools") && !co(&a, "--strict-mcp-config") && co(&a, "--permission-prompt-tool"));
        assert_eq!(sau(&a, "--model").as_deref(), Some("opus"));
        assert_eq!(sau(&a, "--resume").as_deref(), Some("abc-123"));
        assert!(!co(&a, "--fork-session"));
        ch.tach = true;
        assert!(co(&ch.doi_so(), "--fork-session"));
        ch.tach = false;
        let v: serde_json::Value = serde_json::from_str(&sau(&a, "--settings").unwrap()).unwrap();
        assert_eq!(v["permissions"]["ask"][0], "Edit(//d/A b/.agents/**)");
        assert_eq!(v["permissions"]["ask"][2], "PowerShell(*.agents*)");
        assert_eq!(v["permissions"]["allow"][0], "Read(//e/x.txt)");
        assert!(sau(&a, "--append-system-prompt").unwrap().contains("chỉ đọc"));
        ch.nao = None;
        ch.tep_them.clear();
        assert!(!co(&ch.doi_so(), "--settings") && !co(&ch.doi_so(), "--permission-prompt-tool"));
        assert!(ch.dong_lenh_hien().contains("claude -p --input-format stream-json"));
    }

    #[test]
    fn co_agy_theo_muc() {
        let a = cau_hinh(NoiChay::Antigravity, MucQuyen::ChiDoc).doi_so();
        assert!(!co(&a, "-p"), "agy không được có -p");
        assert_eq!(sau(&a, "--output-format").as_deref(), Some("stream-json"));
        let v = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap();
        assert_eq!(v(&sau(&a, "--settings").unwrap()), v(SETTINGS_AGY_CHI_DOC));
        assert!(co(&a, "--sandbox") && !co(&a, "--append-system-prompt"));
        let a = cau_hinh(NoiChay::Antigravity, MucQuyen::SuaTep).doi_so();
        assert_eq!(sau(&a, "--mode").as_deref(), Some("auto"));
        assert!(co(&a, "--sandbox"));
        assert_eq!(v(&sau(&a, "--settings").unwrap()), v(SETTINGS_AGY_SUA_TEP));
        let mut ch = cau_hinh(NoiChay::Antigravity, MucQuyen::ToanQuyen);
        ch.tiep_tuc = Some("c0nv".into());
        let a = ch.doi_so();
        assert!(co(&a, "--dangerously-skip-permissions") && !co(&a, "--settings"));
        assert_eq!(sau(&a, "--conversation").as_deref(), Some("c0nv"));
        assert!(!a.iter().any(|s| s.to_string_lossy().starts_with("--app_data_dir")));
        // A conversation of the Antigravity app: the hidden global flag, first; unknown stores are dropped.
        // Hội thoại của app Antigravity: cờ toàn cục ẩn, đứng đầu; kho lạ thì bỏ.
        ch.kho_agy = Some("antigravity".into());
        let a = ch.doi_so();
        assert_eq!(a[ch.chuong_trinh.dau.len()], "--app_data_dir=antigravity");
        ch.kho_agy = Some("../khac".into());
        assert!(!ch.doi_so().iter().any(|s| s.to_string_lossy().starts_with("--app_data_dir")));
        ch.kho_agy = None;
        ch.nao = Some(PathBuf::from(r"D:\A b\.agents"));
        let st = |ch: &CauHinh| -> serde_json::Value { serde_json::from_str(&sau(&ch.doi_so(), "--settings").unwrap()).unwrap() };
        assert_eq!(st(&ch)["permissions"]["deny"], serde_json::json!(["write_file(D:/A b/.agents)"]));
        ch.cho_ghi_nao = true;
        assert!(!co(&ch.doi_so(), "--settings"));
        ch.quyen = MucQuyen::SuaTep;
        assert_eq!(st(&ch)["permissions"]["deny"], serde_json::json!([]));
        ch.cho_ghi_nao = false;
        assert_eq!(st(&ch)["permissions"]["deny"], serde_json::json!(["write_file(D:/A b/.agents)", r"command(regex:(?is).*\.agents.*)"]));
        assert_eq!(st(&ch)["permissions"]["allow"], serde_json::json!(["read_file(*)", "write_file(*)"]));
        // Cài đặt là JSON hợp lệ, đúng luật cấm.
        for s in [SETTINGS_AGY_CHI_DOC, SETTINGS_AGY_SUA_TEP] {
            let v: serde_json::Value = serde_json::from_str(s).unwrap();
            assert_eq!(v["toolPermission"], "request-review");
            assert_eq!(v["permissions"]["deny"].as_array().unwrap().iter().any(|x| x == "command(*)"), s == SETTINGS_AGY_CHI_DOC);
        }
    }

    #[test]
    fn muc_quyen_va_cong_cu() {
        assert_eq!(MucQuyen::tu_khoa("chi-doc"), Some(MucQuyen::ChiDoc));
        assert_eq!(MucQuyen::tu_khoa("sua_tep"), Some(MucQuyen::SuaTep));
        assert_eq!(MucQuyen::tu_khoa("Toan-Quyen"), Some(MucQuyen::ToanQuyen));
        assert_eq!(MucQuyen::tu_khoa("bay"), None);
        assert_eq!(MucQuyen::tu_so(MucQuyen::SuaTep.so()), MucQuyen::SuaTep);
        assert_eq!(muc_can("Bash"), MucQuyen::ToanQuyen);
        for ten in ["write_to_file", "write_file", "edit_file"] {
            assert_eq!(muc_can(ten), MucQuyen::SuaTep);
            assert!(co_the_doi_tep(ten));
        }
        assert_eq!(muc_can("Read"), MucQuyen::ChiDoc);
        assert!(co_the_doi_tep("Edit") && co_the_doi_tep("run_command") && !co_the_doi_tep("Read"));
        assert_eq!(NoiChay::ClaudeCode.mo_hinh_muc(0), None);
        assert_eq!(NoiChay::Antigravity.mo_hinh_muc(1), Some("claude-sonnet-5-5-low"));
    }

    #[test]
    fn doc_phien_ban_va_bien_moi_truong() {
        assert_eq!(doc_ban("2.1.337 (Claude Code)"), Some((2, 1, 337)));
        assert_eq!(doc_ban("2.1.59"), Some((2, 1, 59)));
        assert_eq!(doc_ban("Claude Code"), None);
        assert!((2, 1, 59) < BAN_CO_AUTO && (2, 2, 0) > BAN_CO_AUTO);
        let ch = cau_hinh(NoiChay::ClaudeCode, MucQuyen::ChiDoc);
        if std::env::var_os("CLAUDE_CODE_USE_POWERSHELL_TOOL").is_none() {
            assert_eq!(ch.bien_moi_truong(), vec![("CLAUDE_CODE_USE_POWERSHELL_TOOL", "1")]);
            assert!(ch.dong_lenh_hien().starts_with("CLAUDE_CODE_USE_POWERSHELL_TOOL=1 claude -p"));
        }
        assert!(cau_hinh(NoiChay::Antigravity, MucQuyen::ChiDoc).bien_moi_truong().is_empty());
    }

    #[test]
    fn khong_tim_thay_trong_path_rong() {
        assert_eq!(tim_trong(NoiChay::ClaudeCode, OsStr::new(""), None), None);
        assert_eq!(tim_trong(NoiChay::Antigravity, OsStr::new(""), None), None);
        assert_eq!(NoiChay::tu_khoa("agy"), Some(NoiChay::Antigravity));
        assert_eq!(NoiChay::tu_khoa("anti"), Some(NoiChay::Antigravity));
        assert_eq!(NoiChay::tu_khoa("Claude"), Some(NoiChay::ClaudeCode));
        assert_eq!(NoiChay::tu_khoa("khac"), None);
        assert!(huong_dan_cai(NoiChay::ClaudeCode).contains("claude"));
    }

    #[test]
    fn no_luc_chi_nhan_gia_tri_da_biet() {
        let co = |ch: &CauHinh| {
            let a = ch.doi_so();
            a.iter().position(|s| s == "--effort").map(|i| a[i + 1].to_string_lossy().into_owned())
        };
        for noi in [NoiChay::ClaudeCode, NoiChay::Antigravity] {
            let mut ch = cau_hinh(noi, MucQuyen::ChiDoc);
            assert_eq!(co(&ch), None);
            ch.no_luc = Some(" high ".into());
            assert_eq!(co(&ch).as_deref(), Some("high"));
            // Anything else never reaches the command line.
            // Giá trị khác không bao giờ lên dòng lệnh.
            ch.no_luc = Some("--dangerously-skip-permissions".into());
            assert_eq!(co(&ch), None);
            ch.no_luc = Some(String::new());
            assert_eq!(co(&ch), None);
        }
        // Claude Code older than the checked build has no `--effort`.
        // Claude Code cũ hơn bản đã kiểm chưa có `--effort`.
        let mut cu = cau_hinh(NoiChay::ClaudeCode, MucQuyen::ChiDoc);
        cu.no_luc = Some("max".into());
        cu.ban = Some((2, 1, 59));
        assert_eq!(co(&cu), None);
        cu.ban = Some(BAN_CO_AUTO);
        assert_eq!(co(&cu).as_deref(), Some("max"));

        // agy: an id with its level on the end loses it when another level is sent.
        // agy: mã có mức ở cuối bị bỏ phần mức khi gửi một mức khác.
        let mo_hinh = |ch: &CauHinh| {
            let a = ch.doi_so();
            a.iter().position(|s| s == "--model").map(|i| a[i + 1].to_string_lossy().into_owned())
        };
        let mut agy = cau_hinh(NoiChay::Antigravity, MucQuyen::ChiDoc);
        agy.mo_hinh = Some("claude-opus-5-5-medium".into());
        assert_eq!(mo_hinh(&agy).as_deref(), Some("claude-opus-5-5-medium"));
        agy.no_luc = Some("high".into());
        assert_eq!((mo_hinh(&agy).as_deref(), co(&agy).as_deref()), (Some("claude-opus-5-5"), Some("high")));
        // Claude Code ids are never cut.
        // Mã của Claude Code không bao giờ bị cắt.
        let mut cc = cau_hinh(NoiChay::ClaudeCode, MucQuyen::ChiDoc);
        cc.mo_hinh = Some("vi-du-high".into());
        cc.no_luc = Some("low".into());
        assert_eq!(mo_hinh(&cc).as_deref(), Some("vi-du-high"));
    }

    #[test]
    fn cai_va_dang_nhap() {
        assert!(lenh_cai(NoiChay::ClaudeCode).starts_with("irm https://claude.ai/install.ps1"));
        assert!(lenh_cai(NoiChay::Antigravity).starts_with("irm https://antigravity.google/cli/install.ps1"));
        for noi in [NoiChay::ClaudeCode, NoiChay::Antigravity] {
            assert!(huong_dan_cai(noi).contains(lenh_cai(noi)));
        }
        assert_eq!(doi_so_dang_nhap(NoiChay::ClaudeCode), ["auth", "login"]);
        assert!(doi_so_dang_nhap(NoiChay::Antigravity).is_empty());
        let nha = Path::new("C:/n");
        assert!(tep_cai_dat(NoiChay::ClaudeCode, nha).ends_with(".claude/settings.json"));
        assert!(tep_cai_dat(NoiChay::Antigravity, nha).ends_with(".gemini/antigravity-cli/settings.json"));
        assert_eq!(doc_dang_nhap("{\"loggedIn\": true, \"email\": \"x\"}
"), Some(true));
        assert_eq!(doc_dang_nhap("{\"loggedIn\": false}"), Some(false));
        assert_eq!(doc_dang_nhap("Not logged in"), None);
    }

    #[test]
    fn chay_an_tra_chu_va_dung_khi_qua_han() {
        let cmd = ChuongTrinh { exe: PathBuf::from("cmd.exe"), dau: vec!["/c".into()] };
        assert_eq!(chay_an(&cmd, &["echo", "1.2.3", "(x)"], 10).as_deref().map(str::trim), Some("1.2.3 (x)"));
        assert_eq!(ban_chu(&ChuongTrinh { exe: PathBuf::from("cmd.exe"), dau: vec!["/c".into(), "echo".into(), "1.5.25".into()] }), Some("1.5.25".to_string()));
        let bat_dau = std::time::Instant::now();
        assert_eq!(chay_an(&cmd, &["ping", "-n", "30", "127.0.0.1"], 1), None);
        assert!(bat_dau.elapsed() < std::time::Duration::from_secs(8));
        assert_eq!(chay_an(&ChuongTrinh::don("khong-co-chuong-trinh-nay.exe"), &[], 1), None);
    }
}
