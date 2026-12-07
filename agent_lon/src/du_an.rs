//! Project of a folder and its "brain": the nearest ancestor holding `.agents`, `.agent`, `_agents` or
//! `_agent`. Only the rules and an index of the brain are given to the CLI, never the whole folder.
//! Dự án của một thư mục và "bộ não" của nó: thư mục cha gần nhất có `.agents`, `.agent`, `_agents`
//! hoặc `_agent`. Chỉ đưa cho CLI các quy tắc và mục lục của bộ não, không đưa cả thư mục.

use std::path::{Path, PathBuf};

/// Brain folder names, by priority when one folder holds several.
/// Tên thư mục bộ não, theo thứ tự ưu tiên khi một thư mục có nhiều.
pub const TEN_NAO: [&str; 4] = [".agents", ".agent", "_agents", "_agent"];
/// Rules given to the CLI, in characters (the whole command line must stay under 32,767).
/// Phần quy tắc đưa cho CLI, theo ký tự (cả dòng lệnh phải dưới 32.767).
const TRAN_QUY_TAC: usize = 18_000;
const TRAN_MUC_LUC: usize = 120;
const SAU_MUC_LUC: usize = 3;

/// The brain held directly by `thu_muc`.
/// Bộ não nằm ngay trong `thu_muc`.
pub fn nao_trong(thu_muc: &Path) -> Option<PathBuf> {
    TEN_NAO.iter().map(|t| thu_muc.join(t)).find(|p| p.is_dir())
}

/// Nearest (project root, brain) of `thu_muc`. `nha` (the user's home) is skipped: `~/.agents` holds
/// settings for every project, it does not make the home folder one.
/// (Gốc dự án, bộ não) gần nhất của `thu_muc`. Bỏ qua `nha` (thư mục nhà): `~/.agents` là thiết lập
/// chung cho mọi dự án, không biến thư mục nhà thành một dự án.
pub fn tim_du_an(thu_muc: &Path, nha: &Path) -> Option<(PathBuf, PathBuf)> {
    let k = |p: &Path| p.to_string_lossy().trim_end_matches('\\').to_lowercase();
    let nha = k(nha);
    thu_muc.ancestors().filter(|d| k(d) != nha).find_map(|d| nao_trong(d).map(|n| (d.to_path_buf(), n)))
}

/// Value of the `trigger` / `description` front matter keys, and the text after the front matter.
/// Giá trị khoá `trigger` / `description` ở phần đầu tệp, và phần chữ sau nó.
fn tach_dau(chu: &str) -> (Option<String>, &str) {
    let chu = chu.trim_start_matches('\u{feff}');
    let Some(sau) = chu.strip_prefix("---").filter(|s| s.starts_with(['\r', '\n'])) else { return (None, chu) };
    let Some(het) = sau.find("\n---") else { return (None, chu) };
    let trigger = sau[..het].lines().find_map(|d| d.trim().strip_prefix("trigger:")).map(|v| v.trim().trim_matches(['"', '\'']).to_lowercase());
    let than = &sau[het + 4..];
    (trigger, than.trim_start_matches('-').trim_start())
}

fn tep_md(thu_muc: &Path) -> Vec<PathBuf> {
    let mut ds: Vec<PathBuf> = std::fs::read_dir(thu_muc)
        .into_iter()
        .flatten()
        .flatten()
        .map(|m| m.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|d| d.eq_ignore_ascii_case("md")))
        .collect();
    ds.sort();
    ds
}

/// Rules that always apply: `AGENTS.md` and `rules/*.md` (except those whose `trigger` is not
/// `always_on`). A file that does not fit is named so the CLI reads it itself.
/// Quy tắc luôn áp dụng: `AGENTS.md` và `rules/*.md` (trừ tệp có `trigger` khác `always_on`). Tệp
/// không vừa thì chỉ nêu tên để CLI tự đọc.
pub fn quy_tac(nao: &Path) -> String {
    let mut ra = String::new();
    let mut con = TRAN_QUY_TAC;
    for p in std::iter::once(nao.join("AGENTS.md")).filter(|p| p.is_file()).chain(tep_md(&nao.join("rules"))) {
        let Ok(byte) = std::fs::read(&p) else { continue };
        let chu = String::from_utf8_lossy(&byte);
        let (trigger, than) = tach_dau(&chu);
        if trigger.is_some_and(|t| t != "always_on") || than.trim().is_empty() {
            continue;
        }
        let ten = p.strip_prefix(nao).unwrap_or(&p).display().to_string();
        let dai = than.encode_utf16().count();
        if dai > con {
            ra.push_str(&format!("### {ten}\n(Dài, chưa kèm ở đây: đọc tệp này trước khi làm việc.)\n\n"));
            continue;
        }
        con -= dai;
        ra.push_str(&format!("### {ten}\n{}\n\n", than.trim()));
    }
    ra
}

/// Relative paths of the brain's files (archives skipped).
/// Đường dẫn tương đối của các tệp trong bộ não (bỏ phần lưu trữ).
pub fn muc_luc(nao: &Path) -> Vec<String> {
    fn di(goc: &Path, d: &Path, sau: usize, ra: &mut Vec<String>) {
        let mut ds: Vec<PathBuf> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|m| m.path()).collect();
        ds.sort();
        for p in ds {
            if ra.len() > TRAN_MUC_LUC {
                return;
            }
            let ten = p.file_name().map(|t| t.to_string_lossy().to_lowercase()).unwrap_or_default();
            if matches!(ten.as_str(), "_archive" | "node_modules" | ".git" | "__pycache__") {
                continue;
            }
            let td = p.strip_prefix(goc).unwrap_or(&p).display().to_string();
            if !p.is_dir() {
                ra.push(td);
            } else if sau >= SAU_MUC_LUC {
                ra.push(format!("{td}\\"));
            } else {
                di(goc, &p, sau + 1, ra);
            }
        }
    }
    let mut ra = Vec::new();
    di(nao, nao, 1, &mut ra);
    if ra.len() > TRAN_MUC_LUC {
        ra.truncate(TRAN_MUC_LUC);
        ra.push("…".into());
    }
    ra
}

/// What the CLI is told about the brain. `kem_quy_tac`: include the rules (agy reads them itself when
/// it runs at the project root, Claude Code does not). `cho_ghi`: the user allowed writing to it.
/// Phần nói với CLI về bộ não. `kem_quy_tac`: kèm quy tắc (agy tự đọc khi chạy ở gốc dự án, Claude
/// Code thì không). `cho_ghi`: người dùng đã cho ghi vào đó.
pub fn ngu_canh(nao: &Path, kem_quy_tac: bool, cho_ghi: bool) -> String {
    let mut s = format!("Bộ não bối cảnh của dự án: {}. Ưu tiên quy tắc và kiến thức trong đó.", nao.display());
    s.push_str(if cho_ghi {
        " Người dùng đã cho ghi vào bộ não trong phiên này; chỉ ghi đúng phần được yêu cầu."
    } else {
        " Bộ não đang ở chế độ chỉ đọc: không ghi, đổi tên hay xoá gì trong đó khi người dùng không yêu cầu. Khi được yêu cầu, nêu rõ tệp và nội dung sẽ đổi trước; nếu công cụ ghi bị từ chối thì dừng, không tìm cách khác."
    });
    // agy has no way to ask: the user lifts the block for one turn.
    // agy không có cách hỏi: người dùng gỡ chặn cho một lượt.
    if !cho_ghi && !kem_quy_tac {
        s.push_str(" Cần ghi thì nhờ người dùng bấm vào dòng Bộ não ở khung Agent, chọn Cho ghi một lượt.");
    }
    let muc = muc_luc(nao);
    if !muc.is_empty() {
        s.push_str(&format!("\n\nMục lục (chỉ đọc tệp nào khi cần):\n{}", muc.join("\n")));
    }
    let qt = if kem_quy_tac { quy_tac(nao) } else { String::new() };
    if !qt.is_empty() {
        s.push_str(&format!("\n\nQuy tắc của dự án:\n\n{}", qt.trim_end()));
    }
    s
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    struct Tam(PathBuf);
    impl Drop for Tam {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn tam(ten: &str) -> Tam {
        let p = std::env::temp_dir().join(format!("qlt_du_an_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Tam(p)
    }
    fn ghi(p: PathBuf, chu: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, chu).unwrap();
    }

    #[test]
    fn goc_gan_nhat() {
        let t = tam("goc");
        let khong_nha = Path::new(r"X:\nha");
        for ten in TEN_NAO {
            let g = t.0.join(format!("Dự án {}", ten.trim_matches(['.', '_'])) + &ten[..1].replace('.', "cham"));
            std::fs::create_dir_all(g.join(ten)).unwrap();
            std::fs::create_dir_all(g.join(r"a\b")).unwrap();
            assert_eq!(tim_du_an(&g, khong_nha), Some((g.clone(), g.join(ten))));
            assert_eq!(tim_du_an(&g.join(r"a\b"), khong_nha), Some((g.clone(), g.join(ten))));
            // Inside the brain itself: still the same project.
            // Đứng ngay trong bộ não: vẫn là dự án đó.
            assert_eq!(tim_du_an(&g.join(ten), khong_nha), Some((g.clone(), g.join(ten))));
        }
        // Nested project: the nearest wins; the home folder's own `.agents` does not count.
        // Dự án lồng nhau: gần nhất thắng; `.agents` của chính thư mục nhà không tính.
        let g = t.0.join("ngoai");
        std::fs::create_dir_all(g.join(".agents")).unwrap();
        std::fs::create_dir_all(g.join(r"trong\_agent")).unwrap();
        std::fs::create_dir_all(g.join(r"khac")).unwrap();
        assert_eq!(tim_du_an(&g.join("trong"), khong_nha).unwrap().0, g.join("trong"));
        assert_eq!(tim_du_an(&g.join("khac"), &t.0.join("NGOAI")), None);
    }

    #[test]
    fn quy_tac_va_muc_luc() {
        let t = tam("nao");
        let n = t.0.join(".agents");
        ghi(n.join(r"rules\a.md"), "---\ntrigger: always_on\ndescription: x\n---\nLuật A\n");
        ghi(n.join(r"rules\b.md"), "---\r\ntrigger: manual\r\n---\r\nLuật B");
        ghi(n.join(r"rules\c.md"), "Luật C");
        ghi(n.join(r"rules\d.md"), &"dài ".repeat(TRAN_QUY_TAC));
        ghi(n.join(r"knowledge\k.md"), "kiến thức");
        ghi(n.join(r"_Archive\cu.md"), "cũ");
        let q = quy_tac(&n);
        assert!(q.contains("Luật A") && q.contains("Luật C") && !q.contains("Luật B") && !q.contains("trigger"), "{q}");
        assert!(q.contains(r"rules\d.md") && q.len() < 1000);
        let m = muc_luc(&n);
        assert!(m.contains(&r"knowledge\k.md".to_string()) && m.contains(&r"rules\b.md".to_string()) && !m.iter().any(|x| x.contains("cu.md")));
        let s = ngu_canh(&n, true, false);
        assert!(s.contains("chỉ đọc") && s.contains("Luật A") && !s.contains("kiến thức\n"));
        assert!(!ngu_canh(&n, false, true).contains("Luật A"));
    }
}
