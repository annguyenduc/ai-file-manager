//! Content search (`content:` in the search box, like File Explorer): reads the text of a file and
//! checks that it contains every folded value.
//!
//! - Office Open XML and OpenDocument (docx, xlsx, pptx, odt, ods, odp...): the text parts of the
//!   zip package (document body, headers, footers, shared strings, sheets, slides, notes), tags
//!   removed, entities decoded.
//! - PDF and old Office files (doc, xls, ppt, rtf...): through the filter Windows ships for its own
//!   search (`IFilter`, `LoadIFilter`), the same text File Explorer searches.
//! - Any other file whose start has no NUL byte is text: UTF-8 (lossy), or UTF-16 with a BOM.
//!   Known binary types (pictures, video, archives, programs...) are skipped without opening.
//! - At most `TOI_DA` bytes are read per file (the start of a huge log still matches).
//!
//! Tìm theo nội dung (`content:` ở ô tìm, như File Explorer): đọc chữ của một tệp và xem có
//! chứa đủ mọi giá trị đã gập không.
//!
//! - Office Open XML và OpenDocument (docx, xlsx, pptx, odt, ods, odp...): các phần chữ của
//!   gói zip (thân văn bản, đầu trang, chân trang, chuỗi dùng chung, trang tính, trang chiếu,
//!   ghi chú), bỏ thẻ, giải mã ký tự đặc biệt.
//! - PDF và Office cũ (doc, xls, ppt, rtf...): qua bộ lọc Windows có sẵn cho việc tìm của nó
//!   (`IFilter`, `LoadIFilter`), đúng phần chữ File Explorer tìm.
//! - Tệp khác mà phần đầu không có byte NUL là văn bản: UTF-8 (thay ký tự lỗi), hoặc UTF-16 có BOM.
//!   Loại nhị phân đã biết (ảnh, video, tệp nén, chương trình...) bỏ qua, không mở.
//! - Mỗi tệp đọc tối đa `TOI_DA` byte (phần đầu của một nhật ký rất lớn vẫn khớp được).

use loi::bo_dau::gap;
use std::io::Read;
use std::path::Path;

/// At most this many bytes of text read per file (or per package for Office files).
/// Mỗi tệp (hay mỗi gói với tệp Office) đọc tối đa chừng này byte chữ.
const TOI_DA: u64 = 16 * 1024 * 1024;
/// Bytes at the start checked for a NUL (binary file).
/// Số byte đầu xét byte NUL (tệp nhị phân).
const DAU_XET: usize = 8192;

/// Zip packages with text parts.
/// Gói zip có phần chữ.
const DUOI_GOI: [&str; 12] = ["docx", "docm", "dotx", "xlsx", "xlsm", "xltx", "pptx", "pptm", "ppsx", "odt", "ods", "odp"];

/// Types read through the Windows search filter (`IFilter`).
/// Loại đọc qua bộ lọc tìm của Windows (`IFilter`).
const DUOI_LOC: [&str; 10] = ["pdf", "doc", "dot", "xls", "xlt", "ppt", "pps", "pot", "rtf", "xps"];

/// Binary types never read (skipped quickly, even when the start happens to hold no NUL).
/// Loại nhị phân không bao giờ đọc (bỏ nhanh, kể cả khi phần đầu tình cờ không có NUL).
const DUOI_NHI_PHAN: [&str; 42] = [
    "jpg", "jpeg", "png", "gif", "bmp", "webp", "heic", "heif", "tif", "tiff", "ico", "avif", "mp4", "mov", "mkv", "avi", "wmv", "m4v", "mp3", "wav", "flac", "m4a", "aac", "ogg",
    "zip", "7z", "rar", "gz", "tar", "iso", "cab", "msi", "exe", "dll", "sys", "pdb", "obj", "lib", "dwg", "psd", "db", "sqlite",
];

/// Whether the text of `duong` contains every folded value of `tu` (unreadable files: no).
/// Chữ của `duong` có chứa đủ mọi giá trị đã gập trong `tu` không (tệp không đọc được: không).
pub fn tep_chua(duong: &Path, tu: &[String]) -> bool {
    if tu.is_empty() {
        return true;
    }
    match doc_chu(duong) {
        Some(chu) => {
            let g = gap(&chu);
            tu.iter().all(|t| g.contains(t.as_str()))
        }
        None => false,
    }
}

/// Text of a file; `None` for a binary or unreadable file.
/// Chữ của một tệp; `None` với tệp nhị phân hay không đọc được.
pub fn doc_chu(duong: &Path) -> Option<String> {
    let duoi = duong.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if DUOI_GOI.contains(&duoi.as_str()) {
        return doc_goi(duong);
    }
    if DUOI_LOC.contains(&duoi.as_str()) {
        return doc_bang_loc(duong);
    }
    if DUOI_NHI_PHAN.contains(&duoi.as_str()) {
        return None;
    }
    let mut byte = Vec::new();
    std::fs::File::open(duong).ok()?.take(TOI_DA).read_to_end(&mut byte).ok()?;
    giai_ma(&byte)
}

/// The first `toi_da` bytes of a file as text (preview): UTF-16 with a BOM, UTF-8 otherwise;
/// and whether there is more. `None` for a binary file.
/// `toi_da` byte đầu của một tệp thành chữ (xem trước): UTF-16 có BOM, còn lại là UTF-8;
/// và còn nữa không. `None` với tệp nhị phân.
pub fn doc_dau(duong: &Path, toi_da: usize) -> Option<(String, bool)> {
    let mut byte = Vec::new();
    std::fs::File::open(duong).ok()?.take(toi_da as u64 + 1).read_to_end(&mut byte).ok()?;
    let con = byte.len() > toi_da;
    byte.truncate(toi_da);
    if con && !byte.starts_with(&[0xFF, 0xFE]) && !byte.starts_with(&[0xFE, 0xFF]) {
        // Cut at a character boundary. / Cắt đúng ranh giới ký tự.
        while byte.last().is_some_and(|b| b & 0xC0 == 0x80) {
            byte.pop();
        }
        if byte.last().is_some_and(|b| *b >= 0xC0) {
            byte.pop();
        }
    }
    Some((giai_ma(&byte)?, con))
}

/// Text of a file through the filter Windows registered for its type (the one Windows Search and
/// File Explorer use): PDF (Windows.Data.Pdf), Word / Excel / PowerPoint 97–2003 (OffFilt), RTF.
/// COM is started once per search thread. At most `TOI_DA` bytes of text; embedded objects skipped.
/// Chữ của một tệp qua bộ lọc Windows đăng ký cho loại đó (bộ lọc Windows Search và File Explorer
/// dùng): PDF (Windows.Data.Pdf), Word / Excel / PowerPoint 97–2003 (OffFilt), RTF. COM khởi động
/// một lần cho mỗi luồng tìm. Tối đa `TOI_DA` byte chữ; bỏ qua đối tượng nhúng.
#[cfg(windows)]
fn doc_bang_loc(duong: &Path) -> Option<String> {
    use windows::core::{Interface, HSTRING, PWSTR};
    use windows::Win32::Storage::IndexServer::{
        IFilter, LoadIFilter, CHUNK_NO_BREAK, CHUNK_TEXT, FILTER_E_EMBEDDING_UNAVAILABLE, FILTER_E_LINK_UNAVAILABLE, FILTER_S_LAST_TEXT, IFILTER_INIT_APPLY_INDEX_ATTRIBUTES, IFILTER_INIT_CANON_HYPHENS,
        IFILTER_INIT_CANON_PARAGRAPHS, IFILTER_INIT_CANON_SPACES, IFILTER_INIT_DISABLE_EMBEDDED, IFILTER_INIT_HARD_LINE_BREAKS, IFILTER_INIT_INDEXING_ONLY,
        STAT_CHUNK,
    };
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

    thread_local! {
        // SAFETY: initializes COM (multithreaded) once for this search thread; a thread already in
        // another mode keeps it (the call then fails harmlessly).
        // SAFETY: khởi tạo COM (đa luồng) một lần cho luồng tìm này; luồng đã ở chế độ khác thì giữ
        // nguyên (lời gọi khi đó thất bại vô hại).
        static COM: () = { let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }; };
    }
    COM.with(|_| {});
    /// Chunks looked at, at most (a broken filter never loops forever).
    /// Số đoạn xét tối đa (bộ lọc hỏng không lặp mãi).
    const TOI_DA_DOAN: u32 = 200_000;

    // SAFETY: `LoadIFilter` hands back an owned IFilter pointer that `from_raw` takes over (released
    // on drop); the buffers passed to GetText / GetChunk are valid for the sizes given.
    // SAFETY: `LoadIFilter` trả một con trỏ IFilter có chủ mà `from_raw` nhận lấy (thả khi ra khỏi
    // phạm vi); bộ đệm đưa cho GetText / GetChunk hợp lệ đúng cỡ đã báo.
    unsafe {
        let mut con_tro = std::ptr::null_mut();
        let loc = if LoadIFilter(&HSTRING::from(duong.as_os_str()), None, &mut con_tro).is_ok() && !con_tro.is_null() {
            IFilter::from_raw(con_tro)
        } else {
            // Newer filters (the PDF one) only take a stream: bind the registered filter directly.
            // Bộ lọc mới (bộ lọc PDF) chỉ nhận luồng: tạo thẳng bộ lọc đã đăng ký.
            loc_theo_dang_ky(duong)?
        };
        let co = IFILTER_INIT_CANON_PARAGRAPHS.0
            | IFILTER_INIT_HARD_LINE_BREAKS.0
            | IFILTER_INIT_CANON_HYPHENS.0
            | IFILTER_INIT_CANON_SPACES.0
            | IFILTER_INIT_DISABLE_EMBEDDED.0
            | IFILTER_INIT_INDEXING_ONLY.0
            // Without it the Office and RTF filters return no chunk at all.
            // Thiếu cờ này bộ lọc Office và RTF không trả đoạn nào.
            | IFILTER_INIT_APPLY_INDEX_ATTRIBUTES.0;
        let mut co_ra = 0u32;
        if loc.Init(co as u32, &[], &mut co_ra) < 0 {
            return None;
        }
        let mut ra = String::new();
        let mut dem = vec![0u16; 8192];
        for _ in 0..TOI_DA_DOAN {
            let mut doan = STAT_CHUNK::default();
            let kq = loc.GetChunk(&mut doan);
            if kq == FILTER_E_EMBEDDING_UNAVAILABLE.0 || kq == FILTER_E_LINK_UNAVAILABLE.0 {
                continue;
            }
            // End of chunks or a real error: what was read so far is the text.
            // Hết đoạn hay lỗi thật: phần đã đọc là chữ của tệp.
            if kq < 0 {
                break;
            }
            if doan.flags.0 & CHUNK_TEXT.0 == 0 {
                continue;
            }
            // A chunk that starts a new word, sentence or paragraph is set apart; RTF runs that
            // continue a word (no break) are joined as they are.
            // Đoạn mở đầu một từ, câu hay đoạn văn mới thì cách ra; các mẩu RTF nối tiếp một từ
            // (không ngắt) ghép nguyên như vậy.
            if doan.breakType != CHUNK_NO_BREAK && !ra.is_empty() && !ra.ends_with(char::is_whitespace) {
                ra.push(' ');
            }
            loop {
                let mut so = dem.len() as u32;
                let kq = loc.GetText(&mut so, PWSTR(dem.as_mut_ptr()));
                if kq < 0 {
                    break;
                }
                ra.push_str(&String::from_utf16_lossy(&dem[..(so as usize).min(dem.len())]));
                if ra.len() as u64 >= TOI_DA {
                    return Some(ra);
                }
                if kq == FILTER_S_LAST_TEXT.0 {
                    break;
                }
            }
        }
        Some(ra)
    }
}

/// The filter registered for a file's extension (HKCR\.ext\PersistentHandler → its IFilter add-in),
/// created and handed the file as a stream (IInitializeWithStream, else IPersistStream), else by
/// path (IPersistFile).
/// Bộ lọc đăng ký cho đuôi của tệp (HKCR\.đuôi\PersistentHandler → phần bổ sung IFilter của nó),
/// tạo ra rồi đưa tệp dạng luồng (IInitializeWithStream, không thì IPersistStream), không nữa thì
/// theo đường dẫn (IPersistFile).
#[cfg(windows)]
fn loc_theo_dang_ky(duong: &Path) -> Option<windows::Win32::Storage::IndexServer::IFilter> {
    use windows::core::{Interface, GUID, HSTRING};
    use windows::Win32::Storage::IndexServer::IFilter;
    use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, IPersistStream, CLSCTX_INPROC_SERVER, STGM_READ, STGM_SHARE_DENY_NONE};
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CLASSES_ROOT, RRF_RT_REG_SZ};
    use windows::Win32::UI::Shell::PropertiesSystem::IInitializeWithStream;
    use windows::Win32::UI::Shell::SHCreateStreamOnFileEx;

    /// Default value (a string) of an HKCR key.
    /// Giá trị mặc định (chuỗi) của một khoá HKCR.
    fn mac_dinh(khoa: &str) -> Option<String> {
        let mut dem = [0u16; 128];
        let mut co = std::mem::size_of_val(&dem) as u32;
        // SAFETY: the buffer is valid for `co` bytes; RegGetValueW writes at most that and sets `co`.
        // SAFETY: bộ đệm hợp lệ `co` byte; RegGetValueW ghi tối đa chừng đó và đặt lại `co`.
        let kq = unsafe { RegGetValueW(HKEY_CLASSES_ROOT, &HSTRING::from(khoa), None, RRF_RT_REG_SZ, None, Some(dem.as_mut_ptr().cast()), Some(&mut co)) };
        if kq.is_err() {
            return None;
        }
        let so = (co as usize / 2).min(dem.len());
        Some(String::from_utf16_lossy(&dem[..so]).trim_end_matches('\0').to_string())
    }
    /// IFilter persistent-handler add-in category.
    /// Nhóm phần bổ sung IFilter của persistent handler.
    const NHOM_IFILTER: &str = "{89BCB740-6119-101A-BCB7-00DD010655AF}";

    let duoi = duong.extension()?.to_str()?;
    let xu_ly = mac_dinh(&format!(".{duoi}\\PersistentHandler"))?;
    let clsid = mac_dinh(&format!("CLSID\\{xu_ly}\\PersistentAddinsRegistered\\{NHOM_IFILTER}"))?;
    let clsid = GUID::try_from(clsid.trim_matches(|c| c == '{' || c == '}')).ok()?;
    // SAFETY: plain COM calls on interfaces this function owns; COM is started on this thread by
    // the caller.
    // SAFETY: lời gọi COM thường trên các giao diện hàm này giữ; COM đã khởi động ở luồng này bởi
    // nơi gọi.
    unsafe {
        let loc: IFilter = CoCreateInstance(&clsid, None, CLSCTX_INPROC_SERVER).ok()?;
        if let Ok(khoi_tao) = loc.cast::<IInitializeWithStream>() {
            let luong = SHCreateStreamOnFileEx(&HSTRING::from(duong.as_os_str()), (STGM_READ | STGM_SHARE_DENY_NONE).0, 0, false, None).ok()?;
            khoi_tao.Initialize(&luong, STGM_READ.0).ok()?;
        } else if let Ok(luu) = loc.cast::<IPersistStream>() {
            let luong = SHCreateStreamOnFileEx(&HSTRING::from(duong.as_os_str()), (STGM_READ | STGM_SHARE_DENY_NONE).0, 0, false, None).ok()?;
            luu.Load(&luong).ok()?;
        } else {
            loc.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(duong.as_os_str()), STGM_READ | STGM_SHARE_DENY_NONE).ok()?;
        }
        Some(loc)
    }
}

#[cfg(not(windows))]
fn doc_bang_loc(_: &Path) -> Option<String> {
    None
}

/// Bytes → text: UTF-16 with a BOM, otherwise UTF-8 unless the start holds a NUL byte.
/// Byte → chữ: UTF-16 có BOM, còn lại là UTF-8 trừ khi phần đầu có byte NUL.
fn giai_ma(byte: &[u8]) -> Option<String> {
    let u16_tu = |b: &[u8], le: bool| -> String {
        let don_vi: Vec<u16> = b.chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
        String::from_utf16_lossy(&don_vi)
    };
    match byte {
        [0xFF, 0xFE, rest @ ..] => Some(u16_tu(rest, true)),
        [0xFE, 0xFF, rest @ ..] => Some(u16_tu(rest, false)),
        _ => {
            let b = byte.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(byte);
            if b[..b.len().min(DAU_XET)].contains(&0) {
                return None;
            }
            Some(String::from_utf8_lossy(b).into_owned())
        }
    }
}

/// Whether a part of an Office / OpenDocument package holds text worth searching.
/// Một phần của gói Office / OpenDocument có chữ đáng tìm không.
fn la_phan_chu(ten: &str) -> bool {
    let t = ten.to_ascii_lowercase();
    if !t.ends_with(".xml") {
        return false;
    }
    t == "content.xml"
        || t == "word/document.xml"
        || t == "word/footnotes.xml"
        || t == "word/endnotes.xml"
        || t == "word/comments.xml"
        || (t.starts_with("word/header") || t.starts_with("word/footer"))
        || t == "xl/sharedstrings.xml"
        || t.starts_with("xl/worksheets/sheet")
        || t.starts_with("ppt/slides/slide")
        || t.starts_with("ppt/notesslides/")
}

fn doc_goi(duong: &Path) -> Option<String> {
    let mut goi = zip::ZipArchive::new(std::fs::File::open(duong).ok()?).ok()?;
    let mut ra = String::new();
    let mut con_lai = TOI_DA;
    for i in 0..goi.len() {
        if con_lai == 0 {
            break;
        }
        let Ok(phan) = goi.by_index(i) else { continue };
        if !phan.name().is_ok_and(|t| la_phan_chu(&t)) {
            continue;
        }
        let mut xml = String::new();
        if phan.take(con_lai).read_to_string(&mut xml).is_err() {
            continue;
        }
        con_lai = con_lai.saturating_sub(xml.len() as u64);
        bo_the(&xml, &mut ra);
        ra.push('\n');
    }
    Some(ra)
}

/// XML → plain text: tags removed (a paragraph, cell, line break or tab becomes a space so words
/// do not run together; other tags, such as Word's runs, join without a space), entities decoded.
/// XML → chữ thường: bỏ thẻ (đoạn, ô, ngắt dòng, tab thành khoảng trắng để các từ không dính
/// nhau; thẻ khác, như các đoạn chạy của Word, nối liền), giải mã ký tự đặc biệt.
fn bo_the(xml: &str, ra: &mut String) {
    let mut con = xml;
    while let Some(k) = con.find(['<', '&']) {
        ra.push_str(&con[..k]);
        con = &con[k..];
        if con.starts_with('<') {
            let het = con.find('>').map_or(con.len(), |h| h + 1);
            let the = con[1..het.saturating_sub(1).max(1)].trim_start_matches('/');
            let ten = the.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("");
            let rieng = ten.rsplit(':').next().unwrap_or(ten);
            if matches!(rieng, "p" | "si" | "c" | "br" | "tab" | "h" | "tr" | "tc" | "row" | "table-cell" | "line-break" | "s") {
                ra.push(' ');
            }
            con = &con[het..];
        } else {
            let het = con.find(';').filter(|&h| h <= 10);
            let Some(h) = het else {
                ra.push('&');
                con = &con[1..];
                continue;
            };
            let ten = &con[1..h];
            let ky = match ten {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => ten
                    .strip_prefix("#x")
                    .or_else(|| ten.strip_prefix("#X"))
                    .and_then(|x| u32::from_str_radix(x, 16).ok())
                    .or_else(|| ten.strip_prefix('#').and_then(|d| d.parse().ok()))
                    .and_then(char::from_u32),
            };
            match ky {
                Some(c) => {
                    ra.push(c);
                    con = &con[h + 1..];
                }
                None => {
                    ra.push('&');
                    con = &con[1..];
                }
            }
        }
    }
    ra.push_str(con);
}

#[cfg(test)]
mod kiem_thu {
    use super::*;
    use std::io::Write;

    fn thu_muc(ten: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("qlt_noi_dung_{ten}_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn bo_the_giu_tu_va_giai_ma() {
        let mut ra = String::new();
        bo_the("<w:p><w:r><w:t>Báo c</w:t></w:r><w:r><w:t>áo</w:t></w:r></w:p><w:p><w:t>Q&amp;A &#7871; &#x1EA1;</w:t></w:p>", &mut ra);
        assert_eq!(ra.split_whitespace().collect::<Vec<_>>(), ["Báo", "cáo", "Q&A", "ế", "ạ"]);
    }

    #[test]
    fn van_ban_utf8_utf16_va_nhi_phan() {
        let d = thu_muc("vb");
        std::fs::write(d.join("a.txt"), "Hợp đồng thuê nhà\nTiền cọc").unwrap();
        let mut u16 = vec![0xFF, 0xFE];
        u16.extend("Biên bản nghiệm thu".encode_utf16().flat_map(|c| c.to_le_bytes()));
        std::fs::write(d.join("b.log"), u16).unwrap();
        std::fs::write(d.join("c.bin"), [b'h', b'o', b'p', 0, 1, 2]).unwrap();
        assert!(tep_chua(&d.join("a.txt"), &[gap("hop dong"), gap("TIỀN CỌC")]));
        assert!(!tep_chua(&d.join("a.txt"), &[gap("hợp đồng"), gap("mua bán")]));
        assert!(tep_chua(&d.join("b.log"), &[gap("nghiem thu")]));
        assert!(!tep_chua(&d.join("c.bin"), &[gap("hop")]));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn goi_docx() {
        let d = thu_muc("docx");
        let p = d.join("x.docx");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
        let tc: zip::write::SimpleFileOptions = Default::default();
        z.start_file("word/document.xml", tc).unwrap();
        z.write_all("<w:document><w:body><w:p><w:r><w:t>Dự to</w:t></w:r><w:r><w:t>án công trình</w:t></w:r></w:p></w:body></w:document>".as_bytes()).unwrap();
        z.start_file("docProps/app.xml", tc).unwrap();
        z.write_all(b"<Properties>khong tim o day</Properties>").unwrap();
        z.finish().unwrap();
        assert!(tep_chua(&p, &[gap("dự toán công trình")]));
        assert!(!tep_chua(&p, &[gap("khong tim")]));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Smallest PDF with one line of text (Helvetica), offsets of the cross-reference table computed.
    /// PDF nhỏ nhất có một dòng chữ (Helvetica), tính vị trí của bảng tham chiếu chéo.
    fn pdf_mot_dong(chu: &str) -> Vec<u8> {
        let noi = format!("BT /F1 12 Tf 10 50 Td ({chu}) Tj ET");
        let doi_tuong = [
            "<</Type/Catalog/Pages 2 0 R>>".to_string(),
            "<</Type/Pages/Kids[3 0 R]/Count 1>>".to_string(),
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 300 100]/Resources<</Font<</F1 4 0 R>>>>/Contents 5 0 R>>".to_string(),
            "<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>".to_string(),
            format!("<</Length {}>>\nstream\n{noi}\nendstream", noi.len()),
        ];
        let mut ra = b"%PDF-1.4\n".to_vec();
        let mut vi_tri = Vec::new();
        for (i, d) in doi_tuong.iter().enumerate() {
            vi_tri.push(ra.len());
            ra.extend_from_slice(format!("{} 0 obj\n{d}\nendobj\n", i + 1).as_bytes());
        }
        let bang = ra.len();
        ra.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", doi_tuong.len() + 1).as_bytes());
        for v in vi_tri {
            ra.extend_from_slice(format!("{v:010} 00000 n \n").as_bytes());
        }
        ra.extend_from_slice(format!("trailer\n<</Size {}/Root 1 0 R>>\nstartxref\n{bang}\n%%EOF\n", doi_tuong.len() + 1).as_bytes());
        ra
    }

    /// PDF and RTF are read through the Windows search filters (Windows.Data.Pdf, rtffilt).
    /// PDF và RTF đọc qua bộ lọc tìm của Windows (Windows.Data.Pdf, rtffilt).
    #[test]
    #[cfg(windows)]
    fn pdf_va_rtf_qua_bo_loc_windows() {
        let d = thu_muc("loc");
        let pdf = d.join("ban ve.pdf");
        std::fs::write(&pdf, pdf_mot_dong("Ban ve mat bang HD2026PDF")).unwrap();
        let rtf = d.join("thu.rtf");
        std::fs::write(&rtf, r"{\rtf1\ansi\deff0{\fonttbl{\f0 Arial;}}\f0 Thu m\u7901?i HD2026RTF\par}").unwrap();
        assert!(tep_chua(&pdf, &[gap("hd2026pdf"), gap("mat bang")]), "{:?}", doc_chu(&pdf));
        assert!(!tep_chua(&pdf, &[gap("khong co")]));
        assert!(tep_chua(&rtf, &[gap("HD2026RTF"), gap("thư mời")]), "{:?}", doc_chu(&rtf));
        let _ = std::fs::remove_dir_all(&d);
    }
}
