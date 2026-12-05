//! Một ngăn danh sách: thư mục đang mở, lịch sử, các mục, bộ lọc, sắp xếp,
//! hàng đang chọn. Ngăn không tự đọc đĩa: nó phát ra `YeuCauLietKe`, bên gọi
//! chạy yêu cầu (thường ở luồng nền) rồi trả `KetQuaLietKe` về qua `nhan`.

use crate::lich_su::LichSu;
use crate::liet_ke::{KetQuaLietKe, LoTim, YeuCauLietKe, YeuCauTim};
use crate::muc::MucTep;
use crate::sap_xep::{sap_xep, Cot, SapXep};
use crate::vi_tri_ao::{self, ViTriAo};
use crate::xem::{self, NhomTheo, XemThuMuc};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Số kết quả tìm tối đa giữ để hiện (tổng số khớp vẫn được đếm đủ).
pub const GIOI_HAN_KET_QUA: usize = 5_000;

/// Việc cần làm khi người dùng mở (nháy đúp, Enter) một hàng.
#[derive(Debug)]
pub enum HanhDongMo {
    /// Là thư mục: ngăn đã chuyển vào, hãy chạy yêu cầu liệt kê này.
    VaoThuMuc(YeuCauLietKe),
    /// Là tệp: mở bằng ứng dụng mặc định của hệ điều hành.
    MoTep(PathBuf),
    /// Không có gì để mở (chưa chọn, đang tải).
    KhongCo,
}

/// Trạng thái tìm trong thư mục (ô tìm ở chế độ "Thư mục"): kết quả thay chỗ
/// danh sách của thư mục trong lúc ô tìm có chữ.
#[derive(Debug)]
struct TimNgan {
    /// Danh sách của thư mục trước khi tìm, để hiện lại ngay khi xoá ô tìm.
    muc_goc: Vec<MucTep>,
    /// `muc_goc` là danh sách đã liệt kê xong (không lỗi): lọc được mục cấp đầu từ nó.
    co_goc: bool,
    dang_tim: bool,
    /// Số mục ngay trong thư mục khớp (đã lọc từ danh sách sẵn có).
    so_cap_dau: usize,
    /// Tổng số mục khớp nguồn tìm đã thấy (không kể `so_cap_dau`).
    tong_nguon: usize,
    nguon: &'static str,
    /// Tìm lại (sau một lệnh tệp): đợt đầu thay hẳn danh sách thay vì nối thêm,
    /// để danh sách không chớp trống.
    thay_lo_dau: bool,
}

/// Một nhóm đang hiện (khi bật "Nhóm theo"): tên, số mục (sau lọc), đang
/// thu gọn không, vị trí mục đầu của nhóm trong danh sách hiện.
#[derive(Debug, Clone, PartialEq)]
pub struct NhomHien {
    pub nhan: String,
    pub so: usize,
    pub dong: bool,
    /// Chỉ số (theo `hien`) của mục đầu nhóm; nhóm thu gọn thì là chỗ nó sẽ đứng.
    pub dau: usize,
}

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
    /// Mọi mục của thư mục (hoặc kết quả tìm), đã sắp xếp.
    muc: Vec<MucTep>,
    /// Chỉ số (vào `muc`) của các mục đang hiện sau khi lọc.
    hien: Vec<u32>,
    sap_xep: SapXep,
    loc: String,
    /// Hàng đang trỏ (con trỏ bàn phím, mục xem trước, mục đổi tên), tính theo `hien`.
    chon: Option<usize>,
    /// Vùng chọn: khoá (`MucTep::khoa_chon`) các mục đang chọn (giữ được khi
    /// sắp xếp, lọc, tải lại). Chỉ gồm mục đang hiện; lọc mất mục nào thì mục
    /// đó tự bỏ chọn.
    vung_chon: HashSet<String>,
    /// Hàng neo cho Shift (bấm hoặc mũi tên): vùng chọn là đoạn từ neo tới hàng trỏ.
    neo: Option<usize>,
    /// Khoá mục sẽ được chọn khi lần liệt kê đang chờ trả về (dùng khi lên
    /// thư mục cha: chọn sẵn thư mục vừa rời).
    cho_chon: Option<String>,
    loi: Option<String>,
    dang_tai: bool,
    da_yeu_cau: bool,
    ms: Option<f64>,
    the_he: u64,
    hien_muc_an: bool,
    tim: Option<TimNgan>,
    /// Bố cục (`xem::kieu`), do giao diện đặt theo kiểu xem của thư mục.
    kieu: u8,
    nhom: NhomTheo,
    /// Tên các nhóm người dùng đã thu gọn (bỏ khi sang thư mục khác).
    nhom_dong: HashSet<String>,
    cac_nhom: Vec<NhomHien>,
    /// Tiêu chí sắp xếp của lần liệt kê đang chờ (kết quả về đã sắp theo nó).
    sap_xep_yc: SapXep,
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
            tim: None,
            kieu: xem::kieu::CHI_TIET,
            nhom: NhomTheo::Khong,
            nhom_dong: HashSet::new(),
            cac_nhom: Vec::new(),
            sap_xep_yc: SapXep::default(),
        }
    }

    /// Ngăn mới giữ nguyên dãy lùi / tới của `lich_su` (Nhân đôi tab).
    pub fn moi_voi_lich_su(ma: u64, lich_su: LichSu) -> Self {
        Ngan { lich_su, ..Ngan::moi(ma, PathBuf::new()) }
    }

    /// Lịch sử lùi / tới của ngăn.
    pub fn lich_su(&self) -> &LichSu {
        &self.lich_su
    }

    // ----- Đọc trạng thái -----

    pub fn ma(&self) -> u64 {
        self.ma
    }
    pub fn duong_dan(&self) -> &Path {
        self.lich_su.hien_tai()
    }
    /// Ngăn đang ở Trang chủ hay Máy này.
    pub fn vi_tri_ao(&self) -> Option<ViTriAo> {
        vi_tri_ao::cua(self.duong_dan())
    }
    /// Tên thư mục đang mở; với gốc ổ đĩa thì là chính đường dẫn ("C:\").
    pub fn tieu_de(&self) -> String {
        if let Some(ao) = self.vi_tri_ao() {
            return ao.ten().to_string();
        }
        let duong = self.duong_dan();
        match duong.file_name() {
            Some(ten) => ten.to_string_lossy().into_owned(),
            None => duong.to_string_lossy().into_owned(),
        }
    }
    /// Tên thư mục cha để hiện mờ trước tên ở đầu ngăn; trống nếu đang ở gốc.
    pub fn ten_cha(&self) -> String {
        if self.vi_tri_ao().is_some() {
            return String::new();
        }
        let Some(cha) = self.duong_dan().parent() else { return String::new() };
        match cha.file_name() {
            Some(ten) => ten.to_string_lossy().into_owned(),
            None => cha.to_string_lossy().trim_end_matches('\\').to_string(),
        }
    }
    /// Các mảnh cuối của đường dẫn để hiện ở ô địa chỉ khi không gõ, ví dụ
    /// ["…", "Dự án", "Bản vẽ"]. Nhiều hơn `toi_da` mảnh thì thay phần đầu
    /// bằng dấu ba chấm.
    pub fn manh_duong_dan(&self, toi_da: usize) -> Vec<String> {
        if let Some(ao) = self.vi_tri_ao() {
            return vec![ao.ten().to_string()];
        }
        let tat_ca: Vec<String> = self
            .duong_dan()
            .components()
            .filter_map(|m| match m {
                std::path::Component::Prefix(o) => Some(o.as_os_str().to_string_lossy().into_owned()),
                std::path::Component::Normal(ten) => Some(ten.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect();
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
    /// Thời gian liệt kê cộng sắp xếp của lần gần nhất, mili giây.
    pub fn ms(&self) -> Option<f64> {
        self.ms
    }
    /// Ngăn đang hiện kết quả tìm trong thư mục (ô tìm có chữ, chế độ "Thư mục").
    pub fn dang_o_tim(&self) -> bool {
        self.tim.is_some()
    }
    /// Nguồn tìm còn đang chạy.
    pub fn dang_tim(&self) -> bool {
        self.tim.as_ref().is_some_and(|t| t.dang_tim)
    }
    /// Tổng số mục khớp đã thấy (kể cả phần quá trần không hiện).
    pub fn tong_ket_qua(&self) -> usize {
        self.tim.as_ref().map_or(0, |t| t.so_cap_dau + t.tong_nguon)
    }
    /// Nguồn tìm đã dùng ("chỉ mục nhanh", "chỉ mục", "duyệt thư mục"); trống khi chưa có.
    pub fn nguon_tim(&self) -> &'static str {
        self.tim.as_ref().map_or("", |t| t.nguon)
    }
    /// Số mục đang hiện (sau khi lọc).
    pub fn so_hien(&self) -> usize {
        self.hien.len()
    }
    /// Tổng số mục có thể hiện khi không lọc theo tên.
    pub fn so_tat_ca(&self) -> usize {
        self.muc.iter().filter(|m| self.duoc_hien(m)).count()
    }
    /// Mục ẩn chỉ hiện khi bật "Mục ẩn"; tệp hệ thống được bảo vệ (ẩn + hệ
    /// thống) luôn giấu, như mặc định của File Explorer.
    fn duoc_hien(&self, m: &MucTep) -> bool {
        !m.an || (self.hien_muc_an && !m.la_he_thong_an())
    }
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
    /// Bật / tắt hiện mục ẩn (View ▸ Show ▸ Hidden items). Giữ vùng chọn theo tên.
    pub fn dat_hien_an(&mut self, bat: bool) {
        if self.hien_muc_an == bat {
            return;
        }
        self.hien_muc_an = bat;
        let ten_tro = self.ten_tro();
        self.dung_lai_hien(ten_tro);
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
    /// Các nhóm đang hiện (rỗng khi không nhóm).
    pub fn cac_nhom(&self) -> &[NhomHien] {
        &self.cac_nhom
    }
    /// Thu gọn / mở một nhóm. Mục của nhóm thu gọn rời vùng chọn.
    pub fn bat_tat_nhom(&mut self, i: usize) {
        let Some(n) = self.cac_nhom.get(i) else { return };
        if !self.nhom_dong.remove(&n.nhan) {
            self.nhom_dong.insert(n.nhan.clone());
        }
        let ten_tro = self.ten_tro();
        self.dung_lai_hien(ten_tro);
    }
    /// Kiểu xem hiện tại (để nhớ theo thư mục).
    pub fn xem(&self) -> XemThuMuc {
        XemThuMuc { kieu: self.kieu, sap_xep: self.sap_xep, nhom: self.nhom }
    }
    /// Áp kiểu xem của thư mục (nhớ từ lần trước, hoặc mặc định): sắp lại
    /// ngay trên dữ liệu đang có. Trang chủ, Máy này giữ thứ tự riêng.
    pub fn ap_xem(&mut self, x: XemThuMuc) {
        self.dat_kieu_xem(x.kieu);
        if self.vi_tri_ao().is_some() {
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
    /// Hàng đang trỏ (có thể không nằm trong vùng chọn sau Ctrl+bấm bỏ chọn).
    pub fn chon(&self) -> Option<usize> {
        self.chon
    }
    pub fn muc_hien(&self, hang: usize) -> Option<&MucTep> {
        self.hien.get(hang).map(|i| &self.muc[*i as usize])
    }
    /// Mục đang trỏ, nếu nó nằm trong vùng chọn.
    pub fn muc_chon(&self) -> Option<&MucTep> {
        self.chon.filter(|h| self.dang_chon(*h)).and_then(|hang| self.muc_hien(hang))
    }
    /// Số mục đang chọn.
    pub fn so_chon(&self) -> usize {
        self.vung_chon.len()
    }
    /// Hàng này có nằm trong vùng chọn không.
    pub fn dang_chon(&self, hang: usize) -> bool {
        !self.vung_chon.is_empty() && self.muc_hien(hang).is_some_and(|m| self.vung_chon.contains(m.khoa_chon().as_ref()))
    }
    /// Các hàng đang chọn, theo thứ tự đang hiện.
    pub fn cac_hang_chon(&self) -> Vec<usize> {
        if self.vung_chon.is_empty() {
            return Vec::new();
        }
        (0..self.hien.len()).filter(|h| self.dang_chon(*h)).collect()
    }
    /// Các mục đang chọn, theo thứ tự đang hiện.
    pub fn cac_muc_chon(&self) -> Vec<&MucTep> {
        self.cac_hang_chon().into_iter().filter_map(|h| self.muc_hien(h)).collect()
    }
    /// Đường dẫn đầy đủ của một mục của ngăn (kết quả tìm, mục của trang ảo
    /// có đường dẫn riêng). Rỗng: mục chỉ để hiện.
    pub fn duong_muc(&self, muc: &MucTep) -> PathBuf {
        match &muc.phu {
            Some(p) => p.duong.clone(),
            None => self.duong_dan().join(&muc.ten),
        }
    }
    /// Thư mục chứa một mục của ngăn.
    pub fn thu_muc_cua(&self, muc: &MucTep) -> PathBuf {
        match &muc.phu {
            Some(p) => p.duong.parent().map(Path::to_path_buf).unwrap_or_default(),
            None => self.duong_dan().to_path_buf(),
        }
    }
    /// Danh sách đang hiện là danh sách thật của thư mục đang mở (không phải
    /// kết quả tìm, không phải trang ảo): tạo mới, dán, quy tắc làm được.
    pub fn la_thu_muc_that(&self) -> bool {
        self.tim.is_none() && self.vi_tri_ao().is_none()
    }

    // ----- Điều hướng (mỗi hàm trả về yêu cầu liệt kê cần chạy) -----

    /// Tải lại thư mục đang mở; đang tìm thì tìm lại (kết quả cũ giữ tới đợt đầu).
    pub fn tai_lai(&mut self) -> YeuCauLietKe {
        self.the_he += 1;
        self.da_yeu_cau = true;
        self.sap_xep_yc = self.sap_xep;
        let tim = match &mut self.tim {
            Some(t) => {
                t.dang_tim = true;
                t.thay_lo_dau = true;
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

    /// Sang thư mục mới: xoá bộ lọc, kết quả tìm và vùng chọn của thư mục cũ.
    fn doi_thu_muc(&mut self) -> YeuCauLietKe {
        self.nhom_dong.clear();
        self.loc.clear();
        self.tim = None;
        self.chon = None;
        self.neo = None;
        self.vung_chon.clear();
        self.cho_chon = None;
        self.tai_lai()
    }

    pub fn di_toi(&mut self, thu_muc: PathBuf) -> YeuCauLietKe {
        self.lich_su.ghe(thu_muc);
        self.doi_thu_muc()
    }

    /// Đi tới thư mục và chọn sẵn mục `ten` khi liệt kê xong (mở một kết quả
    /// tìm cả máy, "Mở vị trí tệp": tới thư mục chứa tệp, tệp được chọn).
    pub fn di_toi_chon(&mut self, thu_muc: PathBuf, ten: String) -> YeuCauLietKe {
        let yeu_cau = self.di_toi(thu_muc);
        self.cho_chon = Some(ten);
        yeu_cau
    }

    /// Đi tới đường dẫn người dùng gõ ở ô địa chỉ. Trả `None` nếu ô trống.
    pub fn di_toi_van_ban(&mut self, van_ban: &str) -> Option<YeuCauLietKe> {
        if let Some(ao) = vi_tri_ao::nhan_dien(van_ban) {
            return Some(self.di_toi(ao.duong()));
        }
        let duong = chuan_hoa_duong_dan(van_ban)?;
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

    pub fn lui(&mut self) -> Option<YeuCauLietKe> {
        self.lich_su.lui()?;
        Some(self.doi_thu_muc())
    }

    pub fn toi(&mut self) -> Option<YeuCauLietKe> {
        self.lich_su.toi()?;
        Some(self.doi_thu_muc())
    }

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
        let cha = self.duong_dan().parent()?.to_path_buf();
        let vua_roi = self.duong_dan().file_name().map(|t| t.to_string_lossy().into_owned());
        let yeu_cau = self.di_toi(cha);
        self.cho_chon = vua_roi;
        Some(yeu_cau)
    }

    /// Nhận kết quả liệt kê. Trả `false` nếu kết quả đã cũ (người dùng đã
    /// đi chỗ khác trong lúc chờ) và bị bỏ qua.
    pub fn nhan(&mut self, ket_qua: KetQuaLietKe) -> bool {
        if ket_qua.ma_ngan != self.ma || ket_qua.the_he != self.the_he || self.tim.is_some() {
            return false;
        }
        self.dang_tai = false;
        self.ms = Some(ket_qua.ms);
        // Chờ chọn một mục (vừa tạo, vừa đổi tên, lên thư mục cha): chỉ mục đó được chọn.
        let cho = self.cho_chon.take();
        if let Some(ten) = &cho {
            self.vung_chon = HashSet::from([ten.clone()]);
        }
        let ten_chon = cho.or_else(|| self.ten_tro());
        match ket_qua.ket_qua {
            Ok(mut muc) => {
                // Kiểu xem của thư mục đổi cách sắp sau khi đã gửi yêu cầu: sắp lại.
                if self.sap_xep != self.sap_xep_yc && self.vi_tri_ao().is_none() {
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
        self.dung_lai_hien(ten_chon);
        true
    }

    // ----- Tìm trong thư mục -----

    /// Ô tìm (chế độ "Thư mục") đổi chữ. Có chữ: tìm trong thư mục đang mở và
    /// mọi thư mục con; mục ngay trong thư mục hiện ngay (lọc từ danh sách
    /// sẵn có), mục sâu hơn về sau theo từng đợt (trả yêu cầu tìm cần chạy).
    /// Xoá hết chữ: về lại danh sách của thư mục (trả yêu cầu liệt kê lại).
    /// Ở Trang chủ, Máy này: chỉ lọc danh sách đang hiện.
    pub fn dat_tim(&mut self, van_ban: &str) -> Option<YeuCauLietKe> {
        if self.vi_tri_ao().is_some() {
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
        // Danh sách thật của thư mục (giữ lại để hiện ngay khi xoá ô tìm).
        let (muc_goc, co_ds) = match self.tim.take() {
            Some(t) => (t.muc_goc, t.co_goc),
            None => (std::mem::take(&mut self.muc), !self.dang_tai && self.loi.is_none()),
        };
        // Câu tìm có thể kèm bộ lọc (ext:, kind:, size:, date:...; truy_van.rs).
        let tv = crate::truy_van::TruyVan::phan_tich(truy_van);
        self.muc = if co_ds { muc_goc.iter().filter(|m| tv.khop(m)).cloned().collect() } else { Vec::new() };
        let so_cap_dau = self.muc.iter().filter(|m| self.duoc_hien(m)).count();
        self.loc = van_ban.to_string();
        self.the_he += 1;
        self.dang_tai = false;
        self.loi = None;
        self.tim = Some(TimNgan { muc_goc, co_goc: co_ds, dang_tim: true, so_cap_dau, tong_nguon: 0, nguon: "", thay_lo_dau: false });
        self.dung_lai_hien(ten_tro);
        Some(YeuCauLietKe {
            ma_ngan: self.ma,
            the_he: self.the_he,
            duong_dan: self.duong_dan().to_path_buf(),
            sap_xep: self.sap_xep,
            tim: Some(YeuCauTim { truy_van: truy_van.to_string(), bo_cap_dau: co_ds, hien_an: self.hien_muc_an }),
        })
    }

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
        let con_cho = GIOI_HAN_KET_QUA.saturating_sub(self.muc.len());
        self.muc.extend(lo.muc.into_iter().take(con_cho));
        sap_xep(&mut self.muc, self.sap_xep);
        self.dung_lai_hien(ten_tro);
        true
    }

    // ----- Lọc, sắp xếp, chọn -----

    /// Khoá mục đang trỏ (dù có trong vùng chọn hay không).
    fn ten_tro(&self) -> Option<String> {
        self.chon.and_then(|h| self.muc_hien(h)).map(|m| m.khoa_chon().into_owned())
    }

    /// Dựng lại danh sách hiện theo bộ lọc; giữ hàng trỏ theo khoá nếu còn, bỏ
    /// khỏi vùng chọn các mục không còn hiện (để lệnh tệp không bao giờ đụng
    /// mục người dùng không thấy). Neo theo hàng trỏ.
    fn dung_lai_hien(&mut self, ten_tro: Option<String>) {
        let tv = crate::truy_van::TruyVan::phan_tich(self.loc.trim());
        self.hien = self
            .muc
            .iter()
            .enumerate()
            .filter(|(_, m)| self.duoc_hien(m) && tv.khop(m))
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

    /// Nhóm theo: xếp `hien` theo nhóm (trong nhóm giữ thứ tự sắp xếp), ghi
    /// các nhóm, bỏ khỏi `hien` mục của nhóm đang thu gọn. Trang ảo không nhóm.
    fn chia_nhom(&mut self) {
        self.cac_nhom.clear();
        if self.nhom == NhomTheo::Khong || self.vi_tri_ao().is_some() || self.hien.is_empty() {
            return;
        }
        let ngay_cua = |giay: i64| crate::he_thong::gio_dia_phuong(giay).map(|(y, m, d, _, _)| (y as i32, m as u32, d as u32));
        let bay_gio = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let hom_nay = ngay_cua(bay_gio).unwrap_or((1970, 1, 1));
        let mut co_khoa: Vec<((u32, String), u32)> =
            self.hien.iter().map(|&i| (xem::khoa_nhom(&self.muc[i as usize], self.nhom, hom_nay, &ngay_cua), i)).collect();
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

    /// Đặt chuỗi lọc theo tên (không phân biệt hoa thường và dấu, nhiều từ thì đủ mọi từ).
    pub fn dat_loc(&mut self, van_ban: &str) {
        if self.loc == van_ban {
            return;
        }
        let ten_tro = self.ten_tro();
        self.loc = van_ban.to_string();
        self.dung_lai_hien(ten_tro);
    }

    /// Bấm tiêu đề cột: sắp xếp lại ngay trên dữ liệu đang có. Trang ảo giữ
    /// thứ tự của Windows (ghim, mới dùng gần nhất).
    pub fn bam_cot(&mut self, cot: Cot) {
        if self.vi_tri_ao().is_some() {
            return;
        }
        let ten_tro = self.ten_tro();
        self.sap_xep = self.sap_xep.bam_cot(cot);
        sap_xep(&mut self.muc, self.sap_xep);
        self.dung_lai_hien(ten_tro);
    }

    /// Đặt thẳng tiêu chí sắp xếp (bảng chọn "Sắp xếp"): sắp lại ngay, giữ vùng chọn theo tên.
    pub fn dat_sap_xep(&mut self, sx: SapXep) {
        if self.sap_xep == sx || self.vi_tri_ao().is_some() {
            return;
        }
        let ten_tro = self.ten_tro();
        self.sap_xep = sx;
        sap_xep(&mut self.muc, self.sap_xep);
        self.dung_lai_hien(ten_tro);
    }

    /// Chọn mục có khoá `ten` khi lần liệt kê kế tiếp về (sau khi tạo, đổi tên, dán...).
    pub fn chon_khi_tai_xong(&mut self, ten: String) {
        self.cho_chon = Some(ten);
    }

    /// Hàng (theo danh sách đang hiện) của mục có khoá `ten` (tên, hoặc đường
    /// dẫn đầy đủ với kết quả tìm ở thư mục con), nếu có.
    pub fn hang_cua(&self, ten: &str) -> Option<usize> {
        self.hien.iter().position(|i| self.muc[*i as usize].khoa_chon() == ten)
    }

    /// Chọn đúng một hàng (bỏ các mục khác); chỉ số ngoài phạm vi thì bỏ chọn hết.
    pub fn dat_chon(&mut self, hang: Option<usize>) {
        self.chon = hang.filter(|h| *h < self.hien.len());
        self.neo = self.chon;
        self.vung_chon.clear();
        if let Some(k) = self.chon.and_then(|h| self.muc_hien(h)).map(|m| m.khoa_chon().into_owned()) {
            self.vung_chon.insert(k);
        }
    }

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

    /// Thêm các hàng từ `a` tới `b` (hai đầu, theo bất kỳ chiều nào) vào vùng chọn.
    fn them_doan(&mut self, a: usize, b: usize) {
        let (dau, cuoi) = (a.min(b), a.max(b));
        for h in dau..=cuoi {
            if let Some(i) = self.hien.get(h) {
                self.vung_chon.insert(self.muc[*i as usize].khoa_chon().into_owned());
            }
        }
    }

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

    /// Bỏ chọn hết (See more ▸ Select none). Hàng trỏ giữ nguyên.
    pub fn bo_chon_het(&mut self) {
        self.vung_chon.clear();
    }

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

    /// Ctrl+Space: thêm / bỏ hàng đang trỏ khỏi vùng chọn (không đụng mục khác).
    pub fn dao_chon_tro(&mut self) {
        match self.chon {
            Some(h) => self.bam_chon(h, true, false),
            None if !self.hien.is_empty() => self.dat_chon(Some(0)),
            None => {}
        }
    }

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

    /// Hàng đích khi dời con trỏ `buoc` hàng (âm là lên).
    fn dich(&self, buoc: isize) -> Option<usize> {
        if self.hien.is_empty() {
            return None;
        }
        let cuoi = self.hien.len() as isize - 1;
        // Chưa trỏ hàng nào: đi xuống thì tính từ trước hàng đầu, đi lên thì
        // tính từ sau hàng cuối (nên Xuống ra hàng đầu, End ra hàng cuối).
        let tu = match self.chon {
            Some(hang) => hang as isize,
            None if buoc < 0 => cuoi + 1,
            None => -1,
        };
        Some(tu.saturating_add(buoc).clamp(0, cuoi) as usize)
    }

    /// Dời hàng chọn bằng bàn phím: `buoc` âm là lên, dương là xuống. Chỉ còn hàng mới được chọn.
    pub fn doi_chon(&mut self, buoc: isize) {
        if let Some(h) = self.dich(buoc) {
            self.dat_chon(Some(h));
        }
    }

    /// Shift + phím di chuyển: dời con trỏ, vùng chọn là đoạn từ neo tới con trỏ.
    pub fn doi_chon_mo_rong(&mut self, buoc: isize) {
        let Some(h) = self.dich(buoc) else { return };
        let neo = self.neo.or(self.chon).unwrap_or(h);
        self.vung_chon.clear();
        self.them_doan(neo, h);
        self.chon = Some(h);
        self.neo = Some(neo);
    }

    /// Mở một hàng: thư mục thì vào, tệp thì trả đường dẫn để bên gọi mở.
    pub fn mo(&mut self, hang: usize) -> HanhDongMo {
        if self.dang_tai {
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

    /// Mở hàng đang trỏ (nếu nó đang được chọn).
    pub fn mo_chon(&mut self) -> HanhDongMo {
        match self.chon.filter(|h| self.dang_chon(*h)) {
            Some(hang) => self.mo(hang),
            None => HanhDongMo::KhongCo,
        }
    }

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
        ngan.bam_cot(Cot::Ten); // đảo chiều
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
        // Đang tải thì không mở gì thêm.
        assert!(matches!(ngan.mo(0), HanhDongMo::KhongCo));
        let yc = ngan.lui().unwrap();
        assert_eq!(yc.duong_dan, PathBuf::from(r"X:\goc"));
        assert!(ngan.co_the_toi());
        let yc = ngan.len().unwrap();
        assert_eq!(yc.duong_dan, PathBuf::from(r"X:\"));
        // Gốc ổ đĩa: lên được nữa, tới Máy này (như File Explorer).
        assert!(ngan.co_the_len());
        assert_eq!(ngan.tieu_de(), r"X:\");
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
        // Thứ tự hiện: Hợp đồng, Báo cáo tiến độ.docx, bao_cao_T10.docx, Mặt bằng.dwg.
        let mut ngan = ngan_mau();
        ngan.bam_chon(1, false, false);
        assert_eq!(ngan.so_chon(), 1);
        // Ctrl+bấm thêm, Ctrl+bấm lần nữa thì bỏ.
        ngan.bam_chon(3, true, false);
        assert_eq!(ten_chon(&ngan), ["Báo cáo tiến độ.docx", "Mặt bằng.dwg"]);
        ngan.bam_chon(1, true, false);
        assert_eq!(ten_chon(&ngan), ["Mặt bằng.dwg"]);
        // Hàng trỏ vừa bị bỏ chọn: không còn "mục chọn" để mở hay đổi tên.
        assert!(ngan.muc_chon().is_none());
        // Shift+bấm: đoạn từ neo (hàng 1) tới hàng 3, thay vùng cũ.
        ngan.bam_chon(3, false, true);
        assert_eq!(ngan.cac_hang_chon(), [1, 2, 3]);
        // Bấm thường: còn một.
        ngan.bam_chon(0, false, false);
        assert_eq!(ngan.cac_hang_chon(), [0]);
        // Shift + mũi tên: mở rộng từ neo, lùi lại thì thu.
        ngan.doi_chon_mo_rong(1);
        ngan.doi_chon_mo_rong(1);
        assert_eq!(ngan.cac_hang_chon(), [0, 1, 2]);
        ngan.doi_chon_mo_rong(-1);
        assert_eq!(ngan.cac_hang_chon(), [0, 1]);
        assert_eq!(ngan.muc_chon().unwrap().ten, "Báo cáo tiến độ.docx");
        // Mũi tên thường: về một mục.
        ngan.doi_chon(1);
        assert_eq!(ngan.cac_hang_chon(), [2]);
        // Ctrl+A rồi sắp xếp lại: vẫn đủ bốn mục; lọc thì bỏ chọn mục bị ẩn.
        ngan.chon_het();
        assert_eq!(ngan.so_chon(), 4);
        ngan.bam_cot(Cot::Ten);
        assert_eq!(ngan.so_chon(), 4);
        ngan.dat_loc("bao");
        assert_eq!(ngan.so_chon(), 2);
        ngan.dat_loc("");
        assert_eq!(ngan.so_chon(), 2, "mục đã bị bỏ chọn khi ẩn thì không tự chọn lại");
        // Tải lại thư mục: vùng chọn giữ theo tên.
        let yc = ngan.tai_lai();
        assert!(ngan.nhan(ket_qua(&yc, &[("Hợp đồng", true), ("Báo cáo tiến độ.docx", false), ("bao_cao_T10.docx", false), ("Mới.txt", false)])));
        assert_eq!(ngan.so_chon(), 2);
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
        // Mục ngay trong thư mục hiện ngay; yêu cầu tìm bỏ qua cấp đầu.
        let yc = ngan.dat_tim("BÁO cáo").expect("có chữ thì phải tìm");
        let tim = yc.tim.clone().unwrap();
        assert_eq!((tim.truy_van.as_str(), tim.bo_cap_dau), ("BÁO cáo", true));
        assert!(ngan.dang_o_tim() && ngan.dang_tim() && !ngan.dang_tai());
        assert_eq!(ngan.so_hien(), 2, "Báo cáo tiến độ.docx, bao_cao_T10.docx");
        // Hai đợt từ nguồn tìm: trùng tên ở hai thư mục con vẫn là hai mục.
        assert!(ngan.nhan_lo(lo(&yc, &[(r"X:\goc\a\bao cao.txt", false), (r"X:\goc\b\bao cao.txt", false)], 2, false)));
        assert!(ngan.nhan_lo(lo(&yc, &[(r"X:\goc\a\c\Báo cáo cũ", true)], 3, true)));
        assert!(!ngan.dang_tim());
        assert_eq!(ngan.so_hien(), 5);
        assert_eq!(ngan.tong_ket_qua(), 5);
        // Chọn theo đường dẫn đầy đủ: hai mục trùng tên chọn riêng được.
        let h = ngan.hang_cua(r"X:\goc\b\bao cao.txt").unwrap();
        ngan.bam_chon(h, false, false);
        assert_eq!(ngan.so_chon(), 1);
        assert_eq!(ngan.duong_muc(ngan.muc_chon().unwrap()), PathBuf::from(r"X:\goc\b\bao cao.txt"));
        assert_eq!(ngan.thu_muc_cua(ngan.muc_chon().unwrap()), PathBuf::from(r"X:\goc\b"));
        // Mục cấp đầu vẫn ghép đường dẫn từ thư mục đang mở.
        let h0 = ngan.hang_cua("bao_cao_T10.docx").unwrap();
        assert_eq!(ngan.duong_muc(ngan.muc_hien(h0).unwrap()), PathBuf::from(r"X:\goc\bao_cao_T10.docx"));
        // Mở tệp kết quả: mở bằng ứng dụng, không rời kết quả tìm.
        assert!(matches!(ngan.mo(h), HanhDongMo::MoTep(d) if d == PathBuf::from(r"X:\goc\b\bao cao.txt")));
        assert!(ngan.dang_o_tim());
        // Đợt của câu cũ bị bỏ sau khi đổi câu.
        let cu = yc.clone();
        let yc2 = ngan.dat_tim("mặt").unwrap();
        assert!(!ngan.nhan_lo(lo(&cu, &[(r"X:\goc\a\cu.txt", false)], 1, true)));
        assert_eq!(ngan.so_hien(), 1);
        assert!(ngan.nhan_lo(lo(&yc2, &[], 0, true)));
        // Tải lại (sau lệnh tệp) khi đang tìm: tìm lại, đợt đầu thay hẳn danh sách.
        let yc3 = ngan.tai_lai();
        assert!(yc3.tim.as_ref().is_some_and(|t| !t.bo_cap_dau));
        assert_eq!(ngan.so_hien(), 1, "giữ kết quả cũ tới đợt đầu");
        assert!(ngan.nhan_lo(lo(&yc3, &[(r"X:\goc\Mặt bằng.dwg", false), (r"X:\goc\a\mat.txt", false)], 2, true)));
        assert_eq!(ngan.so_hien(), 2);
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
        // Rời thư mục: hết tìm, đợt về muộn bị bỏ.
        ngan.di_toi(PathBuf::from(r"X:\khac"));
        assert!(!ngan.dang_o_tim() && ngan.loc().is_empty());
        assert!(!ngan.nhan_lo(lo(&yc, &[(r"X:\goc\zzz.txt", false)], 1, true)));
        // Tìm khi danh sách chưa về: không lọc cấp đầu được, nguồn tìm phải trả cả cấp đầu.
        let yc = ngan.dat_tim("a").unwrap();
        assert!(!yc.tim.unwrap().bo_cap_dau);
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
    fn trang_chu_may_nay_lui_toi_len() {
        crate::ngon_ngu::dat(crate::ngon_ngu::NgonNgu::Vi);
        let mut ngan = Ngan::moi(1, ViTriAo::TrangChu.duong());
        assert_eq!(ngan.tieu_de(), "Trang chủ");
        assert_eq!(ngan.manh_duong_dan(3), ["Trang chủ"]);
        assert!(!ngan.co_the_len() && ngan.len().is_none());
        assert_eq!(ngan.ten_cha(), "");
        // Gõ tên phân tích của Máy này ở ô địa chỉ.
        let yc = ngan.di_toi_van_ban("shell:::{20D04FE0-3AEA-1069-A2D8-08002B30309D}").unwrap();
        assert_eq!(vi_tri_ao::cua(&yc.duong_dan), Some(ViTriAo::MayNay));
        assert_eq!(ngan.tieu_de(), "Máy này");
        assert!(ngan.di_toi_van_ban("con").is_none(), "đường dẫn tương đối không có nghĩa ở trang ảo");
        // Mục của trang ảo có đường dẫn riêng: ổ đĩa là thư mục, mở thì vào.
        let o = MucTep::moi("Ổ đĩa (C:)".into(), true, false, 0, None).voi_duong(PathBuf::from(r"C:\"), String::new());
        assert!(ngan.nhan(KetQuaLietKe { ma_ngan: 1, the_he: yc.the_he, ket_qua: Ok(vec![o]), ms: 0.0 }));
        let HanhDongMo::VaoThuMuc(yc) = ngan.mo(0) else { panic!("ổ đĩa phải mở được") };
        assert_eq!(yc.duong_dan, PathBuf::from(r"C:\"));
        assert!(ngan.co_the_len());
        // Lên từ gốc ổ: Máy này, ổ vừa rời được chọn.
        let yc = ngan.len().unwrap();
        assert_eq!(vi_tri_ao::cua(&yc.duong_dan), Some(ViTriAo::MayNay));
        let o = MucTep::moi("Ổ đĩa (C:)".into(), true, false, 0, None).voi_duong(PathBuf::from(r"C:\"), String::new());
        assert!(ngan.nhan(KetQuaLietKe { ma_ngan: 1, the_he: yc.the_he, ket_qua: Ok(vec![o]), ms: 0.0 }));
        assert_eq!(ngan.muc_chon().unwrap().ten, "Ổ đĩa (C:)");
        // Lùi, tới đi qua cả trang ảo.
        assert_eq!(vi_tri_ao::cua(&ngan.lui().unwrap().duong_dan), None);
        assert_eq!(vi_tri_ao::cua(&ngan.lui().unwrap().duong_dan), Some(ViTriAo::MayNay));
        assert_eq!(vi_tri_ao::cua(&ngan.lui().unwrap().duong_dan), Some(ViTriAo::TrangChu));
        assert!(ngan.co_the_toi());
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
        // Mục ẩn hiện; tệp ẩn + hệ thống vẫn giấu. Vùng chọn giữ theo tên.
        assert_eq!((ngan.so_hien(), ngan.so_tat_ca()), (2, 2));
        assert_eq!(ngan.muc_chon().unwrap().ten, "a.txt");
        assert!(ngan.hang_cua("pagefile.sys").is_none());
        ngan.dat_hien_an(false);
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
        // Trong nhóm vẫn theo tên.
        assert_eq!(ngan.muc_hien(1).unwrap().ten, "a.pdf");
        assert_eq!(ngan.dong_hien(1).len(), 3 + 6);
        // Lưới 2 cột: nhóm PDF một dòng, nhóm TXT hai dòng.
        assert_eq!(
            ngan.dong_hien(2),
            [DongHien::Nhom(0), DongHien::Muc { dau: 0, so: 1 }, DongHien::Nhom(1), DongHien::Muc { dau: 1, so: 2 }, DongHien::Nhom(2), DongHien::Muc { dau: 3, so: 2 }, DongHien::Muc { dau: 5, so: 1 }]
        );
        assert_eq!(ngan.dong_cua_hang(5, 2), Some((6, 3)));
        // Chọn một mục PDF rồi thu gọn nhóm PDF: mục rời vùng chọn, đếm vẫn đủ.
        ngan.dat_chon(ngan.hang_cua("b.pdf"));
        ngan.bat_tat_nhom(1);
        assert!(ngan.cac_nhom()[1].dong);
        assert_eq!((ngan.so_hien(), ngan.so_sau_loc(), ngan.so_chon()), (4, 6, 0));
        assert_eq!(ngan.dong_hien(1).len(), 3 + 4);
        assert_eq!(ngan.dong_cua_hang(1, 1), Some((4, 3)), "c.txt đứng sau hai tiêu đề và một mục");
        // Mở lại; bỏ nhóm.
        ngan.bat_tat_nhom(1);
        assert_eq!(ngan.so_hien(), 6);
        ngan.dat_nhom(NhomTheo::Khong);
        assert!(ngan.cac_nhom().is_empty());
        assert_eq!(ngan.muc_hien(0).unwrap().ten, "Thư mục");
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
    fn ap_xem_thu_muc_va_lam_moi_ngam() {
        let mut ngan = ngan_mau();
        ngan.dat_chon(Some(2));
        let x = XemThuMuc { kieu: xem::kieu::LON, sap_xep: SapXep { cot: Cot::Ten, giam: true }, nhom: NhomTheo::Khong };
        ngan.ap_xem(x);
        assert_eq!(ngan.xem(), x);
        assert_eq!(ngan.muc_hien(1).unwrap().ten, "Mặt bằng.dwg");
        assert_eq!(ngan.muc_chon().unwrap().ten, "bao_cao_T10.docx");
        // Kiểu xem đổi sau khi gửi yêu cầu: kết quả về được sắp lại theo kiểu mới.
        let yc = ngan.di_toi(PathBuf::from(r"X:\b"));
        ngan.ap_xem(XemThuMuc::mac_dinh(xem::kieu::CHI_TIET));
        assert!(ngan.nhan(ket_qua(&yc, &[("z.txt", false), ("a.txt", false)])));
        assert_eq!(ngan.muc_hien(0).unwrap().ten, "a.txt");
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
