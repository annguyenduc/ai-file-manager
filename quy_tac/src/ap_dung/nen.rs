//! Nén / giải nén ZIP cho "Nén thành tệp ZIP" và "Giải nén tất cả" (crate `zip`, chỉ deflate).
//!
//! - Chỉ TẠO MỚI: tệp ZIP mới (không ghi đè), hay thư mục mới để giải nén vào. Hỏng hay bị huỷ
//!   giữa chừng thì xoá phần dở (toàn bộ là của chính mình), không đụng tệp nào khác. Nhờ vậy
//!   hoàn tác chỉ là đưa tệp ZIP / thư mục mới vào Thùng rác.
//! - Tiến độ theo byte (đọc vào khi nén, ghi ra khi giải nén), huỷ và tạm dừng qua [`TienDo`].
//! - Tên trong ZIP: UTF-8, ngăn bằng `/`. Khi giải nén, tên được làm sạch theo luật Windows
//!   (ký tự cấm thành `_`, bỏ dấu chấm / cách ở cuối); mục có `..` hay đường dẫn tuyệt đối bị bỏ
//!   qua (chặn "zip slip"). Tệp có mật khẩu: báo chưa hỗ trợ.
use std::fs;
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::TienDo;
use zip::write::SimpleFileOptions;
use zip::CompressionMethod;

const KHOI: usize = 256 * 1024;
/// Số khoảng 100 ns từ 1601-01-01 tới 1970-01-01.
const LECH_FILETIME: u64 = 116_444_736_000_000_000;

fn loi_huy() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, loi::ngon_ngu::tr("canceled as requested", "đã huỷ theo yêu cầu"))
}

fn loi_zip(e: zip::result::ZipError) -> io::Error {
    let chu = e.to_string();
    if chu.to_lowercase().contains("password") {
        return io::Error::other(loi::ngon_ngu::tr("the ZIP file is password-protected: extracting it isn't supported yet", "tệp ZIP có mật khẩu: chưa hỗ trợ giải nén"));
    }
    match e {
        zip::result::ZipError::Io(e) => e,
        zip::result::ZipError::UnsupportedArchive(_) => io::Error::other(loi::trf!("the ZIP file uses an unsupported compression method ({chu})", "tệp ZIP dùng kiểu nén chưa hỗ trợ ({chu})")),
        _ => io::Error::other(loi::trf!("the ZIP file is damaged or can't be read ({chu})", "tệp ZIP hỏng hoặc không đọc được ({chu})")),
    }
}

/// Chép từng khối, cộng tiến độ, đứng chờ khi tạm dừng, báo lỗi khi huỷ.
fn chep_khoi(vao: &mut impl Read, ra: &mut impl Write, td: &TienDo) -> io::Result<u64> {
    let mut dem = vec![0u8; KHOI];
    let mut tong = 0u64;
    loop {
        if td.cho_neu_tam_dung() {
            return Err(loi_huy());
        }
        let n = match vao.read(&mut dem) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        ra.write_all(&dem[..n])?;
        tong += n as u64;
        td.xong.fetch_add(n as u64, Ordering::Relaxed);
    }
    Ok(tong)
}

fn sang_filetime(t: SystemTime) -> u64 {
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) => LECH_FILETIME + (d.as_nanos() / 100) as u64,
        Err(_) => LECH_FILETIME,
    }
}

/// Giờ sửa của tệp thành giờ kiểu DOS (giờ địa phương) của ZIP.
fn gio_zip(t: SystemTime) -> zip::DateTime {
    use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows_sys::Win32::Storage::FileSystem::FileTimeToLocalFileTime;
    use windows_sys::Win32::System::Time::FileTimeToSystemTime;
    let ft = sang_filetime(t);
    let utc = FILETIME { dwLowDateTime: ft as u32, dwHighDateTime: (ft >> 32) as u32 };
    let mut dia_phuong = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    // SAFETY: con trỏ tới biến trên ngăn xếp, sống suốt lời gọi.
    let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    let ok = unsafe { FileTimeToLocalFileTime(&utc, &mut dia_phuong) != 0 && FileTimeToSystemTime(&dia_phuong, &mut st) != 0 };
    if !ok {
        return zip::DateTime::default();
    }
    zip::DateTime::from_date_and_time(st.wYear, st.wMonth as u8, st.wDay as u8, st.wHour as u8, st.wMinute as u8, st.wSecond as u8)
        .unwrap_or_default()
}

/// Giờ kiểu DOS (giờ địa phương) trong ZIP thành SystemTime.
fn gio_tu_zip(d: zip::DateTime) -> Option<SystemTime> {
    use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows_sys::Win32::Storage::FileSystem::LocalFileTimeToFileTime;
    use windows_sys::Win32::System::Time::SystemTimeToFileTime;
    let st = SYSTEMTIME {
        wYear: d.year(),
        wMonth: d.month() as u16,
        wDayOfWeek: 0,
        wDay: d.day() as u16,
        wHour: d.hour() as u16,
        wMinute: d.minute() as u16,
        wSecond: d.second() as u16,
        wMilliseconds: 0,
    };
    let mut dia_phuong = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let mut utc = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    // SAFETY: con trỏ tới biến trên ngăn xếp, sống suốt lời gọi.
    let ok = unsafe { SystemTimeToFileTime(&st, &mut dia_phuong) != 0 && LocalFileTimeToFileTime(&dia_phuong, &mut utc) != 0 };
    if !ok {
        return None;
    }
    let ft = ((utc.dwHighDateTime as u64) << 32) | utc.dwLowDateTime as u64;
    Some(UNIX_EPOCH + Duration::from_nanos(ft.checked_sub(LECH_FILETIME)?.saturating_mul(100)))
}

fn tuy_chon(md: &fs::Metadata) -> SimpleFileOptions {
    let mut tc = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated).large_file(md.len() >= 0xFFFF_FFFF);
    if let Ok(t) = md.modified() {
        tc = tc.last_modified_time(gio_zip(t));
    }
    tc
}

fn them<W: Write + Seek>(zw: &mut zip::ZipWriter<W>, p: &Path, ten: &str, td: &TienDo) -> io::Result<()> {
    let md = fs::symlink_metadata(p)?;
    if md.file_type().is_symlink() && p.is_dir() {
        // Liên kết thư mục (junction, symlink): không đi theo, không nén.
        return Ok(());
    }
    if md.is_dir() {
        zw.add_directory(format!("{ten}/"), tuy_chon(&md)).map_err(loi_zip)?;
        let mut con: Vec<(String, PathBuf)> =
            fs::read_dir(p)?.flatten().map(|m| (m.file_name().to_string_lossy().into_owned(), m.path())).collect();
        con.sort();
        for (ten_con, duong) in con {
            them(zw, &duong, &format!("{ten}/{ten_con}"), td)?;
        }
        return Ok(());
    }
    let md = fs::metadata(p)?;
    zw.start_file(ten, tuy_chon(&md)).map_err(loi_zip)?;
    chep_khoi(&mut fs::File::open(p)?, zw, td)?;
    td.them_muc(1);
    Ok(())
}

/// Nén các mục (tệp, thư mục) thành tệp ZIP MỚI `den` (đã có thì báo lỗi, không ghi đè).
/// Hỏng hay bị huỷ: xoá tệp ZIP dở.
pub fn nen_zip(cac_muc: &[PathBuf], den: &Path, td: &TienDo) -> io::Result<()> {
    let tep = fs::OpenOptions::new().write(true).create_new(true).open(den).map_err(|e| {
        if e.kind() == io::ErrorKind::AlreadyExists {
            io::Error::new(e.kind(), loi::trf!("\"{}\" already exists; not overwritten", "đã có \"{}\"; không ghi đè", den.display()))
        } else {
            e
        }
    })?;
    let lam = || -> io::Result<()> {
        let mut zw = zip::ZipWriter::new(io::BufWriter::new(tep));
        for m in cac_muc {
            let ten = m.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_else(|| "muc".into());
            them(&mut zw, m, &ten, td)?;
        }
        zw.finish().map_err(loi_zip)?.flush()
    };
    let r = lam();
    if r.is_err() {
        let _ = fs::remove_file(den);
    }
    r
}

const KY_TU_CAM: &[char] = &['<', '>', ':', '"', '|', '?', '*'];

/// Đường dẫn tương đối an toàn trên Windows cho tên mục trong ZIP; `None` khi tên có `..`,
/// là đường dẫn tuyệt đối hoặc rỗng.
pub fn ten_an_toan(ten: &str) -> Option<PathBuf> {
    if ten.starts_with('/') || ten.starts_with('\\') || ten.get(1..2) == Some(":") {
        return None;
    }
    let mut ra = PathBuf::new();
    for phan in ten.split(['/', '\\']) {
        if phan.is_empty() || phan == "." {
            continue;
        }
        if phan == ".." {
            return None;
        }
        let sach: String = phan.chars().map(|c| if KY_TU_CAM.contains(&c) || (c as u32) < 32 { '_' } else { c }).collect();
        let sach = sach.trim_end_matches(['.', ' ']);
        ra.push(if sach.is_empty() { "_" } else { sach });
    }
    (!ra.as_os_str().is_empty()).then_some(ra)
}

/// (Tổng byte sau giải nén, số tệp) của một tệp ZIP (chỉ đọc mục lục).
pub fn dem_trong_zip(tu: &Path) -> io::Result<(u64, u64)> {
    let mut za = zip::ZipArchive::new(io::BufReader::new(fs::File::open(tu)?)).map_err(loi_zip)?;
    let (mut byte, mut tep) = (0u64, 0u64);
    for i in 0..za.len() {
        let f = za.by_index_raw(i).map_err(loi_zip)?;
        if !f.is_dir() {
            byte += f.size();
            tep += 1;
        }
    }
    Ok((byte, tep))
}

/// Giải nén cả tệp ZIP `tu` vào thư mục MỚI `den` (đã có thì báo lỗi). Hỏng hay bị huỷ: xoá
/// thư mục dở. Trả số mục bị bỏ qua vì tên không an toàn.
pub fn giai_nen(tu: &Path, den: &Path, td: &TienDo) -> io::Result<usize> {
    let mut za = zip::ZipArchive::new(io::BufReader::new(fs::File::open(tu)?)).map_err(loi_zip)?;
    fs::create_dir(den).map_err(|e| {
        if e.kind() == io::ErrorKind::AlreadyExists {
            io::Error::new(e.kind(), loi::trf!("\"{}\" already exists; not overwritten", "đã có \"{}\"; không ghi đè", den.display()))
        } else {
            e
        }
    })?;
    let mut lam = || -> io::Result<usize> {
        let mut bo_qua = 0;
        for i in 0..za.len() {
            let mut f = za.by_index(i).map_err(loi_zip)?;
            let ten_muc = f.name().map_err(loi_zip)?.into_owned();
            let Some(tuong_doi) = ten_an_toan(&ten_muc) else {
                bo_qua += 1;
                continue;
            };
            let dich = den.join(&tuong_doi);
            if f.is_dir() {
                fs::create_dir_all(&dich)?;
                continue;
            }
            if let Some(cha) = dich.parent() {
                fs::create_dir_all(cha)?;
            }
            let mut ra = fs::OpenOptions::new().write(true).create_new(true).open(&dich)?;
            chep_khoi(&mut f, &mut ra, td)?;
            if let Some(t) = f.last_modified().and_then(gio_tu_zip) {
                let _ = ra.set_modified(t);
            }
            td.them_muc(1);
        }
        Ok(bo_qua)
    };
    let r = lam();
    if r.is_err() {
        let _ = fs::remove_dir_all(den);
    }
    r
}

#[cfg(test)]
mod kiem_thu {
    use super::*;
    use crate::thu_tam::ThuMucTam;

    #[test]
    fn ten_trong_zip_an_toan() {
        assert_eq!(ten_an_toan("a/b/c.txt"), Some(PathBuf::from("a\\b\\c.txt")));
        assert_eq!(ten_an_toan("./a//b.txt"), Some(PathBuf::from("a\\b.txt")));
        assert_eq!(ten_an_toan("../x.txt"), None);
        assert_eq!(ten_an_toan("a/../../x.txt"), None);
        assert_eq!(ten_an_toan("/etc/passwd"), None);
        assert_eq!(ten_an_toan("C:/Windows/x"), None);
        assert_eq!(ten_an_toan("a:b?.txt"), None);
        assert_eq!(ten_an_toan("x<y>z?.txt"), Some(PathBuf::from("x_y_z_.txt")));
        assert_eq!(ten_an_toan("ab:c.txt"), Some(PathBuf::from("ab_c.txt")));
        assert_eq!(ten_an_toan("thu muc. /x"), Some(PathBuf::from("thu muc\\x")));
        assert_eq!(ten_an_toan(""), None);
    }

    #[test]
    fn nen_roi_giai_nen_giu_nguyen_noi_dung() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        let tam = ThuMucTam::moi("nen_khu_hoi");
        fs::create_dir_all(tam.p("goc\\Thư mục con\\rỗng")).unwrap();
        fs::write(tam.p("goc\\a.txt"), b"xin chao").unwrap();
        let lon: Vec<u8> = (0..3_000_000u32).map(|i| (i % 253) as u8).collect();
        fs::write(tam.p("goc\\Thư mục con\\lớn.bin"), &lon).unwrap();
        fs::write(tam.p("le.txt"), b"tep le").unwrap();
        let td = TienDo::default();
        nen_zip(&[tam.p("goc"), tam.p("le.txt")], &tam.p("goi.zip"), &td).unwrap();
        assert_eq!(td.xong.load(Ordering::Relaxed), 8 + 3_000_000 + 6);
        assert_eq!(td.muc_xong.load(Ordering::Relaxed), 3);
        assert_eq!(dem_trong_zip(&tam.p("goi.zip")).unwrap(), (8 + 3_000_000 + 6, 3));
        // Không ghi đè tệp ZIP đã có.
        assert!(nen_zip(&[tam.p("le.txt")], &tam.p("goi.zip"), &TienDo::default()).is_err());
        let td = TienDo::default();
        assert_eq!(giai_nen(&tam.p("goi.zip"), &tam.p("ra"), &td).unwrap(), 0);
        assert_eq!(fs::read(tam.p("ra\\goc\\a.txt")).unwrap(), b"xin chao");
        assert_eq!(fs::read(tam.p("ra\\goc\\Thư mục con\\lớn.bin")).unwrap(), lon);
        assert!(tam.p("ra\\goc\\Thư mục con\\rỗng").is_dir());
        assert_eq!(fs::read(tam.p("ra\\le.txt")).unwrap(), b"tep le");
        // Giờ sửa giữ được (ZIP lưu tới 2 giây).
        let goc = fs::metadata(tam.p("goc\\a.txt")).unwrap().modified().unwrap();
        let ra = fs::metadata(tam.p("ra\\goc\\a.txt")).unwrap().modified().unwrap();
        let lech = goc.duration_since(ra).unwrap_or_else(|e| e.duration());
        assert!(lech <= Duration::from_secs(2), "{lech:?}");
        // Thư mục đích đã có: không giải nén.
        assert!(giai_nen(&tam.p("goi.zip"), &tam.p("ra"), &TienDo::default()).is_err());
    }

    #[test]
    fn huy_khi_nen_va_giai_nen_khong_de_lai_phan_do() {
        let tam = ThuMucTam::moi("nen_huy");
        fs::write(tam.p("a.bin"), vec![1u8; 2_000_000]).unwrap();
        let td = TienDo::default();
        td.huy.store(true, Ordering::Relaxed);
        assert!(nen_zip(&[tam.p("a.bin")], &tam.p("a.zip"), &td).is_err());
        assert!(!tam.p("a.zip").exists());
        nen_zip(&[tam.p("a.bin")], &tam.p("a.zip"), &TienDo::default()).unwrap();
        assert!(giai_nen(&tam.p("a.zip"), &tam.p("ra"), &td).is_err());
        assert!(!tam.p("ra").exists());
        // Tệp không phải ZIP: báo lỗi, không tạo thư mục.
        fs::write(tam.p("hong.zip"), b"khong phai zip").unwrap();
        assert!(giai_nen(&tam.p("hong.zip"), &tam.p("ra2"), &TienDo::default()).is_err());
        assert!(!tam.p("ra2").exists());
    }
}
