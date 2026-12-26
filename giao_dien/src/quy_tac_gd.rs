//! Runs plans from crate `quy_tac` from the UI: the rule set in the Agent pane and every disk-writing
//! command of the toolbar (new, rename, delete, paste, move/copy to the other pane).
//!
//! The three buttons Normalize names, Sync names, Clean up apply to the selected files (if nothing is
//! selected, the whole open folder); the "Ask the agent to do something else" box first tries to
//! understand the sentence with `hieu_lenh`, and if it cannot, sends it to the large agent (`agent_gd`).
//! The plan (from the rules or the large agent) is shown for preview, steps can be removed;
//! clicking Do asks again with a confirmation dialog drawn in Slint.
//!
//! Toolbar commands build a small plan (`quy_tac::thao_tac`) and run it immediately, without asking
//! (except permanent delete). Everything goes the same way: `ap_dung_voi` on a background thread
//! (with progress, cancellable), the log is saved in `<data>\nhat_ky` (undo still works after a
//! restart), the notification has an Undo button, Ctrl+Z undoes the most recent action (stepping
//! back through the stack).
//!
//! Redo (Ctrl+Y, "…" ▸ Redo): after an undo, a redo plan is built from the log
//! (`quy_tac::ke_hoach_lam_lai`) and pushed on the redo stack; a new action (not a redo)
//! clears this stack, like Explorer. A redo is also an action: it can be undone again.
//!
//! A running job can be paused / resumed (copy steps pause inside the progress callback of
//! CopyFileExW, other steps pause between two steps); the "Details" panel shows item count, byte
//! count, speed (measured over the last 3 seconds) and time remaining.
//! Chạy kế hoạch của crate `quy_tac` từ giao diện: bộ quy tắc trong khung Agent và mọi lệnh
//! ghi đĩa của thanh công cụ (mới, đổi tên, xoá, dán, chuyển/chép sang ngăn kia).
//!
//! Ba nút Chuẩn hoá tên, Đồng bộ tên, Dọn rác áp lên tệp đang chọn (chưa chọn thì cả thư mục
//! đang mở); ô "Bảo agent làm việc khác" thử hiểu câu bằng `hieu_lenh` trước, không hiểu thì
//! gửi agent lớn (`agent_gd`). Kế hoạch (của quy tắc hay của agent lớn) hiện ra để xem trước,
//! bỏ bớt bước; bấm Làm thì hỏi lại bằng hộp xác nhận vẽ bằng Slint.
//!
//! Lệnh thanh công cụ dựng kế hoạch nhỏ (`quy_tac::thao_tac`) rồi làm ngay, không hỏi (trừ xoá
//! vĩnh viễn). Mọi việc đi chung một đường: `ap_dung_voi` ở luồng nền (có tiến độ, huỷ được),
//! nhật ký lưu ở `<dữ liệu>\nhat_ky` (tắt mở lại vẫn hoàn tác được), thông báo kèm nút Hoàn
//! tác, Ctrl+Z hoàn tác lần làm gần nhất (lùi dần theo ngăn xếp).
//!
//! Làm lại (Ctrl+Y, "…" ▸ Làm lại): hoàn tác xong thì lập kế hoạch làm lại từ nhật ký
//! (`quy_tac::ke_hoach_lam_lai`) và xếp vào ngăn xếp làm lại; một việc mới (không phải làm lại)
//! xoá ngăn xếp này, như Explorer. Làm lại cũng là một lần làm: hoàn tác được tiếp.
//!
//! Việc đang chạy tạm dừng / tiếp tục được (bước chép dừng trong lời gọi tiến độ của
//! CopyFileExW, bước khác dừng giữa hai bước); bảng "Chi tiết" cho số mục, số byte, tốc độ
//! (đo trên 3 giây gần nhất) và thời gian còn lại.

use crate::dieu_khien::{bo_hien_tai, BoDieuKhien};
use crate::{du_lieu, viec_ngoai, BuocGD, CuaSo, GD};
use loi::ngon_ngu::tr;
use quy_tac::{HanhDong, KeHoach, NhatKy, TepChon, TienDo};
use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Keep at most this many actions so Ctrl+Z can step back.
/// Giữ tối đa bấy nhiêu lần làm để Ctrl+Z lùi dần.
const SO_LAN_GIU: usize = 50;

/// An undone action that can be redone.
/// Một lần đã hoàn tác, làm lại được.
struct LanLamLai {
    ke_hoach: KeHoach,
    mo_ta: String,
}

/// An action that can still be undone.
/// Một lần làm còn hoàn tác được.
struct LanLam {
    nhat_ky: NhatKy,
    /// Saved file (`None` when this run has no data folder).
    /// Tệp đã lưu (`None` khi lần chạy này không có thư mục dữ liệu).
    tep: Option<PathBuf>,
    mo_ta: String,
}

/// Extra work called on the UI thread after the action finishes (select the new item, rename right away...).
/// Việc gọi thêm ở luồng giao diện sau khi làm xong (chọn mục mới, đổi tên ngay...).
pub type SauKhiLam = Box<dyn FnOnce(&BoDieuKhien, &NhatKy)>;

/// A disk-writing job ready to run.
/// Một việc ghi đĩa sẵn sàng chạy.
pub struct Viec {
    pub ke_hoach: KeHoach,
    /// Short description for the log and the Undo tooltip: "Copy «a.txt» to «B»".
    /// Mô tả ngắn cho nhật ký và tooltip Hoàn tác: "Chép «a.txt» vào «B»".
    pub mo_ta: String,
    /// Message shown when fully done: "Copied «a.txt» to «B»."
    /// Câu báo khi xong trọn vẹn: "Đã chép «a.txt» vào «B»."
    pub cau_xong: String,
    /// Folder used to shorten paths in error messages.
    /// Thư mục để rút gọn đường dẫn trong câu báo lỗi.
    pub thu_muc: PathBuf,
    pub sau: Option<SauKhiLam>,
}

/// Job running in the background.
/// Việc đang chạy ở nền.
struct DangChay {
    cau_xong: String,
    thu_muc: PathBuf,
    sau: Option<SauKhiLam>,
    td: Arc<TienDo>,
    bat_dau: Instant,
    /// Samples (time measured, bytes done) to compute speed over the last few seconds.
    /// Mẫu (lúc đo, số byte xong) để tính tốc độ trên vài giây gần nhất.
    mau: std::collections::VecDeque<(Instant, u64)>,
}

/// A job handed to the separate job window.
/// Một việc đã giao cho cửa sổ việc tách rời.
struct ViecNgoai {
    ma: String,
    dang: String,
    mo_ta: String,
    v: DangChay,
    tt: Option<viec_ngoai::TinhTrang>,
    /// Last time a job window was seen running. / Lần cuối thấy có cửa sổ việc đang chạy.
    thay: Instant,
}

/// What the confirmation dialog is waiting to answer for.
/// Hộp xác nhận đang chờ trả lời cho việc gì.
enum ChoXacNhan {
    /// Plan from the Agent pane.
    /// Kế hoạch của khung Agent.
    KeHoach,
    /// A toolbar job (permanent delete).
    /// Một việc của thanh công cụ (xoá vĩnh viễn).
    Viec(Viec),
    /// Any other action (files on a phone, which `quy_tac` cannot reach).
    /// Một việc khác (tệp trên điện thoại, nơi `quy_tac` không tới được).
    Khac(Box<dyn FnOnce(&BoDieuKhien)>),
}

#[derive(Default)]
struct TrangThaiQT {
    ke_hoach: Option<KeHoach>,
    /// Folder of the plan (to show relative paths).
    /// Thư mục của kế hoạch (để hiện đường dẫn tương đối).
    thu_muc: PathBuf,
    dang: String,
    /// Actions that can still be undone, newest last.
    /// Các lần làm còn hoàn tác được, mới nhất ở cuối.
    lich_su: Vec<LanLam>,
    /// Undone actions that can still be redone, newest last.
    /// Các lần đã hoàn tác còn làm lại được, mới nhất ở cuối.
    lam_lai: Vec<LanLamLai>,
    cho_xac_nhan: Option<ChoXacNhan>,
    dang_chay: Option<DangChay>,
    /// Jobs running in the separate job window (src/viec_ngoai.rs), oldest first.
    /// Các việc đang chạy ở cửa sổ việc tách rời (src/viec_ngoai.rs), cũ trước.
    ngoai: Vec<ViecNgoai>,
    /// Measurements, last message (printed in self-test mode).
    /// Số đo, câu báo cuối (cho chế độ tự chạy in ra).
    bao_cuoi: String,
    ms_cuoi: Option<f64>,
}

thread_local! {
    static TT: RefCell<TrangThaiQT> = RefCell::new(TrangThaiQT::default());
    static BUOC: Rc<VecModel<BuocGD>> = Rc::new(VecModel::default());
    static HEN_GIO_TIEN_DO: Timer = Timer::default();
    static HEN_GIO_NGOAI: Timer = Timer::default();
    /// The job about to run is a redo (do not clear the redo stack).
    /// Việc sắp chạy là một lần làm lại (không xoá ngăn xếp làm lại).
    static DANG_LAM_LAI: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Attaches the step model; loads in the background the previous action that can still be undone.
/// Gắn mô hình các bước; đọc ở nền lần làm trước còn hoàn tác được.
pub fn khoi_tao(ui: &CuaSo) {
    ui.global::<GD>().set_buoc_ke_hoach(ModelRc::from(BUOC.with(|b| b.clone())));
    ui.global::<GD>().on_xem_viec(xem_viec);
    if viec_ngoai::dung_duoc() {
        Timer::single_shot(Duration::from_millis(800), nhan_lai_viec_ngoai);
    }
    let Some(thu_muc) = du_lieu::duong("nhat_ky") else { return };
    std::thread::spawn(move || {
        let Some((tep, nhat_ky, mo_ta)) = doc_lan_cuoi(&thu_muc) else { return };
        let _ = slint::invoke_from_event_loop(move || {
            TT.with(|t| {
                let mut t = t.borrow_mut();
                // Actions from this session (if any) are newer: the old one goes to the bottom.
                // Lần làm trong phiên này (nếu có) mới hơn: lần cũ xếp dưới cùng.
                t.lich_su.insert(0, LanLam { nhat_ky, tep: Some(tep), mo_ta });
            });
            cap_nhat();
        });
    });
}

/// Most recent log not yet undone: (file, log, description).
/// Nhật ký mới nhất chưa hoàn tác: (tệp, nhật ký, mô tả).
fn doc_lan_cuoi(thu_muc: &Path) -> Option<(PathBuf, NhatKy, String)> {
    let mut tep: Vec<PathBuf> = std::fs::read_dir(thu_muc)
        .ok()?
        .filter_map(|m| m.ok().map(|m| m.path()))
        .filter(|p| p.extension().is_some_and(|d| d == "nhat_ky"))
        .collect();
    tep.sort();
    let cuoi = tep.pop()?;
    let nhat_ky = NhatKy::doc_van_ban(&std::fs::read_to_string(&cuoi).ok()?)?;
    if nhat_ky.da_lam.is_empty() || !nhat_ky.hoan_tac_duoc() {
        return None;
    }
    let mo_ta = std::fs::read_to_string(cuoi.with_extension("mo_ta")).unwrap_or_else(|_| {
        let n = nhat_ky.da_lam.len();
        if n == 1 { loi::trf!("{n} action", "{n} việc") } else { loi::trf!("{n} actions", "{n} việc") }
    });
    Some((cuoi, nhat_ky, mo_ta))
}

/// Removes the part of the path above the plan's folder (and the home folder) from the displayed text.
/// Bỏ phần đường dẫn phía trên thư mục của kế hoạch (và thư mục nhà) khỏi câu hiện ra.
pub fn rut_gon(cau: &str, thu_muc: &Path) -> String {
    let mut ra = cau.to_string();
    let goc = thu_muc.to_string_lossy();
    if !goc.is_empty() {
        ra = ra.replace(&format!("{}\\", goc.trim_end_matches('\\')), "");
        ra = ra.replace(goc.as_ref(), tr("“this folder”", "«thư mục này»"));
    }
    let nha = loi::he_thong::thu_muc_nha().to_string_lossy().into_owned();
    if !nha.is_empty() {
        ra = ra.replace(&nha, "~");
    }
    ra
}

pub fn ten(p: &Path) -> String {
    p.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())
}

fn tuong_doi(p: &Path, thu_muc: &Path) -> String {
    match p.strip_prefix(thu_muc) {
        Ok(phan) => phan.to_string_lossy().into_owned(),
        Err(_) => rut_gon(&p.to_string_lossy(), thu_muc),
    }
}

fn buoc_gd(b: &quy_tac::Buoc, thu_muc: &Path) -> BuocGD {
    let (kieu, truoc, sau) = match &b.hanh_dong {
        HanhDong::DoiTen { tu, den } => (0, ten(tu), ten(den)),
        HanhDong::Chuyen { tu, den } => (1, ten(tu), tuong_doi(den, thu_muc)),
        HanhDong::TaoThuMuc { duong } => (2, tr("Create folder", "Tạo thư mục").to_string(), tuong_doi(duong, thu_muc)),
        HanhDong::VaoThungRac { duong } => (3, ten(duong), tr("Recycle Bin", "Thùng rác").to_string()),
        HanhDong::Chep { tu, den } => (4, ten(tu), tuong_doi(den, thu_muc)),
        HanhDong::TaoTep { duong } => (5, tr("Create file", "Tạo tệp").to_string(), tuong_doi(duong, thu_muc)),
        HanhDong::XoaVinhVien { duong } => (6, ten(duong), tr("Delete permanently", "Xoá vĩnh viễn").to_string()),
        HanhDong::XoaThuMucRong { duong } => (6, ten(duong), tr("Delete empty folder", "Xoá thư mục rỗng").to_string()),
        HanhDong::TaoTepMau { duong, .. } => (5, tr("Create file", "Tạo tệp").to_string(), tuong_doi(duong, thu_muc)),
        HanhDong::TaoLoiTat { duong, .. } => (5, tr("Create shortcut", "Tạo lối tắt").to_string(), tuong_doi(duong, thu_muc)),
        HanhDong::NenZip { den, cac_muc } => {
            let n = cac_muc.len();
            let chu = if n == 1 { loi::trf!("Compress {n} item", "Nén {n} mục") } else { loi::trf!("Compress {n} items", "Nén {n} mục") };
            (5, chu, tuong_doi(den, thu_muc))
        }
        HanhDong::GiaiNen { tu, den } => (2, ten(tu), tuong_doi(den, thu_muc)),
    };
    BuocGD {
        kieu,
        truoc: truoc.into(),
        sau: sau.into(),
        ly_do: rut_gon(&b.ly_do, thu_muc).into(),
        khong_chac: b.khong_chac,
        xung_dot: b.xung_dot.as_ref().map(|x| rut_gon(&x.to_string(), thu_muc)).unwrap_or_default().into(),
    }
}

/// Counts steps by kind into a short sentence: "rename 3 files, move 1 file to the Recycle Bin".
/// Đếm số bước theo loại thành câu ngắn: "đổi tên 3 tệp, đưa 1 tệp vào Thùng rác".
fn tom_tat(kh: &KeHoach) -> String {
    let mut dem = [0usize; 11];
    for b in &kh.buoc {
        let i = match b.hanh_dong {
            HanhDong::DoiTen { .. } => 0,
            HanhDong::Chuyen { .. } => 1,
            HanhDong::TaoThuMuc { .. } => 2,
            HanhDong::VaoThungRac { .. } => 3,
            HanhDong::Chep { .. } => 4,
            HanhDong::TaoTep { .. } | HanhDong::TaoTepMau { .. } => 5,
            HanhDong::XoaVinhVien { .. } => 6,
            HanhDong::XoaThuMucRong { .. } => 7,
            HanhDong::TaoLoiTat { .. } => 8,
            HanhDong::NenZip { .. } => 9,
            HanhDong::GiaiNen { .. } => 10,
        };
        dem[i] += 1;
    }
    let ten_loai = [
        "đổi tên {} tệp",
        "chuyển {} tệp",
        "tạo {} thư mục",
        "đưa {} tệp vào Thùng rác",
        "chép {} mục",
        "tạo {} tệp",
        "xoá vĩnh viễn {} mục",
        "xoá {} thư mục rỗng",
        "tạo {} lối tắt",
        "nén {} tệp ZIP",
        "giải nén {} tệp",
    ];
    // English: (one, many) for each kind, same order as `ten_loai`.
    // Tiếng Anh: (một, nhiều) cho mỗi loại, cùng thứ tự với `ten_loai`.
    let ten_loai_en = [
        ("rename 1 file", "rename {} files"),
        ("move 1 file", "move {} files"),
        ("create 1 folder", "create {} folders"),
        ("move 1 file to the Recycle Bin", "move {} files to the Recycle Bin"),
        ("copy 1 item", "copy {} items"),
        ("create 1 file", "create {} files"),
        ("permanently delete 1 item", "permanently delete {} items"),
        ("delete 1 empty folder", "delete {} empty folders"),
        ("create 1 shortcut", "create {} shortcuts"),
        ("create 1 ZIP file", "create {} ZIP files"),
        ("extract 1 file", "extract {} files"),
    ];
    let tieng_viet = loi::ngon_ngu::la_tieng_viet();
    // Reading order: rename, create, move, copy, compress, extract, Recycle Bin, delete.
    // Thứ tự đọc: đổi tên, tạo, chuyển, chép, nén, giải nén, Thùng rác, xoá.
    [0, 2, 5, 8, 1, 4, 9, 10, 3, 7, 6]
        .iter()
        .filter(|&&i| dem[i] > 0)
        .map(|&i| {
            if tieng_viet {
                ten_loai[i].replace("{}", &dem[i].to_string())
            } else if dem[i] == 1 {
                ten_loai_en[i].0.to_string()
            } else {
                ten_loai_en[i].1.replace("{}", &dem[i].to_string())
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Pushes the plan and undo state to the UI.
/// Đẩy trạng thái kế hoạch và hoàn tác sang giao diện.
pub fn cap_nhat() {
    let Some(bo) = bo_hien_tai() else { return };
    let Some(ui) = bo.ui() else { return };
    let gd = ui.global::<GD>();
    TT.with(|t| {
        let t = t.borrow();
        gd.set_viec_quy_tac(if t.dang_chay.is_some() { SharedString::new() } else { t.dang.as_str().into() });
        match &t.ke_hoach {
            Some(kh) => {
                let ds: Vec<BuocGD> = kh.buoc.iter().map(|b| buoc_gd(b, &t.thu_muc)).collect();
                BUOC.with(|m| m.set_vec(ds));
                let ten_tm = ten(&t.thu_muc);
                gd.set_ten_ke_hoach(format!("{} · {}", kh.viec.ten(), ten_tm).into());
                let mut ghi_chu: Vec<String> = kh.ghi_chu.iter().map(|g| rut_gon(g, &t.thu_muc)).collect();
                if kh.buoc.is_empty() {
                    ghi_chu.insert(0, tr("Nothing needs to be done.", "Không có bước nào cần làm.").into());
                }
                gd.set_ghi_chu_ke_hoach(ghi_chu.join(" ").into());
                gd.set_so_khong_chac(kh.so_khong_chac() as i32);
                gd.set_so_xung_dot(kh.buoc.iter().filter(|b| b.xung_dot.is_some()).count() as i32);
                gd.set_co_ke_hoach(true);
            }
            None => {
                BUOC.with(|m| m.set_vec(Vec::new()));
                gd.set_co_ke_hoach(false);
                gd.set_so_khong_chac(0);
                gd.set_so_xung_dot(0);
                gd.set_ghi_chu_ke_hoach(SharedString::new());
            }
        }
        let lan_truoc = match t.lich_su.last() {
            Some(l) if t.ke_hoach.is_none() => loi::trf!("Last action: {}. It can still be undone.", "Lần làm trước: {}. Còn hoàn tác được.", l.mo_ta),
            _ => String::new(),
        };
        gd.set_lan_lam_truoc(lan_truoc.into());
        gd.set_co_hoan_tac(t.dang.is_empty() && !t.lich_su.is_empty());
        gd.set_mo_ta_hoan_tac(t.lich_su.last().map(|l| loi::trf!("Undo: {}", "Hoàn tác: {}", l.mo_ta)).unwrap_or_default().into());
        gd.set_co_lam_lai(t.dang.is_empty() && !t.lam_lai.is_empty());
        gd.set_mo_ta_lam_lai(t.lam_lai.last().map(|l| loi::trf!("Redo: {}", "Làm lại: {}", l.mo_ta)).unwrap_or_default().into());
    });
}

fn dat_dang(cau: &str) {
    TT.with(|t| t.borrow_mut().dang = cau.to_string());
    cap_nhat();
    if let Some(bo) = bo_hien_tai() {
        bo.dong_bo();
    }
}

/// The open folder, all visible files, and the selected files of the active pane
/// (with a multi-selection the rules apply to all selected files).
/// Thư mục đang mở, mọi tệp đang hiện, và các tệp đang chọn của ngăn hoạt động
/// (chọn nhiều thì quy tắc áp lên tất cả các tệp đang chọn).
fn ngu_canh(bo: &BoDieuKhien) -> Option<(PathBuf, Vec<TepChon>, Vec<TepChon>)> {
    if crate::tim_ca_may::dang_hien() {
        bo.bao(tr(
            "Close the Whole PC search results first (clear the search box), then run the rule on the open folder.",
            "Đóng kết quả tìm cả máy trước (xoá ô tìm), rồi chạy quy tắc trên thư mục đang mở.",
        ));
        return None;
    }
    let trang_thai = bo.trang_thai.borrow();
    let ngan = trang_thai.ngan_hd();
    if !ngan.la_thu_muc_that() || crate::thiet_bi::la(ngan.duong_dan()) {
        drop(trang_thai);
        bo.bao(tr(
            "Rules run on an open folder: open a folder (or clear the search box) first.",
            "Quy tắc chạy trên một thư mục đang mở: mở thư mục (hoặc xoá ô tìm) trước.",
        ));
        return None;
    }
    let thu_muc = ngan.duong_dan().to_path_buf();
    let chon: Vec<TepChon> = ngan.cac_muc_chon().into_iter().filter(|m| !m.la_thu_muc).map(|m| TepChon::tu_muc(&thu_muc, m)).collect();
    let tat_ca: Vec<TepChon> = (0..ngan.so_hien())
        .filter_map(|i| ngan.muc_hien(i))
        .filter(|m| !m.la_thu_muc)
        .map(|m| TepChon::tu_muc(&thu_muc, m))
        .collect();
    Some((thu_muc, tat_ca, chon))
}

/// Clicks one of the three buttons: 0 normalize names, 1 sync names, 2 clean up.
/// Bấm một trong ba nút: 0 chuẩn hoá tên, 1 đồng bộ tên, 2 dọn rác.
pub fn chay(bo: &BoDieuKhien, viec: i32) {
    if dang_chay() {
        return;
    }
    let Some((thu_muc, tat_ca, chon)) = ngu_canh(bo) else { return };
    dat_dang(tr("Planning…", "Đang lập kế hoạch…"));
    let tm = thu_muc.clone();
    std::thread::spawn(move || {
        let co_chon = !chon.is_empty();
        let kq: Result<KeHoach, String> = match (viec, co_chon) {
            (0, true) => Ok(quy_tac::chuan_hoa_ten(&chon)),
            (0, false) => Ok(quy_tac::chuan_hoa_ten(&tat_ca)),
            (1, true) => Ok(quy_tac::dong_bo_ten(&chon, None)),
            (1, false) => Ok(quy_tac::dong_bo_ten(&tat_ca, None)),
            (_, true) => Ok(quy_tac::don_rac_tep(&chon, quy_tac::tep::hom_nay(), None)),
            (_, false) => quy_tac::don_rac(&tm).map_err(|e| e.to_string()),
        };
        let _ = slint::invoke_from_event_loop(move || nhan_ke_hoach(thu_muc, kq));
    });
}

/// Shows a plan in the "Preview of what will be done" tab (from the rules or the large agent).
/// Hiện một kế hoạch ở thẻ "Xem trước việc sẽ làm" (của quy tắc hoặc của agent lớn).
pub fn nhan_ke_hoach(thu_muc: PathBuf, kq: Result<KeHoach, String>) {
    TT.with(|t| t.borrow_mut().dang.clear());
    match kq {
        Ok(kh) => {
            TT.with(|t| {
                let mut t = t.borrow_mut();
                t.ke_hoach = Some(kh);
                t.thu_muc = thu_muc;
            });
            if let Some(bo) = bo_hien_tai() {
                if let Some(ui) = bo.ui() {
                    let gd = ui.global::<GD>();
                    gd.set_hien_khung_phai(true);
                    gd.set_muc_khung_phai(1);
                }
            }
        }
        Err(e) => {
            if let Some(bo) = bo_hien_tai() {
                bo.bao(&loi::trf!("Couldn't make a plan: {}", "Không lập được kế hoạch: {}", rut_gon(&e, &thu_muc)));
            }
        }
    }
    cap_nhat();
    if let Some(bo) = bo_hien_tai() {
        bo.dong_bo();
    }
}

/// Text typed in the command box (Enter or the send button): local rules are tried first; if not
/// recognized, sent to the large agent (`agent_gd`). Ctrl+Enter goes straight to `agent_gd::hoi`.
/// Câu gõ ở ô ra lệnh (Enter hoặc nút gửi): quy tắc trong máy thử trước; không nhận ra thì
/// gửi agent lớn (`agent_gd`). Ctrl+Enter thì đi thẳng `agent_gd::hoi`.
pub fn gui_agent(bo: &BoDieuKhien, cau: &str) {
    let cau = cau.trim().to_string();
    if cau.is_empty() || dang_chay() {
        return;
    }
    let Some((thu_muc, _, chon)) = ngu_canh(bo) else { return };
    let dang_chon: Vec<PathBuf> = chon.into_iter().map(|t| t.duong_dan).collect();
    dat_dang(tr("Reading the command…", "Đang hiểu câu lệnh…"));
    std::thread::spawn(move || {
        let kq = quy_tac::NguCanh::doc(&thu_muc, &dang_chon).ok().and_then(|nc| quy_tac::hieu_lenh(&cau, &nc));
        let _ = slint::invoke_from_event_loop(move || {
            TT.with(|t| t.borrow_mut().dang.clear());
            let Some(bo) = bo_hien_tai() else { return };
            match kq {
                Some(kh) => {
                    if let Some(ui) = bo.ui() {
                        ui.global::<GD>().set_viec_agent(SharedString::new());
                    }
                    nhan_ke_hoach(thu_muc, Ok(kh));
                }
                None => {
                    cap_nhat();
                    bo.dong_bo();
                    crate::agent_gd::hoi(&bo, &cau);
                }
            }
        });
    });
}

pub fn bo_buoc(vi_tri: i32) {
    TT.with(|t| {
        if let Some(kh) = t.borrow_mut().ke_hoach.as_mut() {
            if let Ok(i) = usize::try_from(vi_tri) {
                kh.bo_buoc(&[i]);
            }
        }
    });
    cap_nhat();
}

pub fn huy() {
    TT.with(|t| t.borrow_mut().ke_hoach = None);
    cap_nhat();
}

fn hien_hop(bo: &BoDieuKhien, tieu_de: &str, cau: &str, nut: &str, nguy: bool) {
    if let Some(ui) = bo.ui() {
        let gd = ui.global::<GD>();
        gd.set_tieu_de_xac_nhan(tieu_de.into());
        gd.set_cau_xac_nhan(cau.into());
        gd.set_nut_xac_nhan(nut.into());
        gd.set_xac_nhan_nguy(nguy);
        gd.set_hien_xac_nhan(true);
    }
}

/// Clicking "Do" in the Agent pane: ask again with a confirmation dialog.
/// Bấm "Làm" ở khung Agent: hỏi lại bằng hộp xác nhận.
pub fn hoi_lam(bo: &BoDieuKhien) {
    let cau = TT.with(|t| {
        let t = t.borrow();
        let kh = t.ke_hoach.as_ref()?;
        if kh.trong() || kh.co_xung_dot() {
            return None;
        }
        let mut cau = loi::trf!(
            "This will {} in “{}”. You can undo it right after.",
            "Sẽ {} trong «{}». Có thể hoàn tác ngay sau khi làm.",
            tom_tat(kh),
            ten(&t.thu_muc)
        );
        let n = kh.so_khong_chac();
        if n == 1 {
            cau.push_str(&loi::trf!(" {n} step is uncertain: review it before running.", " Có {n} bước chưa chắc: xem kỹ trước khi làm."));
        } else if n > 1 {
            cau.push_str(&loi::trf!(" {n} steps are uncertain: review them before running.", " Có {n} bước chưa chắc: xem kỹ trước khi làm."));
        }
        Some(cau)
    });
    let Some(cau) = cau else {
        bo.bao(tr("The plan has conflicting steps or no steps, so it can't run yet.", "Kế hoạch còn bước xung đột hoặc không có bước nào: chưa làm được."));
        return;
    };
    TT.with(|t| t.borrow_mut().cho_xac_nhan = Some(ChoXacNhan::KeHoach));
    hien_hop(bo, tr("Run this plan?", "Làm kế hoạch này?"), &cau, tr("Run", "Làm"), false);
}

/// Asks for confirmation before a toolbar job (permanent delete); runs it if accepted.
/// Hỏi xác nhận trước một việc của thanh công cụ (xoá vĩnh viễn); đồng ý thì chạy.
pub fn hoi_xac_nhan(bo: &BoDieuKhien, tieu_de: &str, cau: &str, nut: &str, nguy: bool, viec: Viec) {
    TT.with(|t| t.borrow_mut().cho_xac_nhan = Some(ChoXacNhan::Viec(viec)));
    hien_hop(bo, tieu_de, cau, nut, nguy);
}

/// Same dialog, for a dangerous action that is not a `quy_tac` plan.
/// Cùng hộp đó, cho một việc nguy hiểm không phải kế hoạch của `quy_tac`.
pub fn hoi_roi_lam(bo: &BoDieuKhien, tieu_de: &str, cau: &str, nut: &str, viec: Box<dyn FnOnce(&BoDieuKhien)>) {
    TT.with(|t| t.borrow_mut().cho_xac_nhan = Some(ChoXacNhan::Khac(viec)));
    hien_hop(bo, tieu_de, cau, nut, true);
}

/// The confirmation dialog's accept button was clicked.
/// Đã bấm nút đồng ý của hộp xác nhận.
pub fn lam(bo: &BoDieuKhien) {
    if let Some(ui) = bo.ui() {
        ui.global::<GD>().set_hien_xac_nhan(false);
    }
    let cho = TT.with(|t| t.borrow_mut().cho_xac_nhan.take());
    match cho {
        Some(ChoXacNhan::Viec(viec)) => chay_viec(bo, viec),
        Some(ChoXacNhan::Khac(viec)) => viec(bo),
        Some(ChoXacNhan::KeHoach) | None => {
            if dang_chay() {
                return;
            }
            let viec = TT.with(|t| {
                let mut t = t.borrow_mut();
                let kh = t.ke_hoach.take()?;
                let mo_ta = loi::trf!("{} in “{}”", "{} trong «{}»", viec_hoa(&tom_tat(&kh)), ten(&t.thu_muc));
                let n = kh.buoc.len();
                let cau_xong = if n == 1 { loi::trf!("Completed {n} step.", "Đã làm xong {n} bước.") } else { loi::trf!("Completed {n} steps.", "Đã làm xong {n} bước.") };
                Some(Viec { ke_hoach: kh, mo_ta, cau_xong, thu_muc: t.thu_muc.clone(), sau: None })
            });
            if let Some(viec) = viec {
                chay_viec(bo, viec);
            }
        }
    }
}

fn viec_hoa(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(dau) => dau.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

pub fn luu_nhat_ky(thu_muc: &Path, nhat_ky: &NhatKy, mo_ta: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(thu_muc)?;
    let ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let tep = thu_muc.join(format!("{ms:015}.nhat_ky"));
    std::fs::write(&tep, nhat_ky.ghi_van_ban())?;
    std::fs::write(tep.with_extension("mo_ta"), mo_ta)?;
    Ok(tep)
}

fn cau_dang(kh: &KeHoach) -> &'static str {
    let co = |f: fn(&HanhDong) -> bool| kh.buoc.iter().any(|b| f(&b.hanh_dong));
    if co(|h| matches!(h, HanhDong::NenZip { .. })) {
        tr("Compressing…", "Đang nén…")
    } else if co(|h| matches!(h, HanhDong::GiaiNen { .. })) {
        tr("Extracting…", "Đang giải nén…")
    } else if co(|h| matches!(h, HanhDong::Chep { .. })) {
        tr("Copying…", "Đang chép…")
    } else if co(|h| matches!(h, HanhDong::Chuyen { .. })) {
        tr("Moving…", "Đang chuyển…")
    } else if co(|h| matches!(h, HanhDong::VaoThungRac { .. } | HanhDong::XoaVinhVien { .. })) {
        tr("Deleting…", "Đang xoá…")
    } else {
        tr("Working…", "Đang làm…")
    }
}

/// Disk writes running in this process right now (the program waits for them before it ends).
/// Các việc ghi đĩa đang chạy trong tiến trình này (chương trình chờ chúng xong rồi mới kết thúc).
static DANG_GHI: (std::sync::Mutex<usize>, std::sync::Condvar) = (std::sync::Mutex::new(0), std::sync::Condvar::new());
static DANG_THOAT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Held by a thread while it writes to disk. / Luồng giữ trong lúc ghi đĩa.
pub struct GiuGhi(());

impl GiuGhi {
    pub fn moi() -> GiuGhi {
        *DANG_GHI.0.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        GiuGhi(())
    }
}

impl Drop for GiuGhi {
    fn drop(&mut self) {
        *DANG_GHI.0.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
        DANG_GHI.1.notify_all();
    }
}

/// The window is closed, only disk writes are being finished.
/// Cửa sổ đã đóng, chỉ còn làm nốt việc ghi đĩa.
pub fn dang_thoat() -> bool {
    DANG_THOAT.load(Ordering::Relaxed)
}

/// After the window closed: waits for the disk writes of this process (a paused one goes on).
/// Sau khi cửa sổ đóng: chờ các việc ghi đĩa của tiến trình này (việc đang tạm dừng thì chạy tiếp).
pub fn cho_ghi_xong() {
    DANG_THOAT.store(true, Ordering::Relaxed);
    TT.with(|t| {
        if let Some(v) = &t.borrow().dang_chay {
            v.td.tam_dung.store(false, Ordering::Relaxed);
        }
    });
    let mut so = DANG_GHI.0.lock().unwrap_or_else(|e| e.into_inner());
    while *so > 0 {
        so = DANG_GHI.1.wait(so).unwrap_or_else(|e| e.into_inner());
    }
}

/// Runs a disk-writing job on a background thread: progress shows in the status bar, cancellable; when
/// done, saves the log (if undoable), reloads the panes, notifies with an Undo button. If another job is
/// running, notifies and does not run. Big copy / move / delete jobs go to the separate job window
/// instead (src/viec_ngoai.rs): any number of them, and they outlive this window.
/// Chạy một việc ghi đĩa ở luồng nền: tiến độ hiện ở thanh trạng thái, huỷ được; xong thì lưu
/// nhật ký (nếu hoàn tác được), tải lại các ngăn, báo kèm nút Hoàn tác. Đang có việc khác thì
/// báo và không chạy. Việc chép / chuyển / xoá lớn thì giao cho cửa sổ việc tách rời
/// (src/viec_ngoai.rs): bao nhiêu việc cũng được, và chúng sống lâu hơn cửa sổ này.
pub fn chay_viec(bo: &BoDieuKhien, viec: Viec) {
    let cach = if viec_ngoai::dung_duoc() && viec_ngoai::la_viec_tep(&viec.ke_hoach) { viec_ngoai::cach_gui() } else { None };
    if dang_chay() {
        // Something small is running here: this job can still go to the job window.
        // Ở đây đang có việc nhỏ chạy: việc này vẫn giao cho cửa sổ việc được.
        if let Some(cach) = cach {
            let goi = viec_ngoai::GoiViec { mo_ta: viec.mo_ta.clone(), cau_xong: viec.cau_xong.clone(), thu_muc: viec.thu_muc.clone(), ke_hoach: viec.ke_hoach.clone() };
            if let Ok(ma) = viec_ngoai::gui(&cach, &goi) {
                let v = DangChay { cau_xong: viec.cau_xong, thu_muc: viec.thu_muc, sau: viec.sau, td: Default::default(), bat_dau: Instant::now(), mau: Default::default() };
                return theo_viec_ngoai(ma, cau_dang(&goi.ke_hoach).to_string(), viec.mo_ta, v);
            }
        }
        bo.bao(tr("Another task is running; wait for it to finish, then try again.", "Đang có việc khác chạy; chờ xong rồi làm tiếp."));
        return;
    }
    let Viec { ke_hoach, mo_ta, cau_xong, thu_muc, sau } = viec;
    let td = Arc::new(TienDo::default());
    let la_lam_lai = DANG_LAM_LAI.with(|d| d.replace(false));
    TT.with(|t| {
        let mut t = t.borrow_mut();
        t.dang = cau_dang(&ke_hoach).to_string();
        if !la_lam_lai {
            // New action: undone actions can no longer be redone (like Explorer).
            // Việc mới: các lần đã hoàn tác không làm lại được nữa (như Explorer).
            t.lam_lai.clear();
        }
        t.dang_chay = Some(DangChay { cau_xong, thu_muc, sau, td: td.clone(), bat_dau: Instant::now(), mau: Default::default() });
    });
    if let Some(ui) = bo.ui() {
        let gd = ui.global::<GD>();
        gd.set_dang_tam_dung(false);
        gd.set_chi_tiet_viec(SharedString::new());
    }
    cap_nhat();
    bo.dong_bo();
    HEN_GIO_TIEN_DO.with(|h| h.start(TimerMode::Repeated, Duration::from_millis(100), cap_nhat_tien_do));
    let thu_muc_nk = du_lieu::duong("nhat_ky");
    let goi = cach.map(|cach| {
        TT.with(|t| {
            let t = t.borrow();
            let v = t.dang_chay.as_ref().expect("vừa đặt ở trên");
            (cach, viec_ngoai::GoiViec { mo_ta: mo_ta.clone(), cau_xong: v.cau_xong.clone(), thu_muc: v.thu_muc.clone(), ke_hoach: ke_hoach.clone() })
        })
    });
    let giu = GiuGhi::moi();
    std::thread::spawn(move || {
        let _giu = giu;
        if let Some((cach, goi)) = goi {
            if viec_ngoai::nang(&ke_hoach) && !td.da_huy() {
                if let Ok(ma) = viec_ngoai::gui(&cach, &goi) {
                    let (huy, tam_dung) = (td.da_huy(), td.tam_dung.load(Ordering::Relaxed));
                    let _ = slint::invoke_from_event_loop(move || {
                        let Some((v, dang)) = TT.with(|t| {
                            let mut t = t.borrow_mut();
                            let dang = std::mem::take(&mut t.dang);
                            t.dang_chay.take().map(|v| (v, dang))
                        }) else { return };
                        // Clicked while the job was being handed over. / Bấm đúng lúc đang giao việc.
                        if huy || v.td.da_huy() {
                            viec_ngoai::nho(&ma, "huy");
                        } else if tam_dung || v.td.tam_dung.load(Ordering::Relaxed) {
                            viec_ngoai::nho(&ma, "tam_dung");
                        }
                        theo_viec_ngoai(ma, dang, mo_ta, v);
                    });
                    return;
                }
            }
        }
        let nhat_ky = quy_tac::ap_dung_voi(&ke_hoach, &td);
        let tep = if nhat_ky.hoan_tac_duoc() { thu_muc_nk.and_then(|tm| luu_nhat_ky(&tm, &nhat_ky, &mo_ta).ok()) } else { None };
        let _ = slint::invoke_from_event_loop(move || da_lam(nhat_ky, tep, mo_ta));
    });
}

/// Follows a job handed to the job window until its result comes.
/// Theo một việc đã giao cho cửa sổ việc tới khi có kết quả.
fn theo_viec_ngoai(ma: String, dang: String, mo_ta: String, v: DangChay) {
    TT.with(|t| t.borrow_mut().ngoai.push(ViecNgoai { ma, dang, mo_ta, v, tt: None, thay: Instant::now() }));
    HEN_GIO_NGOAI.with(|h| h.start(TimerMode::Repeated, Duration::from_millis(250), xem_viec_ngoai));
    cap_nhat();
    if let Some(bo) = bo_hien_tai() {
        bo.dong_bo();
    }
}

/// App start: shows again the jobs still running since the app was closed; tells about the ones
/// that were cut short.
/// Lúc mở ứng dụng: hiện lại các việc còn chạy từ lần đóng trước; báo các việc đã bị đứt ngang.
fn nhan_lai_viec_ngoai() {
    let (con, dut) = viec_ngoai::xem_lai();
    for (ma, g) in con {
        let v = DangChay { cau_xong: g.cau_xong, thu_muc: g.thu_muc, sau: None, td: Default::default(), bat_dau: Instant::now(), mau: Default::default() };
        theo_viec_ngoai(ma, cau_dang(&g.ke_hoach).to_string(), g.mo_ta, v);
    }
    if let (Some(dau), Some(bo)) = (dut.first(), bo_hien_tai()) {
        bo.bao(&loi::trf!("The last job was cut short: {dau}. Check the destination and run it again if needed; a file ending in “.dang-chep” there is an unfinished copy and can be deleted.", "Lần trước có việc bị đứt giữa chừng: {dau}. Hãy xem lại ở nơi đến, thiếu thì làm lại; tệp đuôi «.dang-chep» ở đó là bản chép dở, xoá được."));
    }
}

fn xem_viec_ngoai() {
    /// The job window needs a moment to start; after this long without one, the job is lost.
    /// Cửa sổ việc cần một lúc để mở; quá chừng này mà không thấy thì coi như việc đã đứt.
    const CHO_MO: Duration = Duration::from_secs(10);
    let co_cua_so = viec_ngoai::dang_mo();
    let mut xong = Vec::new();
    let con = TT.with(|t| {
        let mut t = t.borrow_mut();
        let mut i = 0;
        while i < t.ngoai.len() {
            if co_cua_so {
                t.ngoai[i].thay = Instant::now();
            }
            let kq = viec_ngoai::lay_ket_qua(&t.ngoai[i].ma).or_else(|| {
                (t.ngoai[i].thay.elapsed() > CHO_MO).then(|| viec_ngoai::KetQuaViec {
                    loi: Some((0, tr("the job window stopped before finishing; check the destination", "cửa sổ việc bị dừng trước khi xong; hãy xem lại ở nơi đến").into())),
                    ..Default::default()
                })
            });
            if let Some(kq) = kq {
                let n = t.ngoai.remove(i);
                viec_ngoai::don(&n.ma);
                xong.push((n, kq));
                continue;
            }
            if let Some(tt) = viec_ngoai::doc_tinh_trang(&t.ngoai[i].ma) {
                t.ngoai[i].tt = Some(tt);
            }
            i += 1;
        }
        !t.ngoai.is_empty()
    });
    if !con {
        HEN_GIO_NGOAI.with(|h| h.stop());
    }
    for (n, kq) in xong {
        let mut nhat_ky = kq.nhat_ky;
        nhat_ky.loi = kq.loi.map(|(chi_so, thong_bao)| quy_tac::LoiBuoc {
            chi_so,
            hanh_dong: HanhDong::XoaThuMucRong { duong: PathBuf::new() },
            thong_bao,
        });
        bao_xong(n.v, nhat_ky, kq.tep_nhat_ky, n.mo_ta, kq.so_bo_qua);
    }
    ve_viec_ngoai();
}

/// Shows the job window's progress in the status bar (when nothing is running in this process).
/// Hiện tiến độ của cửa sổ việc ở thanh trạng thái (khi tiến trình này không có việc nào chạy).
fn ve_viec_ngoai() {
    let Some(ui) = bo_hien_tai().and_then(|bo| bo.ui()) else { return };
    let gd = ui.global::<GD>();
    let Some((co, tt)) = TT.with(|t| {
        let t = t.borrow();
        t.dang_chay.is_none().then(|| (!t.ngoai.is_empty(), t.ngoai.first().and_then(|n| n.tt)))
    }) else { return };
    gd.set_co_the_huy(co);
    gd.set_viec_o_cua_so_rieng(co);
    gd.set_dang_tam_dung(tt.is_some_and(|t| t.tam_dung));
    let phan = |(a, b): (u64, u64)| (b > 0).then(|| (a as f64 / b as f64).min(1.0) as f32);
    gd.set_tien_do(tt.and_then(|t| phan(t.byte).or(phan(t.muc))).unwrap_or(-1.0));
    gd.set_viec_dang_chay(viec_nen().into());
}

/// "Details" in the status bar: brings up the job window, or the small sheet for a job of this process.
/// "Chi tiết" ở thanh trạng thái: đưa cửa sổ việc lên, hoặc mở bảng nhỏ cho việc của tiến trình này.
fn xem_viec() {
    let ngoai = TT.with(|t| {
        let t = t.borrow();
        if t.dang_chay.is_some() { None } else { t.ngoai.first().map(|n| (n.ma.clone(), n.tt.map(|t| t.pid))) }
    });
    match ngoai {
        Some((ma, pid)) => {
            if let Some(pid) = pid {
                // SAFETY: plain call, no pointers: lets the job window come to the foreground.
                // SAFETY: lời gọi thường, không con trỏ: cho cửa sổ việc được lên tiền cảnh.
                unsafe { windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(pid) };
            }
            viec_ngoai::nho(&ma, "hien");
        }
        None => {
            if let Some(ui) = bo_hien_tai().and_then(|bo| bo.ui()) {
                let gd = ui.global::<GD>();
                gd.set_hien_chi_tiet_viec(!gd.get_hien_chi_tiet_viec());
            }
        }
    }
}

/// Jobs still running in the job window (sent by this window).
/// Số việc còn chạy ở cửa sổ việc (do cửa sổ này gửi).
pub fn so_viec_ngoai() -> usize {
    TT.with(|t| t.borrow().ngoai.len())
}

/// Running-job text for the status bar (with byte counts while copying); empty means none.
/// Câu việc đang chạy cho thanh trạng thái (kèm số byte khi đang chép); trống là không có.
pub fn viec_nen() -> String {
    TT.with(|t| {
        let t = t.borrow();
        if let (None, true, Some(n)) = (&t.dang_chay, t.dang.is_empty(), t.ngoai.first()) {
            let mut cau = match n.tt {
                Some(tt) if tt.cho => tr("Waiting", "Đang chờ").to_string(),
                Some(tt) if tt.tam_dung => tr("Paused", "Đã tạm dừng").to_string(),
                _ => n.dang.trim_end_matches('…').to_string(),
            };
            if let Some(tt) = n.tt.filter(|t| t.byte.1 > 0) {
                cau += &format!(" {} / {}", loi::dinh_dang::kich_thuoc(tt.byte.0), loi::dinh_dang::kich_thuoc(tt.byte.1));
            } else if let Some(tt) = n.tt.filter(|t| t.muc.1 > 0) {
                cau += &format!(" {} / {}", tt.muc.0, tt.muc.1);
            }
            if t.ngoai.len() > 1 {
                cau += &loi::trf!(" (+{} more)", " (+{} việc)", t.ngoai.len() - 1);
            }
            return cau;
        }
        if let Some(v) = &t.dang_chay {
            let dang = if v.td.tam_dung.load(Ordering::Relaxed) { tr("Paused", "Đã tạm dừng") } else { t.dang.trim_end_matches('…') };
            let tong = v.td.tong.load(Ordering::Relaxed);
            if tong > 0 {
                let xong = v.td.xong.load(Ordering::Relaxed).min(tong);
                return format!("{dang} {} / {}", loi::dinh_dang::kich_thuoc(xong), loi::dinh_dang::kich_thuoc(tong));
            }
            if v.td.tam_dung.load(Ordering::Relaxed) {
                return dang.to_string();
            }
        }
        t.dang.clone()
    })
}

fn cap_nhat_tien_do() {
    let Some(bo) = bo_hien_tai() else { return };
    let Some(ui) = bo.ui() else { return };
    let gd = ui.global::<GD>();
    let phan = TT.with(|t| {
        t.borrow_mut().dang_chay.as_mut().map(|v| {
            let tong = v.td.tong.load(Ordering::Relaxed);
            let xong = v.td.xong.load(Ordering::Relaxed);
            let bay_gio = Instant::now();
            v.mau.push_back((bay_gio, xong));
            while v.mau.front().is_some_and(|(luc, _)| bay_gio.duration_since(*luc) > Duration::from_secs(3)) {
                v.mau.pop_front();
            }
            let (luc_dau, xong_dau) = v.mau.front().copied().unwrap_or((bay_gio, xong));
            let giay = bay_gio.duration_since(luc_dau).as_secs_f64();
            let toc_do = if giay >= 0.5 { Some(xong.saturating_sub(xong_dau) as f64 / giay) } else { None };
            let tam_dung = v.td.tam_dung.load(Ordering::Relaxed);
            let chi_tiet = chi_tiet_viec(
                (v.td.muc_xong.load(Ordering::Relaxed), v.td.muc_tong.load(Ordering::Relaxed)),
                (xong, tong),
                if tam_dung { None } else { toc_do },
                tam_dung,
            );
            let p = if tong > 0 { (xong as f64 / tong as f64).min(1.0) as f32 } else { -1.0 };
            (p, chi_tiet, tam_dung)
        })
    });
    match phan {
        Some((p, chi_tiet, tam_dung)) => {
            gd.set_tien_do(p);
            gd.set_co_the_huy(true);
            gd.set_viec_o_cua_so_rieng(false);
            gd.set_dang_tam_dung(tam_dung);
            gd.set_chi_tiet_viec(chi_tiet.into());
            gd.set_viec_dang_chay(viec_nen().into());
        }
        None => HEN_GIO_TIEN_DO.with(|h| h.stop()),
    }
}

/// "Details" panel of the running job: item count, byte count, speed, time remaining.
/// Bảng "Chi tiết" của việc đang chạy: số mục, số byte, tốc độ, thời gian còn lại.
pub fn chi_tiet_viec(muc: (u64, u64), byte: (u64, u64), toc_do: Option<f64>, tam_dung: bool) -> String {
    let (muc_xong, muc_tong) = muc;
    let (xong, tong) = byte;
    let mut dong = Vec::new();
    if muc_tong > 0 {
        dong.push(loi::trf!("Items: {} / {}", "Mục: {} / {}", muc_xong.min(muc_tong), muc_tong));
    }
    if tong > 0 {
        dong.push(loi::trf!(
            "Size: {} / {}",
            "Dung lượng: {} / {}",
            loi::dinh_dang::kich_thuoc(xong.min(tong)),
            loi::dinh_dang::kich_thuoc(tong)
        ));
    }
    if tam_dung {
        dong.push(tr("Paused: click Resume to continue.", "Đã tạm dừng: bấm Tiếp tục để làm tiếp.").into());
    } else if let Some(v) = toc_do.filter(|_| tong > 0) {
        dong.push(loi::trf!("Speed: {}/s", "Tốc độ: {}/giây", loi::dinh_dang::kich_thuoc(v.max(0.0) as u64)));
        if v >= 1.0 {
            let giay = (tong.saturating_sub(xong) as f64 / v).ceil() as u64;
            dong.push(loi::trf!("Time left: {}", "Còn lại: {}", thoi_gian(giay)));
        }
    }
    dong.join("\n")
}

/// "about 5 seconds", "about 3 minutes", "about 1 hour 20 minutes".
/// "khoảng 5 giây", "khoảng 3 phút", "khoảng 1 giờ 20 phút".
fn thoi_gian(giay: u64) -> String {
    match giay {
        0..=59 => loi::trf!("about {} s", "khoảng {} giây", giay.max(1)),
        60..=3599 => loi::trf!("about {} min", "khoảng {} phút", giay.div_ceil(60)),
        _ => loi::trf!("about {} hr {} min", "khoảng {} giờ {} phút", giay / 3600, (giay % 3600) / 60),
    }
}

/// The user clicked "Cancel" in the status bar: stops the running job (a half-copied step is deleted).
/// Người dùng bấm "Huỷ" ở thanh trạng thái: dừng việc đang chạy (bước đang chép dở bị xoá).
pub fn huy_viec() {
    TT.with(|t| {
        if let Some(v) = &t.borrow().dang_chay {
            v.td.huy.store(true, Ordering::Relaxed);
            v.td.tam_dung.store(false, Ordering::Relaxed);
        } else if let Some(n) = t.borrow().ngoai.first() {
            viec_ngoai::nho(&n.ma, "huy");
        }
    });
}

/// "Pause" / "Resume" in the status bar.
/// "Tạm dừng" / "Tiếp tục" ở thanh trạng thái.
pub fn tam_dung_viec() {
    let tam_dung = TT.with(|t| {
        if let (None, Some(n)) = (&t.borrow().dang_chay, t.borrow().ngoai.first()) {
            viec_ngoai::nho(&n.ma, "tam_dung");
            return None;
        }
        t.borrow().dang_chay.as_ref().map(|v| {
            let moi = !v.td.tam_dung.load(Ordering::Relaxed);
            v.td.tam_dung.store(moi, Ordering::Relaxed);
            moi
        })
    });
    if let (Some(tam_dung), Some(bo)) = (tam_dung, bo_hien_tai()) {
        if let Some(ui) = bo.ui() {
            ui.global::<GD>().set_dang_tam_dung(tam_dung);
        }
        cap_nhat_tien_do();
    }
}

fn da_lam(nhat_ky: NhatKy, tep: Option<PathBuf>, mo_ta: String) {
    HEN_GIO_TIEN_DO.with(|h| h.stop());
    let Some(bo) = bo_hien_tai() else { return };
    if let Some(ui) = bo.ui() {
        let gd = ui.global::<GD>();
        gd.set_tien_do(-1.0);
        gd.set_co_the_huy(false);
        gd.set_dang_tam_dung(false);
        gd.set_hien_chi_tiet_viec(false);
        gd.set_chi_tiet_viec(SharedString::new());
    }
    let Some(v) = TT.with(|t| {
        let mut t = t.borrow_mut();
        t.dang.clear();
        t.dang_chay.take()
    }) else { return };
    bao_xong(v, nhat_ky, tep, mo_ta, 0);
    ve_viec_ngoai();
}

/// A job ended (here or in the job window): message, reload, the extra work, the undo entry.
/// Một việc đã xong (ở đây hay ở cửa sổ việc): câu báo, tải lại, việc kèm theo, mục hoàn tác.
fn bao_xong(v: DangChay, nhat_ky: NhatKy, tep: Option<PathBuf>, mo_ta: String, so_bo_qua: usize) {
    let Some(bo) = bo_hien_tai() else { return };
    let ms = v.bat_dau.elapsed().as_secs_f64() * 1000.0;
    let lam_duoc = nhat_ky.da_lam.len();
    let mut cau = match &nhat_ky.loi {
        None if so_bo_qua > 0 => loi::trf!("{mo_ta}: finished, {so_bo_qua} skipped.", "{mo_ta}: đã xong, bỏ qua {so_bo_qua} mục."),
        None => v.cau_xong.clone(),
        Some(_) if nhat_ky.da_huy => loi::trf!("Canceled. {}/{} steps done.", "Đã huỷ. Làm được {}/{} bước.", lam_duoc, nhat_ky.so_buoc),
        Some(l) if nhat_ky.so_buoc == 1 => loi::trf!("Couldn't do it: {}", "Không làm được: {}", rut_gon(&l.thong_bao, &v.thu_muc)),
        Some(l) => loi::trf!(
            "{}/{} steps done; stopped at step {}: {}",
            "Làm được {}/{} bước, dừng ở bước {}: {}",
            lam_duoc,
            nhat_ky.so_buoc,
            l.chi_so + 1,
            rut_gon(&l.thong_bao, &v.thu_muc)
        ),
    };
    if nhat_ky.loi.is_some() && !nhat_ky.da_huy && so_bo_qua > 0 {
        cau += &loi::trf!(" Skipped: {so_bo_qua}.", " Bỏ qua: {so_bo_qua}.");
    }
    let hoan_tac_duoc = nhat_ky.hoan_tac_duoc();
    TT.with(|t| {
        let mut t = t.borrow_mut();
        t.bao_cuoi = cau.clone();
        t.ms_cuoi = Some(ms);
    });
    bo.tai_lai_cac_ngan();
    if let Some(sau) = v.sau {
        sau(bo.as_ref(), &nhat_ky);
    }
    if hoan_tac_duoc {
        TT.with(|t| {
            let mut t = t.borrow_mut();
            t.lich_su.push(LanLam { nhat_ky, tep, mo_ta });
            if t.lich_su.len() > SO_LAN_GIU {
                t.lich_su.remove(0);
            }
        });
        bo.bao_co_nut(&cau, tr("Undo", "Hoàn tác"));
    } else {
        bo.bao(&cau);
    }
    cap_nhat();
    bo.dong_bo();
}

/// Undoes the most recent action (Ctrl+Z, the button on the notification or in the Agent pane).
/// Hoàn tác lần làm gần nhất (Ctrl+Z, nút trên thông báo hoặc trong khung Agent).
pub fn hoan_tac(bo: &BoDieuKhien) {
    if dang_chay() {
        bo.bao(tr("A task is running; wait for it to finish, then undo.", "Đang có việc chạy; chờ xong rồi hoàn tác."));
        return;
    }
    let Some(lan) = TT.with(|t| t.borrow_mut().lich_su.pop()) else {
        bo.bao(tr("Nothing left to undo.", "Không còn việc nào để hoàn tác."));
        return;
    };
    bo.tat_thong_bao();
    dat_dang(tr("Undoing…", "Đang hoàn tác…"));
    let bat_dau = Instant::now();
    // Items returned to their old place (rename, move, Recycle Bin): reselect after reload.
    // Mục trở về chỗ cũ (đổi tên, chuyển, Thùng rác): chọn lại sau khi tải.
    let tro_ve: Option<PathBuf> = lan.nhat_ky.da_lam.iter().find_map(|v| match v {
        quy_tac::ViecDaLam::DoiTen { tu, .. } | quy_tac::ViecDaLam::Chuyen { tu, .. } => Some(tu.clone()),
        quy_tac::ViecDaLam::VaoThungRac { duong, .. } => Some(duong.clone()),
        _ => None,
    });
    let giu = GiuGhi::moi();
    std::thread::spawn(move || {
        let _giu = giu;
        let kq = quy_tac::hoan_tac(&lan.nhat_ky);
        // Fully undone: prepare a redo plan (in the background, since it includes disk checks).
        // Hoàn tác trọn vẹn: lập sẵn kế hoạch làm lại (ở nền, vì có bước kiểm tra đĩa).
        let lam_lai = kq.tron_ven().then(|| quy_tac::ke_hoach_lam_lai(&lan.nhat_ky)).filter(|kh| !kh.trong());
        if let Some(tep) = &lan.tep {
            // Mark as undone so the next launch no longer offers it.
            // Đánh dấu đã hoàn tác để lần mở sau không đề nghị nữa.
            let _ = std::fs::rename(tep, tep.with_extension("da_hoan_tac"));
        }
        let _ = slint::invoke_from_event_loop(move || {
            let Some(bo) = bo_hien_tai() else { return };
            let thu_muc = TT.with(|t| t.borrow().thu_muc.clone());
            let mut cau = if kq.tron_ven() {
                loi::trf!("Undone: {}.", "Đã hoàn tác: {}.", lan.mo_ta)
            } else {
                let loi = kq.viec.iter().find(|v| !v.thanh_cong).map(|v| rut_gon(&v.thong_bao, &thu_muc)).unwrap_or_default();
                loi::trf!("Undid {}/{} actions; error: {loi}", "Hoàn tác {}/{} việc; lỗi: {loi}", kq.viec.len() - kq.so_loi(), kq.viec.len())
            };
            if !kq.can_tu_khoi_phuc.is_empty() {
                let n = kq.can_tu_khoi_phuc.len();
                cau.push_str(&if n == 1 {
                    loi::trf!(" {n} file must be restored from the Recycle Bin by hand.", " {n} tệp cần tự khôi phục từ Thùng rác.")
                } else {
                    loi::trf!(" {n} files must be restored from the Recycle Bin by hand.", " {n} tệp cần tự khôi phục từ Thùng rác.")
                });
            }
            TT.with(|t| {
                let mut t = t.borrow_mut();
                t.dang.clear();
                t.bao_cuoi = cau.clone();
                t.ms_cuoi = Some(bat_dau.elapsed().as_secs_f64() * 1000.0);
                if let Some(ke_hoach) = lam_lai {
                    t.lam_lai.push(LanLamLai { ke_hoach, mo_ta: lan.mo_ta.clone() });
                    if t.lam_lai.len() > SO_LAN_GIU {
                        t.lam_lai.remove(0);
                    }
                }
            });
            bo.tai_lai_cac_ngan();
            if let (Some(p), Some(cha)) = (tro_ve.as_ref(), tro_ve.as_ref().and_then(|p| p.parent())) {
                let ten_tv = ten(p);
                let khoa_cha = quy_tac::kiem_tra::khoa(cha);
                bo.sua(|t| {
                    for n in t.tab_hien_mut().ngan.iter_mut() {
                        if quy_tac::kiem_tra::khoa(n.duong_dan()) == khoa_cha {
                            n.chon_khi_tai_xong(ten_tv.clone());
                        }
                    }
                });
            }
            bo.bao(&cau);
            cap_nhat();
            bo.dong_bo();
        });
    });
}

/// Redoes the action just undone (Ctrl+Y, "…" ▸ Redo).
/// Làm lại lần vừa hoàn tác (Ctrl+Y, "…" ▸ Làm lại).
pub fn lam_lai(bo: &BoDieuKhien) {
    if dang_chay() {
        bo.bao(tr("A task is running; wait for it to finish, then redo.", "Đang có việc chạy; chờ xong rồi làm lại."));
        return;
    }
    let Some(lan) = TT.with(|t| t.borrow_mut().lam_lai.pop()) else {
        bo.bao(tr("Nothing left to redo.", "Không còn việc nào để làm lại."));
        return;
    };
    let LanLamLai { mut ke_hoach, mo_ta } = lan;
    // The disk may have changed since the undo: recheck right before doing it.
    // Đĩa có thể đã đổi từ lúc hoàn tác: kiểm tra lại ngay trước khi làm.
    for b in ke_hoach.buoc.iter_mut() {
        b.xung_dot = None;
    }
    quy_tac::kiem_tra(&mut ke_hoach);
    let thu_muc = ke_hoach.buoc.first().and_then(|b| b.hanh_dong.dich().or(b.hanh_dong.nguon())).and_then(|p| p.parent()).map(Path::to_path_buf).unwrap_or_default();
    if let Some(x) = ke_hoach.buoc.iter().find_map(|b| b.xung_dot.as_ref()) {
        bo.bao(&loi::trf!("Couldn't redo: {}.", "Không làm lại được: {}.", rut_gon(&x.to_string(), &thu_muc)));
        cap_nhat();
        return;
    }
    if ke_hoach.trong() {
        bo.bao(tr("Nothing to redo.", "Không còn gì để làm lại."));
        cap_nhat();
        return;
    }
    let ghi_chu = if ke_hoach.ghi_chu.is_empty() { String::new() } else { format!(" ({})", ke_hoach.ghi_chu.join("; ")) };
    let viec = Viec { ke_hoach, cau_xong: loi::trf!("Redone: {mo_ta}.{ghi_chu}", "Đã làm lại: {mo_ta}.{ghi_chu}"), mo_ta, thu_muc, sau: None };
    DANG_LAM_LAI.with(|d| d.set(true));
    chay_viec(bo, viec);
    DANG_LAM_LAI.with(|d| d.set(false));
}

/// For self-test mode printing: running job, last message, plan being viewed (step count, uncertain
/// count, indices of conflicting steps), ms of the most recent job, number of actions still undoable.
/// Cho chế độ tự chạy in ra: việc đang chạy, câu báo cuối, kế hoạch đang xem (số bước, số chưa
/// chắc, chỉ số các bước xung đột), số ms của việc gần nhất, số lần còn hoàn tác được.
pub fn trang_thai_in() -> (String, String, Option<(usize, usize, Vec<usize>)>, Option<f64>, usize) {
    TT.with(|t| {
        let t = t.borrow();
        let kh = t.ke_hoach.as_ref().map(|k| {
            let xung_dot = k.buoc.iter().enumerate().filter(|(_, b)| b.xung_dot.is_some()).map(|(i, _)| i).collect();
            (k.buoc.len(), k.so_khong_chac(), xung_dot)
        });
        (t.dang.clone(), t.bao_cuoi.clone(), kh, t.ms_cuoi, t.lich_su.len())
    })
}

/// Whether a job is running in the background (planning, doing, undoing).
/// Đang có việc chạy ở nền không (lập kế hoạch, làm, hoàn tác).
pub fn dang_chay() -> bool {
    TT.with(|t| !t.borrow().dang.is_empty())
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn chi_tiet_viec_du_dong() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        let c = chi_tiet_viec((3, 10), (50 * 1024 * 1024, 100 * 1024 * 1024), Some(10.0 * 1024.0 * 1024.0), false);
        assert!(c.contains("Mục: 3 / 10"), "{c}");
        assert!(c.contains("Dung lượng:"), "{c}");
        assert!(c.contains("Tốc độ:"), "{c}");
        assert!(c.contains("Còn lại: khoảng 5 giây"), "{c}");
        let d = chi_tiet_viec((1, 2), (5, 10), Some(1.0), true);
        assert!(d.contains("Đã tạm dừng") && !d.contains("Tốc độ"), "{d}");
        assert_eq!(thoi_gian(90), "khoảng 2 phút");
        assert_eq!(thoi_gian(3700), "khoảng 1 giờ 1 phút");
        // A job that does not copy (rename...): only item counts.
        // Việc không chép (đổi tên...): chỉ có số mục.
        assert_eq!(chi_tiet_viec((1, 4), (0, 0), None, false), "Mục: 1 / 4");
    }
}
