//! Folder options (the on / off choices of File Explorer's "Folder Options" dialog: General, View,
//! Search). One table describes every option: its key in `cai_dat.txt`, default, Settings group,
//! name and note in both languages. The values live in atomics so any thread reads them for free;
//! the Settings page shows them as one list of switches (`GD.tuy_chon`).
//!
//! Adding an option: one `TuyChon` variant, one row in `BANG`, its effect in `ap`.
//! Tuỳ chọn thư mục (các lựa chọn bật / tắt của hộp "Folder Options" trong File Explorer: General,
//! View, Search). Một bảng mô tả mọi tuỳ chọn: khoá trong `cai_dat.txt`, mặc định, nhóm ở trang
//! Cài đặt, tên và dòng chú bằng hai ngôn ngữ. Giá trị nằm trong các biến nguyên tử nên luồng nào
//! cũng đọc được mà không tốn gì; trang Cài đặt hiện chúng thành một danh sách công tắc (`GD.tuy_chon`).
//!
//! Thêm một tuỳ chọn: một nhánh `TuyChon`, một dòng trong `BANG`, tác dụng của nó ở `ap`.

use crate::{du_lieu, CuaSo, TuyChonGD, GD};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::sync::atomic::{AtomicBool, Ordering};

/// Settings page groups that hold folder options (indexes of `cac_nhom` in ui/trang_cai_dat.slint).
/// Các nhóm của trang Cài đặt có tuỳ chọn thư mục (vị trí trong `cac_nhom` ở ui/trang_cai_dat.slint).
pub mod nhom {
    pub const CHUNG: i32 = 0;
    pub const GIAO_DIEN: i32 = 1;
    pub const TEP: i32 = 2;
    pub const NGAN: i32 = 3;
    pub const TIM: i32 = 4;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum TuyChon {
    /// General › Single-click to open an item.
    BamMotLan = 0,
    /// View › Show status bar.
    ThanhTrangThai,
    /// View › Display the full path in the title bar (here: the tab title).
    DuongDanDayDu,
    /// View › Hide protected operating system files.
    AnTepHeThong,
    /// View › Show encrypted or compressed NTFS files in color.
    MauNenMaHoa,
    /// View › Display file icon on thumbnails.
    BieuTuongTrenHinh,
    /// View › Show pop-up description for folder and desktop items.
    GoiYMuc,
    /// View › Display file size information in folder tips.
    CoTrongGoiY,
    /// View › Show preview handlers in preview pane.
    XemTruocTaiLieu,
    /// View › When typing into list view: automatically type into the Search Box.
    GoVaoOTim,
    /// View › Hide empty drives.
    AnOTrong,
    /// View › Show drive letters.
    HienChuO,
    /// View › Navigation pane › Show This PC.
    HienMayNay,
    /// View › Navigation pane › Show Network.
    HienMang,
    /// Search › Don't use the index when searching in file folders.
    TimKhongChiMuc,
    /// Search › Include system directories.
    TimHeThong,
    /// Search › Always search file names and contents.
    TimNoiDung,
    /// Double-click on empty space goes up to the parent folder (off: back, like the Back button).
    /// Nháy đúp vào chỗ trống thì lên thư mục cha (tắt: lùi lại, như nút Lùi).
    NenLenCha,
    /// Click a selected item's name again, slowly, to rename it (File Explorer does this).
    /// Bấm chậm lần nữa vào tên mục đang chọn để đổi tên (File Explorer có cách này).
    BamChamDoiTen,
    /// Folders of programs that start File Explorer themselves open here too (src/bat_explorer.rs).
    /// Thư mục của các chương trình tự gọi File Explorer cũng mở ở đây (src/bat_explorer.rs).
    BatExplorer,
}

const SO: usize = TuyChon::BatExplorer as usize + 1;

struct MoTa {
    ma: TuyChon,
    khoa: &'static str,
    mac_dinh: bool,
    nhom: i32,
    /// Segoe Fluent Icons glyph (same code points as `KyHieu` in ui/bieu_tuong.slint).
    /// Ký tự Segoe Fluent Icons (cùng mã với `KyHieu` ở ui/bieu_tuong.slint).
    ky_hieu: &'static str,
    ten: (&'static str, &'static str),
    chu: (&'static str, &'static str),
}

/// Same order as the `TuyChon` variants (checked by a test).
/// Cùng thứ tự với các nhánh của `TuyChon` (có bài thử kiểm).
const BANG: [MoTa; SO] = [
    MoTa {
        ma: TuyChon::BamMotLan,
        khoa: "bam_mot_lan",
        mac_dinh: false,
        nhom: nhom::CHUNG,
        ky_hieu: "\u{E8B0}",
        ten: ("Single-click to open an item", "Bấm một lần để mở mục"),
        chu: (
            "One click opens a file or folder. To select instead, hold Ctrl or Shift, use the check boxes or drag a box around the items. Off: double-click opens, one click selects.",
            "Bấm một lần là mở tệp hoặc thư mục. Muốn chọn thì giữ Ctrl hoặc Shift, dùng ô đánh dấu hoặc kéo khung quanh các mục. Tắt: bấm đúp để mở, bấm một lần để chọn.",
        ),
    },
    MoTa {
        ma: TuyChon::ThanhTrangThai,
        khoa: "thanh_trang_thai",
        mac_dinh: true,
        nhom: nhom::GIAO_DIEN,
        ky_hieu: "\u{E90E}",
        ten: ("Show status bar", "Hiện thanh trạng thái"),
        chu: (
            "The bar at the bottom of the window: item count, selection size, layout and light / dark buttons.",
            "Thanh ở đáy cửa sổ: số mục, dung lượng đang chọn, nút bố cục và nút sáng / tối.",
        ),
    },
    MoTa {
        ma: TuyChon::DuongDanDayDu,
        khoa: "duong_dan_day_du",
        mac_dinh: false,
        nhom: nhom::GIAO_DIEN,
        ky_hieu: "\u{E8DA}",
        ten: ("Display the full path in the tab title", "Hiện đường dẫn đầy đủ trên tên tab"),
        // Kept free of long unbreakable runs (a whole sample path would not wrap in a narrow card).
        // Tránh đoạn dài không ngắt được (cả một đường dẫn mẫu sẽ không xuống dòng ở thẻ hẹp).
        chu: ("Tabs show the whole path (C:\\Users\\…) instead of the folder name alone.", "Tab ghi cả đường dẫn (C:\\Users\\…) thay vì chỉ tên thư mục."),
    },
    MoTa {
        ma: TuyChon::AnTepHeThong,
        khoa: "an_tep_he_thong",
        mac_dinh: true,
        nhom: nhom::TEP,
        ky_hieu: "\u{E72E}",
        ten: ("Hide protected operating system files", "Ẩn tệp hệ thống được bảo vệ"),
        chu: (
            "Recommended. Off: with Hidden items on, files Windows marks as both hidden and system (pagefile.sys, desktop.ini…) are shown too. Deleting or changing them can stop Windows from working.",
            "Nên bật. Tắt: khi đang bật Mục ẩn, các tệp Windows đánh dấu vừa ẩn vừa hệ thống (pagefile.sys, desktop.ini…) cũng hiện ra. Xoá hoặc sửa chúng có thể làm Windows không chạy được.",
        ),
    },
    MoTa {
        ma: TuyChon::MauNenMaHoa,
        khoa: "mau_nen_ma_hoa",
        mac_dinh: false,
        nhom: nhom::TEP,
        ky_hieu: "\u{E790}",
        ten: ("Show encrypted or compressed NTFS files in color", "Tô màu tên tệp NTFS được nén hoặc mã hoá"),
        chu: ("Names of compressed items in blue, encrypted items in green.", "Tên mục được nén màu xanh dương, mục được mã hoá màu xanh lá."),
    },
    MoTa {
        ma: TuyChon::BieuTuongTrenHinh,
        khoa: "bieu_tuong_tren_hinh",
        mac_dinh: true,
        nhom: nhom::TEP,
        ky_hieu: "\u{E8B9}",
        ten: ("Display file icon on thumbnails", "Hiện biểu tượng loại tệp trên hình thu nhỏ"),
        chu: (
            "Document thumbnails (PDF, Word, Excel…) carry the small icon of their file type in the corner. Pictures and videos never do.",
            "Hình thu nhỏ của tài liệu (PDF, Word, Excel…) có biểu tượng nhỏ của loại tệp ở góc. Ảnh và video thì không.",
        ),
    },
    MoTa {
        ma: TuyChon::GoiYMuc,
        khoa: "goi_y_muc",
        mac_dinh: true,
        nhom: nhom::TEP,
        ky_hieu: "\u{E946}",
        ten: ("Show pop-up description for items", "Hiện mô tả khi rê chuột vào mục"),
        chu: (
            "Resting the pointer on a file or folder shows its type, size and dates.",
            "Để con trỏ trên một tệp hoặc thư mục thì hiện loại, dung lượng và ngày của nó.",
        ),
    },
    MoTa {
        ma: TuyChon::CoTrongGoiY,
        khoa: "co_trong_goi_y",
        mac_dinh: true,
        nhom: nhom::TEP,
        ky_hieu: "\u{E8B7}",
        ten: ("Display file size information in folder tips", "Hiện dung lượng trong mô tả của thư mục"),
        chu: (
            "The pop-up description of a folder adds its size and what it contains. Folders on network drives are not measured.",
            "Mô tả khi rê chuột vào thư mục có thêm dung lượng và những gì bên trong. Thư mục trên ổ mạng thì không đo.",
        ),
    },
    MoTa {
        ma: TuyChon::XemTruocTaiLieu,
        khoa: "xem_truoc_tai_lieu",
        mac_dinh: true,
        nhom: nhom::TEP,
        ky_hieu: "\u{E8A5}",
        ten: ("Show document previews in the preview pane", "Xem trước tài liệu ở khung xem trước"),
        chu: (
            "Pages of Word, Excel, PowerPoint and PDF files, text, and the contents of ZIP files and folders. Off: only the picture or icon and the file's details.",
            "Trang của tệp Word, Excel, PowerPoint, PDF, tệp chữ, và nội dung của tệp ZIP, thư mục. Tắt: chỉ còn hình hoặc biểu tượng và thông tin của tệp.",
        ),
    },
    MoTa {
        ma: TuyChon::GoVaoOTim,
        khoa: "go_vao_o_tim",
        mac_dinh: false,
        nhom: nhom::TEP,
        ky_hieu: "\u{E721}",
        ten: ("When typing in the list, type into the search box", "Gõ trong danh sách thì nhập vào ô tìm"),
        chu: (
            "Off: typing selects the item whose name starts with the typed letters.",
            "Tắt: gõ chữ thì chọn mục có tên bắt đầu bằng các chữ vừa gõ.",
        ),
    },
    MoTa {
        ma: TuyChon::AnOTrong,
        khoa: "an_o_trong",
        mac_dinh: true,
        nhom: nhom::TEP,
        ky_hieu: "\u{E88E}",
        ten: ("Hide empty drives", "Ẩn ổ đĩa trống"),
        chu: (
            "Card readers and disc drives with nothing inserted are left out of This PC and the navigation pane.",
            "Đầu đọc thẻ và ổ đĩa quang chưa có gì bên trong không hiện ở Máy này và ngăn điều hướng.",
        ),
    },
    MoTa {
        ma: TuyChon::HienChuO,
        khoa: "hien_chu_o",
        mac_dinh: true,
        nhom: nhom::TEP,
        ky_hieu: "\u{EDA2}",
        ten: ("Show drive letters", "Hiện chữ ổ đĩa"),
        chu: ("Drives are named “Data (D:)”. Off: only “Data”.", "Ổ đĩa có tên dạng “Data (D:)”. Tắt: chỉ còn “Data”."),
    },
    MoTa {
        ma: TuyChon::HienMayNay,
        khoa: "hien_may_nay",
        mac_dinh: true,
        nhom: nhom::NGAN,
        ky_hieu: "\u{E977}",
        ten: ("Show This PC", "Hiện Máy này"),
        chu: ("This PC and the drives in the navigation pane.", "Máy này và các ổ đĩa ở ngăn điều hướng."),
    },
    MoTa {
        ma: TuyChon::HienMang,
        khoa: "hien_mang",
        mac_dinh: true,
        nhom: nhom::NGAN,
        ky_hieu: "\u{E968}",
        ten: ("Show Network", "Hiện Mạng"),
        chu: ("Network in the navigation pane.", "Mạng ở ngăn điều hướng."),
    },
    MoTa {
        ma: TuyChon::TimKhongChiMuc,
        khoa: "tim_khong_chi_muc",
        mac_dinh: false,
        nhom: nhom::TIM,
        ky_hieu: "\u{E7C3}",
        ten: ("Don't use the index when searching in folders", "Không dùng chỉ mục khi tìm trong thư mục"),
        chu: (
            "Every search reads the folders on disk: always up to date, but slower in large folders. Whole-PC search always uses the index.",
            "Mỗi lần tìm đều đọc thư mục trên đĩa: luôn đúng với hiện tại nhưng chậm hơn ở thư mục lớn. Tìm cả máy thì luôn dùng chỉ mục.",
        ),
    },
    MoTa {
        ma: TuyChon::TimHeThong,
        khoa: "tim_he_thong",
        mac_dinh: true,
        nhom: nhom::TIM,
        ky_hieu: "\u{E770}",
        ten: ("Include system directories", "Tìm cả trong thư mục hệ thống"),
        chu: (
            "With Hidden items on, a search that reads the disk also goes into protected folders such as $Recycle.Bin and System Volume Information.",
            "Khi đang bật Mục ẩn, lần tìm đọc trên đĩa đi cả vào các thư mục được bảo vệ như $Recycle.Bin và System Volume Information.",
        ),
    },
    MoTa {
        ma: TuyChon::TimNoiDung,
        khoa: "tim_noi_dung",
        mac_dinh: false,
        nhom: nhom::TIM,
        ky_hieu: "\u{E8A5}",
        ten: ("Always search file names and contents", "Luôn tìm cả tên tệp và nội dung"),
        chu: (
            "A search also finds files that have the words inside (text, Word, Excel, PowerPoint, PDF). This might take several minutes in large folders. Off: add content:word to a search when needed.",
            "Lần tìm còn ra cả tệp có các từ đó bên trong (tệp chữ, Word, Excel, PowerPoint, PDF). Ở thư mục lớn có thể mất vài phút. Tắt: khi cần thì thêm content:từ vào câu tìm.",
        ),
    },
    MoTa {
        ma: TuyChon::NenLenCha,
        khoa: "nen_len_cha",
        mac_dinh: false,
        nhom: nhom::CHUNG,
        ky_hieu: "\u{E74A}",
        ten: ("Double-click empty space to go up", "Nháy đúp chỗ trống để lên thư mục cha"),
        chu: (
            "A double-click on empty space in the file list opens the parent folder. Off: it goes back to the previous folder, like the Back button.",
            "Nháy đúp vào chỗ trống trong danh sách tệp thì mở thư mục cha. Tắt: lùi về thư mục trước đó, như nút Lùi.",
        ),
    },
    MoTa {
        ma: TuyChon::BamChamDoiTen,
        khoa: "bam_cham_doi_ten",
        mac_dinh: true,
        nhom: nhom::CHUNG,
        ky_hieu: "\u{E8AC}",
        ten: ("Click a selected name again to rename", "Bấm lại vào tên đang chọn để đổi tên"),
        chu: (
            "Click the name of the selected item once more, slower than a double-click, and the rename box opens, as in File Explorer.",
            "Bấm thêm một lần vào tên của mục đang chọn, chậm hơn bấm đúp, thì ô đổi tên mở ra, như File Explorer.",
        ),
    },
    MoTa {
        ma: TuyChon::BatExplorer,
        khoa: "bat_explorer",
        mac_dinh: true,
        nhom: nhom::CHUNG,
        ky_hieu: "\u{E8A7}",
        ten: ("Take over folders other apps open in File Explorer", "Nhận cả thư mục ứng dụng khác mở bằng File Explorer"),
        chu: (
            "For “Show in folder” and similar buttons that start File Explorer directly: the folder opens here with the same file selected, and that File Explorer window closes. Works while this app is running and “Open folders with AI File Manager” is on. File Explorer you open yourself (Win+E, taskbar) is left alone.",
            "Cho các nút kiểu “Hiện trong thư mục” gọi thẳng File Explorer: thư mục mở ở đây, chọn đúng tệp đó, và cửa sổ File Explorer kia tự đóng. Có tác dụng khi ứng dụng này đang chạy và “Mở thư mục bằng Quản lý tệp” đang bật. File Explorer do bạn tự mở (Win+E, thanh tác vụ) thì để yên.",
        ),
    },
];

static GIA_TRI: [AtomicBool; SO] = [const { AtomicBool::new(false) }; SO];
static DA_NAP: AtomicBool = AtomicBool::new(false);

fn mo_ta(t: TuyChon) -> &'static MoTa {
    &BANG[t as usize]
}

/// Value of one option (the default before the settings file is read).
/// Giá trị của một tuỳ chọn (là mặc định khi chưa đọc tệp cài đặt).
pub fn bat(t: TuyChon) -> bool {
    if DA_NAP.load(Ordering::Relaxed) {
        GIA_TRI[t as usize].load(Ordering::Relaxed)
    } else {
        mo_ta(t).mac_dinh
    }
}

/// Reads every option through `doc` (a key reader, so tests need no file).
/// Đọc mọi tuỳ chọn qua `doc` (hàm đọc khoá, để thử không cần tệp).
pub fn nap_tu(doc: impl Fn(&str) -> Option<String>) {
    for m in &BANG {
        let v = match doc(m.khoa).as_deref() {
            Some("co") => true,
            Some("khong") => false,
            _ => m.mac_dinh,
        };
        GIA_TRI[m.ma as usize].store(v, Ordering::Relaxed);
    }
    DA_NAP.store(true, Ordering::Relaxed);
    ap_loi();
}

/// Options the core crate reads itself (drive list).
/// Các tuỳ chọn mà crate lõi tự đọc (danh sách ổ đĩa).
fn ap_loi() {
    loi::he_thong::dat_tuy_chon_o(bat(TuyChon::AnOTrong), bat(TuyChon::HienChuO));
}

/// Reads the options from `cai_dat.txt` and pushes them to the UI (before the window shows).
/// Đọc các tuỳ chọn từ `cai_dat.txt` rồi đẩy lên giao diện (trước khi cửa sổ hiện).
pub fn khoi_dau(ui: &CuaSo) {
    nap_tu(du_lieu::doc_cai_dat);
    len_giao_dien(ui);
}

/// Rebuilds the list of switches (also after a language change) and the properties the UI binds to.
/// Dựng lại danh sách công tắc (cả sau khi đổi ngôn ngữ) và các thuộc tính mà giao diện gắn vào.
pub fn len_giao_dien(ui: &CuaSo) {
    let tr = loi::ngon_ngu::tr;
    let ds: Vec<TuyChonGD> = BANG
        .iter()
        .map(|m| TuyChonGD {
            ma: m.ma as i32,
            nhom: m.nhom,
            ten: tr(m.ten.0, m.ten.1).into(),
            chu_thich: tr(m.chu.0, m.chu.1).into(),
            ky_hieu: m.ky_hieu.into(),
            bat: bat(m.ma),
        })
        .collect();
    let gd = ui.global::<GD>();
    gd.set_tuy_chon(ModelRc::new(VecModel::from(ds)));
    dat_thuoc_tinh(ui);
}

fn dat_thuoc_tinh(ui: &CuaSo) {
    let gd = ui.global::<GD>();
    gd.set_tc_thanh_trang_thai(bat(TuyChon::ThanhTrangThai));
    gd.set_tc_goi_y_muc(bat(TuyChon::GoiYMuc));
}

/// One switch was flipped on the Settings page: store, write, apply.
/// Một công tắc vừa được gạt ở trang Cài đặt: lưu, ghi, áp.
pub fn doi(ui: &CuaSo, ma: i32, gia_tri: bool) {
    let Some(m) = usize::try_from(ma).ok().and_then(|i| BANG.get(i)) else { return };
    if bat(m.ma) == gia_tri && DA_NAP.load(Ordering::Relaxed) {
        return;
    }
    dat(m.ma, gia_tri);
    crate::cai_dat::luu(m.khoa, if gia_tri { "co" } else { "khong" });
    let ds = ui.global::<GD>().get_tuy_chon();
    if let Some(mut hang) = ds.row_data(m.ma as usize) {
        hang.bat = gia_tri;
        ds.set_row_data(m.ma as usize, hang);
    }
    ap(ui, m.ma);
}

/// Sets a value in memory only (self-test, tests).
/// Chỉ đặt giá trị trong bộ nhớ (tự thử, bài thử).
pub fn dat(t: TuyChon, gia_tri: bool) {
    if !DA_NAP.load(Ordering::Relaxed) {
        for m in &BANG {
            GIA_TRI[m.ma as usize].store(m.mac_dinh, Ordering::Relaxed);
        }
        DA_NAP.store(true, Ordering::Relaxed);
    }
    GIA_TRI[t as usize].store(gia_tri, Ordering::Relaxed);
}

/// Makes a changed option visible right away.
/// Cho một tuỳ chọn vừa đổi có tác dụng ngay.
fn ap(ui: &CuaSo, t: TuyChon) {
    dat_thuoc_tinh(ui);
    let Some(bo) = crate::dieu_khien::bo_hien_tai() else { return };
    match t {
        // Read where they are used.
        // Đọc ngay tại chỗ dùng.
        TuyChon::BamMotLan | TuyChon::ThanhTrangThai | TuyChon::GoiYMuc | TuyChon::CoTrongGoiY | TuyChon::GoVaoOTim => {}
        TuyChon::NenLenCha | TuyChon::BamChamDoiTen | TuyChon::BatExplorer => {}
        TuyChon::TimKhongChiMuc | TuyChon::TimHeThong => {}
        // Tab titles; the panes' filters are synced at the start of `dong_bo` (src/xem_gd.rs).
        // Tên tab; bộ lọc của các ngăn được đồng bộ ở đầu `dong_bo` (src/xem_gd.rs).
        TuyChon::DuongDanDayDu | TuyChon::AnTepHeThong | TuyChon::TimNoiDung | TuyChon::XemTruocTaiLieu => bo.dong_bo(),
        TuyChon::MauNenMaHoa | TuyChon::BieuTuongTrenHinh => {
            bo.dat_lai_hang();
            bo.dong_bo();
        }
        TuyChon::AnOTrong | TuyChon::HienChuO => {
            ap_loi();
            bo.dung_lai_loi_tat();
            bo.tai_lai_cac_ngan();
        }
        TuyChon::HienMayNay | TuyChon::HienMang => bo.dung_lai_loi_tat(),
    }
}

/// "Restore defaults": every folder option back to its default.
/// "Khôi phục mặc định": mọi tuỳ chọn thư mục về mặc định.
pub fn ve_mac_dinh(ui: &CuaSo) {
    for m in &BANG {
        doi(ui, m.ma as i32, m.mac_dinh);
    }
}

/// Wires the switch list of the Settings page.
/// Nối danh sách công tắc của trang Cài đặt.
pub fn noi(ui: &CuaSo) {
    let yeu = ui.as_weak();
    ui.global::<GD>().on_doi_tuy_chon(move |ma, gia_tri| {
        if let Some(ui) = yeu.upgrade() {
            doi(&ui, ma, gia_tri);
        }
    });
}

/// Self-test step `tuy-chon:<key>=<co|khong>`; false when the key is unknown.
/// Bước tự thử `tuy-chon:<khoá>=<co|khong>`; false khi không có khoá đó.
pub fn doi_theo_khoa(ui: &CuaSo, khoa: &str, gia_tri: bool) -> bool {
    match BANG.iter().find(|m| m.khoa == khoa) {
        Some(m) => {
            doi(ui, m.ma as i32, gia_tri);
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn bang_dung_thu_tu_va_khoa_khong_trung() {
        for (i, m) in BANG.iter().enumerate() {
            assert_eq!(m.ma as usize, i, "dòng {i} của BANG lệch với TuyChon");
            assert!(!m.ten.0.is_empty() && !m.ten.1.is_empty() && !m.chu.0.is_empty() && !m.chu.1.is_empty());
            assert!(BANG.iter().filter(|k| k.khoa == m.khoa).count() == 1, "khoá {} bị trùng", m.khoa);
            assert!((0..=nhom::TIM).contains(&m.nhom));
        }
    }

    #[test]
    fn mac_dinh_giong_file_explorer() {
        // Same defaults as a fresh Windows 11 (Folder Options ▸ Restore Defaults).
        // Mặc định giống Windows 11 mới cài (Folder Options ▸ Restore Defaults).
        let bat_san = [
            TuyChon::ThanhTrangThai,
            TuyChon::AnTepHeThong,
            TuyChon::BieuTuongTrenHinh,
            TuyChon::GoiYMuc,
            TuyChon::CoTrongGoiY,
            TuyChon::XemTruocTaiLieu,
            TuyChon::AnOTrong,
            TuyChon::HienChuO,
            TuyChon::HienMayNay,
            TuyChon::HienMang,
            TuyChon::TimHeThong,
            // File Explorer renames on a second slow click. / File Explorer đổi tên khi bấm chậm lần hai.
            TuyChon::BamChamDoiTen,
            // Not a File Explorer option: on because it completes "Open folders with AI File Manager".
            // Không phải tuỳ chọn của File Explorer: bật vì nó làm trọn "Mở thư mục bằng Quản lý tệp".
            TuyChon::BatExplorer,
        ];
        for m in &BANG {
            assert_eq!(m.mac_dinh, bat_san.contains(&m.ma), "{}", m.khoa);
        }
    }
}
