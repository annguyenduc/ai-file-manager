//! Windows colors: the app light / dark mode (AppsUseLightTheme) and the
//! accent color (DWM\AccentColor). Registry is READ-ONLY, nothing is written. The accent is
//! darkened (light UI) or lightened step by step (dark UI) until it reaches
//! 4.5:1 contrast on the surface background. If it cannot be read, the default code in
//! `ui/token.slint` is kept.
//!
//! This is the only place besides token.slint with color values: they are the surface
//! backgrounds used to compute contrast and must match the tokens.
//! Màu theo Windows: chế độ sáng / tối của ứng dụng (AppsUseLightTheme) và
//! màu nhấn (DWM\AccentColor). CHỈ ĐỌC registry, không ghi gì. Màu nhấn được
//! làm sẫm (giao diện sáng) hoặc sáng dần (giao diện tối) cho tới khi đạt
//! tương phản 4.5:1 trên nền mặt. Đọc không được thì giữ mã mặc định trong
//! `ui/token.slint`.
//!
//! Đây là nơi duy nhất ngoài token.slint có số màu: chúng là nền mặt dùng để
//! tính tương phản và phải khớp với token.

use crate::{CuaSo, Token};
use slint::{Color, ComponentHandle};
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

/// Surface background of both modes (matches `Token.mat`) and the dark background (matches `Token.nen`).
/// Nền mặt của hai chế độ (khớp `Token.mat`) và nền tối (khớp `Token.nen`).
const MAT_SANG: [f64; 3] = [255.0, 255.0, 255.0];
const MAT_TOI: [f64; 3] = [23.0, 26.0, 36.0];
const NEN_TOI: [f64; 3] = [11.0, 14.0, 22.0];

fn rong(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Reads a DWORD value under HKEY_CURRENT_USER (read-only).
/// Đọc một giá trị DWORD trong HKEY_CURRENT_USER (chỉ đọc).
pub(crate) fn doc_dword(khoa: &str, ten: &str) -> Option<u32> {
    let (khoa, ten) = (rong(khoa), rong(ten));
    let mut gia_tri = 0u32;
    let mut co = std::mem::size_of::<u32>() as u32;
    // SAFETY: the strings are null-terminated; the buffer is one u32 with the correct declared size.
    // SAFETY: các chuỗi kết thúc bằng 0; bộ đệm là một u32 với kích thước khai đúng.
    let ket_qua = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            khoa.as_ptr(),
            ten.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut gia_tri as *mut u32 as *mut _,
            &mut co,
        )
    };
    (ket_qua == 0).then_some(gia_tri)
}

/// Writes a DWORD value under HKEY_CURRENT_USER (used only for File Explorer's own Home switches, shared with it).
/// Ghi một giá trị DWORD trong HKEY_CURRENT_USER (chỉ dùng cho công tắc Trang chủ của chính File Explorer, dùng chung với nó).
pub(crate) fn ghi_dword(khoa: &str, ten: &str, gia_tri: u32) -> bool {
    use windows_sys::Win32::System::Registry::{RegSetKeyValueW, REG_DWORD};
    let (khoa, ten) = (rong(khoa), rong(ten));
    // SAFETY: the strings are null-terminated; the data is one u32 with its exact size.
    // SAFETY: các chuỗi kết thúc bằng 0; dữ liệu là một u32 với đúng kích thước.
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, khoa.as_ptr(), ten.as_ptr(), REG_DWORD, &gia_tri as *const u32 as *const _, 4) == 0 }
}

/// Whether Windows has apps in dark mode.
/// Windows đang để ứng dụng ở chế độ tối không.
pub fn he_thong_toi() -> bool {
    doc_dword(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme") == Some(0)
}

/// Windows accent color (r, g, b). Stored as 0xAABBGGRR.
/// Màu nhấn của Windows (r, g, b). Giá trị lưu dạng 0xAABBGGRR.
fn mau_nhan_windows() -> Option<[f64; 3]> {
    let v = doc_dword(r"Software\Microsoft\Windows\DWM", "AccentColor")?;
    Some([(v & 0xff) as f64, ((v >> 8) & 0xff) as f64, ((v >> 16) & 0xff) as f64])
}

fn do_sang(c: [f64; 3]) -> f64 {
    let kenh = |x: f64| {
        let x = x / 255.0;
        if x <= 0.03928 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * kenh(c[0]) + 0.7152 * kenh(c[1]) + 0.0722 * kenh(c[2])
}

/// WCAG contrast ratio between two colors.
/// Tỉ số tương phản WCAG giữa hai màu.
pub fn tuong_phan(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (x, y) = (do_sang(a), do_sang(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// Mixes `a` with `b`: ty_le = 0 is `a`, 1 is `b`.
/// Pha `a` với `b`: ty_le = 0 là `a`, 1 là `b`.
fn pha(a: [f64; 3], b: [f64; 3], ty_le: f64) -> [f64; 3] {
    [a[0] + (b[0] - a[0]) * ty_le, a[1] + (b[1] - a[1]) * ty_le, a[2] + (b[2] - a[2]) * ty_le]
}

/// Gradually pulls the color toward `dich` (black or white) until it has enough contrast on `nen`.
/// Kéo dần màu về phía `dich` (đen hoặc trắng) cho tới khi đủ tương phản trên `nen`.
fn du_tuong_phan(mau: [f64; 3], nen: [f64; 3], dich: [f64; 3]) -> [f64; 3] {
    let mut buoc = 0.0;
    let mut ket_qua = mau;
    while tuong_phan(ket_qua, nen) < 4.5 && buoc < 1.0 {
        buoc += 0.04;
        ket_qua = pha(mau, dich, buoc);
    }
    ket_qua
}

fn mau(c: [f64; 3]) -> Color {
    Color::from_rgb_u8(c[0].round() as u8, c[1].round() as u8, c[2].round() as u8)
}

/// EHD blue (Settings › Accent color): light #0e6ba8, dark #5ab4ea (matches the token defaults).
/// Xanh EHD (Cài đặt › Màu nhấn): sáng #0e6ba8, tối #5ab4ea (khớp mã mặc định của token).
const EHD_SANG: [f64; 3] = [14.0, 107.0, 168.0];
const EHD_TOI: [f64; 3] = [90.0, 180.0, 234.0];

/// Accent colors adjusted for both modes, printed during self-check.
/// Màu nhấn đã chỉnh cho hai chế độ, để in ra khi tự kiểm.
pub struct BoNhan {
    /// "windows" or "ehd".
    /// "windows" hoặc "ehd".
    pub nguon: &'static str,
    pub goc: [f64; 3],
    pub sang: [f64; 3],
    pub toi: [f64; 3],
}

/// Puts the system mode and accent color into the tokens: the Windows accent, or EHD
/// blue when `ehd` (or when the Windows color cannot be read). Both go through the
/// 4.5:1 contrast adjustment on the surface background. Returns the color used.
/// Đặt chế độ hệ thống và màu nhấn vào token: màu nhấn của Windows, hoặc xanh
/// EHD khi `ehd` (hoặc khi không đọc được màu của Windows). Cả hai đều qua bước
/// chỉnh tương phản 4.5:1 trên nền mặt. Trả về màu đã dùng.
pub fn ap_dung(ui: &CuaSo, ehd: bool) -> BoNhan {
    ap_dung_token(&ui.global::<Token>(), ehd)
}

/// Same, for any window of the app (each window has its own `Token`).
/// Như trên, cho mọi cửa sổ của ứng dụng (mỗi cửa sổ có `Token` riêng).
pub fn ap_dung_token(token: &Token, ehd: bool) -> BoNhan {
    token.set_he_thong_toi(he_thong_toi());
    let (nguon, goc_sang, goc_toi) = match (ehd, mau_nhan_windows()) {
        (false, Some(goc)) => ("windows", goc, goc),
        _ => ("ehd", EHD_SANG, EHD_TOI),
    };
    let den = [0.0, 0.0, 0.0];
    let trang = [255.0, 255.0, 255.0];
    let sang = du_tuong_phan(goc_sang, MAT_SANG, den);
    let toi = du_tuong_phan(goc_toi, MAT_TOI, trang);
    token.set_nhan_sang(mau(sang));
    token.set_nhan_nhat_sang(mau(pha(sang, MAT_SANG, 0.87)));
    token.set_nhan_dam_sang(mau(pha(sang, den, 0.25)));
    token.set_nhan_toi(mau(toi));
    token.set_nhan_nhat_toi(mau(pha(toi, NEN_TOI, 0.82)));
    token.set_nhan_dam_toi(mau(pha(toi, trang, 0.3)));
    BoNhan { nguon, goc: goc_sang, sang, toi }
}

/// Switches fonts to fallbacks if the machine lacks Segoe UI Variable or
/// Segoe Fluent Icons (Windows 10). Only checks for font files in the Fonts folder.
/// Đổi phông sang bản dự phòng nếu máy không có Segoe UI Variable hay
/// Segoe Fluent Icons (Windows 10). Chỉ xem tệp phông có trong thư mục Fonts.
pub fn chon_phong(ui: &CuaSo) {
    chon_phong_token(&ui.global::<Token>());
}

pub fn chon_phong_token(token: &Token) {
    let thu_muc = std::env::var_os("WINDIR").map(std::path::PathBuf::from).unwrap_or_else(|| r"C:\Windows".into()).join("Fonts");
    if !thu_muc.join("SegUIVar.ttf").exists() {
        token.set_phong_chu("Segoe UI".into());
        token.set_phong_tieu_de("Segoe UI".into());
    }
    if !thu_muc.join("SegoeIcons.ttf").exists() {
        token.set_phong_bieu_tuong("Segoe MDL2 Assets".into());
    }
}

/// Is a Windows high contrast theme on (Settings › Accessibility › Contrast themes)?
/// Windows đang bật chủ đề tương phản cao không (Cài đặt › Trợ năng › Chủ đề tương phản)?
pub fn tuong_phan_cao() -> bool {
    use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETHIGHCONTRAST};
    let mut hc = HIGHCONTRASTW { cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32, dwFlags: 0, lpszDefaultScheme: std::ptr::null_mut() };
    // SAFETY: `hc` is a valid HIGHCONTRASTW whose cbSize is set, as the call requires.
    // SAFETY: `hc` là HIGHCONTRASTW hợp lệ đã đặt cbSize, đúng như lời gọi cần.
    let ok = unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, hc.cbSize, &mut hc as *mut _ as *mut _, 0) };
    ok != 0 && hc.dwFlags & HCF_HIGHCONTRASTON != 0
}

/// Windows "Animation effects" (Settings › Accessibility › Visual effects) is off: the app then
/// shows no motion.
/// "Hiệu ứng hoạt hình" của Windows (Cài đặt › Trợ năng › Hiệu ứng hình ảnh) đang tắt: ứng dụng
/// khi đó không chuyển động.
pub fn giam_hieu_ung() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION};
    let mut bat: i32 = 1;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL into `bat`.
    // SAFETY: SPI_GETCLIENTAREAANIMATION ghi một BOOL vào `bat`.
    let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut bat as *mut i32 as *mut _, 0) };
    ok != 0 && bat == 0
}

/// Windows "Text size" (Settings › Accessibility › Text size) as a factor: 1.0 to 2.25.
/// "Cỡ chữ" của Windows (Cài đặt › Trợ năng › Cỡ chữ) dạng hệ số: 1.0 tới 2.25.
pub fn ti_le_chu() -> f32 {
    doc_dword(r"Software\Microsoft\Accessibility", "TextScaleFactor").map_or(1.0, |v| (v as f32 / 100.0).clamp(1.0, 2.25))
}

/// A system color (`COLOR_*` of GetSysColor), stored as 0x00BBGGRR.
/// Một màu hệ thống (`COLOR_*` của GetSysColor), lưu dạng 0x00BBGGRR.
fn mau_he_thong(chi_so: i32) -> [f64; 3] {
    // SAFETY: GetSysColor only reads a system color.
    // SAFETY: GetSysColor chỉ đọc một màu hệ thống.
    let v = unsafe { windows_sys::Win32::Graphics::Gdi::GetSysColor(chi_so as _) };
    [(v & 0xff) as f64, ((v >> 8) & 0xff) as f64, ((v >> 16) & 0xff) as f64]
}

/// Reads the accessibility settings of Windows into the tokens (at start and whenever Windows
/// changes a setting): light / dark mode, high contrast theme with its system colors, Reduce motion.
/// In a high contrast theme the app draws only with that theme's colors, like File Explorer.
/// Đọc các cài đặt trợ năng của Windows vào token (lúc mở và mỗi khi Windows đổi cài đặt): chế độ
/// sáng / tối, chủ đề tương phản cao với các màu hệ thống của nó, Giảm hiệu ứng. Ở chủ đề tương
/// phản cao ứng dụng chỉ vẽ bằng màu của chủ đề đó, như File Explorer.
pub fn ap_dung_tiep_can(ui: &CuaSo) {
    ap_dung_tiep_can_token(&ui.global::<Token>());
}

pub fn ap_dung_tiep_can_token(token: &Token) {
    use windows_sys::Win32::Graphics::Gdi::{COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT};
    token.set_he_thong_toi(he_thong_toi());
    token.set_giam_hieu_ung(giam_hieu_ung());
    token.set_ti_le_chu(ti_le_chu());
    let bat = tuong_phan_cao();
    if bat {
        let nen = mau_he_thong(COLOR_WINDOW as i32);
        token.set_hc_nen(mau(nen));
        token.set_hc_chu(mau(mau_he_thong(COLOR_WINDOWTEXT as i32)));
        token.set_hc_chon(mau(mau_he_thong(COLOR_HIGHLIGHT as i32)));
        token.set_hc_chu_chon(mau(mau_he_thong(COLOR_HIGHLIGHTTEXT as i32)));
        token.set_hc_toi(do_sang(nen) < 0.18);
    }
    token.set_tuong_phan_cao(bat);
}

/// Hex code of a color, for printing during self-check.
/// Mã hex của một màu, để in khi tự kiểm.
pub fn hex(c: [f64; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0].round() as u8, c[1].round() as u8, c[2].round() as u8)
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn nhan_mac_dinh_du_tuong_phan() {
        // The token default code must itself reach 4.5:1.
        // Mã mặc định trong token phải tự đạt 4.5:1.
        assert!(tuong_phan([14.0, 107.0, 168.0], MAT_SANG) >= 4.5);
        assert!(tuong_phan([90.0, 180.0, 234.0], MAT_TOI) >= 4.5);
    }

    const TOKEN: &str = include_str!("../ui/token.slint");

    fn dong_token(ten: &str) -> &'static str {
        let mau = format!(" {ten}:");
        TOKEN
            .lines()
            .find(|d| d.trim_start().starts_with("out property") && d.contains(&mau))
            .unwrap_or_else(|| panic!("token.slint không có {ten}"))
    }

    /// The two color codes of a token by mode: (dark, light).
    /// Hai mã màu của một token theo chế độ: (tối, sáng).
    fn hai_mau(ten: &str) -> ([f64; 3], [f64; 3]) {
        let dong = dong_token(ten);
        let ma: Vec<[f64; 3]> = dong
            .match_indices('#')
            .map(|(i, _)| {
                let h = &dong[i + 1..i + 7];
                let k = |a: usize| u8::from_str_radix(&h[a..a + 2], 16).unwrap() as f64;
                [k(0), k(2), k(4)]
            })
            .collect();
        (ma[0], ma[1])
    }

    /// Every color code on a token line, in order.
    /// Mọi mã màu trên một dòng token, theo thứ tự.
    fn day_mau(ten: &str) -> Vec<[f64; 3]> {
        let dong = dong_token(ten);
        dong.match_indices('#')
            .map(|(i, _)| {
                let h = &dong[i + 1..i + 7];
                let k = |a: usize| u8::from_str_radix(&h[a..a + 2], 16).unwrap() as f64;
                [k(0), k(2), k(4)]
            })
            .collect()
    }

    /// Settings group hues: nine per mode, and the glyph reaches 4.5:1 on its own chip (the hue
    /// laid at the chip opacity over the surface) in both modes.
    /// Màu theo nhóm Cài đặt: chín màu mỗi chế độ, và ký hiệu đạt 4.5:1 trên chính ô của nó (sắc
    /// đó phủ theo độ đục của ô lên nền mặt) ở cả hai chế độ.
    #[test]
    fn mau_nhom_du_tuong_phan() {
        for (ten, mat, do_duc) in [("mau_nhom_sang", MAT_SANG, 0.12), ("mau_nhom_toi", MAT_TOI, 0.16)] {
            let day = day_mau(ten);
            assert_eq!(day.len(), 9, "{ten}");
            for (i, mau) in day.iter().enumerate() {
                let o = phu(*mau, do_duc, mat);
                assert!(tuong_phan(*mau, o) >= 4.5, "{ten}[{i}] trên ô: {:.2}", tuong_phan(*mau, o));
                assert!(tuong_phan(*mau, mat) >= 4.5, "{ten}[{i}] trên mặt: {:.2}", tuong_phan(*mau, mat));
            }
        }
    }

    /// Opacity sequence of a token, e.g. `duc_nen: [0.25, 0.65, 0.5, 1.0]`.
    /// Dãy độ đục của một token, ví dụ `duc_nen: [0.25, 0.65, 0.5, 1.0]`.
    fn day_duc(ten: &str) -> Vec<f64> {
        let dong = dong_token(ten);
        // Skips `<[float]>`: the values come after the colon.
        // Bỏ qua `<[float]>`: dãy giá trị nằm sau dấu hai chấm.
        let dong = &dong[dong.find(':').unwrap()..];
        let trong = &dong[dong.find('[').unwrap() + 1..dong.rfind(']').unwrap()];
        trong.split(',').map(|s| s.trim().parse().unwrap()).collect()
    }

    fn phu(tren: [f64; 3], do_duc: f64, duoi: [f64; 3]) -> [f64; 3] {
        pha(duoi, tren, do_duc)
    }

    /// Text reaches 4.5:1 (borders and accent used as graphics reach 3:1) on the window
    /// background, content frame, left pane and right pane (5% accent overlay) in every material,
    /// with the worst-case backdrop. Backdrop model (sRGB gray, from WinUI material parameters
    /// plus margin): Mica light tint #F3F3F3 luminosity 1.0 → [228, 255],
    /// dark #202020 → [0, 51]; Mica Alt light #DADADA → [204, 236], dark #0A0A0A →
    /// [0, 40]; Acrylic light #FCFCFC luminosity 0.85 → [225, 255], dark #2C2C2C 0.96 → [0, 80].
    /// Solid color: no backdrop, every layer fully opaque.
    /// Chữ đạt 4.5:1 (đường viền, màu nhấn dùng làm hình đạt 3:1) trên nền cửa
    /// sổ, khung nội dung, ngăn trái và ngăn phải (phủ 5% nhấn) ở mọi chất liệu,
    /// với backdrop xấu nhất. Mô hình backdrop (xám sRGB, theo thông số vật liệu
    /// của WinUI có thêm biên): Mica sáng tint #F3F3F3 độ sáng 1.0 → [228, 255],
    /// tối #202020 → [0, 51]; Mica Alt sáng #DADADA → [204, 236], tối #0A0A0A →
    /// [0, 40]; Acrylic sáng #FCFCFC độ sáng 0.85 → [225, 255], tối #2C2C2C 0.96 → [0, 80].
    /// Màu đặc: không có backdrop, mọi lớp đục hẳn.
    #[test]
    fn chat_lieu_giu_chu_du_tuong_phan() {
        let (duc_nen, duc_khung, duc_ngan) = (day_duc("duc_nen"), day_duc("duc_khung"), day_duc("duc_ngan"));
        assert_eq!(duc_nen.len(), 4);
        assert_eq!((duc_nen[3], duc_khung[3], duc_ngan[3]), (1.0, 1.0, 1.0), "màu đặc phải đục hẳn");
        let mo_hinh: [[(f64, f64); 2]; 4] = [[(228.0, 255.0), (0.0, 51.0)], [(204.0, 236.0), (0.0, 40.0)], [(225.0, 255.0), (0.0, 80.0)], [(128.0, 128.0), (128.0, 128.0)]];
        let nhan = (EHD_TOI, EHD_SANG);
        for chat_lieu in 0..4 {
            // mo_hinh[..][0] is the light backdrop, [1] the dark backdrop.
            // mo_hinh[..][0] là backdrop sáng, [1] là backdrop tối.
            for (toi, so) in [(true, 1usize), (false, 0usize)] {
                let chon = |(t, s): ([f64; 3], [f64; 3])| if toi { t } else { s };
                let (nen, mat) = (chon(hai_mau("nen")), chon(hai_mau("mat")));
                let mau_nhan = chon(nhan);
                let (thap, cao) = mo_hinh[chat_lieu][so];
                for xam in [thap, cao] {
                    let bd = [xam; 3];
                    let lop_nen = phu(nen, duc_nen[chat_lieu], bd);
                    let lop_khung = phu(mat, duc_khung[chat_lieu], lop_nen);
                    let lop_ngan = phu(mat, duc_ngan[chat_lieu], lop_khung);
                    let lop_phai = phu(pha(mat, mau_nhan, 0.05), duc_ngan[chat_lieu], lop_khung);
                    for (ten_lop, lop) in [("nền", lop_nen), ("khung", lop_khung), ("ngăn", lop_ngan), ("ngăn phải", lop_phai)] {
                        for ten_chu in ["chu", "chu_2", "chu_3"] {
                            let tp = tuong_phan(chon(hai_mau(ten_chu)), lop);
                            assert!(tp >= 4.5, "chất liệu {chat_lieu} tối={toi} backdrop {xam}: {ten_chu} trên {ten_lop} chỉ {tp:.2}:1");
                        }
                        let tp = tuong_phan(mau_nhan, lop);
                        assert!(tp >= 3.0, "chất liệu {chat_lieu} tối={toi}: màu nhấn trên {ten_lop} chỉ {tp:.2}:1");
                    }
                }
            }
        }
    }

    /// Inactive tab text (`chu` on `nen_tab` on `nen_cua_so`), including on hover
    /// (`ro` overlay = 6% text), reaches 4.5:1 against EVERY gray backdrop 0…255 in every
    /// material and both modes: does not rely on the backdrop matching the app's
    /// mode (light Mica behind a dark UI has been seen making tab text nearly vanish).
    /// Chữ của tab chưa mở (`chu` trên `nen_tab` trên `nen_cua_so`), cả khi rê
    /// chuột (phủ `ro` = chữ 6%), đạt 4.5:1 với MỌI backdrop xám 0…255 ở mọi
    /// chất liệu và cả hai chế độ: không dựa vào việc backdrop cùng chế độ với
    /// ứng dụng (đã thấy Mica sáng sau giao diện tối làm chữ tab gần như mất).
    #[test]
    fn tab_chua_mo_du_tuong_phan() {
        let (duc_nen, duc_tab) = (day_duc("duc_nen"), day_duc("duc_tab"));
        assert_eq!(duc_tab.len(), 4);
        for chat_lieu in 0..4 {
            for toi in [true, false] {
                let chon = |(t, s): ([f64; 3], [f64; 3])| if toi { t } else { s };
                let (nen, chu) = (chon(hai_mau("nen")), chon(hai_mau("chu")));
                for xam in 0..=255 {
                    let lop = phu(nen, duc_tab[chat_lieu], phu(nen, duc_nen[chat_lieu], [xam as f64; 3]));
                    for (ten, nen_tab) in [("thường", lop), ("rê chuột", phu(chu, 0.06, lop))] {
                        let tp = tuong_phan(chu, nen_tab);
                        assert!(tp >= 4.5, "chất liệu {chat_lieu} tối={toi} backdrop {xam}: chữ tab ({ten}) chỉ {tp:.2}:1");
                    }
                }
            }
        }
    }

    #[test]
    fn mau_nhat_duoc_lam_sam() {
        let vang = [255.0, 220.0, 0.0];
        let ket_qua = du_tuong_phan(vang, MAT_SANG, [0.0; 3]);
        assert!(tuong_phan(ket_qua, MAT_SANG) >= 4.5);
    }
}
