//! Kế hoạch cài, sửa đổi và gỡ: danh sách bước dựng từ các sự thật về máy
//! ([`BoiCanh`]) và tuỳ chọn của người dùng, rồi chạy từng bước ([`thuc_hien`])
//! hoặc chỉ in ra (`--thu-khong-ghi`). Dựng kế hoạch là phần thuần (kiểm thử
//! được, không đụng máy).
//!
//! Cài (quyền quản trị, một lần hỏi UAC lúc mở bộ cài):
//! 1. Kiểm lại nơi cài theo luật ở [`crate::vi_tri`]; dừng chỉ mục nhanh cũ.
//! 2. Nếu chọn Chỉ mục nhanh: `%ProgramData%\QuanLyTep` (từ chối nếu có lối tắt
//!    bên trong; Administrators làm chủ; DACL bảo vệ: Administrators, SYSTEM toàn
//!    quyền, người dùng đã cài chỉ đọc; tệp con chỉ kế thừa).
//! 3. Thư mục cài: ngoài Program Files thì giành quyền làm chủ, đặt DACL chỉ
//!    quản trị ghi, kiểm không có tệp lạ; chép chương trình (tệp cũ giữ bản
//!    `.cu` để hoàn tác), bộ gỡ; kiểm không ai ngoài quản trị ghi được.
//! 4. Lối tắt đã chọn; mục gỡ HKLM (ghi cả các thành phần đã chọn); tác vụ
//!    "QuanLyTep ChiMuc" (nếu chọn).
//! 5. ĐIỂM KHÔNG QUAY LẠI ([`Buoc::DiemKhongQuayLai`]). Trước điểm này: huỷ được,
//!    lỗi thì hoàn tác mọi việc đã làm. Sau điểm này: chạy chỉ mục nhanh, bỏ
//!    thành phần đã bỏ chọn, xoá bản `.cu`, dọn bản cũ cho riêng người dùng,
//!    bật / tắt "Mở thư mục bằng Quản lý tệp" (chạy ứng dụng bằng quyền thường
//!    của người đang đăng nhập, không ghi HKCU từ tiến trình quyền cao), báo
//!    Explorer vẽ lại biểu tượng. Lỗi ở đây chỉ thành lời nhắc.
//!
//! Sửa đổi: như cài nhưng không chép tệp (bộ gỡ không mang gói).
//!
//! Gỡ: dừng chỉ mục nhanh, trả lại cách mở thư mục, xoá tác vụ, lối tắt, mục
//! gỡ, `%ProgramData%\QuanLyTep` (trừ khi chọn giữ chỉ mục), dọn bản cũ, xoá
//! tệp chương trình; `%LOCALAPPDATA%\QuanLyTep` chỉ xoá khi chọn.

use crate::goi::TEP_DUOC_GOI;
use crate::quyen::{self, Lenh};
use crate::vi_tri::{self, LoaiViTri};
use crate::{he_thong, loi_tat, tac_vu, tien_trinh};
use loi::ngon_ngu::tr;
use loi::trf;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tich_hop::dang_ky::{DangKy, GiaTri, REG_DWORD};
use tich_hop::noi_cai::{self, KHOA_GO, TEN_THU_MUC, TEP_CHI_MUC, TEP_GO, TEP_UNG_DUNG, THU_MUC_CHI_MUC};
use tich_hop::{mo_thu_muc, DangKyMay, DangKyThat};

/// Các tệp bản cài cho cả máy có trong thư mục cài (gỡ thì xoá đúng những tệp này).
pub const TEP_CAI: [&str; 6] = [TEP_UNG_DUNG, TEP_CHI_MUC, noi_cai::TEP_CHI_MUC_KIEM, "DOC_TRUOC.txt", "GIAY_PHEP_BEN_THU_BA.txt", TEP_GO];
/// Các tệp bộ cài cũ (cho riêng người dùng) đã đặt.
pub const TEP_CAI_CU: [&str; 4] = [TEP_UNG_DUNG, "DOC_TRUOC.txt", "GIAY_PHEP_BEN_THU_BA.txt", TEP_GO];
const MO_TA_LOI_TAT: &str = "Quản lý tệp: duyệt, tìm và sắp xếp tệp";
/// Chờ chỉ mục nhanh tự lưu và thoát trước khi buộc dừng.
const CHO_DUNG: Duration = Duration::from_secs(10);
/// Chờ ứng dụng (quyền thường) bật / tắt tuỳ chọn mở thư mục.
const CHO_MO_THU_MUC: Duration = Duration::from_secs(20);

/// Tên các giá trị DWORD trong mục gỡ HKLM ghi thành phần đã chọn.
pub const GT_CHI_MUC: &str = "ChiMucNhanh";
pub const GT_LOI_TAT_START: &str = "LoiTatStart";
pub const GT_LOI_TAT_MAN_HINH: &str = "LoiTatManHinh";

/// Các thành phần chọn được khi cài (cho cả máy; ghi lại trong mục gỡ).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThanhPhan {
    /// Chỉ mục nhanh: tác vụ quyền cao chạy lúc người dùng đăng nhập.
    pub chi_muc: bool,
    pub loi_tat_start: bool,
    pub loi_tat_man_hinh: bool,
}

impl ThanhPhan {
    pub const MAC_DINH: ThanhPhan = ThanhPhan { chi_muc: true, loi_tat_start: true, loi_tat_man_hinh: false };

    /// Các dòng mô tả (trang Sẵn sàng cài, `--thu-khong-ghi`).
    pub fn mo_ta(&self) -> Vec<String> {
        let co = |b: bool| if b { tr("yes", "có") } else { tr("no", "không") };
        let (a, b, c) = (co(self.chi_muc), co(self.loi_tat_start), co(self.loi_tat_man_hinh));
        vec![
            trf!("Fast index (task that runs at sign-in): {a}", "Chỉ mục nhanh (tác vụ tự chạy khi đăng nhập): {a}"),
            trf!("Start menu shortcut: {b}", "Lối tắt menu Start: {b}"),
            trf!("Desktop shortcut: {c}", "Lối tắt màn hình nền: {c}"),
        ]
    }
}

fn doc_co(dk: &dyn DangKy, ten: &str) -> Option<bool> {
    dk.doc(KHOA_GO, ten).filter(|g| g.kieu == REG_DWORD && g.du_lieu.len() == 4).map(|g| g.du_lieu.iter().any(|&b| b != 0))
}

/// Bản đang cài cho cả máy (đọc mục gỡ HKLM).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaCai {
    pub thu_muc: PathBuf,
    pub thanh_phan: ThanhPhan,
    /// Mục gỡ chưa ghi lối tắt màn hình nền (bộ cài trước): người gọi tự xét lối tắt.
    pub chua_ghi_man_hinh: bool,
}

impl DaCai {
    /// Đọc từ mục gỡ (`dk` là HKLM). Bộ cài trước chưa ghi thành phần: chỉ mục
    /// nhanh và lối tắt Start là có (bản đó luôn cài hai thứ này).
    pub fn doc(dk: &dyn DangKy) -> Option<DaCai> {
        if !dk.co_khoa(KHOA_GO) {
            return None;
        }
        let thu_muc = noi_cai::noi_da_cai(dk)?;
        let m = ThanhPhan::MAC_DINH;
        Some(DaCai {
            thu_muc,
            thanh_phan: ThanhPhan {
                chi_muc: doc_co(dk, GT_CHI_MUC).unwrap_or(m.chi_muc),
                loi_tat_start: doc_co(dk, GT_LOI_TAT_START).unwrap_or(m.loi_tat_start),
                loi_tat_man_hinh: doc_co(dk, GT_LOI_TAT_MAN_HINH).unwrap_or(false),
            },
            chua_ghi_man_hinh: doc_co(dk, GT_LOI_TAT_MAN_HINH).is_none(),
        })
    }
}

/// Bản cũ cài cho riêng người dùng (bộ cài trước) còn sót trên máy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BanCu {
    pub thu_muc: PathBuf,
    /// Có mục gỡ trong HKCU.
    pub co_khoa_go: bool,
    /// Lối tắt của người dùng (menu Start, màn hình nền) đang trỏ về bản cũ.
    pub loi_tat: Vec<PathBuf>,
}

impl BanCu {
    /// Có dấu vết nào của bản cũ thì trả `Some`.
    pub fn tu(thu_muc: PathBuf, co_tep: bool, co_khoa_go: bool, loi_tat: Vec<PathBuf>) -> Option<BanCu> {
        (co_tep || co_khoa_go || !loi_tat.is_empty()).then_some(BanCu { thu_muc, co_khoa_go, loi_tat })
    }
}

/// Những gì bộ cài cần biết về máy. Chỉ đọc khi dựng.
#[derive(Debug, Clone)]
pub struct BoiCanh {
    /// Thư mục cài (mặc định `%ProgramFiles%\QuanLyTep`).
    pub goc_cai: PathBuf,
    pub loai: LoaiViTri,
    /// `%ProgramData%\QuanLyTep`.
    pub du_lieu_may: PathBuf,
    /// `%ProgramData%\QuanLyTep\ChiMuc`.
    pub chi_muc: PathBuf,
    /// `C:\Windows\System32`.
    pub he_thong: PathBuf,
    /// SID của người dùng đã cài (thẻ quyền của chính bộ cài).
    pub sid: String,
    pub loi_tat_start: PathBuf,
    pub loi_tat_man_hinh: PathBuf,
    pub co_du_lieu_may: bool,
    /// Có thư mục `ChiMuc\` cũ trong thư mục cài (chỉ mục chép tay lúc thử).
    pub co_chi_muc_cu: bool,
    pub mo_thu_muc_dang_bat: bool,
    pub ban_cu: Option<BanCu>,
    /// `%LOCALAPPDATA%\QuanLyTep` nếu có.
    pub du_lieu_ca_nhan: Option<PathBuf>,
    /// Bản đang cài cho cả máy (mục gỡ HKLM), nếu có.
    pub da_cai: Option<DaCai>,
}

impl BoiCanh {
    /// Đọc máy thật (không ghi gì, không cần quyền quản trị). `thu_muc`: nơi
    /// cài người dùng chọn; không có thì lấy nơi của bản đang cài, rồi mặc định.
    pub fn cua_may(thu_muc: Option<&Path>) -> Result<BoiCanh, String> {
        use windows_sys::Win32::UI::Shell::{FOLDERID_CommonPrograms, FOLDERID_Desktop, FOLDERID_Programs, FOLDERID_PublicDesktop};
        let du_lieu_may = noi_cai::thu_muc_du_lieu_may().ok_or(tr("Couldn't find the ProgramData folder.", "Không tìm thấy thư mục ProgramData."))?;
        let sid = he_thong::sid_nguoi_dung().ok_or(tr("Couldn't read the installing account.", "Không đọc được tài khoản đang cài."))?;
        if !quyen::sid_hop_le(&sid) {
            return Err(tr("The installing account has an unexpected SID; stopping.", "Tài khoản đang cài có SID lạ; dừng lại.").into());
        }
        let loi_tat_start = noi_cai::thu_muc_biet(&FOLDERID_CommonPrograms).ok_or(tr("Couldn't find the shared Start menu.", "Không tìm thấy menu Start chung."))?.join(noi_cai::TEN_LOI_TAT);
        let loi_tat_man_hinh = noi_cai::thu_muc_biet(&FOLDERID_PublicDesktop).ok_or(tr("Couldn't find the shared desktop.", "Không tìm thấy màn hình nền chung."))?.join(noi_cai::TEN_LOI_TAT);
        let mut da_cai = DaCai::doc(&DangKyMay);
        if let Some(d) = da_cai.as_mut().filter(|d| d.chua_ghi_man_hinh) {
            let exe = d.thu_muc.join(TEP_UNG_DUNG);
            d.thanh_phan.loi_tat_man_hinh = loi_tat::doc_dich(&loi_tat_man_hinh).is_some_and(|x| noi_cai::cung_duong(&x, &exe));
        }
        let goc_cai = match thu_muc {
            Some(t) => t.to_path_buf(),
            None => match &da_cai {
                Some(d) => d.thu_muc.clone(),
                None => noi_cai::thu_muc_cai().ok_or(tr("Couldn't find the Program Files folder.", "Không tìm thấy thư mục Program Files."))?,
            },
        };
        let ban_cu = noi_cai::thu_muc_cai_cu().and_then(|cu| {
            let co_tep = cu.join(TEP_UNG_DUNG).exists() || cu.join(TEP_GO).exists();
            let co_khoa = DangKyThat.co_khoa(KHOA_GO);
            let exe_cu = cu.join(TEP_UNG_DUNG);
            let loi_tat = [FOLDERID_Programs, FOLDERID_Desktop]
                .iter()
                .filter_map(noi_cai::thu_muc_biet)
                .map(|d| d.join(noi_cai::TEN_LOI_TAT))
                .filter(|l| loi_tat::doc_dich(l).is_some_and(|d| noi_cai::cung_duong(&d, &exe_cu)))
                .collect();
            BanCu::tu(cu, co_tep, co_khoa, loi_tat)
        });
        Ok(BoiCanh {
            loai: vi_tri::loai(&goc_cai, &vi_tri::cac_program_files()),
            chi_muc: du_lieu_may.join(THU_MUC_CHI_MUC),
            co_du_lieu_may: du_lieu_may.exists(),
            co_chi_muc_cu: goc_cai.join(THU_MUC_CHI_MUC).exists(),
            goc_cai,
            du_lieu_may,
            he_thong: he_thong::thu_muc_he_thong(),
            sid,
            loi_tat_start,
            loi_tat_man_hinh,
            mo_thu_muc_dang_bat: mo_thu_muc::dang_bat(&DangKyThat),
            ban_cu,
            du_lieu_ca_nhan: noi_cai::thu_muc_du_lieu().filter(|d| d.exists()),
            da_cai,
        })
    }

    pub fn exe(&self) -> PathBuf {
        self.goc_cai.join(TEP_UNG_DUNG)
    }
}

pub struct TuyChonCai {
    pub thanh_phan: ThanhPhan,
    /// "Mở thư mục bằng Quản lý tệp" cho người đang đăng nhập: `Some(true)` bật,
    /// `Some(false)` tắt, `None` để như đang có.
    pub mo_thu_muc: Option<bool>,
    /// `false`: Sửa đổi (không chép tệp chương trình; bộ gỡ không mang gói).
    pub chep_tep: bool,
}

pub struct TuyChonGo {
    /// Xoá cả `%LOCALAPPDATA%\QuanLyTep` (cài đặt cá nhân, chỉ mục thường, hình xem trước, nhật ký).
    pub xoa_du_lieu: bool,
    /// Giữ `%ProgramData%\QuanLyTep` (chỉ mục nhanh đã lập, chỉ quản trị ghi).
    pub giu_chi_muc: bool,
}

/// Một bước của kế hoạch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Buoc {
    /// Kiểm lại nơi cài theo luật an toàn ([`crate::vi_tri::kiem`]).
    KiemViTri { thu_muc: PathBuf, da_cai: Option<PathBuf> },
    /// Dừng mọi quanlytep_chimuc.exe chạy từ trong thư mục này.
    DungChiMuc { duoi: PathBuf },
    /// Có lối tắt (reparse point) thì dừng cả việc cài / gỡ.
    KiemReparse { thu_muc: PathBuf, chat: bool },
    /// Thư mục cài tự chọn: chỉ được có tệp của Quản lý tệp.
    KiemTepLa { thu_muc: PathBuf },
    TaoThuMuc { thu_muc: PathBuf },
    Lenh { lenh: Lenh, bo_qua_loi: bool },
    DatQuyen { thu_muc: PathBuf, sddl: String },
    XoaThuMuc { thu_muc: PathBuf },
    ChepTep { ten: String, dich: PathBuf },
    ChepBoGo { dich: PathBuf },
    KiemQuyenGhi { duong: PathBuf },
    TaoLoiTat { lnk: PathBuf, dich: PathBuf },
    XoaLoiTat { lnk: PathBuf, dich: PathBuf },
    GhiMucGo { thu_muc: PathBuf, thanh_phan: ThanhPhan },
    /// `may`: HKLM, không thì HKCU.
    XoaKhoa { may: bool, khoa: String },
    GhiTacVu { tep: PathBuf, xml: String },
    DangKyTacVu { lenh: Lenh },
    XoaTep { tep: PathBuf },
    /// Xoá các tệp có tên trong `ten` (bộ gỡ đang chạy thì hẹn xoá), rồi thư mục nếu rỗng.
    XoaTepChuongTrinh { thu_muc: PathBuf, ten: Vec<String> },
    /// Từ đây không huỷ, không hoàn tác; lỗi chỉ thành lời nhắc.
    DiemKhongQuayLai,
    /// Xoá các bản `.cu` (tệp cũ giữ để hoàn tác).
    XoaSaoLuu { thu_muc: PathBuf },
    /// Trả lại cách mở thư mục trong HKCU của chính tiến trình này (bộ cài cũ
    /// cho riêng người dùng; dự phòng khi gỡ). Chỉ trả lại theo bản sao lưu có sẵn.
    TatMoThuMuc,
    /// Bật / tắt "Mở thư mục bằng Quản lý tệp" cho người đang đăng nhập: chạy
    /// `quanlytep.exe --dat-mo-thu-muc bat|tat` bằng quyền thường của người đó.
    DatMoThuMucNguoiDung { exe: PathBuf, bat: bool },
    /// Báo Explorer vẽ lại biểu tượng (lối tắt, tệp chạy), liên kết tệp.
    BaoWindows { duong: Vec<PathBuf> },
}

impl Buoc {
    /// Một dòng mô tả (cửa sổ bộ cài và `--thu-khong-ghi`).
    pub fn mo_ta(&self) -> String {
        let d = |p: &Path| p.display().to_string();
        match self {
            Buoc::KiemViTri { thu_muc, .. } => {
                let t = d(thu_muc);
                trf!(
                    "Check install location {t}: NTFS hard drive, parent folder changeable only by administrators, folder new / empty or an existing installation",
                    "Kiểm nơi cài {t}: ổ cứng NTFS, thư mục cha chỉ quản trị đổi được, thư mục mới / trống hoặc là bản đã cài"
                )
            }
            Buoc::DungChiMuc { duoi } => {
                let t = d(duoi);
                trf!("Stop the fast index running from {t} (WM_CLOSE, wait 10 seconds, then force stop)", "Dừng chỉ mục nhanh đang chạy từ {t} (WM_CLOSE, chờ 10 giây, rồi buộc dừng)")
            }
            Buoc::KiemReparse { thu_muc, chat } => {
                let t = d(thu_muc);
                let lan = if *chat { tr(" again", " lần nữa") } else { "" };
                trf!("Check {t}{lan}: stop if it contains a link (reparse point)", "Kiểm {t}{lan}: có lối tắt (reparse point) bên trong thì dừng lại")
            }
            Buoc::KiemTepLa { thu_muc } => {
                let t = d(thu_muc);
                trf!("Check {t}: only AI File Manager files, no unknown files", "Kiểm {t}: chỉ có tệp của Quản lý tệp, không có tệp lạ")
            }
            Buoc::TaoThuMuc { thu_muc } => {
                let t = d(thu_muc);
                trf!("Create folder {t} (if it doesn't exist)", "Tạo thư mục {t} (nếu chưa có)")
            }
            Buoc::Lenh { lenh, .. } => {
                let l = lenh.hien();
                trf!("Run {l}", "Chạy {l}")
            }
            Buoc::DatQuyen { thu_muc, sddl } => {
                let t = d(thu_muc);
                trf!("Set permissions on {t}: {sddl}", "Đặt quyền {t}: {sddl}")
            }
            Buoc::XoaThuMuc { thu_muc } => {
                let t = d(thu_muc);
                trf!("Delete folder {t}", "Xoá thư mục {t}")
            }
            Buoc::ChepTep { ten, dich } => {
                let t = d(dich);
                trf!("Copy {ten} to {t} (old file kept as .cu until done)", "Chép {ten} vào {t} (tệp cũ giữ bản .cu tới khi xong)")
            }
            Buoc::ChepBoGo { dich } => {
                let t = d(dich);
                trf!("Copy the uninstaller to {t}", "Chép bộ gỡ vào {t}")
            }
            Buoc::KiemQuyenGhi { duong } => {
                let t = d(duong);
                trf!(
                    "Check {t}: owner and write access belong only to Administrators, SYSTEM, TrustedInstaller",
                    "Kiểm {t}: chủ sở hữu và quyền ghi chỉ thuộc Administrators, SYSTEM, TrustedInstaller"
                )
            }
            Buoc::TaoLoiTat { lnk, dich } => {
                let (l, t) = (d(lnk), d(dich));
                trf!("Create shortcut {l} -> {t} (icon {t},0)", "Tạo lối tắt {l} -> {t} (biểu tượng {t},0)")
            }
            Buoc::XoaLoiTat { lnk, dich } => {
                let (l, t) = (d(lnk), d(dich));
                trf!("Delete shortcut {l} (only if it points to {t})", "Xoá lối tắt {l} (chỉ khi trỏ về {t})")
            }
            Buoc::GhiMucGo { thu_muc, thanh_phan: t } => {
                let go = d(&thu_muc.join(TEP_GO));
                let (a, b, c) = (u8::from(t.chi_muc), u8::from(t.loi_tat_start), u8::from(t.loi_tat_man_hinh));
                trf!(
                    "Write uninstall entry HKLM\\{KHOA_GO} (UninstallString, QuietUninstallString, ModifyPath -> {go}; {GT_CHI_MUC}={a}, {GT_LOI_TAT_START}={b}, {GT_LOI_TAT_MAN_HINH}={c})",
                    "Ghi mục gỡ HKLM\\{KHOA_GO} (UninstallString, QuietUninstallString, ModifyPath -> {go}; {GT_CHI_MUC}={a}, {GT_LOI_TAT_START}={b}, {GT_LOI_TAT_MAN_HINH}={c})"
                )
            }
            Buoc::XoaKhoa { may, khoa } => {
                let goc = if *may { "HKLM" } else { "HKCU" };
                trf!("Delete key {goc}\\{khoa}", "Xoá khoá {goc}\\{khoa}")
            }
            Buoc::GhiTacVu { tep, .. } => {
                let (ten, t) = (noi_cai::TEN_TAC_VU, d(tep));
                trf!("Write the definition of task \"{ten}\" (XML UTF-16) to {t}", "Ghi nội dung tác vụ \"{ten}\" (XML UTF-16) vào {t}")
            }
            Buoc::DangKyTacVu { lenh } => {
                let l = lenh.hien();
                trf!("Register task: {l}", "Đăng ký tác vụ: {l}")
            }
            Buoc::XoaTep { tep } => {
                let t = d(tep);
                trf!("Delete {t}", "Xoá {t}")
            }
            Buoc::XoaTepChuongTrinh { thu_muc, ten } => {
                let (ds, t) = (ten.join(", "), d(thu_muc));
                trf!("Delete {ds} in {t}, then the folder if empty", "Xoá {ds} trong {t} rồi thư mục nếu rỗng")
            }
            Buoc::DiemKhongQuayLai => tr(
                "— Point of no return: before this, canceling works and errors are undone; from here on, errors only become notes —",
                "— Điểm không quay lại: trước đây huỷ được và lỗi thì hoàn tác; từ đây lỗi chỉ thành lời nhắc —",
            )
            .into(),
            Buoc::XoaSaoLuu { thu_muc } => {
                let t = d(thu_muc);
                trf!("Delete the .cu copies in {t}", "Xoá các bản .cu trong {t}")
            }
            Buoc::TatMoThuMuc => tr(
                "Restore how folders open in HKCU of the account running setup (only if a backup exists there)",
                "Trả lại cách mở thư mục trong HKCU của tài khoản chạy bộ cài (chỉ khi có bản sao lưu ở đó)",
            )
            .into(),
            Buoc::DatMoThuMucNguoiDung { exe, bat } => {
                let viec = if *bat { tr("Turn on", "Bật") } else { tr("Turn off", "Tắt") };
                let (e, co) = (d(exe), if *bat { "bat" } else { "tat" });
                trf!(
                    "{viec} \"Open folders with AI File Manager\" for the signed-in user: run \"{e}\" --dat-mo-thu-muc {co} with normal rights (setup doesn't write HKCU)",
                    "{viec} \"Mở thư mục bằng Quản lý tệp\" cho người đang đăng nhập: chạy \"{e}\" --dat-mo-thu-muc {co} bằng quyền thường (không ghi HKCU từ bộ cài)"
                )
            }
            Buoc::BaoWindows { duong } => {
                let ds = if duong.is_empty() { String::new() } else { format!(" ({})", duong.iter().map(|p| d(p)).collect::<Vec<_>>().join(", ")) };
                trf!("Tell Explorer to redraw icons{ds}", "Báo Explorer vẽ lại biểu tượng{ds}")
            }
        }
    }
}

/// Các bước dọn bản cũ cài cho riêng người dùng.
fn buoc_don_ban_cu(cu: &BanCu) -> Vec<Buoc> {
    let exe_cu = cu.thu_muc.join(TEP_UNG_DUNG);
    let mut v = vec![Buoc::TatMoThuMuc];
    for l in &cu.loi_tat {
        v.push(Buoc::XoaLoiTat { lnk: l.clone(), dich: exe_cu.clone() });
    }
    v.push(Buoc::XoaTepChuongTrinh { thu_muc: cu.thu_muc.clone(), ten: TEP_CAI_CU.iter().map(|s| s.to_string()).collect() });
    if cu.co_khoa_go {
        v.push(Buoc::XoaKhoa { may: false, khoa: KHOA_GO.into() });
    }
    v
}

/// Xoá `%ProgramData%\QuanLyTep` (chỉ mục có tên tệp thật): giành quyền trước
/// (phòng tệp quyền hỏng), không đi theo lối tắt.
fn buoc_xoa_du_lieu_may(bc: &BoiCanh) -> Vec<Buoc> {
    vec![
        Buoc::KiemReparse { thu_muc: bc.du_lieu_may.clone(), chat: false },
        Buoc::Lenh { lenh: quyen::lenh_gianh_quyen(&bc.he_thong, &bc.du_lieu_may), bo_qua_loi: true },
        Buoc::Lenh { lenh: quyen::lenh_dat_lai_con(&bc.he_thong, &bc.du_lieu_may), bo_qua_loi: true },
        Buoc::XoaThuMuc { thu_muc: bc.du_lieu_may.clone() },
    ]
}

/// Kế hoạch cài (mới, cài lại / cập nhật tại chỗ) hoặc sửa đổi (`chep_tep = false`).
pub fn ke_hoach_cai(bc: &BoiCanh, tc: &TuyChonCai) -> Result<Vec<Buoc>, String> {
    let exe = bc.exe();
    let tp = tc.thanh_phan;
    let goc = &bc.goc_cai;
    let mut v = vec![
        Buoc::KiemViTri { thu_muc: goc.clone(), da_cai: bc.da_cai.as_ref().map(|d| d.thu_muc.clone()) },
        Buoc::DungChiMuc { duoi: goc.clone() },
    ];
    // Dữ liệu chỉ mục nhanh (chỉ quản trị ghi).
    if tp.chi_muc {
        let sddl = quyen::sddl_thu_muc(&bc.sid)?;
        v.extend([
            Buoc::KiemReparse { thu_muc: bc.du_lieu_may.clone(), chat: false },
            Buoc::TaoThuMuc { thu_muc: bc.du_lieu_may.clone() },
            Buoc::TaoThuMuc { thu_muc: bc.chi_muc.clone() },
            Buoc::Lenh { lenh: quyen::lenh_gianh_quyen(&bc.he_thong, &bc.du_lieu_may), bo_qua_loi: true },
            Buoc::DatQuyen { thu_muc: bc.du_lieu_may.clone(), sddl: sddl.clone() },
            Buoc::DatQuyen { thu_muc: bc.chi_muc.clone(), sddl },
            Buoc::Lenh { lenh: quyen::lenh_dat_lai_con(&bc.he_thong, &bc.chi_muc), bo_qua_loi: true },
            Buoc::KiemReparse { thu_muc: bc.du_lieu_may.clone(), chat: true },
        ]);
    }
    // Thư mục cài và tệp chương trình.
    if tc.chep_tep {
        v.push(Buoc::TaoThuMuc { thu_muc: goc.clone() });
        if bc.loai == LoaiViTri::TuChon {
            v.extend([
                Buoc::KiemReparse { thu_muc: goc.clone(), chat: false },
                Buoc::Lenh { lenh: quyen::lenh_gianh_quyen(&bc.he_thong, goc), bo_qua_loi: true },
                Buoc::DatQuyen { thu_muc: goc.clone(), sddl: quyen::sddl_chuong_trinh() },
                Buoc::Lenh { lenh: quyen::lenh_dat_lai_con(&bc.he_thong, goc), bo_qua_loi: true },
                Buoc::KiemReparse { thu_muc: goc.clone(), chat: true },
                Buoc::KiemTepLa { thu_muc: goc.clone() },
            ]);
        }
        for ten in TEP_DUOC_GOI {
            v.push(Buoc::ChepTep { ten: ten.to_string(), dich: goc.join(ten) });
        }
        v.push(Buoc::ChepBoGo { dich: goc.join(TEP_GO) });
    }
    v.push(Buoc::KiemQuyenGhi { duong: goc.clone() });
    v.push(Buoc::KiemQuyenGhi { duong: goc.join(TEP_CHI_MUC) });
    if tp.loi_tat_start {
        v.push(Buoc::TaoLoiTat { lnk: bc.loi_tat_start.clone(), dich: exe.clone() });
    }
    if tp.loi_tat_man_hinh {
        v.push(Buoc::TaoLoiTat { lnk: bc.loi_tat_man_hinh.clone(), dich: exe.clone() });
    }
    v.push(Buoc::GhiMucGo { thu_muc: goc.clone(), thanh_phan: tp });
    if tp.chi_muc {
        let tep_xml = bc.du_lieu_may.join(tac_vu::TEP_XML);
        let xml = tac_vu::xml(&bc.sid, &goc.join(TEP_CHI_MUC), &bc.chi_muc)?;
        v.push(Buoc::GhiTacVu { tep: tep_xml.clone(), xml });
        v.push(Buoc::DangKyTacVu { lenh: tac_vu::lenh_dang_ky(&bc.he_thong, &tep_xml) });
        v.push(Buoc::XoaTep { tep: tep_xml });
    }

    v.push(Buoc::DiemKhongQuayLai);
    if tp.chi_muc {
        v.push(Buoc::Lenh { lenh: tac_vu::lenh_chay(&bc.he_thong), bo_qua_loi: true });
    } else {
        if bc.da_cai.is_some() || bc.co_du_lieu_may {
            v.push(Buoc::Lenh { lenh: tac_vu::lenh_xoa(&bc.he_thong), bo_qua_loi: true });
        }
        if bc.co_du_lieu_may {
            v.extend(buoc_xoa_du_lieu_may(bc));
        }
    }
    // Bỏ chọn lối tắt: xoá (chỉ lối tắt trỏ về ứng dụng).
    if !tp.loi_tat_start {
        v.push(Buoc::XoaLoiTat { lnk: bc.loi_tat_start.clone(), dich: exe.clone() });
    }
    if !tp.loi_tat_man_hinh {
        v.push(Buoc::XoaLoiTat { lnk: bc.loi_tat_man_hinh.clone(), dich: exe.clone() });
    }
    if bc.co_chi_muc_cu {
        v.push(Buoc::XoaThuMuc { thu_muc: goc.join(THU_MUC_CHI_MUC) });
    }
    if tc.chep_tep {
        v.push(Buoc::XoaSaoLuu { thu_muc: goc.clone() });
    }
    if let Some(cu) = &bc.ban_cu {
        v.extend(buoc_don_ban_cu(cu));
    }
    match tc.mo_thu_muc {
        Some(true) => v.push(Buoc::DatMoThuMucNguoiDung { exe: exe.clone(), bat: true }),
        Some(false) if bc.da_cai.is_some() || bc.mo_thu_muc_dang_bat => v.push(Buoc::DatMoThuMucNguoiDung { exe: exe.clone(), bat: false }),
        _ => {}
    }
    let mut ve = vec![exe];
    if tp.loi_tat_start {
        ve.push(bc.loi_tat_start.clone());
    }
    if tp.loi_tat_man_hinh {
        ve.push(bc.loi_tat_man_hinh.clone());
    }
    v.push(Buoc::BaoWindows { duong: ve });
    Ok(v)
}

/// Kế hoạch gỡ.
pub fn ke_hoach_go(bc: &BoiCanh, tc: &TuyChonGo) -> Vec<Buoc> {
    let exe = bc.exe();
    let mut v = vec![
        Buoc::DungChiMuc { duoi: bc.goc_cai.clone() },
        Buoc::DatMoThuMucNguoiDung { exe: exe.clone(), bat: false },
        Buoc::Lenh { lenh: tac_vu::lenh_xoa(&bc.he_thong), bo_qua_loi: true },
        Buoc::TatMoThuMuc,
        Buoc::XoaLoiTat { lnk: bc.loi_tat_start.clone(), dich: exe.clone() },
        Buoc::XoaLoiTat { lnk: bc.loi_tat_man_hinh.clone(), dich: exe },
        Buoc::XoaKhoa { may: true, khoa: KHOA_GO.into() },
    ];
    if bc.co_du_lieu_may && !tc.giu_chi_muc {
        v.extend(buoc_xoa_du_lieu_may(bc));
    }
    if let Some(cu) = &bc.ban_cu {
        v.extend(buoc_don_ban_cu(cu));
    }
    if bc.co_chi_muc_cu {
        v.push(Buoc::XoaThuMuc { thu_muc: bc.goc_cai.join(THU_MUC_CHI_MUC) });
    }
    v.push(Buoc::XoaTepChuongTrinh { thu_muc: bc.goc_cai.clone(), ten: TEP_CAI.iter().map(|s| s.to_string()).collect() });
    if tc.xoa_du_lieu {
        if let Some(d) = &bc.du_lieu_ca_nhan {
            v.push(Buoc::XoaThuMuc { thu_muc: d.clone() });
        }
    }
    v.push(Buoc::BaoWindows { duong: vec![] });
    v
}

/// Chỉ xoá cả cây với thư mục tên QuanLyTep, hoặc ChiMuc nằm trong QuanLyTep
/// (phòng khi kế hoạch bị dựng sai).
pub fn duoc_xoa_ca_cay(p: &Path) -> bool {
    let ten = |q: &Path| q.file_name().map(|t| t.to_string_lossy().to_lowercase());
    let la_goc = |q: &Path| ten(q).as_deref() == Some(&TEN_THU_MUC.to_lowercase()) && q.parent().is_some_and(|c| c.parent().is_some());
    la_goc(p) || (ten(p).as_deref() == Some(&THU_MUC_CHI_MUC.to_lowercase()) && p.parent().is_some_and(la_goc))
}

/// Việc cần làm để hoàn tác một bước đã chạy (trước điểm không quay lại).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hoan {
    /// Thư mục mình vừa tạo: xoá nếu rỗng.
    XoaThuMucRong(PathBuf),
    /// Tệp vừa ghi: trả bản `.cu` về chỗ cũ, hoặc xoá nếu trước đó chưa có.
    TraTep { dich: PathBuf, sao_luu: Option<PathBuf> },
    XoaTep(PathBuf),
    XoaLoiTat { lnk: PathBuf, dich: PathBuf },
    /// Mục gỡ: `None` là trước đó chưa có khoá; `Some` là giá trị cũ từng tên.
    TraMucGo(Option<Vec<(String, Option<GiaTri>)>>),
    XoaTacVu,
    ChayLaiChiMuc,
}

/// Những gì việc chạy cần ngoài kế hoạch, và những gì nó ghi nhận lại.
#[derive(Default)]
pub struct ThucThi<'a> {
    /// Tệp trong gói (tên, nội dung) và bộ gỡ (khi cài).
    pub tep: &'a [(String, Vec<u8>)],
    pub ban_go: &'a [u8],
    /// `C:\Windows\System32` (lệnh hoàn tác).
    pub he_thong: PathBuf,
    /// Tác vụ đã có từ bản cài trước (hoàn tác thì không xoá).
    pub co_tac_vu_cu: bool,
    /// Bộ gỡ đang chạy từ thư mục sắp xoá: hẹn xoá sau khi thoát.
    pub hen_xoa: Option<PathBuf>,
    pub da_tra_mo_thu_muc: bool,
    pub da_xoa: Vec<PathBuf>,
    /// Đã qua điểm không quay lại (không ghi việc hoàn tác nữa).
    pub da_qua_diem: bool,
    /// Lời nhắc (việc phụ không làm được nhưng không hỏng bản cài).
    pub canh_bao: Vec<String>,
    #[doc(hidden)]
    pub hoan: Vec<Hoan>,
}

impl ThucThi<'_> {
    fn ghi_hoan(&mut self, h: Hoan) {
        if !self.da_qua_diem {
            self.hoan.push(h);
        }
    }

    /// Còn việc để hoàn tác không.
    pub fn co_viec_hoan(&self) -> bool {
        !self.hoan.is_empty()
    }
}

/// Ghi tệp qua tên tạm rồi đổi tên đè lên (tệp cũ đang chạy thì báo, không để dở).
pub fn ghi_thay(dich: &Path, noi_dung: &[u8]) -> Result<(), String> {
    let ten = dich.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
    let tam = dich.with_file_name(format!("{ten}.moi"));
    std::fs::write(&tam, noi_dung).map_err(|e| trf!("Couldn't write {ten}: {e}", "Không ghi được {ten}: {e}"))?;
    if let Err(e) = std::fs::rename(&tam, dich) {
        let _ = std::fs::remove_file(&tam);
        return Err(if e.kind() == std::io::ErrorKind::PermissionDenied {
            trf!("Couldn't replace {ten}: the file is in use. Close AI File Manager and try again.", "Không thay được {ten}: tệp đang được dùng. Đóng Quản lý tệp rồi thử lại.")
        } else {
            trf!("Couldn't replace {ten}: {e}", "Không thay được {ten}: {e}")
        });
    }
    Ok(())
}

/// Bản lưu `<tên>.cu` cạnh tệp.
fn ten_sao_luu(dich: &Path) -> PathBuf {
    let ten = dich.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
    dich.with_file_name(format!("{ten}.cu"))
}

/// Ghi tệp, giữ bản cũ (nếu có) thành `.cu` để hoàn tác.
fn ghi_co_sao_luu(dich: &Path, noi_dung: &[u8], tt: &mut ThucThi) -> Result<(), String> {
    if !tt.da_qua_diem && dich.is_file() {
        let cu = ten_sao_luu(dich);
        std::fs::copy(dich, &cu).map_err(|e| {
            let d = dich.display();
            trf!("Couldn't keep the old copy of {d}: {e}", "Không giữ được bản cũ của {d}: {e}")
        })?;
        tt.ghi_hoan(Hoan::TraTep { dich: dich.to_path_buf(), sao_luu: Some(cu) });
    } else {
        tt.ghi_hoan(Hoan::TraTep { dich: dich.to_path_buf(), sao_luu: None });
    }
    ghi_thay(dich, noi_dung)
}

fn chay_lenh(lenh: &Lenh) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let ra = std::process::Command::new(&lenh.exe)
        .args(&lenh.tham_so)
        .current_dir(lenh.exe.parent().unwrap_or(Path::new("C:\\")))
        .stdin(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| {
            let x = lenh.exe.display();
            trf!("Couldn't run {x}: {e}", "Không chạy được {x}: {e}")
        })?;
    if ra.status.success() {
        return Ok(());
    }
    let chu = String::from_utf8_lossy(if ra.stderr.is_empty() { &ra.stdout } else { &ra.stderr }).trim().lines().last().unwrap_or("").to_string();
    let ten = lenh.exe.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
    let (ma, them) = (ra.status.code().unwrap_or(-1), if chu.is_empty() { String::new() } else { format!(": {chu}") });
    Err(trf!("{ten} reported an error (code {ma}){them}", "{ten} báo lỗi (mã {ma}){them}"))
}

/// Chạy `exe` với tham số bằng quyền thường của người đang đăng nhập, chờ xong.
/// Trả mã thoát.
fn chay_quyen_thuong(exe: &Path, tham_so: &[&str], cho: Duration) -> Result<u32, String> {
    let thu_muc = exe.parent().unwrap_or(Path::new("C:\\"));
    if he_thong::la_quan_tri() {
        he_thong::chay_khong_nang_quyen(exe, tham_so, thu_muc, Some(cho))?.ok_or_else(|| tr("didn't finish in time", "không xong trong thời gian chờ").to_string())
    } else {
        let st = std::process::Command::new(exe).args(tham_so).current_dir(thu_muc).status().map_err(|e| e.to_string())?;
        Ok(st.code().unwrap_or(1) as u32)
    }
}

/// Chạy một bước.
pub fn thuc_hien(b: &Buoc, tt: &mut ThucThi) -> Result<(), String> {
    match b {
        Buoc::KiemViTri { thu_muc, da_cai } => {
            vi_tri::kiem(thu_muc, da_cai.as_deref()).map_err(|e| trf!("Stopped: {e}", "Dừng lại: {e}"))?;
        }
        Buoc::DungChiMuc { duoi } => {
            let dang = tien_trinh::dang_chay_duoi(duoi, &[TEP_CHI_MUC]);
            for pid in &dang {
                tien_trinh::dung(*pid, CHO_DUNG)?;
            }
            if !dang.is_empty() {
                tt.ghi_hoan(Hoan::ChayLaiChiMuc);
            }
            if !tien_trinh::dang_chay_duoi(duoi, &[TEP_CHI_MUC]).is_empty() {
                return Err(tr("The fast index is still running; restart the PC and run setup again.", "Chỉ mục nhanh vẫn đang chạy; khởi động lại máy rồi chạy lại bộ cài.").into());
            }
        }
        Buoc::KiemReparse { thu_muc, chat } => {
            if let Some(p) = he_thong::tim_reparse(thu_muc, *chat)? {
                let (t, o) = (thu_muc.display(), p.display());
                return Err(trf!(
                    "Stopped: {t} contains a link (reparse point) at {o}, which isn't safe. Check or delete that folder and run setup again.",
                    "Dừng lại: {t} có lối tắt (reparse point) ở {o}, không an toàn. Kiểm tra hoặc xoá thư mục đó rồi chạy lại."
                ));
            }
        }
        Buoc::KiemTepLa { thu_muc } => {
            let ds = std::fs::read_dir(thu_muc).map_err(|e| {
                let t = thu_muc.display();
                trf!("Couldn't read {t}: {e}", "Không đọc được {t}: {e}")
            })?;
            for m in ds.filter_map(|m| m.ok()) {
                let ten = m.file_name().to_string_lossy().into_owned();
                if !vi_tri::la_muc_cua_minh(&ten) {
                    let t = thu_muc.display();
                    return Err(trf!("Stopped: {t} contains an unknown file “{ten}”. Choose an empty folder, or delete that file and run setup again.", "Dừng lại: {t} có tệp lạ «{ten}». Chọn thư mục trống, hoặc xoá tệp đó rồi chạy lại."));
                }
            }
        }
        Buoc::TaoThuMuc { thu_muc } => {
            let mut moi: Vec<PathBuf> = thu_muc.ancestors().take_while(|a| !a.as_os_str().is_empty() && !a.exists()).map(Path::to_path_buf).collect();
            std::fs::create_dir_all(thu_muc).map_err(|e| {
                let t = thu_muc.display();
                trf!("Couldn't create {t}: {e}", "Không tạo được {t}: {e}")
            })?;
            moi.reverse();
            for m in moi {
                tt.ghi_hoan(Hoan::XoaThuMucRong(m));
            }
        }
        Buoc::Lenh { lenh, bo_qua_loi } => {
            if let Err(e) = chay_lenh(lenh) {
                if !bo_qua_loi {
                    return Err(e);
                }
            }
        }
        Buoc::DatQuyen { thu_muc, sddl } => he_thong::dat_quyen_sddl(thu_muc, sddl)?,
        Buoc::XoaThuMuc { thu_muc } => {
            if !duoc_xoa_ca_cay(thu_muc) {
                let t = thu_muc.display();
                return Err(trf!("Not deleting {t}: it isn't an AI File Manager folder.", "Không xoá {t}: không phải thư mục của Quản lý tệp."));
            }
            match std::fs::remove_dir_all(thu_muc) {
                Ok(()) => tt.da_xoa.push(thu_muc.clone()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => {
                    let t = thu_muc.display();
                    return Err(trf!("Couldn't delete all of {t}: {e}", "Không xoá hết {t}: {e}"));
                }
            }
        }
        Buoc::ChepTep { ten, dich } => {
            let tep = tt.tep;
            let (_, noi_dung) = tep.iter().find(|(t, _)| t == ten).ok_or_else(|| trf!("The setup file is missing {ten}. Download the setup file again.", "Tệp cài thiếu {ten}. Tải lại tệp cài."))?;
            ghi_co_sao_luu(dich, noi_dung, tt)?;
        }
        Buoc::ChepBoGo { dich } => {
            let ban_go = tt.ban_go;
            ghi_co_sao_luu(dich, ban_go, tt)?;
        }
        Buoc::KiemQuyenGhi { duong } => {
            let (chu, ace) = he_thong::bao_mat(duong)?;
            if !quyen::sid_tin_duoc(&chu) {
                let d = duong.display();
                return Err(trf!("Stopped: {d} is owned by a standard account ({chu}), which isn't safe for the elevated index.", "Dừng lại: {d} thuộc tài khoản thường ({chu}), không an toàn cho chỉ mục quyền cao."));
            }
            let la = quyen::quyen_ghi_la(&ace);
            if !la.is_empty() {
                let (d, ds) = (duong.display(), la.join(", "));
                return Err(trf!("Stopped: {d} is still writable by standard accounts ({ds}), which isn't safe for the elevated index.", "Dừng lại: {d} còn quyền ghi cho tài khoản thường ({ds}), không an toàn cho chỉ mục quyền cao."));
            }
        }
        Buoc::TaoLoiTat { lnk, dich } => {
            let co = lnk.exists();
            loi_tat::tao(lnk, dich, MO_TA_LOI_TAT)?;
            if !co {
                tt.ghi_hoan(Hoan::XoaLoiTat { lnk: lnk.clone(), dich: dich.clone() });
            }
        }
        Buoc::XoaLoiTat { lnk, dich } => {
            loi_tat::xoa_neu_tro_toi(lnk, dich)?;
        }
        Buoc::GhiMucGo { thu_muc, thanh_phan } => {
            let cu = DangKyMay.co_khoa(KHOA_GO).then(|| crate::viec::TEN_MUC_GO.iter().map(|t| (t.to_string(), DangKyMay.doc(KHOA_GO, t))).collect());
            tt.ghi_hoan(Hoan::TraMucGo(cu));
            let kb = TEP_CAI.iter().filter_map(|t| std::fs::metadata(thu_muc.join(t)).ok()).map(|m| m.len()).sum::<u64>() / 1024;
            crate::viec::ghi_muc_go(&DangKyMay, thu_muc, kb as u32, thanh_phan)?;
        }
        Buoc::XoaKhoa { may, khoa } => {
            if *may {
                DangKyMay.xoa_cay(khoa)?
            } else {
                DangKyThat.xoa_cay(khoa)?
            }
        }
        Buoc::GhiTacVu { tep, xml } => {
            tt.ghi_hoan(Hoan::XoaTep(tep.clone()));
            std::fs::write(tep, tac_vu::ma_hoa(xml)).map_err(|e| trf!("Couldn't write the task definition: {e}", "Không ghi được nội dung tác vụ: {e}"))?
        }
        Buoc::DangKyTacVu { lenh } => {
            chay_lenh(lenh)?;
            if !tt.co_tac_vu_cu {
                tt.ghi_hoan(Hoan::XoaTacVu);
            }
        }
        Buoc::XoaTep { tep } => {
            if let Err(e) = std::fs::remove_file(tep) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    let t = tep.display();
                    return Err(trf!("Couldn't delete {t}: {e}", "Không xoá được {t}: {e}"));
                }
            }
        }
        Buoc::XoaTepChuongTrinh { thu_muc, ten } => {
            let chinh_minh = std::env::current_exe().ok();
            let mut con_minh = false;
            for t in ten {
                let tep = thu_muc.join(t);
                for p in [tep.clone(), tep.with_file_name(format!("{t}.moi")), tep.with_file_name(format!("{t}.cu"))] {
                    if !p.exists() {
                        continue;
                    }
                    if chinh_minh.as_deref().is_some_and(|c| noi_cai::cung_duong(c, &p)) {
                        con_minh = true;
                        continue;
                    }
                    std::fs::remove_file(&p).map_err(|e| {
                        let t = p.display();
                        trf!("Couldn't delete {t}: {e}", "Không xoá được {t}: {e}")
                    })?;
                }
            }
            if con_minh {
                tt.hen_xoa = Some(thu_muc.clone());
            } else if std::fs::remove_dir(thu_muc).is_ok() {
                // Còn tệp người dùng tự để vào thì giữ thư mục.
                tt.da_xoa.push(thu_muc.clone());
            }
        }
        Buoc::DiemKhongQuayLai => tt.da_qua_diem = true,
        Buoc::XoaSaoLuu { thu_muc } => {
            for t in TEP_CAI {
                let p = ten_sao_luu(&thu_muc.join(t));
                if let Err(e) = std::fs::remove_file(&p) {
                    if e.kind() != std::io::ErrorKind::NotFound {
                        let t = p.display();
                        return Err(trf!("Couldn't delete the old copy {t}: {e}", "Không xoá được bản cũ {t}: {e}"));
                    }
                }
            }
        }
        Buoc::TatMoThuMuc => {
            if mo_thu_muc::tat(&DangKyThat)? {
                mo_thu_muc::bao_windows();
                tt.da_tra_mo_thu_muc = true;
            }
        }
        Buoc::DatMoThuMucNguoiDung { exe, bat } => {
            let viec = if *bat { "bật" } else { "tắt" };
            // English verb for the same messages.
            // Động từ tiếng Anh cho cùng các câu báo.
            let viec_en = if *bat { "turn on" } else { "turn off" };
            if !exe.is_file() {
                let x = exe.display();
                return Err(trf!("Couldn't {viec_en} “Open folders with AI File Manager”: {x} not found.", "Chưa {viec} được «Mở thư mục bằng Quản lý tệp»: không thấy {x}."));
            }
            let dang_bat = mo_thu_muc::dang_bat(&DangKyThat);
            match chay_quyen_thuong(exe, &["--dat-mo-thu-muc", if *bat { "bat" } else { "tat" }], CHO_MO_THU_MUC) {
                Ok(0) => {
                    if !*bat && dang_bat {
                        tt.da_tra_mo_thu_muc = true;
                    }
                }
                Ok(ma) => {
                    return Err(trf!(
                        "Couldn't {viec_en} “Open folders with AI File Manager” (the app returned code {ma}); {viec_en} it again in the app's Settings › Window.",
                        "Chưa {viec} được «Mở thư mục bằng Quản lý tệp» (ứng dụng báo mã {ma}); {viec} lại trong Cài đặt › Cửa sổ của ứng dụng."
                    ))
                }
                Err(e) => {
                    return Err(trf!(
                        "Couldn't {viec_en} “Open folders with AI File Manager” ({e}); {viec_en} it again in the app's Settings › Window.",
                        "Chưa {viec} được «Mở thư mục bằng Quản lý tệp» ({e}); {viec} lại trong Cài đặt › Cửa sổ của ứng dụng."
                    ))
                }
            }
        }
        Buoc::BaoWindows { duong } => {
            let co: Vec<PathBuf> = duong.iter().filter(|p| p.exists()).cloned().collect();
            he_thong::bao_doi_bieu_tuong(&co);
        }
    }
    Ok(())
}

/// Hoàn tác mọi bước đã ghi (ngược thứ tự). Trả các việc không hoàn tác được.
pub fn hoan_lai(tt: &mut ThucThi) -> Vec<String> {
    let mut loi = Vec::new();
    let he_thong = if tt.he_thong.as_os_str().is_empty() { he_thong::thu_muc_he_thong() } else { tt.he_thong.clone() };
    while let Some(h) = tt.hoan.pop() {
        let kq: Result<(), String> = match &h {
            Hoan::XoaThuMucRong(p) => match std::fs::remove_dir(p) {
                Err(e) if p.exists() => {
                    let t = p.display();
                    Err(trf!("couldn't delete folder {t}: {e}", "không xoá được thư mục {t}: {e}"))
                }
                _ => Ok(()),
            },
            Hoan::TraTep { dich, sao_luu: Some(cu) } => std::fs::rename(cu, dich).map_err(|e| {
                let t = dich.display();
                trf!("couldn't restore {t}: {e}", "không trả lại được {t}: {e}")
            }),
            Hoan::TraTep { dich, sao_luu: None } | Hoan::XoaTep(dich) => match std::fs::remove_file(dich) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    let t = dich.display();
                    Err(trf!("couldn't delete {t}: {e}", "không xoá được {t}: {e}"))
                }
                _ => Ok(()),
            },
            Hoan::XoaLoiTat { lnk, dich } => loi_tat::xoa_neu_tro_toi(lnk, dich).map(|_| ()),
            Hoan::TraMucGo(None) => DangKyMay.xoa_cay(KHOA_GO),
            Hoan::TraMucGo(Some(cu)) => cu.iter().try_for_each(|(t, g)| match g {
                Some(g) => DangKyMay.ghi(KHOA_GO, t, g),
                None => DangKyMay.xoa_gia_tri(KHOA_GO, t),
            }),
            Hoan::XoaTacVu => chay_lenh(&tac_vu::lenh_xoa(&he_thong)),
            Hoan::ChayLaiChiMuc => {
                let _ = chay_lenh(&tac_vu::lenh_chay(&he_thong));
                Ok(())
            }
        };
        if let Err(e) = kq {
            loi.push(e);
        }
    }
    loi
}

#[cfg(test)]
mod kiem_thu {
    use super::*;
    use tich_hop::dang_ky::DangKyGia;

    const SID: &str = "S-1-5-21-1111111111-2222222222-3333333333-1001";

    fn may(ban_cu: bool) -> BoiCanh {
        BoiCanh {
            goc_cai: r"C:\Program Files\QuanLyTep".into(),
            loai: LoaiViTri::ProgramFiles,
            du_lieu_may: r"C:\ProgramData\QuanLyTep".into(),
            chi_muc: r"C:\ProgramData\QuanLyTep\ChiMuc".into(),
            he_thong: r"C:\Windows\System32".into(),
            sid: SID.into(),
            loi_tat_start: r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs\Quản lý tệp.lnk".into(),
            loi_tat_man_hinh: r"C:\Users\Public\Desktop\Quản lý tệp.lnk".into(),
            co_du_lieu_may: true,
            co_chi_muc_cu: true,
            mo_thu_muc_dang_bat: false,
            ban_cu: ban_cu.then(|| BanCu {
                thu_muc: r"C:\Users\a\AppData\Local\Programs\QuanLyTep".into(),
                co_khoa_go: true,
                loi_tat: vec![r"C:\Users\a\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Quản lý tệp.lnk".into()],
            }),
            du_lieu_ca_nhan: Some(r"C:\Users\a\AppData\Local\QuanLyTep".into()),
            da_cai: None,
        }
    }

    fn tc(chi_muc: bool, man_hinh: bool, mo_thu_muc: Option<bool>) -> TuyChonCai {
        TuyChonCai { thanh_phan: ThanhPhan { chi_muc, loi_tat_start: true, loi_tat_man_hinh: man_hinh }, mo_thu_muc, chep_tep: true }
    }

    fn vi_tri(v: &[Buoc], f: impl Fn(&Buoc) -> bool) -> usize {
        v.iter().position(f).expect("thiếu bước")
    }

    #[test]
    fn cai_dung_thu_tu_va_du_buoc() {
        let bc = may(false);
        let v = ke_hoach_cai(&bc, &tc(true, false, None)).unwrap();
        // Kiểm nơi cài trước mọi việc, rồi dừng chỉ mục cũ.
        assert!(matches!(&v[0], Buoc::KiemViTri { thu_muc, .. } if thu_muc == &bc.goc_cai));
        assert_eq!(v[1], Buoc::DungChiMuc { duoi: bc.goc_cai.clone() });
        let kiem = vi_tri(&v, |b| matches!(b, Buoc::KiemReparse { chat: false, .. }));
        let takeown = vi_tri(&v, |b| matches!(b, Buoc::Lenh { lenh, .. } if lenh.exe.ends_with("takeown.exe")));
        let quyen = vi_tri(&v, |b| matches!(b, Buoc::DatQuyen { thu_muc, .. } if thu_muc == &bc.chi_muc));
        let reset = vi_tri(&v, |b| matches!(b, Buoc::Lenh { lenh, .. } if lenh.tham_so.contains(&"/reset".to_string())));
        let chep = vi_tri(&v, |b| matches!(b, Buoc::ChepTep { .. }));
        let muc_go = vi_tri(&v, |b| matches!(b, Buoc::GhiMucGo { .. }));
        let xml = vi_tri(&v, |b| matches!(b, Buoc::GhiTacVu { .. }));
        let dk = vi_tri(&v, |b| matches!(b, Buoc::DangKyTacVu { .. }));
        let diem = vi_tri(&v, |b| *b == Buoc::DiemKhongQuayLai);
        let chay = vi_tri(&v, |b| matches!(b, Buoc::Lenh { lenh, .. } if lenh.tham_so[0] == "/Run"));
        let xoa_cu = vi_tri(&v, |b| matches!(b, Buoc::XoaThuMuc { thu_muc } if thu_muc.ends_with(r"QuanLyTep\ChiMuc")));
        assert!(kiem < takeown && takeown < quyen && quyen < reset && reset < chep);
        assert!(chep < muc_go && muc_go < xml && xml < dk && dk < diem && diem < chay);
        // Việc không hoàn tác được (xoá, chạy chỉ mục) chỉ sau điểm không quay lại.
        assert!(diem < xoa_cu);
        for b in &v[..diem] {
            assert!(!matches!(b, Buoc::XoaThuMuc { .. } | Buoc::XoaLoiTat { .. } | Buoc::XoaTepChuongTrinh { .. } | Buoc::XoaKhoa { .. }), "{b:?} trước điểm không quay lại");
        }
        assert!(matches!(&v[xml], Buoc::GhiTacVu { tep, xml } if tep.starts_with(&bc.du_lieu_may) && xml.contains(r"C:\Program Files\QuanLyTep\quanlytep_chimuc.exe")));
        assert!(matches!(&v[dk + 1], Buoc::XoaTep { .. }));
        let ten: Vec<&str> = v.iter().filter_map(|b| if let Buoc::ChepTep { ten, .. } = b { Some(ten.as_str()) } else { None }).collect();
        assert_eq!(ten, ["quanlytep.exe", "quanlytep_chimuc.exe", "quanlytep_chimuc_kiem.exe", "DOC_TRUOC.txt", "GIAY_PHEP_BEN_THU_BA.txt"]);
        assert!(v.contains(&Buoc::ChepBoGo { dich: bc.goc_cai.join("go_cai_dat.exe") }));
        assert!(v.contains(&Buoc::KiemQuyenGhi { duong: bc.goc_cai.join("quanlytep_chimuc.exe") }));
        assert!(v.contains(&Buoc::XoaSaoLuu { thu_muc: bc.goc_cai.clone() }));
        // Program Files: không đổi quyền thư mục cài, không kiểm tệp lạ.
        assert!(!v.iter().any(|b| matches!(b, Buoc::DatQuyen { thu_muc, .. } if thu_muc == &bc.goc_cai) || matches!(b, Buoc::KiemTepLa { .. })));
        // Mặc định: không đụng cách mở thư mục; lối tắt Start có, màn hình nền bỏ.
        assert!(!v.iter().any(|b| matches!(b, Buoc::DatMoThuMucNguoiDung { .. } | Buoc::TatMoThuMuc)));
        assert!(v.contains(&Buoc::TaoLoiTat { lnk: bc.loi_tat_start.clone(), dich: bc.exe() }));
        assert!(v.contains(&Buoc::XoaLoiTat { lnk: bc.loi_tat_man_hinh.clone(), dich: bc.exe() }));
        assert!(matches!(v.last(), Some(Buoc::BaoWindows { duong }) if duong.contains(&bc.exe()) && duong.contains(&bc.loi_tat_start)));
        for b in &v {
            if let Buoc::Lenh { lenh, .. } | Buoc::DangKyTacVu { lenh } = b {
                assert!(lenh.exe.starts_with(&bc.he_thong), "{}", lenh.hien());
            }
        }
    }

    #[test]
    fn cai_khong_chi_muc_nhanh() {
        let mut bc = may(false);
        bc.co_du_lieu_may = false;
        bc.co_chi_muc_cu = false;
        let v = ke_hoach_cai(&bc, &tc(false, true, None)).unwrap();
        assert!(!v.iter().any(|b| matches!(b, Buoc::GhiTacVu { .. } | Buoc::DangKyTacVu { .. } | Buoc::DatQuyen { .. })));
        assert!(!v.iter().any(|b| matches!(b, Buoc::Lenh { .. })), "máy mới, không chỉ mục nhanh: không gọi lệnh nào");
        assert!(!v.iter().any(|b| matches!(b, Buoc::TaoThuMuc { thu_muc } if thu_muc.starts_with(&bc.du_lieu_may))));
        assert!(v.contains(&Buoc::TaoLoiTat { lnk: bc.loi_tat_man_hinh.clone(), dich: bc.exe() }));
        assert!(v.contains(&Buoc::GhiMucGo { thu_muc: bc.goc_cai.clone(), thanh_phan: ThanhPhan { chi_muc: false, loi_tat_start: true, loi_tat_man_hinh: true } }));
        // Bản trước có chỉ mục nhanh, lần này bỏ: xoá tác vụ và dữ liệu, sau điểm không quay lại.
        bc.co_du_lieu_may = true;
        bc.da_cai = Some(DaCai { thu_muc: bc.goc_cai.clone(), thanh_phan: ThanhPhan::MAC_DINH, chua_ghi_man_hinh: false });
        let v = ke_hoach_cai(&bc, &tc(false, false, None)).unwrap();
        let diem = vi_tri(&v, |b| *b == Buoc::DiemKhongQuayLai);
        let xoa_tv = vi_tri(&v, |b| matches!(b, Buoc::Lenh { lenh, .. } if lenh.tham_so[0] == "/Delete"));
        let xoa_dl = vi_tri(&v, |b| *b == Buoc::XoaThuMuc { thu_muc: bc.du_lieu_may.clone() });
        assert!(diem < xoa_tv && xoa_tv < xoa_dl);
    }

    #[test]
    fn cai_ngoai_program_files_khoa_quyen_truoc_khi_chep() {
        let mut bc = may(false);
        bc.goc_cai = r"E:\Ung dung\QuanLyTep".into();
        bc.loai = LoaiViTri::TuChon;
        bc.co_chi_muc_cu = false;
        let v = ke_hoach_cai(&bc, &tc(true, false, None)).unwrap();
        let tao = vi_tri(&v, |b| *b == Buoc::TaoThuMuc { thu_muc: bc.goc_cai.clone() });
        let takeown = vi_tri(&v, |b| matches!(b, Buoc::Lenh { lenh, .. } if lenh.exe.ends_with("takeown.exe") && lenh.tham_so[1] == r"E:\Ung dung\QuanLyTep"));
        let quyen = vi_tri(&v, |b| *b == Buoc::DatQuyen { thu_muc: bc.goc_cai.clone(), sddl: quyen::sddl_chuong_trinh() });
        let reparse = vi_tri(&v, |b| *b == Buoc::KiemReparse { thu_muc: bc.goc_cai.clone(), chat: true });
        let la = vi_tri(&v, |b| *b == Buoc::KiemTepLa { thu_muc: bc.goc_cai.clone() });
        let chep = vi_tri(&v, |b| matches!(b, Buoc::ChepTep { .. }));
        let kiem_ghi = vi_tri(&v, |b| *b == Buoc::KiemQuyenGhi { duong: bc.goc_cai.join("quanlytep_chimuc.exe") });
        let tac_vu = vi_tri(&v, |b| matches!(b, Buoc::DangKyTacVu { .. }));
        assert!(tao < takeown && takeown < quyen && quyen < reparse && reparse < la && la < chep && chep < kiem_ghi && kiem_ghi < tac_vu);
        assert!(v.iter().any(|b| matches!(b, Buoc::GhiTacVu { xml, .. } if xml.contains(r"<Command>E:\Ung dung\QuanLyTep\quanlytep_chimuc.exe</Command>"))));
    }

    #[test]
    fn sua_doi_khong_chep_tep() {
        let mut bc = may(false);
        bc.da_cai = Some(DaCai { thu_muc: bc.goc_cai.clone(), thanh_phan: ThanhPhan::MAC_DINH, chua_ghi_man_hinh: false });
        let mut t = tc(true, true, Some(false));
        t.chep_tep = false;
        let v = ke_hoach_cai(&bc, &t).unwrap();
        assert!(!v.iter().any(|b| matches!(b, Buoc::ChepTep { .. } | Buoc::ChepBoGo { .. } | Buoc::XoaSaoLuu { .. })));
        assert!(!v.iter().any(|b| *b == Buoc::TaoThuMuc { thu_muc: bc.goc_cai.clone() }));
        assert!(v.contains(&Buoc::KiemQuyenGhi { duong: bc.goc_cai.join("quanlytep_chimuc.exe") }));
        assert!(v.contains(&Buoc::TaoLoiTat { lnk: bc.loi_tat_man_hinh.clone(), dich: bc.exe() }));
        // Đã cài và bỏ chọn mở thư mục: tắt cho người đang đăng nhập (quyền thường).
        assert!(v.contains(&Buoc::DatMoThuMucNguoiDung { exe: bc.exe(), bat: false }));
    }

    #[test]
    fn mo_thu_muc_chi_qua_ung_dung_quyen_thuong() {
        let bc = may(false);
        let v = ke_hoach_cai(&bc, &tc(true, false, Some(true))).unwrap();
        let bat = vi_tri(&v, |b| *b == Buoc::DatMoThuMucNguoiDung { exe: bc.exe(), bat: true });
        let muc_go = vi_tri(&v, |b| matches!(b, Buoc::GhiMucGo { .. }));
        let diem = vi_tri(&v, |b| *b == Buoc::DiemKhongQuayLai);
        // Ứng dụng chỉ bật được khi mục gỡ HKLM đã trỏ về nó.
        assert!(muc_go < diem && diem < bat && bat == v.len() - 2);
        // Máy mới, không chọn: không chạy gì. Không bao giờ ghi HKCU từ bộ cài để bật.
        let v = ke_hoach_cai(&bc, &tc(true, false, Some(false))).unwrap();
        assert!(!v.iter().any(|b| matches!(b, Buoc::DatMoThuMucNguoiDung { .. } | Buoc::TatMoThuMuc)));
        let v = ke_hoach_cai(&bc, &tc(true, false, None)).unwrap();
        assert!(!v.iter().any(|b| matches!(b, Buoc::DatMoThuMucNguoiDung { .. })));
    }

    #[test]
    fn cai_don_ban_cu_cho_rieng_nguoi_dung() {
        let bc = may(true);
        let cu = bc.ban_cu.clone().unwrap();
        let v = ke_hoach_cai(&bc, &tc(true, false, Some(true))).unwrap();
        let diem = vi_tri(&v, |b| *b == Buoc::DiemKhongQuayLai);
        let tat = vi_tri(&v, |b| *b == Buoc::TatMoThuMuc);
        let xoa_khoa = vi_tri(&v, |b| *b == Buoc::XoaKhoa { may: false, khoa: KHOA_GO.into() });
        let bat = vi_tri(&v, |b| matches!(b, Buoc::DatMoThuMucNguoiDung { bat: true, .. }));
        // Trả lại cách mở thư mục của bản cũ trước khi xoá mục gỡ của nó, rồi mới bật cho bản mới.
        assert!(diem < tat && tat < xoa_khoa && xoa_khoa < bat);
        assert!(v.contains(&Buoc::XoaLoiTat { lnk: cu.loi_tat[0].clone(), dich: cu.thu_muc.join("quanlytep.exe") }));
        assert!(v.iter().any(|b| matches!(b, Buoc::XoaTepChuongTrinh { thu_muc, ten } if thu_muc == &cu.thu_muc && ten.len() == 4)));
        assert!(!v.iter().any(|b| matches!(b, Buoc::XoaThuMuc { thu_muc } if thu_muc.ends_with(r"Local\QuanLyTep"))));
    }

    #[test]
    fn nhan_ra_ban_cu() {
        let d = PathBuf::from(r"C:\Users\a\AppData\Local\Programs\QuanLyTep");
        assert_eq!(BanCu::tu(d.clone(), false, false, vec![]), None);
        assert!(BanCu::tu(d.clone(), true, false, vec![]).is_some());
        assert!(BanCu::tu(d.clone(), false, true, vec![]).is_some());
        assert!(BanCu::tu(d, false, false, vec![PathBuf::from("x.lnk")]).is_some());
    }

    #[test]
    fn doc_ban_da_cai_tu_muc_go() {
        let dk = DangKyGia::default();
        assert_eq!(DaCai::doc(&dk), None);
        // Bộ cài trước: chỉ có InstallLocation.
        dk.ghi(KHOA_GO, "InstallLocation", &GiaTri::chuoi(r"C:\Program Files\QuanLyTep")).unwrap();
        let d = DaCai::doc(&dk).unwrap();
        assert_eq!(d.thu_muc, PathBuf::from(r"C:\Program Files\QuanLyTep"));
        assert_eq!(d.thanh_phan, ThanhPhan { chi_muc: true, loi_tat_start: true, loi_tat_man_hinh: false });
        assert!(d.chua_ghi_man_hinh);
        let tp = ThanhPhan { chi_muc: false, loi_tat_start: false, loi_tat_man_hinh: true };
        crate::viec::ghi_muc_go(&dk, Path::new(r"E:\Ung dung\QuanLyTep"), 1, &tp).unwrap();
        let d = DaCai::doc(&dk).unwrap();
        assert_eq!((d.thu_muc, d.thanh_phan, d.chua_ghi_man_hinh), (PathBuf::from(r"E:\Ung dung\QuanLyTep"), tp, false));
    }

    #[test]
    fn ke_hoach_go_du_va_giu_du_lieu() {
        let bc = may(false);
        let v = ke_hoach_go(&bc, &TuyChonGo { xoa_du_lieu: false, giu_chi_muc: false });
        assert_eq!(v[0], Buoc::DungChiMuc { duoi: bc.goc_cai.clone() });
        // Tắt mở thư mục bằng ứng dụng (quyền thường) khi tệp còn đó.
        assert_eq!(v[1], Buoc::DatMoThuMucNguoiDung { exe: bc.exe(), bat: false });
        assert!(matches!(&v[2], Buoc::Lenh { lenh, bo_qua_loi: true } if lenh.tham_so[0] == "/Delete"));
        assert!(v.contains(&Buoc::TatMoThuMuc));
        assert!(v.contains(&Buoc::XoaKhoa { may: true, khoa: KHOA_GO.into() }));
        assert!(v.contains(&Buoc::XoaLoiTat { lnk: bc.loi_tat_start.clone(), dich: bc.exe() }));
        let kiem = vi_tri(&v, |b| matches!(b, Buoc::KiemReparse { .. }));
        let xoa_pd = vi_tri(&v, |b| *b == Buoc::XoaThuMuc { thu_muc: bc.du_lieu_may.clone() });
        let xoa_tep = vi_tri(&v, |b| matches!(b, Buoc::XoaTepChuongTrinh { thu_muc, ten } if thu_muc == &bc.goc_cai && ten.len() == 6));
        assert!(kiem < xoa_pd && xoa_pd < xoa_tep);
        assert!(!v.iter().any(|b| matches!(b, Buoc::XoaThuMuc { thu_muc } if thu_muc.ends_with(r"Local\QuanLyTep"))));
        let v = ke_hoach_go(&bc, &TuyChonGo { xoa_du_lieu: true, giu_chi_muc: true });
        assert!(v.contains(&Buoc::XoaThuMuc { thu_muc: r"C:\Users\a\AppData\Local\QuanLyTep".into() }));
        assert!(!v.contains(&Buoc::XoaThuMuc { thu_muc: bc.du_lieu_may.clone() }), "giữ chỉ mục đã lập");
        assert!(v.iter().any(|b| matches!(b, Buoc::Lenh { lenh, .. } if lenh.tham_so[0] == "/Delete")), "vẫn xoá tác vụ");
    }

    #[test]
    fn chi_xoa_ca_cay_thu_muc_cua_minh() {
        assert!(duoc_xoa_ca_cay(Path::new(r"C:\ProgramData\QuanLyTep")));
        assert!(duoc_xoa_ca_cay(Path::new(r"C:\Program Files\QuanLyTep\ChiMuc")));
        assert!(duoc_xoa_ca_cay(Path::new(r"C:\Users\a\AppData\Local\QuanLyTep")));
        assert!(!duoc_xoa_ca_cay(Path::new(r"C:\ProgramData")));
        assert!(!duoc_xoa_ca_cay(Path::new(r"C:\ProgramData\ChiMuc")));
        assert!(!duoc_xoa_ca_cay(Path::new(r"C:\QuanLyTep")), "không xoá thư mục ngay dưới gốc ổ");
        assert!(!duoc_xoa_ca_cay(Path::new(r"C:\Windows")));
    }

    #[test]
    fn mo_ta_khong_rong() {
        let bc = may(true);
        for b in ke_hoach_cai(&bc, &tc(true, true, Some(true))).unwrap().iter().chain(ke_hoach_go(&bc, &TuyChonGo { xoa_du_lieu: true, giu_chi_muc: false }).iter()) {
            assert!(!b.mo_ta().is_empty());
        }
    }

    /// Chạy thật vài bước trong thư mục tạm (không đụng registry, Program Files),
    /// rồi hoàn tác: thư mục mới mất, tệp cũ trở lại đúng nội dung, tệp mới mất.
    #[test]
    fn hoan_tac_tra_lai_nhu_cu() {
        let thu = std::env::temp_dir().join(format!("bo_cai_hoan_tac_{}", std::process::id()));
        std::fs::create_dir_all(&thu).unwrap();
        let goc = thu.join("Cha moi").join("QuanLyTep");
        let co_san = thu.join("co_san");
        std::fs::create_dir_all(&co_san).unwrap();
        std::fs::write(co_san.join("DOC_TRUOC.txt"), "cũ").unwrap();
        let tep = vec![("DOC_TRUOC.txt".to_string(), "mới".as_bytes().to_vec()), ("quanlytep.exe".to_string(), b"MZ".to_vec())];
        let mut tt = ThucThi { tep: &tep, ban_go: b"MZgo", ..Default::default() };
        let ke = [
            Buoc::TaoThuMuc { thu_muc: goc.clone() },
            Buoc::ChepTep { ten: "quanlytep.exe".into(), dich: goc.join("quanlytep.exe") },
            Buoc::ChepBoGo { dich: goc.join("go_cai_dat.exe") },
            Buoc::ChepTep { ten: "DOC_TRUOC.txt".into(), dich: co_san.join("DOC_TRUOC.txt") },
            Buoc::KiemTepLa { thu_muc: goc.clone() },
        ];
        for b in &ke {
            thuc_hien(b, &mut tt).unwrap();
        }
        assert_eq!(std::fs::read_to_string(co_san.join("DOC_TRUOC.txt")).unwrap(), "mới");
        assert!(co_san.join("DOC_TRUOC.txt.cu").exists());
        // Tệp lạ trong thư mục cài: dừng.
        std::fs::write(goc.join("version.dll"), b"x").unwrap();
        assert!(thuc_hien(&Buoc::KiemTepLa { thu_muc: goc.clone() }, &mut tt).unwrap_err().contains("version.dll"));
        std::fs::remove_file(goc.join("version.dll")).unwrap();
        assert!(tt.co_viec_hoan());
        assert_eq!(hoan_lai(&mut tt), Vec::<String>::new());
        assert!(!thu.join("Cha moi").exists(), "thư mục vừa tạo (cả cha) đã xoá");
        assert_eq!(std::fs::read_to_string(co_san.join("DOC_TRUOC.txt")).unwrap(), "cũ");
        assert!(!co_san.join("DOC_TRUOC.txt.cu").exists());
        // Qua điểm không quay lại: không ghi việc hoàn tác nữa; xoá bản .cu.
        let mut tt = ThucThi { tep: &tep, ..Default::default() };
        thuc_hien(&Buoc::ChepTep { ten: "DOC_TRUOC.txt".into(), dich: co_san.join("DOC_TRUOC.txt") }, &mut tt).unwrap();
        thuc_hien(&Buoc::DiemKhongQuayLai, &mut tt).unwrap();
        thuc_hien(&Buoc::ChepTep { ten: "quanlytep.exe".into(), dich: co_san.join("quanlytep.exe") }, &mut tt).unwrap();
        assert_eq!(tt.hoan.len(), 1);
        thuc_hien(&Buoc::XoaSaoLuu { thu_muc: co_san.clone() }, &mut tt).unwrap();
        assert!(!co_san.join("DOC_TRUOC.txt.cu").exists());
        std::fs::remove_dir_all(&thu).unwrap();
    }
}
