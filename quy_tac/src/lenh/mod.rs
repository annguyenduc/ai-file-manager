//! Hiểu câu lệnh có từ khoá rồi lập kế hoạch. Không hiểu được thì trả None để ứng dụng
//! giao cho agent sau này.
//!
//! Bộ phân loại câu lấy lại từ pha 2 (mở, gửi, chuẩn hoá, đồng bộ, dọn rác, không rõ);
//! thêm việc gom tệp vào thư mục.
mod cau;
pub mod gom;
mod loc_tep;
mod phan_loai;
mod tu_khoa;
mod ung_dung;

use std::io;
use std::path::{Path, PathBuf};

use crate::ke_hoach::KeHoach;
use crate::lap;
use crate::rac::NhomRac;
use crate::tep::{hom_nay, Ngay, TepChon};

/// Việc câu lệnh đòi (theo đặc tả pha 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViecLenh {
    Mo,
    Gui,
    ChuanHoa,
    DongBo,
    DonRac,
    KhongRo,
}

/// Ý định đọc được từ câu lệnh: việc, ứng dụng (chỉ với Mở), các tệp câu nhắm tới.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YDinh {
    pub viec: ViecLenh,
    pub ung_dung: Option<String>,
    pub tep: Vec<String>,
}

/// Phân tích câu theo đặc tả pha 2. Hàm thuần, không đụng đĩa.
pub fn phan_tich_lenh(cau: &str, tep_dang_chon: &[String], ung_dung: &[String]) -> YDinh {
    let (hd, ung, tep) = phan_loai::lenh(cau, tep_dang_chon, ung_dung);
    let viec = match hd {
        "mo" => ViecLenh::Mo,
        "gui" => ViecLenh::Gui,
        "chuan_hoa" => ViecLenh::ChuanHoa,
        "dong_bo" => ViecLenh::DongBo,
        "don_rac" => ViecLenh::DonRac,
        _ => ViecLenh::KhongRo,
    };
    YDinh { viec, ung_dung: ung, tep }
}

/// Bối cảnh của câu lệnh: thư mục đang xem, tệp đang chọn, ứng dụng có trên máy.
#[derive(Debug, Clone, Default)]
pub struct NguCanh {
    pub thu_muc: PathBuf,
    pub tep_dang_chon: Vec<TepChon>,
    /// Mọi mục ở tầng trên cùng của thư mục đang xem.
    pub tep_trong_thu_muc: Vec<TepChon>,
    pub ung_dung: Vec<String>,
    /// Để kiểm thử; `None` là hôm nay.
    pub hom_nay: Option<Ngay>,
}

impl NguCanh {
    /// Dựng bối cảnh bằng cách liệt kê thư mục (chỉ đọc) và đọc các tệp đang chọn.
    pub fn doc(thu_muc: &Path, dang_chon: &[PathBuf]) -> io::Result<NguCanh> {
        let muc = loi::liet_ke(thu_muc).map_err(|e| io::Error::other(e.to_string()))?;
        let tep_trong_thu_muc = muc.iter().map(|m| TepChon::tu_muc(thu_muc, m)).collect();
        let tep_dang_chon = dang_chon.iter().map(|p| TepChon::doc(p)).collect::<io::Result<Vec<_>>>()?;
        Ok(NguCanh { thu_muc: thu_muc.to_path_buf(), tep_dang_chon, tep_trong_thu_muc, ..Default::default() })
    }

    /// Tệp câu lệnh xét tới: tệp đang chọn, chưa chọn gì thì mọi tệp trong thư mục.
    fn ung_vien(&self) -> Vec<TepChon> {
        let ds = if self.tep_dang_chon.is_empty() { &self.tep_trong_thu_muc } else { &self.tep_dang_chon };
        ds.iter().filter(|t| !t.la_thu_muc).cloned().collect()
    }
}

/// Lọc ứng viên theo phần câu nói tới tệp ("các tệp pdf", "trừ tệp word").
fn loc(cau: &str, ung_vien: &[TepChon]) -> Vec<TepChon> {
    let ten: Vec<String> = ung_vien.iter().map(TepChon::ten).collect();
    let c = cau::Cau::tao(cau);
    let da_dung = vec![false; c.n()];
    let chon = loc_tep::chon(&c, c.n(), &ten, &da_dung, cau, true);
    ung_vien.iter().filter(|t| chon.contains(&t.ten())).cloned().collect()
}

/// Từ khoá chỉ loại rác, ghi có dấu, cách nhau bằng dấu chấm phẩy.
const RAC_TAM: &str = "tạm; tạm thời; tmp; tải dở; khoá; khóa";
const RAC_BAN_SAO: &str = "trùng; bản sao; copy";
const RAC_RONG: &str = "rỗng; 0 kb; 0kb";
const RAC_BO_CAI: &str = "bộ cài; cài đặt; exe; msi; setup";
/// Cụm chữ thường gặp có chứa chữ trùng (khi bỏ dấu) với từ khoá loại rác nhưng không nói tới
/// rác: các chữ của cụm không được dùng để khớp từ khoá ("thư mục trung tâm" không phải "tệp tạm"
/// hay "tệp trùng"). Khớp theo cùng luật có dấu/không dấu, nên "trung tam" cũng được loại.
const KHONG_PHAI_RAC: &str = "trung tâm; trung bình; trung gian; trung quốc; miền trung; khoa học";

/// Nhóm rác câu lệnh nhắm tới ("xoá tệp tạm" chỉ lấy tệp tạm). Không nêu thì là mọi loại.
///
/// Khớp nguyên từ, có xét dấu (cùng luật với bảng từ khoá lệnh, xem `cau::Cau::khop`): một chữ
/// trong câu khớp khi bằng đúng từ khoá có dấu (chữ thường, NFC), hoặc khi chữ người dùng gõ
/// hoàn toàn không dấu và bằng từ khoá đã bỏ dấu. Vì thế "tâm" không khớp "tạm", còn "tam" thì có.
fn nhom_rac_trong_cau(cau: &str) -> Option<Vec<NhomRac>> {
    let c = cau::Cau::tao(cau);
    // Che các chữ thuộc cụm không nói tới rác.
    let mut che = vec![false; c.n()];
    for cum in KHONG_PHAI_RAC.split(';').map(|s| cau::Cum::tao(s.trim())) {
        for i in 0..c.n() {
            if c.khop(i, &cum) {
                che[i..i + cum.kd.len()].iter_mut().for_each(|x| *x = true);
            }
        }
    }
    let co = |ds: &str| {
        ds.split(';').map(|s| cau::Cum::tao(s.trim())).any(|cum| {
            (0..c.n()).any(|i| c.khop(i, &cum) && !che[i..i + cum.kd.len()].contains(&true))
        })
    };
    let mut nhom = Vec::new();
    if co(RAC_TAM) {
        nhom.extend([NhomRac::TamOffice, NhomRac::DuoiTam, NhomRac::HeThong]);
    }
    if co(RAC_BAN_SAO) {
        nhom.push(NhomRac::BanSao);
    }
    if co(RAC_RONG) {
        nhom.push(NhomRac::Rong);
    }
    if co(RAC_BO_CAI) {
        nhom.push(NhomRac::BoCaiCu);
    }
    (!nhom.is_empty()).then_some(nhom)
}

/// Hiểu câu lệnh và lập kế hoạch. Trả None khi câu không phải việc quy tắc lo được
/// (mở, gửi, đổi thành một tên cụ thể, câu hỏi, câu không rõ): ứng dụng giao cho agent.
pub fn hieu_lenh(cau: &str, nc: &NguCanh) -> Option<KeHoach> {
    let ung_vien = nc.ung_vien();
    if let Some(g) = gom::hieu(cau) {
        let dich = {
            let p = PathBuf::from(&g.thu_muc);
            if p.is_absolute() { p } else { nc.thu_muc.join(p) }
        };
        let tep = if g.doan_tep.is_empty() { ung_vien.clone() } else { loc(&g.doan_tep, &ung_vien) };
        let tep: Vec<TepChon> = tep.into_iter().filter(|t| crate::kiem_tra::khoa(&t.duong_dan) != crate::kiem_tra::khoa(&dich)).collect();
        let mut kh = lap::gom_vao_thu_muc(&tep, &dich, &loi::trf!("Command: \"{}\"", "Câu lệnh: \"{}\"", cau.trim()));
        kh.ghi_chu.insert(0, loi::trf!("Understood as: gather {} file(s) into folder \"{}\"", "Hiểu là: gom {} tệp vào thư mục \"{}\"", tep.len(), g.thu_muc));
        return Some(kh);
    }
    let ten: Vec<String> = ung_vien.iter().map(TepChon::ten).collect();
    let y = phan_tich_lenh(cau, &ten, &nc.ung_dung);
    let chon: Vec<TepChon> = ung_vien.iter().filter(|t| y.tep.contains(&t.ten())).cloned().collect();
    let mut kh = match y.viec {
        ViecLenh::ChuanHoa => {
            let mut kh = lap::chuan_hoa_ten(&chon);
            kh.ghi_chu.insert(0, loi::trf!("Understood as: normalize the names of {} file(s)", "Hiểu là: chuẩn hoá tên {} tệp", chon.len()));
            kh
        }
        ViecLenh::DongBo => {
            let mut kh = lap::dong_bo_ten(&chon, None);
            kh.ghi_chu.insert(0, loi::trf!("Understood as: sync the names of {} file(s) to one template", "Hiểu là: đồng bộ tên {} tệp theo một mẫu", chon.len()));
            kh
        }
        ViecLenh::DonRac => {
            let nhom = nhom_rac_trong_cau(cau);
            let tat_ca: Vec<TepChon> = nc.tep_trong_thu_muc.clone();
            let mut kh = lap::don_rac_tep(&tat_ca, nc.hom_nay.unwrap_or_else(hom_nay), nhom.as_deref());
            let pham_vi = if nhom.is_some() { loi::ngon_ngu::tr("only the junk type the command names", "đúng loại rác câu nêu") } else { loi::ngon_ngu::tr("all junk types", "mọi loại rác") };
            kh.ghi_chu.insert(0, loi::trf!("Understood as: clean up junk in the current folder, {}", "Hiểu là: dọn rác trong thư mục đang xem, {}", pham_vi));
            kh
        }
        ViecLenh::Mo | ViecLenh::Gui | ViecLenh::KhongRo => return None,
    };
    kh.ghi_chu.insert(0, loi::trf!("Command: \"{}\"", "Câu lệnh: \"{}\"", cau.trim()));
    Some(kh)
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    const TAM: [NhomRac; 3] = [NhomRac::TamOffice, NhomRac::DuoiTam, NhomRac::HeThong];

    #[test]
    fn nhom_rac_khop_nguyen_tu_co_xet_dau() {
        // "trung tâm"/"trung tam" không phải "tạm" hay "trùng": không nêu loại nào, tức mọi loại.
        assert_eq!(nhom_rac_trong_cau("dọn rác ở thư mục trung tâm"), None);
        assert_eq!(nhom_rac_trong_cau("don rac o thu muc trung tam"), None);
        assert_eq!(nhom_rac_trong_cau("dọn rác thư mục Khoa học"), None);
        // "tâm" có dấu khác "tạm".
        assert_eq!(nhom_rac_trong_cau("dọn rác thư mục tâm lý"), None);
        // Có dấu và không dấu đều nhận.
        assert_eq!(nhom_rac_trong_cau("xoá tệp tạm"), Some(TAM.to_vec()));
        assert_eq!(nhom_rac_trong_cau("xoa tep tam"), Some(TAM.to_vec()));
        assert_eq!(nhom_rac_trong_cau("xoá tệp khóa"), Some(TAM.to_vec()));
        assert_eq!(nhom_rac_trong_cau("xoá tệp tải dở"), Some(TAM.to_vec()));
        assert_eq!(nhom_rac_trong_cau("xoá tệp trùng"), Some(vec![NhomRac::BanSao]));
        assert_eq!(nhom_rac_trong_cau("xoa tep trung"), Some(vec![NhomRac::BanSao]));
        assert_eq!(nhom_rac_trong_cau("xoá tệp rỗng 0kb"), Some(vec![NhomRac::Rong]));
        assert_eq!(nhom_rac_trong_cau("xoá bộ cài cũ"), Some(vec![NhomRac::BoCaiCu]));
        // Nguyên từ: "tạmthời"/"tamtam" không phải "tạm"; "bộ" không phải "bỏ".
        assert_eq!(nhom_rac_trong_cau("dọn rác thư mục tamtam"), None);
        // Cụm bị che chỉ che chính nó: "tệp tạm ở trung tâm" vẫn là tệp tạm, không thành bản sao.
        assert_eq!(nhom_rac_trong_cau("xoá tệp tạm ở thư mục trung tâm"), Some(TAM.to_vec()));
    }
}
