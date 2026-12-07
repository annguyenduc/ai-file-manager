//! Documents written by the test itself, then laid out and drawn.
//! Tài liệu do bài thử tự ghi, rồi dàn trang và vẽ.
use super::*;
use std::io::Write;
use std::path::PathBuf;

fn goi_thu(ten: &str, cac: &[(&str, &str)]) -> PathBuf {
    // SAFETY: starts COM on the test thread. / SAFETY: mở COM cho luồng thử.
    let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
    let p = std::env::temp_dir().join(format!("qlt_trang_{}_{ten}", std::process::id()));
    let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
    let tc: zip::write::SimpleFileOptions = Default::default();
    for (t, d) in cac {
        z.start_file(*t, tc).unwrap();
        z.write_all(d.as_bytes()).unwrap();
    }
    z.finish().unwrap();
    p
}

fn rels(cac: &[(&str, &str, &str)]) -> String {
    let ds: String = cac.iter().map(|(i, l, d)| format!("<Relationship Id='{i}' Type='http://x/{l}' Target='{d}'/>")).collect();
    format!("<Relationships>{ds}</Relationships>")
}

fn toi(h: &Anh) -> usize {
    h.rgba.chunks_exact(4).filter(|p| p[0] < 128).count()
}

#[test]
fn word_co_chu_va_ngat_trang() {
    let than: String = (0..120).map(|i| format!("<w:p><w:r><w:rPr><w:sz w:val='26'/></w:rPr><w:t>Điều {i}. Nội dung hợp đồng</w:t></w:r></w:p>")).collect();
    let bang = "<w:tbl><w:tblGrid><w:gridCol w:w='3000'/><w:gridCol w:w='3000'/></w:tblGrid><w:tr><w:tc><w:tcPr><w:shd w:fill='000000'/></w:tcPr><w:p/></w:tc><w:tc><w:p/></w:tc></w:tr></w:tbl>";
    let x = format!("<w:document xmlns:w='w'><w:body>{bang}{than}<w:p><w:r><w:br w:type='page'/><w:t>Cuối</w:t></w:r></w:p></w:body></w:document>");
    let p = goi_thu("a.docx", &[("_rels/.rels", &rels(&[("r1", "officeDocument", "word/document.xml")])), ("word/document.xml", &x)]);
    let a = trang_dau(&p, 400).unwrap();
    assert_eq!(a.cao, 400);
    assert!(!a.trang_tron() && toi(&a) > 200, "{}", toi(&a));
    let d = TaiLieu::mo(&p).unwrap();
    assert!((3..=5).contains(&d.so_trang()), "{}", d.so_trang());
    let t = d.ve(1, (300, 300)).unwrap();
    assert!(t.hinh.cao <= 300 && t.hinh.rong <= 300);
    assert!(d.ve(99, (300, 300)).is_err());
    let _ = std::fs::remove_file(p);
}

#[test]
fn zip_liet_ke_tang_dau() {
    let p = goi_thu("ds.zip", &[("b.txt", "xin chao"), ("Thư mục/a.txt", "1"), ("Thư mục/con/c.txt", "2"), ("A.md", "")]);
    let (ds, tong) = muc_zip(&p, 2).unwrap();
    assert_eq!(tong, 3);
    assert_eq!(ds, vec![("Thư mục".to_string(), true, 0), ("A.md".to_string(), false, 0)]);
    let _ = std::fs::remove_file(p);
}

/// A document being viewed can still be renamed or deleted.
/// Tài liệu đang xem vẫn đổi tên, xoá được.
#[test]
fn pdf_dang_xem_khong_khoa_tep() {
    let p = goi_thu("khoa.pdf", &[]);
    let mut s = String::from("%PDF-1.4\n");
    let cac = ["<</Type/Catalog/Pages 2 0 R>>", "<</Type/Pages/Kids[3 0 R 4 0 R]/Count 2>>", "<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 300]>>", "<</Type/Page/Parent 2 0 R/MediaBox[0 0 300 200]>>"];
    let mut moc = Vec::new();
    for (i, c) in cac.iter().enumerate() {
        moc.push(s.len());
        s += &format!("{} 0 obj\n{c}\nendobj\n", i + 1);
    }
    let x = s.len();
    s += "xref\n0 5\n0000000000 65535 f \n";
    for m in moc {
        s += &format!("{m:010} 00000 n \n");
    }
    s += &format!("trailer<</Size 5/Root 1 0 R>>\nstartxref\n{x}\n%%EOF");
    std::fs::write(&p, s).unwrap();
    let d = TaiLieu::mo(&p).unwrap();
    assert_eq!(d.so_trang(), 2);
    std::fs::remove_file(&p).unwrap();
    let t = d.ve(1, (300, 300)).unwrap();
    assert!(t.hinh.rong > t.hinh.cao);
}

/// The page number in the footer changes from page to page.
/// Số trang ở chân trang đổi theo từng trang.
#[test]
fn word_so_trang_o_chan() {
    let truong = "<w:r><w:rPr><w:sz w:val='96'/></w:rPr><w:fldChar w:fldCharType='begin'/></w:r><w:r><w:instrText> PAGE </w:instrText></w:r><w:r><w:rPr><w:sz w:val='96'/></w:rPr><w:fldChar w:fldCharType='end'/></w:r>";
    let p = goi_thu(
        "so.docx",
        &[
            ("_rels/.rels", &rels(&[("r1", "officeDocument", "word/document.xml")])),
            ("word/_rels/document.xml.rels", &rels(&[("r9", "footer", "footer1.xml")])),
            ("word/footer1.xml", &format!("<w:ftr xmlns:w='w'><w:p>{truong}</w:p></w:ftr>")),
            (
                "word/document.xml",
                "<w:document xmlns:w='w' xmlns:r='r'><w:body><w:p><w:r><w:br w:type='page'/></w:r></w:p><w:sectPr><w:footerReference w:type='default' r:id='r9'/></w:sectPr></w:body></w:document>",
            ),
        ],
    );
    let d = TaiLieu::mo(&p).unwrap();
    assert_eq!(d.so_trang(), 2);
    let (a, b) = (d.ve(0, (400, 400)).unwrap().hinh, d.ve(1, (400, 400)).unwrap().hinh);
    let dem = |h: &Hinh| h.rgba.chunks_exact(4).filter(|p| p[0] < 128).count();
    assert!(dem(&a) > 20 && dem(&b) > 20 && a.rgba != b.rgba, "{} {}", dem(&a), dem(&b));
    let _ = std::fs::remove_file(p);
}

#[test]
fn excel_moi_trang_tinh_mot_trang() {
    let wb = "<workbook xmlns:r='r'><sheets><sheet name='Thu chi' r:id='r1'/><sheet name='Ẩn' state='hidden' r:id='r2'/><sheet name='Hai' r:id='r2'/></sheets></workbook>";
    let s1 = "<worksheet><sheetData><row r='1'><c r='A1' t='s'><v>1</v></c><c r='B1'><v>12</v></c></row></sheetData></worksheet>";
    let p = goi_thu(
        "a.xlsx",
        &[
            ("_rels/.rels", &rels(&[("r1", "officeDocument", "xl/workbook.xml")])),
            ("xl/workbook.xml", wb),
            ("xl/_rels/workbook.xml.rels", &rels(&[("r1", "worksheet", "s1.xml"), ("r2", "worksheet", "s2.xml"), ("r3", "sharedStrings", "ss.xml")])),
            ("xl/s1.xml", s1),
            ("xl/s2.xml", "<worksheet><sheetData/></worksheet>"),
            ("xl/ss.xml", "<sst><si><t>một</t></si><si><r><t>hai </t></r><r><t>mảnh</t></r></si></sst>"),
        ],
    );
    let d = TaiLieu::mo(&p).unwrap();
    assert_eq!(d.so_trang(), 2);
    assert_eq!((d.ve(0, (400, 400)).unwrap().ten, d.ve(1, (400, 400)).unwrap().ten), ("Thu chi".into(), "Hai".into()));
    let _ = std::fs::remove_file(p);
}

#[test]
fn trinh_chieu_nen_va_chu() {
    let sl = "<p:sld xmlns:p='p' xmlns:a='a'><p:cSld><p:bg><p:bgPr><a:solidFill><a:srgbClr val='102040'/></a:solidFill></p:bgPr></p:bg><p:spTree><p:sp><p:spPr><a:xfrm><a:off x='0' y='0'/><a:ext cx='9144000' cy='3000000'/></a:xfrm></p:spPr><p:txBody><a:p><a:r><a:rPr sz='6000'><a:solidFill><a:srgbClr val='FFFFFF'/></a:solidFill></a:rPr><a:t>Tiêu đề</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>";
    let p = goi_thu(
        "a.pptx",
        &[
            ("_rels/.rels", &rels(&[("r1", "officeDocument", "ppt/p.xml")])),
            ("ppt/p.xml", "<p:presentation xmlns:p='p' xmlns:r='r'><p:sldIdLst><p:sldId id='256' r:id='r1'/></p:sldIdLst><p:sldSz cx='9144000' cy='5143500'/></p:presentation>"),
            ("ppt/_rels/p.xml.rels", &rels(&[("r1", "slide", "s1.xml")])),
            ("ppt/s1.xml", sl),
        ],
    );
    let a = trang_dau(&p, 320).unwrap();
    assert_eq!((a.rong, a.cao), (320, 180));
    let sang = a.rgba.chunks_exact(4).filter(|p| p[0] > 200).count();
    assert!(toi(&a) > 40_000 && sang > 100, "{} {sang}", toi(&a));
    let _ = std::fs::remove_file(p);
}

#[test]
fn svg_ve_duoc() {
    let p = std::env::temp_dir().join(format!("qlt_trang_{}.svg", std::process::id()));
    std::fs::write(&p, "<svg xmlns='http://www.w3.org/2000/svg' width='20' height='10'><rect width='20' height='10' fill='red'/></svg>").unwrap();
    let a = trang_dau(&p, 64).unwrap();
    assert_eq!((a.rong, a.cao, &a.rgba[..4]), (64, 32, &[255, 0, 0, 255][..]));
    let _ = std::fs::remove_file(p);
}

#[test]
fn tep_hong_bao_loi() {
    let p = goi_thu("b.docx", &[("word/document.xml", "<a>")]);
    assert!(trang_dau(&p, 100).is_err());
    std::fs::write(&p, b"khong phai zip").unwrap();
    assert!(TaiLieu::mo(&p).is_err());
    let _ = std::fs::remove_file(p);
}
