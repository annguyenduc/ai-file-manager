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
    tao(p, co).map_err(|e| format!("Windows.Data.Pdf 0x{:08X} {}", e.code().0, e.message()))?
}

fn tao(p: &Path, co: u32) -> windows::core::Result<Result<Anh, String>> {
    let tep = StorageFile::GetFileFromPathAsync(&HSTRING::from(p.as_os_str()))?.get()?;
    let tai_lieu = PdfDocument::LoadFromFileAsync(&tep)?.get()?;
    let trang = tai_lieu.GetPage(0)?;
    let kich = trang.Size()?;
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
