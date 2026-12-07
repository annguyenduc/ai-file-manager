//! Sorts the commands of Windows and other apps (src/menu_shell.rs) into the groups of the app's
//! right-click menu: duplicates of the app's own commands are dropped, common Windows commands get an
//! icon and the app's language, everything else keeps its own name and icon.
//! Xếp lệnh của Windows và ứng dụng khác (src/menu_shell.rs) vào các nhóm của bảng chuột phải: bỏ lệnh
//! trùng với lệnh của ứng dụng, lệnh quen của Windows có biểu tượng và theo ngôn ngữ của ứng dụng, còn
//! lại giữ nguyên tên và biểu tượng riêng.

use crate::menu_shell::MucShell;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Nhom {
    /// Edit, Print, Run as administrator… next to Open. / Sửa, In, Chạy với quyền quản trị… cạnh Mở.
    Mo,
    /// WinRAR, 7-Zip… next to Compress. / WinRAR, 7-Zip… cạnh Nén.
    Nen,
    /// Other apps. / Ứng dụng khác.
    UngDung,
    /// Send to, Give access to, Create shortcut… / Gửi tới, Cấp quyền truy cập, Tạo lối tắt…
    Windows,
}

/// What the menu is for. / Bảng chọn cho cái gì.
#[derive(Clone, Copy, Debug, Default)]
pub struct NguCanh {
    /// Empty space of a folder. / Chỗ trống của thư mục.
    pub nen: bool,
    /// Virtual page (This PC…): the app has no Properties there. / Trang ảo (Máy này…): ở đó ứng dụng không có Thuộc tính.
    pub ao: bool,
    /// The app offers Extract All itself. / Ứng dụng đã có Giải nén tất cả.
    pub co_giai_nen: bool,
}

/// One sorted command. / Một lệnh đã xếp.
pub struct DaXep {
    pub nhom: Nhom,
    pub ten: String,
    pub ky_hieu: &'static str,
    pub muc: MucShell,
}

/// (verbs, English label, Vietnamese label, group, glyph). An item without a verb is matched by label.
/// (động từ, nhãn Anh, nhãn Việt, nhóm, ký hiệu). Mục không có động từ thì so theo nhãn.
type Quen = (&'static [&'static str], &'static str, &'static str, Nhom, &'static str);

const QUEN: &[Quen] = &[
    (&["edit"], "Edit", "Sửa", Nhom::Mo, "\u{E70F}"),
    (&["new"], "New", "Tạo tệp mới từ tệp này", Nhom::Mo, "\u{E8A5}"),
    (&["play"], "Play", "Phát", Nhom::Mo, "\u{E768}"),
    (&["print"], "Print", "In", Nhom::Mo, "\u{E749}"),
    (&["preview"], "Preview", "Xem trước", Nhom::Mo, "\u{E8FF}"),
    (&["rotate90"], "Rotate right", "Xoay phải", Nhom::Mo, "\u{E7AD}"),
    (&["rotate270"], "Rotate left", "Xoay trái", Nhom::Mo, "\u{E7AD}"),
    (&["runas"], "Run as administrator", "Chạy với quyền quản trị", Nhom::Mo, "\u{E7EF}"),
    (&["runasuser"], "Run as different user", "Chạy bằng người dùng khác", Nhom::Mo, "\u{E77B}"),
    (&["install"], "Install", "Cài đặt", Nhom::Mo, "\u{E896}"),
    (&["mount"], "Mount", "Gắn đĩa", Nhom::Mo, "\u{E958}"),
    (&["eject"], "Eject", "Tháo đĩa", Nhom::Mo, "\u{F847}"),
    (&["opencontaining", "opencontainingfoldermenu"], "Open file location", "Mở vị trí tệp gốc", Nhom::Mo, "\u{E838}"),
    (&["opennewprocess"], "Open in new process", "Mở trong tiến trình mới", Nhom::Mo, "\u{E8A7}"),
    (&["extract", "extractall"], "Extract All...", "Giải nén tất cả…", Nhom::Nen, "\u{F012}"),
    (&[], "Send to", "Gửi tới", Nhom::Windows, "\u{E724}"),
    (&["link"], "Create shortcut", "Tạo lối tắt", Nhom::Windows, "\u{E71B}"),
    (&["pastelink"], "Paste shortcut", "Dán lối tắt", Nhom::Windows, "\u{E77F}"),
    (&["setdesktopwallpaper"], "Set as desktop background", "Đặt làm hình nền", Nhom::Windows, "\u{E771}"),
    (&[], "Cast to Device", "Truyền tới thiết bị", Nhom::Windows, "\u{EC15}"),
    (&["pintohomefile"], "Add to Favorites", "Thêm vào Yêu thích", Nhom::Windows, "\u{E734}"),
    (&["unpinfromhomefile"], "Remove from Favorites", "Bỏ khỏi Yêu thích", Nhom::Windows, "\u{E8D9}"),
    (&["pintostartscreen"], "Pin to Start", "Ghim vào Start", Nhom::Windows, "\u{E718}"),
    (&["unpinfromstartscreen"], "Unpin from Start", "Bỏ ghim khỏi Start", Nhom::Windows, "\u{E77A}"),
    (&["taskbarpin"], "Pin to taskbar", "Ghim vào thanh tác vụ", Nhom::Windows, "\u{E718}"),
    (&["taskbarunpin"], "Unpin from taskbar", "Bỏ ghim khỏi thanh tác vụ", Nhom::Windows, "\u{E77A}"),
    (&[], "Include in library", "Đưa vào thư viện", Nhom::Windows, "\u{E8F1}"),
    (&["windows.share"], "Give access to", "Cấp quyền truy cập", Nhom::Windows, "\u{E902}"),
    (&["windowsdefender", "epp"], "Scan with Microsoft Defender...", "Quét bằng Microsoft Defender…", Nhom::Windows, "\u{E83D}"),
    (&["previousversions"], "Restore previous versions", "Khôi phục bản trước", Nhom::Windows, "\u{E81C}"),
    (&["troubleshoot"], "Troubleshoot compatibility", "Khắc phục tương thích", Nhom::Windows, "\u{E90F}"),
    (&["format"], "Format...", "Định dạng ổ…", Nhom::Windows, "\u{EDA2}"),
    (&["empty"], "Empty Recycle Bin", "Dọn sạch Thùng rác", Nhom::Windows, "\u{E74D}"),
    (&["manage"], "Manage", "Quản lý máy", Nhom::Windows, "\u{E90F}"),
    (&["connectnetworkdrive"], "Map network drive...", "Ánh xạ ổ mạng…", Nhom::Windows, "\u{E968}"),
    (&["disconnectnetworkdrive"], "Disconnect network drive...", "Ngắt ổ mạng…", Nhom::Windows, "\u{E968}"),
    (&["properties"], "Properties", "Thuộc tính", Nhom::Windows, "\u{E946}"),
];

/// Labels inside Windows' submenus. / Nhãn trong các bảng con của Windows.
const QUEN_CON: &[(&str, &str)] = &[
    ("Bluetooth device", "Thiết bị Bluetooth"),
    ("Compressed (zipped) folder", "Thư mục nén (zip)"),
    ("Desktop (create shortcut)", "Màn hình nền (tạo lối tắt)"),
    ("Documents", "Tài liệu"),
    ("Mail recipient", "Người nhận thư"),
    ("Fax recipient", "Người nhận fax"),
    ("Remove access", "Bỏ quyền truy cập"),
    ("Specific people...", "Người cụ thể…"),
    ("Searching for devices...", "Đang tìm thiết bị…"),
    ("Create new library", "Tạo thư viện mới"),
];

/// The app does these itself. / Ứng dụng tự làm các lệnh này.
const CUA_UNG_DUNG: &[&str] = &[
    "open", "explore", "opennewtab", "opennewwindow", TERMINAL, "cut", "copy", "delete", "rename", "copyaspath", "pintohome", "unpinfromhome", "openas", "windows.modernshare", "refresh", "undo", "redo", "printto",
];
const GLYPH_UNG_DUNG: &str = "\u{E71D}";
const GLYPH_NEN: &str = "\u{F012}";
/// "Open in Terminal" of Windows Terminal. / "Mở trong Terminal" của Windows Terminal.
const TERMINAL: &str = "{9f156763-7844-4dc4-b2b1-901f640f5155}";

fn rut(s: &str) -> String {
    s.trim_end_matches(['.', '…', ' ']).to_lowercase()
}

/// Name in the app's language for a known label of a Windows submenu.
/// Tên theo ngôn ngữ của ứng dụng cho một nhãn quen trong bảng con của Windows.
pub fn ten_con(ten: &str) -> String {
    let quen = QUEN_CON.iter().find(|(en, _)| en.eq_ignore_ascii_case(ten));
    quen.map_or_else(|| ten.to_string(), |(_, vi)| if loi::ngon_ngu::hien_tai() == loi::ngon_ngu::NgonNgu::Vi { vi.to_string() } else { ten.to_string() })
}

/// Sorted commands, groups in order; inside "Windows" the order of the table above.
/// Các lệnh đã xếp, theo thứ tự nhóm; trong nhóm "Windows" theo thứ tự của bảng trên.
pub fn xep(cac: &[MucShell], nc: NguCanh) -> Vec<DaXep> {
    let viet = loi::ngon_ngu::hien_tai() == loi::ngon_ngu::NgonNgu::Vi;
    let mut ra: Vec<(usize, DaXep)> = Vec::new();
    for m in cac.iter().filter(|m| !m.vach) {
        let dt = m.dong_tu.as_str();
        let bo = CUA_UNG_DUNG.contains(&dt)
            || (dt == "properties" && !nc.ao)
            || (dt == "extract" && nc.co_giai_nen)
            || (dt == "paste" && (nc.nen || !m.duoc))
            || (nc.nen && dt == "new" && m.con.is_some());
        if bo {
            continue;
        }
        let nhan = rut(&m.ten);
        let la_lenh = dt.is_empty() || dt.starts_with('{');
        let quen = QUEN.iter().enumerate().find(|(_, q)| q.0.contains(&dt) || ((la_lenh || q.0.is_empty()) && (nhan == rut(q.1) || nhan == rut(q.2))));
        let (thu_tu, nhom, ten, ky_hieu) = match quen {
            Some((i, q)) => (i, q.3, if viet { q.2.to_string() } else { m.ten.clone() }, q.4),
            None if dt == "paste" => (0, Nhom::Mo, loi::ngon_ngu::tr("Paste into this folder", "Dán vào thư mục này").to_string(), "\u{E77F}"),
            None if ["winrar", "7-zip", "nanazip", "peazip", "bandizip"].iter().any(|t| nhan.contains(t)) && m.con.is_some() => (0, Nhom::Nen, m.ten.clone(), GLYPH_NEN),
            None => (0, Nhom::UngDung, m.ten.clone(), GLYPH_UNG_DUNG),
        };
        // The same command registered twice (an app's old and new extension). / Cùng một lệnh đăng ký hai lần (bản cũ và mới của một ứng dụng).
        if ra.iter().any(|(_, x)| x.nhom == nhom && x.ten == ten && x.muc.con.is_some() == m.con.is_some()) {
            continue;
        }
        ra.push((thu_tu, DaXep { nhom, ten, ky_hieu, muc: m.clone() }));
    }
    ra.sort_by_key(|(i, x)| (x.nhom, *i));
    ra.into_iter().map(|(_, x)| x).collect()
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    fn m(ten: &str, dong_tu: &str, con: bool) -> MucShell {
        MucShell { ten: ten.into(), dong_tu: dong_tu.into(), lech: (!con).then_some(1), con: con.then_some(0), duoc: true, ..Default::default() }
    }

    /// The .docx menu of a real PC: nothing lost, nothing twice.
    /// Bảng của một tệp .docx trên máy thật: không mất lệnh nào, không lệnh nào lặp.
    #[test]
    fn bang_cua_tep_word() {
        let cac = [
            m("Open", "open", false),
            m("Edit", "edit", false),
            m("New", "new", false),
            m("Print", "print", false),
            m("WinRAR", "{b41db860-64e4-11d2-9906-e49fadc173ca}", true),
            m("Edit with Notepad++", "anotepad++64", false),
            m("Add to Favorites", "pintohomefile", false),
            m("Share with Zalo", "share with zalo", false),
            m("7-Zip", "sevenzip", true),
            MucShell { vach: true, ..Default::default() },
            m("Scan with Microsoft Defender...", "", false),
            m("What's locking this file?", "", false),
            m("Open with", "openas", true),
            m("Give access to", "windows.share", true),
            m("Copy as path", "copyaspath", false),
            m("Share", "windows.modernshare", false),
            m("Restore previous versions", "previousversions", false),
            m("Send to", "", true),
            m("Cut", "cut", false),
            m("Create shortcut", "link", false),
            m("Delete", "delete", false),
            m("Properties", "properties", false),
        ];
        let ten = |n: Nhom| -> Vec<String> { xep(&cac, NguCanh::default()).into_iter().filter(|x| x.nhom == n).map(|x| x.muc.ten).collect() };
        assert_eq!(ten(Nhom::Mo), ["Edit", "New", "Print"]);
        assert_eq!(ten(Nhom::Nen), ["WinRAR", "7-Zip"]);
        assert_eq!(ten(Nhom::UngDung), ["Edit with Notepad++", "Share with Zalo", "What's locking this file?"]);
        assert_eq!(ten(Nhom::Windows), ["Send to", "Create shortcut", "Add to Favorites", "Give access to", "Scan with Microsoft Defender...", "Restore previous versions"]);
    }

    #[test]
    fn cho_trong_va_trang_ao() {
        let cac = [m("New", "new", true), m("Open in Terminal", TERMINAL, false), m("Paste", "paste", false), m("Paste shortcut", "pastelink", false), m("Properties", "properties", false)];
        let ten = |nc| -> Vec<String> { xep(&cac, nc).into_iter().map(|x| x.muc.ten).collect() };
        assert_eq!(ten(NguCanh { nen: true, ..Default::default() }), ["Paste shortcut"]);
        assert!(ten(NguCanh { ao: true, ..Default::default() }).contains(&"Properties".to_string()));
    }
}
