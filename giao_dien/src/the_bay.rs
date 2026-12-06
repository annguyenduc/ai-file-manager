//! The "flying card" shown while a tab leaves or joins a window: a small layered window (click
//! through, never activated) that follows the mouse. It has two looks: the tab itself (`t` = 0) and
//! a miniature of the window (`t` = 1), and morphs between them. No real window moves.
//! "Thẻ bay" hiện lúc một tab rời hay nhập vào cửa sổ: một cửa sổ nhỏ dạng lớp (chuột xuyên qua,
//! không bao giờ được kích hoạt) đi theo chuột. Thẻ có hai dạng: chính cái tab (`t` = 0) và hình thu
//! nhỏ của cửa sổ (`t` = 1), chuyển dần qua lại. Không cửa sổ thật nào bị dời.

use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, POINT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    BLENDFUNCTION, DIB_RGB_COLORS,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, SetWindowPos, ShowWindow, UpdateLayeredWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOSIZE, SW_SHOWNOACTIVATE,
    ULW_ALPHA, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

/// Duration of one change of shape.
/// Thời gian một lần đổi dạng.
const DAI: Duration = Duration::from_millis(180);

/// Opaque picture, one `0xAARRGGBB` per pixel.
/// Hình đục, mỗi điểm một số `0xAARRGGBB`.
#[derive(Clone, Default)]
pub struct Anh {
    pub diem: Vec<u32>,
    pub rong: usize,
    pub cao: usize,
}

fn tron(a: u32, b: u32, ty_le: f32) -> u32 {
    let k = (ty_le.clamp(0.0, 1.0) * 256.0) as u32;
    let kenh = |d: u32| (((a >> d) & 255) * (256 - k) + ((b >> d) & 255) * k) >> 8;
    0xff00_0000 | kenh(16) << 16 | kenh(8) << 8 | kenh(0)
}

impl Anh {
    /// From a straight-alpha RGBA snapshot laid over the color `nen` (0xRRGGBB).
    /// Từ ảnh chụp RGBA (alpha chưa nhân) đặt trên màu `nen` (0xRRGGBB).
    pub fn tu_rgba(rgba: &[u8], rong: usize, cao: usize, nen: u32) -> Anh {
        let diem = rgba
            .chunks_exact(4)
            .map(|p| tron(nen, (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32, p[3] as f32 / 255.0))
            .collect();
        Anh { diem, rong, cao }
    }

    /// The part `(x, y, rong, cao)`, clipped to the picture.
    /// Phần `(x, y, rộng, cao)`, cắt gọn trong hình.
    pub fn cat(&self, x: usize, y: usize, rong: usize, cao: usize) -> Anh {
        let (x, y) = (x.min(self.rong), y.min(self.cao));
        let (rong, cao) = (rong.min(self.rong - x), cao.min(self.cao - y));
        let diem = (y..y + cao).flat_map(|h| self.diem[h * self.rong + x..h * self.rong + x + rong].iter().copied()).collect();
        Anh { diem, rong, cao }
    }

    /// Smaller copy, each pixel the average of the area it covers (text stays readable).
    /// Bản nhỏ hơn, mỗi điểm là trung bình của vùng nó phủ (chữ vẫn đọc được).
    pub fn thu_nho(&self, rong: usize, cao: usize) -> Anh {
        let (rong, cao) = (rong.clamp(1, self.rong.max(1)), cao.clamp(1, self.cao.max(1)));
        if self.diem.is_empty() {
            return Anh::default();
        }
        let mut diem = Vec::with_capacity(rong * cao);
        for y in 0..cao {
            let (y0, y1) = (y * self.cao / cao, ((y + 1) * self.cao).div_ceil(cao));
            for x in 0..rong {
                let (x0, x1) = (x * self.rong / rong, ((x + 1) * self.rong).div_ceil(rong));
                let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
                for h in y0..y1 {
                    for p in &self.diem[h * self.rong + x0..h * self.rong + x1] {
                        r += (p >> 16) & 255;
                        g += (p >> 8) & 255;
                        b += p & 255;
                    }
                }
                let n = ((y1 - y0) * (x1 - x0)) as u32;
                diem.push(0xff00_0000 | (r / n) << 16 | (g / n) << 8 | (b / n));
            }
        }
        Anh { diem, rong, cao }
    }
}

/// Shape of the card, placed relative to the anchor point (the mouse).
/// Dạng của thẻ, đặt so với điểm neo (chuột).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hinh {
    pub x: f32,
    pub y: f32,
    pub rong: f32,
    pub cao: f32,
    /// 0 the tab, 1 the window.
    /// 0 là tab, 1 là cửa sổ.
    pub t: f32,
    /// Opacity.
    /// Độ đục.
    pub mo: f32,
}

impl Hinh {
    pub fn giua(a: Hinh, b: Hinh, k: f32) -> Hinh {
        let d = |a: f32, b: f32| a + (b - a) * k;
        Hinh { x: d(a.x, b.x), y: d(a.y, b.y), rong: d(a.rong, b.rong), cao: d(a.cao, b.cao), t: d(a.t, b.t), mo: d(a.mo, b.mo) }
    }
}

/// The pictures the card is drawn from.
/// Các hình để vẽ thẻ.
pub struct BoAnh {
    pub cua_so: Anh,
    pub nho: Anh,
    pub tab: Anh,
    pub bo_goc: f32,
}

impl BoAnh {
    /// Draws one frame (premultiplied, rounded corners, thin border). The window picture keeps its
    /// proportions, cut at the bottom; the tab lies at its real size in the top left corner.
    /// Vẽ một khung (đã nhân alpha, góc bo, viền mảnh). Hình cửa sổ giữ đúng tỉ lệ, cắt bớt phía
    /// dưới; cái tab nằm đúng cỡ thật ở góc trên trái.
    pub fn ve(&self, rong: usize, cao: usize, t: f32) -> Vec<u32> {
        let cua_so = if rong <= self.nho.rong { &self.nho } else { &self.cua_so };
        let cot: Vec<usize> = (0..rong).map(|x| x * cua_so.rong / rong).collect();
        let tab = &self.tab;
        let r = self.bo_goc.min(rong as f32 / 2.0).min(cao as f32 / 2.0);
        let mut ra = Vec::with_capacity(rong * cao);
        for y in 0..cao {
            let h_cs = (y * cua_so.rong / rong).min(cua_so.cao - 1) * cua_so.rong;
            for x in 0..rong {
                let mut p = cua_so.diem[h_cs + cot[x]];
                if t < 0.999 && x < tab.rong && y < tab.cao {
                    p = tron(tab.diem[y * tab.rong + x], p, t);
                }
                // Distance inside the rounded edge (positive inside).
                // Khoảng cách vào trong mép bo (dương là bên trong).
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let (mx, my) = (px.min(rong as f32 - px), py.min(cao as f32 - py));
                let sau = if mx < r && my < r { r - ((r - mx).powi(2) + (r - my).powi(2)).sqrt() } else { mx.min(my) };
                if sau < 1.5 {
                    p = tron(p, 0x80_8080, 0.45);
                }
                let a = ((sau + 0.5).clamp(0.0, 1.0) * 255.0) as u32;
                if a < 255 {
                    let k = |d: u32| (((p >> d) & 255) * a / 255) << d;
                    p = a << 24 | k(16) | k(8) | k(0);
                }
                ra.push(p);
            }
        }
        ra
    }
}

/// The card on screen.
/// Thẻ trên màn hình.
pub struct The {
    hwnd: HWND,
    anh: BoAnh,
    neo: (i32, i32),
    tu: Hinh,
    toi: Hinh,
    luc: Instant,
    dai: Duration,
    /// Last drawn shape and anchor (nothing is redrawn when they are the same).
    /// Dạng và điểm neo vẽ lần trước (giống nhau thì không vẽ lại).
    da_ve: Option<(Hinh, (i32, i32))>,
}

impl The {
    /// `giam`: Windows animations are off, shapes change at once.
    /// `giam`: Windows tắt hiệu ứng, thẻ đổi dạng ngay.
    pub fn moi(anh: BoAnh, neo: (i32, i32), dau: Hinh, giam: bool) -> Option<The> {
        if anh.cua_so.diem.is_empty() || anh.nho.diem.is_empty() {
            return None;
        }
        let lop: Vec<u16> = "Static\0".encode_utf16().collect();
        // SAFETY: system window class, null-terminated name, no parent and no extra data.
        // SAFETY: lớp cửa sổ của hệ thống, tên kết thúc bằng 0, không cửa sổ cha, không dữ liệu kèm.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                lop.as_ptr(),
                std::ptr::null(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        if hwnd.is_null() {
            return None;
        }
        let dai = if giam { Duration::ZERO } else { DAI };
        let mut the = The { hwnd, anh, neo, tu: dau, toi: dau, luc: Instant::now(), dai, da_ve: None };
        the.nhip();
        // SAFETY: the window was just created on this thread.
        // SAFETY: cửa sổ vừa tạo trên luồng này.
        unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        Some(the)
    }

    pub fn neo(&self) -> (i32, i32) {
        self.neo
    }

    pub fn dat_neo(&mut self, neo: (i32, i32)) {
        self.neo = neo;
    }

    /// Starts changing toward `toi` from the current shape.
    /// Bắt đầu đổi sang `toi` từ dạng hiện tại.
    pub fn doi(&mut self, toi: Hinh) {
        if self.toi != toi {
            self.tu = self.hien();
            self.toi = toi;
            self.luc = Instant::now();
        }
    }

    pub fn hien(&self) -> Hinh {
        if self.xong() {
            return self.toi;
        }
        let k = self.luc.elapsed().as_secs_f32() / self.dai.as_secs_f32();
        Hinh::giua(self.tu, self.toi, 1.0 - (1.0 - k.min(1.0)).powi(3))
    }

    pub fn xong(&self) -> bool {
        self.luc.elapsed() >= self.dai
    }

    /// Draws or moves the card if something changed.
    /// Vẽ hay dời thẻ nếu có gì đổi.
    pub fn nhip(&mut self) {
        let h = self.hien();
        if self.da_ve == Some((h, self.neo)) {
            return;
        }
        let (x, y) = (self.neo.0 + h.x.round() as i32, self.neo.1 + h.y.round() as i32);
        if self.da_ve.is_some_and(|(cu, _)| cu == h) {
            // SAFETY: own window, still alive.
            // SAFETY: cửa sổ của mình, còn sống.
            unsafe { SetWindowPos(self.hwnd, HWND_TOPMOST, x, y, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE) };
        } else {
            let (rong, cao) = (h.rong.round().max(1.0) as usize, h.cao.round().max(1.0) as usize);
            dua_len_man(self.hwnd, &self.anh.ve(rong, cao, h.t), rong, cao, (x, y), (h.mo.clamp(0.0, 1.0) * 255.0) as u8);
        }
        self.da_ve = Some((h, self.neo));
    }

    /// The current frame as straight RGBA, for tests.
    /// Khung hiện tại dạng RGBA, để thử nghiệm.
    pub fn khung_rgba(&self) -> (Vec<u8>, usize, usize) {
        let h = self.hien();
        let (rong, cao) = (h.rong.round().max(1.0) as usize, h.cao.round().max(1.0) as usize);
        let diem = self.anh.ve(rong, cao, h.t);
        (diem.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, (p >> 24) as u8]).collect(), rong, cao)
    }
}

impl Drop for The {
    fn drop(&mut self) {
        // SAFETY: own window, created on this thread.
        // SAFETY: cửa sổ của mình, tạo trên luồng này.
        unsafe { DestroyWindow(self.hwnd) };
    }
}

fn dua_len_man(hwnd: HWND, diem: &[u32], rong: usize, cao: usize, (x, y): (i32, i32), mo: u8) {
    // SAFETY: the DIB holds exactly `rong * cao` 32-bit pixels, the length of `diem`; every GDI
    // object made here is released here.
    // SAFETY: DIB chứa đúng `rong * cao` điểm 32 bit, bằng độ dài `diem`; mọi đối tượng GDI tạo ở
    // đây đều được trả ở đây.
    unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        let mut tt: BITMAPINFO = std::mem::zeroed();
        tt.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: rong as i32,
            biHeight: -(cao as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let mut bo_dem = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &tt, DIB_RGB_COLORS, &mut bo_dem, std::ptr::null_mut(), 0);
        if !bmp.is_null() && !bo_dem.is_null() && diem.len() == rong * cao {
            std::ptr::copy_nonoverlapping(diem.as_ptr(), bo_dem as *mut u32, diem.len());
            let cu = SelectObject(dc, bmp);
            let (cho, co, goc) = (POINT { x, y }, SIZE { cx: rong as i32, cy: cao as i32 }, POINT { x: 0, y: 0 });
            let pha = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: mo, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(hwnd, std::ptr::null_mut(), &cho, &co, dc, &goc, 0, &pha, ULW_ALPHA);
            SelectObject(dc, cu);
        }
        if !bmp.is_null() {
            DeleteObject(bmp);
        }
        DeleteDC(dc);
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    fn dac(mau: u32, rong: usize, cao: usize) -> Anh {
        Anh { diem: vec![0xff00_0000 | mau; rong * cao], rong, cao }
    }

    #[test]
    fn anh_tron_cat_thu_nho() {
        // Half-transparent white over black, then an opaque pixel kept as is.
        // Trắng trong nửa trên nền đen, rồi một điểm đục giữ nguyên.
        let a = Anh::tu_rgba(&[255, 255, 255, 128, 10, 20, 30, 255], 2, 1, 0);
        assert!(((a.diem[0] & 255) as i32 - 128).abs() <= 2);
        assert_eq!(a.diem[1], 0xff0a_141e);
        assert_eq!(a.cat(1, 0, 9, 9).diem, vec![0xff0a_141e]);
        let n = Anh { diem: vec![0xff00_0000, 0xff00_00c8], rong: 2, cao: 1 }.thu_nho(1, 1);
        assert_eq!(n.diem, vec![0xff00_0064]);
    }

    #[test]
    fn ve_hai_dang_va_goc_bo() {
        let bo = BoAnh { cua_so: dac(0xff0000, 80, 60), nho: dac(0xff0000, 40, 30), tab: dac(0x0000ff, 20, 8), bo_goc: 6.0 };
        let giua = |v: &[u32], r: usize, c: usize| v[c / 2 * r + r / 2];
        let the = bo.ve(40, 30, 1.0);
        assert_eq!(giua(&the, 40, 30), 0xffff_0000);
        assert_eq!(the[0] >> 24, 0);
        assert_eq!(giua(&bo.ve(20, 8, 0.0), 20, 8), 0xff00_00ff);
        // Larger than the window picture: still drawn in full.
        // Lớn hơn hình cửa sổ: vẫn vẽ đủ.
        assert_eq!(bo.ve(100, 90, 0.5).len(), 9000);
        assert_eq!(bo.ve(1, 1, 0.5).len(), 1);
    }
}
