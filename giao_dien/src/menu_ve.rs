//! Draws the context menu (Windows Win32 menu) in the app's style:
//! surface-color background, Segoe UI Variable text at button size, rounded hover items, thin separators,
//! check marks and submenu arrows from the icon font, like the app's popup menus
//! (TamNoi / MucXem in ui/thanh_lenh.slint).
//!
//! How: before the menu (or a submenu) shows, turn the plain text items into owner-drawn
//! items (MFT_OWNERDRAW), keeping the strings (screen readers, mnemonics) and command ids. Items with
//! `dwItemData` equal to 0 get our marker written there; items that already carry Windows data (the "New"
//! submenu) keep their data, recognized by the (command id, data) pair. Items that an extension
//! draws itself (MFT_OWNERDRAW, HBMMENU_CALLBACK) are left to it (draw messages are still forwarded
//! to IContextMenu3 as before).
//! Vẽ bảng chọn chuột phải (bảng chọn Win32 của Windows) theo giao diện của ứng dụng:
//! nền màu mặt, chữ Segoe UI Variable cỡ nút, mục di chuột bo góc, vạch ngăn mảnh, dấu
//! chọn và mũi tên bảng con bằng phông biểu tượng, như các bảng chọn bật lên của ứng dụng
//! (TamNoi / MucXem trong ui/thanh_lenh.slint).
//!
//! Cách làm: trước khi bảng chọn (hay bảng con) hiện, đổi các mục chữ thường thành mục tự
//! vẽ (MFT_OWNERDRAW), giữ nguyên chuỗi (trình đọc màn hình, chữ tắt) và mã lệnh. Mục có
//! `dwItemData` bằng 0 thì ghi dấu của ta vào đó; mục đã mang dữ liệu của Windows (bảng con
//! "Mới") thì giữ nguyên dữ liệu, nhận ra bằng cặp (mã lệnh, dữ liệu). Mục mà phần mở rộng
//! tự vẽ (MFT_OWNERDRAW, HBMMENU_CALLBACK) thì để nguyên cho nó (thông điệp vẽ vẫn chuyển
//! cho IContextMenu3 như cũ).

use std::cell::RefCell;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{HBRUSH, HFONT};
use windows_sys::Win32::UI::WindowsAndMessaging::HMENU;

/// Marks the `dwItemData` of items we draw (the high bits cannot be a valid pointer).
/// Đánh dấu `dwItemData` của mục do ta vẽ (bit cao không thể là con trỏ hợp lệ).
const DAU: usize = 0x7154_0000_0000_0000;
const MAT_NA: usize = 0xffff_0000_0000_0000;

/// Colors (COLORREF) taken from the app's Token.
/// Màu (COLORREF) lấy từ Token của ứng dụng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MauMenu {
    pub mat: u32,
    pub ro: u32,
    pub chu: u32,
    pub chu_3: u32,
    pub vien: u32,
    pub nhan: u32,
}

/// slint::Color → COLORREF (0x00BBGGRR).
pub fn mau_win(c: slint::Color) -> u32 {
    u32::from(c.red()) | u32::from(c.green()) << 8 | u32::from(c.blue()) << 16
}

/// Blends `tren` (opacity `a`) over `duoi`, giving a solid color.
/// Trộn `tren` (độ đục `a`) lên `duoi`, ra màu đặc.
pub fn tron(duoi: u32, tren: u32, a: f32) -> u32 {
    let kenh = |m: u32, dich: u32| ((m >> dich) & 0xff) as f32;
    let mut ra = 0;
    for dich in [0, 8, 16] {
        let v = kenh(duoi, dich) + (kenh(tren, dich) - kenh(duoi, dich)) * a;
        ra |= (v.round().clamp(0.0, 255.0) as u32) << dich;
    }
    ra
}

/// Strips mnemonic markers: "&Mở" → "Mở", "A && B" → "A & B".
/// Bỏ dấu chữ tắt: "&Mở" → "Mở", "A && B" → "A & B".
pub fn bo_and(s: &str) -> String {
    let mut ra = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '&' {
            if it.peek() == Some(&'&') {
                ra.push('&');
                it.next();
            }
            continue;
        }
        ra.push(c);
    }
    ra
}

/// The label's mnemonic (the character after a single "&"), lowercase.
/// Chữ tắt của nhãn (ký tự sau "&" đơn), viết thường.
pub fn chu_tat(s: &str) -> Option<char> {
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '&' {
            match it.next() {
                Some('&') => continue,
                Some(k) => return k.to_lowercase().next(),
                None => return None,
            }
        }
    }
    None
}

/// Item sizes (logical points), multiplied by the DPI scale when drawing.
/// Kích thước (điểm lô-gíc) của mục, nhân tỉ lệ DPI khi vẽ.
const CAO_MUC: f32 = 28.0;
const CAO_VACH: f32 = 9.0;
const LE_NGOAI: f32 = 4.0; // k1: hovered item's inset from the menu edge / k1: mục di chuột cách mép bảng chọn
const LE_TRONG: f32 = 12.0; // k3
const O_BIEU_TUONG: f32 = 16.0;
const BO_GOC: f32 = 6.0;
const CO_CHU: f32 = 13.0; // co_nut
const CO_BT: f32 = 12.0; // co_bt_nho

struct Muc {
    /// Icon character (icon font) when the item has no Windows image.
    /// Ký tự biểu tượng (phông biểu tượng) khi mục không có hình của Windows.
    ky_hieu: Option<&'static str>,
    chu: String,
    phim: String,
    hinh: isize,
    vach: bool,
    con: bool,
}

struct Ve {
    ti_le: f32,
    mau: MauMenu,
    chu: HFONT,
    chu_dam: HFONT,
    bt: HFONT,
    bt_lon: HFONT,
    nen: HBRUSH,
    /// Underline mnemonics (when opened by keyboard, like Explorer); hidden when opened by mouse.
    /// Gạch chân chữ tắt (mở bằng bàn phím, như Explorer); mở bằng chuột thì ẩn.
    hien_and: bool,
    muc: Vec<Muc>,
    /// Items holding Windows data: (command id, data) → index in `muc`.
    /// Mục giữ dữ liệu của Windows: (mã lệnh, dữ liệu) → chỉ số trong `muc`.
    ngoai: std::collections::HashMap<(u32, usize), usize>,
}

impl Drop for Ve {
    fn drop(&mut self) {
        use windows_sys::Win32::Graphics::Gdi::DeleteObject;
        // SAFETY: the GDI objects are ours; the menu is closed.
        // SAFETY: các đối tượng GDI do ta tạo; bảng chọn đã đóng.
        unsafe {
            for h in [self.chu as isize, self.chu_dam as isize, self.bt as isize, self.bt_lon as isize, self.nen as isize] {
                if h != 0 {
                    DeleteObject(h as _);
                }
            }
        }
    }
}

thread_local! {
    static VE: RefCell<Option<Ve>> = const { RefCell::new(None) };
}

fn phong(ten: &str, cao: i32, dam: i32) -> HFONT {
    use windows_sys::Win32::Graphics::Gdi::{CreateFontW, CLEARTYPE_QUALITY, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, DEFAULT_PITCH};
    let ten: Vec<u16> = ten.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: the name is null-terminated.
    // SAFETY: tên kết thúc bằng 0.
    unsafe {
        CreateFontW(
            -cao,
            0,
            0,
            0,
            dam,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            DEFAULT_PITCH as u32,
            ten.as_ptr(),
        )
    }
}

/// Starts one menu opening: creates the fonts and background brush for the window's DPI.
/// Bắt đầu một lần mở bảng chọn: tạo phông, bút nền theo DPI của cửa sổ.
pub fn bat_dau(hwnd: isize, mau: MauMenu, phong_chu: &str, phong_bt: &str, hien_and: bool) {
    use windows_sys::Win32::Graphics::Gdi::CreateSolidBrush;
    use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
    // SAFETY: the app's window is alive.
    // SAFETY: cửa sổ của ứng dụng còn sống.
    let dpi = unsafe { GetDpiForWindow(hwnd as HWND) };
    let ti_le = if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 };
    let co = |v: f32| (v * ti_le).round() as i32;
    let ve = Ve {
        ti_le,
        mau,
        chu: phong(phong_chu, co(CO_CHU), 400),
        chu_dam: phong(phong_chu, co(CO_CHU), 600),
        bt: phong(phong_bt, co(CO_BT), 400),
        bt_lon: phong(phong_bt, co(O_BIEU_TUONG), 400),
        hien_and,
        // SAFETY: no pointer parameters.
        // SAFETY: không tham số con trỏ.
        nen: unsafe { CreateSolidBrush(mau.mat) },
        muc: Vec::new(),
        ngoai: std::collections::HashMap::new(),
    };
    VE.with(|v| *v.borrow_mut() = Some(ve));
}

/// The menu has closed: destroys the fonts and brush.
/// Bảng chọn đã đóng: huỷ phông, bút.
pub fn ket_thuc() {
    VE.with(|v| v.borrow_mut().take());
}

/// Turns the items of `hmenu` (non-recursive: a submenu is converted when it is about to show) into owner-drawn items,
/// sets the menu background to the surface color. `ky_hieu` gives an icon by command id (items without
/// a Windows image).
/// Đổi các mục của `hmenu` (không đệ quy: bảng con đổi lúc nó sắp hiện) thành mục tự vẽ,
/// đặt nền bảng chọn bằng màu mặt. `ky_hieu` cho biểu tượng theo mã lệnh (mục không có
/// hình của Windows).
pub fn doi(hmenu: HMENU, ky_hieu: &dyn Fn(u32) -> Option<&'static str>) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetMenuItemCount, GetMenuItemInfoW, SetMenuInfo, SetMenuItemInfoW, HBMMENU_CALLBACK, MENUINFO, MENUITEMINFOW, MFT_BITMAP, MFT_OWNERDRAW,
        MFT_SEPARATOR, MIIM_BITMAP, MIIM_DATA, MIIM_FTYPE, MIIM_ID, MIIM_STRING, MIIM_SUBMENU, MIM_BACKGROUND,
    };
    VE.with(|v| {
        let mut v = v.borrow_mut();
        let Some(ve) = v.as_mut() else { return };
        // SAFETY: the menu is alive (open or about to open); the struct is large enough; strings are read
        // into a buffer long enough (cch + 1).
        // SAFETY: bảng chọn đang sống (đang mở hoặc sắp mở); cấu trúc đủ cỡ; chuỗi đọc
        // vào bộ đệm đủ dài (cch + 1).
        unsafe {
            let mut tt: MENUINFO = std::mem::zeroed();
            tt.cbSize = std::mem::size_of::<MENUINFO>() as u32;
            tt.fMask = MIM_BACKGROUND;
            tt.hbrBack = ve.nen;
            SetMenuInfo(hmenu, &tt);
            let n = GetMenuItemCount(hmenu).max(0) as u32;
            for vt in 0..n {
                let mut mi: MENUITEMINFOW = std::mem::zeroed();
                mi.cbSize = std::mem::size_of::<MENUITEMINFOW>() as u32;
                mi.fMask = MIIM_FTYPE | MIIM_DATA | MIIM_BITMAP | MIIM_SUBMENU | MIIM_STRING | MIIM_ID;
                if GetMenuItemInfoW(hmenu, vt, 1, &mut mi) == 0 {
                    continue;
                }
                if mi.fType & (MFT_OWNERDRAW | MFT_BITMAP) != 0 || cua_ta(mi.dwItemData).is_some() || mi.hbmpItem == HBMMENU_CALLBACK {
                    continue;
                }
                let vach = mi.fType & MFT_SEPARATOR != 0;
                let mut nhan = String::new();
                if !vach && mi.cch > 0 {
                    let mut dem = vec![0u16; mi.cch as usize + 1];
                    let mut m2: MENUITEMINFOW = std::mem::zeroed();
                    m2.cbSize = mi.cbSize;
                    m2.fMask = MIIM_STRING;
                    m2.dwTypeData = dem.as_mut_ptr();
                    m2.cch = mi.cch + 1;
                    if GetMenuItemInfoW(hmenu, vt, 1, &mut m2) != 0 {
                        nhan = String::from_utf16_lossy(&dem[..m2.cch as usize]);
                    }
                }
                let (chu, phim) = match nhan.split_once('\t') {
                    Some((c, p)) => (c.to_string(), p.to_string()),
                    None => (nhan, String::new()),
                };
                let so = ve.muc.len();
                let hinh = mi.hbmpItem as isize;
                let co_hinh = hinh > 11 || hinh < -1;
                let ky_hieu = if vach || co_hinh || !mi.hSubMenu.is_null() { None } else { ky_hieu(mi.wID) };
                ve.muc.push(Muc { ky_hieu, chu, phim, hinh, vach, con: !mi.hSubMenu.is_null() });
                // Remove the image from the item (we draw it ourselves): with an image, Windows measures the height from the image
                // and does not send WM_MEASUREITEM. The image is still owned by the extension, alive until the menu closes.
                // Bỏ hình khỏi mục (ta tự vẽ nó): còn hình thì Windows tự đo chiều cao theo hình,
                // không hỏi WM_MEASUREITEM. Hình vẫn do phần mở rộng giữ, sống tới khi bảng chọn đóng.
                let mut dat: MENUITEMINFOW = std::mem::zeroed();
                dat.cbSize = mi.cbSize;
                dat.fMask = MIIM_FTYPE | MIIM_BITMAP;
                dat.hbmpItem = std::ptr::null_mut();
                dat.fType = mi.fType | MFT_OWNERDRAW;
                if mi.dwItemData == 0 {
                    dat.fMask |= MIIM_DATA;
                    dat.dwItemData = DAU | so;
                } else {
                    ve.ngoai.insert((mi.wID, mi.dwItemData), so);
                }
                SetMenuItemInfoW(hmenu, vt, 1, &dat);
            }
        }
    });
}

fn cua_ta(du_lieu: usize) -> Option<usize> {
    (du_lieu & MAT_NA == DAU).then_some(du_lieu & !MAT_NA)
}

/// Index of our item by the (command id, data) of the measure / draw message.
/// Chỉ số mục của ta theo (mã lệnh, dữ liệu) của thông điệp đo / vẽ.
fn tim(ve: &Ve, id: u32, du_lieu: usize) -> Option<usize> {
    cua_ta(du_lieu).or_else(|| ve.ngoai.get(&(id, du_lieu)).copied())
}

/// Text width (physical px) for a font.
/// Bề rộng chữ (điểm ảnh thật) theo phông.
fn rong_chu(phong: HFONT, s: &str) -> i32 {
    use windows_sys::Win32::Graphics::Gdi::{GetDC, GetTextExtentPoint32W, ReleaseDC, SelectObject};
    if s.is_empty() {
        return 0;
    }
    let w: Vec<u16> = s.encode_utf16().collect();
    // SAFETY: the screen DC is released right away; the font is alive.
    // SAFETY: DC của màn hình, trả lại ngay; phông còn sống.
    unsafe {
        let dc = GetDC(std::ptr::null_mut());
        let cu = SelectObject(dc, phong as _);
        let mut kt = std::mem::zeroed();
        GetTextExtentPoint32W(dc, w.as_ptr(), w.len() as i32, &mut kt);
        SelectObject(dc, cu);
        ReleaseDC(std::ptr::null_mut(), dc);
        kt.cx
    }
}

/// WM_MEASUREITEM: returns `true` if it is our item (size filled in).
///
/// # Safety
/// `lparam` is the MEASUREITEMSTRUCT of the message being handled.
/// WM_MEASUREITEM: trả `true` nếu là mục của ta (đã điền kích thước).
///
/// # Safety
/// `lparam` là MEASUREITEMSTRUCT của thông điệp đang xử lý.
pub unsafe fn do_kich(lparam: isize) -> bool {
    use windows_sys::Win32::UI::Controls::{MEASUREITEMSTRUCT, ODT_MENU};
    let mis = &mut *(lparam as *mut MEASUREITEMSTRUCT);
    if mis.CtlType != ODT_MENU {
        return false;
    }
    VE.with(|v| {
        let v = v.borrow();
        let Some(ve) = v.as_ref() else { return false };
        let Some(so) = tim(ve, mis.itemID, mis.itemData) else { return false };
        let Some(m) = ve.muc.get(so) else { return false };
        let co = |x: f32| (x * ve.ti_le).round() as i32;
        if m.vach {
            mis.itemWidth = 0;
            mis.itemHeight = co(CAO_VACH) as u32;
        } else {
            let chu = rong_chu(ve.chu_dam, &bo_and(&m.chu));
            let phim = rong_chu(ve.chu, &m.phim);
            let trai = co(LE_NGOAI + LE_TRONG + O_BIEU_TUONG + LE_TRONG);
            let phai = co(LE_TRONG + O_BIEU_TUONG + LE_TRONG + LE_NGOAI);
            let khe_phim = if phim > 0 { co(LE_TRONG * 2.0) + phim } else { 0 };
            // Windows adds the check mark width to owner-drawn items; subtract it to balance.
            // Windows tự cộng thêm bề rộng dấu chọn vào mục tự vẽ; trừ bớt cho cân.
            let du = windows_sys::Win32::UI::WindowsAndMessaging::GetSystemMetrics(windows_sys::Win32::UI::WindowsAndMessaging::SM_CXMENUCHECK);
            mis.itemWidth = (trai + chu + khe_phim + phai - du).max(co(120.0)) as u32;
            mis.itemHeight = co(CAO_MUC) as u32;
        }
        true
    })
}

fn chu_w(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// WM_DRAWITEM: returns `true` if it is our item (drawn).
///
/// # Safety
/// `lparam` is the DRAWITEMSTRUCT of the message being handled.
/// WM_DRAWITEM: trả `true` nếu là mục của ta (đã vẽ).
///
/// # Safety
/// `lparam` là DRAWITEMSTRUCT của thông điệp đang xử lý.
pub unsafe fn ve(lparam: isize) -> bool {
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_CHECKED, ODS_DEFAULT, ODS_DISABLED, ODS_GRAYED, ODS_NOACCEL, ODS_SELECTED, ODT_MENU};
    let dis = &*(lparam as *const DRAWITEMSTRUCT);
    if dis.CtlType != ODT_MENU {
        return false;
    }
    VE.with(|v| {
        let v = v.borrow();
        let Some(ve) = v.as_ref() else { return false };
        let Some(so) = tim(ve, dis.itemID, dis.itemData) else { return false };
        let Some(m) = ve.muc.get(so) else { return false };
        let co = |x: f32| (x * ve.ti_le).round() as i32;
        let dc = dis.hDC;
        let rc = dis.rcItem;
        let mau = ve.mau;
        FillRect(dc, &rc, ve.nen);
        let luu = SaveDC(dc);
        if m.vach {
            let y = (rc.top + rc.bottom) / 2;
            let but = CreateSolidBrush(mau.vien);
            let dong = RECT { left: rc.left + co(LE_TRONG), top: y, right: rc.right - co(LE_TRONG), bottom: y + co(1.0).max(1) };
            FillRect(dc, &dong, but);
            DeleteObject(but as _);
        } else {
            let tat = dis.itemState & (ODS_DISABLED | ODS_GRAYED) != 0;
            if dis.itemState & ODS_SELECTED != 0 && !tat {
                let but = CreateSolidBrush(mau.ro);
                let cu_but = SelectObject(dc, but as _);
                let cu_net = SelectObject(dc, GetStockObject(NULL_PEN));
                let r = co(BO_GOC) * 2;
                RoundRect(dc, rc.left + co(LE_NGOAI), rc.top + co(1.0), rc.right - co(LE_NGOAI) + 1, rc.bottom - co(1.0) + 1, r, r);
                SelectObject(dc, cu_net);
                SelectObject(dc, cu_but);
                DeleteObject(but as _);
            }
            SetBkMode(dc, TRANSPARENT as i32);
            let x_bt = rc.left + co(LE_NGOAI + LE_TRONG);
            let o = co(O_BIEU_TUONG);
            let y_bt = (rc.top + rc.bottom - o) / 2;
            // Windows icon (32-bit HBITMAP with alpha); skip the small HBMMENU_* codes.
            // Biểu tượng của Windows (HBITMAP 32 bit có alpha); bỏ các mã HBMMENU_* nhỏ.
            let co_hinh = m.hinh > 11 || m.hinh < -1;
            if co_hinh {
                ve_hinh(dc, m.hinh, x_bt, y_bt, o, tat);
            } else if let Some(k) = m.ky_hieu.filter(|_| dis.itemState & ODS_CHECKED == 0) {
                SelectObject(dc, ve.bt_lon as _);
                SetTextColor(dc, if tat { mau.chu_3 } else { mau.chu });
                let mut o_rc = RECT { left: x_bt, top: rc.top, right: x_bt + o, bottom: rc.bottom };
                let k = chu_w(k);
                DrawTextW(dc, k.as_ptr(), k.len() as i32, &mut o_rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            } else if dis.itemState & ODS_CHECKED != 0 {
                SelectObject(dc, ve.bt as _);
                SetTextColor(dc, if tat { mau.chu_3 } else { mau.nhan });
                let mut o_rc = RECT { left: x_bt, top: y_bt, right: x_bt + o, bottom: y_bt + o };
                let dau = chu_w("\u{E73E}");
                DrawTextW(dc, dau.as_ptr(), dau.len() as i32, &mut o_rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            }
            let phong = if dis.itemState & ODS_DEFAULT != 0 { ve.chu_dam } else { ve.chu };
            SelectObject(dc, phong as _);
            SetTextColor(dc, if tat { mau.chu_3 } else { mau.chu });
            let x_chu = x_bt + o + co(LE_TRONG);
            let phai = rc.right - co(LE_NGOAI + LE_TRONG + O_BIEU_TUONG + LE_TRONG);
            let an_and = if !ve.hien_and || dis.itemState & ODS_NOACCEL != 0 { DT_HIDEPREFIX } else { 0 };
            let mut o_chu = RECT { left: x_chu, top: rc.top, right: phai, bottom: rc.bottom };
            let chu = chu_w(&m.chu);
            DrawTextW(dc, chu.as_ptr(), chu.len() as i32, &mut o_chu, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | an_and);
            if !m.phim.is_empty() {
                SelectObject(dc, ve.chu as _);
                SetTextColor(dc, mau.chu_3);
                let mut o_phim = RECT { left: x_chu, top: rc.top, right: phai, bottom: rc.bottom };
                let p = chu_w(&m.phim);
                DrawTextW(dc, p.as_ptr(), p.len() as i32, &mut o_phim, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            }
            if m.con {
                SelectObject(dc, ve.bt as _);
                SetTextColor(dc, if tat { mau.chu_3 } else { mau.chu });
                let x = rc.right - co(LE_NGOAI + LE_TRONG) - o;
                let mut o_mt = RECT { left: x, top: rc.top, right: x + o, bottom: rc.bottom };
                let mt = chu_w("\u{E76C}");
                DrawTextW(dc, mt.as_ptr(), mt.len() as i32, &mut o_mt, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            }
        }
        RestoreDC(dc, luu);
        // Do not let Windows draw its old-style submenu arrow on top.
        // Không để Windows vẽ thêm mũi tên bảng con kiểu cũ đè lên.
        ExcludeClipRect(dc, rc.left, rc.top, rc.right, rc.bottom);
        true
    })
}

/// Draws the item's HBITMAP (usually 32-bit, premultiplied alpha) into an `o`×`o` box, keeping the aspect ratio.
/// Vẽ HBITMAP của mục (thường 32 bit, alpha nhân sẵn) vào ô `o`×`o`, giữ tỉ lệ.
unsafe fn ve_hinh(dc: windows_sys::Win32::Graphics::Gdi::HDC, hinh: isize, x: i32, y: i32, o: i32, mo: bool) {
    use windows_sys::Win32::Graphics::Gdi::*;
    let mut bm: BITMAP = std::mem::zeroed();
    if GetObjectW(hinh as _, std::mem::size_of::<BITMAP>() as i32, &mut bm as *mut _ as *mut _) == 0 || bm.bmWidth <= 0 {
        return;
    }
    let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
    let he = (o as f32 / w.max(h) as f32).min(1.0);
    let (dw, dh) = (((w as f32) * he).round() as i32, ((h as f32) * he).round() as i32);
    let (dx, dy) = (x + (o - dw) / 2, y + (o - dh) / 2);
    let mdc = CreateCompatibleDC(dc);
    let cu = SelectObject(mdc, hinh as _);
    if bm.bmBitsPixel == 32 {
        let bf = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: if mo { 110 } else { 255 }, AlphaFormat: AC_SRC_ALPHA as u8 };
        SetStretchBltMode(dc, HALFTONE);
        GdiAlphaBlend(dc, dx, dy, dw, dh, mdc, 0, 0, w, h, bf);
    } else {
        SetStretchBltMode(dc, HALFTONE);
        StretchBlt(dc, dx, dy, dw, dh, mdc, 0, 0, w, h, SRCCOPY);
    }
    SelectObject(mdc, cu);
    DeleteDC(mdc);
}

/// WM_MENUCHAR for our items: finds the item with a matching mnemonic. Returns the message result, or
/// `None` if no item matches.
/// WM_MENUCHAR cho mục của ta: tìm mục có chữ tắt khớp. Trả kết quả thông điệp, hoặc
/// `None` nếu không có mục nào khớp.
pub fn phim_tat(hmenu: HMENU, ky_tu: u16) -> Option<isize> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetMenuItemCount, GetMenuItemInfoW, MENUITEMINFOW, MFS_DISABLED, MFS_HILITE, MIIM_DATA, MIIM_ID, MIIM_STATE};
    let can = char::from_u32(u32::from(ky_tu))?.to_lowercase().next()?;
    VE.with(|v| {
        let v = v.borrow();
        let ve = v.as_ref()?;
        let mut khop = Vec::new();
        let mut dang = None;
        // SAFETY: the menu is open; the struct is large enough.
        // SAFETY: bảng chọn đang mở; cấu trúc đủ cỡ.
        unsafe {
            let n = GetMenuItemCount(hmenu).max(0) as u32;
            for vt in 0..n {
                let mut mi: MENUITEMINFOW = std::mem::zeroed();
                mi.cbSize = std::mem::size_of::<MENUITEMINFOW>() as u32;
                mi.fMask = MIIM_DATA | MIIM_STATE | MIIM_ID;
                if GetMenuItemInfoW(hmenu, vt, 1, &mut mi) == 0 {
                    continue;
                }
                if mi.fState & MFS_HILITE != 0 {
                    dang = Some(vt);
                }
                let Some(so) = tim(ve, mi.wID, mi.dwItemData) else { continue };
                if mi.fState & MFS_DISABLED == 0 && ve.muc.get(so).and_then(|m| chu_tat(&m.chu)) == Some(can) {
                    khop.push(vt);
                }
            }
        }
        const MNC_EXECUTE: isize = 2;
        const MNC_SELECT: isize = 3;
        match khop.as_slice() {
            [] => None,
            [vt] => Some((MNC_EXECUTE << 16) | *vt as isize),
            ds => {
                let ke = ds.iter().copied().find(|&v| dang.is_some_and(|d| v > d)).unwrap_or(ds[0]);
                Some((MNC_SELECT << 16) | ke as isize)
            }
        }
    })
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn chu_tat_va_bo_and() {
        assert_eq!(bo_and("&Mở"), "Mở");
        assert_eq!(bo_and("A && B"), "A & B");
        assert_eq!(chu_tat("Cu&t"), Some('t'));
        assert_eq!(chu_tat("A && B"), None);
        assert_eq!(chu_tat("&Xoá"), Some('x'));
    }

    #[test]
    fn tron_mau() {
        assert_eq!(tron(0x000000, 0xffffff, 0.0), 0x000000);
        assert_eq!(tron(0x000000, 0xffffff, 1.0), 0xffffff);
        assert_eq!(tron(0x000000, 0x0000ff, 0.5), 0x000080);
        assert_eq!(cua_ta(DAU | 5), Some(5));
        assert_eq!(cua_ta(5), None);
    }
}
