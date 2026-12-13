//! Cài và gỡ Quản lý tệp cho cả máy, như một ứng dụng thường. Bộ cài chạy
//! quyền quản trị (manifest `requireAdministrator`: đúng một lần hỏi UAC lúc
//! mở). Những gì bộ cài ghi lên máy (chi tiết từng bước ở [`crate::ke_hoach`]):
//!
//! - Thư mục cài (mặc định `%ProgramFiles%\QuanLyTep\`, chọn được; xem
//!   [`crate::vi_tri`]): quanlytep.exe, quanlytep_chimuc.exe,
//!   quanlytep_chimuc_kiem.exe, DOC_TRUOC.txt, GIAY_PHEP_BEN_THU_BA.txt,
//!   go_cai_dat.exe (bộ gỡ).
//! - `%ProgramData%\QuanLyTep\ChiMuc\`: dữ liệu của chỉ mục nhanh (chỉ quản trị
//!   ghi, người dùng đã cài chỉ đọc).
//! - Tác vụ "QuanLyTep ChiMuc" (nếu chọn Chỉ mục nhanh; lúc người dùng đã cài
//!   đăng nhập, quyền cao nhất).
//! - Lối tắt `Quản lý tệp.lnk` trong menu Start chung và / hoặc màn hình nền chung (theo lựa chọn).
//! - `HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\QuanLyTep`
//!   (kèm các thành phần đã chọn, để Sửa đổi và Gỡ biết phải làm gì).
//! - Nếu bật "Mở thư mục bằng Quản lý tệp": ứng dụng (chạy bằng quyền thường
//!   của người đang đăng nhập) tự ghi `HKCU\Software\Classes` của người đó;
//!   bộ cài quyền cao không ghi HKCU (tài khoản nâng quyền có thể là người khác).
//!
//! Dữ liệu riêng của người dùng (`%LOCALAPPDATA%\QuanLyTep\`) bộ cài không bao
//! giờ đụng; bộ gỡ chỉ xoá khi người dùng chọn.

use crate::goi::Goi;
use crate::ke_hoach::{self, BoiCanh, Buoc, ThanhPhan, ThucThi, GT_CHI_MUC, GT_LOI_TAT_MAN_HINH, GT_LOI_TAT_START};
pub use crate::ke_hoach::{TuyChonCai, TuyChonGo, TEP_CAI};
use crate::tham_so::ThamSo;
use crate::vi_tri::{self, LoaiViTri};
use crate::{he_thong, tien_trinh};
use loi::ngon_ngu::tr;
use loi::trf;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tich_hop::dang_ky::{DangKy, GiaTri};
use tich_hop::noi_cai::{self, KHOA_GO, PHIEN_BAN, TEN_UNG_DUNG, TEP_GO, TEP_UNG_DUNG};
use tich_hop::{mo_thu_muc, DangKyThat};

pub const DANG_MO: &str = "Quản lý tệp đang mở. Đóng mọi cửa sổ của ứng dụng rồi thử lại.";
pub const CAN_QUAN_TRI: &str = "Cần quyền quản trị. Mở lại tệp cài bằng cách nháy đúp (Windows sẽ hỏi một lần).";
pub const DA_HUY: &str = "Đã huỷ theo yêu cầu.";
/// Tên nhà phát hành hiện trong Cài đặt Windows › Ứng dụng.
pub const NHA_PHAT_HANH: &str = "Nguyễn Duy Tùng (duytung.vn)";
/// Trang của nhà phát hành (giống EDT Dịch truyện AI và các ứng dụng khác của cùng tác giả).
pub const TRANG_NHA_PHAT_HANH: &str = "https://duytung.vn";
pub const MO_TA_NGAN: &str = "Duyệt, tìm và sắp xếp tệp; tìm tên tệp cả ổ C: tức thì nhờ chỉ mục nhanh.";
// English texts of the constants above (the Vietnamese ones stay: the registry entry keeps them).
// Bản tiếng Anh của các hằng trên (bản tiếng Việt giữ nguyên: mục registry vẫn dùng).
pub const DANG_MO_EN: &str = "AI File Manager is open. Close all of its windows and try again.";
pub const CAN_QUAN_TRI_EN: &str = "Administrator rights are required. Open the setup file again by double-clicking it (Windows will ask once).";
pub const DA_HUY_EN: &str = "Canceled at your request.";
pub const MO_TA_NGAN_EN: &str = "Browse, search and organize files; find file names across drive C: instantly with the fast index.";

/// Báo tiến độ: (0..1, việc đang làm, còn huỷ được không).
pub type Bao<'a> = dyn FnMut(f32, &str, bool) + 'a;

/// Việc bộ cài làm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheDo {
    /// Cài mới, hoặc cài lại / cập nhật đè lên bản đang có (cần gói).
    Cai,
    /// Đổi thành phần của bản đang cài (không chép tệp; bộ gỡ cũng làm được).
    SuaDoi,
    Go,
}

/// Các bản quanlytep.exe / go_cai_dat.exe đang chạy từ thư mục cài (trừ chính mình).
pub fn dang_chay(thu_muc: &Path) -> Vec<u32> {
    tien_trinh::dang_chay(thu_muc, &[TEP_UNG_DUNG, TEP_GO])
}

/// Ứng dụng đang mở từ bản mới hay bản cũ.
fn ung_dung_dang_mo(bc: &BoiCanh) -> bool {
    !dang_chay(&bc.goc_cai).is_empty() || bc.ban_cu.as_ref().is_some_and(|c| !dang_chay(&c.thu_muc).is_empty())
}

/// Ngày hôm nay dạng YYYYMMDD (giá trị InstallDate).
fn hom_nay() -> String {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    // SAFETY: con trỏ tới biến cục bộ.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    format!("{:04}{:02}{:02}", t.wYear, t.wMonth, t.wDay)
}

/// Mọi giá trị bộ cài ghi (hoặc xoá) trong mục gỡ (để hoàn tác đúng như cũ).
pub const TEN_MUC_GO: [&str; 17] = [
    "DisplayName",
    "DisplayVersion",
    "Publisher",
    "URLInfoAbout",
    "Comments",
    "DisplayIcon",
    "InstallLocation",
    "UninstallString",
    "QuietUninstallString",
    "ModifyPath",
    "InstallDate",
    "EstimatedSize",
    "NoModify",
    "NoRepair",
    GT_CHI_MUC,
    GT_LOI_TAT_START,
    GT_LOI_TAT_MAN_HINH,
];

/// Mục gỡ trong Cài đặt Windows › Ứng dụng (bộ cài ghi vào HKLM). Sửa đổi
/// (ModifyPath) mở bộ gỡ ở trang bảo trì; "Sửa chữa" thì không (NoRepair:
/// cài lại bằng tệp cài).
pub fn ghi_muc_go(dk: &dyn DangKy, thu_muc: &Path, kich_thuoc_kb: u32, tp: &ThanhPhan) -> Result<(), String> {
    let go = thu_muc.join(TEP_GO);
    let s = |v: &str| GiaTri::chuoi(v);
    let gia_tri = [
        ("DisplayName", s(TEN_UNG_DUNG)),
        ("DisplayVersion", s(PHIEN_BAN)),
        ("Publisher", s(NHA_PHAT_HANH)),
        ("URLInfoAbout", s(TRANG_NHA_PHAT_HANH)),
        ("Comments", s(MO_TA_NGAN)),
        ("DisplayIcon", s(&format!("{},0", thu_muc.join(TEP_UNG_DUNG).display()))),
        ("InstallLocation", s(&thu_muc.display().to_string())),
        ("UninstallString", s(&format!("\"{}\" --go", go.display()))),
        ("QuietUninstallString", s(&format!("\"{}\" --go --im-lang", go.display()))),
        ("ModifyPath", s(&format!("\"{}\" --sua", go.display()))),
        ("InstallDate", s(&hom_nay())),
        ("EstimatedSize", GiaTri::so(kich_thuoc_kb)),
        ("NoRepair", GiaTri::so(1)),
        (GT_CHI_MUC, GiaTri::so(tp.chi_muc.into())),
        (GT_LOI_TAT_START, GiaTri::so(tp.loi_tat_start.into())),
        (GT_LOI_TAT_MAN_HINH, GiaTri::so(tp.loi_tat_man_hinh.into())),
    ];
    for (ten, g) in gia_tri {
        dk.ghi(KHOA_GO, ten, &g)?;
    }
    // Bộ cài trước ghi NoModify = 1; giờ Sửa đổi được.
    dk.xoa_gia_tri(KHOA_GO, "NoModify")
}

pub struct KetQuaCai {
    pub thu_muc: PathBuf,
    pub exe: PathBuf,
    pub cai_de: bool,
    pub don_ban_cu: bool,
    /// Việc phụ sau điểm không quay lại không làm được (bản cài vẫn dùng được).
    pub canh_bao: Vec<String>,
}

fn cau_hoan_tac(loi: &str, con_sot: &[String]) -> String {
    if con_sot.is_empty() {
        trf!("{loi}\n\nThe completed steps were undone; this PC is back to how it was before setup.", "{loi}\n\nĐã hoàn tác các bước đã làm; máy trở lại như trước khi cài.")
    } else {
        let sot = con_sot.join("; ");
        trf!("{loi}\n\nMost steps were undone; left over: {sot}.", "{loi}\n\nĐã hoàn tác phần lớn, còn sót: {sot}.")
    }
}

/// Chạy kế hoạch cài / sửa đổi. Trước điểm không quay lại: huỷ được (`huy`),
/// lỗi thì hoàn tác. Sau điểm đó: lỗi thành lời nhắc.
fn chay_ke_hoach_cai(ke: &[Buoc], tt: &mut ThucThi, bao: &mut Bao, huy: Option<&AtomicBool>) -> Result<(), String> {
    let n = ke.len().max(1) as f32;
    for (i, b) in ke.iter().enumerate() {
        let td = 0.03 + 0.95 * i as f32 / n;
        if !tt.da_qua_diem && huy.is_some_and(|h| h.load(Ordering::SeqCst)) {
            bao(td, tr("Canceling, restoring the previous state…", "Đang huỷ, trả lại như cũ…"), false);
            let con = ke_hoach::hoan_lai(tt);
            return Err(cau_hoan_tac(tr(DA_HUY_EN, DA_HUY), &con));
        }
        bao(td, &b.mo_ta(), !tt.da_qua_diem && *b != Buoc::DiemKhongQuayLai);
        match ke_hoach::thuc_hien(b, tt) {
            Ok(()) => {}
            Err(e) if tt.da_qua_diem => tt.canh_bao.push(e),
            Err(e) => {
                bao(td, tr("An error occurred; restoring the previous state…", "Có lỗi, đang trả lại như cũ…"), false);
                let con = ke_hoach::hoan_lai(tt);
                return Err(cau_hoan_tac(&e, &con));
            }
        }
    }
    Ok(())
}

/// Cài (mới, cài lại / cập nhật tại chỗ) hoặc sửa đổi (`tc.chep_tep = false`,
/// không cần gói). `thu_muc`: nơi cài người dùng chọn (không có thì giữ nơi
/// của bản đang cài, hoặc mặc định).
pub fn cai(goi: Option<&Goi>, thu_muc: Option<&Path>, tc: &TuyChonCai, huy: Option<&AtomicBool>, bao: &mut Bao) -> Result<KetQuaCai, String> {
    if !he_thong::la_quan_tri() {
        return Err(tr(CAN_QUAN_TRI_EN, CAN_QUAN_TRI).into());
    }
    let bc = BoiCanh::cua_may(thu_muc)?;
    kiem_doi_cho(&bc, thu_muc)?;
    if !tc.chep_tep && bc.da_cai.is_none() {
        return Err(tr("There's no installation to modify. Run the setup file QuanLyTep-1.2.2-setup.exe.", "Chưa có bản cài nào để sửa đổi. Chạy tệp cài QuanLyTep-1.2.2-setup.exe.").into());
    }
    if ung_dung_dang_mo(&bc) {
        return Err(tr(DANG_MO_EN, DANG_MO).into());
    }
    let cai_de = bc.da_cai.is_some() || bc.exe().exists();
    let (tep, ban_go) = if tc.chep_tep {
        let g = goi.ok_or(tr("The setup file is missing its data. Download the setup file again.", "Tệp cài thiếu phần dữ liệu. Tải lại tệp cài."))?;
        bao(0.01, tr("Extracting…", "Đang giải nén…"), true);
        (g.giai_nen()?, g.ban_go())
    } else {
        (Vec::new(), &[][..])
    };
    let ke = ke_hoach::ke_hoach_cai(&bc, tc)?;
    let mut tt = ThucThi { tep: &tep, ban_go, he_thong: bc.he_thong.clone(), co_tac_vu_cu: bc.da_cai.as_ref().is_some_and(|d| d.thanh_phan.chi_muc), ..Default::default() };
    chay_ke_hoach_cai(&ke, &mut tt, bao, huy)?;
    bao(1.0, if tc.chep_tep { tr("Installation complete.", "Đã cài xong.") } else { tr("Changes applied.", "Đã áp dụng thay đổi.") }, false);
    Ok(KetQuaCai { thu_muc: bc.goc_cai.clone(), exe: bc.exe(), cai_de, don_ban_cu: bc.ban_cu.is_some(), canh_bao: tt.canh_bao })
}

/// Đã cài ở chỗ khác mà chọn nơi mới: không chuyển chỗ (gỡ trước rồi cài lại).
fn kiem_doi_cho(bc: &BoiCanh, thu_muc: Option<&Path>) -> Result<(), String> {
    match (thu_muc, &bc.da_cai) {
        (Some(t), Some(d)) if !noi_cai::cung_duong(t, &d.thu_muc) => {
            let o = d.thu_muc.display();
            Err(trf!(
                "AI File Manager is already installed in {o}. Reinstalling or updating keeps that location; to move it, uninstall the current copy first and then install again.",
                "Quản lý tệp đã cài ở {o}. Cài lại hay cập nhật thì giữ nơi đó; muốn đổi chỗ thì gỡ bản đang có trước rồi cài lại."
            ))
        }
        _ => Ok(()),
    }
}

pub struct KetQuaGo {
    /// Không có bản cài nào để gỡ.
    pub khong_co: bool,
    pub da_tra_mo_thu_muc: bool,
    pub da_xoa_du_lieu: bool,
    /// Bộ gỡ đang chạy từ thư mục cài: người gọi phải gọi [`hen_xoa_sau_khi_thoat`]
    /// ngay trước khi thoát để xoá nốt tệp của nó và thư mục cài.
    pub hen_xoa: bool,
    pub thu_muc: PathBuf,
    pub canh_bao: Vec<String>,
}

/// Gỡ. Không đóng ứng dụng của người dùng: ứng dụng đang mở thì báo lỗi.
pub fn go(tc: &TuyChonGo, bao: &mut Bao) -> Result<KetQuaGo, String> {
    if !he_thong::la_quan_tri() {
        return Err(tr(CAN_QUAN_TRI_EN, CAN_QUAN_TRI).into());
    }
    let bc = BoiCanh::cua_may(None)?;
    let mut kq = KetQuaGo { khong_co: false, da_tra_mo_thu_muc: false, da_xoa_du_lieu: false, hen_xoa: false, thu_muc: bc.goc_cai.clone(), canh_bao: vec![] };
    if bc.da_cai.is_none() && !bc.goc_cai.exists() && !bc.co_du_lieu_may && !mo_thu_muc::dang_bat(&DangKyThat) && bc.ban_cu.is_none() {
        kq.khong_co = true;
        return Ok(kq);
    }
    if ung_dung_dang_mo(&bc) {
        return Err(tr(DANG_MO_EN, DANG_MO).into());
    }
    // Thư mục làm việc của chính mình không được nằm trong thư mục sắp xoá.
    let _ = std::env::set_current_dir(he_thong::thu_muc_he_thong());
    let ke = ke_hoach::ke_hoach_go(&bc, tc);
    let mut tt = ThucThi { he_thong: bc.he_thong.clone(), da_qua_diem: true, ..Default::default() };
    let n = ke.len().max(1) as f32;
    for (i, b) in ke.iter().enumerate() {
        bao(0.02 + 0.96 * i as f32 / n, &b.mo_ta(), false);
        match ke_hoach::thuc_hien(b, &mut tt) {
            Ok(()) => {}
            // Tắt "mở thư mục" qua ứng dụng không được: bước dự phòng sau vẫn trả lại HKCU của tài khoản này.
            Err(e) if matches!(b, Buoc::DatMoThuMucNguoiDung { .. }) => tt.canh_bao.push(e),
            Err(e) => return Err(e),
        }
    }
    kq.da_tra_mo_thu_muc = tt.da_tra_mo_thu_muc;
    kq.da_xoa_du_lieu = bc.du_lieu_ca_nhan.as_ref().is_some_and(|d| tt.da_xoa.contains(d));
    kq.hen_xoa = tt.hen_xoa.is_some();
    kq.canh_bao = tt.canh_bao;
    bao(1.0, tr("Uninstall complete.", "Đã gỡ xong."), false);
    Ok(kq)
}

/// Một tệp chạy không tự xoá được mình. Nhờ cmd.exe của System32 (không cửa
/// sổ, gọi bằng đường tuyệt đối, không đọc ComSpec hay PATH) chờ tiến trình này
/// thoát rồi xoá go_cai_dat.exe và thư mục cài (chỉ khi đã rỗng). Gọi ngay
/// trước khi thoát. Chờ bằng `PING.EXE -n 2 127.0.0.1` (khoảng 1 giây, chỉ
/// trong máy), thử tối đa 30 lần.
pub fn hen_xoa_sau_khi_thoat(tep: &Path, thu_muc: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let he_thong = he_thong::thu_muc_he_thong();
    let lenh = format!(
        "/d /q /s /c \"for /l %i in (1,1,30) do @(\"{ping}\" -n 2 127.0.0.1 >nul & del /f /q \"{tep}\" 2>nul & if not exist \"{tep}\" (rmdir \"{thu_muc}\" 2>nul & exit 0))\"",
        ping = he_thong.join("PING.EXE").display(),
        tep = tep.display(),
        thu_muc = thu_muc.display()
    );
    std::process::Command::new(he_thong.join("cmd.exe"))
        .raw_arg(lenh)
        .current_dir(&he_thong)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| trf!("Couldn't schedule removal of the uninstaller: {e}", "Không hẹn xoá được bộ gỡ: {e}"))
}

/// Tuỳ chọn lấy từ dòng lệnh: thành phần nào không ghi cờ thì giữ như bản đang cài
/// (hoặc mặc định nếu cài mới).
pub fn tuy_chon_tu_tham_so(ts: &ThamSo, che_do: CheDo, da_cai: Option<&ke_hoach::DaCai>) -> (TuyChonCai, TuyChonGo) {
    let mac_dinh = da_cai.map(|d| d.thanh_phan).unwrap_or(ThanhPhan::MAC_DINH);
    (
        TuyChonCai { thanh_phan: ts.thanh_phan(mac_dinh), mo_thu_muc: ts.mo_thu_muc, chep_tep: che_do == CheDo::Cai },
        TuyChonGo { xoa_du_lieu: ts.xoa_du_lieu, giu_chi_muc: ts.giu_chi_muc },
    )
}

/// In mọi bước sẽ làm mà không ghi gì (`--thu-khong-ghi`), với đúng các tuỳ
/// chọn trên dòng lệnh. Không cần quyền quản trị.
pub fn in_ke_hoach(che_do: CheDo, goi: Option<&Goi>, ts: &ThamSo) -> Result<Vec<String>, String> {
    let thu_muc = ts.thu_muc.as_deref();
    let bc = BoiCanh::cua_may(if che_do == CheDo::Cai { thu_muc } else { None })?;
    let (tc_cai, tc_go) = tuy_chon_tu_tham_so(ts, che_do, bc.da_cai.as_ref());
    let (tc_cai, tc_go) = (&tc_cai, &tc_go);
    let ten_viec = match che_do {
        CheDo::Cai if bc.da_cai.is_some() => "cài lại / cập nhật",
        CheDo::Cai => "cài mới",
        CheDo::SuaDoi => "sửa đổi",
        CheDo::Go => "gỡ",
    };
    let co = |b: bool| if b { "có" } else { "không" };
    let mut ra = vec![
        format!("Chạy thử, không ghi gì: {ten_viec} {TEN_UNG_DUNG} {PHIEN_BAN}"),
        format!("Người dùng (SID của thẻ quyền bộ cài): {}", bc.sid),
        format!("Quyền quản trị lúc này: {}", if he_thong::la_quan_tri() { "có" } else { "không (chạy thật sẽ hỏi UAC)" }),
        format!(
            "Bản đang cài: {}",
            match &bc.da_cai {
                Some(d) => format!("có ở {} ({})", d.thu_muc.display(), d.thanh_phan.mo_ta().join("; ")),
                None => "không".into(),
            }
        ),
        format!(
            "Thư mục cài: {} ({})",
            bc.goc_cai.display(),
            match bc.loai {
                LoaiViTri::ProgramFiles => "trong Program Files",
                LoaiViTri::TuChon => "ngoài Program Files: bộ cài khoá quyền chỉ quản trị ghi",
            }
        ),
    ];
    if che_do != CheDo::Go {
        let kiem = kiem_doi_cho(&bc, thu_muc).and_then(|_| vi_tri::kiem(&bc.goc_cai, bc.da_cai.as_ref().map(|d| d.thu_muc.as_path())));
        ra.push(match kiem {
            Ok(tt) => format!("Nơi cài hợp lệ; còn trống {}", tt.trong.map(vi_tri::hien_dung_luong).unwrap_or_else(|| "?".into())),
            Err(e) => format!("NƠI CÀI BỊ TỪ CHỐI (chạy thật sẽ dừng ở bước 1): {e}"),
        });
        if che_do == CheDo::SuaDoi && bc.da_cai.is_none() {
            ra.push("CHƯA CÓ BẢN CÀI ĐỂ SỬA ĐỔI (chạy thật sẽ báo lỗi).".into());
        }
    }
    ra.extend([
        format!("Dữ liệu chỉ mục nhanh: {} (đã có: {})", bc.chi_muc.display(), if bc.co_du_lieu_may { "có" } else { "chưa" }),
        format!("Thư mục ChiMuc cũ trong thư mục cài: {}", co(bc.co_chi_muc_cu)),
        format!(
            "Bản cũ cho riêng người dùng: {}",
            match &bc.ban_cu {
                Some(c) => format!("có ở {} (mục gỡ HKCU: {}, lối tắt: {})", c.thu_muc.display(), co(c.co_khoa_go), c.loi_tat.len()),
                None => "không".into(),
            }
        ),
        format!("Mở thư mục bằng Quản lý tệp (HKCU của tài khoản này) đang: {}", if bc.mo_thu_muc_dang_bat { "bật" } else { "tắt" }),
        format!("Ứng dụng đang mở: {}", if ung_dung_dang_mo(&bc) { "có (chạy thật sẽ báo đóng trước)" } else { "không" }),
    ]);
    if let Some(g) = goi.filter(|_| che_do == CheDo::Cai) {
        let tep = g.giai_nen()?;
        ra.push(format!("Gói có {} tệp: {}", tep.len(), tep.iter().map(|(t, n)| format!("{t} ({} byte)", n.len())).collect::<Vec<_>>().join(", ")));
        ra.push(format!("Dung lượng cần: {}", vi_tri::hien_dung_luong(g.dung_luong_cai())));
    }
    let ke = if che_do == CheDo::Go {
        ra.push(format!("Tuỳ chọn gỡ: giữ cài đặt cá nhân: {}; giữ chỉ mục đã lập: {}", co(!tc_go.xoa_du_lieu), co(tc_go.giu_chi_muc)));
        ke_hoach::ke_hoach_go(&bc, tc_go)
    } else {
        ra.push("Thành phần đã chọn:".into());
        ra.extend(tc_cai.thanh_phan.mo_ta().into_iter().map(|d| format!("  {d}")));
        ra.push(format!(
            "  Mở thư mục bằng Quản lý tệp thay File Explorer: {}",
            match tc_cai.mo_thu_muc {
                Some(true) => "bật",
                Some(false) => "tắt",
                None => "để như đang có",
            }
        ));
        ke_hoach::ke_hoach_cai(&bc, tc_cai)?
    };
    for (i, b) in ke.iter().enumerate() {
        ra.push(format!("{:>2}. {}", i + 1, b.mo_ta()));
    }
    match che_do {
        CheDo::Go => ra.push(format!("Giữ {}: {}", "%LOCALAPPDATA%\\QuanLyTep", if tc_go.xoa_du_lieu { "không (đã chọn xoá)" } else { "có" })),
        _ => ra.push("Sau đó: mở Quản lý tệp bằng quyền thường (nếu chọn).".into()),
    }
    Ok(ra)
}

#[cfg(test)]
mod kiem_thu {
    use super::*;
    use tich_hop::dang_ky::DangKyGia;
    use tich_hop::noi_cai;

    #[test]
    fn muc_go_du_truong() {
        let dk = DangKyGia::default();
        let thu_muc = Path::new(r"C:\Program Files\QuanLyTep");
        ghi_muc_go(&dk, thu_muc, 20_000, &ThanhPhan::MAC_DINH).unwrap();
        let doc = |t: &str| dk.doc_chuoi(KHOA_GO, t).unwrap();
        assert_eq!(doc("DisplayName"), "Quản lý tệp");
        assert_eq!(doc("DisplayVersion"), "1.2.2");
        assert_eq!(doc("UninstallString"), r#""C:\Program Files\QuanLyTep\go_cai_dat.exe" --go"#);
        assert_eq!(doc("QuietUninstallString"), r#""C:\Program Files\QuanLyTep\go_cai_dat.exe" --go --im-lang"#);
        assert_eq!(doc("DisplayIcon"), r"C:\Program Files\QuanLyTep\quanlytep.exe,0");
        assert_eq!(doc("InstallLocation"), thu_muc.display().to_string());
        assert_eq!(doc("InstallDate").len(), 8);
        assert_eq!(dk.doc(KHOA_GO, "EstimatedSize"), Some(GiaTri::so(20_000)));
        assert_eq!(doc("ModifyPath"), r#""C:\Program Files\QuanLyTep\go_cai_dat.exe" --sua"#);
        assert_eq!(doc("Publisher"), "Nguyễn Duy Tùng (duytung.vn)");
        assert_eq!(doc("URLInfoAbout"), "https://duytung.vn");
        assert_eq!(dk.doc(KHOA_GO, "NoModify"), None, "Sửa đổi được");
        assert_eq!(dk.doc(KHOA_GO, "NoRepair"), Some(GiaTri::so(1)));
        assert_eq!(dk.doc(KHOA_GO, GT_CHI_MUC), Some(GiaTri::so(1)));
        assert_eq!(dk.doc(KHOA_GO, GT_LOI_TAT_MAN_HINH), Some(GiaTri::so(0)));
        // Mọi giá trị ghi đều nằm trong danh sách hoàn tác.
        for t in ["DisplayName", "ModifyPath", "NoModify", GT_LOI_TAT_START] {
            assert!(TEN_MUC_GO.contains(&t));
        }
        assert!(noi_cai::la_ban_da_cai(&dk, &thu_muc.join("QUANLYTEP.EXE")));
    }

    #[test]
    fn ghi_thay_de_tep_cu() {
        let thu = std::env::temp_dir().join(format!("bo_cai_ghi_thay_{}", std::process::id()));
        std::fs::create_dir_all(&thu).unwrap();
        let t = thu.join("a.txt");
        std::fs::write(&t, "cũ").unwrap();
        ke_hoach::ghi_thay(&t, "mới".as_bytes()).unwrap();
        assert_eq!(std::fs::read_to_string(&t).unwrap(), "mới");
        assert!(!thu.join("a.txt.moi").exists());
        std::fs::remove_dir_all(&thu).unwrap();
    }
}
