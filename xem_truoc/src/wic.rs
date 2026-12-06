//! Decode images with the Windows Imaging Component (Windows' built-in decoders).
//! Giải mã ảnh bằng Windows Imaging Component (bộ giải mã có sẵn của Windows).
//!
//! Fast path: if the decoder supports IWICBitmapSourceTransform (JPEG does), request
//! a small size while decoding (JPEG 4000×3000 → 500×375, 1/8 scale). This approach is taken
//! from the phase 3 measurement code (do3\vong3\chuong_trinh\src\wic.rs).
//! General path: convert to 32bppPRGBA; for large images let WIC's scaler (Fant)
//! bring it down to about 2× the target size first so the whole large image is not kept in memory.
//! Đường nhanh: nếu bộ giải mã hỗ trợ IWICBitmapSourceTransform (JPEG có), xin
//! cỡ nhỏ ngay khi giải mã (JPEG 4000×3000 → 500×375, tỉ lệ 1/8). Cách này lấy
//! từ mã đo pha 3 (do3\vong3\chuong_trinh\src\wic.rs).
//! Đường chung: đổi sang 32bppPRGBA, ảnh lớn thì cho bộ thu nhỏ của WIC (Fant)
//! kéo về khoảng 2 lần cỡ đích trước để không giữ cả ảnh lớn trong bộ nhớ.
use crate::anh::{co_dich, Anh};
use std::cell::RefCell;
use windows::core::{Interface, GUID};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;

thread_local! {
    // One WIC factory per thread, created on first use.
    // Mỗi luồng một nhà máy WIC, tạo lần đầu dùng.
    static NHA_MAY: RefCell<Option<IWICImagingFactory>> = const { RefCell::new(None) };
}

fn nha_may() -> Result<IWICImagingFactory, String> {
    NHA_MAY.with(|o| {
        let mut o = o.borrow_mut();
        if o.is_none() {
            let f: IWICImagingFactory = unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
                .map_err(|e| format!("WIC CoCreateInstance: {e}"))?;
            *o = Some(f);
        }
        Ok(o.as_ref().unwrap().clone())
    })
}

fn loi(buoc: &str) -> impl Fn(windows::core::Error) -> String + '_ {
    move |e| format!("WIC {buoc}: {e}")
}

/// Decode an image held in memory.
/// Giải mã ảnh nằm trong bộ nhớ.
pub(crate) fn giai_ma_byte(du_lieu: &[u8], co: u32) -> Result<Anh, String> {
    let f = nha_may()?;
    unsafe {
        let luong = f.CreateStream().map_err(loi("CreateStream"))?;
        luong.InitializeFromMemory(du_lieu).map_err(loi("InitializeFromMemory"))?;
        giai_ma_luong(&f, &luong.cast().map_err(loi("IStream"))?, co)
    }
}

/// Decode an image from a file, WIC reading incrementally (used for very large files).
/// Giải mã ảnh từ tệp, WIC tự đọc dần (dùng cho tệp rất lớn).
pub(crate) fn giai_ma_tep(p: &std::path::Path, co: u32) -> Result<Anh, String> {
    let f = nha_may()?;
    unsafe {
        let luong = f.CreateStream().map_err(loi("CreateStream"))?;
        let ten = windows::core::HSTRING::from(p.as_os_str());
        luong.InitializeFromFilename(&ten, 0x8000_0000).map_err(loi("InitializeFromFilename"))?;
        giai_ma_luong(&f, &luong.cast().map_err(loi("IStream"))?, co)
    }
}

/// Decode from any IStream (also used for the PNG image rendered by Windows.Data.Pdf).
/// Giải mã từ một IStream bất kỳ (cũng dùng cho ảnh PNG do Windows.Data.Pdf dựng ra).
pub(crate) fn giai_ma_istream(luong: &IStream, co: u32) -> Result<Anh, String> {
    let f = nha_may()?;
    unsafe { giai_ma_luong(&f, luong, co) }
}

unsafe fn giai_ma_luong(f: &IWICImagingFactory, luong: &IStream, co: u32) -> Result<Anh, String> {
    let bo = f
        .CreateDecoderFromStream(luong, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
        .map_err(loi("CreateDecoderFromStream"))?;
    let khung = chon_khung(&bo)?;
    let (mut r, mut c) = (0u32, 0u32);
    khung.GetSize(&mut r, &mut c).map_err(loi("GetSize"))?;
    if r == 0 || c == 0 {
        return Err("WIC: ảnh rỗng".into());
    }
    if let Some(a) = thu_khi_giai_ma(&khung, r, c, co) {
        return Ok(a);
    }
    giai_ma_chung(f, &khung, r, c, co)
}

/// Multi-frame images: for ICO pick the largest frame, other types take the first frame.
/// Ảnh có nhiều khung: ICO chọn khung lớn nhất, loại khác lấy khung đầu.
unsafe fn chon_khung(bo: &IWICBitmapDecoder) -> Result<IWICBitmapFrameDecode, String> {
    let la_ico = bo.GetContainerFormat().map(|g| g == GUID_ContainerFormatIco).unwrap_or(false);
    let so = bo.GetFrameCount().unwrap_or(1);
    let mut chon = 0;
    if la_ico && so > 1 {
        let mut lon = 0u64;
        for i in 0..so {
            if let Ok(k) = bo.GetFrame(i) {
                let (mut r, mut c) = (0u32, 0u32);
                if k.GetSize(&mut r, &mut c).is_ok() && (r as u64 * c as u64) > lon {
                    lon = r as u64 * c as u64;
                    chon = i;
                }
            }
        }
    }
    bo.GetFrame(chon).map_err(loi("GetFrame"))
}

/// Fast path: the decoder scales down itself (JPEG 1/2, 1/4, 1/8). Returns None if not usable.
/// Đường nhanh: bộ giải mã tự thu nhỏ (JPEG 1/2, 1/4, 1/8). Trả None nếu không dùng được.
unsafe fn thu_khi_giai_ma(khung: &IWICBitmapFrameDecode, r: u32, c: u32, co: u32) -> Option<Anh> {
    let bd: IWICBitmapSourceTransform = khung.cast().ok()?;
    let (dr, dc) = co_dich(r, c, co);
    let (mut nr, mut nc) = (dr, dc);
    bd.GetClosestSize(&mut nr, &mut nc).ok()?;
    if nr < dr.min(r) || nc < dc.min(c) {
        // Nearest size smaller than the target: request double so no upscaling is needed.
        // Cỡ gần nhất nhỏ hơn đích: xin gấp đôi để khỏi phải phóng to.
        (nr, nc) = (dr * 2, dc * 2);
        bd.GetClosestSize(&mut nr, &mut nc).ok()?;
        if nr < dr.min(r) || nc < dc.min(c) {
            return None;
        }
    }
    if nr >= r {
        return None; // cannot downscale, leave it to the general path / không thu được, để đường chung làm
    }
    let mut dd: GUID = GUID_WICPixelFormat32bppRGBA;
    bd.GetClosestPixelFormat(&mut dd).ok()?;
    let so_byte = match dd {
        x if x == GUID_WICPixelFormat24bppBGR || x == GUID_WICPixelFormat24bppRGB => 3,
        x if x == GUID_WICPixelFormat32bppBGRA
            || x == GUID_WICPixelFormat32bppBGR
            || x == GUID_WICPixelFormat32bppRGBA => 4,
        _ => return None,
    };
    let buoc = nr * so_byte;
    let mut diem = vec![0u8; (buoc * nc) as usize];
    bd.CopyPixels(std::ptr::null(), nr, nc, &dd, WICBitmapTransformRotate0, buoc, &mut diem).ok()?;
    Some(Anh { rong: nr, cao: nc, rgba: ve_rgba(&diem, dd), nhan_san: false })
}

/// Convert 24/32-bit pixels (BGR, RGB, BGRA, BGRx, RGBA) to RGBA.
/// Đổi điểm ảnh 24/32 bit (BGR, RGB, BGRA, BGRx, RGBA) về RGBA.
fn ve_rgba(d: &[u8], dd: GUID) -> Vec<u8> {
    let mut ra = Vec::with_capacity(d.len() / 3 * 4 + 4);
    if dd == GUID_WICPixelFormat24bppBGR {
        d.chunks_exact(3).for_each(|p| ra.extend_from_slice(&[p[2], p[1], p[0], 255]));
    } else if dd == GUID_WICPixelFormat24bppRGB {
        d.chunks_exact(3).for_each(|p| ra.extend_from_slice(&[p[0], p[1], p[2], 255]));
    } else if dd == GUID_WICPixelFormat32bppBGRA {
        d.chunks_exact(4).for_each(|p| ra.extend_from_slice(&[p[2], p[1], p[0], p[3]]));
    } else if dd == GUID_WICPixelFormat32bppBGR {
        d.chunks_exact(4).for_each(|p| ra.extend_from_slice(&[p[2], p[1], p[0], 255]));
    } else {
        ra.extend_from_slice(d);
    }
    ra
}

/// General path: pre-shrink with WIC if the image is more than 4× the target, then convert to
/// PRGBA. The conversion comes last: the WIC scaler may hand back another byte order than its
/// source (32bppPRGBA in gives BGRA out on Windows 11), only the converter's output is sure.
/// Đường chung: thu sơ bộ bằng WIC nếu ảnh lớn hơn 4 lần đích, rồi đổi sang PRGBA. Bước đổi đặt
/// cuối: bộ thu của WIC có thể trả thứ tự byte khác nguồn (vào 32bppPRGBA ra BGRA trên Windows
/// 11), chỉ đầu ra của bộ đổi là chắc chắn.
unsafe fn giai_ma_chung(f: &IWICImagingFactory, khung: &IWICBitmapFrameDecode, r: u32, c: u32, co: u32) -> Result<Anh, String> {
    let mut nguon: IWICBitmapSource = khung.cast().map_err(loi("IWICBitmapSource"))?;
    let (mut nr, mut nc) = (r, c);
    if r.max(c) > co * 4 {
        let (sr, sc) = co_dich(r, c, co * 2);
        let thu = f.CreateBitmapScaler().map_err(loi("CreateBitmapScaler"))?;
        thu.Initialize(&nguon, sr, sc, WICBitmapInterpolationModeFant).map_err(loi("Scaler.Initialize"))?;
        nguon = thu.cast().map_err(loi("IWICBitmapSource"))?;
        (nr, nc) = (sr, sc);
    }
    let doi = f.CreateFormatConverter().map_err(loi("CreateFormatConverter"))?;
    doi.Initialize(&nguon, &GUID_WICPixelFormat32bppPRGBA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)
        .map_err(loi("FormatConverter.Initialize"))?;
    let mut diem = vec![0u8; (nr * nc * 4) as usize];
    doi.CopyPixels(std::ptr::null(), nr * 4, &mut diem).map_err(loi("CopyPixels"))?;
    Ok(Anh { rong: nr, cao: nc, rgba: diem, nhan_san: true })
}
