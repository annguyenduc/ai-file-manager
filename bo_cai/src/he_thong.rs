//! Những việc bộ cài hỏi hoặc làm với Windows (phần gọi API): quyền quản trị,
//! SID của người dùng, thư mục System32, đọc / đặt quyền NTFS, chủ sở hữu, tìm
//! lối tắt (reparse point), loại ổ và chỗ trống, mở chương trình bằng quyền
//! thường từ bộ cài quyền cao, báo Explorer vẽ lại biểu tượng.

use loi::ngon_ngu::tr;
use loi::trf;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, HANDLE};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetNamedSecurityInfoW, SetNamedSecurityInfoW, SE_FILE_OBJECT,
};
use windows_sys::Win32::Security::{
    GetAce, GetSecurityDescriptorDacl, GetTokenInformation, TokenElevation, TokenUser, ACCESS_ALLOWED_ACE, ACE_HEADER, ACL,
    DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, TOKEN_ELEVATION, TOKEN_QUERY,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

const ACCESS_ALLOWED_ACE_TYPE: u8 = 0;
const INHERIT_ONLY_ACE: u8 = 0x08;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

fn rong(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn rong_duong(p: &Path) -> Vec<u16> {
    rong(&p.to_string_lossy())
}

fn loi_cuoi() -> u32 {
    // SAFETY: chỉ đọc mã lỗi của luồng.
    unsafe { windows_sys::Win32::Foundation::GetLastError() }
}

/// Tay nắm tự đóng.
struct Tay(HANDLE);
impl Drop for Tay {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: tay nắm do Windows cấp cho tiến trình này.
            unsafe { CloseHandle(self.0) };
        }
    }
}

fn the_cua_minh() -> Option<Tay> {
    let mut h: HANDLE = std::ptr::null_mut();
    // SAFETY: tay nắm giả của chính tiến trình; con trỏ tới biến cục bộ.
    (unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut h) } != 0).then_some(Tay(h))
}

/// Tiến trình này đang chạy bằng quyền quản trị (đã qua UAC).
pub fn la_quan_tri() -> bool {
    let Some(t) = the_cua_minh() else { return false };
    let mut e = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut dai = 0u32;
    // SAFETY: bộ đệm đúng kích thước cấu trúc.
    let ok = unsafe { GetTokenInformation(t.0, TokenElevation, &mut e as *mut _ as *mut c_void, std::mem::size_of::<TOKEN_ELEVATION>() as u32, &mut dai) };
    ok != 0 && e.TokenIsElevated != 0
}

fn sid_thanh_chuoi(sid: *mut c_void) -> Option<String> {
    let mut p: *mut u16 = std::ptr::null_mut();
    // SAFETY: `sid` trỏ vào SID hợp lệ; chuỗi trả về được giải phóng bằng LocalFree.
    unsafe {
        if ConvertSidToStringSidW(sid, &mut p) == 0 || p.is_null() {
            return None;
        }
        let dai = (0..256).take_while(|&i| *p.add(i) != 0).count();
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, dai));
        LocalFree(p as *mut c_void);
        Some(s)
    }
}

/// SID của tài khoản trong thẻ quyền của chính tiến trình này. Bộ cài chạy
/// quyền quản trị bằng thẻ đã nâng của chính người dùng (tài khoản quản trị có
/// thẻ lọc): đây là người dùng đã cài.
pub fn sid_nguoi_dung() -> Option<String> {
    let t = the_cua_minh()?;
    let mut b = vec![0u64; 64]; // 512 byte, căn 8
    let mut dai = 0u32;
    // SAFETY: bộ đệm 512 byte đủ cho TOKEN_USER + SID.
    if unsafe { GetTokenInformation(t.0, TokenUser, b.as_mut_ptr() as *mut c_void, 512, &mut dai) } == 0 {
        return None;
    }
    // TOKEN_USER { SID_AND_ATTRIBUTES { Sid, Attributes } }
    sid_thanh_chuoi(b[0] as usize as *mut c_void)
}

/// `C:\Windows\System32` của máy (GetSystemDirectoryW, không đọc biến môi trường).
pub fn thu_muc_he_thong() -> PathBuf {
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
    let mut b = vec![0u16; 520];
    // SAFETY: bộ đệm và độ dài khớp nhau.
    let n = unsafe { GetSystemDirectoryW(b.as_mut_ptr(), b.len() as u32) } as usize;
    if n == 0 || n >= b.len() {
        return PathBuf::from(r"C:\Windows\System32");
    }
    PathBuf::from(String::from_utf16_lossy(&b[..n]))
}

/// Các ACE cho phép (SID, mặt nạ quyền) có hiệu lực trên chính `duong` (bỏ ACE
/// chỉ để kế thừa xuống con). DACL rỗng (null) thì coi như Everyone toàn quyền.
pub fn cac_ace(duong: &Path) -> Result<Vec<(String, u32)>, String> {
    bao_mat(duong).map(|(_, ace)| ace)
}

/// Chủ sở hữu (SID) và các ACE cho phép có hiệu lực trên chính `duong`.
pub fn bao_mat(duong: &Path) -> Result<(String, Vec<(String, u32)>), String> {
    let w = rong_duong(duong);
    let mut chu: *mut c_void = std::ptr::null_mut();
    let mut dacl: *mut ACL = std::ptr::null_mut();
    let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    // SAFETY: con trỏ tới biến cục bộ; mô tả an ninh giải phóng bằng LocalFree.
    let ma = unsafe {
        GetNamedSecurityInfoW(
            w.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | OWNER_SECURITY_INFORMATION,
            &mut chu,
            std::ptr::null_mut(),
            &mut dacl,
            std::ptr::null_mut(),
            &mut sd,
        )
    };
    if ma != 0 {
        let d = duong.display();
        return Err(trf!("Couldn't read the permissions of {d} (code {ma}).", "Không đọc được quyền của {d} (mã {ma})."));
    }
    let mut ra = Vec::new();
    // SAFETY: `chu`, `dacl` trỏ vào trong `sd` còn sống tới LocalFree ở cuối.
    let chu_so_huu = unsafe {
        let chu_so_huu = if chu.is_null() { None } else { sid_thanh_chuoi(chu) };
        if dacl.is_null() {
            ra.push(("S-1-1-0".to_string(), 0x001F_01FF));
        } else {
            for i in 0..(*dacl).AceCount as u32 {
                let mut p: *mut c_void = std::ptr::null_mut();
                if GetAce(dacl, i, &mut p) == 0 {
                    continue;
                }
                let dau = &*(p as *const ACE_HEADER);
                if dau.AceType != ACCESS_ALLOWED_ACE_TYPE || dau.AceFlags & INHERIT_ONLY_ACE != 0 {
                    continue;
                }
                let ace = &*(p as *const ACCESS_ALLOWED_ACE);
                let sid = &ace.SidStart as *const u32 as *mut c_void;
                if let Some(s) = sid_thanh_chuoi(sid) {
                    ra.push((s, ace.Mask));
                }
            }
        }
        LocalFree(sd);
        chu_so_huu
    };
    let chu_so_huu = chu_so_huu.ok_or_else(|| {
        let d = duong.display();
        trf!("Couldn't read the owner of {d}.", "Không đọc được chủ sở hữu của {d}.")
    })?;
    Ok((chu_so_huu, ra))
}

/// Đặt DACL (bảo vệ, bỏ kế thừa từ cha) cho `duong` theo chuỗi SDDL chỉ có
/// phần `D:`. Không đổi chủ sở hữu (đã giành bằng takeown trước đó); chủ sở
/// hữu luôn có quyền đổi DACL kể cả khi DACL cũ hỏng. Windows tự lan các ACE
/// kế thừa xuống tệp, thư mục con.
pub fn dat_quyen_sddl(duong: &Path, sddl: &str) -> Result<(), String> {
    let w = rong(sddl);
    let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    // SAFETY: chuỗi kết thúc bằng 0; mô tả an ninh giải phóng bằng LocalFree.
    unsafe {
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(w.as_ptr(), 1, &mut sd, std::ptr::null_mut()) == 0 {
            let ma = loi_cuoi();
            return Err(trf!("Invalid permission string (code {ma}).", "Chuỗi quyền không hợp lệ (mã {ma})."));
        }
        let (mut co, mut mac_dinh) = (0i32, 0i32);
        let mut dacl: *mut ACL = std::ptr::null_mut();
        let ok = GetSecurityDescriptorDacl(sd, &mut co, &mut dacl, &mut mac_dinh);
        let ma = if ok == 0 || co == 0 || dacl.is_null() {
            u32::MAX
        } else {
            let d = rong_duong(duong);
            SetNamedSecurityInfoW(
                d.as_ptr(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                dacl,
                std::ptr::null(),
            )
        };
        LocalFree(sd);
        if ma != 0 {
            let d = duong.display();
            return Err(trf!("Couldn't set permissions on {d} (code {ma}).", "Không đặt được quyền cho {d} (mã {ma})."));
        }
    }
    Ok(())
}

pub fn la_reparse(md: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    md.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

/// Tìm lối tắt (reparse point: junction, symlink...) ở `goc` hoặc bên trong.
/// Không đi theo lối tắt nào. `chat`: thư mục con không đọc được thì báo lỗi
/// (lần kiểm sau khi đã giành quyền); không thì bỏ qua (lần kiểm đầu, khi quyền
/// có thể còn hỏng). `goc` chưa có thì không có gì.
pub fn tim_reparse(goc: &Path, chat: bool) -> Result<Option<PathBuf>, String> {
    let md = match std::fs::symlink_metadata(goc) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            let d = goc.display();
            return Err(trf!("Couldn't read {d}: {e}", "Không đọc được {d}: {e}"));
        }
    };
    if la_reparse(&md) {
        return Ok(Some(goc.to_path_buf()));
    }
    if !md.is_dir() {
        return Ok(None);
    }
    let mut hang = vec![goc.to_path_buf()];
    while let Some(d) = hang.pop() {
        let ds = match std::fs::read_dir(&d) {
            Ok(ds) => ds,
            Err(e) if chat => {
                let x = d.display();
                return Err(trf!("Couldn't read {x}: {e}", "Không đọc được {x}: {e}"));
            }
            Err(_) => continue,
        };
        for muc in ds {
            let muc = match muc {
                Ok(m) => m,
                Err(e) if chat => {
                let x = d.display();
                return Err(trf!("Couldn't read {x}: {e}", "Không đọc được {x}: {e}"));
            }
                Err(_) => continue,
            };
            // Thuộc tính lấy từ lúc liệt kê thư mục: không mở tệp, không đi theo lối tắt.
            let Ok(md) = muc.metadata() else { continue };
            if la_reparse(&md) {
                return Ok(Some(muc.path()));
            }
            if md.is_dir() {
                hang.push(muc.path());
            }
        }
    }
    Ok(None)
}

/// Mở `exe` bằng quyền thường của người dùng đang đăng nhập (không mang quyền
/// quản trị của bộ cài): tạo tiến trình với cha là Explorer (cửa sổ nền của
/// Windows), nên tiến trình mới nhận thẻ quyền thường của Explorer, tức là của
/// người đang ngồi trước máy (kể cả khi UAC hỏi mật khẩu một tài khoản quản trị khác).
pub fn mo_khong_nang_quyen(exe: &Path, thu_muc: &Path) -> Result<(), String> {
    chay_khong_nang_quyen(exe, &[], thu_muc, None).map(|_| ())
}

/// Bọc một tham số dòng lệnh theo quy tắc của CommandLineToArgvW.
pub fn boc_tham_so(s: &str) -> String {
    if !s.is_empty() && !s.contains([' ', '\t', '"']) {
        return s.to_string();
    }
    let mut ra = String::from("\"");
    let mut gach = 0usize;
    for c in s.chars() {
        match c {
            '\\' => gach += 1,
            '"' => {
                ra.extend(std::iter::repeat('\\').take(gach * 2 + 1));
                ra.push('"');
                gach = 0;
            }
            c => {
                ra.extend(std::iter::repeat('\\').take(gach));
                ra.push(c);
                gach = 0;
            }
        }
    }
    ra.extend(std::iter::repeat('\\').take(gach * 2));
    ra.push('"');
    ra
}

/// Như [`mo_khong_nang_quyen`], có tham số; `cho` có giá trị thì chờ tiến
/// trình thoát tối đa chừng ấy và trả mã thoát (`None`: quá hạn hoặc không chờ).
pub fn chay_khong_nang_quyen(exe: &Path, tham_so: &[&str], thu_muc: &Path, cho: Option<std::time::Duration>) -> Result<Option<u32>, String> {
    use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
    use windows_sys::Win32::System::Threading::{
        CreateProcessW, DeleteProcThreadAttributeList, GetExitCodeProcess, InitializeProcThreadAttributeList, OpenProcess, UpdateProcThreadAttribute,
        WaitForSingleObject, EXTENDED_STARTUPINFO_PRESENT, LPPROC_THREAD_ATTRIBUTE_LIST, PROCESS_CREATE_PROCESS, PROCESS_INFORMATION,
        PROC_THREAD_ATTRIBUTE_PARENT_PROCESS, STARTUPINFOEXW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId};
    let ten = exe.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
    let khong_mo = if ten.eq_ignore_ascii_case(tich_hop::noi_cai::TEP_UNG_DUNG) {
        tr("Couldn't open AI File Manager with normal rights; open it from the Start menu.", "Không mở được Quản lý tệp bằng quyền thường; mở từ menu Start.").to_string()
    } else {
        trf!("Couldn't open {ten} with normal rights.", "Không mở được {ten} bằng quyền thường.")
    };
    // SAFETY: mọi con trỏ trỏ tới biến cục bộ hoặc bộ đệm còn sống tới cuối hàm;
    // tay nắm được đóng, danh sách thuộc tính được xoá.
    unsafe {
        let hwnd = GetShellWindow();
        if hwnd.is_null() {
            return Err(khong_mo);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return Err(khong_mo);
        }
        let cha = Tay(OpenProcess(PROCESS_CREATE_PROCESS, 0, pid));
        if cha.0.is_null() {
            return Err(khong_mo);
        }
        let mut co = 0usize;
        InitializeProcThreadAttributeList(std::ptr::null_mut(), 1, 0, &mut co);
        let mut bo_dem = vec![0u64; co.div_ceil(8).max(1)];
        let ds = bo_dem.as_mut_ptr() as LPPROC_THREAD_ATTRIBUTE_LIST;
        if InitializeProcThreadAttributeList(ds, 1, 0, &mut co) == 0 {
            return Err(khong_mo);
        }
        let ket_qua = (|| {
            let tay_cha: HANDLE = cha.0;
            if UpdateProcThreadAttribute(
                ds,
                0,
                PROC_THREAD_ATTRIBUTE_PARENT_PROCESS as usize,
                &tay_cha as *const HANDLE as *const c_void,
                std::mem::size_of::<HANDLE>(),
                std::ptr::null_mut(),
                std::ptr::null(),
            ) == 0
            {
                return Err(khong_mo.clone());
            }
            let mut si: STARTUPINFOEXW = std::mem::zeroed();
            si.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
            si.lpAttributeList = ds;
            let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
            let ung_dung = rong_duong(exe);
            let mut dong = format!("\"{}\"", exe.display());
            for t in tham_so {
                dong.push(' ');
                dong.push_str(&boc_tham_so(t));
            }
            let mut dong_lenh = rong(&dong);
            let noi = rong_duong(thu_muc);
            if CreateProcessW(
                ung_dung.as_ptr(),
                dong_lenh.as_mut_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                0,
                EXTENDED_STARTUPINFO_PRESENT,
                std::ptr::null(),
                noi.as_ptr(),
                &si.StartupInfo,
                &mut pi,
            ) == 0
            {
                return Err(khong_mo.clone());
            }
            let tien_trinh = Tay(pi.hProcess);
            CloseHandle(pi.hThread);
            let mut ma = None;
            if let Some(cho) = cho {
                if WaitForSingleObject(tien_trinh.0, cho.as_millis().min(u32::MAX as u128 - 1) as u32) == WAIT_OBJECT_0 {
                    let mut m = 0u32;
                    if GetExitCodeProcess(tien_trinh.0, &mut m) != 0 {
                        ma = Some(m);
                    }
                }
            }
            Ok(ma)
        })();
        DeleteProcThreadAttributeList(ds);
        ket_qua
    }
}

/// Ổ cứng gắn trong máy (không phải ổ mạng, USB, đĩa quang, ổ RAM).
pub fn la_o_co_dinh(goc_o: &Path) -> bool {
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    const DRIVE_FIXED: u32 = 3;
    let w = rong_duong(goc_o);
    // SAFETY: chuỗi kết thúc bằng 0.
    unsafe { GetDriveTypeW(w.as_ptr()) == DRIVE_FIXED }
}

/// Tên hệ tệp của ổ (NTFS, ReFS, FAT32, exFAT…).
pub fn he_tep(goc_o: &Path) -> Option<String> {
    use windows_sys::Win32::Storage::FileSystem::GetVolumeInformationW;
    let w = rong_duong(goc_o);
    let mut ten = [0u16; 64];
    // SAFETY: bộ đệm và độ dài khớp nhau; các con trỏ khác null (không cần).
    let ok = unsafe {
        GetVolumeInformationW(w.as_ptr(), std::ptr::null_mut(), 0, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), ten.as_mut_ptr(), ten.len() as u32)
    };
    if ok == 0 {
        return None;
    }
    let dai = ten.iter().position(|&c| c == 0).unwrap_or(ten.len());
    Some(String::from_utf16_lossy(&ten[..dai]))
}

/// Số byte còn trống mà tài khoản này dùng được trên ổ chứa `thu_muc` (đã có).
pub fn cho_trong(thu_muc: &Path) -> Option<u64> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let w = rong_duong(thu_muc);
    let mut trong = 0u64;
    // SAFETY: con trỏ tới biến cục bộ; hai tham số còn lại null.
    let ok = unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut trong, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(trong)
}

/// Báo Explorer rằng liên kết và biểu tượng đã đổi (vẽ lại biểu tượng của
/// lối tắt, tệp chạy vừa thay; không để biểu tượng cũ hay biểu tượng trắng).
pub fn bao_doi_bieu_tuong(duong: &[PathBuf]) {
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNE_UPDATEITEM, SHCNF_FLUSHNOWAIT, SHCNF_IDLIST, SHCNF_PATHW};
    for p in duong {
        let w = rong_duong(p);
        // SAFETY: chuỗi kết thúc bằng 0, chỉ đọc trong lúc gọi.
        unsafe { SHChangeNotify(SHCNE_UPDATEITEM as i32, SHCNF_PATHW | SHCNF_FLUSHNOWAIT, w.as_ptr() as *const c_void, std::ptr::null()) };
    }
    // SAFETY: SHCNE_ASSOCCHANGED không cần tham số mục.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()) };
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn sid_va_thu_muc_he_thong() {
        let sid = sid_nguoi_dung().unwrap();
        assert!(crate::quyen::sid_hop_le(&sid));
        let ht = thu_muc_he_thong();
        assert!(ht.join("schtasks.exe").is_file() && ht.join("icacls.exe").is_file() && ht.join("takeown.exe").is_file());
    }

    #[test]
    fn doc_quyen_va_tim_reparse_trong_thu_muc_tam() {
        let thu = std::env::temp_dir().join(format!("bo_cai_quyen_{}", std::process::id()));
        let con = thu.join("a").join("b");
        std::fs::create_dir_all(&con).unwrap();
        std::fs::write(con.join("x.txt"), b"x").unwrap();
        // Thư mục tạm của chính người dùng: có ACE ghi cho chính người dùng.
        let ace = cac_ace(&thu).unwrap();
        let sid = sid_nguoi_dung().unwrap();
        assert!(crate::quyen::quyen_ghi_la(&ace).contains(&sid));
        assert_eq!(tim_reparse(&thu, true).unwrap(), None);
        assert_eq!(tim_reparse(&thu.join("khong_co"), true).unwrap(), None);
        // Junction (mklink /J không cần quyền quản trị) bên trong: phải thấy.
        let cmd = thu_muc_he_thong().join("cmd.exe");
        let ok = std::process::Command::new(cmd)
            .args(["/d", "/c", "mklink", "/J"])
            .arg(thu.join("a").join("noi"))
            .arg(&con)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if ok {
            assert_eq!(tim_reparse(&thu, true).unwrap(), Some(thu.join("a").join("noi")));
            std::fs::remove_dir(thu.join("a").join("noi")).unwrap();
        }
        std::fs::remove_dir_all(&thu).unwrap();
    }

    #[test]
    fn chu_so_huu_o_dia_va_cho_trong() {
        // Program Files thuộc TrustedInstaller (hoặc SYSTEM / Administrators), không phải người dùng.
        let pf = tich_hop::noi_cai::program_files().unwrap();
        let (chu, _) = bao_mat(&pf).unwrap();
        assert!(chu == crate::quyen::SID_TRUSTED_INSTALLER || chu == crate::quyen::SID_HE_THONG || chu == crate::quyen::SID_QUAN_TRI, "{chu}");
        let goc = PathBuf::from(&pf.to_string_lossy()[..3]);
        assert!(la_o_co_dinh(&goc));
        assert!(matches!(he_tep(&goc).as_deref(), Some("NTFS") | Some("ReFS")));
        assert!(cho_trong(&pf).unwrap() > 0);
        // Thư mục tạm của người dùng: chủ là chính người dùng.
        let (chu, _) = bao_mat(&std::env::temp_dir()).unwrap();
        assert_eq!(Some(chu), sid_nguoi_dung());
    }

    #[test]
    fn boc_tham_so_nhu_windows() {
        assert_eq!(boc_tham_so("bat"), "bat");
        assert_eq!(boc_tham_so(r"C:\Program Files\QuanLyTep\DOC_TRUOC.txt"), r#""C:\Program Files\QuanLyTep\DOC_TRUOC.txt""#);
        assert_eq!(boc_tham_so(r"C:\a b\"), r#""C:\a b\\""#);
        assert_eq!(boc_tham_so(""), r#""""#);
        assert_eq!(boc_tham_so(r#"a"b"#), r#""a\"b""#);
    }
}
