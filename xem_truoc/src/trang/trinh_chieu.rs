//! PowerPoint files (.pptx, .pptm, .ppsx): one page per slide. Backgrounds, text with the
//! inherited sizes and colours of the layout and master, shapes, pictures, tables, groups.
//! Not drawn: charts, SmartArt without a saved drawing, rotation, effects.
//! Tệp PowerPoint (.pptx, .pptm, .ppsx): mỗi trang chiếu là một trang. Nền, chữ theo cỡ và màu kế
//! thừa từ bố cục và trang gốc, hình khối, ảnh, bảng, nhóm. Không vẽ: biểu đồ, SmartArt không kèm
//! bản vẽ, phần xoay, hiệu ứng.
use super::goi::{doc, doi_sang, mau_hex, pha, ChuDe, Goi, Nut, NutXml, QuanHe};
use super::ve::{BoVe, Canh, GianDong, Hinh, KhoiChu, KieuChu, Net, Trang, THUT};
use std::collections::HashMap;
use std::rc::Rc;

const EMU: f32 = 12700.0;
const TOI_DA_TRANG: usize = 300;

/// Text properties of one outline level. / Thuộc tính chữ của một cấp dàn ý.
#[derive(Clone, Default)]
struct CapChu {
    co: Option<f32>,
    dam: Option<bool>,
    nghieng: Option<bool>,
    gach: Option<bool>,
    hoa: Option<bool>,
    mau: Option<u32>,
    phong: Option<String>,
    canh: Option<Canh>,
    trai: Option<f32>,
    dau: Option<f32>,
    /// Bullet: `Some(None)` = none. / Dấu đầu dòng: `Some(None)` = không có.
    bu: Option<Option<String>>,
    truoc: Option<(f32, bool)>,
    dong: Option<GianDong>,
}

impl CapChu {
    fn de_len(&mut self, b: &CapChu) {
        macro_rules! de { ($($t:ident),*) => { $( if b.$t.is_some() { self.$t = b.$t.clone(); } )* }; }
        de!(co, dam, nghieng, gach, hoa, mau, phong, canh, trai, dau, bu, truoc, dong);
    }
}

type Cap9 = [CapChu; 9];

fn de_9(a: &mut Cap9, b: &Cap9) {
    for (a, b) in a.iter_mut().zip(b) {
        a.de_len(b);
    }
}

/// Colours of one slide: theme and the master's colour map.
/// Màu của một trang chiếu: chủ đề và bảng đổi màu của trang gốc.
#[derive(Clone, Default)]
struct BoMau {
    cd: ChuDe,
    doi: HashMap<String, String>,
}

impl BoMau {
    /// Colour held by `n` (its srgbClr / schemeClr… child). / Màu mà `n` mang (con srgbClr / schemeClr…).
    fn lay(&self, n: Nut) -> Option<u32> {
        n.children().filter(|c| c.is_element()).find_map(|c| {
            let goc = match c.tag_name().name() {
                "srgbClr" => mau_hex(c.tt("val")?)?,
                "sysClr" => c.tt("lastClr").and_then(mau_hex).unwrap_or(0),
                "schemeClr" => {
                    let t = c.tt("val")?;
                    self.cd.lay(self.doi.get(t).map_or(t, |s| s.as_str()))?
                }
                "prstClr" => match c.tt("val")? {
                    "white" => 0xFFFFFF,
                    "red" => 0xFF0000,
                    "green" => 0x008000,
                    "blue" => 0x0000FF,
                    "yellow" => 0xFFFF00,
                    "gray" | "grey" => 0x808080,
                    _ => 0,
                },
                _ => return None,
            };
            let (mut nhan, mut cong) = (1.0, 0.0);
            let mut m = goc;
            for x in c.children().filter(|x| x.is_element()) {
                let v = x.so("val").unwrap_or(0.0) / 100_000.0;
                match x.tag_name().name() {
                    "lumMod" => nhan = v,
                    "lumOff" => cong = v,
                    "shade" => m = pha(0, m, v),
                    "tint" => m = pha(0xFFFFFF, m, v),
                    // Transparency is shown as if on white paper. / Độ trong suốt hiện như đặt trên giấy trắng.
                    "alpha" => m = pha(0xFFFFFF, m, v),
                    _ => {}
                }
            }
            Some(if nhan != 1.0 || cong != 0.0 { doi_sang(m, nhan, cong) } else { m })
        })
    }

    /// Fill of a shape: `None` when not given, `Some(None)` for "no fill".
    /// Nền của hình: `None` khi không ghi, `Some(None)` là "không tô".
    fn nen(&self, n: Nut) -> Option<Option<u32>> {
        n.children().filter(|c| c.is_element()).find_map(|c| match c.tag_name().name() {
            "noFill" => Some(None),
            "solidFill" => Some(self.lay(c)),
            "gradFill" => {
                let ds: Vec<u32> = c.con("gsLst").iter().flat_map(|g| g.cac("gs")).filter_map(|g| self.lay(g)).collect();
                Some(match (ds.first(), ds.last()) {
                    (Some(a), Some(b)) => Some(pha(*a, *b, 0.5)),
                    _ => None,
                })
            }
            "pattFill" => Some(c.con("bgClr").and_then(|b| self.lay(b))),
            _ => None,
        })
    }

    fn cap(&self, n: Nut) -> CapChu {
        let r = n.con("defRPr");
        let mut c = r.map(|r| self.chay(r)).unwrap_or_default();
        c.canh = n.tt("algn").map(|a| match a {
            "ctr" => Canh::Giua,
            "r" => Canh::Phai,
            "just" | "dist" => Canh::Deu,
            _ => Canh::Trai,
        });
        c.trai = n.so("marL").map(|v| v / EMU);
        c.dau = n.so("indent").map(|v| v / EMU);
        c.bu = if n.con("buNone").is_some() {
            Some(None)
        } else if let Some(b) = n.con("buChar") {
            let phong = n.con("buFont").and_then(|f| f.tt("typeface")).unwrap_or("");
            let k = b.tt("char").unwrap_or("•");
            Some(Some(match k.chars().next() {
                Some('§') if phong.starts_with("Wingdings") => "▪".into(),
                Some('Ø') if phong.starts_with("Wingdings") => "➢".into(),
                Some('ü') if phong.starts_with("Wingdings") => "✓".into(),
                Some('q') if phong.starts_with("Wingdings") => "❑".into(),
                Some('v') if phong.starts_with("Wingdings") => "❖".into(),
                Some('\u{E000}'..='\u{F8FF}') => "•".into(),
                _ => k.into(),
            }))
        } else {
            // "#1" marks automatic numbering. / "#1" đánh dấu đánh số tự động.
            n.con("buAutoNum").map(|a| Some(format!("#{}", a.tt("type").unwrap_or("arabicPeriod"))))
        };
        let khoang = |ten: &str| {
            let s = n.con(ten)?;
            match (s.con("spcPts"), s.con("spcPct")) {
                (Some(p), _) => p.so("val").map(|v| (v / 100.0, false)),
                (_, Some(p)) => p.so("val").map(|v| (v / 100_000.0, true)),
                _ => None,
            }
        };
        c.truoc = khoang("spcBef");
        c.dong = khoang("lnSpc").map(|(v, pt)| if pt { GianDong::Lan(v) } else { GianDong::Dung(v) });
        c
    }

    fn chay(&self, r: Nut) -> CapChu {
        let bat = |t: &str| r.tt(t).map(|v| v == "1" || v == "true");
        CapChu {
            co: r.so("sz").map(|v| v / 100.0),
            dam: bat("b"),
            nghieng: bat("i"),
            gach: r.tt("u").map(|u| u != "none"),
            hoa: r.tt("cap").map(|c| c == "all"),
            mau: self.nen(r).flatten(),
            phong: r.con("latin").and_then(|l| l.tt("typeface")).and_then(|t| match t {
                "+mj-lt" => self.cd.phong_de.clone(),
                "+mn-lt" => self.cd.phong_than.clone(),
                t => Some(t.to_string()),
            }),
            ..Default::default()
        }
    }

    fn cap_9(&self, n: Option<Nut>) -> Cap9 {
        let mut ra = Cap9::default();
        let Some(n) = n else { return ra };
        for c in n.children().filter(|c| c.is_element()) {
            let ten = c.tag_name().name();
            if ten == "defPPr" {
                let m = self.cap(c);
                ra.iter_mut().for_each(|r| r.de_len(&m));
            } else if let Some(i) = ten.strip_prefix("lvl").and_then(|t| t.strip_suffix("pPr")).and_then(|i| i.parse::<usize>().ok()).filter(|i| (1..=9).contains(i)) {
                ra[i - 1].de_len(&self.cap(c));
            }
        }
        ra
    }
}

/// Placeholder of a layout or master: what slides inherit. / Ô giữ chỗ của bố cục hay trang gốc: phần trang chiếu kế thừa.
#[derive(Clone, Default)]
struct GiuCho {
    loai: String,
    idx: Option<String>,
    khung: Option<[f32; 4]>,
    cap: Cap9,
    neo: Option<String>,
    le: [Option<f32>; 4],
    nen: Option<Option<u32>>,
}

fn ph_cua(sp: Nut) -> Option<(String, Option<String>)> {
    let p = sp.children().filter(|c| c.is_element()).find_map(|c| c.tim("nvPr/ph"))?;
    let loai = match p.tt("type").unwrap_or("body") {
        "ctrTitle" => "title",
        "subTitle" | "obj" => "body",
        t => t,
    };
    Some((loai.to_string(), p.tt("idx").map(str::to_string)))
}

fn khung_cua(n: Option<Nut>) -> Option<[f32; 4]> {
    let x = n?;
    let (o, e) = (x.con("off")?, x.con("ext")?);
    Some([o.so("x")? / EMU, o.so("y")? / EMU, e.so("cx")? / EMU, e.so("cy")? / EMU])
}

fn le_cua(b: Option<Nut>) -> [Option<f32>; 4] {
    ["lIns", "tIns", "rIns", "bIns"].map(|t| b.and_then(|b| b.so(t)).map(|v| v / EMU))
}

/// A layout or master, with the colours it uses. / Một bố cục hay trang gốc, kèm bộ màu nó dùng.
struct Nen {
    chu: String,
    qh: QuanHe,
    mau: BoMau,
    giu: Vec<GiuCho>,
    /// title, body, other. / tiêu đề, thân bài, khác.
    kieu: [Cap9; 3],
    goc: Option<Rc<Nen>>,
}

struct BoChieu<'g> {
    ve: &'g BoVe,
    goi: &'g Goi,
    mac: Cap9,
    rong: f32,
    cao: f32,
    nen: HashMap<String, Rc<Nen>>,
}

/// Maps a group's inner coordinates to the slide. / Đổi toạ độ trong nhóm ra trang chiếu.
#[derive(Clone, Copy)]
struct Doi {
    x: f32,
    y: f32,
    tx: f32,
    ty: f32,
}

impl Doi {
    fn ap(self, k: [f32; 4]) -> [f32; 4] {
        [self.x + k[0] * self.tx, self.y + k[1] * self.ty, k[2] * self.tx, k[3] * self.ty]
    }
}

/// What the shapes of one part need. / Thứ các hình của một phần cần.
struct NguCanh<'a> {
    qh: &'a QuanHe,
    mau: &'a BoMau,
    /// Layout (then master) to inherit from; `None` when drawing the layout itself.
    /// Bố cục (rồi trang gốc) để kế thừa; `None` khi vẽ chính bố cục.
    nen: Option<&'a Nen>,
    so_trang: usize,
}

impl BoChieu<'_> {
    fn nap_nen(&mut self, tep: &str) -> Option<Rc<Nen>> {
        if let Some(n) = self.nen.get(tep) {
            return Some(n.clone());
        }
        let chu = self.goi.chu(tep)?;
        let qh = self.goi.quan_he(tep);
        let goc = qh.values().find(|q| q.0 == "slideMaster").map(|q| q.1.clone()).and_then(|t| self.nap_nen(&t));
        let d = doc(&chu).ok()?;
        let g = d.root_element();
        let mut mau = match &goc {
            Some(m) => m.mau.clone(),
            None => BoMau { cd: qh.values().find(|q| q.0 == "theme").map(|q| ChuDe::doc(self.goi, &q.1)).unwrap_or_default(), doi: HashMap::new() },
        };
        if let Some(m) = g.con("clrMap").or(g.tim("clrMapOvr/overrideClrMapping")) {
            mau.doi = m.attributes().map(|a| (a.name().to_string(), a.value().to_string())).collect();
        }
        let kieu = match &goc {
            Some(m) => m.kieu.clone(),
            None => ["titleStyle", "bodyStyle", "otherStyle"].map(|t| mau.cap_9(g.con("txStyles").and_then(|s| s.con(t)))),
        };
        let giu = g
            .tim("cSld/spTree")
            .iter()
            .flat_map(|t| t.cac("sp"))
            .filter_map(|sp| {
                let (loai, idx) = ph_cua(sp)?;
                let b = sp.tim("txBody/bodyPr");
                Some(GiuCho {
                    loai,
                    idx,
                    khung: khung_cua(sp.tim("spPr/xfrm")),
                    cap: mau.cap_9(sp.tim("txBody/lstStyle")),
                    neo: b.and_then(|b| b.tt("anchor")).map(str::to_string),
                    le: le_cua(b),
                    nen: sp.con("spPr").and_then(|s| mau.nen(s)),
                })
            })
            .collect();
        let n = Rc::new(Nen { chu, qh, mau, giu, kieu, goc });
        self.nen.insert(tep.to_string(), n.clone());
        Some(n)
    }

    /// Inherited placeholder: layout by index (or type), over the master by type.
    /// Ô giữ chỗ kế thừa: bố cục theo số (hay loại), đè lên trang gốc theo loại.
    fn ke_thua(&self, nen: &Nen, loai: &str, idx: &Option<String>) -> GiuCho {
        let mut ra = GiuCho::default();
        let mut loai = loai.to_string();
        let bo_cuc = nen.giu.iter().find(|g| idx.is_some() && g.idx == *idx).or_else(|| nen.giu.iter().find(|g| g.loai == loai));
        if let Some(b) = bo_cuc {
            loai = b.loai.clone();
        }
        let goc = nen.goc.as_ref().and_then(|m| m.giu.iter().find(|g| g.loai == loai).or_else(|| m.giu.iter().find(|g| g.loai == "body" && !matches!(loai.as_str(), "title" | "dt" | "ftr" | "sldNum"))));
        for g in [goc, bo_cuc].into_iter().flatten() {
            ra.khung = g.khung.or(ra.khung);
            ra.neo = g.neo.clone().or(ra.neo);
            ra.nen = g.nen.or(ra.nen);
            for i in 0..4 {
                ra.le[i] = g.le[i].or(ra.le[i]);
            }
            de_9(&mut ra.cap, &g.cap);
        }
        ra.loai = loai;
        ra
    }

    fn cay(&self, n: Nut, nc: &NguCanh, doi: Doi, ra: &mut Vec<Hinh>, sau: usize) {
        for sp in n.children().filter(|c| c.is_element()) {
            match sp.tag_name().name() {
                "sp" | "cxnSp" => self.hinh(sp, nc, doi, ra),
                "pic" => self.anh(sp, nc, doi, ra),
                "grpSp" if sau < 8 => {
                    let x = sp.tim("grpSpPr/xfrm");
                    let con = x.and_then(|x| {
                        let (o, e) = (x.con("chOff")?, x.con("chExt")?);
                        Some([o.so("x")? / EMU, o.so("y")? / EMU, e.so("cx")? / EMU, e.so("cy")? / EMU])
                    });
                    let d = match (khung_cua(x), con) {
                        (Some(k), Some(c)) if c[2] > 0.0 && c[3] > 0.0 => {
                            let k = doi.ap(k);
                            let (tx, ty) = (k[2] / c[2], k[3] / c[3]);
                            Doi { x: k[0] - c[0] * tx, y: k[1] - c[1] * ty, tx, ty }
                        }
                        _ => doi,
                    };
                    self.cay(sp, nc, d, ra, sau + 1);
                }
                "graphicFrame" => {
                    let Some(k) = khung_cua(sp.con("xfrm")).map(|k| doi.ap(k)) else { continue };
                    if let Some(t) = sp.trong("tbl") {
                        self.bang(t, nc, k, ra);
                    }
                }
                "AlternateContent" => {
                    if let Some(c) = sp.con("Choice").or(sp.con("Fallback")) {
                        self.cay(c, nc, doi, ra, sau + 1);
                    }
                }
                _ => {}
            }
        }
    }

    fn anh(&self, sp: Nut, nc: &NguCanh, doi: Doi, ra: &mut Vec<Hinh>) {
        let ke = ph_cua(sp).and_then(|(l, i)| nc.nen.map(|n| self.ke_thua(n, &l, &i)));
        let Some(k) = khung_cua(sp.tim("spPr/xfrm")).or(ke.and_then(|k| k.khung)).map(|k| doi.ap(k)) else { return };
        let Some(du_lieu) = sp.tim("blipFill/blip").and_then(|b| b.tt("embed")).and_then(|i| nc.qh.get(i)).and_then(|q| self.goi.anh(&q.1)) else { return };
        ra.push(Hinh::Anh { x: k[0], y: k[1], w: k[2], h: k[3], du_lieu, xen: xen_cua(sp.tim("blipFill/srcRect")) });
    }

    fn hinh(&self, sp: Nut, nc: &NguCanh, doi: Doi, ra: &mut Vec<Hinh>) {
        let ph = ph_cua(sp);
        let ke = match (&ph, nc.nen) {
            (Some((l, i)), Some(n)) => self.ke_thua(n, l, i),
            // A placeholder of the layout itself is only a hint. / Ô giữ chỗ của chính bố cục chỉ là gợi ý.
            (Some(_), None) => return,
            _ => GiuCho::default(),
        };
        let pr = sp.con("spPr");
        let Some(k) = khung_cua(pr.and_then(|p| p.con("xfrm"))).or(ke.khung).map(|k| doi.ap(k)) else { return };
        let kieu = sp.con("style");
        let tham = |ten: &str| kieu.and_then(|s| s.con(ten)).filter(|r| r.tt("idx") != Some("0")).and_then(|r| nc.mau.lay(r));
        let noi = sp.la("cxnSp");
        let nen = if noi { None } else { pr.and_then(|p| nc.mau.nen(p)).or(ke.nen).unwrap_or_else(|| tham("fillRef")) };
        let ln = pr.and_then(|p| p.con("ln"));
        let day = ln.and_then(|l| l.so("w")).map_or(0.75, |w| w / EMU);
        let vien = ln.and_then(|l| nc.mau.nen(l)).unwrap_or_else(|| tham("lnRef")).map(|m| (m, day));
        if let Some(b) = pr.and_then(|p| p.con("blipFill")) {
            if let Some(du_lieu) = b.con("blip").and_then(|b| b.tt("embed")).and_then(|i| nc.qh.get(i)).and_then(|q| self.goi.anh(&q.1)) {
                ra.push(Hinh::Anh { x: k[0], y: k[1], w: k[2], h: k[3], du_lieu, xen: xen_cua(b.con("srcRect")) });
            }
        }
        let [x, y, w, h] = k;
        let dang = pr.and_then(|p| p.con("prstGeom")).and_then(|g| g.tt("prst")).unwrap_or("rect");
        let lat = |t: &str| pr.and_then(|p| p.con("xfrm")).is_some_and(|f| matches!(f.tt(t), Some("1" | "true")));
        if let Some(c) = pr.and_then(|p| p.con("custGeom")) {
            for p in c.con("pathLst").iter().flat_map(|l| l.cac("path")) {
                ra.push(Hinh::Duong { x, y, net: Rc::new(duong_tu_do(p, w, h)), mau: nen, vien });
            }
        } else if noi || dang == "line" || dang.ends_with("Connector1") {
            if let Some((mau, day)) = vien {
                let (y1, y2) = if lat("flipV") != lat("flipH") { (y + h, y) } else { (y, y + h) };
                ra.push(Hinh::Vach { x1: x, y1, x2: x + w, y2, mau, day });
            }
        } else if nen.is_some() || vien.is_some() {
            match dang {
                "ellipse" | "flowChartConnector" | "donut" => ra.push(Hinh::Elip { x, y, w, h, mau: nen, vien }),
                _ => match da_giac(dang) {
                    Some(d) => {
                        let mut net: Vec<Net> = d.iter().enumerate().map(|(i, &(a, b))| if i == 0 { Net::Di(a * w, b * h) } else { Net::Thang(a * w, b * h) }).collect();
                        net.push(Net::Dong);
                        ra.push(Hinh::Duong { x, y, net: Rc::new(net), mau: nen, vien });
                    }
                    None => {
                        let ty = pr.and_then(|p| p.tim("prstGeom/avLst/gd")).and_then(|g| g.tt("fmla")).and_then(|f| f.strip_prefix("val ")).and_then(|v| v.parse::<f32>().ok()).unwrap_or(16667.0) / 100_000.0;
                        let bo = if dang.starts_with("round") || dang == "flowChartAlternateProcess" { w.min(h) * ty.clamp(0.0, 0.5) } else { 0.0 };
                        if let Some(mau) = nen {
                            ra.push(Hinh::Hop { x, y, w, h, mau, bo });
                        }
                        if let Some((mau, day)) = vien {
                            ra.push(Hinh::Vien { x, y, w, h, mau, day, bo });
                        }
                    }
                },
            }
        }
        if let Some(t) = sp.con("txBody") {
            let mut cap = self.mac.clone();
            if let Some(n) = nc.nen {
                let i = match ph.as_ref().map(|_| ke.loai.as_str()) {
                    Some("title") => 0,
                    Some("dt" | "ftr" | "sldNum") | None => 2,
                    Some(_) => 1,
                };
                de_9(&mut cap, &n.kieu[i]);
            }
            de_9(&mut cap, &ke.cap);
            if let Some(m) = kieu.and_then(|s| s.con("fontRef")).and_then(|r| nc.mau.lay(r)) {
                cap.iter_mut().for_each(|c| c.mau = Some(m));
            }
            de_9(&mut cap, &nc.mau.cap_9(t.con("lstStyle")));
            let b = t.con("bodyPr");
            let le = le_cua(b);
            let mac = [7.2, 3.6, 7.2, 3.6];
            let le: [f32; 4] = std::array::from_fn(|i| le[i].or(ke.le[i]).unwrap_or(mac[i]));
            let neo = b.and_then(|b| b.tt("anchor")).map(str::to_string).or(ke.neo).unwrap_or_default();
            let ty = b.and_then(|b| b.con("normAutofit")).and_then(|f| f.so("fontScale")).map_or(1.0, |v| v / 100_000.0);
            let mot_dong = b.and_then(|b| b.tt("wrap")) == Some("none");
            let (cac, cao) = self.chu(t, &cap, nc, w - le[0] - le[2], ty, mot_dong);
            let du = h - le[1] - le[3] - cao;
            let dy = y + le[1]
                + match neo.as_str() {
                    "ctr" => du / 2.0,
                    "b" => du,
                    _ => 0.0,
                };
            for (cx, cy, khoi) in cac {
                ra.push(Hinh::Chu { x: x + le[0] + cx, y: dy + cy, khoi });
            }
        }
    }

    /// Paragraphs of a text body: positions inside the box and the total height.
    /// Các đoạn của một khối chữ: vị trí trong hộp và tổng chiều cao.
    fn chu(&self, t: Nut, cap: &Cap9, nc: &NguCanh, rong: f32, ty: f32, mot_dong: bool) -> (Vec<(f32, f32, Rc<KhoiChu>)>, f32) {
        let mut ra = Vec::new();
        let mut y = 0.0;
        let mut dem = [0i32; 9];
        for (so_doan, p) in t.cac("p").enumerate() {
            let pr = p.con("pPr");
            let lvl = (pr.and_then(|p| p.so("lvl")).unwrap_or(0.0) as usize).min(8);
            let mut c = cap[lvl].clone();
            if let Some(pr) = pr {
                c.de_len(&nc.mau.cap(pr));
            }
            let kieu = |c: &CapChu| KieuChu {
                phong: c.phong.clone().or_else(|| nc.mau.cd.phong_than.clone()).unwrap_or_else(|| "Calibri".into()),
                co: c.co.unwrap_or(18.0) * ty,
                dam: c.dam == Some(true),
                nghieng: c.nghieng == Some(true),
                gach: c.gach == Some(true),
                mau: c.mau.unwrap_or_else(|| nc.mau.cd.lay(nc.mau.doi.get("tx1").map_or("dk1", |s| s.as_str())).unwrap_or(0)),
                ..Default::default()
            };
            let mut manh: Vec<(String, KieuChu)> = Vec::new();
            for r in p.children().filter(|r| r.is_element()) {
                let mut k = c.clone();
                if let Some(rp) = r.con("rPr") {
                    k.de_len(&nc.mau.chay(rp));
                    if rp.con("hlinkClick").is_some() {
                        k.gach = Some(true);
                        k.mau = nc.mau.cd.lay("hlink").or(k.mau);
                    }
                }
                let s = match r.tag_name().name() {
                    "r" => r.con("t").and_then(|t| t.text()).unwrap_or("").to_string(),
                    "fld" if r.tt("type") == Some("slidenum") => nc.so_trang.to_string(),
                    "fld" => r.con("t").and_then(|t| t.text()).unwrap_or("").to_string(),
                    "br" => "\u{2028}".to_string(),
                    _ => continue,
                };
                manh.push((if k.hoa == Some(true) { s.to_uppercase() } else { s }, kieu(&k)));
            }
            let trong = manh.iter().all(|m| m.0.is_empty());
            if trong {
                let mut k = c.clone();
                if let Some(e) = p.con("endParaRPr") {
                    k.de_len(&nc.mau.chay(e));
                }
                manh = vec![(" ".into(), kieu(&k))];
            }
            let co = manh[0].1.co;
            if let Some((v, pt)) = c.truoc.filter(|_| so_doan > 0) {
                y += if pt { v * co * 1.2 } else { v };
            }
            let canh = c.canh.unwrap_or_default();
            let (trai, dau) = (c.trai.unwrap_or(0.0).max(0.0), c.dau.unwrap_or(0.0));
            let gian = c.dong.unwrap_or_default();
            let nhan = c.bu.clone().flatten().filter(|_| !trong).map(|b| match b.strip_prefix('#') {
                Some(k) => {
                    dem[lvl] += 1;
                    dem[lvl + 1..].fill(0);
                    let n = dem[lvl];
                    let s = if k.starts_with("alphaLc") { ((b'a' + ((n - 1) % 26) as u8) as char).to_string() } else if k.starts_with("alphaUc") { ((b'A' + ((n - 1) % 26) as u8) as char).to_string() } else { n.to_string() };
                    s + if k.ends_with("ParenR") { ")" } else { "." }
                }
                None => b,
            });
            let mut thut = if nhan.is_none() { dau } else { 0.0 };
            let mut x = trai;
            if let Some(n) = nhan {
                let k = KieuChu { gach: false, ..manh[0].1.clone() };
                if matches!(canh, Canh::Giua | Canh::Phai) {
                    manh.insert(0, (n + " ", k));
                } else if let Ok(b) = self.ve.xep(&[(n, k)], 1000.0, Canh::Trai, gian, false) {
                    let rn = BoVe::rong_chu(&b);
                    if dau >= 0.0 || rn > -dau {
                        thut = dau + rn + co * 0.3;
                    }
                    ra.push((trai + dau, y, Rc::new(b)));
                }
            }
            if thut > 0.5 && matches!(canh, Canh::Trai | Canh::Deu) {
                let k = KieuChu { gach: false, ..manh[0].1.clone() };
                manh.insert(0, (THUT.to_string(), k));
            }
            let w = (rong - trai).max(4.0);
            let Ok(b) = self.ve.xep_thut(&manh, w, if mot_dong { Canh::Trai } else { canh }, gian, !mot_dong, thut.max(0.0)) else { continue };
            if mot_dong {
                x += match canh {
                    Canh::Giua => (w - BoVe::rong_chu(&b)) / 2.0,
                    Canh::Phai => w - BoVe::rong_chu(&b),
                    _ => 0.0,
                };
            }
            let cao = b.cao;
            ra.push((x, y, Rc::new(b)));
            y += cao;
        }
        (ra, y)
    }

    fn bang(&self, t: Nut, nc: &NguCanh, k: [f32; 4], ra: &mut Vec<Hinh>) {
        let cot: Vec<f32> = t.con("tblGrid").iter().flat_map(|g| g.cac("gridCol")).map(|c| c.so("w").unwrap_or(0.0) / EMU).collect();
        let tong: f32 = cot.iter().sum();
        if tong <= 0.0 {
            return;
        }
        let ty = k[2] / tong;
        let pr = t.con("tblPr");
        let co = |ten: &str| pr.is_some_and(|p| matches!(p.tt(ten), Some("1" | "true")));
        let nhan = nc.mau.cd.lay("accent1").unwrap_or(0x4472C4);
        // Tables with a style and no fill of their own: PowerPoint's usual "Medium Style 2".
        // Bảng có kiểu mà không tô riêng: kiểu thường dùng "Medium Style 2" của PowerPoint.
        let co_kieu = pr.and_then(|p| p.con("tableStyleId")).and_then(|s| s.text()).is_some_and(|s| !s.contains("2D5ABB26") && !s.contains("5940675A"));
        let ke = pr.and_then(|p| p.con("tableStyleId")).and_then(|s| s.text()).is_some_and(|s| s.contains("5940675A"));
        let mut y = k[1];
        for (r, tr) in t.cac("tr").enumerate() {
            let dau = r == 0 && co("firstRow") && co_kieu;
            let mut cac = Vec::new();
            let mut cao = tr.so("h").unwrap_or(0.0) / EMU * ty;
            for (c, tc) in tr.cac("tc").enumerate() {
                if tc.tt("hMerge").is_some() || tc.tt("vMerge").is_some() || c >= cot.len() {
                    continue;
                }
                let span = tc.so("gridSpan").unwrap_or(1.0) as usize;
                let w: f32 = cot[c..(c + span.max(1)).min(cot.len())].iter().sum::<f32>() * ty;
                let x = k[0] + cot[..c].iter().sum::<f32>() * ty;
                let tp = tc.con("tcPr");
                let mut cap = self.mac.clone();
                if dau {
                    cap.iter_mut().for_each(|c| {
                        c.dam = Some(true);
                        c.mau = Some(0xFFFFFF);
                    });
                }
                let nen = tp.and_then(|p| nc.mau.nen(p)).unwrap_or(if dau {
                    Some(nhan)
                } else if co_kieu {
                    Some(pha(0xFFFFFF, nhan, if co("bandRow") && r % 2 == usize::from(co("firstRow")) { 0.2 } else { 0.1 }))
                } else {
                    None
                });
                let (chu, h) = tc.con("txBody").map(|b| self.chu(b, &cap, nc, w - 14.4, 1.0, false)).unwrap_or_default();
                if tc.so("rowSpan").unwrap_or(1.0) <= 1.0 {
                    cao = cao.max(h + 7.2);
                }
                cac.push((x, w, tp, nen, chu, h));
            }
            for (x, w, tp, nen, chu, h) in cac {
                if let Some(mau) = nen {
                    ra.push(Hinh::Hop { x, y, w, h: cao, mau, bo: 0.0 });
                }
                let du = (cao - 7.2 - h).max(0.0);
                let dy = match tp.and_then(|p| p.tt("anchor")) {
                    Some("ctr") => du / 2.0,
                    Some("b") => du,
                    _ => 0.0,
                };
                ra.extend(chu.into_iter().map(|(cx, cy, khoi)| Hinh::Chu { x: x + 7.2 + cx, y: y + 3.6 + dy + cy, khoi }));
                for (ten, x1, y1, x2, y2) in [("lnL", x, y, x, y + cao), ("lnR", x + w, y, x + w, y + cao), ("lnT", x, y, x + w, y), ("lnB", x, y + cao, x + w, y + cao)] {
                    let l = tp.and_then(|p| p.con(ten));
                    let mau = match l.and_then(|l| nc.mau.nen(l)) {
                        Some(m) => m,
                        None if ke => Some(0),
                        None => co_kieu.then_some(0xFFFFFF),
                    };
                    if let Some(mau) = mau {
                        ra.push(Hinh::Vach { x1, y1, x2, y2, mau, day: l.and_then(|l| l.so("w")).map_or(1.0, |w| w / EMU) });
                    }
                }
            }
            y += cao;
        }
    }
}

fn xen_cua(n: Option<Nut>) -> [f32; 4] {
    n.map_or([0.0; 4], |r| ["l", "t", "r", "b"].map(|t| (r.so(t).unwrap_or(0.0) / 100_000.0).clamp(0.0, 0.9)))
}

/// Common shapes as polygons of the unit box. / Các hình thường gặp dưới dạng đa giác trong ô đơn vị.
fn da_giac(dang: &str) -> Option<&'static [(f32, f32)]> {
    Some(match dang {
        "triangle" | "flowChartExtract" => &[(0.5, 0.0), (1.0, 1.0), (0.0, 1.0)],
        "rtTriangle" => &[(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)],
        "diamond" | "flowChartDecision" => &[(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)],
        "parallelogram" | "flowChartInputOutput" => &[(0.2, 0.0), (1.0, 0.0), (0.8, 1.0), (0.0, 1.0)],
        "trapezoid" => &[(0.2, 0.0), (0.8, 0.0), (1.0, 1.0), (0.0, 1.0)],
        "hexagon" => &[(0.2, 0.0), (0.8, 0.0), (1.0, 0.5), (0.8, 1.0), (0.2, 1.0), (0.0, 0.5)],
        "pentagon" => &[(0.5, 0.0), (1.0, 0.38), (0.81, 1.0), (0.19, 1.0), (0.0, 0.38)],
        "homePlate" => &[(0.0, 0.0), (0.8, 0.0), (1.0, 0.5), (0.8, 1.0), (0.0, 1.0)],
        "chevron" => &[(0.0, 0.0), (0.8, 0.0), (1.0, 0.5), (0.8, 1.0), (0.0, 1.0), (0.2, 0.5)],
        "rightArrow" => &[(0.0, 0.25), (0.6, 0.25), (0.6, 0.0), (1.0, 0.5), (0.6, 1.0), (0.6, 0.75), (0.0, 0.75)],
        "leftArrow" => &[(1.0, 0.25), (0.4, 0.25), (0.4, 0.0), (0.0, 0.5), (0.4, 1.0), (0.4, 0.75), (1.0, 0.75)],
        "downArrow" => &[(0.25, 0.0), (0.25, 0.6), (0.0, 0.6), (0.5, 1.0), (1.0, 0.6), (0.75, 0.6), (0.75, 0.0)],
        "upArrow" => &[(0.25, 1.0), (0.25, 0.4), (0.0, 0.4), (0.5, 0.0), (1.0, 0.4), (0.75, 0.4), (0.75, 1.0)],
        _ => return None,
    })
}

/// Custom outline (`a:path`) scaled to the shape's box. / Đường bao tự do (`a:path`) co về khung của hình.
fn duong_tu_do(p: Nut, w: f32, h: f32) -> Vec<Net> {
    let (pw, ph) = (p.so("w").filter(|v| *v > 0.0).unwrap_or(w * EMU), p.so("h").filter(|v| *v > 0.0).unwrap_or(h * EMU));
    let mut ra = Vec::new();
    for l in p.children().filter(|l| l.is_element()) {
        let d: Vec<(f32, f32)> = l.cac("pt").map(|t| (t.so("x").unwrap_or(0.0) / pw * w, t.so("y").unwrap_or(0.0) / ph * h)).collect();
        match (l.tag_name().name(), d.as_slice()) {
            ("moveTo", [a]) => ra.push(Net::Di(a.0, a.1)),
            ("lnTo", [a]) => ra.push(Net::Thang(a.0, a.1)),
            ("cubicBezTo", [a, b, c]) => ra.push(Net::Cong([a.0, a.1, b.0, b.1, c.0, c.1])),
            ("quadBezTo", [a, b]) => ra.push(Net::Cong([a.0, a.1, a.0, a.1, b.0, b.1])),
            ("close", _) => ra.push(Net::Dong),
            _ => {}
        }
    }
    ra
}

/// Slides as pages. `toi`: stop after this one (0-based).
/// Các trang chiếu thành trang. `toi`: dừng sau trang này (đếm từ 0).
pub fn dung(ve: &BoVe, goi: &Goi, toi: Option<usize>) -> Result<Vec<Trang>, String> {
    let chinh = goi.phan_chinh()?;
    let chu = goi.chu(&chinh).ok_or("thiếu bài trình chiếu")?;
    let d = doc(&chu)?;
    let g = d.root_element();
    let qh = goi.quan_he(&chinh);
    let kho = g.con("sldSz");
    let canh = |t: &str, mac: f32| kho.and_then(|k| k.so(t)).map_or(mac, |v| v / EMU).clamp(72.0, 4000.0);
    let mut bc = BoChieu { ve, goi, mac: Cap9::default(), rong: canh("cx", 960.0), cao: canh("cy", 540.0), nen: HashMap::new() };
    let gioi_han = toi.map_or(TOI_DA_TRANG, |t| t + 1);
    let mut ra = Vec::new();
    for s in g.con("sldIdLst").iter().flat_map(|l| l.cac("sldId")).take(gioi_han) {
        // `r:id`, not the slide's own `id`. / `r:id`, không phải `id` riêng của trang chiếu.
        let id = s.attributes().find(|a| a.name() == "id" && a.namespace().is_some()).map(|a| a.value());
        let Some(tep) = id.and_then(|i| qh.get(i)).map(|q| q.1.clone()) else { continue };
        let Some(chu) = goi.chu(&tep) else { continue };
        let Ok(d) = doc(&chu) else { continue };
        let sl = d.root_element();
        let qs = goi.quan_he(&tep);
        let bo_cuc = qs.values().find(|q| q.0 == "slideLayout").map(|q| q.1.clone()).and_then(|t| bc.nap_nen(&t));
        let mut mau = bo_cuc.as_ref().map(|b| b.mau.clone()).unwrap_or_default();
        if let Some(m) = sl.tim("clrMapOvr/overrideClrMapping") {
            mau.doi = m.attributes().map(|a| (a.name().to_string(), a.value().to_string())).collect();
        }
        if ra.is_empty() {
            bc.mac = mau.cap_9(g.con("defaultTextStyle"));
        }
        let so_trang = ra.len() + 1;
        let mut t = Trang { rong: bc.rong, cao: bc.cao, nen: 0xFFFFFF, hinh: Vec::new() };
        let goc = bo_cuc.as_ref().and_then(|b| b.goc.clone());
        let cac_nen: Vec<&Nen> = [goc.as_deref(), bo_cuc.as_deref()].into_iter().flatten().collect();
        let tai_lieu: Vec<_> = cac_nen.iter().filter_map(|n| Some((*n, doc(&n.chu).ok()?))).collect();
        // Background: the slide's, else the layout's, else the master's.
        // Nền: của trang chiếu, không có thì của bố cục, rồi của trang gốc.
        let nen = sl.tim("cSld/bg").map(|b| (b, &qs)).or_else(|| tai_lieu.iter().rev().find_map(|(n, d)| d.root_element().tim("cSld/bg").map(|b| (b, &n.qh))));
        if let Some((b, q)) = nen {
            if let Some(m) = b.con("bgRef").and_then(|r| mau.lay(r)).or_else(|| b.con("bgPr").and_then(|p| mau.nen(p)).flatten()) {
                t.nen = m;
            }
            if let Some(du_lieu) = b.tim("bgPr/blipFill/blip").and_then(|b| b.tt("embed")).and_then(|i| q.get(i)).and_then(|q| goi.anh(&q.1)) {
                t.hinh.push(Hinh::Anh { x: 0.0, y: 0.0, w: bc.rong, h: bc.cao, du_lieu, xen: [0.0; 4] });
            }
        }
        let goc_doi = Doi { x: 0.0, y: 0.0, tx: 1.0, ty: 1.0 };
        let hien_goc = |n: Nut| n.tt("showMasterSp") != Some("0");
        let mut hien = hien_goc(sl);
        let mut ve_nen = Vec::new();
        for (n, d) in tai_lieu.iter().rev() {
            if !hien {
                break;
            }
            ve_nen.push((n, d));
            hien = hien_goc(d.root_element());
        }
        for (n, d) in ve_nen.into_iter().rev() {
            if let Some(c) = d.root_element().tim("cSld/spTree") {
                bc.cay(c, &NguCanh { qh: &n.qh, mau: &n.mau, nen: None, so_trang }, goc_doi, &mut t.hinh, 0);
            }
        }
        if let Some(c) = sl.tim("cSld/spTree") {
            bc.cay(c, &NguCanh { qh: &qs, mau: &mau, nen: bo_cuc.as_deref(), so_trang }, goc_doi, &mut t.hinh, 0);
        }
        ra.push(t);
    }
    if ra.is_empty() {
        return Err("bài trình chiếu không có trang nào".into());
    }
    Ok(ra)
}
