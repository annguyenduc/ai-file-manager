//! Hỏi Windows biểu tượng theo loại tệp và chuyển HICON ra điểm ảnh RGBA.
//! Chạy được trên luồng nền (luồng đó phải gọi CoInitializeEx trước).

use slint::{Rgba8Pixel, SharedPixelBuffer};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS,
};
use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL};
use windows_sys::Win32::UI::Shell::{
    SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_SMALLICON, SHGFI_USEFILEATTRIBUTES,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

pub type DiemAnh = SharedPixelBuffer<Rgba8Pixel>;

/// Biểu tượng cho một tên giả mang đúng đuôi tệp (`duoi` trống: tệp không
/// đuôi). Cờ USEFILEATTRIBUTES nghĩa là Windows không chạm tới đĩa.
pub fn lay(duoi: &str, la_thu_muc: bool, lon: bool) -> Option<DiemAnh> {
    let ten_gia = if la_thu_muc || duoi.is_empty() { "a".to_string() } else { format!("a.{duoi}") };
    let ten_rong: Vec<u16> = ten_gia.encode_utf16().chain(std::iter::once(0)).collect();
    let thuoc_tinh = if la_thu_muc { FILE_ATTRIBUTE_DIRECTORY } else { FILE_ATTRIBUTE_NORMAL };
    let co = if lon { SHGFI_LARGEICON } else { SHGFI_SMALLICON };
    // SAFETY: SHFILEINFOW toàn số và mảng nên để 0 là hợp lệ; chuỗi kết thúc bằng 0.
    let hicon = unsafe {
        let mut thong_tin: SHFILEINFOW = std::mem::zeroed();
        let ok = SHGetFileInfoW(
            ten_rong.as_ptr(),
            thuoc_tinh,
            &mut thong_tin,
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | co | SHGFI_USEFILEATTRIBUTES,
        );
        if ok == 0 || thong_tin.hIcon.is_null() {
            return None;
        }
        thong_tin.hIcon
    };
    let diem = diem_anh(hicon);
    // SAFETY: HICON do SHGetFileInfoW cấp, ta sở hữu và huỷ đúng một lần.
    unsafe { DestroyIcon(hicon) };
    diem
}

/// Đọc các điểm ảnh 32 bit BGRA của một bitmap (từ trên xuống).
///
/// SAFETY: `bitmap` phải là HBITMAP hợp lệ.
unsafe fn doc_bitmap(bitmap: *mut core::ffi::c_void, rong: i32, cao: i32) -> Option<Vec<u8>> {
    let dc = CreateCompatibleDC(std::ptr::null_mut());
    if dc.is_null() {
        return None;
    }
    let mut thong_tin: BITMAPINFO = std::mem::zeroed();
    thong_tin.bmiHeader = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: rong,
        biHeight: -cao,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        ..std::mem::zeroed()
    };
    let mut diem = vec![0u8; (rong * cao * 4) as usize];
    let so_dong = GetDIBits(dc, bitmap, 0, cao as u32, diem.as_mut_ptr() as *mut _, &mut thong_tin, DIB_RGB_COLORS);
    DeleteDC(dc);
    (so_dong == cao).then_some(diem)
}

/// Chuyển HICON thành điểm ảnh RGBA (alpha thẳng).
fn diem_anh(hicon: HICON) -> Option<DiemAnh> {
    // SAFETY: `hicon` hợp lệ; các bitmap GetIconInfo cấp được xoá ở cuối hàm.
    unsafe {
        let mut icon: ICONINFO = std::mem::zeroed();
        if GetIconInfo(hicon, &mut icon) == 0 {
            return None;
        }
        let ket_qua = (|| {
            if icon.hbmColor.is_null() {
                return None;
            }
            let mut bm: BITMAP = std::mem::zeroed();
            if GetObjectW(icon.hbmColor, std::mem::size_of::<BITMAP>() as i32, &mut bm as *mut _ as *mut _) == 0 {
                return None;
            }
            let (rong, cao) = (bm.bmWidth, bm.bmHeight);
            if rong <= 0 || cao <= 0 || rong > 256 || cao > 256 {
                return None;
            }
            let mut mau = doc_bitmap(icon.hbmColor, rong, cao)?;
            // Biểu tượng cũ không có kênh alpha: lấy độ trong suốt từ mặt nạ.
            if mau.chunks_exact(4).all(|p| p[3] == 0) {
                let mat_na = if icon.hbmMask.is_null() { None } else { doc_bitmap(icon.hbmMask, rong, cao) };
                for (i, p) in mau.chunks_exact_mut(4).enumerate() {
                    let trong = mat_na.as_ref().is_some_and(|m| m[i * 4] != 0);
                    p[3] = if trong { 0 } else { 255 };
                }
            }
            let mut dem = DiemAnh::new(rong as u32, cao as u32);
            for (dich, p) in dem.make_mut_slice().iter_mut().zip(mau.chunks_exact(4)) {
                *dich = Rgba8Pixel { r: p[2], g: p[1], b: p[0], a: p[3] };
            }
            Some(dem)
        })();
        if !icon.hbmColor.is_null() {
            DeleteObject(icon.hbmColor);
        }
        if !icon.hbmMask.is_null() {
            DeleteObject(icon.hbmMask);
        }
        ket_qua
    }
}
