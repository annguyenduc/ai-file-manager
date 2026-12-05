//! Quyền trên thư mục dữ liệu của chỉ mục nhanh và lệnh hệ thống mà bộ cài gọi
//! (phần thuần, không gọi Windows: dựng lệnh, chuỗi SDDL, xét ACE).
//!
//! Thư mục `%ProgramData%\QuanLyTep` và `...\ChiMuc`:
//! - chủ sở hữu Administrators (`takeown /A /R`, chạy được cả khi quyền trên
//!   tệp đã hỏng, ví dụ nhat_ky.txt không ai đọc được);
//! - DACL được bảo vệ (bỏ kế thừa từ ProgramData), chỉ ba ACE, kế thừa xuống
//!   tệp và thư mục con: Administrators toàn quyền, SYSTEM toàn quyền, người
//!   dùng đã cài chỉ đọc và chạy;
//! - tệp, thư mục con: đặt lại để chỉ kế thừa (`icacls ...\* /reset /T`).
//!
//! Tác vụ quyền cao không được trỏ vào chỗ quyền thường ghi được: bộ cài kiểm
//! lại tệp chạy và thư mục cài sau khi chép ([`quyen_ghi_la`]).

use std::path::{Path, PathBuf};

pub const SID_QUAN_TRI: &str = "S-1-5-32-544";
pub const SID_HE_THONG: &str = "S-1-5-18";
pub const SID_TRUSTED_INSTALLER: &str = "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464";
/// FILE_GENERIC_READ | FILE_GENERIC_EXECUTE.
pub const QUYEN_DOC_CHAY: u32 = 0x0012_00A9;

/// Các bit quyền GHI thật: WriteData/AddFile 0x2, AppendData/AddSubdirectory 0x4,
/// WriteEA 0x10, DeleteChild 0x40, WriteAttributes 0x100, Delete 0x10000,
/// WriteDAC 0x40000, WriteOwner 0x80000, GENERIC_ALL, GENERIC_WRITE.
pub const MAT_GHI: u32 = 0x2 | 0x4 | 0x10 | 0x40 | 0x100 | 0x10000 | 0x40000 | 0x80000 | 0x1000_0000 | 0x4000_0000;

/// Một lệnh hệ thống gọi bằng đường dẫn tuyệt đối (không tìm theo PATH).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lenh {
    pub exe: PathBuf,
    pub tham_so: Vec<String>,
}

impl Lenh {
    fn moi(he_thong: &Path, exe: &str, tham_so: &[&str]) -> Lenh {
        Lenh { exe: he_thong.join(exe), tham_so: tham_so.iter().map(|s| s.to_string()).collect() }
    }

    /// Dạng hiện cho người đọc (bọc ngoặc kép phần có dấu cách).
    pub fn hien(&self) -> String {
        let boc = |s: &str| if s.contains(' ') || s.is_empty() { format!("\"{s}\"") } else { s.to_string() };
        std::iter::once(boc(&self.exe.to_string_lossy())).chain(self.tham_so.iter().map(|t| boc(t))).collect::<Vec<_>>().join(" ")
    }
}

/// SID dạng "S-1-..." chỉ gồm số và gạch (không chèn được gì vào SDDL hay XML).
pub fn sid_hop_le(sid: &str) -> bool {
    sid.starts_with("S-1-") && sid.len() <= 184 && sid[4..].bytes().all(|b| b.is_ascii_digit() || b == b'-') && !sid.ends_with('-')
}

/// `takeown /F <thư mục> /R /A /D Y`: Administrators làm chủ thư mục và mọi thứ bên trong.
pub fn lenh_gianh_quyen(he_thong: &Path, thu_muc: &Path) -> Lenh {
    let d = thu_muc.to_string_lossy();
    Lenh::moi(he_thong, "takeown.exe", &["/F", &d, "/R", "/A", "/D", "Y"])
}

/// `icacls <thư mục>\* /reset /T /C /Q`: tệp và thư mục con chỉ còn quyền kế thừa.
pub fn lenh_dat_lai_con(he_thong: &Path, thu_muc: &Path) -> Lenh {
    let d = thu_muc.join("*").to_string_lossy().into_owned();
    Lenh::moi(he_thong, "icacls.exe", &[&d, "/reset", "/T", "/C", "/Q"])
}

/// DACL của thư mục dữ liệu: bảo vệ (không kế thừa), ba ACE kế thừa xuống con.
pub fn sddl_thu_muc(sid: &str) -> Result<String, String> {
    if !sid_hop_le(sid) {
        return Err(loi::trf!("Invalid user SID ({sid}).", "SID người dùng không hợp lệ ({sid})."));
    }
    Ok(format!("D:P(A;OICI;FA;;;{SID_QUAN_TRI})(A;OICI;FA;;;{SID_HE_THONG})(A;OICI;0x{QUYEN_DOC_CHAY:x};;;{sid})"))
}

/// Thư mục cài tự chọn (ngoài Program Files): DACL bảo vệ, chỉ Administrators,
/// SYSTEM toàn quyền; mọi tài khoản (Users) chỉ đọc và chạy. Như Program Files.
pub const SID_USERS: &str = "S-1-5-32-545";

pub fn sddl_chuong_trinh() -> String {
    format!("D:P(A;OICI;FA;;;{SID_QUAN_TRI})(A;OICI;FA;;;{SID_HE_THONG})(A;OICI;0x{QUYEN_DOC_CHAY:x};;;{SID_USERS})")
}

/// SID đáng tin (làm chủ, có quyền ghi): Administrators, SYSTEM, TrustedInstaller.
pub fn sid_tin_duoc(sid: &str) -> bool {
    [SID_QUAN_TRI, SID_HE_THONG, SID_TRUSTED_INSTALLER].contains(&sid)
}

/// Quyền trên một thư mục cha cho phép đổi tên / xoá / tráo thư mục con:
/// DeleteChild 0x40, WriteDAC, WriteOwner, GENERIC_ALL.
pub const MAT_TRAO_CON: u32 = 0x40 | 0x40000 | 0x80000 | 0x1000_0000;
/// Quyền trên chính một thư mục cho phép đổi tên / xoá nó hoặc đổi quyền của nó:
/// Delete 0x10000, WriteDAC, WriteOwner, GENERIC_ALL.
pub const MAT_TRAO_MINH: u32 = 0x10000 | 0x40000 | 0x80000 | 0x1000_0000;

/// Những SID (ngoài Administrators, SYSTEM, TrustedInstaller) có quyền ghi theo
/// danh sách ACE cho phép `(SID, mặt nạ)` (đã bỏ ACE chỉ để kế thừa).
pub fn quyen_ghi_la(ace: &[(String, u32)]) -> Vec<String> {
    let tin = [SID_QUAN_TRI, SID_HE_THONG, SID_TRUSTED_INSTALLER];
    let mut ra: Vec<String> = ace.iter().filter(|(sid, mat)| mat & MAT_GHI != 0 && !tin.contains(&sid.as_str())).map(|(sid, _)| sid.clone()).collect();
    ra.dedup();
    ra
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    const SID: &str = "S-1-5-21-1111111111-2222222222-3333333333-1001";

    #[test]
    fn sid_chi_nhan_dang_chuan() {
        assert!(sid_hop_le(SID));
        assert!(sid_hop_le("S-1-5-18"));
        assert!(!sid_hop_le("S-1-5-21-1)(A;;FA;;;WD"));
        assert!(!sid_hop_le("S-1-"));
        assert!(!sid_hop_le("WD"));
        assert!(!sid_hop_le("S-1-5-21-"));
    }

    #[test]
    fn chuoi_quyen_thu_muc_du_lieu() {
        assert_eq!(
            sddl_thu_muc(SID).unwrap(),
            format!("D:P(A;OICI;FA;;;S-1-5-32-544)(A;OICI;FA;;;S-1-5-18)(A;OICI;0x1200a9;;;{SID})")
        );
        assert!(sddl_thu_muc("S-1-5-21-1)(A;;FA;;;WD").is_err());
    }

    #[test]
    fn lenh_he_thong_goi_duong_tuyet_doi() {
        let ht = Path::new(r"C:\Windows\System32");
        let d = Path::new(r"C:\ProgramData\QuanLyTep");
        let l = lenh_gianh_quyen(ht, d);
        assert_eq!(l.exe, Path::new(r"C:\Windows\System32\takeown.exe"));
        assert_eq!(l.tham_so, ["/F", r"C:\ProgramData\QuanLyTep", "/R", "/A", "/D", "Y"]);
        let l = lenh_dat_lai_con(ht, &d.join("ChiMuc"));
        assert_eq!(l.hien(), r"C:\Windows\System32\icacls.exe C:\ProgramData\QuanLyTep\ChiMuc\* /reset /T /C /Q");
        let co_cach = Lenh::moi(ht, "a.exe", &[r"C:\Program Files\x", ""]);
        assert_eq!(co_cach.hien(), r#"C:\Windows\System32\a.exe "C:\Program Files\x" """#);
    }

    #[test]
    fn chuoi_quyen_thu_muc_chuong_trinh() {
        assert_eq!(sddl_chuong_trinh(), "D:P(A;OICI;FA;;;S-1-5-32-544)(A;OICI;FA;;;S-1-5-18)(A;OICI;0x1200a9;;;S-1-5-32-545)");
        assert!(sid_tin_duoc(SID_TRUSTED_INSTALLER) && !sid_tin_duoc(SID_USERS) && !sid_tin_duoc(SID));
    }

    #[test]
    fn xet_quyen_ghi() {
        let users = "S-1-5-32-545".to_string();
        let ace = vec![
            (SID_QUAN_TRI.to_string(), 0x1F01FF),
            (SID_HE_THONG.to_string(), 0x1F01FF),
            (users.clone(), QUYEN_DOC_CHAY),
            ("S-1-15-2-1".to_string(), 0xA000_0000),
        ];
        assert!(quyen_ghi_la(&ace).is_empty(), "Program Files mặc định: chỉ đọc cho người thường");
        let mut hong = ace.clone();
        hong.push((users.clone(), 0x0012_0116));
        hong.push((SID.to_string(), 0x4000_0000));
        assert_eq!(quyen_ghi_la(&hong), vec![users, SID.to_string()]);
    }
}
