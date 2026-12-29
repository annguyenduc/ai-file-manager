//! Right-click requests: what was clicked (items, empty space, navigation shortcut, tab, address
//! bar), the app's own commands, and the shell COM helpers. The menu itself is src/menu_moi.rs.
//!
//! - **Items** (one or more items with the same parent folder): `IShellFolder::GetUIObjectOf` on the
//!   parent folder. Items with different parents (search results) only take the clicked item.
//! - **Background** (empty space in the list): `IShellFolder::CreateViewObject` of the open folder.
//!   Virtual pages and whole-machine search results have no Windows part.
//! - **Tab**, **address bar**: only app commands.
//!
//! Verbs the app already implements (with Undo) go through the app: delete, cut, copy, paste,
//! rename, newfolder (see [`dinh_tuyen`]). All other verbs call Windows' `InvokeCommand`.
//! Yêu cầu chuột phải: bấm vào đâu (mục, chỗ trống, lối tắt điều hướng, tab, ô địa chỉ), lệnh riêng
//! của ứng dụng, và các hàm COM của shell. Bảng chọn nằm ở src/menu_moi.rs.
//!
//! - **Mục** (một hay nhiều mục cùng thư mục cha): `IShellFolder::GetUIObjectOf` trên thư mục cha.
//!   Các mục khác cha (kết quả tìm) thì chỉ lấy mục được bấm.
//! - **Nền** (chỗ trống của danh sách): `IShellFolder::CreateViewObject` của thư mục đang mở. Trang
//!   ảo và kết quả tìm cả máy không có phần của Windows.
//! - **Tab**, **ô địa chỉ**: chỉ lệnh của ứng dụng.
//!
//! Động từ ứng dụng đã làm (có Hoàn tác) đi qua ứng dụng: delete, cut, copy, paste, rename,
//! newfolder (xem [`dinh_tuyen`]). Mọi động từ khác gọi `InvokeCommand` của Windows.

use crate::dieu_khien::BoDieuKhien;
use crate::quy_tac_gd::{self, rut_gon, ten, Viec};
use crate::{bang_tam, che_do, lenh_tep, tim_ca_may, CuaSo, GD};
use slint::ComponentHandle;
use std::path::{Path, PathBuf};
use std::time::Duration;

// ----- Pure part (testable) -----
// ----- Phần thuần (kiểm thử được) -----

/// Command ID range reserved for Windows (idCmdFirst..=idCmdLast of QueryContextMenu).
/// Khoảng mã lệnh dành cho Windows (idCmdFirst..=idCmdLast của QueryContextMenu).
pub const ID_SHELL_DAU: u32 = 1;
pub const ID_SHELL_CUOI: u32 = 0x7FFF;
/// Maximum number of folders opened in new tabs at once.
/// Mở trong tab mới tối đa bấy nhiêu thư mục một lần.
const TOI_DA_TAB: usize = 20;

/// App-specific commands in the menu.
/// Lệnh riêng của ứng dụng trong bảng chọn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LenhApp {
    MoTabMoi = 1,
    MoNganKia,
    MoViTri,
    SaoChepDuongDan,
    LamMoi,
    TabMoi,
    NhanDoiTab,
    DongTab,
    DongTabKhac,
    DongTabPhai,
    SaoChepDiaChi,
    SaoChepDiaChiChu,
    SuaDiaChi,
    XoaLichSuDiaChi,
    ThuTuMacDinh,
    DuaLen,
    DuaXuong,
    DonTabTrung,
}

impl LenhApp {
    const TAT_CA: [LenhApp; 18] = [
        LenhApp::MoTabMoi,
        LenhApp::MoNganKia,
        LenhApp::MoViTri,
        LenhApp::SaoChepDuongDan,
        LenhApp::LamMoi,
        LenhApp::TabMoi,
        LenhApp::NhanDoiTab,
        LenhApp::DongTab,
        LenhApp::DongTabKhac,
        LenhApp::DongTabPhai,
        LenhApp::SaoChepDiaChi,
        LenhApp::SaoChepDiaChiChu,
        LenhApp::SuaDiaChi,
        LenhApp::XoaLichSuDiaChi,
        LenhApp::ThuTuMacDinh,
        LenhApp::DuaLen,
        LenhApp::DuaXuong,
        LenhApp::DonTabTrung,
    ];

    /// From its number (`LenhApp as u32`), as carried in the Windows 11-style menu's commands.
    /// Từ số của nó (`LenhApp as u32`), như lệnh của bảng chọn kiểu Windows 11 mang theo.
    pub fn tu_so(so: u32) -> Option<Self> {
        Self::TAT_CA.into_iter().find(|l| *l as u32 == so)
    }

    /// Commands that order the Quick access group of the navigation pane.
    /// Các lệnh xếp thứ tự cụm Truy cập nhanh của ngăn điều hướng.
    pub fn la_thu_tu(self) -> bool {
        matches!(self, LenhApp::DuaLen | LenhApp::DuaXuong | LenhApp::ThuTuMacDinh)
    }

    /// Menu text (`&` marks the Alt access key).
    /// Chữ trong bảng chọn (`&` đánh dấu phím tắt Alt).
    pub fn nhan(self) -> &'static str {
        match self {
            LenhApp::MoTabMoi => loi::ngon_ngu::tr("Open in new &tab", "Mở trong tab &mới"),
            LenhApp::MoNganKia => loi::ngon_ngu::tr("Open in &other pane", "Mở ở &ngăn kia"),
            LenhApp::MoViTri => loi::ngon_ngu::tr("Open file &location", "Mở &vị trí tệp"),
            LenhApp::SaoChepDuongDan => loi::ngon_ngu::tr("Copy &path", "Sao chép đường &dẫn"),
            LenhApp::LamMoi => loi::ngon_ngu::tr("&Refresh", "&Làm mới"),
            LenhApp::TabMoi => loi::ngon_ngu::tr("New &tab", "Tab &mới"),
            LenhApp::NhanDoiTab => loi::ngon_ngu::tr("&Duplicate tab", "&Nhân đôi tab"),
            LenhApp::DongTab => loi::ngon_ngu::tr("&Close tab", "Đón&g tab"),
            LenhApp::DongTabKhac => loi::ngon_ngu::tr("Close &other tabs", "Đóng các tab &khác"),
            LenhApp::DongTabPhai => loi::ngon_ngu::tr("Close tabs to the &right", "Đóng các tab bên &phải"),
            LenhApp::DonTabTrung => loi::ngon_ngu::tr("Close dup&licate tabs", "Dọn tab t&rùng địa chỉ"),
            LenhApp::SaoChepDiaChi => loi::ngon_ngu::tr("&Copy address", "&Sao chép địa chỉ"),
            LenhApp::SaoChepDiaChiChu => loi::ngon_ngu::tr("Copy address as &text", "Sao chép địa chỉ dạng &chữ"),
            LenhApp::SuaDiaChi => loi::ngon_ngu::tr("&Edit address", "Sử&a địa chỉ"),
            LenhApp::XoaLichSuDiaChi => loi::ngon_ngu::tr("&Delete history", "&Xoá lịch sử"),
            LenhApp::ThuTuMacDinh => loi::ngon_ngu::tr("Reset Quick access &order", "Đưa Truy cập nhanh về thứ tự &mặc định"),
            LenhApp::DuaLen => loi::ngon_ngu::tr("Move &up", "Đưa &lên"),
            LenhApp::DuaXuong => loi::ngon_ngu::tr("Move do&wn", "Đưa &xuống"),
        }
    }

    /// Icon glyph (Segoe Fluent Icons, same set as ui/bieu_tuong.slint).
    /// Ký tự biểu tượng (Segoe Fluent Icons, cùng bộ với ui/bieu_tuong.slint).
    pub fn ky_hieu(self) -> &'static str {
        match self {
            LenhApp::MoTabMoi => "\u{E8A7}",        // OpenInNewWindow
            LenhApp::MoNganKia => "\u{E90D}",       // DockRight (khung_phai)
            LenhApp::MoViTri => "\u{E838}",         // FolderOpen (mo_vi_tri)
            LenhApp::SaoChepDuongDan => "\u{E71B}", // Link (lien_ket)
            LenhApp::LamMoi => "\u{E72C}",          // Refresh (tai_lai)
            LenhApp::TabMoi => "\u{E710}",          // Add (them)
            LenhApp::NhanDoiTab => "\u{E8C8}",      // Copy (chep)
            LenhApp::DongTab => "\u{E711}",         // Cancel (huy)
            LenhApp::DongTabKhac | LenhApp::DongTabPhai => "\u{E711}",
            LenhApp::DonTabTrung => "\u{EA99}",      // Broom (don_tab)
            LenhApp::SaoChepDiaChi => "\u{E8C8}",    // Copy (chep)
            LenhApp::SaoChepDiaChiChu => "\u{E71B}", // Link (lien_ket)
            LenhApp::SuaDiaChi => "\u{E70F}",        // Edit (doi_ten)
            LenhApp::XoaLichSuDiaChi => "\u{E74D}",  // Delete (xoa)
            LenhApp::ThuTuMacDinh => "\u{E7A7}",     // Undo (hoan_tac)
            LenhApp::DuaLen => "\u{E74A}",           // Up
            LenhApp::DuaXuong => "\u{E74B}",         // Down
        }
    }
}

/// Windows verbs that the app performs instead.
/// Động từ của Windows được ứng dụng làm thay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DinhTuyen {
    /// Delete to the Recycle Bin (with Undo).
    /// Xoá vào Thùng rác (có Hoàn tác).
    Xoa,
    Cat,
    Chep,
    Dan,
    DoiTen,
    TaoThuMuc,
    /// Open the folder right in the pane (instead of opening an Explorer window).
    /// Mở thư mục ngay trong ngăn (thay vì mở một cửa sổ Explorer).
    Mo,
    MoTabMoi,
    /// Let Windows do it (InvokeCommand).
    /// Để Windows làm (InvokeCommand).
    Shell,
}

/// Canonical verb (GCS_VERBW) → who handles it. Case-insensitive.
/// Động từ chuẩn (GCS_VERBW) → ai làm. Không phân biệt hoa thường.
pub fn dinh_tuyen(dong_tu: &str) -> DinhTuyen {
    match dong_tu.trim().to_ascii_lowercase().as_str() {
        "delete" => DinhTuyen::Xoa,
        "cut" => DinhTuyen::Cat,
        "copy" => DinhTuyen::Chep,
        "paste" => DinhTuyen::Dan,
        "rename" => DinhTuyen::DoiTen,
        "newfolder" => DinhTuyen::TaoThuMuc,
        "open" | "explore" => DinhTuyen::Mo,
        "opennewtab" => DinhTuyen::MoTabMoi,
        _ => DinhTuyen::Shell,
    }
}

/// Verbs that only open or view: they change nothing on disk, so no relisting is needed.
/// Động từ chỉ mở, xem: không đổi gì trên đĩa nên không cần liệt kê lại.
pub fn chi_doc(dong_tu: &str) -> bool {
    matches!(
        dong_tu.to_ascii_lowercase().as_str(),
        "open"
            | "opennew"
            | "opennewwindow"
            | "opennewtab"
            | "opennewprocess"
            | "explore"
            | "properties"
            | "openas"
            | "edit"
            | "print"
            | "printto"
            | "runas"
            | "runasuser"
            | "find"
            | "copyaspath"
            | "pintohome"
            | "unpinfromhome"
            | "pintostartscreen"
            | "windows.modernshare"
            | "opencontaining"
            | "cmd"
            | "powershell"
    )
}

/// Where the right-click happened.
/// Nơi bấm chuột phải.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiBam {
    /// A pane's list (regular folder or virtual page).
    /// Danh sách của một ngăn (thư mục thường hoặc trang ảo).
    DanhSach,
    /// Whole-machine search results (left pane).
    /// Kết quả tìm cả máy (ngăn trái).
    KetQuaTim,
    /// Shortcut in the left navigation pane.
    /// Lối tắt ở ngăn điều hướng bên trái.
    DieuHuong,
}

/// The clicked items (already filtered to the same parent).
/// Các mục được bấm (đã lọc cùng cha).
#[derive(Debug, Clone, PartialEq)]
pub struct MucMenu {
    pub noi: NoiBam,
    pub so_ngan: usize,
    /// (path, is folder).
    /// (đường dẫn, là thư mục).
    pub cac: Vec<(PathBuf, bool)>,
    /// Exactly the pane's whole selection (toolbar commands apply to exactly these items).
    /// Đúng là toàn bộ vùng chọn của ngăn (lệnh của thanh công cụ áp đúng các mục này).
    pub la_vung_chon: bool,
    /// Item not directly in the open folder (search results, virtual page): has "Open file location".
    /// Mục không nằm ngay trong thư mục đang mở (kết quả tìm, trang ảo): có "Mở vị trí tệp".
    pub o_noi_khac: bool,
    /// Row of the whole-machine search results (so "Open file location" acts like Enter).
    /// Hàng của kết quả tìm cả máy (để "Mở vị trí tệp" như Enter).
    pub hang_tim: Option<usize>,
    pub chia_doi: bool,
}

impl MucMenu {
    pub(crate) fn duong(&self) -> Vec<PathBuf> {
        self.cac.iter().map(|(d, _)| d.clone()).collect()
    }
    pub(crate) fn tat_ca_thu_muc(&self) -> bool {
        !self.cac.is_empty() && self.cac.iter().all(|(_, tm)| *tm)
    }
    /// Working folder for Windows commands (lpDirectory).
    /// Thư mục làm việc cho lệnh của Windows (lpDirectory).
    fn thu_muc_lam_viec(&self) -> Option<PathBuf> {
        self.cac.first().and_then(|(d, _)| d.parent()).map(Path::to_path_buf)
    }
    /// "«a.txt»" for one item, "3 items" for several.
    /// "«a.txt»" khi một mục, "3 mục" khi nhiều.
    fn goi(&self) -> String {
        match self.cac.as_slice() {
            [(d, _)] => crate::lenh_tep::ngoac(&ten(d)),
            ds => crate::xem_gd::n_muc(ds.len(), &ds.len().to_string()),
        }
    }
}

/// Menu to open.
/// Bảng chọn cần mở.
#[derive(Debug, Clone, PartialEq)]
pub enum KieuMenu {
    Muc(MucMenu),
    /// Empty space of a pane. `thu_muc` is `None` on virtual pages and whole-machine search results.
    /// Chỗ trống của ngăn. `thu_muc` là `None` ở trang ảo và kết quả tìm cả máy.
    Nen { so_ngan: usize, thu_muc: Option<PathBuf> },
    Tab { vi_tri: usize, so_tab: usize },
    /// Address bar (a segment, or empty space: the open folder).
    /// Ô địa chỉ (một mảnh, hay chỗ trống: thư mục đang mở).
    DiaChi { duong: PathBuf },
}

#[derive(Debug, Clone, PartialEq)]
pub struct YeuCau {
    pub kieu: KieuMenu,
    /// Screen coordinates (physical px); `None` means at the mouse cursor.
    /// Toạ độ màn hình (px thật); `None` là chỗ con trỏ chuột.
    pub diem: Option<(i32, i32)>,
    /// Shift held when clicking: add extended verbs (like Explorer).
    /// Giữ Shift khi bấm: thêm động từ mở rộng (như Explorer).
    pub shift: bool,
}

/// Path of a virtual page (`::{CLSID}`: Home, This PC) or of search results.
/// Đường dẫn của trang ảo (`::{CLSID}`: Trang chủ, Máy này) hay kết quả tìm.
pub fn la_ao(duong: &Path) -> bool {
    let s = duong.as_os_str().to_string_lossy();
    s.starts_with("::") || s.starts_with("tim:") || s.is_empty()
}

fn cha_thuong(d: &Path) -> String {
    d.parent().map(|p| p.to_string_lossy().trim_end_matches('\\').to_lowercase()).unwrap_or_default()
}

/// Items sharing one parent folder are all kept; with different parents only the clicked item is kept
/// (GetUIObjectOf only accepts children of the same folder).
/// Các mục có chung thư mục cha thì giữ cả; khác cha thì chỉ giữ mục được bấm
/// (GetUIObjectOf chỉ nhận các mục con của cùng một thư mục).
pub fn nhom_cung_cha(cac: &[(PathBuf, bool)], bam: Option<&Path>) -> Vec<(PathBuf, bool)> {
    let Some((dau, _)) = cac.first() else { return Vec::new() };
    let cha = cha_thuong(dau);
    if cac.iter().all(|(d, _)| cha_thuong(d) == cha) {
        return cac.to_vec();
    }
    let chon = bam.and_then(|b| cac.iter().find(|(d, _)| d.as_path() == b)).unwrap_or(&cac[0]);
    vec![chon.clone()]
}

/// App commands at the top of the menu, in order.
/// Lệnh của ứng dụng đứng đầu bảng chọn, theo thứ tự.
pub fn cac_lenh_app(kieu: &KieuMenu) -> Vec<LenhApp> {
    match kieu {
        KieuMenu::Muc(m) => {
            let mut ds = Vec::new();
            if m.tat_ca_thu_muc() && m.cac.len() <= TOI_DA_TAB {
                ds.push(LenhApp::MoTabMoi);
            }
            if m.chia_doi && m.cac.len() == 1 {
                ds.push(LenhApp::MoNganKia);
            }
            if m.o_noi_khac && m.cac.len() == 1 {
                ds.push(LenhApp::MoViTri);
            }
            if !m.cac.is_empty() {
                ds.push(LenhApp::SaoChepDuongDan);
            }
            // A pinned or known folder of the navigation pane: its place among them (the Tree
            // has no dragging to reorder).
            // Thư mục ghim hoặc thư mục quen của ngăn điều hướng: chỗ của nó trong cụm (Cây không
            // kéo để đổi thứ tự được).
            if m.noi == NoiBam::DieuHuong && vi_tri_nhanh(m).is_some() {
                ds.push(LenhApp::DuaLen);
                ds.push(LenhApp::DuaXuong);
            }
            if m.noi == NoiBam::DieuHuong && !crate::cai_dat::thu_tu_loi_tat().is_empty() {
                ds.push(LenhApp::ThuTuMacDinh);
            }
            ds
        }
        KieuMenu::Nen { .. } => vec![LenhApp::LamMoi],
        KieuMenu::Tab { .. } => vec![LenhApp::TabMoi, LenhApp::NhanDoiTab, LenhApp::DongTab, LenhApp::DongTabPhai, LenhApp::DongTabKhac, LenhApp::DonTabTrung],
        KieuMenu::DiaChi { .. } => vec![LenhApp::SaoChepDiaChi, LenhApp::SaoChepDiaChiChu, LenhApp::SuaDiaChi, LenhApp::XoaLichSuDiaChi],
    }
}

/// Place of the item in the Quick access group and the group's size (see
/// `BoDieuKhien::vi_tri_nhanh`); `None` without a window (tests) or for any other item.
/// Vị trí của mục trong cụm Truy cập nhanh và số mục của cụm (xem `BoDieuKhien::vi_tri_nhanh`);
/// `None` khi không có cửa sổ (kiểm thử) hoặc với mục khác.
fn vi_tri_nhanh(m: &MucMenu) -> Option<(usize, usize)> {
    match m.cac.as_slice() {
        [(d, _)] => crate::dieu_khien::bo_hien_tai()?.vi_tri_nhanh(d),
        _ => None,
    }
}

/// App command greyed out in this menu (nothing to close, a page with no address to copy…).
/// Lệnh của ứng dụng bị mờ trong bảng chọn này (không còn gì để đóng, trang không có địa chỉ để chép…).
pub fn lenh_bi_mo(l: LenhApp, kieu: &KieuMenu) -> bool {
    match (l, kieu) {
        (LenhApp::DongTabKhac, KieuMenu::Tab { so_tab, .. }) => *so_tab <= 1,
        (LenhApp::DonTabTrung, _) => crate::dieu_khien::bo_hien_tai().is_some_and(|bo| bo.trang_thai.borrow().tab_trung().is_empty()),
        (LenhApp::DongTabPhai, KieuMenu::Tab { vi_tri, so_tab }) => vi_tri + 1 >= *so_tab,
        (LenhApp::SaoChepDiaChi, KieuMenu::DiaChi { duong }) => la_ao(duong),
        (LenhApp::SaoChepDiaChiChu, KieuMenu::DiaChi { duong }) => chu_dia_chi(duong).is_none(),
        (LenhApp::DuaLen, KieuMenu::Muc(m)) => vi_tri_nhanh(m).is_none_or(|(i, _)| i == 0),
        (LenhApp::DuaXuong, KieuMenu::Muc(m)) => vi_tri_nhanh(m).is_none_or(|(i, n)| i + 1 >= n),
        _ => false,
    }
}

/// Text "Copy address as text" puts on the clipboard: the path, or a virtual page's name.
/// Chữ mà "Sao chép địa chỉ dạng chữ" đưa vào bảng tạm: đường dẫn, hay tên của trang ảo.
pub fn chu_dia_chi(duong: &Path) -> Option<String> {
    if let Some(v) = loi::vi_tri_ao::cua(duong) {
        return Some(v.ten().to_string());
    }
    if let Some(chu) = loi::vi_tri_ao::chu_thiet_bi(duong) {
        return Some(chu);
    }
    (!la_ao(duong)).then(|| duong.to_string_lossy().into_owned())
}

/// Routing that also considers where the click was: toolbar commands apply to the pane's selection,
/// so use them only when the menu's items are exactly that selection.
/// Định tuyến theo cả nơi bấm: lệnh của thanh công cụ áp lên vùng chọn của ngăn,
/// nên chỉ dùng chúng khi các mục trong bảng chọn đúng là vùng chọn đó.
pub fn dinh_tuyen_theo(dong_tu: &str, kieu: &KieuMenu) -> DinhTuyen {
    let dt = dinh_tuyen(dong_tu);
    match kieu {
        KieuMenu::Nen { thu_muc: Some(_), .. } => match dt {
            DinhTuyen::Dan | DinhTuyen::TaoThuMuc => dt,
            _ => DinhTuyen::Shell,
        },
        KieuMenu::Nen { .. } | KieuMenu::Tab { .. } | KieuMenu::DiaChi { .. } => DinhTuyen::Shell,
        KieuMenu::Muc(m) => match dt {
            // Open folders right in the app; let Windows open files.
            // Mở thư mục ngay trong ứng dụng; tệp thì để Windows mở.
            DinhTuyen::Mo | DinhTuyen::MoTabMoi if m.tat_ca_thu_muc() => dt,
            DinhTuyen::Mo | DinhTuyen::MoTabMoi => DinhTuyen::Shell,
            // Paste onto a folder: paste into that folder.
            // Dán lên một thư mục: dán vào trong thư mục đó.
            DinhTuyen::Dan if m.cac.len() == 1 && m.tat_ca_thu_muc() => dt,
            DinhTuyen::Dan => DinhTuyen::Shell,
            // Navigation pane: deleting a known folder or a drive must let Windows ask for confirmation.
            // Ngăn điều hướng: xoá một thư mục quen hay ổ đĩa phải để Windows hỏi lại.
            DinhTuyen::Xoa if m.noi == NoiBam::DieuHuong => DinhTuyen::Shell,
            DinhTuyen::TaoThuMuc => DinhTuyen::Shell,
            _ => dt,
        },
    }
}

/// Menu item label: strip the `&` access-key marker (keep `&&` as `&`).
/// Nhãn của mục bảng chọn: bỏ dấu `&` đánh phím tắt (giữ `&&` thành `&`).
pub fn bo_dau_tat(nhan: &str) -> String {
    let mut ra = String::with_capacity(nhan.len());
    let mut it = nhan.chars().peekable();
    while let Some(c) = it.next() {
        if c == '&' {
            if it.peek() == Some(&'&') {
                ra.push('&');
                it.next();
            }
            continue;
        }
        ra.push(c);
    }
    ra
}

// ----- Getting items from the app state -----
// ----- Lấy mục từ trạng thái của ứng dụng -----

/// Real path of an item in a pane: items located elsewhere (search results in a
/// folder, Home, This PC) carry their own path. `None`: display-only item.
/// Đường dẫn thật của một mục trong ngăn: mục ở nơi khác (kết quả tìm trong thư
/// mục, Trang chủ, Máy này) mang đường dẫn riêng. `None`: mục chỉ để hiện.
fn duong_muc(thu_muc: &Path, m: &loi::MucTep) -> Option<(PathBuf, bool)> {
    match &m.phu {
        Some(p) if !p.duong.as_os_str().is_empty() => Some((p.duong.clone(), m.la_thu_muc)),
        Some(_) => None,
        None if la_ao(thu_muc) && !crate::thiet_bi::la(thu_muc) => None,
        None => Some((thu_muc.join(&m.ten), m.la_thu_muc)),
    }
}

/// Selected items of pane `so` (the visible tab) for the item menu; `bam` is
/// the clicked row (or the focused row when opened via keyboard).
/// Các mục đang chọn của ngăn `so` (tab đang hiện) cho bảng chọn mục; `bam` là
/// hàng được bấm (hoặc hàng đang trỏ khi mở bằng phím).
fn muc_cua_ngan(bo: &BoDieuKhien, so: usize, bam: Option<usize>) -> Option<MucMenu> {
    let t = bo.trang_thai.borrow();
    let tab = t.tab_hien();
    let ngan = &tab.ngan[so.min(1)];
    let thu_muc = ngan.duong_dan().to_path_buf();
    let hang = ngan.cac_hang_chon();
    let tat_ca: Vec<(PathBuf, bool)> = hang.iter().filter_map(|h| ngan.muc_hien(*h)).filter_map(|m| duong_muc(&thu_muc, m)).collect();
    let bam = bam.or(ngan.chon()).and_then(|h| ngan.muc_hien(h)).and_then(|m| duong_muc(&thu_muc, m));
    let cac = nhom_cung_cha(&tat_ca, bam.as_ref().map(|(d, _)| d.as_path()));
    if cac.is_empty() {
        return None;
    }
    let o_noi_khac = cac.iter().any(|(d, _)| d.parent() != Some(thu_muc.as_path()));
    Some(MucMenu {
        noi: NoiBam::DanhSach,
        so_ngan: so,
        la_vung_chon: cac.len() == tat_ca.len() && cac.len() == hang.len(),
        o_noi_khac,
        cac,
        hang_tim: None,
        chia_doi: tab.chia_doi,
    })
}

fn nen_cua_ngan(bo: &BoDieuKhien, so: usize) -> KieuMenu {
    let t = bo.trang_thai.borrow();
    let ngan = &t.tab_hien().ngan[so.min(1)];
    let thu_muc = ngan.duong_dan().to_path_buf();
    // A library is a file gathering several folders: no New / Paste on its background.
    // Thư viện là một tệp gom nhiều thư mục: chỗ trống của nó không có Mới / Dán.
    let dung_duoc = !la_ao(&thu_muc) && !loi::vi_tri_ao::la_thu_vien(&thu_muc) && ngan.loi().is_none();
    KieuMenu::Nen { so_ngan: so, thu_muc: dung_duoc.then_some(thu_muc) }
}

fn muc_tim(bo: &BoDieuKhien, hang: usize) -> Option<MucMenu> {
    let (duong, la_thu_muc) = tim_ca_may::duong_ket_qua(Some(hang))?;
    Some(MucMenu {
        noi: NoiBam::KetQuaTim,
        so_ngan: 0,
        cac: vec![(duong, la_thu_muc)],
        la_vung_chon: false,
        o_noi_khac: true,
        hang_tim: Some(hang),
        chia_doi: bo.trang_thai.borrow().tab_hien().chia_doi,
    })
}

pub(crate) fn phim_dang_giu(vk: u16) -> bool {
    // SAFETY: only queries this thread's key state.
    // SAFETY: chỉ hỏi trạng thái phím của luồng này.
    unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyState(vk as i32) < 0 }
}

fn shift() -> bool {
    phim_dang_giu(windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_SHIFT)
}

// ----- Callbacks from the UI -----
// ----- Lời gọi lại từ giao diện -----

/// Right-click on a row (`hang` ≥ 0) or on empty space (`hang` < 0) of a pane.
/// If the row isn't selected, select it alone first (like Explorer); empty space clears the selection.
/// Chuột phải trên một hàng (`hang` ≥ 0) hay chỗ trống (`hang` < 0) của ngăn.
/// Hàng chưa chọn thì chọn riêng nó trước (như Explorer); chỗ trống thì bỏ chọn.
pub fn bam_phai(bo: &BoDieuKhien, so_ngan: i32, hang: i32) {
    let so = so_ngan.clamp(0, 1) as usize;
    let hang = usize::try_from(hang).ok();
    let shift = shift();
    if so == 0 && tim_ca_may::dang_hien() {
        bo.sua(|t| t.kich_hoat_ngan(0));
        if let Some(h) = hang {
            tim_ca_may::chon(Some(h));
        }
        bo.dong_bo();
        let kieu = match hang.and_then(|h| muc_tim(bo, h)) {
            Some(m) => KieuMenu::Muc(m),
            None => KieuMenu::Nen { so_ngan: 0, thu_muc: None },
        };
        return gui(bo, YeuCau { kieu, diem: None, shift });
    }
    let kieu = match hang {
        Some(h) => {
            let da_chon = bo.trang_thai.borrow().tab_hien().ngan[so].dang_chon(h);
            if da_chon {
                bo.sua(|t| t.kich_hoat_ngan(so));
                bo.dong_bo();
            } else {
                bo.doi_vung_chon(so, |n| n.dat_chon(Some(h)));
            }
            match muc_cua_ngan(bo, so, Some(h)) {
                Some(m) => KieuMenu::Muc(m),
                None => return,
            }
        }
        None => {
            bo.doi_vung_chon(so, |n| n.dat_chon(None));
            nen_cua_ngan(bo, so)
        }
    };
    gui(bo, YeuCau { kieu, diem: None, shift });
}

/// Shift+F10 / Menu key: menu for the selection (selection unchanged), opened at the
/// coordinates (logical px in the window) of the focused row, precomputed by the list.
/// Shift+F10 / phím Menu: bảng chọn cho vùng chọn (không đổi vùng chọn), mở tại
/// toạ độ (px lô-gíc trong cửa sổ) của hàng đang trỏ mà danh sách tính sẵn.
pub fn bam_phai_phim(bo: &BoDieuKhien, so_ngan: i32, hang: i32, x: f32, y: f32) {
    let so = so_ngan.clamp(0, 1) as usize;
    let hang = usize::try_from(hang).ok();
    let diem = bo.ui().and_then(|ui| diem_man_hinh(&ui, x, y));
    let kieu = if so == 0 && tim_ca_may::dang_hien() {
        match hang.and_then(|h| muc_tim(bo, h)) {
            Some(m) => KieuMenu::Muc(m),
            None => KieuMenu::Nen { so_ngan: 0, thu_muc: None },
        }
    } else {
        let co_chon = bo.trang_thai.borrow().tab_hien().ngan[so].so_chon() > 0;
        match co_chon.then(|| muc_cua_ngan(bo, so, hang)).flatten() {
            Some(m) => KieuMenu::Muc(m),
            None => nen_cua_ngan(bo, so),
        }
    };
    gui(bo, YeuCau { kieu, diem, shift: shift() });
}

/// Right-click on a navigation pane shortcut (known folder, drive, virtual page).
/// Chuột phải trên một lối tắt của ngăn điều hướng (thư mục quen, ổ đĩa, trang ảo).
pub fn bam_phai_loi_tat(bo: &BoDieuKhien, duong: &str) {
    if duong.is_empty() {
        return;
    }
    let duong = PathBuf::from(duong);
    let m = MucMenu {
        noi: NoiBam::DieuHuong,
        so_ngan: bo.trang_thai.borrow().tab_hien().hoat_dong,
        cac: vec![(duong, true)],
        la_vung_chon: false,
        o_noi_khac: false,
        hang_tim: None,
        chia_doi: bo.trang_thai.borrow().tab_hien().chia_doi,
    };
    gui(bo, YeuCau { kieu: KieuMenu::Muc(m), diem: None, shift: shift() });
}

/// Right-click on a tab.
/// Chuột phải trên một tab.
pub fn bam_phai_tab(bo: &BoDieuKhien, vi_tri: i32) {
    let so_tab = bo.trang_thai.borrow().so_tab();
    let Ok(vi_tri) = usize::try_from(vi_tri) else { return };
    if vi_tri >= so_tab {
        return;
    }
    gui(bo, YeuCau { kieu: KieuMenu::Tab { vi_tri, so_tab }, diem: None, shift: false });
}

/// Right-click in the address bar: on a segment (`duong`) or empty space (`duong` empty: the open folder).
/// Chuột phải ở ô địa chỉ: trên một mảnh (`duong`) hay chỗ trống (`duong` rỗng: thư mục đang mở).
pub fn bam_phai_dia_chi(bo: &BoDieuKhien, duong: &str) {
    let duong = if duong.is_empty() { bo.trang_thai.borrow().ngan_hd().duong_dan().to_path_buf() } else { PathBuf::from(duong) };
    gui(bo, YeuCau { kieu: KieuMenu::DiaChi { duong }, diem: None, shift: false });
}

/// Alt+Enter: the Windows Properties dialog for the selection (if nothing is selected, for
/// the open folder), invoking the shell menu's "properties" verb just like choosing
/// "Properties" in the context menu.
/// Alt+Enter: hộp Thuộc tính của Windows cho vùng chọn (không chọn gì thì cho
/// thư mục đang mở), gọi động từ "properties" của bảng chọn shell như khi chọn
/// "Thuộc tính" trong bảng chọn chuột phải.
pub fn thuoc_tinh(bo: &BoDieuKhien) {
    let hoat_dong = bo.trang_thai.borrow().tab_hien().hoat_dong;
    let cac: Vec<PathBuf> = if tim_ca_may::dang_hien() && hoat_dong == 0 {
        tim_ca_may::duong_ket_qua(None).map(|(d, _)| vec![d]).unwrap_or_default()
    } else {
        match muc_cua_ngan(bo, hoat_dong, None) {
            Some(m) => m.duong(),
            None => {
                let t = bo.trang_thai.borrow();
                let ngan = t.ngan_hd();
                let tm = ngan.duong_dan().to_path_buf();
                if la_ao(&tm) || ngan.loi().is_some() { Vec::new() } else { vec![tm] }
            }
        }
    };
    if cac.is_empty() {
        return;
    }
    if bang_tam::la_noi_bo() {
        println!("[thuoc_tinh] so_muc={} (che do tu thu: khong mo)", cac.len());
        return bo.bao(loi::ngon_ngu::tr("Test mode: the Properties dialog was not opened.", "Chế độ tự thử: không mở hộp Thuộc tính."));
    }
    let hwnd = hwnd_cua(bo);
    let _com = shell::Com::moi();
    let Some(menu) = Menu::moi() else { return };
    let kq = shell::menu_muc(hwnd, &cac).and_then(|cm| {
        shell::hoi(&cm, menu.0, 0, false, false)?;
        shell::goi_dong_tu(&cm, hwnd, "properties", cac[0].parent())
    });
    if let Err(e) = kq {
        bo.bao(&e);
    }
}

/// Logical coordinates in the window → screen coordinates.
/// Toạ độ lô-gíc trong cửa sổ → toạ độ màn hình.
fn diem_man_hinh(ui: &CuaSo, x: f32, y: f32) -> Option<(i32, i32)> {
    let hwnd = che_do::hwnd(ui)?;
    let ty_le = ui.window().scale_factor();
    let mut p = windows_sys::Win32::Foundation::POINT { x: (x * ty_le).round() as i32, y: (y * ty_le).round() as i32 };
    // SAFETY: hwnd is the app's window on this thread.
    // SAFETY: hwnd là cửa sổ của ứng dụng trên luồng này.
    unsafe { windows_sys::Win32::Graphics::Gdi::ClientToScreen(hwnd as _, &mut p) };
    Some((p.x, p.y))
}

/// Wires up the UI callbacks.
/// Nối các lời gọi lại của giao diện.
pub fn noi(ui: &CuaSo, bo: &std::rc::Rc<BoDieuKhien>) {
    let gd = ui.global::<GD>();
    let b = bo.clone();
    gd.on_menu_phai(move |so, hang| bam_phai(&b, so, hang));
    let b = bo.clone();
    gd.on_menu_phai_phim(move |so, hang, x, y| bam_phai_phim(&b, so, hang, x, y));
    let b = bo.clone();
    gd.on_menu_loi_tat(move |duong| bam_phai_loi_tat(&b, duong.as_str()));
    let b = bo.clone();
    gd.on_menu_tab(move |vi_tri| bam_phai_tab(&b, vi_tri));
    crate::menu_moi::noi(ui, bo);
}

/// Runs a Windows verb (`None`: the default command, as a double-click would) on items of one
/// folder, or on a folder's background when `cac` is empty — without the menu.
/// Chạy một động từ của Windows (`None`: lệnh mặc định, như bấm đúp) trên các mục cùng thư
/// mục, hoặc trên nền một thư mục khi `cac` rỗng — không qua bảng chọn.
pub(crate) fn chay_dong_tu(bo: &BoDieuKhien, cac: &[PathBuf], nen: Option<&Path>, dong_tu: Option<&str>) -> Result<(), String> {
    let hwnd = hwnd_cua(bo);
    let _com = shell::Com::moi();
    let menu = Menu::moi().ok_or_else(|| loi::ngon_ngu::tr("Couldn't create the menu.", "Không tạo được bảng chọn.").to_string())?;
    let (cm, thu_muc) = match nen {
        Some(d) if cac.is_empty() => (shell::menu_nen(hwnd, d)?, Some(d.to_path_buf())),
        _ => (shell::menu_muc(hwnd, cac)?, cac.first().and_then(|d| d.parent()).map(Path::to_path_buf)),
    };
    shell::hoi(&cm, menu.0, 0, false, false)?;
    match dong_tu {
        Some(v) => shell::goi_dong_tu(&cm, hwnd, v, thu_muc.as_deref()),
        None => {
            // SAFETY: the menu is alive; GMDI flags 0 = the default item, by command ID.
            // SAFETY: bảng chọn còn sống; cờ GMDI 0 = mục mặc định, theo mã lệnh.
            let id = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetMenuDefaultItem(menu.0, 0, 0) };
            if id == u32::MAX || id < ID_SHELL_DAU || id > ID_SHELL_CUOI {
                return shell::goi_dong_tu(&cm, hwnd, "open", thu_muc.as_deref());
            }
            let mut p = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
            // SAFETY: writes the cursor position into a local POINT.
            // SAFETY: ghi vị trí con trỏ vào một POINT cục bộ.
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) };
            shell::goi(&cm, hwnd, id - ID_SHELL_DAU, thu_muc.as_deref(), (p.x, p.y), false, false)
        }
    }
}

/// Opens the app's menu (src/menu_moi.rs), which also holds the commands of Windows and other apps.
/// Mở bảng chọn của ứng dụng (src/menu_moi.rs), gồm cả lệnh của Windows và ứng dụng khác.
fn gui(bo: &BoDieuKhien, yc: YeuCau) {
    crate::menu_moi::mo(bo, &yc);
}

/// Win32 menu, destroys itself (with its submenus) when it goes out of scope.
/// Bảng chọn Win32, tự huỷ (kèm bảng con) khi ra khỏi tầm.
pub(crate) struct Menu(pub(crate) windows_sys::Win32::UI::WindowsAndMessaging::HMENU);

impl Menu {
    pub(crate) fn moi() -> Option<Menu> {
        // SAFETY: no parameters.
        // SAFETY: không tham số.
        let h = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::CreatePopupMenu() };
        (!h.is_null()).then_some(Menu(h))
    }
}

impl Drop for Menu {
    fn drop(&mut self) {
        // SAFETY: the menu was created by us; DestroyMenu also destroys its submenus.
        // SAFETY: bảng chọn do ta tạo; DestroyMenu huỷ cả các bảng con.
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::DestroyMenu(self.0) };
    }
}

/// Relist right after a Windows command. Files Windows creates or changes later (compress,
/// extract, New ▸...) are refreshed automatically by the folder watcher (`theo_doi.rs`).
/// Liệt kê lại ngay sau lệnh của Windows. Tệp Windows tạo, đổi muộn hơn (nén,
/// giải nén, Mới ▸...) do bộ theo dõi thư mục (`theo_doi.rs`) tự làm mới.
pub(crate) fn hen_lam_moi() {
    slint::Timer::single_shot(Duration::ZERO, || {
        if let Some(bo) = crate::dieu_khien::bo_hien_tai() {
            bo.tai_lai_cac_ngan();
        }
    });
}

fn hwnd_cua(bo: &BoDieuKhien) -> isize {
    bo.ui().and_then(|ui| che_do::hwnd(&ui)).unwrap_or(0)
}

/// Opens the folders in new tabs (the last tab is selected).
/// Mở các thư mục trong tab mới (tab cuối cùng được chọn).
fn mo_tab_moi(bo: &BoDieuKhien, cac: &[PathBuf]) {
    for d in cac.iter().take(TOI_DA_TAB) {
        let yeu_cau = bo.sua(|t| t.them_tab(d.clone()));
        bo.chay(yeu_cau);
    }
    bo.dat_lai_hang();
    bo.dong_bo();
}

/// Ctrl+Enter: the selected folders of the active pane open in background tabs, what a
/// middle-click does for one folder (for keyboards and touchpads, which have no middle button).
/// Ctrl+Enter: các thư mục đang chọn ở ngăn hoạt động mở trong tab nền, như chuột giữa làm với
/// một thư mục (cho bàn phím và bàn di chuột, vốn không có nút giữa).
pub fn mo_chon_tab_nen(bo: &BoDieuKhien) {
    let hoat_dong = bo.trang_thai.borrow().tab_hien().hoat_dong;
    if tim_ca_may::dang_hien() && hoat_dong == 0 {
        return;
    }
    let Some(m) = muc_cua_ngan(bo, hoat_dong, None) else { return };
    if !m.tat_ca_thu_muc() {
        return;
    }
    for d in m.duong().into_iter().take(TOI_DA_TAB) {
        crate::dieu_huong::mo_tab_nen(bo, d);
    }
}

/// Folder: open in pane `so`; file: open its containing folder with the file preselected.
/// Thư mục: mở ở ngăn `so`; tệp: mở thư mục chứa và chọn sẵn tệp.
fn mo_o_ngan(bo: &BoDieuKhien, so: usize, duong: &Path, la_thu_muc: bool) {
    let yeu_cau = bo.sua(|t| {
        t.kich_hoat_ngan(so);
        let ngan = t.ngan_hd_mut();
        match (la_thu_muc, duong.parent(), duong.file_name()) {
            (false, Some(cha), Some(ten)) => ngan.di_toi_chon(cha.to_path_buf(), ten.to_string_lossy().into_owned()),
            _ => ngan.di_toi(duong.to_path_buf()),
        }
    });
    bo.chay(yeu_cau);
    bo.dat_lai_hang();
    bo.dong_bo();
}

pub(crate) fn lam_app(bo: &BoDieuKhien, lenh: LenhApp, kieu: &KieuMenu) {
    match (lenh, kieu) {
        (LenhApp::MoTabMoi, KieuMenu::Muc(m)) => mo_tab_moi(bo, &m.duong()),
        (LenhApp::MoNganKia, KieuMenu::Muc(m)) => {
            let Some((d, tm)) = m.cac.first() else { return };
            let (chia_doi, hoat_dong) = {
                let t = bo.trang_thai.borrow();
                (t.tab_hien().chia_doi, t.tab_hien().hoat_dong)
            };
            if !chia_doi {
                return bo.bao(loi::ngon_ngu::tr("Turn on split view first.", "Hãy bật chia đôi trước."));
            }
            let kia = if m.noi == NoiBam::DieuHuong { 1 - hoat_dong } else { 1 - m.so_ngan };
            mo_o_ngan(bo, kia, d, *tm);
        }
        (LenhApp::MoViTri, KieuMenu::Muc(m)) => match (m.noi, m.hang_tim, m.cac.first()) {
            (NoiBam::KetQuaTim, Some(h), _) => tim_ca_may::mo(bo, Some(h)),
            (_, _, Some((d, _))) => mo_o_ngan(bo, m.so_ngan, d, false),
            _ => {}
        },
        (LenhApp::SaoChepDuongDan, KieuMenu::Muc(m)) => {
            let chu: Vec<String> = m.cac.iter().map(|(d, _)| chu_dia_chi(d).unwrap_or_else(|| d.to_string_lossy().into_owned())).collect();
            match bang_tam::ghi_chu(&chu.join("\r\n"), hwnd_cua(bo)) {
                Ok(()) => bo.bao(&loi::trf!("Copied the path of {}.", "Đã chép đường dẫn của {}.", m.goi())),
                Err(e) => bo.bao(&e),
            }
        }
        (LenhApp::LamMoi, KieuMenu::Nen { so_ngan, .. }) => {
            bo.sua(|t| t.kich_hoat_ngan(*so_ngan));
            bo.lam_moi();
        }
        (LenhApp::TabMoi, _) => {
            if let Some(ui) = bo.ui() {
                ui.global::<GD>().invoke_them_tab();
            }
        }
        // Duplicating keeps the back / forward history and split view (loi::TrangThai::nhan_doi_tab).
        // Nhân đôi giữ cả lịch sử lùi / tới, chia đôi (loi::TrangThai::nhan_doi_tab).
        (LenhApp::NhanDoiTab, KieuMenu::Tab { vi_tri, .. }) => {
            for yc in bo.sua(|t| t.nhan_doi_tab(*vi_tri)) {
                bo.chay(yc);
            }
            bo.dat_lai_hang();
            bo.dong_bo();
        }
        (LenhApp::DongTabPhai, KieuMenu::Tab { vi_tri, .. }) => {
            if bo.sua(|t| t.dong_tab_ben_phai(*vi_tri)) > 0 {
                bo.dat_lai_hang();
                bo.dong_bo();
            }
        }
        (LenhApp::DongTab, KieuMenu::Tab { vi_tri, .. }) => {
            if let Some(ui) = bo.ui() {
                ui.global::<GD>().invoke_dong_tab(*vi_tri as i32);
            }
        }
        // Copy address: the folder itself, for pasting into another app (like File Explorer).
        // Sao chép địa chỉ: chính thư mục, để dán vào ứng dụng khác (như File Explorer).
        (LenhApp::SaoChepDiaChi, KieuMenu::DiaChi { duong }) => {
            if la_ao(duong) {
                return;
            }
            match bang_tam::ghi_tep(std::slice::from_ref(duong), false, hwnd_cua(bo)) {
                Ok(()) => bo.bao(&loi::trf!("Copied {}.", "Đã chép {}.", ten(duong))),
                Err(e) => bo.bao(&e),
            }
        }
        (LenhApp::SaoChepDiaChiChu, KieuMenu::DiaChi { duong }) => {
            let Some(chu) = chu_dia_chi(duong) else { return };
            match bang_tam::ghi_chu(&chu, hwnd_cua(bo)) {
                Ok(()) => bo.bao(&loi::trf!("Copied the address {}.", "Đã chép địa chỉ {}.", chu)),
                Err(e) => bo.bao(&e),
            }
        }
        (LenhApp::SuaDiaChi, KieuMenu::DiaChi { .. }) => {
            if let Some(ui) = bo.ui() {
                let dh = ui.global::<crate::DH>();
                dh.set_dem_dia_chi(dh.get_dem_dia_chi().wrapping_add(1));
            }
        }
        (LenhApp::ThuTuMacDinh, _) => {
            crate::cai_dat::luu_thu_tu_loi_tat(&[]);
            bo.dung_lai_loi_tat();
        }
        (LenhApp::DuaLen | LenhApp::DuaXuong, KieuMenu::Muc(m)) => {
            if let Some((d, _)) = m.cac.first() {
                bo.doi_cho_nhanh(d, if lenh == LenhApp::DuaLen { -1 } else { 1 });
            }
        }
        (LenhApp::XoaLichSuDiaChi, KieuMenu::DiaChi { .. }) => {
            crate::dia_chi::xoa_da_go();
            bo.bao(loi::ngon_ngu::tr("Cleared the typed address history.", "Đã xoá lịch sử địa chỉ đã gõ."));
        }
        (LenhApp::DonTabTrung, _) => bo.don_tab_trung(),
        (LenhApp::DongTabKhac, KieuMenu::Tab { vi_tri, .. }) => {
            let Some(ui) = bo.ui() else { return };
            let so_tab = bo.trang_thai.borrow().so_tab();
            for j in (0..so_tab).rev().filter(|j| j != vi_tri) {
                ui.global::<GD>().invoke_dong_tab(j as i32);
            }
        }
        _ => {}
    }
}

/// Performs, instead of Windows, a verb the app already implements (with Undo).
/// Làm thay Windows một động từ ứng dụng đã có (có Hoàn tác).
pub(crate) fn lam_dinh_tuyen(bo: &BoDieuKhien, dt: DinhTuyen, kieu: &KieuMenu) {
    let m = match kieu {
        KieuMenu::Nen { .. } => {
            match dt {
                DinhTuyen::Dan => lenh_tep::lenh(bo, "dan"),
                DinhTuyen::TaoThuMuc => lenh_tep::tao_moi(bo, 0),
                _ => {}
            }
            return;
        }
        KieuMenu::Tab { .. } | KieuMenu::DiaChi { .. } => return,
        KieuMenu::Muc(m) => m,
    };
    // Toolbar commands apply to the pane's selection: use them when these are exactly those items.
    // Lệnh của thanh công cụ áp lên vùng chọn của ngăn: dùng khi đúng là các mục này.
    let theo_vung_chon = m.noi == NoiBam::DanhSach && m.la_vung_chon;
    match dt {
        DinhTuyen::Xoa if theo_vung_chon => lenh_tep::lenh(bo, "xoa"),
        DinhTuyen::Cat if theo_vung_chon => lenh_tep::lenh(bo, "cat"),
        DinhTuyen::Chep if theo_vung_chon => lenh_tep::lenh(bo, "chep"),
        DinhTuyen::DoiTen if m.noi == NoiBam::DanhSach && !m.o_noi_khac => lenh_tep::lenh(bo, "doi_ten"),
        DinhTuyen::Xoa => xoa_vao_thung_rac(bo, m),
        DinhTuyen::Cat | DinhTuyen::Chep => {
            let cat = dt == DinhTuyen::Cat;
            match bang_tam::ghi_tep(&m.duong(), cat, hwnd_cua(bo)) {
                Ok(()) if cat => bo.bao(&loi::trf!("Cut {}. Open the destination folder and paste (Ctrl+V).", "Đã cắt {}. Mở thư mục đích rồi dán (Ctrl+V).", m.goi())),
                Ok(()) => bo.bao(&loi::trf!("Copied {} to the clipboard.", "Đã chép {} vào bảng tạm.", m.goi())),
                Err(e) => bo.bao(&e),
            }
        }
        DinhTuyen::DoiTen => bo.bao(loi::ngon_ngu::tr("Rename: open the folder that contains this item (Open file location), then press F2.", "Đổi tên: mở thư mục chứa mục này (Mở vị trí tệp) rồi bấm F2.")),
        DinhTuyen::Dan => {
            if let Some((d, _)) = m.cac.first() {
                dan_vao(bo, d);
            }
        }
        DinhTuyen::Mo => match (m.noi, m.hang_tim, m.cac.as_slice()) {
            (NoiBam::KetQuaTim, Some(h), _) => tim_ca_may::mo(bo, Some(h)),
            (NoiBam::DieuHuong, _, [(d, _)]) => {
                if let Some(ui) = bo.ui() {
                    ui.global::<GD>().invoke_mo_loi_tat(d.to_string_lossy().as_ref().into());
                }
            }
            (_, _, [(d, _)]) => mo_o_ngan(bo, m.so_ngan, d, true),
            (_, _, ds) => mo_tab_moi(bo, &ds.iter().map(|(d, _)| d.clone()).collect::<Vec<_>>()),
        },
        DinhTuyen::MoTabMoi => mo_tab_moi(bo, &m.duong()),
        DinhTuyen::TaoThuMuc | DinhTuyen::Shell => {}
    }
}

/// Reports if the plan has conflicts or is empty; otherwise runs it through quy_tac (log, Undo).
/// Kế hoạch có xung đột hay rỗng thì báo; không thì chạy qua quy_tac (nhật ký, Hoàn tác).
fn chay(bo: &BoDieuKhien, viec: Viec) {
    if let Some(x) = viec.ke_hoach.buoc.iter().find_map(|b| b.xung_dot.as_ref()) {
        return bo.bao(&loi::trf!("Couldn't do it: {}.", "Không làm được: {}.", rut_gon(&x.to_string(), &viec.thu_muc)));
    }
    if viec.ke_hoach.trong() {
        return bo.bao(loi::ngon_ngu::tr("Nothing to do.", "Không có gì để làm."));
    }
    quy_tac_gd::chay_viec(bo, viec);
}

/// Deletes the menu's items to the Recycle Bin (search results, items with different parents), with Undo.
/// Xoá vào Thùng rác các mục của bảng chọn (kết quả tìm, mục khác cha), có Hoàn tác.
fn xoa_vao_thung_rac(bo: &BoDieuKhien, m: &MucMenu) {
    let thu_muc = m.thu_muc_lam_viec().unwrap_or_default();
    let ke_hoach = quy_tac::thao_tac::xoa(&m.duong(), false);
    let sau: quy_tac_gd::SauKhiLam = Box::new(|bo, _| bo.tai_lai_cac_ngan());
    chay(bo, Viec { ke_hoach, mo_ta: loi::trf!("Move {} to the Recycle Bin", "Xoá {} vào Thùng rác", m.goi()), cau_xong: loi::trf!("Moved {} to the Recycle Bin.", "Đã đưa {} vào Thùng rác.", m.goi()), thu_muc, sau: Some(sau) });
}

/// "Paste" on a folder: pastes the files on the clipboard into that folder.
/// "Dán" trên một thư mục: dán các tệp trên bảng tạm vào trong thư mục đó.
fn dan_vao(bo: &BoDieuKhien, dich: &Path) {
    let hwnd = hwnd_cua(bo);
    let Some((ds, cat)) = bang_tam::doc_tep(hwnd) else {
        return bo.bao(loi::ngon_ngu::tr("There are no files on the clipboard to paste.", "Bảng tạm không có tệp nào để dán."));
    };
    // Same path as the command bar's Paste: on a name conflict, ask (src/trung_ten.rs), with Undo.
    // Chung đường với Dán của thanh lệnh: trùng tên thì hỏi (src/trung_ten.rs), có Hoàn tác.
    let sau: Option<Box<dyn FnOnce()>> = cat.then(|| Box::new(move || bang_tam::xoa_sau_khi_cat(hwnd)) as Box<dyn FnOnce()>);
    crate::lenh_tep::chep_chuyen(bo, &ds, dich, 0, cat, sau);
}

// ----- Shell COM -----
// ----- COM của shell -----

pub(crate) mod shell {
    use super::{ID_SHELL_CUOI, ID_SHELL_DAU};
    use std::path::Path;
    use windows::core::{Interface, PCSTR, PCWSTR, PSTR};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, IBindCtx, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::Common::ITEMIDLIST;
    use windows::Win32::UI::Shell::{
        IContextMenu, IContextMenu2, IContextMenu3, IShellFolder, ILFindLastID, SHBindToObject, SHBindToParent, SHParseDisplayName,
        CMF_CANRENAME, CMF_EXPLORE, CMF_EXTENDEDVERBS, CMF_NORMAL, CMIC_MASK_CONTROL_DOWN, CMIC_MASK_PTINVOKE, CMIC_MASK_SHIFT_DOWN,
        CMINVOKECOMMANDINFO, CMINVOKECOMMANDINFOEX, GCS_VERBW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{HMENU, SW_SHOWNORMAL, WM_INITMENUPOPUP, WM_MENUCHAR};

    /// Not in the `windows` version in use (same value as SEE_MASK_UNICODE).
    /// Không có trong bản `windows` đang dùng (cùng giá trị SEE_MASK_UNICODE).
    const CMIC_MASK_UNICODE: u32 = 0x0000_4000;
    /// HRESULT_FROM_WIN32(ERROR_CANCELLED): the user cancelled the command's dialog.
    /// HRESULT_FROM_WIN32(ERROR_CANCELLED): người dùng huỷ hộp thoại của lệnh.
    const DA_HUY: i32 = 0x8007_04C7_u32 as i32;

    /// Initializes STA COM for the thread (if the UI thread already has winit's OLE, only bumps the count).
    /// Khởi tạo COM kiểu STA cho luồng (luồng giao diện đã có OLE của winit thì chỉ tăng đếm).
    pub struct Com(bool);
    impl Com {
        pub fn moi() -> Com {
            // SAFETY: balanced by CoUninitialize on success (including S_FALSE).
            // SAFETY: cân bằng bằng CoUninitialize khi thành công (kể cả S_FALSE).
            Com(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
        }
    }
    impl Drop for Com {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: balances the successful CoInitializeEx above, on the same thread.
                // SAFETY: cân với CoInitializeEx thành công ở trên, cùng luồng.
                unsafe { CoUninitialize() };
            }
        }
    }

    /// Absolute item ID list (PIDL), freed automatically.
    /// Danh sách định danh (PIDL) tuyệt đối, tự giải phóng.
    struct Pidl(*mut ITEMIDLIST);
    impl Pidl {
        fn tu(duong: &Path) -> Result<Pidl, String> {
            use std::os::windows::ffi::OsStrExt;
            let chu: Vec<u16> = duong.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
            let mut p = std::ptr::null_mut();
            // SAFETY: the string is zero-terminated; p receives a PIDL allocated by the shell.
            // SAFETY: chuỗi kết thúc bằng 0; p nhận PIDL do shell cấp.
            unsafe { SHParseDisplayName(PCWSTR(chu.as_ptr()), None::<&IBindCtx>, &mut p, 0, None) }
                .map_err(|e| loi::trf!("Windows doesn't recognize “{}” ({e})", "Windows không nhận ra «{}» ({e})", duong.display()))?;
            if p.is_null() {
                return Err(loi::trf!("Windows doesn't recognize “{}”", "Windows không nhận ra «{}»", duong.display()));
            }
            Ok(Pidl(p))
        }
    }
    impl Drop for Pidl {
        fn drop(&mut self) {
            // SAFETY: the PIDL was allocated by SHParseDisplayName with the COM allocator.
            // SAFETY: PIDL do SHParseDisplayName cấp bằng bộ cấp phát COM.
            unsafe { CoTaskMemFree(Some(self.0 as *const _)) };
        }
    }

    /// Data object of items (any folders), for "Open with" handlers (IAssocHandler::Invoke).
    /// Đối tượng dữ liệu của các mục (thư mục nào cũng được), cho trình "Mở bằng" (IAssocHandler::Invoke).
    pub fn du_lieu_cua(cac: &[std::path::PathBuf]) -> Result<windows::Win32::System::Com::IDataObject, String> {
        use windows::Win32::UI::Shell::{IShellItemArray, SHCreateShellItemArrayFromIDLists, BHID_DataObject};
        let pidl: Vec<Pidl> = cac.iter().map(|d| Pidl::tu(d)).collect::<Result<_, _>>()?;
        let ds: Vec<*const ITEMIDLIST> = pidl.iter().map(|p| p.0 as *const _).collect();
        // SAFETY: valid absolute PIDLs, alive until the function ends; the array copies them.
        // SAFETY: PIDL tuyệt đối hợp lệ, sống tới hết hàm; mảng tự chép chúng.
        let mang: IShellItemArray = unsafe { SHCreateShellItemArrayFromIDLists(&ds) }.map_err(|e| e.message())?;
        // SAFETY: ordinary COM call.
        // SAFETY: lời gọi COM thường.
        unsafe { mang.BindToHandler(None::<&IBindCtx>, &BHID_DataObject) }.map_err(|e| e.message())
    }

    /// Menu for items (same parent folder): GetUIObjectOf(IID_IContextMenu) on the parent folder.
    /// Bảng chọn của các mục (cùng thư mục cha): GetUIObjectOf(IID_IContextMenu) trên thư mục cha.
    pub fn menu_muc(hwnd: isize, cac: &[std::path::PathBuf]) -> Result<IContextMenu, String> {
        if cac.is_empty() {
            return Err(loi::ngon_ngu::tr("No items", "Không có mục nào").into());
        }
        let pidl: Vec<Pidl> = cac.iter().map(|d| Pidl::tu(d)).collect::<Result<_, _>>()?;
        let mut con_dau: *mut ITEMIDLIST = std::ptr::null_mut();
        // SAFETY: valid PIDL; con_dau points inside pidl[0] (alive until the function ends).
        // SAFETY: PIDL hợp lệ; con_dau trỏ vào bên trong pidl[0] (sống tới hết hàm).
        let cha: IShellFolder = unsafe { SHBindToParent(pidl[0].0, Some(&mut con_dau as *mut _)) }.map_err(|e| loi::trf!("Couldn't open the parent folder ({e})", "Không mở được thư mục cha ({e})"))?;
        let mut con: Vec<*const ITEMIDLIST> = vec![con_dau as *const _];
        // SAFETY: each PIDL is valid; ILFindLastID points to its last part.
        // SAFETY: mỗi PIDL hợp lệ; ILFindLastID trỏ vào phần cuối của nó.
        con.extend(pidl[1..].iter().map(|p| unsafe { ILFindLastID(p.0) } as *const _));
        // SAFETY: the child PIDLs belong to the same parent folder; the returned object copies them.
        // SAFETY: các PIDL con thuộc cùng thư mục cha; đối tượng trả về tự chép chúng.
        unsafe { cha.GetUIObjectOf::<IContextMenu>(HWND(hwnd as _), &con, None) }.map_err(|e| loi::trf!("Windows didn't provide the item's context menu ({e})", "Windows không cho bảng chọn của mục ({e})"))
    }

    /// Folder background menu: CreateViewObject(IID_IContextMenu).
    /// Bảng chọn nền của thư mục: CreateViewObject(IID_IContextMenu).
    pub fn menu_nen(hwnd: isize, thu_muc: &Path) -> Result<IContextMenu, String> {
        let pidl = Pidl::tu(thu_muc)?;
        // SAFETY: valid PIDL, alive until the function ends.
        // SAFETY: PIDL hợp lệ, sống tới hết hàm.
        let tm: IShellFolder =
            unsafe { SHBindToObject(None::<&IShellFolder>, pidl.0, None::<&IBindCtx>) }.map_err(|e| loi::trf!("Couldn't open the folder ({e})", "Không mở được thư mục ({e})"))?;
        // SAFETY: ordinary COM call.
        // SAFETY: lời gọi COM thường.
        unsafe { tm.CreateViewObject::<IContextMenu>(HWND(hwnd as _)) }.map_err(|e| loi::trf!("Windows didn't provide the folder background menu ({e})", "Windows không cho bảng chọn nền ({e})"))
    }

    /// QueryContextMenu: inserts the Windows part at the end of `hmenu`.
    /// QueryContextMenu: chèn phần của Windows vào cuối `hmenu`.
    pub fn hoi(cm: &IContextMenu, hmenu: windows_sys::Win32::UI::WindowsAndMessaging::HMENU, vi_tri: u32, doi_ten: bool, mo_rong: bool) -> Result<(), String> {
        let co = CMF_NORMAL | CMF_EXPLORE | if doi_ten { CMF_CANRENAME } else { 0 } | if mo_rong { CMF_EXTENDEDVERBS } else { 0 };
        // SAFETY: the menu is alive; the ID range lies within 0..=0x7FFF.
        // SAFETY: bảng chọn còn sống; khoảng mã nằm trong 0..=0x7FFF.
        let hr = unsafe { cm.QueryContextMenu(HMENU(hmenu), vi_tri, ID_SHELL_DAU, ID_SHELL_CUOI, co) };
        hr.ok().map_err(|e| loi::trf!("QueryContextMenu failed ({e})", "QueryContextMenu hỏng ({e})"))
    }

    /// Canonical verb (GCS_VERBW) of a command; many extensions don't provide one, then returns `None`.
    /// Động từ chuẩn (GCS_VERBW) của một lệnh; nhiều phần mở rộng không có thì trả `None`.
    pub fn dong_tu(cm: &IContextMenu, lech: u32) -> Option<String> {
        let mut bo_dem = [0u16; 260];
        // SAFETY: the UTF-16 buffer is large enough; its size is given in characters.
        // SAFETY: bộ đệm UTF-16 đủ chỗ, báo cỡ theo ký tự.
        let ok = unsafe { cm.GetCommandString(lech as usize, GCS_VERBW, None, PSTR(bo_dem.as_mut_ptr() as *mut u8), bo_dem.len() as u32) };
        ok.ok()?;
        let n = bo_dem.iter().position(|&c| c == 0).unwrap_or(bo_dem.len());
        (n > 0).then(|| String::from_utf16_lossy(&bo_dem[..n]))
    }

    /// Help text of a command (GCS_HELPTEXTW). / Câu giải thích của một lệnh (GCS_HELPTEXTW).
    pub fn giai_thich(cm: &IContextMenu, lech: u32) -> Option<String> {
        use windows::Win32::UI::Shell::GCS_HELPTEXTW;
        let mut bo_dem = [0u16; 260];
        // SAFETY: the UTF-16 buffer is large enough; its size is given in characters.
        // SAFETY: bộ đệm UTF-16 đủ chỗ, báo cỡ theo ký tự.
        let ok = unsafe { cm.GetCommandString(lech as usize, GCS_HELPTEXTW, None, PSTR(bo_dem.as_mut_ptr() as *mut u8), bo_dem.len() as u32) };
        ok.ok()?;
        let n = bo_dem.iter().position(|&c| c == 0).unwrap_or(bo_dem.len());
        (n > 0).then(|| String::from_utf16_lossy(&bo_dem[..n]))
    }

    /// InvokeCommand with CMINVOKECOMMANDINFOEX by command ID (not by name).
    /// InvokeCommand với CMINVOKECOMMANDINFOEX theo mã lệnh (không theo tên).
    pub fn goi(cm: &IContextMenu, hwnd: isize, lech: u32, thu_muc: Option<&Path>, (x, y): (i32, i32), shift: bool, ctrl: bool) -> Result<(), String> {
        use std::os::windows::ffi::OsStrExt;
        let thu_muc_w: Option<Vec<u16>> = thu_muc.map(|d| d.as_os_str().encode_wide().chain(std::iter::once(0)).collect());
        let mut ci = CMINVOKECOMMANDINFOEX {
            cbSize: std::mem::size_of::<CMINVOKECOMMANDINFOEX>() as u32,
            fMask: CMIC_MASK_UNICODE
                | CMIC_MASK_PTINVOKE
                | if shift { CMIC_MASK_SHIFT_DOWN } else { 0 }
                | if ctrl { CMIC_MASK_CONTROL_DOWN } else { 0 },
            hwnd: HWND(hwnd as _),
            // MAKEINTRESOURCE(lech): invoke by ID, not by verb name.
            // MAKEINTRESOURCE(lech): gọi theo mã, không theo tên động từ.
            lpVerb: PCSTR(lech as usize as *const u8),
            lpVerbW: PCWSTR(lech as usize as *const u16),
            nShow: SW_SHOWNORMAL.0,
            ptInvoke: POINT { x, y },
            ..Default::default()
        };
        if let Some(w) = &thu_muc_w {
            ci.lpDirectoryW = PCWSTR(w.as_ptr());
        }
        // SAFETY: the structure is complete (cbSize is the EX size), strings live until the call ends.
        // SAFETY: cấu trúc đầy đủ (cbSize đúng cỡ bản EX), chuỗi sống tới hết lời gọi.
        match unsafe { cm.InvokeCommand(&ci as *const CMINVOKECOMMANDINFOEX as *const CMINVOKECOMMANDINFO) } {
            Ok(()) => Ok(()),
            Err(e) if e.code().0 == DA_HUY => Ok(()),
            Err(e) => Err(loi::trf!("Windows couldn't run this command ({}).", "Windows không làm được lệnh này ({}).", e.message())),
        }
    }

    /// InvokeCommand by canonical verb name ("properties"…), after QueryContextMenu.
    /// InvokeCommand theo tên động từ chuẩn ("properties"…), sau QueryContextMenu.
    pub fn goi_dong_tu(cm: &IContextMenu, hwnd: isize, dong_tu: &str, thu_muc: Option<&Path>) -> Result<(), String> {
        use std::os::windows::ffi::OsStrExt;
        let a: Vec<u8> = dong_tu.bytes().chain(std::iter::once(0)).collect();
        let w: Vec<u16> = dong_tu.encode_utf16().chain(std::iter::once(0)).collect();
        let thu_muc_w: Option<Vec<u16>> = thu_muc.map(|d| d.as_os_str().encode_wide().chain(std::iter::once(0)).collect());
        let mut ci = CMINVOKECOMMANDINFOEX {
            cbSize: std::mem::size_of::<CMINVOKECOMMANDINFOEX>() as u32,
            fMask: CMIC_MASK_UNICODE,
            hwnd: HWND(hwnd as _),
            lpVerb: PCSTR(a.as_ptr()),
            lpVerbW: PCWSTR(w.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        if let Some(w) = &thu_muc_w {
            ci.lpDirectoryW = PCWSTR(w.as_ptr());
        }
        // SAFETY: the structure is complete (cbSize is the EX size), strings live until the call ends.
        // SAFETY: cấu trúc đầy đủ (cbSize đúng cỡ bản EX), chuỗi sống tới hết lời gọi.
        match unsafe { cm.InvokeCommand(&ci as *const CMINVOKECOMMANDINFOEX as *const CMINVOKECOMMANDINFO) } {
            Ok(()) => Ok(()),
            Err(e) if e.code().0 == DA_HUY => Ok(()),
            Err(e) => Err(loi::trf!("Windows couldn't run “{dong_tu}” ({}).", "Windows không mở được «{dong_tu}» ({}).", e.message())),
        }
    }

    /// Interfaces of the open menu, for forwarding paint messages and building submenus.
    /// Giao diện của bảng chọn đang mở để chuyển thông điệp vẽ và dựng bảng con.
    #[derive(Clone)]
    pub struct ChuyenTiep {
        cm3: Option<IContextMenu3>,
        cm2: Option<IContextMenu2>,
    }

    impl ChuyenTiep {
        pub fn tu(cm: &IContextMenu) -> ChuyenTiep {
            ChuyenTiep { cm3: cm.cast().ok(), cm2: cm.cast().ok() }
        }

        /// Forwards WM_INITMENUPOPUP, WM_DRAWITEM, WM_MEASUREITEM, WM_MENUCHAR.
        /// `Some(kq)`: handled, return `kq` to Windows.
        /// Chuyển WM_INITMENUPOPUP, WM_DRAWITEM, WM_MEASUREITEM, WM_MENUCHAR.
        /// `Some(kq)`: đã xử lý, trả `kq` cho Windows.
        pub fn chuyen(&self, msg: u32, wparam: usize, lparam: isize) -> Option<isize> {
            let (w, l) = (WPARAM(wparam), LPARAM(lparam));
            if let Some(cm3) = &self.cm3 {
                let mut kq = LRESULT(0);
                // SAFETY: a real message of the open menu, forwarded unchanged.
                // SAFETY: thông điệp thật của bảng chọn đang mở, chuyển nguyên.
                if unsafe { cm3.HandleMenuMsg2(msg, w, l, Some(&mut kq)) }.is_ok() {
                    return Some(kq.0);
                }
                return None;
            }
            if msg == WM_MENUCHAR {
                return None;
            }
            let cm2 = self.cm2.as_ref()?;
            // SAFETY: as above.
            // SAFETY: như trên.
            unsafe { cm2.HandleMenuMsg(msg, w, l) }.ok()?;
            Some(if msg == WM_INITMENUPOPUP { 0 } else { 1 })
        }
    }

}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    fn muc(cac: &[(&str, bool)], noi: NoiBam) -> MucMenu {
        MucMenu {
            noi,
            so_ngan: 0,
            cac: cac.iter().map(|(d, tm)| (PathBuf::from(d), *tm)).collect(),
            la_vung_chon: true,
            o_noi_khac: noi == NoiBam::KetQuaTim,
            hang_tim: None,
            chia_doi: false,
        }
    }

    #[test]
    fn lenh_app_tu_so() {
        for l in LenhApp::TAT_CA {
            assert_eq!(LenhApp::tu_so(l as u32), Some(l));
            assert!(!l.nhan().is_empty());
        }
        assert_eq!(LenhApp::tu_so(999), None);
    }

    #[test]
    fn dinh_tuyen_dong_tu() {
        assert_eq!(dinh_tuyen("delete"), DinhTuyen::Xoa);
        assert_eq!(dinh_tuyen("Delete"), DinhTuyen::Xoa);
        assert_eq!(dinh_tuyen("cut"), DinhTuyen::Cat);
        assert_eq!(dinh_tuyen("copy"), DinhTuyen::Chep);
        assert_eq!(dinh_tuyen("paste"), DinhTuyen::Dan);
        assert_eq!(dinh_tuyen("rename"), DinhTuyen::DoiTen);
        assert_eq!(dinh_tuyen("NewFolder"), DinhTuyen::TaoThuMuc);
        for khac in ["properties", "openas", "copyaspath", "Windows.ModernShare", "pastelink", "", "7-zip.extract"] {
            assert_eq!(dinh_tuyen(khac), DinhTuyen::Shell, "{khac}");
        }
        assert!(chi_doc("properties") && chi_doc("Open") && !chi_doc("") && !chi_doc("delete"));
    }

    #[test]
    fn dinh_tuyen_theo_noi_bam() {
        let tep = KieuMenu::Muc(muc(&[(r"C:\a\x.txt", false)], NoiBam::DanhSach));
        let thu_muc = KieuMenu::Muc(muc(&[(r"C:\a\b", true)], NoiBam::DanhSach));
        let nen = KieuMenu::Nen { so_ngan: 0, thu_muc: Some(PathBuf::from(r"C:\a")) };
        let nen_ao = KieuMenu::Nen { so_ngan: 0, thu_muc: None };
        let dieu_huong = KieuMenu::Muc(muc(&[(r"C:\", true)], NoiBam::DieuHuong));
        // Open: folders open in the app, files are left to Windows.
        // Mở: thư mục mở trong ứng dụng, tệp để Windows.
        assert_eq!(dinh_tuyen_theo("open", &thu_muc), DinhTuyen::Mo);
        assert_eq!(dinh_tuyen_theo("explore", &thu_muc), DinhTuyen::Mo);
        assert_eq!(dinh_tuyen_theo("open", &tep), DinhTuyen::Shell);
        // Paste: on a folder pastes into it; on the background pastes into the open folder.
        // Dán: lên thư mục là dán vào trong; trên nền là dán vào thư mục đang mở.
        assert_eq!(dinh_tuyen_theo("paste", &thu_muc), DinhTuyen::Dan);
        assert_eq!(dinh_tuyen_theo("paste", &nen), DinhTuyen::Dan);
        assert_eq!(dinh_tuyen_theo("paste", &tep), DinhTuyen::Shell);
        assert_eq!(dinh_tuyen_theo("newfolder", &nen), DinhTuyen::TaoThuMuc);
        assert_eq!(dinh_tuyen_theo("delete", &nen), DinhTuyen::Shell);
        assert_eq!(dinh_tuyen_theo("paste", &nen_ao), DinhTuyen::Shell);
        // Navigation pane: delete lets Windows ask; paste into that drive / folder goes through the app.
        // Ngăn điều hướng: xoá để Windows hỏi; dán vào ổ / thư mục đó qua ứng dụng.
        assert_eq!(dinh_tuyen_theo("delete", &dieu_huong), DinhTuyen::Shell);
        assert_eq!(dinh_tuyen_theo("paste", &dieu_huong), DinhTuyen::Dan);
        assert_eq!(dinh_tuyen_theo("delete", &tep), DinhTuyen::Xoa);
        assert_eq!(dinh_tuyen_theo("rename", &tep), DinhTuyen::DoiTen);
        assert_eq!(dinh_tuyen_theo("properties", &tep), DinhTuyen::Shell);
        assert_eq!(dinh_tuyen_theo("delete", &KieuMenu::Tab { vi_tri: 0, so_tab: 2 }), DinhTuyen::Shell);
    }

    #[test]
    fn nhieu_muc_cung_cha_va_khac_cha() {
        let cung = vec![(PathBuf::from(r"C:\a\x.txt"), false), (PathBuf::from(r"c:\A\y"), true), (PathBuf::from(r"C:\a\z.md"), false)];
        assert_eq!(nhom_cung_cha(&cung, Some(Path::new(r"C:\a\z.md"))), cung);
        let khac = vec![(PathBuf::from(r"C:\a\x.txt"), false), (PathBuf::from(r"C:\b\y.txt"), false)];
        assert_eq!(nhom_cung_cha(&khac, Some(Path::new(r"C:\b\y.txt"))), vec![khac[1].clone()]);
        assert_eq!(nhom_cung_cha(&khac, None), vec![khac[0].clone()]);
        assert!(nhom_cung_cha(&[], None).is_empty());
        // Drives (This PC page) share the same parent.
        // Ổ đĩa (trang Máy này) cùng cha.
        let o = vec![(PathBuf::from(r"C:\"), true), (PathBuf::from(r"E:\"), true)];
        assert_eq!(nhom_cung_cha(&o, None).len(), 2);
    }

    #[test]
    fn lenh_app_theo_ngu_canh() {
        let mut m = muc(&[(r"C:\a\b", true)], NoiBam::DanhSach);
        assert_eq!(cac_lenh_app(&KieuMenu::Muc(m.clone())), [LenhApp::MoTabMoi, LenhApp::SaoChepDuongDan]);
        m.chia_doi = true;
        assert_eq!(cac_lenh_app(&KieuMenu::Muc(m.clone())), [LenhApp::MoTabMoi, LenhApp::MoNganKia, LenhApp::SaoChepDuongDan]);
        let tim = muc(&[(r"C:\a\x.txt", false)], NoiBam::KetQuaTim);
        assert_eq!(cac_lenh_app(&KieuMenu::Muc(tim)), [LenhApp::MoViTri, LenhApp::SaoChepDuongDan]);
        let hai = muc(&[(r"C:\a\x.txt", false), (r"C:\a\y", true)], NoiBam::DanhSach);
        assert_eq!(cac_lenh_app(&KieuMenu::Muc(hai)), [LenhApp::SaoChepDuongDan]);
        assert_eq!(cac_lenh_app(&KieuMenu::Nen { so_ngan: 0, thu_muc: None }), [LenhApp::LamMoi]);
        assert_eq!(
            cac_lenh_app(&KieuMenu::Tab { vi_tri: 0, so_tab: 1 }),
            [LenhApp::TabMoi, LenhApp::NhanDoiTab, LenhApp::DongTab, LenhApp::DongTabPhai, LenhApp::DongTabKhac, LenhApp::DonTabTrung]
        );
    }

    #[test]
    fn nhan_va_vi_tri_ao() {
        assert_eq!(bo_dau_tat("Mở trong tab &mới"), "Mở trong tab mới");
        assert_eq!(bo_dau_tat("A && B"), "A & B");
        assert!(la_ao(Path::new("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}")));
        assert!(la_ao(Path::new("tim:3")));
        assert!(!la_ao(Path::new(r"C:\Users")));
    }
}
