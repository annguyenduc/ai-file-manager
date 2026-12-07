//! Pages of a document for the preview pane and the thumbnails: Word, Excel, PowerPoint (made here
//! from the file's own content, because the picture stored inside such files is often missing or a
//! blank sheet), PDF (Windows.Data.Pdf), SVG.
//! Trang của một tài liệu cho khung xem trước và hình thu nhỏ: Word, Excel, PowerPoint (tự dựng từ
//! nội dung tệp, vì ảnh kèm trong các tệp này thường thiếu hoặc là một tờ trắng), PDF
//! (Windows.Data.Pdf), SVG.
mod excel;
mod goi;
mod trinh_chieu;
mod ve;
mod word;

use crate::anh::Anh;
use crate::hinh::Hinh;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Loai {
    Word,
    Excel,
    TrinhChieu,
    Svg,
}

pub(crate) fn loai(duoi: &str) -> Option<Loai> {
    Some(match duoi {
        "docx" | "docm" | "dotx" | "dotm" => Loai::Word,
        "xlsx" | "xlsm" | "xltx" | "xltm" => Loai::Excel,
        "pptx" | "pptm" | "ppsx" | "potx" => Loai::TrinhChieu,
        "svg" => Loai::Svg,
        _ => return None,
    })
}

/// Whether the file type has pages to turn (Word, Excel sheets, slides, PDF).
/// Loại tệp có trang để lật không (Word, trang tính Excel, trang chiếu, PDF).
pub fn co_trang(p: &Path) -> bool {
    let d = crate::loai::duoi(p);
    d == "pdf" || loai(&d).is_some_and(|l| l != Loai::Svg)
}

/// Pages and their names (sheets). `toi`: stop after this page (0-based).
/// Các trang và tên của chúng (trang tính). `toi`: dừng sau trang này (đếm từ 0).
fn dan(ve: &ve::BoVe, p: &Path, toi: Option<usize>) -> Result<(Vec<ve::Trang>, Vec<String>), String> {
    let goi = goi::Goi::mo(p)?;
    match loai(&crate::loai::duoi(p)) {
        Some(Loai::Word) => Ok((word::dung(ve, &goi, toi)?, Vec::new())),
        Some(Loai::Excel) => excel::dung(ve, &goi, toi),
        Some(Loai::TrinhChieu) => Ok((trinh_chieu::dung(ve, &goi, toi)?, Vec::new())),
        _ => Err("không có cách dựng trang".into()),
    }
}

/// First page, long side `co` pixels. / Trang đầu, cạnh dài `co` điểm ảnh.
pub(crate) fn trang_dau(p: &Path, co: u32) -> Result<Anh, String> {
    if loai(&crate::loai::duoi(p)) == Some(Loai::Svg) {
        return svg(p, co);
    }
    let ve = ve::BoVe::moi()?;
    let (t, _) = dan(&ve, p, Some(0))?;
    ve.ve(t.first().ok_or("không có trang")?, co).map(Anh::vien_giay)
}

/// One page of a document for the preview pane.
/// Một trang của tài liệu cho khung xem trước.
pub struct TrangXem {
    pub hinh: Hinh,
    pub so_trang: u32,
    /// Sheet name (Excel). / Tên trang tính (Excel).
    pub ten: String,
}

enum Ruot {
    Dung { ve: ve::BoVe, trang: Vec<ve::Trang>, ten: Vec<String> },
    Pdf(windows::Data::Pdf::PdfDocument),
    /// Large PDF: opened again for each page (an open document would lock the file).
    /// PDF lớn: mở lại cho từng trang (giữ mở thì khoá tệp).
    PdfLon(std::path::PathBuf, u32),
}

/// PDF files up to this size are viewed from a copy in memory.
/// PDF tới cỡ này thì xem từ bản chép trong bộ nhớ.
const PDF_BO_NHO: u64 = 64 * 1024 * 1024;

/// An open document: laid out once, then any page can be drawn. Stays on one thread with COM started.
/// Một tài liệu đang mở: dàn trang một lần, rồi vẽ trang nào cũng được. Ở yên một luồng đã mở COM.
pub struct TaiLieu(Ruot);

impl TaiLieu {
    pub fn mo(p: &Path) -> Result<TaiLieu, String> {
        if crate::loai::duoi(p) == "pdf" {
            if std::fs::metadata(p).map_err(|e| e.to_string())?.len() <= PDF_BO_NHO {
                return crate::pdf::mo_bo_nho(p).map(|d| TaiLieu(Ruot::Pdf(d)));
            }
            let so = crate::pdf::mo(p)?.PageCount().map_err(|e| e.message())?;
            return Ok(TaiLieu(Ruot::PdfLon(p.to_path_buf(), so)));
        }
        let ve = ve::BoVe::moi()?;
        let (trang, ten) = dan(&ve, p, None)?;
        Ok(TaiLieu(Ruot::Dung { ve, trang, ten }))
    }

    pub fn so_trang(&self) -> u32 {
        match &self.0 {
            Ruot::Dung { trang, .. } => trang.len() as u32,
            Ruot::Pdf(d) => d.PageCount().unwrap_or(0),
            Ruot::PdfLon(_, so) => *so,
        }
    }

    /// Draws page `i` (0-based) fitted into a box of `o` pixels.
    /// Vẽ trang `i` (đếm từ 0) vừa trong ô `o` điểm ảnh.
    pub fn ve(&self, i: u32, o: (u32, u32)) -> Result<TrangXem, String> {
        let canh = |w: f32, h: f32| crate::canh_vua_o(((w * 8.0) as u32, (h * 8.0) as u32), o).clamp(16, 4096);
        let (anh, ten) = match &self.0 {
            Ruot::Dung { ve, trang, ten } => {
                let t = trang.get(i as usize).ok_or("hết trang")?;
                (ve.ve(t, canh(t.rong, t.cao))?.vien_giay(), ten.get(i as usize).cloned().unwrap_or_default())
            }
            Ruot::Pdf(d) => (crate::pdf::ve_trang(d, i, canh)?, String::new()),
            Ruot::PdfLon(p, _) => (crate::pdf::ve_trang(&crate::pdf::mo(p)?, i, canh)?, String::new()),
        };
        Ok(TrangXem { hinh: anh.vao_hinh(), so_trang: self.so_trang(), ten })
    }
}

/// Entries at the top of a zip file: (name, folder, size), folders first, at most `toi_da`; and how
/// many there are.
/// Các mục ở tầng đầu của một tệp zip: (tên, là thư mục, cỡ), thư mục trước, tối đa `toi_da`; và tổng
/// số mục.
pub fn muc_zip(p: &Path, toi_da: usize) -> Result<(Vec<(String, bool, u64)>, usize), String> {
    let tep = std::io::BufReader::new(std::fs::File::open(p).map_err(|e| e.to_string())?);
    let mut z = zip::ZipArchive::new(tep).map_err(|e| e.to_string())?;
    let mut ra = std::collections::BTreeMap::new();
    for i in 0..z.len().min(200_000) {
        let Ok(m) = z.by_index_raw(i) else { continue };
        let Ok(ten) = m.name() else { continue };
        let ten = ten.replace('\\', "/");
        let ten = ten.trim_start_matches('/');
        let (dau, la_tm) = ten.split_once('/').map_or((ten, false), |(d, _)| (d, true));
        if !dau.is_empty() {
            *ra.entry((!la_tm, dau.to_lowercase())).or_insert((dau.to_string(), 0)) = (dau.to_string(), m.size());
        }
    }
    let tong = ra.len();
    Ok((ra.into_iter().take(toi_da).map(|((tep, _), (ten, co))| (ten, !tep, if tep { co } else { 0 })).collect(), tong))
}

fn svg(p: &Path, co: u32) -> Result<Anh, String> {
    use resvg::{tiny_skia, usvg};
    use std::sync::{Arc, OnceLock};
    static PHONG: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    if std::fs::metadata(p).map_err(|e| e.to_string())?.len() > 16 * 1024 * 1024 {
        return Err("SVG quá lớn".into());
    }
    let d = std::fs::read(p).map_err(|e| e.to_string())?;
    let mut tuy = usvg::Options::default();
    // System fonts are only read when a drawing has text. / Chỉ đọc phông của máy khi hình có chữ.
    if d.windows(5).any(|w| w == b"<text") {
        tuy.fontdb = PHONG
            .get_or_init(|| {
                let mut k = usvg::fontdb::Database::new();
                k.load_system_fonts();
                Arc::new(k)
            })
            .clone();
    }
    // Other files the drawing points to are not read. / Không đọc tệp khác mà hình trỏ tới.
    tuy.image_href_resolver.resolve_string = Box::new(|_, _| None);
    let cay = usvg::Tree::from_data(&d, &tuy).map_err(|e| e.to_string())?;
    let s = cay.size();
    let (w, h) = crate::anh::co_dich((s.width() * 16.0).min(1.0e8) as u32, (s.height() * 16.0).min(1.0e8) as u32, co);
    let mut pm = tiny_skia::Pixmap::new(w, h).ok_or("cỡ SVG không hợp lệ")?;
    resvg::render(&cay, tiny_skia::Transform::from_scale(w as f32 / s.width(), h as f32 / s.height()), &mut pm.as_mut());
    Ok(Anh { rong: w, cao: h, rgba: pm.take(), nhan_san: true })
}

#[cfg(test)]
mod kiem_thu;
