//! Nối các lời gọi lại của giao diện với bộ điều khiển. Mỗi lời gọi lại chỉ
//! làm ba việc: gọi lõi sửa trạng thái, chạy yêu cầu liệt kê nếu có, đồng bộ
//! lại giao diện.

use crate::dieu_khien::BoDieuKhien;
use crate::{agent_gd, lenh_tep, quy_tac_gd, tim_ca_may, CuaSo, GD};
use loi::Cot;
use slint::ComponentHandle;
use std::path::PathBuf;
use std::rc::Rc;

/// Gắn một lời gọi lại: `noi!(gd, bo, on_ten, |bo, tham_so...| thân)`.
macro_rules! noi {
    ($gd:ident, $bo:ident, $ten:ident, |$b:ident $(, $tham_so:ident)*| $than:block) => {{
        let $b = $bo.clone();
        $gd.$ten(move |$($tham_so),*| $than);
    }};
}

thread_local! {
    /// Lần nhấn chuột trái trước vào một mục: (lúc, ngăn, hàng).
    static NHAN_TRUOC: std::cell::Cell<Option<(std::time::Instant, i32, i32)>> = const { std::cell::Cell::new(None) };
}

/// Bấm đúp do ứng dụng tự nhận: lần nhấn này vào đúng mục của lần nhấn trước, không kèm phím,
/// trong thời gian bấm đúp của Windows. Không dùng `double-clicked` của Slint: bộ đếm lần bấm
/// của nó bị xoá mỗi khi phần tử dưới con trỏ đổi (rê chuột giả của phần dò kéo thả, hàng dựng
/// lại, chuột rời cửa sổ…), làm lần bấm đúp sau thường không được nhận.
fn la_bam_dup(so_ngan: i32, hang: i32, co_phim: bool) -> bool {
    let bay_gio = std::time::Instant::now();
    let truoc = NHAN_TRUOC.with(|n| n.replace(if co_phim { None } else { Some((bay_gio, so_ngan, hang)) }));
    // SAFETY: hàm không tham số của Windows.
    let han = u128::from(unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() });
    let dup = !co_phim && truoc.is_some_and(|(luc, n, h)| n == so_ngan && h == hang && bay_gio.duration_since(luc).as_millis() <= han);
    if dup {
        // Lần nhấn thứ ba không tính là bấm đúp nữa.
        NHAN_TRUOC.with(|n| n.set(None));
    }
    dup
}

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
    noi!(gd, bo, on_dong_tab_hien, |b| {
        let vi_tri = b.trang_thai.borrow().vi_tri_tab();
        dong_tab(&b, vi_tri);
    });
    noi!(gd, bo, on_chon_tab, |b, vi_tri| {
        b.sua(|t| t.chon_tab(vi_tri.max(0) as usize));
        b.dat_lai_hang();
        b.dong_bo();
    });

    // ----- Điều hướng của ngăn đang hoạt động -----
    noi!(gd, bo, on_lui, |b| { b.dieu_huong(|n| n.lui()) });
    noi!(gd, bo, on_toi, |b| { b.dieu_huong(|n| n.toi()) });
    noi!(gd, bo, on_len, |b| { b.dieu_huong(|n| n.len()) });
    noi!(gd, bo, on_lam_moi, |b| { b.dieu_huong(|n| Some(n.tai_lai())) });
    // Ô địa chỉ: %BIẾN%, shell:, UNC, tệp, lệnh (src/dia_chi.rs).
    noi!(gd, bo, on_di_toi, |b, van_ban| { crate::dia_chi::di_toi(&b, van_ban.as_str()) });
    noi!(gd, bo, on_mo_loi_tat, |b, duong_dan| { b.dieu_huong(|n| Some(n.di_toi(PathBuf::from(duong_dan.as_str())))) });
    noi!(gd, bo, on_khoi_phuc_dia_chi, |b| { b.khoi_phuc_dia_chi() });

    // ----- Lọc, sắp xếp, chọn, mở -----
    // Ô tìm ở chế độ Cả máy thì chữ gõ là câu tìm; ngăn trái đang hiện kết
    // quả thì chọn, mở, phím lên xuống đi theo danh sách kết quả.
    noi!(gd, bo, on_dat_loc, |b, van_ban| {
        if tim_ca_may::bat() {
            tim_ca_may::dat_truy_van(&b, van_ban.as_str());
            return;
        }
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
    // Bấm chuột (có thể kèm Ctrl / Shift). Kết quả tìm cả máy chỉ chọn một mục.
    noi!(gd, bo, on_bam_hang, |b, so_ngan, hang, ctrl, shift| {
        // Lần nhấn thứ hai vào cùng mục trong thời gian bấm đúp của Windows: mở mục.
        if la_bam_dup(so_ngan, hang, ctrl || shift) {
            mo_hang(&b, so_ngan, hang);
            return;
        }
        if so_ngan == 0 && tim_ca_may::dang_hien() {
            b.sua(|t| t.kich_hoat_ngan(0));
            tim_ca_may::chon(usize::try_from(hang).ok());
            b.dong_bo();
            return;
        }
        let Ok(hang) = usize::try_from(hang) else { return };
        // Bấm vào mục trong vùng chọn nhiều mục: giữ vùng chọn để kéo cả nhóm (src/keo_tha.rs).
        if !ctrl && !shift && lenh_tep::keo_tha::hoan_chon(&b, so_ngan.max(0) as usize, hang) {
            return;
        }
        b.doi_vung_chon(so_ngan.max(0) as usize, |n| n.bam_chon(hang, ctrl, shift));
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

    // ----- Kiểu xem: src/xem_gd.rs (bố cục theo ngăn, nhớ theo thư mục) -----

    // ----- Tìm cả máy -----
    noi!(gd, bo, on_doi_che_do_tim, |b| { tim_ca_may::doi_che_do(&b) });
    noi!(gd, bo, on_bat_tat_o_tim, |b, vi_tri| { tim_ca_may::bat_tat_o(&b, vi_tri.max(0) as usize) });

    // ----- Bộ quy tắc (khung Agent) -----
    noi!(gd, bo, on_chay_quy_tac, |b, viec| { quy_tac_gd::chay(&b, viec) });
    noi!(gd, bo, on_gui_agent, |b, cau| { quy_tac_gd::gui_agent(&b, cau.as_str()) });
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

    // ----- Lệnh tệp của thanh công cụ, phím tắt -----
    noi!(gd, bo, on_lenh, |b, ten| { lenh_tep::lenh(&b, ten.as_str()) });
    noi!(gd, bo, on_tao_moi, |b, kieu| { lenh_tep::tao_moi(&b, kieu) });
    noi!(gd, bo, on_dat_sap_xep, |b, cot, giam| { lenh_tep::dat_sap_xep(&b, cot, giam) });
    noi!(gd, bo, on_xac_nhan_doi_ten, |b, chu| { lenh_tep::xac_nhan_doi_ten(&b, chu.as_str()) });
    noi!(gd, bo, on_huy_doi_ten, |b| { lenh_tep::huy_doi_ten(&b) });
    noi!(gd, bo, on_loc_ten, |b, chu| { lenh_tep::loc_ten(&b, chu.as_str()) });
    noi!(gd, bo, on_huy_viec, |_b| { quy_tac_gd::huy_viec() });

    // ----- Cửa sổ mới (Ctrl+N) -----
    noi!(gd, bo, on_cua_so_moi, |b| { crate::mot_cua_so::mo_cua_so_moi(&b) });

    // ----- Phần chưa làm ở bản chạy thử -----
    noi!(gd, bo, on_chua_noi, |b, ten| { b.bao(&loi::trf!("This preview build doesn't support this yet ({ten}).", "Bản chạy thử chưa nối phần này ({ten}).")) });
}

/// Ngăn hoạt động là ngăn trái và ngăn đó đang hiện kết quả tìm cả máy.
fn dang_o_ket_qua_tim(bo: &BoDieuKhien) -> bool {
    tim_ca_may::dang_hien() && bo.trang_thai.borrow().tab_hien().hoat_dong == 0
}

/// Đóng một tab; nếu đó là tab cuối cùng thì đóng luôn cửa sổ như File Explorer.
fn dong_tab(bo: &BoDieuKhien, vi_tri: usize) {
    if bo.sua(|t| t.dong_tab(vi_tri)) {
        bo.dat_lai_hang();
        bo.dong_bo();
    } else if bo.trang_thai.borrow().so_tab() == 1 {
        let _ = slint::quit_event_loop();
    }
}
