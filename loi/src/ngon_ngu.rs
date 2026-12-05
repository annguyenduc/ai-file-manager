//! UI language: English or Vietnamese. One global choice for the whole process.
//! Ngôn ngữ giao diện: tiếng Anh hoặc tiếng Việt, một lựa chọn chung cho cả tiến trình.
//!
//! Rust code writes each user-visible string in both languages at the call site:
//! Mã Rust viết mỗi câu người dùng thấy bằng cả hai thứ tiếng ngay tại chỗ dùng:
//!
//! ```
//! use loi::ngon_ngu::tr;
//! let nhan = tr("New folder", "Thư mục mới");
//! let n = 3;
//! let cau = loi::trf!("{n} items", "{n} mục");
//! # let _ = (nhan, cau);
//! ```
//!
//! The `.slint` files use Slint's own `@tr("English")` with a bundled Vietnamese `.po`.
//! Tệp `.slint` dùng `@tr("English")` của Slint cùng tệp `.po` tiếng Việt nhúng sẵn.

use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering};

/// A display language.
/// Một ngôn ngữ hiển thị.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NgonNgu {
    En,
    Vi,
}

impl NgonNgu {
    /// Language code for `slint::select_bundled_translation` ("" is the English source).
    /// Mã cho `slint::select_bundled_translation` ("" là tiếng Anh gốc).
    pub fn ma_slint(self) -> &'static str {
        match self {
            NgonNgu::En => "",
            NgonNgu::Vi => "vi",
        }
    }

    /// Name of the language in that language.
    /// Tên ngôn ngữ viết bằng chính ngôn ngữ đó.
    pub fn ten_rieng(self) -> &'static str {
        match self {
            NgonNgu::En => "English",
            NgonNgu::Vi => "Tiếng Việt",
        }
    }
}

/// The setting the user picks: Auto (follow Windows), English or Vietnamese.
/// Cài đặt người dùng chọn: Tự động (theo Windows), tiếng Anh hoặc tiếng Việt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LuaChon {
    #[default]
    TuDong,
    En,
    Vi,
}

impl LuaChon {
    /// Values stored in the settings file, in the order of the Settings segments.
    /// Giá trị ghi trong tệp cài đặt, theo thứ tự phân đoạn trong bảng Cài đặt.
    pub const TEN: [&'static str; 3] = ["tu_dong", "en", "vi"];

    /// Position in [`LuaChon::TEN`] (0 Auto, 1 English, 2 Vietnamese).
    /// Vị trí trong [`LuaChon::TEN`] (0 Tự động, 1 tiếng Anh, 2 tiếng Việt).
    pub fn so(self) -> i32 {
        match self {
            LuaChon::TuDong => 0,
            LuaChon::En => 1,
            LuaChon::Vi => 2,
        }
    }

    /// From a position; anything else is Auto.
    /// Từ vị trí; giá trị khác là Tự động.
    pub fn tu_so(so: i32) -> LuaChon {
        match so {
            1 => LuaChon::En,
            2 => LuaChon::Vi,
            _ => LuaChon::TuDong,
        }
    }

    /// Stored name of this choice.
    /// Tên ghi xuống tệp của lựa chọn này.
    pub fn ten(self) -> &'static str {
        LuaChon::TEN[self.so() as usize]
    }

    /// From a stored name; unknown or missing is Auto.
    /// Từ tên đã ghi; không có hoặc lạ thì là Tự động.
    pub fn tu_ten(ten: Option<&str>) -> LuaChon {
        match ten.map(str::trim) {
            Some("en") => LuaChon::En,
            Some("vi") => LuaChon::Vi,
            _ => LuaChon::TuDong,
        }
    }

    /// The language this choice means, with `windows` as the Windows display language.
    /// Ngôn ngữ ứng với lựa chọn này, `windows` là ngôn ngữ hiển thị của Windows.
    pub fn giai_voi(self, windows: NgonNgu) -> NgonNgu {
        match self {
            LuaChon::TuDong => windows,
            LuaChon::En => NgonNgu::En,
            LuaChon::Vi => NgonNgu::Vi,
        }
    }

    /// The language this choice means on this machine.
    /// Ngôn ngữ ứng với lựa chọn này trên máy đang chạy.
    pub fn giai(self) -> NgonNgu {
        self.giai_voi(cua_windows())
    }
}

/// Maps a culture name such as "vi-VN" or "en-US": `vi*` is Vietnamese, anything else English.
/// Đổi tên văn hoá như "vi-VN", "en-US": `vi*` là tiếng Việt, còn lại là tiếng Anh.
pub fn tu_van_hoa(ten: &str) -> NgonNgu {
    let ten = ten.trim();
    let goc = ten.split(['-', '_']).next().unwrap_or("");
    if goc.eq_ignore_ascii_case("vi") {
        NgonNgu::Vi
    } else {
        NgonNgu::En
    }
}

/// Windows display language of the current user (Vietnamese if the UI culture is `vi*`).
/// Ngôn ngữ hiển thị Windows của người dùng (tiếng Việt khi văn hoá giao diện là `vi*`).
#[cfg(windows)]
pub fn cua_windows() -> NgonNgu {
    use windows_sys::Win32::Globalization::{GetUserDefaultUILanguage, GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
    // First preferred UI language name (a list of strings separated by NUL).
    // Tên ngôn ngữ giao diện ưu tiên đầu tiên (danh sách chuỗi cách nhau bởi NUL).
    let mut so = 0u32;
    let mut dai = 0u32;
    // SAFETY: size query with a null buffer, then a buffer of the size Windows returned.
    // AN TOÀN: hỏi cỡ với bộ đệm rỗng, rồi đưa bộ đệm đúng cỡ Windows trả về.
    unsafe {
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut so, std::ptr::null_mut(), &mut dai) != 0 && dai > 1 {
            let mut dem = vec![0u16; dai as usize];
            if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut so, dem.as_mut_ptr(), &mut dai) != 0 {
                let het = dem.iter().position(|&c| c == 0).unwrap_or(dem.len());
                if het > 0 {
                    return tu_van_hoa(&String::from_utf16_lossy(&dem[..het]));
                }
            }
        }
        // LANGID: primary language 0x2A is Vietnamese.
        // LANGID: ngôn ngữ chính 0x2A là tiếng Việt.
        if GetUserDefaultUILanguage() & 0x3FF == 0x2A {
            NgonNgu::Vi
        } else {
            NgonNgu::En
        }
    }
}

#[cfg(not(windows))]
pub fn cua_windows() -> NgonNgu {
    let ten = std::env::var("LANG").unwrap_or_default();
    tu_van_hoa(&ten)
}

/// 0 not chosen yet, 1 English, 2 Vietnamese.
/// 0 chưa chọn, 1 tiếng Anh, 2 tiếng Việt.
static HIEN_TAI: AtomicU8 = AtomicU8::new(0);

thread_local! {
    /// Per-thread override (tests that need English without touching the global).
    /// Ghi đè riêng một luồng (kiểm thử cần tiếng Anh mà không đổi giá trị chung).
    static RIENG: Cell<Option<NgonNgu>> = const { Cell::new(None) };
}

fn ma(n: NgonNgu) -> u8 {
    match n {
        NgonNgu::En => 1,
        NgonNgu::Vi => 2,
    }
}

/// Sets the language of the whole process (startup, or the Settings choice changed).
/// Đặt ngôn ngữ cho cả tiến trình (lúc khởi động, hoặc khi đổi trong Cài đặt).
pub fn dat(n: NgonNgu) {
    HIEN_TAI.store(ma(n), Ordering::Relaxed);
}

/// Overrides the language for the current thread only; `None` removes the override.
/// Ghi đè ngôn ngữ chỉ cho luồng hiện tại; `None` bỏ ghi đè.
pub fn dat_cho_luong(n: Option<NgonNgu>) {
    RIENG.with(|r| r.set(n));
}

/// Current language. Before anything is set, the Windows display language (then kept).
/// Ngôn ngữ hiện tại. Khi chưa đặt gì: ngôn ngữ hiển thị của Windows (rồi giữ luôn).
pub fn hien_tai() -> NgonNgu {
    if let Some(n) = RIENG.with(Cell::get) {
        return n;
    }
    match HIEN_TAI.load(Ordering::Relaxed) {
        1 => NgonNgu::En,
        2 => NgonNgu::Vi,
        _ => {
            let n = cua_windows();
            let _ = HIEN_TAI.compare_exchange(0, ma(n), Ordering::Relaxed, Ordering::Relaxed);
            n
        }
    }
}

/// True when the current language is Vietnamese.
/// Đúng khi ngôn ngữ hiện tại là tiếng Việt.
pub fn la_tieng_viet() -> bool {
    hien_tai() == NgonNgu::Vi
}

/// Picks the text for the current language.
/// Chọn câu theo ngôn ngữ hiện tại.
pub fn tr<'a>(en: &'a str, vi: &'a str) -> &'a str {
    chon(hien_tai(), en, vi)
}

/// Picks the text for a given language.
/// Chọn câu theo một ngôn ngữ cho trước.
pub fn chon<'a>(n: NgonNgu, en: &'a str, vi: &'a str) -> &'a str {
    match n {
        NgonNgu::En => en,
        NgonNgu::Vi => vi,
    }
}

/// Formats in the current language: `trf!("{n} items", "{n} mục")`, extra arguments like `format!`.
/// Định dạng theo ngôn ngữ hiện tại: `trf!("{n} items", "{n} mục")`, thêm đối số như `format!`.
#[macro_export]
macro_rules! trf {
    ($en:literal, $vi:literal $(, $doi:expr)* $(,)?) => {
        match $crate::ngon_ngu::hien_tai() {
            $crate::ngon_ngu::NgonNgu::En => format!($en $(, $doi)*),
            $crate::ngon_ngu::NgonNgu::Vi => format!($vi $(, $doi)*),
        }
    };
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn van_hoa_vi_la_tieng_viet_con_lai_tieng_anh() {
        for ten in ["vi", "vi-VN", "VI-vn", "vi_VN", " vi-VN "] {
            assert_eq!(tu_van_hoa(ten), NgonNgu::Vi, "{ten}");
        }
        for ten in ["en-US", "en-GB", "fr-FR", "zh-Hans-CN", "", "vie", "v"] {
            assert_eq!(tu_van_hoa(ten), NgonNgu::En, "{ten}");
        }
    }

    #[test]
    fn lua_chon_doc_ghi_va_giai() {
        assert_eq!(LuaChon::tu_ten(None), LuaChon::TuDong);
        assert_eq!(LuaChon::tu_ten(Some("la")), LuaChon::TuDong);
        assert_eq!(LuaChon::tu_ten(Some("en")), LuaChon::En);
        assert_eq!(LuaChon::tu_ten(Some(" vi ")), LuaChon::Vi);
        for lc in [LuaChon::TuDong, LuaChon::En, LuaChon::Vi] {
            assert_eq!(LuaChon::tu_ten(Some(lc.ten())), lc);
            assert_eq!(LuaChon::tu_so(lc.so()), lc);
        }
        assert_eq!(LuaChon::tu_so(7), LuaChon::TuDong);
        // Auto follows Windows; an explicit choice ignores it.
        // Tự động theo Windows; chọn hẳn thì bỏ qua Windows.
        assert_eq!(LuaChon::TuDong.giai_voi(NgonNgu::Vi), NgonNgu::Vi);
        assert_eq!(LuaChon::TuDong.giai_voi(NgonNgu::En), NgonNgu::En);
        assert_eq!(LuaChon::En.giai_voi(NgonNgu::Vi), NgonNgu::En);
        assert_eq!(LuaChon::Vi.giai_voi(NgonNgu::En), NgonNgu::Vi);
        assert_eq!(LuaChon::default().giai(), cua_windows());
    }

    #[test]
    fn chon_cau_theo_ngon_ngu() {
        assert_eq!(chon(NgonNgu::En, "New folder", "Thư mục mới"), "New folder");
        assert_eq!(chon(NgonNgu::Vi, "New folder", "Thư mục mới"), "Thư mục mới");
        assert_eq!(NgonNgu::En.ma_slint(), "");
        assert_eq!(NgonNgu::Vi.ma_slint(), "vi");
    }

    #[test]
    fn tr_va_trf_theo_luong() {
        let n = 3;
        dat_cho_luong(Some(NgonNgu::En));
        assert_eq!(tr("Copy path", "Sao chép đường dẫn"), "Copy path");
        assert_eq!(crate::trf!("{n} items", "{n} mục"), "3 items");
        assert_eq!(crate::trf!("{} of {}", "{} trên {}", 1, 2), "1 of 2");
        assert!(!la_tieng_viet());
        dat_cho_luong(Some(NgonNgu::Vi));
        assert_eq!(tr("Copy path", "Sao chép đường dẫn"), "Sao chép đường dẫn");
        assert_eq!(crate::trf!("{n} items", "{n} mục"), "3 mục");
        assert_eq!(crate::trf!("{} of {}", "{1} có {0}", 1, 2), "2 có 1");
        assert!(la_tieng_viet());
        dat_cho_luong(None);
    }

    #[test]
    fn dat_chung_ap_cho_luong_khac() {
        // Only Vietnamese is ever set globally in tests, so parallel tests agree.
        // Kiểm thử chỉ đặt chung tiếng Việt, nên các kiểm thử chạy song song không giẫm nhau.
        dat(NgonNgu::Vi);
        let o_luong_khac = std::thread::spawn(|| tr("Done", "Xong")).join().unwrap();
        assert_eq!(o_luong_khac, "Xong");
        // The per-thread override wins over the global value.
        // Ghi đè riêng luồng thắng giá trị chung.
        dat_cho_luong(Some(NgonNgu::En));
        assert_eq!(tr("Done", "Xong"), "Done");
        dat_cho_luong(None);
        assert_eq!(hien_tai(), NgonNgu::Vi);
    }
}
