//! PDF first-page thumbnail via Windows.Data.Pdf (WinRT built into Windows).
//! Call sequence taken from the phase 3 measurement code (do3\vong3\chuong_trinh\src\bin\pdf_san.rs):
//! StorageFile → PdfDocument → GetPage(0) → RenderWithOptionsToStreamAsync
//! into an in-memory stream (PNG image), then decode that PNG with WIC.
//! Only called on ONE dedicated MTA thread: phase 3 measurements showed multiple threads are not faster.
//! Hình trang đầu PDF bằng Windows.Data.Pdf (WinRT có sẵn trong Windows).
//! Cách gọi lấy từ mã đo pha 3 (do3\vong3\chuong_trinh\src\bin\pdf_san.rs):
//! StorageFile → PdfDocument → GetPage(0) → RenderWithOptionsToStreamAsync
//! vào luồng bộ nhớ (ảnh PNG), rồi giải mã PNG đó bằng WIC.
//! Chỉ gọi trên MỘT luồng MTA riêng: đo pha 3 cho thấy gọi nhiều luồng không nhanh hơn.
use crate::anh::{co_dich, Anh};
use std::path::Path;
use windows::core::HSTRING;
use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Storage::StorageFile;
use windows::Storage::Streams::InMemoryRandomAccessStream;
use windows::Win32::System::Com::IStream;
use windows::Win32::System::WinRT::CreateStreamOverRandomAccessStream;

/// Render the first page with the long side equal to `co`. Errors (corrupt file, password protected...) return Err.
/// Dựng trang đầu, cạnh dài bằng `co`. Lỗi (tệp hỏng, có mật khẩu...) trả Err.
pub(crate) fn tao_hinh(p: &Path, co: u32) -> Result<Anh, String> {
    ve_trang(&mo(p)?, 0, |_, _| co)
}

fn loi_pdf(e: windows::core::Error) -> String {
    format!("Windows.Data.Pdf 0x{:08X} {}", e.code().0, e.message())
}

/// Opens a PDF. / Mở một tệp PDF.
pub(crate) fn mo(p: &Path) -> Result<PdfDocument, String> {
    let mo = || -> windows::core::Result<PdfDocument> {
        let tep = StorageFile::GetFileFromPathAsync(&HSTRING::from(p.as_os_str()))?.get()?;
        PdfDocument::LoadFromFileAsync(&tep)?.get()
    };
    mo().map_err(loi_pdf)
}

/// Opens a PDF from a copy in memory, so the file is not held open while its pages are viewed.
/// Mở PDF từ bản chép trong bộ nhớ, để không giữ tệp trong lúc xem các trang.
pub(crate) fn mo_bo_nho(p: &Path) -> Result<PdfDocument, String> {
    use windows::Storage::Streams::DataWriter;
    let d = std::fs::read(p).map_err(|e| e.to_string())?;
    let mo = || -> windows::core::Result<PdfDocument> {
        let luong = InMemoryRandomAccessStream::new()?;
        let ghi = DataWriter::CreateDataWriter(&luong)?;
        ghi.WriteBytes(&d)?;
        ghi.StoreAsync()?.get()?;
        ghi.DetachStream()?;
        luong.Seek(0)?;
        PdfDocument::LoadFromStreamAsync(&luong)?.get()
    };
    mo().map_err(loi_pdf)
}

/// Renders page `i` (0-based); `co` gives the long side in pixels from the page size.
/// Dựng trang `i` (đếm từ 0); `co` cho cạnh dài theo điểm ảnh từ cỡ trang.
pub(crate) fn ve_trang(d: &PdfDocument, i: u32, co: impl Fn(f32, f32) -> u32) -> Result<Anh, String> {
    tao(d, i, co).map_err(loi_pdf)?.map(Anh::vien_giay)
}

fn tao(tai_lieu: &PdfDocument, i: u32, co: impl Fn(f32, f32) -> u32) -> windows::core::Result<Result<Anh, String>> {
    let trang = tai_lieu.GetPage(i)?;
    let kich = trang.Size()?;
    let co = co(kich.Width, kich.Height);
    let (r, c) = co_dich(kich.Width.round().max(1.0) as u32, kich.Height.round().max(1.0) as u32, co);
    let tuy = PdfPageRenderOptions::new()?;
    tuy.SetDestinationWidth(r)?;
    tuy.SetDestinationHeight(c)?;
    let luong = InMemoryRandomAccessStream::new()?;
    trang.RenderWithOptionsToStreamAsync(&luong, &tuy)?.get()?;
    luong.Seek(0)?;
    let istream: IStream = unsafe { CreateStreamOverRandomAccessStream(&luong)? };
    Ok(crate::wic::giai_ma_istream(&istream, co))
}
