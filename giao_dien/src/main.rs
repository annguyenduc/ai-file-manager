//! File manager (preview build): the Slint GUI program.
//!
//! Listing, navigation, sorting, filtering (crate `loi`); preview images (crate
//! `xem_truoc`); whole-machine search (crate `tim`); rename rule sets, cleanup with
//! preview, confirmation and undo, plus every disk-writing command of the command bar
//! (new, cut, copy, paste, rename, delete) go through crate `quy_tac`. This file only
//! wires the UI to the crates.
//! Trình quản lý tệp (bản chạy thử): chương trình giao diện Slint.
//!
//! Liệt kê, điều hướng, sắp xếp, lọc (crate `loi`); hình xem trước (crate
//! `xem_truoc`); tìm cả máy (crate `tim`); bộ quy tắc đổi tên, dọn rác có
//! xem trước, xác nhận và hoàn tác, cùng mọi lệnh ghi đĩa của thanh lệnh
//! (mới, cắt, chép, dán, đổi tên, xoá) đi qua crate `quy_tac`. Ở đây chỉ nối
//! giao diện với các crate.

// Release builds are windowed apps, without a console window.
// Bản release là ứng dụng cửa sổ, không kèm cửa sổ dòng lệnh.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agent_gd;
mod bang_tam;
mod bat_explorer;
mod bieu_tuong_tep;
mod cai_cli;
mod cai_dat;
mod cay_thu_muc;
mod chuot;
mod cong_cu;
mod chi_tiet;
mod chon_chi_tiet;
mod cot_shell;
mod dai_dien;
mod chup;
mod che_do;
mod cua_so_khung;
mod cua_so_viec;
mod dam_may;
mod dia_chi;
mod dieu_huong;
mod dieu_khien;
mod do_luong;
mod du_lieu;
mod dung_luong;
mod goi_y_muc;
mod hicon;
mod he_thong_mau;
mod hieu_nang;
mod hinh_xem;
mod kich_ban;
mod keo_tab;
mod lenh_tep;
mod lien_ket;
mod md_khoi;
mod menu_moi;
mod mang;
mod thung_rac;
mod thu_vien;
mod menu_phai;
mod menu_shell;
mod menu_xep;
mod mo_hinh;
mod mot_cua_so;
mod nen_he_thong;
mod noi_day;
mod noi_dung_xem;
mod phien;
mod phim_tat;
mod quy_tac_gd;
mod tham_so;
mod ti_le;
mod quet;
mod tieu_diem;
mod the_bay;
mod thiet_bi;
mod tim_ca_may;
mod tim_thu_muc;
mod trang_ao;
mod theo_doi;
mod tu_do;
mod tuy_chon;
mod viec_ngoai;
mod xem_gd;
mod xem_nhanh;

slint::include_modules!();

use dieu_khien::BoDieuKhien;
use slint::ComponentHandle;
use std::process::ExitCode;
use tham_so::ThamSo;

fn main() -> ExitCode {
    let tham_so = match tham_so::doc(std::env::args().skip(1)) {
        Ok(tham_so) => tham_so,
        Err(cau) => {
            eprintln!("{cau}");
            return ExitCode::from(2);
        }
    };
    if let Some(bat) = tham_so.dat_mo_thu_muc {
        return match lien_ket::dat(bat) {
            Ok(cau) => {
                println!("{cau}");
                ExitCode::SUCCESS
            }
            Err(cau) => {
                eprintln!("{cau}");
                ExitCode::FAILURE
            }
        };
    }
    if tham_so.cua_so_viec {
        return match cua_so_viec::chay(tham_so) {
            Ok(()) => ExitCode::SUCCESS,
            Err(cau) => {
                eprintln!("{cau}");
                ExitCode::FAILURE
            }
        };
    }
    // Win+E (no path) or an unknown virtual folder: `thu_muc` left empty, open the location per the
    // "Open app at" setting (Home / This PC), even when forwarded to the running
    // instance (that instance opens a new tab there).
    // Invoked by Windows ("Open folders with File Manager" enabled): if the app fails
    // midway, the folder can still be opened with File Explorer.
    // Win+E (không đường dẫn) hay thư mục ảo lạ: `thu_muc` để trống, mở nơi theo
    // cài đặt "Mở ứng dụng tại" (Trang chủ / Máy này), kể cả khi gửi sang bản đang
    // chạy (bản đó mở tab mới ở nơi đó).
    // Do Windows gọi (đã bật "Mở thư mục bằng Quản lý tệp"): nếu ứng dụng hỏng
    // giữa chừng thì vẫn mở được thư mục bằng File Explorer.
    let tu_windows = tham_so.tu_windows.then(|| tham_so.thu_muc.clone());
    let ket_qua = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| chay(tham_so))).unwrap_or_else(|_| Err("Ứng dụng gặp lỗi nặng.".into()));
    match ket_qua {
        Ok(()) => ExitCode::SUCCESS,
        Err(loi) => {
            eprintln!("{loi}");
            if let Some(duong) = tu_windows {
                lien_ket::mo_bang_explorer(duong.as_deref());
            }
            ExitCode::FAILURE
        }
    }
}

/// Single window: decides whether this run is the primary instance (listens for requests),
/// forwards to the running instance and exits (`Ok(None)`), or is a separate window.
/// Một cửa sổ: quyết định lần chạy này là bản chính (nghe yêu cầu), gửi sang
/// bản đang chạy rồi thoát (`Ok(None)`), hay là một cửa sổ riêng.
fn mot_cua_so(tham_so: &ThamSo, cai_dat: &cai_dat::CaiDat, ten: &mot_cua_so::TenPhien) -> Option<bool> {
    // Automated mode: always standalone; only listens when it has its own test session name.
    // Chế độ tự chạy: luôn độc lập; chỉ nghe khi có tên phiên thử riêng.
    if tham_so.tu_dong() {
        return Some(ten.thu && mot_cua_so::la_ban_dau(ten));
    }
    if mot_cua_so::la_ban_dau(ten) {
        if tham_so.chi_gui {
            eprintln!("Không có bản nào đang chạy để gửi.");
            std::process::exit(4);
        }
        return Some(true);
    }
    // An instance is already running.
    // Đã có bản đang chạy.
    if tham_so.cua_so_moi {
        return Some(false);
    }
    let duong = tham_so.thu_muc.as_ref().map(|d| tuyet_doi(d));
    if cai_dat.cua_so_moi && !tham_so.chi_gui {
        // New windows for new folders only: a folder already open in some window is shown there.
        // Cửa sổ mới chỉ cho thư mục chưa mở: thư mục đang mở ở cửa sổ nào thì tới cửa sổ đó.
        let da_mo = duong.as_ref().is_some_and(|d| {
            let (thu_muc, chon) = mot_cua_so::tach_tep(d);
            keo_tab::nho_cua_so_khac(&thu_muc, chon.as_deref(), true)
        });
        return if da_mo { None } else { Some(false) };
    }
    match mot_cua_so::gui(ten, duong.as_deref(), true) {
        Ok(()) => None,
        Err(loi) if tham_so.chi_gui => {
            eprintln!("{loi}");
            std::process::exit(4);
        }
        // The other instance didn't respond: open a separate window instead of doing nothing.
        // Bản kia không trả lời: mở cửa sổ riêng thay vì không làm gì.
        Err(_) => Some(false),
    }
}

fn chay(tham_so: ThamSo) -> Result<(), String> {
    let tu_dong = tham_so.tu_dong();
    do_luong::ghi_tien_canh();
    // Data folder (image cache, index, settings, logs). Automated mode
    // without `--du-lieu` writes nothing.
    // Thư mục dữ liệu (kho hình, chỉ mục, cài đặt, nhật ký). Chế độ tự chạy
    // không có `--du-lieu` thì không ghi gì.
    du_lieu::dat(tham_so.thu_muc_du_lieu());
    // Interface scale: a pinned size must reach Slint before any window or thread exists.
    // Tỷ lệ giao diện: cỡ đã ghim phải tới Slint trước khi có cửa sổ hay luồng nào.
    ti_le::khoi_dau();
    let cai_dat = cai_dat::CaiDat::doc();
    // Language for Rust texts from here on (Slint texts follow once the window exists).
    // Ngôn ngữ cho chữ phía Rust từ đây (chữ Slint đổi theo khi đã có cửa sổ).
    loi::ngon_ngu::dat(cai_dat.ngon_ngu.giai());
    let ten_phien = mot_cua_so::TenPhien::tu(tham_so.ten_phien.as_deref());
    mot_cua_so::dat_cau_hinh(mot_cua_so::CauHinh {
        tu_dong,
        ten_phien: tham_so.ten_phien.clone(),
        du_lieu: tham_so.du_lieu.as_ref().map(|d| std::path::absolute(d).unwrap_or_else(|_| d.clone())),
    });
    let Some(ban_chinh) = mot_cua_so(&tham_so, &cai_dat, &ten_phien) else {
        // Forwarded to the running instance.
        // Đã gửi sang bản đang chạy.
        return Ok(());
    };

    // The background thread fetching Windows file icons starts first, in parallel with building the window.
    // Luồng nền lấy biểu tượng tệp của Windows chạy trước, song song với việc dựng cửa sổ.
    bieu_tuong_tep::khoi_dong();
    che_do::chon_nen(&tham_so)?;
    let ui = CuaSo::new().map_err(|loi| format!("Không dựng được cửa sổ: {loi}"))?;
    cai_dat::ap_ngon_ngu(cai_dat.ngon_ngu);
    he_thong_mau::chon_phong(&ui);
    cai_dat::ap_dung_dau(&ui, &cai_dat);
    tuy_chon::khoi_dau(&ui);
    let nhan = he_thong_mau::ap_dung(&ui, cai_dat.nhan_ehd);
    he_thong_mau::ap_dung_tiep_can(&ui);
    if tu_dong {
        println!("mau_nhan={} goc={} sang={} toi={}", nhan.nguon, he_thong_mau::hex(nhan.goc), he_thong_mau::hex(nhan.sang), he_thong_mau::hex(nhan.toi));
    }
    cai_dat::noi(&ui);
    tuy_chon::noi(&ui);
    cua_so_khung::noi(&ui);
    if let Some((rong, cao)) = tham_so.kich_thuoc {
        ui.window().set_size(slint::LogicalSize::new(rong, cao));
    }
    // A torn-off tab: the new window opens where the tab was dropped (not for the off-screen
    // automated modes).
    // Tab kéo tách ra: cửa sổ mới mở ở chỗ thả tab (không áp cho chế độ tự chạy ngoài màn hình).
    if let (Some((x, y)), false) = (tham_so.vi_tri, tham_so.ngam || tham_so.tu_chup.is_some()) {
        ui.window().set_position(slint::PhysicalPosition::new(x, y));
    }

    // Initial folder: from the arguments (a file means its containing folder; Home, This PC kept
    // as is), otherwise per the "Open app at" setting.
    // Thư mục mở đầu: theo tham số (tệp thì thư mục chứa nó; Trang chủ, Máy này giữ
    // nguyên), không có thì theo cài đặt "Mở ứng dụng tại".
    let thu_muc = match &tham_so.thu_muc {
        Some(duong) if loi::vi_tri_ao::cua(duong).is_some() || thiet_bi::la(duong) => duong.clone(),
        Some(duong) => {
            let duong = tuyet_doi(duong);
            if duong.is_file() && !loi::vi_tri_ao::la_thu_vien(&duong) {
                duong.parent().map(std::path::Path::to_path_buf).unwrap_or(duong)
            } else {
                duong
            }
        }
        None => cai_dat.mo_dau(),
    };
    // Preview image cache: opened in the background after the first frame.
    // Kho hình xem trước: mở ở nền sau khung hình đầu.
    let tep_kho = tham_so
        .kho
        .as_ref()
        .map(|k| std::path::absolute(k).unwrap_or_else(|_| k.clone()))
        .or_else(|| du_lieu::duong("xem_truoc.sqlite"));
    hinh_xem::mo(tep_kho, std::time::Duration::from_millis(150));
    tim_ca_may::khoi_tao(&ui, tham_so.goc_tim.clone());

    // In automated mode, the app asks Windows to open no files.
    // View style (layout, Show ▸, columns, per-folder view): read before listing the first folder.
    // Ở chế độ tự chạy, ứng dụng không nhờ Windows mở tệp nào.
    // Kiểu xem (bố cục, Hiện ▸, cột, kiểu xem theo thư mục): đọc trước khi liệt kê thư mục đầu.
    xem_gd::khoi_tao(&ui, &cai_dat);
    let bo = BoDieuKhien::moi(&ui, thu_muc, !tu_dong);
    // New tab (Ctrl+T, + button) and Win+E forwarded to this instance: open the location per settings.
    // Tab mới (Ctrl+T, nút +) và Win+E gửi sang bản này: mở nơi theo cài đặt.
    bo.dat_thu_muc_tab_moi(cai_dat.mo_dau());
    noi_day::noi(&ui, &bo);
    // Tabs (Ctrl+Tab, Ctrl+number, drag, middle-click), address bar, search filter, shortcuts (F1).
    // Tab (Ctrl+Tab, Ctrl+số, kéo, chuột giữa), ô địa chỉ, bộ lọc tìm, phím tắt (F1).
    dieu_huong::noi(&ui, &bo);
    goi_y_muc::noi(&ui, &bo);
    keo_tab::noi(&ui, &bo);
    xem_gd::noi(&ui, &bo);
    // Right-click (Windows context menu), Shift+F10, Menu key.
    // Chuột phải (bảng chọn của Windows), Shift+F10, phím Menu.
    menu_phai::noi(&ui, &bo);
    quy_tac_gd::khoi_tao(&ui);
    // Large agent: only locates the program (runs nothing); the session opens when the user needs it.
    // Agent lớn: chỉ tìm chương trình (không chạy gì); phiên mở khi người dùng cần.
    cai_cli::noi(&ui);
    cong_cu::noi(&ui);
    chuot::khoi_tao(&ui);
    hieu_nang::noi(&ui);
    agent_gd::khoi_tao(
        &ui,
        &cai_dat,
        agent_gd::KhoiTao {
            tu_dong,
            ep_noi: tham_so.agent.clone(),
            chuong_trinh: tham_so.agent_chuong_trinh.as_ref().map(|p| std::path::absolute(p).unwrap_or_else(|_| p.clone())),
            muc: tham_so.agent_muc.clone(),
        },
    );
    // Automated mode uses the internal clipboard: neither reads nor writes the user's clipboard.
    // Chế độ tự chạy dùng bảng tạm nội bộ: không đọc, không ghi bảng tạm của người dùng.
    lenh_tep::khoi_tao(&bo, tu_dong);
    // The primary instance listens for "open this folder" requests from later launches.
    // Bản chính nghe yêu cầu "mở thư mục này" của các lần mở sau.
    if ban_chinh {
        mot_cua_so::nghe(&ten_phien);
    }

    let gd = ui.global::<GD>();
    if tham_so.hien_agent {
        gd.set_hien_khung_phai(true);
        gd.set_muc_khung_phai(1);
    }
    if tham_so.chia_doi {
        gd.invoke_bat_tat_chia_doi();
        if let Some(phai) = &tham_so.thu_muc_phai {
            let phai = tuyet_doi(phai);
            gd.invoke_kich_hoat_ngan(1);
            gd.invoke_mo_loi_tat(phai.to_string_lossy().as_ref().into());
            gd.invoke_kich_hoat_ngan(0);
        }
    }

    // Restore the previous tabs: only on the first launch without a folder argument (launching
    // with a folder or forwarding to the running instance only adds that tab). A window reopened
    // from another session (`--mo-phien`) applies exactly its own file.
    // Mở lại các tab lần trước: chỉ lần mở đầu không có thư mục truyền vào (mở
    // kèm thư mục hay gửi sang bản đang chạy thì chỉ thêm tab đó). Cửa sổ mở
    // lại từ phiên khác (`--mo-phien`) áp đúng tệp của nó.
    if let Some(tep) = &tham_so.mo_phien {
        phien::ap_tep(&bo, tep);
    } else if tham_so.thu_muc.is_none() && !tham_so.cua_so_moi && (ban_chinh || tu_dong) {
        phien::khoi_phuc(&bo);
    }

    // Keep the automated runners alive until the end of the event loop.
    // Giữ các bộ tự chạy sống tới hết vòng lặp sự kiện.
    let _tu_chay = if tham_so.do_khoi_dong {
        tu_do::do_khoi_dong(&ui, &bo);
        None
    } else if tham_so.do_cuon {
        tu_do::do_cuon(&ui, &bo);
        None
    } else if tu_dong {
        Some(che_do::tu_chay(&ui, &bo, &tham_so))
    } else {
        None
    };

    do_luong::ghi_tien_canh();
    let ket_qua = ui.run().map_err(|loi| format!("Vòng lặp giao diện dừng vì lỗi: {loi}"));
    // Close the large agent session (killing the whole process tree), the index (saved to disk) and
    // the image cache (finish writing) before exiting.
    // Save this window's tabs to reopen them next time.
    // Đóng phiên agent lớn (giết cả cây tiến trình), chỉ mục (lưu xuống đĩa) và kho hình
    // (ghi nốt) trước khi thoát.
    // Ghi các tab của cửa sổ này để lần sau mở lại.
    // Not when its only tab moved to another window: that window has it now.
    // Trừ khi tab duy nhất đã nhập sang cửa sổ khác: cửa sổ đó đang giữ nó.
    if !keo_tab::da_nhap() {
        phien::luu(&bo);
    }
    agent_gd::dong();
    tim_ca_may::dong();
    hinh_xem::dong();
    // A disk write still running in this process is finished first: ending now would leave it half done.
    // Việc ghi đĩa còn chạy trong tiến trình này thì làm nốt: kết thúc ngay sẽ để lại việc dở dang.
    quy_tac_gd::cho_ghi_xong();
    ket_qua
}

/// Absolute path; virtual locations (`::{CLSID}`: Home, This PC) kept as is.
/// Đường dẫn tuyệt đối; vị trí ảo (`::{CLSID}`: Trang chủ, Máy này) giữ nguyên.
fn tuyet_doi(d: &std::path::Path) -> std::path::PathBuf {
    if loi::vi_tri_ao::cua(d).is_some() || thiet_bi::la(d) {
        return d.to_path_buf();
    }
    std::path::absolute(d).unwrap_or_else(|_| d.to_path_buf())
}
