//! Markdown for Quick look, block by block: the formatted view draws each block itself (headings
//! in their own sizes, lists with their markers and depth, task boxes, quotes, code, tables as a
//! grid, rules), because Slint's StyledText only styles the text inside one paragraph. Each block
//! keeps its inline text as Markdown (bold, italic, strike, code, links) for StyledText.
//! Also the edits of the formatting bar (bold, heading, list…) on the raw text, by byte offsets.
//!
//! Markdown cho Xem nhanh, theo từng khối: chế độ định dạng tự vẽ từng khối (tiêu đề theo cỡ
//! riêng, danh sách kèm dấu và độ sâu, ô việc, trích dẫn, mã, bảng thành lưới, vạch kẻ), vì
//! StyledText của Slint chỉ tô chữ bên trong một đoạn. Mỗi khối giữ chữ của nó dưới dạng Markdown
//! (đậm, nghiêng, gạch, mã, liên kết) cho StyledText.
//! Cùng các thao tác của thanh định dạng (đậm, tiêu đề, danh sách…) trên chữ thô, theo vị trí byte.

use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// Kind of block (matches KhoiMdGD.kieu in ui/xem_nhanh.slint).
/// Loại khối (khớp KhoiMdGD.kieu trong ui/xem_nhanh.slint).
pub const DOAN: i32 = 0;
pub const TIEU_DE: i32 = 1;
pub const MUC: i32 = 2;
pub const MA: i32 = 4;
pub const BANG: i32 = 5;
pub const VACH: i32 = 6;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Khoi {
    pub kieu: i32,
    /// Heading level 1–6; list depth (0 = top); 0 otherwise.
    /// Cấp tiêu đề 1–6; độ sâu danh sách (0 = ngoài cùng); còn lại 0.
    pub cap: i32,
    /// Quote depth (0: not in a quote). / Độ sâu trích dẫn (0: không trong trích dẫn).
    pub trich: i32,
    /// List marker ("•", "◦", "3."), empty for a task or a following paragraph of the item.
    /// Dấu danh sách ("•", "◦", "3."), trống với ô việc hay đoạn tiếp theo của mục.
    pub dau: String,
    /// Task box: 0 none, 1 open, 2 done. / Ô việc: 0 không có, 1 chưa xong, 2 đã xong.
    pub viec: i32,
    /// Inline Markdown of the text (paragraph, heading, item). / Markdown nội dòng của chữ.
    pub chu: String,
    /// Code: verbatim text and language. / Mã: chữ nguyên văn và ngôn ngữ.
    pub tho: String,
    pub ngon_ngu: String,
    /// Table: rows of plain cells, the first one is the header. / Bảng: các hàng ô chữ thường, hàng đầu là tiêu đề.
    pub bang: Vec<Vec<String>>,
}

/// Backslash-escapes ASCII punctuation, so text is read back as text by StyledText.
/// Thêm gạch chéo trước dấu câu ASCII, để StyledText đọc lại đúng là chữ.
fn thoat(chu: &str, ra: &mut String) {
    for c in chu.chars() {
        if c.is_ascii_punctuation() {
            ra.push('\\');
        }
        ra.push(c);
    }
}

#[derive(Default)]
struct Dung {
    khoi: Vec<Khoi>,
    /// Block being filled (its text goes into `chu`). / Khối đang điền (chữ của nó vào `chu`).
    dang: Option<Khoi>,
    chu: String,
    /// Open lists: next number (None: bullets). / Các danh sách đang mở: số kế tiếp (None: dấu chấm).
    ds: Vec<Option<u64>>,
    /// Depth of the items being filled (their later paragraphs stay indented).
    /// Độ sâu của các mục đang điền (các đoạn sau của mục vẫn thụt vào).
    muc: Vec<i32>,
    trich: i32,
    ma: Option<(String, String)>,
    bang: Option<Vec<Vec<String>>>,
    hang: Vec<String>,
    o: Option<String>,
    lien_ket: Vec<String>,
}

impl Dung {
    fn day(&mut self) {
        if let Some(mut k) = self.dang.take() {
            let chu = std::mem::take(&mut self.chu);
            if !chu.trim().is_empty() || k.viec > 0 || !k.dau.is_empty() {
                k.chu = chu.trim().to_string();
                if k.kieu == TIEU_DE && !k.chu.is_empty() {
                    k.chu = format!("**{}**", k.chu);
                }
                self.khoi.push(k);
            }
        }
        self.chu.clear();
    }

    /// Starts a text block unless one is already open (a tight list item has no paragraph).
    /// Mở một khối chữ nếu chưa có (mục danh sách liền không có đoạn).
    fn mo_doan(&mut self) {
        if self.dang.is_some() {
            return;
        }
        let k = match self.muc.last() {
            Some(&cap) => Khoi { kieu: MUC, cap, trich: self.trich, ..Default::default() },
            None => Khoi { kieu: DOAN, trich: self.trich, ..Default::default() },
        };
        self.dang = Some(k);
    }

    fn chu_noi_dong(&mut self, s: &str) {
        if let Some(o) = self.o.as_mut() {
            o.push_str(s);
        } else if let Some((ma, _)) = self.ma.as_mut() {
            ma.push_str(s);
        } else {
            self.mo_doan();
            thoat(s, &mut self.chu);
        }
    }

    fn dau(&mut self, s: &str) {
        // A heading is bold as a whole: no bold markers inside it.
        // Tiêu đề đậm cả dòng: không có dấu đậm bên trong.
        if s == "**" && self.dang.as_ref().is_some_and(|k| k.kieu == TIEU_DE) {
            return;
        }
        if self.o.is_none() && self.ma.is_none() {
            self.mo_doan();
            self.chu.push_str(s);
        }
    }
}

/// Splits Markdown into blocks for the formatted view.
/// Tách Markdown thành các khối cho chế độ định dạng.
pub fn tach(md: &str) -> Vec<Khoi> {
    let tuy_chon = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut d = Dung::default();
    for su in Parser::new_ext(md, tuy_chon) {
        match su {
            Event::Start(the) => match the {
                Tag::Paragraph => {
                    // A later paragraph of a list item: indented, without a marker.
                    // Đoạn sau của một mục danh sách: thụt vào, không có dấu.
                    d.mo_doan();
                }
                Tag::Heading { level, .. } => {
                    d.day();
                    let cap = match level {
                        HeadingLevel::H1 => 1,
                        HeadingLevel::H2 => 2,
                        HeadingLevel::H3 => 3,
                        HeadingLevel::H4 => 4,
                        HeadingLevel::H5 => 5,
                        HeadingLevel::H6 => 6,
                    };
                    d.dang = Some(Khoi { kieu: TIEU_DE, cap, trich: d.trich, ..Default::default() });
                }
                Tag::BlockQuote(_) => {
                    d.day();
                    d.trich += 1;
                }
                Tag::CodeBlock(kieu) => {
                    d.day();
                    let ngon_ngu = match kieu {
                        CodeBlockKind::Fenced(n) => n.split_whitespace().next().unwrap_or("").to_string(),
                        CodeBlockKind::Indented => String::new(),
                    };
                    d.ma = Some((String::new(), ngon_ngu));
                }
                Tag::List(so) => {
                    d.day();
                    d.ds.push(so);
                }
                Tag::Item => {
                    d.day();
                    let cap = d.ds.len().saturating_sub(1) as i32;
                    let dau = match d.ds.last_mut() {
                        Some(Some(n)) => {
                            let s = format!("{n}.");
                            *n += 1;
                            s
                        }
                        _ => if cap == 0 { "•" } else { "◦" }.to_string(),
                    };
                    d.muc.push(cap);
                    d.dang = Some(Khoi { kieu: MUC, cap, trich: d.trich, dau, ..Default::default() });
                }
                Tag::Table(_) => {
                    d.day();
                    d.bang = Some(Vec::new());
                }
                Tag::TableHead | Tag::TableRow => d.hang.clear(),
                Tag::TableCell => d.o = Some(String::new()),
                Tag::Emphasis => d.dau("*"),
                Tag::Strong => d.dau("**"),
                Tag::Strikethrough => d.dau("~~"),
                Tag::Link { dest_url, .. } => {
                    d.lien_ket.push(dest_url.to_string());
                    d.dau("[");
                }
                Tag::Image { .. } => d.dau("*"),
                _ => {}
            },
            Event::End(the) => match the {
                TagEnd::Paragraph | TagEnd::Heading(_) => {
                    d.day();
                }
                TagEnd::BlockQuote(_) => {
                    d.day();
                    d.trich -= 1;
                }
                TagEnd::CodeBlock => {
                    if let Some((tho, ngon_ngu)) = d.ma.take() {
                        d.khoi.push(Khoi { kieu: MA, trich: d.trich, cap: d.muc.last().map_or(0, |c| c + 1), tho: tho.trim_end_matches('\n').to_string(), ngon_ngu, ..Default::default() });
                    }
                }
                TagEnd::List(_) => {
                    d.day();
                    d.ds.pop();
                }
                TagEnd::Item => {
                    d.day();
                    d.muc.pop();
                }
                TagEnd::Table => {
                    if let Some(bang) = d.bang.take() {
                        d.khoi.push(Khoi { kieu: BANG, trich: d.trich, bang, ..Default::default() });
                    }
                }
                TagEnd::TableHead | TagEnd::TableRow => {
                    let hang = std::mem::take(&mut d.hang);
                    if let Some(b) = d.bang.as_mut() {
                        b.push(hang);
                    }
                }
                TagEnd::TableCell => {
                    if let Some(o) = d.o.take() {
                        d.hang.push(o.trim().to_string());
                    }
                }
                TagEnd::Emphasis | TagEnd::Image => d.dau("*"),
                TagEnd::Strong => d.dau("**"),
                TagEnd::Strikethrough => d.dau("~~"),
                TagEnd::Link => {
                    let dich = d.lien_ket.pop().unwrap_or_default();
                    if d.o.is_none() && d.ma.is_none() {
                        d.chu.push_str("](");
                        d.chu.push_str(&dich.replace(')', "%29").replace(' ', "%20"));
                        d.chu.push(')');
                    }
                }
                _ => {}
            },
            Event::Text(t) => d.chu_noi_dong(&t),
            Event::Code(t) => {
                if let Some(o) = d.o.as_mut() {
                    o.push_str(&t);
                } else {
                    d.mo_doan();
                    let rao = if t.contains('`') { "`` " } else { "`" };
                    d.chu.push_str(rao);
                    d.chu.push_str(&t);
                    d.chu.push_str(&rao.chars().rev().collect::<String>());
                }
            }
            Event::Html(t) | Event::InlineHtml(t) => d.chu_noi_dong(&t),
            Event::SoftBreak => d.chu_noi_dong(" "),
            Event::HardBreak => {
                if d.o.is_none() && d.ma.is_none() {
                    d.chu.push_str("  \n");
                }
            }
            Event::Rule => {
                d.day();
                d.khoi.push(Khoi { kieu: VACH, trich: d.trich, ..Default::default() });
            }
            Event::TaskListMarker(xong) => {
                if let Some(k) = d.dang.as_mut() {
                    k.viec = if xong { 2 } else { 1 };
                    k.dau.clear();
                }
            }
            _ => {}
        }
    }
    d.day();
    d.khoi
}

// ----- Formatting bar / Thanh định dạng -----

fn ve_bien(chu: &str, i: usize) -> usize {
    let mut i = i.min(chu.len());
    while !chu.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// Start of the line holding byte `i`. / Đầu dòng chứa byte `i`.
fn dau_dong(chu: &str, i: usize) -> usize {
    chu[..i].rfind('\n').map_or(0, |j| j + 1)
}

/// Applies formatting `kieu` to the selection `neo`..`con_tro` (byte offsets, either order).
/// Returns the new text and the new selection (start, end).
/// Kinds: "dam", "nghieng", "gach", "ma" (wrap the selection); "h1", "h2", "h3", "ds", "so",
/// "viec", "trich" (line prefixes, toggled); "lien_ket"; "bang", "vach" (inserted blocks).
/// Áp định dạng `kieu` lên vùng chọn `neo`..`con_tro` (vị trí byte, thứ tự nào cũng được).
/// Trả về chữ mới và vùng chọn mới (đầu, cuối).
/// Loại: "dam", "nghieng", "gach", "ma" (bọc vùng chọn); "h1", "h2", "h3", "ds", "so", "viec",
/// "trich" (tiền tố dòng, bật / tắt); "lien_ket"; "bang", "vach" (chèn khối).
pub fn dinh_dang(chu: &str, kieu: &str, neo: usize, con_tro: usize) -> (String, usize, usize) {
    let (a, b) = (ve_bien(chu, neo.min(con_tro)), ve_bien(chu, neo.max(con_tro)));
    let chon = &chu[a..b];
    let boc = |trai: &str, phai: &str, mau: &str| -> (String, usize, usize) {
        // Already wrapped: unwrap. / Đã bọc sẵn: gỡ ra.
        if a >= trai.len() && chu[..a].ends_with(trai) && chu[b..].starts_with(phai) {
            let s = format!("{}{}{}", &chu[..a - trai.len()], chon, &chu[b + phai.len()..]);
            return (s, a - trai.len(), b - trai.len());
        }
        let giua = if chon.is_empty() { mau } else { chon };
        let s = format!("{}{trai}{giua}{phai}{}", &chu[..a], &chu[b..]);
        (s, a + trai.len(), a + trai.len() + giua.len())
    };
    match kieu {
        "dam" => boc("**", "**", "chữ đậm"),
        "nghieng" => boc("*", "*", "chữ nghiêng"),
        "gach" => boc("~~", "~~", "chữ gạch"),
        "ma" if chon.contains('\n') => boc("```\n", "\n```", ""),
        "ma" => boc("`", "`", "mã"),
        "lien_ket" => {
            let ten = if chon.is_empty() { "liên kết" } else { chon };
            let s = format!("{}[{ten}](https://){}", &chu[..a], &chu[b..]);
            // The address is selected, ready to be typed over. / Chọn sẵn địa chỉ để gõ đè.
            let u = a + 1 + ten.len() + 2;
            (s, u, u + "https://".len())
        }
        "bang" | "vach" => {
            let khoi = if kieu == "bang" { "| Cột 1 | Cột 2 |\n|---|---|\n| | |\n" } else { "---\n" };
            // On a line of its own, with a blank line before (Markdown needs it).
            // Trên một dòng riêng, có dòng trống phía trước (Markdown cần vậy).
            let truoc = &chu[..b];
            let them_truoc = if truoc.is_empty() || truoc.ends_with("\n\n") { "" } else if truoc.ends_with('\n') { "\n" } else { "\n\n" };
            let s = format!("{truoc}{them_truoc}{khoi}{}", &chu[b..]);
            let c = b + them_truoc.len() + khoi.len();
            (s, c, c)
        }
        _ => {
            let tien_to = match kieu {
                "h1" => "# ",
                "h2" => "## ",
                "h3" => "### ",
                "ds" => "- ",
                "so" => "1. ",
                "viec" => "- [ ] ",
                "trich" => "> ",
                _ => return (chu.to_string(), a, b),
            };
            let tieu_de = kieu.starts_with('h');
            let dau = dau_dong(chu, a);
            let het = chu[b..].find('\n').map_or(chu.len(), |j| b + j);
            let dong: Vec<&str> = chu[dau..het].split('\n').collect();
            // Prefix already on every line: remove it; else add it (a heading replaces any other level).
            // Mọi dòng đã có tiền tố: bỏ đi; không thì thêm (tiêu đề thay cấp tiêu đề khác).
            let bo_tieu_de = |l: &str| -> String {
                let t = l.trim_start_matches('#');
                if t.len() < l.len() && t.starts_with(' ') { t[1..].to_string() } else { l.to_string() }
            };
            let da_co = dong.iter().all(|l| l.starts_with(tien_to));
            let moi: Vec<String> = dong
                .iter()
                .map(|l| {
                    if da_co {
                        l[tien_to.len()..].to_string()
                    } else if tieu_de {
                        format!("{tien_to}{}", bo_tieu_de(l))
                    } else {
                        format!("{tien_to}{l}")
                    }
                })
                .collect();
            let doan = moi.join("\n");
            let s = format!("{}{doan}{}", &chu[..dau], &chu[het..]);
            (s.clone(), dau, dau + doan.len())
        }
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    fn kieu(ds: &[Khoi]) -> Vec<i32> {
        ds.iter().map(|k| k.kieu).collect()
    }

    #[test]
    fn tach_cac_loai_khoi() {
        let md = "# Tiêu đề\n\nĐoạn **đậm** và `mã`.\n\n## Cấp hai\n\n- Một\n- Hai\n  - Con\n\n1. Đầu\n2. Sau\n\n- [ ] Chưa\n- [x] Xong\n\n> Trích\n\n```rust\nfn a() {}\n```\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\n---\n";
        let k = tach(md);
        assert_eq!(kieu(&k), [TIEU_DE, DOAN, TIEU_DE, MUC, MUC, MUC, MUC, MUC, MUC, MUC, DOAN, MA, BANG, VACH]);
        assert_eq!((k[0].cap, k[0].chu.as_str()), (1, "**Tiêu đề**"));
        assert_eq!(k[1].chu, "Đoạn **đậm** và `mã`\\.");
        assert_eq!(k[2].cap, 2);
        assert_eq!((k[3].dau.as_str(), k[3].cap, k[3].chu.as_str()), ("•", 0, "Một"));
        assert_eq!((k[5].dau.as_str(), k[5].cap), ("◦", 1));
        assert_eq!((k[6].dau.as_str(), k[7].dau.as_str()), ("1.", "2."));
        assert_eq!((k[8].viec, k[9].viec, k[8].dau.as_str()), (1, 2, ""));
        assert_eq!((k[10].trich, k[10].chu.as_str()), (1, "Trích"));
        assert_eq!((k[11].tho.as_str(), k[11].ngon_ngu.as_str()), ("fn a() {}", "rust"));
        assert_eq!(k[12].bang, [vec!["A".to_string(), "B".into()], vec!["1".into(), "2".into()]]);
        // Every text block is valid StyledText Markdown. / Mọi khối chữ là Markdown hợp lệ cho StyledText.
        for b in &k {
            if !b.chu.is_empty() {
                assert!(slint::StyledText::from_markdown(&b.chu).is_ok(), "{}", b.chu);
            }
        }
    }

    #[test]
    fn chu_dac_biet_va_lien_ket() {
        // A destination with a space is not a link in CommonMark: it stays text.
        // Địa chỉ có dấu cách không phải liên kết theo CommonMark: giữ nguyên là chữ.
        let k = tach("Giá <b>1*2</b> [trang](https://a.b/c(1)) [x](a b) ~~cũ~~\n");
        assert_eq!(k.len(), 1);
        assert!(k[0].chu.contains("[trang](https://a.b/c(1%29)"), "{}", k[0].chu);
        assert!(k[0].chu.contains("\\[x\\]\\(a b\\)"), "{}", k[0].chu);
        assert!(k[0].chu.contains("~~cũ~~"));
        assert!(slint::StyledText::from_markdown(&k[0].chu).is_ok(), "{}", k[0].chu);
    }

    #[test]
    fn dinh_dang_boc_va_go() {
        // Byte offsets: "à" takes two bytes. / Vị trí byte: "à" chiếm hai byte.
        let (s, a, b) = dinh_dang("xin chào", "dam", 4, "xin chào".len());
        assert_eq!((s.as_str(), &s[a..b]), ("xin **chào**", "chào"));
        let (s2, _, _) = dinh_dang(&s, "dam", a, b);
        assert_eq!(s2, "xin chào");
        let (s, a, b) = dinh_dang("ab", "nghieng", 2, 2);
        assert_eq!(&s[a..b], "chữ nghiêng");
        let (s, a, b) = dinh_dang("xem đây", "lien_ket", 4, 9);
        assert_eq!((s.as_str(), &s[a..b]), ("xem [đây](https://)", "https://"));
    }

    #[test]
    fn dinh_dang_tien_to_dong() {
        let (s, _, _) = dinh_dang("một\nhai", "ds", 0, "một\nhai".len());
        assert_eq!(s, "- một\n- hai");
        let (s, _, _) = dinh_dang(&s, "ds", 0, 2);
        assert_eq!(s, "một\n- hai");
        let (s, _, _) = dinh_dang("## Cũ", "h1", 3, 3);
        assert_eq!(s, "# Cũ");
        let (s, _, _) = dinh_dang("# Cũ", "h1", 2, 2);
        assert_eq!(s, "Cũ");
        let (s, c, _) = dinh_dang("đoạn", "bang", "đoạn".len(), "đoạn".len());
        assert!(s.starts_with("đoạn\n\n| Cột 1 |") && c == s.len());
    }
}
