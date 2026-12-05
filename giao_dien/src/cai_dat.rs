//! Bảng Cài đặt: đọc `cai_dat.txt` lúc mở, áp ngay mỗi khi người dùng đổi
//! (không cần mở lại ứng dụng) và ghi lại tệp.
//!
//! Các khoá (mỗi dòng `khoá=giá trị`, cùng tệp với cài đặt ổ đĩa tìm cả máy):
//! - `che_do_mau`: he_thong | sang | toi (Theo hệ thống theo dõi Windows đổi sáng/tối ngay lúc chạy)
//! - `chat_lieu`: mica | mica_dam | acrylic | dac
//! - `mat_do`: thuong | gon_danh_sach | gon_ca_ung_dung
//! - `vien_chon`: chuyen_mau | mot_mau
//! - `mau_nhan`: windows | ehd
//! - `mo_thu_muc_moi`: tab | cua_so
//! - `mo_tai`: trang_chu | may_nay (nơi mở ứng dụng, tab mới, Win+E)
//! - `agent_lon`: claude | antigravity | tat (CLI của khung Agent; không có khoá: Claude Code nếu
//!   tìm thấy, không thì Antigravity, không có cả hai thì tắt)
//! - `agent_muc`: mac_dinh | nhanh | ky (mô hình; không có khoá: mặc định của CLI)
//! - `agent_quyen`: chi_doc | sua_tep (mức quyền khi mở; Toàn quyền không bao giờ lưu)
//! - `agent_mo_san`: khong | co (chạy sẵn CLI khi khởi động; mặc định không)
//! - `hien_an`, `o_danh_dau`: khong | co (Xem ▸ Hiện ▸ Mục ẩn, Ô đánh dấu; mặc định không)
//! - `hien_duoi`: co | khong (Xem ▸ Hiện ▸ Đuôi tên tệp; mặc định có)
//! - `kieu_xem`: bố cục mặc định của thư mục chưa nhớ kiểu xem (`xem_gd::TEN_KIEU`)
//! - `cot_chi_tiet`: cột Chi tiết `mã:bật:rộng,...` (đọc ở `xem_gd.rs`)
//! - `ngon_ngu`: tu_dong | en | vi (UI language; Auto follows Windows / ngôn ngữ giao diện; Tự động theo Windows)
//!
//! Kiểu xem nhớ theo thư mục nằm ở tệp riêng `xem_thu_muc.txt` (`xem_gd.rs`).
//!
//! "Mở thư mục bằng Quản lý tệp" (khoá giao diện `mo_thu_muc`) không ghi vào tệp
//! này: trạng thái thật nằm ở registry HKCU (`lien_ket.rs`, crate `tich_hop`).

use crate::{agent_gd, cua_so_khung, du_lieu, he_thong_mau, lien_ket, nen_he_thong, CuaSo, Token, AG, GD};
use loi::ngon_ngu::{self, LuaChon};
use slint::ComponentHandle;

/// Chế độ màu: 0 theo hệ thống, 1 sáng, 2 tối (giống `Token.che_do_mau`).
const CHE_DO_MAU: [&str; 3] = ["he_thong", "sang", "toi"];
const MAT_DO: [&str; 3] = ["thuong", "gon_danh_sach", "gon_ca_ung_dung"];
const VIEN: [&str; 2] = ["chuyen_mau", "mot_mau"];
const NHAN: [&str; 2] = ["windows", "ehd"];
const MO_MOI: [&str; 2] = ["tab", "cua_so"];
const MO_TAI: [&str; 2] = ["trang_chu", "may_nay"];
/// Thứ tự giống phân đoạn trong bảng Cài đặt: 0 Claude Code, 1 Antigravity, 2 Tắt.
pub const AGENT: [&str; 3] = ["claude", "antigravity", "tat"];
/// Mô hình: 0 mặc định của CLI, 1 nhanh, 2 kỹ.
const AGENT_MUC: [&str; 3] = ["mac_dinh", "nhanh", "ky"];
/// Mức quyền khi mở: 0 chỉ đọc, 1 cho sửa tệp.
const AGENT_QUYEN: [&str; 2] = ["chi_doc", "sua_tep"];
const CO_KHONG: [&str; 2] = ["khong", "co"];

/// Chất liệu mặc định: Mica (người dùng chọn hướng này; máy không có
/// backdrop thì tự về màu đặc).
pub const CHAT_LIEU_MAC_DINH: i32 = nen_he_thong::MICA;

/// Cài đặt đã đọc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaiDat {
    pub che_do_mau: i32,
    pub chat_lieu: i32,
    pub mat_do: i32,
    pub vien_mot_mau: bool,
    pub nhan_ehd: bool,
    pub cua_so_moi: bool,
    /// Mở ứng dụng (và tab mới) tại Máy này thay vì Trang chủ.
    pub mo_may_nay: bool,
    /// Agent lớn người dùng đã chọn (vị trí trong [`AGENT`]); `None` là chưa chọn (tự chọn).
    pub agent: Option<i32>,
    /// Vị trí trong [`AGENT_MUC`].
    pub agent_muc: i32,
    /// Vị trí trong [`AGENT_QUYEN`].
    pub agent_quyen: i32,
    pub agent_mo_san: bool,
    pub hien_an: bool,
    pub hien_duoi: bool,
    pub o_danh_dau: bool,
    /// Bố cục mặc định (`loi::xem::kieu`).
    pub kieu_xem: u8,
    /// UI language choice (Auto, English, Vietnamese).
    /// Lựa chọn ngôn ngữ giao diện (Tự động, tiếng Anh, tiếng Việt).
    pub ngon_ngu: LuaChon,
}

impl Default for CaiDat {
    fn default() -> Self {
        CaiDat {
            che_do_mau: 0,
            chat_lieu: CHAT_LIEU_MAC_DINH,
            mat_do: 0,
            vien_mot_mau: false,
            nhan_ehd: false,
            cua_so_moi: false,
            mo_may_nay: false,
            agent: None,
            agent_muc: 0,
            agent_quyen: 0,
            agent_mo_san: false,
            hien_an: false,
            hien_duoi: true,
            o_danh_dau: false,
            kieu_xem: 0,
            ngon_ngu: LuaChon::TuDong,
        }
    }
}

fn vi_tri(bang: &[&str], gia_tri: Option<String>) -> Option<i32> {
    let gia_tri = gia_tri?;
    bang.iter().position(|t| *t == gia_tri).map(|i| i as i32)
}

impl CaiDat {
    /// Dựng từ một hàm đọc khoá (để thử không cần tệp).
    pub fn tu(doc: impl Fn(&str) -> Option<String>) -> CaiDat {
        let mac_dinh = CaiDat::default();
        CaiDat {
            che_do_mau: vi_tri(&CHE_DO_MAU, doc("che_do_mau")).unwrap_or(mac_dinh.che_do_mau),
            chat_lieu: vi_tri(&nen_he_thong::TEN, doc("chat_lieu")).unwrap_or(mac_dinh.chat_lieu),
            mat_do: vi_tri(&MAT_DO, doc("mat_do")).unwrap_or(mac_dinh.mat_do),
            vien_mot_mau: vi_tri(&VIEN, doc("vien_chon")) == Some(1),
            nhan_ehd: vi_tri(&NHAN, doc("mau_nhan")) == Some(1),
            cua_so_moi: vi_tri(&MO_MOI, doc("mo_thu_muc_moi")) == Some(1),
            mo_may_nay: vi_tri(&MO_TAI, doc("mo_tai")) == Some(1),
            agent: vi_tri(&AGENT, doc("agent_lon")),
            agent_muc: vi_tri(&AGENT_MUC, doc("agent_muc")).unwrap_or(0),
            agent_quyen: vi_tri(&AGENT_QUYEN, doc("agent_quyen")).unwrap_or(0),
            agent_mo_san: vi_tri(&CO_KHONG, doc("agent_mo_san")) == Some(1),
            hien_an: vi_tri(&CO_KHONG, doc("hien_an")) == Some(1),
            hien_duoi: vi_tri(&CO_KHONG, doc("hien_duoi")) != Some(0),
            o_danh_dau: vi_tri(&CO_KHONG, doc("o_danh_dau")) == Some(1),
            kieu_xem: vi_tri(&crate::xem_gd::TEN_KIEU, doc("kieu_xem")).unwrap_or(0) as u8,
            ngon_ngu: LuaChon::tu_ten(doc("ngon_ngu").as_deref()),
        }
    }

    /// Đọc từ thư mục dữ liệu (không có thì là mặc định).
    pub fn doc() -> CaiDat {
        CaiDat::tu(du_lieu::doc_cai_dat)
    }

    /// Nơi mở ứng dụng, tab mới và Win+E: Trang chủ hoặc Máy này.
    pub fn mo_dau(&self) -> std::path::PathBuf {
        if self.mo_may_nay { loi::ViTriAo::MayNay.duong() } else { loi::ViTriAo::TrangChu.duong() }
    }
}

/// Đặt cài đặt vào giao diện trước khi cửa sổ hiện (chất liệu thật sự áp khi
/// cửa sổ Win32 đã có, xem [`khi_co_cua_so`]).
pub fn ap_dung_dau(ui: &CuaSo, cd: &CaiDat) {
    let token = ui.global::<Token>();
    token.set_che_do_mau(cd.che_do_mau);
    token.set_chat_lieu(cd.chat_lieu);
    token.set_mat_do(cd.mat_do);
    token.set_vien_mot_mau(cd.vien_mot_mau);
    cua_so_khung::dat_cao_tieu_de(token.get_cao_tieu_de());
    let gd = ui.global::<GD>();
    gd.set_nhan_ehd(cd.nhan_ehd);
    gd.set_mo_cua_so_moi(cd.cua_so_moi);
    gd.set_mo_tai_may_nay(cd.mo_may_nay);
    let ag = ui.global::<AG>();
    ag.set_muc(cd.agent_muc);
    ag.set_quyen_mac_dinh(cd.agent_quyen);
    ag.set_mo_san(cd.agent_mo_san);
    // Không nằm trong cai_dat.txt: trạng thái thật là registry (chỉ đọc ở đây).
    let tt = lien_ket::trang_thai();
    gd.set_mo_thu_muc_bat(tt.bat);
    gd.set_mo_thu_muc_duoc(tt.dung_duoc);
    gd.set_ghi_chu_win_e(lien_ket::ghi_chu_win_e(lien_ket::ban_windows()).into());
    gd.set_ngon_ngu(cd.ngon_ngu.so());
    gd.set_ngon_ngu_windows(ngon_ngu::cua_windows().ten_rieng().into());
    gd.set_phien_ban(env!("CARGO_PKG_VERSION").into());
}

/// Sets the language for Rust texts and for the Slint @tr texts (call after the window exists).
/// Đặt ngôn ngữ cho chữ phía Rust và chữ @tr của Slint (gọi khi đã có cửa sổ).
pub fn ap_ngon_ngu(lua_chon: LuaChon) {
    let n = lua_chon.giai();
    ngon_ngu::dat(n);
    if let Err(loi) = slint::select_bundled_translation(n.ma_slint()) {
        eprintln!("[ngon_ngu] {loi}");
    }
}

/// Language changed in Settings: switch now and rebuild texts made on the Rust side.
/// Đổi ngôn ngữ trong Cài đặt: đổi ngay và dựng lại các chữ do Rust tạo.
fn doi_ngon_ngu(ui: &CuaSo, lua_chon: LuaChon) {
    ap_ngon_ngu(lua_chon);
    let gd = ui.global::<GD>();
    gd.set_ngon_ngu(lua_chon.so());
    gd.set_ghi_chu_win_e(lien_ket::ghi_chu_win_e(lien_ket::ban_windows()).into());
    crate::phim_tat::khoi_tao(ui);
    crate::dieu_huong::dat_ten_bo_loc(ui);
    agent_gd::doi_ngon_ngu(ui);
    if let Some(bo) = crate::dieu_khien::bo_hien_tai() {
        // Navigation pane, column names and group rows, then reload the panes (types, status bar, Home, This PC).
        // Ngăn điều hướng, tên cột và dòng nhóm, rồi tải lại các ngăn (loại tệp, thanh trạng thái, Trang chủ, Máy này).
        bo.dung_lai_loi_tat();
        crate::xem_gd::doi_ngon_ngu(&bo.trang_thai.borrow());
        bo.tai_lai_cac_ngan();
    }
}

/// Bật / tắt "Mở thư mục bằng Quản lý tệp" từ bảng Cài đặt (ghi registry HKCU
/// qua crate `tich_hop`, không ghi cai_dat.txt). Chế độ tự chạy không đụng registry.
fn doi_mo_thu_muc(ui: &CuaSo, bat: bool) {
    let gd = ui.global::<GD>();
    let bao = |cau: &str| {
        if let Some(bo) = crate::dieu_khien::bo_hien_tai() {
            bo.bao(cau);
        }
    };
    if crate::che_do::la_tu_dong() {
        println!("[cai_dat] mo_thu_muc={} (che do tu thu: khong ghi registry)", u8::from(bat));
        bao(loi::ngon_ngu::tr("Test mode: folder opening is not changed.", "Chế độ tự thử: không đổi cách mở thư mục."));
        return;
    }
    bao(&lien_ket::dat(bat).unwrap_or_else(|loi| loi));
    let tt = lien_ket::trang_thai();
    gd.set_mo_thu_muc_bat(tt.bat);
    gd.set_mo_thu_muc_duoc(tt.dung_duoc);
}

/// Cửa sổ Win32 vừa được tạo: đặt backdrop theo chất liệu và chế độ màu.
pub fn khi_co_cua_so(ui: &CuaSo, hwnd: isize) {
    crate::che_do::khi_tao_cua_so(hwnd);
    nen_he_thong::gan(hwnd);
    ap_chat_lieu(ui);
}

/// Áp chất liệu đang chọn lên cửa sổ; báo cho giao diện máy có backdrop không.
fn ap_chat_lieu(ui: &CuaSo) {
    let token = ui.global::<Token>();
    let co = nen_he_thong::dat(token.get_chat_lieu(), token.get_toi());
    token.set_co_nen_he_thong(co);
}

/// Ghi một khoá (dùng cho các mô-đun khác, ví dụ kiểu xem).
pub fn luu(khoa: &str, gia_tri: &str) {
    ghi(khoa, gia_tri);
}

fn ghi(khoa: &str, gia_tri: &str) {
    // Lần chạy không có thư mục dữ liệu (tự thử không có --du-lieu): không ghi.
    if du_lieu::thu_muc().is_some() {
        if let Err(loi) = du_lieu::ghi_cai_dat(khoa, gia_tri) {
            eprintln!("Không ghi được cài đặt {khoa}: {loi}");
        }
    }
}

/// Áp một thay đổi của bảng Cài đặt.
pub fn doi(ui: &CuaSo, khoa: &str, gia_tri: i32) {
    let token = ui.global::<Token>();
    let gd = ui.global::<GD>();
    match khoa {
        "che_do_mau" => {
            let v = gia_tri.clamp(0, 2);
            token.set_che_do_mau(v);
            ap_chat_lieu(ui);
            ghi(khoa, CHE_DO_MAU[v as usize]);
        }
        "chat_lieu" => {
            let v = gia_tri.clamp(0, 3);
            token.set_chat_lieu(v);
            ap_chat_lieu(ui);
            ghi(khoa, nen_he_thong::TEN[v as usize]);
        }
        "mat_do" => {
            let v = gia_tri.clamp(0, 2);
            token.set_mat_do(v);
            cua_so_khung::dat_cao_tieu_de(token.get_cao_tieu_de());
            ghi(khoa, MAT_DO[v as usize]);
        }
        "vien_chon" => {
            token.set_vien_mot_mau(gia_tri == 1);
            ghi(khoa, VIEN[(gia_tri == 1) as usize]);
        }
        "mau_nhan" => {
            gd.set_nhan_ehd(gia_tri == 1);
            he_thong_mau::ap_dung(ui, gia_tri == 1);
            ghi(khoa, NHAN[(gia_tri == 1) as usize]);
        }
        "mo_thu_muc_moi" => {
            gd.set_mo_cua_so_moi(gia_tri == 1);
            ghi(khoa, MO_MOI[(gia_tri == 1) as usize]);
        }
        "mo_thu_muc" => doi_mo_thu_muc(ui, gia_tri == 1),
        // "Khi mở lại" (src/phien.rs): 1 mở lại các tab lần trước, 0 Trang chủ.
        "mo_lai" => crate::phien::doi_cai_dat(ui, gia_tri),
        "mo_tai" => {
            let may_nay = gia_tri == 1;
            gd.set_mo_tai_may_nay(may_nay);
            if let Some(bo) = crate::dieu_khien::bo_hien_tai() {
                bo.dat_thu_muc_tab_moi(CaiDat { mo_may_nay: may_nay, ..CaiDat::default() }.mo_dau());
            }
            ghi(khoa, MO_TAI[may_nay as usize]);
        }
        "agent_lon" => {
            let v = gia_tri.clamp(0, 2);
            agent_gd::doi_noi(ui, v);
            ghi(khoa, AGENT[v as usize]);
        }
        "agent_muc" => {
            let v = gia_tri.clamp(0, 2);
            ui.global::<AG>().set_muc(v);
            agent_gd::doi_muc(ui, v);
            ghi(khoa, AGENT_MUC[v as usize]);
        }
        "agent_quyen" => {
            let v = gia_tri.clamp(0, 1);
            ui.global::<AG>().set_quyen_mac_dinh(v);
            agent_gd::doi_quyen_mac_dinh(ui, v);
            ghi(khoa, AGENT_QUYEN[v as usize]);
        }
        "agent_mo_san" => {
            ui.global::<AG>().set_mo_san(gia_tri == 1);
            ghi(khoa, CO_KHONG[(gia_tri == 1) as usize]);
        }
        "ngon_ngu" => {
            let lua_chon = LuaChon::tu_so(gia_tri);
            doi_ngon_ngu(ui, lua_chon);
            ghi(khoa, lua_chon.ten());
        }
        khac => eprintln!("Không có cài đặt «{khac}»"),
    }
}

/// Nối các lời gọi lại của bảng Cài đặt và của việc đổi chế độ sáng / tối.
pub fn noi(ui: &CuaSo) {
    let gd = ui.global::<GD>();
    let yeu = ui.as_weak();
    gd.on_doi_cai_dat(move |khoa, gia_tri| {
        if let Some(ui) = yeu.upgrade() {
            doi(&ui, khoa.as_str(), gia_tri);
        }
    });
    // Chế độ sáng / tối đổi: backdrop đổi theo (Mica sáng hay tối).
    let yeu = ui.as_weak();
    gd.on_doi_toi(move |_| {
        if let Some(ui) = yeu.upgrade() {
            ap_chat_lieu(&ui);
        }
    });
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn doc_cai_dat_va_mac_dinh() {
        let cd = CaiDat::tu(|_| None);
        assert_eq!(cd, CaiDat::default());
        assert_eq!(cd.chat_lieu, nen_he_thong::MICA);
        assert_eq!((cd.agent, cd.agent_muc, cd.agent_quyen, cd.agent_mo_san), (None, 0, 0, false));
        assert_eq!(cd.che_do_mau, 0, "mặc định theo hệ thống");
        let bang = [
            ("che_do_mau", "toi"),
            ("chat_lieu", "acrylic"),
            ("mat_do", "gon_ca_ung_dung"),
            ("vien_chon", "mot_mau"),
            ("mau_nhan", "ehd"),
            ("mo_thu_muc_moi", "cua_so"),
            ("mo_tai", "may_nay"),
            ("agent_lon", "antigravity"),
            ("agent_muc", "ky"),
            ("agent_quyen", "sua_tep"),
            ("agent_mo_san", "co"),
            ("hien_an", "co"),
            ("hien_duoi", "khong"),
            ("o_danh_dau", "co"),
            ("kieu_xem", "danh_sach"),
            ("ngon_ngu", "en"),
        ];
        let cd = CaiDat::tu(|k| bang.iter().find(|(a, _)| *a == k).map(|(_, v)| v.to_string()));
        assert_eq!(
            cd,
            CaiDat {
                che_do_mau: 2,
                chat_lieu: 2,
                mat_do: 2,
                vien_mot_mau: true,
                nhan_ehd: true,
                cua_so_moi: true,
                mo_may_nay: true,
                agent: Some(1),
                agent_muc: 2,
                agent_quyen: 1,
                agent_mo_san: true,
                hien_an: true,
                hien_duoi: false,
                o_danh_dau: true,
                kieu_xem: 3,
                ngon_ngu: LuaChon::En,
            }
        );
        // Mặc định: hiện đuôi tên tệp, không hiện mục ẩn, bố cục Chi tiết.
        let cd = CaiDat::tu(|_| None);
        assert_eq!((cd.hien_an, cd.hien_duoi, cd.o_danh_dau, cd.kieu_xem), (false, true, false, 0));
        let cd = CaiDat::tu(|k| (k == "agent_lon").then(|| "tat".to_string()));
        assert_eq!(cd.agent, Some(2));
        // Bản cũ chỉ có nhanh | ky: vẫn đọc được.
        assert_eq!(CaiDat::tu(|k| (k == "agent_muc").then(|| "nhanh".to_string())).agent_muc, 1);
        // Giá trị lạ thì về mặc định.
        let cd = CaiDat::tu(|k| (k == "chat_lieu").then(|| "kinh_mau".to_string()));
        assert_eq!(cd.chat_lieu, CHAT_LIEU_MAC_DINH);
        // Language: missing or unknown is Auto.
        // Ngôn ngữ: không có hoặc lạ thì là Tự động.
        assert_eq!(CaiDat::tu(|_| None).ngon_ngu, LuaChon::TuDong);
        assert_eq!(CaiDat::tu(|k| (k == "ngon_ngu").then(|| "vi".to_string())).ngon_ngu, LuaChon::Vi);
        assert_eq!(CaiDat::tu(|k| (k == "ngon_ngu").then(|| "fr".to_string())).ngon_ngu, LuaChon::TuDong);
    }
}
