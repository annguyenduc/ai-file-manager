//! Past conversations of a project folder, read from what the two CLIs store themselves (read-only):
//! Claude Code `~/.claude/projects/<folder>/<id>.jsonl`; Antigravity
//! `~/.gemini/antigravity-cli/conversation_summaries.db` and `brain/<id>/…/transcript.jsonl`. These
//! formats are not documented: anything unreadable is skipped.
//! Hội thoại cũ của một thư mục dự án, đọc từ kho của chính hai CLI (chỉ đọc): Claude Code
//! `~/.claude/projects/<thư mục>/<mã>.jsonl`; Antigravity
//! `~/.gemini/antigravity-cli/conversation_summaries.db` và `brain/<mã>/…/transcript.jsonl`. Các định
//! dạng này không có tài liệu: chỗ nào không đọc được thì bỏ qua.

use crate::noi_chay::NoiChay;
use crate::su_kien::mot_dong;
use serde_json::Value;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Marks where the user's own words start in a message the app added notes to.
/// Đánh dấu chỗ bắt đầu lời người dùng trong câu mà ứng dụng có thêm ghi chú.
pub const DAU_YEU_CAU: &str = "Yêu cầu của người dùng:\n";
const TOI_DA: usize = 200;
/// Session files reach hundreds of MB: only their two ends are read.
/// Tệp phiên có khi tới hàng trăm MB: chỉ đọc hai đầu.
const DOC_TEN: u64 = 96 * 1024;
const DOC_LAI: u64 = 2 * 1024 * 1024;
const SO_LOI_HIEN: usize = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoiThoai {
    pub noi: NoiChay,
    pub ma: String,
    pub ten: String,
    /// Last change, seconds since 1970.
    /// Lần đổi cuối, giây từ 1970.
    pub luc: i64,
}

/// One message of a past conversation.
/// Một lời trong hội thoại cũ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoiCu {
    pub nguoi: bool,
    pub chu: String,
}

fn khoa(p: &str) -> String {
    p.replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

/// Folder Claude Code keeps a project's sessions in: everything but ASCII letters and digits is "-".
/// Thư mục Claude Code giữ phiên của một dự án: mọi ký tự khác chữ số ASCII thành "-".
fn ten_thu_muc_claude(goc: &Path) -> String {
    goc.to_string_lossy().encode_utf16().map(|c| char::from_u32(c as u32).filter(char::is_ascii_alphanumeric).unwrap_or('-')).collect()
}

/// `file:///d%3A/A%20B` or `file:///C:/A B` → path key.
/// `file:///d%3A/A%20B` hay `file:///C:/A B` → khoá đường dẫn.
fn khoa_uri(uri: &str) -> String {
    let b = uri.strip_prefix("file:///").unwrap_or(uri).as_bytes();
    let mut ra = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        ra.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    khoa(&String::from_utf8_lossy(&ra))
}

/// JSON lines of the last (`cuoi`) or first `n` bytes of a file; a cut line is dropped.
/// Các dòng JSON của `n` byte cuối (`cuoi`) hay đầu tệp; dòng bị cắt thì bỏ.
fn dong_json(tep: &Path, n: u64, cuoi: bool) -> Vec<Value> {
    let doc = || -> std::io::Result<Vec<u8>> {
        let mut f = std::fs::File::open(tep)?;
        let dai = f.metadata()?.len();
        if cuoi && dai > n {
            f.seek(SeekFrom::Start(dai - n))?;
        }
        let mut v = Vec::new();
        f.take(n).read_to_end(&mut v)?;
        Ok(v)
    };
    doc().unwrap_or_default().split(|c| *c == b'\n').filter_map(|d| serde_json::from_slice(d).ok()).collect()
}

/// The user's own words in a stored message (without the notes added by the app or the CLI).
/// Lời của chính người dùng trong một câu đã lưu (bỏ ghi chú do ứng dụng hay CLI thêm).
fn loi_nguoi(chu: &str) -> String {
    let chu = chu.split_once("<USER_REQUEST>").map_or(chu, |(_, s)| s.split("</USER_REQUEST>").next().unwrap_or(s));
    chu.split_once(DAU_YEU_CAU).map_or(chu, |(_, s)| s).trim().to_string()
}

fn loi_claude(o: &Value) -> Option<LoiCu> {
    let nguoi = match o["type"].as_str()? {
        "user" => true,
        "assistant" => false,
        _ => return None,
    };
    if o["isSidechain"] == true || o["isMeta"] == true || o["isCompactSummary"] == true {
        return None;
    }
    let chu = match &o["message"]["content"] {
        Value::String(s) => s.clone(),
        // Content injected by the CLI and its extensions comes as blocks starting with a tag.
        // Phần do CLI và tiện ích của nó chèn là các khối mở đầu bằng thẻ.
        Value::Array(ds) => {
            let chu: Vec<&str> = ds.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).filter(|s| !nguoi || !s.trim_start().starts_with('<')).collect();
            chu.join("\n\n")
        }
        _ => return None,
    };
    let chu = if nguoi { loi_nguoi(&chu) } else { chu.trim().to_string() };
    (!chu.is_empty() && !(nguoi && chu.starts_with('<'))).then_some(LoiCu { nguoi, chu })
}

fn loi_agy(o: &Value) -> Option<LoiCu> {
    let nguoi = match o["type"].as_str()? {
        "USER_INPUT" => true,
        "PLANNER_RESPONSE" => false,
        _ => return None,
    };
    let chu = o["content"].as_str()?;
    let chu = if nguoi { loi_nguoi(chu) } else { chu.trim().to_string() };
    (!chu.is_empty()).then_some(LoiCu { nguoi, chu })
}

fn cua_claude(goc: &Path, nha: &Path) -> Vec<HoiThoai> {
    let d = nha.join(".claude").join("projects").join(ten_thu_muc_claude(goc));
    let mut tep: Vec<(i64, PathBuf)> = std::fs::read_dir(d)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|m| {
            let p = m.path();
            let ten = p.file_stem()?.to_str()?;
            if p.extension()? != "jsonl" || ten.starts_with("agent-") {
                return None;
            }
            Some((m.metadata().ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64, p))
        })
        .collect();
    tep.sort_by_key(|(luc, _)| std::cmp::Reverse(*luc));
    tep.truncate(TOI_DA);
    let goc_khoa = khoa(&goc.to_string_lossy());
    tep.into_iter()
        .filter_map(|(luc, p)| {
            let cuoi = dong_json(&p, DOC_TEN, true);
            // Two folders can share one encoded name ("a b" and "a-b"): the session says which it is.
            // Hai thư mục có thể trùng tên mã hoá ("a b" và "a-b"): phiên có ghi nó là thư mục nào.
            if cuoi.iter().rev().find_map(|o| o["cwd"].as_str()).is_some_and(|c| { let c = khoa(c); c != goc_khoa && ten_thu_muc_claude(Path::new(&c)) == ten_thu_muc_claude(Path::new(&goc_khoa)) }) {
                return None;
            }
            let lay = |loai: &str, k: &str| cuoi.iter().rev().filter(|o| o["type"] == loai).find_map(|o| o[k].as_str()).map(str::to_string);
            let ten = lay("custom-title", "customTitle")
                .or_else(|| lay("ai-title", "aiTitle"))
                .or_else(|| dong_json(&p, DOC_TEN, false).iter().filter_map(loi_claude).find(|l| l.nguoi).map(|l| l.chu))
                .or_else(|| lay("last-prompt", "lastPrompt").map(|s| loi_nguoi(&s)))?;
            Some(HoiThoai { noi: NoiChay::ClaudeCode, ma: p.file_stem()?.to_str()?.to_string(), ten: mot_dong(&ten, 120), luc })
        })
        .collect()
}

fn kho_agy(nha: &Path) -> PathBuf {
    nha.join(".gemini").join("antigravity-cli")
}

fn ban_ghi_agy(ma: &str, nha: &Path) -> PathBuf {
    kho_agy(nha).join("brain").join(ma).join(".system_generated").join("logs").join("transcript.jsonl")
}

fn cua_agy(goc: &Path, nha: &Path) -> rusqlite::Result<Vec<HoiThoai>> {
    let tep = kho_agy(nha).join("conversation_summaries.db");
    if !tep.is_file() {
        return Ok(Vec::new());
    }
    let kn = rusqlite::Connection::open_with_flags(tep, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    kn.busy_timeout(Duration::from_secs(2))?;
    let goc = khoa(&goc.to_string_lossy());
    // Depth 0 only: deeper ones belong to sub-agents.
    // Chỉ lấy bậc 0: bậc sâu hơn là của tác tử phụ.
    let mut cau = kn.prepare(
        "SELECT conversation_id, title, preview, workspace_uris, CAST(strftime('%s', last_modified_time) AS INTEGER) \
         FROM conversation_summaries WHERE nesting_depth = 0 AND killed = 0 ORDER BY last_modified_time DESC",
    )?;
    let hang = cau.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, Option<i64>>(4)?)))?;
    let mut ra = Vec::new();
    for (ma, ten, xem, uri, luc) in hang.flatten() {
        let uri: Vec<String> = serde_json::from_str(&uri).unwrap_or_default();
        if !uri.iter().any(|u| khoa_uri(u) == goc) {
            continue;
        }
        let ten = if !ten.trim().is_empty() && !ten.starts_with("Ghi chú của trình quản lý tệp") && !ten.starts_with("Bộ não bối cảnh") {
            ten
        } else {
            dong_json(&ban_ghi_agy(&ma, nha), DOC_TEN, false).iter().filter_map(loi_agy).find(|l| l.nguoi).map(|l| l.chu).unwrap_or_else(|| loi_nguoi(&xem))
        };
        ra.push(HoiThoai { noi: NoiChay::Antigravity, ma, ten: mot_dong(&ten, 120), luc: luc.unwrap_or(0) });
        if ra.len() >= TOI_DA {
            break;
        }
    }
    Ok(ra)
}

/// Conversations of both CLIs that ran in `goc`, newest first. Reads the disk: call off the UI thread.
/// Hội thoại của cả hai CLI đã chạy ở `goc`, mới nhất trước. Có đọc đĩa: gọi ngoài luồng giao diện.
pub fn liet_ke(goc: &Path, nha: &Path) -> Vec<HoiThoai> {
    let mut ds = cua_claude(goc, nha);
    ds.extend(cua_agy(goc, nha).unwrap_or_default());
    ds.sort_by_key(|h| std::cmp::Reverse(h.luc));
    ds.truncate(TOI_DA);
    ds
}

/// The last messages of a past conversation (tool calls left out).
/// Các lời cuối của một hội thoại cũ (bỏ phần gọi công cụ).
pub fn doc_lai(h: &HoiThoai, goc: &Path, nha: &Path) -> Vec<LoiCu> {
    let mut ds: Vec<LoiCu> = match h.noi {
        NoiChay::ClaudeCode => {
            let p = nha.join(".claude").join("projects").join(ten_thu_muc_claude(goc)).join(format!("{}.jsonl", h.ma));
            dong_json(&p, DOC_LAI, true).iter().filter_map(loi_claude).collect()
        }
        NoiChay::Antigravity => dong_json(&ban_ghi_agy(&h.ma, nha), DOC_LAI, true).iter().filter_map(loi_agy).collect(),
    };
    ds.drain(..ds.len().saturating_sub(SO_LOI_HIEN));
    ds
}

/// Changed moments ago: probably still open in another window.
/// Vừa đổi ít phút trước: có thể đang mở ở cửa sổ khác.
pub fn vua_dung(h: &HoiThoai) -> bool {
    let gio = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    gio - h.luc < 180
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn khoa_va_ten() {
        assert_eq!(khoa_uri("file:///x%3A/Kho/PLUGIN%20-%20X"), r"x:\kho\plugin - x");
        assert_eq!(khoa_uri("file:///C:/Dự án/a%"), khoa(r"C:\Dự án\a%"));
        assert_eq!(ten_thu_muc_claude(Path::new(r"x:\Kho\APP - Ten du an")), "x--Kho-APP---Ten-du-an");
        assert_eq!(loi_nguoi(&format!("Ghi chú…\n\n{DAU_YEU_CAU}làm đi")), "làm đi");
        assert_eq!(loi_nguoi("<USER_REQUEST>\na\n</USER_REQUEST>\n<X>"), "a");
    }

    #[test]
    fn liet_ke_va_doc_lai() {
        let nha = std::env::temp_dir().join(format!("qlt_hoi_thoai_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&nha);
        let goc = Path::new(r"X:\Dự án");
        let d = nha.join(".claude").join("projects").join(ten_thu_muc_claude(goc));
        std::fs::create_dir_all(&d).unwrap();
        let dong = [
            r#"{"type":"user","cwd":"X:\\Dự án","message":{"content":"câu một"}}"#,
            r#"{"type":"user","isMeta":true,"message":{"content":"ẩn"}}"#,
            r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"kq"}]}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"…"},{"type":"text","text":"trả lời"}]}}"#,
            "hỏng",
        ];
        std::fs::write(d.join("a1.jsonl"), dong.join("\n")).unwrap();
        std::fs::write(d.join("a2.jsonl"), dong[0].replace("Dự án", "Dự-án")).unwrap();
        std::fs::write(d.join("agent-x.jsonl"), dong[0]).unwrap();

        let agy = kho_agy(&nha);
        std::fs::create_dir_all(ban_ghi_agy("b1", &nha).parent().unwrap()).unwrap();
        let kn = rusqlite::Connection::open(agy.join("conversation_summaries.db")).unwrap();
        kn.execute_batch(
            r#"CREATE TABLE conversation_summaries (conversation_id text, title text, preview text, workspace_uris text, last_modified_time datetime, nesting_depth integer, killed numeric);
               INSERT INTO conversation_summaries VALUES
               ('b1','','Ghi chú của trình','["file:///x%3A/D%E1%BB%B1%20%C3%A1n"]','2026-12-06 18:50:33.5753886+00:00',0,0),
               ('b2','con','','["file:///X:/Dự án"]','2026-12-06 18:50:34+00:00',1,0),
               ('b3','khác','','["file:///X:/Khác"]','2026-12-06 18:50:34+00:00',0,0);"#,
        )
        .unwrap();
        drop(kn);
        let ban = format!(
            "{}\n{}\n",
            serde_json::json!({"type": "USER_INPUT", "content": format!("<USER_REQUEST>\nGhi chú\n\n{DAU_YEU_CAU}hỏi agy\n</USER_REQUEST>\n<ADDITIONAL_METADATA>")}),
            serde_json::json!({"type": "PLANNER_RESPONSE", "content": "đáp"})
        );
        std::fs::write(ban_ghi_agy("b1", &nha), ban).unwrap();

        let ds = liet_ke(goc, &nha);
        let ten: Vec<(&str, &str)> = ds.iter().map(|h| (h.ma.as_str(), h.ten.as_str())).collect();
        assert_eq!(ten.len(), 2, "{ten:?}");
        assert!(ten.contains(&("a1", "câu một")) && ten.contains(&("b1", "hỏi agy")), "{ten:?}");
        for (ma, hai) in [("a1", ["câu một", "trả lời"]), ("b1", ["hỏi agy", "đáp"])] {
            let h = ds.iter().find(|h| h.ma == ma).unwrap();
            let l = doc_lai(h, goc, &nha);
            assert_eq!(l.iter().map(|x| x.chu.as_str()).collect::<Vec<_>>(), hai);
            assert!(l[0].nguoi && !l[1].nguoi);
        }
        assert_eq!(ds.iter().find(|h| h.ma == "b1").unwrap().luc, 1_796_583_033);
        let _ = std::fs::remove_dir_all(&nha);
    }
}
