//! "Quick look" (Space on the selected item, ui/xem_nhanh.slint): a large sheet showing the whole
//! item. Documents and pictures reuse the Preview pane's drawing (src/hinh_xem.rs,
//! src/noi_dung_xem.rs) at the size of the sheet. Text files are read here in full; .txt, .md, .csv
//! and .tsv can be edited and saved.
//!
//! Saving is careful: the file must not have changed on disk since it was loaded; the old file is
//! copied first to the data folder (`ban_sao_sua\YYYY-MM-DD\HHMMSS_name`); the new text is written
//! to a temporary file next to it, flushed, then swapped in with ReplaceFileW (which keeps the
//! file's attributes, permissions and creation date). The encoding (UTF-8 with or without BOM,
//! UTF-16) and the line endings (CRLF / LF) of the file are kept.
//! "Xem nhanh" (phím cách trên mục đang chọn, ui/xem_nhanh.slint): một tấm lớn hiện trọn mục. Tài
//! liệu và hình dùng lại cách vẽ của khung Xem trước (src/hinh_xem.rs, src/noi_dung_xem.rs) theo cỡ
//! của tấm. Tệp chữ đọc trọn ở đây; .txt, .md, .csv và .tsv sửa và lưu được.
//!
//! Lưu cẩn thận: tệp không được đổi trên đĩa từ lúc nạp; tệp cũ được chép trước vào thư mục dữ liệu
//! (`ban_sao_sua\YYYY-MM-DD\HHMMSS_tên`); chữ mới ghi ra tệp tạm cạnh tệp, đẩy xuống đĩa, rồi tráo
//! vào bằng ReplaceFileW (giữ thuộc tính, quyền và ngày tạo của tệp). Giữ nguyên mã hoá (UTF-8 có
//! hay không BOM, UTF-16) và kiểu xuống dòng (CRLF / LF) của tệp.

use crate::dieu_khien::BoDieuKhien;
use crate::{CuaSo, HangBangGD, KhoiMdGD, GD, XN};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

/// Text files larger than this are shown read-only (first part only).
/// Tệp chữ lớn hơn mức này chỉ xem (chỉ phần đầu).
const CO_SUA_TOI_DA: u64 = 2 * 1024 * 1024;
/// CSV table: at most this many rows and columns drawn.
/// Bảng CSV: vẽ tối đa chừng này hàng và cột.
const HANG_TOI_DA: usize = 2000;
const COT_TOI_DA: usize = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum MaHoa {
    #[default]
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
}

#[derive(Default)]
struct TrangThai {
    /// File loaded in the sheet (None: the sheet shows the Preview pane's content).
    /// Tệp đang nạp trong tấm (None: tấm hiện nội dung của khung Xem trước).
    duong: Option<PathBuf>,
    ma_hoa: MaHoa,
    crlf: bool,
    /// Modified time and size when loaded or last saved. / Ngày sửa và cỡ lúc nạp hay lưu lần cuối.
    luc: Option<SystemTime>,
    co: u64,
    /// Last path seen from the selection (also non-text items), to load only on change.
    /// Đường dẫn chọn thấy lần cuối (cả mục không phải chữ), để chỉ nạp khi đổi.
    chon_cu: Option<PathBuf>,
}

thread_local! {
    static TT: RefCell<TrangThai> = RefCell::new(TrangThai::default());
}

/// Kind of text from the extension: 1 txt, 2 Markdown, 3 CSV / TSV, 4 other text (read-only), 0 not text.
/// Loại chữ theo đuôi: 1 txt, 2 Markdown, 3 CSV / TSV, 4 chữ khác (chỉ xem), 0 không phải chữ.
fn loai_cua(duong: &Path) -> i32 {
    // On a phone: nothing to read from the disk. / Trên điện thoại: không có gì để đọc từ đĩa.
    if crate::thiet_bi::la(duong) {
        return 0;
    }
    let ten = duong.file_name().map(|t| t.to_string_lossy().to_lowercase()).unwrap_or_default();
    let duoi = ten.rsplit_once('.').map(|(_, d)| d).unwrap_or("");
    match duoi {
        "txt" => 1,
        "md" | "markdown" => 2,
        "csv" | "tsv" => 3,
        _ if crate::noi_dung_xem::la_duoi_chu(duoi) => 4,
        _ => 0,
    }
}

/// Decodes the bytes of a text file: (text with `\n` line ends, encoding, had CRLF, decoded exactly).
/// Giải mã byte của tệp chữ: (chữ xuống dòng bằng `\n`, mã hoá, có CRLF, giải mã đúng hoàn toàn).
fn giai_ma(b: &[u8]) -> (String, MaHoa, bool, bool) {
    let (chu, ma_hoa, dung) = if let Some(r) = b.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        match std::str::from_utf8(r) {
            Ok(s) => (s.to_string(), MaHoa::Utf8Bom, true),
            Err(_) => (String::from_utf8_lossy(r).into_owned(), MaHoa::Utf8Bom, false),
        }
    } else if b.len() >= 2 && (b[..2] == [0xFF, 0xFE] || b[..2] == [0xFE, 0xFF]) {
        let le = b[0] == 0xFF;
        let don_vi: Vec<u16> = b[2..].chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
        let dung = b.len() % 2 == 0;
        match String::from_utf16(&don_vi) {
            Ok(s) => (s, if le { MaHoa::Utf16Le } else { MaHoa::Utf16Be }, dung),
            Err(_) => (String::from_utf16_lossy(&don_vi), if le { MaHoa::Utf16Le } else { MaHoa::Utf16Be }, false),
        }
    } else {
        match std::str::from_utf8(b) {
            Ok(s) => (s.to_string(), MaHoa::Utf8, true),
            Err(_) => (String::from_utf8_lossy(b).into_owned(), MaHoa::Utf8, false),
        }
    };
    let crlf = chu.contains("\r\n");
    let chu = if crlf { chu.replace("\r\n", "\n") } else { chu };
    (chu, ma_hoa, crlf, dung)
}

/// Encodes text back the way the file was. / Mã hoá chữ trở lại như tệp vốn có.
fn ma_hoa_lai(chu: &str, ma_hoa: MaHoa, crlf: bool) -> Vec<u8> {
    // The text box may hand back CRLF on paste: normalise first.
    // Ô chữ có thể trả CRLF khi dán: chuẩn hoá trước.
    let chu = chu.replace("\r\n", "\n");
    let chu = if crlf { chu.replace('\n', "\r\n") } else { chu };
    match ma_hoa {
        MaHoa::Utf8 => chu.into_bytes(),
        MaHoa::Utf8Bom => {
            let mut b = vec![0xEF, 0xBB, 0xBF];
            b.extend_from_slice(chu.as_bytes());
            b
        }
        MaHoa::Utf16Le => {
            let mut b = vec![0xFF, 0xFE];
            chu.encode_utf16().for_each(|u| b.extend_from_slice(&u.to_le_bytes()));
            b
        }
        MaHoa::Utf16Be => {
            let mut b = vec![0xFE, 0xFF];
            chu.encode_utf16().for_each(|u| b.extend_from_slice(&u.to_be_bytes()));
            b
        }
    }
}

/// Splits CSV / TSV text into rows of cells (quotes as in RFC 4180). The separator is a tab for
/// .tsv, otherwise whichever of `,` `;` tab appears most in the first line outside quotes.
/// Tách chữ CSV / TSV thành các hàng ô (dấu nháy theo RFC 4180). Dấu tách là tab với .tsv, còn
/// lại là dấu nào trong `,` `;` tab xuất hiện nhiều nhất ở dòng đầu, ngoài dấu nháy.
fn tach_csv(chu: &str, tsv: bool) -> Vec<Vec<String>> {
    let tach = if tsv {
        '\t'
    } else {
        let mut dem = [0usize; 3];
        let mut trong_nhay = false;
        for c in chu.chars() {
            match c {
                '"' => trong_nhay = !trong_nhay,
                '\n' if !trong_nhay => break,
                ',' if !trong_nhay => dem[0] += 1,
                ';' if !trong_nhay => dem[1] += 1,
                '\t' if !trong_nhay => dem[2] += 1,
                _ => {}
            }
        }
        let i = (0..3).max_by_key(|&i| (dem[i], 3 - i)).unwrap_or(0);
        [',', ';', '\t'][i]
    };
    let mut hang: Vec<Vec<String>> = Vec::new();
    let mut dong: Vec<String> = Vec::new();
    let mut o = String::new();
    let mut trong_nhay = false;
    let mut cac = chu.chars().peekable();
    while let Some(c) = cac.next() {
        if trong_nhay {
            if c == '"' {
                if cac.peek() == Some(&'"') {
                    o.push('"');
                    cac.next();
                } else {
                    trong_nhay = false;
                }
            } else {
                o.push(c);
            }
        } else if c == '"' && o.is_empty() {
            trong_nhay = true;
        } else if c == tach {
            dong.push(std::mem::take(&mut o));
        } else if c == '\n' {
            dong.push(std::mem::take(&mut o));
            hang.push(std::mem::take(&mut dong));
            if hang.len() > HANG_TOI_DA {
                return hang;
            }
        } else if c != '\r' {
            o.push(c);
        }
    }
    if !o.is_empty() || !dong.is_empty() {
        dong.push(o);
        hang.push(dong);
    }
    hang
}

/// Width of a CSV column in px, from its longest cell (characters, clamped).
/// Bề rộng một cột CSV theo px, theo ô dài nhất (số ký tự, có chặn).
fn rong_cot(hang: &[Vec<String>], j: usize) -> i32 {
    let dai = hang.iter().take(200).filter_map(|h| h.get(j)).map(|o| o.chars().count()).max().unwrap_or(0);
    (dai.clamp(3, 40) as i32) * 8 + 24
}

/// Wires the callbacks of the sheet. / Nối các callback của tấm.
pub fn noi(ui: &CuaSo, bo: &Rc<BoDieuKhien>) {
    let gd = ui.global::<GD>();
    let xn = ui.global::<XN>();
    let b = bo.clone();
    gd.on_bat_xem_nhanh(move |bat| bat_tat(&b, bat));
    let b = bo.clone();
    xn.on_luu(move || {
        if let Some(ui) = b.ui() {
            luu(&ui);
        }
    });
    let b = bo.clone();
    xn.on_luu_dong(move || {
        if let Some(ui) = b.ui() {
            if luu(&ui) {
                ui.global::<XN>().set_hoi_dong(false);
                bat_tat(&b, false);
            }
        }
    });
    let b = bo.clone();
    xn.on_bo_thay_doi(move || {
        if let Some(ui) = b.ui() {
            let duong = TT.with(|t| t.borrow().duong.clone());
            ui.global::<XN>().set_doi(false);
            ui.global::<XN>().set_hoi_dong(false);
            if let Some(d) = duong {
                nap(&ui, &d);
            }
        }
    });
    let b = bo.clone();
    xn.on_doi_che_do(move |i| {
        if let Some(ui) = b.ui() {
            let xn = ui.global::<XN>();
            // Side by side is for Markdown only. / Song song chỉ dành cho Markdown.
            let i = if i == 2 && xn.get_loai() != 2 { 0 } else { i };
            xn.set_che_do(i);
            dung_dinh_dang(&ui);
        }
    });
    // Typing in Side by side: the formatted half follows a moment later.
    // Gõ ở chế độ Song song: nửa định dạng theo sau một lát.
    let b = bo.clone();
    xn.on_sua(move || {
        let b = b.clone();
        HEN_DUNG.with(|h| {
            h.start(slint::TimerMode::SingleShot, std::time::Duration::from_millis(250), move || {
                if let Some(ui) = b.ui() {
                    if ui.global::<XN>().get_che_do() == 2 {
                        dung_dinh_dang(&ui);
                    }
                }
            })
        });
    });
    let b = bo.clone();
    xn.on_dinh_dang(move |kieu, neo, con_tro| {
        let Some(ui) = b.ui() else { return };
        let xn = ui.global::<XN>();
        if xn.get_chi_doc() || xn.get_loai() != 2 {
            return;
        }
        let (chu, dau, cuoi) = crate::md_khoi::dinh_dang(&xn.get_chu(), &kieu, neo.max(0) as usize, con_tro.max(0) as usize);
        xn.set_chu(chu.into());
        xn.set_doi(true);
        xn.set_chon_dau(dau as i32);
        xn.set_chon_cuoi(cuoi as i32);
        xn.set_lan_chon(xn.get_lan_chon().wrapping_add(1));
        dung_dinh_dang(&ui);
    });
    xn.on_mo_lien_ket(|lk| {
        let lk = lk.trim();
        if !(lk.starts_with("https://") || lk.starts_with("http://") || lk.starts_with("mailto:")) || crate::che_do::la_tu_dong() {
            return;
        }
        let _ = loi::he_thong::chay_shell(lk, "", "open", None);
    });
}

thread_local! {
    static HEN_DUNG: slint::Timer = slint::Timer::default();
}

/// Markdown blocks for the formatted view (src/md_khoi.rs), tables with their column widths.
/// Các khối Markdown cho chế độ định dạng (src/md_khoi.rs), bảng kèm bề rộng cột.
fn khoi_md(chu: &str) -> Vec<KhoiMdGD> {
    crate::md_khoi::tach(chu)
        .into_iter()
        .map(|k| {
            let so_cot = k.bang.iter().map(Vec::len).max().unwrap_or(0).min(COT_TOI_DA);
            let rong: Vec<i32> = (0..so_cot).map(|j| rong_cot(&k.bang, j)).collect();
            let bang: Vec<HangBangGD> = k
                .bang
                .into_iter()
                .take(HANG_TOI_DA)
                .map(|h| {
                    let mut o: Vec<SharedString> = h.into_iter().take(so_cot).map(SharedString::from).collect();
                    o.resize(so_cot, SharedString::new());
                    HangBangGD { o: ModelRc::new(VecModel::from(o)) }
                })
                .collect();
            let chu = if k.chu.is_empty() {
                slint::StyledText::default()
            } else {
                slint::StyledText::from_markdown(&k.chu).unwrap_or_else(|_| slint::StyledText::from_plain_text(&k.chu))
            };
            KhoiMdGD {
                kieu: k.kieu,
                cap: k.cap,
                trich: k.trich,
                dau: k.dau.into(),
                viec: k.viec,
                chu,
                tho: k.tho.into(),
                ngon_ngu: k.ngon_ngu.into(),
                bang: ModelRc::new(VecModel::from(bang)),
                rong_cot: ModelRc::new(VecModel::from(rong)),
            }
        })
        .collect()
}

/// Opens or closes the sheet. Closing with unsaved changes asks first.
/// Mở hay đóng tấm. Đóng khi còn thay đổi chưa lưu thì hỏi trước.
fn bat_tat(bo: &Rc<BoDieuKhien>, bat: bool) {
    let Some(ui) = bo.ui() else { return };
    let gd = ui.global::<GD>();
    let xn = ui.global::<XN>();
    if bat {
        xn.set_hoi_dong(false);
        if gd.get_xem_nhanh() {
            return;
        }
        gd.set_xem_nhanh(true);
    } else {
        if !gd.get_xem_nhanh() {
            return;
        }
        if xn.get_doi() && !xn.get_chi_doc() && (1..=3).contains(&xn.get_loai()) {
            xn.set_hoi_dong(true);
            return;
        }
        gd.set_xem_nhanh(false);
        xn.set_hoi_dong(false);
        bo_nap(&ui);
        TT.with(|t| t.borrow_mut().chon_cu = None);
    }
    // Picture / document at the size of the sheet or of the pane again, text loaded.
    // Hình / tài liệu theo cỡ tấm hay lại theo cỡ khung, nạp chữ.
    bo.dong_bo();
}

/// Called by each refresh while the sheet is open, with the single selected file (None: zero or
/// several items, or a folder). Loads the text when the selection or the file on disk changed.
/// Gọi ở mỗi lần làm mới khi tấm đang mở, với tệp duy nhất đang chọn (None: không có hay nhiều mục,
/// hoặc thư mục). Nạp chữ khi lựa chọn hay tệp trên đĩa đổi.
pub fn theo_chon(ui: &CuaSo, duong: Option<&Path>) {
    let xn = ui.global::<XN>();
    let (dang, chon_cu) = TT.with(|t| {
        let t = t.borrow();
        (t.duong.clone(), t.chon_cu.clone())
    });
    // Unsaved changes stay on screen whatever happens to the selection.
    // Thay đổi chưa lưu ở lại trên màn hình dù lựa chọn ra sao.
    if xn.get_doi() && dang.is_some() {
        if dang.as_deref() != duong {
            bao(ui, &loi::ngon_ngu::tr("Save or discard the changes first: still showing the file you edited.", "Lưu hoặc bỏ thay đổi trước: vẫn đang hiện tệp bạn sửa."), 1);
        }
        return;
    }
    let doi_chon = chon_cu.as_deref() != duong;
    TT.with(|t| t.borrow_mut().chon_cu = duong.map(Path::to_path_buf));
    match duong {
        Some(d) if loai_cua(d) > 0 => {
            // Same file: reload only when it changed on disk (edited elsewhere).
            // Cùng tệp: chỉ nạp lại khi tệp đổi trên đĩa (sửa ở nơi khác).
            if !doi_chon && dang.as_deref() == Some(d) {
                let (luc, co) = TT.with(|t| {
                    let t = t.borrow();
                    (t.luc, t.co)
                });
                let md = std::fs::metadata(d).ok();
                if md.as_ref().map(|m| (m.modified().ok(), m.len())) == Some((luc, co)) {
                    return;
                }
            }
            nap(ui, d);
        }
        _ => {
            if doi_chon || dang.is_some() {
                bo_nap(ui);
            }
        }
    }
}

/// Back to "no text" (the sheet shows the Preview pane's content). / Về "không có chữ".
fn bo_nap(ui: &CuaSo) {
    let xn = ui.global::<XN>();
    TT.with(|t| {
        let mut t = t.borrow_mut();
        t.duong = None;
        t.luc = None;
    });
    xn.set_loai(0);
    xn.set_chu(SharedString::new());
    xn.set_doi(false);
    xn.set_chi_doc(false);
    xn.set_thong_bao(SharedString::new());
    xn.set_khoi(ModelRc::default());
    xn.set_da_luu(false);
    xn.set_bang(ModelRc::default());
    xn.set_chu_bang(SharedString::new());
}

fn bao(ui: &CuaSo, chu: &str, kieu: i32) {
    let xn = ui.global::<XN>();
    xn.set_thong_bao(chu.into());
    xn.set_kieu_bao(kieu);
}

/// Loads a text file into the sheet. / Nạp một tệp chữ vào tấm.
fn nap(ui: &CuaSo, duong: &Path) {
    let xn = ui.global::<XN>();
    let loai = loai_cua(duong);
    let md = match std::fs::metadata(duong) {
        Ok(m) => m,
        Err(_) => {
            bo_nap(ui);
            return;
        }
    };
    // Cloud-only file: reading would download it; the sheet shows the Preview pane's note.
    // Tệp chỉ ở đám mây: đọc là tải về; tấm hiện dòng chú của khung Xem trước.
    if xem_truoc::chi_o_dam_may(&md) {
        bo_nap(ui);
        return;
    }
    let lon = md.len() > CO_SUA_TOI_DA;
    let doc = if lon {
        use std::io::Read;
        std::fs::File::open(duong).and_then(|f| {
            let mut b = Vec::new();
            f.take(CO_SUA_TOI_DA).read_to_end(&mut b).map(|_| b)
        })
    } else {
        std::fs::read(duong)
    };
    let byte = match doc {
        Ok(b) => b,
        Err(e) => {
            bo_nap(ui);
            bao(ui, &loi::trf!("Can't read this file: {e}", "Không đọc được tệp này: {e}"), 2);
            return;
        }
    };
    let (chu, ma_hoa, crlf, dung) = giai_ma(&byte);
    let chi_doc_thuoc_tinh = md.permissions().readonly();
    let ly_do = if lon {
        Some(loi::ngon_ngu::tr("Read-only: the file is over 2 MB, only its beginning is shown.", "Chỉ xem: tệp lớn hơn 2 MB, chỉ hiện phần đầu."))
    } else if !dung {
        Some(loi::ngon_ngu::tr("Read-only: the file isn't valid UTF-8 / UTF-16 text, saving could damage it.", "Chỉ xem: tệp không phải chữ UTF-8 / UTF-16 hợp lệ, lưu có thể làm hỏng tệp."))
    } else if chi_doc_thuoc_tinh && loai <= 3 {
        Some(loi::ngon_ngu::tr("Read-only: the file is marked read-only.", "Chỉ xem: tệp được đánh dấu chỉ đọc."))
    } else {
        None
    };
    let doi_tep = TT.with(|t| t.borrow().duong.as_deref() != Some(duong));
    TT.with(|t| {
        let mut t = t.borrow_mut();
        t.duong = Some(duong.to_path_buf());
        t.ma_hoa = ma_hoa;
        t.crlf = crlf;
        t.luc = md.modified().ok();
        t.co = md.len();
    });
    xn.set_loai(loai);
    xn.set_chi_doc(loai == 4 || ly_do.is_some());
    xn.set_chu(chu.into());
    xn.set_doi(false);
    xn.set_da_luu(false);
    xn.set_hoi_dong(false);
    match ly_do {
        Some(l) => bao(ui, &l, 1),
        None => bao(ui, "", 0),
    }
    // A new file opens in its natural view: laid out for Markdown and CSV, raw for the rest.
    // Tệp mới mở ở chế độ tự nhiên: dàn sẵn với Markdown và CSV, thô với phần còn lại.
    if doi_tep {
        xn.set_che_do(if loai == 2 || loai == 3 { 1 } else { 0 });
    }
    dung_dinh_dang(ui);
}

/// Builds the formatted view from the current text. / Dựng chế độ định dạng từ chữ hiện tại.
fn dung_dinh_dang(ui: &CuaSo) {
    let xn = ui.global::<XN>();
    if xn.get_che_do() == 0 {
        return;
    }
    let chu = xn.get_chu();
    match xn.get_loai() {
        2 => xn.set_khoi(ModelRc::new(VecModel::from(khoi_md(&chu)))),
        3 => {
            let tsv = TT.with(|t| t.borrow().duong.as_ref().is_some_and(|d| d.extension().is_some_and(|e| e.eq_ignore_ascii_case("tsv"))));
            let hang = tach_csv(&chu, tsv);
            let so_cot = hang.iter().map(Vec::len).max().unwrap_or(0);
            let cot = so_cot.min(COT_TOI_DA);
            let rong: Vec<i32> = (0..cot).map(|j| rong_cot(&hang, j)).collect();
            let so_hang = hang.len();
            let ra: Vec<HangBangGD> = hang
                .into_iter()
                .take(HANG_TOI_DA)
                .map(|h| {
                    let mut o: Vec<SharedString> = h.into_iter().take(cot).map(SharedString::from).collect();
                    o.resize(cot, SharedString::new());
                    HangBangGD { o: ModelRc::new(VecModel::from(o)) }
                })
                .collect();
            xn.set_rong_cot(ModelRc::new(VecModel::from(rong)));
            xn.set_bang(ModelRc::new(VecModel::from(ra)));
            let mut chu_bang = loi::trf!("{so_hang} rows × {so_cot} columns", "{so_hang} hàng × {so_cot} cột");
            if so_hang > HANG_TOI_DA || so_cot > COT_TOI_DA {
                chu_bang.push_str(&loi::trf!(" · showing the first {HANG_TOI_DA} rows, {COT_TOI_DA} columns", " · hiện {HANG_TOI_DA} hàng, {COT_TOI_DA} cột đầu"));
            }
            xn.set_chu_bang(chu_bang.into());
        }
        _ => {}
    }
}

/// Saves the edited text. Returns whether it was saved.
/// Lưu chữ đã sửa. Trả về đã lưu được không.
fn luu(ui: &CuaSo) -> bool {
    let xn = ui.global::<XN>();
    let (duong, ma_hoa, crlf, luc, co) = TT.with(|t| {
        let t = t.borrow();
        (t.duong.clone(), t.ma_hoa, t.crlf, t.luc, t.co)
    });
    let Some(duong) = duong else { return false };
    if xn.get_chi_doc() || !(1..=3).contains(&xn.get_loai()) {
        return false;
    }
    // Changed on disk since it was loaded: don't overwrite someone else's work.
    // Đổi trên đĩa từ lúc nạp: không ghi đè việc của người khác.
    let md = match std::fs::metadata(&duong) {
        Ok(m) => m,
        Err(e) => {
            bao(ui, &loi::trf!("Not saved: can't reach the file ({e}).", "Chưa lưu: không truy cập được tệp ({e})."), 2);
            return false;
        }
    };
    if md.modified().ok() != luc || md.len() != co {
        bao(
            ui,
            &loi::ngon_ngu::tr(
                "Not saved: the file changed on disk after you opened it. Copy your text, then Discard changes to see the new version.",
                "Chưa lưu: tệp đã đổi trên đĩa sau khi bạn mở. Hãy chép chữ của bạn ra, rồi Bỏ thay đổi để xem bản mới.",
            ),
            2,
        );
        return false;
    }
    let ban_sao = sao_luu(&duong);
    let byte = ma_hoa_lai(&xn.get_chu(), ma_hoa, crlf);
    if let Err(e) = ghi_an_toan(&duong, &byte) {
        bao(ui, &loi::trf!("Not saved: {e}", "Chưa lưu: {e}"), 2);
        return false;
    }
    let md = std::fs::metadata(&duong).ok();
    TT.with(|t| {
        let mut t = t.borrow_mut();
        t.luc = md.as_ref().and_then(|m| m.modified().ok());
        t.co = md.as_ref().map_or(0, |m| m.len());
    });
    xn.set_doi(false);
    xn.set_da_luu(true);
    match ban_sao {
        Some(b) => {
            let b = b.display().to_string();
            bao(ui, &loi::trf!("Saved. The previous version is kept at {b}", "Đã lưu. Bản trước được giữ ở {b}"), 0);
        }
        None => bao(ui, &loi::ngon_ngu::tr("Saved.", "Đã lưu."), 0),
    }
    dung_dinh_dang(ui);
    true
}

/// Copies the file into the data folder before overwriting it: `ban_sao_sua\YYYY-MM-DD\HHMMSS_name`.
/// Chép tệp vào thư mục dữ liệu trước khi ghi đè: `ban_sao_sua\YYYY-MM-DD\HHMMSS_tên`.
fn sao_luu(duong: &Path) -> Option<PathBuf> {
    let goc = crate::du_lieu::duong("ban_sao_sua")?;
    let giay = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).ok()?.as_secs() as i64;
    let (nam, thang, ngay, gio, phut) = loi::he_thong::gio_dia_phuong(giay)?;
    let thu_muc = goc.join(format!("{nam:04}-{thang:02}-{ngay:02}"));
    std::fs::create_dir_all(&thu_muc).ok()?;
    let ten = duong.file_name()?.to_string_lossy();
    let dich = thu_muc.join(format!("{gio:02}{phut:02}{:02}_{ten}", giay.rem_euclid(60)));
    std::fs::copy(duong, &dich).ok()?;
    Some(dich)
}

/// Writes the bytes to a temporary file in the same folder, flushes it, then swaps it in.
/// Ghi byte ra tệp tạm cùng thư mục, đẩy xuống đĩa, rồi tráo vào.
fn ghi_an_toan(duong: &Path, byte: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let thu_muc = duong.parent().ok_or_else(|| std::io::Error::other("no folder"))?;
    let ten = duong.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
    let tam = thu_muc.join(format!(".~{ten}.{}.tmp", std::process::id()));
    let ghi = (|| {
        let mut f = std::fs::File::create(&tam)?;
        f.write_all(byte)?;
        f.sync_all()
    })();
    if let Err(e) = ghi {
        let _ = std::fs::remove_file(&tam);
        return Err(e);
    }
    if thay_tep(duong, &tam) {
        return Ok(());
    }
    // ReplaceFileW refused (e.g. some network shares): a plain replacing rename.
    // ReplaceFileW từ chối (vd vài ổ mạng): đổi tên đè thông thường.
    std::fs::rename(&tam, duong).inspect_err(|_| {
        let _ = std::fs::remove_file(&tam);
    })
}

fn thay_tep(dich: &Path, tam: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{ReplaceFileW, REPLACEFILE_IGNORE_MERGE_ERRORS};
    let rong = |p: &Path| p.as_os_str().encode_wide().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (d, t) = (rong(dich), rong(tam));
    // SAFETY: both strings are NUL-terminated and live across the call; the optional arguments are null.
    // AN TOÀN: hai chuỗi kết thúc bằng NUL và sống suốt lời gọi; các đối số tuỳ chọn là null.
    unsafe { ReplaceFileW(d.as_ptr(), t.as_ptr(), std::ptr::null(), REPLACEFILE_IGNORE_MERGE_ERRORS, std::ptr::null(), std::ptr::null()) != 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn giai_ma_va_ma_hoa_lai_giu_nguyen_tep() {
        let mau: Vec<Vec<u8>> = vec![
            b"a\r\nb\r\n".to_vec(),
            "xin chào\nb".as_bytes().to_vec(),
            [&[0xEF, 0xBB, 0xBF][..], "Tiếng Việt\r\n".as_bytes()].concat(),
            {
                let mut b = vec![0xFF, 0xFE];
                "UTF-16 ố\r\nx".encode_utf16().for_each(|u| b.extend_from_slice(&u.to_le_bytes()));
                b
            },
            {
                let mut b = vec![0xFE, 0xFF];
                "be".encode_utf16().for_each(|u| b.extend_from_slice(&u.to_be_bytes()));
                b
            },
        ];
        for b in mau {
            let (chu, ma_hoa, crlf, dung) = giai_ma(&b);
            assert!(dung);
            assert!(!chu.contains('\r'));
            assert_eq!(ma_hoa_lai(&chu, ma_hoa, crlf), b);
        }
        let (_, _, _, dung) = giai_ma(&[0x61, 0xC3, 0x28]);
        assert!(!dung);
    }

    #[test]
    fn tach_csv_theo_dau_va_dau_nhay() {
        let h = tach_csv("a,b,c\n1,\"x, y\",\"he said \"\"hi\"\"\"\n2,\"dong\nhai\",3\n", false);
        assert_eq!(h, vec![vec!["a", "b", "c"], vec!["1", "x, y", "he said \"hi\""], vec!["2", "dong\nhai", "3"]]);
        let h = tach_csv("ten;tuoi\r\nAn;3", false);
        assert_eq!(h, vec![vec!["ten", "tuoi"], vec!["An", "3"]]);
        let h = tach_csv("a,b\tc", true);
        assert_eq!(h, vec![vec!["a,b", "c"]]);
    }

    #[test]
    fn loai_theo_duoi() {
        assert_eq!(loai_cua(Path::new("a.TXT")), 1);
        assert_eq!(loai_cua(Path::new("README.md")), 2);
        assert_eq!(loai_cua(Path::new("x.tsv")), 3);
        assert_eq!(loai_cua(Path::new("x.json")), 4);
        assert_eq!(loai_cua(Path::new("x.docx")), 0);
    }

    #[test]
    fn ghi_an_toan_thay_noi_dung() {
        let thu_muc = std::env::temp_dir().join(format!("qlt_xn_{}", std::process::id()));
        std::fs::create_dir_all(&thu_muc).unwrap();
        let tep = thu_muc.join("a.txt");
        std::fs::write(&tep, b"cu").unwrap();
        ghi_an_toan(&tep, b"moi").unwrap();
        assert_eq!(std::fs::read(&tep).unwrap(), b"moi");
        assert_eq!(std::fs::read_dir(&thu_muc).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&thu_muc);
    }
}
