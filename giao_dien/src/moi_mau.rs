//! "New ▸" like Explorer: besides the app's Folder, .txt, .md, .csv, adds the Windows file types
//! registered in `HKCR\.ext\ShellNew` (Word, Excel, PowerPoint, Compressed (zipped) Folder, Rich Text
//! Document, Bitmap image, Shortcut... depending on what is installed).
//!
//! - Extension list: the `Classes` value of `HKCU\Software\Microsoft\Windows\CurrentVersion\
//!   Explorer\Discardable\PostSetup\ShellNew` (the very list Explorer shows under "New ▸");
//!   if missing, try a list of common extensions.
//! - ShellNew key: `HKCR\.ext\<default ProgID>\ShellNew` then `HKCR\.ext\ShellNew` (the order
//!   Explorer uses). Usable values: `NullFile` (empty file), `Data` (binary content),
//!   `FileName` (template file: absolute path, or a name in `%WINDIR%\ShellNew`, or the user's or
//!   machine's Templates folder). `Command` (runs another program) and `Handler`
//!   (custom creator) are not used, except Shortcut (.lnk): create an empty file then open the Windows
//!   create-shortcut wizard (`rundll32 appwiz.cpl,NewLinkHere`), like Explorer.
//! - Display name: the document type name Windows reports (`AssocQueryStringW`, ASSOCSTR_FRIENDLYDOCNAME).
//!   New file name: "New <type name>.<ext>".
//! - Created through `quy_tac` (step `TaoTepMau` / `TaoTep`): undo deletes the file if it was not modified.
//!
//! Only READS the registry, never writes.
//! "Mới ▸" như Explorer: ngoài Thư mục, .txt, .md, .csv của ứng dụng, thêm các loại tệp Windows
//! đăng ký trong `HKCR\.đuôi\ShellNew` (Word, Excel, PowerPoint, Thư mục nén ZIP, Văn bản RTF,
//! Ảnh BMP, Lối tắt... tuỳ máy đã cài gì).
//!
//! - Danh sách đuôi: giá trị `Classes` của `HKCU\Software\Microsoft\Windows\CurrentVersion\
//!   Explorer\Discardable\PostSetup\ShellNew` (chính danh sách Explorer đang hiện ở "Mới ▸");
//!   không có thì thử một danh sách đuôi thường gặp.
//! - Khoá ShellNew: `HKCR\.đuôi\<ProgID mặc định>\ShellNew` rồi `HKCR\.đuôi\ShellNew` (thứ tự
//!   Explorer dùng). Giá trị dùng được: `NullFile` (tệp rỗng), `Data` (nội dung nhị phân),
//!   `FileName` (tệp mẫu: đường dẫn tuyệt đối, hoặc tên trong `%WINDIR%\ShellNew`, thư mục
//!   Templates của người dùng hay của máy). `Command` (chạy chương trình khác) và `Handler`
//!   (trình tạo riêng) không dùng, trừ Lối tắt (.lnk): tạo tệp rỗng rồi mở trình hướng dẫn tạo
//!   lối tắt của Windows (`rundll32 appwiz.cpl,NewLinkHere`), như Explorer.
//! - Tên hiện: tên loại tài liệu Windows báo (`AssocQueryStringW`, ASSOCSTR_FRIENDLYDOCNAME).
//!   Tên tệp mới: "<tên loại> mới.<đuôi>".
//! - Tạo qua `quy_tac` (bước `TaoTepMau` / `TaoTep`): hoàn tác xoá tệp nếu chưa bị sửa.
//!
//! Chỉ ĐỌC registry, không ghi.

use std::path::{Path, PathBuf};

/// Content of the new file.
/// Nội dung của tệp mới.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NguonMau {
    /// Empty file (`NullFile`).
    /// Tệp rỗng (`NullFile`).
    Rong,
    /// Predefined content (`Data`).
    /// Nội dung cho sẵn (`Data`).
    NoiDung(Vec<u8>),
    /// Copy content from a template file (`FileName`).
    /// Chép nội dung từ tệp mẫu (`FileName`).
    Tep(PathBuf),
    /// Shortcut: an empty .lnk file that the Windows wizard then fills in.
    /// Lối tắt: tệp .lnk rỗng rồi trình hướng dẫn của Windows điền vào.
    LoiTat,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoaiMoi {
    /// Text shown in the menu ("Microsoft Word Document").
    /// Chữ hiện trong bảng chọn ("Microsoft Word Document").
    pub ten: String,
    /// Extension including the dot (".docx").
    /// Đuôi kèm dấu chấm (".docx").
    pub duoi: String,
    pub nguon: NguonMau,
}

impl LoaiMoi {
    /// Default name of the new file.
    /// Tên mặc định của tệp mới.
    pub fn ten_tep(&self) -> String {
        if self.nguon == NguonMau::LoiTat {
            return loi::ngon_ngu::tr("New Shortcut.lnk", "Lối tắt mới.lnk").into();
        }
        loi::trf!("New {}{}", "{} mới{}", self.ten, self.duoi)
    }

    /// Content of the new file (reads the template file if needed). Shortcut and empty file: empty.
    /// Nội dung tệp mới (đọc tệp mẫu nếu cần). Lối tắt và tệp rỗng: rỗng.
    pub fn noi_dung(&self) -> Result<Vec<u8>, String> {
        match &self.nguon {
            NguonMau::Rong | NguonMau::LoiTat => Ok(Vec::new()),
            NguonMau::NoiDung(v) => Ok(v.clone()),
            NguonMau::Tep(p) => std::fs::read(p).map_err(|e| loi::trf!("couldn't read the template file “{}”: {e}", "không đọc được tệp mẫu «{}»: {e}", p.display())),
        }
    }
}

/// Extensions already in the app's "New" menu, or unusable.
/// Đuôi đã có sẵn trong bảng "Mới" của ứng dụng, hoặc không dùng được.
const BO_QUA: &[&str] = &[".txt", ".md", ".csv", ".library-ms", ".contact"];
/// Fallback list when Explorer's list cannot be read.
/// Danh sách dự phòng khi không đọc được danh sách của Explorer.
const DU_PHONG: &[&str] = &[".docx", ".xlsx", ".pptx", ".zip", ".rtf", ".bmp", ".lnk"];

mod reg {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY, HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, RRF_RT_ANY};

    fn rong(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Reads a raw value: (type, data). An empty `ten` means the default value.
    /// Đọc thô một giá trị: (kiểu, dữ liệu). `ten` rỗng là giá trị mặc định.
    pub fn doc(goc: HKEY, khoa: &str, ten: &str) -> Option<(u32, Vec<u8>)> {
        let (k, t) = (rong(khoa), rong(ten));
        let mut kieu = 0u32;
        let mut co = 0u32;
        // SAFETY: strings are null-terminated; the first call only asks for the size.
        // SAFETY: chuỗi kết thúc bằng 0; lần đầu chỉ hỏi cỡ.
        let r = unsafe { RegGetValueW(goc, k.as_ptr(), t.as_ptr(), RRF_RT_ANY, &mut kieu, std::ptr::null_mut(), &mut co) };
        if r != 0 {
            return None;
        }
        let mut dem = vec![0u8; co as usize];
        // SAFETY: the buffer is exactly the size Windows just reported.
        // SAFETY: vùng đệm đúng cỡ Windows vừa báo.
        let r = unsafe { RegGetValueW(goc, k.as_ptr(), t.as_ptr(), RRF_RT_ANY, &mut kieu, dem.as_mut_ptr() as _, &mut co) };
        if r != 0 {
            return None;
        }
        dem.truncate(co as usize);
        Some((kieu, dem))
    }

    pub fn chu(du_lieu: &[u8]) -> String {
        let w: Vec<u16> = du_lieu.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let n = w.iter().position(|&c| c == 0).unwrap_or(w.len());
        String::from_utf16_lossy(&w[..n])
    }

    pub fn nhieu_chu(du_lieu: &[u8]) -> Vec<String> {
        let w: Vec<u16> = du_lieu.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        w.split(|&c| c == 0).filter(|m| !m.is_empty()).map(String::from_utf16_lossy).collect()
    }

    pub fn hkcr() -> HKEY {
        HKEY_CLASSES_ROOT
    }
    pub fn hkcu() -> HKEY {
        HKEY_CURRENT_USER
    }
}

const REG_SZ: u32 = 1;
const REG_EXPAND_SZ: u32 = 2;
const REG_BINARY: u32 = 3;

/// Finds a template file by the name stored in `FileName`.
/// Tìm tệp mẫu theo tên ghi ở `FileName`.
pub fn tim_tep_mau(ten: &str, cac_thu_muc: &[PathBuf]) -> Option<PathBuf> {
    let p = PathBuf::from(ten);
    if p.is_absolute() {
        return p.is_file().then_some(p);
    }
    cac_thu_muc.iter().map(|tm| tm.join(ten)).find(|p| p.is_file())
}

fn thu_muc_mau() -> Vec<PathBuf> {
    let bien = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let mut ds = Vec::new();
    if let Some(w) = bien("WINDIR") {
        ds.push(w.join("ShellNew"));
    }
    if let Some(a) = bien("APPDATA") {
        ds.push(a.join(r"Microsoft\Windows\Templates"));
    }
    if let Some(p) = bien("ProgramData") {
        ds.push(p.join(r"Microsoft\Windows\Templates"));
    }
    ds
}

/// Reads a ShellNew key into a template source; `None` when the key has no usable value.
/// Đọc một khoá ShellNew thành nguồn mẫu; `None` khi khoá không có giá trị dùng được.
fn doc_shell_new(khoa: &str, duoi: &str) -> Option<NguonMau> {
    let co = |ten: &str| reg::doc(reg::hkcr(), khoa, ten);
    if duoi.eq_ignore_ascii_case(".lnk") {
        return (co("NullFile").is_some() || co("Handler").is_some()).then_some(NguonMau::LoiTat);
    }
    if co("NullFile").is_some() {
        return Some(NguonMau::Rong);
    }
    if let Some((kieu, dl)) = co("Data") {
        return Some(NguonMau::NoiDung(match kieu {
            REG_SZ | REG_EXPAND_SZ => reg::chu(&dl).into_bytes(),
            _ => dl,
        }));
    }
    if let Some((REG_SZ | REG_EXPAND_SZ, dl)) = co("FileName") {
        let ten = mo_rong_bien(&reg::chu(&dl));
        return tim_tep_mau(&ten, &thu_muc_mau()).map(NguonMau::Tep);
    }
    let _ = REG_BINARY;
    None
}

/// Replaces %VAR% in a REG_EXPAND_SZ registry string.
/// Thay %BIẾN% trong chuỗi registry REG_EXPAND_SZ.
pub fn mo_rong_bien(s: &str) -> String {
    let mut ra = String::new();
    let mut con = s;
    while let Some(dau) = con.find('%') {
        ra.push_str(&con[..dau]);
        let sau = &con[dau + 1..];
        match sau.find('%') {
            Some(cuoi) => {
                let ten = &sau[..cuoi];
                match std::env::var(ten) {
                    Ok(v) if !ten.is_empty() => ra.push_str(&v),
                    _ => {
                        ra.push('%');
                        ra.push_str(ten);
                        ra.push('%');
                    }
                }
                con = &sau[cuoi + 1..];
            }
            None => {
                ra.push('%');
                con = sau;
            }
        }
    }
    ra.push_str(con);
    ra
}

fn ten_loai(duoi: &str, progid: &str) -> String {
    use windows_sys::Win32::UI::Shell::{AssocQueryStringW, ASSOCF_NONE, ASSOCSTR_FRIENDLYDOCNAME};
    if duoi.eq_ignore_ascii_case(".lnk") {
        return loi::ngon_ngu::tr("Shortcut", "Lối tắt").into();
    }
    let d: Vec<u16> = duoi.encode_utf16().chain(std::iter::once(0)).collect();
    let mut dem = vec![0u16; 260];
    let mut co = dem.len() as u32;
    // SAFETY: the input string is null-terminated; the output buffer holds `co` characters.
    // SAFETY: chuỗi vào kết thúc bằng 0; vùng ra đủ `co` ký tự.
    let r = unsafe { AssocQueryStringW(ASSOCF_NONE as u32, ASSOCSTR_FRIENDLYDOCNAME, d.as_ptr(), std::ptr::null(), dem.as_mut_ptr(), &mut co) };
    let mut ten = if r == 0 { String::from_utf16_lossy(&dem[..dem.iter().position(|&c| c == 0).unwrap_or(0)]) } else { String::new() };
    // Some types only return the ProgID ("Word.Document.12"): take the name stored in the ProgID key, like Explorer.
    // Có loại chỉ trả về ProgID ("Word.Document.12"): lấy tên ghi ở khoá ProgID như Explorer.
    if ten.is_empty() || ten.eq_ignore_ascii_case(progid) || (ten.contains('.') && !ten.contains(' ')) {
        let ten_progid = if progid.is_empty() { String::new() } else { reg::doc(reg::hkcr(), progid, "").map(|(_, dl)| reg::chu(&dl)).unwrap_or_default() };
        if !ten_progid.trim().is_empty() {
            ten = ten_progid;
        }
    }
    if ten.trim().is_empty() || (ten.contains('.') && !ten.contains(' ')) {
        loi::trf!("{} File", "Tệp {}", duoi.trim_start_matches('.').to_uppercase())
    } else {
        ten
    }
}

/// The new-file types Windows has registered on this machine (registry read only).
/// Các loại tệp mới Windows đăng ký trên máy này (chỉ đọc registry).
pub fn doc() -> Vec<LoaiMoi> {
    let ds_duoi: Vec<String> = reg::doc(reg::hkcu(), r"Software\Microsoft\Windows\CurrentVersion\Explorer\Discardable\PostSetup\ShellNew", "Classes")
        .map(|(_, dl)| reg::nhieu_chu(&dl))
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| DU_PHONG.iter().map(|s| s.to_string()).collect());
    let mut ra: Vec<LoaiMoi> = Vec::new();
    for duoi in ds_duoi {
        if !duoi.starts_with('.') || BO_QUA.iter().any(|b| b.eq_ignore_ascii_case(&duoi)) {
            continue;
        }
        if ra.iter().any(|l| l.duoi.eq_ignore_ascii_case(&duoi)) {
            continue;
        }
        let progid = reg::doc(reg::hkcr(), &duoi, "").map(|(_, dl)| reg::chu(&dl)).unwrap_or_default();
        let mut cac_khoa = Vec::new();
        if !progid.is_empty() {
            cac_khoa.push(format!(r"{duoi}\{progid}\ShellNew"));
        }
        cac_khoa.push(format!(r"{duoi}\ShellNew"));
        if let Some(nguon) = cac_khoa.iter().find_map(|k| doc_shell_new(k, &duoi)) {
            ra.push(LoaiMoi { ten: ten_loai(&duoi, &progid), duoi: duoi.to_lowercase(), nguon });
        }
    }
    // Shortcut comes first like Explorer, the rest by name.
    // Lối tắt đứng đầu như Explorer, còn lại theo tên.
    ra.sort_by(|a, b| (a.nguon != NguonMau::LoiTat).cmp(&(b.nguon != NguonMau::LoiTat)).then_with(|| a.ten.to_lowercase().cmp(&b.ten.to_lowercase())));
    ra
}

/// Opens the Windows create-shortcut wizard for the .lnk file just created (like Explorer).
/// Mở trình hướng dẫn tạo lối tắt của Windows cho tệp .lnk vừa tạo (như Explorer).
pub fn mo_trinh_tao_loi_tat(duong: &Path) -> Result<(), String> {
    let he_thong = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join(r"System32\rundll32.exe");
    std::process::Command::new(he_thong)
        .arg("appwiz.cpl,NewLinkHere")
        .arg(duong)
        .spawn()
        .map(|_| ())
        .map_err(|e| loi::trf!("couldn't open the Create Shortcut wizard: {e}", "không mở được trình tạo lối tắt: {e}"))
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    struct Tam(PathBuf);
    impl Tam {
        fn moi(ten: &str) -> Tam {
            let p = std::env::temp_dir().join(format!("qlt_moi_mau_{}_{ten}", std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            Tam(p)
        }
    }
    impl Drop for Tam {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn ten_tep_moi_va_bien_moi_truong() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        let l = LoaiMoi { ten: "Microsoft Word Document".into(), duoi: ".docx".into(), nguon: NguonMau::Rong };
        assert_eq!(l.ten_tep(), "Microsoft Word Document mới.docx");
        let lt = LoaiMoi { ten: "Lối tắt".into(), duoi: ".lnk".into(), nguon: NguonMau::LoiTat };
        assert_eq!(lt.ten_tep(), "Lối tắt mới.lnk");
        std::env::set_var("QLT_THU_BIEN", r"C:\X");
        assert_eq!(mo_rong_bien(r"%QLT_THU_BIEN%\ShellNew\a.docx"), r"C:\X\ShellNew\a.docx");
        assert_eq!(mo_rong_bien("%KHONG_CO_BIEN_NAY_9%\\a"), "%KHONG_CO_BIEN_NAY_9%\\a");
        assert_eq!(mo_rong_bien("50% giam"), "50% giam");
    }

    #[test]
    fn doc_registry_khong_loi_va_khong_trung_duoi() {
        let ds = doc();
        for (i, l) in ds.iter().enumerate() {
            assert!(l.duoi.starts_with('.'), "{l:?}");
            assert!(!ds[..i].iter().any(|k| k.duoi == l.duoi), "trùng {}", l.duoi);
            assert!(!BO_QUA.contains(&l.duoi.as_str()));
            if let NguonMau::Tep(p) = &l.nguon {
                assert!(p.is_file(), "{p:?}");
            }
        }
        println!("{} loại: {:?}", ds.len(), ds.iter().map(|l| format!("{} ({})", l.ten, l.duoi)).collect::<Vec<_>>());
    }

    #[test]
    fn tao_tu_mau_qua_quy_tac_roi_hoan_tac() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        let tam = Tam::moi("tao");
        // FileName-style template: the template file is looked up in the folder list.
        // Mẫu kiểu FileName: tệp mẫu tìm trong danh sách thư mục.
        let tm_mau = tam.0.join("ShellNew");
        std::fs::create_dir(&tm_mau).unwrap();
        std::fs::write(tm_mau.join("mau.docx"), b"PK\x03\x04 mau word").unwrap();
        let tep = tim_tep_mau("mau.docx", &[tam.0.join("khong_co"), tm_mau.clone()]).unwrap();
        let cac = [
            LoaiMoi { ten: "Tài liệu".into(), duoi: ".docx".into(), nguon: NguonMau::Tep(tep) },
            LoaiMoi { ten: "Thư mục nén".into(), duoi: ".zip".into(), nguon: NguonMau::NoiDung(vec![80, 75, 5, 6, 0, 0]) },
            LoaiMoi { ten: "Ảnh".into(), duoi: ".bmp".into(), nguon: NguonMau::Rong },
        ];
        let dich = tam.0.join("dich");
        std::fs::create_dir(&dich).unwrap();
        for l in &cac {
            let nd = l.noi_dung().unwrap();
            let (kh, duong) = quy_tac::thao_tac::tao_tep_mau(&dich, &l.ten_tep(), nd.clone());
            let nk = quy_tac::ap_dung(&kh);
            assert!(nk.tron_ven(), "{:?}", nk.loi);
            assert_eq!(std::fs::read(&duong).unwrap(), nd);
            // Create again: a non-conflicting name.
            // Tạo lần nữa: tên không trùng.
            let (_, lan2) = quy_tac::thao_tac::tao_tep_mau(&dich, &l.ten_tep(), nd);
            assert!(lan2.to_string_lossy().contains(" (2)"));
            assert!(quy_tac::hoan_tac(&nk).tron_ven());
            assert!(!duong.exists());
        }
        // Template file no longer exists: report a clear error, create nothing.
        // Tệp mẫu không còn: báo lỗi rõ, không tạo gì.
        let mat = LoaiMoi { ten: "X".into(), duoi: ".x".into(), nguon: NguonMau::Tep(tam.0.join("mat.x")) };
        assert!(mat.noi_dung().unwrap_err().contains("không đọc được tệp mẫu"));
    }
}
