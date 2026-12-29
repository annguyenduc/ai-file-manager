//! Thùng rác qua giao diện có tài liệu của shell Windows, bằng quyền thường, không hộp thoại.
//!
//! - Đưa vào: `IFileOperation` với FOFX_RECYCLEONDELETE và các cờ tắt mọi hộp thoại (không có
//!   FOF_WANTNUKEWARNING). Một `IFileOperationProgressSink` tự cài chặn ngay trong `PreDeleteItem`
//!   nếu Windows định xoá hẳn (cờ TSF_DELETE_RECYCLE_IF_POSSIBLE vắng mặt): tệp không vào được
//!   Thùng rác thì KHÔNG bị xoá, chỉ báo lỗi.
//! - Tìm lại: duyệt thư mục shell Recycle Bin (FOLDERID_RecycleBinFolder, BHID_EnumItems), đọc
//!   `System.Recycle.DeletedFrom` (thư mục gốc), `System.Recycle.DateDeleted` (thời điểm xoá) và
//!   tên hiển thị của từng mục. Khoá tìm lại = đường dẫn gốc + thời điểm xoá.
//! - Khôi phục: động từ "undelete" của menu ngữ cảnh mục đó (BHID_SFUIObject → IContextMenu),
//!   gọi với CMIC_MASK_FLAG_NO_UI; rồi kiểm tệp đã về đúng chỗ (chờ tối đa 3 giây).
//!
//! Không đọc định dạng nội bộ `$I`/`$R` của `X:\$Recycle.Bin`. Mọi việc COM chạy trên một luồng
//! STA riêng ([`super::sta`]).
use std::cell::Cell;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows::core::{Interface, Ref, HRESULT, PCSTR, PCWSTR, PWSTR};
use windows::Win32::Foundation::{E_ABORT, PROPERTYKEY};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, IBindCtx, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::{
    FileOperation, IContextMenu, IEnumShellItems, IFileOperation, IFileOperationProgressSink, IFileOperationProgressSink_Impl,
    IShellItem, IShellItem2, SHCreateItemFromParsingName, SHGetKnownFolderItem, BHID_EnumItems, BHID_SFUIObject, CMF_NORMAL,
    CMINVOKECOMMANDINFO, FILEOPERATION_FLAGS, FOFX_RECYCLEONDELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOCONFIRMMKDIR,
    FOF_NOERRORUI, FOF_SILENT, FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY,
};
use windows::Win32::UI::WindowsAndMessaging::{CreatePopupMenu, DestroyMenu, SW_HIDE};

use super::sta::{bom_thong_diep, tren_luong_sta};
use super::win::khoa_goc_o;

/// Vị trí của một tệp trong Thùng rác, đủ để tìm lại cùng với đường dẫn gốc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BanTrongThung {
    /// Thời điểm xoá Windows ghi cho mục (`System.Recycle.DateDeleted`), dạng FILETIME: số
    /// khoảng 100 ns từ 1601-01-01 UTC. Đọc từ chính mục trong Thùng rác ngay sau khi xoá.
    pub luc_xoa: u64,
}

/// `System.Recycle.DeletedFrom` (chuỗi: thư mục chứa tệp trước khi xoá).
const PKEY_DELETED_FROM: PROPERTYKEY =
    PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0x9B174B33_40FF_11D2_A27E_00C04FC30871), pid: 2 };
/// `System.Recycle.DateDeleted` (FILETIME).
const PKEY_DATE_DELETED: PROPERTYKEY =
    PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0x9B174B33_40FF_11D2_A27E_00C04FC30871), pid: 3 };

/// Cờ TSF_DELETE_RECYCLE_IF_POSSIBLE trong `dwFlags` của PreDeleteItem: Windows sẽ đưa vào Thùng rác.
pub const TSF_DELETE_RECYCLE_IF_POSSIBLE: u32 = 0x80;
/// CMINVOKECOMMANDINFO.fMask: không hiện giao diện nào (CMIC_MASK_FLAG_NO_UI).
const CMIC_MASK_FLAG_NO_UI: u32 = 0x0000_0400;
/// CMINVOKECOMMANDINFO.fMask: làm xong rồi mới trả về (CMIC_MASK_NOASYNC), để kiểm ngay sau đó.
const CMIC_MASK_NOASYNC: u32 = 0x0000_0100;
/// Lệch đồng hồ cho phép khi so thời điểm xoá với lúc bắt đầu xoá.
const XE_DICH: u64 = 2 * 10_000_000;
/// Chờ tệp về chỗ cũ sau "undelete".
const CHO_KHOI_PHUC: Duration = Duration::from_secs(3);

/// Câu báo khi Windows định xoá hẳn.
/// - Đã kiểm trên máy thật với đường dẫn trên 400 ký tự (kiểm thử
///   `duong_dan_dai_khong_vao_thung_rac_thi_khong_xoa`): Windows gọi PreDeleteItem không có cờ
///   TSF_DELETE_RECYCLE_IF_POSSIBLE, bộ canh chặn, tệp còn nguyên.
/// - Nhánh "tệp quá lớn để vào Thùng rác" CHƯA kiểm được trên máy thật (không dựng được an toàn:
///   phải tạo tệp lớn hơn hạn mức Thùng rác hoặc đổi hạn mức trong registry). Nó đi qua cùng
///   đường quyết định [`cho_phep_xoa`], đã có kiểm thử đơn vị.
// English version of BAO_XOA_HAN.
// Bản tiếng Anh của BAO_XOA_HAN.
const BAO_XOA_HAN_EN: &str = "Windows was going to delete permanently instead of moving to the Recycle Bin (file too large, path too long, \
     or the drive has no Recycle Bin); blocked, the file is untouched";
const BAO_XOA_HAN: &str = "Windows định xoá hẳn thay vì đưa vào Thùng rác (tệp quá lớn, đường dẫn quá dài, \
     hoặc ổ không có Thùng rác); đã chặn, tệp còn nguyên";

/// Câu báo lỗi của một bước có phải "Windows định xoá hẳn nên đã chặn" không (tệp còn nguyên):
/// giao diện dựa vào đó để hỏi xoá vĩnh viễn, như File Explorer.
pub fn la_bi_chan(thong_bao: &str) -> bool {
    thong_bao == BAO_XOA_HAN || thong_bao == BAO_XOA_HAN_EN
}

/// Quyết định trong PreDeleteItem: chỉ cho xoá khi Windows sẽ đưa vào Thùng rác.
/// `dwflags` là cờ TRANSFER_SOURCE_FLAGS Windows truyền vào PreDeleteItem.
pub fn cho_phep_xoa(dwflags: u32) -> bool {
    dwflags & TSF_DELETE_RECYCLE_IF_POSSIBLE != 0
}

/// Đổi SystemTime sang FILETIME (100 ns từ 1601-01-01 UTC).
pub fn filetime(t: SystemTime) -> u64 {
    const TU_1601_DEN_1970: u64 = 116_444_736_000_000_000;
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) => TU_1601_DEN_1970 + (d.as_nanos() / 100) as u64,
        Err(e) => TU_1601_DEN_1970.saturating_sub((e.duration().as_nanos() / 100) as u64),
    }
}

/// Đuôi (sau dấu chấm cuối, chữ thường) của một tên; không có thì chuỗi rỗng.
fn duoi(ten: &str) -> String {
    ten.rfind('.').map(|i| ten[i + 1..].to_lowercase()).unwrap_or_default()
}

/// Một mục Thùng rác có phải bản của `goc` (đường dẫn đầy đủ trước khi xoá) không.
/// - `tu_thu_muc`: `System.Recycle.DeletedFrom` (thư mục chứa tệp gốc).
/// - `ten_hien`: tên hiển thị (SIGDN_NORMALDISPLAY); có thể đã bị ẩn đuôi theo cài đặt Explorer.
///   Với mục Thùng rác, Windows 11 (bản đã thử, 10.0.26340) trả cả đường dẫn gốc chứ không chỉ
///   tên, nên chỉ lấy phần sau dấu `\` cuối (tên tệp không thể chứa `\`).
/// - `duoi_that`: đuôi của tệp vật lý trong Thùng rác (từ SIGDN_FILESYSPATH, Windows giữ đuôi gốc);
///   `None` khi không đọc được.
///
/// Khớp khi cùng thư mục, cùng đuôi (nếu biết), và tên gốc bằng tên hiển thị hoặc bằng tên
/// hiển thị + đuôi (trường hợp Explorer ẩn đuôi). So không phân biệt hoa thường như NTFS.
pub fn la_muc_cua(goc: &Path, tu_thu_muc: &str, ten_hien: &str, duoi_that: Option<&str>) -> bool {
    let (Some(cha), Some(ten)) = (goc.parent(), goc.file_name()) else { return false };
    if khoa_goc_o(&cha.to_string_lossy()) != khoa_goc_o(tu_thu_muc) {
        return false;
    }
    let ten = ten.to_string_lossy().to_lowercase();
    let hien = ten_hien.rsplit('\\').next().unwrap_or(ten_hien).to_lowercase();
    match duoi_that.map(str::to_lowercase) {
        Some(d) => d == duoi(&ten) && (ten == hien || (!d.is_empty() && ten == format!("{}.{}", hien, d))),
        None => ten == hien,
    }
}

/// Thông tin đọc được của một mục trong Thùng rác.
struct MucThung {
    tu_thu_muc: String,
    ten_hien: String,
    duoi_that: Option<String>,
    luc_xoa: u64,
}

impl MucThung {
    fn la_cua(&self, goc: &Path) -> bool {
        la_muc_cua(goc, &self.tu_thu_muc, &self.ten_hien, self.duoi_that.as_deref())
    }
}

/// Lấy chuỗi do COM cấp rồi trả bộ nhớ.
fn chuoi_com(p: PWSTR) -> Option<String> {
    if p.is_null() {
        return None;
    }
    // SAFETY: chuỗi kết thúc bằng 0 do shell cấp bằng CoTaskMemAlloc; thả đúng một lần.
    unsafe {
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

fn doc_muc(muc: &IShellItem) -> Option<MucThung> {
    let m2: IShellItem2 = muc.cast().ok()?;
    // SAFETY: lời gọi COM trên đối tượng hợp lệ của luồng STA hiện tại.
    unsafe {
        let tu_thu_muc = chuoi_com(m2.GetString(&PKEY_DELETED_FROM).ok()?)?;
        let ft = m2.GetFileTime(&PKEY_DATE_DELETED).ok()?;
        let ten_hien = chuoi_com(muc.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?)?;
        let duoi_that = muc.GetDisplayName(SIGDN_FILESYSPATH).ok().and_then(chuoi_com).map(|p| {
            let ten = Path::new(&p).file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
            duoi(&ten)
        });
        Some(MucThung {
            tu_thu_muc,
            ten_hien,
            duoi_that,
            luc_xoa: ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64,
        })
    }
}

fn mo_ta(e: &windows::core::Error) -> String {
    let m = e.message();
    let m = m.trim();
    if m.is_empty() {
        loi::trf!("code 0x{:08X}", "mã 0x{:08X}", e.code().0 as u32)
    } else {
        loi::trf!("{} (code 0x{:08X})", "{} (mã 0x{:08X})", m, e.code().0 as u32)
    }
}

/// Duyệt mọi mục trong Thùng rác của người dùng hiện tại (mọi ổ). Phải gọi trên luồng STA.
fn duyet_thung(mut xet: impl FnMut(&IShellItem, &MucThung)) -> Result<(), String> {
    // SAFETY: lời gọi COM trên luồng STA đã khởi động; đối tượng thả khi ra khỏi hàm.
    unsafe {
        let thung: IShellItem = SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None)
            .map_err(|e| loi::trf!("couldn't open the Recycle Bin: {}", "không mở được Thùng rác: {}", mo_ta(&e)))?;
        let ds: IEnumShellItems = thung
            .BindToHandler(None::<&IBindCtx>, &BHID_EnumItems)
            .map_err(|e| loi::trf!("couldn't list the Recycle Bin: {}", "không liệt kê được Thùng rác: {}", mo_ta(&e)))?;
        loop {
            let mut mot: [Option<IShellItem>; 1] = [None];
            let mut lay = 0u32;
            ds.Next(&mut mot, Some(&mut lay)).map_err(|e| loi::trf!("error reading the Recycle Bin: {}", "lỗi khi đọc Thùng rác: {}", mo_ta(&e)))?;
            if lay == 0 {
                return Ok(());
            }
            if let Some(muc) = mot[0].take() {
                if let Some(tt) = doc_muc(&muc) {
                    xet(&muc, &tt);
                }
            }
        }
    }
}

/// Tìm trên luồng STA: với mỗi (đường dẫn gốc, mốc FILETIME), lấy mục khớp mới nhất xoá từ mốc trở đi.
fn tim_trong_sta(ds: &[(PathBuf, u64)]) -> Result<Vec<Option<BanTrongThung>>, String> {
    let mut kq: Vec<Option<BanTrongThung>> = vec![None; ds.len()];
    duyet_thung(|_, tt| {
        for (i, (goc, moc)) in ds.iter().enumerate() {
            if tt.luc_xoa >= *moc && kq[i].is_none_or(|b| tt.luc_xoa > b.luc_xoa) && tt.la_cua(goc) {
                kq[i] = Some(BanTrongThung { luc_xoa: tt.luc_xoa });
            }
        }
    })?;
    Ok(kq)
}

/// Tìm nhiều tệp một lượt (chỉ duyệt Thùng rác một lần). Mỗi phần tử: (đường dẫn đầy đủ trước
/// khi xoá, lúc bắt đầu xoá). Không thấy thì `None`.
pub fn tim_nhieu(ds: &[(PathBuf, SystemTime)]) -> Result<Vec<Option<BanTrongThung>>, String> {
    let ds: Vec<(PathBuf, u64)> = ds.iter().map(|(p, t)| (p.clone(), filetime(*t).saturating_sub(XE_DICH))).collect();
    tren_luong_sta(move || tim_trong_sta(&ds))?
}

/// Tìm bản trong Thùng rác của `goc` (đường dẫn đầy đủ) được đưa vào từ thời điểm `tu_luc`
/// (cho phép lệch 2 giây). Có nhiều bản thì lấy bản xoá sau cùng.
pub fn tim_ban_trong_thung(goc: &Path, tu_luc: SystemTime) -> Option<BanTrongThung> {
    tim_nhieu(&[(goc.to_path_buf(), tu_luc)]).ok()?.pop().flatten()
}

/// Ghi nhận của bộ canh trong lúc Windows xoá.
#[derive(Default)]
struct GhiNhan {
    da_hoi: Cell<bool>,
    da_chan: Cell<bool>,
}

/// Bộ canh gắn vào IFileOperation: chặn mọi lần xoá không qua Thùng rác.
#[windows_core::implement(IFileOperationProgressSink)]
struct CanhGac {
    ghi: Rc<GhiNhan>,
}

impl IFileOperationProgressSink_Impl for CanhGac_Impl {
    fn StartOperations(&self) -> windows::core::Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> windows::core::Result<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<'_, IShellItem>, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn PostRenameItem(&self, _: u32, _: Ref<'_, IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<'_, IShellItem>) -> windows::core::Result<()> {
        Ok(())
    }
    fn PreMoveItem(&self, _: u32, _: Ref<'_, IShellItem>, _: Ref<'_, IShellItem>, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn PostMoveItem(
        &self,
        _: u32,
        _: Ref<'_, IShellItem>,
        _: Ref<'_, IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<'_, IShellItem>,
    ) -> windows::core::Result<()> {
        Ok(())
    }
    fn PreCopyItem(&self, _: u32, _: Ref<'_, IShellItem>, _: Ref<'_, IShellItem>, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn PostCopyItem(
        &self,
        _: u32,
        _: Ref<'_, IShellItem>,
        _: Ref<'_, IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<'_, IShellItem>,
    ) -> windows::core::Result<()> {
        Ok(())
    }
    fn PreDeleteItem(&self, dwflags: u32, _: Ref<'_, IShellItem>) -> windows::core::Result<()> {
        self.ghi.da_hoi.set(true);
        if cho_phep_xoa(dwflags) {
            Ok(())
        } else {
            // Windows định xoá hẳn: huỷ cả thao tác.
            self.ghi.da_chan.set(true);
            Err(E_ABORT.into())
        }
    }
    fn PostDeleteItem(&self, _: u32, _: Ref<'_, IShellItem>, _: HRESULT, _: Ref<'_, IShellItem>) -> windows::core::Result<()> {
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<'_, IShellItem>, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<'_, IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Ref<'_, IShellItem>,
    ) -> windows::core::Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> windows::core::Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> windows::core::Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> windows::core::Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> windows::core::Result<()> {
        Ok(())
    }
}

/// Cờ của IFileOperation: cho hoàn tác (vào Thùng rác), không hỏi, không hiện tiến độ, không báo
/// lỗi bằng hộp thoại, không hỏi tạo thư mục. KHÔNG có FOF_WANTNUKEWARNING.
fn co_xoa() -> FILEOPERATION_FLAGS {
    FILEOPERATION_FLAGS(
        FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_SILENT.0 | FOF_NOERRORUI.0 | FOFX_RECYCLEONDELETE.0 | FOF_NOCONFIRMMKDIR.0,
    )
}

fn dua_vao_trong_sta(duong: &Path) -> Result<(), String> {
    // Shell nhận đường dẫn thường (không nhận `\\?\`); đường dẫn quá dài mà shell không nhận thì
    // dừng ở đây với câu báo lỗi, tệp còn nguyên.
    let w: Vec<u16> = duong.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let ghi = Rc::new(GhiNhan::default());
    // SAFETY: lời gọi COM trên luồng STA đã khởi động; chuỗi sống tới hết lời gọi.
    let (r, huy) = unsafe {
        let muc: IShellItem = SHCreateItemFromParsingName(PCWSTR(w.as_ptr()), None::<&IBindCtx>).map_err(|e| {
            loi::trf!("Windows won't accept this path for the Recycle Bin ({}); the file is untouched", "Windows không nhận đường dẫn này để đưa vào Thùng rác ({}); tệp còn nguyên", mo_ta(&e))
        })?;
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| loi::trf!("couldn't create IFileOperation: {}", "không tạo được IFileOperation: {}", mo_ta(&e)))?;
        op.SetOperationFlags(co_xoa()).map_err(|e| loi::trf!("couldn't set the delete flags: {}", "không đặt được cờ xoá: {}", mo_ta(&e)))?;
        let canh: IFileOperationProgressSink = CanhGac { ghi: ghi.clone() }.into();
        let cookie = op.Advise(&canh).map_err(|e| loi::trf!("couldn't attach the delete watcher: {}", "không gắn được bộ canh xoá: {}", mo_ta(&e)))?;
        let r = op.DeleteItem(&muc, None::<&IFileOperationProgressSink>).and_then(|_| op.PerformOperations());
        let huy = op.GetAnyOperationsAborted().map(|b| b.as_bool()).unwrap_or(false);
        let _ = op.Unadvise(cookie);
        (r, huy)
    };
    if ghi.da_chan.get() {
        return Err(loi::ngon_ngu::tr(BAO_XOA_HAN_EN, BAO_XOA_HAN).into());
    }
    if let Err(e) = r {
        return Err(loi::trf!("Windows couldn't move it to the Recycle Bin ({}); not deleted permanently", "Windows không đưa được vào Thùng rác ({}); không xoá hẳn", mo_ta(&e)));
    }
    if huy {
        return Err(loi::ngon_ngu::tr("moving to the Recycle Bin was canceled; not deleted permanently", "thao tác đưa vào Thùng rác bị huỷ; không xoá hẳn").into());
    }
    if std::fs::symlink_metadata(duong).is_ok() {
        return Err(loi::ngon_ngu::tr("Windows reported success but the file is still there", "Windows báo xong nhưng tệp vẫn còn").into());
    }
    Ok(())
}

/// Đưa một tệp (hoặc thư mục) vào Thùng rác, không hộp thoại nào. Không vào được Thùng rác thì
/// không xoá, trả câu báo tiếng Việt. `duong` là đường dẫn đầy đủ.
pub fn dua_vao_thung_rac(duong: &Path) -> Result<(), String> {
    // Windows ghi thời điểm xoá (`System.Recycle.DateDeleted`) chỉ tới GIÂY (đã đo trên máy
    // thật), mà khoá tìm lại là đường dẫn gốc + thời điểm xoá. Hai lần đưa cùng một đường dẫn
    // vào Thùng rác trong cùng một giây (thay tệp rồi hoàn tác ngay, làm lại...) sẽ trùng khoá:
    // đợi sang giây sau rồi mới xoá lần thứ hai.
    let k = crate::kiem_tra::khoa(duong);
    let giay = |t: SystemTime| t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let truoc = LAN_XOA_CUOI.lock().ok().and_then(|m| m.get(&k).copied());
    if let Some(truoc) = truoc {
        while giay(SystemTime::now()) <= truoc {
            std::thread::sleep(Duration::from_millis(25));
        }
    }
    let p = duong.to_path_buf();
    let kq = tren_luong_sta(move || dua_vao_trong_sta(&p))?;
    if kq.is_ok() {
        if let Ok(mut m) = LAN_XOA_CUOI.lock() {
            if m.len() > 4096 {
                m.clear();
            }
            m.insert(k, giay(SystemTime::now()));
        }
    }
    kq
}

/// Giây (UTC) của lần cuối mỗi đường dẫn được đưa vào Thùng rác trong tiến trình này.
static LAN_XOA_CUOI: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<String, u64>>> =
    std::sync::LazyLock::new(Default::default);

/// Gọi động từ "undelete" trên một mục Thùng rác, rồi chờ tệp về `goc`.
fn hoan_lai(muc: &IShellItem, goc: &Path) -> Result<(), String> {
    // Kiểm lại ngay trước khi gọi: chỗ cũ đã có tệp thì Windows sẽ hỏi ghi đè, nên không gọi.
    if std::fs::symlink_metadata(goc).is_ok() {
        return Err(loi::ngon_ngu::tr("another file with the same name is already in the original location", "chỗ cũ đã có tệp khác cùng tên").into());
    }
    // SAFETY: lời gọi COM trên luồng STA; menu tạm được huỷ trước khi ra; chuỗi động từ là hằng.
    let r = unsafe {
        let menu_ngu_canh: IContextMenu = muc
            .BindToHandler(None::<&IBindCtx>, &BHID_SFUIObject)
            .map_err(|e| loi::trf!("couldn't get the item's restore command: {}", "không lấy được lệnh khôi phục của mục: {}", mo_ta(&e)))?;
        let menu = CreatePopupMenu().map_err(|e| loi::trf!("couldn't create a temporary menu: {}", "không tạo được menu tạm: {}", mo_ta(&e)))?;
        let r = menu_ngu_canh.QueryContextMenu(menu, 0, 1, 0x7FFF, CMF_NORMAL).ok().and_then(|_| {
            let info = CMINVOKECOMMANDINFO {
                cbSize: std::mem::size_of::<CMINVOKECOMMANDINFO>() as u32,
                fMask: CMIC_MASK_FLAG_NO_UI | CMIC_MASK_NOASYNC,
                lpVerb: PCSTR(c"undelete".as_ptr() as *const u8),
                nShow: SW_HIDE.0,
                ..Default::default()
            };
            menu_ngu_canh.InvokeCommand(&info)
        });
        let _ = DestroyMenu(menu);
        r
    };
    r.map_err(|e| loi::trf!("Windows couldn't restore it ({})", "Windows không khôi phục được ({})", mo_ta(&e)))?;
    let het = Instant::now() + CHO_KHOI_PHUC;
    while std::fs::symlink_metadata(goc).is_err() {
        if Instant::now() >= het {
            return Err(loi::ngon_ngu::tr("Windows accepted the restore command but after 3 seconds the file isn't back in its original location", "Windows nhận lệnh khôi phục nhưng sau 3 giây tệp chưa về chỗ cũ").into());
        }
        bom_thong_diep();
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

fn khoi_phuc_trong_sta(ds: &[(PathBuf, BanTrongThung)]) -> Vec<Result<(), String>> {
    // Kiểm trước từng tệp; tệp nào không ổn thì báo luôn, không tìm.
    let mut kq: Vec<Option<Result<(), String>>> = ds
        .iter()
        .map(|(goc, _)| {
            if std::fs::symlink_metadata(goc).is_ok() {
                Some(Err(loi::ngon_ngu::tr("another file with the same name is already in the original location", "chỗ cũ đã có tệp khác cùng tên").to_string()))
            } else if !goc.parent().is_some_and(Path::is_dir) {
                Some(Err(loi::ngon_ngu::tr("the folder that contained the file no longer exists", "thư mục chứa tệp không còn").to_string()))
            } else {
                None
            }
        })
        .collect();
    let mut thay: Vec<Option<IShellItem>> = vec![None; ds.len()];
    if kq.iter().any(Option::is_none) {
        let doc = duyet_thung(|muc, tt| {
            for (i, (goc, ban)) in ds.iter().enumerate() {
                if kq[i].is_none() && thay[i].is_none() && tt.luc_xoa == ban.luc_xoa && tt.la_cua(goc) {
                    thay[i] = Some(muc.clone());
                }
            }
        });
        if let Err(e) = doc {
            for k in kq.iter_mut().filter(|k| k.is_none()) {
                *k = Some(Err(e.clone()));
            }
        }
    }
    kq.into_iter()
        .zip(thay)
        .zip(ds)
        .map(|((k, muc), (goc, _))| match (k, muc) {
            (Some(r), _) => r,
            (None, Some(m)) => hoan_lai(&m, goc),
            (None, None) => Err(loi::ngon_ngu::tr("the file wasn't found in the Recycle Bin (the Recycle Bin may have been emptied, or the file already restored)", "không tìm thấy tệp trong Thùng rác (có thể đã dọn Thùng rác hoặc đã khôi phục)").into()),
        })
        .collect()
}

/// Khôi phục nhiều tệp (duyệt Thùng rác một lần). Mỗi phần tử: (đường dẫn gốc, bản trong Thùng rác).
/// Kết quả theo đúng thứ tự; lỗi là câu báo tiếng Việt.
pub fn khoi_phuc_nhieu(ds: &[(PathBuf, BanTrongThung)]) -> Vec<Result<(), String>> {
    let n = ds.len();
    let ds = ds.to_vec();
    match tren_luong_sta(move || khoi_phuc_trong_sta(&ds)) {
        Ok(v) => v,
        Err(e) => vec![Err(e); n],
    }
}

/// Khôi phục một tệp về đường dẫn gốc. Lỗi thì trả câu báo tiếng Việt.
pub fn khoi_phuc(ban: &BanTrongThung, goc: &Path) -> Result<(), String> {
    khoi_phuc_nhieu(&[(goc.to_path_buf(), *ban)]).pop().unwrap_or_else(|| Err(loi::ngon_ngu::tr("couldn't restore", "không khôi phục được").into()))
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn chi_cho_xoa_khi_vao_thung_rac() {
        assert!(cho_phep_xoa(TSF_DELETE_RECYCLE_IF_POSSIBLE));
        assert!(cho_phep_xoa(TSF_DELETE_RECYCLE_IF_POSSIBLE | 0x1 | 0x400));
        // Không có cờ 0x80: Windows định xoá hẳn (tệp quá lớn, ổ không có Thùng rác...) thì chặn.
        assert!(!cho_phep_xoa(0));
        assert!(!cho_phep_xoa(0x1 | 0x2 | 0x40 | 0x400));
    }

    #[test]
    fn khop_muc_thung_rac() {
        let goc = Path::new(r"C:\Thu muc\Bao cao.docx");
        // Hiện đủ đuôi.
        assert!(la_muc_cua(goc, r"C:\Thu muc", "Bao cao.docx", Some("docx")));
        assert!(la_muc_cua(goc, r"c:\thu muc\", "BAO CAO.DOCX", Some("DOCX")));
        // Explorer ẩn đuôi: tên hiển thị không có ".docx", lấy đuôi từ tệp vật lý.
        assert!(la_muc_cua(goc, r"C:\Thu muc", "Bao cao", Some("docx")));
        // Khác thư mục, khác đuôi, khác tên.
        assert!(!la_muc_cua(goc, r"C:\Khac", "Bao cao.docx", Some("docx")));
        assert!(!la_muc_cua(goc, r"C:\Thu muc", "Bao cao", Some("xlsx")));
        assert!(!la_muc_cua(goc, r"C:\Thu muc", "Bao cao 2.docx", Some("docx")));
        // Tệp "Bao cao" (không đuôi) không bị nhầm với "Bao cao.docx" đang ẩn đuôi.
        assert!(!la_muc_cua(Path::new(r"C:\Thu muc\Bao cao"), r"C:\Thu muc", "Bao cao", Some("docx")));
        assert!(la_muc_cua(Path::new(r"C:\Thu muc\Bao cao"), r"C:\Thu muc", "Bao cao", Some("")));
        // Không đọc được tệp vật lý: chỉ so tên đủ.
        assert!(la_muc_cua(goc, r"C:\Thu muc", "Bao cao.docx", None));
        assert!(!la_muc_cua(goc, r"C:\Thu muc", "Bao cao", None));
        // Tên hiển thị là cả đường dẫn gốc (Windows 11 trả như vậy cho mục Thùng rác).
        assert!(la_muc_cua(goc, r"C:\Thu muc", r"C:\Thu muc\Bao cao.docx", Some("docx")));
        assert!(la_muc_cua(goc, r"C:\Thu muc", r"C:\Thu muc\Bao cao", Some("docx")));
        assert!(!la_muc_cua(goc, r"C:\Thu muc", r"C:\Thu muc\Bao cao 2.docx", Some("docx")));
        // Tên bắt đầu bằng dấu chấm, và đường dẫn dạng \\?\.
        assert!(la_muc_cua(Path::new(r"\\?\C:\a\.gitignore"), r"C:\a", ".gitignore", Some("gitignore")));
    }

    #[test]
    fn doi_filetime() {
        assert_eq!(filetime(UNIX_EPOCH), 116_444_736_000_000_000);
        assert_eq!(filetime(UNIX_EPOCH + Duration::from_secs(1)), 116_444_736_010_000_000);
    }
}
