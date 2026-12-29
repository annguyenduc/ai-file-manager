//! Controller: holds the core state, runs listing on a background thread and
//! pushes state into the UI properties.
//!
//! `RefCell` borrowing convention: every state change is wrapped in `sua` (mutable
//! borrow, released immediately), and only then is `dong_bo` (shared borrow) called, so Slint
//! never asks for data while a mutable borrow is held.
//! Bộ điều khiển: giữ trạng thái của lõi, chạy việc liệt kê ở luồng nền và
//! đẩy trạng thái sang các thuộc tính của giao diện.
//!
//! Quy ước mượn `RefCell`: mọi thay đổi trạng thái gói trong `sua` (mượn
//! ghi rồi trả ngay), sau đó mới gọi `dong_bo` (mượn đọc) để Slint không bao
//! giờ hỏi dữ liệu trong lúc đang mượn ghi.

use crate::mo_hinh::MoHinhNgan;
use crate::{bieu_tuong_tep, dung_luong, hinh_xem, tim_ca_may, tim_thu_muc, trang_ao, CuaSo, DongChiTietGD, LoiTatGD, ManhDiaChi, NganGD, TabGD, XemTruocGD, GD};
use loi::{dinh_dang, he_thong};
use loi::ngan::HanhDongMo;
use loi::he_thong::LoiTat;
use loi::vi_tri_ao::{self, ViTriAo};
use loi::{KetQuaLietKe, LoTim, Ngan, TrangThai, YeuCauLietKe};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

thread_local! {
    /// Test runs: when each pane's last listing request was sent (pane id → time).
    /// Chạy thử: yêu cầu liệt kê gần nhất của mỗi ngăn được gửi lúc nào (mã ngăn → lúc).
    static LUC_YEU_CAU: RefCell<std::collections::HashMap<u64, std::time::Instant>> = RefCell::new(std::collections::HashMap::new());
    /// Controller of the UI thread, so results from background threads can find their way back.
    /// Bộ điều khiển của luồng giao diện, để kết quả từ luồng nền tìm về.
    static BO: RefCell<Option<Rc<BoDieuKhien>>> = const { RefCell::new(None) };
    /// Watches the set of drive letters (USB stick plugged / removed, network drive mapped).
    /// Theo dõi tập ký tự ổ đĩa (cắm / rút USB, gắn ổ mạng).
    static HEN_O_DIA: Timer = Timer::default();
}

/// Every 2 s compares the drive-letter mask (a cheap call); on change rebuilds This PC's drives
/// in the navigation pane and the folder tree, like File Explorer reacting to WM_DEVICECHANGE.
/// Mỗi 2 giây so mặt nạ ký tự ổ (lời gọi rẻ); đổi thì dựng lại các ổ của Máy này ở ngăn điều
/// hướng và cây thư mục, như File Explorer phản ứng với WM_DEVICECHANGE.
fn theo_doi_o_dia() {
    use windows_sys::Win32::Storage::FileSystem::GetLogicalDrives;
    let truoc = std::cell::Cell::new(unsafe { GetLogicalDrives() });
    HEN_O_DIA.with(|t| {
        t.start(TimerMode::Repeated, Duration::from_secs(2), move || {
            let nay = unsafe { GetLogicalDrives() };
            if nay != truoc.get() {
                truoc.set(nay);
                if let Some(bo) = bo_hien_tai() {
                    bo.dung_lai_loi_tat();
                    bo.tai_lai_noi(|d| vi_tri_ao::cua(d) == Some(ViTriAo::MayNay));
                }
            }
            // Phones and cameras have no drive letter. / Điện thoại, máy ảnh không có chữ ổ.
            if let Some(bo) = bo_hien_tai() {
                crate::thiet_bi::nhip(&bo);
            }
        })
    });
}

pub struct BoDieuKhien {
    ui: slint::Weak<CuaSo>,
    pub trang_thai: Rc<RefCell<TrangThai>>,
    mo_hinh: [Rc<MoHinhNgan>; 2],
    tab_gd: Rc<VecModel<TabGD>>,
    manh_gd: Rc<VecModel<ManhDiaChi>>,
    dong_gd: Rc<VecModel<SharedString>>,
    /// Path last written into the address bar, so it is not overwritten while the user is typing.
    /// Đường dẫn đã đặt vào ô địa chỉ lần trước, để không ghi đè lúc người dùng đang gõ.
    dia_chi_cu: RefCell<String>,
    hen_gio_thong_bao: Timer,
    /// Where new tabs open (Home or This PC, per settings).
    /// Nơi mở của tab mới (Trang chủ hoặc Máy này, theo cài đặt).
    thu_muc_tab_moi: RefCell<PathBuf>,
    /// Left navigation pane: fixed shortcuts, pinned folders, drives.
    /// Ngăn điều hướng trái: lối tắt cố định, thư mục ghim, ổ đĩa.
    loi_tat_gd: Rc<VecModel<LoiTatGD>>,
    /// Folders pinned to Quick access (read in the background).
    /// Thư mục đã ghim ở Truy cập nhanh (đọc ở nền).
    ghim: RefCell<Vec<LoiTat>>,
    /// Allows asking Windows to open files (off in self-capture, self-measure and script modes).
    /// Cho phép nhờ Windows mở tệp (tắt ở chế độ tự chụp, tự đo, kịch bản).
    pub(crate) cho_mo_tep: bool,
    /// Extra callback invoked each time a listing result arrives (used by the auto-run mode).
    /// Việc gọi thêm mỗi khi một kết quả liệt kê đã về (dùng cho chế độ tự chạy).
    khi_tai_xong: RefCell<Option<Rc<dyn Fn()>>>,
    /// Left pane id of the tab that was shown when the gear opened Settings: pressing the gear
    /// again goes back to it.
    /// Mã ngăn trái của tab đang xem lúc nút bánh răng mở Cài đặt: bấm bánh răng lần nữa là quay
    /// về tab đó.
    tab_truoc_cai_dat: Cell<Option<u64>>,
    /// Folders of the tabs closed in this window, newest last: Ctrl+Shift+T reopens them one by one.
    /// Thư mục của các tab đã đóng trong cửa sổ này, mới nhất ở cuối: Ctrl+Shift+T mở lại từng cái.
    tab_da_dong: RefCell<Vec<PathBuf>>,
}

/// Closed tabs remembered per window.
/// Số tab đã đóng được nhớ cho mỗi cửa sổ.
const TOI_DA_TAB_DA_DONG: usize = 20;

fn chuoi(duong: &Path) -> SharedString {
    duong.to_string_lossy().as_ref().into()
}

/// Resets a small model only when the content actually differs, avoiding useless UI rebuilds.
/// Đặt lại mô hình nhỏ chỉ khi nội dung thật sự khác, tránh dựng lại giao diện vô ích.
fn dat_neu_khac<T: Clone + PartialEq + 'static>(mo_hinh: &VecModel<T>, moi: Vec<T>) {
    if mo_hinh.row_count() != moi.len() || mo_hinh.iter().zip(moi.iter()).any(|(a, b)| a != *b) {
        mo_hinh.set_vec(moi);
    }
}

/// The address bar segments with paths to click and jump up to. More than `toi_da`
/// segments makes the first one "…" (clicking it goes to the folder just above the second segment).
/// Các mảnh của ô địa chỉ kèm đường dẫn để bấm nhảy lên. Nhiều hơn `toi_da`
/// mảnh thì mảnh đầu là "…" (bấm vào là lên thư mục ngay trên mảnh thứ hai).
fn manh_dia_chi(duong: &Path, toi_da: usize) -> Vec<ManhDiaChi> {
    if let Some(vt) = vi_tri_ao::cua(duong) {
        return vec![ManhDiaChi { ten: vt.ten().into(), duong_dan: chuoi(duong) }];
    }
    // Library: "Libraries › name" like File Explorer.
    // Thư viện: "Thư viện › tên" như File Explorer.
    if vi_tri_ao::la_thu_vien(duong) {
        return vec![
            ManhDiaChi { ten: ViTriAo::ThuVien.ten().into(), duong_dan: chuoi(&ViTriAo::ThuVien.duong()) },
            ManhDiaChi { ten: vi_tri_ao::ten_thu_vien(duong).into(), duong_dan: chuoi(duong) },
        ];
    }
    // Phone: "This PC › phone › storage › ...". / Điện thoại: "Máy này › điện thoại › bộ nhớ › ...".
    if vi_tri_ao::la_thiet_bi(duong) {
        return rut_manh(manh_thiet_bi(duong), toi_da);
    }
    // Network path (`\\computer\share\...`): "Network › computer › share › ..." like File Explorer.
    // Đường dẫn mạng (`\\máy\chia_sẻ\...`): "Mạng › máy › chia sẻ › ..." như File Explorer.
    let s = duong.to_string_lossy();
    if let Some(con) = s.strip_prefix(r"\\").filter(|c| !c.starts_with(['?', '.'])) {
        let phan: Vec<&str> = con.split('\\').filter(|p| !p.is_empty()).collect();
        let mut tat_ca = vec![ManhDiaChi { ten: ViTriAo::Mang.ten().into(), duong_dan: chuoi(&ViTriAo::Mang.duong()) }];
        for i in 0..phan.len() {
            tat_ca.push(ManhDiaChi { ten: phan[i].into(), duong_dan: format!(r"\\{}", phan[..=i].join(r"\")).into() });
        }
        return rut_manh(tat_ca, toi_da);
    }
    let mut tat_ca: Vec<ManhDiaChi> = duong
        .ancestors()
        .map(|a| {
            let ten = match a.file_name() {
                Some(ten) => ten.to_string_lossy().into_owned(),
                None => a.to_string_lossy().trim_end_matches('\\').to_string(),
            };
            ManhDiaChi { ten: ten.into(), duong_dan: chuoi(a) }
        })
        .collect();
    // Path with a drive: the first segment is "This PC" (like File Explorer).
    // Đường dẫn có ổ đĩa: mảnh đầu là "Máy này" (như File Explorer).
    if duong.to_str().is_some_and(|s| s.as_bytes().get(1) == Some(&b':')) {
        tat_ca.push(ManhDiaChi { ten: ViTriAo::MayNay.ten().into(), duong_dan: chuoi(&ViTriAo::MayNay.duong()) });
    }
    tat_ca.reverse();
    rut_manh(tat_ca, toi_da)
}

/// Address segments of a folder on a device, This PC first.
/// Các mảnh địa chỉ của một thư mục trên thiết bị, Máy này đứng đầu.
pub(crate) fn manh_thiet_bi(duong: &Path) -> Vec<ManhDiaChi> {
    let phan = vi_tri_ao::manh_thiet_bi(duong).unwrap_or_default();
    let mut tat_ca = vec![ManhDiaChi { ten: ViTriAo::MayNay.ten().into(), duong_dan: chuoi(&ViTriAo::MayNay.duong()) }];
    for i in 0..phan.len() {
        tat_ca.push(ManhDiaChi { ten: phan[i].as_str().into(), duong_dan: format!("{}\\{}", vi_tri_ao::THIET_BI, phan[..=i].join("\\")).into() });
    }
    tat_ca
}

/// Keeps the last `toi_da` segments, the first one becoming "…" (goes to the folder above).
/// Giữ `toi_da` mảnh cuối, mảnh đầu thành "…" (lên thư mục phía trên).
fn rut_manh(mut tat_ca: Vec<ManhDiaChi>, toi_da: usize) -> Vec<ManhDiaChi> {
    if tat_ca.len() <= toi_da {
        return tat_ca;
    }
    let dau = tat_ca.len() - toi_da;
    let mut manh = vec![ManhDiaChi { ten: "…".into(), duong_dan: tat_ca[dau - 1].duong_dan.clone() }];
    manh.extend(tat_ca.drain(dau..));
    manh
}

/// Info for the "Preview" pane: the selected item of the active pane, with
/// a 256 image from the preview store if the file type has one.
/// Thông tin cho khung "Xem trước": mục đang chọn của ngăn hoạt động, kèm
/// hình 256 từ kho xem trước nếu loại tệp có hình.
fn xem_truoc(ngan: &Ngan, hien: bool) -> XemTruocGD {
    if ngan.so_chon() > 1 {
        return xem_nhieu(ngan);
    }
    match ngan.muc_chon() {
        Some(muc) => {
            let thu_muc = ngan.thu_muc_cua(muc);
            let duong = muc.phu.as_ref().map(|p| p.duong.clone()).filter(|d| !d.as_os_str().is_empty()).unwrap_or_else(|| thu_muc.join(&muc.ten));
            let chi_tiet: Vec<DongChiTietGD> = crate::chi_tiet::cua(&thu_muc, muc, true)
                .into_iter()
                .map(|(nhan, gia_tri)| DongChiTietGD { nhan: nhan.into(), gia_tri: gia_tri.into() })
                .collect();
            XemTruocGD {
                ten: muc.ten.as_str().into(),
                loai: muc.loai.as_str().into(),
                kich_thuoc: dinh_dang::kich_thuoc_muc(muc).into(),
                ngay: dinh_dang::ngay_sua_muc(muc).into(),
                bieu_tuong: bieu_tuong_tep::trong_ngan(ngan, muc, true),
                chi_tiet: ModelRc::new(VecModel::from(chi_tiet)),
                ..hinh_xem::xem_mot(&duong, muc, hien)
            }
        }
        None => XemTruocGD {
            co_chon: false,
            thu_muc: ngan.tieu_de().into(),
            so_muc: crate::xem_gd::n_muc(ngan.so_hien(), &ngan.so_hien().to_string()).into(),
            ..Default::default()
        },
    }
}

/// Path of the single selected file (not a folder) of the pane. / Đường dẫn tệp duy nhất đang chọn (không phải thư mục) của ngăn.
fn duong_tep_chon(ngan: &Ngan) -> Option<std::path::PathBuf> {
    if ngan.so_chon() != 1 {
        return None;
    }
    let muc = ngan.muc_chon().filter(|m| !m.la_thu_muc)?;
    Some(muc.phu.as_ref().map(|p| p.duong.clone()).filter(|d| !d.as_os_str().is_empty()).unwrap_or_else(|| ngan.thu_muc_cua(muc).join(&muc.ten)))
}

/// "Preview" pane when multiple items are selected: item count, total size of the files.
/// Folders do not count their contents' size (that needs walking the whole tree, possibly very slow).
/// Khung "Xem trước" khi chọn nhiều mục: số mục, tổng dung lượng các tệp.
/// Thư mục không tính dung lượng bên trong (phải duyệt cả cây, có thể rất lâu).
fn xem_nhieu(ngan: &Ngan) -> XemTruocGD {
    let muc = ngan.cac_muc_chon();
    let so_thu_muc = muc.iter().filter(|m| m.la_thu_muc).count();
    let so_tep = muc.len() - so_thu_muc;
    let tong: u64 = muc.iter().filter(|m| !m.la_thu_muc).map(|m| m.kich_thuoc).sum();
    // English: "1 file" / "3 files", "1 folder" / "2 folders".
    // Tiếng Anh có số ít / số nhiều.
    let tep_en = if so_tep == 1 { "file" } else { "files" };
    let tm_en = if so_thu_muc == 1 { "folder" } else { "folders" };
    let gom = match (so_tep, so_thu_muc) {
        (t, 0) => loi::trf!("{t} {tep_en}", "{t} tệp"),
        (0, d) => loi::trf!("{d} {tm_en}", "{d} thư mục"),
        (t, d) => loi::trf!("{t} {tep_en}, {d} {tm_en}", "{t} tệp, {d} thư mục"),
    };
    XemTruocGD {
        so_chon: muc.len() as i32,
        tong: dinh_dang::kich_thuoc(tong).into(),
        so_muc: gom.into(),
        chu_tong: if so_thu_muc > 0 { loi::ngon_ngu::tr("The total doesn't include the contents of folders.", "Tổng chưa tính dung lượng bên trong các thư mục.").into() } else { SharedString::new() },
        ..Default::default()
    }
}

/// Page number used by the UI (`NganGD.ao`, `TabGD.ao`): 0 folder, 1 Home, 2 This PC, 3 Settings, 4 Recycle Bin, 6 Network, 7 Libraries.
/// Số trang dùng ở giao diện (`NganGD.ao`, `TabGD.ao`): 0 thư mục, 1 Trang chủ, 2 Máy này, 3 Cài đặt, 4 Thùng rác, 6 Mạng, 7 Thư viện.
fn so_ao(ao: Option<ViTriAo>) -> i32 {
    match ao {
        None => 0,
        Some(ViTriAo::TrangChu) => 1,
        Some(ViTriAo::MayNay) => 2,
        Some(ViTriAo::CaiDat) => 3,
        Some(ViTriAo::ThungRac) => 4,
        Some(ViTriAo::Mang) => 6,
        Some(ViTriAo::ThuVien) => 7,
    }
}

/// Tab title: the folder name, or its full path with Folder Options ▸ "Display the full path in
/// the title bar" (virtual pages and libraries keep their names).
/// Tên tab: tên thư mục, hoặc cả đường dẫn khi bật Folder Options ▸ "Hiện đường dẫn đầy đủ"
/// (trang ảo và thư viện vẫn giữ tên).
fn tieu_de_tab(tab: &loi::tab::Tab) -> String {
    let ngan = &tab.ngan[0];
    if crate::tuy_chon::bat(crate::tuy_chon::TuyChon::DuongDanDayDu) && ngan.vi_tri_ao().is_none() && !loi::vi_tri_ao::la_thu_vien(ngan.duong_dan()) {
        return vi_tri_ao::chu_thiet_bi(ngan.duong_dan()).unwrap_or_else(|| ngan.duong_dan().to_string_lossy().into_owned());
    }
    tab.tieu_de()
}

fn ngan_gd(ngan: &Ngan, so_cot: usize) -> NganGD {
    let (chon_dong, nhom_truoc) = match ngan.chon() {
        Some(h) if !ngan.cac_nhom().is_empty() => ngan.dong_cua_hang(h, so_cot).map_or((-1, 0), |(d, n)| (d as i32, n as i32)),
        _ => (-1, 0),
    };
    NganGD {
        kieu: ngan.kieu_xem() as i32,
        co_nhom: !ngan.cac_nhom().is_empty(),
        chon_dong,
        nhom_truoc,
        chon_het: ngan.so_hien() > 0 && ngan.so_chon() == ngan.so_hien(),
        tieu_de: ngan.tieu_de().into(),
        cha: ngan.ten_cha().into(),
        duong_dan: chuoi(ngan.duong_dan()),
        chon: ngan.chon().map(|hang| hang as i32).unwrap_or(-1),
        loi: ngan.loi().unwrap_or("").into(),
        dang_tai: ngan.dang_tai(),
        co_len: ngan.co_the_len(),
        cot: ngan.sap_xep().cot.so(),
        giam: ngan.sap_xep().giam,
        so_hang: ngan.so_hien() as i32,
        dang_loc: !ngan.loc().trim().is_empty(),
        la_tim: false,
        cau_trong: SharedString::new(),
        tim_tm: ngan.dang_o_tim(),
        ao: so_ao(ngan.vi_tri_ao()),
        may_chu: loi::vi_tri_ao::la_may_chu(ngan.duong_dan()) || loi::vi_tri_ao::la_thu_vien(ngan.duong_dan()) || loi::vi_tri_ao::la_goc_thiet_bi(ngan.duong_dan()),
        thiet_bi: crate::thiet_bi::la(ngan.duong_dan()),
        noi: ngan.noi().into(),
        cuon_ve: ngan.cuon_ve().unwrap_or(-1.0),
        so_khoi_dau: (0..ngan.so_hien()).filter(|&i| ngan.muc_hien(i).and_then(|m| m.phu.as_ref()).is_some_and(|p| p.khoi == trang_ao::KHOI_DAU)).count() as i32,
    }
}

const NHOM_GHIM: i32 = he_thong::NhomLoiTat::Ghim as i32;
const NHOM_QUEN: i32 = he_thong::NhomLoiTat::QuenThuoc as i32;
const NHOM_DAM_MAY: i32 = he_thong::NhomLoiTat::DamMay as i32;

/// The clusters whose rows the user reorders: pinned, personal, cloud (one after the other).
/// Các cụm mà người dùng đổi được thứ tự hàng: đã ghim, cá nhân, đám mây (đứng nối nhau).
fn la_cum(l: &LoiTatGD) -> bool {
    matches!(l.nhom, NHOM_GHIM | NHOM_QUEN | NHOM_DAM_MAY)
}

/// Navigation pane items, in the order Quick access shows them: Home and the Desktop, This PC and
/// the other places (Libraries, Network), then the pinned folders, the personal folders, the cloud
/// places (each cluster in the order the user set), then the drives (the roots of the Folder tree).
/// A pinned folder that lives in a cloud service goes with the cloud places. `doc_nhan` is off in
/// self-capture mode (drive labels are not read).
/// Mục của ngăn điều hướng, theo thứ tự Truy cập nhanh hiện: Trang chủ và Màn hình nền, Máy này
/// cùng các nơi khác (Thư viện, Mạng), rồi thư mục ghim, thư mục cá nhân, các nơi đám mây (mỗi cụm
/// theo thứ tự người dùng đã xếp), rồi các ổ đĩa (gốc của Cây thư mục). Thư mục ghim nằm ở một dịch
/// vụ đám mây thì đứng cùng cụm đám mây. `doc_nhan` tắt ở chế độ tự chụp (không đọc nhãn ổ).
fn dung_loi_tat(ghim: &[LoiTat], doc_nhan: bool) -> Vec<LoiTatGD> {
    use he_thong::NhomLoiTat;
    // Pinned folders that already have their own place (personal folders, OneDrive) appear once.
    // Thư mục ghim đã có chỗ riêng (thư mục cá nhân, OneDrive) chỉ hiện một lần.
    let co_dinh = he_thong::loi_tat();
    let dam_may = crate::dam_may::DamMay::doc();
    let (ghim_may, ghim): (Vec<LoiTat>, Vec<LoiTat>) = trang_ao::ghim_dieu_huong(ghim, &co_dinh).into_iter().partition(|l| dam_may.co(&l.duong_dan));
    let nhom = |n: NhomLoiTat| co_dinh.iter().filter(move |l| l.nhom == n).cloned();
    // Each cluster in the order the user set.
    // Mỗi cụm theo thứ tự người dùng đã xếp.
    let thu_tu = crate::cai_dat::thu_tu_loi_tat();
    let mut nhanh = he_thong::xep_loi_tat(ghim, &thu_tu);
    nhanh.extend(he_thong::xep_loi_tat(nhom(NhomLoiTat::QuenThuoc).collect(), &thu_tu));
    nhanh.extend(he_thong::xep_loi_tat(nhom(NhomLoiTat::DamMay).chain(ghim_may.into_iter().map(|l| LoiTat { nhom: NhomLoiTat::DamMay, ..l })).collect(), &thu_tu));
    // Folder Options ▸ Navigation pane ▸ Show This PC / Show Network. The drives are always read:
    // they are the Folder tree.
    // Folder Options ▸ Ngăn điều hướng ▸ Hiện Máy này / Hiện Mạng. Ổ đĩa luôn được đọc: chúng là
    // Cây thư mục.
    use crate::tuy_chon::{bat, TuyChon};
    let (hien_may_nay, hien_mang) = (bat(TuyChon::HienMayNay), bat(TuyChon::HienMang));
    let mut ds: Vec<LoiTatGD> = nhom(NhomLoiTat::Dau)
        .chain(nhom(NhomLoiTat::MayNay).filter(|_| hien_may_nay))
        .chain(he_thong::loi_tat_cuoi(crate::cai_dat::hien_thu_vien()).into_iter().filter(|l| hien_mang || l.bieu_tuong != he_thong::BieuTuongLoiTat::Mang))
        .chain(nhanh)
        .chain(he_thong::o_dia(doc_nhan))
        .chain(crate::thiet_bi::loi_tat())
        .map(|l| {
            let (da_dung, mo_ta) = match l.bieu_tuong {
                he_thong::BieuTuongLoiTat::ODia => dung_luong::cua_o(&l.duong_dan).unwrap_or((-1.0, String::new())),
                _ => (-1.0, String::new()),
            };
            LoiTatGD {
                ten: l.ten.into(),
                duong_dan: chuoi(&l.duong_dan),
                bieu_tuong: l.bieu_tuong as i32,
                hinh: bieu_tuong_tep::rieng_cua(&l.duong_dan).unwrap_or_default(),
                nhom: l.nhom as i32,
                da_dung,
                mo_ta: mo_ta.into(),
                cum_dau: -1,
                cum_cuoi: -1,
            }
        })
        .collect();
    ghi_cum(&mut ds);
    ds
}

/// Writes into each row of a cluster the first and last row of that cluster (dragging stays inside).
/// Ghi vào mỗi hàng của một cụm hàng đầu và hàng cuối của cụm đó (kéo chỉ ở trong đó).
fn ghi_cum(ds: &mut [LoiTatGD]) {
    for n in [NHOM_GHIM, NHOM_QUEN, NHOM_DAM_MAY] {
        let (Some(dau), Some(cuoi)) = (ds.iter().position(|l| l.nhom == n), ds.iter().rposition(|l| l.nhom == n)) else { continue };
        for l in ds[dau..=cuoi].iter_mut() {
            (l.cum_dau, l.cum_cuoi) = (dau as i32, cuoi as i32);
        }
    }
}

/// Controller of the UI thread (for modules receiving results from background threads).
/// Bộ điều khiển của luồng giao diện (cho các mô-đun nhận kết quả từ luồng nền).
fn la_tab_cai_dat(tab: &loi::tab::Tab) -> bool {
    tab.la_cai_dat()
}

pub fn bo_hien_tai() -> Option<Rc<BoDieuKhien>> {
    BO.with(|o| o.borrow().clone())
}

impl BoDieuKhien {
    /// Builds the controller, binds the models to the UI and starts listing the initial folder.
    /// Dựng bộ điều khiển, gắn mô hình vào giao diện và bắt đầu liệt kê thư mục đầu.
    pub fn moi(ui: &CuaSo, thu_muc: PathBuf, cho_mo_tep: bool) -> Rc<Self> {
        let (trang_thai, yeu_cau) = TrangThai::moi(thu_muc.clone());
        let trang_thai = Rc::new(RefCell::new(trang_thai));
        let bo = Rc::new(BoDieuKhien {
            ui: ui.as_weak(),
            mo_hinh: [Rc::new(MoHinhNgan::moi(trang_thai.clone(), 0)), Rc::new(MoHinhNgan::moi(trang_thai.clone(), 1))],
            trang_thai,
            tab_gd: Rc::new(VecModel::default()),
            manh_gd: Rc::new(VecModel::default()),
            dong_gd: Rc::new(VecModel::default()),
            dia_chi_cu: RefCell::new(String::new()),
            hen_gio_thong_bao: Timer::default(),
            thu_muc_tab_moi: RefCell::new(ViTriAo::TrangChu.duong()),
            loi_tat_gd: Rc::new(VecModel::default()),
            ghim: RefCell::new(Vec::new()),
            cho_mo_tep,
            khi_tai_xong: RefCell::new(None),
            tab_truoc_cai_dat: Cell::new(None),
            tab_da_dong: RefCell::new(Vec::new()),
        });
        BO.with(|o| *o.borrow_mut() = Some(bo.clone()));
        // File icons arriving from the background thread: redraw both lists and the preview pane.
        // Biểu tượng tệp về từ luồng nền: vẽ lại hai danh sách và khung xem trước.
        let yeu = Rc::downgrade(&bo);
        let ve_lai: Rc<dyn Fn()> = Rc::new(move || {
            if let Some(bo) = yeu.upgrade() {
                bo.dat_lai_hang();
                bo.dong_bo();
            }
            if let Some(bo) = yeu.upgrade() {
                bo.gan_hinh_loi_tat();
            }
            crate::cay_thu_muc::khi_co_bieu_tuong();
        });
        bieu_tuong_tep::dat_khi_co(ve_lai.clone());
        // Preview images arriving from the store: redraw the same way.
        // Hình xem trước về từ kho: cũng vẽ lại như vậy.
        hinh_xem::dat_khi_doi(ve_lai);

        let gd = ui.global::<GD>();
        gd.set_tab(ModelRc::from(bo.tab_gd.clone()));
        gd.set_manh_dia_chi(ModelRc::from(bo.manh_gd.clone()));
        gd.set_trang_thai(ModelRc::from(bo.dong_gd.clone()));
        gd.set_hang_trai(ModelRc::from(bo.mo_hinh[0].clone()));
        gd.set_hang_phai(ModelRc::from(bo.mo_hinh[1].clone()));
        // Auto-run mode (with screenshots) reads neither drive labels nor pinned folders.
        // Chế độ tự chạy (có chụp hình) không đọc nhãn ổ đĩa, không đọc thư mục ghim.
        crate::cay_thu_muc::khoi_tao(ui);
        bo.dat_loi_tat(dung_loi_tat(&[], cho_mo_tep));
        gd.set_loi_tat(ModelRc::from(bo.loi_tat_gd.clone()));
        bo.lam_moi_ghim();
        if cho_mo_tep || crate::thiet_bi::che_do_thu() {
            theo_doi_o_dia();
            // A phone already plugged in shows without waiting for the timer.
            // Điện thoại cắm sẵn hiện ra ngay, không phải chờ nhịp hẹn giờ.
            crate::thiet_bi::nhip(&bo);
        }

        bo.chay(yeu_cau);
        bo.dong_bo();
        bo
    }

    /// Sets the extra callback run each time a listing result reaches the UI.
    /// Đặt việc gọi thêm sau mỗi lần một kết quả liệt kê về tới giao diện.
    pub fn dat_khi_tai_xong(&self, viec: Rc<dyn Fn()>) {
        *self.khi_tai_xong.borrow_mut() = Some(viec);
    }

    /// Modifies state within one short mutable borrow.
    /// Sửa trạng thái trong một lần mượn ghi ngắn.
    ///
    /// Settings never shares a tab with a second pane, whichever way it was reached.
    /// Cài đặt không bao giờ chung tab với ngăn thứ hai, dù tới bằng đường nào.
    pub fn sua<R>(&self, viec: impl FnOnce(&mut TrangThai) -> R) -> R {
        let (kq, ve_mot_ngan) = {
            let mut t = self.trang_thai.borrow_mut();
            let kq = viec(&mut t);
            (kq, t.giu_cai_dat_mot_ngan())
        };
        if ve_mot_ngan {
            self.dat_lai_hang();
        }
        kq
    }

    // ----- Background thread -----
    // ----- Luồng nền -----

    /// Runs a listing request on a background thread; the result returns to the UI thread.
    /// Chạy một yêu cầu liệt kê ở luồng nền; kết quả quay về luồng giao diện.
    pub fn chay(&self, yeu_cau: YeuCauLietKe) {
        if !self.cho_mo_tep {
            LUC_YEU_CAU.with(|l| l.borrow_mut().insert(yeu_cau.ma_ngan, std::time::Instant::now()));
        }
        // Every new request of a pane stops that pane's previous search.
        // Mọi yêu cầu mới của một ngăn dừng lần tìm cũ của ngăn đó.
        tim_thu_muc::huy(yeu_cau.ma_ngan);
        if yeu_cau.tim.is_some() {
            tim_thu_muc::chay(yeu_cau, tim_ca_may::chi_muc_dang_mo(), |lo| {
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(bo) = BO.with(|o| o.borrow().clone()) {
                        bo.nhan_lo(lo);
                    }
                });
            });
            return;
        }
        if let Some(vt) = vi_tri_ao::cua(&yeu_cau.duong_dan) {
            let rieng_tu = !self.cho_mo_tep;
            std::thread::spawn(move || {
                let bat_dau = std::time::Instant::now();
                let kq = trang_ao::liet_ke(vt, rieng_tu);
                let ket_qua = KetQuaLietKe { ma_ngan: yeu_cau.ma_ngan, the_he: yeu_cau.the_he, ket_qua: Ok(kq.muc), ms: bat_dau.elapsed().as_secs_f64() * 1000.0 };
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(bo) = BO.with(|o| o.borrow().clone()) {
                        if let Some(g) = kq.ghim {
                            bo.dat_ghim(g);
                        }
                        bo.nhan(ket_qua);
                    }
                });
            });
            return;
        }
        // A library: its folders' items merged (giao_dien/src/thu_vien.rs).
        // Một thư viện: các mục của các thư mục của nó gộp lại (giao_dien/src/thu_vien.rs).
        if vi_tri_ao::la_thu_vien(&yeu_cau.duong_dan) {
            let rieng_tu = !self.cho_mo_tep;
            std::thread::spawn(move || {
                let bat_dau = std::time::Instant::now();
                let ket_qua = KetQuaLietKe {
                    ma_ngan: yeu_cau.ma_ngan,
                    the_he: yeu_cau.the_he,
                    ket_qua: crate::thu_vien::noi_dung(&yeu_cau.duong_dan, rieng_tu),
                    ms: bat_dau.elapsed().as_secs_f64() * 1000.0,
                };
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(bo) = BO.with(|o| o.borrow().clone()) {
                        bo.nhan(ket_qua);
                    }
                });
            });
            return;
        }
        // A phone or camera: read through the shell (giao_dien/src/thiet_bi.rs).
        // Điện thoại hay máy ảnh: đọc qua shell (giao_dien/src/thiet_bi.rs).
        if crate::thiet_bi::la(&yeu_cau.duong_dan) {
            std::thread::spawn(move || {
                let bat_dau = std::time::Instant::now();
                let ket_qua = KetQuaLietKe {
                    ma_ngan: yeu_cau.ma_ngan,
                    the_he: yeu_cau.the_he,
                    ket_qua: crate::thiet_bi::liet_ke(&yeu_cau.duong_dan, yeu_cau.sap_xep),
                    ms: bat_dau.elapsed().as_secs_f64() * 1000.0,
                };
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(bo) = BO.with(|o| o.borrow().clone()) {
                        bo.nhan(ket_qua);
                    }
                });
            });
            return;
        }
        // `\\name`: the computer's shared folders (asked from the Windows shell, not the file system).
        // `\\tên`: các thư mục chia sẻ của máy (hỏi shell của Windows, không hỏi hệ thống tệp).
        if crate::mang::la_may_chu(&yeu_cau.duong_dan) {
            std::thread::spawn(move || {
                let bat_dau = std::time::Instant::now();
                let ket_qua = KetQuaLietKe {
                    ma_ngan: yeu_cau.ma_ngan,
                    the_he: yeu_cau.the_he,
                    ket_qua: crate::mang::chia_se(&yeu_cau.duong_dan),
                    ms: bat_dau.elapsed().as_secs_f64() * 1000.0,
                };
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(bo) = BO.with(|o| o.borrow().clone()) {
                        bo.nhan(ket_qua);
                    }
                });
            });
            return;
        }
        std::thread::spawn(move || {
            let ket_qua = loi::thuc_hien(&yeu_cau);
            let _ = slint::invoke_from_event_loop(move || {
                let bo = BO.with(|o| o.borrow().clone());
                if let Some(bo) = bo {
                    bo.nhan(ket_qua);
                }
            });
        });
    }

    /// Receives a batch of in-folder search results on the UI thread. If the batch is stale
    /// (the pane changed its query, left the folder, closed the tab), stop that search source.
    /// Nhận một đợt kết quả tìm trong thư mục ở luồng giao diện. Đợt đã cũ
    /// (ngăn đã đổi câu tìm, rời thư mục, đóng tab) thì dừng nguồn tìm đó.
    fn nhan_lo(&self, lo: LoTim) {
        let ma = lo.ma_ngan;
        let (noi_nhan, tab_hien) = self.sua(|t| (t.nhan_lo(lo), t.vi_tri_tab()));
        match noi_nhan {
            Some((so_tab, so_ngan)) => {
                if so_tab == tab_hien {
                    self.mo_hinh[so_ngan].dat_lai();
                }
                self.dong_bo();
            }
            None => {
                tim_thu_muc::huy(ma);
                let con_song = self.trang_thai.borrow().cac_ma_ngan();
                tim_thu_muc::don(&con_song);
            }
        }
    }

    /// Re-reads the folders pinned to Quick access (in the background) then rebuilds the navigation pane.
    /// Đọc lại thư mục đã ghim ở Truy cập nhanh (ở nền) rồi dựng lại ngăn điều hướng.
    pub fn lam_moi_ghim(&self) {
        let rieng_tu = !self.cho_mo_tep;
        std::thread::spawn(move || {
            if let Some(g) = trang_ao::ghim_hien_tai(rieng_tu) {
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(bo) = BO.with(|o| o.borrow().clone()) {
                        bo.dat_ghim(g);
                    }
                });
            }
        });
    }

    /// Rebuilds the navigation pane entries (names follow the current language).
    /// Dựng lại các mục của ngăn điều hướng (tên theo ngôn ngữ hiện tại).
    pub fn dung_lai_loi_tat(&self) {
        let ds = dung_loi_tat(&self.ghim.borrow(), self.cho_mo_tep);
        self.dat_loi_tat(ds);
    }

    /// New icons arrived: gives the navigation entries still drawn with a glyph their Windows icon.
    /// Có biểu tượng mới: gắn biểu tượng Windows cho các mục điều hướng còn đang vẽ bằng ký tự.
    fn gan_hinh_loi_tat(&self) {
        for i in 0..self.loi_tat_gd.row_count() {
            let Some(mut l) = self.loi_tat_gd.row_data(i).filter(|l| l.hinh.size().width == 0) else { continue };
            if let Some(h) = bieu_tuong_tep::rieng_cua(Path::new(l.duong_dan.as_str())) {
                l.hinh = h;
                self.loi_tat_gd.set_row_data(i, l);
            }
        }
    }

    /// Sets the navigation entries (flat list) and the roots of the folder tree, only on change.
    /// Đặt các mục điều hướng (danh sách phẳng) và gốc của cây thư mục, chỉ khi đổi.
    fn dat_loi_tat(&self, ds: Vec<LoiTatGD>) {
        if self.loi_tat_gd.row_count() == ds.len() && self.loi_tat_gd.iter().zip(ds.iter()).all(|(a, b)| a == *b) {
            return;
        }
        crate::cay_thu_muc::dat_goc(&ds);
        self.loi_tat_gd.set_vec(ds);
    }

    /// Place of `duong` in its cluster (pinned, personal or cloud) and the size of the cluster;
    /// `None` when it is in none of them.
    /// Vị trí của `duong` trong cụm của nó (đã ghim, cá nhân hoặc đám mây) và số mục của cụm;
    /// `None` khi nó không thuộc cụm nào.
    pub fn vi_tri_nhanh(&self, duong: &Path) -> Option<(usize, usize)> {
        let khoa = he_thong::khoa_loi_tat(duong);
        let cua = |l: &LoiTatGD| he_thong::khoa_loi_tat(Path::new(l.duong_dan.as_str()));
        let nhom = self.loi_tat_gd.iter().find(|l| la_cum(l) && cua(l) == khoa)?.nhom;
        let cum: Vec<String> = self.loi_tat_gd.iter().filter(|l| l.nhom == nhom).map(|l| cua(&l)).collect();
        cum.iter().position(|k| *k == khoa).map(|i| (i, cum.len()))
    }

    /// Moves `duong` one place up (`lech` -1) or down (+1) in the Quick access group.
    /// Dời `duong` lên một chỗ (`lech` -1) hoặc xuống một chỗ (+1) trong cụm Truy cập nhanh.
    pub fn doi_cho_nhanh(&self, duong: &Path, lech: i32) {
        let khoa = he_thong::khoa_loi_tat(duong);
        let ds: Vec<LoiTatGD> = self.loi_tat_gd.iter().collect();
        let Some(tu) = ds.iter().position(|l| la_cum(l) && he_thong::khoa_loi_tat(Path::new(l.duong_dan.as_str())) == khoa) else { return };
        // The nearest row of the same cluster in that direction (the Tree shows each cluster on its own).
        // Hàng gần nhất cùng cụm theo hướng đó (Cây vẽ mỗi cụm riêng).
        let nhom = ds[tu].nhom;
        let den = if lech < 0 { (0..tu).rev().find(|&j| ds[j].nhom == nhom) } else { (tu + 1..ds.len()).find(|&j| ds[j].nhom == nhom) };
        if let Some(den) = den {
            self.xep_loi_tat(tu as i32, den as i32);
        }
    }

    /// Moves row `tu` of the Quick access group to row `den` and remembers the order.
    /// Dời hàng `tu` của cụm Truy cập nhanh tới hàng `den` và nhớ thứ tự.
    pub fn xep_loi_tat(&self, tu: i32, den: i32) {
        let ds: Vec<LoiTatGD> = self.loi_tat_gd.iter().collect();
        let Some(dau) = ds.iter().position(la_cum) else { return };
        let mut khoa: Vec<String> =
            ds.iter().filter(|l| la_cum(l)).map(|l| he_thong::khoa_loi_tat(Path::new(l.duong_dan.as_str()))).collect();
        let (Ok(tu), Ok(den)) = (usize::try_from(tu - dau as i32), usize::try_from(den - dau as i32)) else { return };
        if tu == den || tu >= khoa.len() || den >= khoa.len() {
            return;
        }
        let k = khoa.remove(tu);
        khoa.insert(den, k);
        // Saved items not shown right now (pins not read yet) keep their place.
        // Mục đã lưu mà lúc này chưa hiện (chưa đọc xong phần ghim) giữ nguyên chỗ.
        he_thong::chen_thieu(&mut khoa, &crate::cai_dat::thu_tu_loi_tat());
        crate::cai_dat::luu_thu_tu_loi_tat(&khoa);
        self.dung_lai_loi_tat();
    }

    /// Sets the navigation pane's pinned folders (rebuilds only on change).
    /// Đặt thư mục ghim của ngăn điều hướng (chỉ dựng lại khi đổi).
    fn dat_ghim(&self, ghim: Vec<LoiTat>) {
        let cu = self.ghim.borrow().iter().map(|l| (l.ten.clone(), l.duong_dan.clone())).collect::<Vec<_>>();
        let moi = ghim.iter().map(|l| (l.ten.clone(), l.duong_dan.clone())).collect::<Vec<_>>();
        if cu == moi && self.loi_tat_gd.row_count() > 0 {
            return;
        }
        let ds = dung_loi_tat(&ghim, self.cho_mo_tep);
        *self.ghim.borrow_mut() = ghim;
        self.dat_loi_tat(ds);
    }

    /// Whether the selected folder of the active pane is pinned to Quick access
    /// (`None`: there is not exactly one real folder selected).
    /// Thư mục đang chọn của ngăn hoạt động đã ghim vào Truy cập nhanh chưa
    /// (`None`: không có đúng một thư mục thật đang chọn).
    pub fn thu_muc_chon_da_ghim(&self) -> Option<(PathBuf, bool)> {
        let t = self.trang_thai.borrow();
        self.thu_muc_chon_da_ghim_cua(t.ngan_hd())
    }

    fn thu_muc_chon_da_ghim_cua(&self, ngan: &Ngan) -> Option<(PathBuf, bool)> {
        if ngan.so_chon() != 1 {
            return None;
        }
        let muc = ngan.muc_chon()?;
        if !muc.la_thu_muc {
            return None;
        }
        let duong = ngan.duong_muc(muc);
        if duong.as_os_str().is_empty() {
            return None;
        }
        let da_ghim = muc.phu.as_ref().is_some_and(|p| p.ghim) || self.da_ghim(&duong);
        Some((duong, da_ghim))
    }

    /// Whether this folder is pinned to Quick access (as last read from Windows).
    /// Thư mục này đã ghim vào Truy cập nhanh chưa (theo lần đọc gần nhất từ Windows).
    pub fn da_ghim(&self, duong: &Path) -> bool {
        trang_ao::co_ghim(&self.ghim.borrow(), duong)
    }

    /// `duong` was just pinned (`them`) or unpinned: record it at once, ahead of Windows, which
    /// updates Quick access a moment later, so the next right-click offers the right command; then
    /// read the real list twice, once Windows has caught up.
    /// `duong` vừa được ghim (`them`) hoặc bỏ ghim: ghi nhận ngay, trước Windows (Windows cập nhật
    /// Truy cập nhanh chậm hơn một chút), để lần chuột phải kế mời đúng lệnh; rồi đọc danh sách
    /// thật hai lần, khi Windows đã kịp cập nhật.
    pub fn nho_doi_ghim(&self, duong: &Path, them: bool) {
        let moi = trang_ao::ghim_sau_khi_doi(&self.ghim.borrow(), duong, them);
        self.dat_ghim(moi);
        if !self.cho_mo_tep {
            return;
        }
        for ms in [1200u64, 4000] {
            Timer::single_shot(Duration::from_millis(ms), || {
                if let Some(bo) = bo_hien_tai() {
                    bo.lam_moi_ghim();
                }
            });
        }
    }

    /// Pins / unpins the selected folder to Windows Quick access (in the background),
    /// then refreshes the navigation pane and Home if it is open.
    /// Ghim / bỏ ghim thư mục đang chọn vào Truy cập nhanh của Windows (ở nền),
    /// xong thì làm mới ngăn điều hướng và Trang chủ nếu đang mở.
    pub fn doi_ghim_chon(&self) {
        let Some((duong, da_ghim)) = self.thu_muc_chon_da_ghim() else { return };
        if !self.cho_mo_tep {
            self.bao(loi::ngon_ngu::tr("Test mode: Quick access was not changed.", "Chế độ tự thử: không đổi Truy cập nhanh."));
            return;
        }
        std::thread::spawn(move || {
            let kq = trang_ao::doi_ghim(&duong, !da_ghim);
            let duong_xong = duong;
            let _ = slint::invoke_from_event_loop(move || {
                let Some(bo) = BO.with(|o| o.borrow().clone()) else { return };
                match kq {
                    Ok(()) => {
                        bo.bao(if da_ghim { loi::ngon_ngu::tr("Unpinned from Quick access.", "Đã bỏ ghim khỏi Truy cập nhanh.") } else { loi::ngon_ngu::tr("Pinned to Quick access.", "Đã ghim vào Truy cập nhanh.") });
                        bo.nho_doi_ghim(&duong_xong, !da_ghim);
                    }
                    Err(loi) => {
                        bo.bao(&loi::trf!("Couldn't change Quick access: {loi}", "Không đổi được Truy cập nhanh: {loi}"));
                        bo.lam_moi_ghim();
                    }
                }
                bo.tai_lai_trang_ao();
            });
        });
    }

    /// Home page commands (ui/trang_ao.slint): "them_gan_day" (Show more), "loc_gan_day:<n>" (type
    /// filter of Recent), "xoa_lich_su" (Clear),
    /// "go:<row>" (remove a Recent file / frequent folder, unpin a pinned one), "cong_tac_gan_day",
    /// "cong_tac_hay_dung", "cong_tac_office" (Explorer's own switches, shared with it). Work runs in the background, then Home reloads.
    /// Lệnh của Trang chủ (ui/trang_ao.slint): "them_gan_day" (Xem thêm), "loc_gan_day:<n>" (lọc
    /// loại của Gần đây), "xoa_lich_su" (Xoá),
    /// "go:<hàng>" (gỡ một tệp gần đây / thư mục hay dùng, bỏ ghim thư mục đã ghim), "cong_tac_gan_day",
    /// "cong_tac_hay_dung", "cong_tac_office" (công tắc của chính Explorer, dùng chung). Việc chạy ở nền, xong thì tải lại Trang chủ.
    pub fn lenh_trang_chu(&self, lenh: &str) {
        use std::sync::atomic::Ordering;
        let tr = loi::ngon_ngu::tr;
        match lenh {
            "them_gan_day" => {
                trang_ao::SO_GAN_DAY.fetch_add(trang_ao::BUOC_GAN_DAY, Ordering::Relaxed);
                self.tai_lai_trang_ao();
                return;
            }
            // Type filter of Recent: "loc_gan_day:<n>" (0 all; see trang_ao::LOP_LOC).
            // Bộ lọc loại của Gần đây: "loc_gan_day:<n>" (0 tất cả; xem trang_ao::LOP_LOC).
            _ if lenh.starts_with("loc_gan_day:") => {
                let loc = lenh["loc_gan_day:".len()..].parse::<usize>().unwrap_or(0).min(6);
                trang_ao::LOC_GAN_DAY.store(loc, Ordering::Relaxed);
                trang_ao::SO_GAN_DAY.store(trang_ao::BUOC_GAN_DAY, Ordering::Relaxed);
                if let Some(ui) = self.ui() {
                    ui.global::<GD>().set_loc_gan_day(loc as i32);
                }
                self.tai_lai_trang_ao();
                return;
            }
            "cong_tac_gan_day" | "cong_tac_hay_dung" | "cong_tac_office" => {
                let ten = match lenh {
                    "cong_tac_gan_day" => trang_ao::CONG_TAC_GAN_DAY,
                    "cong_tac_hay_dung" => trang_ao::CONG_TAC_HAY_DUNG,
                    _ => trang_ao::CONG_TAC_OFFICE,
                };
                if self.cho_mo_tep {
                    trang_ao::dat_cong_tac(ten, !trang_ao::cong_tac(ten));
                }
                self.tai_lai_trang_ao();
                return;
            }
            _ => {}
        }
        if !self.cho_mo_tep {
            self.bao(tr("Test mode: Home was not changed.", "Chế độ tự thử: không đổi Trang chủ."));
            return;
        }
        // What to do, decided on the UI thread from the selected row.
        // Việc cần làm, quyết ở luồng giao diện theo hàng đã chọn.
        enum Viec {
            XoaLichSu,
            GoGanDay(PathBuf),
            GoHayDung(PathBuf),
            BoGhim(PathBuf),
        }
        let viec = if lenh == "xoa_lich_su" {
            Viec::XoaLichSu
        } else if let Some(hang) = lenh.strip_prefix("go:").and_then(|h| h.parse::<usize>().ok()) {
            let t = self.trang_thai.borrow();
            let ngan = t.ngan_hd();
            let Some((muc, p)) = ngan.muc_hien(hang).and_then(|m| m.phu.as_ref().map(|p| (m, p))) else { return };
            if p.duong.as_os_str().is_empty() {
                return;
            }
            match (p.khoi == trang_ao::KHOI_SAU, p.ghim || !muc.la_thu_muc) {
                (true, _) => Viec::GoGanDay(p.duong.clone()),
                (false, true) => Viec::BoGhim(p.duong.clone()),
                (false, false) => Viec::GoHayDung(p.duong.clone()),
            }
        } else {
            return;
        };
        std::thread::spawn(move || {
            let kq: Result<String, String> = match viec {
                Viec::XoaLichSu => trang_ao::xoa_lich_su().map(|n| loi::trf!("Cleared {} recent items (moved to the Recycle Bin).", "Đã xoá {} mục gần đây (đã vào Thùng rác).", n)),
                Viec::GoGanDay(d) => trang_ao::go_gan_day(&[d]).map(|_| tr("Removed from Recent.", "Đã gỡ khỏi Gần đây.").to_string()),
                Viec::GoHayDung(d) => trang_ao::go_hay_dung(&d).map(|_| tr("Removed from Quick access.", "Đã gỡ khỏi Truy cập nhanh.").to_string()),
                Viec::BoGhim(d) => trang_ao::doi_ghim(&d, false).map(|_| tr("Unpinned from Quick access.", "Đã bỏ ghim khỏi Truy cập nhanh.").to_string()),
            };
            let _ = slint::invoke_from_event_loop(move || {
                let Some(bo) = BO.with(|o| o.borrow().clone()) else { return };
                match kq {
                    Ok(cau) => bo.bao(&cau),
                    Err(loi) => bo.bao(&loi::trf!("Couldn't change Home: {}", "Không đổi được Trang chủ: {}", loi)),
                }
                bo.lam_moi_ghim();
                bo.tai_lai_trang_ao();
            });
        });
    }

    /// Reloads the panes showing Home (current tab).
    /// Tải lại các ngăn đang ở Trang chủ (tab đang hiện).
    pub fn tai_lai_trang_ao(&self) {
        self.tai_lai_noi(|d| vi_tri_ao::cua(d) == Some(ViTriAo::TrangChu));
    }

    /// Reloads the panes whose location matches `dung` (current tab).
    /// Tải lại các ngăn đang ở nơi mà `dung` nhận (tab đang hiện).
    pub fn tai_lai_noi(&self, dung: impl Fn(&Path) -> bool) {
        for so in 0..2 {
            let yc = self.sua(|t| {
                let tab = t.tab_hien_mut();
                let ngan = &mut tab.ngan[so];
                (ngan.da_yeu_cau() && dung(ngan.duong_dan())).then(|| ngan.tai_lai())
            });
            if let Some(yc) = yc {
                self.chay(yc);
            }
        }
        self.dong_bo();
    }

    /// Receives a listing result on the UI thread.
    /// Nhận kết quả liệt kê ở luồng giao diện.
    fn nhan(&self, ket_qua: KetQuaLietKe) {
        // Test runs: how long the user waited from the request (click) to the list being shown.
        // Chạy thử: người dùng chờ bao lâu từ lúc yêu cầu (bấm) tới lúc danh sách hiện.
        let do_luc = (!self.cho_mo_tep).then(|| (ket_qua.ms, LUC_YEU_CAU.with(|l| l.borrow_mut().remove(&ket_qua.ma_ngan))));
        let (noi_nhan, tab_hien) = self.sua(|t| (t.nhan(ket_qua), t.vi_tri_tab()));
        if let Some((so_tab, so_ngan)) = noi_nhan {
            if so_tab == tab_hien {
                self.mo_hinh[so_ngan].dat_lai();
            }
            self.dong_bo();
            // The folder tree re-reads this folder if it is open there (new / renamed / deleted subfolders).
            // Cây thư mục đọc lại thư mục này nếu nó đang mở trên cây (thư mục con mới / đổi tên / bị xoá).
            let duong = self.trang_thai.borrow().cac_tab().get(so_tab).map(|t| t.ngan[so_ngan].duong_dan().to_path_buf());
            if let Some(d) = duong {
                crate::cay_thu_muc::lam_moi(&d);
            }
            if let Some((ms_doc, Some(luc))) = do_luc {
                println!("[liet_ke] doc_ms={ms_doc:.1} cho_ms={:.1} luc_ms={:.1}", luc.elapsed().as_secs_f64() * 1000.0, crate::do_luong::ms_tu_luc_goi());
            }
        }
        // The newly created item is now shown: select it and start renaming right away.
        // Mục vừa tạo mới đã hiện: chọn và vào đổi tên ngay.
        crate::lenh_tep::khi_tai_xong(self);
        let viec = self.khi_tai_xong.borrow().clone();
        if let Some(viec) = viec {
            viec();
        }
    }

    // ----- Push state to the UI -----
    // ----- Đẩy trạng thái sang giao diện -----

    /// Signals that both lists changed entirely (tab switch, swapping the two panes...).
    /// Báo cả hai danh sách đã đổi toàn bộ (đổi tab, đổi chỗ hai ngăn...).
    pub fn dat_lai_hang(&self) {
        self.mo_hinh[0].dat_lai();
        self.mo_hinh[1].dat_lai();
    }

    /// Signals that the active pane's list changed (filter, sort).
    /// Báo danh sách của ngăn đang hoạt động đã đổi (lọc, sắp xếp).
    pub fn dat_lai_hang_hd(&self) {
        let so = self.trang_thai.borrow().tab_hien().hoat_dong;
        self.mo_hinh[so].dat_lai();
    }

    /// Changes the selection of pane `so_ngan` (current tab), then tells the list exactly
    /// which rows entered or left the selection (if too many, redraw the whole
    /// list), then syncs.
    /// Đổi vùng chọn của ngăn `so_ngan` (tab đang hiện), rồi báo cho danh sách
    /// đúng các hàng vừa vào hoặc ra khỏi vùng chọn (nhiều quá thì vẽ lại cả
    /// danh sách), rồi đồng bộ.
    pub fn doi_vung_chon(&self, so_ngan: usize, viec: impl FnOnce(&mut Ngan)) {
        let (truoc, sau) = self.sua(|t| {
            t.kich_hoat_ngan(so_ngan);
            let ngan = t.ngan_hd_mut();
            let truoc = ngan.cac_hang_chon();
            viec(ngan);
            (truoc, ngan.cac_hang_chon())
        });
        let so = self.trang_thai.borrow().tab_hien().hoat_dong;
        if truoc != sau {
            let (a, b): (BTreeSet<usize>, BTreeSet<usize>) = (truoc.into_iter().collect(), sau.into_iter().collect());
            let doi: Vec<usize> = a.symmetric_difference(&b).copied().collect();
            if doi.len() > 256 {
                self.mo_hinh[so].dat_lai();
            } else {
                for h in doi {
                    self.mo_hinh[so].bao_hang(h);
                }
            }
        }
        self.dong_bo();
    }

    /// Copies the core state into the properties the UI is drawing.
    /// Chép trạng thái của lõi sang các thuộc tính mà giao diện đang vẽ.
    pub fn dong_bo(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        // Per-folder view mode, hidden items: may modify state, so do it before the shared borrow.
        // Kiểu xem nhớ theo thư mục, mục ẩn: có thể sửa trạng thái nên làm trước khi mượn đọc.
        crate::xem_gd::truoc_dong_bo(self);
        let gd = ui.global::<GD>();
        let trang_thai = self.trang_thai.borrow();

        dat_neu_khac(&self.tab_gd, trang_thai.cac_tab().iter().map(|t| TabGD { tieu_de: tieu_de_tab(t).into(), ao: so_ao(t.ngan_hd().vi_tri_ao()) }).collect());
        gd.set_tab_hien(trang_thai.vi_tri_tab() as i32);
        gd.set_so_tab_trung(trang_thai.tab_trung().len() as i32);

        let tab = trang_thai.tab_hien();
        gd.set_chia_doi(tab.chia_doi);
        gd.set_ngan_hoat_dong(tab.hoat_dong as i32);
        gd.set_ngan_trai(ngan_gd(&tab.ngan[0], crate::xem_gd::so_cot(0)));
        gd.set_ngan_phai(ngan_gd(&tab.ngan[1], crate::xem_gd::so_cot(1)));

        let ngan = tab.ngan_hd();
        // Cut, Copy, Rename, Delete need a selected item in a regular folder (not
        // whole-PC search results) that has finished listing.
        // Lệnh Cắt, Chép, Đổi tên, Xoá cần một mục đang chọn ở thư mục thường (không phải
        // kết quả tìm cả máy) đã liệt kê xong.
        let o_ket_qua_tim = tim_ca_may::dang_hien() && tab.hoat_dong == 0;
        gd.set_co_chon(!o_ket_qua_tim && !ngan.dang_tai() && ngan.so_chon() > 0 && ngan.vi_tri_ao().is_none());
        // Pin / unpin (one real folder selected) and "Open file location" (item located elsewhere).
        // Ghim / bỏ ghim (một thư mục thật đang chọn) và "Mở vị trí tệp" (mục ở nơi khác).
        let ghim = if o_ket_qua_tim { None } else { self.thu_muc_chon_da_ghim_cua(ngan) };
        gd.set_ghim_duoc(ghim.is_some());
        gd.set_da_ghim(ghim.is_some_and(|g| g.1));
        gd.set_mo_vi_tri_duoc(!o_ket_qua_tim && ngan.so_chon() == 1 && ngan.muc_chon().and_then(|m| m.phu.as_ref()).is_some_and(|p| !p.duong.as_os_str().is_empty()));
        gd.set_so_chon(if o_ket_qua_tim { 0 } else { ngan.so_chon() as i32 });
        // Home: more Recent files available; Explorer's Home switches.
        // Trang chủ: còn tệp gần đây; công tắc Trang chủ của Explorer.
        gd.set_con_gan_day(trang_ao::CON_GAN_DAY.load(std::sync::atomic::Ordering::Relaxed));
        gd.set_co_lui(ngan.co_the_lui() || o_ket_qua_tim || (tab.hoat_dong == 0 && tim_ca_may::co_the_ve(ngan)));
        gd.set_co_toi(ngan.co_the_toi());
        gd.set_co_len(ngan.co_the_len());
        dat_neu_khac(&self.manh_gd, manh_dia_chi(ngan.duong_dan(), 3));
        // Plain drive path: the address box may fold leading segments into "…" when it is narrow
        // (the "…" panel lists the folders above a real path).
        // Đường dẫn ổ đĩa thường: ô địa chỉ được gập các mảnh đầu vào "…" khi hẹp (bảng "…" liệt
        // kê các thư mục phía trên của một đường dẫn thật).
        let d = ngan.duong_dan();
        gd.set_dia_chi_gap_duoc(vi_tri_ao::cua(d).is_none() && !vi_tri_ao::la_thu_vien(d) && d.to_str().is_some_and(|s| s.as_bytes().get(1) == Some(&b':')));

        // Whole-PC search: results take over the left pane when the search box has text.
        // Tìm cả máy: kết quả chiếm ngăn trái khi ô tìm có chữ.
        let tim_bat = tim_ca_may::bat();
        let hien_tim = tim_ca_may::dang_hien();
        gd.set_tim_ca_may(tim_bat);
        gd.set_dang_hien_tim(hien_tim);
        if hien_tim {
            gd.set_ngan_tim(tim_ca_may::ngan_gd());
        }
        // The Preview pane is open, or quick look (src/xem_nhanh.rs) is.
        // Khung Xem trước đang mở, hoặc đang xem nhanh (src/xem_nhanh.rs).
        let hien_xem = (gd.get_hien_khung_phai() && gd.get_muc_khung_phai() == 0) || gd.get_xem_nhanh();
        let xem_tim = if hien_tim && tab.hoat_dong == 0 { tim_ca_may::xem_truoc(hien_xem) } else { None };
        gd.set_xem(match xem_tim {
            Some(xem) => xem,
            None if hien_tim && tab.hoat_dong == 0 => XemTruocGD {
                thu_muc: loi::ngon_ngu::tr("Search results", "Kết quả tìm").into(),
                so_muc: {
                    let n = tim_ca_may::ngan_gd().so_hang;
                    crate::xem_gd::n_muc(n.max(0) as usize, &n.to_string()).into()
                },
                ..Default::default()
            },
            None => xem_truoc(ngan, hien_xem),
        });
        if gd.get_xem_nhanh() {
            let duong = if hien_tim && tab.hoat_dong == 0 { tim_ca_may::duong_chon() } else { duong_tep_chon(ngan) };
            crate::xem_nhanh::theo_chon(&ui, duong.as_deref());
        }

        // The address bar and search box are where the user types: write them only when the core actually changed.
        // Ô địa chỉ và ô tìm là nơi người dùng gõ: chỉ ghi khi lõi thật sự đổi.
        let dia_chi = match ngan.vi_tri_ao() {
            Some(vt) => vt.ten().to_string(),
            None => vi_tri_ao::chu_thiet_bi(ngan.duong_dan()).unwrap_or_else(|| ngan.duong_dan().to_string_lossy().into_owned()),
        };
        crate::cay_thu_muc::theo_thu_muc(ngan.duong_dan());
        if *self.dia_chi_cu.borrow() != dia_chi {
            gd.set_dia_chi(dia_chi.as_str().into());
            *self.dia_chi_cu.borrow_mut() = dia_chi;
        }
        let o_tim = tim_ca_may::truy_van().unwrap_or_else(|| ngan.loc().to_string());
        if gd.get_loc().as_str() != o_tim {
            gd.set_loc(o_tim.into());
        }
        // The tab's full path, the selected group of the "Filter" panel (src/dieu_huong.rs).
        // Đường dẫn đủ của tab, nhóm đang chọn của bảng "Bộ lọc" (src/dieu_huong.rs).
        crate::dieu_huong::dong_bo(&ui, &trang_thai);
        // Layout, groups, columns, arrow-key step, watched folder (src/xem_gd.rs).
        // Bố cục, nhóm, cột, bước phím mũi tên, thư mục theo dõi (src/xem_gd.rs).
        crate::xem_gd::dong_bo(&gd, &trang_thai, hien_tim);
        // "Large icons", "Medium icons" views: load 96 images when the folder changes.
        // Kiểu "Hình lớn", "Biểu tượng vừa": nạp hình 96 khi thư mục đổi.
        hinh_xem::nap_luoi(&trang_thai);

        // Status bar like File Explorer: "N items", "M items selected  X MB"; a
        // running job gets its own pill.
        // Thanh trạng thái như File Explorer: "N mục", "M mục đã chọn  X MB"; việc
        // đang chạy thành viên thuốc riêng.
        let (mut doan, mut viec) = crate::xem_gd::dong_trang_thai(&trang_thai);
        if hien_tim && tab.hoat_dong == 0 {
            doan = tim_ca_may::dong_trang_thai();
        }
        if viec.is_empty() {
            // Disk write jobs (copy, move, delete...) or rules running in the background.
            // Việc ghi đĩa (chép, chuyển, xoá...) hoặc quy tắc đang chạy ở nền.
            viec = crate::quy_tac_gd::viec_nen();
        }
        if viec.is_empty() {
            let cau = tim_ca_may::cau_chi_muc();
            // Index still loading or building (checked on the index state, not on the text's language).
            // Chỉ mục còn đang nạp hoặc đang lập (xét trạng thái chỉ mục, không xét chữ theo ngôn ngữ).
            let dang_lap = tim_ca_may::chi_muc_dang_mo()
                .is_some_and(|cm| matches!(cm.trang_thai(), tim::TrangThai::DangNap | tim::TrangThai::DangLapLanDau { .. }));
            if tim_bat && !cau.is_empty() && dang_lap {
                viec = loi::ngon_ngu::tr("Indexing for whole-PC search", "Đang lập chỉ mục tìm cả máy").into();
            }
        }
        dat_neu_khac(&self.dong_gd, doan);
        gd.set_viec_dang_chay(viec.into());
    }

    pub fn ui(&self) -> Option<CuaSo> {
        self.ui.upgrade()
    }

    /// Opens a folder in a new tab and switches to it.
    /// Mở một thư mục trong tab mới và chuyển sang tab đó.
    pub fn mo_tab_moi(&self, duong: &Path) {
        let yeu_cau = self.sua(|t| t.them_tab(duong.to_path_buf()));
        self.chay(yeu_cau);
        self.dat_lai_hang();
        self.dong_bo();
    }

    /// The gear button: switches to the Settings tab if one is open, otherwise opens it in a new tab.
    /// Nút bánh răng: chuyển sang tab Cài đặt nếu đã mở, không thì mở trong tab mới.
    pub fn mo_trang_cai_dat(&self) {
        let co = self.tab_cai_dat();
        {
            let t = self.trang_thai.borrow();
            if !la_tab_cai_dat(t.tab_hien()) {
                self.tab_truoc_cai_dat.set(Some(t.tab_hien().ngan[0].ma()));
            }
        }
        if let Some(ui) = self.ui() {
            crate::cai_dat::dat_cong_tac_trang_chu(&ui);
        }
        match co {
            Some(i) => {
                self.sua(|t| t.chon_tab(i));
                self.dat_lai_hang();
                self.dong_bo();
            }
            None => self.mo_tab_moi(&ViTriAo::CaiDat.duong()),
        }
    }

    /// A tab was closed: remembers its folder (search results are not a place to come back to).
    /// Vừa đóng một tab: nhớ thư mục của nó (kết quả tìm không phải nơi để quay lại).
    pub fn nho_tab_da_dong(&self, duong: PathBuf) {
        if duong.as_os_str().is_empty() || duong.to_string_lossy().starts_with("tim:") {
            return;
        }
        let mut ds = self.tab_da_dong.borrow_mut();
        ds.push(duong);
        if ds.len() > TOI_DA_TAB_DA_DONG {
            ds.remove(0);
        }
    }

    /// Ctrl+Shift+T: reopens the tab closed last, in a new tab.
    /// Ctrl+Shift+T: mở lại tab vừa đóng gần nhất, trong một tab mới.
    pub fn mo_lai_tab(&self) {
        let duong = self.tab_da_dong.borrow_mut().pop();
        match duong {
            Some(d) => self.mo_tab_moi(&d),
            None => self.bao(loi::ngon_ngu::tr("No closed tab to reopen.", "Không còn tab đã đóng nào để mở lại.")),
        }
    }

    /// Closes the tabs open at the same address as another one; Ctrl+Shift+T brings them back.
    /// Đóng các tab mở trùng địa chỉ với tab khác; Ctrl+Shift+T mở lại được.
    pub fn don_tab_trung(&self) {
        let dong = self.sua(|t| t.don_tab_trung());
        if dong.is_empty() {
            return self.bao(loi::ngon_ngu::tr("No tabs share the same address.", "Không có tab nào trùng địa chỉ."));
        }
        let so = dong.len();
        for d in dong {
            self.nho_tab_da_dong(d);
        }
        self.dat_lai_hang();
        self.dong_bo();
        self.bao(&loi::trf!("Closed {so} duplicate tab(s). Ctrl+Shift+T reopens them.", "Đã đóng {so} tab trùng. Bấm Ctrl+Shift+T để mở lại."));
    }

    fn tab_cai_dat(&self) -> Option<usize> {
        self.trang_thai.borrow().cac_tab().iter().position(la_tab_cai_dat)
    }

    /// The gear button is a switch: it opens Settings, and pressed again while Settings is the
    /// tab shown it closes that tab and goes back to the tab the user came from.
    /// Nút bánh răng là một công tắc: bấm thì mở Cài đặt, bấm lần nữa khi đang xem tab Cài đặt thì
    /// đóng tab đó và quay về tab người dùng vừa rời.
    pub fn bat_tat_trang_cai_dat(&self) {
        let (hien, dang_xem, so_tab) = {
            let t = self.trang_thai.borrow();
            (t.vi_tri_tab(), la_tab_cai_dat(t.tab_hien()), t.so_tab())
        };
        if !dang_xem {
            return self.mo_trang_cai_dat();
        }
        // Settings is the only tab: put the start page behind it first, so closing leaves a tab.
        // Cài đặt là tab duy nhất: thêm trang mở đầu trước, để đóng xong vẫn còn một tab.
        if so_tab == 1 {
            let dau = self.thu_muc_tab_moi();
            let yeu_cau = self.sua(|t| t.them_tab(dau));
            self.chay(yeu_cau);
        }
        let truoc = self.tab_truoc_cai_dat.take();
        self.sua(|t| {
            t.dong_tab(hien);
            if let Some(i) = truoc.and_then(|ma| t.cac_tab().iter().position(|tab| tab.ngan[0].ma() == ma)) {
                t.chon_tab(i);
            }
        });
        self.dat_lai_hang();
        self.dong_bo();
    }

    /// Refresh (F5, the Refresh button, right-click ▸ Refresh): the active pane or the whole-PC
    /// results shown in it, and the navigation pane. The list blinks so the refresh can be seen.
    /// Làm mới (F5, nút Làm mới, chuột phải ▸ Làm mới): ngăn đang hoạt động hoặc kết quả tìm cả máy
    /// đang hiện ở đó, và ngăn điều hướng. Danh sách chớp một nhịp để thấy là đã làm mới.
    pub fn lam_moi(&self) {
        let (so, la_cai_dat) = {
            let t = self.trang_thai.borrow();
            let tab = t.tab_hien();
            (tab.hoat_dong, tab.ngan[tab.hoat_dong].vi_tri_ao() == Some(ViTriAo::CaiDat))
        };
        if so == 0 && tim_ca_may::dang_hien() {
            tim_ca_may::tim_lai();
            self.dong_bo();
        } else {
            self.dieu_huong(|n| Some(n.tai_lai()));
        }
        self.lam_moi_ghim();
        let Some(ui) = self.ui.upgrade().filter(|_| !la_cai_dat) else { return };
        ui.global::<GD>().set_ngan_chop(so as i32);
        let ui_yeu = self.ui.clone();
        slint::Timer::single_shot(Duration::from_millis(90), move || {
            if let Some(ui) = ui_yeu.upgrade() {
                ui.global::<GD>().set_ngan_chop(-1);
            }
        });
    }

    /// Reloads both panes of the current tab (after a rule changed files on disk).
    /// Tải lại cả hai ngăn của tab đang hiện (sau khi quy tắc đổi tệp trên đĩa).
    pub fn tai_lai_cac_ngan(&self) {
        let (chia_doi, hoat_dong) = {
            let t = self.trang_thai.borrow();
            (t.tab_hien().chia_doi, t.tab_hien().hoat_dong)
        };
        let so_ngan = if chia_doi { 2 } else { 1 };
        for so in 0..so_ngan {
            let yeu_cau = self.sua(|t| {
                t.kich_hoat_ngan(so);
                t.ngan_hd_mut().tai_lai()
            });
            self.chay(yeu_cau);
        }
        self.sua(|t| t.kich_hoat_ngan(hoat_dong));
        self.dong_bo();
    }

    /// Notification with a button (e.g. "Undo"), kept up longer than regular notifications.
    /// Thông báo kèm một nút (ví dụ "Hoàn tác"), để lâu hơn thông báo thường.
    pub fn bao_co_nut(&self, cau: &str, nut: &str) {
        let Some(ui) = self.ui.upgrade() else { return };
        let gd = ui.global::<GD>();
        gd.set_thong_bao(cau.into());
        gd.set_nut_thong_bao(nut.into());
        let ui_yeu = self.ui.clone();
        self.hen_gio_thong_bao.start(TimerMode::SingleShot, Duration::from_secs(12), move || {
            if let Some(ui) = ui_yeu.upgrade() {
                let gd = ui.global::<GD>();
                gd.set_thong_bao(SharedString::new());
                gd.set_nut_thong_bao(SharedString::new());
            }
        });
    }

    /// Dismisses the notification currently shown.
    /// Tắt thông báo đang hiện.
    pub fn tat_thong_bao(&self) {
        self.hen_gio_thong_bao.stop();
        if let Some(ui) = self.ui.upgrade() {
            let gd = ui.global::<GD>();
            gd.set_thong_bao(SharedString::new());
            gd.set_nut_thong_bao(SharedString::new());
        }
    }

    /// Resets the address bar to the open path (when the user presses Esc).
    /// Đặt lại ô địa chỉ về đường dẫn đang mở (khi người dùng nhấn Esc).
    pub fn khoi_phuc_dia_chi(&self) {
        self.dia_chi_cu.borrow_mut().clear();
        self.dong_bo();
    }

    /// Shows a toast notification that dismisses itself after a few seconds.
    /// Hiện thông báo nổi, tự tắt sau vài giây.
    pub fn bao(&self, cau: &str) {
        let Some(ui) = self.ui.upgrade() else { return };
        ui.global::<GD>().set_thong_bao(cau.into());
        ui.global::<GD>().set_nut_thong_bao(SharedString::new());
        let ui_yeu = self.ui.clone();
        self.hen_gio_thong_bao.start(TimerMode::SingleShot, Duration::from_secs(4), move || {
            if let Some(ui) = ui_yeu.upgrade() {
                ui.global::<GD>().set_thong_bao(SharedString::new());
            }
        });
    }

    // ----- Shared operations -----
    // ----- Thao tác dùng chung -----

    /// Navigates the active pane: runs the listing request if any, then syncs.
    /// Điều hướng ngăn đang hoạt động: chạy yêu cầu liệt kê nếu có rồi đồng bộ.
    pub fn dieu_huong(&self, viec: impl FnOnce(&mut Ngan) -> Option<YeuCauLietKe>) {
        if let Some(yeu_cau) = self.sua(|t| viec(t.ngan_hd_mut())) {
            self.chay(yeu_cau);
        }
        self.dong_bo();
    }

    /// Back (`lui`) or Forward of the active pane, through folders and search results.
    /// Lùi (`lui`) hoặc Tới của ngăn đang hoạt động, qua các thư mục và các kết quả tìm.
    pub fn di_lich_su(&self, lui: bool) {
        if self.trang_thai.borrow().tab_hien().hoat_dong == 0 && tim_ca_may::di_lich_su(self, lui) {
            return;
        }
        let (ma, di_duoc, yeu_cau) = self.sua(|t| {
            let n = t.ngan_hd_mut();
            let di_duoc = if lui { n.co_the_lui() } else { n.co_the_toi() };
            (n.ma(), di_duoc, if lui { n.lui() } else { n.toi() })
        });
        if !di_duoc {
            return;
        }
        match yeu_cau {
            Some(yeu_cau) => self.chay(yeu_cau),
            // Finished search results put back: nothing to run, but the pane may have left a search running.
            // Đã đặt lại kết quả tìm xong: không chạy gì, nhưng ngăn có thể vừa bỏ dở một lần tìm.
            None => tim_thu_muc::huy(ma),
        }
        self.dat_lai_hang_hd();
        self.dong_bo();
    }

    /// Handles the result of opening a row.
    /// Xử lý kết quả của việc mở một hàng.
    pub fn xu_ly_mo(&self, hanh_dong: HanhDongMo) {
        match hanh_dong {
            HanhDongMo::VaoThuMuc(yeu_cau) => self.chay(yeu_cau),
            HanhDongMo::MoTep(tep) if crate::thiet_bi::la(&tep) => crate::thiet_bi::mo_tep(self, tep),
            HanhDongMo::MoTep(tep) if self.cho_mo_tep => {
                // Ask Windows to open it on a separate thread so the UI does not stutter.
                // Nhờ Windows mở ở luồng riêng để giao diện không khựng.
                std::thread::spawn(move || {
                    if let Err(loi) = he_thong::mo_bang_ung_dung_mac_dinh(&tep) {
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(bo) = BO.with(|o| o.borrow().clone()) {
                                bo.bao(&loi);
                            }
                        });
                    }
                });
            }
            HanhDongMo::MoTep(_) => self.bao(loi::ngon_ngu::tr("Test mode: the file was not opened.", "Chế độ tự thử: không mở tệp.")),
            HanhDongMo::KhongCo => {}
        }
        self.dong_bo();
    }

    pub fn thu_muc_tab_moi(&self) -> PathBuf {
        self.thu_muc_tab_moi.borrow().clone()
    }

    /// Changes where new tabs open (the "Open app to" setting).
    /// Đổi nơi mở của tab mới (cài đặt "Mở ứng dụng tại").
    pub fn dat_thu_muc_tab_moi(&self, duong: PathBuf) {
        *self.thu_muc_tab_moi.borrow_mut() = duong;
    }
}
