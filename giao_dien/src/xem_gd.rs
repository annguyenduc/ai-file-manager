//! List view settings (View, Sort ▸ Group by, the command bar's "…"):
//! - layout per pane (Details, Compact, Large / Medium / Small icons, List,
//!   Tiles), Ctrl+Shift+1…8, Ctrl + mouse wheel; the most recently chosen layout is the shared
//!   default (saved as `kieu_xem` in cai_dat.txt);
//! - remembers the view (layout, sort, grouping) per folder: a small capped store
//!   (`xem_thu_muc.txt` in the data folder), like File Explorer's "folder view
//!   memory";
//! - View ▸ Show: hidden items, file name extensions, item check boxes (saved in cai_dat.txt);
//! - Details columns: show / hide, reorder, drag to resize, size to fit (saved as `cot_chi_tiet`);
//! - group by (group header rows for the list), select all / select none / invert selection,
//!   Ctrl+Space, type-to-jump;
//! - status bar ("N items", "M items selected  X MB").
//!
//! The core keeps each pane's state (`loi::Ngan`: layout, grouping, hidden items); this module
//! only wires the UI and saves. `dieu_khien::dong_bo` calls [`truoc_dong_bo`] (applies
//! the view of the folder just opened, records the view just changed) and [`dong_bo`].
//! Kiểu xem của danh sách (Xem, Sắp xếp ▸ Nhóm theo, "…" của thanh lệnh):
//! - bố cục theo từng ngăn (Chi tiết, Gọn, Biểu tượng lớn / vừa / nhỏ, Danh sách,
//!   Ô), Ctrl+Shift+1…8, Ctrl + lăn chuột; bố cục chọn gần nhất là mặc định
//!   chung (lưu `kieu_xem` trong cai_dat.txt);
//! - nhớ kiểu xem (bố cục, sắp xếp, nhóm) theo thư mục: kho nhỏ có trần
//!   (`xem_thu_muc.txt` trong thư mục dữ liệu), như "folder view memory" của
//!   File Explorer;
//! - Xem ▸ Hiện: mục ẩn, đuôi tên tệp, ô đánh dấu (lưu trong cai_dat.txt);
//! - cột Chi tiết: bật / tắt, đổi chỗ, kéo đổi bề rộng, vừa nội dung (lưu `cot_chi_tiet`);
//! - nhóm theo (dòng nhóm cho danh sách), chọn hết / bỏ chọn / đảo chọn,
//!   Ctrl+Space, gõ chữ để nhảy;
//! - thanh trạng thái ("N mục", "M mục đã chọn  X MB").
//!
//! Lõi giữ trạng thái của mỗi ngăn (`loi::Ngan`: kiểu, nhóm, mục ẩn); ở đây
//! chỉ nối giao diện và lưu. `dieu_khien::dong_bo` gọi [`truoc_dong_bo`] (áp
//! kiểu xem của thư mục vừa mở, ghi kiểu xem vừa đổi) và [`dong_bo`].

use crate::dieu_khien::BoDieuKhien;
use crate::{cai_dat, cot_shell, du_lieu, hinh_xem, theo_doi, tim_ca_may, CotChonGD, CotGD, CuaSo, DongGD, Token, GD};
use loi::ngan::{DongHien, NhomHien};
use loi::xem::{self, kieu, GoNhanh, KhoXem, NhomTheo, XemThuMuc};
use loi::{dinh_dang, Ngan, TrangThai};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, VecModel};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Maximum number of folders whose view is remembered.
/// Số thư mục nhớ kiểu xem tối đa.
pub const TRAN_KHO: usize = 400;
const TEP_KHO: &str = "xem_thu_muc.txt";

/// Layout names in cai_dat.txt, in `loi::xem::kieu` order.
/// Tên bố cục trong cai_dat.txt, theo thứ tự `loi::xem::kieu`.
pub const TEN_KIEU: [&str; 9] = ["chi_tiet", "gon", "bieu_tuong_lon", "danh_sach", "bieu_tuong_vua", "bieu_tuong_nho", "o", "bieu_tuong_rat_lon", "noi_dung"];

/// Column id (as in `CotGD.ma`): 0 Name, 1 Date modified, 2 Type, 3 Size,
/// 4 Date created, 5 Attributes, 6 Location (search only), 7… Windows properties (`cot_shell`).
/// Mã cột (như `CotGD.ma`): 0 Tên, 1 Ngày sửa đổi, 2 Loại, 3 Kích thước,
/// 4 Ngày tạo, 5 Thuộc tính, 6 Vị trí (chỉ khi tìm), 7… thuộc tính Windows (`cot_shell`).
const TEN_COT: [&str; 7] = ["Tên", "Ngày sửa đổi", "Loại", "Kích thước", "Ngày tạo", "Thuộc tính", "Vị trí"];
/// Column names in English, same order as `TEN_COT`.
/// Tên cột tiếng Anh, cùng thứ tự với `TEN_COT`.
const TEN_COT_EN: [&str; 7] = ["Name", "Date modified", "Type", "Size", "Date created", "Attributes", "Location"];

/// Column name in the current language.
/// Tên cột theo ngôn ngữ hiện tại.
fn ten_cot(ma: i32) -> String {
    match usize::try_from(ma).ok().filter(|i| *i < TEN_COT.len()) {
        Some(i) => loi::ngon_ngu::tr(TEN_COT_EN[i], TEN_COT[i]).to_string(),
        None => cot_shell::ten_cot(ma),
    }
}

/// Number of column ids that are always there (own columns, then the usual Windows properties).
/// Số mã cột luôn có (cột riêng, rồi các thuộc tính Windows thường dùng).
const SO_MA_COT: usize = cot_shell::MA_DAU as usize + cot_shell::SO;

/// The Windows property columns shown (the list asks for those values).
/// Các cột thuộc tính Windows đang hiện (danh sách hỏi các giá trị đó).
pub fn cot_shell_bat() -> Vec<i32> {
    voi(|tt| tt.cot.iter().filter(|c| c.bat && c.ma >= cot_shell::MA_DAU).map(|c| c.ma).collect()).unwrap_or_default()
}

/// Is column `ma` shown in Details?
/// Cột `ma` có đang hiện ở kiểu Chi tiết không?
pub fn cot_dang_bat(ma: i32) -> bool {
    voi(|tt| tt.cot.iter().any(|c| c.ma == ma && c.bat)).unwrap_or(false)
}

/// "Choose details" ▸ OK: turns the property columns on or off. A property added by the user leaves
/// the column menu when it is turned off; the usual ones stay there.
/// "Chọn chi tiết" ▸ OK: bật hoặc tắt các cột thuộc tính. Thuộc tính do người dùng thêm thì tắt là
/// rời khỏi bảng chọn cột; các cột thường dùng vẫn ở lại.
pub fn dat_cot_shell(bo: &BoDieuKhien, cac: &[(i32, bool)]) {
    let Some(chu) = voi(|tt| {
        for &(ma, bat) in cac {
            match tt.cot.iter_mut().find(|c| c.ma == ma) {
                Some(c) => c.bat = bat,
                None if bat => tt.cot.push(CotCauHinh { ma, bat, rong: 0.0 }),
                None => {}
            }
        }
        tt.cot.retain(|c| c.bat || c.ma < cot_shell::MA_DAU || cot_shell::co_san(c.ma));
        ghi_cot(&tt.cot)
    }) else {
        return;
    };
    luu("cot_chi_tiet", &chu);
    dung_cot_chon();
    bo.dat_lai_hang();
    bo.dong_bo();
}

/// Gives the visible panes the property values their sort or grouping needs, asking for the next
/// batch of files still unknown. Returns whether a list was re-sorted. Leaving the folder simply
/// stops the batches.
/// Đưa cho các ngăn đang hiện những giá trị thuộc tính mà cách sắp xếp hay nhóm cần, và hỏi lô kế
/// tiếp gồm các tệp chưa biết. Trả về có danh sách nào vừa được sắp lại không. Rời thư mục thì các
/// lô tự dừng.
pub fn nap_thuoc_tinh(bo: &BoDieuKhien) -> bool {
    let co_can = bo.trang_thai.borrow().tab_hien().ngan.iter().any(|n| n.dang_nap() || !n.cot_can_nap().is_empty());
    if !co_can {
        cot_shell::dat_cho_nap(false);
        return false;
    }
    let (hoi, doi) = bo.sua(|t| {
        let tab = t.tab_hien_mut();
        let so_ngan = if tab.chia_doi { 2 } else { 1 };
        let mut hoi = Vec::new();
        let mut doi = false;
        for ngan in &mut tab.ngan[..so_ngan] {
            let (thieu, xong) = ngan.nap_gia_tri(cot_shell::CO_LO, cot_shell::du);
            doi |= xong;
            if !thieu.is_empty() {
                hoi.push((thieu, ngan.cot_can_nap()));
            }
        }
        (hoi, doi)
    });
    cot_shell::dat_cho_nap(!hoi.is_empty());
    for (thieu, cot) in hoi {
        cot_shell::hoi_lo(thieu, &cot);
    }
    if doi {
        bo.dat_lai_hang();
    }
    doi
}

/// Column id that can be saved in the config (all but Name and Location).
/// Mã cột lưu được trong cấu hình (mọi cột trừ Tên và Vị trí).
fn ma_cot_hop_le(ma: i32) -> bool {
    (1..=5).contains(&ma) || cot_shell::la_cot(ma)
}

/// "N items" (English singular / plural); `so` is the count already formatted.
/// "N mục" (tiếng Anh có số ít / số nhiều); `so` là số đã định dạng sẵn.
pub fn n_muc(n: usize, so: &str) -> String {
    match loi::ngon_ngu::hien_tai() {
        loi::ngon_ngu::NgonNgu::Vi => format!("{so} mục"),
        loi::ngon_ngu::NgonNgu::En if n == 1 => format!("{so} item"),
        loi::ngon_ngu::NgonNgu::En => format!("{so} items"),
    }
}
const COT_VI_TRI: i32 = 6;
/// Pages: a number, right-aligned like Size.
/// Số trang: là số, canh phải như Kích thước.
const COT_SO_TRANG: i32 = cot_shell::MA_DAU + 6;

/// One Details column in the shared config (order is display order).
/// Một cột Chi tiết trong cấu hình chung (thứ tự là thứ tự hiện).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CotCauHinh {
    pub ma: i32,
    pub bat: bool,
    /// Width the user dragged to (px); 0 means the Token default.
    /// Bề rộng người dùng đã kéo (px); 0 là mặc định của Token.
    pub rong: f32,
}

/// Moves column `tu` to the drop target `den` (column id × 2, + 1 = after it; id 0 = Name, so
/// right after it means first). Returns whether the order changed.
/// Dời cột `tu` tới đích thả `den` (mã cột × 2, + 1 = sau nó; mã 0 = Tên, nên ngay sau nó là đầu
/// tiên). Trả về thứ tự có đổi không.
pub fn doi_cho_theo_keo(cot: &mut Vec<CotCauHinh>, tu: i32, den: i32) -> bool {
    if den < 0 || tu <= 0 {
        return false;
    }
    let (ma_den, sau) = (den / 2, den % 2 == 1);
    if ma_den == tu {
        return false;
    }
    let Some(i) = cot.iter().position(|c| c.ma == tu) else { return false };
    let truoc: Vec<i32> = cot.iter().map(|c| c.ma).collect();
    let c = cot.remove(i);
    let vi_tri = if ma_den == 0 {
        0
    } else {
        match cot.iter().position(|c| c.ma == ma_den) {
            Some(j) => j + usize::from(sau),
            None => {
                cot.insert(i, c);
                return false;
            }
        }
    };
    cot.insert(vi_tri, c);
    cot.iter().map(|c| c.ma).ne(truoc)
}

/// Default columns: Date modified, Type, Size on; Date created, Attributes and the Windows
/// property columns off.
/// Cột mặc định: Ngày sửa đổi, Loại, Kích thước bật; Ngày tạo, Thuộc tính và các cột thuộc
/// tính Windows tắt.
pub fn cot_mac_dinh() -> Vec<CotCauHinh> {
    (1..SO_MA_COT as i32).filter(|ma| ma_cot_hop_le(*ma)).map(|ma| CotCauHinh { ma, bat: ma <= 3, rong: 0.0 }).collect()
}

/// Reads the column config (`ma:bat:rong,...`); any missing column is appended at the end in
/// its default state, unknown or duplicate columns are dropped.
/// Đọc cấu hình cột (`ma:bat:rong,...`); thiếu cột nào thì thêm vào cuối ở
/// trạng thái mặc định, cột lạ hay trùng thì bỏ.
pub fn doc_cot(chu: &str) -> Vec<CotCauHinh> {
    let mut ra: Vec<CotCauHinh> = Vec::new();
    for phan in chu.split(',') {
        let mut p = phan.trim().split(':');
        let (Some(ma), Some(bat), rong) = (p.next(), p.next(), p.next()) else { continue };
        let Ok(ma) = ma.parse::<i32>() else { continue };
        if !ma_cot_hop_le(ma) || ra.iter().any(|c| c.ma == ma) {
            continue;
        }
        let rong = rong.and_then(|r| r.parse::<f32>().ok()).filter(|r| r.is_finite() && *r >= 0.0).unwrap_or(0.0);
        ra.push(CotCauHinh { ma, bat: bat == "1", rong });
    }
    for c in cot_mac_dinh() {
        if !ra.iter().any(|a| a.ma == c.ma) {
            ra.push(c);
        }
    }
    ra
}

pub fn ghi_cot(cot: &[CotCauHinh]) -> String {
    cot.iter().map(|c| format!("{}:{}:{}", c.ma, u8::from(c.bat), c.rong.round() as i32)).collect::<Vec<_>>().join(",")
}

/// Layout from Ctrl+Shift+digit: winit on Windows reports the shifted character of the key
/// ("!" instead of "1"...), so accept both.
/// Bố cục từ phím Ctrl+Shift+số: winit trên Windows báo chữ của phím kèm Shift
/// ("!" thay cho "1"...), nên nhận cả hai.
pub fn kieu_theo_chu_phim(chu: &str) -> Option<u8> {
    let so = match chu {
        "1" | "!" => 1,
        "2" | "@" => 2,
        "3" | "#" => 3,
        "4" | "$" => 4,
        "5" | "%" => 5,
        "6" | "^" => 6,
        "7" | "&" => 7,
        "8" | "*" => 8,
        _ => return None,
    };
    xem::kieu_theo_phim(so)
}

/// Whether the key is a typeable character (for type-to-jump): one printable character,
/// not a control key or a Slint special key (private area U+F700…).
/// Phím có phải một chữ gõ được (cho gõ chữ để nhảy) không: một ký tự in được,
/// không phải phím điều khiển hay phím đặc biệt của Slint (vùng riêng U+F700…).
pub fn la_chu_go(chu: &str) -> bool {
    let mut c = chu.chars();
    match (c.next(), c.next()) {
        (Some(k), None) => !k.is_control() && !('\u{E000}'..='\u{F8FF}').contains(&k),
        _ => false,
    }
}

struct TrangThaiXem {
    kieu_mac_dinh: u8,
    hien_an: bool,
    kho: KhoXem,
    /// Pane (id) → folder and the view last applied / recorded.
    /// Ngăn (mã) → thư mục và kiểu xem đã áp / đã ghi lần trước.
    da_ap: HashMap<u64, (String, XemThuMuc)>,
    /// Per left / right pane: grid column count, rows per column (List), width.
    /// Theo ngăn trái / phải: số cột lưới, số hàng mỗi cột (Danh sách), bề rộng.
    luoi: [(usize, usize, f32); 2],
    go: GoNhanh,
    cot: Vec<CotCauHinh>,
    /// Default width per column id (read from Token).
    /// Bề rộng mặc định theo mã cột (đọc từ Token).
    rong_mac_dinh: [f32; SO_MA_COT],
    rong_min: f32,
    rong_ten_min: f32,
    rong_toi_da: f32,
    rong_ky_tu: f32,
    rong_o_danh_dau: f32,
    o_danh_dau: bool,
    dong_mh: [Rc<VecModel<DongGD>>; 2],
    /// Key of the built group rows (pane id, groups, column count) to avoid pointless rebuilds.
    /// Khoá của dòng nhóm đã dựng (mã ngăn, các nhóm, số cột) để không dựng lại vô ích.
    dong_khoa: [Option<(u64, Vec<NhomHien>, usize)>; 2],
    cot_mh: [Rc<VecModel<CotGD>>; 2],
    cot_chon: Rc<VecModel<CotChonGD>>,
    cot_xep: Rc<VecModel<CotChonGD>>,
    nhom_xep: Rc<VecModel<CotChonGD>>,
    ctrl: bool,
    lan_du: f64,
}

thread_local! {
    static TT: RefCell<Option<TrangThaiXem>> = const { RefCell::new(None) };
    static HIEN_DUOI: Cell<bool> = const { Cell::new(true) };
    static DUOI_BIET: RefCell<HashMap<String, bool>> = RefCell::new(HashMap::new());
}

fn voi<R>(viec: impl FnOnce(&mut TrangThaiXem) -> R) -> Option<R> {
    TT.with(|t| t.borrow_mut().as_mut().map(viec))
}

/// Whether file name extensions are shown (View ▸ Show ▸ File name extensions).
/// Đuôi tên tệp đang hiện không (Xem ▸ Hiện ▸ Đuôi tên tệp).
pub fn hien_duoi() -> bool {
    HIEN_DUOI.with(|h| h.get())
}

/// Whether Windows knows the file type of this extension (key `HKCR\.ext`), like
/// "Hide extensions for known file types": unknown extensions are still shown.
/// Windows có biết loại tệp của đuôi này không (khoá `HKCR\.đuôi`), như
/// "Hide extensions for known file types": đuôi lạ vẫn hiện.
pub fn duoi_biet(duoi: &str) -> bool {
    if let Some(co) = DUOI_BIET.with(|d| d.borrow().get(duoi).copied()) {
        return co;
    }
    let co = doc_hkcr(duoi);
    DUOI_BIET.with(|d| d.borrow_mut().insert(duoi.to_string(), co));
    co
}

#[cfg(windows)]
fn doc_hkcr(duoi: &str) -> bool {
    use windows_sys::Win32::System::Registry::{RegCloseKey, RegOpenKeyExW, HKEY, HKEY_CLASSES_ROOT, KEY_READ};
    let ten: Vec<u16> = format!(".{duoi}").encode_utf16().chain(std::iter::once(0)).collect();
    let mut khoa: HKEY = std::ptr::null_mut();
    // SAFETY: the name is NUL-terminated; a key that opens is closed immediately.
    // SAFETY: tên kết thúc bằng 0; khoá mở được thì đóng ngay.
    unsafe {
        if RegOpenKeyExW(HKEY_CLASSES_ROOT, ten.as_ptr(), 0, KEY_READ, &mut khoa) == 0 {
            RegCloseKey(khoa);
            true
        } else {
            false
        }
    }
}

#[cfg(not(windows))]
fn doc_hkcr(_: &str) -> bool {
    false
}

fn luu(khoa: &str, gia_tri: &str) {
    cai_dat::luu(khoa, gia_tri);
}

fn luu_kho(kho: &KhoXem) {
    if let Some(tep) = du_lieu::duong(TEP_KHO) {
        if let Some(cha) = tep.parent() {
            let _ = std::fs::create_dir_all(cha);
        }
        if let Err(loi) = std::fs::write(&tep, kho.ghi()) {
            eprintln!("Không ghi được kiểu xem theo thư mục: {loi}");
        }
    }
}

/// Reads the view settings and sets the models in the UI. Call before building the controller.
/// Đọc cài đặt kiểu xem, đặt các mô hình vào giao diện. Gọi trước khi dựng bộ điều khiển.
pub fn khoi_tao(ui: &CuaSo, cd: &cai_dat::CaiDat) {
    let gd = ui.global::<GD>();
    let token = ui.global::<Token>();
    // Density no longer uses a shared "gon": Compact is a per-pane layout.
    // Mật độ không dùng "gon" chung nữa: Gọn là bố cục riêng của từng ngăn.
    token.set_gon(false);
    gd.set_hien_an(cd.hien_an);
    gd.set_hien_duoi(cd.hien_duoi);
    gd.set_o_danh_dau(cd.o_danh_dau);
    HIEN_DUOI.with(|h| h.set(cd.hien_duoi));
    let kho = du_lieu::duong(TEP_KHO).and_then(|t| std::fs::read_to_string(t).ok()).map(|v| KhoXem::doc(&v, TRAN_KHO)).unwrap_or_else(|| KhoXem::moi(TRAN_KHO));
    cot_shell::dat_them(&du_lieu::doc_cai_dat("cot_them").unwrap_or_default());
    let cot = du_lieu::doc_cai_dat("cot_chi_tiet").map(|c| doc_cot(&c)).unwrap_or_else(cot_mac_dinh);
    let tt = TrangThaiXem {
        kieu_mac_dinh: cd.kieu_xem,
        hien_an: cd.hien_an,
        kho,
        da_ap: HashMap::new(),
        luoi: [(1, 0, 0.0); 2],
        go: GoNhanh::default(),
        cot,
        rong_mac_dinh: [
            0.0,
            token.get_rong_cot_ngay(),
            token.get_rong_cot_loai(),
            token.get_rong_cot_kich_thuoc(),
            token.get_rong_cot_ngay_tao(),
            token.get_rong_cot_thuoc_tinh(),
            token.get_rong_cot_vi_tri(),
            token.get_rong_cot_tac_gia(),
            token.get_rong_cot_tieu_de(),
            token.get_rong_cot_the(),
            token.get_rong_cot_kich_thuoc_anh(),
            token.get_rong_cot_thoi_luong(),
            token.get_rong_cot_ngay(),
            token.get_rong_cot_so_trang(),
        ],
        rong_min: token.get_rong_cot_min(),
        rong_ten_min: token.get_rong_cot_ten_min(),
        rong_toi_da: token.get_rong_cot_toi_da(),
        rong_ky_tu: token.get_rong_ky_tu(),
        rong_o_danh_dau: token.get_rong_o_danh_dau() + token.get_khe(),
        o_danh_dau: cd.o_danh_dau,
        dong_mh: [Rc::new(VecModel::default()), Rc::new(VecModel::default())],
        dong_khoa: [None, None],
        cot_mh: [Rc::new(VecModel::default()), Rc::new(VecModel::default())],
        cot_chon: Rc::new(VecModel::default()),
        cot_xep: Rc::new(VecModel::default()),
        nhom_xep: Rc::new(VecModel::default()),
        ctrl: false,
        lan_du: 0.0,
    };
    gd.set_dong_trai(ModelRc::from(tt.dong_mh[0].clone()));
    gd.set_dong_phai(ModelRc::from(tt.dong_mh[1].clone()));
    gd.set_cot_trai(ModelRc::from(tt.cot_mh[0].clone()));
    gd.set_cot_phai(ModelRc::from(tt.cot_mh[1].clone()));
    gd.set_cot_tat_ca(ModelRc::from(tt.cot_chon.clone()));
    gd.set_cot_xep(ModelRc::from(tt.cot_xep.clone()));
    gd.set_nhom_xep(ModelRc::from(tt.nhom_xep.clone()));
    TT.with(|t| *t.borrow_mut() = Some(tt));
    dung_cot_chon();
}

/// Resyncs after a change (lets Slint finish what it is doing before pushing state).
/// Đồng bộ lại sau một thay đổi (để Slint xong việc đang làm rồi mới đẩy trạng thái).
fn dong_bo_sau() {
    Timer::single_shot(Duration::ZERO, || {
        if let Some(bo) = crate::dieu_khien::bo_hien_tai() {
            bo.dong_bo();
        }
    });
}

/// Whether the active pane is Whole PC search results (a separate list with no view settings).
/// Ngăn đang hoạt động có phải kết quả tìm cả máy (danh sách riêng, không có kiểu xem) không.
fn o_tim_ca_may(bo: &BoDieuKhien) -> bool {
    tim_ca_may::dang_hien() && bo.trang_thai.borrow().tab_hien().hoat_dong == 0
}

/// Sets the layout for the active pane; this layout becomes the shared default.
/// Đặt bố cục cho ngăn đang hoạt động; bố cục này thành mặc định chung.
pub fn dat_kieu(bo: &BoDieuKhien, k: u8) {
    let k = k.min(kieu::SO_KIEU - 1);
    bo.sua(|t| t.ngan_hd_mut().dat_kieu_xem(k));
    let doi = voi(|tt| {
        let doi = tt.kieu_mac_dinh != k;
        tt.kieu_mac_dinh = k;
        doi
    });
    if doi == Some(true) {
        luu("kieu_xem", TEN_KIEU[k as usize]);
        if let Some(ui) = bo.ui() {
            ui.global::<GD>().set_kieu_mac_dinh(k as i32);
        }
    }
    bo.dat_lai_hang_hd();
    bo.dong_bo();
}

/// Settings › Default layout: changes only the default for folders without a remembered view.
/// Cài đặt › Bố cục mặc định: chỉ đổi mặc định cho thư mục chưa nhớ kiểu xem.
pub fn dat_kieu_mac_dinh(k: u8) {
    let k = k.min(kieu::SO_KIEU - 1);
    voi(|tt| tt.kieu_mac_dinh = k);
    luu("kieu_xem", TEN_KIEU[k as usize]);
}

/// Settings › Reset folder views: forgets every folder's remembered view (like Folder Options ›
/// Reset Folders); open panes take the default layout.
/// Cài đặt › Đặt lại kiểu xem thư mục: quên kiểu xem đã nhớ của mọi thư mục (như Folder Options ›
/// Reset Folders); các ngăn đang mở theo bố cục mặc định.
pub fn quen_kieu_xem() {
    voi(|tt| {
        tt.kho = KhoXem::moi(TRAN_KHO);
        tt.da_ap.clear();
        luu_kho(&tt.kho);
    });
}

/// Ctrl + mouse wheel: one layout step larger (`to`) or smaller.
/// Ctrl + lăn chuột: to lên (`to`) hay nhỏ đi một nấc bố cục.
pub fn lan_ctrl(bo: &BoDieuKhien, to: bool) {
    if o_tim_ca_may(bo) {
        return;
    }
    let hien = bo.trang_thai.borrow().ngan_hd().kieu_xem();
    let moi = xem::kieu_khi_lan(hien, to);
    if moi != hien {
        dat_kieu(bo, moi);
    }
}

/// Applies the per-folder remembered view to a pane that just moved to another folder, records the
/// view the user just changed, and syncs "Hidden items" for the visible panes. Called at the start
/// of `dong_bo` (outside any state borrow).
/// Áp kiểu xem nhớ theo thư mục cho ngăn vừa sang thư mục khác, ghi kiểu xem
/// người dùng vừa đổi, và đồng bộ "Mục ẩn" cho các ngăn đang hiện. Gọi đầu
/// `dong_bo` (ngoài mọi lần mượn trạng thái).
pub fn truoc_dong_bo(bo: &BoDieuKhien) {
    ap_kieu_xem(bo);
    nap_thuoc_tinh(bo);
}

/// A remembered view that sorts or groups by a property no longer known (the settings file was lost
/// or replaced) falls back to Name and no grouping.
/// Kiểu xem đã nhớ mà sắp xếp hay nhóm theo một thuộc tính không còn biết (tệp cài đặt bị mất hay bị
/// thay) thì về theo Tên và không nhóm.
fn bo_cot_la(mut x: XemThuMuc) -> XemThuMuc {
    if matches!(x.sap_xep.cot, loi::Cot::Them(ma) if !cot_shell::la_cot(ma)) {
        x.sap_xep = loi::SapXep::default();
    }
    if matches!(x.nhom, NhomTheo::Them(ma) if !cot_shell::la_cot(ma)) {
        x.nhom = NhomTheo::Khong;
    }
    x
}

fn ap_kieu_xem(bo: &BoDieuKhien) {
    let Some((hien_an, kieu_md)) = voi(|tt| (tt.hien_an, tt.kieu_mac_dinh)) else { return };
    // Folder Options ▸ Hide protected operating system files (off: they show with the hidden items).
    // Folder Options ▸ Ẩn tệp hệ thống được bảo vệ (tắt: chúng hiện cùng các mục ẩn).
    let hien_he_thong = !crate::tuy_chon::bat(crate::tuy_chon::TuyChon::AnTepHeThong);
    // Folder Options ▸ Search ▸ Always search file names and contents (kept in step with src/tim_thu_muc.rs).
    // Folder Options ▸ Search ▸ Luôn tìm cả tên tệp và nội dung (đi cùng src/tim_thu_muc.rs).
    let tim_noi_dung = crate::tuy_chon::bat(crate::tuy_chon::TuyChon::TimNoiDung);
    let mut doi = [false; 2];
    let mut ap: Vec<(usize, PathBuf, String, XemThuMuc, u64)> = Vec::new();
    let mut luu_lai = false;
    {
        let t = bo.trang_thai.borrow();
        let tab = t.tab_hien();
        let so_ngan = if tab.chia_doi { 2 } else { 1 };
        for so in 0..so_ngan {
            let ngan = &tab.ngan[so];
            if ngan.hien_an() != hien_an || ngan.hien_he_thong() != hien_he_thong || ngan.tim_noi_dung() != tim_noi_dung {
                doi[so] = true;
            }
            if ngan.vi_tri_ao().is_some() || ngan.dang_o_tim() || ngan.duong_dan().as_os_str().is_empty() {
                continue;
            }
            let khoa = xem::khoa_thu_muc(ngan.duong_dan());
            let hien = ngan.xem();
            let cu = voi(|tt| tt.da_ap.get(&ngan.ma()).cloned()).flatten();
            match cu {
                Some((k, x)) if k == khoa => {
                    if x != hien {
                        voi(|tt| {
                            tt.kho.dat(ngan.duong_dan(), hien);
                            tt.da_ap.insert(ngan.ma(), (khoa, hien));
                        });
                        luu_lai = true;
                    }
                }
                _ => {
                    let mac_dinh = XemThuMuc::mac_dinh(kieu_md);
                    let x = voi(|tt| tt.kho.lay(ngan.duong_dan())).flatten().map_or(mac_dinh, bo_cot_la);
                    ap.push((so, ngan.duong_dan().to_path_buf(), khoa, x, ngan.ma()));
                }
            }
        }
        if luu_lai {
            voi(|tt| luu_kho(&tt.kho));
        }
        // Drops closed panes from the applied table.
        // Bỏ ngăn đã đóng khỏi bảng đã áp.
        if voi(|tt| tt.da_ap.len() > 64) == Some(true) {
            let song = t.cac_ma_ngan();
            voi(|tt| tt.da_ap.retain(|ma, _| song.contains(ma)));
        }
    }
    if doi == [false; 2] && ap.is_empty() {
        return;
    }
    bo.sua(|t| {
        let tab = t.tab_hien_mut();
        for (so, d) in doi.iter().enumerate() {
            if *d {
                tab.ngan[so].dat_hien_an(hien_an);
                tab.ngan[so].dat_hien_he_thong(hien_he_thong);
                tab.ngan[so].dat_tim_noi_dung(tim_noi_dung);
            }
        }
        for (so, _, khoa, x, ma) in &ap {
            let ngan = &mut tab.ngan[*so];
            ngan.ap_xem(*x);
            let sau = ngan.xem();
            voi(|tt| tt.da_ap.insert(*ma, (khoa.clone(), sau)));
        }
    });
    for (so, _, _, _, _) in &ap {
        doi[*so] = true;
    }
    if doi[0] || doi[1] {
        bo.dat_lai_hang();
    }
}

/// Grid column count the UI reported for pane `so` (1 for row layouts).
/// Số cột lưới giao diện đã báo cho ngăn `so` (1 với kiểu hàng).
pub fn so_cot(so: usize) -> usize {
    voi(|tt| tt.luoi[so.min(1)].0.max(1)).unwrap_or(1)
}

fn dong_gd(ngan: &Ngan, so_cot: usize) -> Vec<DongGD> {
    let nhom = ngan.cac_nhom();
    ngan.dong_hien(so_cot)
        .into_iter()
        .map(|d| match d {
            DongHien::Nhom(i) => DongGD {
                la_nhom: true,
                nhan: nhom[i].nhan.as_str().into(),
                so: nhom[i].so as i32,
                dong: nhom[i].dong,
                nhom: i as i32,
                dau: nhom[i].dau as i32,
                so_o: 0,
            },
            DongHien::Muc { dau, so } => DongGD { la_nhom: false, dau: dau as i32, so_o: so as i32, ..Default::default() },
        })
        .collect()
}

/// Details columns of a pane: enabled columns in the chosen order, plus Location
/// after Name for search results; in a narrow pane trailing columns are dropped so Name has enough room.
/// Các cột Chi tiết của một ngăn: cột đang bật theo thứ tự đã chọn, thêm Vị
/// trí sau Tên khi là kết quả tìm; ngăn hẹp thì bỏ bớt cột cuối để Tên còn đủ chỗ.
fn cot_cua_ngan(tt: &TrangThaiXem, la_tim: bool, rong_ngan: f32) -> Vec<CotGD> {
    let rong_cot = |c: &CotCauHinh| if c.rong > 0.0 { c.rong } else { tt.rong_mac_dinh.get(c.ma as usize).copied().unwrap_or(tt.rong_mac_dinh[cot_shell::MA_DAU as usize]) };
    let mut ds: Vec<(i32, f32)> = Vec::new();
    if la_tim {
        ds.push((COT_VI_TRI, tt.rong_mac_dinh[COT_VI_TRI as usize]));
    }
    ds.extend(tt.cot.iter().filter(|c| c.bat).map(|c| (c.ma, rong_cot(c))));
    // Fixed part of a row: margin, icon, spacing, scrollbar.
    // Phần cố định của một hàng: lề, biểu tượng, khoảng cách, thanh cuộn.
    let co_dinh = 72.0 + if tt.o_danh_dau { tt.rong_o_danh_dau } else { 0.0 };
    if rong_ngan > 0.0 {
        let mut con = rong_ngan - co_dinh - tt.rong_ten_min;
        let mut giu = 0;
        for (_, r) in &ds {
            if con < *r {
                break;
            }
            con -= r;
            giu += 1;
        }
        ds.truncate(giu);
    }
    ds.into_iter().map(|(ma, rong)| CotGD { ma, ten: ten_cot(ma).into(), rong, phai: ma == 3 || ma == COT_SO_TRANG }).collect()
}

/// Language changed: rebuild column names (Details header, column chooser) and group header rows.
/// Đổi ngôn ngữ: dựng lại tên cột (tiêu đề Chi tiết, bảng chọn cột) và dòng tiêu đề nhóm.
pub fn doi_ngon_ngu(t: &TrangThai) {
    voi(|tt| tt.dong_khoa = [None, None]);
    dung_cot_chon();
    dung_cot(t);
}

fn dung_cot_chon() {
    voi(|tt| {
        let mut ds = vec![CotChonGD { ma: 0, ten: ten_cot(0).into(), bat: true }];
        ds.extend(tt.cot.iter().map(|c| CotChonGD { ma: c.ma, ten: ten_cot(c.ma).into(), bat: c.bat }));
        dat_neu_khac(&tt.cot_chon, ds);
    });
}

fn dat_neu_khac<T: Clone + PartialEq + 'static>(mo_hinh: &VecModel<T>, moi: Vec<T>) {
    if mo_hinh.row_count() != moi.len() || mo_hinh.iter().zip(moi.iter()).any(|(a, b)| a != *b) {
        mo_hinh.set_vec(moi);
    }
}

/// Rebuilds the columns of both panes (after resizing, showing / hiding, reordering).
/// Dựng lại cột của hai ngăn (sau khi kéo bề rộng, bật / tắt, đổi chỗ).
fn dung_cot(t: &TrangThai) {
    let hien_tim = tim_ca_may::dang_hien();
    let tab = t.tab_hien();
    voi(|tt| {
        for so in 0..2 {
            let la_tim = (so == 0 && hien_tim) || tab.ngan[so].dang_o_tim() || tab.ngan[so].vi_tri_ao() == Some(loi::ViTriAo::ThungRac);
            let cot = cot_cua_ngan(tt, la_tim, tt.luoi[so].2);
            dat_neu_khac(&tt.cot_mh[so], cot);
        }
    });
}

/// Pushes the view part to the UI (inside `dieu_khien::dong_bo`).
/// Đẩy phần kiểu xem sang giao diện (trong `dieu_khien::dong_bo`).
pub fn dong_bo(gd: &GD, t: &TrangThai, hien_tim: bool) {
    let tab = t.tab_hien();
    let hd = tab.hoat_dong;
    let ngan_hd = tab.ngan_hd();
    gd.set_kieu_xem(ngan_hd.kieu_xem() as i32);
    let (cot_sx, nhom) = (ngan_hd.sap_xep().cot.so(), ngan_hd.nhom().so());
    gd.set_nhom_theo(nhom);
    let tim_hd = hien_tim && hd == 0;
    let mut can_hinh = false;
    let mut rat_lon = false;
    voi(|tt| {
        for so in 0..2 {
            let ngan = &tab.ngan[so];
            let thay = so == 0 || tab.chia_doi;
            let tim = so == 0 && hien_tim;
            if thay && !tim && ngan.vi_tri_ao().is_none() && !crate::hinh_xem::chi_bieu_tuong() && loi::xem::co_hinh(ngan.kieu_xem()) {
                can_hinh = true;
                rat_lon |= ngan.kieu_xem() == kieu::RAT_LON;
            }
            // Group rows.
            // Dòng nhóm.
            let so_cot = tt.luoi[so].0.max(1);
            if !thay || tim || ngan.cac_nhom().is_empty() {
                if tt.dong_khoa[so].is_some() || tt.dong_mh[so].row_count() > 0 {
                    tt.dong_mh[so].set_vec(Vec::new());
                    tt.dong_khoa[so] = None;
                }
            } else {
                let khoa = (ngan.ma(), ngan.cac_nhom().to_vec(), so_cot);
                if tt.dong_khoa[so].as_ref() != Some(&khoa) {
                    tt.dong_mh[so].set_vec(dong_gd(ngan, so_cot));
                    tt.dong_khoa[so] = Some(khoa);
                }
            }
            // Details columns.
            // Cột Chi tiết.
            let cot = cot_cua_ngan(tt, tim || ngan.dang_o_tim() || ngan.vi_tri_ao() == Some(loi::ViTriAo::ThungRac), tt.luoi[so].2);
            dat_neu_khac(&tt.cot_mh[so], cot);
        }
        // Sort and Group by menus: the usual columns, the other columns shown in Details, and the
        // property in use now even when its column is off.
        // Bảng Sắp xếp và Nhóm theo: các cột thường dùng, các cột khác đang hiện ở Chi tiết, và
        // thuộc tính đang dùng dù cột của nó đang tắt.
        let mut cac: Vec<i32> = (0..=4).collect();
        cac.extend(tt.cot.iter().filter(|c| c.bat && c.ma > 4).map(|c| c.ma));
        let dang_dung = |ma: i32| (ma > 5 && !cac.contains(&ma)).then_some(ma);
        let xep = cac.iter().copied().chain(dang_dung(cot_sx)).map(|ma| CotChonGD { ma, ten: ten_cot(ma).into(), bat: ma == cot_sx }).collect();
        dat_neu_khac(&tt.cot_xep, xep);
        // Group numbers: 1 + column for the usual columns, the column id for properties.
        // Số nhóm: 1 + cột với các cột thường dùng, mã cột với thuộc tính.
        let mut nhom_ds = vec![CotChonGD { ma: 0, ten: loi::ngon_ngu::tr("(None)", "Không nhóm").into(), bat: nhom == 0 }];
        nhom_ds.extend(cac.iter().copied().filter(|ma| *ma != 5).chain(dang_dung(nhom)).map(|ma| {
            let so = if ma <= 4 { ma + 1 } else { ma };
            CotChonGD { ma: so, ten: ten_cot(ma).into(), bat: so == nhom }
        }));
        dat_neu_khac(&tt.nhom_xep, nhom_ds);
        // Arrow key step in the active pane.
        // Bước của phím mũi tên ở ngăn hoạt động.
        let (doc, ngang) = if tim_hd || ngan_hd.vi_tri_ao().is_some() || ngan_hd.dang_o_tim() {
            (1, 0)
        } else {
            let (so_cot, so_hang, _) = tt.luoi[hd];
            if so_hang > 0 {
                (1, so_hang as i32)
            } else if xem::la_hang(ngan_hd.kieu_xem()) {
                (1, 0)
            } else {
                (so_cot.max(1) as i32, 1)
            }
        };
        gd.set_buoc_doc(doc);
        gd.set_buoc_ngang(ngang);
    });
    // Grid images at the tile's real pixel size (sharp at 125 %, 150 %, 200 %).
    // Hình lưới đúng số điểm ảnh thật của ô (nét ở 125 %, 150 %, 200 %).
    hinh_xem::dat_co_luoi(hinh_xem::co_theo_ti_le(if rat_lon { 192.0 } else { 96.0 }, crate::bieu_tuong_tep::ti_le()));
    if can_hinh != hinh_xem::luoi() {
        hinh_xem::dat_luoi(can_hinh);
    }
    // Auto-refresh: watch the real folders of the visible panes.
    // Tự làm mới: theo dõi thư mục thật của các ngăn đang hiện.
    let so_ngan = if tab.chia_doi { 2 } else { 1 };
    let muon: Vec<(u64, PathBuf)> = tab.ngan[..so_ngan]
        .iter()
        .filter(|n| n.vi_tri_ao().is_none() && !n.dang_o_tim() && theo_doi::theo_duoc(n.duong_dan()))
        .map(|n| (n.ma(), n.duong_dan().to_path_buf()))
        .collect();
    theo_doi::cap_nhat(&muon);
}

/// "12 items", "5 of 12 items" when filtering, "N results" when searching.
/// "12 mục", "5 trên 12 mục" khi đang lọc, "N kết quả" khi đang tìm.
fn dem_muc(ngan: &Ngan) -> String {
    if ngan.dang_o_tim() {
        let (hien, tong) = (ngan.so_hien(), ngan.tong_ket_qua().max(ngan.so_hien()));
        return if tong > hien {
            let (tong, hien) = (dinh_dang::so_nhom(tong as u64), dinh_dang::so_nhom(hien as u64));
            loi::trf!("{tong} results, showing the first {hien}", "{tong} kết quả, hiện {hien} kết quả đầu")
        } else {
            let so = dinh_dang::so_nhom(hien as u64);
            if hien == 1 { loi::trf!("{so} result", "{so} kết quả") } else { loi::trf!("{so} results", "{so} kết quả") }
        };
    }
    let (hien, tat_ca) = (ngan.so_sau_loc(), ngan.so_tat_ca());
    if hien == tat_ca {
        n_muc(tat_ca, &dinh_dang::so_nhom(tat_ca as u64))
    } else {
        let (hien, tat_ca) = (dinh_dang::so_nhom(hien as u64), dinh_dang::so_nhom(tat_ca as u64));
        loi::trf!("{hien} of {tat_ca} items", "{hien} trên {tat_ca} mục")
    }
}

/// "3 items selected  1.2 MB" (total size of the selected files; folders are not
/// counted and not read into). Empty when nothing is selected, like File Explorer.
/// "3 mục đã chọn  1,2 MB" (tổng kích thước các tệp đang chọn; thư mục không
/// tính vào, không đọc vào trong). Không chọn gì thì rỗng, như File Explorer.
pub fn chu_da_chon(so_chon: usize, cac: &[(bool, u64)]) -> String {
    if so_chon == 0 {
        return String::new();
    }
    let co_tep = cac.iter().any(|(la_thu_muc, _)| !la_thu_muc);
    let tong: u64 = cac.iter().filter(|(la_thu_muc, _)| !la_thu_muc).map(|(_, co)| co).sum();
    let so = dinh_dang::so_nhom(so_chon as u64);
    let chon = match loi::ngon_ngu::hien_tai() {
        loi::ngon_ngu::NgonNgu::Vi => format!("{so} mục đã chọn"),
        loi::ngon_ngu::NgonNgu::En if so_chon == 1 => format!("{so} item selected"),
        loi::ngon_ngu::NgonNgu::En => format!("{so} items selected"),
    };
    if co_tep {
        format!("{chon}  {}", dinh_dang::kich_thuoc(tong))
    } else {
        chon
    }
}

fn da_chon(ngan: &Ngan) -> String {
    let cac: Vec<(bool, u64)> = ngan.cac_muc_chon().iter().map(|m| (m.la_thu_muc, m.kich_thuoc)).collect();
    chu_da_chon(ngan.so_chon(), &cac)
}

/// Status bar cells and the running task (its own pill) for the visible tab.
/// Các ô của thanh trạng thái và việc đang chạy (viên thuốc riêng) của tab đang hiện.
pub fn dong_trang_thai(t: &TrangThai) -> (Vec<SharedString>, String) {
    let tab = t.tab_hien();
    let mut doan: Vec<SharedString> = Vec::new();
    if tab.chia_doi {
        for (so, ten) in [loi::ngon_ngu::tr("Left pane", "Ngăn trái"), loi::ngon_ngu::tr("Right pane", "Ngăn phải")].iter().enumerate() {
            let ngan = &tab.ngan[so];
            let chon = da_chon(ngan);
            let chon = if chon.is_empty() { chon } else { format!(", {chon}") };
            doan.push(format!("{ten}: {}{chon}", dem_muc(ngan)).into());
        }
    } else {
        let ngan = &tab.ngan[0];
        doan.push(dem_muc(ngan).into());
        let chon = da_chon(ngan);
        if !chon.is_empty() {
            doan.push(chon.into());
        }
    }
    let ngan = tab.ngan_hd();
    let viec = if ngan.dang_tim() {
        loi::trf!("Searching in {}…", "Đang tìm trong {}…", ngan.tieu_de())
    } else if ngan.dang_tai() {
        loi::ngon_ngu::tr("Loading…", "Đang liệt kê…").to_string()
    } else if ngan.dang_nap() {
        loi::ngon_ngu::tr("Reading file details…", "Đang đọc thông tin tệp…").to_string()
    } else {
        String::new()
    };
    (doan, viec)
}

/// Size-to-fit width of a column (estimated from the character count of the visible items).
/// Bề rộng vừa nội dung của một cột (ước theo số ký tự của các mục đang hiện).
fn rong_vua(tt: &TrangThaiXem, ngan: &Ngan, ma: i32) -> f32 {
    let mut dai = ten_cot(ma).chars().count() + 2;
    for i in 0..ngan.so_hien().min(5000) {
        let Some(m) = ngan.muc_hien(i) else { continue };
        let n = match ma {
            1 => dinh_dang::ngay_sua_muc(m).chars().count(),
            2 => m.loai.chars().count(),
            3 => dinh_dang::kich_thuoc_muc(m).chars().count(),
            4 => 16,
            5 => m.chu_thuoc_tinh().chars().count(),
            ma if cot_shell::la_cot(ma) => cot_shell::da_co(&ngan.thu_muc_cua(m), m, ma).map_or(0, |g| g.chars().count()),
            _ => m.phu.as_ref().map_or(0, |p| p.vi_tri.chars().count()),
        };
        dai = dai.max(n);
    }
    (dai as f32 * tt.rong_ky_tu + 16.0).clamp(tt.rong_min, tt.rong_toi_da)
}

/// Wires the UI callbacks. Called after `noi_day::noi` (replaces the old way of changing the view).
/// Nối các lời gọi lại của giao diện. Gọi sau `noi_day::noi` (thay cách đổi kiểu xem cũ).
pub fn noi(ui: &CuaSo, bo: &Rc<BoDieuKhien>) {
    let gd = ui.global::<GD>();

    // Re-list silently when a pane's folder changes on disk.
    // Liệt kê lại ngầm khi thư mục của một ngăn đổi trên đĩa.
    theo_doi::dat_khi_doi(std::sync::Arc::new(|ma| {
        let _ = slint::invoke_from_event_loop(move || lam_moi_ngan(ma));
    }));

    let b = bo.clone();
    gd.on_doi_kieu_xem(move |k| dat_kieu(&b, k.clamp(0, kieu::SO_KIEU as i32 - 1) as u8));

    let b = bo.clone();
    gd.on_phim_xem(move |chu| match kieu_theo_chu_phim(chu.as_str()) {
        Some(k) if !o_tim_ca_may(&b) => {
            dat_kieu(&b, k);
            true
        }
        Some(_) => true,
        None => false,
    });

    let b = bo.clone();
    gd.on_dat_nhom(move |n| {
        if o_tim_ca_may(&b) {
            return;
        }
        b.sua(|t| t.ngan_hd_mut().dat_nhom(NhomTheo::tu_so(n)));
        b.dat_lai_hang_hd();
        b.dong_bo();
    });

    let b = bo.clone();
    gd.on_bat_tat_nhom(move |so, nhom| {
        let so = so.clamp(0, 1) as usize;
        b.sua(|t| {
            t.kich_hoat_ngan(so);
            t.ngan_hd_mut().bat_tat_nhom(nhom.max(0) as usize);
        });
        b.dat_lai_hang_hd();
        b.dong_bo();
    });

    let (b, ui_yeu) = (bo.clone(), ui.as_weak());
    gd.on_bat_tat_hien(move |cai| {
        let Some(ui) = ui_yeu.upgrade() else { return };
        let gd = ui.global::<GD>();
        match cai.as_str() {
            "an" => {
                let bat = !gd.get_hien_an();
                gd.set_hien_an(bat);
                voi(|tt| tt.hien_an = bat);
                luu("hien_an", if bat { "co" } else { "khong" });
            }
            "duoi" => {
                let bat = !gd.get_hien_duoi();
                gd.set_hien_duoi(bat);
                HIEN_DUOI.with(|h| h.set(bat));
                luu("hien_duoi", if bat { "co" } else { "khong" });
            }
            "o_danh_dau" => {
                let bat = !gd.get_o_danh_dau();
                gd.set_o_danh_dau(bat);
                voi(|tt| tt.o_danh_dau = bat);
                luu("o_danh_dau", if bat { "co" } else { "khong" });
            }
            khac => eprintln!("Không có tuỳ chọn hiện «{khac}»"),
        }
        b.dat_lai_hang();
        b.dong_bo();
    });

    let (b, ui_yeu) = (bo.clone(), ui.as_weak());
    gd.on_lenh_chon(move |lenh| {
        if lenh == 0 {
            if let Some(ui) = ui_yeu.upgrade() {
                ui.global::<GD>().invoke_chon_het();
            }
            return;
        }
        if o_tim_ca_may(&b) {
            return;
        }
        let so = b.trang_thai.borrow().tab_hien().hoat_dong;
        b.doi_vung_chon(so, |n| if lenh == 1 { n.bo_chon_het() } else { n.dao_chon() });
    });

    let b = bo.clone();
    gd.on_dao_chon_tro(move || {
        if o_tim_ca_may(&b) {
            return;
        }
        let so = b.trang_thai.borrow().tab_hien().hoat_dong;
        b.doi_vung_chon(so, |n| n.dao_chon_tro());
    });

    let b = bo.clone();
    gd.on_go_nhanh(move |chu| {
        if !la_chu_go(chu.as_str()) {
            return false;
        }
        // Folder Options ▸ When typing into list view ▸ Automatically type into the Search Box: the
        // character starts a search and the search box takes the keyboard (caret at the end).
        // Folder Options ▸ Khi gõ trong danh sách ▸ Tự nhập vào ô tìm: chữ vừa gõ bắt đầu một lần tìm
        // và ô tìm nhận bàn phím (con trỏ ở cuối).
        if crate::tuy_chon::bat(crate::tuy_chon::TuyChon::GoVaoOTim) && chu.as_str() != " " {
            let Some(ui) = b.ui() else { return false };
            let gd = ui.global::<GD>();
            let moi = format!("{}{}", gd.get_loc(), chu);
            gd.set_loc(moi.as_str().into());
            gd.invoke_dat_loc(moi.into());
            let dh = ui.global::<crate::DH>();
            dh.set_dem_cuoi_tim(dh.get_dem_cuoi_tim().wrapping_add(1));
            return true;
        }
        if o_tim_ca_may(&b) {
            return false;
        }
        let bay_gio = Instant::now();
        let Some(go) = voi(|tt| {
            // Space is a character only in the middle of a typing sequence.
            // Phím cách chỉ là chữ khi đang giữa một chuỗi gõ.
            if chu.as_str() == " " && !tt.go.dang_go(bay_gio) {
                return None;
            }
            Some(tt.go.go(chu.as_str(), bay_gio))
        })
        .flatten() else {
            return false;
        };
        let so = b.trang_thai.borrow().tab_hien().hoat_dong;
        b.doi_vung_chon(so, |n| {
            n.go_nhanh_toi(&go);
        });
        true
    });

    let b = bo.clone();
    gd.on_bao_cuon(move |so, noi, cuon| {
        if !tim_ca_may::dat_cuon(noi.as_str(), cuon) {
            b.sua(|t| t.tab_hien_mut().ngan[so.clamp(0, 1) as usize].dat_cuon(noi.as_str(), cuon));
        }
    });

    let b = bo.clone();
    gd.on_bao_luoi(move |so, so_cot, so_hang, rong| {
        let so = so.clamp(0, 1) as usize;
        let moi = (so_cot.max(1) as usize, so_hang.max(0) as usize, rong);
        let doi = voi(|tt| {
            let doi = tt.luoi[so] != moi;
            tt.luoi[so] = moi;
            doi
        });
        if doi == Some(true) {
            let _ = &b;
            dong_bo_sau();
        }
    });

    let b = bo.clone();
    gd.on_doi_rong_cot(move |ma, rong| {
        voi(|tt| {
            let (min, max) = (tt.rong_min, tt.rong_toi_da);
            if let Some(c) = tt.cot.iter_mut().find(|c| c.ma == ma) {
                c.rong = rong.clamp(min, max);
            }
        });
        dung_cot(&b.trang_thai.borrow());
    });

    gd.on_xong_rong_cot(|| {
        if let Some(chu) = voi(|tt| ghi_cot(&tt.cot)) {
            luu("cot_chi_tiet", &chu);
        }
    });

    let b = bo.clone();
    gd.on_bat_tat_cot(move |ma| {
        let Some(chu) = voi(|tt| {
            if let Some(c) = tt.cot.iter_mut().find(|c| c.ma == ma) {
                c.bat = !c.bat;
            }
            ghi_cot(&tt.cot)
        }) else {
            return;
        };
        luu("cot_chi_tiet", &chu);
        dung_cot_chon();
        b.dong_bo();
        // A Windows property column: the rows already shown read their values again.
        // Cột thuộc tính Windows: các hàng đang hiện đọc lại giá trị.
        if cot_shell::la_cot(ma) {
            b.dat_lai_hang();
        }
    });

    let b = bo.clone();
    gd.on_doi_cho_cot(move |ma, huong| {
        let Some(chu) = voi(|tt| {
            if let Some(i) = tt.cot.iter().position(|c| c.ma == ma) {
                let j = i as i32 + huong.signum();
                if j >= 0 && (j as usize) < tt.cot.len() {
                    tt.cot.swap(i, j as usize);
                }
            }
            ghi_cot(&tt.cot)
        }) else {
            return;
        };
        luu("cot_chi_tiet", &chu);
        dung_cot_chon();
        dung_cot(&b.trang_thai.borrow());
    });

    // Header dragged and dropped (`den` = column id × 2, + 1 = after it).
    // Kéo thả tiêu đề cột (`den` = mã cột × 2, + 1 = sau nó).
    let b = bo.clone();
    gd.on_tha_cot(move |tu, den| {
        let Some(chu) = voi(|tt| doi_cho_theo_keo(&mut tt.cot, tu, den).then(|| ghi_cot(&tt.cot))).flatten() else {
            return;
        };
        luu("cot_chi_tiet", &chu);
        dung_cot_chon();
        dung_cot(&b.trang_thai.borrow());
    });

    let b = bo.clone();
    gd.on_vua_cot(move || {
        if o_tim_ca_may(&b) {
            return;
        }
        let Some(chu) = ({
            let t = b.trang_thai.borrow();
            let ngan = t.ngan_hd();
            voi(|tt| {
                let rong: Vec<(i32, f32)> = tt.cot.iter().filter(|c| c.bat).map(|c| (c.ma, rong_vua(tt, ngan, c.ma))).collect();
                for (ma, r) in rong {
                    if let Some(c) = tt.cot.iter_mut().find(|c| c.ma == ma) {
                        c.rong = r;
                    }
                }
                ghi_cot(&tt.cot)
            })
        }) else {
            return;
        };
        luu("cot_chi_tiet", &chu);
        dung_cot(&b.trang_thai.borrow());
    });

    crate::chon_chi_tiet::noi(ui, bo);
    crate::quet::noi(ui, bo);
    cai_ctrl_lan(ui, bo);
}

/// Ctrl + mouse wheel changes the layout step. Slint does not deliver the Ctrl key with wheel
/// events to the list (Flickable swallows them first), so catch it at the winit level: the app's
/// only window event filter lives here (the `tu_do` measuring mode replaces it with its own filter).
/// Ctrl + lăn chuột đổi nấc bố cục. Slint không báo phím Ctrl kèm sự kiện lăn
/// tới được danh sách (Flickable nuốt trước), nên bắt ở tầng winit: lọc sự kiện
/// cửa sổ duy nhất của ứng dụng nằm ở đây (chế độ đo `tu_do` thay bằng lọc riêng).
fn cai_ctrl_lan(ui: &CuaSo, bo: &Rc<BoDieuKhien>) {
    use slint::winit_030::winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
    use slint::winit_030::{EventResult, WinitWindowAccessor};
    let b = Rc::downgrade(bo);
    let ui_yeu = ui.as_weak();
    ui.window().on_winit_window_event(move |_, su_kien| match su_kien {
        WindowEvent::ModifiersChanged(m) => {
            voi(|tt| tt.ctrl = m.state().control_key());
            EventResult::Propagate
        }
        WindowEvent::Focused(false) => {
            voi(|tt| tt.ctrl = false);
            if let Some(bo) = b.upgrade().filter(|_| crate::quet::dang_cho()) {
                crate::quet::dung(&bo);
            }
            EventResult::Propagate
        }
        // Moved to a monitor with another DPI: large icons are rebuilt at the new pixel size.
        // Sang màn hình DPI khác: biểu tượng lớn dựng lại theo số điểm ảnh mới.
        WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
            // Interface scale (src/ti_le.rs): a pinned size stays whatever Windows announces, so
            // the message is not passed on; in either case the window is brought to the factor
            // that applies once this message has been handled.
            // Tỷ lệ giao diện (src/ti_le.rs): cỡ đã ghim giữ nguyên dù Windows báo gì, nên tin nhắn
            // không được chuyển tiếp; trường hợp nào cửa sổ cũng được đưa về hệ số đang áp dụng
            // sau khi tin nhắn này được xử lý xong.
            let ui_yeu = ui_yeu.clone();
            slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                if let Some(ui) = ui_yeu.upgrade() {
                    crate::ti_le::ap(&ui);
                }
            });
            if crate::ti_le::dang_ghim() {
                return EventResult::PreventDefault;
            }
            crate::bieu_tuong_tep::dat_ti_le(*scale_factor as f32);
            // Rows ask their icons again and the grid picks its thumbnail size for the new scale.
            // Các hàng hỏi lại biểu tượng và lưới chọn cỡ hình thu nhỏ theo hệ số mới.
            crate::hinh_xem::goi_ve(false);
            EventResult::Propagate
        }
        // A key is about to reach Slint: make sure something has the keyboard focus.
        // Sắp có phím tới Slint: bảo đảm có phần tử giữ tiêu điểm bàn phím.
        WindowEvent::KeyboardInput { event, .. } => {
            if event.state == ElementState::Pressed {
                if let Some(ui) = ui_yeu.upgrade() {
                    crate::tieu_diem::giu(&ui);
                }
            }
            EventResult::Propagate
        }
        // Drag-select (src/quet.rs).
        // Quét chọn (src/quet.rs).
        WindowEvent::CursorMoved { position, .. } if crate::quet::dang_cho() => {
            let nhan = ui_yeu.upgrade().is_some_and(|ui| {
                let p = position.to_logical::<f32>(f64::from(ui.window().scale_factor()));
                crate::quet::re(&ui, p.x, p.y)
            });
            if nhan {
                EventResult::PreventDefault
            } else {
                EventResult::Propagate
            }
        }
        WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } if crate::quet::dang_cho() => {
            if let Some(bo) = b.upgrade() {
                crate::quet::nha(&bo);
            }
            EventResult::Propagate
        }
        // The Back / Forward buttons of a mouse, wherever the pointer is: like Alt+Left / Alt+Right.
        // Slint never sees them (it would only hand them to the item under the pointer).
        // Nút Lùi / Tới của chuột, con trỏ ở đâu cũng được: như Alt+Trái / Alt+Phải. Slint không
        // nhận được chúng (nó chỉ đưa cho phần tử nằm dưới con trỏ).
        WindowEvent::MouseInput { state, button: button @ (MouseButton::Back | MouseButton::Forward), .. } => {
            if *state == ElementState::Pressed {
                if let Some(ui) = b.upgrade().and_then(|bo| bo.ui()) {
                    let gd = ui.global::<GD>();
                    if *button == MouseButton::Back {
                        gd.invoke_lui();
                    } else {
                        gd.invoke_toi();
                    }
                }
            }
            EventResult::PreventDefault
        }
        // Ctrl of the wheel: from the wheel message itself (a touchpad pinch carries the flag
        // without any key), else from the keyboard (src/chuot.rs).
        // Ctrl của lần lăn: lấy từ chính tin nhắn lăn (cử chỉ chụm trên bàn di chuột có cờ đó mà
        // không cần phím nào), không có thì theo bàn phím (src/chuot.rs).
        WindowEvent::MouseWheel { delta, .. } if crate::chuot::ctrl_khi_lan(voi(|tt| tt.ctrl) == Some(true)) => {
            let buoc = match delta {
                MouseScrollDelta::LineDelta(_, y) => *y as f64,
                MouseScrollDelta::PixelDelta(p) => p.y / 60.0,
            };
            let nac = voi(|tt| {
                tt.lan_du += buoc;
                let nac = tt.lan_du.trunc();
                tt.lan_du -= nac;
                nac as i32
            })
            .unwrap_or(0);
            if nac != 0 {
                if let Some(bo) = b.upgrade() {
                    lan_ctrl(&bo, nac > 0);
                }
            }
            EventResult::PreventDefault
        }
        _ => EventResult::Propagate,
    });
}

/// The folder of pane `ma` just changed on disk: re-list silently (keeping selection
/// and scroll position). If a rename is in progress in the list, wait until it finishes.
/// Thư mục của ngăn `ma` vừa đổi trên đĩa: liệt kê lại ngầm (giữ vùng chọn,
/// chỗ cuộn). Đang đổi tên trong danh sách thì chờ đổi tên xong.
fn lam_moi_ngan(ma: u64) {
    let Some(bo) = crate::dieu_khien::bo_hien_tai() else { return };
    let dang_doi_ten = bo.ui().is_some_and(|ui| ui.global::<GD>().get_doi_ten_hang() >= 0);
    if dang_doi_ten {
        Timer::single_shot(Duration::from_millis(500), move || lam_moi_ngan(ma));
        return;
    }
    let yc = bo.sua(|t| {
        let tab = t.tab_hien_mut();
        let so_ngan = if tab.chia_doi { 2 } else { 1 };
        tab.ngan[..so_ngan].iter_mut().find(|n| n.ma() == ma).and_then(|n| n.lam_moi_ngam())
    });
    if let Some(yc) = yc {
        bo.chay(yc);
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn keo_tieu_de_doi_cho_cot() {
        let thu_tu = |c: &[CotCauHinh]| c.iter().map(|c| c.ma).collect::<Vec<_>>();
        let mut cot = cot_mac_dinh();
        let dau = thu_tu(&cot);
        // Last column dropped right after Name: becomes first.
        // Cột cuối thả ngay sau Tên: thành đầu tiên.
        let cuoi = *dau.last().unwrap();
        assert!(doi_cho_theo_keo(&mut cot, cuoi, 1));
        assert_eq!(thu_tu(&cot)[0], cuoi);
        // First dropped after the second: they swap.
        // Cột đầu thả sau cột thứ hai: đổi chỗ nhau.
        let (a, b) = (cot[0].ma, cot[1].ma);
        assert!(doi_cho_theo_keo(&mut cot, a, b * 2 + 1));
        assert_eq!(&thu_tu(&cot)[..2], &[b, a]);
        // Dropped on itself, on nothing, or dragging Name: no change.
        // Thả lên chính nó, không có đích, hay kéo cột Tên: không đổi.
        let truoc = thu_tu(&cot);
        assert!(!doi_cho_theo_keo(&mut cot, a, a * 2));
        assert!(!doi_cho_theo_keo(&mut cot, a, -1));
        assert!(!doi_cho_theo_keo(&mut cot, 0, b * 2));
        assert!(!doi_cho_theo_keo(&mut cot, a, 99 * 2));
        assert_eq!(thu_tu(&cot), truoc);
    }

    #[test]
    fn cau_hinh_cot_doc_ghi() {
        let md = cot_mac_dinh();
        assert_eq!(md.iter().filter(|c| c.bat).map(|c| c.ma).collect::<Vec<_>>(), vec![1, 2, 3]);
        assert_eq!(doc_cot(&ghi_cot(&md)), md);
        // Reorder, enable Attributes, widen Type; missing columns appended at the end, unknown / duplicate ones dropped.
        // Đổi chỗ, bật Thuộc tính, kéo rộng Loại; cột thiếu thêm vào cuối, cột lạ / trùng bỏ.
        let c = doc_cot("2:1:180,5:1:0,1:0:0,99:1:0,6:1:0,2:0:50,9:1:0");
        assert_eq!(c.iter().map(|c| c.ma).collect::<Vec<_>>(), vec![2, 5, 1, 9, 3, 4, 7, 8, 10, 11, 12, 13]);
        assert_eq!(c[0], CotCauHinh { ma: 2, bat: true, rong: 180.0 });
        // 5 on, 1 off, 9 (Tags) on, then the missing ones in their default state: 3 on, 4 and 7… off.
        // 5 bật, 1 tắt, 9 (Thẻ) bật, rồi các cột thiếu ở trạng thái mặc định: 3 bật, 4 và 7… tắt.
        assert_eq!(c.iter().map(|c| c.bat).collect::<Vec<_>>(), vec![true, true, false, true, true, false, false, false, false, false, false, false]);
        assert_eq!(doc_cot("hỏng"), md);
    }

    #[test]
    fn phim_kieu_xem_va_chu_go() {
        assert_eq!(kieu_theo_chu_phim("2"), Some(kieu::LON));
        assert_eq!(kieu_theo_chu_phim("@"), Some(kieu::LON));
        assert_eq!(kieu_theo_chu_phim("^"), Some(kieu::CHI_TIET));
        assert_eq!(kieu_theo_chu_phim("%"), Some(kieu::DANH_SACH));
        assert_eq!(kieu_theo_chu_phim("9"), None);
        assert!(la_chu_go("a") && la_chu_go("Đ") && la_chu_go(" "));
        assert!(!la_chu_go("\t") && !la_chu_go("\u{1b}") && !la_chu_go("\u{F700}") && !la_chu_go("ab") && !la_chu_go(""));
    }

    #[test]
    fn chu_thanh_trang_thai_da_chon() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        assert_eq!(chu_da_chon(0, &[]), "");
        // Folders do not count toward size; with only folders, no size is shown.
        // Thư mục không tính kích thước; chỉ có thư mục thì không ghi kích thước.
        assert_eq!(chu_da_chon(1, &[(true, 0)]), "1 mục đã chọn");
        let co = chu_da_chon(3, &[(false, 1024 * 1024), (false, 1024 * 1024), (true, 999)]);
        assert!(co.starts_with("3 mục đã chọn  "), "{co}");
        assert_eq!(co, format!("3 mục đã chọn  {}", dinh_dang::kich_thuoc(2 * 1024 * 1024)));
    }

    #[test]
    fn chu_tieng_anh_so_it_so_nhieu() {
        // English on this thread only: singular / plural and column names.
        // Tiếng Anh chỉ trên luồng này: số ít / số nhiều và tên cột.
        loi::ngon_ngu::dat_cho_luong(Some(loi::ngon_ngu::NgonNgu::En));
        assert_eq!(chu_da_chon(1, &[(true, 0)]), "1 item selected");
        assert_eq!(chu_da_chon(2, &[(true, 0), (true, 0)]), "2 items selected");
        assert_eq!((n_muc(1, "1"), n_muc(5, "5")), ("1 item".to_string(), "5 items".to_string()));
        assert_eq!(ten_cot(1), "Date modified");
        loi::ngon_ngu::dat_cho_luong(Some(loi::ngon_ngu::NgonNgu::Vi));
        assert_eq!(n_muc(5, "5"), "5 mục");
        assert_eq!(ten_cot(1), "Ngày sửa đổi");
        loi::ngon_ngu::dat_cho_luong(None);
    }
}
