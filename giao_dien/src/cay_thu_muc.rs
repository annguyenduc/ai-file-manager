//! Folder tree of the navigation pane (Tree mode, like File Explorer 11's navigation pane).
//! Roots are the navigation entries, gathered into clusters that open and close with one click:
//! Home and OneDrive on top, then "Pinned" (the folders pinned to Quick access), "Personal
//! folders" (Desktop, Downloads, Documents… and the Recycle Bin) and This PC with the drives
//! under it. A cluster header is a row of the tree like any other, but it is not a folder: it
//! only opens and closes, and which clusters are closed is remembered between runs.
//! Real folders expand lazily, their subfolders are read on a background
//! thread, then a second pass checks which of them have subfolders (no arrow when none).
//! The tree is flattened into one model (`GD.cay`) that a ListView draws virtualized, so a
//! folder with thousands of subfolders (C:\Windows\WinSxS) does not freeze the UI.
//!
//! Cây thư mục của ngăn điều hướng (chế độ Cây, như ngăn điều hướng của File Explorer 11).
//! Gốc là các mục điều hướng, gom thành các cụm bấm một lần là mở ra đóng lại: Trang chủ và
//! OneDrive ở trên cùng, rồi "Đã ghim" (các thư mục ghim vào Truy cập nhanh), "Thư mục cá nhân"
//! (Màn hình nền, Tải về, Tài liệu… và Thùng rác) và Máy này với các ổ đĩa dưới nó. Tiêu đề cụm
//! là một hàng của cây như mọi hàng khác, nhưng không phải thư mục: nó chỉ mở ra đóng lại, và
//! cụm nào đang đóng được nhớ giữa các lần chạy.
//! Thư mục thật mở dần, thư mục con đọc ở luồng nền, rồi lượt thứ hai dò xem thư
//! mục nào còn thư mục con (không có thì không vẽ mũi tên). Cây được trải phẳng thành một mô
//! hình (`GD.cay`) mà ListView vẽ ảo hoá, nên thư mục có hàng nghìn thư mục con
//! (C:\Windows\WinSxS) không làm treo giao diện.

use crate::{CuaSo, LoiTatGD, NutCayGD, GD};
use loi::sap_xep::so_tu_nhien;
use slint::{ComponentHandle, Image, Model, ModelRc, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::collections::HashSet;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

/// Navigation group numbers (see LoiTatGD.nhom in ui/trang_thai.slint).
/// Số nhóm điều hướng (xem LoiTatGD.nhom trong ui/trang_thai.slint).
const NHOM_TRANG_CHU: i32 = 0;
const NHOM_GHIM: i32 = 1;
const NHOM_O_DIA: i32 = 2;
const NHOM_QUEN: i32 = 3;
const NHOM_MAY_NAY: i32 = 4;
/// A cluster header (not a folder; ui/ngan_dieu_huong.slint draws and handles it by this number).
/// Tiêu đề cụm (không phải thư mục; ui/ngan_dieu_huong.slint vẽ và xử lý nó theo số này).
const NHOM_CUM: i32 = 10;
/// "Paths" of the two cluster headers: no folder can have them, so nothing ever walks into them.
/// "Đường dẫn" của hai tiêu đề cụm: không thư mục nào có được, nên không gì đi lạc vào chúng.
const CUM_GHIM: &str = "cum:ghim";
const CUM_QUEN: &str = "cum:quen";
/// Glyph numbers of the two headers (KyHieu.theo_so): pin, folder.
/// Số ký hiệu của hai tiêu đề (KyHieu.theo_so): ghim, thư mục.
const KY_HIEU_GHIM: i32 = 16;
const KY_HIEU_THU_MUC: i32 = 8;

/// Subfolders checked for "has subfolders" per expanded folder; the rest keep their arrow.
/// Số thư mục con được dò "còn thư mục con không" mỗi lần mở; phần còn lại giữ mũi tên.
const TOI_DA_DO_CON: usize = 3000;
/// Entries read per folder when checking for a subfolder (a folder of only files stops early).
/// Số mục đọc mỗi thư mục khi dò thư mục con (thư mục toàn tệp thì dừng sớm).
const TOI_DA_MUC_DO: usize = 4000;
/// Rows of "has subfolders" results sent back to the UI at once.
/// Số kết quả "còn thư mục con" gửi về giao diện mỗi lần.
const LO_CO_CON: usize = 200;
/// Hovering a dragged item over a closed node this long opens it (File Explorer does the same).
/// Rê mục đang kéo trên một nút đóng lâu chừng này thì nút tự mở (File Explorer cũng vậy).
const CHO_MO_KHI_KEO: Duration = Duration::from_millis(800);

const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;

#[derive(Clone)]
struct Nut {
    duong: PathBuf,
    ten: String,
    cap: i32,
    mo: bool,
    // None: not checked yet (the arrow is drawn); Some(false): no subfolder.
    // None: chưa dò (vẫn vẽ mũi tên); Some(false): không có thư mục con.
    co_con: Option<bool>,
    dang_tai: bool,
    // Glyph number (KyHieu.theo_so) for the navigation entries, -1 for an ordinary folder.
    // Số ký hiệu (KyHieu.theo_so) cho các mục điều hướng, -1 cho thư mục thường.
    ky_hieu: i32,
    nhom: i32,
    da_dung: f32,
    mo_ta: String,
}

impl Nut {
    fn tu_loi_tat(l: &LoiTatGD, cap: i32) -> Nut {
        let duong = PathBuf::from(l.duong_dan.as_str());
        let ao = loi::vi_tri_ao::cua(&duong).is_some();
        Nut {
            duong,
            ten: l.ten.to_string(),
            cap,
            // This PC starts open (its drives are listed right under it).
            // Máy này mở sẵn (các ổ đĩa nằm ngay dưới nó).
            mo: l.nhom == NHOM_MAY_NAY,
            co_con: if l.nhom == NHOM_TRANG_CHU || (ao && l.nhom != NHOM_MAY_NAY) { Some(false) } else { None },
            dang_tai: false,
            ky_hieu: l.bieu_tuong,
            nhom: l.nhom,
            da_dung: l.da_dung,
            mo_ta: l.mo_ta.to_string(),
        }
    }
}

#[derive(Default)]
struct Cay {
    nut: Vec<Nut>,
    mo_hinh: Rc<VecModel<NutCayGD>>,
    // Drive entries, re-inserted when This PC is opened again.
    // Các mục ổ đĩa, chèn lại khi mở lại Máy này.
    o_dia: Vec<LoiTatGD>,
    // Members of the two clusters (pinned folders, personal folders), re-inserted the same way.
    // Thành viên của hai cụm (thư mục ghim, thư mục cá nhân), chèn lại theo cùng cách.
    ghim: Vec<LoiTatGD>,
    quen: Vec<LoiTatGD>,
    // Clusters closed by the user (saved with `dong_may_nay`).
    // Các cụm người dùng đã đóng (lưu cùng `dong_may_nay`).
    dong_ghim: bool,
    dong_quen: bool,
    // Keys of the expanded nodes (kept when the roots are rebuilt).
    // Khoá của các nút đang mở (giữ khi dựng lại gốc).
    da_mo: HashSet<String>,
    // This PC was collapsed by the user.
    // Người dùng đã thu Máy này lại.
    dong_may_nay: bool,
    // Folder to reveal once the nodes on its way have loaded.
    // Thư mục cần lộ ra khi các nút trên đường tới nó đã tải xong.
    dich: Option<PathBuf>,
    // Key of the last folder synced from the active pane.
    // Khoá của thư mục cuối cùng đã đồng bộ từ ngăn hoạt động.
    cuoi: String,
    // Key of the highlighted node (the folder of the active pane).
    // Khoá của nút được tô (thư mục của ngăn hoạt động).
    chon: String,
    ui: Option<slint::Weak<CuaSo>>,
    hinh_thu_muc: Option<Image>,
    hen_keo: Option<(usize, Timer)>,
}

thread_local! {
    static CAY: RefCell<Cay> = RefCell::new(Cay::default());
}

fn voi<R>(viec: impl FnOnce(&mut Cay) -> R) -> R {
    CAY.with(|c| viec(&mut c.borrow_mut()))
}

/// Comparison key of a path (case-insensitive, no trailing backslash).
/// Khoá so sánh của một đường dẫn (không phân biệt hoa thường, bỏ gạch chéo cuối).
fn khoa(p: &Path) -> String {
    p.to_string_lossy().trim_end_matches('\\').to_lowercase()
}

/// `con` lies inside `cha` (both are keys).
/// `con` nằm trong `cha` (cả hai là khoá).
fn nam_trong(con: &str, cha: &str) -> bool {
    con.len() > cha.len() && con.starts_with(cha) && con.as_bytes()[cha.len()] == b'\\'
}

/// Binds the tree model to the window (called once the controller exists).
/// Gắn mô hình cây vào cửa sổ (gọi khi bộ điều khiển đã có).
pub fn khoi_tao(ui: &CuaSo) {
    let dong = crate::cai_dat::cum_cay_dong();
    let co = |ten: &str| dong.iter().any(|d| d == ten);
    voi(|c| {
        c.dong_ghim = co("ghim");
        c.dong_quen = co("quen");
        c.dong_may_nay = co("may");
        c.ui = Some(ui.as_weak());
        ui.global::<GD>().set_cay(ModelRc::from(c.mo_hinh.clone()));
    });
}

fn ui() -> Option<CuaSo> {
    voi(|c| c.ui.as_ref().and_then(|u| u.upgrade()))
}

fn hien_an() -> bool {
    ui().is_some_and(|u| u.global::<GD>().get_hien_an())
}

/// The header row of a cluster.
/// Hàng tiêu đề của một cụm.
fn nut_cum(cum: &str, mo: bool) -> Nut {
    let (ten, ky_hieu) = if cum == CUM_GHIM {
        (loi::ngon_ngu::tr("Pinned", "Đã ghim"), KY_HIEU_GHIM)
    } else {
        (loi::ngon_ngu::tr("Personal folders", "Thư mục cá nhân"), KY_HIEU_THU_MUC)
    };
    Nut { duong: PathBuf::from(cum), ten: ten.to_string(), cap: 0, mo, co_con: Some(true), dang_tai: false, ky_hieu, nhom: NHOM_CUM, da_dung: -1.0, mo_ta: String::new() }
}

/// Which cluster header the node is, if it is one.
/// Nút là tiêu đề của cụm nào, nếu nó là tiêu đề cụm.
fn cum_cua(n: &Nut) -> Option<&'static str> {
    if n.nhom != NHOM_CUM {
        return None;
    }
    Some(if n.duong.as_os_str() == CUM_GHIM { CUM_GHIM } else { CUM_QUEN })
}

/// The rows of a cluster or of This PC when it opens; the folders that were open under it open
/// again (their paths are returned, to be read in the background).
/// Các hàng của một cụm hoặc của Máy này khi nó mở ra; thư mục từng mở dưới nó thì mở lại (trả về
/// đường dẫn của chúng, để đọc ở nền).
fn nut_thanh_vien(thanh_vien: &[LoiTatGD], cap: i32, da_mo: &HashSet<String>) -> (Vec<Nut>, Vec<PathBuf>) {
    let mut can = Vec::new();
    let nut = thanh_vien
        .iter()
        .map(|l| {
            let mut n = Nut::tu_loi_tat(l, cap);
            if n.co_con != Some(false) && da_mo.contains(&khoa(&n.duong)) {
                n.mo = true;
                n.dang_tai = true;
                can.push(n.duong.clone());
            }
            n
        })
        .collect();
    (nut, can)
}

/// Saves which clusters are closed.
/// Lưu cụm nào đang đóng.
fn luu_dong() {
    let dong: Vec<&str> = voi(|c| [("ghim", c.dong_ghim), ("quen", c.dong_quen), ("may", c.dong_may_nay)].into_iter().filter(|(_, d)| *d).map(|(t, _)| t).collect());
    crate::cai_dat::luu_cum_cay_dong(&dong);
}

/// Rebuilds the roots from the navigation entries, re-opening the nodes that were open.
/// Dựng lại gốc từ các mục điều hướng, mở lại các nút đang mở.
pub fn dat_goc(ds: &[LoiTatGD]) {
    let can_doc = voi(|c| {
        c.o_dia = ds.iter().filter(|l| l.nhom == NHOM_O_DIA).cloned().collect();
        c.ghim = ds.iter().filter(|l| l.nhom == NHOM_GHIM).cloned().collect();
        c.quen = ds.iter().filter(|l| l.nhom == NHOM_QUEN).cloned().collect();
        c.nut.clear();
        let mut da_dat_cum = false;
        for l in ds {
            if l.nhom == NHOM_O_DIA {
                if !c.dong_may_nay {
                    c.nut.push(Nut::tu_loi_tat(l, 1));
                }
                continue;
            }
            if l.nhom == NHOM_GHIM || l.nhom == NHOM_QUEN {
                // Both clusters stand where the first of these folders stood: "Pinned" (when
                // something is pinned), then "Personal folders", each with its rows under it.
                // Cả hai cụm đứng ở chỗ thư mục đầu tiên trong số này: "Đã ghim" (khi có thư mục
                // ghim), rồi "Thư mục cá nhân", mỗi cụm kèm các hàng của nó ở dưới.
                if !da_dat_cum {
                    da_dat_cum = true;
                    for (cum, dong) in [(CUM_GHIM, c.dong_ghim), (CUM_QUEN, c.dong_quen)] {
                        let thanh_vien = if cum == CUM_GHIM { &c.ghim } else { &c.quen };
                        if thanh_vien.is_empty() {
                            continue;
                        }
                        c.nut.push(nut_cum(cum, !dong));
                        if !dong {
                            c.nut.extend(thanh_vien.iter().map(|l| Nut::tu_loi_tat(l, 1)));
                        }
                    }
                }
                continue;
            }
            let mut n = Nut::tu_loi_tat(l, 0);
            if n.nhom == NHOM_MAY_NAY {
                n.mo = !c.dong_may_nay;
            }
            c.nut.push(n);
        }
        let mut can = Vec::new();
        for n in c.nut.iter_mut() {
            if n.nhom != NHOM_MAY_NAY && n.nhom != NHOM_CUM && c.da_mo.contains(&khoa(&n.duong)) && n.co_con != Some(false) {
                n.mo = true;
                n.dang_tai = true;
                can.push(n.duong.clone());
            }
        }
        can
    });
    day_mo_hinh();
    let an = hien_an();
    for d in can_doc {
        doc_nen(d, an);
    }
    tien_toi();
}

/// Builds the UI rows from the nodes (structural change) and re-finds the highlighted row.
/// Dựng các hàng giao diện từ các nút (khi đổi cấu trúc) và tìm lại hàng được tô.
fn day_mo_hinh() {
    let Some(ui) = ui() else { return };
    let hinh = hinh_thu_muc();
    let (hang, chon) = voi(|c| {
        let hang: Vec<NutCayGD> = c.nut.iter().map(|n| hang_gd(n, &hinh)).collect();
        let chon = c.nut.iter().position(|n| khoa(&n.duong) == c.chon).map_or(-1, |i| i as i32);
        (hang, chon)
    });
    let sau = voi(|c| c.nut.iter().map(|n| n.cap).max().unwrap_or(0));
    voi(|c| c.mo_hinh.set_vec(hang));
    ui.global::<GD>().set_cay_chon(chon);
    ui.global::<GD>().set_cay_cap_sau(sau);
}

/// Folder icon from the icon cache; kept only once really loaded (it arrives from a background thread).
/// Biểu tượng thư mục từ bộ đệm biểu tượng; chỉ giữ khi đã tải thật (nó về từ luồng nền).
fn hinh_thu_muc() -> Image {
    if let Some(h) = voi(|c| c.hinh_thu_muc.clone()) {
        return h;
    }
    let h = crate::bieu_tuong_tep::theo_muc("a", true, false);
    if h.size().width > 0 {
        voi(|c| c.hinh_thu_muc = Some(h.clone()));
    }
    h
}

/// File icons arrived from the background thread: gives the folder rows their icon if they had
/// none, and the navigation entries (Home, This PC, drives…) their own Windows icon.
/// Biểu tượng tệp vừa về từ luồng nền: gắn biểu tượng cho các hàng thư mục nếu chúng chưa có, và
/// gắn biểu tượng riêng của Windows cho các mục điều hướng (Trang chủ, Máy này, ổ đĩa…).
pub fn khi_co_bieu_tuong() {
    if voi(|c| c.nut.is_empty()) {
        return;
    }
    let thieu_thu_muc = voi(|c| c.hinh_thu_muc.is_none());
    let h = if thieu_thu_muc { hinh_thu_muc() } else { Image::default() };
    voi(|c| {
        for i in 0..c.nut.len().min(c.mo_hinh.row_count()) {
            // Only rows that can still be missing an icon are read back from the model.
            // Chỉ đọc lại từ mô hình những hàng còn có thể thiếu hình.
            let dieu_huong = c.nut[i].ky_hieu >= 0;
            if (!dieu_huong && !thieu_thu_muc) || c.nut[i].nhom == NHOM_CUM {
                continue;
            }
            let Some(mut r) = c.mo_hinh.row_data(i).filter(|r| r.hinh.size().width == 0) else { continue };
            let moi = if dieu_huong { crate::bieu_tuong_tep::rieng_cua(&c.nut[i].duong).unwrap_or_default() } else { h.clone() };
            if moi.size().width > 0 {
                r.hinh = moi;
                c.mo_hinh.set_row_data(i, r);
            }
        }
    });
}

fn hang_gd(n: &Nut, hinh: &Image) -> NutCayGD {
    NutCayGD {
        ten: n.ten.as_str().into(),
        duong_dan: n.duong.to_string_lossy().as_ref().into(),
        cap: n.cap,
        mo: n.mo,
        co_con: n.co_con != Some(false),
        dang_tai: n.dang_tai,
        ky_hieu: n.ky_hieu,
        // A cluster header keeps its glyph: it is not a folder Windows has an icon for.
        // Tiêu đề cụm giữ ký hiệu của nó: nó không phải thư mục để Windows có biểu tượng.
        hinh: if n.nhom == NHOM_CUM {
            Image::default()
        } else if n.ky_hieu < 0 {
            hinh.clone()
        } else {
            crate::bieu_tuong_tep::rieng_cua(&n.duong).unwrap_or_default()
        },
        nhom: n.nhom,
        da_dung: n.da_dung,
        mo_ta: n.mo_ta.as_str().into(),
    }
}

/// Index of the last row of the subtree under row `i` (exclusive end).
/// Chỉ số cuối (không tính) của cây con dưới hàng `i`.
fn het_cay_con(nut: &[Nut], i: usize) -> usize {
    let cap = nut[i].cap;
    let mut j = i + 1;
    while j < nut.len() && nut[j].cap > cap {
        j += 1;
    }
    j
}

/// Opens / closes row `i` (the arrow, Right / Left keys, double-click).
/// Mở / đóng hàng `i` (mũi tên, phím phải / trái, bấm đúp).
pub fn doi_mo(i: i32) {
    let Ok(i) = usize::try_from(i) else { return };
    let doc = voi(|c| {
        let n = c.nut.get(i)?;
        let (nhom, cap, cum) = (n.nhom, n.cap, cum_cua(n));
        if n.mo {
            let het = het_cay_con(&c.nut, i);
            c.nut.drain(i + 1..het);
            let n = &mut c.nut[i];
            n.mo = false;
            n.dang_tai = false;
            match cum {
                Some(CUM_GHIM) => c.dong_ghim = true,
                Some(_) => c.dong_quen = true,
                None if nhom == NHOM_MAY_NAY => c.dong_may_nay = true,
                None => {
                    c.da_mo.remove(&khoa(&n.duong));
                }
            }
            return Some((Vec::new(), cum.is_some() || nhom == NHOM_MAY_NAY));
        }
        if n.co_con == Some(false) {
            return None;
        }
        if cum.is_some() || nhom == NHOM_MAY_NAY {
            let thanh_vien = match cum {
                Some(CUM_GHIM) => {
                    c.dong_ghim = false;
                    &c.ghim
                }
                Some(_) => {
                    c.dong_quen = false;
                    &c.quen
                }
                None => {
                    c.dong_may_nay = false;
                    &c.o_dia
                }
            };
            let (moi, can) = nut_thanh_vien(thanh_vien, cap + 1, &c.da_mo);
            c.nut[i].mo = true;
            c.nut.splice(i + 1..i + 1, moi);
            return Some((can, true));
        }
        let n = &mut c.nut[i];
        n.mo = true;
        n.dang_tai = true;
        c.da_mo.insert(khoa(&n.duong));
        Some((vec![n.duong.clone()], false))
    });
    let Some((doc, doi_cum)) = doc else { return };
    day_mo_hinh();
    if doi_cum {
        luu_dong();
    }
    let an = hien_an();
    for d in doc {
        doc_nen(d, an);
    }
}

/// Lists the subfolders of `duong` (natural order). Hidden folders only when "Hidden items" is on;
/// protected system folders (hidden + system, e.g. "Documents and Settings") never, like Explorer.
/// Liệt kê thư mục con của `duong` (thứ tự tự nhiên). Thư mục ẩn chỉ khi bật "Mục ẩn"; thư mục hệ
/// thống được bảo vệ (ẩn + hệ thống, ví dụ "Documents and Settings") thì không bao giờ, như Explorer.
fn doc_thu_muc_con(duong: &Path, hien_an: bool) -> Vec<(String, PathBuf)> {
    let Ok(rd) = std::fs::read_dir(duong) else { return Vec::new() };
    let mut ds: Vec<(String, PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let tt = e.metadata().ok()?.file_attributes();
            if tt & FILE_ATTRIBUTE_DIRECTORY == 0 || !hien_thay(tt, hien_an) {
                return None;
            }
            Some((e.file_name().to_string_lossy().into_owned(), e.path()))
        })
        .collect();
    ds.sort_by(|a, b| so_tu_nhien(&a.0, &b.0));
    ds
}

fn hien_thay(tt: u32, hien_an: bool) -> bool {
    let an = tt & FILE_ATTRIBUTE_HIDDEN != 0;
    !(an && (!hien_an || tt & FILE_ATTRIBUTE_SYSTEM != 0))
}

/// Whether the folder has at least one visible subfolder (network paths: assumed yes, not read).
/// Thư mục có ít nhất một thư mục con hiện được không (đường mạng: coi là có, không đọc).
fn co_thu_muc_con(duong: &Path, hien_an: bool) -> bool {
    if duong.to_string_lossy().starts_with(r"\\") {
        return true;
    }
    let Ok(rd) = std::fs::read_dir(duong) else { return false };
    rd.flatten().take(TOI_DA_MUC_DO).any(|e| e.metadata().is_ok_and(|m| {
        let tt = m.file_attributes();
        tt & FILE_ATTRIBUTE_DIRECTORY != 0 && hien_thay(tt, hien_an)
    }))
}

/// Reads the subfolders of `duong` on a background thread, then checks which have subfolders.
/// Đọc thư mục con của `duong` ở luồng nền, rồi dò xem thư mục nào còn thư mục con.
fn doc_nen(duong: PathBuf, hien_an: bool) {
    std::thread::spawn(move || {
        let ds = doc_thu_muc_con(&duong, hien_an);
        let duong_gui = duong.clone();
        let ds_gui = ds.clone();
        let _ = slint::invoke_from_event_loop(move || ap_con(&duong_gui, ds_gui));
        let mut lo = Vec::new();
        for (_, d) in ds.iter().take(TOI_DA_DO_CON) {
            lo.push((khoa(d), co_thu_muc_con(d, hien_an)));
            if lo.len() >= LO_CO_CON {
                let gui = std::mem::take(&mut lo);
                let _ = slint::invoke_from_event_loop(move || ap_co_con(gui));
            }
        }
        if !lo.is_empty() {
            let _ = slint::invoke_from_event_loop(move || ap_co_con(lo));
        }
    });
}

/// Puts the subfolders read in the background under their node (if it is still open).
/// Đặt các thư mục con đọc ở nền vào dưới nút của chúng (nếu nút vẫn đang mở).
fn ap_con(duong: &Path, ds: Vec<(String, PathBuf)>) {
    let k = khoa(duong);
    let can_doc = voi(|c| {
        let Some(i) = c.nut.iter().position(|n| n.mo && khoa(&n.duong) == k) else { return None };
        let het = het_cay_con(&c.nut, i);
        // Keep the open state of subfolders that were already there (refresh).
        // Giữ trạng thái mở của các thư mục con đã có (khi làm mới).
        let cap = c.nut[i].cap + 1;
        let cu: Vec<Nut> = c.nut.drain(i + 1..het).collect();
        let n = &mut c.nut[i];
        n.dang_tai = false;
        if ds.is_empty() {
            n.mo = false;
            n.co_con = Some(false);
            c.da_mo.remove(&k);
            return Some(Vec::new());
        }
        n.co_con = Some(true);
        let mut moi = Vec::with_capacity(ds.len());
        let mut can = Vec::new();
        for (ten, d) in ds {
            let kd = khoa(&d);
            // An old row of the same folder keeps its "has subfolders" answer and open subtree.
            // Hàng cũ cùng thư mục giữ câu trả lời "còn thư mục con" và cây con đang mở.
            let vt_cu = cu.iter().position(|o| o.cap == cap && khoa(&o.duong) == kd);
            match vt_cu {
                Some(j) => {
                    let het_cu = het_cay_con(&cu, j);
                    moi.extend(cu[j..het_cu].iter().cloned());
                }
                None => {
                    let mo = c.da_mo.contains(&kd);
                    if mo {
                        can.push(d.clone());
                    }
                    moi.push(Nut { duong: d, ten, cap, mo, co_con: None, dang_tai: mo, ky_hieu: -1, nhom: -1, da_dung: -1.0, mo_ta: String::new() });
                }
            }
        }
        c.nut.splice(i + 1..i + 1, moi);
        Some(can)
    });
    let Some(can_doc) = can_doc else { return };
    day_mo_hinh();
    let an = hien_an();
    for d in can_doc {
        doc_nen(d, an);
    }
    tien_toi();
}

/// Applies "has subfolders" answers: only the changed rows are touched (no model reset).
/// Áp câu trả lời "còn thư mục con": chỉ chạm các hàng đổi (không đặt lại mô hình).
fn ap_co_con(lo: Vec<(String, bool)>) {
    let tra: std::collections::HashMap<String, bool> = lo.into_iter().collect();
    voi(|c| {
        for (i, n) in c.nut.iter_mut().enumerate() {
            if n.co_con.is_some() || n.mo {
                continue;
            }
            if let Some(&co) = tra.get(&khoa(&n.duong)) {
                n.co_con = Some(co);
                if !co {
                    if let Some(mut h) = c.mo_hinh.row_data(i) {
                        h.co_con = false;
                        c.mo_hinh.set_row_data(i, h);
                    }
                }
            }
        }
    });
}

/// The active pane is now on `duong`: highlight it in the tree, opening the nodes on the way
/// (File Explorer's "Expand to open folder"). Does nothing until the folder changes.
/// Ngăn hoạt động vừa tới `duong`: tô nó trong cây, mở các nút trên đường tới nó
/// ("Mở rộng tới thư mục đang mở" của File Explorer). Không làm gì cho tới khi đổi thư mục.
pub fn theo_thu_muc(duong: &Path) {
    let Some(ui) = ui() else { return };
    // A library is not in the tree: highlight Libraries instead of walking to its file.
    // Thư viện không nằm trong cây: tô Thư viện thay vì đi tới tệp của nó.
    let thu_vien = loi::ViTriAo::ThuVien.duong();
    let duong = if loi::vi_tri_ao::la_thu_vien(duong) { thu_vien.as_path() } else { duong };
    let k = khoa(duong);
    let doi = voi(|c| {
        if c.cuoi == k {
            return false;
        }
        c.cuoi = k.clone();
        c.chon = k;
        c.dich = Some(duong.to_path_buf());
        true
    });
    if !doi {
        return;
    }
    if ui.global::<GD>().get_che_do_ngan() != 1 {
        // Quick access mode: only remember the folder (revealed when switching to Tree).
        // Chế độ Truy cập nhanh: chỉ nhớ thư mục (lộ ra khi chuyển sang Cây).
        let chon = voi(|c| c.nut.iter().position(|n| khoa(&n.duong) == c.chon).map_or(-1, |i| i as i32));
        ui.global::<GD>().set_cay_chon(chon);
        return;
    }
    tien_toi();
}

/// Switched to Tree mode: reveal the folder being viewed.
/// Vừa chuyển sang chế độ Cây: lộ thư mục đang xem ra.
pub fn khi_bat() {
    voi(|c| {
        if !c.chon.is_empty() {
            c.dich = Some(PathBuf::from(&c.chon));
        }
    });
    tien_toi();
}

/// One step towards the target folder: highlight it if visible, else open the deepest visible
/// ancestor (the rest continues when its subfolders arrive).
/// Một bước tới thư mục đích: tô nếu đã thấy, không thì mở tổ tiên sâu nhất đang thấy
/// (phần còn lại chạy tiếp khi thư mục con của nó về).
fn tien_toi() {
    let Some(ui) = ui() else { return };
    if ui.global::<GD>().get_che_do_ngan() != 1 {
        return;
    }
    // "Expand to open folder" off: only highlight the folder when it is already visible.
    // Tắt "Mở rộng tới thư mục đang mở": chỉ tô thư mục khi nó đã hiện sẵn.
    let mo_rong = ui.global::<GD>().get_cay_mo_rong();
    enum Buoc {
        Thay(usize),
        Mo(usize),
        Dung,
    }
    let buoc = voi(|c| {
        let Some(dich) = c.dich.as_ref() else { return Buoc::Dung };
        let kd = khoa(dich);
        let mut tot: Option<(usize, usize)> = None;
        for (i, n) in c.nut.iter().enumerate() {
            let k = khoa(&n.duong);
            if k == kd {
                return Buoc::Thay(i);
            }
            if nam_trong(&kd, &k) && tot.is_none_or(|(_, l)| k.len() > l) {
                tot = Some((i, k.len()));
            }
        }
        match tot {
            Some((i, _)) if mo_rong && !c.nut[i].mo && c.nut[i].co_con != Some(false) => Buoc::Mo(i),
            _ => Buoc::Dung,
        }
    });
    match buoc {
        Buoc::Thay(i) => {
            voi(|c| c.dich = None);
            ui.global::<GD>().set_cay_chon(i as i32);
            cuon_toi(i as i32);
        }
        Buoc::Mo(i) => doi_mo(i as i32),
        Buoc::Dung => {
            // Waiting for a folder still loading, or the target is not in the tree (hidden folder…).
            // Đang chờ một thư mục tải, hoặc đích không có trong cây (thư mục ẩn…).
            let dang_tai = voi(|c| c.nut.iter().any(|n| n.dang_tai));
            if !dang_tai {
                voi(|c| c.dich = None);
            }
        }
    }
}

/// Scrolls row `i` into view on the next event loop turn: rows just added have not yet grown the
/// list's content, and scrolling now would be cut short.
/// Cuộn hàng `i` vào tầm nhìn ở vòng sự kiện sau: hàng vừa thêm chưa làm phần nội dung của danh
/// sách cao lên, cuộn ngay thì bị chặn giữa chừng.
pub fn cuon_toi(i: i32) {
    Timer::single_shot(Duration::from_millis(30), move || {
        let Some(ui) = ui() else { return };
        let gd = ui.global::<GD>();
        gd.set_cay_cuon(i);
        gd.set_cay_lan_cuon(gd.get_cay_lan_cuon().wrapping_add(1));
    });
}

/// A folder's listing was reloaded (watcher, new folder, rename…): re-read its node if open.
/// Danh sách một thư mục vừa tải lại (theo dõi, thư mục mới, đổi tên…): đọc lại nút nếu đang mở.
pub fn lam_moi(duong: &Path) {
    let k = khoa(duong);
    let mo = voi(|c| c.nut.iter().any(|n| n.mo && !n.dang_tai && n.nhom != NHOM_MAY_NAY && khoa(&n.duong) == k));
    if mo {
        doc_nen(duong.to_path_buf(), hien_an());
    }
}

/// Folder of row `i` if it can be renamed (F2): an ordinary folder below a root (not a navigation
/// entry, drive or virtual page).
/// Thư mục của hàng `i` nếu đổi tên được (F2): thư mục thường dưới một gốc (không phải mục điều
/// hướng, ổ đĩa hay trang ảo).
pub fn duong_doi_ten(i: i32) -> Option<PathBuf> {
    let i = usize::try_from(i).ok()?;
    let duong = voi(|c| c.nut.get(i).filter(|n| n.cap > 0 && n.ky_hieu < 0).map(|n| n.duong.clone()))?;
    (loi::vi_tri_ao::cua(&duong).is_none() && duong.parent().is_some() && duong.file_name().is_some() && !loi::vi_tri_ao::la_may_chu(&duong)).then_some(duong)
}

/// Row of the parent node of row `i` (Left key on a closed node), -1 at a root.
/// Hàng của nút cha của hàng `i` (phím trái trên nút đóng), -1 ở gốc.
pub fn hang_cha(i: i32) -> i32 {
    let Ok(i) = usize::try_from(i) else { return -1 };
    voi(|c| {
        let Some(cap) = c.nut.get(i).map(|n| n.cap) else { return -1 };
        (0..i).rev().find(|&j| c.nut[j].cap < cap).map_or(-1, |j| j as i32)
    })
}

/// Type-to-jump: next row after `tu` whose name starts with `chu` (wraps around), -1 if none.
/// Gõ để nhảy: hàng kế sau `tu` có tên bắt đầu bằng `chu` (quay vòng), -1 nếu không có.
pub fn nhay_toi(chu: &str, tu: i32) -> i32 {
    let chu = loi::bo_dau::gap(chu);
    if chu.is_empty() {
        return -1;
    }
    voi(|c| {
        let n = c.nut.len();
        let dau = usize::try_from(tu + 1).unwrap_or(0);
        (0..n).map(|k| (dau + k) % n.max(1)).find(|&j| loi::bo_dau::gap(&c.nut[j].ten).starts_with(&chu)).map_or(-1, |j| j as i32)
    })
}

/// Drag hover over row `i`: open it after a short pause, like File Explorer.
/// Rê mục đang kéo trên hàng `i`: mở nó sau một lúc ngắn, như File Explorer.
pub fn keo_qua(i: i32) {
    let Ok(i) = usize::try_from(i) else { return };
    let dong = voi(|c| c.nut.get(i).is_none_or(|n| n.mo || n.co_con == Some(false)));
    if dong {
        voi(|c| c.hen_keo = None);
        return;
    }
    if voi(|c| c.hen_keo.as_ref().is_some_and(|(j, _)| *j == i)) {
        return;
    }
    let t = Timer::default();
    t.start(TimerMode::SingleShot, CHO_MO_KHI_KEO, move || {
        let van = voi(|c| c.hen_keo.as_ref().is_some_and(|(j, _)| *j == i));
        if van {
            voi(|c| c.hen_keo = None);
            if ui().is_some_and(|u| u.global::<GD>().get_keo_do() == 1) {
                doi_mo(i as i32);
            }
        }
    });
    voi(|c| c.hen_keo = Some((i, t)));
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    fn nut(duong: &str, cap: i32) -> Nut {
        Nut { duong: duong.into(), ten: String::new(), cap, mo: false, co_con: None, dang_tai: false, ky_hieu: -1, nhom: -1, da_dung: -1.0, mo_ta: String::new() }
    }

    #[test]
    fn khoa_va_nam_trong() {
        assert_eq!(khoa(Path::new(r"C:\Users\")), r"c:\users");
        assert!(nam_trong(r"c:\users\a", r"c:\users"));
        assert!(!nam_trong(r"c:\users2", r"c:\users"));
        assert!(!nam_trong(r"c:\users", r"c:\users"));
        // Drive root: "C:\" becomes "c:", and "c:\x" is inside it.
        // Gốc ổ: "C:\" thành "c:", và "c:\x" nằm trong nó.
        assert!(nam_trong(r"c:\x", &khoa(Path::new(r"C:\"))));
    }

    #[test]
    fn tieu_de_cum_khong_phai_thu_muc() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        let ghim = nut_cum(CUM_GHIM, true);
        let quen = nut_cum(CUM_QUEN, false);
        assert_eq!((ghim.ten.as_str(), ghim.cap, ghim.mo, ghim.nhom), ("Đã ghim", 0, true, NHOM_CUM));
        assert_eq!((quen.ten.as_str(), quen.mo), ("Thư mục cá nhân", false));
        assert_eq!(cum_cua(&ghim), Some(CUM_GHIM));
        assert_eq!(cum_cua(&quen), Some(CUM_QUEN));
        assert_eq!(cum_cua(&nut(r"C:\a", 1)), None);
        // No folder lies "inside" a header, so revealing a folder never opens a header by mistake.
        // Không thư mục nào nằm "trong" một tiêu đề, nên việc lộ thư mục không bao giờ mở nhầm tiêu đề.
        assert!(!nam_trong(&khoa(Path::new(r"C:\Users\a")), &khoa(&ghim.duong)));
        assert!(!nam_trong(&khoa(Path::new(r"cum:ghim\a")), &khoa(&quen.duong)));
    }

    #[test]
    fn cay_con_dung_o_cap_bang() {
        let ds = vec![nut("a", 0), nut("a\\b", 1), nut("a\\b\\c", 2), nut("a\\d", 1), nut("e", 0)];
        assert_eq!(het_cay_con(&ds, 0), 4);
        assert_eq!(het_cay_con(&ds, 1), 3);
        assert_eq!(het_cay_con(&ds, 4), 5);
    }

    #[test]
    fn an_he_thong_luon_an() {
        assert!(hien_thay(FILE_ATTRIBUTE_DIRECTORY, false));
        assert!(!hien_thay(FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_HIDDEN, false));
        assert!(hien_thay(FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_HIDDEN, true));
        assert!(!hien_thay(FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM, true));
    }

    #[test]
    fn doc_thu_muc_con_chi_lay_thu_muc() {
        let goc = std::env::temp_dir().join(format!("qlt_cay_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&goc);
        std::fs::create_dir_all(goc.join("thu muc 10")).unwrap();
        std::fs::create_dir_all(goc.join("thu muc 2").join("con")).unwrap();
        std::fs::write(goc.join("tep.txt"), b"x").unwrap();
        let ds = doc_thu_muc_con(&goc, false);
        let ten: Vec<&str> = ds.iter().map(|d| d.0.as_str()).collect();
        assert_eq!(ten, ["thu muc 2", "thu muc 10"]);
        assert!(co_thu_muc_con(&goc.join("thu muc 2"), false));
        assert!(!co_thu_muc_con(&goc.join("thu muc 10"), false));
        let _ = std::fs::remove_dir_all(&goc);
    }
}
