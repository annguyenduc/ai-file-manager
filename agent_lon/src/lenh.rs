//! Lệnh gõ tại chỗ trong ô nhập của khung Agent (ứng dụng tự làm, không gửi cho CLI).
//! Câu bắt đầu bằng "/" mà không phải lệnh ở đây thì gửi nguyên văn cho CLI (lệnh gạch chéo
//! của chính CLI, ví dụ `/usage` của agy).

use crate::noi_chay::{CauHinh, MucQuyen, NoiChay};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LenhCuc {
    /// `/claude`: dùng Claude Code.
    Claude,
    /// `/anti`, `/agy`: dùng Antigravity.
    Anti,
    /// `/moi`: phiên mới (bỏ nối tiếp).
    Moi,
    /// `/dung`: dừng lượt đang chạy.
    Dung,
    /// `/quyen [mức]`: đổi mức quyền (không có đối số: xem mức hiện tại).
    Quyen(Option<String>),
    /// `/model [tên]`: đổi mô hình (không có đối số: xem; `mac-dinh`: để CLI tự chọn).
    MoHinh(Option<String>),
    /// `/cd`: chuyển phiên sang thư mục đang xem.
    Cd,
    /// `/xoa`: xoá màn hình.
    Xoa,
    /// `/giup`: trợ giúp.
    Giup,
}

/// Đọc câu gõ: là lệnh tại chỗ thì trả lệnh; không thì `None` (gửi cho CLI).
pub fn doc_lenh(cau: &str) -> Option<LenhCuc> {
    let t = cau.trim();
    let than = t.strip_prefix('/')?;
    let mut tach = than.splitn(2, char::is_whitespace);
    let ten = tach.next().unwrap_or("").to_lowercase();
    let doi_so = tach.next().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    Some(match ten.as_str() {
        "claude" => LenhCuc::Claude,
        "anti" | "agy" | "antigravity" => LenhCuc::Anti,
        "moi" | "mới" => LenhCuc::Moi,
        "dung" | "dừng" => LenhCuc::Dung,
        "quyen" | "quyền" => LenhCuc::Quyen(doi_so),
        "model" | "mo-hinh" | "mohinh" => LenhCuc::MoHinh(doi_so),
        "cd" => LenhCuc::Cd,
        "xoa" | "xoá" | "xóa" | "clear" => LenhCuc::Xoa,
        "giup" | "giúp" | "?" => LenhCuc::Giup,
        _ => return None,
    })
}

/// Đối số `/model` nghĩa là "để CLI tự chọn".
pub fn la_mac_dinh(ten: &str) -> bool {
    matches!(ten.trim().to_lowercase().as_str(), "mac-dinh" | "mac_dinh" | "macdinh" | "mặc-định" | "default" | "-")
}

/// Trợ giúp (markdown), kèm cờ quyền thật của nơi chạy đang dùng.
pub fn tro_giup(noi: Option<NoiChay>) -> String {
    let mut s = String::from(::loi::ngon_ngu::tr(
        "This panel is a formatted command window connected directly to the real CLI. Enter sends, Shift+Enter adds a new line, ↑/↓ recalls earlier prompts, Esc or Ctrl+C stops the running turn.\n\n\
         **Built-in commands**\n\
         - `/claude`, `/anti` (or `/agy`): switch CLI\n\
         - `/moi`: new session\n\
         - `/dung`: stop the running turn\n\
         - `/quyen chi-doc | sua-tep | toan-quyen`: change the permission level (read-only | edit files | full access)\n\
         - `/model <name>` (or `/model mac-dinh` for the default): change the model\n\
         - `/cd`: move the session to the folder being viewed\n\
         - `/xoa`: clear the screen\n\
         - `/giup`: this help\n\
         - Any other line starting with `/` is sent to the CLI as is.\n\n\
         **Permission levels** (the CLI's own permission mode, like typing flags in a terminal; Claude Code \
         asks \"Allow…?\" right in the panel, click Allow / Deny):\n\
         - Read-only: no file edits; Claude Code asks for anything else, Antigravity blocks it.\n\
         - Edit files: Claude Code runs in auto mode (does safe work on its own, asks only for risky actions); Antigravity does the same with commands kept in a sandbox: they can't write outside the working folder.\n\
         - Full access: every tool, including running commands; must be confirmed each time it is turned on.\n",
        "Khung này là một cửa sổ dòng lệnh đã định dạng, nối thẳng với CLI thật. Enter gửi, Shift+Enter xuống dòng, ↑/↓ gọi lại câu cũ, Esc hoặc Ctrl+C dừng lượt đang chạy.\n\n\
         **Lệnh tại chỗ**\n\
         - `/claude`, `/anti` (hoặc `/agy`): đổi CLI\n\
         - `/moi`: phiên mới\n\
         - `/dung`: dừng lượt đang chạy\n\
         - `/quyen chi-doc | sua-tep | toan-quyen`: đổi mức quyền\n\
         - `/model <tên>` (hoặc `/model mac-dinh`): đổi mô hình\n\
         - `/cd`: chuyển phiên sang thư mục đang xem\n\
         - `/xoa`: xoá màn hình\n\
         - `/giup`: trợ giúp này\n\
         - Câu khác bắt đầu bằng `/` được gửi nguyên văn cho CLI.\n\n\
         **Mức quyền** (là chế độ quyền của chính CLI, như gõ cờ trong terminal; Claude Code \
         hỏi \"Cho phép…?\" ngay trong khung, bấm Cho phép / Từ chối):\n\
         - Chỉ đọc: không sửa tệp; việc khác Claude Code sẽ hỏi, Antigravity thì chặn.\n\
         - Cho sửa tệp: Claude Code chạy chế độ auto (tự làm việc an toàn, chỉ hỏi việc rủi ro); Antigravity cũng vậy, lệnh chạy trong vùng cách ly nên không ghi được ra ngoài thư mục làm việc.\n\
         - Toàn quyền: mọi công cụ, kể cả chạy lệnh; mỗi lần bật phải xác nhận.\n",
    ));
    if let Some(noi) = noi {
        let ten = noi.ten();
        s.push_str(&::loi::trf!("\n**{ten} flags by level**\n", "\n**Cờ của {ten} theo mức**\n"));
        for m in [MucQuyen::ChiDoc, MucQuyen::SuaTep, MucQuyen::ToanQuyen] {
            let co: Vec<String> = CauHinh::co_quyen(noi, m).iter().map(|c| if c.starts_with('{') { format!("'{c}'") } else { c.clone() }).collect();
            s.push_str(&format!("- {}: `{}`\n", m.ten(), co.join(" ")));
        }
    }
    s.push_str(::loi::ngon_ngu::tr(
        "\n**Project and conversations**\n\
         - The nearest folder holding `.agents`, `.agent`, `_agents` or `_agent` is the project root; that folder is the project's brain, read-only until you allow a write.\n\
         - Conversations lists what both CLIs did in this folder; pick one to continue it.\n\
         - Drop files or folders on this pane to attach them; they stay where they are.",
        "\n**Dự án và hội thoại**\n\
         - Thư mục gần nhất có `.agents`, `.agent`, `_agents` hoặc `_agent` là gốc dự án; thư mục đó là bộ não của dự án, chỉ đọc cho tới khi bạn cho ghi.\n\
         - Mục Hội thoại liệt kê việc cả hai CLI đã làm ở thư mục này; chọn một cuộc để làm tiếp.\n\
         - Thả tệp hoặc thư mục vào khung này để đính kèm; chúng vẫn ở nguyên chỗ.",
    ));
    s
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn doc_cac_lenh() {
        assert_eq!(doc_lenh("/claude"), Some(LenhCuc::Claude));
        assert_eq!(doc_lenh("  /AGY "), Some(LenhCuc::Anti));
        assert_eq!(doc_lenh("/anti"), Some(LenhCuc::Anti));
        assert_eq!(doc_lenh("/quyen sua-tep"), Some(LenhCuc::Quyen(Some("sua-tep".into()))));
        assert_eq!(doc_lenh("/quyen"), Some(LenhCuc::Quyen(None)));
        assert_eq!(doc_lenh("/model claude-opus-5-5-high"), Some(LenhCuc::MoHinh(Some("claude-opus-5-5-high".into()))));
        assert_eq!(doc_lenh("/xoá"), Some(LenhCuc::Xoa));
        assert_eq!(doc_lenh("/cd"), Some(LenhCuc::Cd));
        // Lệnh lạ: gửi cho CLI.
        assert_eq!(doc_lenh("/usage"), None);
        assert_eq!(doc_lenh("liệt kê tệp"), None);
        assert!(la_mac_dinh("default") && !la_mac_dinh("opus"));
        let g = tro_giup(Some(NoiChay::Antigravity));
        assert!(g.contains("--dangerously-skip-permissions") && g.contains("request-review"));
    }
}
