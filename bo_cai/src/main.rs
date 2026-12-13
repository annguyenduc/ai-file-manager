//! Bộ cài đặt / gỡ của Quản lý tệp (QuanLyTep-1.2.2-setup.exe).
//!
//! Có gói nối sau thì là bộ cài; không có gói (bản chép vào thư mục cài thành
//! go_cai_dat.exe) thì là bộ gỡ / sửa đổi. Cài cho cả máy: manifest
//! requireAdministrator, Windows hỏi UAC đúng một lần khi mở. Trình cài đặt
//! đi từng trang như bộ cài Windows thường (thứ tự trang ở `trang.rs`); đã cài
//! thì mở trang bảo trì (Sửa đổi, Cài lại / Cập nhật, Gỡ). Tuỳ chọn riêng của
//! người dùng (mở thư mục bằng Quản lý tệp) do ứng dụng tự đặt bằng quyền
//! thường của người đang đăng nhập, không ghi HKCU từ tiến trình quyền cao.
//! `--thu-khong-ghi` chỉ in các bước, không ghi gì, không cần quyền quản trị
//! (từ cửa sổ thường: đặt `__COMPAT_LAYER=RunAsInvoker` để Windows không hỏi UAC).

// Bản release là ứng dụng cửa sổ, không kèm cửa sổ dòng lệnh.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

slint::include_modules!();

use bo_cai::ke_hoach::{BoiCanh, DaCai, ThanhPhan};
use bo_cai::tham_so::{doc_tham_so, ThamSo};
use bo_cai::trang::{self as tr, BAO_TRI, DANG_LAM, GIAY_PHEP, SAN_SANG, THU_MUC, XAC_NHAN_GO, XONG};
use bo_cai::viec::{self, CheDo, TuyChonCai, TuyChonGo};
use bo_cai::{goi, he_thong, hop_thoai, vi_tri};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tich_hop::dang_ky::DangKy;
use tich_hop::noi_cai::{self, PHIEN_BAN, TEP_UNG_DUNG};
use tich_hop::{mo_thu_muc, DangKyMay, DangKyThat};
use loi::ngon_ngu::{self, LuaChon};
use loi::trf;

/// Ứng dụng cửa sổ không có dòng lệnh: chạy từ cửa sổ dòng lệnh mà không
/// chuyển hướng đầu ra thì gắn vào cửa sổ đó để in được lời báo.
fn gan_dong_lenh() {
    use windows_sys::Win32::System::Console::{AttachConsole, GetStdHandle, ATTACH_PARENT_PROCESS, STD_OUTPUT_HANDLE};
    // SAFETY: chỉ hỏi và gắn bàn điều khiển của tiến trình cha.
    unsafe {
        if GetStdHandle(STD_OUTPUT_HANDLE).is_null() {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

/// Chỉ nạp DLL từ System32 (bộ cài chạy quyền cao từ thư mục Tải về).
fn chi_nap_dll_he_thong() {
    use windows_sys::Win32::System::LibraryLoader::{SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32};
    // SAFETY: chỉ đổi chính sách tìm DLL của tiến trình này.
    unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) };
}

/// Mở ứng dụng vừa cài bằng quyền thường (không mang quyền quản trị của bộ cài).
fn mo_ung_dung(exe: &Path, thu_muc: &Path) -> Result<(), String> {
    if he_thong::la_quan_tri() {
        he_thong::mo_khong_nang_quyen(exe, thu_muc)
    } else {
        std::process::Command::new(exe).current_dir(thu_muc).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
}

/// Mở DOC_TRUOC.txt bằng Notepad quyền thường (không để Notepad quyền cao).
fn mo_huong_dan(thu_muc: &Path) -> Result<(), String> {
    let tep = thu_muc.join("DOC_TRUOC.txt");
    let notepad = he_thong::thu_muc_he_thong().join("notepad.exe");
    let tep_chu = tep.to_string_lossy().into_owned();
    if he_thong::la_quan_tri() {
        he_thong::chay_khong_nang_quyen(&notepad, &[&tep_chu], thu_muc, None).map(|_| ())
    } else {
        std::process::Command::new(notepad).arg(&tep).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
}

fn main() -> ExitCode {
    chi_nap_dll_he_thong();
    // Setup has no language setting: follow the Windows display language.
    // Bộ cài không có cài đặt ngôn ngữ: theo ngôn ngữ hiển thị của Windows.
    ngon_ngu::dat(LuaChon::TuDong.giai());
    let ts = match doc_tham_so(std::env::args().skip(1)) {
        Ok(ts) => ts,
        Err(cau) => {
            gan_dong_lenh();
            eprintln!("{cau}");
            return ExitCode::from(2);
        }
    };
    if ts.im_lang {
        gan_dong_lenh();
    }
    let goi = match std::env::current_exe().and_then(std::fs::read).map_err(|e| e.to_string()).and_then(goi::tach) {
        Ok(g) => g,
        Err(cau) => {
            eprintln!("{cau}");
            return ExitCode::from(3);
        }
    };
    // Bộ gỡ (không gói) không có cờ thì: dòng lệnh là gỡ (như trước), cửa sổ là trang bảo trì.
    let che_do = if ts.go {
        CheDo::Go
    } else if ts.sua {
        CheDo::SuaDoi
    } else if goi.is_none() && (ts.thu_khong_ghi || ts.im_lang) {
        CheDo::Go
    } else {
        CheDo::Cai
    };
    if ts.thu_khong_ghi {
        gan_dong_lenh();
        return match viec::in_ke_hoach(che_do, goi.as_ref(), &ts) {
            Ok(dong) => {
                for d in dong {
                    println!("{d}");
                }
                ExitCode::SUCCESS
            }
            Err(cau) => {
                eprintln!("{cau}");
                ExitCode::FAILURE
            }
        };
    }
    if ts.im_lang && ts.tu_chup.is_none() {
        return match che_do {
            CheDo::Go => im_lang_go(&ts),
            CheDo::SuaDoi => im_lang_cai(&ts, goi.as_ref(), CheDo::SuaDoi),
            CheDo::Cai => im_lang_cai(&ts, goi.as_ref(), CheDo::Cai),
        };
    }
    match giao_dien(&ts, goi) {
        Ok(()) => ExitCode::SUCCESS,
        Err(cau) => {
            eprintln!("{cau}");
            ExitCode::FAILURE
        }
    }
}

// ------------------------------------------------------------ im lặng

/// Chờ các bản Quản lý tệp chạy từ thư mục cài đóng lại. Không đóng hộ.
fn cho_dong(thu_muc: &Path, giay: u64) -> bool {
    let het = Instant::now() + Duration::from_secs(giay);
    let mut da_bao = false;
    loop {
        if viec::dang_chay(thu_muc).is_empty() {
            return true;
        }
        if Instant::now() >= het {
            return false;
        }
        if !da_bao {
            println!("{}", trf!("AI File Manager is open. Waiting for you to close it (up to {giay} seconds)…", "Quản lý tệp đang mở. Chờ bạn đóng ứng dụng (tối đa {giay} giây)…"));
            da_bao = true;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn in_tien_do(td: f32, chu: &str, _huy_duoc: bool) {
    println!("[{:>3.0}%] {chu}", td * 100.0);
}

fn ma_loi(cau: &str) -> ExitCode {
    eprintln!("{cau}");
    if cau == viec::DANG_MO || cau == viec::DANG_MO_EN {
        ExitCode::from(5)
    } else {
        ExitCode::FAILURE
    }
}

/// Cài (hoặc cài lại / cập nhật) và sửa đổi không giao diện.
fn im_lang_cai(ts: &ThamSo, goi: Option<&goi::Goi>, che_do: CheDo) -> ExitCode {
    if che_do == CheDo::Cai && goi.is_none() {
        eprintln!(
            "{}",
            trf!(
                "This file is the uninstaller and doesn't contain the program files. Install with QuanLyTep-{PHIEN_BAN}-setup.exe; add --sua to modify, --go to uninstall.",
                "Tệp này là bộ gỡ, không mang tệp chương trình. Cài bằng QuanLyTep-{PHIEN_BAN}-setup.exe; sửa đổi thì thêm --sua, gỡ thì thêm --go."
            )
        );
        return ExitCode::from(2);
    }
    let da_cai = DaCai::doc(&DangKyMay);
    let Some(thu_muc) = ts.thu_muc.clone().or_else(|| da_cai.as_ref().map(|d| d.thu_muc.clone())).or_else(noi_cai::thu_muc_cai) else {
        eprintln!("{}", ngon_ngu::tr("Couldn't find the Program Files folder.", "Không tìm thấy thư mục Program Files."));
        return ExitCode::FAILURE;
    };
    let (tc, _) = viec::tuy_chon_tu_tham_so(ts, che_do, da_cai.as_ref());
    let viec_lam = if che_do == CheDo::SuaDoi {
        ngon_ngu::tr("Modifying", "Sửa đổi")
    } else if da_cai.is_some() {
        ngon_ngu::tr("Reinstalling", "Cài lại")
    } else {
        ngon_ngu::tr("Installing", "Cài")
    };
    let (noi, tp) = (thu_muc.display(), tc.thanh_phan.mo_ta().join("; "));
    println!("{}", trf!("{viec_lam} AI File Manager {PHIEN_BAN} in {noi}: {tp}", "{viec_lam} Quản lý tệp {PHIEN_BAN} ở {noi}: {tp}"));
    if !cho_dong(&thu_muc, ts.cho_giay) {
        return ma_loi(viec::DANG_MO);
    }
    match viec::cai(goi, ts.thu_muc.as_deref(), &tc, None, &mut in_tien_do) {
        Ok(kq) => {
            for c in &kq.canh_bao {
                eprintln!("{}", trf!("Note: {c}", "Lưu ý: {c}"));
            }
            println!("ket_qua=da_cai thu_muc=«{}» cai_de={} don_ban_cu={} canh_bao={}", kq.thu_muc.display(), kq.cai_de, kq.don_ban_cu, kq.canh_bao.len());
            if che_do == CheDo::Cai && !ts.khong_mo {
                if let Err(cau) = mo_ung_dung(&kq.exe, &kq.thu_muc) {
                    eprintln!("{cau}");
                }
            }
            ExitCode::SUCCESS
        }
        Err(cau) => ma_loi(&cau),
    }
}

fn im_lang_go(ts: &ThamSo) -> ExitCode {
    let thu_muc = noi_cai::noi_da_cai(&DangKyMay).or_else(noi_cai::thu_muc_cai);
    if let Some(t) = &thu_muc {
        let noi = t.display();
        println!("{}", trf!("Uninstalling AI File Manager in {noi}", "Gỡ Quản lý tệp ở {noi}"));
        if !cho_dong(t, ts.cho_giay) {
            return ma_loi(viec::DANG_MO);
        }
    }
    match viec::go(&TuyChonGo { xoa_du_lieu: ts.xoa_du_lieu, giu_chi_muc: ts.giu_chi_muc }, &mut in_tien_do) {
        Ok(kq) => {
            for c in &kq.canh_bao {
                eprintln!("{}", trf!("Note: {c}", "Lưu ý: {c}"));
            }
            println!(
                "ket_qua={} tra_mo_thu_muc={} xoa_du_lieu={} giu_chi_muc={} hen_xoa_bo_go={}",
                if kq.khong_co { "khong_co_ban_cai" } else { "da_go" },
                kq.da_tra_mo_thu_muc,
                kq.da_xoa_du_lieu,
                ts.giu_chi_muc,
                kq.hen_xoa
            );
            if !kq.da_xoa_du_lieu {
                if let Some(d) = noi_cai::thu_muc_du_lieu().filter(|d| d.exists()) {
                    let noi = d.display();
                    println!("{}", trf!("Personal settings are kept in {noi}", "Cài đặt cá nhân vẫn giữ ở {noi}"));
                }
            }
            hen_xoa_neu_can(&kq)
        }
        Err(cau) => ma_loi(&cau),
    }
}

fn hen_xoa_neu_can(kq: &viec::KetQuaGo) -> ExitCode {
    if kq.hen_xoa {
        if let Ok(c) = std::env::current_exe() {
            if let Err(cau) = viec::hen_xoa_sau_khi_thoat(&c, &kq.thu_muc) {
                eprintln!("{cau}");
                return ExitCode::FAILURE;
            }
        }
    }
    ExitCode::SUCCESS
}

// ------------------------------------------------------------ giao diện

/// Bộ vẽ phần mềm của Slint (như ứng dụng). Chế độ chụp: cửa sổ không kích
/// hoạt, ngoài màn hình, không có nút trên thanh tác vụ.
fn chon_nen(chup: bool) -> Result<(), String> {
    use slint::winit_030::winit;
    let mut chon = slint::BackendSelector::new().backend_name("winit".into()).renderer_name("software".into());
    if chup {
        chon = chon.with_winit_window_attributes_hook(|tt| {
            use winit::platform::windows::WindowAttributesExtWindows;
            tt.with_active(false).with_position(winit::dpi::PhysicalPosition::new(-20000, -20000)).with_skip_taskbar(true)
        });
    }
    chon.select().map_err(|e| format!("Không chọn được bộ vẽ: {e}"))
}

/// Tay nắm HWND của cửa sổ (đã có cửa sổ thật).
fn hwnd(ui: &CuaSoCai) -> Option<windows_sys::Win32::Foundation::HWND> {
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use slint::winit_030::WinitWindowAccessor;
    ui.window()
        .with_winit_window(|w| match w.window_handle().ok()?.as_raw() {
            RawWindowHandle::Win32(h) => Some(h.hwnd.get() as windows_sys::Win32::Foundation::HWND),
            _ => None,
        })
        .flatten()
}

/// Chế độ chụp: thêm WS_EX_NOACTIVATE và che cửa sổ bằng DWM (cloak) ngay khi có tay nắm.
fn an_cua_so(ui: &CuaSoCai) {
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use slint::winit_030::WinitWindowAccessor;
    let yeu = ui.as_weak();
    let _ = slint::spawn_local(async move {
        let Some(ui) = yeu.upgrade() else { return };
        let Ok(cua_so) = ui.window().winit_window().await else { return };
        let Ok(tay_nam) = cua_so.window_handle() else { return };
        let RawWindowHandle::Win32(w) = tay_nam.as_raw() else { return };
        let hwnd = w.hwnd.get() as windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK};
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_NOACTIVATE};
        // SAFETY: cửa sổ của chính tiến trình này, còn sống trên luồng này.
        unsafe {
            let kieu = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, kieu | WS_EX_NOACTIVATE as isize);
            let che: i32 = 1;
            DwmSetWindowAttribute(hwnd, DWMWA_CLOAK as u32, &che as *const i32 as _, 4);
        }
    });
}

/// Sáng / tối theo Windows (chỉ đọc), phông dự phòng như ứng dụng.
fn ap_mau(ui: &CuaSoCai) {
    let token = ui.global::<Token>();
    // The window has a fixed size: keep the smaller text steps.
    // Cửa sổ có cỡ cố định: giữ bậc chữ nhỏ hơn.
    token.set_them_chu(0.0);
    let toi = DangKyThat
        .doc(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme")
        .is_some_and(|g| g.du_lieu.first() == Some(&0));
    token.set_he_thong_toi(toi);
    let phong = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| r"C:\Windows".into()).join("Fonts");
    if !phong.join("SegUIVar.ttf").exists() {
        token.set_phong_chu("Segoe UI".into());
        token.set_phong_tieu_de("Segoe UI".into());
    }
    if !phong.join("SegoeIcons.ttf").exists() {
        token.set_phong_bieu_tuong("Segoe MDL2 Assets".into());
    }
}

fn ghi_png(tep: &Path, diem: &[u8], rong: u32, cao: u32) -> Result<(), String> {
    if let Some(cha) = tep.parent().filter(|c| !c.as_os_str().is_empty()) {
        std::fs::create_dir_all(cha).map_err(|e| e.to_string())?;
    }
    let ra = std::io::BufWriter::new(std::fs::File::create(tep).map_err(|e| e.to_string())?);
    let mut mh = png::Encoder::new(ra, rong, cao);
    mh.set_color(png::ColorType::Rgba);
    mh.set_depth(png::BitDepth::Eight);
    let mut ghi = mh.write_header().map_err(|e| e.to_string())?;
    ghi.write_image_data(diem).map_err(|e| e.to_string())?;
    ghi.finish().map_err(|e| e.to_string())
}

fn mo_hinh_chuoi(dong: Vec<String>) -> ModelRc<SharedString> {
    ModelRc::from(Rc::new(VecModel::from(dong.into_iter().map(SharedString::from).collect::<Vec<_>>())))
}

/// Những gì trình cài đặt biết lúc mở (chỉ đọc máy).
struct BoiCanhGd {
    goi: Arc<Option<goi::Goi>>,
    da_cai: Option<DaCai>,
    can: u64,
    co_ban_cu: bool,
    /// Giá trị "mở thư mục" lúc mở (để chỉ đổi khi người dùng đổi).
    mo_thu_muc_ban_dau: bool,
    /// Chế độ chụp: không hiện đường dẫn có tên người dùng.
    chup: bool,
}

/// Kiểm nơi cài đang gõ, đặt lời báo và dung lượng.
fn kiem_noi_cai(ui: &CuaSoCai, bc: &BoiCanhGd) {
    let b = ui.global::<BC>();
    let noi = PathBuf::from(b.get_noi_cai().trim());
    let can = vi_tri::hien_dung_luong(bc.can);
    match vi_tri::kiem(&noi, bc.da_cai.as_ref().map(|d| d.thu_muc.as_path())) {
        Ok(tt) => {
            let trong = tt.trong.unwrap_or(u64::MAX);
            let o = vi_tri::goc_o(&noi).map(|g| g.display().to_string()).unwrap_or_default();
            let con = tt.trong.map(vi_tri::hien_dung_luong).unwrap_or_else(|| "?".into());
            let ngoai = if tt.loai == vi_tri::LoaiViTri::TuChon {
                ngon_ngu::tr(" · outside Program Files: setup will restrict write access to administrators", " · ngoài Program Files: bộ cài sẽ khoá quyền chỉ cho quản trị ghi")
            } else {
                ""
            };
            b.set_dung_luong(trf!("Requires {can} · {con} free on {o}{ngoai}", "Cần {can} · còn trống {con} trên {o}{ngoai}").into());
            b.set_loi_noi_cai(if trong < bc.can + 16 * 1_048_576 { trf!("Not enough free space on {o}: {can} required.", "Không đủ chỗ trống trên {o}: cần {can}.") } else { String::new() }.into());
        }
        Err(e) => {
            b.set_dung_luong(trf!("Requires {can}.", "Cần {can}.").into());
            b.set_loi_noi_cai(e.into());
        }
    }
}

/// Tóm tắt lựa chọn (trang Sẵn sàng).
fn tom_tat(ui: &CuaSoCai, bc: &BoiCanhGd) -> Vec<String> {
    let b = ui.global::<BC>();
    let viec_lam = b.get_viec();
    let tp = ThanhPhan { chi_muc: b.get_chi_muc(), loi_tat_start: b.get_loi_tat_start(), loi_tat_man_hinh: b.get_loi_tat_desktop() };
    let co = |x: bool| if x { ngon_ngu::tr("yes", "có") } else { ngon_ngu::tr("no", "không") };
    let viec_ten = match viec_lam {
        tr::VIEC_SUA_DOI => ngon_ngu::tr("modify", "sửa đổi"),
        tr::VIEC_CAI_LAI => ngon_ngu::tr("reinstall / update", "cài lại / cập nhật"),
        _ => ngon_ngu::tr("new install of", "cài mới"),
    };
    let noi = b.get_noi_cai();
    let noi = noi.trim();
    let mut v = vec![trf!("Task: {viec_ten} AI File Manager {PHIEN_BAN}", "Việc: {viec_ten} Quản lý tệp {PHIEN_BAN}"), trf!("Install location: {noi}", "Nơi cài: {noi}"), String::new()];
    v.extend(tp.mo_ta());
    let mo = if b.get_mo_thu_muc() { ngon_ngu::tr("on", "bật") } else { ngon_ngu::tr("off", "tắt") };
    v.push(trf!("Open folders with AI File Manager (signed-in account): {mo}", "Mở thư mục bằng Quản lý tệp (tài khoản đang đăng nhập): {mo}"));
    let sau = co(b.get_mo_sau());
    v.push(trf!("Open the app when finished: {sau}", "Mở ứng dụng sau khi xong: {sau}"));
    if viec_lam != tr::VIEC_SUA_DOI {
        let can = vi_tri::hien_dung_luong(bc.can);
        v.push(trf!("Space required: {can}", "Dung lượng cần: {can}"));
    }
    if bc.co_ban_cu {
        v.push(ngon_ngu::tr("The older per-account copy (in your Programs folder) will be removed.", "Bản cũ cài cho riêng tài khoản (thư mục Programs của bạn) sẽ được dọn.").into());
    }
    if bc.da_cai.is_some() {
        v.push(ngon_ngu::tr("Your personal settings, index and data are kept.", "Cài đặt cá nhân, chỉ mục và dữ liệu của bạn được giữ nguyên.").into());
    }
    v.push(String::new());
    v.push(
        ngon_ngu::tr(
            "While setup runs, you can click Cancel until the task registration step; canceling or an error undoes everything done so far.",
            "Trong lúc làm, bấm Huỷ được cho tới bước đăng ký tác vụ; huỷ hay gặp lỗi thì mọi việc đã làm được hoàn tác.",
        )
        .into(),
    );
    v
}

fn giao_dien(ts: &ThamSo, goi: Option<goi::Goi>) -> Result<(), String> {
    let chup = ts.tu_chup.is_some();
    chon_nen(chup)?;
    let ui = CuaSoCai::new().map_err(|e| format!("Không dựng được cửa sổ: {e}"))?;
    // Slint @tr texts: pick the bundled translation after the window exists.
    // Chữ @tr của Slint: chọn bản dịch nhúng sẵn khi đã có cửa sổ.
    if let Err(e) = slint::select_bundled_translation(ngon_ngu::hien_tai().ma_slint()) {
        eprintln!("[ngon_ngu] {e}");
    }
    ap_mau(&ui);
    let b = ui.global::<BC>();

    // Đọc máy (không ghi gì).
    let may = BoiCanh::cua_may(None).ok();
    let da_cai = may.as_ref().and_then(|m| m.da_cai.clone());
    let co_goi = goi.is_some();
    let can = goi.as_ref().map(|g| g.dung_luong_cai()).unwrap_or(0);
    let mo_thu_muc_ban_dau = mo_thu_muc::dang_bat(&DangKyThat);
    let bc = Rc::new(BoiCanhGd {
        goi: Arc::new(goi),
        da_cai: da_cai.clone(),
        can,
        co_ban_cu: may.as_ref().is_some_and(|m| m.ban_cu.is_some()),
        mo_thu_muc_ban_dau,
        chup,
    });

    b.set_phien_ban(PHIEN_BAN.into());
    b.set_mo_ta(ngon_ngu::tr(viec::MO_TA_NGAN_EN, viec::MO_TA_NGAN).into());
    b.set_quy_tac(ngon_ngu::tr(vi_tri::QUY_TAC_EN, vi_tri::QUY_TAC).into());
    let che_do = match (co_goi, da_cai.is_some()) {
        (true, false) => 0,
        (true, true) => 1,
        (false, _) => 2,
    };
    b.set_che_do(che_do);
    let mac_dinh_noi = da_cai.as_ref().map(|d| d.thu_muc.clone()).or_else(|| ts.thu_muc.clone()).or_else(noi_cai::thu_muc_cai).unwrap_or_default();
    b.set_noi_cai(mac_dinh_noi.display().to_string().into());
    b.set_noi_da_cai(mac_dinh_noi.display().to_string().into());
    b.set_noi_cai_khoa(da_cai.is_some());
    let tp = ts.thanh_phan(da_cai.as_ref().map(|d| d.thanh_phan).unwrap_or(ThanhPhan::MAC_DINH));
    b.set_chi_muc(tp.chi_muc);
    b.set_loi_tat_start(tp.loi_tat_start);
    b.set_loi_tat_desktop(tp.loi_tat_man_hinh);
    b.set_mo_thu_muc(ts.mo_thu_muc.unwrap_or(mo_thu_muc_ban_dau));
    b.set_mo_thu_muc_dang_bat(mo_thu_muc_ban_dau);
    b.set_mo_sau(!ts.khong_mo);
    let du_lieu = noi_cai::thu_muc_du_lieu().unwrap_or_default();
    b.set_noi_du_lieu(if chup { "%LOCALAPPDATA%\\QuanLyTep".to_string() } else { du_lieu.display().to_string() }.into());
    b.set_co_du_lieu(du_lieu.exists());
    b.set_giu_ca_nhan(!ts.xoa_du_lieu);
    b.set_giu_chi_muc(ts.giu_chi_muc);
    b.set_co_chi_muc_lap(may.as_ref().is_some_and(|m| m.co_du_lieu_may));

    // Trang đầu.
    let (viec_dau, trang_dau, tu_bao_tri) = if ts.go {
        (tr::VIEC_GO, XAC_NHAN_GO, false)
    } else if che_do == 0 {
        (tr::VIEC_CAI_MOI, tr::CHAO, false)
    } else {
        (if che_do == 1 && !ts.sua { tr::VIEC_CAI_LAI } else { tr::VIEC_SUA_DOI }, BAO_TRI, true)
    };
    b.set_viec(viec_dau);
    b.set_trang(trang_dau);
    b.set_tu_bao_tri(tu_bao_tri);
    kiem_noi_cai(&ui, &bc);

    // Giấy phép: giải nén ở luồng nền (gói vài chục MB).
    if co_goi {
        let goi = bc.goi.clone();
        let yeu = ui.as_weak();
        std::thread::spawn(move || {
            let chu = match goi.as_ref().as_ref().map(|g| g.giai_nen()) {
                Some(Ok(tep)) => tep.iter().find(|(t, _)| t == "GIAY_PHEP_BEN_THU_BA.txt").map(|(_, n)| String::from_utf8_lossy(n).trim_start_matches('\u{feff}').to_string()).unwrap_or_default(),
                Some(Err(e)) => e,
                None => String::new(),
            };
            let mut dong = tr::chia_dong(
                &trf!(
                    "AI FILE MANAGER {PHIEN_BAN}: INTERNAL PREVIEW\n\nThis build is for internal testing only and is not a release. Do not pass it on to others. The software is provided as is, without any warranty.\n\nAI File Manager uses the open-source libraries below; each library is under its own license, copied verbatim below.\n\n{chu}",
                    "QUẢN LÝ TỆP {PHIEN_BAN}: BẢN DÙNG THỬ NỘI BỘ\n\nBản này chỉ để dùng thử trong nội bộ, chưa phải bản phát hành. Không chuyển cho người ngoài. Phần mềm được cung cấp nguyên trạng, không kèm bảo đảm nào.\n\nQuản lý tệp dùng các thư viện mã nguồn mở dưới đây; mỗi thư viện theo giấy phép riêng của nó, chép nguyên văn bên dưới.\n\n{chu}"
                ),
                92,
            );
            dong.push(String::new());
            let _ = yeu.upgrade_in_event_loop(move |ui| ui.global::<BC>().set_dong_giay_phep(mo_hinh_chuoi(dong)));
        });
    }

    // Đang làm thì không cho đóng cửa sổ (đóng giữa chừng sẽ để dở việc cài / gỡ).
    let yeu = ui.as_weak();
    ui.window().on_close_requested(move || match yeu.upgrade() {
        Some(ui) if ui.global::<BC>().get_trang() == DANG_LAM => slint::CloseRequestResponse::KeepWindowShown,
        _ => slint::CloseRequestResponse::HideWindow,
    });

    let huy_lam = Arc::new(AtomicBool::new(false));
    let hen_xoa: Arc<Mutex<Option<PathBuf>>> = Arc::default();
    let noi_xong: Arc<Mutex<Option<PathBuf>>> = Arc::default();

    {
        let yeu = ui.as_weak();
        let huy_lam = huy_lam.clone();
        b.on_huy(move || {
            let Some(ui) = yeu.upgrade() else { return };
            let b = ui.global::<BC>();
            if b.get_trang() == DANG_LAM {
                if b.get_co_the_huy() {
                    huy_lam.store(true, Ordering::SeqCst);
                    b.set_dang_huy(true);
                }
            } else {
                let _ = slint::quit_event_loop();
            }
        });
    }
    {
        let yeu = ui.as_weak();
        b.on_lui(move || {
            let Some(ui) = yeu.upgrade() else { return };
            let b = ui.global::<BC>();
            if let Some(t) = tr::truoc(b.get_viec(), b.get_tu_bao_tri(), b.get_trang()) {
                b.set_trang(t);
            }
        });
    }
    {
        let yeu = ui.as_weak();
        let bc = bc.clone();
        b.on_doi_noi_cai(move |_| {
            if let Some(ui) = yeu.upgrade() {
                kiem_noi_cai(&ui, &bc);
            }
        });
    }
    {
        let yeu = ui.as_weak();
        let bc = bc.clone();
        b.on_duyet(move || {
            let Some(ui) = yeu.upgrade() else { return };
            let b = ui.global::<BC>();
            let hien = PathBuf::from(b.get_noi_cai().trim());
            match hop_thoai::chon_thu_muc(hwnd(&ui).unwrap_or(std::ptr::null_mut()), Some(&hien)) {
                Ok(Some(p)) => {
                    b.set_noi_cai(vi_tri::them_ten_ung_dung(&p).display().to_string().into());
                    kiem_noi_cai(&ui, &bc);
                }
                Ok(None) => {}
                Err(e) => b.set_loi_noi_cai(e.into()),
            }
        });
    }
    {
        let yeu = ui.as_weak();
        let noi_xong = noi_xong.clone();
        b.on_hoan_tat(move || {
            let Some(ui) = yeu.upgrade() else { return };
            let b = ui.global::<BC>();
            if b.get_thanh_cong() && b.get_viec() != tr::VIEC_GO {
                if let Some(thu_muc) = noi_xong.lock().unwrap().clone() {
                    if b.get_mo_sau() {
                        let _ = mo_ung_dung(&thu_muc.join(TEP_UNG_DUNG), &thu_muc);
                    }
                    if b.get_xem_huong_dan() {
                        let _ = mo_huong_dan(&thu_muc);
                    }
                }
            }
            let _ = slint::quit_event_loop();
        });
    }
    {
        let yeu = ui.as_weak();
        let bc = bc.clone();
        let huy_lam = huy_lam.clone();
        let hen_xoa = hen_xoa.clone();
        let noi_xong = noi_xong.clone();
        b.on_tiep(move || {
            let Some(ui) = yeu.upgrade() else { return };
            let b = ui.global::<BC>();
            let (viec_lam, trang) = (b.get_viec(), b.get_trang());
            match trang {
                GIAY_PHEP if !b.get_dong_y() => return,
                THU_MUC => {
                    kiem_noi_cai(&ui, &bc);
                    if !b.get_loi_noi_cai().is_empty() {
                        return;
                    }
                }
                BAO_TRI if viec_lam == tr::VIEC_CAI_LAI && bc.goi.is_none() => return,
                _ => {}
            }
            let Some(sau) = tr::sau(viec_lam, b.get_tu_bao_tri(), trang) else { return };
            if sau == SAN_SANG {
                b.set_tom_tat(mo_hinh_chuoi(tom_tat(&ui, &bc)));
            }
            if sau != DANG_LAM {
                b.set_trang(sau);
                return;
            }
            if bc.chup {
                return;
            }
            // Bắt đầu làm.
            b.set_trang(DANG_LAM);
            b.set_tien_do(0.0);
            b.set_co_the_huy(viec_lam != tr::VIEC_GO);
            b.set_dang_huy(false);
            b.set_trang_thai(if viec_lam == tr::VIEC_GO { ngon_ngu::tr("Uninstalling…", "Đang gỡ…") } else { ngon_ngu::tr("Preparing…", "Đang chuẩn bị…") }.into());
            huy_lam.store(false, Ordering::SeqCst);
            let tp = ThanhPhan { chi_muc: b.get_chi_muc(), loi_tat_start: b.get_loi_tat_start(), loi_tat_man_hinh: b.get_loi_tat_desktop() };
            let mo = b.get_mo_thu_muc();
            let tc_cai = TuyChonCai {
                thanh_phan: tp,
                // Cài mới: chỉ bật khi chọn. Đã cài: chỉ đổi khi người dùng đổi ô chọn.
                mo_thu_muc: if bc.da_cai.is_none() { mo.then_some(true) } else { (mo != bc.mo_thu_muc_ban_dau).then_some(mo) },
                chep_tep: viec_lam != tr::VIEC_SUA_DOI,
            };
            let tc_go = TuyChonGo { xoa_du_lieu: !b.get_giu_ca_nhan() && b.get_co_du_lieu(), giu_chi_muc: b.get_giu_chi_muc() && b.get_co_chi_muc_lap() };
            let noi = (viec_lam == tr::VIEC_CAI_MOI).then(|| PathBuf::from(b.get_noi_cai().trim()));
            let goi = bc.goi.clone();
            let yeu = ui.as_weak();
            let huy_lam = huy_lam.clone();
            let hen_xoa = hen_xoa.clone();
            let noi_xong = noi_xong.clone();
            std::thread::spawn(move || {
                let yeu_bao = yeu.clone();
                let mut bao = move |td: f32, chu: &str, huy_duoc: bool| {
                    let chu = chu.to_string();
                    let _ = yeu_bao.upgrade_in_event_loop(move |ui| {
                        let b = ui.global::<BC>();
                        b.set_tien_do(td);
                        b.set_trang_thai(chu.into());
                        b.set_co_the_huy(huy_duoc);
                    });
                };
                let ket_qua: Result<(String, Vec<String>), String> = if viec_lam == tr::VIEC_GO {
                    viec::go(&tc_go, &mut bao).map(|kq| {
                        if kq.hen_xoa {
                            *hen_xoa.lock().unwrap() = Some(kq.thu_muc.clone());
                        }
                        let mut cau = if kq.khong_co {
                            ngon_ngu::tr("There was no installation to remove.", "Không có bản cài nào để gỡ.").to_string()
                        } else {
                            ngon_ngu::tr("Removed the program, shortcuts, task and the entry in Windows Settings.", "Đã xoá chương trình, lối tắt, tác vụ và mục trong Cài đặt Windows.").to_string()
                        };
                        if kq.da_tra_mo_thu_muc {
                            cau += ngon_ngu::tr(" Folders open in File Explorer again.", " Thư mục lại mở bằng File Explorer.");
                        }
                        if !kq.da_xoa_du_lieu && noi_cai::thu_muc_du_lieu().is_some_and(|d| d.exists()) {
                            cau += ngon_ngu::tr(" Personal settings were kept.", " Cài đặt cá nhân vẫn được giữ.");
                        }
                        if tc_go.giu_chi_muc {
                            cau += ngon_ngu::tr(" The built fast index was kept.", " Chỉ mục nhanh đã lập vẫn được giữ.");
                        }
                        (cau, kq.canh_bao)
                    })
                } else {
                    viec::cai(goi.as_ref().as_ref(), noi.as_deref(), &tc_cai, Some(&huy_lam), &mut bao).map(|kq| {
                        *noi_xong.lock().unwrap() = Some(kq.thu_muc.clone());
                        let mut cau = match viec_lam {
                            tr::VIEC_SUA_DOI => ngon_ngu::tr("Changes applied.", "Đã áp dụng các thay đổi.").to_string(),
                            _ => {
                                let noi = kq.thu_muc.display();
                                trf!("Installed to {noi}.", "Đã cài vào {noi}.")
                            }
                        };
                        if tc_cai.thanh_phan.loi_tat_start {
                            cau += ngon_ngu::tr(" AI File Manager is in the Start menu.", " Quản lý tệp có trong menu Start.");
                        }
                        if tc_cai.thanh_phan.chi_muc {
                            cau += ngon_ngu::tr(" The fast index is being built in the background.", " Chỉ mục nhanh đang lập ở nền.");
                        }
                        if kq.don_ban_cu {
                            cau += ngon_ngu::tr(" Removed the old installation.", " Đã dọn bản cài cũ.");
                        }
                        (cau, kq.canh_bao)
                    })
                };
                let _ = yeu.upgrade_in_event_loop(move |ui| {
                    let b = ui.global::<BC>();
                    b.set_co_the_huy(false);
                    b.set_dang_huy(false);
                    match ket_qua {
                        Ok((cau, canh_bao)) => {
                            b.set_thanh_cong(true);
                            b.set_tien_do(1.0);
                            b.set_ket_qua(cau.into());
                            b.set_canh_bao(canh_bao.iter().map(|c| trf!("Note: {c}", "Lưu ý: {c}")).collect::<Vec<_>>().join("\n").into());
                        }
                        Err(cau) => {
                            b.set_thanh_cong(false);
                            b.set_ket_qua(cau.into());
                            b.set_canh_bao("".into());
                        }
                    }
                    b.set_trang(XONG);
                });
            });
        });
    }

    if let Some(tep) = ts.tu_chup.clone() {
        // Trang chọn để chụp (không làm gì thật).
        if let Some(t) = ts.trang {
            let (viec_chup, bao_tri) = match t {
                0..=2 => (tr::VIEC_CAI_MOI, false),
                7 => (if che_do == 2 { tr::VIEC_SUA_DOI } else { tr::VIEC_CAI_LAI }, true),
                8 => (tr::VIEC_GO, false),
                _ => (b.get_viec(), b.get_tu_bao_tri()),
            };
            b.set_viec(viec_chup);
            b.set_tu_bao_tri(bao_tri);
            if t == SAN_SANG {
                b.set_tom_tat(mo_hinh_chuoi(tom_tat(&ui, &bc)));
            }
            if t == 1 {
                b.set_dong_y(true);
            }
            if t == DANG_LAM {
                b.set_tien_do(0.42);
                b.set_co_the_huy(true);
                b.set_trang_thai(ngon_ngu::tr("Copy quanlytep.exe to the install folder (old file kept as .cu until done)", "Chép quanlytep.exe vào thư mục cài (tệp cũ giữ bản .cu tới khi xong)").into());
            }
            if t == XONG {
                b.set_thanh_cong(true);
                b.set_ket_qua(
                    ngon_ngu::tr(
                        "Installed to C:\\Program Files\\QuanLyTep. AI File Manager is in the Start menu. The fast index is being built in the background.",
                        "Đã cài vào C:\\Program Files\\QuanLyTep. Quản lý tệp có trong menu Start. Chỉ mục nhanh đang lập ở nền.",
                    )
                    .into(),
                );
            }
            b.set_trang(t);
        }
        an_cua_so(&ui);
        let yeu = ui.as_weak();
        // Giấy phép giải nén ở nền: chờ lâu hơn một chút cho trang 1.
        slint::Timer::single_shot(Duration::from_millis(if ts.trang == Some(GIAY_PHEP) { 2500 } else { 800 }), move || {
            if let Some(ui) = yeu.upgrade() {
                match ui.window().take_snapshot() {
                    Ok(anh) => match ghi_png(&tep, anh.as_bytes(), anh.width(), anh.height()) {
                        Ok(()) => println!("da_chup={}x{} he_so_phong={} trang={}", anh.width(), anh.height(), ui.window().scale_factor(), ui.global::<BC>().get_trang()),
                        Err(e) => eprintln!("Không ghi được ảnh: {e}"),
                    },
                    Err(e) => eprintln!("Không chụp được cửa sổ: {e}"),
                }
            }
            let _ = slint::quit_event_loop();
        });
        // Chốt an toàn: không treo.
        slint::Timer::single_shot(Duration::from_secs(20), || std::process::exit(3));
    }

    ui.run().map_err(|e| format!("Vòng lặp giao diện dừng vì lỗi: {e}"))?;
    if let Some(thu_muc) = hen_xoa.lock().unwrap().take() {
        if let Ok(c) = std::env::current_exe() {
            viec::hen_xoa_sau_khi_thoat(&c, &thu_muc)?;
        }
    }
    Ok(())
}
