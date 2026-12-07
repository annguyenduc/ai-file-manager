//! Excel workbooks (.xlsx, .xlsm): one page per visible sheet, showing the top-left part as Excel
//! does (column letters, row numbers, widths, fonts, fills, borders, merged cells, number formats).
//! Formulas show the value saved in the file; charts are not drawn.
//! Sổ tính Excel (.xlsx, .xlsm): mỗi trang tính đang hiện là một trang, hiện phần góc trên bên trái
//! như Excel (chữ cột, số hàng, bề rộng, phông, nền, viền, ô gộp, định dạng số). Công thức hiện
//! giá trị đã lưu trong tệp; không vẽ biểu đồ.
use super::goi::{doc, mau_hex, pha, ChuDe, Goi, Nut, NutXml};
use super::ve::{BoVe, Canh, GianDong, Hinh, KieuChu, Trang};
use std::collections::HashMap;
use std::rc::Rc;

const TOI_DA_HANG: usize = 80;
const TOI_DA_COT: usize = 40;
const RONG_TOI_DA: f32 = 900.0;
const CAO_TOI_DA: f32 = 1200.0;
/// Width of the row numbers, height of the column letters. / Bề rộng cột số hàng, chiều cao hàng chữ cột.
const LE_TRAI: f32 = 28.0;
const LE_TREN: f32 = 15.0;
const KE_O: u32 = 0xD9D9D9;

#[derive(Clone, Default)]
struct Vien {
    /// left, right, top, bottom. / trái, phải, trên, dưới.
    canh: [Option<(u32, f32)>; 4],
}

#[derive(Clone)]
struct KieuO {
    chu: KieuChu,
    nen: Option<u32>,
    vien: Vien,
    so: String,
    ngang: Option<Canh>,
    doc: u8,
    xuong: bool,
}

struct O {
    chu: String,
    la_so: bool,
    kieu: usize,
}

fn mau_o(n: Option<Nut>, cd: &ChuDe) -> Option<u32> {
    let n = n?;
    let goc = if let Some(m) = n.tt("rgb").and_then(mau_hex) {
        m
    } else if let Some(t) = n.so("theme") {
        let ten = ["lt1", "dk1", "lt2", "dk2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6", "hlink", "folHlink"];
        cd.lay(ten.get(t as usize)?)?
    } else {
        const BANG: [u32; 8] = [0, 0xFFFFFF, 0xFF0000, 0x00FF00, 0x0000FF, 0xFFFF00, 0xFF00FF, 0x00FFFF];
        match n.so("indexed")? as usize {
            i @ 0..=15 => BANG[i % 8],
            22 => 0xC0C0C0,
            23 => 0x808080,
            _ => return None,
        }
    };
    Some(match n.so("tint") {
        Some(t) if t > 0.0 => pha(goc, 0xFFFFFF, t),
        Some(t) if t < 0.0 => pha(goc, 0, -t),
        _ => goc,
    })
}

fn kieu_mac_dinh() -> KieuO {
    KieuO { chu: KieuChu::default(), nen: None, vien: Vien::default(), so: "General".into(), ngang: None, doc: 2, xuong: false }
}

fn nap_kieu(goi: &Goi, tep: &str, cd: &ChuDe) -> Vec<KieuO> {
    let Some(chu) = goi.chu(tep) else { return vec![kieu_mac_dinh()] };
    let Ok(d) = doc(&chu) else { return vec![kieu_mac_dinh()] };
    let g = d.root_element();
    let muc = |nhom: &'static str, ten: &'static str| -> Vec<Nut> { g.con(nhom).iter().flat_map(|n| n.cac(ten)).collect() };
    let so: HashMap<u32, String> = muc("numFmts", "numFmt").iter().filter_map(|n| Some((n.so("numFmtId")? as u32, n.tt("formatCode")?.to_string()))).collect();
    let phong: Vec<KieuChu> = muc("fonts", "font")
        .iter()
        .map(|f| KieuChu {
            phong: f.con("name").and_then(|n| n.tt("val")).unwrap_or("Calibri").to_string(),
            co: f.con("sz").and_then(|n| n.so("val")).unwrap_or(11.0),
            dam: f.bat("b") == Some(true),
            nghieng: f.bat("i") == Some(true),
            gach: f.bat("u") == Some(true),
            gach_ngang: f.bat("strike") == Some(true),
            mau: mau_o(f.con("color"), cd).unwrap_or(0),
            nen: None,
        })
        .collect();
    let nen: Vec<Option<u32>> = muc("fills", "fill")
        .iter()
        .map(|f| match f.con("patternFill") {
            Some(p) if !matches!(p.tt("patternType"), None | Some("none")) => mau_o(p.con("fgColor"), cd).or(if p.tt("patternType") == Some("gray125") { Some(0xF2F2F2) } else { None }),
            Some(_) => None,
            None => f.con("gradientFill").and_then(|g| g.trong("color")).and_then(|c| mau_o(Some(c), cd)),
        })
        .collect();
    let vien: Vec<Vien> = muc("borders", "border")
        .iter()
        .map(|b| Vien {
            canh: ["left", "right", "top", "bottom"].map(|t| {
                let n = b.con(t).or(match t {
                    "left" => b.con("start"),
                    "right" => b.con("end"),
                    _ => None,
                })?;
                let day = match n.tt("style")? {
                    "none" => return None,
                    "medium" | "mediumDashed" | "double" => 1.5,
                    "thick" => 2.25,
                    "hair" => 0.4,
                    _ => 0.75,
                };
                Some((mau_o(n.con("color"), cd).unwrap_or(0), day))
            }),
        })
        .collect();
    let ds: Vec<KieuO> = muc("cellXfs", "xf")
        .iter()
        .map(|x| {
            let i = |t: &str| x.so(t).unwrap_or(0.0) as usize;
            let a = x.con("alignment");
            let ma = i("numFmtId") as u32;
            KieuO {
                chu: phong.get(i("fontId")).cloned().unwrap_or_default(),
                nen: nen.get(i("fillId")).copied().flatten(),
                vien: vien.get(i("borderId")).cloned().unwrap_or_default(),
                so: so.get(&ma).cloned().unwrap_or_else(|| dang_san(ma).to_string()),
                ngang: a.and_then(|a| a.tt("horizontal")).and_then(|h| match h {
                    "center" | "centerContinuous" => Some(Canh::Giua),
                    "right" => Some(Canh::Phai),
                    "left" | "justify" | "fill" => Some(Canh::Trai),
                    _ => None,
                }),
                doc: match a.and_then(|a| a.tt("vertical")) {
                    Some("top") => 0,
                    Some("center" | "justify" | "distributed") => 1,
                    _ => 2,
                },
                xuong: a.is_some_and(|a| matches!(a.tt("wrapText"), Some("1" | "true"))),
            }
        })
        .collect();
    if ds.is_empty() {
        vec![kieu_mac_dinh()]
    } else {
        ds
    }
}

/// Built-in number formats. / Định dạng số có sẵn.
fn dang_san(ma: u32) -> &'static str {
    match ma {
        1 => "0",
        2 => "0.00",
        3 | 37 | 38 | 41 | 42 => "#,##0",
        4 | 39 | 40 | 43 | 44 => "#,##0.00",
        9 => "0%",
        10 => "0.00%",
        11 | 48 => "0.00E+00",
        14 => "dd/mm/yyyy",
        15 => "d-mmm-yy",
        16 => "d-mmm",
        17 => "mmm-yy",
        18 | 19 => "h:mm AM/PM",
        20 => "h:mm",
        21 => "h:mm:ss",
        22 => "dd/mm/yyyy h:mm",
        45..=47 => "mm:ss",
        49 => "@",
        _ => "General",
    }
}

/// Number → text with an Excel format code (common codes; others fall back to the plain number).
/// Số → chữ theo mã định dạng của Excel (các mã thường gặp; mã lạ thì hiện số trần).
pub fn dinh_dang(v: f64, ma: &str) -> String {
    let phan: Vec<&str> = tach_phan(ma);
    let (ma, v, tu_dau) = match (v < 0.0, v == 0.0, phan.len()) {
        (true, _, 2..) => (phan[1], -v, false),
        (_, true, 3..) => (phan[2], v, false),
        _ => (phan[0], v, v < 0.0),
    };
    if ma.trim().eq_ignore_ascii_case("general") || ma == "@" || ma.is_empty() {
        return chung(v);
    }
    // Drop [Red], [$-409]… but keep the currency of [$₫-42A]. / Bỏ [Red], [$-409]… nhưng giữ ký hiệu tiền của [$₫-42A].
    let mut sach: Vec<(char, bool)> = Vec::new();
    let mut it = ma.chars();
    while let Some(c) = it.next() {
        match c {
            '[' => {
                let trong: String = it.by_ref().take_while(|c| *c != ']').collect();
                if let Some(t) = trong.strip_prefix('$') {
                    sach.extend(t.split('-').next().unwrap_or("").chars().map(|c| (c, true)));
                } else if ["h", "hh", "m", "mm", "s", "ss"].contains(&trong.to_lowercase().as_str()) {
                    sach.extend(trong.chars().map(|c| (c, false)));
                }
            }
            '"' => sach.extend(it.by_ref().take_while(|c| *c != '"').map(|c| (c, true))),
            '\\' => sach.extend(it.next().map(|c| (c, true))),
            '_' => {
                it.next();
                sach.push((' ', true));
            }
            '*' => {
                it.next();
            }
            c => sach.push((c, false)),
        }
    }
    let ma_so = |c: char| sach.iter().any(|(k, chu)| !chu && k.eq_ignore_ascii_case(&c));
    if !ma_so('0') && !ma_so('#') && ['y', 'd', 'h', 's', 'm'].into_iter().any(ma_so) {
        return ngay(v, &sach);
    }
    let dau = sach.iter().position(|(c, chu)| !chu && matches!(c, '0' | '#' | '?'));
    let cuoi = sach.iter().rposition(|(c, chu)| !chu && matches!(c, '0' | '#' | '?'));
    let (Some(dau), Some(cuoi)) = (dau, cuoi) else { return sach.iter().map(|s| s.0).collect() };
    let khung: String = sach[dau..=cuoi].iter().map(|s| s.0).collect();
    if khung.contains('/') || ma_so('e') {
        return chung(if tu_dau { -v.abs() } else { v });
    }
    let mut v = v.abs();
    if ma_so('%') {
        v *= 100.0;
    }
    // Commas after the last digit divide by a thousand each. / Dấu phẩy sau chữ số cuối chia cho một nghìn.
    for (c, chu) in &sach[cuoi + 1..] {
        if *c != ',' || *chu {
            break;
        }
        v /= 1000.0;
    }
    let (nguyen, le) = khung.split_once('.').unwrap_or((&khung, ""));
    let it_nhat = le.chars().filter(|c| *c == '0').count();
    let toi_da = le.chars().filter(|c| matches!(c, '0' | '#' | '?')).count();
    let mut s = format!("{v:.toi_da$}");
    if toi_da > it_nhat {
        let cat = s.len() - (toi_da - it_nhat);
        while s.len() > cat && s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    let (mut a, b) = s.split_once('.').map(|(a, b)| (a.to_string(), format!(".{b}"))).unwrap_or((s.clone(), String::new()));
    let so_0 = nguyen.chars().filter(|c| *c == '0').count();
    if so_0 == 0 && a == "0" {
        a.clear();
    }
    while a.len() < so_0 {
        a.insert(0, '0');
    }
    if nguyen.contains(',') {
        let mut i = a.len();
        while i > 3 {
            i -= 3;
            a.insert(i, ',');
        }
    }
    let truoc: String = sach[..dau].iter().map(|s| s.0).collect();
    let sau: String = sach[cuoi + 1..].iter().filter(|(c, chu)| *chu || *c != ',').map(|s| s.0).collect();
    let khac_0 = a.chars().chain(b.chars()).any(|c| c.is_ascii_digit() && c != '0');
    format!("{}{truoc}{a}{b}{sau}", if tu_dau && khac_0 { "-" } else { "" }).trim().to_string()
}

/// Sections of a format code (`;` outside quotes). / Các phần của mã định dạng (`;` ngoài dấu nháy).
fn tach_phan(ma: &str) -> Vec<&str> {
    let mut ra = Vec::new();
    let (mut dau, mut nhay) = (0, false);
    for (i, c) in ma.char_indices() {
        match c {
            '"' => nhay = !nhay,
            ';' if !nhay => {
                ra.push(&ma[dau..i]);
                dau = i + 1;
            }
            _ => {}
        }
    }
    ra.push(&ma[dau..]);
    ra
}

fn chung(v: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    if v.abs() >= 1.0e11 || v.abs() < 1.0e-9 {
        return format!("{v:.5E}");
    }
    let so_le = (10 - v.abs().log10().floor().max(0.0) as i32).clamp(0, 9) as usize;
    let s = format!("{v:.so_le$}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    }
}

fn ngay(v: f64, ma: &[(char, bool)]) -> String {
    if !(0.0..3.0e6).contains(&v) {
        return chung(v);
    }
    let giay = ((v.fract() * 86400.0).round() as i64).min(86399);
    // Days since 1970 → calendar (Howard Hinnant's algorithm). / Số ngày từ 1970 → lịch (thuật toán Howard Hinnant).
    let z = v.trunc() as i64 - 25569 + 719_468 + i64::from(v < 60.0);
    let ky = z.div_euclid(146_097);
    let n = z.rem_euclid(146_097);
    let nk = (n - n / 1460 + n / 36524 - n / 146_096) / 365;
    let nn = n - (365 * nk + nk / 4 - nk / 100);
    let mp = (5 * nn + 2) / 153;
    let d = nn - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = nk + ky * 400 + i64::from(m <= 2);
    let (gio, phut, gi) = (giay / 3600, giay / 60 % 60, giay % 60);
    let chu: String = ma.iter().map(|(c, chu)| if *chu { '\u{1}' } else { c.to_ascii_lowercase() }).collect();
    let nua = chu.contains("am/pm");
    let gio_hien = if nua { (gio + 11) % 12 + 1 } else { gio };
    const THANG: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut ra = String::new();
    let cs: Vec<char> = chu.chars().collect();
    let mut i = 0;
    let mut sau_gio = false;
    while i < cs.len() {
        let c = cs[i];
        if cs[i..].iter().take(5).collect::<String>() == "am/pm" {
            ra.push_str(if gio < 12 { "AM" } else { "PM" });
            i += 5;
            continue;
        }
        let mut dai = 1;
        while i + dai < cs.len() && cs[i + dai] == c {
            dai += 1;
        }
        let so = |v: i64| if dai >= 2 { format!("{v:02}") } else { v.to_string() };
        match c {
            'y' => ra.push_str(&if dai <= 2 { format!("{:02}", y % 100) } else { format!("{y:04}") }),
            'd' if dai <= 2 => ra.push_str(&so(d)),
            'd' => ra.push_str(["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][(z - 719_468).rem_euclid(7) as usize]),
            'h' => {
                ra.push_str(&so(gio_hien));
                sau_gio = true;
            }
            's' => ra.push_str(&so(gi)),
            // m means minutes next to hours or seconds. / m là phút khi đứng cạnh giờ hay giây.
            'm' if sau_gio || cs[i + dai..].iter().find(|c| c.is_ascii_alphabetic()) == Some(&'s') => {
                ra.push_str(&so(phut));
                sau_gio = false;
            }
            'm' if dai <= 2 => ra.push_str(&so(m)),
            'm' => ra.push_str(THANG[(m - 1) as usize]),
            _ => ra.extend(ma[i..i + dai].iter().map(|s| s.0)),
        }
        i += dai;
    }
    ra
}

/// "BC12" → (column 54, row 11), 0-based. / "BC12" → (cột 54, hàng 11), đếm từ 0.
fn toa_do(s: &str) -> Option<(usize, usize)> {
    let s = s.trim_start_matches('$');
    let n = s.find(|c: char| c.is_ascii_digit())?;
    if n == 0 || n > 3 {
        return None;
    }
    let c = s[..n].bytes().fold(0usize, |a, b| a * 26 + (b.to_ascii_uppercase().saturating_sub(b'A') as usize + 1));
    Some((c.checked_sub(1)?, s[n..].parse::<usize>().ok()?.checked_sub(1)?))
}

fn ten_cot(mut c: usize) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (c % 26) as u8) as char);
        if c < 26 {
            return s;
        }
        c = c / 26 - 1;
    }
}

/// Shared strings, read one by one on demand (the table can be very large).
/// Chuỗi dùng chung, đọc từng chuỗi khi cần (bảng này có thể rất lớn).
struct ChuoiChung {
    chu: String,
    cho: Vec<(usize, usize)>,
}

impl ChuoiChung {
    fn nap(goi: &Goi, tep: &str) -> ChuoiChung {
        let chu = goi.chu(tep).unwrap_or_default();
        let mut cho = Vec::new();
        let mut i = 0;
        while let Some(k) = chu[i..].find("<si") {
            let dau = i + k;
            let sau = chu.as_bytes().get(dau + 3).copied().unwrap_or(0);
            if !matches!(sau, b'>' | b' ' | b'/') {
                i = dau + 3;
                continue;
            }
            let het = if sau == b'/' { dau + 5 } else { chu[dau..].find("</si>").map_or(chu.len(), |h| dau + h + 5) };
            cho.push((dau, het.min(chu.len())));
            i = het.min(chu.len());
        }
        ChuoiChung { chu, cho }
    }
    fn lay(&self, i: usize) -> String {
        let Some(&(a, b)) = self.cho.get(i) else { return String::new() };
        doc(&self.chu[a..b]).map(|d| chu_trong(d.root_element())).unwrap_or_default()
    }
}

/// Text of a string item, without phonetic guides. / Chữ của một chuỗi, không lấy phần phiên âm.
fn chu_trong(n: Nut) -> String {
    n.descendants().filter(|t| t.la("t") && !t.ancestors().any(|a| a.la("rPh"))).filter_map(|t| t.text()).collect()
}

/// Keeps only the first rows of a large sheet, so it opens quickly.
/// Chỉ giữ các hàng đầu của trang tính lớn, để mở nhanh.
fn cat_hang(chu: &str) -> std::borrow::Cow<'_, str> {
    let Some(het) = chu.find("</sheetData>") else { return chu.into() };
    let mut i = 0;
    for _ in 0..=TOI_DA_HANG {
        match chu[i..het].find("<row ") {
            Some(k) => i += k + 5,
            None => return chu.into(),
        }
    }
    format!("{}{}", &chu[..i - 5], &chu[het..]).into()
}

/// Sheets as pages, with their names. `toi`: stop after this page (0-based).
/// Các trang tính thành trang, kèm tên. `toi`: dừng sau trang này (đếm từ 0).
pub fn dung(ve: &BoVe, goi: &Goi, toi: Option<usize>) -> Result<(Vec<Trang>, Vec<String>), String> {
    let chinh = goi.phan_chinh()?;
    let chu = goi.chu(&chinh).ok_or("thiếu sổ tính")?;
    let d = doc(&chu)?;
    let qh = goi.quan_he(&chinh);
    let phan = |loai: &str| qh.values().find(|q| q.0 == loai).map(|q| q.1.clone()).unwrap_or_default();
    let cd = ChuDe::doc(goi, &phan("theme"));
    let kieu = nap_kieu(goi, &phan("styles"), &cd);
    let chuoi = ChuoiChung::nap(goi, &phan("sharedStrings"));
    let lech = if d.root_element().con("workbookPr").is_some_and(|w| matches!(w.tt("date1904"), Some("1" | "true"))) { 1462.0 } else { 0.0 };
    let (mut trang, mut ten) = (Vec::new(), Vec::new());
    for s in d.root_element().con("sheets").iter().flat_map(|s| s.cac("sheet")) {
        if matches!(s.tt("state"), Some("hidden" | "veryHidden")) {
            continue;
        }
        let Some((loai, tep)) = s.tt("id").and_then(|i| qh.get(i)) else { continue };
        if loai != "worksheet" {
            continue;
        }
        let Some(chu) = goi.chu(tep) else { continue };
        let chu = cat_hang(&chu);
        let Ok(d) = doc(&chu) else { continue };
        trang.push(mot_trang(ve, d.root_element(), &kieu, &chuoi, lech));
        ten.push(s.tt("name").unwrap_or("").to_string());
        if toi.is_some_and(|t| trang.len() > t) || trang.len() >= 60 {
            break;
        }
    }
    if trang.is_empty() {
        return Err("sổ tính không có trang tính nào đang hiện".into());
    }
    Ok((trang, ten))
}

fn mot_trang(ve: &BoVe, g: Nut, kieu: &[KieuO], chuoi: &ChuoiChung, lech: f64) -> Trang {
    let dd = g.con("sheetFormatPr");
    let cao_mac = dd.and_then(|f| f.so("defaultRowHeight")).unwrap_or(15.0).clamp(4.0, 200.0);
    let rong_mac = dd.and_then(|f| f.so("defaultColWidth")).unwrap_or(8.43);
    let rong_pt = |c: f32| (c * 7.0 + 5.0) * 0.75;
    let mut rong = vec![rong_pt(rong_mac); TOI_DA_COT];
    let mut kieu_cot = vec![0usize; TOI_DA_COT];
    for c in g.con("cols").iter().flat_map(|c| c.cac("col")) {
        let (a, b) = (c.so("min").unwrap_or(1.0) as usize, c.so("max").unwrap_or(1.0) as usize);
        for i in a.max(1)..=b.min(TOI_DA_COT) {
            let an = matches!(c.tt("hidden"), Some("1" | "true"));
            rong[i - 1] = if an { 0.0 } else { rong_pt(c.so("width").unwrap_or(rong_mac)).clamp(0.0, 600.0) };
            kieu_cot[i - 1] = c.so("style").unwrap_or(0.0) as usize;
        }
    }
    let mut cao = vec![cao_mac; TOI_DA_HANG];
    let mut co_dinh = vec![false; TOI_DA_HANG];
    let mut o: HashMap<(usize, usize), O> = HashMap::new();
    let (mut max_c, mut max_r) = (0, 0);
    let mut r_truoc = 0;
    for hang in g.con("sheetData").iter().flat_map(|s| s.cac("row")) {
        let r = hang.so("r").map_or(r_truoc, |r| (r as usize).saturating_sub(1));
        r_truoc = r + 1;
        if r >= TOI_DA_HANG {
            break;
        }
        if let Some(h) = hang.so("ht") {
            cao[r] = h.clamp(0.0, 409.0);
            co_dinh[r] = true;
        }
        if matches!(hang.tt("hidden"), Some("1" | "true")) {
            cao[r] = 0.0;
            co_dinh[r] = true;
        }
        let mut c_truoc = 0;
        for n in hang.cac("c") {
            let c = n.tt("r").and_then(toa_do).map_or(c_truoc, |t| t.0);
            c_truoc = c + 1;
            if c >= TOI_DA_COT {
                break;
            }
            let k = (n.so("s").unwrap_or(0.0) as usize).min(kieu.len() - 1);
            let v = n.con("v").and_then(|v| v.text()).unwrap_or("");
            let (chu, la_so) = match n.tt("t") {
                Some("s") => (chuoi.lay(v.trim().parse().unwrap_or(usize::MAX)), false),
                Some("inlineStr") => (n.con("is").map(chu_trong).unwrap_or_default(), false),
                Some("str" | "e" | "d") => (v.to_string(), false),
                Some("b") => (if v.trim() == "1" { "TRUE" } else { "FALSE" }.to_string(), false),
                _ => match v.trim().parse::<f64>() {
                    Ok(x) => {
                        let ngay = kieu[k].so.to_lowercase().contains(['d', 'y']);
                        (dinh_dang(if ngay { x + lech } else { x }, &kieu[k].so), true)
                    }
                    Err(_) => (String::new(), false),
                },
            };
            if !chu.is_empty() || kieu[k].nen.is_some() || kieu[k].vien.canh.iter().any(|v| v.is_some()) {
                max_c = max_c.max(c + 1);
                max_r = max_r.max(r + 1);
                o.insert((r, c), O { chu, la_so, kieu: k });
            }
        }
    }
    // Merged areas: top-left cell → (rows, columns). / Vùng gộp: ô góc trên trái → (số hàng, số cột).
    let mut gop: HashMap<(usize, usize), (usize, usize)> = HashMap::new();
    let mut bi_che: HashMap<(usize, usize), (usize, usize)> = HashMap::new();
    for m in g.con("mergeCells").iter().flat_map(|m| m.cac("mergeCell")) {
        let Some((a, b)) = m.tt("ref").and_then(|r| r.split_once(':')) else { continue };
        let (Some((c1, r1)), Some((c2, r2))) = (toa_do(a), toa_do(b)) else { continue };
        if r1 >= TOI_DA_HANG || c1 >= TOI_DA_COT || r2 < r1 || c2 < c1 {
            continue;
        }
        let (r2, c2) = (r2.min(TOI_DA_HANG - 1), c2.min(TOI_DA_COT - 1));
        gop.insert((r1, c1), (r2 - r1 + 1, c2 - c1 + 1));
        for r in r1..=r2 {
            for c in c1..=c2 {
                bi_che.insert((r, c), (r1, c1));
            }
        }
    }
    // At least a small empty sheet; at most what stays readable. / Ít nhất một trang nhỏ; nhiều nhất là phần còn đọc được.
    let lay = |ds: &[f32], it: usize, toi: f32| -> usize {
        let mut t = 0.0;
        ds.iter()
            .take(it.max(1))
            .take_while(|v| {
                t += **v;
                t <= toi
            })
            .count()
            .max(1)
    };
    let so_cot = lay(&rong, max_c.max(6), RONG_TOI_DA);

    // Wrapped text makes rows grow when the file has no saved height.
    // Chữ xuống dòng làm hàng cao thêm khi tệp không lưu chiều cao.
    let mut khoi: HashMap<(usize, usize), Rc<super::ve::KhoiChu>> = HashMap::new();
    for (&(r, c), x) in o.iter().filter(|(k, x)| k.1 < so_cot && !x.chu.is_empty()) {
        if bi_che.get(&(r, c)).is_some_and(|g| *g != (r, c)) {
            continue;
        }
        let k = &kieu[x.kieu];
        let (_, gc) = gop.get(&(r, c)).copied().unwrap_or((1, 1));
        let w: f32 = rong[c..(c + gc).min(TOI_DA_COT)].iter().sum();
        let canh = k.ngang.unwrap_or(if x.la_so { Canh::Phai } else { Canh::Trai });
        let xuong = k.xuong || x.chu.contains('\n');
        let chu: String = x.chu.chars().take(2000).collect();
        let Ok(b) = ve.xep(&[(chu, k.chu.clone())], if xuong { (w - 4.0).max(4.0) } else { 4000.0 }, if xuong { canh } else { Canh::Trai }, GianDong::Don, xuong) else { continue };
        if !co_dinh[r] && !gop.contains_key(&(r, c)) {
            cao[r] = cao[r].max(b.cao.min(409.0));
        }
        khoi.insert((r, c), Rc::new(b));
    }
    let so_hang = lay(&cao, max_r.max(12), CAO_TOI_DA);
    let x_cot: Vec<f32> = (0..=so_cot).map(|c| LE_TRAI + rong[..c].iter().sum::<f32>()).collect();
    let y_hang: Vec<f32> = (0..=so_hang).map(|r| LE_TREN + cao[..r].iter().sum::<f32>()).collect();
    let (w, h) = (x_cot[so_cot], y_hang[so_hang]);

    let mut hinh = Vec::new();
    if !g.tim("sheetViews/sheetView").is_some_and(|v| v.tt("showGridLines") == Some("0")) {
        hinh.extend(x_cot.iter().map(|x| Hinh::Vach { x1: *x, y1: LE_TREN, x2: *x, y2: h, mau: KE_O, day: 0.5 }));
        hinh.extend(y_hang.iter().map(|y| Hinh::Vach { x1: LE_TRAI, y1: *y, x2: w, y2: *y, mau: KE_O, day: 0.5 }));
    }
    let khung_o = |r: usize, c: usize| -> (f32, f32, f32, f32) {
        let (gr, gc) = gop.get(&(r, c)).copied().unwrap_or((1, 1));
        (x_cot[c], y_hang[r], x_cot[(c + gc).min(so_cot)], y_hang[(r + gr).min(so_hang)])
    };
    let mut cac: Vec<(usize, usize)> = o.keys().copied().filter(|(r, c)| *r < so_hang && *c < so_cot).collect();
    cac.extend(gop.keys().copied().filter(|k| k.0 < so_hang && k.1 < so_cot && !o.contains_key(k)));
    cac.sort_unstable();
    for &(r, c) in &cac {
        if bi_che.get(&(r, c)).is_some_and(|g| *g != (r, c)) {
            continue;
        }
        let nen = o.get(&(r, c)).and_then(|x| kieu[x.kieu].nen).or_else(|| kieu.get(kieu_cot[c]).filter(|_| !o.contains_key(&(r, c))).and_then(|k| k.nen));
        if nen.is_some() || gop.contains_key(&(r, c)) {
            let (x1, y1, x2, y2) = khung_o(r, c);
            hinh.push(Hinh::Hop { x: x1 + 0.25, y: y1 + 0.25, w: x2 - x1 - 0.25, h: y2 - y1 - 0.25, mau: nen.unwrap_or(0xFFFFFF), bo: 0.0 });
        }
    }
    for &(r, c) in &cac {
        let Some(x) = o.get(&(r, c)) else { continue };
        let k = &kieu[x.kieu];
        let (x1, y1) = (x_cot[c], y_hang[r]);
        let (x2, y2) = (x_cot[c + 1], y_hang[r + 1]);
        for (v, a, b, e, f) in [(k.vien.canh[0], x1, y1, x1, y2), (k.vien.canh[1], x2, y1, x2, y2), (k.vien.canh[2], x1, y1, x2, y1), (k.vien.canh[3], x1, y2, x2, y2)] {
            if let Some((mau, day)) = v {
                hinh.push(Hinh::Vach { x1: a, y1: b, x2: e, y2: f, mau, day });
            }
        }
        let Some(b) = khoi.get(&(r, c)) else { continue };
        let (x1, y1, mut x2, y2) = khung_o(r, c);
        let mut trai = x1;
        let xuong = k.xuong || x.chu.contains('\n');
        let canh = k.ngang.unwrap_or(if x.la_so { Canh::Phai } else { Canh::Trai });
        let rc = BoVe::rong_chu(b);
        let trong = |c: usize| !o.get(&(r, c)).is_some_and(|x| !x.chu.is_empty()) && !bi_che.contains_key(&(r, c));
        // Long text runs over empty neighbours, as in Excel. / Chữ dài lấn sang ô trống bên cạnh, như Excel.
        if !xuong && !x.la_so && !gop.contains_key(&(r, c)) {
            let can = rc + 4.0;
            let mut j = c + 1;
            while canh != Canh::Phai && j < so_cot && x2 - x1 < can && trong(j) {
                j += 1;
                x2 = x_cot[j];
            }
            let mut j = c;
            while canh != Canh::Trai && j > 0 && x_cot[c + 1] - trai < can && trong(j - 1) {
                j -= 1;
                trai = x_cot[j];
            }
        }
        let tx = if xuong {
            x1 + 2.0
        } else {
            match canh {
                Canh::Phai => x_cot[c + 1].max(khung_o(r, c).2) - rc - 2.0,
                Canh::Giua => (x1 + khung_o(r, c).2 - rc) / 2.0,
                _ => x1 + 2.0,
            }
        };
        let du = y2 - y1 - b.cao;
        let ty = y1 + match k.doc {
            0 => 0.0,
            1 => (du / 2.0).max(0.0),
            _ => du.max(0.0),
        };
        hinh.push(Hinh::Cat { x: trai, y: y1, w: x2 - trai, h: y2 - y1 });
        hinh.push(Hinh::Chu { x: tx, y: ty, khoi: b.clone() });
        hinh.push(Hinh::HetCat);
    }
    // Column letters and row numbers. / Chữ cột và số hàng.
    hinh.push(Hinh::Hop { x: 0.0, y: 0.0, w, h: LE_TREN, mau: 0xF3F3F3, bo: 0.0 });
    hinh.push(Hinh::Hop { x: 0.0, y: 0.0, w: LE_TRAI, h, mau: 0xF3F3F3, bo: 0.0 });
    let nho = KieuChu { phong: "Segoe UI".into(), co: 8.0, mau: 0x606060, ..Default::default() };
    let mut nhan = |chu: String, x: f32, y: f32, w: f32, h: f32| {
        if w < 6.0 || h < 6.0 {
            return;
        }
        if let Ok(b) = ve.xep(&[(chu, nho.clone())], w, Canh::Giua, GianDong::Don, false) {
            hinh.push(Hinh::Chu { x, y: y + (h - b.cao) / 2.0, khoi: Rc::new(b) });
        }
    };
    for c in 0..so_cot {
        nhan(ten_cot(c), x_cot[c], 0.0, rong[c], LE_TREN);
    }
    for r in 0..so_hang {
        nhan((r + 1).to_string(), 0.0, y_hang[r], LE_TRAI, cao[r]);
    }
    hinh.extend(x_cot.iter().map(|x| Hinh::Vach { x1: *x, y1: 0.0, x2: *x, y2: LE_TREN, mau: 0xC8C8C8, day: 0.5 }));
    hinh.extend(y_hang.iter().map(|y| Hinh::Vach { x1: 0.0, y1: *y, x2: LE_TRAI, y2: *y, mau: 0xC8C8C8, day: 0.5 }));
    Trang { rong: w, cao: h, nen: 0xFFFFFF, hinh }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn so_va_ngay() {
        for (v, ma, ra) in [
            (1234567.0, "#,##0", "1,234,567"),
            (1234.5, "#,##0.00", "1,234.50"),
            (-1234.5, "#,##0.0", "-1,234.5"),
            (-5.0, "#,##0;(#,##0)", "(5)"),
            (0.256, "0.0%", "25.6%"),
            (1500000.0, "#,##0\\ \"₫\"", "1,500,000 ₫"),
            (2500.0, "[$$-409]#,##0.00", "$2,500.00"),
            (7.0, "000", "007"),
            (1.5, "0.##", "1.5"),
            (2.0, "0.##", "2"),
            (0.1 + 0.2, "General", "0.3"),
            (46363.0, "dd/mm/yyyy", "07/12/2026"),
            (46363.5, "yyyy-mm-dd hh:mm", "2026-12-07 12:00"),
            (46363.75, "h:mm AM/PM", "6:00 PM"),
            (46363.0, "d-mmm-yy", "7-Dec-26"),
        ] {
            assert_eq!(dinh_dang(v, ma), ra, "{v} {ma}");
        }
    }

    #[test]
    fn dia_chi_o() {
        assert_eq!(toa_do("A1"), Some((0, 0)));
        assert_eq!(toa_do("BC12"), Some((54, 11)));
        assert_eq!((ten_cot(0), ten_cot(25), ten_cot(26), ten_cot(54)), ("A".into(), "Z".into(), "AA".into(), "BC".into()));
    }

    #[test]
    fn cat_trang_tinh_lon() {
        let hang: String = (1..=500).map(|i| format!("<row r=\"{i}\"/>")).collect();
        let x = format!("<worksheet><sheetData>{hang}</sheetData><mergeCells/></worksheet>");
        let c = cat_hang(&x);
        assert_eq!(c.matches("<row ").count(), TOI_DA_HANG);
        assert!(doc(&c).is_ok() && c.contains("<mergeCells/>"));
    }
}
