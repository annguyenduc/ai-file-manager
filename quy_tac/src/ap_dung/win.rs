//! Lời gọi Windows cho bước ghi đĩa: đổi tên/chuyển không ghi đè, kể cả sang ổ khác.
//! Tất cả chạy bằng quyền thường.
//!
//! Mọi lời gọi Win32 trực tiếp ở đây dùng đường dẫn dạng `\\?\` (tuyệt đối, đã gọn; UNC thành
//! `\\?\UNC\...`) để không vướng giới hạn 260 ký tự. Phần đọc/ghi qua `std::fs` thì thư viện
//! chuẩn đã tự đổi sang dạng này khi cần.
use std::fs;
use std::io::{self, Read};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use super::theo_doi::{Pha, TraLoi};
use super::TienDo;
use windows_sys::Win32::Storage::FileSystem::{CopyFileExW, GetVolumePathNameW, MoveFileExW};

/// Cờ của CopyFileExW: đích đã có thì báo lỗi, không ghi đè (COPY_FILE_FAIL_IF_EXISTS).
const COPY_FILE_FAIL_IF_EXISTS: u32 = 0x1;
/// Mã lỗi Win32: khác ổ đĩa (MoveFileExW không chép qua ổ khác khi thiếu cờ COPY_ALLOWED).
const ERROR_NOT_SAME_DEVICE: i32 = 17;
const ERROR_FILE_EXISTS: i32 = 80;
const ERROR_ALREADY_EXISTS: i32 = 183;
/// Cỡ khối khi so nội dung bản chép với nguồn.
const KHOI_SO: usize = 1 << 20;

fn bat_dau(w: &[u16], tien_to: &str) -> bool {
    let t: Vec<u16> = tien_to.encode_utf16().collect();
    w.len() >= t.len() && w[..t.len()] == t[..]
}

/// Đường dẫn dạng `\\?\` cho lời gọi Win32: tuyệt đối, đã gọn ("." và ".." bỏ, `/` thành `\`),
/// UNC `\\máy\chia_sẻ\...` thành `\\?\UNC\máy\chia_sẻ\...`. Đường dẫn đã có `\\?\` hay `\\.\` giữ nguyên.
pub fn dang_dai(p: &Path) -> io::Result<PathBuf> {
    let w: Vec<u16> = p.as_os_str().encode_wide().collect();
    if bat_dau(&w, r"\\?\") || bat_dau(&w, r"\\.\") {
        return Ok(p.to_path_buf());
    }
    // std::path::absolute gọi GetFullPathNameW: gọn đường dẫn, nhận được cả đường dẫn dài.
    let tuyet_doi = std::path::absolute(p)?;
    let w: Vec<u16> = tuyet_doi.as_os_str().encode_wide().collect();
    let ra: Vec<u16> = if bat_dau(&w, r"\\?\") || bat_dau(&w, r"\\.\") {
        w
    } else if bat_dau(&w, r"\\") {
        r"\\?\UNC\".encode_utf16().chain(w[2..].iter().copied()).collect()
    } else {
        r"\\?\".encode_utf16().chain(w.iter().copied()).collect()
    };
    Ok(PathBuf::from(std::ffi::OsString::from_wide(&ra)))
}

/// Chuỗi UTF-16 kết thúc bằng một ký tự 0.
fn chuoi_rong(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

/// Khoá so gốc ổ đĩa: bỏ tiền tố `\\?\` (UNC về `\\`), chữ thường, bỏ `\` ở cuối.
pub fn khoa_goc_o(s: &str) -> String {
    let s = if let Some(r) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{}", r)
    } else {
        s.strip_prefix(r"\\?\").unwrap_or(s).to_string()
    };
    s.trim_end_matches('\\').to_lowercase()
}

/// Điểm gắn ổ (volume mount point) chứa đường dẫn, theo GetVolumePathNameW.
/// Đường dẫn chưa có trên đĩa (đích của bước chuyển) thì lùi dần lên thư mục cha.
pub fn goc_o(p: &Path) -> io::Result<String> {
    let dai = dang_dai(p)?;
    let mut thu: Option<&Path> = Some(dai.as_path());
    let mut loi = None;
    while let Some(q) = thu {
        let vao = chuoi_rong(q);
        let mut ra = vec![0u16; vao.len() + 64];
        // SAFETY: chuỗi vào kết thúc bằng 0; vùng ra đủ dài (gốc ổ không dài hơn đường dẫn) và sống tới hết lời gọi.
        let ok = unsafe { GetVolumePathNameW(vao.as_ptr(), ra.as_mut_ptr(), ra.len() as u32) };
        if ok != 0 {
            let n = ra.iter().position(|&c| c == 0).unwrap_or(ra.len());
            return Ok(String::from_utf16_lossy(&ra[..n]));
        }
        loi = Some(io::Error::last_os_error());
        thu = q.parent();
    }
    Err(loi.unwrap_or_else(|| io::Error::other(loi::ngon_ngu::tr("couldn't determine the drive", "không xác định được ổ đĩa"))))
}

/// Hai đường dẫn có cùng một ổ (cùng điểm gắn) không.
pub fn cung_o(a: &Path, b: &Path) -> io::Result<bool> {
    Ok(khoa_goc_o(&goc_o(a)?) == khoa_goc_o(&goc_o(b)?))
}

/// MoveFileExW cờ 0: không ghi đè, không chép qua ổ khác.
fn doi_ten_cung_o(tu: &Path, den: &Path) -> io::Result<()> {
    let (a, b) = (chuoi_rong(&dang_dai(tu)?), chuoi_rong(&dang_dai(den)?));
    // SAFETY: hai chuỗi kết thúc bằng 0 và sống tới hết lời gọi.
    let ok = unsafe { MoveFileExW(a.as_ptr(), b.as_ptr(), 0) };
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Đổi tên hoặc chuyển. KHÔNG ghi đè: đích đã có thì báo lỗi.
/// (`std::fs::rename` trên Windows ghi đè đích nên không dùng.)
/// - Cùng ổ (so bằng GetVolumePathNameW): MoveFileExW như cũ.
/// - Khác ổ: tệp thì "chép rồi xoá có kiểm" ([`chep_roi_xoa`]); thư mục thì báo chưa hỗ trợ.
///
/// Hoàn tác dùng chính hàm này nên cũng chạy được khi khác ổ.
pub fn doi_ten_khong_de(tu: &Path, den: &Path) -> io::Result<()> {
    doi_ten_khong_de_td(tu, den, &TienDo::default())
}

/// Như [`doi_ten_khong_de`], báo tiến độ (khi phải chép sang ổ khác) và huỷ được qua `td`.
pub fn doi_ten_khong_de_td(tu: &Path, den: &Path, td: &TienDo) -> io::Result<()> {
    // Không xác định được ổ thì cứ thử MoveFileExW: khác ổ thật thì nó báo ERROR_NOT_SAME_DEVICE.
    if cung_o(tu, den).unwrap_or(true) {
        match doi_ten_cung_o(tu, den) {
            Err(e) if e.raw_os_error() == Some(ERROR_NOT_SAME_DEVICE) => {}
            r => return r,
        }
    }
    chep_roi_xoa_td(tu, den, &|_| {}, td)
}

/// Mã lỗi Win32: thao tác bị huỷ (CopyFileExW khi hàm tiến độ trả PROGRESS_CANCEL).
const ERROR_REQUEST_ABORTED: i32 = 1235;
const PROGRESS_CONTINUE: u32 = 0;
const PROGRESS_CANCEL: u32 = 1;

struct NguCanhChep<'a> {
    td: &'a TienDo,
    tu: &'a Path,
    /// Bytes of this file already added to `td.xong`. / Số byte của tệp này đã cộng vào `td.xong`.
    da_cong: std::sync::atomic::AtomicU64,
}

unsafe extern "system" fn bao_tien_do(
    _tong: i64,
    da_chep: i64,
    _luong: i64,
    _luong_da_chep: i64,
    _so_luong: u32,
    _ly_do: u32,
    _nguon: windows_sys::Win32::Foundation::HANDLE,
    _dich: windows_sys::Win32::Foundation::HANDLE,
    du_lieu: *const core::ffi::c_void,
) -> u32 {
    // SAFETY: `du_lieu` là con trỏ tới NguCanhChep sống suốt lời gọi CopyFileExW.
    let nc = unsafe { &*(du_lieu as *const NguCanhChep) };
    // Adds only the difference, so several files can copy at once. / Chỉ cộng phần chênh, để nhiều tệp chép cùng lúc.
    let nay = da_chep.max(0) as u64;
    let truoc = nc.da_cong.swap(nay, Ordering::Relaxed);
    if nay >= truoc {
        nc.td.xong.fetch_add(nay - truoc, Ordering::Relaxed);
    } else {
        nc.td.xong.fetch_sub(truoc - nay, Ordering::Relaxed);
    }
    if let Some(n) = &nc.td.nghe {
        n.tien(nc.tu, nay);
    }
    // Tạm dừng: đứng chờ ngay trong hàm tiến độ (CopyFileExW đợi theo), tới khi tiếp tục hay huỷ.
    if nc.td.cho_neu_tam_dung() {
        PROGRESS_CANCEL
    } else {
        PROGRESS_CONTINUE
    }
}

fn loi_huy() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, loi::ngon_ngu::tr("canceled as requested", "đã huỷ theo yêu cầu"))
}

/// Chép một tệp, KHÔNG ghi đè (đích đã có thì báo lỗi), báo tiến độ vào `td` và huỷ được.
/// Huỷ giữa chừng thì Windows tự xoá bản chép dở.
///
/// Tệp từ [`CO_CHEP_TAM`] trở lên chép vào một tên tạm rồi mới đổi sang tên thật: CopyFileExW đặt
/// sẵn đủ cỡ cho tệp đích ngay từ đầu, nên nếu máy tắt hay tiến trình bị dừng giữa chừng thì tên
/// thật không bao giờ là một bản dở trông như đã đủ.
pub fn chep_tep(tu: &Path, den: &Path, td: &TienDo) -> io::Result<()> {
    if td.huy.load(Ordering::Relaxed) {
        return Err(loi_huy());
    }
    let co = fs::metadata(tu).map(|m| m.len()).unwrap_or(0);
    if let Some(n) = &td.nghe {
        n.bat_dau(tu, co);
    }
    let r = match ten_tam(den).filter(|_| co >= CO_CHEP_TAM) {
        None => chep_thang(tu, den, td),
        Some(_) if fs::symlink_metadata(den).is_ok() => Err(loi_da_co(den)),
        Some(tam) => chep_thang(tu, &tam, td).and_then(|_| {
            doi_ten_cung_o(&tam, den).map_err(|e| {
                let _ = xoa_tep(&tam);
                td.xong.fetch_sub(co.min(td.xong.load(Ordering::Relaxed)), Ordering::Relaxed);
                match e.raw_os_error() {
                    Some(ERROR_FILE_EXISTS | ERROR_ALREADY_EXISTS) => loi_da_co(den),
                    _ => loi_chep(den, &e),
                }
            })
        }),
    };
    if r.is_ok() {
        td.them_muc(1);
    }
    if let Some(n) = &td.nghe {
        n.xong(tu, r.as_ref().err().map(|e| e.to_string()).as_deref());
    }
    r
}

/// Cỡ tệp bắt đầu chép qua tên tạm (tệp nhỏ xong trong chớp mắt, đổi tên thêm chỉ tốn công).
const CO_CHEP_TAM: u64 = 16 << 20;
/// Đuôi của bản đang chép dở.
pub const DUOI_DANG_CHEP: &str = "dang-chep";

/// Tên tạm cạnh `den`, không trùng giữa các tiến trình và các lần chép; `None` khi tên sẽ dài quá
/// giới hạn 255 ký tự (khi đó chép thẳng).
fn ten_tam(den: &Path) -> Option<PathBuf> {
    static SO: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let mut ten = den.file_name()?.to_os_string();
    ten.push(format!(".{:x}-{:x}.{}", std::process::id(), SO.fetch_add(1, Ordering::Relaxed), DUOI_DANG_CHEP));
    (ten.encode_wide().count() <= 255).then(|| den.with_file_name(ten))
}

fn loi_da_co(den: &Path) -> io::Error {
    io::Error::new(io::ErrorKind::AlreadyExists, loi::trf!("\"{}\" already exists; not overwritten", "đã có \"{}\"; không ghi đè", den.display()))
}

fn loi_chep(den: &Path, e: &io::Error) -> io::Error {
    io::Error::new(e.kind(), loi::trf!("couldn't copy to \"{}\": {}", "không chép được sang \"{}\": {}", den.display(), e))
}

/// Chép một tệp trong cây thư mục: hỏng thì hỏi người theo dõi (thử lại, bỏ qua, dừng).
fn chep_tep_hoi(tu: &Path, den: &Path, td: &TienDo) -> io::Result<()> {
    loop {
        let Err(e) = chep_tep(tu, den, td) else { return Ok(()) };
        match td.hoi(tu, &e.to_string()) {
            Some(TraLoi::ThuLai) => {}
            Some(TraLoi::BoQua) => {
                // Tệp bỏ qua không còn phải chép: trừ khỏi tổng để thanh tiến độ vẫn tới cuối.
                let co = fs::metadata(tu).map(|m| m.len()).unwrap_or(0);
                td.tong.fetch_sub(co.min(td.tong.load(Ordering::Relaxed)), Ordering::Relaxed);
                td.them_muc(1);
                return Ok(());
            }
            Some(TraLoi::Dung) | None => return Err(e),
        }
    }
}

fn chep_thang(tu: &Path, den: &Path, td: &TienDo) -> io::Result<()> {
    let (a, b) = (chuoi_rong(&dang_dai(tu)?), chuoi_rong(&dang_dai(den)?));
    let nc = NguCanhChep { td, tu, da_cong: std::sync::atomic::AtomicU64::new(0) };
    // SAFETY: hai chuỗi kết thúc bằng 0, `nc` sống tới hết lời gọi; hàm tiến độ chỉ đọc `nc`.
    let ok = unsafe {
        CopyFileExW(
            a.as_ptr(),
            b.as_ptr(),
            Some(bao_tien_do),
            &nc as *const NguCanhChep as *const core::ffi::c_void,
            std::ptr::null_mut(),
            COPY_FILE_FAIL_IF_EXISTS,
        )
    };
    if ok == 0 {
        let e = io::Error::last_os_error();
        td.xong.fetch_sub(nc.da_cong.load(Ordering::Relaxed), Ordering::Relaxed);
        return Err(match e.raw_os_error() {
            Some(ERROR_REQUEST_ABORTED) => loi_huy(),
            Some(ERROR_FILE_EXISTS | ERROR_ALREADY_EXISTS) => loi_da_co(den),
            _ => loi_chep(den, &e),
        });
    }
    let co = fs::metadata(tu).map(|m| m.len()).unwrap_or(0);
    let da = nc.da_cong.swap(co, Ordering::Relaxed);
    if co >= da {
        td.xong.fetch_add(co - da, Ordering::Relaxed);
    } else {
        td.xong.fetch_sub(da - co, Ordering::Relaxed);
    }
    Ok(())
}

/// (Tổng số byte, số tệp) của tệp hoặc cả cây thư mục (không đi theo liên kết thư mục).
pub fn dem_cay(p: &Path) -> (u64, u64) {
    let Ok(md) = fs::symlink_metadata(p) else { return (0, 0) };
    if !md.is_dir() {
        return (md.len(), 1);
    }
    fs::read_dir(p)
        .map(|ds| {
            ds.flatten()
                .map(|m| if m.file_type().is_ok_and(|t| t.is_symlink() && m.path().is_dir()) { (0, 0) } else { dem_cay(&m.path()) })
                .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
        })
        .unwrap_or((0, 0))
}

/// Như [`dem_cay`], ghi từng tệp vào `ds` (nếu có) theo đúng thứ tự sẽ làm; dừng sớm khi huỷ.
pub fn dem_cay_ds(p: &Path, ds: &mut Option<Vec<(PathBuf, u64)>>, td: &TienDo) -> (u64, u64) {
    if ds.is_none() {
        return dem_cay(p);
    }
    if td.da_huy() {
        return (0, 0);
    }
    let Ok(md) = fs::symlink_metadata(p) else { return (0, 0) };
    if !md.is_dir() {
        if let Some(ds) = ds {
            ds.push((p.to_path_buf(), md.len()));
        }
        return (md.len(), 1);
    }
    let Ok(muc) = fs::read_dir(p) else { return (0, 0) };
    let mut ra = (0, 0);
    for m in muc.flatten() {
        if m.file_type().is_ok_and(|t| t.is_symlink() && m.path().is_dir()) {
            continue;
        }
        let d = dem_cay_ds(&m.path(), ds, td);
        ra = (ra.0 + d.0, ra.1 + d.1);
    }
    ra
}

/// Cây thư mục có liên kết thư mục (junction, symlink) bên trong không.
fn co_lien_ket_thu_muc(p: &Path) -> bool {
    fs::read_dir(p).map(|ds| {
        ds.flatten().any(|m| match m.file_type() {
            Ok(t) if t.is_symlink() => m.path().is_dir(),
            Ok(t) if t.is_dir() => co_lien_ket_thu_muc(&m.path()),
            _ => false,
        })
    })
    .unwrap_or(false)
}

/// Danh sách (đường dẫn tương đối viết thường, kích thước, là thư mục) của cả cây, đã sắp.
fn liet_ke_cay(goc: &Path) -> io::Result<Vec<(String, u64, bool)>> {
    let mut ra = Vec::new();
    let mut cho = vec![goc.to_path_buf()];
    while let Some(tm) = cho.pop() {
        for m in fs::read_dir(&tm)? {
            let m = m?;
            let md = m.metadata()?;
            let p = m.path();
            let tuong_doi = p.strip_prefix(goc).map(|r| r.to_string_lossy().to_lowercase()).unwrap_or_default();
            if md.is_dir() {
                ra.push((tuong_doi, 0, true));
                cho.push(p);
            } else {
                ra.push((tuong_doi, md.len(), false));
            }
        }
    }
    ra.sort();
    Ok(ra)
}

/// Chuyển cả thư mục sang ổ khác: chép cả cây (không ghi đè), so danh sách tệp và kích thước
/// hai bên, đúng hết mới xoá cây nguồn. Sai ở bước so thì xoá bản chép, nguồn giữ nguyên.
fn chuyen_thu_muc_khac_o(tu: &Path, den: &Path, td: &TienDo) -> io::Result<()> {
    if co_lien_ket_thu_muc(tu) {
        return Err(io::Error::other(loi::trf!(
            "folder \"{}\" contains folder links: moving it to another drive isn't supported yet; nothing was done",
            "thư mục \"{}\" có liên kết thư mục bên trong: chưa hỗ trợ chuyển sang ổ khác; chưa làm gì",
            tu.display()
        )));
    }
    let bo_qua = td.so_bo_qua();
    chep_cay(tu, den, td)?;
    if td.so_bo_qua() > bo_qua {
        // Bản chép thiếu các tệp bị bỏ qua: không xoá gì ở nguồn.
        return Ok(());
    }
    td.pha(Pha::SoLai);
    let khop = match (liet_ke_cay(tu), liet_ke_cay(den)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if !khop {
        let _ = fs::remove_dir_all(den);
        return Err(io::Error::other(loi::ngon_ngu::tr("the folder copy differs from the source; the copy was deleted and the source is untouched", "bản chép của thư mục khác nguồn; đã xoá bản chép, nguồn giữ nguyên")));
    }
    td.pha(Pha::Don);
    xoa_vinh_vien(tu).map_err(|e| {
        io::Error::other(loi::trf!(
            "copied the folder to \"{}\" but couldn't fully delete the source folder ({}); both copies remain, please check them yourself",
            "đã chép thư mục sang \"{}\" nhưng chưa xoá hết thư mục nguồn ({}); cả hai bản đều còn, hãy tự kiểm tra",
            den.display(),
            e
        ))
    })
}

/// Creates the folders of the copy and lists the files to copy (source, destination).
/// Tạo các thư mục của bản chép và liệt kê các tệp phải chép (nguồn, đích).
fn lap_cay(tu: &Path, den: &Path, tep: &mut Vec<(PathBuf, PathBuf)>, td: &TienDo) -> io::Result<()> {
    // Đọc được nguồn rồi mới tạo thư mục đích: hỏng thì chưa để lại gì, thử lại được.
    let muc = fs::read_dir(tu)?.collect::<io::Result<Vec<_>>>()?;
    fs::create_dir(den)?;
    for m in muc {
        if td.da_huy() {
            return Err(loi_huy());
        }
        let loai = m.file_type()?;
        let (nguon, dich) = (m.path(), den.join(m.file_name()));
        if loai.is_dir() {
            while let Err(e) = lap_cay(&nguon, &dich, tep, td) {
                // Thư mục con đã tạo ở đích mà vẫn hỏng thì là lỗi của chính thư mục con sâu hơn, đã
                // hỏi ở dưới đó rồi. / Already asked at the deeper level.
                match if dich.exists() { None } else { td.hoi(&nguon, &e.to_string()) } {
                    Some(TraLoi::ThuLai) => {}
                    Some(TraLoi::BoQua) => break,
                    Some(TraLoi::Dung) | None => return Err(e),
                }
            }
        } else if loai.is_symlink() && nguon.is_dir() {
            // Liên kết thư mục (junction, symlink): không đi theo, không chép.
            continue;
        } else {
            tep.push((nguon, dich));
        }
    }
    Ok(())
}

/// Whether the drive holding `p` has no seek penalty (SSD, NVMe): then copying many files at once
/// helps. Unknown, network or spinning drives: `false`.
/// Ổ chứa `p` không mất thời gian dịch đầu đọc (SSD, NVMe) thì chép nhiều tệp cùng lúc có lợi. Không
/// rõ, ổ mạng hay ổ quay: `false`.
fn o_nhanh(p: &Path) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
    use windows_sys::Win32::System::IO::DeviceIoControl;
    let Ok(goc) = goc_o(p) else { return false };
    let goc = khoa_goc_o(&goc).to_uppercase();
    // Only a local drive letter ("C:"). / Chỉ ổ có chữ cái ("C:").
    if goc.len() != 2 || !goc.ends_with(':') {
        return false;
    }
    let ten = chuoi_rong(Path::new(&format!(r"\\.\{goc}")));
    // SAFETY: the name ends with 0; the handle is closed below; the query buffers are locals
    // that outlive the call.
    // SAFETY: tên kết thúc bằng 0; handle được đóng ngay dưới; vùng hỏi/đáp là biến cục bộ sống hết lời gọi.
    unsafe {
        let h = CreateFileW(ten.as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut());
        if h == INVALID_HANDLE_VALUE {
            return false;
        }
        // STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceSeekPenaltyProperty (7), QueryType: Standard (0), .. }
        let hoi: [u32; 3] = [7, 0, 0];
        let mut dap = [0u32; 3]; // DEVICE_SEEK_PENALTY_DESCRIPTOR { Version, Size, IncursSeekPenalty }
        let mut n = 0u32;
        let ok = DeviceIoControl(h, 0x002D_1400, hoi.as_ptr().cast(), 12, dap.as_mut_ptr().cast(), 12, &mut n, std::ptr::null_mut());
        CloseHandle(h);
        ok != 0 && n >= 9 && dap[2] & 0xFF == 0
    }
}

/// How many files to copy at once for this list: more than one only when both drives are fast and
/// there are enough files.
/// Số tệp chép cùng lúc cho danh sách này: hơn một chỉ khi cả hai ổ đều nhanh và đủ nhiều tệp.
fn so_luong_chep(tu: &Path, den: &Path, so_tep: usize) -> usize {
    if so_tep < 16 {
        return 1;
    }
    let may = std::thread::available_parallelism().map_or(2, |n| n.get());
    if may < 2 || !o_nhanh(tu) || !o_nhanh(den) {
        return 1;
    }
    may.min(8)
}

/// Runs `viec` on every item with `n` threads; stops at the first error (the others finish their file).
/// Chạy `viec` cho từng mục bằng `n` luồng; dừng ở lỗi đầu tiên (các luồng khác làm nốt tệp đang chép).
fn chay_song_song<T: Sync>(cac: &[T], n: usize, viec: &(dyn Fn(&T) -> io::Result<()> + Sync)) -> io::Result<()> {
    use std::sync::atomic::AtomicUsize;
    use std::sync::Mutex;
    if n <= 1 {
        return cac.iter().try_for_each(viec);
    }
    let tiep = AtomicUsize::new(0);
    let loi: Mutex<Option<io::Error>> = Mutex::new(None);
    std::thread::scope(|s| {
        for _ in 0..n {
            s.spawn(|| loop {
                if loi.lock().is_ok_and(|l| l.is_some()) {
                    return;
                }
                let i = tiep.fetch_add(1, Ordering::Relaxed);
                let Some(m) = cac.get(i) else { return };
                if let Err(e) = viec(m) {
                    if let Ok(mut l) = loi.lock() {
                        l.get_or_insert(e);
                    }
                    return;
                }
            });
        }
    });
    loi.into_inner().ok().flatten().map_or(Ok(()), Err)
}

fn chep_cay_trong(tu: &Path, den: &Path, td: &TienDo) -> io::Result<()> {
    let mut tep = Vec::new();
    lap_cay(tu, den, &mut tep, td)?;
    let n = so_luong_chep(tu, den, tep.len());
    chay_song_song(&tep, n, &|(a, b)| chep_tep_hoi(a, b, td))
}

/// Chép tệp hoặc cả thư mục (đệ quy), không ghi đè. Hỏng hay bị huỷ giữa chừng thì xoá phần đã
/// chép dở (toàn bộ là của chính mình vì lúc bắt đầu đích chưa có), nguồn giữ nguyên.
pub fn chep_cay(tu: &Path, den: &Path, td: &TienDo) -> io::Result<()> {
    let md = fs::symlink_metadata(tu)?;
    if !md.is_dir() {
        return chep_tep(tu, den, td);
    }
    if fs::symlink_metadata(den).is_ok() {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, loi::trf!("\"{}\" already exists; not overwritten", "đã có \"{}\"; không ghi đè", den.display())));
    }
    let r = chep_cay_trong(tu, den, td);
    if r.is_err() {
        td.pha(Pha::Don);
        let _ = fs::remove_dir_all(den);
    }
    r
}

/// Xoá vĩnh viễn tệp hoặc cả thư mục (bỏ cờ chỉ đọc nếu cần).
pub fn xoa_vinh_vien(p: &Path) -> io::Result<()> {
    xoa_vinh_vien_td(p, None)
}

/// Như [`xoa_vinh_vien`]; có `td` thì báo từng tệp, tạm dừng và huỷ được (phần đã xoá thì đã xoá).
pub fn xoa_vinh_vien_td(p: &Path, td: Option<&TienDo>) -> io::Result<()> {
    let md = fs::symlink_metadata(p)?;
    if md.is_dir() && !md.file_type().is_symlink() {
        xoa_cay(p, td)
    } else if md.is_dir() {
        fs::remove_dir(p)
    } else {
        xoa_tep_bao(p, td)
    }
}

/// Xoá một tệp, báo cho người theo dõi (nếu có).
fn xoa_tep_bao(p: &Path, td: Option<&TienDo>) -> io::Result<()> {
    let nghe = td.and_then(|t| t.nghe.as_ref());
    if let Some(n) = nghe {
        n.bat_dau(p, 0);
    }
    let r = xoa_tep(p);
    if let Some(n) = nghe {
        n.xong(p, r.as_ref().err().map(|e| e.to_string()).as_deref());
    }
    r
}

/// Xoá một tệp trong cây: chờ khi tạm dừng, dừng khi huỷ, hỏng thì hỏi người theo dõi.
fn xoa_tep_hoi(p: &Path, td: Option<&TienDo>) -> io::Result<()> {
    let Some(td) = td else { return xoa_tep(p) };
    loop {
        if td.cho_neu_tam_dung() {
            return Err(loi_huy());
        }
        if let Err(e) = xoa_tep_bao(p, Some(td)) {
            match td.hoi(p, &e.to_string()) {
                Some(TraLoi::ThuLai) => continue,
                Some(TraLoi::BoQua) => {}
                Some(TraLoi::Dung) | None => return Err(e),
            }
        }
        td.them_muc(1);
        return Ok(());
    }
}

/// Xoá thư mục đã rỗng, bỏ cờ chỉ đọc nếu cần.
fn xoa_thu_muc_rong(d: &Path) -> io::Result<()> {
    match fs::remove_dir(d) {
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
            let mut quyen = fs::symlink_metadata(d)?.permissions();
            if !quyen.readonly() {
                return Err(e);
            }
            #[allow(clippy::permissions_set_readonly_false)] // Windows: chỉ là bỏ cờ chỉ đọc
            quyen.set_readonly(false);
            fs::set_permissions(d, quyen)?;
            fs::remove_dir(d)
        }
        r => r,
    }
}

/// Deletes a whole folder; on a fast drive with many files, the files go several at a time.
/// Xoá cả thư mục; trên ổ nhanh có nhiều tệp thì xoá nhiều tệp cùng lúc.
fn xoa_cay(p: &Path, td: Option<&TienDo>) -> io::Result<()> {
    let bo_qua = td.map_or(0, |t| t.so_bo_qua());
    let mut tep = Vec::new();
    let mut thu_muc = vec![p.to_path_buf()];
    let mut i = 0;
    // Folder links are removed as they are, never followed. / Liên kết thư mục xoá nguyên, không đi theo.
    while let Some(d) = thu_muc.get(i).cloned() {
        i += 1;
        for m in fs::read_dir(&d)? {
            let m = m?;
            let loai = m.file_type()?;
            if loai.is_dir() && !loai.is_symlink() {
                thu_muc.push(m.path());
            } else if loai.is_symlink() && m.path().is_dir() {
                fs::remove_dir(m.path())?;
            } else {
                tep.push(m.path());
            }
        }
    }
    let n = if tep.len() < 16 || !o_nhanh(p) { 1 } else { std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8) };
    chay_song_song(&tep, n, &|f| xoa_tep_hoi(f, td))?;
    let co_bo_qua = td.is_some_and(|t| t.so_bo_qua() > bo_qua);
    // Deepest folders first. / Thư mục sâu nhất trước.
    for d in thu_muc.iter().rev() {
        match xoa_thu_muc_rong(d) {
            // It still holds a skipped file: stays. / Còn giữ tệp bị bỏ qua: để lại.
            Err(e) if co_bo_qua && e.kind() == io::ErrorKind::DirectoryNotEmpty => {}
            r => r?,
        }
    }
    Ok(())
}

/// Bỏ thuộc tính chỉ đọc (nếu có) rồi xoá tệp.
fn xoa_tep(p: &Path) -> io::Result<()> {
    match fs::remove_file(p) {
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
            let mut quyen = fs::symlink_metadata(p)?.permissions();
            if !quyen.readonly() {
                return Err(e);
            }
            #[allow(clippy::permissions_set_readonly_false)] // Windows: chỉ là bỏ cờ chỉ đọc
            quyen.set_readonly(false);
            fs::set_permissions(p, quyen)?;
            fs::remove_file(p)
        }
        r => r,
    }
}

/// Đọc đầy khối (hoặc tới hết tệp). Trả số byte đọc được.
fn doc_day(f: &mut fs::File, buf: &mut [u8]) -> io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match f.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}

/// Hai tệp giống hệt: cùng kích thước và cùng nội dung (so từng khối).
#[cfg(test)]
pub fn giong_het(a: &Path, b: &Path) -> io::Result<bool> {
    giong_het_td(a, b, &TienDo::default())
}

/// Như [`giong_het`], báo số byte đã so vào `td`, tạm dừng và huỷ được.
fn giong_het_td(a: &Path, b: &Path, td: &TienDo) -> io::Result<bool> {
    let dau = td.kiem_xong.load(Ordering::Relaxed);
    let r = giong_het_trong(a, b, td);
    if !matches!(r, Ok(true)) {
        td.kiem_xong.store(dau, Ordering::Relaxed);
    }
    r
}

fn giong_het_trong(a: &Path, b: &Path, td: &TienDo) -> io::Result<bool> {
    let mut da_so = 0u64;
    if fs::metadata(a)?.len() != fs::metadata(b)?.len() {
        return Ok(false);
    }
    let (mut fa, mut fb) = (fs::File::open(a)?, fs::File::open(b)?);
    let (mut ka, mut kb) = (vec![0u8; KHOI_SO], vec![0u8; KHOI_SO]);
    loop {
        let na = doc_day(&mut fa, &mut ka)?;
        let nb = doc_day(&mut fb, &mut kb)?;
        if na != nb || ka[..na] != kb[..nb] {
            return Ok(false);
        }
        if na == 0 {
            return Ok(true);
        }
        td.kiem_xong.fetch_add(na as u64, Ordering::Relaxed);
        da_so += na as u64;
        if let Some(n) = &td.nghe {
            n.tien(a, da_so);
        }
        if td.cho_neu_tam_dung() {
            return Err(loi_huy());
        }
    }
}

/// Chuyển một tệp sang chỗ khác bằng cách chép rồi xoá có kiểm (dùng khi khác ổ đĩa).
#[cfg(test)]
pub fn chep_roi_xoa(tu: &Path, den: &Path) -> io::Result<()> {
    chep_roi_xoa_voi(tu, den, &|_| {})
}

/// Như [`chep_roi_xoa`]; `sau_khi_chep` được gọi với bản chép ngay trước khi so (để kiểm thử
/// nhánh bản chép lệch nguồn).
///
/// 1. CopyFileExW với COPY_FILE_FAIL_IF_EXISTS: đích đã có thì báo lỗi, không ghi đè.
/// 2. So kích thước và nội dung từng khối giữa nguồn và bản chép.
/// 3. Đúng hết mới xoá nguồn. Sai ở bước nào thì xoá bản chép (của chính mình), nguồn giữ nguyên.
#[cfg(test)]
pub fn chep_roi_xoa_voi(tu: &Path, den: &Path, sau_khi_chep: &dyn Fn(&Path)) -> io::Result<()> {
    chep_roi_xoa_td(tu, den, sau_khi_chep, &TienDo::default())
}

fn chep_roi_xoa_td(tu: &Path, den: &Path, sau_khi_chep: &dyn Fn(&Path), td: &TienDo) -> io::Result<()> {
    let md = fs::symlink_metadata(tu)?;
    if md.is_dir() && !md.file_type().is_symlink() {
        return chuyen_thu_muc_khac_o(tu, den, td);
    }
    if md.file_type().is_symlink() {
        return Err(io::Error::other(format!(
            "chưa hỗ trợ chuyển liên kết (symlink) sang ổ khác (\"{}\"); chưa làm gì",
            tu.display()
        )));
    }
    if let Err(e) = chep_tep(tu, den, td) {
        // Chép hỏng giữa chừng: CopyFileExW thường tự dọn bản dở. Còn sót thì đó là bản của chính
        // mình (cờ FAIL_IF_EXISTS bảo đảm lúc bắt đầu đích chưa có), xoá đi.
        if e.kind() != io::ErrorKind::AlreadyExists && fs::symlink_metadata(den).is_ok_and(|m| m.is_file()) {
            let _ = xoa_tep(den);
        }
        return Err(e);
    }
    sau_khi_chep(den);
    td.pha(Pha::SoLai);
    let loi_kiem = match giong_het_td(tu, den, td) {
        Ok(true) => None,
        Ok(false) => Some("bản chép khác nguồn (kích thước hoặc nội dung)".to_string()),
        Err(e) => Some(format!("không so được bản chép với nguồn: {}", e)),
    };
    if let Some(l) = loi_kiem {
        let don = match xoa_tep(den) {
            Ok(()) => "đã xoá bản chép".to_string(),
            Err(e) => format!("KHÔNG xoá được bản chép \"{}\" ({})", den.display(), e),
        };
        return Err(io::Error::other(format!("{}; {}, nguồn giữ nguyên", l, don)));
    }
    if let Err(e) = xoa_tep(tu) {
        let don = match xoa_tep(den) {
            Ok(()) => "đã xoá bản chép".to_string(),
            Err(e2) => format!("KHÔNG xoá được bản chép \"{}\" ({})", den.display(), e2),
        };
        return Err(io::Error::other(format!("đã chép nhưng không xoá được nguồn ({}); {}, nguồn giữ nguyên", e, don)));
    }
    Ok(())
}

#[cfg(test)]
mod kiem_thu {
    use super::*;
    use crate::thu_tam::ThuMucTam;

    #[test]
    fn dang_dai_tuyet_doi_va_unc() {
        assert_eq!(dang_dai(Path::new(r"C:\a\.\b\..\c.txt")).unwrap(), PathBuf::from(r"\\?\C:\a\c.txt"));
        assert_eq!(dang_dai(Path::new(r"C:/a/b.txt")).unwrap(), PathBuf::from(r"\\?\C:\a\b.txt"));
        assert_eq!(dang_dai(Path::new(r"\\may\chia\x.txt")).unwrap(), PathBuf::from(r"\\?\UNC\may\chia\x.txt"));
        assert_eq!(dang_dai(Path::new(r"\\?\C:\x")).unwrap(), PathBuf::from(r"\\?\C:\x"));
        // Đường dẫn tương đối thành tuyệt đối.
        let tuong_doi = dang_dai(Path::new("x.txt")).unwrap();
        assert!(tuong_doi.to_string_lossy().starts_with(r"\\?\") && tuong_doi.ends_with("x.txt"));
    }

    #[test]
    fn so_o_dia() {
        assert_eq!(khoa_goc_o(r"\\?\C:\"), "c:");
        assert_eq!(khoa_goc_o(r"C:\"), khoa_goc_o(r"\\?\c:\"));
        assert_ne!(khoa_goc_o(r"C:\"), khoa_goc_o(r"D:\"));
        assert_eq!(khoa_goc_o(r"\\?\UNC\may\chia\"), r"\\may\chia");
        // Hai đường dẫn cùng ổ C: (một cái chưa có trên đĩa) là cùng ổ.
        let tam = ThuMucTam::moi("so_o_dia");
        fs::write(tam.p("a.txt"), b"a").unwrap();
        assert!(cung_o(&tam.p("a.txt"), &tam.p("chua_co").join("b.txt")).unwrap());
        // Expected key comes from the temp folder's own drive (the workspace may not be on C:).
        // Khoá mong đợi lấy từ chính ổ của thư mục tạm (workspace có thể không nằm ở ổ C:).
        let tuyet_doi = std::path::absolute(tam.p("a.txt")).unwrap();
        let o_tam = tuyet_doi.components().next().map(|c| c.as_os_str().to_string_lossy().into_owned()).unwrap();
        assert_eq!(khoa_goc_o(&goc_o(&tam.p("a.txt")).unwrap()), khoa_goc_o(&format!("{o_tam}\\")));
    }

    #[test]
    fn chep_roi_xoa_dung() {
        let tam = ThuMucTam::moi("chep_xoa_dung");
        let noi_dung: Vec<u8> = (0..(KHOI_SO * 2 + 123)).map(|i| (i % 251) as u8).collect();
        fs::write(tam.p("nguon.bin"), &noi_dung).unwrap();
        chep_roi_xoa(&tam.p("nguon.bin"), &tam.p("dich.bin")).unwrap();
        assert!(!tam.p("nguon.bin").exists());
        assert_eq!(fs::read(tam.p("dich.bin")).unwrap(), noi_dung);
    }

    #[test]
    fn chep_roi_xoa_khong_ghi_de() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        let tam = ThuMucTam::moi("chep_xoa_khong_de");
        fs::write(tam.p("nguon.txt"), b"nguon").unwrap();
        fs::write(tam.p("dich.txt"), b"dich cu").unwrap();
        let e = chep_roi_xoa(&tam.p("nguon.txt"), &tam.p("dich.txt")).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::AlreadyExists, "{e}");
        assert!(e.to_string().contains("không ghi đè"));
        assert_eq!(fs::read(tam.p("nguon.txt")).unwrap(), b"nguon");
        assert_eq!(fs::read(tam.p("dich.txt")).unwrap(), b"dich cu");
    }

    #[test]
    fn chep_roi_xoa_noi_dung_lech() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        let tam = ThuMucTam::moi("chep_xoa_lech");
        fs::write(tam.p("nguon.txt"), b"noi dung goc").unwrap();
        // Cùng kích thước, khác một byte: phải phát hiện qua so nội dung.
        let lam_hong = |p: &Path| fs::write(p, b"noi dung gOc").unwrap();
        let e = chep_roi_xoa_voi(&tam.p("nguon.txt"), &tam.p("dich.txt"), &lam_hong).unwrap_err();
        assert!(e.to_string().contains("bản chép khác nguồn"), "{e}");
        assert!(!tam.p("dich.txt").exists(), "bản chép lệch phải bị xoá");
        assert_eq!(fs::read(tam.p("nguon.txt")).unwrap(), b"noi dung goc");
        // Khác kích thước.
        let lam_ngan = |p: &Path| fs::write(p, b"ngan").unwrap();
        assert!(chep_roi_xoa_voi(&tam.p("nguon.txt"), &tam.p("dich.txt"), &lam_ngan).is_err());
        assert!(!tam.p("dich.txt").exists());
        assert_eq!(fs::read(tam.p("nguon.txt")).unwrap(), b"noi dung goc");
    }

    #[test]
    fn chep_roi_xoa_tep_chi_doc() {
        let tam = ThuMucTam::moi("chep_xoa_chi_doc");
        fs::write(tam.p("nguon.txt"), b"chi doc").unwrap();
        let mut q = fs::metadata(tam.p("nguon.txt")).unwrap().permissions();
        q.set_readonly(true);
        fs::set_permissions(tam.p("nguon.txt"), q).unwrap();
        chep_roi_xoa(&tam.p("nguon.txt"), &tam.p("dich.txt")).unwrap();
        assert!(!tam.p("nguon.txt").exists());
        assert_eq!(fs::read(tam.p("dich.txt")).unwrap(), b"chi doc");
        // Dọn: bỏ chỉ đọc để Drop xoá được thư mục giả.
        xoa_tep(&tam.p("dich.txt")).unwrap();
    }

    #[test]
    fn chuyen_thu_muc_bang_chep_roi_xoa() {
        // Đường chuyển thư mục sang ổ khác (chép cả cây, so, xoá nguồn) thử ngay trên một ổ.
        let tam = ThuMucTam::moi("chep_xoa_thu_muc");
        fs::create_dir_all(tam.p("tm\\con\\chau")).unwrap();
        fs::write(tam.p("tm\\a.txt"), b"aaa").unwrap();
        fs::write(tam.p("tm\\con\\chau\\b.bin"), vec![7u8; 5000]).unwrap();
        let td = TienDo::default();
        chep_roi_xoa_td(&tam.p("tm"), &tam.p("tm2"), &|_| {}, &td).unwrap();
        assert!(!tam.p("tm").exists());
        assert_eq!(fs::read(tam.p("tm2\\a.txt")).unwrap(), b"aaa");
        assert_eq!(fs::read(tam.p("tm2\\con\\chau\\b.bin")).unwrap().len(), 5000);
        assert_eq!(td.muc_xong.load(Ordering::Relaxed), 2);
        // Đích đã có: không ghi đè, nguồn giữ nguyên.
        fs::create_dir(tam.p("tm3")).unwrap();
        assert!(chep_roi_xoa_td(&tam.p("tm2"), &tam.p("tm3"), &|_| {}, &TienDo::default()).is_err());
        assert!(tam.p("tm2\\a.txt").exists());
    }

    /// Many small files: all arrive, the progress adds up exactly, deleting leaves nothing.
    /// Nhiều tệp nhỏ: tới đủ, tiến độ cộng đúng từng byte, xoá xong không còn gì.
    #[test]
    fn chep_va_xoa_nhieu_tep_nho() {
        let tam = ThuMucTam::moi("chep_nhieu");
        let mut tong = 0u64;
        for i in 0..300 {
            let d = tam.p(&format!("nguon\\{}\\{}", i % 7, i % 3));
            fs::create_dir_all(&d).unwrap();
            let nd: Vec<u8> = (0..(i * 37 % 5000 + 1)).map(|k| (k + i) as u8).collect();
            tong += nd.len() as u64;
            fs::write(d.join(format!("{i}.bin")), nd).unwrap();
        }
        fs::create_dir_all(tam.p("nguon\\rong\\con")).unwrap();
        let td = TienDo::default();
        chep_cay(&tam.p("nguon"), &tam.p("ban"), &td).unwrap();
        assert_eq!(liet_ke_cay(&tam.p("nguon")).unwrap(), liet_ke_cay(&tam.p("ban")).unwrap());
        assert!(tam.p("ban\\rong\\con").is_dir());
        assert_eq!(td.xong.load(Ordering::Relaxed), tong);
        assert_eq!(td.muc_xong.load(Ordering::Relaxed), 300);
        for i in [0usize, 123, 299] {
            let (a, b) = (tam.p(&format!("nguon\\{}\\{}\\{i}.bin", i % 7, i % 3)), tam.p(&format!("ban\\{}\\{}\\{i}.bin", i % 7, i % 3)));
            assert!(giong_het(&a, &b).unwrap());
        }
        // Đích đã có thì không ghi đè. / Existing destination is not overwritten.
        assert!(chep_cay(&tam.p("nguon"), &tam.p("ban"), &TienDo::default()).is_err());
        xoa_vinh_vien(&tam.p("ban")).unwrap();
        assert!(!tam.p("ban").exists());
        assert!(tam.p("nguon\\0\\0\\0.bin").exists());
    }

    /// The worker threads: every item once, the first error stops the rest.
    /// Các luồng làm việc: mỗi mục đúng một lần, lỗi đầu tiên dừng phần còn lại.
    #[test]
    fn song_song_moi_muc_mot_lan_va_dung_o_loi() {
        use std::sync::atomic::AtomicUsize;
        let dem = AtomicUsize::new(0);
        let cac: Vec<usize> = (0..500).collect();
        chay_song_song(&cac, 6, &|_| {
            dem.fetch_add(1, Ordering::Relaxed);
            Ok(())
        })
        .unwrap();
        assert_eq!(dem.load(Ordering::Relaxed), 500);
        let dem = AtomicUsize::new(0);
        let kq = chay_song_song(&cac, 4, &|&i| {
            dem.fetch_add(1, Ordering::Relaxed);
            if i == 10 { Err(io::Error::other("hỏng")) } else { Ok(()) }
        });
        assert!(kq.is_err());
        assert!(dem.load(Ordering::Relaxed) < 500);
    }

    /// Cancel during a many-file copy: no half copy is left.
    /// Huỷ giữa lúc chép nhiều tệp: không để lại bản dở.
    #[test]
    fn huy_khi_chep_nhieu_tep() {
        let tam = ThuMucTam::moi("chep_nhieu_huy");
        fs::create_dir_all(tam.p("nguon")).unwrap();
        for i in 0..200 {
            fs::write(tam.p(&format!("nguon\\{i}.bin")), vec![1u8; 4096]).unwrap();
        }
        let td = TienDo::default();
        td.huy.store(true, Ordering::Relaxed);
        assert!(chep_cay(&tam.p("nguon"), &tam.p("ban"), &td).is_err());
        assert!(!tam.p("ban").exists());
    }

    /// Hand check on this PC: which drives count as fast, and how long 6000 small files take.
    /// Kiểm bằng tay trên máy này: ổ nào được coi là nhanh, và 6000 tệp nhỏ mất bao lâu.
    #[test]
    #[ignore]
    fn do_toc_do_chep_that() {
        for o in ["C:", "D:", "E:", "F:"] {
            println!("{o} nhanh={}", o_nhanh(Path::new(&format!("{o}/"))));
        }
        let tam = ThuMucTam::moi("do_toc_do");
        for i in 0..6000 {
            let d = tam.p(&format!("nguon/{}", i / 200));
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join(format!("{i}.txt")), vec![7u8; 1024 * (1 + i % 15)]).unwrap();
        }
        let t = std::time::Instant::now();
        chep_cay(&tam.p("nguon"), &tam.p("ban"), &TienDo::default()).unwrap();
        println!("chep_cay {:?} ({} luong)", t.elapsed(), so_luong_chep(&tam.p("nguon"), &tam.p("ban"), 6000));
        let t = std::time::Instant::now();
        xoa_vinh_vien(&tam.p("ban")).unwrap();
        println!("xoa {:?}", t.elapsed());
    }

    /// Trả lời theo kịch bản cho sẵn, ghi lại mọi việc được báo.
    #[derive(Debug, Default)]
    struct NgheThu {
        tra_loi: std::sync::Mutex<Vec<TraLoi>>,
        hoi: std::sync::Mutex<Vec<String>>,
        xong: std::sync::Mutex<Vec<(String, bool)>>,
        ds: std::sync::Mutex<Vec<(PathBuf, u64)>>,
        /// Đóng tay nắm đang khoá tệp trước khi trả lời (để "Thử lại" thành công).
        khoa: std::sync::Mutex<Option<fs::File>>,
    }
    impl super::super::theo_doi::NguoiNghe for NgheThu {
        fn danh_sach(&self, tep: Vec<(PathBuf, u64)>) {
            *self.ds.lock().unwrap() = tep;
        }
        fn pha(&self, _: Pha) {}
        fn bat_dau(&self, _: &Path, _: u64) {}
        fn tien(&self, _: &Path, _: u64) {}
        fn xong(&self, tep: &Path, loi: Option<&str>) {
            self.xong.lock().unwrap().push((tep.file_name().unwrap().to_string_lossy().into(), loi.is_none()));
        }
        fn hoi_loi(&self, tep: &Path, _: &str) -> TraLoi {
            self.hoi.lock().unwrap().push(tep.file_name().unwrap().to_string_lossy().into());
            let t = self.tra_loi.lock().unwrap().pop().unwrap_or(TraLoi::Dung);
            if t == TraLoi::ThuLai {
                self.khoa.lock().unwrap().take();
            }
            t
        }
    }

    /// Mở tệp không cho ai khác đụng: chép hay xoá đều bị Windows từ chối.
    fn khoa_tep(p: &Path) -> fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        fs::OpenOptions::new().read(true).write(true).share_mode(0).open(p).unwrap()
    }

    fn cay_thu(tam: &ThuMucTam) {
        fs::create_dir_all(tam.p("nguon\\con")).unwrap();
        for t in ["a.txt", "khoa.txt", "con\\b.txt"] {
            fs::write(tam.p("nguon").join(t), t.as_bytes()).unwrap();
        }
    }

    fn td_nghe(tra_loi: Vec<TraLoi>) -> (std::sync::Arc<NgheThu>, TienDo) {
        let n = std::sync::Arc::new(NgheThu { tra_loi: std::sync::Mutex::new(tra_loi), ..Default::default() });
        (n.clone(), TienDo { nghe: Some(n), ..Default::default() })
    }

    #[test]
    fn tep_hong_bo_qua_thu_lai_dung() {
        use crate::ke_hoach::{Buoc, HanhDong, KeHoach, LoaiViec};
        let ke_hoach = |hd| {
            let mut kh = KeHoach::moi(LoaiViec::ThaoTacTep);
            kh.buoc.push(Buoc::moi(hd, "", false));
            kh
        };
        let tam = ThuMucTam::moi("nghe_hong");
        cay_thu(&tam);
        let chep = |den: &str| ke_hoach(HanhDong::Chep { tu: tam.p("nguon"), den: tam.p(den) });

        // Bỏ qua: phần còn lại vẫn chép đủ, tiến độ vẫn tới cuối, tệp bỏ qua được ghi lại.
        let khoa = khoa_tep(&tam.p("nguon\\khoa.txt"));
        let (n, td) = td_nghe(vec![TraLoi::BoQua]);
        let nk = crate::ap_dung_voi(&chep("d1"), &td);
        assert!(nk.loi.is_none() && !nk.da_huy, "{nk:?}");
        assert!(tam.p("d1\\a.txt").exists() && tam.p("d1\\con\\b.txt").exists() && !tam.p("d1\\khoa.txt").exists());
        assert_eq!(td.so_bo_qua(), 1);
        assert_eq!(td.xong.load(Ordering::Relaxed), td.tong.load(Ordering::Relaxed));
        assert_eq!(td.muc_xong.load(Ordering::Relaxed), 3);
        assert_eq!(n.ds.lock().unwrap().len(), 3);

        // Dừng: cả thư mục đang chép dở được dọn, nguồn nguyên.
        let (_n, td) = td_nghe(vec![TraLoi::Dung]);
        let nk = crate::ap_dung_voi(&chep("d2"), &td);
        assert!(nk.da_huy && nk.da_lam.is_empty() && !tam.p("d2").exists());

        // Chuyển cả thư mục sang ổ khác mà có tệp bị bỏ qua: nguồn giữ nguyên, không xoá gì.
        let (_n, td) = td_nghe(vec![TraLoi::BoQua]);
        chuyen_thu_muc_khac_o(&tam.p("nguon"), &tam.p("d3"), &td).unwrap();
        assert!(tam.p("nguon\\a.txt").exists() && tam.p("nguon\\con\\b.txt").exists() && tam.p("d3\\a.txt").exists());

        // Thử lại: tệp được nhả ra thì chép tiếp trọn vẹn.
        let (n, td) = td_nghe(vec![TraLoi::ThuLai]);
        *n.khoa.lock().unwrap() = Some(khoa);
        let nk = crate::ap_dung_voi(&chep("d4"), &td);
        assert!(nk.tron_ven() && tam.p("d4\\khoa.txt").exists());
        assert_eq!(*n.hoi.lock().unwrap(), ["khoa.txt"]);

        // Xoá vĩnh viễn có tệp bị bỏ qua: tệp đó và thư mục chứa nó còn lại, phần kia đã xoá.
        let _khoa = khoa_tep(&tam.p("nguon\\khoa.txt"));
        let (_n, td) = td_nghe(vec![TraLoi::BoQua]);
        let nk = crate::ap_dung_voi(&ke_hoach(HanhDong::XoaVinhVien { duong: tam.p("nguon") }), &td);
        assert!(nk.loi.is_none(), "{nk:?}");
        assert!(tam.p("nguon\\khoa.txt").exists() && !tam.p("nguon\\a.txt").exists() && !tam.p("nguon\\con").exists());
        assert_eq!(td.muc_xong.load(Ordering::Relaxed), 3);
    }

    /// Tệp lớn: trong lúc chép, tên thật chưa xuất hiện; xong thì chỉ còn tên thật.
    #[test]
    fn tep_lon_chep_qua_ten_tam() {
        use std::sync::Arc;
        let tam = ThuMucTam::moi("chep_ten_tam");
        fs::write(tam.p("lon.bin"), vec![5u8; CO_CHEP_TAM as usize + 7]).unwrap();
        let td = Arc::new(TienDo::default());
        td.tam_dung.store(true, Ordering::Relaxed);
        let (td2, tu, den) = (td.clone(), tam.p("lon.bin"), tam.p("ban.bin"));
        let luong = std::thread::spawn(move || chep_tep(&tu, &den, &td2));
        std::thread::sleep(std::time::Duration::from_millis(300));
        let dang_chep = || fs::read_dir(tam.p(".")).unwrap().flatten().filter(|m| m.path().extension().is_some_and(|d| d == DUOI_DANG_CHEP)).count();
        assert!(!tam.p("ban.bin").exists() && dang_chep() == 1);
        td.tam_dung.store(false, Ordering::Relaxed);
        luong.join().unwrap().unwrap();
        assert!(giong_het(&tam.p("lon.bin"), &tam.p("ban.bin")).unwrap() && dang_chep() == 0);
        // Đích đã có thì không đụng tới. / The existing file is left alone.
        fs::write(tam.p("co.bin"), b"cu").unwrap();
        assert_eq!(chep_tep(&tam.p("lon.bin"), &tam.p("co.bin"), &TienDo::default()).unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(tam.p("co.bin")).unwrap(), b"cu");
        // Huỷ giữa chừng: không còn bản dở nào. / Canceled: nothing left behind.
        td.tam_dung.store(true, Ordering::Relaxed);
        let (td3, tu, den) = (td.clone(), tam.p("lon.bin"), tam.p("ban2.bin"));
        let luong = std::thread::spawn(move || chep_tep(&tu, &den, &td3));
        std::thread::sleep(std::time::Duration::from_millis(200));
        td.huy.store(true, Ordering::Relaxed);
        assert!(luong.join().unwrap().is_err());
        assert!(!tam.p("ban2.bin").exists() && dang_chep() == 0);
    }

    #[test]
    fn tam_dung_roi_tiep_tuc_khi_chep() {
        use std::sync::Arc;
        let tam = ThuMucTam::moi("chep_tam_dung");
        fs::write(tam.p("lon.bin"), vec![1u8; 8 << 20]).unwrap();
        let td = Arc::new(TienDo::default());
        td.tam_dung.store(true, Ordering::Relaxed);
        let (td2, tu, den) = (td.clone(), tam.p("lon.bin"), tam.p("ban.bin"));
        let luong = std::thread::spawn(move || chep_tep(&tu, &den, &td2));
        std::thread::sleep(std::time::Duration::from_millis(300));
        // Đang tạm dừng: chưa xong.
        assert!(!luong.is_finished());
        td.tam_dung.store(false, Ordering::Relaxed);
        luong.join().unwrap().unwrap();
        assert_eq!(fs::metadata(tam.p("ban.bin")).unwrap().len(), 8 << 20);
        // Tạm dừng rồi huỷ: không để lại bản dở.
        td.tam_dung.store(true, Ordering::Relaxed);
        let (td3, tu, den) = (td.clone(), tam.p("lon.bin"), tam.p("ban2.bin"));
        let luong = std::thread::spawn(move || chep_tep(&tu, &den, &td3));
        std::thread::sleep(std::time::Duration::from_millis(200));
        td.huy.store(true, Ordering::Relaxed);
        assert!(luong.join().unwrap().is_err());
        assert!(!tam.p("ban2.bin").exists());
    }
}
