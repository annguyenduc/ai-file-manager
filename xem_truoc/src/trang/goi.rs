//! Office package (zip of XML parts): parts, relationships, small XML helpers, theme colours.
//! Gói Office (zip các phần XML): các phần, quan hệ, vài hàm XML nhỏ, màu chủ đề.
use roxmltree::{Document, Node, ParsingOptions};
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::rc::Rc;

/// At most this many bytes unpacked per part. / Mỗi phần giải nén tối đa chừng này byte.
const TOI_DA: u64 = 48 * 1024 * 1024;
/// Larger packages are not opened. / Gói lớn hơn thì không mở.
const TEP_TOI_DA: u64 = 200 * 1024 * 1024;

pub type Nut<'a> = Node<'a, 'a>;
/// Relationships: id → (last word of the type, target path in the package).
/// Quan hệ: mã → (chữ cuối của loại, đường dẫn đích trong gói).
pub type QuanHe = HashMap<String, (String, String)>;

pub struct Goi {
    zip: RefCell<zip::ZipArchive<std::io::Cursor<Vec<u8>>>>,
    anh: RefCell<HashMap<String, Option<Rc<Vec<u8>>>>>,
}

impl Goi {
    /// Reads the whole file first, so it is not held open while pages are made.
    /// Đọc cả tệp trước, để không giữ tệp mở trong lúc dựng trang.
    pub fn mo(p: &Path) -> Result<Goi, String> {
        if std::fs::metadata(p).map_err(|e| e.to_string())?.len() > TEP_TOI_DA {
            return Err("tệp quá lớn".into());
        }
        let b = std::fs::read(p).map_err(|e| e.to_string())?;
        let zip = zip::ZipArchive::new(std::io::Cursor::new(b)).map_err(|e| e.to_string())?;
        Ok(Goi { zip: RefCell::new(zip), anh: Default::default() })
    }

    pub fn byte(&self, ten: &str) -> Option<Vec<u8>> {
        let mut z = self.zip.borrow_mut();
        let phan = z.by_name(ten.trim_start_matches('/')).ok()?;
        let mut ra = Vec::new();
        phan.take(TOI_DA + 1).read_to_end(&mut ra).ok()?;
        (ra.len() as u64 <= TOI_DA).then_some(ra)
    }

    pub fn chu(&self, ten: &str) -> Option<String> {
        let b = self.byte(ten)?;
        Some(String::from_utf8_lossy(b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&b)).into_owned())
    }

    /// Picture part, kept once per package. / Phần ảnh, mỗi gói chỉ giữ một bản.
    pub fn anh(&self, ten: &str) -> Option<Rc<Vec<u8>>> {
        if let Some(a) = self.anh.borrow().get(ten) {
            return a.clone();
        }
        let a = self.byte(ten).map(Rc::new);
        self.anh.borrow_mut().insert(ten.to_string(), a.clone());
        a
    }

    pub fn quan_he(&self, phan: &str) -> QuanHe {
        let (cha, ten) = phan.rsplit_once('/').unwrap_or(("", phan));
        let tep = if cha.is_empty() { format!("_rels/{ten}.rels") } else { format!("{cha}/_rels/{ten}.rels") };
        let Some(chu) = self.chu(&tep) else { return HashMap::new() };
        let Ok(d) = doc(&chu) else { return HashMap::new() };
        d.root_element()
            .children()
            .filter(|n| n.la("Relationship") && n.attribute("TargetMode") != Some("External"))
            .filter_map(|n| {
                let loai = n.attribute("Type")?.rsplit('/').next()?.to_string();
                Some((n.attribute("Id")?.to_string(), (loai, noi_duong(cha, n.attribute("Target")?))))
            })
            .collect()
    }

    /// Main part of the package (document, workbook, presentation).
    /// Phần chính của gói (tài liệu, sổ tính, bài trình chiếu).
    pub fn phan_chinh(&self) -> Result<String, String> {
        self.quan_he("").into_values().find(|(l, _)| l == "officeDocument").map(|q| q.1).ok_or_else(|| "gói không có phần chính".to_string())
    }
}

/// `goc` + relative target, resolving "..". / `goc` + đích tương đối, giải "..".
pub fn noi_duong(goc: &str, dich: &str) -> String {
    let mut ra: Vec<&str> = if dich.starts_with('/') { Vec::new() } else { goc.split('/').filter(|s| !s.is_empty()).collect() };
    for m in dich.split('/') {
        match m {
            "" | "." => {}
            ".." => {
                ra.pop();
            }
            m => ra.push(m),
        }
    }
    ra.join("/")
}

pub fn doc(chu: &str) -> Result<Document<'_>, String> {
    Document::parse_with_options(chu, ParsingOptions { nodes_limit: 3_000_000, ..Default::default() }).map_err(|e| e.to_string())
}

/// Namespace-blind access: Office files use a fixed set of local names.
/// Truy cập không xét không gian tên: tệp Office dùng một bộ tên cố định.
pub trait NutXml<'a>: Sized {
    fn la(&self, ten: &str) -> bool;
    fn con(&self, ten: &str) -> Option<Nut<'a>>;
    /// Children with this name. / Các con mang tên này.
    fn cac(&self, ten: &'static str) -> impl DoubleEndedIterator<Item = Nut<'a>>;
    fn tim(&self, duong: &str) -> Option<Nut<'a>>;
    /// First descendant with this name. / Con cháu đầu tiên mang tên này.
    fn trong(&self, ten: &str) -> Option<Nut<'a>>;
    /// Attribute by local name. / Thuộc tính theo tên riêng.
    fn tt(&self, ten: &str) -> Option<&'a str>;
    fn so(&self, ten: &str) -> Option<f32>;
    /// On / off property: present without a false value. / Thuộc tính bật tắt: có mặt và không mang giá trị tắt.
    fn bat(&self, ten: &str) -> Option<bool>;
}

impl<'a> NutXml<'a> for Nut<'a> {
    fn la(&self, ten: &str) -> bool {
        self.is_element() && self.tag_name().name() == ten
    }
    fn con(&self, ten: &str) -> Option<Nut<'a>> {
        self.children().find(|n| n.la(ten))
    }
    fn cac(&self, ten: &'static str) -> impl DoubleEndedIterator<Item = Nut<'a>> {
        self.children().filter(move |n| n.la(ten))
    }
    fn tim(&self, duong: &str) -> Option<Nut<'a>> {
        duong.split('/').try_fold(*self, |n, t| n.con(t))
    }
    fn trong(&self, ten: &str) -> Option<Nut<'a>> {
        self.descendants().find(|n| n.la(ten))
    }
    fn tt(&self, ten: &str) -> Option<&'a str> {
        self.attributes().find(|a| a.name() == ten).map(|a| a.value())
    }
    fn so(&self, ten: &str) -> Option<f32> {
        self.tt(ten)?.trim().trim_end_matches("pt").parse::<f32>().ok().filter(|v| v.is_finite())
    }
    fn bat(&self, ten: &str) -> Option<bool> {
        Some(!matches!(self.con(ten)?.tt("val"), Some("0" | "false" | "off" | "none")))
    }
}

pub fn mau_hex(s: &str) -> Option<u32> {
    let s = s.trim().trim_start_matches('#');
    if !s.is_ascii() {
        return None;
    }
    match s.len() {
        6 => u32::from_str_radix(s, 16).ok(),
        8 => u32::from_str_radix(&s[2..], 16).ok(),
        _ => None,
    }
}

/// Theme: colours by name (dk1, lt1, accent1…) and the heading / body fonts.
/// Chủ đề: màu theo tên (dk1, lt1, accent1…) và phông đề mục / thân bài.
#[derive(Default, Clone)]
pub struct ChuDe {
    pub mau: HashMap<String, u32>,
    pub phong_de: Option<String>,
    pub phong_than: Option<String>,
}

impl ChuDe {
    pub fn doc(goi: &Goi, phan: &str) -> ChuDe {
        let mut cd = ChuDe::default();
        let Some(chu) = goi.chu(phan) else { return cd };
        let Ok(d) = doc(&chu) else { return cd };
        let Some(e) = d.root_element().con("themeElements") else { return cd };
        for n in e.con("clrScheme").iter().flat_map(|c| c.children()).filter(|n| n.is_element()) {
            if let Some(m) = n.first_element_child().and_then(|c| c.tt("lastClr").or(c.tt("val")).and_then(mau_hex)) {
                cd.mau.insert(n.tag_name().name().to_string(), m);
            }
        }
        let phong = |ten: &str| e.tim(&format!("fontScheme/{ten}/latin")).and_then(|n| n.tt("typeface")).filter(|s| !s.is_empty()).map(str::to_string);
        cd.phong_de = phong("majorFont");
        cd.phong_than = phong("minorFont");
        cd
    }

    /// Theme colour by any of its names (text1 / tx1 / dark1 / dk1…).
    /// Màu chủ đề theo mọi tên gọi của nó (text1 / tx1 / dark1 / dk1…).
    pub fn lay(&self, ten: &str) -> Option<u32> {
        let t = match ten {
            "tx1" | "text1" | "dark1" => "dk1",
            "bg1" | "background1" | "light1" => "lt1",
            "tx2" | "text2" | "dark2" => "dk2",
            "bg2" | "background2" | "light2" => "lt2",
            "hyperlink" => "hlink",
            t => t,
        };
        self.mau.get(t).copied()
    }
}

/// Blends `m` towards `dich` by `ty` (0 = `m`). / Pha `m` về phía `dich` theo tỉ lệ `ty` (0 = giữ `m`).
pub fn pha(m: u32, dich: u32, ty: f32) -> u32 {
    let mut ra = 0;
    for d in [0, 8, 16] {
        let (a, b) = (((m >> d) & 255) as f32, ((dich >> d) & 255) as f32);
        ra |= ((a + (b - a) * ty.clamp(0.0, 1.0)).round() as u32) << d;
    }
    ra
}

/// Luminance change in HSL: `l × nhan + cong`. / Đổi độ sáng trong HSL: `l × nhan + cong`.
pub fn doi_sang(m: u32, nhan: f32, cong: f32) -> u32 {
    let c = [((m >> 16) & 255) as f32 / 255.0, ((m >> 8) & 255) as f32 / 255.0, (m & 255) as f32 / 255.0];
    let (lon, nho) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let l = (lon + nho) / 2.0;
    let l2 = (l * nhan + cong).clamp(0.0, 1.0);
    let d = lon - nho;
    if d < 1.0e-4 {
        let v = (l2 * 255.0).round() as u32;
        return v << 16 | v << 8 | v;
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(1.0e-4);
    let d2 = s * (1.0 - (2.0 * l2 - 1.0).abs());
    let kenh = |v: f32| (((v - nho) / d * d2 + l2 - d2 / 2.0).clamp(0.0, 1.0) * 255.0).round() as u32;
    kenh(c[0]) << 16 | kenh(c[1]) << 8 | kenh(c[2])
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn duong_va_mau() {
        assert_eq!(noi_duong("ppt/slides", "../media/a.png"), "ppt/media/a.png");
        assert_eq!(noi_duong("word", "/word/media/a.png"), "word/media/a.png");
        assert_eq!(mau_hex("FF112233"), Some(0x112233));
        assert_eq!(mau_hex("auto"), None);
        assert_eq!(pha(0, 0xFFFFFF, 0.5), 0x808080);
        assert_eq!(doi_sang(0x808080, 1.0, 1.0), 0xFFFFFF);
        assert_eq!(doi_sang(0xFF0000, 0.5, 0.0), 0x800000);
    }
}
