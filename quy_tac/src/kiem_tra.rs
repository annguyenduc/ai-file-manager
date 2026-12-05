//! Kiểm tra kế hoạch trước khi xem trước: tên hợp lệ trên Windows, độ dài đường dẫn,
//! trùng tên đích, nguồn còn hay không, ổ có Thùng rác hay không.
//!
//! Kiểm tra mô phỏng từng bước trên một "đĩa ảo" (chỉ ĐỌC đĩa thật), nên bắt được cả
//! trường hợp hai bước cùng đổi về một tên, hay một bước lấy tên mà bước trước vừa tạo.

use std::collections::{HashMap, HashSet};
use std::os::windows::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};

use crate::ke_hoach::{Buoc, HanhDong, KeHoach, XungDot};

/// Giới hạn trên của một đường dẫn đầy đủ. Mọi lời gọi Win32 của tầng này dùng dạng `\\?\`
/// nên không còn vướng MAX_PATH (260); dạng `\\?\` cho tới 32 767 ký tự, chừa phần tiền tố.
pub const DAI_NHAT_DUONG_DAN: usize = 32_000;
/// Thư mục mới: cùng giới hạn (tạo bằng `std::fs`, vốn tự dùng dạng `\\?\` khi đường dẫn dài).
pub const DAI_NHAT_THU_MUC: usize = DAI_NHAT_DUONG_DAN;
/// Một phần tên (tên tệp hay tên thư mục).
pub const DAI_NHAT_PHAN_TEN: usize = 255;

const KY_TU_CAM: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

/// Khoá so đường dẫn: chữ thường (NTFS không phân biệt hoa thường), bỏ dấu `\` thừa ở cuối.
pub fn khoa(p: &Path) -> String {
    p.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase()
}

/// Độ dài theo đơn vị UTF-16, đúng cách Windows đếm.
pub fn do_dai(p: &Path) -> usize {
    p.as_os_str().encode_wide().count()
}

/// Kiểm một tên tệp hoặc tên thư mục theo luật đặt tên của Windows.
pub fn kiem_ten(ten: &str) -> Option<XungDot> {
    if ten.is_empty() || ten.ends_with(' ') || ten.ends_with('.') {
        return Some(XungDot::TenKhongHopLe(ten.to_string()));
    }
    if let Some(c) = ten.chars().find(|c| KY_TU_CAM.contains(c) || (*c as u32) < 32) {
        return Some(XungDot::KyTuCam(c));
    }
    // Tên dành riêng, kể cả khi có đuôi ("con.txt", "COM1.docx").
    let goc = ten.split('.').next().unwrap_or("").trim_end().to_uppercase();
    let danh_rieng = matches!(goc.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((goc.starts_with("COM") || goc.starts_with("LPT"))
            && goc.chars().count() == 4
            && goc.chars().nth(3).is_some_and(|c| ('1'..='9').contains(&c) || matches!(c, '¹' | '²' | '³')));
    if danh_rieng {
        return Some(XungDot::TenDanhRieng(ten.to_string()));
    }
    if ten.encode_utf16().count() > DAI_NHAT_PHAN_TEN {
        return Some(XungDot::DuongDanQuaDai { do_dai: ten.encode_utf16().count() });
    }
    None
}

/// Ổ chứa đường dẫn có Thùng rác không: chỉ ổ cố định trong máy (DRIVE_FIXED) mới có.
pub fn o_co_thung_rac(p: &Path) -> bool {
    let goc: PathBuf = p.components().take_while(|c| matches!(c, Component::Prefix(_) | Component::RootDir)).collect();
    if goc.as_os_str().is_empty() {
        return false;
    }
    let mut rong: Vec<u16> = goc.as_os_str().encode_wide().collect();
    if rong.last() != Some(&(b'\\' as u16)) {
        rong.push(b'\\' as u16);
    }
    rong.push(0);
    // SAFETY: chuỗi kết thúc bằng 0 và sống tới hết lời gọi.
    let loai = unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(rong.as_ptr()) };
    loai == 3 // DRIVE_FIXED
}

/// Đĩa ảo: ghi nhận đường dẫn nào đã bị lấy đi, đã được tạo, khi mô phỏng kế hoạch.
/// Đĩa thật được đọc theo cả thư mục một lần (tên viết thường -> có phải thư mục),
/// để kế hoạch hàng nghìn bước không phải hỏi đĩa từng tệp.
#[derive(Default)]
struct DiaAo {
    co: HashMap<String, bool>,
    thu_muc: HashSet<String>,
    da_doc: HashMap<String, Option<HashMap<String, bool>>>,
}

impl DiaAo {
    /// Có trên đĩa thật không: Some(là thư mục) hoặc None (không có).
    fn tren_dia(&mut self, p: &Path) -> Option<bool> {
        let (Some(cha), Some(ten)) = (p.parent(), p.file_name()) else {
            return std::fs::symlink_metadata(p).ok().map(|m| m.is_dir());
        };
        let ds = self.da_doc.entry(khoa(cha)).or_insert_with(|| {
            let doc = std::fs::read_dir(cha).ok()?;
            let mut m = HashMap::new();
            for e in doc.flatten() {
                let la_tm = match e.file_type() {
                    Ok(t) if t.is_symlink() => e.path().is_dir(),
                    Ok(t) => t.is_dir(),
                    Err(_) => false,
                };
                m.insert(e.file_name().to_string_lossy().to_lowercase(), la_tm);
            }
            Some(m)
        });
        match ds {
            Some(m) => m.get(&ten.to_string_lossy().to_lowercase()).copied(),
            None => std::fs::symlink_metadata(p).ok().map(|m| m.is_dir()),
        }
    }

    fn ton_tai(&mut self, p: &Path) -> bool {
        match self.co.get(&khoa(p)) {
            Some(v) => *v,
            None => self.tren_dia(p).is_some(),
        }
    }

    fn la_thu_muc(&mut self, p: &Path) -> bool {
        let k = khoa(p);
        if self.thu_muc.contains(&k) {
            return true;
        }
        self.co.get(&k) != Some(&false) && self.tren_dia(p) == Some(true)
    }

    fn lay_di(&mut self, p: &Path) {
        self.co.insert(khoa(p), false);
    }

    fn tao(&mut self, p: &Path) {
        self.co.insert(khoa(p), true);
    }
}

fn kiem_dich(den: &Path, gioi_han: usize) -> Option<XungDot> {
    let ten = den.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
    if let Some(x) = kiem_ten(&ten) {
        return Some(x);
    }
    let n = do_dai(den);
    (n > gioi_han).then_some(XungDot::DuongDanQuaDai { do_dai: n })
}

/// `con` nằm trong (hoặc chính là) thư mục `cha`.
pub fn nam_trong(con: &Path, cha: &Path) -> bool {
    let (k_con, k_cha) = (khoa(con), khoa(cha));
    k_con == k_cha || k_con.strip_prefix(&k_cha).is_some_and(|du| du.starts_with('\\'))
}

fn xet_buoc(b: &Buoc, dia: &mut DiaAo, thung_rac: &mut HashMap<String, bool>) -> Option<XungDot> {
    match &b.hanh_dong {
        HanhDong::Chep { tu, den } => {
            if let Some(x) = kiem_dich(den, DAI_NHAT_DUONG_DAN) {
                return Some(x);
            }
            if !dia.ton_tai(tu) {
                return Some(XungDot::NguonKhongTonTai);
            }
            let la_tm = dia.la_thu_muc(tu);
            if la_tm && den.parent().is_some_and(|p| nam_trong(p, tu)) {
                return Some(XungDot::VaoChinhNo);
            }
            if !den.parent().is_some_and(|p| dia.la_thu_muc(p)) {
                return Some(XungDot::ThieuThuMucCha);
            }
            if dia.ton_tai(den) {
                return Some(XungDot::TrungTenDich { dich: den.clone() });
            }
            dia.tao(den);
            if la_tm {
                dia.thu_muc.insert(khoa(den));
            }
            None
        }
        HanhDong::TaoTep { duong } | HanhDong::TaoTepMau { duong, .. } | HanhDong::TaoLoiTat { duong, .. } => {
            if let Some(x) = kiem_dich(duong, DAI_NHAT_DUONG_DAN) {
                return Some(x);
            }
            if !duong.parent().is_some_and(|p| dia.la_thu_muc(p)) {
                return Some(XungDot::ThieuThuMucCha);
            }
            if dia.ton_tai(duong) {
                return Some(XungDot::TrungTenDich { dich: duong.clone() });
            }
            dia.tao(duong);
            None
        }
        HanhDong::XoaVinhVien { duong } => {
            if !dia.ton_tai(duong) {
                return Some(XungDot::NguonKhongTonTai);
            }
            dia.lay_di(duong);
            None
        }
        HanhDong::XoaThuMucRong { duong } => {
            if !dia.la_thu_muc(duong) {
                return Some(XungDot::NguonKhongTonTai);
            }
            dia.lay_di(duong);
            None
        }
        HanhDong::NenZip { cac_muc, den } => {
            if let Some(x) = kiem_dich(den, DAI_NHAT_DUONG_DAN) {
                return Some(x);
            }
            if cac_muc.is_empty() || cac_muc.iter().any(|m| !dia.ton_tai(m)) {
                return Some(XungDot::NguonKhongTonTai);
            }
            if !den.parent().is_some_and(|p| dia.la_thu_muc(p)) {
                return Some(XungDot::ThieuThuMucCha);
            }
            if dia.ton_tai(den) {
                return Some(XungDot::TrungTenDich { dich: den.clone() });
            }
            dia.tao(den);
            None
        }
        HanhDong::GiaiNen { tu, den } => {
            if let Some(x) = kiem_dich(den, DAI_NHAT_THU_MUC) {
                return Some(x);
            }
            if !dia.ton_tai(tu) || dia.la_thu_muc(tu) {
                return Some(XungDot::NguonKhongTonTai);
            }
            if !den.parent().is_some_and(|p| dia.la_thu_muc(p)) {
                return Some(XungDot::ThieuThuMucCha);
            }
            if dia.ton_tai(den) {
                return Some(XungDot::TrungTenDich { dich: den.clone() });
            }
            dia.tao(den);
            dia.thu_muc.insert(khoa(den));
            None
        }
        HanhDong::DoiTen { tu, den } | HanhDong::Chuyen { tu, den } => {
            if let Some(x) = kiem_dich(den, DAI_NHAT_DUONG_DAN) {
                return Some(x);
            }
            if !dia.ton_tai(tu) {
                return Some(XungDot::NguonKhongTonTai);
            }
            if khoa(tu) != khoa(den) && den.parent().is_some_and(|p| nam_trong(p, tu)) {
                return Some(XungDot::VaoChinhNo);
            }
            if !den.parent().is_some_and(|p| dia.la_thu_muc(p)) {
                return Some(XungDot::ThieuThuMucCha);
            }
            if khoa(tu) != khoa(den) && dia.ton_tai(den) {
                return Some(XungDot::TrungTenDich { dich: den.clone() });
            }
            let la_tm = dia.la_thu_muc(tu);
            dia.lay_di(tu);
            dia.tao(den);
            if la_tm {
                dia.thu_muc.insert(khoa(den));
            }
            None
        }
        HanhDong::TaoThuMuc { duong } => {
            if let Some(x) = kiem_dich(duong, DAI_NHAT_THU_MUC) {
                return Some(x);
            }
            if !duong.parent().is_some_and(|p| dia.la_thu_muc(p)) {
                return Some(XungDot::ThieuThuMucCha);
            }
            if dia.ton_tai(duong) {
                return Some(XungDot::TrungTenDich { dich: duong.clone() });
            }
            dia.tao(duong);
            dia.thu_muc.insert(khoa(duong));
            None
        }
        HanhDong::VaoThungRac { duong } => {
            if !dia.ton_tai(duong) {
                return Some(XungDot::NguonKhongTonTai);
            }
            let o: String = khoa(duong).chars().take(3).collect();
            let co = *thung_rac.entry(o).or_insert_with(|| o_co_thung_rac(duong));
            if !co {
                return Some(XungDot::KhongCoThungRac);
            }
            dia.lay_di(duong);
            None
        }
    }
}

/// Kiểm lại toàn bộ kế hoạch, ghi xung đột vào từng bước (xoá xung đột cũ).
pub fn kiem_tra(kh: &mut KeHoach) {
    let mut dia = DiaAo::default();
    let mut thung_rac = HashMap::new();
    for b in kh.buoc.iter_mut() {
        b.xung_dot = xet_buoc(b, &mut dia, &mut thung_rac);
    }
}

/// Sắp lại thứ tự: tạo thư mục trước, rồi đưa vào Thùng rác, rồi đổi tên và chuyển, sao cho
/// không bước nào lấy tên mà một bước sau mới nhả ra. Gặp vòng (A thành B, B thành A) thì
/// chèn một bước đổi sang tên tạm để phá vòng.
pub fn sap_thu_tu(kh: &mut KeHoach) {
    let cu = std::mem::take(&mut kh.buoc);
    let (mut tao, mut rac, mut doi, mut chep) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for b in cu {
        match b.hanh_dong {
            HanhDong::TaoThuMuc { .. } | HanhDong::TaoTep { .. } => tao.push(b),
            HanhDong::VaoThungRac { .. } | HanhDong::XoaVinhVien { .. } => rac.push(b),
            HanhDong::DoiTen { .. } | HanhDong::Chuyen { .. } => doi.push(b),
            // Chép, tạo từ mẫu, lối tắt, nén, giải nén, xoá thư mục rỗng: để sau cùng.
            _ => chep.push(b),
        }
    }
    let mut ra = tao;
    ra.append(&mut rac);
    // Mỗi bước chờ kèm khoá nguồn, khoá đích; đếm số bước chờ đang giữ mỗi nguồn.
    let mut cho: Vec<(Buoc, String, String)> = doi
        .into_iter()
        .map(|b| {
            let (tu, den) = (khoa(b.hanh_dong.nguon().unwrap()), khoa(b.hanh_dong.dich().unwrap()));
            (b, tu, den)
        })
        .collect();
    let mut dang_giu: HashMap<String, usize> = HashMap::new();
    for (_, tu, _) in &cho {
        *dang_giu.entry(tu.clone()).or_default() += 1;
    }
    let mut so_tam = 0usize;
    while !cho.is_empty() {
        // Mỗi lượt đưa ra mọi bước không bị chặn (thường xong ngay lượt đầu).
        let truoc = cho.len();
        let mut con: Vec<(Buoc, String, String)> = Vec::with_capacity(cho.len());
        for (b, tu, den) in cho {
            if tu != den && dang_giu.get(&den).is_some_and(|&n| n > 0) {
                con.push((b, tu, den));
            } else {
                if let Some(n) = dang_giu.get_mut(&tu) {
                    *n -= 1;
                }
                ra.push(b);
            }
        }
        cho = con;
        if cho.len() < truoc || cho.is_empty() {
            continue;
        }
        // Toàn bộ bước còn lại bị chặn: có vòng. Đưa nguồn của bước đầu sang tên tạm.
        so_tam += 1;
        let (b, tu_khoa, _) = &mut cho[0];
        let tu = b.hanh_dong.nguon().unwrap().clone();
        let ten = tu.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
        let tam = tu.with_file_name(format!("~qt{} {}", so_tam, ten));
        ra.push(Buoc::moi(
            HanhDong::DoiTen { tu: tu.clone(), den: tam.clone() },
            loi::ngon_ngu::tr("Temporary name so files can swap names without overwriting", "Tên tạm để đổi chéo tên giữa các tệp mà không ghi đè"),
            false,
        ));
        if let Some(n) = dang_giu.get_mut(tu_khoa.as_str()) {
            *n -= 1;
        }
        *tu_khoa = khoa(&tam);
        *dang_giu.entry(tu_khoa.clone()).or_default() += 1;
        match &mut b.hanh_dong {
            HanhDong::DoiTen { tu, .. } | HanhDong::Chuyen { tu, .. } => *tu = tam,
            _ => {}
        }
    }
    ra.append(&mut chep);
    kh.buoc = ra;
}

/// Sắp thứ tự rồi kiểm tra: các hàm lập kế hoạch gọi hàm này trước khi trả kế hoạch.
pub fn hoan_thien(kh: &mut KeHoach) {
    sap_thu_tu(kh);
    kiem_tra(kh);
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn ten_windows() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        assert_eq!(kiem_ten("Báo cáo.docx"), None);
        assert_eq!(kiem_ten("a:b.txt"), Some(XungDot::KyTuCam(':')));
        assert_eq!(kiem_ten("x?.pdf"), Some(XungDot::KyTuCam('?')));
        assert!(matches!(kiem_ten("CON.txt"), Some(XungDot::TenDanhRieng(_))));
        assert!(matches!(kiem_ten("com1"), Some(XungDot::TenDanhRieng(_))));
        assert_eq!(kiem_ten("COM10.txt"), None);
        assert!(matches!(kiem_ten("ten. "), Some(XungDot::TenKhongHopLe(_))));
        assert!(matches!(kiem_ten(&"a".repeat(256)), Some(XungDot::DuongDanQuaDai { .. })));
    }

    #[test]
    fn pha_vong_doi_ten() {
        let a = PathBuf::from(r"C:\khong_co\a.txt");
        let b = PathBuf::from(r"C:\khong_co\b.txt");
        let mut kh = KeHoach::moi(crate::ke_hoach::LoaiViec::DongBoTen);
        kh.buoc.push(Buoc::moi(HanhDong::DoiTen { tu: a.clone(), den: b.clone() }, "", false));
        kh.buoc.push(Buoc::moi(HanhDong::DoiTen { tu: b.clone(), den: a.clone() }, "", false));
        sap_thu_tu(&mut kh);
        assert_eq!(kh.buoc.len(), 3);
        assert_eq!(kh.buoc[1].hanh_dong, HanhDong::DoiTen { tu: b.clone(), den: a.clone() });
    }
}
