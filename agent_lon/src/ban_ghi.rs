//! Bản ghi của khung "terminal": dãy khối (lời người dùng, chữ trả lời chạy dần, công cụ kèm
//! kết quả, bị từ chối, lỗi, thông báo, chân lượt). Giao diện chỉ vẽ lại các khối đã đổi.
//!
//! Có trần: tối đa [`TOI_DA_KHOI`] khối (bỏ khối cũ nhất), mỗi khối chữ tối đa [`TRAN_CHU`]
//! byte, mỗi kết quả công cụ tối đa [`TRAN_KQ`] byte (phần sau bỏ, có ghi "đã cắt bớt").

use crate::noi_chay::{muc_can, MucQuyen};
use crate::su_kien::{KetThuc, SuKien};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

pub const TOI_DA_KHOI: usize = 400;
pub const TRAN_CHU: usize = 200 * 1024;
pub const TRAN_KQ: usize = 64 * 1024;
/// Kết quả công cụ khi thu gọn: bấy nhiêu dòng đầu.
pub const DONG_THU_GON: usize = 4;
/// Kết quả công cụ khi mở rộng: tối đa bấy nhiêu dòng (phần còn lại chép được).
pub const DONG_MO_RONG: usize = 400;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KieuKhoi {
    /// Lời người dùng gửi đi ("❯ ...").
    Nguoi = 0,
    /// Chữ trả lời (markdown).
    TraLoi = 1,
    /// Công cụ ("▶ Bash: lệnh") kèm kết quả thu gọn.
    CongCu = 2,
    /// Công cụ bị từ chối vì mức quyền.
    TuChoi = 3,
    /// Lỗi.
    Loi = 4,
    /// Thông báo của ứng dụng (đổi thư mục, đổi mức, trợ giúp...).
    ThongBao = 5,
    /// Chân lượt: giờ, thời gian, token, chi phí.
    ChanTrang = 6,
    /// CLI hỏi xin phép dùng công cụ, chờ người dùng bấm (như terminal hỏi "Cho phép…?").
    XinPhep = 7,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Khoi {
    pub kieu: KieuKhoi,
    /// Mã công cụ (để ghép kết quả vào đúng khối).
    pub id: String,
    /// Người: câu đã gửi; Công cụ / Từ chối: tên hiện; Chân: dòng chân; Lỗi / Thông báo: tiêu đề.
    pub tieu_de: String,
    /// Công cụ / Từ chối: lệnh, tệp, mẫu tìm.
    pub tom_tat: String,
    /// Trả lời: markdown; Công cụ: kết quả; Từ chối: lý do; Lỗi / Thông báo: nội dung.
    pub noi_dung: String,
    /// Tên công cụ của CLI (để biết mức cần).
    pub ten_goc: String,
    pub loi: bool,
    pub dang_chay: bool,
    pub mo_rong: bool,
    pub cat_bot: bool,
    /// Xin phép: câu trả lời đã chọn ("Đã cho phép"...); trống là còn chờ (`dang_chay`).
    pub tra_loi: String,
}

impl Khoi {
    pub fn moi(kieu: KieuKhoi) -> Khoi {
        Khoi {
            kieu,
            id: String::new(),
            tieu_de: String::new(),
            tom_tat: String::new(),
            noi_dung: String::new(),
            ten_goc: String::new(),
            loi: false,
            dang_chay: false,
            mo_rong: false,
            cat_bot: false,
            tra_loi: String::new(),
        }
    }

    /// Kết quả công cụ để hiện: thu gọn thì [`DONG_THU_GON`] dòng đầu; trả kèm số dòng ẩn.
    pub fn ket_qua_hien(&self) -> (String, usize) {
        let t = self.noi_dung.trim_end_matches(['\n', '\r']);
        if t.is_empty() {
            return (String::new(), 0);
        }
        let toi_da = if self.mo_rong { DONG_MO_RONG } else { DONG_THU_GON };
        let tong = t.lines().count();
        let hien: Vec<&str> = t.lines().take(toi_da).collect();
        // Dòng rất dài (một dòng JSON): cắt mỗi dòng còn 400 ký tự khi thu gọn.
        let hien: Vec<String> = hien
            .iter()
            .map(|d| if !self.mo_rong && d.chars().count() > 400 { d.chars().take(400).collect::<String>() + "…" } else { d.to_string() })
            .collect();
        (hien.join("\n"), tong.saturating_sub(toi_da))
    }

    /// Mức thấp nhất cho phép công cụ bị từ chối.
    pub fn muc_can(&self) -> MucQuyen {
        muc_can(if self.ten_goc.is_empty() { &self.tieu_de } else { &self.ten_goc })
    }

    /// Chữ để chép ra bảng tạm.
    pub fn chu_chep(&self) -> String {
        let mut s = match self.kieu {
            KieuKhoi::Nguoi => self.tieu_de.clone(),
            KieuKhoi::TraLoi | KieuKhoi::Loi | KieuKhoi::ThongBao => self.noi_dung.clone(),
            KieuKhoi::CongCu | KieuKhoi::TuChoi => {
                let dau = if self.tom_tat.is_empty() { self.tieu_de.clone() } else { format!("{}: {}", self.tieu_de, self.tom_tat) };
                if self.noi_dung.is_empty() {
                    dau
                } else {
                    format!("{dau}\n{}", self.noi_dung)
                }
            }
            KieuKhoi::ChanTrang => self.tieu_de.clone(),
            KieuKhoi::XinPhep => {
                let tl = if self.tra_loi.is_empty() { ::loi::ngon_ngu::tr("waiting", "đang chờ") } else { &self.tra_loi };
                let (tieu_de, tom_tat) = (&self.tieu_de, &self.tom_tat);
                ::loi::trf!("Permission for {tieu_de}: {tom_tat} ({tl})", "Xin phép {tieu_de}: {tom_tat} ({tl})")
            }
        };
        if self.cat_bot {
            s.push_str(::loi::ngon_ngu::tr("\n… (truncated)", "\n… (đã cắt bớt)"));
        }
        s
    }
}

/// Phần đã đổi từ lần lấy trước.
#[derive(Debug, Default, PartialEq)]
pub struct ThayDoi {
    /// Bỏ khối ở đầu hoặc xoá hết (chỉ số dời): vẽ lại cả dãy.
    pub cau_truc: bool,
    /// Các khối đổi nội dung hoặc mới thêm ở cuối (thứ tự tăng).
    pub chi_so: Vec<usize>,
}

#[derive(Debug, Default)]
pub struct BanGhi {
    pub khoi: Vec<Khoi>,
    doi: BTreeSet<usize>,
    cau_truc: bool,
    /// Khối đầu của lượt đang chạy: chỉ ghép kết quả công cụ trong lượt này (mã công cụ của
    /// agy là số bước, lặp lại khi sang phiên mới).
    dau_luot: usize,
    /// Câu hỏi xin phép còn chờ: mã câu hỏi → (tham số công cụ, luật gợi ý).
    cho_tra_loi: HashMap<String, (Value, Option<Value>)>,
}

/// Cắt chuỗi còn tối đa `n` byte (đúng ranh giới ký tự).
fn cat(s: &mut String, n: usize) -> bool {
    if s.len() <= n {
        return false;
    }
    let mut i = n;
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    s.truncate(i);
    true
}

/// Số có dấu cách nghìn ("70 440").
pub fn so_nghin(n: u64) -> String {
    let s = n.to_string();
    let mut ra = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            ra.push('\u{202F}');
        }
        ra.push(c);
    }
    ra
}

/// Dòng chân lượt: "14:05 · 12,3 giây · 70 440 → 521 token · $0,0123".
pub fn dong_chan(k: &KetThuc, gio: &str, giay_do: f64) -> String {
    let mut phan = Vec::new();
    if !gio.is_empty() {
        phan.push(gio.to_string());
    }
    let giay = k.giay.unwrap_or(giay_do);
    // Decimal comma only in Vietnamese.
    // Dấu phẩy thập phân chỉ dùng khi tiếng Việt.
    let thap_phan = |chu: String| if ::loi::ngon_ngu::la_tieng_viet() { chu.replace('.', ",") } else { chu };
    let so_giay = thap_phan(format!("{giay:.1}"));
    phan.push(::loi::trf!("{so_giay} s", "{so_giay} giây"));
    match (k.token_vao, k.token_ra) {
        (Some(v), Some(r)) => {
            let (v, r) = (so_nghin(v), so_nghin(r));
            phan.push(::loi::trf!("{v} → {r} tokens", "{v} → {r} token"));
        }
        (None, Some(r)) => {
            let r = so_nghin(r);
            phan.push(::loi::trf!("{r} tokens out", "{r} token ra"));
        }
        _ => {}
    }
    if let Some(c) = k.chi_phi {
        phan.push(format!("${}", thap_phan(format!("{c:.4}"))));
    }
    if k.bi_ngat {
        phan.push(::loi::ngon_ngu::tr("interrupted", "bị ngắt").into());
    }
    phan.join(" · ")
}

impl BanGhi {
    pub fn moi() -> BanGhi {
        BanGhi::default()
    }

    fn them(&mut self, k: Khoi) -> usize {
        self.khoi.push(k);
        self.doi.insert(self.khoi.len() - 1);
        if self.khoi.len() > TOI_DA_KHOI {
            // Bỏ bớt khối cũ ở đầu: chỉ số dời hết, giao diện dựng lại cả danh sách.
            let bo = self.khoi.len() - TOI_DA_KHOI + TOI_DA_KHOI / 8;
            self.khoi.drain(..bo);
            self.doi.clear();
            self.cau_truc = true;
            self.dau_luot = self.dau_luot.saturating_sub(bo);
        }
        self.khoi.len() - 1
    }

    fn danh_dau(&mut self, i: usize) {
        self.doi.insert(i);
    }

    /// Lấy và xoá dấu thay đổi.
    pub fn lay_thay_doi(&mut self) -> ThayDoi {
        let td = ThayDoi { cau_truc: self.cau_truc, chi_so: if self.cau_truc { Vec::new() } else { self.doi.iter().copied().collect() } };
        // (Khối mới thêm ở cuối cũng nằm trong `chi_so`, theo thứ tự tăng.)
        self.cau_truc = false;
        self.doi.clear();
        td
    }

    pub fn xoa(&mut self) {
        self.dau_luot = 0;
        self.khoi.clear();
        self.doi.clear();
        self.cau_truc = true;
    }

    /// Lời người dùng vừa gửi.
    pub fn nguoi(&mut self, cau: &str) {
        let mut k = Khoi::moi(KieuKhoi::Nguoi);
        k.tieu_de = cau.to_string();
        k.cat_bot = cat(&mut k.tieu_de, TRAN_CHU);
        self.dau_luot = self.them(k);
    }

    /// The whole transcript must be drawn again (it was put aside).
    /// Cả bản ghi phải vẽ lại (nó vừa được cất đi).
    pub fn ve_lai(&mut self) {
        self.doi.clear();
        self.cau_truc = true;
    }

    /// A past reply, when reopening a conversation.
    /// Một câu trả lời cũ, khi mở lại hội thoại.
    pub fn tra_loi_cu(&mut self, md: &str) {
        let mut k = Khoi::moi(KieuKhoi::TraLoi);
        k.noi_dung = md.to_string();
        k.cat_bot = cat(&mut k.noi_dung, TRAN_CHU);
        self.them(k);
    }

    /// Thông báo của ứng dụng (markdown).
    pub fn thong_bao(&mut self, tieu_de: &str, noi_dung: &str) {
        let mut k = Khoi::moi(KieuKhoi::ThongBao);
        k.tieu_de = tieu_de.to_string();
        k.noi_dung = noi_dung.to_string();
        self.them(k);
    }

    /// Lỗi (tiêu đề ngắn, chi tiết nguyên văn).
    pub fn loi(&mut self, tieu_de: &str, chi_tiet: &str) {
        let mut k = Khoi::moi(KieuKhoi::Loi);
        k.tieu_de = tieu_de.to_string();
        k.noi_dung = chi_tiet.to_string();
        k.loi = true;
        k.cat_bot = cat(&mut k.noi_dung, TRAN_KQ);
        self.them(k);
    }

    /// Chân lượt.
    pub fn chan(&mut self, dong: &str, loi: bool) {
        let mut k = Khoi::moi(KieuKhoi::ChanTrang);
        k.tieu_de = dong.to_string();
        k.loi = loi;
        self.them(k);
    }

    /// Mọi công cụ còn "đang chạy" thôi chạy (lượt xong hoặc bị dừng); câu hỏi xin phép còn
    /// chờ thành "đã huỷ".
    pub fn dung_het(&mut self) {
        let ds: Vec<usize> = self.khoi.iter().enumerate().filter(|(_, k)| k.dang_chay).map(|(i, _)| i).collect();
        for i in ds {
            let k = &mut self.khoi[i];
            k.dang_chay = false;
            if k.kieu == KieuKhoi::XinPhep && k.tra_loi.is_empty() {
                k.tra_loi = ::loi::ngon_ngu::tr("Canceled", "Đã huỷ").into();
            }
            self.danh_dau(i);
        }
        self.cho_tra_loi.clear();
    }

    /// Người dùng trả lời câu hỏi xin phép ở khối `i`. Trả dòng cần gửi cho CLI (None nếu
    /// khối không còn chờ).
    pub fn tra_loi_quyen(&mut self, i: usize, cho_phep: bool, ca_phien: bool) -> Option<String> {
        let k = self.khoi.get_mut(i).filter(|k| k.kieu == KieuKhoi::XinPhep && k.dang_chay)?;
        let (dau_vao, goi_y) = self.cho_tra_loi.remove(&k.id)?;
        k.dang_chay = false;
        k.tra_loi = match (cho_phep, ca_phien) {
            (true, true) => ::loi::ngon_ngu::tr("Allowed for this session", "Đã cho phép cả phiên"),
            (true, false) => ::loi::ngon_ngu::tr("Allowed", "Đã cho phép"),
            (false, _) => ::loi::ngon_ngu::tr("Denied", "Đã từ chối"),
        }
        .into();
        let dong = crate::su_kien::dong_tra_loi_quyen(&k.id, cho_phep, ca_phien, &dau_vao, goi_y.as_ref());
        self.danh_dau(i);
        Some(dong)
    }

    /// Khối xin phép đang chờ gần nhất (để phím tắt trả lời).
    pub fn xin_phep_dang_cho(&self) -> Option<usize> {
        self.khoi.iter().rposition(|k| k.kieu == KieuKhoi::XinPhep && k.dang_chay)
    }

    fn tim_cong_cu(&self, id: &str) -> Option<usize> {
        if id.is_empty() {
            return None;
        }
        let dau = self.dau_luot.min(self.khoi.len());
        self.khoi[dau..].iter().rposition(|k| k.kieu == KieuKhoi::CongCu && k.id == id).map(|i| i + dau)
    }

    /// Mở rộng / thu gọn kết quả của một khối công cụ.
    pub fn dao_mo_rong(&mut self, i: usize) {
        if let Some(k) = self.khoi.get_mut(i) {
            k.mo_rong = !k.mo_rong;
            self.doi.insert(i);
        }
    }

    /// Áp một sự kiện của CLI (không xử lý `XongLuot`: dùng [`BanGhi::xong_luot`]).
    pub fn ap(&mut self, sk: &SuKien) {
        match sk {
            SuKien::Init { .. } | SuKien::XongLuot(_) | SuKien::YeuCauLa { .. } | SuKien::TienDo(_) => {}
            SuKien::XinPhep { ma, ten, ten_goc, tom_tat, ly_do, dau_vao, goi_y, .. } => {
                let mut k = Khoi::moi(KieuKhoi::XinPhep);
                k.id = ma.clone();
                k.tieu_de = if ten.is_empty() { ::loi::ngon_ngu::tr("Tool", "Công cụ").into() } else { ten.clone() };
                k.ten_goc = ten_goc.clone();
                k.tom_tat = tom_tat.clone();
                k.noi_dung = [ly_do.clone(), crate::su_kien::phan_se_doi(dau_vao)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
                if cat(&mut k.noi_dung, 4000) {
                    k.noi_dung.push('…');
                }
                // Có luật gợi ý thì mới có nút "Cho phép cả phiên".
                k.mo_rong = goi_y.is_some();
                k.dang_chay = true;
                self.cho_tra_loi.insert(ma.clone(), (dau_vao.clone(), goi_y.clone()));
                self.them(k);
            }
            SuKien::HuyXinPhep { ma } => {
                if self.cho_tra_loi.remove(ma).is_some() {
                    if let Some(i) = self.khoi.iter().rposition(|k| k.kieu == KieuKhoi::XinPhep && &k.id == ma) {
                        self.khoi[i].dang_chay = false;
                        self.khoi[i].tra_loi = ::loi::ngon_ngu::tr("Canceled", "Đã huỷ").into();
                        self.danh_dau(i);
                    }
                }
            }
            SuKien::Chu(s) => {
                let n = self.khoi.len();
                match self.khoi.last_mut() {
                    Some(k) if k.kieu == KieuKhoi::TraLoi => {
                        if !k.cat_bot {
                            k.noi_dung.push_str(s);
                            k.cat_bot = cat(&mut k.noi_dung, TRAN_CHU);
                        }
                        self.danh_dau(n - 1);
                    }
                    _ => {
                        let t = s.trim_start_matches(['\n', '\r']);
                        if t.is_empty() {
                            return;
                        }
                        let mut k = Khoi::moi(KieuKhoi::TraLoi);
                        k.noi_dung = t.to_string();
                        k.cat_bot = cat(&mut k.noi_dung, TRAN_CHU);
                        self.them(k);
                    }
                }
            }
            SuKien::CongCu { id, ten, ten_goc, tom_tat } => match self.tim_cong_cu(id) {
                Some(i) => {
                    let k = &mut self.khoi[i];
                    if !ten.is_empty() {
                        k.tieu_de = ten.clone();
                        k.ten_goc = ten_goc.clone();
                    }
                    if !tom_tat.is_empty() {
                        k.tom_tat = tom_tat.clone();
                    }
                    self.danh_dau(i);
                }
                None => {
                    let mut k = Khoi::moi(KieuKhoi::CongCu);
                    k.id = id.clone();
                    k.tieu_de = ten.clone();
                    k.ten_goc = ten_goc.clone();
                    k.tom_tat = tom_tat.clone();
                    k.dang_chay = true;
                    self.them(k);
                }
            },
            SuKien::KetQuaCongCu { id, noi_dung, loi } => {
                let i = match self.tim_cong_cu(id) {
                    Some(i) => i,
                    None => {
                        let mut k = Khoi::moi(KieuKhoi::CongCu);
                        k.id = id.clone();
                        k.tieu_de = ::loi::ngon_ngu::tr("Tool", "Công cụ").into();
                        self.them(k)
                    }
                };
                let k = &mut self.khoi[i];
                k.noi_dung = noi_dung.clone();
                k.cat_bot = cat(&mut k.noi_dung, TRAN_KQ);
                k.loi = *loi;
                k.dang_chay = false;
                self.danh_dau(i);
            }
            SuKien::TuChoi { id, ten, ten_goc, tom_tat, ly_do } => {
                // Khối công cụ của chính lần gọi này (nếu đã hiện) đổi thành khối "bị chặn",
                // không hiện hai lần.
                let mut k = Khoi::moi(KieuKhoi::TuChoi);
                if let Some(i) = self.tim_cong_cu(id) {
                    k.tieu_de = self.khoi[i].tieu_de.clone();
                    k.ten_goc = self.khoi[i].ten_goc.clone();
                    k.tom_tat = self.khoi[i].tom_tat.clone();
                }
                k.id = id.clone();
                if !ten.is_empty() {
                    k.tieu_de = ten.clone();
                    k.ten_goc = ten_goc.clone();
                }
                if k.tieu_de.is_empty() {
                    k.tieu_de = ::loi::ngon_ngu::tr("Tool", "Công cụ").into();
                }
                if !tom_tat.is_empty() {
                    k.tom_tat = tom_tat.clone();
                }
                k.noi_dung = ly_do.clone();
                cat(&mut k.noi_dung, 2000);
                k.loi = true;
                match self.tim_cong_cu(id) {
                    Some(i) => {
                        self.khoi[i] = k;
                        self.danh_dau(i);
                    }
                    None => {
                        self.them(k);
                    }
                }
            }
        }
    }

    /// Lượt xong: thôi "đang chạy", thêm khối lỗi (nếu có) và chân lượt.
    pub fn xong_luot(&mut self, k: &KetThuc, gio: &str, giay_do: f64, loi_de_hieu: Option<String>) {
        self.dung_het();
        self.dau_luot = self.khoi.len();
        if !k.thanh_cong {
            let tieu_de = loi_de_hieu.unwrap_or_else(|| ::loi::ngon_ngu::tr("The CLI reported an error", "CLI báo lỗi").into());
            self.loi(&tieu_de, &k.loi);
        }
        self.chan(&dong_chan(k, gio, giay_do), !k.thanh_cong);
    }

    /// Chữ trả lời cuối cùng (cho chế độ tự chạy in ra).
    pub fn tra_loi_cuoi(&self) -> Option<&str> {
        self.khoi.iter().rev().find(|k| k.kieu == KieuKhoi::TraLoi).map(|k| k.noi_dung.as_str())
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    fn cong_cu(id: &str, ten: &str, tt: &str) -> SuKien {
        SuKien::CongCu { id: id.into(), ten: ten.into(), ten_goc: ten.into(), tom_tat: tt.into() }
    }

    #[test]
    fn chu_chay_dan_va_cong_cu() {
        ::loi::ngon_ngu::dat(::loi::ngon_ngu::NgonNgu::Vi);
        let mut b = BanGhi::moi();
        b.nguoi("liệt kê");
        b.ap(&SuKien::Chu("\nĐể ".into()));
        b.ap(&SuKien::Chu("xem.".into()));
        assert_eq!(b.khoi.len(), 2);
        assert_eq!(b.khoi[1].noi_dung, "Để xem.");
        assert_eq!(b.lay_thay_doi(), ThayDoi { cau_truc: false, chi_so: vec![0, 1] });
        b.ap(&SuKien::Chu(" Tiếp".into()));
        assert_eq!(b.lay_thay_doi(), ThayDoi { cau_truc: false, chi_so: vec![1] });
        b.ap(&cong_cu("t1", "Bash", ""));
        b.ap(&cong_cu("t1", "Bash", "ls -la"));
        assert_eq!(b.khoi.len(), 3);
        assert!(b.khoi[2].dang_chay && b.khoi[2].tom_tat == "ls -la");
        let dai: String = (0..10).map(|i| format!("dòng {i}\n")).collect();
        b.ap(&SuKien::KetQuaCongCu { id: "t1".into(), noi_dung: dai, loi: false });
        let (hien, an) = b.khoi[2].ket_qua_hien();
        assert_eq!(hien.lines().count(), DONG_THU_GON);
        assert_eq!(an, 10 - DONG_THU_GON);
        b.dao_mo_rong(2);
        assert_eq!(b.khoi[2].ket_qua_hien().1, 0);
        // Chữ sau công cụ là khối mới.
        b.ap(&SuKien::Chu("Xong.".into()));
        assert_eq!(b.khoi.len(), 4);
        b.xong_luot(&KetThuc { thanh_cong: true, giay: Some(2.5), token_vao: Some(70440), token_ra: Some(521), chi_phi: Some(0.0123), ..Default::default() }, "14:05", 0.0, None);
        let chan = &b.khoi.last().unwrap().tieu_de;
        assert_eq!(chan, "14:05 · 2,5 giây · 70\u{202F}440 → 521 token · $0,0123");
        assert_eq!(b.tra_loi_cuoi(), Some("Xong."));
    }

    #[test]
    fn tu_choi_noi_muc_can() {
        let mut b = BanGhi::moi();
        b.ap(&cong_cu("t1", "Bash", "rm x"));
        b.ap(&SuKien::TuChoi { id: "t1".into(), ten: "Bash".into(), ten_goc: "Bash".into(), tom_tat: "rm x".into(), ly_do: "denied".into() });
        // Khối công cụ đổi tại chỗ thành khối bị chặn (không hiện hai lần).
        assert_eq!(b.khoi.len(), 1);
        assert!(b.khoi[0].loi && !b.khoi[0].dang_chay);
        assert_eq!(b.khoi[0].kieu, KieuKhoi::TuChoi);
        assert_eq!((b.khoi[0].tieu_de.as_str(), b.khoi[0].tom_tat.as_str()), ("Bash", "rm x"));
        assert_eq!(b.khoi[0].muc_can(), MucQuyen::ToanQuyen);
        b.ap(&SuKien::TuChoi { id: "t2".into(), ten: "Write".into(), ten_goc: "write_to_file".into(), tom_tat: "a.txt".into(), ly_do: String::new() });
        assert_eq!(b.khoi[1].muc_can(), MucQuyen::SuaTep);
        assert_eq!(b.khoi[1].chu_chep(), "Write: a.txt");
    }

    #[test]
    fn tran_va_cat_bot() {
        ::loi::ngon_ngu::dat(::loi::ngon_ngu::NgonNgu::Vi);
        let mut b = BanGhi::moi();
        b.ap(&SuKien::Chu("a".repeat(TRAN_CHU - 2)));
        b.ap(&SuKien::Chu("ếếế".into()));
        assert!(b.khoi[0].cat_bot && b.khoi[0].noi_dung.len() <= TRAN_CHU);
        b.ap(&SuKien::Chu("nữa".into()));
        assert!(b.khoi[0].noi_dung.len() <= TRAN_CHU);
        b.ap(&SuKien::KetQuaCongCu { id: "x".into(), noi_dung: "b".repeat(TRAN_KQ * 3), loi: true });
        assert!(b.khoi[1].cat_bot && b.khoi[1].noi_dung.len() == TRAN_KQ);
        assert!(b.khoi[1].chu_chep().ends_with("(đã cắt bớt)"));
        for i in 0..(TOI_DA_KHOI + 10) {
            b.nguoi(&format!("{i}"));
        }
        assert!(b.khoi.len() <= TOI_DA_KHOI);
        assert_eq!(b.khoi.last().unwrap().tieu_de, format!("{}", TOI_DA_KHOI + 9));
    }

    #[test]
    fn loi_luot_co_khoi_loi() {
        ::loi::ngon_ngu::dat(::loi::ngon_ngu::NgonNgu::Vi);
        let mut b = BanGhi::moi();
        b.ap(&cong_cu("t", "Read", "a"));
        b.xong_luot(&KetThuc { thanh_cong: false, loi: "quota".into(), ..Default::default() }, "", 1.25, Some("Hết lượt".into()));
        assert!(!b.khoi[0].dang_chay);
        assert_eq!(b.khoi[1].kieu, KieuKhoi::Loi);
        assert_eq!(b.khoi[1].tieu_de, "Hết lượt");
        assert!(b.khoi[2].loi && b.khoi[2].tieu_de.starts_with("1,2 giây") || b.khoi[2].tieu_de.starts_with("1,3 giây"));
        // Lượt sau dùng lại mã "t": khối mới, không đè khối cũ.
        b.nguoi("lại");
        b.ap(&cong_cu("t", "Read", "b"));
        assert_eq!(b.khoi[0].tom_tat, "a");
        assert_eq!(b.khoi.last().unwrap().tom_tat, "b");
    }

    #[test]
    fn xin_phep_bam_tra_loi() {
        ::loi::ngon_ngu::dat(::loi::ngon_ngu::NgonNgu::Vi);
        let mut b = BanGhi::moi();
        let goi_y = serde_json::json!([{"type":"addRules","rules":[{"toolName":"Bash","ruleContent":"ls:*"}],"behavior":"allow","destination":"localSettings"}]);
        b.ap(&SuKien::XinPhep {
            ma: "r1".into(),
            id: "t1".into(),
            ten: "Bash".into(),
            ten_goc: "Bash".into(),
            tom_tat: "ls D:/".into(),
            ly_do: String::new(),
            dau_vao: serde_json::json!({"command":"ls D:/"}),
            goi_y: Some(goi_y),
        });
        assert_eq!(b.xin_phep_dang_cho(), Some(0));
        assert!(b.khoi[0].dang_chay && b.khoi[0].mo_rong);
        let dong = b.tra_loi_quyen(0, true, true).unwrap();
        assert!(dong.contains("\"allow\"") && dong.contains("\"session\""));
        assert_eq!(b.khoi[0].tra_loi, "Đã cho phép cả phiên");
        assert_eq!(b.tra_loi_quyen(0, false, false), None, "trả lời hai lần");
        assert_eq!(b.xin_phep_dang_cho(), None);

        b.ap(&SuKien::XinPhep { ma: "r2".into(), id: "t2".into(), ten: "Bash".into(), ten_goc: "Bash".into(), tom_tat: "x".into(), ly_do: String::new(), dau_vao: serde_json::json!({}), goi_y: None });
        b.ap(&SuKien::HuyXinPhep { ma: "r2".into() });
        assert_eq!(b.khoi[1].tra_loi, "Đã huỷ");
        assert!(!b.khoi[1].mo_rong && b.tra_loi_quyen(1, true, false).is_none());

        b.ap(&SuKien::XinPhep { ma: "r3".into(), id: "t3".into(), ten: "Bash".into(), ten_goc: "Bash".into(), tom_tat: "y".into(), ly_do: String::new(), dau_vao: serde_json::json!({}), goi_y: None });
        b.dung_het();
        assert_eq!(b.khoi[2].tra_loi, "Đã huỷ");
    }
}
