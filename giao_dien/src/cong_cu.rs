//! "System tools" of the navigation pane (Quick access mode): the Windows tools people reach by
//! right-clicking the Start button or the desktop (Device Manager, Disk Management, Terminal,
//! Task Manager, Display settings…), one click away. Every item is handed to the Windows shell
//! exactly as Windows itself starts it; nothing here asks for administrator rights except
//! "Terminal (Admin)", where Windows shows its own prompt first.
//!
//! In unattended mode (tests, screenshots) nothing is started: the line that would run is printed.
//!
//! "Công cụ hệ thống" của ngăn điều hướng (chế độ Truy cập nhanh): các công cụ Windows mà người
//! dùng vẫn mở bằng cách bấm chuột phải vào nút Start hoặc màn hình nền (Trình quản lý thiết bị,
//! Quản lý đĩa, Terminal, Trình quản lý tác vụ, Cài đặt màn hình…), chỉ cách một cú bấm. Mỗi mục
//! được giao cho shell của Windows đúng như cách Windows tự mở nó; không gì ở đây xin quyền quản
//! trị, trừ "Terminal (quản trị)", khi đó Windows hiện hộp hỏi của chính nó trước.
//!
//! Ở chế độ tự chạy (kiểm thử, chụp ảnh) không mở gì cả: chỉ in ra dòng lẽ ra chạy.

use crate::{che_do, CongCuGD, CuaSo, GD};
use loi::ngon_ngu::tr;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::path::PathBuf;
use std::rc::Rc;

/// How an item is started.
/// Cách mở một mục.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kieu {
    /// The shell opens `dich` (a program, a `.msc` console or a `ms-settings:` page).
    /// Shell mở `dich` (một chương trình, một bảng `.msc` hoặc một trang `ms-settings:`).
    Thuong,
    /// Windows Terminal in the folder being viewed; `true`: as administrator.
    /// Windows Terminal tại thư mục đang xem; `true`: với quyền quản trị.
    Terminal(bool),
}

struct CongCu {
    /// Stable name for scripts and for the line printed in unattended mode.
    /// Tên cố định cho kịch bản và cho dòng in ra ở chế độ tự chạy.
    ma: &'static str,
    en: &'static str,
    vi: &'static str,
    /// Glyph of Segoe Fluent Icons.
    /// Ký tự của Segoe Fluent Icons.
    ky_hieu: &'static str,
    dich: &'static str,
    tham_so: &'static str,
    kieu: Kieu,
}

const fn muc(ma: &'static str, en: &'static str, vi: &'static str, ky_hieu: &'static str, dich: &'static str) -> CongCu {
    CongCu { ma, en, vi, ky_hieu, dich, tham_so: "", kieu: Kieu::Thuong }
}

/// The list, in the order of the Start button's right-click menu, then the two desktop ones.
/// "Shut down", "File Explorer", "Search" and "Desktop" of that menu are left out: this app is
/// the file manager, and the others have their own keys.
/// Danh sách, theo thứ tự của bảng chọn chuột phải ở nút Start, rồi tới hai mục của màn hình nền.
/// Bỏ "Tắt máy", "File Explorer", "Tìm kiếm" và "Màn hình nền" của bảng chọn đó: ứng dụng này
/// chính là trình quản lý tệp, còn các mục kia đã có phím riêng.
const DS: [CongCu; 15] = [
    muc("ung_dung", "Installed apps", "Ứng dụng đã cài", "\u{E71D}", "ms-settings:appsfeatures"),
    muc("nguon", "Power options", "Tuỳ chọn nguồn", "\u{E7E8}", "ms-settings:powersleep"),
    muc("su_kien", "Event Viewer", "Trình xem sự kiện", "\u{E9D9}", "eventvwr.msc"),
    muc("he_thong", "System", "Hệ thống", "\u{E770}", "ms-settings:about"),
    muc("thiet_bi", "Device Manager", "Trình quản lý thiết bị", "\u{E772}", "devmgmt.msc"),
    muc("mang", "Network connections", "Kết nối mạng", "\u{E968}", "ms-settings:network"),
    muc("dia", "Disk Management", "Quản lý đĩa", "\u{EDA2}", "diskmgmt.msc"),
    muc("may_tinh", "Computer Management", "Quản lý máy tính", "\u{E90F}", "compmgmt.msc"),
    CongCu { ma: "terminal", en: "Terminal", vi: "Terminal", ky_hieu: "\u{E756}", dich: "wt.exe", tham_so: "-d .", kieu: Kieu::Terminal(false) },
    CongCu { ma: "terminal_quan_tri", en: "Terminal (Admin)", vi: "Terminal (quản trị)", ky_hieu: "\u{E7EF}", dich: "wt.exe", tham_so: "-d .", kieu: Kieu::Terminal(true) },
    muc("quan_ly_tac_vu", "Task Manager", "Trình quản lý tác vụ", "\u{E9D2}", "taskmgr.exe"),
    muc("cai_dat", "Windows Settings", "Cài đặt Windows", "\u{E713}", "ms-settings:"),
    CongCu { ma: "chay", en: "Run…", vi: "Chạy lệnh…", ky_hieu: "\u{E768}", dich: "explorer.exe", tham_so: "shell:::{2559a1f2-21d7-11d4-bdaf-00c04f60b9f0}", kieu: Kieu::Thuong },
    muc("man_hinh", "Display settings", "Cài đặt màn hình", "\u{E7F4}", "ms-settings:display"),
    muc("ca_nhan_hoa", "Personalize", "Cá nhân hoá", "\u{E771}", "ms-settings:personalization"),
];

thread_local! {
    static HANG: Rc<VecModel<CongCuGD>> = Rc::new(VecModel::default());
}

fn goi_y(c: &CongCu) -> &'static str {
    match c.kieu {
        Kieu::Terminal(false) => tr("Opens in the folder being viewed", "Mở tại thư mục đang xem"),
        Kieu::Terminal(true) => tr(
            "Opens in the folder being viewed, as administrator (Windows asks first)",
            "Mở tại thư mục đang xem, với quyền quản trị (Windows sẽ hỏi trước)",
        ),
        Kieu::Thuong => "",
    }
}

fn ve() {
    let ds: Vec<CongCuGD> = DS.iter().map(|c| CongCuGD { ten: tr(c.en, c.vi).into(), ky_hieu: c.ky_hieu.into(), goi_y: goi_y(c).into() }).collect();
    HANG.with(|m| m.set_vec(ds));
}

/// Wires the list of the navigation pane.
/// Nối danh sách của ngăn điều hướng.
pub fn noi(ui: &CuaSo) {
    let gd = ui.global::<GD>();
    HANG.with(|m| gd.set_cong_cu(ModelRc::from(m.clone())));
    gd.on_chay_cong_cu(|i| {
        if let Some(c) = usize::try_from(i).ok().and_then(|i| DS.get(i)) {
            chay(c);
        }
    });
    ve();
}

/// Language changed: the names are made here.
/// Đổi ngôn ngữ: tên các mục được tạo ở đây.
pub fn doi_ngon_ngu() {
    ve();
}

/// Starts the item named `ma` (the Performance rows open Task Manager through this).
/// Mở mục có tên `ma` (các hàng Hiệu năng mở Trình quản lý tác vụ qua đây).
pub fn chay_ma(ma: &str) {
    match DS.iter().find(|c| c.ma == ma) {
        Some(c) => chay(c),
        None => eprintln!("Không biết công cụ «{ma}»"),
    }
}

/// Folder a terminal starts in: the one being viewed when it is a real folder, else the home folder.
/// Thư mục mà terminal mở ra: thư mục đang xem nếu đó là thư mục thật, không thì thư mục nhà.
fn thu_muc_mo() -> PathBuf {
    crate::dieu_khien::bo_hien_tai()
        .map(|bo| bo.trang_thai.borrow().ngan_hd().duong_dan().to_path_buf())
        .filter(|p| p.is_dir())
        .unwrap_or_else(loi::he_thong::thu_muc_nha)
}

fn chay(c: &CongCu) {
    let (dong_tu, thu_muc) = match c.kieu {
        Kieu::Thuong => ("open", None),
        Kieu::Terminal(quan_tri) => (if quan_tri { "runas" } else { "open" }, Some(thu_muc_mo())),
    };
    if che_do::la_tu_dong() {
        println!("[cong_cu] {} {}: {} {}", c.ma, dong_tu, c.dich, c.tham_so);
        return;
    }
    let kq = loi::he_thong::chay_shell(c.dich, c.tham_so, dong_tu, thu_muc.as_deref()).or_else(|loi_dau| match c.kieu {
        // No Windows Terminal on this PC: Windows PowerShell in the same folder.
        // Máy này không có Windows Terminal: mở Windows PowerShell tại chính thư mục đó.
        Kieu::Terminal(_) => loi::he_thong::chay_shell("powershell.exe", "-NoLogo", dong_tu, thu_muc.as_deref()).map_err(|_| loi_dau),
        Kieu::Thuong => Err(loi_dau),
    });
    if let (Err(e), Some(bo)) = (kq, crate::dieu_khien::bo_hien_tai()) {
        bo.bao(&e);
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn danh_sach_hop_le() {
        let mut ma: Vec<&str> = DS.iter().map(|c| c.ma).collect();
        ma.sort_unstable();
        ma.dedup();
        assert_eq!(ma.len(), DS.len(), "mã bị trùng");
        for c in &DS {
            assert!(!c.en.is_empty() && !c.vi.is_empty() && !c.dich.is_empty(), "{}", c.ma);
            // One glyph of the private use area (the icon font).
            // Đúng một ký tự trong vùng dùng riêng (phông biểu tượng).
            let ky: Vec<char> = c.ky_hieu.chars().collect();
            assert!(ky.len() == 1 && ('\u{E000}'..='\u{F8FF}').contains(&ky[0]), "{}", c.ma);
            // Only pages of Settings, consoles and programs of Windows itself: no path, no web address.
            // Chỉ là trang của Cài đặt, bảng điều khiển và chương trình của chính Windows: không đường dẫn, không địa chỉ web.
            assert!(c.dich.starts_with("ms-settings:") || c.dich.ends_with(".msc") || c.dich.ends_with(".exe"), "{}", c.ma);
            assert!(!c.dich.contains(['\\', '/']), "{}", c.ma);
        }
        // Only the administrator terminal asks Windows for the elevation prompt.
        // Chỉ terminal quản trị mới nhờ Windows hỏi nâng quyền.
        assert_eq!(DS.iter().filter(|c| c.kieu == Kieu::Terminal(true)).count(), 1);
        assert!(DS.iter().any(|c| c.ma == "quan_ly_tac_vu"));
    }
}
