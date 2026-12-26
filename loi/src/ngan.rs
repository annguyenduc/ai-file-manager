//! A list pane: open directory, history, entries, filter, sort,
//! selected row. The pane never reads the disk itself: it emits a `YeuCauLietKe`, the caller
//! runs the request (usually on a background thread) and hands back the `KetQuaLietKe` via `nhan`.
//! Một ngăn danh sách: thư mục đang mở, lịch sử, các mục, bộ lọc, sắp xếp,
//! hàng đang chọn. Ngăn không tự đọc đĩa: nó phát ra `YeuCauLietKe`, bên gọi
//! chạy yêu cầu (thường ở luồng nền) rồi trả `KetQuaLietKe` về qua `nhan`.

use crate::lich_su::LichSu;
use crate::liet_ke::{KetQuaLietKe, LoTim, YeuCauLietKe, YeuCauTim};
use crate::muc::{GiaTriThem, KhoaThem, MucTep};
use crate::sap_xep::{sap_xep, Cot, SapXep};
use crate::vi_tri_ao::{self, ViTriAo};
use crate::xem::{self, NhomTheo, XemThuMuc};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Maximum number of search results kept for display (the total match count is still counted fully).
/// Số kết quả tìm tối đa giữ để hiện (tổng số khớp vẫn được đếm đủ).
pub const GIOI_HAN_KET_QUA: usize = 5_000;

/// Search results kept whole for Back / Forward: this many searches per pane; older ones keep only
/// their text and are searched again.
/// Số lần tìm giữ nguyên kết quả cho Lùi / Tới ở mỗi ngăn; lần cũ hơn chỉ giữ câu tìm rồi tìm lại.
const GIU_LAN_TIM: usize = 6;

/// What to do when the user opens (double-click, Enter) a row.
/// Việc cần làm khi người dùng mở (nháy đúp, Enter) một hàng.
#[derive(Debug)]
pub enum HanhDongMo {
    /// A directory: the pane has moved into it, run this listing request.
    /// Là thư mục: ngăn đã chuyển vào, hãy chạy yêu cầu liệt kê này.
    VaoThuMuc(YeuCauLietKe),
    /// A file: open it with the operating system's default app.
    /// Là tệp: mở bằng ứng dụng mặc định của hệ điều hành.
    MoTep(PathBuf),
    /// Nothing to open (nothing selected, still loading).
    /// Không có gì để mở (chưa chọn, đang tải).
    KhongCo,
}

/// In-directory search state (search box in "Folder" mode): results replace
/// the directory's list while the search box has text.
/// Trạng thái tìm trong thư mục (ô tìm ở chế độ "Thư mục"): kết quả thay chỗ
/// danh sách của thư mục trong lúc ô tìm có chữ.
#[derive(Debug)]
struct TimNgan {
    /// The directory's list before searching, shown again as soon as the search box is cleared.
    /// Danh sách của thư mục trước khi tìm, để hiện lại ngay khi xoá ô tìm.
    muc_goc: Vec<MucTep>,
    /// `muc_goc` is a fully listed list (no error): top-level entries can be filtered from it.
    /// `muc_goc` là danh sách đã liệt kê xong (không lỗi): lọc được mục cấp đầu từ nó.
    co_goc: bool,
    dang_tim: bool,
    /// Number of matching entries directly in the directory (filtered from the existing list).
    /// Số mục ngay trong thư mục khớp (đã lọc từ danh sách sẵn có).
    so_cap_dau: usize,
    /// Total matches the search source has seen (not counting `so_cap_dau`).
    /// Tổng số mục khớp nguồn tìm đã thấy (không kể `so_cap_dau`).
    tong_nguon: usize,
    nguon: &'static str,
    /// Re-search (after a file command): the first batch replaces the list instead of appending,
    /// so the list does not flash empty.
    /// Tìm lại (sau một lệnh tệp): đợt đầu thay hẳn danh sách thay vì nối thêm,
    /// để danh sách không chớp trống.
    thay_lo_dau: bool,
    /// Come back to before it had finished: the search runs again and only adds what is missing, so
    /// the results already on screen stay in place.
    /// Trở lại khi lần tìm chưa xong: tìm lại và chỉ thêm mục còn thiếu, để các kết quả đang hiện
    /// đứng yên.
    bu: bool,
}

/// What a place in the history looked like when the user left it, for Back / Forward.
/// Một nơi trong lịch sử trông thế nào lúc người dùng rời đi, cho Lùi / Tới.
#[derive(Debug, Default)]
struct GhiNho {
    cuon: Option<f32>,
    /// Key of the focused entry, if it was selected.
    /// Khoá của mục đang trỏ, nếu nó được chọn.
    chon: Option<String>,
    tim: Option<Box<TimNho>>,
}

/// The search results left behind, with the view they were shown in.
/// Kết quả tìm lúc rời đi, kèm kiểu xem đang dùng.
#[derive(Debug)]
struct TimNho {
    loc: String,
    muc: Vec<MucTep>,
    tim: TimNgan,
    vung_chon: HashSet<String>,
    xem: XemThuMuc,
    nhom_dong: HashSet<String>,
}

/// A displayed group (when "Group by" is on): name, entry count (after filtering), whether
/// collapsed, position of the group's first entry in the displayed list.
/// Một nhóm đang hiện (khi bật "Nhóm theo"): tên, số mục (sau lọc), đang
/// thu gọn không, vị trí mục đầu của nhóm trong danh sách hiện.
#[derive(Debug, Clone, PartialEq)]
pub struct NhomHien {
    pub nhan: String,
    pub so: usize,
    pub dong: bool,
    /// Index (into `hien`) of the group's first entry; for a collapsed group, where it would be.
    /// Chỉ số (theo `hien`) của mục đầu nhóm; nhóm thu gọn thì là chỗ nó sẽ đứng.
    pub dau: usize,
}

/// A display row when grouping: a group header, or a run of consecutive entries
/// (one entry in row layouts; up to `so_cot` entries in grid layouts).
/// Một dòng hiển thị khi có nhóm: tiêu đề nhóm, hoặc một dãy mục liền nhau
/// (một mục với kiểu hàng; tới `so_cot` mục với kiểu lưới).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DongHien {
    Nhom(usize),
    Muc { dau: usize, so: usize },
}

#[derive(Debug)]
pub struct Ngan {
    ma: u64,
    lich_su: LichSu,
    /// All entries of the directory (or search results), sorted.
    /// Mọi mục của thư mục (hoặc kết quả tìm), đã sắp xếp.
    muc: Vec<MucTep>,
    /// Indices (into `muc`) of the entries displayed after filtering.
    /// Chỉ số (vào `muc`) của các mục đang hiện sau khi lọc.
    hien: Vec<u32>,
    sap_xep: SapXep,
    loc: String,
    /// Focused row (keyboard cursor, preview item, rename item), indexed by `hien`.
    /// Hàng đang trỏ (con trỏ bàn phím, mục xem trước, mục đổi tên), tính theo `hien`.
    chon: Option<usize>,
    /// Selection: keys (`MucTep::khoa_chon`) of the selected entries (survives
    /// sorting, filtering, reloading). Contains only displayed entries; an entry hidden by the filter
    /// is deselected automatically.
    /// Vùng chọn: khoá (`MucTep::khoa_chon`) các mục đang chọn (giữ được khi
    /// sắp xếp, lọc, tải lại). Chỉ gồm mục đang hiện; lọc mất mục nào thì mục
    /// đó tự bỏ chọn.
    vung_chon: HashSet<String>,
    /// Anchor row for Shift (click or arrow): the selection is the range from the anchor to the focused row.
    /// Hàng neo cho Shift (bấm hoặc mũi tên): vùng chọn là đoạn từ neo tới hàng trỏ.
    neo: Option<usize>,
    /// Key of the entry to select when the pending listing returns (used when going up to the
    /// parent directory: preselect the directory just left).
    /// Khoá mục sẽ được chọn khi lần liệt kê đang chờ trả về (dùng khi lên
    /// thư mục cha: chọn sẵn thư mục vừa rời).
    cho_chon: Option<String>,
    loi: Option<String>,
    dang_tai: bool,
    da_yeu_cau: bool,
    ms: Option<f64>,
    the_he: u64,
    hien_muc_an: bool,
    /// Protected operating system files (hidden + system) are shown along with hidden items
    /// (Folder Options ▸ "Hide protected operating system files" turned off).
    /// Tệp hệ thống được bảo vệ (ẩn + hệ thống) hiện cùng với mục ẩn
    /// (Folder Options ▸ đã tắt "Hide protected operating system files").
    hien_he_thong: bool,
    /// Search results may match by the file's text instead of its name (Folder Options ▸ Search ▸
    /// "Always search file names and contents"; the search source does the reading).
    /// Kết quả tìm có thể khớp nhờ chữ trong tệp thay vì tên (Folder Options ▸ Search ▸
    /// "Luôn tìm cả tên tệp và nội dung"; nguồn tìm lo việc đọc tệp).
    tim_noi_dung: bool,
    tim: Option<TimNgan>,
    /// Layout (`xem::kieu`), set by the UI from the directory's view mode.
    /// Bố cục (`xem::kieu`), do giao diện đặt theo kiểu xem của thư mục.
    kieu: u8,
    nhom: NhomTheo,
    /// Names of the groups the user has collapsed (cleared when moving to another directory).
    /// Tên các nhóm người dùng đã thu gọn (bỏ khi sang thư mục khác).
    nhom_dong: HashSet<String>,
    cac_nhom: Vec<NhomHien>,
    /// Sort criteria of the pending listing (the returned result is already sorted by it).
    /// Tiêu chí sắp xếp của lần liệt kê đang chờ (kết quả về đã sắp theo nó).
    sap_xep_yc: SapXep,
    /// Windows property values needed for sorting / grouping are still being read.
    /// Còn đang đọc giá trị thuộc tính Windows cần cho sắp xếp / nhóm.
    dang_nap: bool,
    /// Goes up every time the displayed list is rebuilt (listing arrived, refresh, filter, sort):
    /// tells "same folder, same count" apart from "nothing changed".
    /// Tăng mỗi lần danh sách đang hiện được dựng lại (kết quả liệt kê về, làm mới, lọc, sắp xếp):
    /// phân biệt "cùng thư mục, cùng số mục" với "không có gì đổi".
    lan_dung: u64,
    /// Places left behind, by position in `lich_su`.
    /// Các nơi đã rời, theo vị trí trong `lich_su`.
    nho: HashMap<usize, GhiNho>,
    /// Scroll position, as the (fractional) index of the item at the top of the view, so it still
    /// points at the same items after the window is resized. `None`: not reported yet.
    /// Vị trí cuộn, tính bằng chỉ số (có phần lẻ) của mục ở mép trên, nên đổi cỡ cửa sổ thì vẫn trỏ
    /// đúng các mục đó. `None`: giao diện chưa báo.
    cuon: Option<f32>,
    /// Goes up with every navigation: tells the UI to place the scroll again.
    /// Tăng mỗi lần điều hướng: báo giao diện đặt lại vị trí cuộn.
    luot: u64,
    /// An entry was asked to be shown: scroll to it rather than to `cuon`.
    /// Có mục được nhờ hiện: cuộn tới nó thay vì tới `cuon`.
    hien_chon: bool,
}

impl Ngan {
    pub fn moi(ma: u64, thu_muc: PathBuf) -> Self {
        Ngan {
            ma,
            lich_su: LichSu::moi(thu_muc),
            muc: Vec::new(),
            hien: Vec::new(),
            sap_xep: SapXep::default(),
            loc: String::new(),
            chon: None,
            vung_chon: HashSet::new(),
            neo: None,
            cho_chon: None,
            loi: None,
            dang_tai: false,
            da_yeu_cau: false,
            ms: None,
            the_he: 0,
            hien_muc_an: false,
            hien_he_thong: false,
            tim_noi_dung: false,
            tim: None,
            kieu: xem::kieu::CHI_TIET,
            nhom: NhomTheo::Khong,
            nhom_dong: HashSet::new(),
            cac_nhom: Vec::new(),
            sap_xep_yc: SapXep::default(),
            dang_nap: false,
            lan_dung: 0,
            nho: HashMap::new(),
            cuon: None,
            luot: 0,
            hien_chon: false,
        }
    }

    /// New pane keeping the back / forward sequence of `lich_su` (Duplicate tab).
    /// Ngăn mới giữ nguyên dãy lùi / tới của `lich_su` (Nhân đôi tab).
    pub fn moi_voi_lich_su(ma: u64, lich_su: LichSu) -> Self {
        Ngan { lich_su, ..Ngan::moi(ma, PathBuf::new()) }
    }

    /// Back / forward history of the pane.
    /// Lịch sử lùi / tới của ngăn.
    pub fn lich_su(&self) -> &LichSu {
        &self.lich_su
    }

    // ----- Reading state -----
    // ----- Đọc trạng thái -----

    pub fn ma(&self) -> u64 {
        self.ma
    }
    pub fn duong_dan(&self) -> &Path {
        self.lich_su.hien_tai()
    }
    /// Whether the pane is on Home or This PC.
    /// Ngăn đang ở Trang chủ hay Máy này.
    pub fn vi_tri_ao(&self) -> Option<ViTriAo> {
        vi_tri_ao::cua(self.duong_dan())
    }
    /// Name of the open directory; for a drive root it is the path itself ("C:\").
    /// Tên thư mục đang mở; với gốc ổ đĩa thì là chính đường dẫn ("C:\").
    pub fn tieu_de(&self) -> String {
        if let Some(ao) = self.vi_tri_ao() {
            return ao.ten().to_string();
        }
        let duong = self.duong_dan();
        if vi_tri_ao::la_thu_vien(duong) {
            return vi_tri_ao::ten_thu_vien(duong);
        }
        match duong.file_name() {
            Some(ten) => ten.to_string_lossy().into_owned(),
            None => duong.to_string_lossy().into_owned(),
        }
    }
    /// Parent directory name shown dimmed before the name at the top of the pane; blank at the root.
    /// Tên thư mục cha để hiện mờ trước tên ở đầu ngăn; trống nếu đang ở gốc.
    pub fn ten_cha(&self) -> String {
        if self.vi_tri_ao().is_some() {
            return String::new();
        }
        if vi_tri_ao::la_thu_vien(self.duong_dan()) {
            return ViTriAo::ThuVien.ten().to_string();
        }
        if vi_tri_ao::la_goc_thiet_bi(self.duong_dan()) {
            return ViTriAo::MayNay.ten().to_string();
        }
        let Some(cha) = self.duong_dan().parent() else { return String::new() };
        match cha.file_name() {
            Some(ten) => ten.to_string_lossy().into_owned(),
            None => cha.to_string_lossy().trim_end_matches('\\').to_string(),
        }
    }
    /// The last path segments to show in the address box when not typing, e.g.
    /// ["…", "Dự án", "Bản vẽ"]. With more than `toi_da` segments the leading part is replaced
    /// by an ellipsis.
    /// Các mảnh cuối của đường dẫn để hiện ở ô địa chỉ khi không gõ, ví dụ
    /// ["…", "Dự án", "Bản vẽ"]. Nhiều hơn `toi_da` mảnh thì thay phần đầu
    /// bằng dấu ba chấm.
    pub fn manh_duong_dan(&self, toi_da: usize) -> Vec<String> {
        if let Some(ao) = self.vi_tri_ao() {
            return vec![ao.ten().to_string()];
        }
        if vi_tri_ao::la_thu_vien(self.duong_dan()) {
            return vec![ViTriAo::ThuVien.ten().to_string(), vi_tri_ao::ten_thu_vien(self.duong_dan())];
        }
        let tat_ca: Vec<String> = if let Some(m) = vi_tri_ao::manh_thiet_bi(self.duong_dan()) { m } else { self
            .duong_dan()
            .components()
            .filter_map(|m| match m {
                std::path::Component::Prefix(o) => Some(o.as_os_str().to_string_lossy().into_owned()),
                std::path::Component::Normal(ten) => Some(ten.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect() };
        if tat_ca.len() <= toi_da {
            return tat_ca;
        }
        let mut manh = vec!["…".to_string()];
        manh.extend_from_slice(&tat_ca[tat_ca.len() - toi_da..]);
        manh
    }
    pub fn co_the_lui(&self) -> bool {
        self.lich_su.co_the_lui()
    }
    pub fn co_the_toi(&self) -> bool {
        self.lich_su.co_the_toi()
    }
    /// Whether going up is possible: a drive root goes up to This PC; Home and This PC cannot.
    /// Lên được không: gốc ổ đĩa lên Máy này; Trang chủ, Máy này thì không.
    pub fn co_the_len(&self) -> bool {
        if self.vi_tri_ao().is_some() {
            return false;
        }
        vi_tri_ao::la_goc_o(self.duong_dan()) || self.duong_dan().parent().is_some()
    }
    pub fn sap_xep(&self) -> SapXep {
        self.sap_xep
    }
    pub fn loc(&self) -> &str {
        &self.loc
    }
    pub fn loi(&self) -> Option<&str> {
        self.loi.as_deref()
    }
    pub fn dang_tai(&self) -> bool {
        self.dang_tai
    }
    pub fn da_yeu_cau(&self) -> bool {
        self.da_yeu_cau
    }
    /// How many times the displayed list was rebuilt (see the field).
    /// Số lần danh sách đang hiện được dựng lại (xem trường cùng tên).
    pub fn lan_dung(&self) -> u64 {
        self.lan_dung
    }
    /// Identifies this visit of this pane; the UI places the scroll whenever it changes.
    /// Định danh lần ghé này của ngăn này; đổi thì giao diện đặt lại vị trí cuộn.
    pub fn noi(&self) -> String {
        format!("{}|{}|{}", self.ma, self.luot, self.duong_dan().to_string_lossy())
    }
    /// Where to scroll to (see the field); `None`: the top, or the selected entry.
    /// Cần cuộn tới đâu (xem trường cùng tên); `None`: đầu danh sách, hoặc mục đang chọn.
    pub fn cuon_ve(&self) -> Option<f32> {
        self.cuon.filter(|_| !self.hien_chon)
    }
    /// The UI reports the scroll position of visit `noi` (a late report of another visit is ignored).
    /// Giao diện báo vị trí cuộn của lần ghé `noi` (báo muộn của lần ghé khác thì bỏ).
    pub fn dat_cuon(&mut self, noi: &str, cuon: f32) {
        if self.noi() == noi {
            self.cuon = Some(cuon.max(0.0));
            self.hien_chon = false;
        }
    }
    /// Listing plus sorting time of the latest run, in milliseconds.
    /// Thời gian liệt kê cộng sắp xếp của lần gần nhất, mili giây.
    pub fn ms(&self) -> Option<f64> {
        self.ms
    }
    /// The pane is showing in-directory search results (search box has text, "Folder" mode).
    /// Ngăn đang hiện kết quả tìm trong thư mục (ô tìm có chữ, chế độ "Thư mục").
    pub fn dang_o_tim(&self) -> bool {
        self.tim.is_some()
    }
    /// The search source is still running.
    /// Nguồn tìm còn đang chạy.
    pub fn dang_tim(&self) -> bool {
        self.tim.as_ref().is_some_and(|t| t.dang_tim)
    }
    /// Total matches seen (including those over the cap that are not shown).
    /// Tổng số mục khớp đã thấy (kể cả phần quá trần không hiện).
    pub fn tong_ket_qua(&self) -> usize {
        self.tim.as_ref().map_or(0, |t| t.so_cap_dau + t.tong_nguon)
    }
    /// Search source used ("chỉ mục nhanh", "chỉ mục", "duyệt thư mục"); blank when none yet.
    /// Nguồn tìm đã dùng ("chỉ mục nhanh", "chỉ mục", "duyệt thư mục"); trống khi chưa có.
    pub fn nguon_tim(&self) -> &'static str {
        self.tim.as_ref().map_or("", |t| t.nguon)
    }
    /// Number of displayed entries (after filtering).
    /// Số mục đang hiện (sau khi lọc).
    pub fn so_hien(&self) -> usize {
        self.hien.len()
    }
    /// Total entries that could be displayed without the name filter.
    /// Tổng số mục có thể hiện khi không lọc theo tên.
    pub fn so_tat_ca(&self) -> usize {
        self.muc.iter().filter(|m| self.duoc_hien(m)).count()
    }
    /// Hidden entries are shown only with "Hidden items" on; protected system files (hidden +
    /// system) stay hidden even then, like File Explorer's default, unless `hien_he_thong`.
    /// Mục ẩn chỉ hiện khi bật "Mục ẩn"; tệp hệ thống được bảo vệ (ẩn + hệ thống) khi đó
    /// vẫn giấu, như mặc định của File Explorer, trừ khi `hien_he_thong`.
    fn duoc_hien(&self, m: &MucTep) -> bool {
        !m.an || (self.hien_muc_an && (self.hien_he_thong || !m.la_he_thong_an()))
    }
    /// Number of entries after filtering, including those in collapsed groups (status bar).
    /// Số mục sau lọc, kể cả mục trong nhóm đang thu gọn (thanh trạng thái).
    pub fn so_sau_loc(&self) -> usize {
        if self.cac_nhom.is_empty() {
            self.hien.len()
        } else {
            self.cac_nhom.iter().map(|n| n.so).sum()
        }
    }
    pub fn hien_an(&self) -> bool {
        self.hien_muc_an
    }
    /// Toggle showing hidden items (View ▸ Show ▸ Hidden items). Keeps the selection by name.
    /// Bật / tắt hiện mục ẩn (View ▸ Show ▸ Hidden items). Giữ vùng chọn theo tên.
    pub fn dat_hien_an(&mut self, bat: bool) {
        if self.hien_muc_an == bat {
            return;
        }
        self.hien_muc_an = bat;
        let ten_tro = self.ten_tro();
        self.dung_lai_hien(ten_tro);
    }
    pub fn hien_he_thong(&self) -> bool {
        self.hien_he_thong
    }
    /// Show / hide protected operating system files among the hidden items (Folder Options ▸ View).
    /// Keeps the selection by name.
    /// Hiện / giấu tệp hệ thống được bảo vệ trong số các mục ẩn (Folder Options ▸ View).
    /// Giữ vùng chọn theo tên.
    pub fn dat_hien_he_thong(&mut self, bat: bool) {
        if self.hien_he_thong == bat {
            return;
        }
        self.hien_he_thong = bat;
        let ten_tro = self.ten_tro();
        self.dung_lai_hien(ten_tro);
    }
    pub fn tim_noi_dung(&self) -> bool {
        self.tim_noi_dung
    }
    /// Searches started from now on also accept files matched by their text (see the field).
    /// Các lần tìm từ giờ nhận cả tệp khớp nhờ chữ bên trong (xem trường cùng tên).
    pub fn dat_tim_noi_dung(&mut self, bat: bool) {
        self.tim_noi_dung = bat;
    }
    pub fn kieu_xem(&self) -> u8 {
        self.kieu
    }
    pub fn dat_kieu_xem(&mut self, kieu: u8) {
        self.kieu = kieu.min(xem::kieu::SO_KIEU - 1);
    }
    pub fn nhom(&self) -> NhomTheo {
        self.nhom
    }
    /// Group by. Changing the grouping expands every group again.
    /// Nhóm theo (Group by). Đổi cách nhóm thì mở lại mọi nhóm.
    pub fn dat_nhom(&mut self, nhom: NhomTheo) {
        if self.nhom == nhom {
            return;
        }
        self.nhom = nhom;
        self.nhom_dong.clear();
        let ten_tro = self.ten_tro();
        self.dung_lai_hien(ten_tro);
    }
    /// The displayed groups (empty when not grouping).
    /// Các nhóm đang hiện (rỗng khi không nhóm).
    pub fn cac_nhom(&self) -> &[NhomHien] {
        &self.cac_nhom
    }
    /// Collapse / expand a group. Entries of a collapsed group leave the selection.
    /// Thu gọn / mở một nhóm. Mục của nhóm thu gọn rời vùng chọn.
    pub fn bat_tat_nhom(&mut self, i: usize) {
        let Some(n) = self.cac_nhom.get(i) else { return };
        if !self.nhom_dong.remove(&n.nhan) {
            self.nhom_dong.insert(n.nhan.clone());
        }
        let ten_tro = self.ten_tro();
        self.dung_lai_hien(ten_tro);
    }
    /// Current view mode (to remember per directory).
    /// Kiểu xem hiện tại (để nhớ theo thư mục).
    pub fn xem(&self) -> XemThuMuc {
        XemThuMuc { kieu: self.kieu, sap_xep: self.sap_xep, nhom: self.nhom }
    }
    /// Apply the directory's view mode (remembered from last time, or the default): re-sort
    /// the current data right away. Home and This PC keep their own order.
    /// Áp kiểu xem của thư mục (nhớ từ lần trước, hoặc mặc định): sắp lại
    /// ngay trên dữ liệu đang có. Trang chủ, Máy này giữ thứ tự riêng.
    pub fn ap_xem(&mut self, x: XemThuMuc) {
        self.dat_kieu_xem(x.kieu);
        if self.thu_tu_co_dinh() {
            return;
        }
        let ten_tro = self.ten_tro();
        if self.sap_xep != x.sap_xep {
            self.sap_xep = x.sap_xep;
            sap_xep(&mut self.muc, self.sap_xep);
        }
        if self.nhom != x.nhom {
            self.nhom = x.nhom;
            self.nhom_dong.clear();
        }
        self.dung_lai_hien(ten_tro);
    }
    /// Focused row (may be outside the selection after a Ctrl+click deselect).
    /// Hàng đang trỏ (có thể không nằm trong vùng chọn sau Ctrl+bấm bỏ chọn).
    pub fn chon(&self) -> Option<usize> {
        self.chon
    }
    pub fn muc_hien(&self, hang: usize) -> Option<&MucTep> {
        self.hien.get(hang).map(|i| &self.muc[*i as usize])
    }
    /// The focused entry, if it is in the selection.
    /// Mục đang trỏ, nếu nó nằm trong vùng chọn.
    pub fn muc_chon(&self) -> Option<&MucTep> {
        self.chon.filter(|h| self.dang_chon(*h)).and_then(|hang| self.muc_hien(hang))
    }
    /// Number of selected entries.
    /// Số mục đang chọn.
    pub fn so_chon(&self) -> usize {
        self.vung_chon.len()
    }
    /// Whether this row is in the selection.
    /// Hàng này có nằm trong vùng chọn không.
    pub fn dang_chon(&self, hang: usize) -> bool {
        !self.vung_chon.is_empty() && self.muc_hien(hang).is_some_and(|m| self.vung_chon.contains(m.khoa_chon().as_ref()))
    }
    /// Selected rows, in display order.
    /// Các hàng đang chọn, theo thứ tự đang hiện.
    pub fn cac_hang_chon(&self) -> Vec<usize> {
        if self.vung_chon.is_empty() {
            return Vec::new();
        }
        (0..self.hien.len()).filter(|h| self.dang_chon(*h)).collect()
    }
    /// Selected entries, in display order.
    /// Các mục đang chọn, theo thứ tự đang hiện.
    pub fn cac_muc_chon(&self) -> Vec<&MucTep> {
        self.cac_hang_chon().into_iter().filter_map(|h| self.muc_hien(h)).collect()
    }
    /// Full path of an entry of the pane (search results and virtual-page entries
    /// have their own path). Empty: display-only entry.
    /// Đường dẫn đầy đủ của một mục của ngăn (kết quả tìm, mục của trang ảo
    /// có đường dẫn riêng). Rỗng: mục chỉ để hiện.
    pub fn duong_muc(&self, muc: &MucTep) -> PathBuf {
        match &muc.phu {
            Some(p) => p.duong.clone(),
            None => self.duong_dan().join(&muc.ten),
        }
    }
    /// Directory containing an entry of the pane.
    /// Thư mục chứa một mục của ngăn.
    pub fn thu_muc_cua(&self, muc: &MucTep) -> PathBuf {
        match &muc.phu {
            Some(p) => p.duong.parent().map(Path::to_path_buf).unwrap_or_default(),
            None => self.duong_dan().to_path_buf(),
        }
    }
    /// A virtual page that keeps Windows' order (Home, This PC, Settings): no sorting or grouping.
    /// The Recycle Bin is sorted and grouped like a folder.
    /// Trang ảo giữ thứ tự của Windows (Trang chủ, Máy này, Cài đặt): không sắp xếp, không nhóm.
    /// Thùng rác sắp xếp, nhóm như một thư mục.
    pub fn thu_tu_co_dinh(&self) -> bool {
        !matches!(self.vi_tri_ao(), None | Some(ViTriAo::ThungRac) | Some(ViTriAo::Mang) | Some(ViTriAo::ThuVien))
    }

    /// The displayed list is the real list of the open directory (not
    /// search results, not a virtual page): new, paste and rules are available.
    /// Danh sách đang hiện là danh sách thật của thư mục đang mở (không phải
    /// kết quả tìm, không phải trang ảo): tạo mới, dán, quy tắc làm được.
    pub fn la_thu_muc_that(&self) -> bool {
        // A network computer (its shared folders) and a library (its folders merged) are not a
        // folder either.
        // Một máy trong mạng (các thư mục chia sẻ của nó) và một thư viện (các thư mục của nó gộp
        // lại) cũng không phải thư mục.
        // The top of a phone only holds its storages. / Cấp đầu của điện thoại chỉ chứa các bộ nhớ.
        self.tim.is_none()
            && self.vi_tri_ao().is_none()
            && !vi_tri_ao::la_may_chu(self.duong_dan())
            && !vi_tri_ao::la_thu_vien(self.duong_dan())
            && !vi_tri_ao::la_goc_thiet_bi(self.duong_dan())
    }

    // ----- Navigation (each function returns the listing request to run) -----
    // ----- Điều hướng (mỗi hàm trả về yêu cầu liệt kê cần chạy) -----

    /// Reload the open directory; when searching, search again (old results kept until the first batch).
    /// Tải lại thư mục đang mở; đang tìm thì tìm lại (kết quả cũ giữ tới đợt đầu).
    pub fn tai_lai(&mut self) -> YeuCauLietKe {
        self.the_he += 1;
        self.da_yeu_cau = true;
        self.sap_xep_yc = self.sap_xep;
        let tim = match &mut self.tim {
            Some(t) => {
                t.dang_tim = true;
                t.thay_lo_dau = true;
                t.bu = false;
                t.so_cap_dau = 0;
                t.tong_nguon = 0;
                Some(YeuCauTim { truy_van: self.loc.trim().to_string(), bo_cap_dau: false, hien_an: self.hien_muc_an })
            }
            None => {
                self.dang_tai = true;
                None
            }
        };
        YeuCauLietKe { ma_ngan: self.ma, the_he: self.the_he, duong_dan: self.duong_dan().to_path_buf(), sap_xep: self.sap_xep, tim }
    }

    /// Quiet refresh when the directory changes externally (directory watching): no
    /// "Listing" message, keeps the list, selection and focused row until the result
    /// arrives. `None` while searching, loading, or on Home / This PC.
    /// Làm mới lặng lẽ khi thư mục đổi từ bên ngoài (theo dõi thư mục): không
    /// báo "Đang liệt kê", giữ danh sách, vùng chọn và hàng trỏ tới khi kết quả
    /// về. `None` khi đang tìm, đang tải, hoặc ở Trang chủ / Máy này.
    pub fn lam_moi_ngam(&mut self) -> Option<YeuCauLietKe> {
        if self.tim.is_some() || self.dang_tai || self.vi_tri_ao().is_some() {
            return None;
        }
        let yc = self.tai_lai();
        self.dang_tai = false;
        Some(yc)
    }

    /// Move to a new directory: clear the old directory's filter, search results and selection.
    /// Sang thư mục mới: xoá bộ lọc, kết quả tìm và vùng chọn của thư mục cũ.
    fn doi_thu_muc(&mut self) -> YeuCauLietKe {
        self.nhom_dong.clear();
        self.loc.clear();
        self.tim = None;
        self.chon = None;
        self.neo = None;
        self.vung_chon.clear();
        self.cho_chon = None;
        self.cuon = None;
        self.hien_chon = false;
        self.luot += 1;
        self.tai_lai()
    }

    /// Remembers the place being left: search, scroll position, selection.
    /// Ghi nhớ nơi sắp rời: câu tìm cùng kết quả, vị trí cuộn, mục chọn.
    fn ghi_nho(&mut self) {
        let chon = self.chon.filter(|h| self.dang_chon(*h)).and_then(|_| self.ten_tro());
        // The rows stay on screen until the next listing arrives, so `muc` is copied, not taken.
        // Các hàng còn hiện tới khi có danh sách mới, nên `muc` được chép chứ không lấy đi.
        let tim = self.tim.take().map(|tim| {
            Box::new(TimNho {
                loc: self.loc.clone(),
                muc: self.muc.clone(),
                tim,
                vung_chon: self.vung_chon.clone(),
                xem: self.xem(),
                nhom_dong: self.nhom_dong.clone(),
            })
        });
        let day = self.lich_su.vi_tri();
        self.nho.insert(day, GhiNho { cuon: self.cuon, chon, tim });
        // Too many results held: the search farthest from here keeps only its text.
        // Giữ quá nhiều kết quả: lần tìm xa chỗ này nhất chỉ còn giữ câu tìm.
        let du = |n: &GhiNho| n.tim.as_ref().is_some_and(|t| !t.muc.is_empty() || !t.tim.muc_goc.is_empty());
        if self.nho.values().filter(|n| du(n)).count() > GIU_LAN_TIM {
            let xa = self.nho.iter().filter(|(_, n)| du(n)).map(|(v, _)| *v).max_by_key(|v| v.abs_diff(day));
            if let Some(t) = xa.and_then(|v| self.nho.get_mut(&v)).and_then(|n| n.tim.as_mut()) {
                t.muc = Vec::new();
                t.tim.muc_goc = Vec::new();
                t.tim.co_goc = false;
                t.tim.dang_tim = true;
            }
        }
    }

    /// Arrived somewhere through Back / Forward: puts back what `ghi_nho` kept. `None`: the search
    /// results are complete, nothing needs to run.
    /// Vừa tới một nơi bằng Lùi / Tới: đặt lại những gì `ghi_nho` đã giữ. `None`: kết quả tìm đã đủ,
    /// không cần chạy gì.
    fn tro_lai(&mut self) -> Option<YeuCauLietKe> {
        let nho = self.nho.remove(&self.lich_su.vi_tri()).unwrap_or_default();
        let yeu_cau = self.doi_thu_muc();
        self.cuon = nho.cuon;
        let Some(t) = nho.tim else {
            self.cho_chon = nho.chon;
            return Some(yeu_cau);
        };
        self.dang_tai = false;
        self.loi = None;
        self.loc = t.loc;
        self.muc = t.muc;
        self.vung_chon = t.vung_chon;
        self.nhom_dong = t.nhom_dong;
        (self.kieu, self.sap_xep, self.nhom) = (t.xem.kieu, t.xem.sap_xep, t.xem.nhom);
        let do_dang = t.tim.dang_tim;
        self.tim = Some(t.tim);
        self.dung_lai_hien(nho.chon);
        if !do_dang {
            return None;
        }
        let yeu_cau = self.tai_lai();
        if let Some(t) = &mut self.tim {
            t.thay_lo_dau = false;
            t.bu = true;
        }
        Some(yeu_cau)
    }

    pub fn di_toi(&mut self, thu_muc: PathBuf) -> YeuCauLietKe {
        self.ghi_nho();
        let cu = self.lich_su.vi_tri();
        self.lich_su.ghe(thu_muc);
        // The "forward" branch is gone, and what was remembered of it.
        // Nhánh "tới" đã bỏ, phần ghi nhớ của nó cũng vậy.
        self.nho.retain(|v, _| *v <= cu);
        self.doi_thu_muc()
    }

    /// Go to a directory and preselect entry `ten` once listing finishes (opening a whole-PC
    /// search result, "Open file location": go to the containing directory, the file is selected).
    /// Đi tới thư mục và chọn sẵn mục `ten` khi liệt kê xong (mở một kết quả
    /// tìm cả máy, "Mở vị trí tệp": tới thư mục chứa tệp, tệp được chọn).
    pub fn di_toi_chon(&mut self, thu_muc: PathBuf, ten: String) -> YeuCauLietKe {
        let yeu_cau = self.di_toi(thu_muc);
        self.cho_chon = Some(ten);
        yeu_cau
    }

    /// Go to the path the user typed in the address box. Returns `None` if the box is empty.
    /// Đi tới đường dẫn người dùng gõ ở ô địa chỉ. Trả `None` nếu ô trống.
    pub fn di_toi_van_ban(&mut self, van_ban: &str) -> Option<YeuCauLietKe> {
        if let Some(ao) = vi_tri_ao::nhan_dien(van_ban) {
            return Some(self.di_toi(ao.duong()));
        }
        if let Some(d) = vi_tri_ao::doc_chu_thiet_bi(van_ban) {
            return Some(self.di_toi(d));
        }
        let duong = chuan_hoa_duong_dan(van_ban)?;
        // Relative path ("con\chau") resolved from the open directory (not available on virtual pages).
        // Đường dẫn tương đối ("con\chau") tính từ thư mục đang mở (trang ảo thì không có).
        let duong = if duong.is_absolute() {
            duong
        } else if self.vi_tri_ao().is_some() {
            return None;
        } else {
            self.duong_dan().join(duong)
        };
        Some(self.di_toi(rut_gon_cham(&duong)))
    }

    /// Back. The place looks as it was left: search results, scroll position, selected entry.
    /// `None`: nowhere to go back to, or finished search results were put back (nothing to run).
    /// Lùi. Nơi đó hiện lại như lúc rời: kết quả tìm, vị trí cuộn, mục chọn.
    /// `None`: không còn chỗ để lùi, hoặc đã đặt lại kết quả của lần tìm đã xong (không cần chạy gì).
    pub fn lui(&mut self) -> Option<YeuCauLietKe> {
        if !self.co_the_lui() {
            return None;
        }
        self.ghi_nho();
        self.lich_su.lui();
        self.tro_lai()
    }

    /// Forward, same as [`Self::lui`].
    /// Tới, như [`Self::lui`].
    pub fn toi(&mut self) -> Option<YeuCauLietKe> {
        if !self.co_the_toi() {
            return None;
        }
        self.ghi_nho();
        self.lich_su.toi();
        self.tro_lai()
    }

    /// Go up to the parent directory; after loading, the directory just left is selected. A drive
    /// root goes up to This PC (the drive just left is selected).
    /// Lên thư mục cha; sau khi tải xong, thư mục vừa rời sẽ được chọn. Gốc ổ
    /// đĩa thì lên Máy này (ổ vừa rời được chọn).
    pub fn len(&mut self) -> Option<YeuCauLietKe> {
        if self.vi_tri_ao().is_some() {
            return None;
        }
        if vi_tri_ao::la_goc_o(self.duong_dan()) {
            let o = self.duong_dan().to_string_lossy().to_uppercase();
            let yeu_cau = self.di_toi(ViTriAo::MayNay.duong());
            self.cho_chon = Some(o);
            return Some(yeu_cau);
        }
        // A phone goes up to This PC, itself selected (items there are selected by their path).
        // Điện thoại lên Máy này, chọn sẵn chính nó (mục ở đó chọn theo đường dẫn).
        if vi_tri_ao::la_goc_thiet_bi(self.duong_dan()) {
            let khoa = self.duong_dan().to_string_lossy().into_owned();
            let yeu_cau = self.di_toi(ViTriAo::MayNay.duong());
            self.cho_chon = Some(khoa);
            return Some(yeu_cau);
        }
        // Network: a shared folder's root goes up to its computer, a computer to Network (like Explorer).
        // Mạng: gốc thư mục chia sẻ lên máy của nó, máy lên trang Mạng (như Explorer).
        if vi_tri_ao::la_may_chu(self.duong_dan()) {
            // Network page items are selected by their path `\\name` (`MucTep::khoa_chon`).
            // Mục của trang Mạng chọn theo đường dẫn `\\tên` (`MucTep::khoa_chon`).
            let may = format!(r"\\{}", self.duong_dan().to_string_lossy().trim_matches('\\'));
            let yeu_cau = self.di_toi(ViTriAo::Mang.duong());
            self.cho_chon = Some(may);
            return Some(yeu_cau);
        }
        // A library goes up to the Libraries page (like File Explorer), itself selected.
        // Thư viện lên trang Thư viện (như Explorer), chọn sẵn chính nó.
        if vi_tri_ao::la_thu_vien(self.duong_dan()) {
            // Items of the Libraries page are selected by their path (`MucTep::khoa_chon`).
            // Mục của trang Thư viện chọn theo đường dẫn (`MucTep::khoa_chon`).
            let khoa = self.duong_dan().to_string_lossy().into_owned();
            let yeu_cau = self.di_toi(ViTriAo::ThuVien.duong());
            self.cho_chon = Some(khoa);
            return Some(yeu_cau);
        }
        if let Some(may) = vi_tri_ao::may_cua_goc_chia_se(self.duong_dan()) {
            let chia_se = self.duong_dan().to_string_lossy().trim_end_matches('\\').rsplit('\\').next().map(str::to_string);
            let yeu_cau = self.di_toi(may);
            self.cho_chon = chia_se;
            return Some(yeu_cau);
        }
        let cha = self.duong_dan().parent()?.to_path_buf();
        let vua_roi = self.duong_dan().file_name().map(|t| t.to_string_lossy().into_owned());
        let yeu_cau = self.di_toi(cha);
        self.cho_chon = vua_roi;
        Some(yeu_cau)
    }

    /// Receive a listing result. Returns `false` if the result is stale (the user has
    /// navigated elsewhere while waiting) and it was ignored.
    /// Nhận kết quả liệt kê. Trả `false` nếu kết quả đã cũ (người dùng đã
    /// đi chỗ khác trong lúc chờ) và bị bỏ qua.
    pub fn nhan(&mut self, ket_qua: KetQuaLietKe) -> bool {
        if ket_qua.ma_ngan != self.ma || ket_qua.the_he != self.the_he || self.tim.is_some() {
            return false;
        }
        self.dang_tai = false;
        self.ms = Some(ket_qua.ms);
        // Waiting to select an entry (just created, just renamed, going up to the parent): only that entry is selected.
        // Chờ chọn một mục (vừa tạo, vừa đổi tên, lên thư mục cha): chỉ mục đó được chọn.
        let cho = self.cho_chon.take();
        let ten_tro = self.ten_tro();
        match ket_qua.ket_qua {
            Ok(mut muc) => {
                // The directory's view mode changed the sort order after the request was sent: re-sort.
                // Kiểu xem của thư mục đổi cách sắp sau khi đã gửi yêu cầu: sắp lại.
                if (self.sap_xep != self.sap_xep_yc && self.vi_tri_ao().is_none()) || (self.vi_tri_ao().is_some() && !self.thu_tu_co_dinh()) {
                    sap_xep(&mut muc, self.sap_xep);
                }
                self.muc = muc;
                self.loi = None;
            }
            Err(loi) => {
                self.muc = Vec::new();
                self.loi = Some(loi.to_string());
            }
        }
        let cho = cho.map(|c| self.khoa_tu(c));
        if let Some(khoa) = &cho {
            self.vung_chon = HashSet::from([khoa.clone()]);
        }
        self.dung_lai_hien(cho.or(ten_tro));
        true
    }

    // ----- In-directory search -----
    // ----- Tìm trong thư mục -----

    /// The search box ("Folder" mode) text changed. With text: search the open directory and
    /// all subdirectories; entries directly in the directory show at once (filtered from the existing
    /// list), deeper entries follow in batches (returns the search request to run).
    /// All text cleared: back to the directory's list (returns a re-listing request).
    /// On Home and This PC: only filter the displayed list.
    /// Ô tìm (chế độ "Thư mục") đổi chữ. Có chữ: tìm trong thư mục đang mở và
    /// mọi thư mục con; mục ngay trong thư mục hiện ngay (lọc từ danh sách
    /// sẵn có), mục sâu hơn về sau theo từng đợt (trả yêu cầu tìm cần chạy).
    /// Xoá hết chữ: về lại danh sách của thư mục (trả yêu cầu liệt kê lại).
    /// Ở Trang chủ, Máy này: chỉ lọc danh sách đang hiện.
    pub fn dat_tim(&mut self, van_ban: &str) -> Option<YeuCauLietKe> {
        // On a phone too: walking its subfolders over the cable would take minutes.
        // Trên điện thoại cũng vậy: duyệt hết thư mục con qua dây cáp mất nhiều phút.
        if self.vi_tri_ao().is_some() || vi_tri_ao::la_thiet_bi(self.duong_dan()) {
            self.dat_loc(van_ban);
            return None;
        }
        let truy_van = van_ban.trim();
        if truy_van.is_empty() {
            let tim = self.tim.take()?;
            let ten_tro = self.ten_tro();
            self.loc.clear();
            self.muc = tim.muc_goc;
            self.dung_lai_hien(ten_tro);
            return Some(self.tai_lai());
        }
        if self.tim.as_ref().is_some_and(|_| self.loc.trim() == truy_van) {
            self.loc = van_ban.to_string();
            return None;
        }
        let ten_tro = self.ten_tro();
        // The directory's real list (kept so it can be shown immediately when the search box is cleared).
        // Danh sách thật của thư mục (giữ lại để hiện ngay khi xoá ô tìm).
        let (muc_goc, co_ds) = match self.tim.take() {
            Some(t) => (t.muc_goc, t.co_goc),
            None => (std::mem::take(&mut self.muc), !self.dang_tai && self.loi.is_none()),
        };
        // The search text may include filters (ext:, kind:, size:, date:...; truy_van.rs).
        // Câu tìm có thể kèm bộ lọc (ext:, kind:, size:, date:...; truy_van.rs).
        let tv = crate::truy_van::TruyVan::phan_tich(truy_van);
        // `content:` needs each file read: the search reads the top level too (nothing shown at once).
        // `content:` phải đọc từng tệp: cuộc tìm đọc cả cấp đầu (không hiện gì ngay).
        let co_ds_loc = co_ds && tv.noi_dung.is_empty();
        self.muc = if co_ds_loc { muc_goc.iter().filter(|m| tv.khop(m)).cloned().collect() } else { Vec::new() };
        let so_cap_dau = self.muc.iter().filter(|m| self.duoc_hien(m)).count();
        self.loc = van_ban.to_string();
        self.the_he += 1;
        self.dang_tai = false;
        self.loi = None;
        self.tim = Some(TimNgan { muc_goc, co_goc: co_ds, dang_tim: true, so_cap_dau, tong_nguon: 0, nguon: "", thay_lo_dau: false, bu: false });
        self.dung_lai_hien(ten_tro);
        Some(YeuCauLietKe {
            ma_ngan: self.ma,
            the_he: self.the_he,
            duong_dan: self.duong_dan().to_path_buf(),
            sap_xep: self.sap_xep,
            tim: Some(YeuCauTim { truy_van: truy_van.to_string(), bo_cap_dau: co_ds_loc, hien_an: self.hien_muc_an }),
        })
    }

    /// Receive one batch of search results. Returns `false` if the batch is stale (the search text changed,
    /// the directory was left) so the caller stops that search source.
    /// Nhận một đợt kết quả tìm. Trả `false` nếu đợt đã cũ (câu tìm đã đổi,
    /// đã rời thư mục) để bên gọi dừng nguồn tìm đó.
    pub fn nhan_lo(&mut self, lo: LoTim) -> bool {
        if lo.ma_ngan != self.ma || lo.the_he != self.the_he {
            return false;
        }
        let Some(tim) = self.tim.as_mut() else { return false };
        let ten_tro = self.chon.and_then(|h| self.hien.get(h)).map(|i| self.muc[*i as usize].khoa_chon().into_owned());
        if tim.thay_lo_dau {
            tim.thay_lo_dau = false;
            self.muc.clear();
        }
        tim.tong_nguon = lo.tong_so;
        tim.nguon = lo.nguon;
        if lo.xong {
            tim.dang_tim = false;
        }
        let bu = tim.bu;
        let mut them = lo.muc;
        if bu {
            let co: HashSet<PathBuf> = self.muc.iter().map(|m| self.duong_muc(m)).collect();
            them.retain(|m| !co.contains(&self.duong_muc(m)));
        }
        let con_cho = GIOI_HAN_KET_QUA.saturating_sub(self.muc.len());
        self.muc.extend(them.into_iter().take(con_cho));
        sap_xep(&mut self.muc, self.sap_xep);
        self.dung_lai_hien(ten_tro);
        true
    }

    // ----- Filtering, sorting, selection -----
    // ----- Lọc, sắp xếp, chọn -----

    /// Key of the focused entry (whether or not it is in the selection).
    /// Khoá mục đang trỏ (dù có trong vùng chọn hay không).
    fn ten_tro(&self) -> Option<String> {
        self.chon.and_then(|h| self.muc_hien(h)).map(|m| m.khoa_chon().into_owned())
    }

    /// Rebuild the displayed list from the filter; keep the focused row by key if still present, drop
    /// from the selection entries no longer displayed (so file commands never touch
    /// entries the user cannot see). Anchor follows the focused row.
    /// Dựng lại danh sách hiện theo bộ lọc; giữ hàng trỏ theo khoá nếu còn, bỏ
    /// khỏi vùng chọn các mục không còn hiện (để lệnh tệp không bao giờ đụng
    /// mục người dùng không thấy). Neo theo hàng trỏ.
    fn dung_lai_hien(&mut self, ten_tro: Option<String>) {
        self.lan_dung += 1;
        let mut tv = crate::truy_van::TruyVan::phan_tich(self.loc.trim());
        // Names or contents: the entries of a search were already matched by the source (by name, or
        // by reading the file), so a file is not dropped here for its name; folders still match by name.
        // Tên hoặc nội dung: các mục của một lần tìm đã được nguồn tìm so khớp (theo tên, hoặc đọc
        // tệp), nên ở đây không bỏ tệp vì tên; thư mục vẫn phải khớp theo tên.
        if self.tim_noi_dung && self.tim.is_some() {
            tv.tim_ca_noi_dung();
        }
        let ca_noi_dung = !tv.thay_ten.is_empty();
        self.hien = self
            .muc
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                self.duoc_hien(m)
                    && if ca_noi_dung && !m.la_thu_muc { tv.khop_bo_loc(&m.khoa, false, m.kich_thuoc, m.ngay_sua) } else { tv.khop(m) }
            })
            .map(|(i, _)| i as u32)
            .collect();
        self.chia_nhom();
        if !self.vung_chon.is_empty() {
            let con: HashSet<String> = self
                .hien
                .iter()
                .map(|i| self.muc[*i as usize].khoa_chon())
                .filter(|k| self.vung_chon.contains(k.as_ref()))
                .map(|k| k.into_owned())
                .collect();
            self.vung_chon = con;
        }
        self.chon = ten_tro.and_then(|ten| self.hang_cua(&ten));
        self.neo = self.chon;
    }

    /// Group by: order `hien` by group (keeping the sort order within each group), record
    /// the groups, drop from `hien` the entries of collapsed groups. Virtual pages are not grouped.
    /// Nhóm theo: xếp `hien` theo nhóm (trong nhóm giữ thứ tự sắp xếp), ghi
    /// các nhóm, bỏ khỏi `hien` mục của nhóm đang thu gọn. Trang ảo không nhóm.
    fn chia_nhom(&mut self) {
        self.cac_nhom.clear();
        if self.nhom == NhomTheo::Khong || self.thu_tu_co_dinh() || self.hien.is_empty() {
            return;
        }
        let ngay_cua = |giay: i64| crate::he_thong::gio_dia_phuong(giay).map(|(y, m, d, _, _)| (y as i32, m as u32, d as u32));
        let bay_gio = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let hom_nay = ngay_cua(bay_gio).unwrap_or((1970, 1, 1));
        let mut co_khoa: Vec<((u32, String), u32)> =
            self.hien.iter().map(|&i| (xem::khoa_nhom(&self.muc[i as usize], self.nhom, hom_nay, &ngay_cua), i)).collect();
        // Property values order by value (9 before 10), not by their text.
        // Giá trị thuộc tính xếp theo giá trị (9 trước 10), không theo chữ.
        if let NhomTheo::Them(ma) = self.nhom {
            let mut gia: Vec<(&KhoaThem, &str)> = self
                .hien
                .iter()
                .filter_map(|&i| self.muc[i as usize].gia_tri_them(ma))
                .filter_map(|g| g.khoa.as_ref().filter(|k| !matches!(k, KhoaThem::Ngay(_))).map(|k| (k, g.chu.as_str())))
                .collect();
            gia.sort_by(|a, b| a.0.so_voi(b.0).then_with(|| a.1.cmp(b.1)));
            let mut bac: HashMap<&str, u32> = HashMap::new();
            for (_, chu) in gia {
                let sau = 100 + bac.len() as u32;
                bac.entry(chu).or_insert(sau);
            }
            for ((thu_tu, nhan), i) in &mut co_khoa {
                let m = &self.muc[*i as usize];
                let la_gia = m.gia_tri_them(ma).is_some_and(|g| g.khoa.as_ref().is_some_and(|k| !matches!(k, KhoaThem::Ngay(_))));
                if !m.la_thu_muc && la_gia {
                    *thu_tu = bac.get(nhan.as_str()).copied().unwrap_or(*thu_tu);
                }
            }
        }
        co_khoa.sort_by(|a, b| a.0.cmp(&b.0));
        let mut hien = Vec::with_capacity(co_khoa.len());
        let mut i = 0;
        while i < co_khoa.len() {
            let j = (i..co_khoa.len()).find(|&j| co_khoa[j].0 != co_khoa[i].0).unwrap_or(co_khoa.len());
            let nhan = co_khoa[i].0 .1.clone();
            let dong = self.nhom_dong.contains(&nhan);
            self.cac_nhom.push(NhomHien { nhan, so: j - i, dong, dau: hien.len() });
            if !dong {
                hien.extend(co_khoa[i..j].iter().map(|(_, m)| *m));
            }
            i = j;
        }
        self.hien = hien;
    }

    /// Display rows when grouping: each group's header, then the group's entries
    /// (collapsed groups have only the header), `so_cot` entries per row.
    /// Các dòng hiển thị khi có nhóm: tiêu đề từng nhóm, rồi các mục của nhóm
    /// (nhóm thu gọn chỉ có tiêu đề), `so_cot` mục một dòng.
    pub fn dong_hien(&self, so_cot: usize) -> Vec<DongHien> {
        let so_cot = so_cot.max(1);
        let mut dong = Vec::new();
        for (i, n) in self.cac_nhom.iter().enumerate() {
            dong.push(DongHien::Nhom(i));
            if n.dong {
                continue;
            }
            let mut dau = n.dau;
            while dau < n.dau + n.so {
                let so = so_cot.min(n.dau + n.so - dau);
                dong.push(DongHien::Muc { dau, so });
                dau += so;
            }
        }
        dong
    }

    /// Display row containing row `hang` and the number of group header rows before it
    /// (to scroll to the focused row when grouping).
    /// Dòng hiển thị chứa hàng `hang` và số dòng tiêu đề nhóm đứng trước nó
    /// (để cuộn tới hàng đang trỏ khi có nhóm).
    pub fn dong_cua_hang(&self, hang: usize, so_cot: usize) -> Option<(usize, usize)> {
        let so_cot = so_cot.max(1);
        let (mut dong, mut tieu_de) = (0, 0);
        for n in &self.cac_nhom {
            dong += 1;
            tieu_de += 1;
            if n.dong {
                continue;
            }
            if hang >= n.dau && hang < n.dau + n.so {
                return Some((dong + (hang - n.dau) / so_cot, tieu_de));
            }
            dong += n.so.div_ceil(so_cot);
        }
        None
    }

    /// Set the name filter string (case- and diacritic-insensitive; with several words all must match).
    /// Đặt chuỗi lọc theo tên (không phân biệt hoa thường và dấu, nhiều từ thì đủ mọi từ).
    pub fn dat_loc(&mut self, van_ban: &str) {
        if self.loc == van_ban {
            return;
        }
        let ten_tro = self.ten_tro();
        self.loc = van_ban.to_string();
        self.dung_lai_hien(ten_tro);
    }

    /// Clicking a column header: re-sort the current data right away. Virtual pages keep
    /// Windows' order (pinned, most recently used).
    /// Bấm tiêu đề cột: sắp xếp lại ngay trên dữ liệu đang có. Trang ảo giữ
    /// thứ tự của Windows (ghim, mới dùng gần nhất).
    pub fn bam_cot(&mut self, cot: Cot) {
        if self.thu_tu_co_dinh() {
            return;
        }
        let ten_tro = self.ten_tro();
        self.sap_xep = self.sap_xep.bam_cot(cot);
        sap_xep(&mut self.muc, self.sap_xep);
        self.dung_lai_hien(ten_tro);
    }

    /// Set the sort criteria directly (the "Sort" menu): re-sort at once, keeping the selection by name.
    /// Đặt thẳng tiêu chí sắp xếp (bảng chọn "Sắp xếp"): sắp lại ngay, giữ vùng chọn theo tên.
    pub fn dat_sap_xep(&mut self, sx: SapXep) {
        if self.sap_xep == sx || self.thu_tu_co_dinh() {
            return;
        }
        let ten_tro = self.ten_tro();
        self.sap_xep = sx;
        sap_xep(&mut self.muc, self.sap_xep);
        self.dung_lai_hien(ten_tro);
    }

    /// Windows property columns the current sort and grouping need.
    /// Các cột thuộc tính Windows mà cách sắp xếp và nhóm hiện tại cần.
    pub fn cot_can_nap(&self) -> Vec<i32> {
        let mut ra = Vec::new();
        if self.thu_tu_co_dinh() {
            return ra;
        }
        if let Cot::Them(ma) = self.sap_xep.cot {
            ra.push(ma);
        }
        if let NhomTheo::Them(ma) = self.nhom {
            if !ra.contains(&ma) {
                ra.push(ma);
            }
        }
        ra
    }
    pub fn dang_nap(&self) -> bool {
        self.dang_nap
    }
    /// Fills in the property values the sort and grouping need: `lay(folder, entry, columns)` gives
    /// them when known. Returns up to `toi_da` files still unknown (folder, entry) for the caller to
    /// read, and whether the list was re-sorted (only once every value is there, so rows do not
    /// jump around meanwhile).
    /// Điền các giá trị thuộc tính mà sắp xếp và nhóm cần: `lay(thư mục, mục, các cột)` trả về khi
    /// đã biết. Trả tối đa `toi_da` tệp chưa biết (thư mục, mục) để bên gọi đọc, và danh sách có
    /// vừa được sắp lại không (chỉ khi đã đủ mọi giá trị, để các hàng không nhảy trong lúc chờ).
    pub fn nap_gia_tri(&mut self, toi_da: usize, mut lay: impl FnMut(&Path, &MucTep, &[i32]) -> Option<Vec<(i32, GiaTriThem)>>) -> (Vec<(PathBuf, MucTep)>, bool) {
        let cot = self.cot_can_nap();
        let mut thieu = Vec::new();
        if cot.is_empty() || self.dang_tai {
            self.dang_nap = false;
            return (thieu, false);
        }
        let mut moi = false;
        for i in 0..self.muc.len() {
            let m = &self.muc[i];
            if m.la_thu_muc || cot.iter().all(|c| m.gia_tri_them(*c).is_some()) {
                continue;
            }
            let thu_muc = self.thu_muc_cua(m);
            match lay(&thu_muc, m, &cot) {
                Some(gia_tri) => {
                    self.muc[i].dat_gia_tri_them(gia_tri);
                    moi = true;
                }
                None => {
                    thieu.push((thu_muc, m.clone()));
                    if thieu.len() >= toi_da {
                        break;
                    }
                }
            }
        }
        // Values of earlier rounds wait for the last one, so "was reading" also counts as new.
        // Giá trị của các đợt trước chờ đợt cuối, nên "đang đọc" cũng tính là có giá trị mới.
        let xong = thieu.is_empty() && (moi || self.dang_nap);
        self.dang_nap = !thieu.is_empty();
        if xong {
            let ten_tro = self.ten_tro();
            sap_xep(&mut self.muc, self.sap_xep);
            self.dung_lai_hien(ten_tro);
        }
        (thieu, xong)
    }

    /// Select the entry with key `ten` when the next listing arrives (after create, rename, paste...).
    /// Chọn mục có khoá `ten` khi lần liệt kê kế tiếp về (sau khi tạo, đổi tên, dán...).
    pub fn chon_khi_tai_xong(&mut self, ten: String) {
        self.cho_chon = Some(ten);
        self.hien_chon = true;
    }

    /// Selection key of the entry meant by `c`, a key, a full path or a plain name. Pages that gather
    /// several folders (a library) key their entries by path, a folder by name; commands
    /// may know only the other form.
    /// Khoá chọn của mục mà `c` chỉ tới: một khoá, đường dẫn đủ hay chỉ tên. Trang gom nhiều thư mục
    /// (một thư viện) lấy đường dẫn làm khoá, thư mục lấy tên; lệnh có khi chỉ biết dạng kia.
    fn khoa_tu(&self, c: String) -> String {
        if self.muc.iter().any(|m| m.khoa_chon() == c) {
            return c;
        }
        let ten = Path::new(&c).file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_else(|| c.clone());
        let khoa = self.muc.iter().find(|m| m.ten == ten).map(|m| m.khoa_chon().into_owned());
        khoa.unwrap_or(c)
    }

    /// Row (in the displayed list) of the entry with key `ten` (the name, or the full
    /// path for search results in subdirectories), if any.
    /// Hàng (theo danh sách đang hiện) của mục có khoá `ten` (tên, hoặc đường
    /// dẫn đầy đủ với kết quả tìm ở thư mục con), nếu có.
    pub fn hang_cua(&self, ten: &str) -> Option<usize> {
        self.hien.iter().position(|i| self.muc[*i as usize].khoa_chon() == ten)
    }

    /// Select exactly one row (deselecting the others); an out-of-range index deselects everything.
    /// Chọn đúng một hàng (bỏ các mục khác); chỉ số ngoài phạm vi thì bỏ chọn hết.
    pub fn dat_chon(&mut self, hang: Option<usize>) {
        self.chon = hang.filter(|h| *h < self.hien.len());
        self.neo = self.chon;
        self.vung_chon.clear();
        if let Some(k) = self.chon.and_then(|h| self.muc_hien(h)).map(|m| m.khoa_chon().into_owned()) {
            self.vung_chon.insert(k);
        }
    }

    /// Mouse click on a row, possibly with Ctrl / Shift (like File Explorer):
    /// - plain click: select only that row;
    /// - Ctrl: add or remove that row from the selection, the anchor moves to it;
    /// - Shift: select the range from the anchor to that row (replacing the old selection);
    /// - Ctrl+Shift: add the range from the anchor to that row to the selection.
    /// Bấm chuột vào một hàng, có thể kèm Ctrl / Shift (như File Explorer):
    /// - bấm thường: chỉ chọn hàng đó;
    /// - Ctrl: thêm hoặc bỏ hàng đó khỏi vùng chọn, neo dời về hàng đó;
    /// - Shift: chọn đoạn từ neo tới hàng đó (thay vùng chọn cũ);
    /// - Ctrl+Shift: thêm đoạn từ neo tới hàng đó vào vùng chọn.
    pub fn bam_chon(&mut self, hang: usize, ctrl: bool, shift: bool) {
        if hang >= self.hien.len() {
            return;
        }
        match (ctrl, shift) {
            (false, false) => self.dat_chon(Some(hang)),
            (true, false) => {
                let khoa = self.muc_hien(hang).map(|m| m.khoa_chon().into_owned()).unwrap_or_default();
                if !self.vung_chon.remove(&khoa) {
                    self.vung_chon.insert(khoa);
                }
                self.chon = Some(hang);
                self.neo = Some(hang);
            }
            (_, true) => {
                let neo = self.neo.filter(|n| *n < self.hien.len()).unwrap_or(hang);
                if !ctrl {
                    self.vung_chon.clear();
                }
                self.them_doan(neo, hang);
                self.chon = Some(hang);
                self.neo = Some(neo);
            }
        }
    }

    /// Add rows `a` through `b` (inclusive, in either direction) to the selection.
    /// Thêm các hàng từ `a` tới `b` (hai đầu, theo bất kỳ chiều nào) vào vùng chọn.
    fn them_doan(&mut self, a: usize, b: usize) {
        let (dau, cuoi) = (a.min(b), a.max(b));
        for h in dau..=cuoi {
            if let Some(i) = self.hien.get(h) {
                self.vung_chon.insert(self.muc[*i as usize].khoa_chon().into_owned());
            }
        }
    }

    /// Ctrl+A: select every displayed entry (after filtering).
    /// Ctrl+A: chọn mọi mục đang hiện (sau lọc).
    pub fn chon_het(&mut self) {
        self.vung_chon = self.hien.iter().map(|i| self.muc[*i as usize].khoa_chon().into_owned()).collect();
        if self.chon.is_none() && !self.hien.is_empty() {
            self.chon = Some(0);
        }
        if self.neo.is_none() {
            self.neo = self.chon;
        }
    }

    /// Deselect everything (See more ▸ Select none). The focused row stays.
    /// Bỏ chọn hết (See more ▸ Select none). Hàng trỏ giữ nguyên.
    pub fn bo_chon_het(&mut self) {
        self.vung_chon.clear();
    }

    /// Keys of the selected entries.
    /// Khoá của các mục đang chọn.
    pub fn khoa_dang_chon(&self) -> &HashSet<String> {
        &self.vung_chon
    }

    /// Drag-select: the rows `hang` the rectangle touches, on top of the selection `giu` kept from
    /// before; `dao` (Ctrl) toggles the touched rows instead of adding them.
    /// Quét chọn: các hàng `hang` khung chạm tới, cộng với vùng chọn `giu` giữ từ trước; `dao`
    /// (Ctrl) thì đảo các hàng chạm tới thay vì thêm.
    pub fn chon_quet(&mut self, hang: &[usize], giu: HashSet<String>, dao: bool) {
        self.vung_chon = giu;
        for khoa in hang.iter().filter_map(|h| self.hien.get(*h)).map(|i| self.muc[*i as usize].khoa_chon().into_owned()) {
            if !(dao && self.vung_chon.remove(&khoa)) {
                self.vung_chon.insert(khoa);
            }
        }
        if let Some(h) = hang.first().filter(|h| **h < self.hien.len()) {
            self.chon = Some(*h);
            self.neo = Some(*h);
        }
    }

    /// Invert selection (See more ▸ Invert selection): unselected displayed entries become
    /// selected, selected ones become unselected.
    /// Đảo chọn (See more ▸ Invert selection): mục đang hiện chưa chọn thì
    /// chọn, đã chọn thì bỏ.
    pub fn dao_chon(&mut self) {
        let moi: HashSet<String> = self
            .hien
            .iter()
            .map(|i| self.muc[*i as usize].khoa_chon().into_owned())
            .filter(|k| !self.vung_chon.contains(k))
            .collect();
        self.vung_chon = moi;
    }

    /// Ctrl+Space: toggle the focused row in the selection (other entries untouched).
    /// Ctrl+Space: thêm / bỏ hàng đang trỏ khỏi vùng chọn (không đụng mục khác).
    pub fn dao_chon_tro(&mut self) {
        match self.chon {
            Some(h) => self.bam_chon(h, true, false),
            None if !self.hien.is_empty() => self.dat_chon(Some(0)),
            None => {}
        }
    }

    /// Type to jump (folded string): select the next entry whose name starts with
    /// that string. Returns `false` when no entry matches.
    /// Gõ chữ để nhảy (chuỗi đã gập): chọn mục kế tiếp có tên bắt đầu bằng
    /// chuỗi đó. Trả `false` khi không có mục nào khớp.
    pub fn go_nhanh_toi(&mut self, go: &str) -> bool {
        let muc = &self.muc;
        let hien = &self.hien;
        match xem::tim_go_nhanh(|h| muc[hien[h] as usize].khoa.as_str(), hien.len(), self.chon, go) {
            Some(h) => {
                self.dat_chon(Some(h));
                true
            }
            None => false,
        }
    }

    /// Target row when moving the cursor by `buoc` rows (negative is up).
    /// Hàng đích khi dời con trỏ `buoc` hàng (âm là lên).
    fn dich(&self, buoc: isize) -> Option<usize> {
        if self.hien.is_empty() {
            return None;
        }
        let cuoi = self.hien.len() as isize - 1;
        // No row focused yet: moving down counts from before the first row, moving up
        // counts from after the last row (so Down goes to the first row, End to the last).
        // Chưa trỏ hàng nào: đi xuống thì tính từ trước hàng đầu, đi lên thì
        // tính từ sau hàng cuối (nên Xuống ra hàng đầu, End ra hàng cuối).
        let tu = match self.chon {
            Some(hang) => hang as isize,
            None if buoc < 0 => cuoi + 1,
            None => -1,
        };
        Some(tu.saturating_add(buoc).clamp(0, cuoi) as usize)
    }

    /// Move the selected row with the keyboard: negative `buoc` is up, positive is down. Only the new row stays selected.
    /// Dời hàng chọn bằng bàn phím: `buoc` âm là lên, dương là xuống. Chỉ còn hàng mới được chọn.
    pub fn doi_chon(&mut self, buoc: isize) {
        if let Some(h) = self.dich(buoc) {
            self.dat_chon(Some(h));
        }
    }

    /// Shift + movement key: move the cursor, the selection is the range from the anchor to the cursor.
    /// Shift + phím di chuyển: dời con trỏ, vùng chọn là đoạn từ neo tới con trỏ.
    pub fn doi_chon_mo_rong(&mut self, buoc: isize) {
        let Some(h) = self.dich(buoc) else { return };
        let neo = self.neo.or(self.chon).unwrap_or(h);
        self.vung_chon.clear();
        self.them_doan(neo, h);
        self.chon = Some(h);
        self.neo = Some(neo);
    }

    /// Open a row: enter a directory, or return a file's path for the caller to open.
    /// Mở một hàng: thư mục thì vào, tệp thì trả đường dẫn để bên gọi mở.
    pub fn mo(&mut self, hang: usize) -> HanhDongMo {
        if self.dang_tai {
            return HanhDongMo::KhongCo;
        }
        // Recycle Bin items are not opened in place (restore them first), like File Explorer.
        // Mục trong Thùng rác không mở tại chỗ (khôi phục trước), như File Explorer.
        if self.vi_tri_ao() == Some(ViTriAo::ThungRac) {
            return HanhDongMo::KhongCo;
        }
        let Some(muc) = self.muc_hien(hang) else { return HanhDongMo::KhongCo };
        let duong = self.duong_muc(muc);
        if duong.as_os_str().is_empty() {
            return HanhDongMo::KhongCo;
        }
        if muc.la_thu_muc {
            HanhDongMo::VaoThuMuc(self.di_toi(duong))
        } else {
            HanhDongMo::MoTep(duong)
        }
    }

    /// Open the focused row (if it is selected).
    /// Mở hàng đang trỏ (nếu nó đang được chọn).
    pub fn mo_chon(&mut self) -> HanhDongMo {
        match self.chon.filter(|h| self.dang_chon(*h)) {
            Some(hang) => self.mo(hang),
            None => HanhDongMo::KhongCo,
        }
    }

    /// "Open file location": go to the directory containing the focused entry and preselect it. `None`
    /// when nothing is selected or the entry is directly in the open directory (not a result from elsewhere).
    /// "Mở vị trí tệp": tới thư mục chứa mục đang trỏ và chọn sẵn nó. `None`
    /// khi chưa chọn hoặc mục nằm ngay trong thư mục đang mở (không phải kết quả ở nơi khác).
    pub fn mo_vi_tri(&mut self) -> Option<YeuCauLietKe> {
        let muc = self.muc_chon()?;
        let duong = self.duong_muc(muc);
        let (cha, ten) = (duong.parent()?.to_path_buf(), duong.file_name()?.to_string_lossy().into_owned());
        if muc.phu.is_none() && self.tim.is_none() {
            return None;
        }
        Some(self.di_toi_chon(cha, ten))
    }
}

/// Remove "." and ".." segments from a path (text only, no disk access):
/// "X:\a\b\..\c" becomes "X:\a\c". ".." at a drive root is ignored.
/// Bỏ các mảnh "." và ".." khỏi đường dẫn (chỉ xử lý chữ, không đọc đĩa):
/// "X:\a\b\..\c" thành "X:\a\c". ".." ở gốc ổ đĩa thì bỏ qua.
pub fn rut_gon_cham(duong: &Path) -> PathBuf {
    use std::path::Component;
    let mut ket_qua = PathBuf::new();
    for manh in duong.components() {
        match manh {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(ket_qua.components().next_back(), Some(Component::Normal(_))) {
                    ket_qua.pop();
                }
            }
            khac => ket_qua.push(khac.as_os_str()),
        }
    }
    ket_qua
}

/// Clean up a typed path: strip surrounding whitespace and quotes, "C:" becomes "C:\".
/// Dọn đường dẫn gõ tay: bỏ khoảng trắng và dấu nháy bao quanh, "C:" thành "C:\".
pub fn chuan_hoa_duong_dan(van_ban: &str) -> Option<PathBuf> {
    let gon = van_ban.trim().trim_matches('"').trim();
    if gon.is_empty() {
        return None;
    }
    let mut chuoi = gon.replace('/', "\\");
    let b = chuoi.as_bytes();
    if b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        chuoi.push('\\');
    }
    // Strip a trailing "\", except for a drive root "C:\".
    // Bỏ dấu "\" thừa ở cuối, trừ gốc ổ đĩa "C:\".
    while chuoi.len() > 3 && chuoi.ends_with('\\') {
        chuoi.pop();
    }
    Some(PathBuf::from(chuoi))
}

#[cfg(test)]
mod kiem_thu {
    use super::*;
    use crate::liet_ke::LoiLietKe;

    fn ket_qua(yc: &YeuCauLietKe, ten: &[(&str, bool)]) -> KetQuaLietKe {
        let mut muc: Vec<MucTep> = ten.iter().map(|(t, tm)| MucTep::moi(t.to_string(), *tm, false, 1, Some(1))).collect();
        sap_xep(&mut muc, yc.sap_xep);
        KetQuaLietKe { ma_ngan: yc.ma_ngan, the_he: yc.the_he, ket_qua: Ok(muc), ms: 1.0 }
    }

    fn ngan_mau() -> Ngan {
        let mut ngan = Ngan::moi(1, PathBuf::from(r"X:\goc"));
        let yc = ngan.tai_lai();
        let kq = ket_qua(&yc, &[("Hợp đồng", true), ("Báo cáo tiến độ.docx", false), ("bao_cao_T10.docx", false), ("Mặt bằng.dwg", false)]);
        assert!(ngan.nhan(kq));
        ngan
    }

    #[test]
    fn loc_khong_dau_khong_hoa_thuong() {
        let mut ngan = ngan_mau();
        assert_eq!(ngan.so_hien(), 4);
        ngan.dat_loc("BAO");
        assert_eq!(ngan.so_hien(), 2);
        ngan.dat_loc("mặt");
        assert_eq!(ngan.muc_hien(0).unwrap().ten, "Mặt bằng.dwg");
        ngan.dat_loc("hop dong");
        assert_eq!(ngan.muc_hien(0).unwrap().ten, "Hợp đồng");
        ngan.dat_loc("");
        assert_eq!(ngan.so_hien(), 4);
    }

    #[test]
    fn chon_giu_theo_ten_khi_loc_va_sap_xep() {
        let mut ngan = ngan_mau();
        ngan.dat_chon(Some(3)); // Mặt bằng.dwg
        assert_eq!(ngan.muc_chon().unwrap().ten, "Mặt bằng.dwg");
        ngan.bam_cot(Cot::Ten); // reverse direction / đảo chiều
        assert_eq!(ngan.muc_chon().unwrap().ten, "Mặt bằng.dwg");
        ngan.dat_loc("bao");
        assert!(ngan.chon().is_none());
    }

    #[test]
    fn ket_qua_cu_bi_bo_qua() {
        let mut ngan = Ngan::moi(1, PathBuf::from(r"X:\a"));
        let cu = ngan.tai_lai();
        let moi = ngan.di_toi(PathBuf::from(r"X:\b"));
        assert!(!ngan.nhan(ket_qua(&cu, &[("cu.txt", false)])));
        assert!(ngan.dang_tai());
        assert!(ngan.nhan(ket_qua(&moi, &[("moi.txt", false)])));
        assert_eq!(ngan.muc_hien(0).unwrap().ten, "moi.txt");
        assert!(!ngan.dang_tai());
    }

    #[test]
    fn loi_hien_thanh_dong_bao() {
        crate::ngon_ngu::dat(crate::ngon_ngu::NgonNgu::Vi);
        let mut ngan = Ngan::moi(1, PathBuf::from(r"X:\a"));
        let yc = ngan.tai_lai();
        ngan.nhan(KetQuaLietKe { ma_ngan: 1, the_he: yc.the_he, ket_qua: Err(LoiLietKe::BiChanQuyen), ms: 0.1 });
        assert_eq!(ngan.so_hien(), 0);
        assert!(ngan.loi().unwrap().contains("quyền"));
    }

    #[test]
    fn mo_thu_muc_va_tep_roi_lui_len() {
        let mut ngan = ngan_mau();
        match ngan.mo(1) {
            HanhDongMo::MoTep(duong) => assert_eq!(duong, PathBuf::from(r"X:\goc\Báo cáo tiến độ.docx")),
            khac => panic!("phải là mở tệp: {khac:?}"),
        }
        match ngan.mo(0) {
            HanhDongMo::VaoThuMuc(yc) => assert_eq!(yc.duong_dan, PathBuf::from(r"X:\goc\Hợp đồng")),
            khac => panic!("phải là vào thư mục: {khac:?}"),
        }
        assert!(ngan.co_the_lui());
        // While loading, nothing else is opened.
        // Đang tải thì không mở gì thêm.
        assert!(matches!(ngan.mo(0), HanhDongMo::KhongCo));
        let yc = ngan.lui().unwrap();
        assert_eq!(yc.duong_dan, PathBuf::from(r"X:\goc"));
        assert!(ngan.co_the_toi());
        let yc = ngan.len().unwrap();
        assert_eq!(yc.duong_dan, PathBuf::from(r"X:\"));
        // Drive root: can still go up, to This PC (like File Explorer).
        // Gốc ổ đĩa: lên được nữa, tới Máy này (như File Explorer).
        assert!(ngan.co_the_len());
        assert_eq!(ngan.tieu_de(), r"X:\");
        // After going up to the parent, the directory just left is preselected.
        // Lên thư mục cha xong thì thư mục vừa rời được chọn sẵn.
        assert!(ngan.nhan(ket_qua(&yc, &[("a", true), ("goc", true), ("z", true)])));
        assert_eq!(ngan.muc_chon().unwrap().ten, "goc");
    }

    #[test]
    fn dat_sap_xep_thu_muc_van_dung_truoc() {
        let mut ngan = ngan_mau();
        ngan.dat_chon(Some(1));
        let ten = ngan.muc_chon().unwrap().ten.clone();
        ngan.dat_sap_xep(SapXep { cot: Cot::Ten, giam: true });
        assert_eq!(ngan.muc_hien(0).unwrap().ten, "Hợp đồng", "thư mục luôn đứng trước");
        assert_eq!(ngan.muc_chon().unwrap().ten, ten);
        assert_eq!(ngan.sap_xep(), SapXep { cot: Cot::Ten, giam: true });
        assert_eq!(ngan.hang_cua("Hợp đồng"), Some(0));
        // Preselect by name on the next load.
        // Chọn sẵn theo tên ở lần tải sau.
        ngan.chon_khi_tai_xong("bao_cao_T10.docx".into());
        let yc = ngan.tai_lai();
        assert!(ngan.nhan(ket_qua(&yc, &[("Hợp đồng", true), ("bao_cao_T10.docx", false)])));
        assert_eq!(ngan.muc_chon().unwrap().ten, "bao_cao_T10.docx");
    }

    #[test]
    fn di_toi_roi_chon_san() {
        let mut ngan = ngan_mau();
        let yc = ngan.di_toi_chon(PathBuf::from(r"X:\khac"), "b.txt".into());
        assert_eq!(yc.duong_dan, PathBuf::from(r"X:\khac"));
        assert!(ngan.nhan(ket_qua(&yc, &[("a.txt", false), ("b.txt", false)])));
        assert_eq!(ngan.muc_chon().unwrap().ten, "b.txt");
    }

    #[test]
    fn manh_duong_dan_va_ten_cha() {
        let ngan = Ngan::moi(1, PathBuf::from(r"X:\a\b\c\d"));
        assert_eq!(ngan.manh_duong_dan(3), ["…", "b", "c", "d"]);
        assert_eq!(ngan.manh_duong_dan(9), ["X:", "a", "b", "c", "d"]);
        assert_eq!(ngan.ten_cha(), "c");
        assert_eq!(Ngan::moi(1, PathBuf::from(r"X:\a")).ten_cha(), "X:");
        assert_eq!(Ngan::moi(1, PathBuf::from(r"X:\")).ten_cha(), "");
    }

    #[test]
    fn doi_chon_bang_ban_phim() {
        let mut ngan = ngan_mau();
        ngan.doi_chon(1);
        assert_eq!(ngan.chon(), Some(0));
        ngan.doi_chon(10);
        assert_eq!(ngan.chon(), Some(3));
        ngan.doi_chon(-1);
        assert_eq!(ngan.chon(), Some(2));
        // Nothing selected: End goes to the last row, Up also goes to the last row, Home to the first row.
        // Chưa chọn gì: End ra hàng cuối, Lên cũng ra hàng cuối, Home ra hàng đầu.
        ngan.dat_chon(None);
        ngan.doi_chon(100_000_000);
        assert_eq!(ngan.chon(), Some(3));
        ngan.dat_chon(None);
        ngan.doi_chon(-1);
        assert_eq!(ngan.chon(), Some(3));
        ngan.dat_chon(None);
        ngan.doi_chon(-100_000_000);
        assert_eq!(ngan.chon(), Some(0));
    }

    fn ten_chon(ngan: &Ngan) -> Vec<String> {
        ngan.cac_muc_chon().iter().map(|m| m.ten.clone()).collect()
    }

    #[test]
    fn chon_nhieu_ctrl_shift_ctrl_a() {
        // Display order: Hợp đồng, Báo cáo tiến độ.docx, bao_cao_T10.docx, Mặt bằng.dwg.
        // Thứ tự hiện: Hợp đồng, Báo cáo tiến độ.docx, bao_cao_T10.docx, Mặt bằng.dwg.
        let mut ngan = ngan_mau();
        ngan.bam_chon(1, false, false);
        assert_eq!(ngan.so_chon(), 1);
        // Ctrl+click adds, Ctrl+click again removes.
        // Ctrl+bấm thêm, Ctrl+bấm lần nữa thì bỏ.
        ngan.bam_chon(3, true, false);
        assert_eq!(ten_chon(&ngan), ["Báo cáo tiến độ.docx", "Mặt bằng.dwg"]);
        ngan.bam_chon(1, true, false);
        assert_eq!(ten_chon(&ngan), ["Mặt bằng.dwg"]);
        // The focused row was just deselected: no "selected entry" left to open or rename.
        // Hàng trỏ vừa bị bỏ chọn: không còn "mục chọn" để mở hay đổi tên.
        assert!(ngan.muc_chon().is_none());
        // Shift+click: range from the anchor (row 1) to row 3, replacing the old selection.
        // Shift+bấm: đoạn từ neo (hàng 1) tới hàng 3, thay vùng cũ.
        ngan.bam_chon(3, false, true);
        assert_eq!(ngan.cac_hang_chon(), [1, 2, 3]);
        // Plain click: one left.
        // Bấm thường: còn một.
        ngan.bam_chon(0, false, false);
        assert_eq!(ngan.cac_hang_chon(), [0]);
        // Shift + arrow: extends from the anchor, going back shrinks it.
        // Shift + mũi tên: mở rộng từ neo, lùi lại thì thu.
        ngan.doi_chon_mo_rong(1);
        ngan.doi_chon_mo_rong(1);
        assert_eq!(ngan.cac_hang_chon(), [0, 1, 2]);
        ngan.doi_chon_mo_rong(-1);
        assert_eq!(ngan.cac_hang_chon(), [0, 1]);
        assert_eq!(ngan.muc_chon().unwrap().ten, "Báo cáo tiến độ.docx");
        // Plain arrow: back to one entry.
        // Mũi tên thường: về một mục.
        ngan.doi_chon(1);
        assert_eq!(ngan.cac_hang_chon(), [2]);
        // Ctrl+A then re-sort: still all four entries; filtering deselects hidden entries.
        // Ctrl+A rồi sắp xếp lại: vẫn đủ bốn mục; lọc thì bỏ chọn mục bị ẩn.
        ngan.chon_het();
        assert_eq!(ngan.so_chon(), 4);
        ngan.bam_cot(Cot::Ten);
        assert_eq!(ngan.so_chon(), 4);
        ngan.dat_loc("bao");
        assert_eq!(ngan.so_chon(), 2);
        ngan.dat_loc("");
        assert_eq!(ngan.so_chon(), 2, "mục đã bị bỏ chọn khi ẩn thì không tự chọn lại");
        // Reloading the directory: the selection is kept by name.
        // Tải lại thư mục: vùng chọn giữ theo tên.
        let yc = ngan.tai_lai();
        assert!(ngan.nhan(ket_qua(&yc, &[("Hợp đồng", true), ("Báo cáo tiến độ.docx", false), ("bao_cao_T10.docx", false), ("Mới.txt", false)])));
        assert_eq!(ngan.so_chon(), 2);
        // Moving to another directory: selection cleared.
        // Sang thư mục khác: hết chọn.
        ngan.di_toi(PathBuf::from(r"X:\khac"));
        assert_eq!(ngan.so_chon(), 0);
    }

    #[test]
    fn chuan_hoa_duong_dan_go_tay() {
        assert_eq!(chuan_hoa_duong_dan("  \"C:\\Windows\\\"  "), Some(PathBuf::from(r"C:\Windows")));
        assert_eq!(chuan_hoa_duong_dan("d:"), Some(PathBuf::from(r"d:\")));
        assert_eq!(chuan_hoa_duong_dan("C:/a/b/"), Some(PathBuf::from(r"C:\a\b")));
        assert_eq!(chuan_hoa_duong_dan("   "), None);
    }

    #[test]
    fn o_dia_chi_nhan_duong_dan_tuong_doi_va_hai_cham() {
        assert_eq!(rut_gon_cham(Path::new(r"X:\a\b\..\c\.")), PathBuf::from(r"X:\a\c"));
        assert_eq!(rut_gon_cham(Path::new(r"X:\..\a")), PathBuf::from(r"X:\a"));
        let mut ngan = Ngan::moi(1, PathBuf::from(r"X:\goc\con"));
        assert_eq!(ngan.di_toi_van_ban("..").unwrap().duong_dan, PathBuf::from(r"X:\goc"));
        assert_eq!(ngan.di_toi_van_ban(r"con\chau").unwrap().duong_dan, PathBuf::from(r"X:\goc\con\chau"));
        assert_eq!(ngan.di_toi_van_ban(r"Y:\khac").unwrap().duong_dan, PathBuf::from(r"Y:\khac"));
        assert!(ngan.di_toi_van_ban("  ").is_none());
    }

    fn lo(yc: &YeuCauLietKe, duong: &[(&str, bool)], tong: usize, xong: bool) -> LoTim {
        let muc = duong
            .iter()
            .map(|(d, tm)| {
                let p = PathBuf::from(d);
                let ten = p.file_name().unwrap().to_string_lossy().into_owned();
                MucTep::moi(ten, *tm, false, 1, Some(1)).voi_duong(p.clone(), String::new())
            })
            .collect();
        LoTim { ma_ngan: yc.ma_ngan, the_he: yc.the_he, muc, tong_so: tong, xong, nguon: "duyệt thư mục" }
    }

    #[test]
    fn tim_trong_thu_muc_va_thu_muc_con() {
        let mut ngan = ngan_mau();
        ngan.dat_chon(Some(3)); // Mặt bằng.dwg
        // Entries directly in the directory show at once; the search request skips the top level.
        // Mục ngay trong thư mục hiện ngay; yêu cầu tìm bỏ qua cấp đầu.
        let yc = ngan.dat_tim("BÁO cáo").expect("có chữ thì phải tìm");
        let tim = yc.tim.clone().unwrap();
        assert_eq!((tim.truy_van.as_str(), tim.bo_cap_dau), ("BÁO cáo", true));
        assert!(ngan.dang_o_tim() && ngan.dang_tim() && !ngan.dang_tai());
        assert_eq!(ngan.so_hien(), 2, "Báo cáo tiến độ.docx, bao_cao_T10.docx");
        // Two batches from the search source: the same name in two subdirectories is still two entries.
        // Hai đợt từ nguồn tìm: trùng tên ở hai thư mục con vẫn là hai mục.
        assert!(ngan.nhan_lo(lo(&yc, &[(r"X:\goc\a\bao cao.txt", false), (r"X:\goc\b\bao cao.txt", false)], 2, false)));
        assert!(ngan.nhan_lo(lo(&yc, &[(r"X:\goc\a\c\Báo cáo cũ", true)], 3, true)));
        assert!(!ngan.dang_tim());
        assert_eq!(ngan.so_hien(), 5);
        assert_eq!(ngan.tong_ket_qua(), 5);
        // Selection by full path: two entries with the same name can be selected separately.
        // Chọn theo đường dẫn đầy đủ: hai mục trùng tên chọn riêng được.
        let h = ngan.hang_cua(r"X:\goc\b\bao cao.txt").unwrap();
        ngan.bam_chon(h, false, false);
        assert_eq!(ngan.so_chon(), 1);
        assert_eq!(ngan.duong_muc(ngan.muc_chon().unwrap()), PathBuf::from(r"X:\goc\b\bao cao.txt"));
        assert_eq!(ngan.thu_muc_cua(ngan.muc_chon().unwrap()), PathBuf::from(r"X:\goc\b"));
        // Top-level entries still get their path built from the open directory.
        // Mục cấp đầu vẫn ghép đường dẫn từ thư mục đang mở.
        let h0 = ngan.hang_cua("bao_cao_T10.docx").unwrap();
        assert_eq!(ngan.duong_muc(ngan.muc_hien(h0).unwrap()), PathBuf::from(r"X:\goc\bao_cao_T10.docx"));
        // Opening a result file: opened with its app, without leaving the search results.
        // Mở tệp kết quả: mở bằng ứng dụng, không rời kết quả tìm.
        assert!(matches!(ngan.mo(h), HanhDongMo::MoTep(d) if d == PathBuf::from(r"X:\goc\b\bao cao.txt")));
        assert!(ngan.dang_o_tim());
        // Batches for the old search text are dropped after the text changes.
        // Đợt của câu cũ bị bỏ sau khi đổi câu.
        let cu = yc.clone();
        let yc2 = ngan.dat_tim("mặt").unwrap();
        assert!(!ngan.nhan_lo(lo(&cu, &[(r"X:\goc\a\cu.txt", false)], 1, true)));
        assert_eq!(ngan.so_hien(), 1);
        assert!(ngan.nhan_lo(lo(&yc2, &[], 0, true)));
        // Reload (after a file command) while searching: search again, the first batch replaces the list.
        // Tải lại (sau lệnh tệp) khi đang tìm: tìm lại, đợt đầu thay hẳn danh sách.
        let yc3 = ngan.tai_lai();
        assert!(yc3.tim.as_ref().is_some_and(|t| !t.bo_cap_dau));
        assert_eq!(ngan.so_hien(), 1, "giữ kết quả cũ tới đợt đầu");
        assert!(ngan.nhan_lo(lo(&yc3, &[(r"X:\goc\Mặt bằng.dwg", false), (r"X:\goc\a\mat.txt", false)], 2, true)));
        assert_eq!(ngan.so_hien(), 2);
        // Clearing the search box: the directory's list shows again at once, with a re-listing request.
        // Xoá ô tìm: danh sách của thư mục hiện lại ngay, kèm yêu cầu liệt kê lại.
        let yc4 = ngan.dat_tim("").expect("về lại thư mục thì liệt kê lại");
        assert!(yc4.tim.is_none() && !ngan.dang_o_tim());
        assert_eq!(ngan.so_hien(), 4);
        assert!(ngan.dat_tim("").is_none(), "không đang tìm thì không làm gì");
    }

    #[test]
    fn tim_cat_o_tran_va_dung_khi_roi_thu_muc() {
        let mut ngan = ngan_mau();
        let yc = ngan.dat_tim("zzz").unwrap();
        assert_eq!(ngan.so_hien(), 0);
        let nhieu: Vec<String> = (0..GIOI_HAN_KET_QUA + 10).map(|i| format!(r"X:\goc\s\zzz{i}.txt")).collect();
        let ds: Vec<(&str, bool)> = nhieu.iter().map(|d| (d.as_str(), false)).collect();
        assert!(ngan.nhan_lo(lo(&yc, &ds, 9_999, false)));
        assert_eq!(ngan.so_hien(), GIOI_HAN_KET_QUA);
        assert_eq!(ngan.tong_ket_qua(), 9_999);
        // Leaving the directory: search ends, late batches are dropped.
        // Rời thư mục: hết tìm, đợt về muộn bị bỏ.
        ngan.di_toi(PathBuf::from(r"X:\khac"));
        assert!(!ngan.dang_o_tim() && ngan.loc().is_empty());
        assert!(!ngan.nhan_lo(lo(&yc, &[(r"X:\goc\zzz.txt", false)], 1, true)));
        // Searching before the list arrives: the top level cannot be filtered, the search source must also return the top level.
        // Tìm khi danh sách chưa về: không lọc cấp đầu được, nguồn tìm phải trả cả cấp đầu.
        let yc = ngan.dat_tim("a").unwrap();
        assert!(!yc.tim.unwrap().bo_cap_dau);
        // Open a result's location: go to the containing directory, preselected.
        // Mở vị trí của một kết quả: tới thư mục chứa, chọn sẵn.
        let mut ngan = ngan_mau();
        let yc = ngan.dat_tim("x").unwrap();
        ngan.nhan_lo(lo(&yc, &[(r"X:\goc\sau\x.txt", false)], 1, true));
        ngan.dat_chon(ngan.hang_cua(r"X:\goc\sau\x.txt"));
        let yc = ngan.mo_vi_tri().unwrap();
        assert_eq!(yc.duong_dan, PathBuf::from(r"X:\goc\sau"));
        assert!(!ngan.dang_o_tim());
        assert!(ngan.nhan(ket_qua(&yc, &[("w.txt", false), ("x.txt", false)])));
        assert_eq!(ngan.muc_chon().unwrap().ten, "x.txt");
    }

    #[test]
    fn lui_ve_dung_ket_qua_tim_va_cho_cuon() {
        let mut ngan = ngan_mau();
        let yc = ngan.dat_tim("bao cao").unwrap();
        assert!(ngan.nhan_lo(lo(&yc, &[(r"X:\goc\a\Báo cáo cũ", true), (r"X:\goc\b\bao cao.txt", false)], 2, true)));
        ngan.dat_kieu_xem(xem::kieu::LON);
        let noi = ngan.noi();
        ngan.dat_cuon(&noi, 12.5);
        let truoc: Vec<String> = (0..ngan.so_hien()).map(|i| ngan.muc_hien(i).unwrap().khoa_chon().into_owned()).collect();
        let h = ngan.hang_cua(r"X:\goc\a\Báo cáo cũ").unwrap();
        ngan.dat_chon(Some(h));
        let HanhDongMo::VaoThuMuc(yc) = ngan.mo(h) else { panic!("kết quả là thư mục thì phải vào") };
        // The folder opened is a fresh visit: top of the list, no search text.
        // Thư mục vừa vào là lần ghé mới: đầu danh sách, không còn câu tìm.
        assert!(ngan.cuon_ve().is_none() && ngan.loc().is_empty() && !ngan.dang_o_tim());
        ngan.dat_cuon(&noi, 99.0);
        assert!(ngan.cuon_ve().is_none(), "báo muộn của nơi cũ bị bỏ");
        assert!(ngan.nhan(ket_qua(&yc, &[("trong.txt", false)])));
        ngan.dat_kieu_xem(xem::kieu::CHI_TIET);
        // Back: same text, same results in the same order, same view, scroll and selection; nothing to run.
        // Lùi: cùng câu tìm, cùng kết quả đúng thứ tự, cùng kiểu xem, chỗ cuộn, mục chọn; không chạy gì.
        assert!(ngan.lui().is_none());
        assert!(ngan.dang_o_tim() && !ngan.dang_tim() && !ngan.dang_tai());
        assert_eq!((ngan.loc(), ngan.kieu_xem(), ngan.cuon_ve()), ("bao cao", xem::kieu::LON, Some(12.5)));
        let sau: Vec<String> = (0..ngan.so_hien()).map(|i| ngan.muc_hien(i).unwrap().khoa_chon().into_owned()).collect();
        assert_eq!(truoc, sau);
        assert_eq!(ngan.muc_chon().unwrap().ten, "Báo cáo cũ");
        // A listing still on its way from the folder just left is dropped.
        // Kết quả liệt kê còn đang về của thư mục vừa rời bị bỏ.
        assert!(!ngan.nhan(ket_qua(&yc, &[("muon.txt", false)])));
        // Forward to the folder, back again, then clear the box: the folder's own list.
        // Tới thư mục, lùi lần nữa, rồi xoá ô tìm: danh sách của chính thư mục.
        assert!(ngan.toi().is_some() && ngan.lui().is_none());
        assert!(ngan.dat_tim("").is_some());
        assert_eq!(ngan.so_hien(), 4);
    }

    #[test]
    fn lui_khi_tim_chua_xong_thi_tim_tiep_khong_trung() {
        let mut ngan = ngan_mau();
        let yc = ngan.dat_tim("bao cao").unwrap();
        assert!(ngan.nhan_lo(lo(&yc, &[(r"X:\goc\a\Báo cáo cũ", true)], 1, false)));
        assert_eq!(ngan.so_hien(), 3);
        ngan.mo(ngan.hang_cua(r"X:\goc\a\Báo cáo cũ").unwrap());
        let yc = ngan.lui().expect("chưa tìm xong thì tìm tiếp");
        assert!(yc.tim.is_some() && ngan.dang_tim());
        assert_eq!(ngan.so_hien(), 3, "kết quả đã có vẫn hiện");
        // The source returns everything again: only the new entry is added.
        // Nguồn tìm trả lại từ đầu: chỉ thêm mục mới.
        let ds = [(r"X:\goc\Báo cáo tiến độ.docx", false), (r"X:\goc\bao_cao_T10.docx", false), (r"X:\goc\a\Báo cáo cũ", true), (r"X:\goc\b\bao cao.txt", false)];
        assert!(ngan.nhan_lo(lo(&yc, &ds, 4, true)));
        assert_eq!((ngan.so_hien(), ngan.tong_ket_qua()), (4, 4));
    }

    #[test]
    fn lui_nho_cuon_thu_muc_thuong_va_bo_nhanh_toi() {
        let mut ngan = ngan_mau();
        ngan.dat_cuon(&ngan.noi(), 40.0);
        ngan.dat_chon(Some(0));
        ngan.mo(0);
        ngan.dat_cuon(&ngan.noi(), 7.0);
        let yc = ngan.lui().unwrap();
        assert_eq!(ngan.cuon_ve(), Some(40.0));
        assert!(ngan.nhan(ket_qua(&yc, &[("Hợp đồng", true), ("z.txt", false)])));
        assert_eq!(ngan.muc_chon().unwrap().ten, "Hợp đồng", "chọn sẵn thư mục vừa mở");
        ngan.toi();
        assert_eq!(ngan.cuon_ve(), Some(7.0));
        // Another program asks for a file here: it is shown, wherever the list was scrolled.
        // Chương trình khác nhờ hiện một tệp ở đây: hiện tệp đó, dù danh sách đang cuộn ở đâu.
        ngan.chon_khi_tai_xong("z.txt".into());
        assert_eq!(ngan.cuon_ve(), None);
        // A new visit after going back drops the forward branch and what it remembered.
        // Lùi rồi ghé nơi mới thì bỏ nhánh "tới" cùng phần ghi nhớ của nó.
        ngan.lui();
        ngan.di_toi(PathBuf::from(r"X:\khac"));
        assert_eq!(ngan.cuon_ve(), None);
        assert_eq!(ngan.nho.len(), 1);
    }

    #[test]
    fn nhieu_lan_tim_thi_lan_xa_nhat_tim_lai() {
        let mut ngan = ngan_mau();
        for i in 0..GIU_LAN_TIM + 1 {
            let yc = ngan.dat_tim("x").unwrap();
            assert!(ngan.nhan_lo(lo(&yc, &[(r"X:\s\x.txt", false)], 1, true)));
            ngan.di_toi(PathBuf::from(format!(r"X:\d{i}")));
        }
        for _ in 0..GIU_LAN_TIM {
            assert!(ngan.lui().is_none());
            assert_eq!(ngan.so_hien(), 1);
        }
        let yc = ngan.lui().expect("lần xa nhất chỉ còn câu tìm");
        assert_eq!(yc.tim.unwrap().truy_van, "x");
    }

    #[test]
    fn trang_chu_may_nay_lui_toi_len() {
        crate::ngon_ngu::dat(crate::ngon_ngu::NgonNgu::Vi);
        let mut ngan = Ngan::moi(1, ViTriAo::TrangChu.duong());
        assert_eq!(ngan.tieu_de(), "Trang chủ");
        assert_eq!(ngan.manh_duong_dan(3), ["Trang chủ"]);
        assert!(!ngan.co_the_len() && ngan.len().is_none());
        assert_eq!(ngan.ten_cha(), "");
        // Typing This PC's parsing name in the address box.
        // Gõ tên phân tích của Máy này ở ô địa chỉ.
        let yc = ngan.di_toi_van_ban("shell:::{20D04FE0-3AEA-1069-A2D8-08002B30309D}").unwrap();
        assert_eq!(vi_tri_ao::cua(&yc.duong_dan), Some(ViTriAo::MayNay));
        assert_eq!(ngan.tieu_de(), "Máy này");
        assert!(ngan.di_toi_van_ban("con").is_none(), "đường dẫn tương đối không có nghĩa ở trang ảo");
        // Virtual-page entries have their own path: a drive is a directory, opening enters it.
        // Mục của trang ảo có đường dẫn riêng: ổ đĩa là thư mục, mở thì vào.
        let o = MucTep::moi("Ổ đĩa (C:)".into(), true, false, 0, None).voi_duong(PathBuf::from(r"C:\"), String::new());
        assert!(ngan.nhan(KetQuaLietKe { ma_ngan: 1, the_he: yc.the_he, ket_qua: Ok(vec![o]), ms: 0.0 }));
        let HanhDongMo::VaoThuMuc(yc) = ngan.mo(0) else { panic!("ổ đĩa phải mở được") };
        assert_eq!(yc.duong_dan, PathBuf::from(r"C:\"));
        assert!(ngan.co_the_len());
        // Up from a drive root: This PC, with the drive just left selected.
        // Lên từ gốc ổ: Máy này, ổ vừa rời được chọn.
        let yc = ngan.len().unwrap();
        assert_eq!(vi_tri_ao::cua(&yc.duong_dan), Some(ViTriAo::MayNay));
        let o = MucTep::moi("Ổ đĩa (C:)".into(), true, false, 0, None).voi_duong(PathBuf::from(r"C:\"), String::new());
        assert!(ngan.nhan(KetQuaLietKe { ma_ngan: 1, the_he: yc.the_he, ket_qua: Ok(vec![o]), ms: 0.0 }));
        assert_eq!(ngan.muc_chon().unwrap().ten, "Ổ đĩa (C:)");
        // Back and forward also pass through virtual pages.
        // Lùi, tới đi qua cả trang ảo.
        assert_eq!(vi_tri_ao::cua(&ngan.lui().unwrap().duong_dan), None);
        assert_eq!(vi_tri_ao::cua(&ngan.lui().unwrap().duong_dan), Some(ViTriAo::MayNay));
        assert_eq!(vi_tri_ao::cua(&ngan.lui().unwrap().duong_dan), Some(ViTriAo::TrangChu));
        assert!(ngan.co_the_toi());
        // The search box on virtual pages only filters, never searches the disk; display-only entries (empty path) do nothing when opened.
        // Ô tìm ở trang ảo chỉ lọc, không tìm đĩa; mục chỉ để hiện (đường dẫn rỗng) mở không làm gì.
        assert!(ngan.dat_tim("a").is_none());
        let gia = MucTep::moi("Thư mục ghim 1".into(), true, false, 0, None).voi_duong(PathBuf::new(), String::new());
        let yc = ngan.tai_lai();
        ngan.nhan(KetQuaLietKe { ma_ngan: 1, the_he: yc.the_he, ket_qua: Ok(vec![gia]), ms: 0.0 });
        ngan.dat_loc("");
        assert!(matches!(ngan.mo(0), HanhDongMo::KhongCo));
    }

    fn ket_qua_muc(yc: &YeuCauLietKe, muc: Vec<MucTep>) -> KetQuaLietKe {
        let mut muc = muc;
        sap_xep(&mut muc, yc.sap_xep);
        KetQuaLietKe { ma_ngan: yc.ma_ngan, the_he: yc.the_he, ket_qua: Ok(muc), ms: 1.0 }
    }

    #[test]
    fn hien_muc_an_va_tep_he_thong() {
        let mut ngan = Ngan::moi(1, PathBuf::from(r"X:\a"));
        let yc = ngan.tai_lai();
        let mut he_thong = MucTep::moi("pagefile.sys".into(), false, true, 1, None);
        he_thong.thuoc_tinh |= crate::muc::THUOC_TINH_HE_THONG;
        let muc = vec![MucTep::moi("a.txt".into(), false, false, 1, None), MucTep::moi(".git".into(), true, true, 0, None), he_thong];
        assert!(ngan.nhan(ket_qua_muc(&yc, muc)));
        assert_eq!((ngan.so_hien(), ngan.so_tat_ca()), (1, 1));
        ngan.dat_chon(Some(0));
        ngan.dat_hien_an(true);
        // Hidden entries shown; hidden + system files stay hidden. The selection is kept by name.
        // Mục ẩn hiện; tệp ẩn + hệ thống vẫn giấu. Vùng chọn giữ theo tên.
        assert_eq!((ngan.so_hien(), ngan.so_tat_ca()), (2, 2));
        assert_eq!(ngan.muc_chon().unwrap().ten, "a.txt");
        assert!(ngan.hang_cua("pagefile.sys").is_none());
        // Folder Options ▸ "Hide protected operating system files" off: they show with the hidden items.
        // Folder Options ▸ tắt "Hide protected operating system files": chúng hiện cùng mục ẩn.
        ngan.dat_hien_he_thong(true);
        assert_eq!((ngan.so_hien(), ngan.so_tat_ca()), (3, 3));
        assert!(ngan.hang_cua("pagefile.sys").is_some());
        assert_eq!(ngan.muc_chon().unwrap().ten, "a.txt");
        ngan.dat_hien_an(false);
        assert_eq!(ngan.so_hien(), 1, "tắt Mục ẩn thì tệp hệ thống cũng không hiện");
        ngan.dat_hien_he_thong(false);
        assert_eq!(ngan.so_hien(), 1);
    }

    #[test]
    fn nhom_theo_loai_thu_gon_va_dong() {
        crate::ngon_ngu::dat(crate::ngon_ngu::NgonNgu::Vi);
        let mut ngan = Ngan::moi(1, PathBuf::from(r"X:\a"));
        let yc = ngan.tai_lai();
        let muc = ["b.pdf", "a.pdf", "c.txt", "d.txt", "e.txt"].iter().map(|t| MucTep::moi(t.to_string(), false, false, 1, None)).collect();
        let mut muc: Vec<MucTep> = muc;
        muc.push(MucTep::moi("Thư mục".into(), true, false, 0, None));
        assert!(ngan.nhan(ket_qua_muc(&yc, muc)));
        ngan.dat_nhom(NhomTheo::Loai);
        let nhom: Vec<(String, usize)> = ngan.cac_nhom().iter().map(|n| (n.nhan.clone(), n.so)).collect();
        assert_eq!(nhom, [("Thư mục".to_string(), 1), ("Tài liệu PDF".to_string(), 2), ("Văn bản thuần".to_string(), 3)]);
        // Within a group still by name.
        // Trong nhóm vẫn theo tên.
        assert_eq!(ngan.muc_hien(1).unwrap().ten, "a.pdf");
        assert_eq!(ngan.dong_hien(1).len(), 3 + 6);
        // 2-column grid: the PDF group takes one row, the TXT group two rows.
        // Lưới 2 cột: nhóm PDF một dòng, nhóm TXT hai dòng.
        assert_eq!(
            ngan.dong_hien(2),
            [DongHien::Nhom(0), DongHien::Muc { dau: 0, so: 1 }, DongHien::Nhom(1), DongHien::Muc { dau: 1, so: 2 }, DongHien::Nhom(2), DongHien::Muc { dau: 3, so: 2 }, DongHien::Muc { dau: 5, so: 1 }]
        );
        assert_eq!(ngan.dong_cua_hang(5, 2), Some((6, 3)));
        // Select a PDF entry, then collapse the PDF group: the entry leaves the selection, the count stays complete.
        // Chọn một mục PDF rồi thu gọn nhóm PDF: mục rời vùng chọn, đếm vẫn đủ.
        ngan.dat_chon(ngan.hang_cua("b.pdf"));
        ngan.bat_tat_nhom(1);
        assert!(ngan.cac_nhom()[1].dong);
        assert_eq!((ngan.so_hien(), ngan.so_sau_loc(), ngan.so_chon()), (4, 6, 0));
        assert_eq!(ngan.dong_hien(1).len(), 3 + 4);
        assert_eq!(ngan.dong_cua_hang(1, 1), Some((4, 3)), "c.txt đứng sau hai tiêu đề và một mục");
        // Expand again; remove grouping.
        // Mở lại; bỏ nhóm.
        ngan.bat_tat_nhom(1);
        assert_eq!(ngan.so_hien(), 6);
        ngan.dat_nhom(NhomTheo::Khong);
        assert!(ngan.cac_nhom().is_empty());
        assert_eq!(ngan.muc_hien(0).unwrap().ten, "Thư mục");
    }

    #[test]
    fn nap_thuoc_tinh_roi_sap_va_nhom() {
        let mut ngan = ngan_mau();
        ngan.dat_nhom(NhomTheo::Khong);
        assert!(ngan.cot_can_nap().is_empty());
        ngan.dat_sap_xep(SapXep { cot: Cot::Them(8), giam: false });
        let so_tep = (0..ngan.so_hien()).filter(|&i| !ngan.muc_hien(i).unwrap().la_thu_muc).count();
        assert!(so_tep >= 2);
        // Nothing known: one file at a time is asked for, nothing re-sorted.
        // Chưa biết gì: mỗi lần hỏi một tệp, chưa sắp lại.
        let (thieu, xong) = ngan.nap_gia_tri(1, |_, _, _| None);
        assert!(thieu.len() == 1 && !xong && ngan.dang_nap());
        // All known (longest name first): sorted once, then nothing left to do.
        // Đã biết hết (tên dài nhất trước): sắp một lần, rồi không còn việc gì.
        let lay = |_: &Path, m: &MucTep, cot: &[i32]| {
            let so = -(m.ten.chars().count() as f64);
            Some(cot.iter().map(|c| (*c, GiaTriThem { khoa: Some(KhoaThem::So(so)), chu: format!("{so}") })).collect())
        };
        let (thieu, xong) = ngan.nap_gia_tri(64, lay);
        assert!(thieu.is_empty() && xong && !ngan.dang_nap());
        let dai: Vec<usize> = (0..ngan.so_hien()).filter_map(|i| ngan.muc_hien(i)).filter(|m| !m.la_thu_muc).map(|m| m.ten.chars().count()).collect();
        assert!(dai.windows(2).all(|w| w[0] >= w[1]), "{dai:?}");
        assert!(!ngan.nap_gia_tri(64, lay).1);
        // Grouped by the same property: groups follow the value, not the text ("-10" before "-9").
        // Nhóm theo cùng thuộc tính: nhóm theo giá trị, không theo chữ ("-10" trước "-9").
        ngan.dat_nhom(NhomTheo::Them(8));
        let nhan: Vec<f64> = ngan.cac_nhom().iter().filter_map(|n| n.nhan.parse().ok()).collect();
        assert!(!nhan.is_empty() && nhan.windows(2).all(|w| w[0] < w[1]), "{nhan:?}");
    }

    #[test]
    fn bo_chon_dao_chon_ctrl_space_go_nhanh() {
        let mut ngan = ngan_mau();
        ngan.bam_chon(1, false, false);
        ngan.dao_chon();
        assert_eq!(ngan.cac_hang_chon(), [0, 2, 3]);
        ngan.bo_chon_het();
        assert_eq!(ngan.so_chon(), 0);
        assert_eq!(ngan.chon(), Some(1), "hàng trỏ giữ nguyên");
        ngan.dao_chon_tro();
        ngan.doi_chon_mo_rong(0);
        ngan.bam_chon(3, true, false);
        ngan.dao_chon_tro();
        assert_eq!(ngan.cac_hang_chon(), [1]);
        // Typing "MẶ" → "ma": Mặt bằng.dwg; typing "b": the next bao cáo.
        // Gõ "MẶ" → "ma": Mặt bằng.dwg; gõ "b": bao cáo kế tiếp.
        assert!(ngan.go_nhanh_toi("ma"));
        assert_eq!(ngan.muc_chon().unwrap().ten, "Mặt bằng.dwg");
        assert!(ngan.go_nhanh_toi("b"));
        assert_eq!(ngan.muc_chon().unwrap().ten, "Báo cáo tiến độ.docx");
        assert!(ngan.go_nhanh_toi("b"));
        assert_eq!(ngan.muc_chon().unwrap().ten, "bao_cao_T10.docx");
        assert!(!ngan.go_nhanh_toi("zz"));
    }

    #[test]
    fn quet_chon_thay_them_dao() {
        let mut ngan = ngan_mau();
        ngan.chon_quet(&[1, 2], HashSet::new(), false);
        assert_eq!((ngan.cac_hang_chon(), ngan.chon()), (vec![1, 2], Some(1)));
        // Shift adds to the kept selection, Ctrl toggles; rows past the end are ignored.
        // Shift thêm vào vùng chọn giữ lại, Ctrl đảo; hàng quá cuối thì bỏ qua.
        let giu = ngan.khoa_dang_chon().clone();
        ngan.chon_quet(&[2, 3, 99], giu.clone(), false);
        assert_eq!(ngan.cac_hang_chon(), [1, 2, 3]);
        ngan.chon_quet(&[2, 3], giu.clone(), true);
        assert_eq!(ngan.cac_hang_chon(), [1, 3]);
        ngan.chon_quet(&[], giu, true);
        assert_eq!(ngan.cac_hang_chon(), [1, 2]);
    }

    #[test]
    fn ap_xem_thu_muc_va_lam_moi_ngam() {
        let mut ngan = ngan_mau();
        ngan.dat_chon(Some(2));
        let x = XemThuMuc { kieu: xem::kieu::LON, sap_xep: SapXep { cot: Cot::Ten, giam: true }, nhom: NhomTheo::Khong };
        ngan.ap_xem(x);
        assert_eq!(ngan.xem(), x);
        assert_eq!(ngan.muc_hien(1).unwrap().ten, "Mặt bằng.dwg");
        assert_eq!(ngan.muc_chon().unwrap().ten, "bao_cao_T10.docx");
        // View mode changed after the request was sent: the returned result is re-sorted by the new mode.
        // Kiểu xem đổi sau khi gửi yêu cầu: kết quả về được sắp lại theo kiểu mới.
        let yc = ngan.di_toi(PathBuf::from(r"X:\b"));
        ngan.ap_xem(XemThuMuc::mac_dinh(xem::kieu::CHI_TIET));
        assert!(ngan.nhan(ket_qua(&yc, &[("z.txt", false), ("a.txt", false)])));
        assert_eq!(ngan.muc_hien(0).unwrap().ten, "a.txt");
        // Quiet refresh: no "loading", selection kept; older results are dropped.
        // Làm mới lặng lẽ: không "đang tải", giữ vùng chọn; kết quả cũ hơn bị bỏ.
        ngan.dat_chon(Some(1));
        let yc = ngan.lam_moi_ngam().unwrap();
        assert!(!ngan.dang_tai());
        assert!(ngan.nhan(ket_qua(&yc, &[("z.txt", false), ("a.txt", false), ("m.txt", false)])));
        assert_eq!(ngan.muc_chon().unwrap().ten, "z.txt");
        assert_eq!(ngan.so_hien(), 3);
        let _ = ngan.dat_tim("a");
        assert!(ngan.lam_moi_ngam().is_none(), "đang tìm thì không làm mới ngầm");
    }
}
