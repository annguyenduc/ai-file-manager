//! Đọc ghi registry. [`DangKyThat`] là HKEY_CURRENT_USER (không cần quyền quản
//! trị); [`DangKyMay`] là HKEY_LOCAL_MACHINE (đọc thì quyền thường, ghi thì chỉ
//! bộ cài chạy quyền quản trị, cho mục gỡ).
//!
//! Mọi đường dẫn khoá ở đây tính từ gốc (ví dụ `Software\Classes\Directory\shell`).
//! Tên giá trị rỗng là giá trị mặc định của khoá. Giá trị giữ nguyên dạng thô
//! (kiểu + byte) để sao lưu và trả lại đúng như cũ.
//!
//! Có hai bản: [`DangKyThat`] gọi Windows; [`DangKyGia`] nằm trong bộ nhớ để
//! kiểm thử mà không đụng registry của máy.

use std::collections::BTreeMap;

pub const REG_SZ: u32 = 1;
pub const REG_EXPAND_SZ: u32 = 2;
pub const REG_DWORD: u32 = 4;

/// Một giá trị registry ở dạng thô.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiaTri {
    pub kieu: u32,
    pub du_lieu: Vec<u8>,
}

impl GiaTri {
    /// Chuỗi REG_SZ (UTF-16, kết thúc bằng 0).
    pub fn chuoi(s: &str) -> GiaTri {
        let du_lieu = s.encode_utf16().chain(std::iter::once(0)).flat_map(u16::to_le_bytes).collect();
        GiaTri { kieu: REG_SZ, du_lieu }
    }

    pub fn so(v: u32) -> GiaTri {
        GiaTri { kieu: REG_DWORD, du_lieu: v.to_le_bytes().to_vec() }
    }

    /// Đọc thành chuỗi nếu là REG_SZ / REG_EXPAND_SZ.
    pub fn thanh_chuoi(&self) -> Option<String> {
        if self.kieu != REG_SZ && self.kieu != REG_EXPAND_SZ {
            return None;
        }
        let u: Vec<u16> = self.du_lieu.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let het = u.iter().position(|&c| c == 0).unwrap_or(u.len());
        Some(String::from_utf16_lossy(&u[..het]))
    }
}

/// Những việc cần làm với registry (một gốc: HKCU hoặc HKLM).
pub trait DangKy {
    fn co_khoa(&self, khoa: &str) -> bool;
    fn doc(&self, khoa: &str, ten: &str) -> Option<GiaTri>;
    /// Ghi một giá trị; tạo khoá (và các khoá cha) nếu chưa có.
    fn ghi(&self, khoa: &str, ten: &str, gia_tri: &GiaTri) -> Result<(), String>;
    /// Xoá một giá trị (không có thì thôi).
    fn xoa_gia_tri(&self, khoa: &str, ten: &str) -> Result<(), String>;
    /// Xoá khoá nếu nó không còn giá trị nào và không còn khoá con. Trả `true` nếu đã xoá.
    fn xoa_khoa_neu_rong(&self, khoa: &str) -> Result<bool, String>;
    /// Xoá khoá cùng mọi khoá con (không có thì thôi).
    fn xoa_cay(&self, khoa: &str) -> Result<(), String>;

    fn doc_chuoi(&self, khoa: &str, ten: &str) -> Option<String> {
        self.doc(khoa, ten).and_then(|g| g.thanh_chuoi())
    }
}

/// Các khoá cha của một khoá, từ ngắn tới dài, gồm cả chính nó.
/// `a\b\c` → `a`, `a\b`, `a\b\c`.
pub fn cac_khoa_cha(khoa: &str) -> Vec<String> {
    let mut ra = Vec::new();
    let mut dang = String::new();
    for phan in khoa.split('\\').filter(|p| !p.is_empty()) {
        if !dang.is_empty() {
            dang.push('\\');
        }
        dang.push_str(phan);
        ra.push(dang.clone());
    }
    ra
}

// ---------------------------------------------------------------- bản thật

#[cfg(windows)]
mod that {
    use super::*;
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteKeyW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW, RegQueryInfoKeyW, RegQueryValueExW,
        RegSetValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_READ, KEY_SET_VALUE, KEY_WRITE,
        REG_OPTION_NON_VOLATILE,
    };

    fn rong(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Khoá đang mở, tự đóng.
    struct Khoa(HKEY);
    impl Drop for Khoa {
        fn drop(&mut self) {
            // SAFETY: khoá do RegOpenKeyExW / RegCreateKeyExW mở.
            unsafe { RegCloseKey(self.0) };
        }
    }

    /// Một gốc registry (HKCU hoặc HKLM) và tên để báo lỗi.
    struct Goc(HKEY, &'static str);

    impl Goc {
        fn mo(&self, khoa: &str, quyen: u32) -> Option<Khoa> {
            let ten = rong(khoa);
            let mut h: HKEY = std::ptr::null_mut();
            // SAFETY: chuỗi kết thúc bằng 0; con trỏ tới biến cục bộ.
            let ma = unsafe { RegOpenKeyExW(self.0, ten.as_ptr(), 0, quyen, &mut h) };
            (ma == ERROR_SUCCESS).then_some(Khoa(h))
        }

        fn loi(&self, viec: &str, khoa: &str, ma: u32) -> String {
            if loi::ngon_ngu::la_tieng_viet() {
                return format!("Không {viec} khoá {}\\{khoa} (mã {ma}).", self.1);
            }
            // English verb for the Vietnamese one passed by the callers.
            // Động từ tiếng Anh ứng với cụm tiếng Việt nơi gọi truyền vào.
            let lam = match viec {
                "tạo được" => "create",
                "ghi được" => "write",
                "xoá được giá trị trong" => "delete a value in",
                "xoá được" => "delete",
                khac => khac,
            };
            format!("Couldn't {lam} key {}\\{khoa} (code {ma}).", self.1)
        }

        fn co_khoa(&self, khoa: &str) -> bool {
            self.mo(khoa, KEY_READ).is_some()
        }

        fn doc(&self, khoa: &str, ten: &str) -> Option<GiaTri> {
            let k = self.mo(khoa, KEY_QUERY_VALUE)?;
            let ten = rong(ten);
            let (mut kieu, mut dai) = (0u32, 0u32);
            // SAFETY: hỏi độ dài trước (bộ đệm rỗng).
            let ma = unsafe { RegQueryValueExW(k.0, ten.as_ptr(), std::ptr::null(), &mut kieu, std::ptr::null_mut(), &mut dai) };
            if ma != ERROR_SUCCESS {
                return None;
            }
            let mut du_lieu = vec![0u8; dai as usize];
            // SAFETY: bộ đệm đúng độ dài vừa hỏi.
            let ma = unsafe { RegQueryValueExW(k.0, ten.as_ptr(), std::ptr::null(), &mut kieu, du_lieu.as_mut_ptr(), &mut dai) };
            if ma != ERROR_SUCCESS {
                return None;
            }
            du_lieu.truncate(dai as usize);
            Some(GiaTri { kieu, du_lieu })
        }

        fn ghi(&self, khoa: &str, ten: &str, gia_tri: &GiaTri) -> Result<(), String> {
            let ten_khoa = rong(khoa);
            let mut h: HKEY = std::ptr::null_mut();
            // SAFETY: chuỗi kết thúc bằng 0; con trỏ tới biến cục bộ.
            let ma = unsafe {
                RegCreateKeyExW(
                    self.0,
                    ten_khoa.as_ptr(),
                    0,
                    std::ptr::null(),
                    REG_OPTION_NON_VOLATILE,
                    KEY_WRITE,
                    std::ptr::null(),
                    &mut h,
                    std::ptr::null_mut(),
                )
            };
            if ma != ERROR_SUCCESS {
                return Err(self.loi("tạo được", khoa, ma));
            }
            let k = Khoa(h);
            let ten = rong(ten);
            // SAFETY: bộ đệm và độ dài khớp nhau.
            let ma = unsafe { RegSetValueExW(k.0, ten.as_ptr(), 0, gia_tri.kieu, gia_tri.du_lieu.as_ptr(), gia_tri.du_lieu.len() as u32) };
            if ma != ERROR_SUCCESS {
                return Err(self.loi("ghi được", khoa, ma));
            }
            Ok(())
        }

        fn xoa_gia_tri(&self, khoa: &str, ten: &str) -> Result<(), String> {
            let Some(k) = self.mo(khoa, KEY_SET_VALUE) else { return Ok(()) };
            let ten = rong(ten);
            // SAFETY: chuỗi kết thúc bằng 0.
            let ma = unsafe { RegDeleteValueW(k.0, ten.as_ptr()) };
            if ma == ERROR_SUCCESS || ma == ERROR_FILE_NOT_FOUND {
                Ok(())
            } else {
                Err(self.loi("xoá được giá trị trong", khoa, ma))
            }
        }

        fn xoa_khoa_neu_rong(&self, khoa: &str) -> Result<bool, String> {
            let Some(k) = self.mo(khoa, KEY_READ) else { return Ok(false) };
            let (mut so_con, mut so_gia_tri) = (0u32, 0u32);
            // SAFETY: chỉ hỏi số khoá con và số giá trị.
            let ma = unsafe {
                RegQueryInfoKeyW(
                    k.0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    &mut so_con,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    &mut so_gia_tri,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            drop(k);
            if ma != ERROR_SUCCESS || so_con > 0 || so_gia_tri > 0 {
                return Ok(false);
            }
            let ten = rong(khoa);
            // SAFETY: chuỗi kết thúc bằng 0.
            let ma = unsafe { RegDeleteKeyW(self.0, ten.as_ptr()) };
            if ma == ERROR_SUCCESS {
                Ok(true)
            } else {
                Err(self.loi("xoá được", khoa, ma))
            }
        }

        fn xoa_cay(&self, khoa: &str) -> Result<(), String> {
            if !self.co_khoa(khoa) {
                return Ok(());
            }
            let ten = rong(khoa);
            // SAFETY: chuỗi kết thúc bằng 0.
            let ma = unsafe { RegDeleteTreeW(self.0, ten.as_ptr()) };
            if ma != ERROR_SUCCESS && ma != ERROR_FILE_NOT_FOUND {
                return Err(self.loi("xoá được", khoa, ma));
            }
            // RegDeleteTreeW xoá nội dung; khoá gốc thì xoá nốt.
            // SAFETY: chuỗi kết thúc bằng 0.
            let ma = unsafe { RegDeleteKeyW(self.0, ten.as_ptr()) };
            if ma == ERROR_SUCCESS || ma == ERROR_FILE_NOT_FOUND {
                Ok(())
            } else {
                Err(self.loi("xoá được", khoa, ma))
            }
        }
    }

    macro_rules! dang_ky_goc {
        ($ten:ident, $goc:expr, $chu:literal) => {
            impl DangKy for $ten {
                fn co_khoa(&self, khoa: &str) -> bool {
                    Goc($goc, $chu).co_khoa(khoa)
                }
                fn doc(&self, khoa: &str, ten: &str) -> Option<GiaTri> {
                    Goc($goc, $chu).doc(khoa, ten)
                }
                fn ghi(&self, khoa: &str, ten: &str, gia_tri: &GiaTri) -> Result<(), String> {
                    Goc($goc, $chu).ghi(khoa, ten, gia_tri)
                }
                fn xoa_gia_tri(&self, khoa: &str, ten: &str) -> Result<(), String> {
                    Goc($goc, $chu).xoa_gia_tri(khoa, ten)
                }
                fn xoa_khoa_neu_rong(&self, khoa: &str) -> Result<bool, String> {
                    Goc($goc, $chu).xoa_khoa_neu_rong(khoa)
                }
                fn xoa_cay(&self, khoa: &str) -> Result<(), String> {
                    Goc($goc, $chu).xoa_cay(khoa)
                }
            }
        };
    }

    /// Registry thật của người dùng hiện tại (HKCU).
    pub struct DangKyThat;
    dang_ky_goc!(DangKyThat, HKEY_CURRENT_USER, "HKCU");

    /// Registry thật của máy (HKLM). Đọc được bằng quyền thường; ghi, xoá cần
    /// quyền quản trị (chỉ bộ cài dùng để ghi mục gỡ).
    pub struct DangKyMay;
    dang_ky_goc!(DangKyMay, HKEY_LOCAL_MACHINE, "HKLM");
}

#[cfg(windows)]
pub use that::{DangKyMay, DangKyThat};

// ---------------------------------------------------------------- bản giả

/// Registry giả trong bộ nhớ (để kiểm thử). Tên khoá so không phân biệt hoa thường như Windows.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DangKyGia {
    /// khoá (chữ thường) → (tên giá trị chữ thường → giá trị).
    pub khoa: std::cell::RefCell<BTreeMap<String, BTreeMap<String, GiaTri>>>,
}

impl DangKyGia {
    fn chuan(s: &str) -> String {
        s.to_lowercase()
    }

    /// Tạo sẵn một khoá rỗng.
    pub fn tao_khoa(&self, khoa: &str) {
        let mut k = self.khoa.borrow_mut();
        for cha in cac_khoa_cha(khoa) {
            k.entry(Self::chuan(&cha)).or_default();
        }
    }

    fn co_con(&self, khoa: &str) -> bool {
        let tien_to = format!("{}\\", Self::chuan(khoa));
        self.khoa.borrow().keys().any(|k| k.starts_with(&tien_to))
    }
}

impl DangKy for DangKyGia {
    fn co_khoa(&self, khoa: &str) -> bool {
        self.khoa.borrow().contains_key(&Self::chuan(khoa))
    }

    fn doc(&self, khoa: &str, ten: &str) -> Option<GiaTri> {
        self.khoa.borrow().get(&Self::chuan(khoa))?.get(&Self::chuan(ten)).cloned()
    }

    fn ghi(&self, khoa: &str, ten: &str, gia_tri: &GiaTri) -> Result<(), String> {
        self.tao_khoa(khoa);
        self.khoa.borrow_mut().get_mut(&Self::chuan(khoa)).unwrap().insert(Self::chuan(ten), gia_tri.clone());
        Ok(())
    }

    fn xoa_gia_tri(&self, khoa: &str, ten: &str) -> Result<(), String> {
        if let Some(k) = self.khoa.borrow_mut().get_mut(&Self::chuan(khoa)) {
            k.remove(&Self::chuan(ten));
        }
        Ok(())
    }

    fn xoa_khoa_neu_rong(&self, khoa: &str) -> Result<bool, String> {
        let c = Self::chuan(khoa);
        let rong = self.khoa.borrow().get(&c).map(|k| k.is_empty()).unwrap_or(false);
        if rong && !self.co_con(khoa) {
            self.khoa.borrow_mut().remove(&c);
            return Ok(true);
        }
        Ok(false)
    }

    fn xoa_cay(&self, khoa: &str) -> Result<(), String> {
        let c = Self::chuan(khoa);
        let tien_to = format!("{c}\\");
        self.khoa.borrow_mut().retain(|k, _| *k != c && !k.starts_with(&tien_to));
        Ok(())
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn chuoi_va_khoa_cha() {
        let g = GiaTri::chuoi("Mở bằng Quản lý tệp");
        assert_eq!(g.thanh_chuoi().as_deref(), Some("Mở bằng Quản lý tệp"));
        assert_eq!(GiaTri::so(3).thanh_chuoi(), None);
        assert_eq!(cac_khoa_cha(r"a\b\c"), vec!["a", r"a\b", r"a\b\c"]);
    }

    #[test]
    fn dang_ky_gia_xoa_khoa_rong() {
        let dk = DangKyGia::default();
        dk.ghi(r"A\B\C", "", &GiaTri::chuoi("x")).unwrap();
        assert!(dk.co_khoa(r"a\b"));
        assert!(!dk.xoa_khoa_neu_rong(r"A\B").unwrap(), "còn khoá con");
        dk.xoa_gia_tri(r"A\B\C", "").unwrap();
        assert!(dk.xoa_khoa_neu_rong(r"A\B\C").unwrap());
        assert!(dk.xoa_khoa_neu_rong(r"A\B").unwrap());
        dk.xoa_cay("A").unwrap();
        assert!(!dk.co_khoa("A"));
    }
}
