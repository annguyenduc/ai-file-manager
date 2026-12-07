//! Word documents (.docx, .docm, .dotx) laid out into pages: styles, fonts, alignment, spacing,
//! numbering, tables with borders and shading, pictures, text boxes, headers and footers. A close
//! preview, not Word's own layout: line and page breaks can differ slightly.
//! Tài liệu Word (.docx, .docm, .dotx) dàn thành trang: kiểu, phông, canh lề, giãn dòng, đánh số,
//! bảng có viền và nền, ảnh, hộp chữ, đầu trang, chân trang. Bản xem nhanh sát nội dung, không
//! phải bộ dàn trang của Word: chỗ ngắt dòng, ngắt trang có thể lệch chút ít.
use super::goi::{doc, mau_hex, ChuDe, Goi, Nut, NutXml, QuanHe};
use super::ve::{BoVe, Canh, GianDong, Hinh, KieuChu, Trang, THUT};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

/// Pages laid out at most. / Dàn tối đa chừng này trang.
const TOI_DA_TRANG: usize = 300;
/// EMU per point. / Số EMU mỗi điểm in.
const EMU: f32 = 12700.0;

#[derive(Clone, Default)]
struct DoanTT {
    canh: Option<Canh>,
    truoc: Option<f32>,
    sau: Option<f32>,
    dong: Option<GianDong>,
    trai: Option<f32>,
    phai: Option<f32>,
    dau: Option<f32>,
    so: Option<(String, usize)>,
    nen: Option<Option<u32>>,
    ngat: Option<bool>,
    lien: Option<bool>,
    giu: Option<bool>,
    tab_phai: Option<f32>,
    vien_tren: Option<(u32, f32)>,
    vien_duoi: Option<(u32, f32)>,
}

#[derive(Clone, Default)]
struct ChuTT {
    phong: Option<String>,
    co: Option<f32>,
    dam: Option<bool>,
    nghieng: Option<bool>,
    gach: Option<bool>,
    ngang: Option<bool>,
    hoa: Option<bool>,
    an: Option<bool>,
    nho: Option<bool>,
    /// `Some(None)` = automatic. / `Some(None)` = tự động.
    mau: Option<Option<u32>>,
    nen: Option<Option<u32>>,
}

macro_rules! de {
    ($a:expr, $b:expr, $($t:ident),*) => { $( if $b.$t.is_some() { $a.$t = $b.$t.clone(); } )* };
}

impl DoanTT {
    fn de_len(&mut self, b: &DoanTT) {
        de!(self, b, canh, truoc, sau, dong, trai, phai, dau, so, nen, ngat, lien, giu, tab_phai, vien_tren, vien_duoi);
    }
}

impl ChuTT {
    fn de_len(&mut self, b: &ChuTT) {
        de!(self, b, phong, co, dam, nghieng, gach, ngang, hoa, an, nho, mau, nen);
    }
    fn kieu(&self, tu_dong: u32) -> KieuChu {
        let co = self.co.unwrap_or(10.0);
        KieuChu {
            phong: self.phong.clone().unwrap_or_else(|| "Times New Roman".into()),
            co: if self.nho == Some(true) { co * 0.65 } else { co },
            dam: self.dam == Some(true),
            nghieng: self.nghieng == Some(true),
            gach: self.gach == Some(true),
            gach_ngang: self.ngang == Some(true),
            mau: self.mau.flatten().unwrap_or(tu_dong),
            nen: self.nen.flatten(),
        }
    }
}

#[derive(Clone, Default)]
struct BangTT {
    /// top, left, bottom, right, insideH, insideV; `Some(None)`: no line.
    /// trên, trái, dưới, phải, ngang trong, dọc trong; `Some(None)`: không kẻ.
    vien: [Option<Option<(u32, f32)>>; 6],
    /// top, right, bottom, left. / trên, phải, dưới, trái.
    le: [Option<f32>; 4],
    dau_nen: Option<u32>,
    dau_chu: ChuTT,
    soc: Option<u32>,
    doan: DoanTT,
    chu: ChuTT,
}

impl BangTT {
    fn de_len(&mut self, b: &BangTT) {
        for i in 0..6 {
            self.vien[i] = b.vien[i].or(self.vien[i]);
        }
        for i in 0..4 {
            self.le[i] = b.le[i].or(self.le[i]);
        }
        de!(self, b, dau_nen, soc);
        self.dau_chu.de_len(&b.dau_chu);
    }
}

#[derive(Default)]
struct Kieu {
    cha: Option<String>,
    doan: DoanTT,
    chu: ChuTT,
    bang: BangTT,
}

struct CapSo {
    kieu: String,
    mau: String,
    dau: i32,
    doan: DoanTT,
    chu: ChuTT,
    ky_hieu: bool,
}

/// One piece of the flow: unbreakable, or splittable between text lines.
/// Một mẩu của dòng nội dung: không tách được, hoặc tách giữa các dòng chữ.
#[derive(Default)]
struct Mau {
    truoc: f32,
    sau: f32,
    rong: f32,
    cao: f32,
    /// Line heights when the piece can be split between lines. / Chiều cao từng dòng khi tách được.
    dong: Vec<f32>,
    hinh: Vec<Hinh>,
    ngat: bool,
    giu: bool,
    lien: Option<String>,
    /// Absolute position on the page: does not move the flow. / Nằm ở chỗ định sẵn: không đẩy dòng nội dung.
    noi: Option<(MocNoi, MocNoi)>,
}

impl Mau {
    fn trong_dong(&self) -> bool {
        self.noi.is_none() && !self.hinh.is_empty()
    }
}

/// Position of a floating object on one axis: reference (0 page, 1 margin, 2 paragraph) and place.
/// Vị trí của vật nổi theo một trục: mốc (0 trang, 1 lề, 2 đoạn) và chỗ đặt.
#[derive(Clone, Copy)]
struct MocNoi {
    moc: u8,
    cho: ChoNoi,
}

#[derive(Clone, Copy)]
enum ChoNoi {
    Lech(f32),
    Giua,
    Cuoi,
}

impl MocNoi {
    fn giai(self, trang: f32, le1: f32, le2: f32, doan: f32, co: f32) -> f32 {
        let (goc, dai) = match self.moc {
            0 => (0.0, trang),
            1 => (le1, trang - le1 - le2),
            _ => (doan, trang - le1 - le2),
        };
        match self.cho {
            ChoNoi::Lech(v) => goc + v,
            ChoNoi::Giua => goc + (dai - co) / 2.0,
            ChoNoi::Cuoi => goc + dai - co,
        }
    }
}

struct Phan<'g> {
    goi: &'g Goi,
    qh: QuanHe,
}

impl Phan<'_> {
    fn anh(&self, id: &str) -> Option<Rc<Vec<u8>>> {
        self.goi.anh(&self.qh.get(id)?.1)
    }
}

/// Where a paragraph sits: width, fill behind it, table style.
/// Nơi đặt đoạn: bề rộng, nền phía sau, kiểu bảng.
#[derive(Clone, Copy)]
struct Cho<'b> {
    rong: f32,
    nen: Option<u32>,
    bang: Option<&'b BangTT>,
    dau_bang: bool,
    sau: usize,
}

struct BoWord<'g> {
    ve: &'g BoVe,
    goi: &'g Goi,
    cd: ChuDe,
    goc_doan: DoanTT,
    goc_chu: ChuTT,
    mac_dinh: Option<String>,
    kieu: HashMap<String, Kieu>,
    so: HashMap<String, HashMap<usize, CapSo>>,
    dem: RefCell<HashMap<String, [Option<i32>; 9]>>,
    /// (page, total) while a header or footer is laid out; `None` in the body.
    /// (trang, tổng) khi đang dàn đầu / chân trang; `None` trong thân bài.
    trang: Cell<Option<(usize, usize)>>,
    /// A page-number field was met. / Đã gặp trường số trang.
    co_so: Cell<bool>,
}

const BEN: [&[&str]; 4] = [&["top"], &["right", "end"], &["bottom"], &["left", "start"]];

fn twip(n: Nut, ten: &str) -> Option<f32> {
    n.so(ten).map(|v| v / 20.0)
}

fn mot_trong<'a>(n: Nut<'a>, cac: &[&str]) -> Option<Nut<'a>> {
    cac.iter().find_map(|t| n.con(t))
}

fn net_vien(n: Nut) -> Option<(u32, f32)> {
    match n.tt("val") {
        None | Some("nil" | "none") => None,
        _ => Some((n.tt("color").and_then(mau_hex).unwrap_or(0), (n.so("sz").unwrap_or(4.0) / 8.0).clamp(0.25, 6.0))),
    }
}

fn nen_cua(n: Nut) -> Option<u32> {
    n.con("shd").and_then(|s| s.tt("fill")).and_then(mau_hex)
}

/// Highlighter colours. / Màu bút tô.
fn mau_to(ten: &str) -> Option<u32> {
    Some(match ten {
        "yellow" => 0xFFFF00,
        "green" => 0x00FF00,
        "cyan" => 0x00FFFF,
        "magenta" => 0xFF00FF,
        "blue" => 0x0000FF,
        "red" => 0xFF0000,
        "darkBlue" => 0x000080,
        "darkCyan" => 0x008080,
        "darkGreen" => 0x008000,
        "darkMagenta" => 0x800080,
        "darkRed" => 0x800000,
        "darkYellow" => 0x808000,
        "darkGray" => 0x808080,
        "lightGray" => 0xC0C0C0,
        "black" => 0,
        _ => return None,
    })
}

/// Automatic text is white on a dark fill. / Chữ màu tự động là trắng trên nền tối.
fn chu_tren(nen: Option<u32>) -> u32 {
    match nen {
        Some(m) if ((m >> 16) & 255) * 299 + ((m >> 8) & 255) * 587 + (m & 255) * 114 < 96_000 => 0xFFFFFF,
        _ => 0,
    }
}

impl<'g> BoWord<'g> {
    fn moi(ve: &'g BoVe, goi: &'g Goi) -> Self {
        let mut b = BoWord {
            ve,
            goi,
            cd: ChuDe::doc(goi, "word/theme/theme1.xml"),
            goc_doan: DoanTT::default(),
            goc_chu: ChuTT::default(),
            mac_dinh: None,
            kieu: HashMap::new(),
            so: HashMap::new(),
            dem: RefCell::default(),
            trang: Cell::default(),
            co_so: Cell::default(),
        };
        b.nap_kieu();
        b.nap_so();
        b
    }

    fn doc_chu_tt(&self, n: Option<Nut>) -> ChuTT {
        let Some(n) = n else { return ChuTT::default() };
        let phong = n.con("rFonts").and_then(|f| {
            let chu_de = f.tt("asciiTheme").or(f.tt("hAnsiTheme")).and_then(|t| if t.starts_with("major") { self.cd.phong_de.clone() } else { self.cd.phong_than.clone() });
            chu_de.or_else(|| f.tt("ascii").or(f.tt("hAnsi")).map(str::to_string))
        });
        ChuTT {
            phong,
            co: n.con("sz").and_then(|s| s.so("val")).map(|v| v / 2.0),
            dam: n.bat("b"),
            nghieng: n.bat("i"),
            gach: n.bat("u"),
            ngang: n.bat("strike"),
            hoa: n.bat("caps").or(n.bat("smallCaps")),
            an: n.bat("vanish"),
            nho: n.con("vertAlign").map(|v| v.tt("val") != Some("baseline")),
            mau: n.con("color").map(|c| c.tt("val").and_then(mau_hex).or_else(|| c.tt("themeColor").and_then(|t| self.cd.lay(t)))),
            nen: n.con("highlight").map(|h| h.tt("val").and_then(mau_to)).or_else(|| n.con("shd").map(|_| nen_cua(n))),
        }
    }

    fn doc_doan_tt(&self, n: Option<Nut>) -> DoanTT {
        let Some(n) = n else { return DoanTT::default() };
        let gian = n.con("spacing");
        let thut = n.con("ind");
        let vien = |ten: &str| n.con("pBdr").and_then(|b| b.con(ten)).and_then(net_vien);
        let cach = |ten: &str, tu: &str| gian.and_then(|g| if g.tt(tu) == Some("1") { Some(14.0) } else { twip(g, ten) });
        DoanTT {
            canh: n.con("jc").and_then(|j| j.tt("val")).map(|v| match v {
                "center" => Canh::Giua,
                "right" | "end" => Canh::Phai,
                "both" | "distribute" => Canh::Deu,
                _ => Canh::Trai,
            }),
            truoc: cach("before", "beforeAutospacing"),
            sau: cach("after", "afterAutospacing"),
            dong: gian.and_then(|g| {
                let l = g.so("line")?;
                Some(match g.tt("lineRule") {
                    Some("exact") => GianDong::Dung(l / 20.0),
                    Some("atLeast") => GianDong::ItNhat(l / 20.0),
                    _ => GianDong::Lan(l / 240.0),
                })
            }),
            trai: thut.and_then(|t| twip(t, "left").or(twip(t, "start"))),
            phai: thut.and_then(|t| twip(t, "right").or(twip(t, "end"))),
            dau: thut.and_then(|t| twip(t, "hanging").map(|v| -v).or(twip(t, "firstLine"))),
            so: n.con("numPr").and_then(|p| Some((p.con("numId")?.tt("val")?.to_string(), p.con("ilvl").and_then(|l| l.so("val")).unwrap_or(0.0) as usize))),
            nen: n.con("shd").map(|_| nen_cua(n)),
            ngat: n.bat("pageBreakBefore"),
            lien: n.bat("contextualSpacing"),
            giu: n.bat("keepNext"),
            tab_phai: n.con("tabs").and_then(|t| t.cac("tab").filter(|c| matches!(c.tt("val"), Some("right" | "end"))).filter_map(|c| twip(c, "pos")).next_back()),
            vien_tren: vien("top"),
            vien_duoi: vien("bottom"),
        }
    }

    fn doc_bang_tt(&self, n: Option<Nut>) -> BangTT {
        let mut b = BangTT::default();
        let Some(n) = n else { return b };
        if let Some(v) = n.con("tblBorders") {
            for (i, cac) in [&["top"][..], &["left", "start"], &["bottom"], &["right", "end"], &["insideH"], &["insideV"]].into_iter().enumerate() {
                b.vien[i] = mot_trong(v, cac).map(net_vien);
            }
        }
        if let Some(l) = n.con("tblCellMar") {
            for (i, cac) in BEN.into_iter().enumerate() {
                b.le[i] = mot_trong(l, cac).and_then(|m| twip(m, "w"));
            }
        }
        b
    }

    fn nap_kieu(&mut self) {
        let Some(chu) = self.goi.chu("word/styles.xml") else { return };
        let Ok(d) = doc(&chu) else { return };
        let g = d.root_element();
        self.goc_chu = self.doc_chu_tt(g.tim("docDefaults/rPrDefault/rPr"));
        self.goc_doan = self.doc_doan_tt(g.tim("docDefaults/pPrDefault/pPr"));
        for s in g.cac("style") {
            let Some(id) = s.tt("styleId") else { continue };
            if matches!(s.tt("default"), Some("1" | "true")) && s.tt("type") == Some("paragraph") {
                self.mac_dinh = Some(id.to_string());
            }
            let mut bang = self.doc_bang_tt(s.con("tblPr"));
            for dk in s.cac("tblStylePr") {
                match dk.tt("type") {
                    Some("firstRow") => {
                        bang.dau_nen = dk.con("tcPr").and_then(nen_cua);
                        bang.dau_chu = self.doc_chu_tt(dk.con("rPr"));
                    }
                    Some("band1Horz") => bang.soc = dk.con("tcPr").and_then(nen_cua),
                    _ => {}
                }
            }
            let k = Kieu { cha: s.con("basedOn").and_then(|b| b.tt("val")).map(str::to_string), doan: self.doc_doan_tt(s.con("pPr")), chu: self.doc_chu_tt(s.con("rPr")), bang };
            self.kieu.insert(id.to_string(), k);
        }
    }

    fn nap_so(&mut self) {
        let Some(chu) = self.goi.chu("word/numbering.xml") else { return };
        let Ok(d) = doc(&chu) else { return };
        let g = d.root_element();
        for n in g.cac("num") {
            let (Some(id), Some(goc)) = (n.tt("numId"), n.con("abstractNumId").and_then(|a| a.tt("val"))) else { continue };
            let Some(a) = g.cac("abstractNum").find(|x| x.tt("abstractNumId") == Some(goc)) else { continue };
            let mut cap = HashMap::new();
            for l in a.cac("lvl") {
                let i = l.so("ilvl").unwrap_or(0.0) as usize;
                let rieng = n.cac("lvlOverride").find(|o| o.so("ilvl") == Some(i as f32)).and_then(|o| o.con("startOverride"));
                let phong = l.tim("rPr/rFonts").and_then(|f| f.tt("ascii")).unwrap_or("");
                cap.insert(
                    i,
                    CapSo {
                        kieu: l.con("numFmt").and_then(|f| f.tt("val")).unwrap_or("decimal").to_string(),
                        mau: l.con("lvlText").and_then(|f| f.tt("val")).unwrap_or("").to_string(),
                        dau: rieng.or(l.con("start")).and_then(|s| s.so("val")).unwrap_or(1.0) as i32,
                        doan: self.doc_doan_tt(l.con("pPr")),
                        chu: self.doc_chu_tt(l.con("rPr")),
                        ky_hieu: ["Symbol", "Wingdings", "Courier New"].iter().any(|p| phong.starts_with(p)),
                    },
                );
            }
            self.so.insert(id.to_string(), cap);
        }
    }

    /// Style chain from the root down. / Chuỗi kiểu từ gốc xuống.
    fn chuoi(&self, id: Option<&str>) -> Vec<&Kieu> {
        let mut ra = Vec::new();
        let mut k = id.and_then(|i| self.kieu.get(i));
        while let Some(x) = k {
            ra.push(x);
            if ra.len() > 12 {
                break;
            }
            k = x.cha.as_ref().and_then(|c| self.kieu.get(c));
        }
        ra.reverse();
        ra
    }

    /// Number or bullet of a list paragraph; advances the counters.
    /// Số hay dấu đầu dòng của một đoạn danh sách; tăng bộ đếm.
    fn nhan_so(&self, id: &str, cap: usize) -> Option<(String, &CapSo)> {
        let cac = self.so.get(id)?;
        let cap = cap.min(8);
        let c = cac.get(&cap)?;
        let mut dem = self.dem.borrow_mut();
        let d = dem.entry(id.to_string()).or_default();
        d[cap] = Some(d[cap].map_or(c.dau, |v| v + 1));
        for x in &mut d[cap + 1..] {
            *x = None;
        }
        if c.kieu == "bullet" {
            let k = c.mau.chars().next().unwrap_or('•');
            let k = match k as u32 {
                0xF0B7 | 0xB7 => '•',
                0xF0A7 => '▪',
                0xF0D8 | 0xF0E0 => '➢',
                0xF0FC => '✓',
                0xF076 => '❖',
                0x6F => '○',
                0xF02D => '-',
                0xE000..=0xF8FF => '•',
                _ => k,
            };
            return Some((k.to_string(), c));
        }
        if c.mau.is_empty() {
            return None;
        }
        let mut ra = c.mau.clone();
        for (i, d) in d.iter().enumerate() {
            let kieu = cac.get(&i).map_or("decimal", |c| c.kieu.as_str());
            let v = d.unwrap_or_else(|| cac.get(&i).map_or(1, |c| c.dau));
            ra = ra.replace(&format!("%{}", i + 1), &dinh_so(v, kieu));
        }
        Some((ra, c))
    }

    /// Lays out the children of a cell, header or text box.
    /// Dàn các con của ô bảng, đầu trang hay hộp chữ.
    fn khoi(&self, ph: &Phan, cha: Nut, cho: Cho, ra: &mut Vec<Mau>) {
        let mut cac = Vec::new();
        gom(cha, &["p", "tbl"], &mut cac);
        for n in cac {
            if n.la("p") {
                self.doan(ph, n, cho, ra);
            } else if cho.sau < 5 {
                self.bang(ph, n, cho.rong, ra, cho.sau);
            }
        }
    }

    fn doan(&self, ph: &Phan, p: Nut, cho: Cho, ra: &mut Vec<Mau>) {
        let rong = cho.rong;
        let ppr = p.con("pPr");
        let rieng = self.doc_doan_tt(ppr);
        let id = ppr.and_then(|x| x.con("pStyle")).and_then(|s| s.tt("val")).map(str::to_string).or_else(|| self.mac_dinh.clone());
        let mut dt = self.goc_doan.clone();
        let mut ct = self.goc_chu.clone();
        if let Some(b) = cho.bang {
            dt.de_len(&b.doan);
            ct.de_len(&b.chu);
        }
        for k in self.chuoi(id.as_deref()) {
            dt.de_len(&k.doan);
            ct.de_len(&k.chu);
        }
        if let Some(b) = cho.bang.filter(|_| cho.dau_bang) {
            ct.de_len(&b.dau_chu);
        }
        // Numbering indents sit between the style and the paragraph's own.
        // Thụt lề của đánh số nằm giữa kiểu và phần riêng của đoạn.
        let so = rieng.so.clone().or_else(|| dt.so.clone()).filter(|(i, _)| i != "0");
        let nhan = so.as_ref().and_then(|(i, c)| self.nhan_so(i, *c));
        if let Some((_, c)) = &nhan {
            dt.de_len(&c.doan);
        }
        dt.de_len(&rieng);

        let nen_doan = dt.nen.flatten();
        let tu_dong = chu_tren(nen_doan.or(cho.nen));
        let mut tk = TrongDoan::default();
        self.chay(ph, p, &ct, tu_dong, &mut tk, cho);
        tk.het_chu();

        let trai = dt.trai.unwrap_or(0.0).clamp(-200.0, rong * 0.8);
        let phai = dt.phai.unwrap_or(0.0).clamp(-200.0, rong * 0.8);
        let dau = dt.dau.unwrap_or(0.0).clamp(-300.0, rong * 0.8);
        let canh = dt.canh.unwrap_or_default();
        let gian = dt.dong.unwrap_or_default();
        let rong_chu = (rong - trai - phai).max(12.0);
        if !tk.phan.iter().any(|p| match p {
            PhanDoan::Chu(_) => true,
            PhanDoan::Vat(v) => v.noi.is_none(),
            PhanDoan::Ngat => false,
        }) {
            // Empty paragraph: one line of the paragraph mark's size.
            // Đoạn trống: một dòng theo cỡ của dấu đoạn.
            let mut k = ct.clone();
            k.de_len(&self.doc_chu_tt(ppr.and_then(|x| x.con("rPr"))));
            tk.phan.push(PhanDoan::Chu(vec![(" ".into(), KieuChu { gach: false, nen: None, ..k.kieu(tu_dong) })]));
        }
        let mut nhan = nhan.map(|(s, c)| {
            let mut k = ct.clone();
            if let Some(m) = tk.phan.iter().find_map(|p| if let PhanDoan::Chu(c) = p { c.first() } else { None }) {
                k.co = Some(m.1.co);
                k.phong = Some(m.1.phong.clone());
                k.dam = Some(m.1.dam && c.kieu != "bullet");
            }
            let mut rieng = c.chu.clone();
            if c.ky_hieu {
                rieng.phong = Some("Segoe UI Symbol".into());
            }
            k.de_len(&rieng);
            (s, k.kieu(tu_dong))
        });
        let mut cac: Vec<Mau> = Vec::new();
        let mut dau_tien = true;
        for phan in tk.phan {
            match phan {
                PhanDoan::Ngat => cac.push(Mau { ngat: true, ..Default::default() }),
                PhanDoan::Vat(mut v) => {
                    if v.noi.is_none() {
                        let x = trai
                            + match canh {
                                Canh::Giua => ((rong_chu - v.rong) / 2.0).max(0.0),
                                Canh::Phai => (rong_chu - v.rong).max(0.0),
                                _ => 0.0,
                            };
                        v.hinh.iter_mut().for_each(|h| h.doi(x, 0.0));
                    }
                    cac.push(v);
                }
                PhanDoan::Chu(mut manh) => {
                    let mut hinh = Vec::new();
                    let (mut x, mut w, mut thut) = (trai, rong_chu, 0.0);
                    if dau_tien {
                        // Hanging text typed as "-<tab>text" works like a list label.
                        // Chữ treo gõ kiểu "-<tab>chữ" xử lý như dấu đầu dòng.
                        if nhan.is_none() && dau < -1.0 {
                            nhan = tach_tab(&mut manh);
                        }
                        match nhan.take() {
                            // A centred label is just the start of the text. / Nhãn canh giữa chỉ là phần đầu của chữ.
                            Some((s, k)) if matches!(canh, Canh::Giua | Canh::Phai) => manh.insert(0, (s + " ", k)),
                            Some((s, k)) => {
                                if let Ok(n) = self.ve.xep(&[(s, k)], 1000.0, Canh::Trai, gian, false) {
                                    let rn = BoVe::rong_chu(&n);
                                    let x0 = trai + dau;
                                    // Text starts at the indent, or after a wide label.
                                    // Chữ bắt đầu ở lề thụt, hoặc sau nhãn dài.
                                    thut = if dau < 0.0 && rn + 2.0 <= -dau { 0.0 } else { dau + rn + 5.0 };
                                    hinh.push(Hinh::Chu { x: x0, y: 0.0, khoi: Rc::new(n) });
                                }
                            }
                            None if dau > 0.0 => thut = dau,
                            None if dau < 0.0 => {
                                x += dau;
                                w -= dau;
                            }
                            None => {}
                        }
                    }
                    // Right tab (contents page, "name <tab> date"): the last piece goes to the right edge.
                    // Tab phải (mục lục, "tên <tab> ngày"): mẩu cuối nằm sát mép phải.
                    let ben_phai = dt.tab_phai.and_then(|t| Some((t.min(rong), tach_tab_cuoi(&mut manh)?)));
                    if thut > 0.5 && matches!(canh, Canh::Trai | Canh::Deu) {
                        let k = manh.first().map(|m| KieuChu { gach: false, gach_ngang: false, nen: None, ..m.1.clone() }).unwrap_or_default();
                        manh.insert(0, (THUT.to_string(), k));
                    }
                    let Ok(k) = self.ve.xep_thut(&manh, w, canh, gian, true, thut) else { continue };
                    if let Some((mep, bp)) = ben_phai {
                        if let Ok(b) = self.ve.xep(&bp, 1000.0, Canh::Trai, gian, false) {
                            hinh.push(Hinh::Chu { x: mep - BoVe::rong_chu(&b), y: (k.cao - b.cao).max(0.0), khoi: Rc::new(b) });
                        }
                    }
                    let (cao, dong) = (k.cao, k.dong.clone());
                    hinh.push(Hinh::Chu { x, y: 0.0, khoi: Rc::new(k) });
                    cac.push(Mau { cao, dong, hinh, ..Default::default() });
                    dau_tien = false;
                }
            }
        }
        // Paragraph shading and borders. / Nền và viền của đoạn.
        if let Some(c) = nen_doan {
            for m in cac.iter_mut().filter(|m| m.trong_dong()) {
                m.hinh.insert(0, Hinh::Hop { x: trai, y: 0.0, w: rong_chu, h: m.cao, mau: c, bo: 0.0 });
            }
        }
        if let Some(m) = cac.iter_mut().find(|m| m.trong_dong()) {
            m.truoc = dt.truoc.unwrap_or(0.0);
            if let Some((c, d)) = dt.vien_tren {
                m.hinh.push(Hinh::Vach { x1: trai, y1: -1.0, x2: trai + rong_chu, y2: -1.0, mau: c, day: d });
            }
        }
        if let Some(m) = cac.iter_mut().rev().find(|m| m.trong_dong()) {
            m.sau = dt.sau.unwrap_or(0.0);
            if let Some((c, d)) = dt.vien_duoi {
                m.hinh.push(Hinh::Vach { x1: trai, y1: m.cao + 1.0, x2: trai + rong_chu, y2: m.cao + 1.0, mau: c, day: d });
                m.dong.clear();
            }
        }
        if let Some(m) = cac.first_mut() {
            m.ngat |= dt.ngat == Some(true);
        }
        for m in &mut cac {
            m.giu = dt.giu == Some(true);
            m.lien = (dt.lien == Some(true)).then(|| id.clone().unwrap_or_default());
        }
        ra.append(&mut cac);
    }

    /// Runs of a paragraph, recursing through links, insertions, fields, content controls.
    /// Các mẩu chữ của đoạn, đi vào liên kết, phần chèn thêm, trường, ô điều khiển.
    fn chay(&self, ph: &Phan, cha: Nut, goc: &ChuTT, tu_dong: u32, tk: &mut TrongDoan, cho: Cho) {
        for n in cha.children().filter(|n| n.is_element()) {
            match n.tag_name().name() {
                "r" => {
                    let rpr = n.con("rPr");
                    let mut ct = goc.clone();
                    for k in self.chuoi(rpr.and_then(|r| r.con("rStyle")).and_then(|s| s.tt("val"))) {
                        ct.de_len(&k.chu);
                    }
                    ct.de_len(&self.doc_chu_tt(rpr));
                    if ct.an == Some(true) {
                        continue;
                    }
                    let kieu = ct.kieu(tu_dong);
                    for t in n.children().filter(|t| t.is_element()) {
                        self.mau_chay(ph, t, &kieu, ct.hoa == Some(true), tk, cho);
                    }
                }
                "fldSimple" if self.so_trang(n.tt("instr").unwrap_or("")).is_some() => {
                    let so = self.so_trang(n.tt("instr").unwrap_or("")).unwrap_or_default();
                    tk.chu(&so, &goc.kieu(tu_dong));
                }
                "hyperlink" | "ins" | "smartTag" | "fldSimple" | "sdt" | "sdtContent" | "customXml" | "moveTo" => self.chay(ph, n, goc, tu_dong, tk, cho),
                "oMath" | "oMathPara" => {
                    let chu: String = n.descendants().filter(|t| t.la("t")).filter_map(|t| t.text()).collect();
                    tk.chu(&chu, &KieuChu { phong: "Cambria Math".into(), ..goc.kieu(tu_dong) });
                }
                _ => {}
            }
        }
    }

    /// Value of a PAGE / NUMPAGES field in a header or footer.
    /// Giá trị của trường PAGE / NUMPAGES trong đầu / chân trang.
    fn so_trang(&self, ma: &str) -> Option<String> {
        let (i, tong) = self.trang.get()?;
        let so = match ma.split_whitespace().next()?.to_ascii_uppercase().as_str() {
            "PAGE" => i,
            "NUMPAGES" | "SECTIONPAGES" => tong,
            _ => return None,
        };
        self.co_so.set(true);
        Some(so.to_string())
    }

    fn mau_chay(&self, ph: &Phan, t: Nut, kieu: &KieuChu, hoa: bool, tk: &mut TrongDoan, cho: Cho) {
        match t.tag_name().name() {
            "fldChar" => match t.tt("fldCharType") {
                Some("begin") => tk.truong = Some(String::new()),
                kieu_moc => {
                    if let Some(so) = tk.truong.take().and_then(|m| self.so_trang(&m)) {
                        tk.chu(&so, kieu);
                        tk.bo = true;
                    }
                    if kieu_moc == Some("end") {
                        tk.bo = false;
                    }
                }
            },
            "instrText" => {
                if let Some(m) = &mut tk.truong {
                    m.push_str(t.text().unwrap_or(""));
                }
            }
            _ if tk.bo => {}
            "t" => {
                let s = t.text().unwrap_or("");
                if hoa {
                    tk.chu(&s.to_uppercase(), kieu);
                } else {
                    tk.chu(s, kieu);
                }
            }
            "tab" | "ptab" => tk.chu("\t", kieu),
            "br" if t.tt("type") == Some("page") => {
                tk.het_chu();
                tk.phan.push(PhanDoan::Ngat);
            }
            "br" | "cr" => tk.chu("\u{2028}", kieu),
            "noBreakHyphen" => tk.chu("\u{2011}", kieu),
            "sym" => {
                if let Some(c) = t.tt("char").and_then(|c| u32::from_str_radix(c, 16).ok()).and_then(char::from_u32) {
                    tk.chu(&c.to_string(), &KieuChu { phong: t.tt("font").unwrap_or("Symbol").into(), ..kieu.clone() });
                }
            }
            "AlternateContent" => {
                // The modern drawing; the old VML copy is ignored. / Bản vẽ kiểu mới; bỏ bản VML cũ.
                for x in t.con("Choice").iter().flat_map(|c| c.children()).filter(|x| x.is_element()) {
                    self.mau_chay(ph, x, kieu, hoa, tk, cho);
                }
            }
            "drawing" => {
                for m in t.children().filter(|v| v.is_element()).filter_map(|v| self.vat(ph, v, cho)) {
                    if m.noi.is_none() {
                        tk.het_chu();
                        tk.phan.push(PhanDoan::Vat(m));
                    } else {
                        tk.phan.insert(0, PhanDoan::Vat(m));
                    }
                }
            }
            "pict" | "object" => {
                let Some(a) = t.trong("imagedata").and_then(|d| d.tt("id")).and_then(|i| ph.anh(i)) else { return };
                let kieu = t.descendants().find_map(|d| d.attribute("style")).unwrap_or("");
                let dai = |ten: &str| kieu.split(';').find_map(|k| k.trim().strip_prefix(ten)?.strip_prefix(':')?.trim().strip_suffix("pt")?.parse::<f32>().ok());
                if let (Some(w), Some(h)) = (dai("width"), dai("height")) {
                    tk.het_chu();
                    tk.phan.push(PhanDoan::Vat(anh_dong(a, w, h, cho.rong, [0.0; 4])));
                }
            }
            _ => {}
        }
    }

    /// Picture or text box (`wp:inline` / `wp:anchor`).
    /// Ảnh hay hộp chữ (`wp:inline` / `wp:anchor`).
    fn vat(&self, ph: &Phan, v: Nut, cho: Cho) -> Option<Mau> {
        let e = v.con("extent")?;
        let (w, h) = (e.so("cx")? / EMU, e.so("cy")? / EMU);
        let noi = (v.la("anchor") && v.con("wrapNone").is_some()).then(|| {
            let truc = |ten: &str| -> MocNoi {
                let p = v.con(ten);
                let moc = match p.and_then(|p| p.tt("relativeFrom")) {
                    Some("page") => 0,
                    Some("paragraph" | "line") => 2,
                    _ => 1,
                };
                let lech = p.and_then(|p| p.con("posOffset")).and_then(|o| o.text()).and_then(|t| t.trim().parse::<f32>().ok()).unwrap_or(0.0) / EMU;
                let cho = match p.and_then(|p| p.con("align")).and_then(|a| a.text()) {
                    Some("center") => ChoNoi::Giua,
                    Some("right" | "bottom") => ChoNoi::Cuoi,
                    _ => ChoNoi::Lech(lech),
                };
                MocNoi { moc, cho }
            };
            (truc("positionH"), truc("positionV"))
        });
        let mut m = if let Some(hop) = v.trong("txbxContent").filter(|_| cho.sau < 3) {
            let sp = v.trong("spPr");
            let mau = |n: Option<Nut>| n.and_then(|s| s.tim("solidFill/srgbClr")).and_then(|c| c.tt("val")).and_then(mau_hex);
            let nen = mau(sp);
            let vien = mau(sp.and_then(|s| s.con("ln")));
            let mut con = Vec::new();
            self.khoi(ph, hop, Cho { rong: (w - 14.0).max(10.0), nen, bang: None, dau_bang: false, sau: cho.sau + 1 }, &mut con);
            let (mut hinh, cao) = chong(con);
            hinh.iter_mut().for_each(|x| x.doi(7.0, 4.0));
            let h = h.max(cao + 8.0);
            if let Some(n) = nen {
                hinh.insert(0, Hinh::Hop { x: 0.0, y: 0.0, w, h, mau: n, bo: 0.0 });
            }
            if let Some(m) = vien {
                hinh.push(Hinh::Vien { x: 0.0, y: 0.0, w, h, mau: m, day: 0.75, bo: 0.0 });
            }
            Mau { cao: h, rong: w, hinh, ..Default::default() }
        } else {
            let a = ph.anh(v.trong("blip")?.tt("embed")?)?;
            let xen = v.trong("srcRect").map_or([0.0; 4], |r| ["l", "t", "r", "b"].map(|t| (r.so(t).unwrap_or(0.0) / 100_000.0).clamp(0.0, 0.9)));
            anh_dong(a, w, h, if noi.is_some() { f32::MAX } else { cho.rong }, xen)
        };
        m.noi = noi;
        Some(m)
    }

    fn bang(&self, ph: &Phan, t: Nut, rong: f32, ra: &mut Vec<Mau>, sau: usize) {
        struct O<'a> {
            nut: Nut<'a>,
            cot: usize,
            so_cot: usize,
            /// Continues / starts a vertical merge. / Nối tiếp / bắt đầu ô gộp dọc.
            tiep: bool,
            keo: bool,
        }
        struct OXep {
            hinh: Vec<Hinh>,
            cao: f32,
            nen: Option<u32>,
            le: [f32; 4],
        }
        let pr = t.con("tblPr");
        let mut bt = BangTT::default();
        for k in self.chuoi(pr.and_then(|p| p.con("tblStyle")).and_then(|s| s.tt("val"))) {
            bt.de_len(&k.bang);
            bt.doan.de_len(&k.doan);
            bt.chu.de_len(&k.chu);
        }
        bt.de_len(&self.doc_bang_tt(pr));
        let le_bang = [bt.le[0].unwrap_or(0.0), bt.le[1].unwrap_or(5.4), bt.le[2].unwrap_or(0.0), bt.le[3].unwrap_or(5.4)];
        let co_dau = pr.and_then(|p| p.con("tblLook")).is_none_or(|l| match l.tt("firstRow") {
            Some(v) => v == "1" || v == "true",
            None => l.tt("val").and_then(|v| u32::from_str_radix(v, 16).ok()).is_none_or(|v| v & 0x20 != 0),
        });

        let mut cot: Vec<f32> = t.con("tblGrid").iter().flat_map(|g| g.cac("gridCol")).map(|n| twip(n, "w").unwrap_or(0.0)).collect();
        let mut hang: Vec<(Nut, Vec<O>)> = Vec::new();
        let mut cac_hang = Vec::new();
        gom(t, &["tr"], &mut cac_hang);
        for tr in cac_hang {
            let mut c = tr.tim("trPr/gridBefore").and_then(|g| g.so("val")).unwrap_or(0.0) as usize;
            let mut os = Vec::new();
            let mut cac_o = Vec::new();
            gom(tr, &["tc"], &mut cac_o);
            for tc in cac_o {
                let tp = tc.con("tcPr");
                let so_cot = (tp.and_then(|p| p.con("gridSpan")).and_then(|g| g.so("val")).unwrap_or(1.0) as usize).clamp(1, 63);
                let vm = tp.and_then(|p| p.con("vMerge"));
                let keo = vm.is_some_and(|v| v.tt("val") == Some("restart"));
                // Missing grid: take the widths from the cells. / Thiếu lưới: lấy bề rộng từ ô.
                let w = tp.and_then(|p| p.con("tcW")).filter(|w| w.tt("type") != Some("pct")).and_then(|w| twip(w, "w")).unwrap_or(0.0);
                while cot.len() < c + so_cot {
                    cot.push(w / so_cot as f32);
                }
                if so_cot == 1 && cot[c] < 1.0 {
                    cot[c] = w;
                }
                os.push(O { nut: tc, cot: c, so_cot, tiep: vm.is_some() && !keo, keo });
                c += so_cot;
            }
            hang.push((tr, os));
        }
        if cot.is_empty() || hang.is_empty() {
            return;
        }
        // Auto-sized tables written by tools often have an empty grid.
        // Bảng tự co giãn do công cụ ghi thường có lưới trống.
        let tong: f32 = cot.iter().sum();
        let phan_tram = pr.and_then(|p| p.con("tblW")).filter(|w| w.tt("type") == Some("pct")).and_then(|w| w.so("w")).map(|w| rong * (w / 5000.0).clamp(0.05, 1.0));
        if tong < cot.len() as f32 * 4.0 {
            let deu = phan_tram.unwrap_or(rong) / cot.len() as f32;
            cot.fill(deu);
        } else {
            let dich = phan_tram.unwrap_or(tong).min(rong + 12.0);
            cot.iter_mut().for_each(|c| *c *= dich / tong);
        }
        let tong: f32 = cot.iter().sum();
        let x0 = match pr.and_then(|p| p.con("jc")).and_then(|j| j.tt("val")) {
            Some("center") => (rong - tong) / 2.0,
            Some("right" | "end") => rong - tong,
            // Word lines the text up with the margin, so the frame starts a little outside.
            // Word cho chữ thẳng lề, nên khung bảng lấn ra ngoài một chút.
            _ => pr.and_then(|p| p.con("tblInd")).and_then(|i| twip(i, "w")).unwrap_or(0.0) - if sau == 0 { le_bang[3].min(5.4) } else { 0.0 },
        };

        // Cell contents first, then row heights, then positions.
        // Dàn nội dung ô trước, rồi chiều cao hàng, rồi vị trí.
        let so_hang = hang.len();
        let rong_o = |o: &O| -> f32 { cot[o.cot..o.cot + o.so_cot].iter().sum() };
        let mut xep: Vec<Vec<OXep>> = Vec::with_capacity(so_hang);
        let mut cao: Vec<f32> = Vec::with_capacity(so_hang);
        for (r, (tr, os)) in hang.iter().enumerate() {
            let dau = r == 0 && co_dau;
            let hh = tr.tim("trPr/trHeight");
            let mut c = hh.and_then(|h| twip(h, "val")).unwrap_or(0.0);
            let mut ds = Vec::new();
            for o in os {
                let tp = o.nut.con("tcPr");
                let mut le = le_bang;
                if let Some(m) = tp.and_then(|p| p.con("tcMar")) {
                    for (i, cac) in BEN.into_iter().enumerate() {
                        le[i] = mot_trong(m, cac).and_then(|m| twip(m, "w")).unwrap_or(le[i]);
                    }
                }
                let nen = match tp.and_then(|p| p.con("shd")) {
                    Some(_) => tp.and_then(nen_cua),
                    None if dau => bt.dau_nen,
                    None if co_dau == (r % 2 == 1) => bt.soc,
                    None => None,
                };
                let mut con = Vec::new();
                if !o.tiep {
                    self.khoi(ph, o.nut, Cho { rong: (rong_o(o) - le[1] - le[3]).max(8.0), nen, bang: Some(&bt), dau_bang: dau, sau: sau + 1 }, &mut con);
                }
                let (hinh, h) = chong(con);
                let h = h + le[0] + le[2];
                if !o.keo && hh.and_then(|h| h.tt("hRule")) != Some("exact") {
                    c = c.max(h);
                }
                ds.push(OXep { hinh, cao: h, nen, le });
            }
            xep.push(ds);
            cao.push(c.max(2.0));
        }
        let het_keo = |r: usize, c: usize| (r + 1..so_hang).take_while(|&i| hang[i].1.iter().any(|o| o.cot == c && o.tiep)).last().unwrap_or(r);
        for r in 0..so_hang {
            for (i, o) in hang[r].1.iter().enumerate().filter(|(_, o)| o.keo) {
                let het = het_keo(r, o.cot);
                let thieu = xep[r][i].cao - cao[r..=het].iter().sum::<f32>();
                if thieu > 0.0 {
                    cao[het] += thieu;
                }
            }
        }
        for (r, ds) in xep.into_iter().enumerate() {
            let (tr, os) = &hang[r];
            let day = cao[r];
            let mut hinh = Vec::new();
            let mut ke = Vec::new();
            for (o, x) in os.iter().zip(ds) {
                let tp = o.nut.con("tcPr");
                let ox = x0 + cot[..o.cot].iter().sum::<f32>();
                let w = rong_o(o);
                let het = if o.keo { het_keo(r, o.cot) } else { r };
                let h: f32 = cao[r..=het].iter().sum();
                if let Some(m) = x.nen {
                    hinh.push(Hinh::Hop { x: ox, y: 0.0, w, h, mau: m, bo: 0.0 });
                }
                let du = (h - x.cao).max(0.0);
                let dy = x.le[0]
                    + match tp.and_then(|p| p.con("vAlign")).and_then(|v| v.tt("val")) {
                        Some("center") => du / 2.0,
                        Some("bottom") => du,
                        _ => 0.0,
                    };
                for mut k in x.hinh {
                    k.doi(ox + x.le[3], dy);
                    hinh.push(k);
                }
                // Cell borders, else the table's outer / inner lines.
                // Viền riêng của ô, không thì đường ngoài / trong của bảng.
                let rieng = tp.and_then(|p| p.con("tcBorders"));
                let lay = |cac: &[&str], ria: bool, ngoai: usize, trong: usize| match rieng.and_then(|b| mot_trong(b, cac)) {
                    Some(n) => net_vien(n),
                    None => bt.vien[if ria { ngoai } else { trong }].flatten(),
                };
                let tiep_duoi = r + 1 < so_hang && hang[r + 1].1.iter().any(|d| d.cot == o.cot && d.tiep);
                let tren = if o.tiep { None } else { lay(&["top"], r == 0, 0, 4) };
                let duoi = if tiep_duoi { None } else { lay(&["bottom"], r + 1 == so_hang, 2, 4) };
                for (v, x1, y1, x2, y2) in [
                    (tren, ox, 0.0, ox + w, 0.0),
                    (duoi, ox, day, ox + w, day),
                    (lay(&["left", "start"], o.cot == 0, 1, 5), ox, 0.0, ox, day),
                    (lay(&["right", "end"], o.cot + o.so_cot >= cot.len(), 3, 5), ox + w, 0.0, ox + w, day),
                ] {
                    if let Some((mau, day)) = v {
                        ke.push(Hinh::Vach { x1, y1, x2, y2, mau, day });
                    }
                }
            }
            hinh.append(&mut ke);
            ra.push(Mau { cao: day, hinh, giu: r == 0 && so_hang > 1 && tr.tim("trPr/tblHeader").is_some(), ..Default::default() });
        }
    }
}

/// Elements named `ten`, looking through content controls and tracked insertions.
/// Các phần tử tên `ten`, đi xuyên ô điều khiển nội dung và phần chèn có theo dõi.
fn gom<'a>(n: Nut<'a>, ten: &[&str], ra: &mut Vec<Nut<'a>>) {
    for c in n.children().filter(|c| c.is_element()) {
        match c.tag_name().name() {
            t if ten.contains(&t) => ra.push(c),
            "sdt" | "sdtContent" | "ins" | "customXml" | "smartTag" | "moveTo" => gom(c, ten, ra),
            _ => {}
        }
    }
}

fn anh_dong(a: Rc<Vec<u8>>, w: f32, h: f32, rong: f32, xen: [f32; 4]) -> Mau {
    let ty = if w > rong { rong / w } else { 1.0 };
    let (w, h) = (w * ty, h * ty);
    Mau { cao: h, rong: w, hinh: vec![Hinh::Anh { x: 0.0, y: 0.0, w, h, du_lieu: a, xen }], ..Default::default() }
}

enum PhanDoan {
    Chu(Vec<(String, KieuChu)>),
    Vat(Mau),
    Ngat,
}

#[derive(Default)]
struct TrongDoan {
    manh: Vec<(String, KieuChu)>,
    phan: Vec<PhanDoan>,
    /// Code of the field being read. / Mã của trường đang đọc.
    truong: Option<String>,
    /// The stored result is skipped (a fresh page number took its place).
    /// Bỏ qua kết quả ghi sẵn (đã thay bằng số trang mới).
    bo: bool,
}

impl TrongDoan {
    fn chu(&mut self, s: &str, k: &KieuChu) {
        match self.manh.last_mut() {
            _ if s.is_empty() => {}
            Some((c, kc)) if kc == k => c.push_str(s),
            _ => self.manh.push((s.to_string(), k.clone())),
        }
    }
    fn het_chu(&mut self) {
        if !self.manh.is_empty() {
            self.phan.push(PhanDoan::Chu(std::mem::take(&mut self.manh)));
        }
    }
}

/// Splits off the short text before the first tab. / Tách phần chữ ngắn trước tab đầu tiên.
fn tach_tab(manh: &mut [(String, KieuChu)]) -> Option<(String, KieuChu)> {
    let (s, k) = manh.first_mut()?;
    let i = s.find('\t').filter(|&i| i > 0 && i < 12)?;
    let nhan = s[..i].to_string();
    *s = s[i + 1..].to_string();
    Some((nhan, k.clone()))
}

/// Splits off everything after the last tab. / Tách mọi thứ sau tab cuối cùng.
fn tach_tab_cuoi(manh: &mut Vec<(String, KieuChu)>) -> Option<Vec<(String, KieuChu)>> {
    let i = manh.iter().rposition(|m| m.0.contains('\t'))?;
    let j = manh[i].0.rfind('\t')?;
    let co_truoc = j > 0 || manh[..i].iter().any(|m| !m.0.is_empty());
    let co_sau = j + 1 < manh[i].0.len() || manh[i + 1..].iter().any(|m| !m.0.is_empty());
    if !co_truoc || !co_sau {
        return None;
    }
    let mut sau = manh.split_off(i + 1);
    let cuoi = manh[i].0.split_off(j);
    sau.insert(0, (cuoi[1..].to_string(), manh[i].1.clone()));
    Some(sau)
}

fn dinh_so(v: i32, kieu: &str) -> String {
    let chu_cai = |goc: u8| -> String {
        let n = (v.max(1) - 1) as usize;
        ((goc + (n % 26) as u8) as char).to_string().repeat(n / 26 % 6 + 1)
    };
    match kieu {
        "lowerLetter" => chu_cai(b'a'),
        "upperLetter" => chu_cai(b'A'),
        "upperRoman" | "lowerRoman" => {
            let mut n = v.clamp(0, 3999);
            let mut s = String::new();
            for (g, k) in [(1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")] {
                while n >= g {
                    s.push_str(k);
                    n -= g;
                }
            }
            if kieu == "lowerRoman" {
                s.to_lowercase()
            } else {
                s
            }
        }
        "decimalZero" => format!("{v:02}"),
        "none" | "bullet" => String::new(),
        _ => v.to_string(),
    }
}

/// Space before a piece: the larger of the previous "after" and its own "before"; none between
/// paragraphs of one style that asks for it.
/// Khoảng trước một mẩu: số lớn hơn giữa "sau" của mẩu trước và "trước" của nó; không có giữa các
/// đoạn cùng kiểu khi kiểu đó yêu cầu.
fn khoang(truoc: &Option<(f32, Option<String>)>, m: &Mau) -> f32 {
    match truoc {
        None => m.truoc,
        Some((_, l)) if l.is_some() && *l == m.lien => 0.0,
        Some((s, _)) => s.max(m.truoc),
    }
}

/// Stacks pieces without pages (cells, headers, text boxes): shapes and total height.
/// Xếp chồng các mẩu không chia trang (ô, đầu trang, hộp chữ): các hình và tổng chiều cao.
fn chong(cac: Vec<Mau>) -> (Vec<Hinh>, f32) {
    let mut ra = Vec::new();
    let mut y = 0.0;
    let mut truoc = None;
    for mut m in cac {
        let noi = m.noi.is_some();
        if !noi {
            y += khoang(&truoc, &m);
        }
        m.hinh.iter_mut().for_each(|h| h.doi(0.0, y));
        ra.append(&mut m.hinh);
        if !noi {
            y += m.cao;
            truoc = Some((m.sau, m.lien));
        }
    }
    (ra, y + truoc.map_or(0.0, |t| t.0))
}

/// Paper of a section. / Khổ giấy của một phần.
#[derive(Clone)]
struct KhoGiay {
    rong: f32,
    cao: f32,
    /// top, right, bottom, left. / trên, phải, dưới, trái.
    le: [f32; 4],
    dau: f32,
    chan: f32,
    /// Header / footer parts: [usual, first page]. / Phần đầu / chân trang: [thường, trang đầu].
    tep_dau: [Option<String>; 2],
    tep_chan: [Option<String>; 2],
    trang_dau_rieng: bool,
    cung_trang: bool,
}

fn kho_giay(s: Option<Nut>, qh: &QuanHe, cu: Option<&KhoGiay>) -> KhoGiay {
    let mut k = cu.cloned().unwrap_or(KhoGiay {
        rong: 595.3,
        cao: 841.9,
        le: [72.0; 4],
        dau: 36.0,
        chan: 36.0,
        tep_dau: [None, None],
        tep_chan: [None, None],
        trang_dau_rieng: false,
        cung_trang: false,
    });
    let Some(s) = s else { return k };
    if let Some(p) = s.con("pgSz") {
        k.rong = twip(p, "w").unwrap_or(k.rong).clamp(72.0, 3000.0);
        k.cao = twip(p, "h").unwrap_or(k.cao).clamp(72.0, 3000.0);
    }
    if let Some(m) = s.con("pgMar") {
        for (i, t) in ["top", "right", "bottom", "left"].into_iter().enumerate() {
            k.le[i] = twip(m, t).unwrap_or(72.0).abs();
        }
        k.dau = twip(m, "header").unwrap_or(36.0);
        k.chan = twip(m, "footer").unwrap_or(36.0);
    }
    k.trang_dau_rieng = s.bat("titlePg") == Some(true);
    k.cung_trang = s.con("type").and_then(|t| t.tt("val")) == Some("continuous");
    for n in s.children().filter(|n| n.is_element()) {
        let i = match n.tt("type") {
            Some("default") => 0,
            Some("first") => 1,
            _ => continue,
        };
        let tep = n.tt("id").and_then(|i| qh.get(i)).map(|q| q.1.clone());
        match n.tag_name().name() {
            "headerReference" => k.tep_dau[i] = tep,
            "footerReference" => k.tep_chan[i] = tep,
            _ => {}
        }
    }
    k
}

/// Headers and footers of a section, laid out once and stamped on each page; those holding page
/// numbers are laid out again at the end (`dung`).
/// Đầu trang, chân trang của một phần, dàn một lần rồi in lên từng trang; phần có số trang thì cuối
/// cùng dàn lại (`dung`).
struct KhungTrang {
    k: KhoGiay,
    dau: [(Vec<Hinh>, f32); 2],
    chan: [(Vec<Hinh>, f32); 2],
    co_so: bool,
}

/// A page whose header and footer hold numbers: page, paper, variant, shapes to replace.
/// Một trang có số ở đầu / chân trang: trang, khổ giấy, kiểu, số hình cần thay.
struct CanSo {
    trang: usize,
    k: KhoGiay,
    i: usize,
    hinh: usize,
}

/// Header and footer shapes moved to their place. / Hình của đầu và chân trang, đã dời về chỗ.
fn in_phu(k: &KhoGiay, dau: &(Vec<Hinh>, f32), chan: &(Vec<Hinh>, f32)) -> Vec<Hinh> {
    let mut hinh = Vec::new();
    for (ds, y) in [(&dau.0, k.dau), (&chan.0, k.cao - k.chan - chan.1)] {
        for h in ds {
            let mut h = h.clone();
            h.doi(k.le[3], y);
            hinh.push(h);
        }
    }
    hinh
}

impl KhungTrang {
    /// Adds a page; returns the top and bottom of its text area.
    /// Thêm một trang; trả mép trên và mép dưới của vùng chữ.
    fn them(&self, trang: &mut Vec<Trang>, dau_phan: usize, can: &mut Vec<CanSo>) -> (f32, f32) {
        let k = &self.k;
        let i = usize::from(k.trang_dau_rieng && trang.len() == dau_phan);
        let (dau, chan) = (&self.dau[i], &self.chan[i]);
        let hinh = in_phu(k, dau, chan);
        if self.co_so {
            can.push(CanSo { trang: trang.len(), k: k.clone(), i, hinh: hinh.len() });
        }
        trang.push(Trang { rong: k.rong, cao: k.cao, nen: 0xFFFFFF, hinh });
        let tren = k.le[0].max(if dau.1 > 0.0 { k.dau + dau.1 } else { 0.0 }).min(k.cao * 0.6);
        let duoi = k.cao - k.le[2].max(if chan.1 > 0.0 { k.chan + chan.1 } else { 0.0 }).min(k.cao * 0.35);
        (tren, duoi)
    }
}

/// Lays out the document; stops after page `toi` (0-based) when given.
/// Dàn trang tài liệu; dừng sau trang `toi` (đếm từ 0) nếu có.
pub fn dung(ve: &BoVe, goi: &Goi, toi: Option<usize>) -> Result<Vec<Trang>, String> {
    let chinh = goi.phan_chinh()?;
    let chu = goi.chu(&chinh).ok_or("thiếu phần chính")?;
    let d = doc(&chu)?;
    let than = d.root_element().con("body").ok_or("thiếu thân bài")?;
    let bw = BoWord::moi(ve, goi);
    let ph = Phan { goi, qh: goi.quan_he(&chinh) };
    let gioi_han = toi.map_or(TOI_DA_TRANG, |t| (t + 1).min(TOI_DA_TRANG));

    // Sections: a paragraph holding sectPr closes one. / Phần: đoạn mang sectPr khép lại một phần.
    let mut cac_phan: Vec<(Vec<Nut>, Option<Nut>)> = Vec::new();
    let mut dang: Vec<Nut> = Vec::new();
    let mut con = Vec::new();
    gom(than, &["p", "tbl", "sectPr"], &mut con);
    for n in con {
        if n.la("sectPr") {
            cac_phan.push((std::mem::take(&mut dang), Some(n)));
            continue;
        }
        dang.push(n);
        if let Some(s) = n.tim("pPr/sectPr") {
            cac_phan.push((std::mem::take(&mut dang), Some(s)));
        }
    }
    if !dang.is_empty() || cac_phan.is_empty() {
        cac_phan.push((dang, None));
    }

    let mut trang: Vec<Trang> = Vec::new();
    let mut kho: Option<KhoGiay> = None;
    let (mut y, mut mep_tren, mut mep_duoi) = (0.0f32, 0.0f32, 0.0f32);
    let mut truoc: Option<(f32, Option<String>)> = None;
    let cho_cua = |k: &KhoGiay| Cho { rong: (k.rong - k.le[1] - k.le[3]).max(40.0), nen: None, bang: None, dau_bang: false, sau: 0 };
    // Lays out one header / footer part for page `so` = (page, total).
    // Dàn một phần đầu / chân trang cho trang `so` = (trang, tổng).
    let dan_phu = |tep: Option<&String>, cho: Cho, so: (usize, usize)| -> (Vec<Hinh>, f32) {
        let Some((tep, chu)) = tep.and_then(|t| Some((t, goi.chu(t)?))) else { return Default::default() };
        let Ok(d) = doc(&chu) else { return Default::default() };
        let mut ra = Vec::new();
        bw.trang.set(Some(so));
        bw.khoi(&Phan { goi, qh: goi.quan_he(tep) }, d.root_element(), Cho { sau: 1, ..cho }, &mut ra);
        bw.trang.set(None);
        ra.retain(|m| m.noi.is_none());
        chong(ra)
    };
    let mut can_so: Vec<CanSo> = Vec::new();
    'het: for (nut, sect) in &cac_phan {
        let k = kho_giay(*sect, &ph.qh, kho.as_ref());
        let cho = cho_cua(&k);
        bw.co_so.set(false);
        let rieng = |ds: &[Option<String>; 2]| [dan_phu(ds[0].as_ref(), cho, (1, 1)), dan_phu(ds[1].as_ref().filter(|_| k.trang_dau_rieng), cho, (1, 1))];
        let (dau, chan) = (rieng(&k.tep_dau), rieng(&k.tep_chan));
        let kt = KhungTrang { dau, chan, co_so: bw.co_so.get(), k: k.clone() };
        let dau_phan = trang.len();
        if !k.cung_trang || trang.is_empty() {
            if trang.len() >= gioi_han {
                break 'het;
            }
            (mep_tren, mep_duoi) = kt.them(&mut trang, dau_phan, &mut can_so);
            y = mep_tren;
            truoc = None;
        }
        let mut dem: VecDeque<Mau> = VecDeque::new();
        let mut it = nut.iter();
        loop {
            // One piece of look-ahead for "keep with next". / Nhìn trước một mẩu cho "giữ liền đoạn sau".
            while dem.len() < 2 {
                let Some(n) = it.next() else { break };
                let mut ra = Vec::new();
                if n.la("p") {
                    bw.doan(&ph, *n, cho, &mut ra);
                } else {
                    bw.bang(&ph, *n, cho.rong, &mut ra, 0);
                }
                dem.extend(ra);
            }
            let Some(mut m) = dem.pop_front() else { break };
            if m.ngat && (y > mep_tren + 0.5 || m.hinh.is_empty()) {
                if trang.len() >= gioi_han {
                    break 'het;
                }
                (mep_tren, mep_duoi) = kt.them(&mut trang, dau_phan, &mut can_so);
                y = mep_tren;
                truoc = None;
            }
            if let Some((nx, ny)) = m.noi {
                let x = nx.giai(k.rong, k.le[3], k.le[1], k.le[3], m.rong);
                let yy = ny.giai(k.cao, k.le[0], k.le[2], y, m.cao);
                m.hinh.iter_mut().for_each(|o| o.doi(x, yy));
                if let Some(t) = trang.last_mut() {
                    t.hinh.append(&mut m.hinh);
                }
                continue;
            }
            if m.hinh.is_empty() {
                continue;
            }
            // Space above is dropped at the top of a following page. / Đầu trang sau thì bỏ khoảng cách phía trên.
            if truoc.is_some() || trang.len() == 1 {
                y += khoang(&truoc, &m);
            }
            truoc = Some((m.sau, m.lien.clone()));
            let keo_theo = if m.giu { dem.front().map_or(0.0, |d| d.dong.first().copied().unwrap_or(d.cao).min(60.0) + m.sau) } else { 0.0 };
            // Split a paragraph between lines, a row taller than the page anywhere.
            // Tách đoạn giữa các dòng, hàng cao hơn cả trang thì tách bất kỳ.
            let mut da = 0.0;
            loop {
                let Some(t) = trang.last_mut() else { break 'het };
                let con = m.cao - da;
                let cho_trong = mep_duoi - y;
                let dau_trang = y <= mep_tren + 0.5;
                let can = if da == 0.0 { con + keo_theo } else { con };
                if can <= cho_trong + 0.5 || (con <= cho_trong + 0.5 && dau_trang) {
                    dat(t, &m, k.le[3], y - da, (da > 0.0).then_some((y, y + con)));
                    y += con;
                    break;
                }
                let vua = if !m.dong.is_empty() && !m.giu {
                    let (mut h, mut tong) = (0.0, 0.0);
                    for d in &m.dong {
                        tong += d;
                        if tong - da > cho_trong + 0.5 {
                            break;
                        }
                        h = (tong - da).max(0.0);
                    }
                    h
                } else if con > mep_duoi - mep_tren {
                    cho_trong.max(0.0)
                } else {
                    0.0
                };
                if vua > 0.5 {
                    dat(t, &m, k.le[3], y - da, Some((y, y + vua)));
                    da += vua;
                } else if dau_trang {
                    dat(t, &m, k.le[3], y - da, None);
                    y += con;
                    break;
                }
                if trang.len() >= gioi_han {
                    break 'het;
                }
                (mep_tren, mep_duoi) = kt.them(&mut trang, dau_phan, &mut can_so);
                y = mep_tren;
            }
        }
        kho = Some(k);
    }
    // Page numbers, now that the total is known (one page only: the total Word stored).
    // Số trang, giờ đã biết tổng (chỉ dựng một trang: lấy tổng Word đã ghi).
    let tong = match toi {
        Some(_) => goi.chu("docProps/app.xml").and_then(|c| c.split_once("<Pages>")?.1.split_once('<')?.0.parse().ok()).unwrap_or(1).max(trang.len()),
        None => trang.len(),
    };
    for c in can_so {
        let phan = |ds: &[Option<String>; 2]| dan_phu(ds[c.i].as_ref(), cho_cua(&c.k), (c.trang + 1, tong));
        let hinh = in_phu(&c.k, &phan(&c.k.tep_dau), &phan(&c.k.tep_chan));
        if let Some(t) = trang.get_mut(c.trang) {
            t.hinh.splice(..c.hinh, hinh);
        }
    }
    Ok(trang)
}

/// Puts a piece on a page; `dai` limits it to a band when it is split.
/// Đặt một mẩu lên trang; `dai` giới hạn trong một dải khi mẩu bị tách.
fn dat(t: &mut Trang, m: &Mau, x: f32, y: f32, dai: Option<(f32, f32)>) {
    if let Some((a, b)) = dai {
        t.hinh.push(Hinh::Cat { x: -1.0e3, y: a, w: 1.0e4, h: b - a });
    }
    for h in &m.hinh {
        let mut h = h.clone();
        h.doi(x, y);
        t.hinh.push(h);
    }
    if dai.is_some() {
        t.hinh.push(Hinh::HetCat);
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn dinh_dang_so() {
        assert_eq!(dinh_so(4, "upperRoman"), "IV");
        assert_eq!(dinh_so(3, "lowerLetter"), "c");
        assert_eq!(dinh_so(28, "upperLetter"), "BB");
        assert_eq!(dinh_so(7, "decimal"), "7");
        assert_eq!(chu_tren(Some(0x1F3864)), 0xFFFFFF);
        assert_eq!(chu_tren(Some(0xFFFF00)), 0);
    }

    #[test]
    fn tach_o_dau_tab() {
        let k = KieuChu::default();
        let mut m = vec![("-\tNội dung".to_string(), k.clone())];
        assert_eq!(tach_tab(&mut m).unwrap().0, "-");
        assert_eq!(m[0].0, "Nội dung");
        let mut m = vec![("Chương 1\t".to_string(), k.clone()), ("5".to_string(), k.clone())];
        let sau = tach_tab_cuoi(&mut m).unwrap();
        assert_eq!((m[0].0.as_str(), sau.iter().map(|s| s.0.as_str()).collect::<String>()), ("Chương 1", "5".to_string()));
        assert!(tach_tab_cuoi(&mut vec![("\tabc".to_string(), k)]).is_none());
    }
}
