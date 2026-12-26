//! Asks Windows for icons by file type and converts HICON to RGBA pixels.
//! Can run on a background thread (that thread must call CoInitializeEx first).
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

/// Icon for a fake name carrying the right extension (`duoi` empty: file without
/// extension). The USEFILEATTRIBUTES flag means Windows does not touch the disk.
/// Biểu tượng cho một tên giả mang đúng đuôi tệp (`duoi` trống: tệp không
/// đuôi). Cờ USEFILEATTRIBUTES nghĩa là Windows không chạm tới đĩa.
pub fn lay(duoi: &str, la_thu_muc: bool, lon: bool) -> Option<DiemAnh> {
    let ten_gia = if la_thu_muc || duoi.is_empty() { "a".to_string() } else { format!("a.{duoi}") };
    let ten_rong: Vec<u16> = ten_gia.encode_utf16().chain(std::iter::once(0)).collect();
    let thuoc_tinh = if la_thu_muc { FILE_ATTRIBUTE_DIRECTORY } else { FILE_ATTRIBUTE_NORMAL };
    let co = if lon { SHGFI_LARGEICON } else { SHGFI_SMALLICON };
    // SAFETY: SHFILEINFOW is all numbers and arrays so zeroing is valid; the string is NUL-terminated.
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
    // SAFETY: the HICON was issued by SHGetFileInfoW, we own it and destroy it exactly once.
    // SAFETY: HICON do SHGetFileInfoW cấp, ta sở hữu và huỷ đúng một lần.
    unsafe { DestroyIcon(hicon) };
    diem
}

/// Reads the 32-bit BGRA pixels of a bitmap (top-down).
///
/// SAFETY: `bitmap` must be a valid HBITMAP.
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

/// Converts an HICON to RGBA pixels (straight alpha).
/// Chuyển HICON thành điểm ảnh RGBA (alpha thẳng).
fn diem_anh(hicon: HICON) -> Option<DiemAnh> {
    // SAFETY: `hicon` is valid; the bitmaps GetIconInfo issues are deleted at the end of the function.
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
            // Old icons have no alpha channel: take transparency from the mask.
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

/// What to ask Windows the icon of.
/// Hỏi Windows biểu tượng của cái gì.
pub enum NguonBieuTuong<'a> {
    /// By extension only (no disk access): every `.docx` gets the same icon.
    /// Chỉ theo đuôi (không chạm đĩa): mọi `.docx` cùng một biểu tượng.
    Duoi { duoi: &'a str, la_thu_muc: bool },
    /// The real item: its own icon (`.exe`, `.lnk`, `.ico`, customized folders, drives) and
    /// its overlays (shortcut arrow, OneDrive / cloud status, shared, locked), like File Explorer.
    /// Mục thật: biểu tượng riêng của nó (`.exe`, `.lnk`, `.ico`, thư mục tuỳ biến, ổ đĩa) và
    /// lớp phủ (mũi tên lối tắt, trạng thái OneDrive / đám mây, chia sẻ, khoá), như File Explorer.
    Duong(&'a std::path::Path),
}

/// Index, in the system image list, of the icon Windows gives a known folder (Downloads, Documents…).
/// Asked when Windows answers with the plain folder icon: a known folder moved to another drive has
/// no icon of its own there once it lost its "customized" attribute (desktop.ini is then ignored).
/// Chỉ số, trong danh sách hình của hệ thống, của biểu tượng Windows dành cho một thư mục quen (Tải
/// về, Tài liệu…). Hỏi khi Windows trả về biểu tượng thư mục thường: thư mục quen dời sang ổ khác
/// không còn biểu tượng riêng khi nó mất thuộc tính "tuỳ biến" (desktop.ini lúc ấy bị bỏ qua).
fn hinh_thu_muc_quen(duong: &std::path::Path) -> Option<i32> {
    use loi::he_thong::{khoa_loi_tat, thu_muc_quen_thuoc, BieuTuongLoiTat as B};
    let khoa = khoa_loi_tat(duong);
    // The icon numbers of FolderDescriptions in the registry.
    // Số biểu tượng ở FolderDescriptions trong registry.
    let so = match thu_muc_quen_thuoc().into_iter().find(|l| khoa_loi_tat(&l.duong_dan) == khoa)?.bieu_tuong {
        B::ManHinhNen => -183,
        B::TaiVe => -184,
        B::TaiLieu => -112,
        B::Anh => -113,
        B::Nhac => -108,
        B::Video => -189,
        _ => return None,
    };
    let goc = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let tep = windows::core::HSTRING::from(format!(r"{goc}\System32\imageres.dll"));
    // SAFETY: the path is a NUL-terminated string that outlives the call.
    // SAFETY: đường dẫn là chuỗi kết thúc bằng 0, sống lâu hơn lời gọi.
    let i = unsafe { windows::Win32::UI::Shell::Shell_GetCachedImageIndexW(&tep, so, 0) };
    (i >= 0).then_some(i)
}

/// Index of the plain folder icon in the system image list.
/// Chỉ số của biểu tượng thư mục thường trong danh sách hình của hệ thống.
fn hinh_thu_muc_thuong() -> Option<i32> {
    use windows_sys::Win32::UI::Shell::SHGFI_SYSICONINDEX;
    let ten: Vec<u16> = "a\0".encode_utf16().collect();
    // SAFETY: SHFILEINFOW is all numbers and arrays so zeroing is valid; the string is NUL-terminated.
    // SAFETY: SHFILEINFOW toàn số và mảng nên để 0 là hợp lệ; chuỗi kết thúc bằng 0.
    unsafe {
        let mut tt: SHFILEINFOW = std::mem::zeroed();
        let ok = SHGetFileInfoW(ten.as_ptr(), FILE_ATTRIBUTE_DIRECTORY, &mut tt, std::mem::size_of::<SHFILEINFOW>() as u32, SHGFI_SYSICONINDEX | SHGFI_USEFILEATTRIBUTES);
        (ok != 0).then_some(tt.iIcon & 0x00FF_FFFF)
    }
}

/// System image list icon (the same images File Explorer draws), with overlays for real items.
/// `lon` = false: small list icon (SHIL_SMALL, already scaled to the system DPI);
/// `lon` = true: taken from the 256 list (SHIL_JUMBO) and shrunk to `px_lon` pixels, or from
/// the 48 list when the item has no real large image (old icons sit small in a corner of the 256 list).
/// Biểu tượng trong danh sách hình của hệ thống (đúng hình File Explorer vẽ), kèm lớp phủ với mục thật.
/// `lon` = false: biểu tượng nhỏ của danh sách (SHIL_SMALL, đã theo DPI hệ thống);
/// `lon` = true: lấy từ danh sách 256 (SHIL_JUMBO) rồi thu về `px_lon` điểm ảnh, hoặc từ danh sách
/// 48 khi mục không có hình lớn thật (biểu tượng cũ nằm nhỏ ở góc danh sách 256).
pub fn lay_he_thong(nguon: NguonBieuTuong, lon: bool, px_lon: u32) -> Option<DiemAnh> {
    use windows::Win32::UI::Controls::IImageList;
    use windows::Win32::UI::Shell::{SHGetImageList, SHIL_EXTRALARGE, SHIL_JUMBO, SHIL_SMALL};
    use windows_sys::Win32::UI::Shell::{SHGFI_OVERLAYINDEX, SHGFI_SYSICONINDEX};
    let duong_that = match &nguon {
        NguonBieuTuong::Duong(d) => Some(*d),
        _ => None,
    };
    let (ten_rong, thuoc_tinh, co): (Vec<u16>, u32, u32) = match nguon {
        NguonBieuTuong::Duoi { duoi, la_thu_muc } => {
            let ten_gia = if la_thu_muc || duoi.is_empty() { "a".to_string() } else { format!("a.{duoi}") };
            (
                ten_gia.encode_utf16().chain(std::iter::once(0)).collect(),
                if la_thu_muc { FILE_ATTRIBUTE_DIRECTORY } else { FILE_ATTRIBUTE_NORMAL },
                SHGFI_SYSICONINDEX | SHGFI_USEFILEATTRIBUTES,
            )
        }
        NguonBieuTuong::Duong(duong) => {
            use std::os::windows::ffi::OsStrExt;
            (
                duong.as_os_str().encode_wide().chain(std::iter::once(0)).collect(),
                0,
                // SHGFI_OVERLAYINDEX only works together with SHGFI_ICON (the HICON is destroyed right after).
                // SHGFI_OVERLAYINDEX chỉ chạy khi có SHGFI_ICON (HICON bị huỷ ngay sau đó).
                SHGFI_SYSICONINDEX | SHGFI_OVERLAYINDEX | SHGFI_ICON | SHGFI_SMALLICON,
            )
        }
    };
    // SAFETY: SHFILEINFOW is all numbers and arrays so zeroing is valid; the string is NUL-terminated.
    // SAFETY: SHFILEINFOW toàn số và mảng nên để 0 là hợp lệ; chuỗi kết thúc bằng 0.
    // Virtual shell locations ("::{CLSID}": Home, This PC, Recycle Bin, Network, Libraries) have no
    // file path: Windows is asked by item id list instead.
    // Vị trí ảo của shell ("::{CLSID}": Trang chủ, Máy này, Thùng rác, Mạng, Thư viện) không có
    // đường dẫn tệp: hỏi Windows bằng danh sách định danh mục.
    let la_ao = matches!(&nguon, NguonBieuTuong::Duong(d) if d.as_os_str().to_string_lossy().starts_with("::"));
    // SAFETY: SHFILEINFOW is all numbers and arrays so zeroing is valid; the string is NUL-terminated;
    // the id list from ILCreateFromPathW is freed once with ILFree.
    // SAFETY: SHFILEINFOW toàn số và mảng nên để 0 là hợp lệ; chuỗi kết thúc bằng 0; danh sách định
    // danh từ ILCreateFromPathW được thả đúng một lần bằng ILFree.
    let chi_so = unsafe {
        let mut thong_tin: SHFILEINFOW = std::mem::zeroed();
        let co_thong_tin = std::mem::size_of::<SHFILEINFOW>() as u32;
        let ok = if la_ao {
            use windows::Win32::UI::Shell::{ILCreateFromPathW, ILFree};
            // A phone's path is the app's own: its id list was kept when it was listed.
            // Đường dẫn của điện thoại là của riêng ứng dụng: danh sách định danh đã giữ lúc liệt kê.
            if let Some(d) = duong_that.filter(|d| crate::thiet_bi::la(d)) {
                let id = crate::thiet_bi::pidl(d)?;
                let ok = SHGetFileInfoW(id.as_ptr() as *const u16, 0, &mut thong_tin, co_thong_tin, co | windows_sys::Win32::UI::Shell::SHGFI_PIDL);
                if !thong_tin.hIcon.is_null() {
                    DestroyIcon(thong_tin.hIcon);
                    thong_tin.hIcon = std::ptr::null_mut();
                }
                ok
            } else {
            let id = ILCreateFromPathW(windows::core::PCWSTR(ten_rong.as_ptr()));
            if id.is_null() {
                return None;
            }
            let ok = SHGetFileInfoW(id as *const u16, 0, &mut thong_tin, co_thong_tin, co | windows_sys::Win32::UI::Shell::SHGFI_PIDL);
            ILFree(Some(id));
            ok
            }
        } else {
            SHGetFileInfoW(ten_rong.as_ptr(), thuoc_tinh, &mut thong_tin, co_thong_tin, co)
        };
        if !thong_tin.hIcon.is_null() {
            DestroyIcon(thong_tin.hIcon);
        }
        if ok == 0 {
            return None;
        }
        thong_tin.iIcon
    };
    // Low 24 bits: image index; high 8 bits: overlay index (SHGFI_OVERLAYINDEX), drawn with INDEXTOOVERLAYMASK.
    // 24 bit thấp: chỉ số hình; 8 bit cao: chỉ số lớp phủ (SHGFI_OVERLAYINDEX), vẽ bằng INDEXTOOVERLAYMASK.
    let mut hinh = chi_so & 0x00FF_FFFF;
    if let Some(d) = duong_that.filter(|_| Some(hinh) == hinh_thu_muc_thuong()) {
        hinh = hinh_thu_muc_quen(d).unwrap_or(hinh);
    }
    let phu = ((chi_so as u32) >> 24) & 0xFF;
    const ILD_TRANSPARENT: u32 = 0x1;
    let ve = |danh_sach: u32| -> Option<DiemAnh> {
        // SAFETY: COM is initialized on this thread (STA); the HICON from GetIcon is ours and destroyed once.
        // SAFETY: COM đã khởi tạo trên luồng này (STA); HICON từ GetIcon là của ta và huỷ đúng một lần.
        unsafe {
            let ds: IImageList = SHGetImageList(danh_sach as i32).ok()?;
            let hicon = ds.GetIcon(hinh, ILD_TRANSPARENT | (phu << 8)).ok()?;
            let hicon = hicon.0 as HICON;
            let diem = diem_anh(hicon);
            DestroyIcon(hicon);
            diem
        }
    };
    if !lon {
        return ve(SHIL_SMALL);
    }
    // The 256 list; an item without a real large image sits small in its top-left corner: cut to the
    // content so it fills the tile (slightly soft rather than a dot in the corner), then fit to px_lon.
    // Danh sách 256; mục không có hình lớn thật nằm nhỏ ở góc trên trái: cắt sát nội dung để phủ ô
    // (hơi mềm còn hơn một chấm ở góc), rồi đưa về px_lon.
    let to = ve(SHIL_JUMBO).or_else(|| ve(SHIL_EXTRALARGE))?;
    let (trai, tren, phai, duoi) = khung_noi_dung(&to);
    let canh = phai.saturating_sub(trai).max(duoi.saturating_sub(tren));
    let to = if canh > 0 && canh * 2 < to.width() { cat_vuong(&to, trai, tren, canh) } else { to };
    Some(if to.width() > px_lon {
        thu_nho(&to, px_lon)
    } else if to.width() < px_lon {
        phong_to(&to, px_lon)
    } else {
        to
    })
}

/// Square crop starting at (x, y) with side `canh` (clamped to the image).
/// Cắt một hình vuông bắt đầu tại (x, y) cạnh `canh` (giới hạn trong hình).
fn cat_vuong(anh: &DiemAnh, x: u32, y: u32, canh: u32) -> DiemAnh {
    let (rong, cao) = (anh.width(), anh.height());
    let canh = canh.min(rong - x.min(rong)).min(cao - y.min(cao)).max(1);
    let mut ra = DiemAnh::new(canh, canh);
    let nguon = anh.as_slice();
    for (i, dich) in ra.make_mut_slice().iter_mut().enumerate() {
        let (cx, cy) = (x + i as u32 % canh, y + i as u32 / canh);
        if cx < rong && cy < cao {
            *dich = nguon[(cy * rong + cx) as usize];
        }
    }
    ra
}

/// Enlarges a small image to `co` pixels (bilinear on premultiplied alpha), for icons that only exist small.
/// Phóng một hình nhỏ lên `co` điểm ảnh (song tuyến trên alpha nhân sẵn), cho biểu tượng chỉ có cỡ nhỏ.
pub fn phong_to(anh: &DiemAnh, co: u32) -> DiemAnh {
    let (rong, cao) = (anh.width(), anh.height());
    if rong == 0 || cao == 0 || co <= rong.max(cao) {
        return anh.clone();
    }
    let ti_le = co as f32 / rong.max(cao) as f32;
    let (moi_r, moi_c) = (((rong as f32 * ti_le).round() as u32).max(1), ((cao as f32 * ti_le).round() as u32).max(1));
    let nguon = anh.as_slice();
    let lay = |x: i32, y: i32| -> [f32; 4] {
        let p = nguon[(y.clamp(0, cao as i32 - 1) as u32 * rong + x.clamp(0, rong as i32 - 1) as u32) as usize];
        let a = p.a as f32 / 255.0;
        [p.r as f32 * a, p.g as f32 * a, p.b as f32 * a, p.a as f32]
    };
    let mut ra = DiemAnh::new(moi_r, moi_c);
    for (i, dich) in ra.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (i as u32 % moi_r, i as u32 / moi_r);
        let fx = (x as f32 + 0.5) / ti_le - 0.5;
        let fy = (y as f32 + 0.5) / ti_le - 0.5;
        let (x0, y0) = (fx.floor() as i32, fy.floor() as i32);
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let (a, b, c, d) = (lay(x0, y0), lay(x0 + 1, y0), lay(x0, y0 + 1), lay(x0 + 1, y0 + 1));
        let mut k = [0f32; 4];
        for j in 0..4 {
            k[j] = (a[j] * (1.0 - tx) + b[j] * tx) * (1.0 - ty) + (c[j] * (1.0 - tx) + d[j] * tx) * ty;
        }
        if k[3] > 0.0 {
            let al = k[3] / 255.0;
            *dich = Rgba8Pixel {
                r: (k[0] / al).round().min(255.0) as u8,
                g: (k[1] / al).round().min(255.0) as u8,
                b: (k[2] / al).round().min(255.0) as u8,
                a: k[3].round().min(255.0) as u8,
            };
        }
    }
    ra
}

/// Bounding box (left, top, right, bottom; exclusive) of the non-transparent pixels.
/// Khung bao (trái, trên, phải, dưới; không gồm biên) của các điểm ảnh không trong suốt.
fn khung_noi_dung(anh: &DiemAnh) -> (u32, u32, u32, u32) {
    let (rong, cao) = (anh.width(), anh.height());
    let (mut trai, mut tren, mut phai, mut duoi) = (rong, cao, 0, 0);
    for (i, p) in anh.as_slice().iter().enumerate() {
        if p.a > 8 {
            let (x, y) = (i as u32 % rong, i as u32 / rong);
            trai = trai.min(x);
            tren = tren.min(y);
            phai = phai.max(x + 1);
            duoi = duoi.max(y + 1);
        }
    }
    (trai, tren, phai, duoi)
}

/// Shrinks a square image to `co` pixels by area averaging on premultiplied alpha (no dark fringes).
/// Thu nhỏ một hình vuông về `co` điểm ảnh bằng trung bình vùng trên alpha nhân sẵn (không viền tối).
pub fn thu_nho(anh: &DiemAnh, co: u32) -> DiemAnh {
    let (rong, cao) = (anh.width(), anh.height());
    if co == 0 || (rong <= co && cao <= co) {
        return anh.clone();
    }
    let ti_le = rong.max(cao) as f32 / co as f32;
    let (moi_r, moi_c) = (((rong as f32 / ti_le).round() as u32).max(1), ((cao as f32 / ti_le).round() as u32).max(1));
    let nguon = anh.as_slice();
    let mut ra = DiemAnh::new(moi_r, moi_c);
    for (i, dich) in ra.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (i as u32 % moi_r, i as u32 / moi_r);
        let (x0, x1) = ((x as f32 * ti_le) as u32, (((x + 1) as f32 * ti_le).ceil() as u32).min(rong));
        let (y0, y1) = ((y as f32 * ti_le) as u32, (((y + 1) as f32 * ti_le).ceil() as u32).min(cao));
        let (mut r, mut g, mut b, mut a, mut n) = (0f32, 0f32, 0f32, 0f32, 0f32);
        for yy in y0..y1 {
            for xx in x0..x1 {
                let p = nguon[(yy * rong + xx) as usize];
                let al = p.a as f32 / 255.0;
                r += p.r as f32 * al;
                g += p.g as f32 * al;
                b += p.b as f32 * al;
                a += p.a as f32;
                n += 1.0;
            }
        }
        if n > 0.0 && a > 0.0 {
            let al = a / 255.0;
            *dich = Rgba8Pixel {
                r: (r / al).round().min(255.0) as u8,
                g: (g / al).round().min(255.0) as u8,
                b: (b / al).round().min(255.0) as u8,
                a: (a / n).round().min(255.0) as u8,
            };
        }
    }
    ra
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn thu_nho_giu_mau_va_trong_suot() {
        let mut anh = DiemAnh::new(4, 4);
        for (i, p) in anh.make_mut_slice().iter_mut().enumerate() {
            // Left half opaque red, right half fully transparent black.
            // Nửa trái đỏ đặc, nửa phải đen trong suốt hẳn.
            *p = if i % 4 < 2 { Rgba8Pixel { r: 255, g: 0, b: 0, a: 255 } } else { Rgba8Pixel { r: 0, g: 0, b: 0, a: 0 } };
        }
        let nho = thu_nho(&anh, 2);
        assert_eq!((nho.width(), nho.height()), (2, 2));
        let s = nho.as_slice();
        assert_eq!(s[0], Rgba8Pixel { r: 255, g: 0, b: 0, a: 255 });
        assert_eq!(s[1].a, 0);
        assert_eq!(khung_noi_dung(&anh), (0, 0, 2, 4));
    }
}
