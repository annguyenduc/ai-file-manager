//! Command bar commands and shortcuts: New, Cut, Copy, Paste, Rename (F2), Copy
//! path, Delete (Delete), Permanently delete (Shift+Delete), Sort, Move/Copy to the other pane.
//!
//! Disk-writing commands build a plan with `quy_tac::thao_tac` then run it via [`quy_tac_gd::chay_viec`]
//! (background thread, log, Undo / Redo). Done immediately, no prompt; only permanent delete asks
//! for confirmation. Name conflicts on paste, drop, move / copy to the other pane: ask like Explorer ([`trung_ten`]:
//! replace / skip / choose per file; same-name folders are merged); creating new auto-appends " (2)". Renaming
//! to an existing name: not done, the reason is shown (no overwrite).
//!
//! Also: "New ▸" Windows ShellNew file types ([`moi_mau`]), "Compress to ZIP file" and "Extract
//! all" (the `NenZip` / `GiaiNen` steps of `quy_tac`, which only create new files so undo moves them
//! to the Recycle Bin), Explorer-style drag and drop ([`keo_tha`]).
//!
//! Multi-select (Ctrl / Shift + click, Ctrl+A, Shift + arrows): cut, copy, delete, copy
//! path, move / copy to the other pane apply to all selected items; rename applies to one item only
//! (the focused item).
//! Lệnh của thanh công cụ và phím tắt: Mới, Cắt, Chép, Dán, Đổi tên (F2), Sao chép đường
//! dẫn, Xoá (Delete), Xoá vĩnh viễn (Shift+Delete), Sắp xếp, Chuyển/Chép sang ngăn bên kia.
//!
//! Lệnh ghi đĩa dựng kế hoạch bằng `quy_tac::thao_tac` rồi chạy qua [`quy_tac_gd::chay_viec`]
//! (luồng nền, nhật ký, Hoàn tác / Làm lại). Làm ngay, không hỏi; chỉ xoá vĩnh viễn mới hỏi
//! lại. Trùng tên khi dán, thả, chuyển / chép sang ngăn kia: hỏi như Explorer ([`trung_ten`]:
//! thay / bỏ qua / chọn từng tệp; thư mục cùng tên thì gộp); tạo mới thì tự thêm " (2)". Đổi
//! tên sang tên đã có: không làm, báo lý do (không ghi đè).
//!
//! Thêm: "Mới ▸" các loại tệp ShellNew của Windows ([`moi_mau`]), "Nén thành tệp ZIP" và "Giải
//! nén tất cả" (bước `NenZip` / `GiaiNen` của `quy_tac`, chỉ tạo tệp mới nên hoàn tác là đưa
//! vào Thùng rác), kéo thả kiểu Explorer ([`keo_tha`]).
//!
//! Chọn nhiều mục (Ctrl / Shift + bấm, Ctrl+A, Shift + mũi tên): cắt, chép, xoá, sao chép
//! đường dẫn, chuyển / chép sang ngăn kia áp lên mọi mục đang chọn; đổi tên chỉ một mục
//! (mục đang trỏ).

use crate::dieu_khien::BoDieuKhien;
use crate::quy_tac_gd::{self, rut_gon, ten, Viec};
use crate::{bang_tam, che_do, thiet_bi, tim_ca_may, GD};
use loi::{Cot, SapXep};
use quy_tac::{thao_tac, HanhDong, KeHoach, XungDot};
use slint::{ComponentHandle, SharedString, Timer, TimerMode};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::time::Duration;

// The three modules of the file commands part are declared here (do not edit the other team's main.rs).
// Ba mô-đun của phần lệnh tệp khai báo ở đây (không sửa main.rs của nhóm khác).
#[path = "keo_tha.rs"]
pub mod keo_tha;
#[path = "moi_mau.rs"]
pub mod moi_mau;
#[path = "trung_ten.rs"]
pub mod trung_ten;

thread_local! {
    /// Renaming in place at a row: (pane id, item path).
    /// Đang đổi tên tại hàng: (mã ngăn, đường dẫn mục).
    static DOI_TEN: RefCell<Option<(u64, PathBuf)>> = const { RefCell::new(None) };
    /// Just created: once the pane finishes loading, select this item and start renaming right away.
    /// Vừa tạo mới: khi ngăn tải xong thì chọn mục này và vào đổi tên ngay.
    static CHO_DOI_TEN: RefCell<Option<(u64, PathBuf)>> = const { RefCell::new(None) };
    static HEN_GIO_BANG_TAM: Timer = Timer::default();
    static SO_BANG_TAM: Cell<Option<u32>> = const { Cell::new(None) };
    /// "New ▸" file types read from ShellNew (same order as GD.loai_moi).
    /// Các loại tệp của "Mới ▸" đọc từ ShellNew (cùng thứ tự với GD.loai_moi).
    static LOAI_MOI: RefCell<Vec<moi_mau::LoaiMoi>> = const { RefCell::new(Vec::new()) };
}

/// Picks the clipboard mode (internal during auto-run) and watches the clipboard to enable/disable Paste.
/// Chọn chế độ bảng tạm (nội bộ khi tự chạy) và theo dõi bảng tạm để bật/tắt nút Dán.
pub fn khoi_tao(bo: &BoDieuKhien, noi_bo: bool) {
    bang_tam::dat_noi_bo(noi_bo);
    xem_bang_tam(bo);
    noi_gd(bo);
    // "New ▸" file types (registry read only).
    // Loại tệp "Mới ▸" (chỉ đọc registry).
    let loai = moi_mau::doc();
    if let Some(ui) = bo.ui() {
        let ds: Vec<crate::MucMoiGD> = loai.iter().map(|l| crate::MucMoiGD { ten: l.ten.as_str().into(), duoi: l.duoi.as_str().into() }).collect();
        ui.global::<GD>().set_loai_moi(slint::ModelRc::new(slint::VecModel::from(ds)));
    }
    LOAI_MOI.with(|l| *l.borrow_mut() = loai);
    // OLE drag and drop: not registered in auto-run mode (no mouse use, no real drag and drop accepted).
    // Kéo thả OLE: không gắn ở chế độ tự chạy (không đụng chuột, không nhận kéo thả thật).
    if !noi_bo {
        keo_tha::khoi_tao(bo);
    }
    HEN_GIO_BANG_TAM.with(|h| {
        h.start(TimerMode::Repeated, Duration::from_millis(500), || {
            if let Some(bo) = crate::dieu_khien::bo_hien_tai() {
                xem_bang_tam(&bo);
            }
        })
    });
}

/// When the clipboard changes, check again whether there are files to paste (only asks Windows for the sequence number, very cheap).
/// Wires the callbacks of the file commands part (name conflict dialog, pause, New ▸, drag and drop).
/// Bảng tạm đổi thì xem lại có tệp để dán không (chỉ hỏi Windows số thứ tự, rất nhẹ).
/// Nối các lời gọi lại của phần lệnh tệp (hộp trùng tên, tạm dừng, Mới ▸, kéo thả).
fn noi_gd(bo: &BoDieuKhien) {
    let Some(ui) = bo.ui() else { return };
    let gd = ui.global::<GD>();
    fn voi(f: impl FnOnce(&BoDieuKhien)) {
        if let Some(bo) = crate::dieu_khien::bo_hien_tai() {
            f(&bo);
        }
    }
    gd.on_giai_trung_ten(|kieu| voi(|bo| trung_ten::giai(bo, kieu)));
    gd.on_doi_giu_trung_ten(|hang, ben_nguon, gia_tri| voi(|bo| trung_ten::doi_giu(bo, hang, ben_nguon, gia_tri)));
    gd.on_xong_trung_ten(|| voi(trung_ten::xong_danh_sach));
    gd.on_huy_trung_ten(|| voi(trung_ten::huy));
    gd.on_tam_dung_viec(quy_tac_gd::tam_dung_viec);
    gd.on_tao_moi_loai(|vi_tri| voi(|bo| tao_moi_loai(bo, vi_tri)));
    gd.on_keo_qua(keo_tha::bao_qua);
}

fn xem_bang_tam(bo: &BoDieuKhien) {
    let so = bang_tam::so_thu_tu();
    if SO_BANG_TAM.with(|s| s.replace(Some(so))) == Some(so) {
        return;
    }
    if let Some(ui) = bo.ui() {
        ui.global::<GD>().set_co_dan(bang_tam::co_tep());
    }
}

fn hwnd(bo: &BoDieuKhien) -> isize {
    bo.ui().and_then(|ui| che_do::hwnd(&ui)).unwrap_or(0)
}

/// The focused item of the active pane (for rename).
/// Mục đang trỏ của ngăn hoạt động (để đổi tên).
struct Chon {
    so: usize,
    ma: u64,
    hang: usize,
    duong: PathBuf,
    ten: String,
    la_thu_muc: bool,
}

/// The selected items of the active pane (at least one).
/// Các mục đang chọn của ngăn hoạt động (ít nhất một).
struct CacChon {
    ma: u64,
    thu_muc: PathBuf,
    /// (path, name, is folder) in display order.
    /// (đường dẫn, tên, là thư mục) theo thứ tự đang hiện.
    muc: Vec<(PathBuf, String, bool)>,
    /// Name of the item to select after these items disappear (the row right after the last
    /// selected item, otherwise the row before the first selected item).
    /// Tên mục sẽ chọn sau khi các mục này biến mất (hàng kế tiếp sau mục chọn
    /// cuối, không thì hàng trước mục chọn đầu).
    ke_ben: Option<String>,
}

/// Quotes a name: “name” in English, «name» in Vietnamese.
/// Đặt tên trong ngoặc: “tên” khi tiếng Anh, «tên» khi tiếng Việt.
pub(crate) fn ngoac(ten: &str) -> String {
    loi::trf!("“{ten}”", "«{ten}»")
}

/// "N items" / "N mục" for a plain count.
/// "N mục" cho một số đếm thường.
fn n_muc(n: usize) -> String {
    crate::xem_gd::n_muc(n, &n.to_string())
}

impl CacChon {
    fn duong(&self) -> Vec<PathBuf> {
        self.muc.iter().map(|(d, _, _)| d.clone()).collect()
    }
    /// "«a.txt»" for one item, "3 items" for several.
    /// "«a.txt»" khi một mục, "3 mục" khi nhiều.
    fn goi(&self) -> String {
        match self.muc.as_slice() {
            [(_, ten, _)] => ngoac(ten),
            ds => n_muc(ds.len()),
        }
    }
}

/// Whether the active pane can be used for file commands: returns (pane number, pane id, open folder).
/// Ngăn hoạt động dùng được cho lệnh tệp không: trả (số ngăn, mã ngăn, thư mục đang mở).
fn ngan_dung_duoc(bo: &BoDieuKhien) -> Result<(usize, u64, PathBuf), String> {
    let t = bo.trang_thai.borrow();
    let tab = t.tab_hien();
    if tim_ca_may::dang_hien() && tab.hoat_dong == 0 {
        return Err(loi::ngon_ngu::tr("File commands don't work on whole-PC search results yet: open the containing folder first (Enter).", "Lệnh tệp chưa dùng được trên kết quả tìm cả máy: mở thư mục chứa tệp trước (Enter).").into());
    }
    let ngan = tab.ngan_hd();
    if ngan.dang_tai() {
        return Err(loi::ngon_ngu::tr("The folder is still loading; try again in a moment.", "Thư mục đang liệt kê, thử lại sau giây lát.").into());
    }
    if ngan.loi().is_some() {
        return Err(loi::ngon_ngu::tr("This folder couldn't be opened, so this command can't run.", "Thư mục này không mở được nên không làm được lệnh này.").into());
    }
    if let Some(vt) = ngan.vi_tri_ao() {
        return Err(loi::trf!("File commands don't work in {} yet: open the folder that contains the item first.", "Lệnh tệp chưa dùng được ở {}: mở thư mục chứa mục trước.", vt.ten()));
    }
    Ok((tab.hoat_dong, ngan.ma(), ngan.duong_dan().to_path_buf()))
}

/// Paste and New need a real open folder (not search results).
/// Dán, tạo mới cần một thư mục thật đang mở (không phải kết quả tìm).
fn thu_muc_that(bo: &BoDieuKhien) -> Result<(usize, u64, PathBuf), String> {
    let v = ngan_dung_duoc(bo)?;
    if bo.trang_thai.borrow().ngan_hd().dang_o_tim() {
        return Err(loi::ngon_ngu::tr("You're viewing search results: clear the search box (Esc) to return to the folder, then try again.", "Đang xem kết quả tìm: xoá ô tìm (Esc) để về thư mục rồi làm lại.").into());
    }
    // A library, a network computer: several places at once, nowhere to paste or create.
    // Một thư viện, một máy trong mạng: nhiều nơi cùng lúc, không có chỗ để dán hay tạo.
    let t = bo.trang_thai.borrow();
    if !t.ngan_hd().la_thu_muc_that() {
        let noi = t.ngan_hd().tieu_de();
        return Err(loi::trf!("“{noi}” gathers items from several places: open a folder to paste or create here.", "«{noi}» gom mục từ nhiều nơi: hãy mở một thư mục rồi dán hoặc tạo mới."));
    }
    Ok(v)
}

/// The focused item (rename applies to one item only).
/// Mục đang trỏ (đổi tên chỉ áp cho một mục).
fn muc_tro(bo: &BoDieuKhien) -> Result<Chon, String> {
    let (so, ma, thu_muc) = ngan_dung_duoc(bo)?;
    let t = bo.trang_thai.borrow();
    let ngan = t.ngan_hd();
    let (Some(hang), Some(muc)) = (ngan.chon(), ngan.muc_chon()) else {
        return Err(loi::ngon_ngu::tr("Nothing is selected.", "Chưa chọn mục nào.").into());
    };
    let _ = thu_muc;
    // Search results in subfolders carry their own path.
    // Kết quả tìm trong thư mục con mang đường dẫn riêng.
    Ok(Chon { so, ma, hang, duong: ngan.duong_muc(muc), ten: muc.ten.clone(), la_thu_muc: muc.la_thu_muc })
}

/// All selected items of the active pane.
/// Mọi mục đang chọn của ngăn hoạt động.
fn cac_muc_chon(bo: &BoDieuKhien) -> Result<CacChon, String> {
    let (_, ma, thu_muc) = ngan_dung_duoc(bo)?;
    let t = bo.trang_thai.borrow();
    let ngan = t.ngan_hd();
    let hang = ngan.cac_hang_chon();
    let (Some(&dau), Some(&cuoi)) = (hang.first(), hang.last()) else {
        return Err(loi::ngon_ngu::tr("Nothing is selected.", "Chưa chọn mục nào.").into());
    };
    let muc: Vec<(PathBuf, String, bool)> =
        hang.iter().filter_map(|h| ngan.muc_hien(*h)).map(|m| (ngan.duong_muc(m), m.ten.clone(), m.la_thu_muc)).collect();
    let ke_ben = (cuoi + 1..ngan.so_hien())
        .find(|h| !ngan.dang_chon(*h))
        .or_else(|| (0..dau).rev().find(|h| !ngan.dang_chon(*h)))
        .and_then(|h| ngan.muc_hien(h))
        .map(|m| m.khoa_chon().into_owned());
    // A library is not a folder: new files (ZIP) go next to the first selected item.
    // Thư viện không phải thư mục: tệp mới (ZIP) nằm cạnh mục chọn đầu tiên.
    let gom = loi::vi_tri_ao::la_thu_vien(ngan.duong_dan());
    let thu_muc = muc.first().filter(|_| gom).and_then(|(d, _, _)| d.parent()).map(Path::to_path_buf).unwrap_or(thu_muc);
    Ok(CacChon { ma, thu_muc, muc, ke_ben })
}

/// Selects item `ten` in the pane with id `ma` (of the current tab) once that pane finishes loading.
/// Chọn mục `ten` ở ngăn có mã `ma` (của tab đang hiện) khi ngăn đó tải xong.
pub(crate) fn chon_sau(bo: &BoDieuKhien, ma: u64, ten: String) {
    bo.sua(|t| {
        for n in t.tab_hien_mut().ngan.iter_mut() {
            if n.ma() == ma {
                n.chon_khi_tai_xong(ten.clone());
            }
        }
    });
}

/// If the plan has conflicts or is empty, report it and do not run; otherwise run it.
/// Kế hoạch có xung đột hay rỗng thì báo và không chạy; không thì chạy.
fn chay(bo: &BoDieuKhien, ke_hoach: KeHoach, mo_ta: String, cau_xong: String, thu_muc: PathBuf, sau: Option<quy_tac_gd::SauKhiLam>) {
    if let Some(x) = ke_hoach.buoc.iter().find_map(|b| b.xung_dot.as_ref()) {
        bo.bao(&loi::trf!("Couldn't do it: {}.", "Không làm được: {}.", rut_gon(&x.to_string(), &thu_muc)));
        return;
    }
    if ke_hoach.trong() {
        let cau = if ke_hoach.ghi_chu.is_empty() { loi::ngon_ngu::tr("Nothing to do.", "Không có gì để làm.").to_string() } else { format!("{}.", ke_hoach.ghi_chu.join(". ")) };
        bo.bao(&cau);
        return;
    }
    quy_tac_gd::chay_viec(bo, Viec { ke_hoach, mo_ta, cau_xong, thu_muc, sau });
}

/// Command by name (command bar, shortcuts).
/// Lệnh theo tên (thanh công cụ, phím tắt).
pub fn lenh(bo: &BoDieuKhien, ten_lenh: &str) {
    if let Some(ui) = bo.ui() {
        let gd = ui.global::<GD>();
        gd.set_hien_moi(false);
        gd.set_hien_sap_xep(false);
    }
    // Recycle Bin page: Delete is always permanent; Restore and Empty have their own commands.
    // Trang Thùng rác: Xoá luôn là xoá vĩnh viễn; Khôi phục và Dọn sạch có lệnh riêng.
    let o_thung_rac = bo.trang_thai.borrow().ngan_hd().vi_tri_ao() == Some(loi::ViTriAo::ThungRac);
    match ten_lenh {
        "xoa" | "xoa_vinh_vien" if o_thung_rac => crate::thung_rac::xoa_han(bo),
        "rac_khoi_phuc" => crate::thung_rac::khoi_phuc(bo),
        "rac_xoa" => crate::thung_rac::xoa_han(bo),
        "rac_don" => crate::thung_rac::don_sach(bo),
        "cat" => cat_chep(bo, true),
        "chep" => cat_chep(bo, false),
        "dan" => dan(bo),
        "doi_ten" => bat_dau_doi_ten(bo),
        "xoa" => xoa(bo, false),
        "xoa_vinh_vien" => xoa(bo, true),
        "duong_dan" => sao_chep_duong_dan(bo),
        "chen_agent" => chen_vao_agent(bo),
        "hoan_tac" => quy_tac_gd::hoan_tac(bo),
        "lam_lai" => quy_tac_gd::lam_lai(bo),
        "nen_zip" => nen_zip(bo),
        "giai_nen" => giai_nen(bo),
        // The selected item lives elsewhere (search results, Home): go to its containing folder.
        // Mục đang chọn ở nơi khác (kết quả tìm, Trang chủ): tới thư mục chứa nó.
        "mo_vi_tri" => {
            bo.dieu_huong(|n| n.mo_vi_tri());
            bo.dat_lai_hang_hd();
        }
        "ghim" => bo.doi_ghim_chon(),
        khac => bo.bao(&loi::trf!("Unknown command “{khac}”.", "Không có lệnh «{khac}».")),
    }
}

fn cat_chep(bo: &BoDieuKhien, cat: bool) {
    let c = match cac_muc_chon(bo) {
        Ok(c) => c,
        Err(e) => return bo.bao(&e),
    };
    match bang_tam::ghi_tep(&c.duong(), cat, hwnd(bo)) {
        Ok(()) => {
            let cau = if cat {
                loi::trf!("Cut {}. Open the destination folder and paste (Ctrl+V).", "Đã cắt {}. Mở thư mục đích rồi dán (Ctrl+V).", c.goi())
            } else {
                loi::trf!("Copied {} to the clipboard.", "Đã chép {} vào bảng tạm.", c.goi())
            };
            bo.bao(&cau);
            xem_bang_tam(bo);
        }
        Err(e) => bo.bao(&e),
    }
}

/// "«a.txt»" for one item, "3 items" for several (counts only copy / move steps; the step moving the
/// old version to the Recycle Bin on replace and the step deleting empty folders after a merge are not counted).
/// "«a.txt»" khi một mục, "3 mục" khi nhiều (chỉ đếm bước chép / chuyển; bước đưa bản cũ vào
/// Thùng rác khi thay, bước xoá thư mục rỗng sau khi gộp không tính).
fn doi_tuong(kh: &KeHoach) -> String {
    let ds: Vec<&PathBuf> = kh
        .buoc
        .iter()
        .filter_map(|b| match &b.hanh_dong {
            HanhDong::Chep { tu, .. } | HanhDong::Chuyen { tu, .. } => Some(tu),
            _ => None,
        })
        .collect();
    match ds.as_slice() {
        [tu] => ngoac(&ten(tu)),
        ds => n_muc(ds.len()),
    }
}

/// A copy/move step had to use a different name due to a conflict: the explanation.
/// Một bước chép/chuyển phải đặt tên khác vì trùng: câu giải thích.
fn cau_doi_ten_vi_trung(kh: &KeHoach) -> String {
    let doi: Vec<String> = kh
        .buoc
        .iter()
        .filter_map(|b| match &b.hanh_dong {
            HanhDong::Chep { tu, den } | HanhDong::Chuyen { tu, den } if ten(tu) != ten(den) => Some(ngoac(&ten(den))),
            _ => None,
        })
        .collect();
    if doi.is_empty() {
        String::new()
    } else {
        loi::trf!(" A name already existed, so it was named {}.", " Đã có tên trùng nên đặt là {}.", doi.join(", "))
    }
}

/// Copies or moves `cac_muc` into the folder of the pane with id `ma_dich` (0: no pane);
/// then selects the first item there. If names conflict at the destination, ask first ([`trung_ten`]).
/// Chép hay chuyển `cac_muc` vào thư mục của ngăn có mã `ma_dich` (0: không ngăn nào);
/// xong thì chọn mục đầu ở đó. Có tên trùng ở đích thì hỏi trước ([`trung_ten`]).
pub(crate) fn chep_chuyen(bo: &BoDieuKhien, cac_muc: &[PathBuf], thu_muc_dich: &Path, ma_dich: u64, chuyen: bool, sau_them: Option<Box<dyn FnOnce()>>) {
    // A phone at either end: Windows does the transfer. / Một đầu là điện thoại: Windows lo việc truyền.
    if thiet_bi::co_thiet_bi(cac_muc) || thiet_bi::la(thu_muc_dich) {
        return thiet_bi::chep_chuyen(bo, cac_muc, thu_muc_dich, ma_dich, chuyen, sau_them);
    }
    let trung = thao_tac::tim_trung_ten(cac_muc, thu_muc_dich, chuyen);
    if trung.is_empty() {
        let kh = thao_tac::dan_giai(cac_muc, thu_muc_dich, chuyen, &|_| thao_tac::CachGiai::GiuCaHai);
        return lam_chep_chuyen(bo, kh, thu_muc_dich, ma_dich, chuyen, sau_them);
    }
    let tu = cac_muc.first().and_then(|p| p.parent()).map(ten).unwrap_or_default();
    let vao = ten(thu_muc_dich);
    let goi = match cac_muc {
        [p] => ngoac(&ten(p)),
        ds => n_muc(ds.len()),
    };
    let cau = if chuyen {
        loi::trf!("Move {goi} from “{tu}” to “{vao}”", "Chuyển {goi} từ «{tu}» vào «{vao}»")
    } else {
        loi::trf!("Copy {goi} from “{tu}” to “{vao}”", "Chép {goi} từ «{tu}» vào «{vao}»")
    };
    let (cac_muc, dich, ds) = (cac_muc.to_vec(), thu_muc_dich.to_path_buf(), trung.clone());
    trung_ten::hoi(
        bo,
        trung,
        cau,
        tu,
        vao,
        Box::new(move |bo, quyet| {
            let giai = |t: &thao_tac::TrungTen| ds.iter().position(|x| x == t).and_then(|i| quyet.get(i).copied()).unwrap_or(thao_tac::CachGiai::BoQua);
            let kh = thao_tac::dan_giai(&cac_muc, &dich, chuyen, &giai);
            lam_chep_chuyen(bo, kh, &dich, ma_dich, chuyen, sau_them);
        }),
    );
}

fn lam_chep_chuyen(bo: &BoDieuKhien, kh: KeHoach, thu_muc_dich: &Path, ma_dich: u64, chuyen: bool, sau_them: Option<Box<dyn FnOnce()>>) {
    // Replacing the destination copy needs the Recycle Bin (to be undoable); drives without a Recycle Bin do not replace.
    // Thay bản ở đích cần Thùng rác (để hoàn tác được); ổ không có Thùng rác thì không thay.
    if kh.buoc.iter().any(|b| b.xung_dot.is_some() && matches!(b.hanh_dong, HanhDong::VaoThungRac { .. })) {
        return bo.bao(loi::ngon_ngu::tr("The destination drive has no Recycle Bin, so files can't be replaced in an undoable way: choose “Skip” or keep both.", "Ổ đích không có Thùng rác nên không thay được mà vẫn hoàn tác được: chọn «Bỏ qua» hoặc giữ cả hai."));
    }
    let doi = doi_tuong(&kh);
    let noi = ten(thu_muc_dich);
    let doi_ten = cau_doi_ten_vi_trung(&kh);
    let (mo_ta, cau_xong) = if chuyen {
        (loi::trf!("Move {doi} to “{noi}”", "Chuyển {doi} vào «{noi}»"), loi::trf!("Moved {doi} to “{noi}”.{doi_ten}", "Đã chuyển {doi} vào «{noi}».{doi_ten}"))
    } else {
        (loi::trf!("Copy {doi} to “{noi}”", "Chép {doi} vào «{noi}»"), loi::trf!("Copied {doi} to “{noi}”.{doi_ten}", "Đã chép {doi} vào «{noi}».{doi_ten}"))
    };
    let dau = kh
        .buoc
        .iter()
        .find_map(|b| match &b.hanh_dong {
            HanhDong::Chep { den, .. } | HanhDong::Chuyen { den, .. } if den.parent() == Some(thu_muc_dich) => Some(ten(den)),
            _ => None,
        });
    let sau: quy_tac_gd::SauKhiLam = Box::new(move |bo, nk| {
        if let Some(dau) = dau {
            chon_sau(bo, ma_dich, dau);
        }
        if nk.loi.is_none() {
            if let Some(f) = sau_them {
                f();
            }
        }
    });
    chay(bo, kh, mo_ta, cau_xong, thu_muc_dich.to_path_buf(), Some(sau));
}

fn dan(bo: &BoDieuKhien) {
    let (_, ma, thu_muc) = match thu_muc_that(bo) {
        Ok(v) => v,
        Err(e) => return bo.bao(&e),
    };
    let hwnd = hwnd(bo);
    let Some((ds, cat)) = bang_tam::doc_tep(hwnd) else {
        return bo.bao(loi::ngon_ngu::tr("There are no files on the clipboard to paste.", "Bảng tạm không có tệp nào để dán."));
    };
    // After pasting cut items: clear the clipboard (the items are no longer in the old location), like Explorer.
    // Dán xong các mục đã cắt: dọn bảng tạm (mục không còn ở chỗ cũ), như Explorer.
    let sau: Option<Box<dyn FnOnce()>> = cat.then(|| {
        Box::new(move || {
            bang_tam::xoa_sau_khi_cat(hwnd);
            if let Some(bo) = crate::dieu_khien::bo_hien_tai() {
                xem_bang_tam(&bo);
            }
        }) as Box<dyn FnOnce()>
    });
    chep_chuyen(bo, &ds, &thu_muc, ma, cat, sau);
}

/// Button between the two panes: moves (or copies) the selected items to the other pane's folder.
/// Nút giữa hai ngăn: chuyển (hoặc chép) mục đang chọn sang thư mục của ngăn bên kia.
pub fn sang_ben_kia(bo: &BoDieuKhien, chep: bool) {
    let (chia_doi, ma_kia, dich, kia_that) = {
        let t = bo.trang_thai.borrow();
        let tab = t.tab_hien();
        (tab.chia_doi, tab.ngan_kia().ma(), tab.ngan_kia().duong_dan().to_path_buf(), tab.ngan_kia().la_thu_muc_that())
    };
    if !chia_doi {
        return bo.bao(loi::ngon_ngu::tr("Turn on split view first.", "Hãy bật chia đôi trước."));
    }
    if !kia_that {
        return bo.bao(loi::ngon_ngu::tr("The other pane isn't showing a folder (it's on Home, This PC or search results).", "Ngăn bên kia chưa mở một thư mục (đang ở Trang chủ, Máy này hay kết quả tìm)."));
    }
    let c = match cac_muc_chon(bo) {
        Ok(c) => c,
        Err(e) => return bo.bao(&e),
    };
    chep_chuyen(bo, &c.duong(), &dich, ma_kia, !chep, None);
}

fn xoa(bo: &BoDieuKhien, vinh_vien: bool) {
    let c = match cac_muc_chon(bo) {
        Ok(c) => c,
        Err(e) => return bo.bao(&e),
    };
    if thiet_bi::co_thiet_bi(&c.duong()) {
        return thiet_bi::xoa(bo, c.duong(), c.ma, c.ke_ben.clone());
    }
    let thu_muc = c.thu_muc.clone();
    let kh = thao_tac::xoa(&c.duong(), vinh_vien);
    let (ma, ke_ben) = (c.ma, c.ke_ben.clone());
    if !vinh_vien {
        return vao_thung_rac(bo, c.duong(), c.goi(), thu_muc, ma, ke_ben);
    }
    let sau: quy_tac_gd::SauKhiLam = Box::new(move |bo, _| {
        if let Some(ten) = ke_ben {
            chon_sau(bo, ma, ten);
        }
    });
    if let Some(x) = kh.buoc.iter().find_map(|b| b.xung_dot.as_ref()) {
        return bo.bao(&loi::trf!("Couldn't delete: {}.", "Không xoá được: {}.", rut_gon(&x.to_string(), &thu_muc)));
    }
    let co_thu_muc = c.muc.iter().any(|(_, _, tm)| *tm);
    let cau = match c.muc.as_slice() {
        [(_, ten, la_thu_muc)] => loi::trf!(
            "{} “{ten}”{} will be permanently deleted from the drive, not moved to the Recycle Bin. This can't be undone.",
            "{} «{ten}»{} sẽ bị xoá hẳn khỏi ổ đĩa, không vào Thùng rác. Việc này KHÔNG hoàn tác được.",
            if *la_thu_muc { loi::ngon_ngu::tr("The folder", "Thư mục") } else { loi::ngon_ngu::tr("The file", "Tệp") },
            if *la_thu_muc { loi::ngon_ngu::tr(" and everything in it", " và mọi thứ bên trong") } else { "" }
        ),
        ds => loi::trf!(
            "{} items{} will be permanently deleted from the drive, not moved to the Recycle Bin. This can't be undone.",
            "{} mục{} sẽ bị xoá hẳn khỏi ổ đĩa, không vào Thùng rác. Việc này KHÔNG hoàn tác được.",
            ds.len(),
            if co_thu_muc { loi::ngon_ngu::tr(" (including everything inside the folders)", " (kể cả mọi thứ bên trong các thư mục)") } else { "" }
        ),
    };
    let viec = Viec {
        ke_hoach: kh,
        mo_ta: loi::trf!("Permanently delete {}", "Xoá vĩnh viễn {}", c.goi()),
        cau_xong: loi::trf!("Permanently deleted {}.", "Đã xoá vĩnh viễn {}.", c.goi()),
        thu_muc,
        sau: Some(sau),
    };
    quy_tac_gd::hoi_xac_nhan(bo, loi::ngon_ngu::tr("Delete permanently?", "Xoá vĩnh viễn?"), &cau, loi::ngon_ngu::tr("Delete permanently", "Xoá vĩnh viễn"), true, viec);
}

/// Delete key. What the Recycle Bin can't take (memory card, USB stick, network drive, a file too
/// large or a path too long) is offered for permanent deletion at once, like File Explorer; the
/// other items still go to the Recycle Bin.
/// Phím Delete. Thứ Thùng rác không nhận được (thẻ nhớ, USB, ổ mạng, tệp quá lớn, đường dẫn quá dài)
/// thì hỏi xoá vĩnh viễn ngay, như File Explorer; các mục khác vẫn vào Thùng rác.
fn vao_thung_rac(bo: &BoDieuKhien, cac: Vec<PathBuf>, goi: String, thu_muc: PathBuf, ma: u64, ke_ben: Option<String>) {
    let kh = thao_tac::xoa(&cac, false);
    if let Some(x) = kh.buoc.iter().filter_map(|b| b.xung_dot.as_ref()).find(|x| **x != XungDot::KhongCoThungRac) {
        return bo.bao(&loi::trf!("Couldn't delete: {}.", "Không xoá được: {}.", rut_gon(&x.to_string(), &thu_muc)));
    }
    let khong_thung: Vec<PathBuf> = cac.iter().zip(&kh.buoc).filter(|(_, b)| b.xung_dot.is_some()).map(|(d, _)| d.clone()).collect();
    if khong_thung.is_empty() {
        let mo_ta = loi::trf!("Move {goi} to the Recycle Bin", "Xoá {goi} vào Thùng rác");
        let cau_xong = loi::trf!("Moved {goi} to the Recycle Bin.", "Đã đưa {goi} vào Thùng rác.");
        let sau = sau_khi_xoa(cac, thu_muc.clone(), ma, ke_ben);
        return chay(bo, kh, mo_ta, cau_xong, thu_muc, Some(sau));
    }
    let o = khong_thung[0].components().next().map(|o| o.as_os_str().to_string_lossy().into_owned()).unwrap_or_default();
    let ly_do = loi::trf!("The drive {o} has no Recycle Bin.", "Ổ {o} không có Thùng rác.");
    hoi_xoa_han(bo, cac, khong_thung, ly_do, thu_muc, ma, ke_ben);
}

/// Asks, then deletes `han` for good and moves the rest of `cac` to the Recycle Bin.
/// Hỏi, rồi xoá hẳn các mục `han`, còn lại của `cac` vẫn vào Thùng rác.
fn hoi_xoa_han(bo: &BoDieuKhien, cac: Vec<PathBuf>, han: Vec<PathBuf>, ly_do: String, thu_muc: PathBuf, ma: u64, ke_ben: Option<String>) {
    let goi = |ds: &[PathBuf]| match ds {
        [p] => ngoac(&ten(p)),
        ds => n_muc(ds.len()),
    };
    let (goi_het, goi_han, con_lai) = (goi(&cac), goi(&han), cac.len() - han.len());
    let mut cau = loi::trf!("{ly_do} {goi_han} will be permanently deleted. This can't be undone.", "{ly_do} {goi_han} sẽ bị xoá hẳn. Việc này KHÔNG hoàn tác được.");
    if con_lai > 0 {
        cau.push(' ');
        cau.push_str(&loi::trf!("The other {} go to the Recycle Bin.", "{} còn lại vẫn vào Thùng rác.", n_muc(con_lai)));
    }
    let ke_hoach = thao_tac::xoa_tung(&cac, &|p| han.iter().any(|h| h == p));
    if let Some(x) = ke_hoach.buoc.iter().find_map(|b| b.xung_dot.as_ref()) {
        return bo.bao(&loi::trf!("Couldn't delete: {}.", "Không xoá được: {}.", rut_gon(&x.to_string(), &thu_muc)));
    }
    let viec = Viec {
        ke_hoach,
        mo_ta: loi::trf!("Delete {goi_het}", "Xoá {goi_het}"),
        cau_xong: if con_lai > 0 { loi::trf!("Deleted {goi_het}.", "Đã xoá {goi_het}.") } else { loi::trf!("Permanently deleted {goi_het}.", "Đã xoá vĩnh viễn {goi_het}.") },
        thu_muc: thu_muc.clone(),
        sau: Some(sau_khi_xoa(cac, thu_muc, ma, ke_ben)),
    };
    let nut = loi::ngon_ngu::tr("Delete permanently", "Xoá vĩnh viễn");
    quy_tac_gd::hoi_xac_nhan(bo, loi::ngon_ngu::tr("Delete permanently?", "Xoá vĩnh viễn?"), &cau, nut, true, viec);
}

/// After a deletion: Windows refused the Recycle Bin for one item (left untouched) → asks for that
/// one, then goes on with the items not reached yet.
/// Sau khi xoá: Windows không nhận một mục vào Thùng rác (mục còn nguyên) → hỏi riêng mục đó, rồi
/// làm tiếp các mục chưa tới lượt.
fn sau_khi_xoa(cac: Vec<PathBuf>, thu_muc: PathBuf, ma: u64, ke_ben: Option<String>) -> quy_tac_gd::SauKhiLam {
    Box::new(move |bo, nk| {
        if let Some(l) = nk.loi.as_ref().filter(|l| quy_tac::ap_dung::thung_rac::la_bi_chan(&l.thong_bao)) {
            if let Some(con) = cac.get(l.chi_so..).filter(|c| !c.is_empty()) {
                let ly_do = loi::ngon_ngu::tr("Too large for the Recycle Bin, or its path is too long.", "Quá lớn so với Thùng rác, hoặc đường dẫn quá dài.").to_string();
                return hoi_xoa_han(bo, con.to_vec(), vec![con[0].clone()], ly_do, thu_muc, ma, ke_ben);
            }
        }
        if let Some(ten) = ke_ben {
            chon_sau(bo, ma, ten);
        }
    })
}

/// "Copy path" (instead of Share): puts the full paths of the selected items on the
/// clipboard as text, one item per line, without quotes.
/// "Sao chép đường dẫn" (thay cho Chia sẻ): đặt đường dẫn đầy đủ của các mục đang chọn lên
/// bảng tạm dạng chữ, mỗi mục một dòng, không có dấu ngoặc kép.
fn sao_chep_duong_dan(bo: &BoDieuKhien) {
    let c = match cac_muc_chon(bo) {
        Ok(c) => c,
        Err(e) => return bo.bao(&e),
    };
    let chu: Vec<String> = c.duong().iter().map(|d| crate::menu_phai::chu_dia_chi(d).unwrap_or_else(|| d.to_string_lossy().into_owned())).collect();
    match bang_tam::ghi_chu(&chu.join("\r\n"), hwnd(bo)) {
        Ok(()) => bo.bao(&loi::trf!("Copied the path of {}.", "Đã chép đường dẫn của {}.", c.goi())),
        Err(e) => bo.bao(&e),
    }
}

/// Agent pane chip "N selected": attaches the selected items, like dropping them on the pane.
/// Chip "N mục đã chọn" của khung Agent: đính kèm các mục đang chọn, như thả chúng vào khung.
fn chen_vao_agent(bo: &BoDieuKhien) {
    let c = match cac_muc_chon(bo) {
        Ok(c) => c,
        Err(e) => return bo.bao(&e),
    };
    if !thiet_bi::tu_choi(bo, &c.duong()) {
        crate::agent_gd::dinh_kem(c.duong());
    }
}

/// New: 0 folder, 1 .txt file, 2 .md file, 3 .csv file. Once created, select it and start renaming right away.
/// Mới: 0 thư mục, 1 tệp .txt, 2 tệp .md, 3 tệp .csv. Tạo xong thì chọn và vào đổi tên ngay.
pub fn tao_moi(bo: &BoDieuKhien, kieu: i32) {
    if let Some(ui) = bo.ui() {
        ui.global::<GD>().set_hien_moi(false);
    }
    let (_, ma, thu_muc) = match thu_muc_that(bo) {
        Ok(v) => v,
        Err(e) => return bo.bao(&e),
    };
    if thiet_bi::la(&thu_muc) {
        if kieu != 0 {
            return bo.bao(loi::ngon_ngu::tr("Only folders can be created on a device.", "Trên thiết bị chỉ tạo được thư mục."));
        }
        return thiet_bi::tao_thu_muc(bo, thu_muc, move |bo, duong| {
            chon_sau(bo, ma, ten(&duong));
            CHO_DOI_TEN.with(|c| *c.borrow_mut() = Some((ma, duong)));
        });
    }
    let (kh, duong) = match kieu {
        0 => thao_tac::tao_thu_muc(&thu_muc, loi::ngon_ngu::tr("New folder", "Thư mục mới")),
        1 => thao_tac::tao_tep(&thu_muc, loi::ngon_ngu::tr("New Text Document.txt", "Tệp văn bản mới.txt")),
        2 => thao_tac::tao_tep(&thu_muc, loi::ngon_ngu::tr("New Markdown Document.md", "Ghi chú mới.md")),
        _ => thao_tac::tao_tep(&thu_muc, loi::ngon_ngu::tr("New CSV Document.csv", "Bảng mới.csv")),
    };
    let ten_moi = ten(&duong);
    let mo_ta = loi::trf!("Create “{ten_moi}”", "Tạo «{ten_moi}»");
    let cau_xong = loi::trf!("Created “{ten_moi}”.", "Đã tạo «{ten_moi}».");
    let sau: quy_tac_gd::SauKhiLam = Box::new(move |bo, nk| {
        if nk.loi.is_none() {
            chon_sau(bo, ma, ten(&duong));
            CHO_DOI_TEN.with(|c| *c.borrow_mut() = Some((ma, duong)));
        }
    });
    chay(bo, kh, mo_ta, cau_xong, thu_muc, Some(sau));
}

/// "New ▸" Windows file types (ShellNew): created via `quy_tac` (undoable) then renaming starts
/// right away; Shortcut opens the Windows Create Shortcut wizard like Explorer.
/// "Mới ▸" loại tệp của Windows (ShellNew): tạo qua `quy_tac` (hoàn tác được) rồi vào đổi tên
/// ngay; Lối tắt thì mở trình hướng dẫn tạo lối tắt của Windows như Explorer.
pub fn tao_moi_loai(bo: &BoDieuKhien, vi_tri: i32) {
    if let Some(ui) = bo.ui() {
        ui.global::<GD>().set_hien_moi(false);
    }
    let (_, ma, thu_muc) = match thu_muc_that(bo) {
        Ok(v) => v,
        Err(e) => return bo.bao(&e),
    };
    if thiet_bi::la(&thu_muc) {
        return bo.bao(loi::ngon_ngu::tr("Only folders can be created on a device.", "Trên thiết bị chỉ tạo được thư mục."));
    }
    let Some(loai) = usize::try_from(vi_tri).ok().and_then(|i| LOAI_MOI.with(|l| l.borrow().get(i).cloned())) else { return };
    let noi_dung = match loai.noi_dung() {
        Ok(v) => v,
        Err(e) => return bo.bao(&loi::trf!("Couldn't create it: {e}.", "Không tạo được: {e}.")),
    };
    let (kh, duong) = thao_tac::tao_tep_mau(&thu_muc, &loai.ten_tep(), noi_dung);
    let la_loi_tat = loai.nguon == moi_mau::NguonMau::LoiTat;
    let ten_moi = ten(&duong);
    let sau: quy_tac_gd::SauKhiLam = Box::new(move |bo, nk| {
        if nk.loi.is_some() {
            return;
        }
        chon_sau(bo, ma, ten(&duong));
        if la_loi_tat && !bang_tam::la_noi_bo() {
            if let Err(e) = moi_mau::mo_trinh_tao_loi_tat(&duong) {
                bo.bao(&e);
            }
        } else {
            CHO_DOI_TEN.with(|c| *c.borrow_mut() = Some((ma, duong)));
        }
    });
    chay(bo, kh, loi::trf!("Create “{ten_moi}”", "Tạo «{ten_moi}»"), loi::trf!("Created “{ten_moi}”.", "Đã tạo «{ten_moi}»."), thu_muc, Some(sau));
}

/// "Compress to ZIP file": the selected items become one new .zip file next to them, then rename right away.
/// "Nén thành tệp ZIP": các mục đang chọn thành một tệp .zip mới cạnh chúng, rồi đổi tên ngay.
fn nen_zip(bo: &BoDieuKhien) {
    let c = match cac_muc_chon(bo) {
        Ok(c) => c,
        Err(e) => return bo.bao(&e),
    };
    if thiet_bi::tu_choi(bo, &c.duong()) {
        return;
    }
    let (kh, den) = thao_tac::nen_zip(&c.duong(), &c.thu_muc);
    let (ma, ten_zip) = (c.ma, ten(&den));
    let sau: quy_tac_gd::SauKhiLam = Box::new(move |bo, nk| {
        if nk.loi.is_none() {
            chon_sau(bo, ma, ten(&den));
            CHO_DOI_TEN.with(|cd| *cd.borrow_mut() = Some((ma, den)));
        }
    });
    chay(bo, kh, loi::trf!("Compress {} to “{ten_zip}”", "Nén {} thành «{ten_zip}»", c.goi()), loi::trf!("Compressed {} to “{ten_zip}”.", "Đã nén {} thành «{ten_zip}».", c.goi()), c.thu_muc.clone(), Some(sau));
}

/// "Extract all": each selected .zip file is extracted into a new same-named folder next to it.
/// "Giải nén tất cả": mỗi tệp .zip đang chọn giải vào một thư mục mới cùng tên cạnh nó.
fn giai_nen(bo: &BoDieuKhien) {
    let c = match cac_muc_chon(bo) {
        Ok(c) => c,
        Err(e) => return bo.bao(&e),
    };
    if thiet_bi::tu_choi(bo, &c.duong()) {
        return;
    }
    let zip: Vec<PathBuf> =
        c.muc.iter().filter(|(d, _, tm)| !tm && d.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"))).map(|(d, _, _)| d.clone()).collect();
    let Some(dau) = zip.first() else {
        return bo.bao(loi::ngon_ngu::tr("Select a .zip file to extract.", "Chọn tệp .zip để giải nén."));
    };
    let (mut kh, thu_muc_dau) = thao_tac::giai_nen(dau);
    for z in &zip[1..] {
        let (k, _) = thao_tac::giai_nen(z);
        kh.buoc.extend(k.buoc);
        kh.ghi_chu.extend(k.ghi_chu);
    }
    let goi = match zip.as_slice() {
        [z] => ngoac(&ten(z)),
        ds => loi::trf!("{} ZIP files", "{} tệp ZIP", ds.len()),
    };
    let (ma, ten_tm) = (c.ma, ten(&thu_muc_dau));
    let sau: quy_tac_gd::SauKhiLam = Box::new(move |bo, nk| {
        if nk.loi.is_none() {
            chon_sau(bo, ma, ten_tm);
        }
    });
    chay(bo, kh, loi::trf!("Extract {goi}", "Giải nén {goi}"), loi::trf!("Extracted {goi}.", "Đã giải nén {goi}."), c.thu_muc.clone(), Some(sau));
}

/// Called each time a listing result arrives: once the newly created item is shown, start renaming.
/// Gọi mỗi khi một kết quả liệt kê về: mục vừa tạo đã hiện thì vào đổi tên.
pub fn khi_tai_xong(bo: &BoDieuKhien) {
    let Some((ma, duong)) = CHO_DOI_TEN.with(|c| c.borrow().clone()) else { return };
    let ten_moi = ten(&duong);
    let tim = {
        let t = bo.trang_thai.borrow();
        let tab = t.tab_hien();
        (0..2).find(|&i| tab.ngan[i].ma() == ma).map(|i| (i, tab.ngan[i].dang_tai(), tab.ngan[i].hang_cua(&ten_moi)))
    };
    match tim {
        // Pane still loading: wait for the next time.
        // Ngăn còn đang tải: chờ lần sau.
        Some((_, true, _)) => {}
        Some((so, false, hang)) => {
            CHO_DOI_TEN.with(|c| c.borrow_mut().take());
            if let Some(hang) = hang {
                bo.doi_vung_chon(so, |n| n.dat_chon(Some(hang)));
                bat_dau_doi_ten(bo);
            }
        }
        None => CHO_DOI_TEN.with(|c| *c.borrow_mut() = None),
    }
}

/// F2: shows the rename box at the row, with the name part pre-selected (excluding the extension).
/// F2: hiện ô đổi tên tại hàng, chọn sẵn phần tên (không gồm đuôi).
fn bat_dau_doi_ten(bo: &BoDieuKhien) {
    let c = match muc_tro(bo) {
        Ok(c) => c,
        Err(e) => return bo.bao(&e),
    };
    let Some(ui) = bo.ui() else { return };
    let cuoi = if c.la_thu_muc {
        c.ten.len()
    } else {
        match c.ten.rfind('.') {
            Some(vt) if vt > 0 => vt,
            _ => c.ten.len(),
        }
    };
    DOI_TEN.with(|d| *d.borrow_mut() = Some((c.ma, c.duong.clone())));
    let gd = ui.global::<GD>();
    gd.set_doi_ten_chu(c.ten.as_str().into());
    gd.set_doi_ten_cuoi(cuoi as i32);
    gd.set_doi_ten_ngan(c.so as i32);
    gd.set_doi_ten_hang(c.hang as i32);
}

/// Pane number of the rename box in the folder tree (`GD.doi_ten_ngan`; 0 and 1 are the panes).
/// Số "ngăn" của ô đổi tên trên cây thư mục (`GD.doi_ten_ngan`; 0 và 1 là hai ngăn).
const DOI_TEN_CAY: i32 = 2;
/// `ma` kept for a tree rename (no pane to select the item in afterwards).
/// `ma` giữ cho lần đổi tên trên cây (không có ngăn nào để chọn mục sau đó).
const MA_CAY: u64 = u64::MAX;

/// F2 in the folder tree: rename box on row `hang`, whole name selected (folders have no extension).
/// F2 trên cây thư mục: ô đổi tên ở hàng `hang`, chọn cả tên (thư mục không có đuôi).
pub fn doi_ten_cay(bo: &BoDieuKhien, hang: i32) {
    let Some(duong) = crate::cay_thu_muc::duong_doi_ten(hang) else {
        return bo.bao(loi::ngon_ngu::tr("This item can't be renamed here.", "Không đổi tên mục này ở đây được."));
    };
    let Some(ui) = bo.ui() else { return };
    let ten_cu = ten(&duong);
    DOI_TEN.with(|d| *d.borrow_mut() = Some((MA_CAY, duong)));
    let gd = ui.global::<GD>();
    gd.set_doi_ten_chu(ten_cu.as_str().into());
    gd.set_doi_ten_cuoi(ten_cu.len() as i32);
    gd.set_doi_ten_ngan(DOI_TEN_CAY);
    gd.set_doi_ten_hang(hang);
    crate::cay_thu_muc::cuon_toi(hang);
}

/// After a folder is renamed: panes showing it (or a folder inside it) follow the new path, and the
/// tree re-reads its parent.
/// Sau khi đổi tên một thư mục: ngăn đang hiện nó (hay thư mục bên trong) theo đường dẫn mới, cây
/// đọc lại thư mục cha.
fn theo_ten_moi(bo: &BoDieuKhien, cu: &Path, moi: &Path) {
    let yeu_cau: Vec<_> = bo.sua(|t| {
        t.tab_hien_mut()
            .ngan
            .iter_mut()
            .filter_map(|n| {
                let con = n.duong_dan().strip_prefix(cu).ok()?.to_path_buf();
                Some(n.di_toi(moi.join(con)))
            })
            .collect()
    });
    for y in yeu_cau {
        bo.chay(y);
    }
    if let Some(cha) = moi.parent() {
        crate::cay_thu_muc::lam_moi(cha);
    }
    bo.dong_bo();
}

fn tat_o_doi_ten(bo: &BoDieuKhien) {
    if let Some(ui) = bo.ui() {
        let gd = ui.global::<GD>();
        gd.set_doi_ten_hang(-1);
        gd.set_doi_ten_ngan(-1);
    }
}

/// Enter (or leaving the box): performs the actual rename via `quy_tac`. Invalid or conflicting names are reported, not renamed.
/// Enter (hoặc rời ô): đổi tên thật qua `quy_tac`. Tên không hợp lệ hay trùng thì báo, không đổi.
pub fn xac_nhan_doi_ten(bo: &BoDieuKhien, chu: &str) {
    let Some((ma, duong)) = DOI_TEN.with(|d| d.borrow_mut().take()) else { return };
    tat_o_doi_ten(bo);
    if thiet_bi::la(&duong) {
        return thiet_bi::doi_ten(bo, duong, chu, ma);
    }
    let thu_muc = duong.parent().map(Path::to_path_buf).unwrap_or_default();
    match thao_tac::doi_ten(&duong, chu) {
        Err(x) => bo.bao(&loi::trf!("Couldn't rename: {}.", "Không đổi tên được: {}.", rut_gon(&x.to_string(), &thu_muc))),
        Ok(None) => {}
        Ok(Some(kh)) => {
            let ten_moi = chu.trim().to_string();
            let mo_ta = loi::trf!("Rename “{}” to “{ten_moi}”", "Đổi tên «{}» thành «{ten_moi}»", ten(&duong));
            let cau_xong = loi::trf!("Renamed to “{ten_moi}”.", "Đã đổi tên thành «{ten_moi}».");
            let cu = duong.clone();
            let la_thu_muc = duong.is_dir();
            let sau: quy_tac_gd::SauKhiLam = Box::new(move |bo, nk| {
                let moi = cu.with_file_name(&ten_moi);
                chon_sau(bo, ma, moi.to_string_lossy().into_owned());
                if la_thu_muc && nk.loi.is_none() {
                    theo_ten_moi(bo, &cu, &moi);
                }
            });
            chay(bo, kh, mo_ta, cau_xong, thu_muc, Some(sau));
        }
    }
}

/// Esc: cancel rename.
/// Esc: bỏ đổi tên.
pub fn huy_doi_ten(bo: &BoDieuKhien) {
    DOI_TEN.with(|d| d.borrow_mut().take());
    tat_o_doi_ten(bo);
}

/// Characters Windows does not allow in names.
/// Các ký tự Windows không cho có trong tên.
const KY_TU_CAM: &str = "<>:\"/\\|?*";

/// Strips forbidden characters while typing; if any were stripped, show the reason.
/// Bỏ ký tự cấm ngay khi gõ; có bỏ thì báo lý do.
pub fn loc_ten(bo: &BoDieuKhien, chu: &str) -> SharedString {
    // Line breaks (the rename box wraps, Enter confirms, so they only come from a paste) and other
    // control characters go silently; a forbidden character is explained.
    // Dấu xuống dòng (ô đổi tên tự xuống dòng, Enter là xác nhận, nên chúng chỉ đến từ việc dán) và
    // ký tự điều khiển khác bị bỏ lặng lẽ; ký tự cấm thì có báo lý do.
    let sach: String = chu.chars().filter(|c| !KY_TU_CAM.contains(*c) && !c.is_control()).collect();
    if chu.chars().any(|c| KY_TU_CAM.contains(c)) {
        bo.bao(loi::ngon_ngu::tr("A name can't contain any of these characters: \\ / : * ? \" < > |", "Tên không được chứa các ký tự \\ / : * ? \" < > |"));
    }
    sach.into()
}

/// "Sort" menu: sets the column and direction for the active pane (folders still come first).
/// Bảng chọn "Sắp xếp": đặt cột và chiều cho ngăn hoạt động (thư mục vẫn đứng trước).
pub fn dat_sap_xep(bo: &BoDieuKhien, cot: i32, giam: bool) {
    if let Some(ui) = bo.ui() {
        ui.global::<GD>().invoke_dong_bang();
    }
    if tim_ca_may::dang_hien() && bo.trang_thai.borrow().tab_hien().hoat_dong == 0 {
        return;
    }
    bo.sua(|t| t.ngan_hd_mut().dat_sap_xep(SapXep { cot: Cot::tu_so(cot), giam }));
    bo.dat_lai_hang_hd();
    bo.dong_bo();
}

/// For scripts to print: whether a rename is in progress, and the file name of the path on the internal clipboard.
/// Cho kịch bản in ra: đang đổi tên không, và tên tệp của đường dẫn trên bảng tạm nội bộ.
pub fn trang_thai_in() -> (bool, String) {
    let doi_ten = DOI_TEN.with(|d| d.borrow().is_some());
    let chu = bang_tam::chu_noi_bo();
    (doi_ten, Path::new(&chu).file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default())
}

#[cfg(test)]
mod kiem_thu {
    #[test]
    fn ky_tu_cam_du() {
        for c in ['<', '>', ':', '"', '/', '\\', '|', '?', '*'] {
            assert!(super::KY_TU_CAM.contains(c));
        }
    }
}
