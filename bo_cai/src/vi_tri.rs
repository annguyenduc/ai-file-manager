//! Nơi cài do người dùng chọn, và luật an toàn của nó.
//!
//! Tác vụ chỉ mục nhanh chạy `quanlytep_chimuc.exe` bằng quyền quản trị từ thư
//! mục cài, nên tài khoản thường không được ghi, đổi tên hay tráo bất cứ thứ
//! gì trên đường tới tệp đó (kể cả đặt DLL lạ cạnh nó). Luật:
//!
//! - Ổ cứng gắn trong máy, hệ tệp có quyền (NTFS / ReFS); đường dẫn dạng
//!   `X:\...`, không phải gốc ổ, không nằm trong thư mục Windows.
//! - Trong `%ProgramFiles%` / `%ProgramFiles(x86)%` ([`LoaiViTri::ProgramFiles`]):
//!   dùng quyền sẵn có của Program Files (bộ cài kiểm lại sau khi chép).
//! - Chỗ khác ([`LoaiViTri::TuChon`]): thư mục phải mới hoặc trống (hoặc là
//!   chính bản đã cài); thư mục cha phải có sẵn; bộ cài giành quyền làm chủ
//!   và đặt DACL chỉ quản trị ghi ([`crate::quyen::sddl_chuong_trinh`]).
//! - Mọi thư mục cha (từ gốc ổ): không là lối tắt (reparse point), chủ sở hữu
//!   là Administrators / SYSTEM / TrustedInstaller, tài khoản thường không có
//!   quyền xoá / đổi tên / đổi quyền nó hay thư mục con của nó.
//!
//! Phần xét ([`xet_dang`], [`xet_cha`], [`xet_dich`]) là thuần, kiểm thử được;
//! [`kiem`] đọc máy thật (không ghi gì, chạy được bằng quyền thường).

use crate::he_thong;
use loi::ngon_ngu::tr;
use loi::trf;
use crate::quyen::{self, MAT_TRAO_CON, MAT_TRAO_MINH};
use std::path::{Path, PathBuf};
use crate::ke_hoach::TEP_CAI;
use tich_hop::noi_cai::{self, THU_MUC_CHI_MUC};

/// Một dòng giải thích luật, hiện trên trang chọn thư mục.
pub const QUY_TAC: &str = "Chỉ mục nhanh chạy quyền cao từ thư mục này, nên chỉ cài vào Program Files, hoặc vào một thư mục mới / trống mà bộ cài khoá lại chỉ cho quản trị ghi.";
/// English text of [`QUY_TAC`].
/// Bản tiếng Anh của [`QUY_TAC`].
pub const QUY_TAC_EN: &str = "The fast index runs elevated from this folder, so install only into Program Files, or into a new / empty folder that setup locks so only administrators can write to it.";

/// Độ dài tối đa của đường dẫn thư mục cài (chừa chỗ cho tên tệp dưới 260 ký tự).
const DAI_TOI_DA: usize = 180;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoaiViTri {
    /// Trong `%ProgramFiles%` hoặc `%ProgramFiles(x86)%`.
    ProgramFiles,
    /// Chỗ khác: bộ cài tự khoá quyền.
    TuChon,
}

/// Loại vị trí theo đường dẫn (không xét hợp lệ).
pub fn loai(p: &Path, program_files: &[PathBuf]) -> LoaiViTri {
    if program_files.iter().any(|pf| noi_cai::nam_trong(p, pf) && !noi_cai::cung_duong(p, pf)) {
        LoaiViTri::ProgramFiles
    } else {
        LoaiViTri::TuChon
    }
}

/// `%ProgramFiles%` và `%ProgramFiles(x86)%` của máy.
pub fn cac_program_files() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = noi_cai::program_files().into_iter().collect();
    if let Some(x86) = noi_cai::thu_muc_biet(&windows_sys::Win32::UI::Shell::FOLDERID_ProgramFilesX86) {
        if !v.iter().any(|p| noi_cai::cung_duong(p, &x86)) {
            v.push(x86);
        }
    }
    v
}

/// Gốc ổ `X:\` của một đường dẫn dạng `X:\...`.
pub fn goc_o(p: &Path) -> Option<PathBuf> {
    let s = p.to_string_lossy();
    let b = s.as_bytes();
    (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\').then(|| PathBuf::from(&s[..3]))
}

/// Xét dạng đường dẫn (thuần).
pub fn xet_dang(p: &Path, program_files: &[PathBuf], windows: &Path) -> Result<LoaiViTri, String> {
    let s = p.to_string_lossy();
    if s.trim().is_empty() {
        return Err(tr("No install folder chosen.", "Chưa chọn thư mục cài.").into());
    }
    if s.starts_with(r"\\") {
        return Err(tr("Can't install to a network folder or a special path (\\\\…). Choose a folder on a drive of this PC.", "Không cài vào thư mục mạng hay đường dẫn đặc biệt (\\\\…). Chọn một thư mục trên ổ của máy.").into());
    }
    if goc_o(p).is_none() {
        return Err(tr("The path must be complete and start with a drive, for example C:\\Program Files\\QuanLyTep.", "Đường dẫn phải đầy đủ, bắt đầu bằng ổ đĩa, ví dụ C:\\Program Files\\QuanLyTep.").into());
    }
    let phan: Vec<&str> = s[3..].split('\\').collect();
    if phan.iter().all(|x| x.is_empty()) {
        return Err(tr("Can't install directly into the root of a drive. Choose or type a subfolder, for example C:\\QuanLyTep.", "Không cài thẳng vào gốc ổ đĩa. Chọn hoặc gõ một thư mục con, ví dụ C:\\QuanLyTep.").into());
    }
    for x in &phan {
        if x.is_empty() || *x == "." || *x == ".." {
            return Err(tr("The path has an empty part or “..”. Type the full path again.", "Đường dẫn có đoạn rỗng hoặc «..». Gõ lại đường dẫn đầy đủ.").into());
        }
        if x.chars().any(|c| matches!(c, '<' | '>' | ':' | '"' | '/' | '|' | '?' | '*') || (c as u32) < 32) {
            return Err(trf!("The name “{x}” contains characters that can't be used in a folder name.", "Tên «{x}» có ký tự không dùng được trong tên thư mục."));
        }
        if x.ends_with(' ') || x.ends_with('.') {
            return Err(trf!("The name “{x}” can't end with a space or a period.", "Tên «{x}» không được kết thúc bằng dấu cách hay dấu chấm."));
        }
    }
    if s.chars().count() > DAI_TOI_DA {
        let n = s.chars().count();
        return Err(trf!("The path is too long ({n} characters, at most {DAI_TOI_DA}).", "Đường dẫn dài quá ({n} ký tự, tối đa {DAI_TOI_DA})."));
    }
    if noi_cai::nam_trong(p, windows) {
        return Err(tr("Can't install into the Windows folder.", "Không cài vào thư mục Windows.").into());
    }
    if program_files.iter().any(|pf| noi_cai::cung_duong(p, pf)) {
        return Err(tr("Can't install directly into Program Files; choose a subfolder, for example …\\QuanLyTep.", "Không cài thẳng vào Program Files; chọn thư mục con, ví dụ …\\QuanLyTep.").into());
    }
    Ok(loai(p, program_files))
}

/// Một thư mục cha đã có trên đường tới thư mục cài.
#[derive(Debug, Clone)]
pub struct MucCha {
    pub duong: PathBuf,
    pub la_goc_o: bool,
    pub reparse: bool,
    pub chu: String,
    pub ace: Vec<(String, u32)>,
}

/// Xét chuỗi thư mục cha (từ gốc ổ xuống cha trực tiếp, chỉ các thư mục đã có).
pub fn xet_cha(ds: &[MucCha]) -> Result<(), String> {
    for m in ds {
        let d = m.duong.display();
        if m.reparse {
            return Err(trf!("{d} is a link (junction / symlink); setup won't install through it. Choose another location.", "{d} là lối tắt (junction / symlink); không cài qua đó. Chọn chỗ khác."));
        }
        if !quyen::sid_tin_duoc(&m.chu) {
            let chu = &m.chu;
            return Err(trf!(
                "{d} belongs to a standard account (owner {chu}), which isn't safe for the elevated index. Choose another location, for example in Program Files.",
                "{d} thuộc một tài khoản thường (chủ sở hữu {chu}), không an toàn cho chỉ mục quyền cao. Chọn chỗ khác, ví dụ trong Program Files."
            ));
        }
        let la: Vec<&str> = m
            .ace
            .iter()
            .filter(|(sid, mat)| !quyen::sid_tin_duoc(sid) && (mat & MAT_TRAO_CON != 0 || (!m.la_goc_o && mat & MAT_TRAO_MINH != 0)))
            .map(|(sid, _)| sid.as_str())
            .collect();
        if !la.is_empty() {
            let ds = la.join(", ");
            return Err(trf!(
                "Standard accounts ({ds}) can rename or delete items in {d}, which isn't safe for the elevated index. Choose another location, for example in Program Files.",
                "Tài khoản thường ({ds}) đổi tên hoặc xoá được trong {d}, không an toàn cho chỉ mục quyền cao. Chọn chỗ khác, ví dụ trong Program Files."
            ));
        }
    }
    Ok(())
}

/// Thư mục cài hiện có (nếu có).
#[derive(Debug, Clone, Default)]
pub struct Dich {
    pub co: bool,
    pub la_thu_muc: bool,
    pub reparse: bool,
    /// Tên các mục bên trong.
    pub ten: Vec<String>,
    /// Là thư mục của bản đang cài (InstallLocation trong mục gỡ HKLM).
    pub la_ban_da_cai: bool,
    /// SID thường có quyền ghi trên chính thư mục.
    pub ghi_la: Vec<String>,
}

/// Mục được phép có sẵn trong thư mục cài của bản đã cài (tệp của mình, tệp
/// tạm `.moi`, bản lưu `.cu`, thư mục ChiMuc cũ).
pub fn la_muc_cua_minh(ten: &str) -> bool {
    let t = ten.to_lowercase();
    let goc = t.strip_suffix(".moi").or_else(|| t.strip_suffix(".cu")).unwrap_or(&t);
    TEP_CAI.iter().any(|x| x.eq_ignore_ascii_case(goc)) || t == THU_MUC_CHI_MUC.to_lowercase()
}

/// Xét thư mục đích (thuần).
pub fn xet_dich(p: &Path, d: &Dich, loai: LoaiViTri) -> Result<(), String> {
    if !d.co {
        return Ok(());
    }
    let ten = p.display();
    if d.reparse {
        return Err(trf!("{ten} is a link (junction / symlink); setup won't install into it.", "{ten} là lối tắt (junction / symlink); không cài vào đó."));
    }
    if !d.la_thu_muc {
        return Err(trf!("{ten} is a file, not a folder.", "{ten} là một tệp, không phải thư mục."));
    }
    if d.la_ban_da_cai {
        return Ok(());
    }
    if let Some(la) = d.ten.iter().find(|t| !la_muc_cua_minh(t)).or(d.ten.first().filter(|_| loai == LoaiViTri::TuChon)) {
        return Err(trf!("{ten} already contains other files (for example “{la}”). Choose an empty folder, or type the name of a new folder.", "{ten} đã có tệp khác (ví dụ «{la}»). Chọn thư mục trống, hoặc gõ tên một thư mục mới."));
    }
    if loai == LoaiViTri::ProgramFiles && !d.ghi_la.is_empty() {
        let ds = d.ghi_la.join(", ");
        return Err(trf!("{ten} is writable by standard accounts ({ds}); that isn't safe for the elevated index.", "{ten} cho tài khoản thường ghi ({ds}); không an toàn cho chỉ mục quyền cao."));
    }
    Ok(())
}

/// Kết quả kiểm một nơi cài trên máy thật.
#[derive(Debug, Clone)]
pub struct ThongTin {
    pub loai: LoaiViTri,
    /// Byte còn trống trên ổ (nếu đọc được).
    pub trong: Option<u64>,
}

/// Đọc máy và xét nơi cài `p`. `da_cai`: thư mục của bản đang cài (nếu có).
/// Không ghi gì.
pub fn kiem(p: &Path, da_cai: Option<&Path>) -> Result<ThongTin, String> {
    let pf = cac_program_files();
    let windows = he_thong::thu_muc_he_thong().parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let loai = xet_dang(p, &pf, &windows)?;
    let goc = goc_o(p).ok_or(tr("The path must start with a drive.", "Đường dẫn phải bắt đầu bằng ổ đĩa."))?;
    if !goc.exists() {
        let o = goc.display();
        return Err(trf!("Drive {o} doesn't exist.", "Không có ổ {o}."));
    }
    if !he_thong::la_o_co_dinh(&goc) {
        let o = goc.display();
        return Err(trf!("Drive {o} isn't an internal hard drive (network, USB…). Choose another drive.", "Ổ {o} không phải ổ cứng gắn trong máy (ổ mạng, USB…). Chọn ổ khác."));
    }
    match he_thong::he_tep(&goc) {
        Some(ht) if ht.eq_ignore_ascii_case("NTFS") || ht.eq_ignore_ascii_case("ReFS") => {}
        ht => {
            let o = goc.display();
            let ht = ht.unwrap_or_else(|| tr("unknown", "lạ").into());
            return Err(trf!("Drive {o} uses the {ht} file system, which has no permissions; install only on an NTFS drive.", "Ổ {o} dùng hệ tệp {ht} không có phân quyền; chỉ cài vào ổ NTFS."));
        }
    }
    // Chuỗi thư mục cha, từ gốc ổ xuống.
    let mut cha: Vec<PathBuf> = p.ancestors().skip(1).map(Path::to_path_buf).collect();
    cha.reverse();
    let mut ds = Vec::new();
    let mut thieu = None;
    for c in &cha {
        match std::fs::symlink_metadata(c) {
            Ok(md) => {
                if thieu.is_some() {
                    break;
                }
                let (chu, ace) = he_thong::bao_mat(c)?;
                ds.push(MucCha { duong: c.clone(), la_goc_o: noi_cai::cung_duong(c, &goc), reparse: he_thong::la_reparse(&md), chu, ace });
            }
            Err(_) => {
                thieu.get_or_insert_with(|| c.clone());
            }
        }
    }
    xet_cha(&ds)?;
    if let (Some(t), LoaiViTri::TuChon) = (&thieu, loai) {
        let x = t.display();
        return Err(trf!(
            "The folder {x} doesn't exist. Outside Program Files, the parent folder must already exist; choose another location or install into Program Files.",
            "Chưa có thư mục {x}. Ngoài Program Files, thư mục cha phải có sẵn; chọn chỗ khác hoặc cài vào Program Files."
        ));
    }
    let mut d = Dich::default();
    if let Ok(md) = std::fs::symlink_metadata(p) {
        d.co = true;
        d.reparse = he_thong::la_reparse(&md);
        d.la_thu_muc = md.is_dir();
        d.la_ban_da_cai = da_cai.is_some_and(|x| noi_cai::cung_duong(x, p));
        if d.la_thu_muc && !d.reparse {
            d.ten = std::fs::read_dir(p)
                .map_err(|e| {
                    let x = p.display();
                    trf!("Couldn't read {x}: {e}", "Không đọc được {x}: {e}")
                })?
                .filter_map(|m| m.ok())
                .map(|m| m.file_name().to_string_lossy().into_owned())
                .collect();
            d.ten.sort();
            if loai == LoaiViTri::ProgramFiles {
                d.ghi_la = quyen::quyen_ghi_la(&he_thong::cac_ace(p)?);
            }
        }
    }
    xet_dich(p, &d, loai)?;
    let co_san = p.ancestors().find(|a| a.exists()).unwrap_or(&goc);
    Ok(ThongTin { loai, trong: he_thong::cho_trong(co_san) })
}

/// Chọn thư mục bằng hộp «Duyệt…»: thêm `QuanLyTep` nếu người dùng chọn thư
/// mục cha (như các bộ cài thường làm).
pub fn them_ten_ung_dung(p: &Path) -> PathBuf {
    let ten = p.file_name().map(|t| t.to_string_lossy().to_lowercase());
    if ten.as_deref() == Some(&noi_cai::TEN_THU_MUC.to_lowercase()) {
        p.to_path_buf()
    } else {
        p.join(noi_cai::TEN_THU_MUC)
    }
}

/// Dung lượng dạng người đọc (MB / GB).
pub fn hien_dung_luong(b: u64) -> String {
    let mb = b as f64 / 1_048_576.0;
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0).replace('.', ",")
    } else {
        format!("{} MB", mb.ceil() as u64)
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;
    use crate::quyen::{SID_HE_THONG, SID_QUAN_TRI, SID_TRUSTED_INSTALLER, SID_USERS};

    fn pf() -> Vec<PathBuf> {
        vec![r"C:\Program Files".into(), r"C:\Program Files (x86)".into()]
    }

    fn dang(s: &str) -> Result<LoaiViTri, String> {
        xet_dang(Path::new(s), &pf(), Path::new(r"C:\Windows"))
    }

    #[test]
    fn dang_duong_dan() {
        assert_eq!(dang(r"C:\Program Files\QuanLyTep"), Ok(LoaiViTri::ProgramFiles));
        assert_eq!(dang(r"c:\program files (x86)\Cong ty\QuanLyTep"), Ok(LoaiViTri::ProgramFiles));
        assert_eq!(dang(r"E:\Ung dung\QuanLyTep"), Ok(LoaiViTri::TuChon));
        assert_eq!(dang(r"C:\Program Files2\QuanLyTep"), Ok(LoaiViTri::TuChon));
        for sai in [
            "",
            r"\\may\chia\QuanLyTep",
            r"\\?\C:\QuanLyTep",
            "QuanLyTep",
            r"C:QuanLyTep",
            r"C:\",
            r"C:\Program Files",
            r"C:\Program Files\",
            r"C:\Windows\QuanLyTep",
            r"C:\a\..\Windows",
            r"C:\a\\b",
            r"C:\a?b",
            r"C:\ten. ",
            r"C:\a/b",
        ] {
            assert!(dang(sai).is_err(), "phải từ chối «{sai}»");
        }
        assert!(dang(&format!(r"C:\{}", "a".repeat(200))).is_err());
    }

    fn muc(duong: &str, goc: bool, chu: &str, ace: &[(&str, u32)]) -> MucCha {
        MucCha { duong: duong.into(), la_goc_o: goc, reparse: false, chu: chu.into(), ace: ace.iter().map(|(s, m)| (s.to_string(), *m)).collect() }
    }

    #[test]
    fn chuoi_cha_an_toan_va_khong_an_toan() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        let goc_c = muc(r"C:\", true, SID_TRUSTED_INSTALLER, &[(SID_QUAN_TRI, 0x1F01FF), (SID_USERS, 0x1200A9), ("S-1-5-11", 0x4)]);
        let program_files = muc(r"C:\Program Files", false, SID_TRUSTED_INSTALLER, &[(SID_HE_THONG, 0x1301BF), (SID_USERS, 0x1200A9)]);
        assert_eq!(xet_cha(&[goc_c.clone(), program_files.clone()]), Ok(()));
        // Gốc ổ dữ liệu cho Authenticated Users "Modify" trên chính nó (có Delete
        // nhưng không có DeleteChild): gốc ổ không đổi tên được, vẫn an toàn.
        let goc_e = muc(r"E:\", true, SID_HE_THONG, &[(SID_QUAN_TRI, 0x1F01FF), ("S-1-5-11", 0x1301BF)]);
        assert_eq!(xet_cha(&[goc_e.clone()]), Ok(()));
        // Thư mục con do người dùng tạo (kế thừa Modify): đổi tên được, từ chối.
        let ung_dung = muc(r"E:\Apps", false, SID_QUAN_TRI, &[(SID_QUAN_TRI, 0x1F01FF), ("S-1-5-11", 0x1301BF)]);
        assert!(xet_cha(&[goc_e.clone(), ung_dung]).is_err());
        // Chủ sở hữu là tài khoản thường: đổi được quyền, từ chối.
        let cua_nguoi = muc(r"E:\Apps", false, "S-1-5-21-1-2-3-1001", &[(SID_QUAN_TRI, 0x1F01FF)]);
        assert!(xet_cha(&[goc_e.clone(), cua_nguoi]).unwrap_err().contains("chủ sở hữu"));
        // Cha cho người thường DeleteChild: tráo được thư mục cài, từ chối.
        let xoa_con = muc(r"E:\Apps", false, SID_QUAN_TRI, &[(SID_USERS, 0x1200A9 | 0x40)]);
        assert!(xet_cha(&[goc_e.clone(), xoa_con]).is_err());
        let goc_xoa_con = muc(r"E:\", true, SID_HE_THONG, &[(SID_USERS, 0x1F01FF)]);
        assert!(xet_cha(&[goc_xoa_con]).is_err());
        // Lối tắt trên đường đi.
        let mut noi = program_files;
        noi.reparse = true;
        assert!(xet_cha(&[goc_c, noi]).unwrap_err().contains("lối tắt"));
    }

    #[test]
    fn thu_muc_dich() {
        let p = Path::new(r"E:\Ung dung\QuanLyTep");
        assert_eq!(xet_dich(p, &Dich::default(), LoaiViTri::TuChon), Ok(()));
        let trong = Dich { co: true, la_thu_muc: true, ..Default::default() };
        assert_eq!(xet_dich(p, &trong, LoaiViTri::TuChon), Ok(()));
        let co_tep = Dich { ten: vec!["anh.jpg".into()], ..trong.clone() };
        assert!(xet_dich(p, &co_tep, LoaiViTri::TuChon).unwrap_err().contains("anh.jpg"));
        assert!(xet_dich(p, &co_tep, LoaiViTri::ProgramFiles).is_err());
        // Thư mục tự chọn có tệp trùng tên của mình nhưng không phải bản đã cài: vẫn từ chối (có thể bị đặt sẵn).
        let gia = Dich { ten: vec!["quanlytep_chimuc.exe".into()], ..trong.clone() };
        assert!(xet_dich(p, &gia, LoaiViTri::TuChon).is_err());
        let ban_cai = Dich { la_ban_da_cai: true, ten: vec!["quanlytep.exe".into(), "x.dll".into()], ..trong.clone() };
        assert_eq!(xet_dich(p, &ban_cai, LoaiViTri::TuChon), Ok(()));
        let tep = Dich { co: true, ..Default::default() };
        assert!(xet_dich(p, &tep, LoaiViTri::TuChon).is_err());
        let noi = Dich { reparse: true, ..trong.clone() };
        assert!(xet_dich(p, &noi, LoaiViTri::TuChon).is_err());
        let ghi = Dich { ghi_la: vec![SID_USERS.into()], ..trong };
        assert!(xet_dich(Path::new(r"C:\Program Files\QuanLyTep"), &ghi, LoaiViTri::ProgramFiles).is_err());
        assert!(la_muc_cua_minh("QUANLYTEP.EXE.cu") && la_muc_cua_minh("ChiMuc") && !la_muc_cua_minh("version.dll"));
    }

    #[test]
    fn them_ten_va_dung_luong() {
        assert_eq!(them_ten_ung_dung(Path::new(r"E:\Apps")), PathBuf::from(r"E:\Apps\QuanLyTep"));
        assert_eq!(them_ten_ung_dung(Path::new(r"E:\Apps\quanlytep")), PathBuf::from(r"E:\Apps\quanlytep"));
        assert_eq!(hien_dung_luong(30 * 1_048_576 + 1), "31 MB");
        assert_eq!(hien_dung_luong(5 * 1_073_741_824 / 2), "2,5 GB");
    }

    #[test]
    fn may_that_program_files_duoc_thu_muc_nguoi_dung_khong() {
        let mac_dinh = noi_cai::thu_muc_cai().unwrap();
        let da_cai = noi_cai::noi_da_cai(&tich_hop::DangKyMay);
        let tt = kiem(&mac_dinh, da_cai.as_deref()).unwrap();
        assert_eq!(tt.loai, LoaiViTri::ProgramFiles);
        assert!(tt.trong.unwrap() > 0);
        // Thư mục tạm của người dùng: chủ sở hữu là người dùng, phải từ chối.
        let tam = std::env::temp_dir().join("bo_cai_vi_tri_khong_co").join("QuanLyTep");
        assert!(kiem(&tam, None).is_err());
    }
}
