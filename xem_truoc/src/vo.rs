//! Get Windows' thumbnail via IShellItemImageFactory::GetImage (flag 0x8,
//! SIIGBF_THUMBNAILONLY: accept only real thumbnails, not icons).
//! Called on an STA thread. Taken from the phase 3 measurement code (do3\vong3\chuong_trinh\src\vo_windows.rs).
//! Lấy hình thu nhỏ của Windows qua IShellItemImageFactory::GetImage (cờ 0x8,
//! SIIGBF_THUMBNAILONLY: chỉ nhận hình thu nhỏ thật, không nhận biểu tượng).
//! Gọi trên luồng STA. Lấy từ mã đo pha 3 (do3\vong3\chuong_trinh\src\vo_windows.rs).
use crate::anh::Anh;
use std::path::Path;
use windows::core::HSTRING;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF};

/// GetImage flag: SIIGBF_THUMBNAILONLY.
/// Cờ GetImage: SIIGBF_THUMBNAILONLY.
pub(crate) const CO_CHI_HINH_THU_NHO: i32 = 0x8;

/// `Ok(None)` = Windows has no thumbnail for this file.
/// `Ok(None)` = Windows không có hình thu nhỏ cho tệp này.
pub(crate) fn lay_hinh(p: &Path, co: u32) -> Result<Option<Anh>, String> {
    let ten = HSTRING::from(p.as_os_str());
    unsafe {
        let nm: IShellItemImageFactory = SHCreateItemFromParsingName(&ten, None)
            .map_err(|e| format!("SHCreateItemFromParsingName 0x{:08X}", e.code().0))?;
        let hbm = match nm.GetImage(SIZE { cx: co as i32, cy: co as i32 }, SIIGBF(CO_CHI_HINH_THU_NHO)) {
            Ok(h) => h,
            Err(_) => return Ok(None),
        };
        let kq = chep_diem_anh(hbm);
        let _ = DeleteObject(hbm.into());
        kq.map(Some)
    }
}

/// Copy a 32-bit HBITMAP to top-down RGBA. All-zero alpha means the image
/// does not use alpha: reset it to 255. Otherwise treat it as premultiplied alpha (GDI style).
/// Chép HBITMAP 32 bit ra RGBA từ trên xuống. Alpha toàn 0 nghĩa là ảnh
/// không dùng alpha: đặt lại 255. Còn lại coi là alpha nhân sẵn (kiểu GDI).
unsafe fn chep_diem_anh(hbm: HBITMAP) -> Result<Anh, String> {
    let mut bm = BITMAP::default();
    if GetObjectW(hbm.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _)) == 0 {
        return Err("GetObjectW".into());
    }
    let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
    if w <= 0 || h <= 0 {
        return Err("HBITMAP rỗng".into());
    }
    let mut bi = BITMAPINFO::default();
    bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bi.bmiHeader.biWidth = w;
    bi.bmiHeader.biHeight = -h; // negative = top-down / âm = từ trên xuống
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    bi.bmiHeader.biCompression = BI_RGB.0;
    let mut d = vec![0u8; (w * h * 4) as usize];
    let dc = CreateCompatibleDC(None);
    let dong = GetDIBits(dc, hbm, 0, h as u32, Some(d.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
    let _ = DeleteDC(dc);
    if dong != h {
        return Err(format!("GetDIBits trả {dong} dòng, cần {h}"));
    }
    let co_alpha = d.chunks_exact(4).any(|p| p[3] != 0);
    for p in d.chunks_exact_mut(4) {
        p.swap(0, 2); // BGRA → RGBA
        if !co_alpha {
            p[3] = 255;
        }
    }
    Ok(Anh { rong: w as u32, cao: h as u32, rgba: d, nhan_san: co_alpha })
}
