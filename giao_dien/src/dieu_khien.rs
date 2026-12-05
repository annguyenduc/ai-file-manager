//! Bộ điều khiển: giữ trạng thái của lõi, chạy việc liệt kê ở luồng nền và
//! đẩy trạng thái sang các thuộc tính của giao diện.
//!
//! Quy ước mượn `RefCell`: mọi thay đổi trạng thái gói trong `sua` (mượn
//! ghi rồi trả ngay), sau đó mới gọi `dong_bo` (mượn đọc) để Slint không bao
//! giờ hỏi dữ liệu trong lúc đang mượn ghi.

use crate::mo_hinh::MoHinhNgan;
use crate::{bieu_tuong_tep, dung_luong, hinh_xem, tim_ca_may, tim_thu_muc, trang_ao, CuaSo, LoiTatGD, ManhDiaChi, NganGD, TabGD, XemTruocGD, GD};
use loi::{dinh_dang, he_thong};
use loi::ngan::HanhDongMo;
use loi::he_thong::LoiTat;
use loi::vi_tri_ao::{self, ViTriAo};
use loi::{KetQuaLietKe, LoTim, Ngan, TrangThai, YeuCauLietKe};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

thread_local! {
    /// Bộ điều khiển của luồng giao diện, để kết quả từ luồng nền tìm về.
    static BO: RefCell<Option<Rc<BoDieuKhien>>> = const { RefCell::new(None) };
}

pub struct BoDieuKhien {
    ui: slint::Weak<CuaSo>,
    pub trang_thai: Rc<RefCell<TrangThai>>,
    mo_hinh: [Rc<MoHinhNgan>; 2],
    tab_gd: Rc<VecModel<TabGD>>,
    manh_gd: Rc<VecModel<ManhDiaChi>>,
    dong_gd: Rc<VecModel<SharedString>>,
    /// Đường dẫn đã đặt vào ô địa chỉ lần trước, để không ghi đè lúc người dùng đang gõ.
    dia_chi_cu: RefCell<String>,
    hen_gio_thong_bao: Timer,
    /// Nơi mở của tab mới (Trang chủ hoặc Máy này, theo cài đặt).
    thu_muc_tab_moi: RefCell<PathBuf>,
    /// Ngăn điều hướng trái: lối tắt cố định, thư mục ghim, ổ đĩa.
    loi_tat_gd: Rc<VecModel<LoiTatGD>>,
    /// Thư mục đã ghim ở Truy cập nhanh (đọc ở nền).
    ghim: RefCell<Vec<LoiTat>>,
    /// Cho phép nhờ Windows mở tệp (tắt ở chế độ tự chụp, tự đo, kịch bản).
    cho_mo_tep: bool,
    /// Việc gọi thêm mỗi khi một kết quả liệt kê đã về (dùng cho chế độ tự chạy).
    khi_tai_xong: RefCell<Option<Rc<dyn Fn()>>>,
}

fn chuoi(duong: &Path) -> SharedString {
    duong.to_string_lossy().as_ref().into()
}

/// Đặt lại mô hình nhỏ chỉ khi nội dung thật sự khác, tránh dựng lại giao diện vô ích.
fn dat_neu_khac<T: Clone + PartialEq + 'static>(mo_hinh: &VecModel<T>, moi: Vec<T>) {
    if mo_hinh.row_count() != moi.len() || mo_hinh.iter().zip(moi.iter()).any(|(a, b)| a != *b) {
        mo_hinh.set_vec(moi);
    }
}

/// Các mảnh của ô địa chỉ kèm đường dẫn để bấm nhảy lên. Nhiều hơn `toi_da`
/// mảnh thì mảnh đầu là "…" (bấm vào là lên thư mục ngay trên mảnh thứ hai).
fn manh_dia_chi(duong: &Path, toi_da: usize) -> Vec<ManhDiaChi> {
    if let Some(vt) = vi_tri_ao::cua(duong) {
        return vec![ManhDiaChi { ten: vt.ten().into(), duong_dan: chuoi(duong) }];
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
    // Đường dẫn có ổ đĩa: mảnh đầu là "Máy này" (như File Explorer).
    if duong.to_str().is_some_and(|s| s.as_bytes().get(1) == Some(&b':')) {
        tat_ca.push(ManhDiaChi { ten: ViTriAo::MayNay.ten().into(), duong_dan: chuoi(&ViTriAo::MayNay.duong()) });
    }
    tat_ca.reverse();
    if tat_ca.len() <= toi_da {
        return tat_ca;
    }
    let dau = tat_ca.len() - toi_da;
    let mut manh = vec![ManhDiaChi { ten: "…".into(), duong_dan: tat_ca[dau - 1].duong_dan.clone() }];
    manh.extend(tat_ca.drain(dau..));
    manh
}

/// Thông tin cho khung "Xem trước": mục đang chọn của ngăn hoạt động, kèm
/// hình 256 từ kho xem trước nếu loại tệp có hình.
fn xem_truoc(ngan: &Ngan) -> XemTruocGD {
    if ngan.so_chon() > 1 {
        return xem_nhieu(ngan);
    }
    match ngan.muc_chon() {
        Some(muc) => {
            let (hinh, co_hinh, chu_hinh) = hinh_xem::hinh_lon(&ngan.thu_muc_cua(muc), muc);
            XemTruocGD {
                co_chon: true,
                ten: muc.ten.as_str().into(),
                loai: muc.loai.as_str().into(),
                kich_thuoc: dinh_dang::kich_thuoc_muc(muc).into(),
                ngay: dinh_dang::ngay_sua_muc(muc).into(),
                bieu_tuong: bieu_tuong_tep::theo_muc(&muc.ten, muc.la_thu_muc, true),
                hinh,
                co_hinh,
                chu_hinh: chu_hinh.into(),
                so_chon: 1,
                ..Default::default()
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
        cot: ngan.sap_xep().cot as i32,
        giam: ngan.sap_xep().giam,
        so_hang: ngan.so_hien() as i32,
        dang_loc: !ngan.loc().trim().is_empty(),
        la_tim: false,
        cau_trong: SharedString::new(),
        tim_tm: ngan.dang_o_tim(),
        ao: match ngan.vi_tri_ao() {
            None => 0,
            Some(ViTriAo::TrangChu) => 1,
            Some(ViTriAo::MayNay) => 2,
        },
        so_khoi_dau: (0..ngan.so_hien()).filter(|&i| ngan.muc_hien(i).and_then(|m| m.phu.as_ref()).is_some_and(|p| p.khoi == trang_ao::KHOI_DAU)).count() as i32,
    }
}

/// Mục của ngăn điều hướng: Trang chủ, thư mục ghim (Truy cập nhanh), sáu thư
/// mục quen, Máy này, rồi các ổ đĩa (thụt vào dưới Máy này). `doc_nhan` tắt ở
/// chế độ tự chụp (không đọc nhãn ổ).
fn dung_loi_tat(ghim: &[LoiTat], doc_nhan: bool) -> Vec<LoiTatGD> {
    let co_dinh = he_thong::loi_tat();
    let (dau, sau) = co_dinh.split_at(1.min(co_dinh.len()));
    dau.iter()
        .chain(ghim.iter())
        .chain(sau.iter())
        .cloned()
        .chain(he_thong::o_dia(doc_nhan))
        .map(|l| {
            let (da_dung, mo_ta) = match l.bieu_tuong {
                he_thong::BieuTuongLoiTat::ODia => dung_luong::cua_o(&l.duong_dan).unwrap_or((-1.0, String::new())),
                _ => (-1.0, String::new()),
            };
            LoiTatGD {
                ten: l.ten.into(),
                duong_dan: chuoi(&l.duong_dan),
                bieu_tuong: l.bieu_tuong as i32,
                nhom: l.nhom as i32,
                da_dung,
                mo_ta: mo_ta.into(),
            }
        })
        .collect()
}

/// Bộ điều khiển của luồng giao diện (cho các mô-đun nhận kết quả từ luồng nền).
pub fn bo_hien_tai() -> Option<Rc<BoDieuKhien>> {
    BO.with(|o| o.borrow().clone())
}

impl BoDieuKhien {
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
        });
        BO.with(|o| *o.borrow_mut() = Some(bo.clone()));
        // Biểu tượng tệp về từ luồng nền: vẽ lại hai danh sách và khung xem trước.
        let yeu = Rc::downgrade(&bo);
        let ve_lai: Rc<dyn Fn()> = Rc::new(move || {
            if let Some(bo) = yeu.upgrade() {
                bo.dat_lai_hang();
                bo.dong_bo();
            }
        });
        bieu_tuong_tep::dat_khi_co(ve_lai.clone());
        // Hình xem trước về từ kho: cũng vẽ lại như vậy.
        hinh_xem::dat_khi_doi(ve_lai);

        let gd = ui.global::<GD>();
        gd.set_tab(ModelRc::from(bo.tab_gd.clone()));
        gd.set_manh_dia_chi(ModelRc::from(bo.manh_gd.clone()));
        gd.set_trang_thai(ModelRc::from(bo.dong_gd.clone()));
        gd.set_hang_trai(ModelRc::from(bo.mo_hinh[0].clone()));
        gd.set_hang_phai(ModelRc::from(bo.mo_hinh[1].clone()));
        // Chế độ tự chạy (có chụp hình) không đọc nhãn ổ đĩa, không đọc thư mục ghim.
        bo.loi_tat_gd.set_vec(dung_loi_tat(&[], cho_mo_tep));
        gd.set_loi_tat(ModelRc::from(bo.loi_tat_gd.clone()));
        bo.lam_moi_ghim();

        bo.chay(yeu_cau);
        bo.dong_bo();
        bo
    }

    /// Đặt việc gọi thêm sau mỗi lần một kết quả liệt kê về tới giao diện.
    pub fn dat_khi_tai_xong(&self, viec: Rc<dyn Fn()>) {
        *self.khi_tai_xong.borrow_mut() = Some(viec);
    }

    /// Sửa trạng thái trong một lần mượn ghi ngắn.
    pub fn sua<R>(&self, viec: impl FnOnce(&mut TrangThai) -> R) -> R {
        viec(&mut self.trang_thai.borrow_mut())
    }

    // ----- Luồng nền -----

    /// Chạy một yêu cầu liệt kê ở luồng nền; kết quả quay về luồng giao diện.
    pub fn chay(&self, yeu_cau: YeuCauLietKe) {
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
        dat_neu_khac(&self.loi_tat_gd, ds);
    }

    /// Đặt thư mục ghim của ngăn điều hướng (chỉ dựng lại khi đổi).
    fn dat_ghim(&self, ghim: Vec<LoiTat>) {
        let cu = self.ghim.borrow().iter().map(|l| (l.ten.clone(), l.duong_dan.clone())).collect::<Vec<_>>();
        let moi = ghim.iter().map(|l| (l.ten.clone(), l.duong_dan.clone())).collect::<Vec<_>>();
        if cu == moi && self.loi_tat_gd.row_count() > 0 {
            return;
        }
        let ds = dung_loi_tat(&ghim, self.cho_mo_tep);
        *self.ghim.borrow_mut() = ghim;
        dat_neu_khac(&self.loi_tat_gd, ds);
    }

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
        let g = |p: &Path| p.to_string_lossy().trim_end_matches('\\').to_lowercase();
        let da_ghim = muc.phu.as_ref().is_some_and(|p| p.ghim) || self.ghim.borrow().iter().any(|l| g(&l.duong_dan) == g(&duong));
        Some((duong, da_ghim))
    }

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
            let _ = slint::invoke_from_event_loop(move || {
                let Some(bo) = BO.with(|o| o.borrow().clone()) else { return };
                match kq {
                    Ok(()) => bo.bao(if da_ghim { loi::ngon_ngu::tr("Unpinned from Quick access.", "Đã bỏ ghim khỏi Truy cập nhanh.") } else { loi::ngon_ngu::tr("Pinned to Quick access.", "Đã ghim vào Truy cập nhanh.") }),
                    Err(loi) => bo.bao(&loi::trf!("Couldn't change Quick access: {loi}", "Không đổi được Truy cập nhanh: {loi}")),
                }
                bo.lam_moi_ghim();
                bo.tai_lai_trang_ao();
            });
        });
    }

    /// Tải lại các ngăn đang ở Trang chủ (tab đang hiện).
    pub fn tai_lai_trang_ao(&self) {
        for so in 0..2 {
            let yc = self.sua(|t| {
                let tab = t.tab_hien_mut();
                let ngan = &mut tab.ngan[so];
                (ngan.vi_tri_ao() == Some(ViTriAo::TrangChu)).then(|| ngan.tai_lai())
            });
            if let Some(yc) = yc {
                self.chay(yc);
            }
        }
        self.dong_bo();
    }

    /// Nhận kết quả liệt kê ở luồng giao diện.
    fn nhan(&self, ket_qua: KetQuaLietKe) {
        let (noi_nhan, tab_hien) = self.sua(|t| (t.nhan(ket_qua), t.vi_tri_tab()));
        if let Some((so_tab, so_ngan)) = noi_nhan {
            if so_tab == tab_hien {
                self.mo_hinh[so_ngan].dat_lai();
            }
            self.dong_bo();
        }
        // Mục vừa tạo mới đã hiện: chọn và vào đổi tên ngay.
        crate::lenh_tep::khi_tai_xong(self);
        let viec = self.khi_tai_xong.borrow().clone();
        if let Some(viec) = viec {
            viec();
        }
    }

    // ----- Đẩy trạng thái sang giao diện -----

    /// Báo cả hai danh sách đã đổi toàn bộ (đổi tab, đổi chỗ hai ngăn...).
    pub fn dat_lai_hang(&self) {
        self.mo_hinh[0].dat_lai();
        self.mo_hinh[1].dat_lai();
    }

    /// Báo danh sách của ngăn đang hoạt động đã đổi (lọc, sắp xếp).
    pub fn dat_lai_hang_hd(&self) {
        let so = self.trang_thai.borrow().tab_hien().hoat_dong;
        self.mo_hinh[so].dat_lai();
    }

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

    /// Chép trạng thái của lõi sang các thuộc tính mà giao diện đang vẽ.
    pub fn dong_bo(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        // Kiểu xem nhớ theo thư mục, mục ẩn: có thể sửa trạng thái nên làm trước khi mượn đọc.
        crate::xem_gd::truoc_dong_bo(self);
        let gd = ui.global::<GD>();
        let trang_thai = self.trang_thai.borrow();

        dat_neu_khac(&self.tab_gd, trang_thai.cac_tab().iter().map(|t| TabGD { tieu_de: t.tieu_de().into() }).collect());
        gd.set_tab_hien(trang_thai.vi_tri_tab() as i32);

        let tab = trang_thai.tab_hien();
        gd.set_chia_doi(tab.chia_doi);
        gd.set_ngan_hoat_dong(tab.hoat_dong as i32);
        gd.set_ngan_trai(ngan_gd(&tab.ngan[0], crate::xem_gd::so_cot(0)));
        gd.set_ngan_phai(ngan_gd(&tab.ngan[1], crate::xem_gd::so_cot(1)));

        let ngan = tab.ngan_hd();
        // Lệnh Cắt, Chép, Đổi tên, Xoá cần một mục đang chọn ở thư mục thường (không phải
        // kết quả tìm cả máy) đã liệt kê xong.
        let o_ket_qua_tim = tim_ca_may::dang_hien() && tab.hoat_dong == 0;
        gd.set_co_chon(!o_ket_qua_tim && !ngan.dang_tai() && ngan.so_chon() > 0 && ngan.vi_tri_ao().is_none());
        // Ghim / bỏ ghim (một thư mục thật đang chọn) và "Mở vị trí tệp" (mục ở nơi khác).
        let ghim = if o_ket_qua_tim { None } else { self.thu_muc_chon_da_ghim_cua(ngan) };
        gd.set_ghim_duoc(ghim.is_some());
        gd.set_da_ghim(ghim.is_some_and(|g| g.1));
        gd.set_mo_vi_tri_duoc(!o_ket_qua_tim && ngan.so_chon() == 1 && ngan.muc_chon().and_then(|m| m.phu.as_ref()).is_some_and(|p| !p.duong.as_os_str().is_empty()));
        gd.set_so_chon(if o_ket_qua_tim { 0 } else { ngan.so_chon() as i32 });
        gd.set_co_lui(ngan.co_the_lui());
        gd.set_co_toi(ngan.co_the_toi());
        gd.set_co_len(ngan.co_the_len());
        dat_neu_khac(&self.manh_gd, manh_dia_chi(ngan.duong_dan(), 3));

        // Tìm cả máy: kết quả chiếm ngăn trái khi ô tìm có chữ.
        let tim_bat = tim_ca_may::bat();
        let hien_tim = tim_ca_may::dang_hien();
        gd.set_tim_ca_may(tim_bat);
        gd.set_dang_hien_tim(hien_tim);
        if hien_tim {
            gd.set_ngan_tim(tim_ca_may::ngan_gd());
        }
        let xem_tim = if hien_tim && tab.hoat_dong == 0 { tim_ca_may::xem_truoc() } else { None };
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
            None => xem_truoc(ngan),
        });

        // Ô địa chỉ và ô tìm là nơi người dùng gõ: chỉ ghi khi lõi thật sự đổi.
        let dia_chi = match ngan.vi_tri_ao() {
            Some(vt) => vt.ten().to_string(),
            None => ngan.duong_dan().to_string_lossy().into_owned(),
        };
        if *self.dia_chi_cu.borrow() != dia_chi {
            gd.set_dia_chi(dia_chi.as_str().into());
            *self.dia_chi_cu.borrow_mut() = dia_chi;
        }
        let o_tim = tim_ca_may::truy_van().unwrap_or_else(|| ngan.loc().to_string());
        if gd.get_loc().as_str() != o_tim {
            gd.set_loc(o_tim.into());
        }
        // Đường dẫn đủ của tab, nhóm đang chọn của bảng "Bộ lọc" (src/dieu_huong.rs).
        crate::dieu_huong::dong_bo(&ui, &trang_thai);
        // Bố cục, nhóm, cột, bước phím mũi tên, thư mục theo dõi (src/xem_gd.rs).
        crate::xem_gd::dong_bo(&gd, &trang_thai, hien_tim);
        // Kiểu "Hình lớn", "Biểu tượng vừa": nạp hình 96 khi thư mục đổi.
        hinh_xem::nap_luoi(&trang_thai);

        // Thanh trạng thái như File Explorer: "N mục", "M mục đã chọn  X MB"; việc
        // đang chạy thành viên thuốc riêng.
        let (mut doan, mut viec) = crate::xem_gd::dong_trang_thai(&trang_thai);
        if hien_tim && tab.hoat_dong == 0 {
            doan = tim_ca_may::dong_trang_thai();
        }
        if viec.is_empty() {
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

    /// Tắt thông báo đang hiện.
    pub fn tat_thong_bao(&self) {
        self.hen_gio_thong_bao.stop();
        if let Some(ui) = self.ui.upgrade() {
            let gd = ui.global::<GD>();
            gd.set_thong_bao(SharedString::new());
            gd.set_nut_thong_bao(SharedString::new());
        }
    }

    /// Đặt lại ô địa chỉ về đường dẫn đang mở (khi người dùng nhấn Esc).
    pub fn khoi_phuc_dia_chi(&self) {
        self.dia_chi_cu.borrow_mut().clear();
        self.dong_bo();
    }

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

    // ----- Thao tác dùng chung -----

    /// Điều hướng ngăn đang hoạt động: chạy yêu cầu liệt kê nếu có rồi đồng bộ.
    pub fn dieu_huong(&self, viec: impl FnOnce(&mut Ngan) -> Option<YeuCauLietKe>) {
        if let Some(yeu_cau) = self.sua(|t| viec(t.ngan_hd_mut())) {
            self.chay(yeu_cau);
        }
        self.dong_bo();
    }

    /// Xử lý kết quả của việc mở một hàng.
    pub fn xu_ly_mo(&self, hanh_dong: HanhDongMo) {
        match hanh_dong {
            HanhDongMo::VaoThuMuc(yeu_cau) => self.chay(yeu_cau),
            HanhDongMo::MoTep(tep) if self.cho_mo_tep => {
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

    /// Đổi nơi mở của tab mới (cài đặt "Mở ứng dụng tại").
    pub fn dat_thu_muc_tab_moi(&self, duong: PathBuf) {
        *self.thu_muc_tab_moi.borrow_mut() = duong;
    }
}
