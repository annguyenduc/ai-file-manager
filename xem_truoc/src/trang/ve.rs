//! Drawing layer for document pages: a display list in points, drawn with Direct2D / DirectWrite
//! (built into Windows) on a WIC bitmap. No window, works on any thread with COM started.
//! Lớp vẽ cho trang tài liệu: một danh sách hình theo điểm in, vẽ bằng Direct2D / DirectWrite (có
//! sẵn trong Windows) lên ảnh WIC. Không cần cửa sổ, chạy ở luồng nào có mở COM cũng được.
use crate::anh::{co_dich, Anh};
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::{Interface, Result as KqWin, HSTRING};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows_numerics::{Matrix3x2, Vector2};

/// Placeholder character (no-break space) that carries a first-line indent.
/// Ký tự giữ chỗ (khoảng trắng không ngắt) mang phần thụt dòng đầu.
pub const THUT: char = '\u{A0}';

/// Character formatting; sizes in points, colours 0xRRGGBB.
/// Định dạng chữ; cỡ theo điểm in, màu 0xRRGGBB.
#[derive(Clone, Debug, PartialEq)]
pub struct KieuChu {
    pub phong: String,
    pub co: f32,
    pub dam: bool,
    pub nghieng: bool,
    pub gach: bool,
    pub gach_ngang: bool,
    pub mau: u32,
    pub nen: Option<u32>,
}

impl Default for KieuChu {
    fn default() -> Self {
        KieuChu { phong: "Calibri".into(), co: 11.0, dam: false, nghieng: false, gach: false, gach_ngang: false, mau: 0, nen: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Canh {
    #[default]
    Trai,
    Giua,
    Phai,
    Deu,
}

/// Line spacing of a paragraph.
/// Giãn dòng của một đoạn.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum GianDong {
    #[default]
    Don,
    /// Multiple of the natural line height. / Bội số của chiều cao dòng tự nhiên.
    Lan(f32),
    /// Exactly this many points. / Đúng chừng này điểm in.
    Dung(f32),
    /// At least this many points. / Ít nhất chừng này điểm in.
    ItNhat(f32),
}

/// A laid-out paragraph.
/// Một đoạn chữ đã xếp dòng.
pub struct KhoiChu {
    bo: IDWriteTextLayout,
    /// Ranges: start, length, colour, highlight. / Các khoảng: đầu, dài, màu, màu tô nền.
    nhip: Vec<(u32, u32, u32, Option<u32>)>,
    pub cao: f32,
    /// Height of each line. / Chiều cao từng dòng.
    pub dong: Vec<f32>,
}

/// Outline commands, in points.
/// Lệnh vẽ đường bao, theo điểm in.
#[derive(Clone, Copy, Debug)]
pub enum Net {
    Di(f32, f32),
    Thang(f32, f32),
    Cong([f32; 6]),
    Dong,
}

#[derive(Clone)]
pub enum Hinh {
    Chu { x: f32, y: f32, khoi: Rc<KhoiChu> },
    Hop { x: f32, y: f32, w: f32, h: f32, mau: u32, bo: f32 },
    Vien { x: f32, y: f32, w: f32, h: f32, mau: u32, day: f32, bo: f32 },
    Elip { x: f32, y: f32, w: f32, h: f32, mau: Option<u32>, vien: Option<(u32, f32)> },
    Vach { x1: f32, y1: f32, x2: f32, y2: f32, mau: u32, day: f32 },
    Duong { x: f32, y: f32, net: Rc<Vec<Net>>, mau: Option<u32>, vien: Option<(u32, f32)> },
    /// `xen`: cropped fractions (left, top, right, bottom). / `xen`: phần cắt bỏ (trái, trên, phải, dưới).
    Anh { x: f32, y: f32, w: f32, h: f32, du_lieu: Rc<Vec<u8>>, xen: [f32; 4] },
    /// Clips the following shapes to a rectangle until `HetCat`. / Cắt các hình sau theo khung tới `HetCat`.
    Cat { x: f32, y: f32, w: f32, h: f32 },
    HetCat,
}

impl Hinh {
    /// Moves the shape. / Dời hình.
    pub fn doi(&mut self, dx: f32, dy: f32) {
        match self {
            Hinh::Chu { x, y, .. }
            | Hinh::Hop { x, y, .. }
            | Hinh::Elip { x, y, .. }
            | Hinh::Vien { x, y, .. }
            | Hinh::Anh { x, y, .. }
            | Hinh::Duong { x, y, .. }
            | Hinh::Cat { x, y, .. } => {
                *x += dx;
                *y += dy;
            }
            Hinh::Vach { x1, y1, x2, y2, .. } => {
                *x1 += dx;
                *x2 += dx;
                *y1 += dy;
                *y2 += dy;
            }
            Hinh::HetCat => {}
        }
    }
}

/// One page: size in points, paper colour, shapes in drawing order.
/// Một trang: cỡ theo điểm in, màu giấy, các hình theo thứ tự vẽ.
#[derive(Clone)]
pub struct Trang {
    pub rong: f32,
    pub cao: f32,
    pub nen: u32,
    pub hinh: Vec<Hinh>,
}

/// Measures text and draws pages.
/// Đo chữ và vẽ trang.
pub struct BoVe {
    dw: IDWriteFactory,
}

fn mau_d2d(m: u32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: ((m >> 16) & 255) as f32 / 255.0, g: ((m >> 8) & 255) as f32 / 255.0, b: (m & 255) as f32 / 255.0, a: 1.0 }
}

fn khung(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }
}

fn diem(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

impl BoVe {
    pub fn moi() -> Result<BoVe, String> {
        // SAFETY: creates the shared DirectWrite factory, no pointers involved.
        // SAFETY: tạo bộ DirectWrite dùng chung, không có con trỏ nào.
        unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.map(|dw| BoVe { dw }).map_err(|e| e.to_string())
    }

    /// Lays out a paragraph in `rong` points.
    /// Xếp một đoạn trong bề rộng `rong` điểm.
    pub fn xep(&self, manh: &[(String, KieuChu)], rong: f32, canh: Canh, gian: GianDong, xuong_dong: bool) -> Result<KhoiChu, String> {
        self.xep_thut(manh, rong, canh, gian, xuong_dong, 0.0)
    }

    /// Like `xep`, with the first line indented by `thut` points when the text starts with [`THUT`].
    /// Như `xep`, dòng đầu thụt `thut` điểm khi chữ bắt đầu bằng [`THUT`].
    pub fn xep_thut(&self, manh: &[(String, KieuChu)], rong: f32, canh: Canh, gian: GianDong, xuong_dong: bool, thut: f32) -> Result<KhoiChu, String> {
        // SAFETY: DirectWrite calls on live objects; ranges lie within the text.
        // SAFETY: lời gọi DirectWrite trên đối tượng còn sống; các khoảng nằm trong đoạn chữ.
        unsafe { self.xep_(manh, rong.max(1.0), canh, gian, xuong_dong, thut) }.map_err(|e| e.to_string())
    }

    unsafe fn xep_(&self, manh: &[(String, KieuChu)], rong: f32, canh: Canh, gian: GianDong, xuong_dong: bool, thut: f32) -> KqWin<KhoiChu> {
        let mac = manh.first().map(|m| m.1.clone()).unwrap_or_default();
        let mut u: Vec<u16> = Vec::new();
        let mut khoang = Vec::new();
        for (chu, k) in manh {
            let dau = u.len() as u32;
            u.extend(chu.encode_utf16());
            khoang.push((dau, u.len() as u32 - dau, k));
        }
        let f = self.dw.CreateTextFormat(&HSTRING::from(&mac.phong), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, mac.co.max(1.0), &HSTRING::from("vi-vn"))?;
        f.SetIncrementalTabStop(36.0)?;
        let bo = self.dw.CreateTextLayout(&u, &f, rong, 1.0e6)?;
        bo.SetWordWrapping(if xuong_dong { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP })?;
        bo.SetTextAlignment(match canh {
            Canh::Trai => DWRITE_TEXT_ALIGNMENT_LEADING,
            Canh::Giua => DWRITE_TEXT_ALIGNMENT_CENTER,
            Canh::Phai => DWRITE_TEXT_ALIGNMENT_TRAILING,
            Canh::Deu => DWRITE_TEXT_ALIGNMENT_JUSTIFIED,
        })?;
        let mut nhip = Vec::new();
        for (dau, dai, k) in khoang {
            if dai == 0 {
                continue;
            }
            let r = DWRITE_TEXT_RANGE { startPosition: dau, length: dai };
            bo.SetFontFamilyName(&HSTRING::from(&k.phong), r)?;
            bo.SetFontSize(k.co.max(1.0), r)?;
            if k.dam {
                bo.SetFontWeight(DWRITE_FONT_WEIGHT_BOLD, r)?;
            }
            if k.nghieng {
                bo.SetFontStyle(DWRITE_FONT_STYLE_ITALIC, r)?;
            }
            if k.gach {
                bo.SetUnderline(true, r)?;
            }
            if k.gach_ngang {
                bo.SetStrikethrough(true, r)?;
            }
            nhip.push((dau, dai, k.mau, k.nen));
        }
        if thut > 0.0 && u.first() == Some(&(THUT as u16)) {
            let r = DWRITE_TEXT_RANGE { startPosition: 0, length: 1 };
            bo.SetFontSize(1.0, r)?;
            bo.cast::<IDWriteTextLayout1>()?.SetCharacterSpacing(0.0, (thut - 0.25).max(0.0), 0.0, r)?;
        }
        let mut dong = do_dong(&bo)?;
        // Natural height first, then the requested spacing as a uniform line height.
        // Đo chiều cao tự nhiên trước, rồi đặt giãn dòng thành chiều cao dòng đều nhau.
        let tu_nhien = dong.iter().fold(0.0f32, |a, d| a.max(d.0));
        let chan = dong.iter().fold(0.0f32, |a, d| a.max(d.1));
        let cao = match gian {
            GianDong::Don => None,
            GianDong::Lan(n) if (n - 1.0).abs() < 0.01 => None,
            GianDong::Lan(n) => Some(tu_nhien * n),
            GianDong::Dung(c) => Some(c),
            GianDong::ItNhat(c) => (c > tu_nhien).then_some(c),
        };
        if let Some(c) = cao.filter(|c| *c > 0.5) {
            bo.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, c, (c - (tu_nhien - chan)).max(c * 0.5))?;
            dong = do_dong(&bo)?;
        }
        let dong: Vec<f32> = dong.into_iter().map(|d| d.0).collect();
        Ok(KhoiChu { bo, nhip, cao: dong.iter().sum(), dong })
    }

    /// Width the text needs on one line (laid out without wrapping).
    /// Bề rộng chữ cần khi nằm trên một dòng (xếp không xuống dòng).
    pub fn rong_chu(khoi: &KhoiChu) -> f32 {
        let mut m = DWRITE_TEXT_METRICS::default();
        // SAFETY: writes the metrics into a local. / SAFETY: ghi số đo vào biến cục bộ.
        let _ = unsafe { khoi.bo.GetMetrics(&mut m) };
        m.widthIncludingTrailingWhitespace
    }

    /// Draws a page with the long side equal to `co` pixels.
    /// Vẽ một trang, cạnh dài bằng `co` điểm ảnh.
    pub fn ve(&self, t: &Trang, co: u32) -> Result<Anh, String> {
        // SAFETY: COM objects created here and dropped at the end; the pixel buffer has the exact size.
        // SAFETY: đối tượng COM tạo ở đây và thả ở cuối; bộ đệm điểm ảnh đúng cỡ.
        unsafe { self.ve_(t, co) }.map_err(|e| e.to_string())
    }

    unsafe fn ve_(&self, t: &Trang, co: u32) -> KqWin<Anh> {
        let (w, h) = co_dich((t.rong * 8.0) as u32, (t.cao * 8.0) as u32, co);
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let anh = wic.CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
        let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let rt = d2d.CreateWicBitmapRenderTarget(
            &anh,
            &D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            },
        )?;
        rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        rt.BeginDraw();
        rt.SetTransform(&Matrix3x2 { M11: w as f32 / t.rong, M12: 0.0, M21: 0.0, M22: h as f32 / t.cao, M31: 0.0, M32: 0.0 });
        rt.Clear(Some(&mau_d2d(t.nen)));
        // A line much thinner than a pixel disappears on small pages.
        // Nét mảnh hơn hẳn một điểm ảnh sẽ mất ở trang nhỏ.
        let day_it = t.rong / w as f32 * 0.6;
        let mut co_mau: HashMap<u32, ID2D1SolidColorBrush> = HashMap::new();
        let mut but = |m: u32| -> KqWin<ID2D1SolidColorBrush> {
            if let Some(b) = co_mau.get(&m) {
                return Ok(b.clone());
            }
            let b = rt.CreateSolidColorBrush(&mau_d2d(m), None)?;
            co_mau.insert(m, b.clone());
            Ok(b)
        };
        let mut da_giai: HashMap<*const Vec<u8>, Option<ID2D1Bitmap>> = HashMap::new();
        let mut so_cat = 0;
        for hinh in &t.hinh {
            match hinh {
                Hinh::Chu { x, y, khoi } => {
                    for (dau, dai, m, nen) in &khoi.nhip {
                        khoi.bo.SetDrawingEffect(&but(*m)?, DWRITE_TEXT_RANGE { startPosition: *dau, length: *dai })?;
                        if let Some(n) = nen {
                            let mut o = vec![DWRITE_HIT_TEST_METRICS::default(); khoi.dong.len() * 2 + 2];
                            let mut so = 0;
                            if khoi.bo.HitTestTextRange(*dau, *dai, *x, *y, Some(&mut o), &mut so).is_ok() {
                                for o in &o[..(so as usize).min(o.len())] {
                                    rt.FillRectangle(&khung(o.left, o.top, o.width, o.height), &but(*n)?);
                                }
                            }
                        }
                    }
                    rt.DrawTextLayout(diem(*x, *y), &khoi.bo, &but(0)?, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
                }
                Hinh::Hop { x, y, w, h, mau, bo } if *bo > 0.0 => {
                    rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: khung(*x, *y, *w, *h), radiusX: *bo, radiusY: *bo }, &but(*mau)?)
                }
                Hinh::Hop { x, y, w, h, mau, .. } => rt.FillRectangle(&khung(*x, *y, *w, *h), &but(*mau)?),
                Hinh::Elip { x, y, w, h, mau, vien } => {
                    let e = D2D1_ELLIPSE { point: diem(x + w / 2.0, y + h / 2.0), radiusX: w / 2.0, radiusY: h / 2.0 };
                    if let Some(m) = mau {
                        rt.FillEllipse(&e, &but(*m)?);
                    }
                    if let Some((m, d)) = vien {
                        rt.DrawEllipse(&e, &but(*m)?, d.max(day_it), None);
                    }
                }
                Hinh::Vien { x, y, w, h, mau, day, bo } => {
                    rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: khung(*x, *y, *w, *h), radiusX: *bo, radiusY: *bo }, &but(*mau)?, day.max(day_it), None)
                }
                Hinh::Vach { x1, y1, x2, y2, mau, day } => rt.DrawLine(diem(*x1, *y1), diem(*x2, *y2), &but(*mau)?, day.max(day_it), None),
                Hinh::Duong { x, y, net, mau, vien } => {
                    let g = d2d.CreatePathGeometry()?;
                    let s = g.Open()?;
                    let d = |a: f32, b: f32| diem(a + x, b + y);
                    let mut mo = false;
                    for n in net.iter() {
                        match *n {
                            Net::Di(a, b) => {
                                if mo {
                                    s.EndFigure(D2D1_FIGURE_END_OPEN);
                                }
                                s.BeginFigure(d(a, b), D2D1_FIGURE_BEGIN_FILLED);
                                mo = true;
                            }
                            Net::Thang(a, b) if mo => s.AddLine(d(a, b)),
                            Net::Cong(c) if mo => s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: d(c[0], c[1]), point2: d(c[2], c[3]), point3: d(c[4], c[5]) }),
                            Net::Dong if mo => {
                                s.EndFigure(D2D1_FIGURE_END_CLOSED);
                                mo = false;
                            }
                            _ => {}
                        }
                    }
                    if mo {
                        s.EndFigure(D2D1_FIGURE_END_OPEN);
                    }
                    s.Close()?;
                    if let Some(m) = mau {
                        rt.FillGeometry(&g, &but(*m)?, None);
                    }
                    if let Some((m, d)) = vien {
                        rt.DrawGeometry(&g, &but(*m)?, d.max(day_it), None);
                    }
                }
                Hinh::Anh { x, y, w, h, du_lieu, xen } => {
                    let b = da_giai.entry(Rc::as_ptr(du_lieu)).or_insert_with(|| giai_anh(&wic, &rt, du_lieu).ok());
                    if let Some(b) = b {
                        let s = b.GetSize();
                        let nguon = D2D_RECT_F { left: s.width * xen[0], top: s.height * xen[1], right: s.width * (1.0 - xen[2]), bottom: s.height * (1.0 - xen[3]) };
                        rt.DrawBitmap(&*b, Some(&khung(*x, *y, *w, *h)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&nguon));
                    }
                }
                Hinh::Cat { x, y, w, h } => {
                    rt.PushAxisAlignedClip(&khung(*x, *y, *w, *h), D2D1_ANTIALIAS_MODE_ALIASED);
                    so_cat += 1;
                }
                Hinh::HetCat if so_cat > 0 => {
                    rt.PopAxisAlignedClip();
                    so_cat -= 1;
                }
                Hinh::HetCat => {}
            }
        }
        for _ in 0..so_cat {
            rt.PopAxisAlignedClip();
        }
        rt.EndDraw(None, None)?;
        let mut d = vec![0u8; (w * h * 4) as usize];
        anh.CopyPixels(std::ptr::null(), w * 4, &mut d)?;
        for p in d.chunks_exact_mut(4) {
            p.swap(0, 2);
            p[3] = 255;
        }
        Ok(Anh { rong: w, cao: h, rgba: d, nhan_san: false })
    }
}

/// (height, baseline) of each line. / (chiều cao, đường chân) của từng dòng.
unsafe fn do_dong(bo: &IDWriteTextLayout) -> KqWin<Vec<(f32, f32)>> {
    let mut so = 0u32;
    // The first call only asks for the count. / Lần gọi đầu chỉ hỏi số dòng.
    let _ = bo.GetLineMetrics(None, &mut so);
    let mut ds = vec![DWRITE_LINE_METRICS::default(); so as usize];
    if so > 0 {
        bo.GetLineMetrics(Some(&mut ds), &mut so)?;
    }
    Ok(ds.iter().map(|d| (d.height, d.baseline)).collect())
}

/// Decodes a picture stored in the document (PNG, JPEG, GIF, BMP, TIFF; EMF / WMF are skipped),
/// scaled down to at most 1600 pixels.
/// Giải mã ảnh nằm trong tài liệu (PNG, JPEG, GIF, BMP, TIFF; bỏ qua EMF / WMF), thu về tối đa
/// 1600 điểm ảnh.
unsafe fn giai_anh(wic: &IWICImagingFactory, rt: &ID2D1RenderTarget, du_lieu: &[u8]) -> KqWin<ID2D1Bitmap> {
    const TOI_DA: u32 = 1600;
    let luong = wic.CreateStream()?;
    luong.InitializeFromMemory(du_lieu)?;
    let giai = wic.CreateDecoderFromStream(&luong, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
    let khung = giai.GetFrame(0)?;
    let (mut w, mut h) = (0, 0);
    khung.GetSize(&mut w, &mut h)?;
    let doi = wic.CreateFormatConverter()?;
    doi.Initialize(&khung, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
    let mut nguon: IWICBitmapSource = doi.cast()?;
    if w.max(h) > TOI_DA {
        let (r, c) = co_dich(w, h, TOI_DA);
        let thu = wic.CreateBitmapScaler()?;
        thu.Initialize(&nguon, r, c, WICBitmapInterpolationModeFant)?;
        nguon = thu.cast()?;
    }
    rt.CreateBitmapFromWicBitmap(&nguon, None)
}
