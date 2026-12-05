//! Lối tắt `.lnk` qua COM của Windows (CLSID_ShellLink, IShellLinkW,
//! IPersistFile). windows-sys không có bảng hàm của giao diện COM, nên gọi theo
//! thứ tự hàm trong ShObjIdl_core.h / ObjIdl.h:
//! - IShellLinkW: 3 GetPath, 7 SetDescription, 9 SetWorkingDirectory,
//!   17 SetIconLocation, 20 SetPath.
//! - IPersistFile: 5 Load, 6 Save.

use loi::trf;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use windows_sys::core::{GUID, HRESULT};
use windows_sys::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};

const CLSID_SHELL_LINK: GUID = GUID::from_u128(0x00021401_0000_0000_c000_000000000046);
const IID_ISHELL_LINK_W: GUID = GUID::from_u128(0x000214f9_0000_0000_c000_000000000046);
const IID_IPERSIST_FILE: GUID = GUID::from_u128(0x0000010b_0000_0000_c000_000000000046);
const SLGP_RAWPATH: u32 = 4;

fn rong(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn rong_duong(p: &Path) -> Vec<u16> {
    rong(&p.to_string_lossy())
}

/// Bật COM cho luồng này (tắt khi rời phạm vi nếu chính mình bật).
pub(crate) struct Com(bool);
impl Com {
    pub(crate) fn mo() -> Com {
        // SAFETY: không có tham số con trỏ nào ngoài null.
        let hr = unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) };
        // S_OK / S_FALSE: phải gọi CoUninitialize; RPC_E_CHANGED_MODE: luồng đã có COM kiểu khác, dùng luôn.
        Com(hr >= 0)
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: cân với CoInitializeEx thành công ở trên.
            unsafe { CoUninitialize() };
        }
    }
}

/// Con trỏ giao diện COM, tự Release.
pub(crate) struct GiaoDien(pub(crate) *mut c_void);
impl GiaoDien {
    /// Hàm thứ `i` trong bảng hàm.
    pub(crate) unsafe fn ham<F: Copy>(&self, i: usize) -> F {
        let bang = *(self.0 as *const *const usize);
        std::mem::transmute_copy(&*bang.add(i))
    }

    pub(crate) unsafe fn hoi(&self, iid: &GUID) -> Result<GiaoDien, String> {
        let qi: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT = self.ham(0);
        let mut p = std::ptr::null_mut();
        kiem(qi(self.0, iid, &mut p), "QueryInterface")?;
        Ok(GiaoDien(p))
    }
}
impl Drop for GiaoDien {
    fn drop(&mut self) {
        // SAFETY: con trỏ COM còn sống, Release là hàm số 2.
        unsafe {
            let release: unsafe extern "system" fn(*mut c_void) -> u32 = self.ham(2);
            release(self.0);
        }
    }
}

pub(crate) fn kiem(hr: HRESULT, viec: &str) -> Result<(), String> {
    if hr < 0 {
        Err(format!("{viec} lỗi 0x{:08X}", hr as u32))
    } else {
        Ok(())
    }
}

unsafe fn tao_shell_link() -> Result<GiaoDien, String> {
    let mut p = std::ptr::null_mut();
    kiem(CoCreateInstance(&CLSID_SHELL_LINK, std::ptr::null_mut(), CLSCTX_INPROC_SERVER, &IID_ISHELL_LINK_W, &mut p), "Tạo lối tắt")?;
    Ok(GiaoDien(p))
}

type DatChuoi = unsafe extern "system" fn(*mut c_void, *const u16) -> HRESULT;

/// Tạo (hoặc ghi đè) lối tắt `lnk` trỏ tới `dich`.
pub fn tao(lnk: &Path, dich: &Path, mo_ta: &str) -> Result<(), String> {
    let _com = Com::mo();
    if let Some(cha) = lnk.parent() {
        std::fs::create_dir_all(cha).map_err(|e| trf!("Couldn't create the shortcut folder: {e}", "Không tạo được thư mục lối tắt: {e}"))?;
    }
    // SAFETY: gọi đúng chữ ký các hàm của IShellLinkW / IPersistFile; chuỗi kết thúc bằng 0.
    unsafe {
        let sl = tao_shell_link()?;
        let set_path: DatChuoi = sl.ham(20);
        kiem(set_path(sl.0, rong_duong(dich).as_ptr()), "Đặt đích lối tắt")?;
        if let Some(cha) = dich.parent() {
            let set_wd: DatChuoi = sl.ham(9);
            kiem(set_wd(sl.0, rong_duong(cha).as_ptr()), "Đặt thư mục làm việc")?;
        }
        let set_desc: DatChuoi = sl.ham(7);
        kiem(set_desc(sl.0, rong(mo_ta).as_ptr()), "Đặt mô tả")?;
        let set_icon: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> HRESULT = sl.ham(17);
        kiem(set_icon(sl.0, rong_duong(dich).as_ptr(), 0), "Đặt biểu tượng")?;
        let pf = sl.hoi(&IID_IPERSIST_FILE)?;
        let save: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> HRESULT = pf.ham(6);
        kiem(save(pf.0, rong_duong(lnk).as_ptr(), 1), "Lưu lối tắt")?;
    }
    Ok(())
}

/// Đích của một lối tắt (không có tệp hay đọc không được thì `None`).
pub fn doc_dich(lnk: &Path) -> Option<PathBuf> {
    if !lnk.is_file() {
        return None;
    }
    let _com = Com::mo();
    // SAFETY: như trên; bộ đệm GetPath đủ 32768 ký tự.
    unsafe {
        let sl = tao_shell_link().ok()?;
        let pf = sl.hoi(&IID_IPERSIST_FILE).ok()?;
        let load: unsafe extern "system" fn(*mut c_void, *const u16, u32) -> HRESULT = pf.ham(5);
        kiem(load(pf.0, rong_duong(lnk).as_ptr(), 0), "Đọc lối tắt").ok()?;
        let mut bo_dem = vec![0u16; 32768];
        let get_path: unsafe extern "system" fn(*mut c_void, *mut u16, i32, *mut c_void, u32) -> HRESULT = sl.ham(3);
        kiem(get_path(sl.0, bo_dem.as_mut_ptr(), bo_dem.len() as i32, std::ptr::null_mut(), SLGP_RAWPATH), "Đọc đích").ok()?;
        let dai = bo_dem.iter().position(|&c| c == 0).unwrap_or(0);
        (dai > 0).then(|| PathBuf::from(String::from_utf16_lossy(&bo_dem[..dai])))
    }
}

/// Xoá lối tắt nếu nó trỏ tới `dich` (không xoá lối tắt của người dùng tự đặt cùng tên).
pub fn xoa_neu_tro_toi(lnk: &Path, dich: &Path) -> Result<bool, String> {
    match doc_dich(lnk) {
        Some(d) if tich_hop::noi_cai::cung_duong(&d, dich) => {
            std::fs::remove_file(lnk).map_err(|e| {
                let l = lnk.display();
                trf!("Couldn't delete shortcut {l}: {e}", "Không xoá được lối tắt {l}: {e}")
            })?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    /// Tạo một lối tắt trong thư mục tạm của kiểm thử (không đụng menu Start,
    /// màn hình nền), đọc lại đích, xoá.
    #[test]
    fn tao_doc_xoa_loi_tat() {
        let thu = std::env::temp_dir().join(format!("bo_cai_kiem_thu_{}", std::process::id()));
        std::fs::create_dir_all(&thu).unwrap();
        let dich = thu.join("Thư mục có dấu").join("quanlytep.exe");
        std::fs::create_dir_all(dich.parent().unwrap()).unwrap();
        std::fs::write(&dich, b"MZ").unwrap();
        let lnk = thu.join("Quản lý tệp.lnk");
        tao(&lnk, &dich, "Quản lý tệp").unwrap();
        assert!(tich_hop::noi_cai::cung_duong(&doc_dich(&lnk).unwrap(), &dich));
        assert!(!xoa_neu_tro_toi(&lnk, &thu.join("khac.exe")).unwrap());
        assert!(xoa_neu_tro_toi(&lnk, &dich).unwrap());
        assert!(!lnk.exists());
        std::fs::remove_dir_all(&thu).unwrap();
    }
}
