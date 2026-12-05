//! Trình quản lý tệp (bản chạy thử): chương trình giao diện Slint.
//!
//! Liệt kê, điều hướng, sắp xếp, lọc (crate `loi`); hình xem trước (crate
//! `xem_truoc`); tìm cả máy (crate `tim`); bộ quy tắc đổi tên, dọn rác có
//! xem trước, xác nhận và hoàn tác, cùng mọi lệnh ghi đĩa của thanh lệnh
//! (mới, cắt, chép, dán, đổi tên, xoá) đi qua crate `quy_tac`. Ở đây chỉ nối
//! giao diện với các crate.

// Bản release là ứng dụng cửa sổ, không kèm cửa sổ dòng lệnh.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agent_gd;
mod bang_tam;
mod bieu_tuong_tep;
mod cai_dat;
mod chup;
mod che_do;
mod cua_so_khung;
mod dia_chi;
mod dieu_huong;
mod dieu_khien;
mod do_luong;
mod du_lieu;
mod dung_luong;
mod hicon;
mod he_thong_mau;
mod hinh_xem;
mod kich_ban;
mod lenh_tep;
mod lien_ket;
mod menu_phai;
mod menu_ve;
mod mo_hinh;
mod mot_cua_so;
mod nen_he_thong;
mod noi_day;
mod phien;
mod phim_tat;
mod quy_tac_gd;
mod tham_so;
mod tim_ca_may;
mod tim_thu_muc;
mod trang_ao;
mod theo_doi;
mod tu_do;
mod xem_gd;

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

/// Một cửa sổ: quyết định lần chạy này là bản chính (nghe yêu cầu), gửi sang
/// bản đang chạy rồi thoát (`Ok(None)`), hay là một cửa sổ riêng.
fn mot_cua_so(tham_so: &ThamSo, cai_dat: &cai_dat::CaiDat, ten: &mot_cua_so::TenPhien) -> Option<bool> {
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
    // Đã có bản đang chạy.
    if tham_so.cua_so_moi || (cai_dat.cua_so_moi && !tham_so.chi_gui) {
        return Some(false);
    }
    let duong = tham_so.thu_muc.as_ref().map(|d| tuyet_doi(d));
    match mot_cua_so::gui(ten, duong.as_deref(), true) {
        Ok(()) => None,
        Err(loi) if tham_so.chi_gui => {
            eprintln!("{loi}");
            std::process::exit(4);
        }
        // Bản kia không trả lời: mở cửa sổ riêng thay vì không làm gì.
        Err(_) => Some(false),
    }
}

fn chay(tham_so: ThamSo) -> Result<(), String> {
    let tu_dong = tham_so.tu_dong();
    do_luong::ghi_tien_canh();
    // Thư mục dữ liệu (kho hình, chỉ mục, cài đặt, nhật ký). Chế độ tự chạy
    // không có `--du-lieu` thì không ghi gì.
    du_lieu::dat(tham_so.thu_muc_du_lieu());
    let cai_dat = cai_dat::CaiDat::doc();
    // Language for Rust texts from here on (Slint texts follow once the window exists).
    // Ngôn ngữ cho chữ phía Rust từ đây (chữ Slint đổi theo khi đã có cửa sổ).
    loi::ngon_ngu::dat(cai_dat.ngon_ngu.giai());
    let ten_phien = mot_cua_so::TenPhien::tu(tham_so.ten_phien.as_deref());
    let Some(ban_chinh) = mot_cua_so(&tham_so, &cai_dat, &ten_phien) else {
        // Đã gửi sang bản đang chạy.
        return Ok(());
    };
    mot_cua_so::dat_cau_hinh(mot_cua_so::CauHinh {
        tu_dong,
        ten_phien: tham_so.ten_phien.clone(),
        du_lieu: tham_so.du_lieu.as_ref().map(|d| std::path::absolute(d).unwrap_or_else(|_| d.clone())),
    });

    // Luồng nền lấy biểu tượng tệp của Windows chạy trước, song song với việc dựng cửa sổ.
    bieu_tuong_tep::khoi_dong();
    che_do::chon_nen(&tham_so)?;
    let ui = CuaSo::new().map_err(|loi| format!("Không dựng được cửa sổ: {loi}"))?;
    cai_dat::ap_ngon_ngu(cai_dat.ngon_ngu);
    he_thong_mau::chon_phong(&ui);
    cai_dat::ap_dung_dau(&ui, &cai_dat);
    let nhan = he_thong_mau::ap_dung(&ui, cai_dat.nhan_ehd);
    if tu_dong {
        println!("mau_nhan={} goc={} sang={} toi={}", nhan.nguon, he_thong_mau::hex(nhan.goc), he_thong_mau::hex(nhan.sang), he_thong_mau::hex(nhan.toi));
    }
    cai_dat::noi(&ui);
    cua_so_khung::noi(&ui);
    if let Some((rong, cao)) = tham_so.kich_thuoc {
        ui.window().set_size(slint::LogicalSize::new(rong, cao));
    }

    // Thư mục mở đầu: theo tham số (tệp thì thư mục chứa nó; Trang chủ, Máy này giữ
    // nguyên), không có thì theo cài đặt "Mở ứng dụng tại".
    let thu_muc = match &tham_so.thu_muc {
        Some(duong) if loi::vi_tri_ao::cua(duong).is_some() => duong.clone(),
        Some(duong) => {
            let duong = tuyet_doi(duong);
            if duong.is_file() {
                duong.parent().map(std::path::Path::to_path_buf).unwrap_or(duong)
            } else {
                duong
            }
        }
        None => cai_dat.mo_dau(),
    };
    // Kho hình xem trước: mở ở nền sau khung hình đầu.
    let tep_kho = tham_so
        .kho
        .as_ref()
        .map(|k| std::path::absolute(k).unwrap_or_else(|_| k.clone()))
        .or_else(|| du_lieu::duong("xem_truoc.sqlite"));
    hinh_xem::mo(tep_kho, std::time::Duration::from_millis(150));
    tim_ca_may::khoi_tao(&ui, tham_so.goc_tim.clone());

    // Ở chế độ tự chạy, ứng dụng không nhờ Windows mở tệp nào.
    // Kiểu xem (bố cục, Hiện ▸, cột, kiểu xem theo thư mục): đọc trước khi liệt kê thư mục đầu.
    xem_gd::khoi_tao(&ui, &cai_dat);
    let bo = BoDieuKhien::moi(&ui, thu_muc, !tu_dong);
    // Tab mới (Ctrl+T, nút +) và Win+E gửi sang bản này: mở nơi theo cài đặt.
    bo.dat_thu_muc_tab_moi(cai_dat.mo_dau());
    noi_day::noi(&ui, &bo);
    // Tab (Ctrl+Tab, Ctrl+số, kéo, chuột giữa), ô địa chỉ, bộ lọc tìm, phím tắt (F1).
    dieu_huong::noi(&ui, &bo);
    xem_gd::noi(&ui, &bo);
    // Chuột phải (bảng chọn của Windows), Shift+F10, phím Menu.
    menu_phai::noi(&ui, &bo);
    quy_tac_gd::khoi_tao(&ui);
    // Agent lớn: chỉ tìm chương trình (không chạy gì); phiên mở khi người dùng cần.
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
    // Chế độ tự chạy dùng bảng tạm nội bộ: không đọc, không ghi bảng tạm của người dùng.
    lenh_tep::khoi_tao(&bo, tu_dong);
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
            let phai = std::path::absolute(phai).unwrap_or_else(|_| phai.clone());
            gd.invoke_kich_hoat_ngan(1);
            gd.invoke_mo_loi_tat(phai.to_string_lossy().as_ref().into());
            gd.invoke_kich_hoat_ngan(0);
        }
    }

    // Mở lại các tab lần trước: chỉ lần mở đầu không có thư mục truyền vào (mở
    // kèm thư mục hay gửi sang bản đang chạy thì chỉ thêm tab đó). Cửa sổ mở
    // lại từ phiên khác (`--mo-phien`) áp đúng tệp của nó.
    if let Some(tep) = &tham_so.mo_phien {
        phien::ap_tep(&bo, tep);
    } else if tham_so.thu_muc.is_none() && !tham_so.cua_so_moi && (ban_chinh || tu_dong) {
        phien::khoi_phuc(&bo);
    }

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
    // Đóng phiên agent lớn (giết cả cây tiến trình), chỉ mục (lưu xuống đĩa) và kho hình
    // (ghi nốt) trước khi thoát.
    // Ghi các tab của cửa sổ này để lần sau mở lại.
    phien::luu(&bo);
    agent_gd::dong();
    tim_ca_may::dong();
    hinh_xem::dong();
    ket_qua
}

/// Đường dẫn tuyệt đối; vị trí ảo (`::{CLSID}`: Trang chủ, Máy này) giữ nguyên.
fn tuyet_doi(d: &std::path::Path) -> std::path::PathBuf {
    if loi::vi_tri_ao::cua(d).is_some() {
        return d.to_path_buf();
    }
    std::path::absolute(d).unwrap_or_else(|_| d.to_path_buf())
}
