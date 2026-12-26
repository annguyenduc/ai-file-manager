//! Wires UI callbacks to the controller. Each callback does only
//! three things: calls the core to change state, runs the listing request if any, then
//! resyncs the UI.
//! Nối các lời gọi lại của giao diện với bộ điều khiển. Mỗi lời gọi lại chỉ
//! làm ba việc: gọi lõi sửa trạng thái, chạy yêu cầu liệt kê nếu có, đồng bộ
//! lại giao diện.

use crate::dieu_khien::BoDieuKhien;
use crate::{agent_gd, lenh_tep, quy_tac_gd, tim_ca_may, CuaSo, GD};
use loi::Cot;
use slint::ComponentHandle;
use std::path::PathBuf;
use std::rc::Rc;

/// Attaches a callback: `noi!(gd, bo, on_ten, |bo, tham_so...| thân)`.
/// Gắn một lời gọi lại: `noi!(gd, bo, on_ten, |bo, tham_so...| thân)`.
macro_rules! noi {
    ($gd:ident, $bo:ident, $ten:ident, |$b:ident $(, $tham_so:ident)*| $than:block) => {{
        let $b = $bo.clone();
        $gd.$ten(move |$($tham_so),*| $than);
    }};
}

thread_local! {
    /// Previous left-click on an item: (time, pane, row).
    /// Lần nhấn chuột trái trước vào một mục: (lúc, ngăn, hàng).
    static NHAN_TRUOC: std::cell::Cell<Option<(std::time::Instant, i32, i32)>> = const { std::cell::Cell::new(None) };
}

/// Double-click detected by the app itself: this click is on the same item as the previous one, with no
/// modifier keys, within the Windows double-click time. Slint's `double-clicked` is not used: its click
/// counter resets whenever the element under the cursor changes (fake mouse moves from the drag-and-drop
/// probe, rows being rebuilt, the mouse leaving the window…), so the next double-click is often missed.
/// Bấm đúp do ứng dụng tự nhận: lần nhấn này vào đúng mục của lần nhấn trước, không kèm phím,
/// trong thời gian bấm đúp của Windows. Không dùng `double-clicked` của Slint: bộ đếm lần bấm
/// của nó bị xoá mỗi khi phần tử dưới con trỏ đổi (rê chuột giả của phần dò kéo thả, hàng dựng
/// lại, chuột rời cửa sổ…), làm lần bấm đúp sau thường không được nhận.
fn la_bam_dup(so_ngan: i32, hang: i32, co_phim: bool) -> bool {
    let bay_gio = std::time::Instant::now();
    let truoc = NHAN_TRUOC.with(|n| n.replace(if co_phim { None } else { Some((bay_gio, so_ngan, hang)) }));
    // SAFETY: a parameterless Windows function.
    // SAFETY: hàm không tham số của Windows.
    let han = u128::from(unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() });
    let dup = !co_phim && truoc.is_some_and(|(luc, n, h)| n == so_ngan && h == hang && bay_gio.duration_since(luc).as_millis() <= han);
    if dup {
        // A third click no longer counts as a double-click.
        // Lần nhấn thứ ba không tính là bấm đúp nữa.
        NHAN_TRUOC.with(|n| n.set(None));
    }
    dup
}

/// The last press became a drag: the next one is not the second half of a double-click (nor a
/// slow click to rename).
/// Cú nhấn vừa rồi đã thành kéo: cú sau không tính là nửa sau của một lần bấm đúp (cũng không
/// phải bấm chậm để đổi tên).
pub fn quen_bam() {
    NHAN_TRUOC.with(|n| n.set(None));
    bo_doi_ten_cham();
}

thread_local! {
    /// Slow click to rename: bumped by every new press, drag or double-click; a timer that finds a
    /// different number knows something happened in between and gives up.
    /// Bấm chậm để đổi tên: tăng mỗi lần nhấn mới, kéo hay bấm đúp; hẹn giờ thấy số đã khác thì
    /// biết có việc xen vào và bỏ.
    static LUOT_DOI_TEN_CHAM: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn bo_doi_ten_cham() -> u64 {
    LUOT_DOI_TEN_CHAM.with(|l| {
        l.set(l.get() + 1);
        l.get()
    })
}

/// Second, slower click on the name of the only selected item (File Explorer): the rename box opens
/// once the double-click time has passed with nothing else happening, so a double-click still opens
/// the item and a drag still drags it.
/// Lần bấm thứ hai, chậm hơn, vào tên của mục duy nhất đang chọn (File Explorer): ô đổi tên mở khi
/// hết thời gian bấm đúp mà không có gì xen vào, nên bấm đúp vẫn mở mục và kéo vẫn là kéo.
fn hen_doi_ten_cham(b: &Rc<BoDieuKhien>, so_ngan: usize, hang: usize) {
    let luot = bo_doi_ten_cham();
    let duong = b.trang_thai.borrow().tab_hien().ngan.get(so_ngan).map(|n| n.duong_dan().to_path_buf());
    // SAFETY: a parameterless Windows function.
    // SAFETY: hàm không tham số của Windows.
    let han = u64::from(unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() });
    let yeu = Rc::downgrade(b);
    slint::Timer::single_shot(std::time::Duration::from_millis(han + 20), move || {
        let Some(b) = yeu.upgrade() else { return };
        if LUOT_DOI_TEN_CHAM.with(|l| l.get()) != luot || crate::quet::dang_cho() {
            return;
        }
        let van_vay = {
            let t = b.trang_thai.borrow();
            let tab = t.tab_hien();
            tab.hoat_dong == so_ngan
                && tab.ngan.get(so_ngan).is_some_and(|n| Some(n.duong_dan().to_path_buf()) == duong && n.so_chon() == 1 && n.dang_chon(hang))
        };
        let dang_sua = b.ui().is_some_and(|ui| ui.global::<GD>().get_doi_ten_hang() >= 0);
        if van_vay && !dang_sua {
            lenh_tep::lenh(&b, "doi_ten");
        }
    });
}

thread_local! {
    /// Single-click mode: the row (pane, row) pressed without Ctrl / Shift, waiting for the release.
    /// Chế độ bấm một lần: hàng (ngăn, hàng) vừa nhấn không kèm Ctrl / Shift, đang chờ nhả nút.
    static CHO_MO: std::cell::Cell<Option<(i32, i32)>> = const { std::cell::Cell::new(None) };
}

/// The left button was released over the list. `con_tren_hang`: the press was on a row and no drag
/// started. Single-click mode opens the pressed row; otherwise nothing.
/// Nút trái vừa nhả trên danh sách. `con_tren_hang`: cú nhấn nằm trên một hàng và không thành kéo.
/// Chế độ bấm một lần thì mở hàng vừa nhấn; không thì thôi.
pub fn nha_chuot_tren_hang(b: &BoDieuKhien, con_tren_hang: bool) {
    let cho = CHO_MO.with(|c| c.take());
    if let (Some((so_ngan, hang)), true) = (cho, con_tren_hang) {
        if crate::tuy_chon::bat(crate::tuy_chon::TuyChon::BamMotLan) {
            mo_hang(b, so_ngan, hang);
        }
    }
}

/// Opens row `hang` of pane `so_ngan` (folder: enter it; file: open with Windows).
/// Mở mục thứ `hang` của ngăn `so_ngan` (thư mục: vào; tệp: mở bằng Windows).
fn mo_hang(b: &BoDieuKhien, so_ngan: i32, hang: i32) {
    if so_ngan == 0 && tim_ca_may::dang_hien() {
        tim_ca_may::mo(b, usize::try_from(hang).ok());
        return;
    }
    let hanh_dong = b.sua(|t| {
        t.kich_hoat_ngan(so_ngan.max(0) as usize);
        t.ngan_hd_mut().mo(hang.max(0) as usize)
    });
    b.xu_ly_mo(hanh_dong);
}

pub fn noi(ui: &CuaSo, bo: &Rc<BoDieuKhien>) {
    let gd = ui.global::<GD>();

    // ----- Tab -----
    noi!(gd, bo, on_them_tab, |b| {
        let yeu_cau = b.sua(|t| t.them_tab(b.thu_muc_tab_moi()));
        b.chay(yeu_cau);
        b.dat_lai_hang();
        b.dong_bo();
    });
    noi!(gd, bo, on_dong_tab, |b, vi_tri| { dong_tab(&b, vi_tri.max(0) as usize) });
    noi!(gd, bo, on_don_tab_trung, |b| { b.don_tab_trung() });
    noi!(gd, bo, on_dong_tab_hien, |b| {
        let vi_tri = b.trang_thai.borrow().vi_tri_tab();
        dong_tab(&b, vi_tri);
    });
    noi!(gd, bo, on_chon_tab, |b, vi_tri| {
        b.sua(|t| t.chon_tab(vi_tri.max(0) as usize));
        b.dat_lai_hang();
        b.dong_bo();
    });

    // ----- Navigation of the active pane -----
    // ----- Điều hướng của ngăn đang hoạt động -----
    noi!(gd, bo, on_lui, |b| { b.di_lich_su(true) });
    noi!(gd, bo, on_toi, |b| { b.di_lich_su(false) });
    noi!(gd, bo, on_len, |b| { b.dieu_huong(|n| n.len()) });
    noi!(gd, bo, on_lam_moi, |b| { b.lam_moi() });
    // Address bar: %VARIABLE%, shell:, UNC, files, commands (src/dia_chi.rs).
    // Ô địa chỉ: %BIẾN%, shell:, UNC, tệp, lệnh (src/dia_chi.rs).
    noi!(gd, bo, on_di_toi, |b, van_ban| { crate::dia_chi::di_toi(&b, van_ban.as_str()) });
    noi!(gd, bo, on_mo_loi_tat, |b, duong_dan| { b.dieu_huong(|n| Some(n.di_toi(PathBuf::from(duong_dan.as_str())))) });
    noi!(gd, bo, on_khoi_phuc_dia_chi, |b| { b.khoi_phuc_dia_chi() });

    // ----- Filter, sort, select, open -----
    // In Whole PC search mode the typed text is the query; when the left pane shows results,
    // select, open and the up/down keys follow the result list.
    // ----- Lọc, sắp xếp, chọn, mở -----
    // Ô tìm ở chế độ Cả máy thì chữ gõ là câu tìm; ngăn trái đang hiện kết
    // quả thì chọn, mở, phím lên xuống đi theo danh sách kết quả.
    noi!(gd, bo, on_dat_loc, |b, van_ban| {
        if tim_ca_may::bat() {
            tim_ca_may::dat_truy_van(&b, van_ban.as_str());
            return;
        }
        // "Folder" mode: searches the folder and all subfolders (tim_thu_muc.rs);
        // on Home and This PC it only filters the list being shown.
        // Chế độ "Thư mục": tìm trong thư mục và mọi thư mục con (tim_thu_muc.rs);
        // ở Trang chủ, Máy này chỉ lọc danh sách đang hiện.
        if let Some(yeu_cau) = b.sua(|t| t.ngan_hd_mut().dat_tim(van_ban.as_str())) {
            b.chay(yeu_cau);
        }
        b.dat_lai_hang_hd();
        b.dong_bo();
    });
    noi!(gd, bo, on_mo_vi_tri, |b| {
        b.dieu_huong(|n| n.mo_vi_tri());
        b.dat_lai_hang_hd();
    });
    noi!(gd, bo, on_doi_ghim, |b| { b.doi_ghim_chon() });
    // Folder tree of the navigation pane (src/cay_thu_muc.rs).
    // Cây thư mục của ngăn điều hướng (src/cay_thu_muc.rs).
    gd.on_cay_mo(crate::cay_thu_muc::doi_mo);
    noi!(gd, bo, on_cay_doi_ten, |b, i| { crate::lenh_tep::doi_ten_cay(&b, i) });
    gd.on_cay_bat(crate::cay_thu_muc::khi_bat);
    gd.on_cay_cha(crate::cay_thu_muc::hang_cha);
    gd.on_cay_nhay(|chu, tu| crate::cay_thu_muc::nhay_toi(chu.as_str(), tu));
    gd.on_cay_keo(crate::cay_thu_muc::keo_qua);
    noi!(gd, bo, on_lenh_trang_chu, |b, lenh| { b.lenh_trang_chu(lenh.as_str()) });
    noi!(gd, bo, on_mo_trang_cai_dat, |b| { b.mo_trang_cai_dat() });
    noi!(gd, bo, on_bat_tat_trang_cai_dat, |b| { b.bat_tat_trang_cai_dat() });
    noi!(gd, bo, on_mo_lai_tab, |b| { b.mo_lai_tab() });
    noi!(gd, bo, on_mo_chon_tab_nen, |b| { crate::menu_phai::mo_chon_tab_nen(&b) });
    noi!(gd, bo, on_bam_cot, |b, so_ngan, cot| {
        if so_ngan == 0 && tim_ca_may::dang_hien() {
            return;
        }
        b.sua(|t| {
            t.kich_hoat_ngan(so_ngan.max(0) as usize);
            t.ngan_hd_mut().bam_cot(Cot::tu_so(cot));
        });
        b.dat_lai_hang_hd();
        b.dong_bo();
    });
    noi!(gd, bo, on_chon_hang, |b, so_ngan, hang| {
        if so_ngan == 0 && tim_ca_may::dang_hien() {
            b.sua(|t| t.kich_hoat_ngan(0));
            tim_ca_may::chon(usize::try_from(hang).ok());
            b.dong_bo();
            return;
        }
        b.doi_vung_chon(so_ngan.max(0) as usize, |n| n.dat_chon(usize::try_from(hang).ok()));
    });
    // Mouse click (possibly with Ctrl / Shift). Whole PC search results select only one item.
    // Bấm chuột (có thể kèm Ctrl / Shift). Kết quả tìm cả máy chỉ chọn một mục.
    noi!(gd, bo, on_bam_hang, |b, so_ngan, hang, ctrl, shift| {
        // Pressed on the name / icon (not the empty part of the row), read before src/quet.rs clears it.
        // Nhấn vào tên / biểu tượng (không phải phần trống của hàng), đọc trước khi src/quet.rs xoá.
        let tren_ten = b.ui().is_some_and(|ui| !ui.global::<GD>().get_quet_trong());
        // Was this item already the only one selected in the active pane (before this press selects it)?
        // Mục này đã là mục duy nhất được chọn ở ngăn đang hoạt động chưa (trước khi lần nhấn này chọn nó)?
        let da_chon_rieng = {
            let t = b.trang_thai.borrow();
            let tab = t.tab_hien();
            usize::try_from(so_ngan).ok().filter(|&n| n == tab.hoat_dong).and_then(|n| tab.ngan.get(n)).zip(usize::try_from(hang).ok()).is_some_and(|(n, h)| n.so_chon() == 1 && n.dang_chon(h))
        };
        bo_doi_ten_cham();
        // May become a drag-select (src/quet.rs).
        // Có thể thành quét chọn (src/quet.rs).
        crate::quet::nhan_hang(&b, so_ngan, hang, ctrl, shift);
        // Second click on the same item within the Windows double-click time: open the item.
        // Lần nhấn thứ hai vào cùng mục trong thời gian bấm đúp của Windows: mở mục.
        // Folder Options ▸ Single-click to open: the item opens when the button is released without
        // a drag (`nha_chuot_tren_hang`, called by the window subclass in src/keo_tha.rs); a press with
        // Ctrl / Shift (or on the check box) only selects.
        // Folder Options ▸ Bấm một lần để mở: mục mở khi nhả nút mà không kéo (`nha_chuot_tren_hang`,
        // do subclass cửa sổ ở src/keo_tha.rs gọi); nhấn kèm Ctrl / Shift (hoặc vào ô đánh dấu) chỉ chọn.
        let mot_lan = crate::tuy_chon::bat(crate::tuy_chon::TuyChon::BamMotLan);
        CHO_MO.with(|c| c.set((mot_lan && !ctrl && !shift).then_some((so_ngan, hang))));
        if !mot_lan && la_bam_dup(so_ngan, hang, ctrl || shift) {
            mo_hang(&b, so_ngan, hang);
            return;
        }
        if !mot_lan && !ctrl && !shift && tren_ten && da_chon_rieng && !(so_ngan == 0 && tim_ca_may::dang_hien()) && crate::tuy_chon::bat(crate::tuy_chon::TuyChon::BamChamDoiTen) {
            hen_doi_ten_cham(&b, so_ngan as usize, hang as usize);
        }
        if so_ngan == 0 && tim_ca_may::dang_hien() {
            b.sua(|t| t.kich_hoat_ngan(0));
            tim_ca_may::chon(usize::try_from(hang).ok());
            b.dong_bo();
            return;
        }
        let Ok(hang) = usize::try_from(hang) else { return };
        // Click on an item inside a multi-selection: keep the selection to drag the whole group (src/keo_tha.rs).
        // Bấm vào mục trong vùng chọn nhiều mục: giữ vùng chọn để kéo cả nhóm (src/keo_tha.rs).
        if !ctrl && !shift && lenh_tep::keo_tha::hoan_chon(&b, so_ngan.max(0) as usize, hang) {
            return;
        }
        b.doi_vung_chon(so_ngan.max(0) as usize, |n| n.bam_chon(hang, ctrl, shift));
    });
    // Double-click on empty space: back, like the Back button (or up to the parent folder, Settings ▸ General).
    // Nháy đúp vào chỗ trống: lùi lại, như nút Lùi (hoặc lên thư mục cha, Cài đặt ▸ Chung).
    noi!(gd, bo, on_bam_nen, |b, so_ngan, co_phim| {
        bo_doi_ten_cham();
        if la_bam_dup(so_ngan, -1, co_phim) {
            if let Some(ui) = b.ui() {
                if crate::tuy_chon::bat(crate::tuy_chon::TuyChon::NenLenCha) {
                    ui.global::<GD>().invoke_len();
                } else {
                    ui.global::<GD>().invoke_lui();
                }
            }
        }
    });
    noi!(gd, bo, on_chon_het, |b| {
        if dang_o_ket_qua_tim(&b) {
            return;
        }
        let so = b.trang_thai.borrow().tab_hien().hoat_dong;
        b.doi_vung_chon(so, |n| n.chon_het());
    });
    noi!(gd, bo, on_doi_chon_mo_rong, |b, buoc| {
        if dang_o_ket_qua_tim(&b) {
            tim_ca_may::doi_chon(buoc as isize);
            b.dong_bo();
            return;
        }
        let so = b.trang_thai.borrow().tab_hien().hoat_dong;
        b.doi_vung_chon(so, |n| n.doi_chon_mo_rong(buoc as isize));
    });
    noi!(gd, bo, on_mo_hang, |b, so_ngan, hang| {
        mo_hang(&b, so_ngan, hang);
    });
    noi!(gd, bo, on_mo_chon, |b| {
        if dang_o_ket_qua_tim(&b) {
            tim_ca_may::mo(&b, None);
            return;
        }
        let hanh_dong = b.sua(|t| t.ngan_hd_mut().mo_chon());
        b.xu_ly_mo(hanh_dong);
    });
    noi!(gd, bo, on_doi_chon, |b, buoc| {
        if dang_o_ket_qua_tim(&b) {
            tim_ca_may::doi_chon(buoc as isize);
            b.dong_bo();
            return;
        }
        let so = b.trang_thai.borrow().tab_hien().hoat_dong;
        b.doi_vung_chon(so, |n| n.doi_chon(buoc as isize));
    });

    // ----- View: src/xem_gd.rs (layout per pane, remembered per folder) -----
    // ----- Kiểu xem: src/xem_gd.rs (bố cục theo ngăn, nhớ theo thư mục) -----

    // ----- Whole PC search -----
    // ----- Tìm cả máy -----
    noi!(gd, bo, on_doi_che_do_tim, |b| { tim_ca_may::doi_che_do(&b) });
    noi!(gd, bo, on_bat_tat_o_tim, |b, vi_tri| { tim_ca_may::bat_tat_o(&b, vi_tri.max(0) as usize) });

    // ----- Rule set (Agent pane) -----
    // ----- Bộ quy tắc (khung Agent) -----
    noi!(gd, bo, on_xep_loi_tat, |b, tu, den| { b.xep_loi_tat(tu, den) });
    gd.on_dat_o_xem(crate::hinh_xem::dat_o_xem);
    gd.on_lat_trang(crate::noi_dung_xem::lat_trang);
    crate::xem_nhanh::noi(ui, bo);
    noi!(gd, bo, on_chay_quy_tac, |b, viec| { quy_tac_gd::chay(&b, viec) });
    noi!(gd, bo, on_gui_agent, |b, cau| { quy_tac_gd::gui_agent(&b, cau.as_str()) });
    // ----- Big agent -----
    // ----- Agent lớn -----
    noi!(gd, bo, on_hoi_agent, |b, cau| { agent_gd::hoi(&b, cau.as_str()) });
    noi!(gd, bo, on_mo_san_agent, |_b| { agent_gd::mo_san() });
    noi!(gd, bo, on_dung_agent, |b| { agent_gd::dung(&b) });
    noi!(gd, bo, on_thu_lai_agent, |b| { agent_gd::thu_lai(&b) });
    noi!(gd, bo, on_bo_buoc, |_b, vi_tri| { quy_tac_gd::bo_buoc(vi_tri) });
    noi!(gd, bo, on_huy_ke_hoach, |_b| { quy_tac_gd::huy() });
    noi!(gd, bo, on_lam_ke_hoach, |b| { quy_tac_gd::hoi_lam(&b) });
    noi!(gd, bo, on_xac_nhan_lam, |b| { quy_tac_gd::lam(&b) });
    noi!(gd, bo, on_hoan_tac, |b| { quy_tac_gd::hoan_tac(&b) });
    noi!(gd, bo, on_bam_nut_thong_bao, |b| { quy_tac_gd::hoan_tac(&b) });

    // ----- Two panes -----
    // ----- Hai ngăn -----
    noi!(gd, bo, on_kich_hoat_ngan, |b, so_ngan| {
        b.sua(|t| t.kich_hoat_ngan(so_ngan.max(0) as usize));
        b.dong_bo();
    });
    noi!(gd, bo, on_len_ngan, |b, so_ngan| {
        b.sua(|t| t.kich_hoat_ngan(so_ngan.max(0) as usize));
        b.dieu_huong(|n| n.len());
    });
    noi!(gd, bo, on_bat_tat_chia_doi, |b| {
        if b.trang_thai.borrow().tab_hien().la_cai_dat() {
            return b.bao(loi::ngon_ngu::tr("Split view is not used in Settings.", "Cài đặt không dùng chia đôi."));
        }
        if let Some(yeu_cau) = b.sua(|t| t.bat_tat_chia_doi()) {
            b.chay(yeu_cau);
        }
        b.dat_lai_hang();
        b.dong_bo();
    });
    noi!(gd, bo, on_doi_cho_hai_ngan, |b| {
        b.sua(|t| t.doi_cho_hai_ngan());
        b.dat_lai_hang();
        b.dong_bo();
    });
    noi!(gd, bo, on_sang_ben_kia, |b, chep| { lenh_tep::sang_ben_kia(&b, chep) });

    // ----- Toolbar file commands, keyboard shortcuts -----
    // ----- Lệnh tệp của thanh công cụ, phím tắt -----
    noi!(gd, bo, on_lenh, |b, ten| { lenh_tep::lenh(&b, ten.as_str()) });
    noi!(gd, bo, on_tao_moi, |b, kieu| { lenh_tep::tao_moi(&b, kieu) });
    noi!(gd, bo, on_dat_sap_xep, |b, cot, giam| { lenh_tep::dat_sap_xep(&b, cot, giam) });
    noi!(gd, bo, on_xac_nhan_doi_ten, |b, chu| { lenh_tep::xac_nhan_doi_ten(&b, chu.as_str()) });
    noi!(gd, bo, on_huy_doi_ten, |b| { lenh_tep::huy_doi_ten(&b) });
    noi!(gd, bo, on_loc_ten, |b, chu| { lenh_tep::loc_ten(&b, chu.as_str()) });
    noi!(gd, bo, on_huy_viec, |_b| { quy_tac_gd::huy_viec() });

    // ----- New window (Ctrl+N) -----
    // ----- Cửa sổ mới (Ctrl+N) -----
    noi!(gd, bo, on_cua_so_moi, |b| { crate::mot_cua_so::mo_cua_so_moi(&b) });

    // ----- Not yet implemented in the preview build -----
    // ----- Phần chưa làm ở bản chạy thử -----
    noi!(gd, bo, on_chua_noi, |b, ten| { b.bao(&loi::trf!("This preview build doesn't support this yet ({ten}).", "Bản chạy thử chưa nối phần này ({ten}).")) });
}

/// The active pane is the left pane and it is showing Whole PC search results.
/// Ngăn hoạt động là ngăn trái và ngăn đó đang hiện kết quả tìm cả máy.
fn dang_o_ket_qua_tim(bo: &BoDieuKhien) -> bool {
    tim_ca_may::dang_hien() && bo.trang_thai.borrow().tab_hien().hoat_dong == 0
}

/// Closes a tab; if it is the last tab, closes the window too, like File Explorer.
/// Đóng một tab; nếu đó là tab cuối cùng thì đóng luôn cửa sổ như File Explorer.
fn dong_tab(bo: &BoDieuKhien, vi_tri: usize) {
    let duong = bo.trang_thai.borrow().cac_tab().get(vi_tri).map(|tab| tab.ngan_hd().duong_dan().to_path_buf());
    if bo.sua(|t| t.dong_tab(vi_tri)) {
        if let Some(d) = duong {
            bo.nho_tab_da_dong(d);
        }
        bo.dat_lai_hang();
        bo.dong_bo();
    } else if bo.trang_thai.borrow().so_tab() == 1 {
        let _ = slint::quit_event_loop();
    }
}
