//! Chế độ tự chạy: thực hiện lần lượt các bước thử rồi làm việc kết thúc
//! (chụp hình, in số đo) và thoát.
//!
//! Các bước gọi đúng những lời gọi lại mà nút bấm trên giao diện gọi, hoặc
//! đưa sự kiện phím thẳng vào cửa sổ Slint của chính ứng dụng. Không có phím
//! hay chuột giả nào đi qua hệ điều hành, nên không ảnh hưởng người đang
//! dùng máy. Ở chế độ này ứng dụng không mở tệp nào.

use crate::dieu_khien::BoDieuKhien;
use crate::{hinh_xem, quy_tac_gd, tim_ca_may, CuaSo, Token, GD};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, SharedString, Timer, TimerMode};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Khoảng nghỉ giữa hai bước, đủ để giao diện vẽ lại.
const NGHI_GIUA_BUOC: Duration = Duration::from_millis(40);
/// Chờ thêm trước khi kết thúc để khung hình cuối vẽ xong.
const NGHI_TRUOC_KET_THUC: Duration = Duration::from_millis(250);
/// Bước chờ chưa đạt: xem lại sau khoảng này.
const NGHI_CHO: Duration = Duration::from_millis(20);

thread_local! {
    /// Lúc bắt đầu bước chờ đang chạy.
    static CHO_TU: Cell<Option<Instant>> = const { Cell::new(None) };
}

pub struct TuChay {
    ui: slint::Weak<CuaSo>,
    bo: Rc<BoDieuKhien>,
    buoc: RefCell<VecDeque<String>>,
    hen_gio: Timer,
    sap_ket_thuc: Cell<bool>,
    /// Lúc bước kế được hẹn chạy (để kết quả liệt kê về không cắt ngang một
    /// bước "cho:").
    han: Cell<Instant>,
    ket_thuc: RefCell<Option<Box<dyn FnOnce(&CuaSo)>>>,
}

impl TuChay {
    /// Bắt đầu chạy các bước; xong thì gọi `ket_thuc` một lần.
    pub fn bat_dau(ui: &CuaSo, bo: &Rc<BoDieuKhien>, buoc: Vec<String>, ket_thuc: impl FnOnce(&CuaSo) + 'static) -> Rc<Self> {
        let tu_chay = Rc::new(TuChay {
            ui: ui.as_weak(),
            bo: bo.clone(),
            buoc: RefCell::new(buoc.into()),
            hen_gio: Timer::default(),
            sap_ket_thuc: Cell::new(false),
            han: Cell::new(Instant::now()),
            ket_thuc: RefCell::new(Some(Box::new(ket_thuc))),
        });
        // Mỗi khi một kết quả liệt kê về, thử đi tiếp, nhưng không sớm hơn lúc
        // đã hẹn: kết quả liệt kê đến từ ngoài (ví dụ tab mở qua "một cửa sổ")
        // không được cắt ngắn một bước "cho:".
        let yeu = Rc::downgrade(&tu_chay);
        bo.dat_khi_tai_xong(Rc::new(move || {
            if let Some(tu_chay) = yeu.upgrade() {
                let con_lai = tu_chay.han.get().saturating_duration_since(Instant::now());
                tu_chay.hen(con_lai.max(NGHI_GIUA_BUOC));
            }
        }));
        tu_chay.hen(NGHI_GIUA_BUOC);
        tu_chay
    }

    fn hen(self: &Rc<Self>, sau: Duration) {
        self.han.set(Instant::now() + sau);
        let yeu = Rc::downgrade(self);
        self.hen_gio.start(TimerMode::SingleShot, sau, move || {
            if let Some(tu_chay) = yeu.upgrade() {
                tu_chay.tiep();
            }
        });
    }

    fn tiep(self: &Rc<Self>) {
        let Some(ui) = self.ui.upgrade() else { return };
        crate::do_luong::ghi_tien_canh();
        // Còn đang liệt kê thì chờ; kết quả về sẽ gọi lại.
        if self.bo.trang_thai.borrow().dang_tai() {
            return;
        }
        let buoc = self.buoc.borrow_mut().pop_front();
        match buoc {
            Some(buoc) => match thuc_hien(&ui, &self.bo, &buoc) {
                Some(nghi) => self.hen(nghi),
                // Bước chờ chưa đạt: thử lại sau một chút.
                None => {
                    self.buoc.borrow_mut().push_front(buoc);
                    self.hen(NGHI_CHO);
                }
            },
            None if !self.sap_ket_thuc.get() => {
                self.sap_ket_thuc.set(true);
                self.hen(NGHI_TRUOC_KET_THUC);
            }
            None => {
                let ket_thuc = self.ket_thuc.borrow_mut().take();
                if let Some(ket_thuc) = ket_thuc {
                    ket_thuc(&ui);
                }
            }
        }
    }
}

/// Bước chờ: điều kiện đã đạt chưa; quá `toi_da` ms thì thôi chờ (in "het_gio").
/// Trả `true` khi xong (đạt hoặc hết giờ) cùng số ms đã chờ.
fn cho_dat(toi_da: i32, dat: bool) -> Option<(f64, bool)> {
    let bat_dau = CHO_TU.with(|c| {
        let luc = c.get().unwrap_or_else(Instant::now);
        c.set(Some(luc));
        luc
    });
    let da_cho = bat_dau.elapsed().as_secs_f64() * 1000.0;
    if dat || da_cho >= toi_da.max(0) as f64 {
        CHO_TU.with(|c| c.take());
        return Some((da_cho, dat));
    }
    None
}

fn mb(b: Option<(usize, usize)>) -> String {
    match b {
        Some((ws, rieng)) => format!("{}/{}", crate::do_luong::mb(ws), crate::do_luong::mb(rieng)),
        None => "?".into(),
    }
}

/// Các bước chờ việc nền (hình xem trước, chỉ mục, quy tắc). `None` là chưa xong.
fn buoc_cho(ui: &CuaSo, ten: &str, so: i32) -> Option<Option<Duration>> {
    let gd = ui.global::<GD>();
    let xong = match ten {
        "cho-kho" => {
            let (ms, dat) = match cho_dat(so, hinh_xem::da_mo()) { Some(v) => v, None => return Some(None) };
            println!("[kho] da_mo={dat} cho_ms={ms:.1}");
            true
        }
        "cho-hinh" => {
            let s = hinh_xem::so_do();
            let dat = hinh_xem::da_mo() && s.luoi_ms_xong.is_some() && hinh_xem::con_cho(xem_truoc::CO_NHO) == 0;
            let (ms, dat) = match cho_dat(so, dat) { Some(v) => v, None => return Some(None) };
            println!(
                "[hinh_luoi] dat={dat} so_tep={} lay_ngay_tu_kho={} ms_lay_ngay={:.1} tao_moi={} ms_toi_khi_du={} cho_ms={ms:.0} bo_nho_mb={}",
                s.luoi_so,
                s.luoi_tu_kho,
                s.luoi_ms_lay_ngay,
                s.luoi_tao,
                s.luoi_ms_xong.map(|m| format!("{m:.1}")).unwrap_or("?".into()),
                mb(crate::do_luong::bo_nho())
            );
            true
        }
        "cho-hinh-lon" => {
            let xem = gd.get_xem();
            // "Still loading" texts end with "…" in both languages.
            // Câu "đang nạp" kết thúc bằng "…" ở cả hai ngôn ngữ.
            let dat = hinh_xem::da_mo() && hinh_xem::con_cho(xem_truoc::CO_LON) == 0 && xem.co_chon && !xem.chu_hinh.starts_with("Đang") && !xem.chu_hinh.ends_with('…');
            let (ms, dat) = match cho_dat(so, dat) { Some(v) => v, None => return Some(None) };
            let s = hinh_xem::so_do();
            let xem = gd.get_xem();
            println!(
                "[hinh_lon] dat={dat} co_hinh={} chu=«{}» ms={} tu_kho={} cho_ms={ms:.0}",
                xem.co_hinh,
                xem.chu_hinh,
                s.lon_ms.map(|m| format!("{m:.1}")).unwrap_or("?".into()),
                s.lon_tu_kho
            );
            true
        }
        "cho-chi-muc" => {
            let dat = tim_ca_may::trang_thai_chi_muc().is_some_and(|t| t.tim_duoc());
            let (ms, dat) = match cho_dat(so, dat) { Some(v) => v, None => return Some(None) };
            let s = tim_ca_may::so_do();
            let so_muc = match tim_ca_may::trang_thai_chi_muc() {
                Some(tim::TrangThai::SanSang { so_muc, .. }) | Some(tim::TrangThai::DangDuyetLai { so_muc, .. }) => so_muc,
                _ => 0,
            };
            println!(
                "[chi_muc] dat={dat} so_muc={so_muc} ms_san_sang={} ram_truoc={} ram_sau_mo={} ram_san_sang={} cho_ms={ms:.0}",
                s.ms_san_sang.map(|m| format!("{m:.0}")).unwrap_or("?".into()),
                mb(s.ram_truoc),
                mb(s.ram_sau_mo),
                mb(s.ram_san_sang)
            );
            true
        }
        "cho-tim" => {
            let s = tim_ca_may::so_do();
            let (ms, dat) = match cho_dat(so, tim_ca_may::xong() && s.so_lan > 0) { Some(v) => v, None => return Some(None) };
            println!(
                "[tim] dat={dat} so_ket_qua={} tong_khop={} ms_tim={:.2} ms_ca_viec={:.1} cho_ms={ms:.0}",
                s.so_ket_qua, s.tong_so, s.ms_tim, s.ms_ca_viec
            );
            true
        }
        // Chờ agent lớn xong việc (mở phiên, trả lời) rồi in số đo và kế hoạch (không in đường dẫn).
        "cho-agent" => {
            let (ms, dat) = match cho_dat(so, !crate::agent_gd::ban()) { Some(v) => v, None => return Some(None) };
            println!("[agent] dat={dat} cho_ms={ms:.0} {}", crate::agent_gd::dong_in(ui));
            true
        }
        "cho-viec" => {
            let (ms, dat) = match cho_dat(so, !quy_tac_gd::dang_chay()) { Some(v) => v, None => return Some(None) };
            let (dang, bao, kh, ms_viec, so_hoan_tac) = quy_tac_gd::trang_thai_in();
            let ms_viec = ms_viec.map(|m| format!("{m:.0}")).unwrap_or("?".into());
            println!(
                "[quy_tac] dat={dat} dang=«{dang}» bao=«{bao}» ke_hoach={kh:?} ms_viec={ms_viec} con_hoan_tac={so_hoan_tac} cho_ms={ms:.0}"
            );
            true
        }
        _ => return None,
    };
    Some(xong.then_some(NGHI_GIUA_BUOC))
}

/// Thực hiện một bước; trả về khoảng nghỉ trước bước kế, `None` là bước
/// chờ chưa đạt (sẽ thử lại).
fn thuc_hien(ui: &CuaSo, bo: &BoDieuKhien, buoc: &str) -> Option<Duration> {
    let gd = ui.global::<GD>();
    let (ten, gia_tri) = buoc.split_once(':').unwrap_or((buoc, ""));
    let so = gia_tri.trim().parse::<i32>().unwrap_or(0);
    if ten.starts_with("cho-") {
        return buoc_cho(ui, ten, so).unwrap_or_else(|| {
            eprintln!("Không biết bước «{ten}»");
            Some(NGHI_GIUA_BUOC)
        });
    }
    match ten {
        "kieu-xem" => gd.invoke_doi_kieu_xem(match gia_tri.trim() {
            "hinh-lon" => 2,
            "gon" => 1,
            "danh-sach" => 3,
            "vua" => 4,
            "nho" => 5,
            "o" => 6,
            _ => 0,
        }),
        // Kiểu xem (src/xem_gd.rs): nhóm theo 0…4, Xem ▸ Hiện (an | duoi | o_danh_dau),
        // chọn (0 hết, 1 bỏ, 2 đảo), Ctrl+lăn chuột (to | nho), thu gọn nhóm thứ n.
        "nhom" => gd.invoke_dat_nhom(so),
        "hien" => gd.invoke_bat_tat_hien(gia_tri.trim().into()),
        "lenh-chon" => gd.invoke_lenh_chon(so),
        "lan-ctrl" => crate::xem_gd::lan_ctrl(bo, gia_tri.trim() == "to"),
        "dong-nhom" => gd.invoke_bat_tat_nhom(gd.get_ngan_hoat_dong(), so),
        "vua-cot" => gd.invoke_vua_cot(),
        "bat-cot" => gd.invoke_bat_tat_cot(so),
        "hoi-toan-quyen" => ui.global::<crate::AG>().invoke_dat_quyen(2),
        "che-do-tim" => gd.invoke_doi_che_do_tim(),
        "cai-dat-tim" => gd.set_hien_cai_dat_tim(!gd.get_hien_cai_dat_tim()),
        "quy-tac" => gd.invoke_chay_quy_tac(match gia_tri.trim() {
            "chuan-hoa" => 0,
            "dong-bo" => 1,
            _ => 2,
        }),
        "agent-lenh" => {
            gd.set_viec_agent(gia_tri.into());
            gd.invoke_gui_agent(gia_tri.into());
        }
        // Agent lớn: hỏi thẳng (như Ctrl+Enter), mở sẵn phiên, Dừng, Thử lại.
        "agent-hoi" => {
            gd.set_viec_agent(gia_tri.into());
            gd.invoke_hoi_agent(gia_tri.into());
        }
        "agent-mo" => gd.invoke_mo_san_agent(),
        // Bảng chọn chuột phải: "chup-menu:<tệp.png>[|phím]" (phím: x ↓, l ↑, p → mở bảng con) hẹn chụp lần mở kế tiếp (chụp xong đóng
        // ngay, không làm lệnh nào); "menu-phai:ngăn,hàng" (hàng -1: chỗ trống), "menu-tab:vị trí"
        // mở bảng chọn như bấm chuột phải.
        "chup-menu" => {
            let (tep, phim) = gia_tri.split_once('|').unwrap_or((gia_tri, ""));
            crate::menu_phai::hen_chup(tep.into(), phim.trim());
        }
        "menu-phai" => {
            let so: Vec<i32> = gia_tri.split(',').map(|s| s.trim().parse().unwrap_or(-1)).collect();
            gd.invoke_menu_phai(so.first().copied().unwrap_or(0), so.get(1).copied().unwrap_or(-1));
        }
        "menu-tab" => gd.invoke_menu_tab(gia_tri.trim().parse().unwrap_or(0)),
        // Như bam-dup nhưng bằng thông điệp chuột thật của Windows (WM_LBUTTONDOWN/UP) gửi vào
        // chính cửa sổ này: đi qua đúng đường của chuột thật (subclass kéo thả, winit). Không
        // di chuyển con trỏ thật. "x,y[,cách_ms]" toạ độ lô-gíc.
        "bam-dup-that" => {
            use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageW, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE};
            let so: Vec<f32> = gia_tri.split(',').map(|s| s.trim().parse().unwrap_or(0.0)).collect();
            let tl = ui.window().scale_factor();
            let (x, y) = ((so.first().copied().unwrap_or(0.0) * tl) as isize, (so.get(1).copied().unwrap_or(0.0) * tl) as isize);
            let cach = so.get(2).copied().unwrap_or(200.0).max(0.0) as u64;
            let lp = (y << 16) | (x & 0xffff);
            if let Some(h) = crate::che_do::hwnd(ui) {
                let gui = move |lan: u32| {
                    // SAFETY: cửa sổ của chính tiến trình, còn sống trong lúc kịch bản chạy.
                    unsafe {
                        SendMessageW(h as _, WM_MOUSEMOVE, 0, lp);
                        SendMessageW(h as _, WM_LBUTTONDOWN, 0x1, lp);
                        SendMessageW(h as _, WM_LBUTTONUP, 0, lp);
                    }
                    println!("[bam-that] lan={lan}");
                };
                gui(0);
                if cach == 0 {
                    gui(1);
                } else {
                    slint::Timer::single_shot(std::time::Duration::from_millis(cach), move || gui(1));
                }
            }
        }
        // Bấm (đúp) chuột trái tại toạ độ lô-gíc "x,y[,cách_ms]" bằng sự kiện của Slint (không
        // đụng chuột thật). Bấm đúp có "cách_ms" thì lần hai đến sau bấy nhiêu ms, như tay người.
        "bam-xy" | "bam-dup" => {
            use slint::platform::{PointerEventButton, WindowEvent};
            let so: Vec<f32> = gia_tri.split(',').map(|s| s.trim().parse().unwrap_or(0.0)).collect();
            let vt = slint::LogicalPosition::new(so.first().copied().unwrap_or(0.0), so.get(1).copied().unwrap_or(0.0));
            let cach = so.get(2).copied().unwrap_or(0.0).max(0.0) as u64;
            let yeu = ui.as_weak();
            let bam = move |lan: u32| {
                let Some(ui) = yeu.upgrade() else { return };
                let w = ui.window();
                let bd = std::time::Instant::now();
                w.dispatch_event(WindowEvent::PointerMoved { position: vt });
                w.dispatch_event(WindowEvent::PointerPressed { position: vt, button: PointerEventButton::Left });
                w.dispatch_event(WindowEvent::PointerReleased { position: vt, button: PointerEventButton::Left });
                println!("[bam] lan={lan} ms={:.1}", bd.elapsed().as_secs_f64() * 1000.0);
            };
            bam(0);
            if ten == "bam-dup" {
                if cach == 0 {
                    bam(1);
                } else {
                    slint::Timer::single_shot(std::time::Duration::from_millis(cach), move || bam(1));
                }
            }
        }
        // Trả lời câu hỏi xin phép đang chờ: 0 từ chối, 1 cho phép, 2 cho phép cả phiên.
        "agent-tra-loi" => crate::agent_gd::tra_loi_dang_cho(so),
        "agent-dung" => gd.invoke_dung_agent(),
        "agent-thu-lai" => gd.invoke_thu_lai_agent(),
        "bo-buoc" => gd.invoke_bo_buoc(so),
        "lam" => gd.invoke_lam_ke_hoach(),
        "xac-nhan" => gd.invoke_xac_nhan_lam(),
        "hoan-tac" => gd.invoke_hoan_tac(),
        // Lệnh thanh công cụ: "cat", "chep", "dan", "doi_ten", "xoa", "xoa_vinh_vien",
        // "duong_dan", "hoan_tac".
        "lenh" => gd.invoke_lenh(gia_tri.trim().into()),
        "moi" => gd.invoke_tao_moi(so),
        // "sap-xep:cot,giam" (cột 0..3, giam 0/1).
        "sap-xep" => {
            let (cot, giam) = gia_tri.split_once(',').unwrap_or((gia_tri, "0"));
            gd.invoke_dat_sap_xep(cot.trim().parse().unwrap_or(0), giam.trim() == "1");
        }
        // Chọn nhiều: "bam-hang:hàng,ctrl,shift" (ctrl, shift là 0/1), "chon-het" (Ctrl+A).
        "bam-hang" => {
            let so: Vec<i32> = gia_tri.split(',').map(|s| s.trim().parse().unwrap_or(0)).collect();
            let ngan = gd.get_ngan_hoat_dong();
            gd.invoke_bam_hang(ngan, so.first().copied().unwrap_or(0), so.get(1) == Some(&1), so.get(2) == Some(&1));
        }
        "chon-het" => gd.invoke_chon_het(),
        // Cài đặt: "cai-dat:chat_lieu=2", "cai-dat:mat_do=2"... (như bấm trong bảng Cài đặt).
        "cai-dat" => {
            let (khoa, v) = gia_tri.split_once('=').unwrap_or((gia_tri, "0"));
            gd.invoke_doi_cai_dat(khoa.trim().into(), v.trim().parse().unwrap_or(0));
        }
        "bang-cai-dat" => gd.set_hien_cai_dat(!gd.get_hien_cai_dat()),
        "cua-so-moi" => gd.invoke_cua_so_moi(),
        "bang-moi" => gd.set_hien_moi(!gd.get_hien_moi()),
        "bang-sap-xep" => gd.set_hien_sap_xep(!gd.get_hien_sap_xep()),
        "huy-viec" => gd.invoke_huy_viec(),
        "ghi-kho" => println!("[kho] ghi_xong={}", hinh_xem::cho_ranh(Duration::from_secs(60))),
        "thong-ke-kho" => match hinh_xem::thong_ke() {
            Some(t) => println!("[kho] so_hinh={} so_khong_hinh={} byte_tep={}", t.so_hinh, t.so_khong_hinh, t.byte_tep),
            None => println!("[kho] chua_mo"),
        },
        "in-bo-nho" => println!("[bo_nho:{gia_tri}] working_set/private_mb={}", mb(crate::do_luong::bo_nho())),
        "cho" => return Some(Duration::from_millis(so.max(0) as u64)),
        _ => return Some(thuc_hien_cu(ui, bo, buoc)),
    }
    Some(NGHI_GIUA_BUOC)
}

/// Các bước có từ bản trước.
fn thuc_hien_cu(ui: &CuaSo, bo: &BoDieuKhien, buoc: &str) -> Duration {
    let gd = ui.global::<GD>();
    let (ten, gia_tri) = buoc.split_once(':').unwrap_or((buoc, ""));
    let so = gia_tri.trim().parse::<i32>().unwrap_or(0);
    let ngan = gd.get_ngan_hoat_dong();
    match ten {
        "tab-moi" => gd.invoke_them_tab(),
        "dong-tab" => gd.invoke_dong_tab_hien(),
        "tab" => gd.invoke_chon_tab(so),
        "lui" => gd.invoke_lui(),
        "toi" => gd.invoke_toi(),
        "len" => gd.invoke_len(),
        "lam-moi" => gd.invoke_lam_moi(),
        "dia-chi" => gd.invoke_di_toi(gia_tri.into()),
        "loc" => {
            gd.set_loc(gia_tri.into());
            gd.invoke_dat_loc(gia_tri.into());
        }
        "cot" => gd.invoke_bam_cot(ngan, so),
        "chon" => gd.invoke_chon_hang(ngan, so),
        // Chọn theo tên ở ngăn hoạt động (không có thì in cảnh báo).
        "chon-ten" => {
            let hang = bo.trang_thai.borrow().ngan_hd().hang_cua(gia_tri.trim());
            match hang {
                Some(h) => gd.invoke_chon_hang(ngan, h as i32),
                None => eprintln!("Không thấy «{}» để chọn", gia_tri.trim()),
            }
        }
        "mo" => gd.invoke_mo_chon(),
        "mo-hang" => gd.invoke_mo_hang(ngan, so),
        "ngan" => gd.invoke_kich_hoat_ngan(so),
        "len-ngan" => gd.invoke_len_ngan(so),
        "chia-doi" => gd.invoke_bat_tat_chia_doi(),
        "doi-cho" => gd.invoke_doi_cho_hai_ngan(),
        "chuyen" => gd.invoke_sang_ben_kia(false),
        "chep" => gd.invoke_sang_ben_kia(true),
        // Bật tắt mục Agent của khung bên phải.
        "agent" => {
            let dang_hien = gd.get_hien_khung_phai() && gd.get_muc_khung_phai() == 1;
            gd.set_hien_khung_phai(!dang_hien);
            gd.set_muc_khung_phai(1);
        }
        // Khung bên phải: "an", "xem" (Xem trước), "agent".
        "khung" => match gia_tri.trim() {
            "an" => gd.set_hien_khung_phai(false),
            khac => {
                gd.set_hien_khung_phai(true);
                gd.set_muc_khung_phai(if khac == "agent" { 1 } else { 0 });
            }
        },
        // Chế độ màu: "he-thong", "sang", "toi".
        "mau" => ui.global::<Token>().set_che_do_mau(match gia_tri.trim() {
            "sang" => 1,
            "toi" => 2,
            _ => 0,
        }),
        // Kiểu xem: "gon" hoặc "chi-tiet".
        "xem" => gd.invoke_doi_kieu_xem(if gia_tri.trim() == "gon" { 1 } else { 0 }),
        "ro" => ro_chuot(ui, gia_tri),
        "viec" => gd.invoke_chua_noi(gia_tri.into()),
        "phim" => go_phim(ui, gia_tri),
        "bam" => bam_chuot(ui, gia_tri, 1),
        // Chuột giữa tại "x,y"; kéo chuột trái "x1,y1,x2,y2" (src/dieu_huong.rs).
        "giua" => bam_giua(ui, gia_tri),
        "keo" => keo_chuot(ui, gia_tri),
        "dh" => in_dieu_huong(ui, bo, gia_tri),
        "nhay-dup" => bam_chuot(ui, gia_tri, 2),
        "go" => go_chu(ui, gia_tri),
        "in" => in_trang_thai(ui, bo, gia_tri),
        khac => eprintln!("Không biết bước «{khac}»"),
    }
    NGHI_GIUA_BUOC
}

/// Đưa một tổ hợp phím (ví dụ "ctrl+t", "alt+left", "enter") vào cửa sổ Slint.
fn go_phim(ui: &CuaSo, to_hop: &str) {
    let mut bo_tro: Vec<SharedString> = Vec::new();
    let mut chinh: Option<SharedString> = None;
    for phan in to_hop.split('+') {
        let phim: SharedString = match phan.trim().to_lowercase().as_str() {
            "ctrl" => {
                bo_tro.push(Key::Control.into());
                continue;
            }
            "alt" => {
                bo_tro.push(Key::Alt.into());
                continue;
            }
            "shift" => {
                bo_tro.push(Key::Shift.into());
                continue;
            }
            "left" => Key::LeftArrow.into(),
            "right" => Key::RightArrow.into(),
            "up" => Key::UpArrow.into(),
            "down" => Key::DownArrow.into(),
            "enter" => Key::Return.into(),
            "esc" => Key::Escape.into(),
            "backspace" => Key::Backspace.into(),
            "tab" => Key::Tab.into(),
            "home" => Key::Home.into(),
            "end" => Key::End.into(),
            "f5" => Key::F5.into(),
            "f2" => Key::F2.into(),
            "f1" => Key::F1.into(),
            "f3" => Key::F3.into(),
            "f4" => Key::F4.into(),
            "f11" => Key::F11.into(),
            "delete" => Key::Delete.into(),
            khac => khac.into(),
        };
        chinh = Some(phim);
    }
    let cua_so = ui.window();
    for phim in &bo_tro {
        cua_so.dispatch_event(WindowEvent::KeyPressed { text: phim.clone() });
    }
    if let Some(phim) = chinh {
        cua_so.dispatch_event(WindowEvent::KeyPressed { text: phim.clone() });
        cua_so.dispatch_event(WindowEvent::KeyReleased { text: phim });
    }
    for phim in bo_tro.iter().rev() {
        cua_so.dispatch_event(WindowEvent::KeyReleased { text: phim.clone() });
    }
}

/// Đưa sự kiện bấm chuột trái vào cửa sổ Slint tại toạ độ lô-gíc "x,y"
/// (tính trong cửa sổ). Con trỏ chuột thật của người dùng không hề bị động tới.
fn bam_chuot(ui: &CuaSo, toa_do: &str, so_lan: u32) {
    let Some((x, y)) = toa_do.split_once(',') else {
        eprintln!("Toạ độ phải có dạng x,y");
        return;
    };
    let (Ok(x), Ok(y)) = (x.trim().parse::<f32>(), y.trim().parse::<f32>()) else {
        eprintln!("Toạ độ không hợp lệ: {toa_do}");
        return;
    };
    let vi_tri = slint::LogicalPosition::new(x, y);
    let nut = slint::platform::PointerEventButton::Left;
    let cua_so = ui.window();
    cua_so.dispatch_event(WindowEvent::PointerMoved { position: vi_tri });
    for _ in 0..so_lan {
        cua_so.dispatch_event(WindowEvent::PointerPressed { position: vi_tri, button: nut });
        cua_so.dispatch_event(WindowEvent::PointerReleased { position: vi_tri, button: nut });
    }
}

fn toa_do(chu: &str) -> Vec<f32> {
    chu.split(',').filter_map(|v| v.trim().parse::<f32>().ok()).collect()
}

/// Chuột giữa tại "x,y" lô-gíc (mở tab nền, đóng tab). Chuột thật không bị động tới.
fn bam_giua(ui: &CuaSo, chu: &str) {
    let [x, y] = toa_do(chu)[..] else { return eprintln!("Toạ độ phải có dạng x,y") };
    let vi_tri = slint::LogicalPosition::new(x, y);
    let nut = slint::platform::PointerEventButton::Middle;
    let cua_so = ui.window();
    cua_so.dispatch_event(WindowEvent::PointerMoved { position: vi_tri });
    cua_so.dispatch_event(WindowEvent::PointerPressed { position: vi_tri, button: nut });
    cua_so.dispatch_event(WindowEvent::PointerReleased { position: vi_tri, button: nut });
}

/// Kéo chuột trái từ "x1,y1" tới "x2,y2" qua vài bước (kéo đổi chỗ tab).
fn keo_chuot(ui: &CuaSo, chu: &str) {
    let [x1, y1, x2, y2] = toa_do(chu)[..] else { return eprintln!("Toạ độ phải có dạng x1,y1,x2,y2") };
    let nut = slint::platform::PointerEventButton::Left;
    let cua_so = ui.window();
    let dau = slint::LogicalPosition::new(x1, y1);
    cua_so.dispatch_event(WindowEvent::PointerMoved { position: dau });
    cua_so.dispatch_event(WindowEvent::PointerPressed { position: dau, button: nut });
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        cua_so.dispatch_event(WindowEvent::PointerMoved { position: slint::LogicalPosition::new(x1 + (x2 - x1) * t, y1 + (y2 - y1) * t) });
    }
    cua_so.dispatch_event(WindowEvent::PointerReleased { position: slint::LogicalPosition::new(x2, y2), button: nut });
}

/// In trạng thái điều hướng (tab, gợi ý, bảng thả xuống, bộ lọc) chỉ bằng tên
/// cuối của đường dẫn, không in đường dẫn đủ.
fn in_dieu_huong(ui: &CuaSo, bo: &BoDieuKhien, nhan: &str) {
    use slint::Model;
    let dh = ui.global::<crate::DH>();
    let ten_cuoi = |d: &str| d.trim_end_matches('\\').rsplit('\\').next().unwrap_or("").to_string();
    let t = bo.trang_thai.borrow();
    let tab: Vec<String> = t.cac_tab().iter().map(|t| t.tieu_de()).collect();
    let goi_y: Vec<String> = dh.get_goi_y().iter().map(|m| ten_cuoi(&m.duong)).collect();
    let ds: Vec<String> = dh.get_ds().iter().map(|m| m.ten.to_string()).collect();
    println!(
        "[{nhan}] dh: tab=[{}] hien={} goi_y={}[{}] chon={} ds={}[{}] dia_chi_go={} loc=«{}» bo_loc={}/{}/{}/{} phim_tat={} full={}",
        tab.join(" | "),
        t.vi_tri_tab() + 1,
        dh.get_hien_goi_y(),
        goi_y.join(" | "),
        dh.get_goi_y_chon(),
        dh.get_hien_ds(),
        ds.join(" | "),
        dh.get_dang_go_dia_chi(),
        ui.global::<GD>().get_loc(),
        dh.get_hien_bo_loc(),
        dh.get_loc_loai(),
        dh.get_loc_ngay(),
        dh.get_loc_co(),
        dh.get_hien_phim_tat(),
        ui.window().is_fullscreen(),
    );
}

/// Đưa sự kiện rê chuột (không bấm) vào cửa sổ Slint tại "x,y" lô-gíc, để
/// chụp trạng thái rê chuột. Con trỏ thật không bị động tới.
fn ro_chuot(ui: &CuaSo, toa_do: &str) {
    let Some((x, y)) = toa_do.split_once(',').and_then(|(x, y)| Some((x.trim().parse::<f32>().ok()?, y.trim().parse::<f32>().ok()?))) else {
        eprintln!("Toạ độ không hợp lệ: {toa_do}");
        return;
    };
    // x âm: tính từ mép phải (để rê lên ba nút cửa sổ).
    let cua_so = ui.window();
    let rong = cua_so.size().to_logical(cua_so.scale_factor()).width;
    let x = if x < 0.0 { rong + x } else { x };
    cua_so.dispatch_event(WindowEvent::PointerMoved { position: slint::LogicalPosition::new(x, y) });
}

/// Gõ từng ký tự vào ô đang có tiêu điểm của cửa sổ Slint.
fn go_chu(ui: &CuaSo, van_ban: &str) {
    let cua_so = ui.window();
    for ky_tu in van_ban.chars() {
        let phim: SharedString = ky_tu.into();
        cua_so.dispatch_event(WindowEvent::KeyPressed { text: phim.clone() });
        cua_so.dispatch_event(WindowEvent::KeyReleased { text: phim });
    }
}

/// In một dòng tóm tắt trạng thái để tự kiểm mà không cần nhìn hình. Chỉ in
/// tên thư mục đang mở (không in cả đường dẫn).
fn in_trang_thai(ui: &CuaSo, bo: &BoDieuKhien, nhan: &str) {
    let gd = ui.global::<GD>();
    let trang_thai = bo.trang_thai.borrow();
    let tab = trang_thai.tab_hien();
    let ngan = tab.ngan_hd();
    // Thông báo có thể chứa đường dẫn đầy đủ: rút gọn phần thư mục nhà.
    let nha = loi::he_thong::thu_muc_nha().to_string_lossy().into_owned();
    let bao = gd.get_thong_bao().replace(&nha, "~");
    let (dang_doi_ten, duong_dan_chep) = crate::lenh_tep::trang_thai_in();
    println!(
        "[{nhan}] lenh: tien_do={:.3} co_the_huy={} viec=«{}» co_chon={} co_dan={} co_hoan_tac={} doi_ten={}@{}:{} chu_doi_ten=«{}» xac_nhan={}«{}» nut_thong_bao=«{}» duong_dan_chep=«{}»",
        gd.get_tien_do(),
        gd.get_co_the_huy(),
        gd.get_viec_dang_chay(),
        gd.get_co_chon(),
        gd.get_co_dan(),
        gd.get_co_hoan_tac(),
        dang_doi_ten,
        gd.get_doi_ten_ngan(),
        gd.get_doi_ten_hang(),
        gd.get_doi_ten_chu(),
        gd.get_hien_xac_nhan(),
        gd.get_tieu_de_xac_nhan(),
        gd.get_nut_thong_bao(),
        duong_dan_chep,
    );
    let chon_nhieu: Vec<String> = ngan.cac_muc_chon().iter().map(|m| m.ten.clone()).collect();
    let xem = gd.get_xem();
    println!(
        "[{nhan}] chon_nhieu: so_chon={} gd_so_chon={} muc=«{}» xem_so_chon={} xem_tong=«{}» xem_gom=«{}»",
        ngan.so_chon(),
        gd.get_so_chon(),
        chon_nhieu.join(" | "),
        xem.so_chon,
        xem.tong,
        xem.so_muc,
    );
    println!(
        "[{nhan}] tab={}/{} chia_doi={} ngan={} thu_muc=«{}» ngan_kia=«{}» muc={}/{} dau=«{}» chon=«{}» lui={} toi={} cot={:?} giam={} loc=«{}» o_tim_khop={} loi=«{}» agent={} trang_thai=«{}» bao=«{}»",
        trang_thai.vi_tri_tab() + 1,
        trang_thai.so_tab(),
        tab.chia_doi,
        tab.hoat_dong,
        ngan.tieu_de(),
        tab.ngan_kia().tieu_de(),
        ngan.so_hien(),
        ngan.so_tat_ca(),
        ngan.muc_hien(0).map(|m| m.ten.as_str()).unwrap_or(""),
        ngan.muc_chon().map(|m| m.ten.as_str()).unwrap_or(""),
        ngan.co_the_lui(),
        ngan.co_the_toi(),
        ngan.sap_xep().cot,
        ngan.sap_xep().giam,
        ngan.loc(),
        gd.get_loc().as_str() == ngan.loc(),
        ngan.loi().unwrap_or(""),
        gd.get_hien_khung_phai() && gd.get_muc_khung_phai() == 1,
        trang_thai.dong_trang_thai().join(" | "),
        bao,
    );
}
