//! Hộp chọn thư mục của Windows (IFileOpenDialog với FOS_PICKFOLDERS) cho nút
//! «Duyệt…». Gọi COM theo thứ tự hàm trong ShObjIdl_core.h (như `loi_tat`):
//! - IFileDialog: 3 Show, 9 SetOptions, 10 GetOptions, 12 SetFolder,
//!   17 SetTitle, 18 SetOkButtonLabel, 20 GetResult.
//! - IShellItem: 5 GetDisplayName.

use crate::loi_tat::{kiem, Com, GiaoDien};
use loi::ngon_ngu::tr;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use windows_sys::core::{GUID, HRESULT};
use windows_sys::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};

const CLSID_FILE_OPEN_DIALOG: GUID = GUID::from_u128(0xdc1c5a9c_e88a_4dde_a5a1_60f82a20aef7);
const IID_IFILE_OPEN_DIALOG: GUID = GUID::from_u128(0xd57c7288_d4ad_4768_be02_9d969532d960);
const IID_ISHELL_ITEM: GUID = GUID::from_u128(0x43826d1e_e718_42ee_bc55_a1e261c37bfe);
const FOS_NOCHANGEDIR: u32 = 0x8;
const FOS_PICKFOLDERS: u32 = 0x20;
const FOS_FORCEFILESYSTEM: u32 = 0x40;
const FOS_PATHMUSTEXIST: u32 = 0x800;
const SIGDN_FILESYSPATH: i32 = 0x8005_8000u32 as i32;

fn rong(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Mở hộp chọn thư mục (chặn đến khi đóng). `chu` là cửa sổ cha, `ban_dau` là
/// thư mục mở sẵn (thư mục có thật gần nhất). Trả `None` nếu người dùng huỷ.
pub fn chon_thu_muc(chu: *mut c_void, ban_dau: Option<&Path>) -> Result<Option<PathBuf>, String> {
    let _com = Com::mo();
    // SAFETY: gọi đúng chữ ký các hàm của IFileOpenDialog / IShellItem; chuỗi
    // kết thúc bằng 0; con trỏ COM tự Release; chuỗi trả về giải phóng bằng CoTaskMemFree.
    unsafe {
        let mut p = std::ptr::null_mut();
        kiem(CoCreateInstance(&CLSID_FILE_OPEN_DIALOG, std::ptr::null_mut(), CLSCTX_INPROC_SERVER, &IID_IFILE_OPEN_DIALOG, &mut p), "Mở hộp chọn thư mục")?;
        let hop = GiaoDien(p);
        let get_options: unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT = hop.ham(10);
        let mut tuy_chon = 0u32;
        kiem(get_options(hop.0, &mut tuy_chon), "Đọc tuỳ chọn hộp")?;
        let set_options: unsafe extern "system" fn(*mut c_void, u32) -> HRESULT = hop.ham(9);
        kiem(set_options(hop.0, tuy_chon | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR), "Đặt tuỳ chọn hộp")?;
        let set_title: unsafe extern "system" fn(*mut c_void, *const u16) -> HRESULT = hop.ham(17);
        let _ = set_title(hop.0, rong(tr("Choose where to install AI File Manager", "Chọn nơi cài Quản lý tệp")).as_ptr());
        let set_ok: unsafe extern "system" fn(*mut c_void, *const u16) -> HRESULT = hop.ham(18);
        let _ = set_ok(hop.0, rong(tr("Select this folder", "Chọn thư mục này")).as_ptr());
        if let Some(d) = ban_dau.and_then(|d| d.ancestors().find(|a| a.is_dir())) {
            use windows_sys::Win32::UI::Shell::SHCreateItemFromParsingName;
            let mut muc = std::ptr::null_mut();
            if SHCreateItemFromParsingName(rong(&d.to_string_lossy()).as_ptr(), std::ptr::null_mut(), &IID_ISHELL_ITEM, &mut muc) >= 0 && !muc.is_null() {
                let muc = GiaoDien(muc);
                let set_folder: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT = hop.ham(12);
                let _ = set_folder(hop.0, muc.0);
            }
        }
        let show: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT = hop.ham(3);
        let hr = show(hop.0, chu);
        // HRESULT_FROM_WIN32(ERROR_CANCELLED)
        if hr as u32 == 0x8007_04C7 {
            return Ok(None);
        }
        kiem(hr, "Hộp chọn thư mục")?;
        let get_result: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT = hop.ham(20);
        let mut kq = std::ptr::null_mut();
        kiem(get_result(hop.0, &mut kq), "Đọc thư mục đã chọn")?;
        let muc = GiaoDien(kq);
        let get_name: unsafe extern "system" fn(*mut c_void, i32, *mut *mut u16) -> HRESULT = muc.ham(5);
        let mut ten: *mut u16 = std::ptr::null_mut();
        kiem(get_name(muc.0, SIGDN_FILESYSPATH, &mut ten), "Đọc đường dẫn đã chọn")?;
        if ten.is_null() {
            return Ok(None);
        }
        let dai = (0..).take_while(|&i| *ten.add(i) != 0).count();
        let duong = String::from_utf16_lossy(std::slice::from_raw_parts(ten, dai));
        CoTaskMemFree(ten as *const c_void);
        Ok(Some(PathBuf::from(duong)))
    }
}
