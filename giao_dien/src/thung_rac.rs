//! Recycle Bin page (`::{645FF040-…}`): lists what the current user deleted, on every drive,
//! straight from the Recycle Bin's own files, without the shell. Each deleted item is a pair in
//! `X:\$Recycle.Bin\<user SID>\`: `$Rxxxxxx.ext` holds the data (file or folder), `$Ixxxxxx.ext`
//! holds the original path, size and deletion time.
//! - Restore: moves `$R…` back to its original path (a new name like "a (2).txt" if that name is
//!   taken, missing folders are recreated) as a regular job, so Undo puts it back in the bin. The
//!   `$I…` file is left alone: an `$I` without its `$R` is not listed (Windows cleans it up).
//! - Delete permanently / Empty Recycle Bin: deletes both files of each pair, after confirmation.
//!
//! Trang Thùng rác (`::{645FF040-…}`): liệt kê những gì người dùng hiện tại đã xoá, trên mọi ổ,
//! đọc thẳng từ tệp riêng của Thùng rác, không qua shell. Mỗi mục đã xoá là một cặp trong
//! `X:\$Recycle.Bin\<SID người dùng>\`: `$Rxxxxxx.đuôi` giữ dữ liệu (tệp hay thư mục), `$Ixxxxxx.đuôi`
//! giữ đường dẫn gốc, kích thước và lúc xoá.
//! - Khôi phục: chuyển `$R…` về đường dẫn gốc (tên mới kiểu "a (2).txt" nếu tên đó đã có, thư mục
//!   thiếu thì tạo lại) như một việc thường, nên Hoàn tác đưa nó lại vào thùng. Tệp `$I…` để nguyên:
//!   `$I` không còn `$R` thì không được liệt kê (Windows tự dọn).
//! - Xoá vĩnh viễn / Dọn sạch Thùng rác: xoá cả hai tệp của từng cặp, sau khi hỏi xác nhận.

use crate::dieu_khien::BoDieuKhien;
use crate::quy_tac_gd::{self, Viec};
use loi::MucTep;
use quy_tac::{Buoc, HanhDong, KeHoach, LoaiViec};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// One deleted item.
/// Một mục đã xoá.
#[derive(Debug, Clone, PartialEq)]
pub struct MucRac {
    /// `$R…`: the data.
    /// `$R…`: dữ liệu.
    pub r: PathBuf,
    /// `$I…`: the record.
    /// `$I…`: bản ghi.
    pub i: PathBuf,
    /// Original full path.
    /// Đường dẫn đầy đủ lúc trước.
    pub goc: PathBuf,
    pub kich_thuoc: u64,
    /// Deletion time, seconds since 1970 (UTC).
    /// Lúc xoá, giây tính từ 1970 (UTC).
    pub luc_xoa: Option<i64>,
    pub la_thu_muc: bool,
}

/// Seconds between 1601-01-01 (FILETIME) and 1970-01-01.
/// Số giây từ 1601-01-01 (FILETIME) tới 1970-01-01.
const GIAY_1601_1970: i64 = 11_644_473_600;

/// Reads an `$I` record: (size, deletion time, original path). Version 1 (Vista to 8.1) has a fixed
/// 260-character path; version 2 (Windows 10 / 11) has a length then the path.
/// Đọc một bản ghi `$I`: (kích thước, lúc xoá, đường dẫn gốc). Phiên bản 1 (Vista tới 8.1) có đường
/// dẫn cố định 260 ký tự; phiên bản 2 (Windows 10 / 11) có độ dài rồi tới đường dẫn.
pub fn doc_i(b: &[u8]) -> Option<(u64, Option<i64>, PathBuf)> {
    let so8 = |tu: usize| b.get(tu..tu + 8).map(|x| u64::from_le_bytes(x.try_into().unwrap_or([0; 8])));
    let phien_ban = so8(0)?;
    let kich_thuoc = so8(8)?;
    let ft = so8(16)? as i64;
    let (dau, toi_da) = match phien_ban {
        1 => (24, 260),
        2 => (28, u32::from_le_bytes(b.get(24..28)?.try_into().ok()?) as usize),
        _ => return None,
    };
    let chu: Vec<u16> = b.get(dau..)?.chunks_exact(2).take(toi_da).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    let duong = String::from_utf16(&chu).ok()?;
    if duong.is_empty() {
        return None;
    }
    let luc = (ft > 0).then(|| ft / 10_000_000 - GIAY_1601_1970);
    Some((kich_thuoc, luc, PathBuf::from(duong)))
}

/// Text form of the current user's SID ("S-1-5-21-…"), the name of their folder in `$Recycle.Bin`.
/// Dạng chữ của SID người dùng hiện tại ("S-1-5-21-…"), tên thư mục của họ trong `$Recycle.Bin`.
#[cfg(windows)]
fn sid_hien_tai() -> Option<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, HANDLE};
    use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows_sys::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    // SAFETY: the token handle is closed before returning; the buffer is large enough for
    // TOKEN_USER (size asked first) and aligned for u64; the SID string is freed with LocalFree.
    // SAFETY: handle token được đóng trước khi trả về; bộ đệm đủ lớn cho TOKEN_USER (hỏi cỡ trước)
    // và căn theo u64; chuỗi SID được giải phóng bằng LocalFree.
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let mut can = 0u32;
        GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut can);
        let mut dem = vec![0u64; (can as usize).div_ceil(8).max(1)];
        let ok = GetTokenInformation(token, TokenUser, dem.as_mut_ptr().cast(), can, &mut can) != 0;
        CloseHandle(token);
        if !ok {
            return None;
        }
        let nguoi = &*(dem.as_ptr() as *const TOKEN_USER);
        let mut chu: *mut u16 = std::ptr::null_mut();
        if ConvertSidToStringSidW(nguoi.User.Sid, &mut chu) == 0 || chu.is_null() {
            return None;
        }
        let mut n = 0;
        while *chu.add(n) != 0 {
            n += 1;
        }
        let sid = String::from_utf16_lossy(std::slice::from_raw_parts(chu, n));
        LocalFree(chu.cast());
        Some(sid)
    }
}

#[cfg(not(windows))]
fn sid_hien_tai() -> Option<String> {
    None
}

/// The current user's Recycle Bin folders, one per drive that has one.
/// Các thư mục Thùng rác của người dùng hiện tại, mỗi ổ có thùng một thư mục.
fn cac_thung() -> Vec<PathBuf> {
    let Some(sid) = sid_hien_tai() else { return Vec::new() };
    loi::he_thong::o_dia(false).into_iter().map(|o| o.duong_dan.join("$Recycle.Bin").join(&sid)).filter(|d| d.is_dir()).collect()
}

/// Every item in the current user's Recycle Bin (most recently deleted first).
/// Mọi mục trong Thùng rác của người dùng hiện tại (mục xoá gần nhất trước).
pub fn liet_ke() -> Vec<MucRac> {
    let mut ra = Vec::new();
    for thung in cac_thung() {
        let Ok(doc) = std::fs::read_dir(&thung) else { continue };
        for e in doc.flatten() {
            let ten = e.file_name().to_string_lossy().into_owned();
            let Some(duoi) = ten.strip_prefix("$I") else { continue };
            let r = thung.join(format!("$R{duoi}"));
            let Ok(meta_r) = std::fs::symlink_metadata(&r) else { continue };
            let Some((kich_thuoc, luc_xoa, goc)) = std::fs::read(e.path()).ok().and_then(|b| doc_i(&b)) else { continue };
            ra.push(MucRac { r, i: e.path(), goc, kich_thuoc, luc_xoa, la_thu_muc: meta_r.is_dir() });
        }
    }
    ra.sort_by(|a, b| b.luc_xoa.cmp(&a.luc_xoa));
    ra
}

/// Page items: name and type from the original name, "Location" = the original folder,
/// date = deletion time; the path is the `$R…` (real icon, thumbnail, Properties).
/// Mục của trang: tên và loại theo tên gốc, "Vị trí" = thư mục gốc, ngày = lúc xoá;
/// đường dẫn là `$R…` (biểu tượng thật, hình thu nhỏ, Thuộc tính).
pub fn muc_trang(rieng_tu: bool) -> Vec<MucTep> {
    if rieng_tu {
        return Vec::new();
    }
    liet_ke()
        .into_iter()
        .map(|m| {
            let ten = m.goc.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_else(|| m.goc.display().to_string());
            let cha = m.goc.parent().map(|p| p.display().to_string()).unwrap_or_default();
            MucTep::moi(ten, m.la_thu_muc, false, if m.la_thu_muc { 0 } else { m.kich_thuoc }, m.luc_xoa).voi_duong(m.r, cha)
        })
        .collect()
}

/// The record that goes with a `$R…` path.
/// Bản ghi đi kèm một đường dẫn `$R…`.
fn i_cua(r: &Path) -> Option<PathBuf> {
    let ten = r.file_name()?.to_str()?;
    Some(r.with_file_name(format!("$I{}", ten.strip_prefix("$R")?)))
}

/// Whether a path is the data of a Recycle Bin item (`…\$Recycle.Bin\…\$R…`).
/// Một đường dẫn có phải dữ liệu của một mục trong Thùng rác (`…\$Recycle.Bin\…\$R…`) không.
pub fn la_muc_rac(duong: &Path) -> bool {
    duong.file_name().and_then(|t| t.to_str()).is_some_and(|t| t.starts_with("$R"))
        && duong.components().any(|c| c.as_os_str().eq_ignore_ascii_case("$Recycle.Bin"))
}

/// Plan that moves each item back to where it was. A taken name gets " (2)"…; missing folders are recreated.
/// Kế hoạch chuyển từng mục về chỗ cũ. Tên đã có thì thêm " (2)"…; thư mục thiếu thì tạo lại.
pub fn ke_hoach_khoi_phuc(cac_r: &[PathBuf]) -> KeHoach {
    let mut kh = KeHoach::moi(LoaiViec::ThaoTacTep);
    let mut da_dung: HashSet<String> = HashSet::new();
    let mut da_tao: HashSet<PathBuf> = HashSet::new();
    for r in cac_r {
        let Some(goc) = i_cua(r).and_then(|i| std::fs::read(i).ok()).and_then(|b| doc_i(&b)).map(|(_, _, g)| g) else { continue };
        let (Some(cha), Some(ten)) = (goc.parent(), goc.file_name()) else { continue };
        // Missing folders, outermost first.
        // Các thư mục còn thiếu, từ ngoài vào trong.
        let mut thieu: Vec<PathBuf> = cha.ancestors().take_while(|a| !a.as_os_str().is_empty() && !a.exists()).map(Path::to_path_buf).collect();
        thieu.reverse();
        for t in thieu {
            if da_tao.insert(t.clone()) {
                kh.buoc.push(Buoc::moi(HanhDong::TaoThuMuc { duong: t }, loi::ngon_ngu::tr("Recreate the original folder", "Tạo lại thư mục gốc"), false));
            }
        }
        let den = quy_tac::thao_tac::ten_khong_trung(cha, &ten.to_string_lossy(), r.is_dir(), &da_dung);
        da_dung.insert(quy_tac::kiem_tra::khoa(&den));
        kh.buoc.push(Buoc::moi(HanhDong::Chuyen { tu: r.clone(), den }, loi::ngon_ngu::tr("Restore", "Khôi phục"), false));
    }
    quy_tac::kiem_tra(&mut kh);
    kh
}

/// Plan that permanently deletes the items (data and record of each).
/// Kế hoạch xoá vĩnh viễn các mục (dữ liệu và bản ghi của từng mục).
pub fn ke_hoach_xoa(cac_r: &[PathBuf]) -> KeHoach {
    let mut kh = KeHoach::moi(LoaiViec::ThaoTacTep);
    for r in cac_r {
        kh.buoc.push(Buoc::moi(HanhDong::XoaVinhVien { duong: r.clone() }, loi::ngon_ngu::tr("Delete permanently", "Xoá vĩnh viễn"), false));
        if let Some(i) = i_cua(r).filter(|i| i.exists()) {
            kh.buoc.push(Buoc::moi(HanhDong::XoaVinhVien { duong: i }, loi::ngon_ngu::tr("Delete permanently", "Xoá vĩnh viễn"), false));
        }
    }
    quy_tac::kiem_tra(&mut kh);
    kh
}

/// Reloads the page once a job is done.
/// Tải lại trang khi việc xong.
fn tai_lai_sau() -> Option<quy_tac_gd::SauKhiLam> {
    Some(Box::new(|bo: &BoDieuKhien, _| bo.tai_lai_cac_ngan()))
}

/// The selected Recycle Bin items (their `$R…` paths).
/// Các mục Thùng rác đang chọn (đường dẫn `$R…` của chúng).
fn dang_chon(bo: &BoDieuKhien) -> Vec<PathBuf> {
    let t = bo.trang_thai.borrow();
    let ngan = t.ngan_hd();
    ngan.cac_muc_chon().into_iter().filter_map(|m| m.phu.as_ref().map(|p| p.duong.clone())).filter(|d| la_muc_rac(d)).collect()
}

fn goi(cac: &[PathBuf]) -> String {
    match cac {
        [r] => {
            let ten = i_cua(r).and_then(|i| std::fs::read(i).ok()).and_then(|b| doc_i(&b)).and_then(|(_, _, g)| g.file_name().map(|t| t.to_string_lossy().into_owned()));
            loi::trf!("“{}”", "«{}»", ten.unwrap_or_default())
        }
        ds => loi::trf!("{} items", "{} mục", ds.len()),
    }
}

/// Restores the selected items (Undo puts them back in the bin).
/// Khôi phục các mục đang chọn (Hoàn tác đưa chúng lại vào thùng).
pub fn khoi_phuc(bo: &BoDieuKhien) {
    let cac = dang_chon(bo);
    if cac.is_empty() {
        return;
    }
    if !bo.cho_mo_tep {
        return bo.bao(loi::ngon_ngu::tr("Test mode: nothing was restored.", "Chế độ tự thử: không khôi phục gì."));
    }
    let kh = ke_hoach_khoi_phuc(&cac);
    if let Some(x) = kh.buoc.iter().find_map(|b| b.xung_dot.as_ref()) {
        return bo.bao(&loi::trf!("Couldn't restore: {}.", "Không khôi phục được: {}.", x));
    }
    let g = goi(&cac);
    let viec = Viec { ke_hoach: kh, mo_ta: loi::trf!("Restore {}", "Khôi phục {}", g), cau_xong: loi::trf!("Restored {}.", "Đã khôi phục {}.", g), thu_muc: PathBuf::new(), sau: tai_lai_sau() };
    quy_tac_gd::chay_viec(bo, viec);
}

/// Permanently deletes the selected items, after confirmation.
/// Xoá vĩnh viễn các mục đang chọn, sau khi hỏi xác nhận.
pub fn xoa_han(bo: &BoDieuKhien) {
    let cac = dang_chon(bo);
    if cac.is_empty() {
        return;
    }
    hoi_xoa(bo, &cac, false);
}

/// Empties the Recycle Bin (every drive), after confirmation.
/// Dọn sạch Thùng rác (mọi ổ), sau khi hỏi xác nhận.
pub fn don_sach(bo: &BoDieuKhien) {
    let cac: Vec<PathBuf> = liet_ke().into_iter().map(|m| m.r).collect();
    if cac.is_empty() {
        return bo.bao(loi::ngon_ngu::tr("The Recycle Bin is already empty.", "Thùng rác đã trống."));
    }
    hoi_xoa(bo, &cac, true);
}

fn hoi_xoa(bo: &BoDieuKhien, cac: &[PathBuf], het: bool) {
    if !bo.cho_mo_tep {
        return bo.bao(loi::ngon_ngu::tr("Test mode: nothing was deleted.", "Chế độ tự thử: không xoá gì."));
    }
    let kh = ke_hoach_xoa(cac);
    let g = goi(cac);
    let (tieu_de, cau) = if het {
        (
            loi::ngon_ngu::tr("Empty Recycle Bin?", "Dọn sạch Thùng rác?"),
            loi::trf!("All {} items in the Recycle Bin will be permanently deleted. This can't be undone.", "Toàn bộ {} mục trong Thùng rác sẽ bị xoá hẳn. Việc này KHÔNG hoàn tác được.", cac.len()),
        )
    } else {
        (loi::ngon_ngu::tr("Delete permanently?", "Xoá vĩnh viễn?"), loi::trf!("{} will be permanently deleted. This can't be undone.", "{} sẽ bị xoá hẳn. Việc này KHÔNG hoàn tác được.", g))
    };
    let viec = Viec {
        ke_hoach: kh,
        mo_ta: loi::trf!("Permanently delete {}", "Xoá vĩnh viễn {}", g),
        cau_xong: if het { loi::ngon_ngu::tr("Emptied the Recycle Bin.", "Đã dọn sạch Thùng rác.").to_string() } else { loi::trf!("Permanently deleted {}.", "Đã xoá vĩnh viễn {}.", g) },
        thu_muc: PathBuf::new(),
        sau: tai_lai_sau(),
    };
    let nut = if het { loi::ngon_ngu::tr("Empty Recycle Bin", "Dọn sạch Thùng rác") } else { loi::ngon_ngu::tr("Delete permanently", "Xoá vĩnh viễn") };
    quy_tac_gd::hoi_xac_nhan(bo, tieu_de, &cau, nut, true, viec);
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    fn ban_ghi(phien_ban: u64, duong: &str) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend(phien_ban.to_le_bytes());
        b.extend(1234u64.to_le_bytes());
        // 2024-01-01 00:00:00 UTC as FILETIME.
        // 2024-01-01 00:00:00 UTC dạng FILETIME.
        b.extend(((1_704_067_200i64 + GIAY_1601_1970) * 10_000_000).to_le_bytes());
        let chu: Vec<u16> = duong.encode_utf16().chain(std::iter::once(0)).collect();
        if phien_ban == 2 {
            b.extend((chu.len() as u32).to_le_bytes());
        }
        for c in &chu {
            b.extend(c.to_le_bytes());
        }
        if phien_ban == 1 {
            b.resize(24 + 520, 0);
        }
        b
    }

    #[test]
    fn doc_ban_ghi_hai_phien_ban() {
        for v in [1, 2] {
            let (kt, luc, goc) = doc_i(&ban_ghi(v, r"C:\Tài liệu\Báo cáo.docx")).unwrap();
            assert_eq!((kt, luc, goc), (1234, Some(1_704_067_200), PathBuf::from(r"C:\Tài liệu\Báo cáo.docx")));
        }
        assert!(doc_i(&ban_ghi(3, r"C:\a")).is_none());
        assert!(doc_i(&[0; 10]).is_none());
        assert!(doc_i(&ban_ghi(2, "")).is_none());
    }

    #[test]
    fn nhan_ra_muc_rac() {
        assert!(la_muc_rac(Path::new(r"C:\$Recycle.Bin\S-1-5-21-1\$RAB12CD.txt")));
        assert!(!la_muc_rac(Path::new(r"C:\$Recycle.Bin\S-1-5-21-1\$IAB12CD.txt")));
        assert!(!la_muc_rac(Path::new(r"C:\Data\$Rabc.txt")));
        assert_eq!(i_cua(Path::new(r"C:\$Recycle.Bin\S\$RAB.txt")), Some(PathBuf::from(r"C:\$Recycle.Bin\S\$IAB.txt")));
    }

    #[test]
    fn khoi_phuc_ve_cho_cu_va_tao_lai_thu_muc() {
        let goc = std::env::temp_dir().join(format!("qlt_thung_rac_{}", std::process::id()));
        let thung = goc.join("$Recycle.Bin").join("S-1");
        std::fs::create_dir_all(&thung).unwrap();
        let dich = goc.join("mat").join("a.txt");
        std::fs::write(thung.join("$RX1.txt"), b"x").unwrap();
        std::fs::write(thung.join("$IX1.txt"), ban_ghi(2, &dich.to_string_lossy())).unwrap();
        let kh = ke_hoach_khoi_phuc(&[thung.join("$RX1.txt")]);
        assert!(!kh.co_xung_dot(), "{kh:?}");
        assert_eq!(kh.buoc.len(), 2, "tạo lại thư mục «mat» rồi chuyển");
        assert!(matches!(&kh.buoc[1].hanh_dong, HanhDong::Chuyen { den, .. } if *den == dich));
        // The name is taken: restored as "a (2).txt".
        // Tên đã có: khôi phục thành "a (2).txt".
        std::fs::create_dir_all(dich.parent().unwrap()).unwrap();
        std::fs::write(&dich, b"y").unwrap();
        let kh = ke_hoach_khoi_phuc(&[thung.join("$RX1.txt")]);
        assert!(matches!(&kh.buoc[0].hanh_dong, HanhDong::Chuyen { den, .. } if den.file_name().unwrap() == "a (2).txt"));
        let kh = ke_hoach_xoa(&[thung.join("$RX1.txt")]);
        assert_eq!(kh.buoc.len(), 2, "xoá cả $R và $I");
        let _ = std::fs::remove_dir_all(&goc);
    }

    /// Real Recycle Bin of this PC: deletes a temporary file into it, finds it, restores it.
    /// Run by hand: `cargo test -p giao_dien thung_rac_that -- --ignored`.
    /// Thùng rác thật của máy: xoá một tệp tạm vào đó, tìm thấy, khôi phục.
    /// Chạy tay: `cargo test -p giao_dien thung_rac_that -- --ignored`.
    #[test]
    #[ignore]
    fn thung_rac_that() {
        let tep = std::env::temp_dir().join(format!("qlt_rac_that_{}.txt", std::process::id()));
        std::fs::write(&tep, b"thu").unwrap();
        let mut kh = KeHoach::moi(LoaiViec::ThaoTacTep);
        kh.buoc.push(Buoc::moi(HanhDong::VaoThungRac { duong: tep.clone() }, "thử", false));
        quy_tac::ap_dung(&kh);
        assert!(!tep.exists());
        let m = liet_ke().into_iter().find(|m| m.goc == tep).expect("tệp vừa xoá phải có trong Thùng rác");
        assert_eq!(m.kich_thuoc, 3);
        assert!(m.luc_xoa.is_some());
        quy_tac::ap_dung(&ke_hoach_khoi_phuc(std::slice::from_ref(&m.r)));
        assert_eq!(std::fs::read(&tep).unwrap(), b"thu");
        assert!(liet_ke().iter().all(|x| x.goc != tep), "đã khôi phục thì không còn liệt kê");
        let _ = std::fs::remove_file(&tep);
        let _ = std::fs::remove_file(&m.i);
    }
}
