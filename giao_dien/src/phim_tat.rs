//! The app's single shortcut table: the "Keyboard shortcuts" panel (F1, the "?" button in
//! Settings) is built from here. To add a new key, add a line to [`BANG`] (keys are
//! handled in `ui/cua_so.slint` and `ui/dieu_huong_tt.slint`).
//!
//! Ctrl+Shift+D is reserved for another utility of the user: the app does not use it.
//! Bảng phím tắt duy nhất của ứng dụng: bảng "Phím tắt" (F1, nút "?" ở Cài
//! đặt) dựng từ đây. Thêm phím mới thì thêm một dòng vào [`BANG`] (phím được
//! xử lý ở `ui/cua_so.slint` và `ui/dieu_huong_tt.slint`).
//!
//! Ctrl+Shift+D để dành cho tiện ích khác của người dùng: ứng dụng không dùng.

use crate::{PhimTatGD, DH};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::rc::Rc;

/// (group, key, action).
/// (nhóm, phím, việc làm).
pub const BANG: &[(&str, &str, &str)] = &[
    ("Tab và cửa sổ", "Ctrl+T", "Mở tab mới"),
    ("Tab và cửa sổ", "Ctrl+W", "Đóng tab đang xem"),
    ("Tab và cửa sổ", "Ctrl+Tab", "Sang tab bên phải (vòng lại đầu)"),
    ("Tab và cửa sổ", "Ctrl+Shift+Tab", "Sang tab bên trái"),
    ("Tab và cửa sổ", "Ctrl+1 … Ctrl+8", "Sang tab thứ 1 … 8"),
    ("Tab và cửa sổ", "Ctrl+9", "Sang tab cuối"),
    ("Tab và cửa sổ", "Ctrl+Shift+T", "Mở lại tab vừa đóng"),
    ("Tab và cửa sổ", "Ctrl+Enter", "Mở thư mục đang chọn trong tab nền"),
    ("Tab và cửa sổ", "Kéo tab", "Đổi chỗ tab"),
    ("Tab và cửa sổ", "Kéo tab ra ngoài", "Tách thành cửa sổ riêng"),
    ("Tab và cửa sổ", "Kéo tab lên tab cửa sổ khác", "Nhập vào cửa sổ đó"),
    ("Tab và cửa sổ", "Ctrl+N", "Mở cửa sổ mới"),
    ("Tab và cửa sổ", "F11", "Bật / tắt toàn màn hình"),
    ("Ngăn và khung", "Ctrl+B", "Hiện / ẩn ngăn điều hướng"),
    ("Ngăn và khung", "Alt+Q", "Ngăn điều hướng: Truy cập nhanh ↔ Cây"),
    ("Ngăn và khung", "Alt+S", "Bật / tắt chia đôi"),
    ("Ngăn và khung", "Alt+P", "Mở / đóng khung Xem trước"),
    ("Ngăn và khung", "Alt+A", "Mở / đóng khung Agent"),
    ("Ngăn và khung", "Ctrl+dấu phẩy", "Mở / đóng Cài đặt"),
    ("Điều hướng", "Alt+← hoặc Backspace", "Lùi"),
    ("Điều hướng", "Alt+→", "Tới"),
    ("Điều hướng", "Alt+↑", "Lên thư mục cha"),
    ("Điều hướng", "F5", "Tải lại"),
    ("Điều hướng", "Alt+D hoặc Ctrl+L", "Sửa ô địa chỉ"),
    ("Điều hướng", "F4", "Sửa ô địa chỉ và mở gợi ý"),
    ("Điều hướng", "↑ ↓, Tab (trong gợi ý)", "Chọn gợi ý, nhận gợi ý để gõ tiếp"),
    ("Điều hướng", "Tab (khi chia đôi)", "Sang ngăn kia"),
    ("Tìm", "Ctrl+F, Ctrl+E hoặc F3", "Vào ô tìm"),
    ("Tìm", "Esc", "Xoá ô tìm, về lại thư mục"),
    ("Tìm", "ext:pdf  kind:anh  size:>10MB  date:homnay", "Lọc khi gõ (hoặc nút Bộ lọc)"),
    ("Tìm", "content:\"hợp đồng\"", "Tìm tệp có chữ đó bên trong (văn bản, Word, Excel, PowerPoint)"),
    ("Tệp và thư mục", "Enter", "Mở mục đang chọn"),
    ("Tệp và thư mục", "Ctrl+Shift+N", "Thư mục mới"),
    ("Tệp và thư mục", "F2", "Đổi tên"),
    ("Tệp và thư mục", "Ctrl+C / Ctrl+X / Ctrl+V", "Chép / cắt / dán"),
    ("Tệp và thư mục", "Ctrl+Shift+C", "Sao chép đường dẫn"),
    ("Tệp và thư mục", "Ctrl+Z", "Hoàn tác"),
    ("Tệp và thư mục", "Ctrl+Y hoặc Ctrl+Shift+Z", "Làm lại"),
    ("Tệp và thư mục", "Delete", "Xoá vào Thùng rác"),
    ("Tệp và thư mục", "Shift+Delete", "Xoá vĩnh viễn"),
    ("Tệp và thư mục", "Alt+Enter", "Thuộc tính"),
    ("Tệp và thư mục", "Shift+F10 hoặc phím Menu", "Bảng chọn chuột phải"),
    ("Chọn và xem", "Ctrl+A", "Chọn hết"),
    ("Chọn và xem", "Ctrl+Space", "Thêm / bỏ mục đang trỏ"),
    ("Chọn và xem", "Shift+↑ ↓ / Home / End", "Mở rộng vùng chọn"),
    ("Chọn và xem", "Gõ chữ", "Nhảy tới mục có tên bắt đầu bằng chữ đó"),
    ("Chọn và xem", "Ctrl+Shift+1 … 8", "Đổi bố cục xem"),
    ("Chọn và xem", "Ctrl + dấu cộng (bàn phím số)", "Giãn mọi cột vừa nội dung"),
    ("Chuột và bàn di chuột", "Chuột giữa vào thư mục", "Mở thư mục trong tab nền"),
    ("Chuột và bàn di chuột", "Chuột giữa vào tab", "Đóng tab"),
    ("Chuột và bàn di chuột", "Nút Lùi / Tới của chuột", "Lùi / Tới"),
    ("Chuột và bàn di chuột", "Nháy đúp vào chỗ trống trong danh sách", "Lùi"),
    ("Chuột và bàn di chuột", "Ctrl + lăn chuột", "Đổi cỡ kiểu xem (nhỏ ↔ lớn)"),
    ("Chuột và bàn di chuột", "Chụm / tách hai ngón", "Đổi cỡ kiểu xem, như Ctrl + lăn chuột"),
    ("Chuột và bàn di chuột", "Chạm ba ngón", "Như chuột giữa, nếu bật trong Cài đặt Windows › Bàn di chuột"),
    ("Trợ giúp", "F1", "Mở / đóng bảng phím tắt này"),
];

/// English version of [`BANG`], same rows in the same order.
/// Bản tiếng Anh của [`BANG`], cùng các dòng theo cùng thứ tự.
pub const BANG_EN: &[(&str, &str, &str)] = &[
    ("Tabs and windows", "Ctrl+T", "Open a new tab"),
    ("Tabs and windows", "Ctrl+W", "Close the current tab"),
    ("Tabs and windows", "Ctrl+Tab", "Next tab (wraps around)"),
    ("Tabs and windows", "Ctrl+Shift+Tab", "Previous tab"),
    ("Tabs and windows", "Ctrl+1 … Ctrl+8", "Go to tab 1 … 8"),
    ("Tabs and windows", "Ctrl+9", "Go to the last tab"),
    ("Tabs and windows", "Ctrl+Shift+T", "Reopen the tab closed last"),
    ("Tabs and windows", "Ctrl+Enter", "Open the selected folder in a background tab"),
    ("Tabs and windows", "Drag a tab", "Reorder tabs"),
    ("Tabs and windows", "Drag a tab out", "Open it in its own window"),
    ("Tabs and windows", "Drag a tab onto another window", "Move it into that window"),
    ("Tabs and windows", "Ctrl+N", "Open a new window"),
    ("Tabs and windows", "F11", "Turn full screen on or off"),
    ("Panes", "Ctrl+B", "Show or hide the navigation pane"),
    ("Panes", "Alt+Q", "Navigation pane: Quick access ↔ Tree"),
    ("Panes", "Alt+S", "Turn split view on or off"),
    ("Panes", "Alt+P", "Open or close the Preview pane"),
    ("Panes", "Alt+A", "Open or close the Agent pane"),
    ("Panes", "Ctrl+comma", "Open or close Settings"),
    ("Navigation", "Alt+← or Backspace", "Back"),
    ("Navigation", "Alt+→", "Forward"),
    ("Navigation", "Alt+↑", "Up to the parent folder"),
    ("Navigation", "F5", "Refresh"),
    ("Navigation", "Alt+D or Ctrl+L", "Edit the address bar"),
    ("Navigation", "F4", "Edit the address bar and show suggestions"),
    ("Navigation", "↑ ↓, Tab (in suggestions)", "Pick a suggestion, accept it to keep typing"),
    ("Navigation", "Tab (in split view)", "Switch to the other pane"),
    ("Search", "Ctrl+F, Ctrl+E or F3", "Go to the search box"),
    ("Search", "Esc", "Clear the search box and return to the folder"),
    ("Search", "ext:pdf  kind:picture  size:>10MB  date:today", "Filter while typing (or the Filters button)"),
    ("Search", "content:\"contract\"", "Find files with that text inside (text, Word, Excel, PowerPoint)"),
    ("Files and folders", "Enter", "Open the selected item"),
    ("Files and folders", "Ctrl+Shift+N", "New folder"),
    ("Files and folders", "F2", "Rename"),
    ("Files and folders", "Ctrl+C / Ctrl+X / Ctrl+V", "Copy / cut / paste"),
    ("Files and folders", "Ctrl+Shift+C", "Copy path"),
    ("Files and folders", "Ctrl+Z", "Undo"),
    ("Files and folders", "Ctrl+Y or Ctrl+Shift+Z", "Redo"),
    ("Files and folders", "Delete", "Move to Recycle Bin"),
    ("Files and folders", "Shift+Delete", "Delete permanently"),
    ("Files and folders", "Alt+Enter", "Properties"),
    ("Files and folders", "Shift+F10 or Menu key", "Context menu"),
    ("Select and view", "Ctrl+A", "Select all"),
    ("Select and view", "Ctrl+Space", "Add or remove the focused item"),
    ("Select and view", "Shift+↑ ↓ / Home / End", "Extend the selection"),
    ("Select and view", "Type letters", "Jump to the item whose name starts with them"),
    ("Select and view", "Ctrl+Shift+1 … 8", "Change the view layout"),
    ("Select and view", "Ctrl + plus (numeric keypad)", "Size all columns to fit"),
    ("Mouse and touchpad", "Middle-click a folder", "Open the folder in a background tab"),
    ("Mouse and touchpad", "Middle-click a tab", "Close the tab"),
    ("Mouse and touchpad", "Back / Forward mouse buttons", "Back / Forward"),
    ("Mouse and touchpad", "Double-click empty space in the list", "Back"),
    ("Mouse and touchpad", "Ctrl + mouse wheel", "Change the size of the view (small ↔ large)"),
    ("Mouse and touchpad", "Pinch or stretch with two fingers", "Change the size of the view, like Ctrl + mouse wheel"),
    ("Mouse and touchpad", "Three-finger tap", "Acts as a middle-click, if turned on in Windows Settings › Touchpad"),
    ("Help", "F1", "Show or hide this shortcut list"),
];

/// The table in the current language.
/// Bảng theo ngôn ngữ hiện tại.
fn bang_hien_tai() -> &'static [(&'static str, &'static str, &'static str)] {
    if loi::ngon_ngu::la_tieng_viet() {
        BANG
    } else {
        BANG_EN
    }
}

pub fn mo_hinh() -> Vec<PhimTatGD> {
    bang_hien_tai().iter().map(|(nhom, phim, viec)| PhimTatGD { nhom: (*nhom).into(), phim: (*phim).into(), mo_ta: (*viec).into() }).collect()
}

pub fn khoi_tao(ui: &crate::CuaSo) {
    ui.global::<DH>().set_phim_tat(ModelRc::from(Rc::new(VecModel::from(mo_hinh()))));
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn bang_khong_trung_va_khong_dung_phim_de_danh() {
        // Both languages: same row count, unique keys, contiguous groups.
        // Cả hai ngôn ngữ: cùng số dòng, phím không trùng, nhóm liền nhau.
        assert_eq!(BANG.len(), BANG_EN.len());
        for bang in [BANG, BANG_EN] {
            let mut phim: Vec<&str> = bang.iter().map(|(_, p, _)| *p).collect();
            let n = phim.len();
            phim.sort();
            phim.dedup();
            assert_eq!(phim.len(), n, "phím trùng trong bảng");
            assert!(bang.iter().all(|(_, p, _)| !p.contains("Ctrl+Shift+D")));
            // Consecutive groups (the table shows a group header when the group changes).
            // Nhóm liền nhau (bảng hiện tiêu đề nhóm khi nhóm đổi).
            let mut da_qua: Vec<&str> = Vec::new();
            for (nhom, _, _) in bang {
                if da_qua.last() != Some(nhom) {
                    assert!(!da_qua.contains(nhom), "nhóm {nhom} bị tách");
                    da_qua.push(nhom);
                }
            }
        }
        // Rows line up: a group change happens at the same row in both tables.
        // Các dòng khớp nhau: nhóm đổi ở cùng một dòng trong cả hai bảng.
        for i in 1..BANG.len() {
            assert_eq!(BANG[i].0 != BANG[i - 1].0, BANG_EN[i].0 != BANG_EN[i - 1].0, "dòng {i}");
        }
    }
}
