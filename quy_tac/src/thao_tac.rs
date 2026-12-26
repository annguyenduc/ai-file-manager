//! Kế hoạch cho các lệnh của thanh công cụ (mới, đổi tên, xoá, dán, chuyển/chép sang ngăn kia).
//! Đi chung đường `ap_dung` → nhật ký → `hoan_tac` với bộ quy tắc, nên mọi thao tác ghi đĩa
//! đều hoàn tác được theo một cách (trừ xoá vĩnh viễn).
//!
//! Trùng tên khi dán, chép, chuyển, tạo mới: KHÔNG ghi đè, KHÔNG hỏi; tự thêm hậu tố ` (2)`,
//! ` (3)`... như Explorer làm khi dán vào chính thư mục nguồn. Lý do: không mất dữ liệu nào,
//! hoàn tác đơn giản (chỉ một bước ngược), không chặn người dùng bằng hộp thoại; muốn tên khác
//! thì đổi tên sau (F2).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::ke_hoach::{Buoc, HanhDong, KeHoach, LoaiViec, XungDot};
use crate::kiem_tra::{khoa, kiem_ten, kiem_tra, nam_trong};

/// Tách tên thành (phần tên, đuôi kèm dấu chấm). Thư mục hay tên bắt đầu bằng dấu chấm: không đuôi.
fn tach(ten: &str, la_thu_muc: bool) -> (&str, &str) {
    if la_thu_muc {
        return (ten, "");
    }
    match ten.rfind('.') {
        Some(vt) if vt > 0 => (&ten[..vt], &ten[vt..]),
        _ => (ten, ""),
    }
}

/// Bỏ hậu tố ` (n)` ở cuối phần tên (để chép "A (2)" thành "A (3)", không thành "A (2) (2)").
fn bo_so(goc: &str) -> &str {
    if let Some(trong) = goc.strip_suffix(')') {
        if let Some(mo) = trong.rfind(" (") {
            let so = &trong[mo + 2..];
            if !so.is_empty() && so.chars().all(|c| c.is_ascii_digit()) && mo > 0 {
                return &trong[..mo];
            }
        }
    }
    goc
}

/// Đường dẫn trong `thu_muc` cho `ten` không trùng mục nào đang có trên đĩa và không trùng
/// `da_dung` (tên các bước trước của cùng kế hoạch đã lấy). Trùng thì thêm ` (2)`, ` (3)`...
pub fn ten_khong_trung(thu_muc: &Path, ten: &str, la_thu_muc: bool, da_dung: &HashSet<String>) -> PathBuf {
    let lay = |p: &Path| da_dung.contains(&khoa(p)) || std::fs::symlink_metadata(p).is_ok();
    let dau = thu_muc.join(ten);
    if !lay(&dau) {
        return dau;
    }
    let (goc, duoi) = tach(ten, la_thu_muc);
    let goc = bo_so(goc);
    (2..)
        .map(|n| thu_muc.join(format!("{goc} ({n}){duoi}")))
        .find(|p| !lay(p))
        .expect("luôn có một số chưa dùng")
}

fn ten_cua(p: &Path) -> String {
    p.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default()
}

fn moi(buoc: Vec<Buoc>) -> KeHoach {
    let mut kh = KeHoach::moi(LoaiViec::ThaoTacTep);
    kh.buoc = buoc;
    kiem_tra(&mut kh);
    kh
}

/// Tạo thư mục mới (tên mặc định không trùng). Trả kế hoạch và đường dẫn sẽ tạo.
pub fn tao_thu_muc(thu_muc: &Path, ten_mac_dinh: &str) -> (KeHoach, PathBuf) {
    let duong = ten_khong_trung(thu_muc, ten_mac_dinh, true, &HashSet::new());
    let kh = moi(vec![Buoc::moi(HanhDong::TaoThuMuc { duong: duong.clone() }, loi::ngon_ngu::tr("New folder", "Thư mục mới"), false)]);
    (kh, duong)
}

/// Tạo tệp rỗng mới (tên mặc định không trùng). Trả kế hoạch và đường dẫn sẽ tạo.
pub fn tao_tep(thu_muc: &Path, ten_mac_dinh: &str) -> (KeHoach, PathBuf) {
    let duong = ten_khong_trung(thu_muc, ten_mac_dinh, false, &HashSet::new());
    let kh = moi(vec![Buoc::moi(HanhDong::TaoTep { duong: duong.clone() }, loi::ngon_ngu::tr("New empty file", "Tệp mới, rỗng"), false)]);
    (kh, duong)
}

/// Đổi tên một mục. Tên mới được cắt khoảng trắng hai đầu. `Ok(None)` khi tên không đổi;
/// `Err` khi tên không hợp lệ trên Windows (ký tự cấm, tên dành riêng...) hoặc đã có mục cùng tên.
pub fn doi_ten(tu: &Path, ten_moi: &str) -> Result<Option<KeHoach>, XungDot> {
    let ten_moi = ten_moi.trim();
    if let Some(x) = kiem_ten(ten_moi) {
        return Err(x);
    }
    if ten_cua(tu) == ten_moi {
        return Ok(None);
    }
    let den = tu.with_file_name(ten_moi);
    let kh = moi(vec![Buoc::moi(HanhDong::DoiTen { tu: tu.to_path_buf(), den }, loi::ngon_ngu::tr("Rename", "Đổi tên"), false)]);
    match kh.buoc[0].xung_dot.clone() {
        Some(x) => Err(x),
        None => Ok(Some(kh)),
    }
}

/// Xoá các mục: vào Thùng rác (hoàn tác được), hoặc xoá vĩnh viễn.
pub fn xoa(cac_muc: &[PathBuf], vinh_vien: bool) -> KeHoach {
    xoa_tung(cac_muc, &|_| vinh_vien)
}

/// Như [`xoa`], chọn cách xoá cho từng mục: `vinh_vien` trả `true` thì mục đó xoá hẳn. Dùng khi chỉ
/// một phần nằm trên ổ không có Thùng rác (giao diện phải hỏi trước).
pub fn xoa_tung(cac_muc: &[PathBuf], vinh_vien: &dyn Fn(&Path) -> bool) -> KeHoach {
    let buoc = cac_muc
        .iter()
        .map(|p| {
            let vinh_vien = vinh_vien(p);
            let hd = if vinh_vien { HanhDong::XoaVinhVien { duong: p.clone() } } else { HanhDong::VaoThungRac { duong: p.clone() } };
            Buoc::moi(hd, if vinh_vien { loi::ngon_ngu::tr("Delete permanently", "Xoá vĩnh viễn") } else { loi::ngon_ngu::tr("Move to Recycle Bin", "Xoá vào Thùng rác") }, false)
        })
        .collect();
    moi(buoc)
}

/// Dán (hoặc chuyển/chép sang ngăn kia) các mục vào `thu_muc_dich`. `chuyen` = cắt rồi dán.
/// - Trùng tên: tự thêm ` (2)`... (không ghi đè, không hỏi).
/// - Chuyển một mục vào chính thư mục đang chứa nó: bỏ qua (ghi chú), như Explorer.
/// - Chép/chuyển thư mục vào chính nó: bước có xung đột `VaoChinhNo`.
pub fn dan(cac_muc: &[PathBuf], thu_muc_dich: &Path, chuyen: bool) -> KeHoach {
    let mut da_dung: HashSet<String> = HashSet::new();
    let mut buoc = Vec::new();
    let mut bo_qua = 0usize;
    for tu in cac_muc {
        let ten = ten_cua(tu);
        if chuyen && tu.parent().is_some_and(|cha| khoa(cha) == khoa(thu_muc_dich)) {
            bo_qua += 1;
            continue;
        }
        let la_tm = tu.is_dir();
        let den = if la_tm && nam_trong(thu_muc_dich, tu) {
            // Để kiem_tra báo xung đột rõ ràng thay vì đặt tên mới.
            thu_muc_dich.join(&ten)
        } else {
            ten_khong_trung(thu_muc_dich, &ten, la_tm, &da_dung)
        };
        da_dung.insert(khoa(&den));
        let doi_ten = ten_cua(&den) != ten;
        let ly_do = match (chuyen, doi_ten) {
            (true, false) => loi::ngon_ngu::tr("Move", "Chuyển").to_string(),
            (false, false) => loi::ngon_ngu::tr("Copy", "Chép").to_string(),
            (true, true) => loi::trf!("Move; \"{ten}\" already exists, so it is named \"{}\"", "Chuyển; đã có \"{ten}\" nên đặt tên \"{}\"", ten_cua(&den)),
            (false, true) => loi::trf!("Copy; \"{ten}\" already exists, so it is named \"{}\"", "Chép; đã có \"{ten}\" nên đặt tên \"{}\"", ten_cua(&den)),
        };
        let hd = if chuyen { HanhDong::Chuyen { tu: tu.clone(), den } } else { HanhDong::Chep { tu: tu.clone(), den } };
        buoc.push(Buoc::moi(hd, ly_do, false));
    }
    let mut kh = moi(buoc);
    if bo_qua > 0 {
        kh.ghi_chu.push(loi::trf!("{bo_qua} item(s) already in this folder: not moved", "{bo_qua} mục đã ở sẵn thư mục này: không chuyển"));
    }
    kh
}

/// Hai đường dẫn có cùng một ổ đĩa (cùng điểm gắn) không. Không xác định được thì coi là cùng.
pub fn cung_o(a: &Path, b: &Path) -> bool {
    crate::ap_dung::win::cung_o(a, b).unwrap_or(true)
}

/// Một chỗ trùng tên ở đích khi dán, thả hay chuyển. Xét ở cấp tệp: thư mục trùng tên với thư
/// mục ở đích thì GỘP (đi vào trong), chỉ tệp trùng tệp (hay tệp trùng thư mục) mới là trùng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrungTen {
    pub nguon: PathBuf,
    pub dich: PathBuf,
    pub nguon_la_tm: bool,
    pub dich_la_tm: bool,
}

/// Cách giải một chỗ trùng tên, như hộp "Thay hay bỏ qua tệp" của Explorer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CachGiai {
    /// Thay tệp ở đích: bản ở đích vào Thùng rác trước (nên vẫn hoàn tác được), rồi chép / chuyển.
    /// Tệp trùng tên với thư mục (khác loại) thì không thay được: làm như Giữ cả hai.
    Thay,
    /// Không chép / chuyển tệp này.
    BoQua,
    /// Giữ cả hai: tệp mới mang tên có thêm " (2)", " (3)"...
    GiuCaHai,
}

fn la_thu_muc_that(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
}

/// Lập kế hoạch dán có giải trùng tên (đi cả cây khi gộp thư mục).
struct LapDan<'a> {
    chuyen: bool,
    da_dung: HashSet<String>,
    buoc: Vec<Buoc>,
    o_san: usize,
    bo_qua: usize,
    trung: Vec<TrungTen>,
    giai: &'a dyn Fn(&TrungTen) -> CachGiai,
}

impl LapDan<'_> {
    fn day(&mut self, tu: &Path, den: PathBuf, ly_do: String) {
        self.da_dung.insert(khoa(&den));
        let hd = if self.chuyen { HanhDong::Chuyen { tu: tu.to_path_buf(), den } } else { HanhDong::Chep { tu: tu.to_path_buf(), den } };
        self.buoc.push(Buoc::moi(hd, ly_do, false));
    }

    fn dong_tu(&self) -> &'static str {
        if self.chuyen {
            loi::ngon_ngu::tr("Move", "Chuyển")
        } else {
            loi::ngon_ngu::tr("Copy", "Chép")
        }
    }

    /// Xét một mục nguồn đưa vào `thu_muc_dich`. Trả `true` khi mục đã được đưa đi trọn (để
    /// biết thư mục nguồn có rỗng hẳn sau khi chuyển gộp không).
    fn xet(&mut self, tu: &Path, thu_muc_dich: &Path, cap_dau: bool) -> bool {
        let ten = ten_cua(tu);
        let la_tm = la_thu_muc_that(tu);
        let cung_cho = tu.parent().is_some_and(|cha| khoa(cha) == khoa(thu_muc_dich));
        if cap_dau && cung_cho {
            if self.chuyen {
                self.o_san += 1;
                return false;
            }
            // Chép vào chính thư mục đang chứa: luôn giữ cả hai (như Explorer), không hỏi.
            let den = ten_khong_trung(thu_muc_dich, &ten, la_tm, &self.da_dung);
            let ly_do = loi::trf!("Copy; same folder, so it is named \"{}\"", "Chép; cùng thư mục nên đặt tên \"{}\"", ten_cua(&den));
            self.day(tu, den, ly_do);
            return true;
        }
        if tu.is_dir() && nam_trong(thu_muc_dich, tu) {
            // Để kiem_tra báo xung đột "vào chính nó".
            self.day(tu, thu_muc_dich.join(&ten), self.dong_tu().to_string());
            return false;
        }
        let den = thu_muc_dich.join(&ten);
        let tren_dia = std::fs::symlink_metadata(&den).is_ok();
        if !tren_dia && !self.da_dung.contains(&khoa(&den)) {
            self.day(tu, den, self.dong_tu().to_string());
            return true;
        }
        if !tren_dia {
            // Hai nguồn cùng tên trong một lần (kết quả tìm): giữ cả hai, không hỏi.
            let den = ten_khong_trung(thu_muc_dich, &ten, la_tm, &self.da_dung);
            let ly_do = loi::trf!("{}; same name as another item in this batch, so it is named \"{}\"", "{}; trùng tên với mục khác cùng lần nên đặt tên \"{}\"", self.dong_tu(), ten_cua(&den));
            self.day(tu, den, ly_do);
            return true;
        }
        let dich_la_tm = la_thu_muc_that(&den);
        if la_tm && dich_la_tm {
            // Gộp thư mục: đi vào trong, tệp nào trùng mới hỏi.
            let mut con: Vec<PathBuf> = std::fs::read_dir(tu).map(|d| d.flatten().map(|m| m.path()).collect()).unwrap_or_default();
            con.sort();
            let mut tron = true;
            for c in con {
                tron &= self.xet(&c, &den, false);
            }
            if self.chuyen && tron {
                self.buoc.push(Buoc::moi(
                    HanhDong::XoaThuMucRong { duong: tu.to_path_buf() },
                    loi::trf!("Everything was merged into \"{}\" at the destination", "Đã gộp hết vào \"{}\" ở đích", ten),
                    false,
                ));
            }
            return tron;
        }
        let tt = TrungTen { nguon: tu.to_path_buf(), dich: den.clone(), nguon_la_tm: la_tm, dich_la_tm };
        let cach = (self.giai)(&tt);
        self.trung.push(tt);
        match cach {
            CachGiai::BoQua => {
                self.bo_qua += 1;
                false
            }
            CachGiai::Thay if !la_tm && !dich_la_tm => {
                self.buoc.push(Buoc::moi(
                    HanhDong::VaoThungRac { duong: den.clone() },
                    loi::trf!("Replace \"{ten}\" at the destination: the old one goes to the Recycle Bin", "Thay \"{ten}\" ở đích: bản cũ vào Thùng rác"),
                    false,
                ));
                let ly_do = loi::trf!("{} and replace \"{ten}\" at the destination", "{} và thay \"{ten}\" ở đích", self.dong_tu());
                self.day(tu, den, ly_do);
                true
            }
            CachGiai::Thay | CachGiai::GiuCaHai => {
                let den = ten_khong_trung(thu_muc_dich, &ten, la_tm, &self.da_dung);
                let ly_do = loi::trf!("{}; keep both, so it is named \"{}\"", "{}; giữ cả hai nên đặt tên \"{}\"", self.dong_tu(), ten_cua(&den));
                self.day(tu, den, ly_do);
                true
            }
        }
    }
}

fn lap_dan<'a>(cac_muc: &[PathBuf], thu_muc_dich: &Path, chuyen: bool, giai: &'a dyn Fn(&TrungTen) -> CachGiai) -> LapDan<'a> {
    let mut lap = LapDan { chuyen, da_dung: HashSet::new(), buoc: Vec::new(), o_san: 0, bo_qua: 0, trung: Vec::new(), giai };
    for tu in cac_muc {
        lap.xet(tu, thu_muc_dich, true);
    }
    lap
}

/// Các chỗ trùng tên (cấp tệp, thư mục cùng tên thì gộp) nếu dán `cac_muc` vào `thu_muc_dich`.
/// Chép vào chính thư mục đang chứa mục thì không tính (luôn giữ cả hai, như Explorer).
pub fn tim_trung_ten(cac_muc: &[PathBuf], thu_muc_dich: &Path, chuyen: bool) -> Vec<TrungTen> {
    lap_dan(cac_muc, thu_muc_dich, chuyen, &|_| CachGiai::BoQua).trung
}

/// Dán / thả / chuyển có giải trùng tên như Explorer: thư mục cùng tên thì gộp (chuyển gộp hết
/// thì xoá thư mục nguồn đã rỗng), tệp trùng thì theo `giai`: thay (bản ở đích vào Thùng rác,
/// hoàn tác được), bỏ qua, hay giữ cả hai (thêm " (2)"). Không có chỗ trùng thì như [`dan`].
pub fn dan_giai(cac_muc: &[PathBuf], thu_muc_dich: &Path, chuyen: bool, giai: &dyn Fn(&TrungTen) -> CachGiai) -> KeHoach {
    let lap = lap_dan(cac_muc, thu_muc_dich, chuyen, giai);
    let mut kh = moi(lap.buoc);
    if lap.o_san > 0 {
        kh.ghi_chu.push(loi::trf!("{} item(s) already in this folder: not moved", "{} mục đã ở sẵn thư mục này: không chuyển", lap.o_san));
    }
    if lap.bo_qua > 0 {
        kh.ghi_chu.push(loi::trf!("Skipped {} file(s) with the same name", "Bỏ qua {} tệp trùng tên", lap.bo_qua));
    }
    kh
}

/// Tên lối tắt kiểu Explorer: "<tên> - Lối tắt.lnk" (ổ đĩa: "Ổ C - Lối tắt.lnk").
pub fn ten_loi_tat(dich: &Path) -> String {
    let ten = match dich.file_name() {
        Some(t) => t.to_string_lossy().into_owned(),
        None => loi::trf!("Drive {}", "Ổ {}", dich.to_string_lossy().chars().next().unwrap_or('_')),
    };
    loi::trf!("{ten} - Shortcut.lnk", "{ten} - Lối tắt.lnk")
}

/// Tạo lối tắt tới từng mục trong `thu_muc_dich` (thả kèm Alt, "Tạo lối tắt ở đây").
pub fn tao_loi_tat(cac_muc: &[PathBuf], thu_muc_dich: &Path) -> KeHoach {
    let mut da_dung = HashSet::new();
    let buoc = cac_muc
        .iter()
        .map(|dich| {
            let duong = ten_khong_trung(thu_muc_dich, &ten_loi_tat(dich), false, &da_dung);
            da_dung.insert(khoa(&duong));
            Buoc::moi(HanhDong::TaoLoiTat { duong, dich: dich.clone() }, loi::ngon_ngu::tr("Create shortcut", "Tạo lối tắt"), false)
        })
        .collect();
    moi(buoc)
}

/// Tạo tệp mới với nội dung cho sẵn (mẫu "Mới ▸" của Windows). Trả kế hoạch và đường dẫn.
pub fn tao_tep_mau(thu_muc: &Path, ten_mac_dinh: &str, noi_dung: Vec<u8>) -> (KeHoach, PathBuf) {
    let duong = ten_khong_trung(thu_muc, ten_mac_dinh, false, &HashSet::new());
    let kh = moi(vec![Buoc::moi(HanhDong::TaoTepMau { duong: duong.clone(), noi_dung }, loi::ngon_ngu::tr("New file from a Windows template", "Tệp mới từ mẫu của Windows"), false)]);
    (kh, duong)
}

/// "Nén thành tệp ZIP": tệp ZIP mới cạnh các mục, mang tên mục đầu (bỏ đuôi), không trùng.
pub fn nen_zip(cac_muc: &[PathBuf], thu_muc: &Path) -> (KeHoach, PathBuf) {
    let goc = cac_muc
        .first()
        .map(|p| if la_thu_muc_that(p) { ten_cua(p) } else { p.file_stem().map(|t| t.to_string_lossy().into_owned()).unwrap_or_else(|| ten_cua(p)) })
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| loi::ngon_ngu::tr("Archive", "Tệp nén").into());
    let den = ten_khong_trung(thu_muc, &format!("{goc}.zip"), false, &HashSet::new());
    let kh = moi(vec![Buoc::moi(HanhDong::NenZip { cac_muc: cac_muc.to_vec(), den: den.clone() }, loi::ngon_ngu::tr("Compress to ZIP file", "Nén thành tệp ZIP"), false)]);
    (kh, den)
}

/// "Giải nén tất cả": vào thư mục mới cạnh tệp ZIP, mang tên tệp (bỏ đuôi), không trùng.
pub fn giai_nen(tep_zip: &Path) -> (KeHoach, PathBuf) {
    let thu_muc = tep_zip.parent().map(Path::to_path_buf).unwrap_or_default();
    let goc = tep_zip.file_stem().map(|t| t.to_string_lossy().into_owned()).filter(|t| !t.is_empty()).unwrap_or_else(|| loi::ngon_ngu::tr("Extracted", "Giải nén").into());
    let den = ten_khong_trung(&thu_muc, &goc, true, &HashSet::new());
    let kh = moi(vec![Buoc::moi(HanhDong::GiaiNen { tu: tep_zip.to_path_buf(), den: den.clone() }, loi::ngon_ngu::tr("Extract all", "Giải nén tất cả"), false)]);
    (kh, den)
}

#[cfg(test)]
mod kiem_thu {
    use super::*;
    use crate::thu_tam::ThuMucTam;
    use crate::{ap_dung, hoan_tac, ViecDaLam};
    use std::fs;

    #[test]
    fn ten_khong_trung_them_hau_to() {
        let tam = ThuMucTam::moi("tt_ten_khong_trung");
        let rong = HashSet::new();
        assert_eq!(ten_khong_trung(&tam.0, "a.txt", false, &rong), tam.p("a.txt"));
        fs::write(tam.p("a.txt"), b"1").unwrap();
        assert_eq!(ten_khong_trung(&tam.0, "a.txt", false, &rong), tam.p("a (2).txt"));
        fs::write(tam.p("a (2).txt"), b"2").unwrap();
        assert_eq!(ten_khong_trung(&tam.0, "a.txt", false, &rong), tam.p("a (3).txt"));
        // Chép "a (2).txt" thì ra "a (3).txt", không ra "a (2) (2).txt".
        assert_eq!(ten_khong_trung(&tam.0, "a (2).txt", false, &rong), tam.p("a (3).txt"));
        // Thư mục có dấu chấm trong tên: không tách đuôi.
        fs::create_dir(tam.p("v1.2")).unwrap();
        assert_eq!(ten_khong_trung(&tam.0, "v1.2", true, &rong), tam.p("v1.2 (2)"));
        // Tên đã được bước trước của cùng kế hoạch lấy.
        let da: HashSet<String> = [khoa(&tam.p("b.txt"))].into_iter().collect();
        assert_eq!(ten_khong_trung(&tam.0, "b.txt", false, &da), tam.p("b (2).txt"));
    }

    #[test]
    fn doi_ten_chan_ten_cam() {
        let tam = ThuMucTam::moi("tt_doi_ten");
        fs::write(tam.p("a.txt"), b"1").unwrap();
        fs::write(tam.p("b.txt"), b"2").unwrap();
        assert!(matches!(doi_ten(&tam.p("a.txt"), "x?.txt"), Err(XungDot::KyTuCam('?'))));
        assert!(matches!(doi_ten(&tam.p("a.txt"), "CON.txt"), Err(XungDot::TenDanhRieng(_))));
        assert!(matches!(doi_ten(&tam.p("a.txt"), "lpt1"), Err(XungDot::TenDanhRieng(_))));
        assert!(matches!(doi_ten(&tam.p("a.txt"), "ten."), Err(XungDot::TenKhongHopLe(_))));
        assert!(matches!(doi_ten(&tam.p("a.txt"), "b.txt"), Err(XungDot::TrungTenDich { .. })));
        assert!(doi_ten(&tam.p("a.txt"), " a.txt ").unwrap().is_none());
        // Chỉ đổi hoa thường: được.
        let kh = doi_ten(&tam.p("a.txt"), "A.txt").unwrap().unwrap();
        let nk = ap_dung(&kh);
        assert!(nk.tron_ven(), "{:?}", nk.loi);
        assert!(fs::read_dir(&tam.0).unwrap().flatten().any(|m| m.file_name() == "A.txt"));
        assert!(hoan_tac(&nk).tron_ven());
    }

    #[test]
    fn tao_moi_roi_hoan_tac() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        let tam = ThuMucTam::moi("tt_tao_moi");
        fs::create_dir(tam.p("Thư mục mới")).unwrap();
        let (kh, tm) = tao_thu_muc(&tam.0, "Thư mục mới");
        assert_eq!(tm, tam.p("Thư mục mới (2)"));
        let (kh2, tep) = tao_tep(&tam.0, "Tệp văn bản mới.txt");
        let (nk, nk2) = (ap_dung(&kh), ap_dung(&kh2));
        assert!(nk.tron_ven() && nk2.tron_ven());
        assert!(tm.is_dir() && fs::metadata(&tep).unwrap().len() == 0);
        // Tệp mới đã có nội dung: hoàn tác giữ lại, không xoá.
        fs::write(&tep, b"da go chu").unwrap();
        let kq = hoan_tac(&nk2);
        assert!(!kq.tron_ven() && tep.exists(), "{kq:?}");
        fs::write(&tep, b"").unwrap();
        assert!(hoan_tac(&nk2).tron_ven() && !tep.exists());
        assert!(hoan_tac(&nk).tron_ven() && !tm.exists());
    }

    #[test]
    fn dan_chep_chuyen_trung_ten_va_vao_chinh_no() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        let tam = ThuMucTam::moi("tt_dan");
        fs::create_dir_all(tam.p("nguon\\tm_con")).unwrap();
        fs::create_dir(tam.p("dich")).unwrap();
        fs::write(tam.p("nguon\\a.txt"), b"aaa").unwrap();
        fs::write(tam.p("nguon\\tm_con\\b.txt"), b"bbbb").unwrap();
        fs::write(tam.p("dich\\a.txt"), b"khac").unwrap();

        // Chép tệp trùng tên và cả thư mục con.
        let kh = dan(&[tam.p("nguon\\a.txt"), tam.p("nguon\\tm_con")], &tam.p("dich"), false);
        assert!(!kh.co_xung_dot(), "{kh}");
        assert_eq!(kh.buoc[0].hanh_dong.dich().unwrap(), &tam.p("dich\\a (2).txt"));
        let nk = ap_dung(&kh);
        assert!(nk.tron_ven(), "{:?}", nk.loi);
        assert_eq!(fs::read(tam.p("dich\\a (2).txt")).unwrap(), b"aaa");
        assert_eq!(fs::read(tam.p("dich\\a.txt")).unwrap(), b"khac", "không ghi đè");
        assert_eq!(fs::read(tam.p("dich\\tm_con\\b.txt")).unwrap(), b"bbbb");
        assert!(tam.p("nguon\\a.txt").exists(), "chép thì nguồn còn");
        assert!(matches!(nk.da_lam[0], ViecDaLam::Chep { .. }));

        // Chép thư mục vào chính nó: xung đột.
        let kh = dan(&[tam.p("nguon")], &tam.p("nguon\\tm_con"), false);
        assert_eq!(kh.buoc[0].xung_dot, Some(XungDot::VaoChinhNo));
        let kh = dan(&[tam.p("nguon")], &tam.p("nguon\\tm_con"), true);
        assert_eq!(kh.buoc[0].xung_dot, Some(XungDot::VaoChinhNo));

        // Chuyển vào chính thư mục đang chứa: bỏ qua.
        let kh = dan(&[tam.p("nguon\\a.txt")], &tam.p("nguon"), true);
        assert!(kh.buoc.is_empty() && kh.ghi_chu.len() == 1);

        // Chuyển rồi hoàn tác.
        let kh = dan(&[tam.p("nguon\\a.txt")], &tam.p("dich"), true);
        assert_eq!(kh.buoc[0].hanh_dong.dich().unwrap(), &tam.p("dich\\a (3).txt"));
        let nk2 = ap_dung(&kh);
        assert!(nk2.tron_ven() && !tam.p("nguon\\a.txt").exists());
        assert!(hoan_tac(&nk2).tron_ven());
        assert_eq!(fs::read(tam.p("nguon\\a.txt")).unwrap(), b"aaa");
        // Bản chép không hoàn tác ở đây (hoàn tác chép = đưa vào Thùng rác; đã thử riêng ở
        // tests\ap_dung_hoan_tac.rs, có khôi phục lại).
    }

    #[test]
    fn xoa_vinh_vien_khong_hoan_tac() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        let tam = ThuMucTam::moi("tt_xoa_vv");
        fs::create_dir_all(tam.p("tm\\con")).unwrap();
        fs::write(tam.p("tm\\con\\x.txt"), b"x").unwrap();
        fs::write(tam.p("y.txt"), b"y").unwrap();
        let kh = xoa(&[tam.p("tm"), tam.p("y.txt")], true);
        let nk = ap_dung(&kh);
        assert!(nk.tron_ven(), "{:?}", nk.loi);
        assert!(!tam.p("tm").exists() && !tam.p("y.txt").exists());
        assert!(!nk.hoan_tac_duoc());
        let nk2 = crate::NhatKy::doc_van_ban(&nk.ghi_van_ban()).unwrap();
        assert_eq!(nk2.da_lam, nk.da_lam);
        let kq = hoan_tac(&nk);
        assert_eq!(kq.so_loi(), 2);
        assert!(kq.viec[0].thong_bao.contains("không hoàn tác được"));
    }

    #[test]
    fn chep_tep_lon_co_tien_do_va_huy() {
        use std::sync::atomic::Ordering;
        let tam = ThuMucTam::moi("tt_chep_huy");
        let nd = vec![3u8; 24 << 20];
        fs::write(tam.p("lon.bin"), &nd).unwrap();
        fs::create_dir(tam.p("dich")).unwrap();
        let kh = dan(&[tam.p("lon.bin")], &tam.p("dich"), false);
        // Huỷ ngay từ đầu: không chép gì, không để lại bản dở.
        let td = crate::TienDo::default();
        td.huy.store(true, Ordering::Relaxed);
        let nk = crate::ap_dung_voi(&kh, &td);
        assert!(nk.da_huy && nk.da_lam.is_empty());
        assert!(!tam.p("dich\\lon.bin").exists());
        // Chép đủ: tiến độ tới tổng.
        let td = crate::TienDo::default();
        let nk = crate::ap_dung_voi(&kh, &td);
        assert!(nk.tron_ven());
        assert_eq!(td.tong.load(Ordering::Relaxed), nd.len() as u64);
        assert_eq!(td.xong.load(Ordering::Relaxed), nd.len() as u64);
        assert_eq!(fs::metadata(tam.p("dich\\lon.bin")).unwrap().len(), nd.len() as u64);
    }

    // ----- Trùng tên: thay / bỏ qua / giữ cả hai / áp cho mọi chỗ / gộp thư mục -----

    fn dung_trung(tam: &ThuMucTam) {
        fs::create_dir_all(tam.p("nguon\\tm")).unwrap();
        fs::create_dir_all(tam.p("dich\\tm")).unwrap();
        fs::write(tam.p("nguon\\a.txt"), b"moi a").unwrap();
        fs::write(tam.p("nguon\\b.txt"), b"moi b").unwrap();
        fs::write(tam.p("nguon\\tm\\x.txt"), b"moi x").unwrap();
        fs::write(tam.p("nguon\\tm\\y.txt"), b"moi y").unwrap();
        fs::write(tam.p("dich\\a.txt"), b"cu a").unwrap();
        fs::write(tam.p("dich\\b.txt"), b"cu b").unwrap();
        fs::write(tam.p("dich\\tm\\x.txt"), b"cu x").unwrap();
    }

    fn nguon(tam: &ThuMucTam) -> Vec<PathBuf> {
        vec![tam.p("nguon\\a.txt"), tam.p("nguon\\b.txt"), tam.p("nguon\\tm")]
    }

    #[test]
    fn tim_trung_ten_gop_thu_muc() {
        let tam = ThuMucTam::moi("tt_tim_trung");
        dung_trung(&tam);
        let trung = tim_trung_ten(&nguon(&tam), &tam.p("dich"), false);
        // a.txt, b.txt và x.txt trong thư mục gộp; y.txt không trùng; thư mục tm không tính.
        let ten: Vec<String> = trung.iter().map(|t| ten_cua(&t.dich)).collect();
        assert_eq!(ten, ["a.txt", "b.txt", "x.txt"]);
        assert_eq!(trung[2].dich, tam.p("dich\\tm\\x.txt"));
        // Chép vào chính thư mục chứa: không hỏi.
        assert!(tim_trung_ten(&[tam.p("dich\\a.txt")], &tam.p("dich"), false).is_empty());
    }

    #[test]
    fn thay_tat_ca_roi_hoan_tac_tra_ban_cu() {
        let tam = ThuMucTam::moi("tt_thay");
        dung_trung(&tam);
        let kh = dan_giai(&nguon(&tam), &tam.p("dich"), false, &|_| CachGiai::Thay);
        assert!(!kh.co_xung_dot(), "{kh}");
        let nk = ap_dung(&kh);
        assert!(nk.tron_ven(), "{:?}", nk.loi);
        assert_eq!(fs::read(tam.p("dich\\a.txt")).unwrap(), b"moi a");
        assert_eq!(fs::read(tam.p("dich\\tm\\x.txt")).unwrap(), b"moi x");
        assert_eq!(fs::read(tam.p("dich\\tm\\y.txt")).unwrap(), b"moi y");
        let kq = hoan_tac(&nk);
        assert!(kq.tron_ven(), "{kq:?}");
        // Bản cũ ở đích trở về từ Thùng rác; bản chép đi vào Thùng rác.
        assert_eq!(fs::read(tam.p("dich\\a.txt")).unwrap(), b"cu a");
        assert_eq!(fs::read(tam.p("dich\\tm\\x.txt")).unwrap(), b"cu x");
        assert!(!tam.p("dich\\tm\\y.txt").exists());
        assert_eq!(fs::read(tam.p("nguon\\a.txt")).unwrap(), b"moi a");
    }

    #[test]
    fn bo_qua_va_giu_ca_hai() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        let tam = ThuMucTam::moi("tt_bo_qua");
        dung_trung(&tam);
        let kh = dan_giai(&nguon(&tam), &tam.p("dich"), false, &|_| CachGiai::BoQua);
        // Chỉ y.txt được chép (vào thư mục gộp).
        assert_eq!(kh.buoc.len(), 1, "{kh}");
        assert_eq!(kh.buoc[0].hanh_dong.dich().unwrap(), &tam.p("dich\\tm\\y.txt"));
        assert!(kh.ghi_chu.iter().any(|g| g.contains("Bỏ qua 3")));
        let kh = dan_giai(&nguon(&tam), &tam.p("dich"), false, &|_| CachGiai::GiuCaHai);
        let dich: Vec<String> = kh.buoc.iter().map(|b| ten_cua(b.hanh_dong.dich().unwrap())).collect();
        assert_eq!(dich, ["a (2).txt", "b (2).txt", "x (2).txt", "y.txt"]);
        let nk = ap_dung(&kh);
        assert!(nk.tron_ven(), "{:?}", nk.loi);
        assert_eq!(fs::read(tam.p("dich\\a.txt")).unwrap(), b"cu a");
        assert_eq!(fs::read(tam.p("dich\\a (2).txt")).unwrap(), b"moi a");
        assert_eq!(fs::read(tam.p("dich\\tm\\x (2).txt")).unwrap(), b"moi x");
    }

    #[test]
    fn chon_tung_tep_va_lam_tuong_tu() {
        let tam = ThuMucTam::moi("tt_tung_tep");
        dung_trung(&tam);
        // "Để tôi chọn từng tệp": a thay, b bỏ qua, x giữ cả hai.
        let chon = |t: &TrungTen| match ten_cua(&t.nguon).as_str() {
            "a.txt" => CachGiai::Thay,
            "b.txt" => CachGiai::BoQua,
            _ => CachGiai::GiuCaHai,
        };
        let kh = dan_giai(&nguon(&tam), &tam.p("dich"), false, &chon);
        let nk = ap_dung(&kh);
        assert!(nk.tron_ven(), "{:?}", nk.loi);
        assert_eq!(fs::read(tam.p("dich\\a.txt")).unwrap(), b"moi a");
        assert_eq!(fs::read(tam.p("dich\\b.txt")).unwrap(), b"cu b");
        assert!(!tam.p("dich\\b (2).txt").exists());
        assert_eq!(fs::read(tam.p("dich\\tm\\x (2).txt")).unwrap(), b"moi x");
        assert!(hoan_tac(&nk).tron_ven());
        // "Làm tương tự cho N xung đột còn lại": chỗ đầu hỏi riêng (bỏ qua), mọi chỗ sau thay.
        let dem = std::cell::Cell::new(0);
        let lam_tuong_tu = |_: &TrungTen| {
            dem.set(dem.get() + 1);
            if dem.get() == 1 {
                CachGiai::BoQua
            } else {
                CachGiai::Thay
            }
        };
        let kh = dan_giai(&nguon(&tam), &tam.p("dich"), false, &lam_tuong_tu);
        assert_eq!(dem.get(), 3);
        let thay: Vec<String> = kh
            .buoc
            .iter()
            .filter_map(|b| match &b.hanh_dong {
                HanhDong::VaoThungRac { duong } => Some(ten_cua(duong)),
                _ => None,
            })
            .collect();
        assert_eq!(thay, ["b.txt", "x.txt"]);
    }

    #[test]
    fn chuyen_gop_thu_muc_xoa_nguon_rong_va_hoan_tac() {
        let tam = ThuMucTam::moi("tt_chuyen_gop");
        dung_trung(&tam);
        let kh = dan_giai(&[tam.p("nguon\\tm")], &tam.p("dich"), true, &|_| CachGiai::GiuCaHai);
        assert!(matches!(kh.buoc.last().unwrap().hanh_dong, HanhDong::XoaThuMucRong { .. }), "{kh}");
        let nk = ap_dung(&kh);
        assert!(nk.tron_ven(), "{:?}", nk.loi);
        assert!(!tam.p("nguon\\tm").exists());
        assert_eq!(fs::read(tam.p("dich\\tm\\x (2).txt")).unwrap(), b"moi x");
        assert_eq!(fs::read(tam.p("dich\\tm\\y.txt")).unwrap(), b"moi y");
        assert!(hoan_tac(&nk).tron_ven());
        assert_eq!(fs::read(tam.p("nguon\\tm\\x.txt")).unwrap(), b"moi x");
        assert_eq!(fs::read(tam.p("nguon\\tm\\y.txt")).unwrap(), b"moi y");
        assert_eq!(fs::read(tam.p("dich\\tm\\x.txt")).unwrap(), b"cu x");
        assert!(!tam.p("dich\\tm\\y.txt").exists());
        // Bỏ qua một tệp: thư mục nguồn còn tệp đó nên không xoá.
        let kh = dan_giai(&[tam.p("nguon\\tm")], &tam.p("dich"), true, &|_| CachGiai::BoQua);
        assert!(!kh.buoc.iter().any(|b| matches!(b.hanh_dong, HanhDong::XoaThuMucRong { .. })));
        let nk = ap_dung(&kh);
        assert!(nk.tron_ven(), "{:?}", nk.loi);
        assert!(tam.p("nguon\\tm\\x.txt").exists() && !tam.p("nguon\\tm\\y.txt").exists());
        // Chuyển thư mục vào chính nó vẫn bị chặn.
        let kh = dan_giai(&[tam.p("nguon")], &tam.p("nguon\\tm"), true, &|_| CachGiai::Thay);
        assert_eq!(kh.buoc[0].xung_dot, Some(XungDot::VaoChinhNo));
    }

    // ----- Làm lại (Ctrl+Y) từng loại việc -----

    /// Làm, hoàn tác, rồi làm lại theo nhật ký; trả nhật ký lần làm lại.
    fn lam_hoan_tac_lam_lai(kh: &KeHoach) -> crate::NhatKy {
        let nk = ap_dung(kh);
        assert!(nk.tron_ven(), "{:?}", nk.loi);
        let kq = hoan_tac(&nk);
        assert!(kq.tron_ven(), "{kq:?}");
        let lai = crate::ke_hoach_lam_lai(&nk);
        assert!(!lai.co_xung_dot(), "{lai}");
        assert_eq!(lai.buoc.len(), nk.da_lam.len());
        let nk2 = ap_dung(&lai);
        assert!(nk2.tron_ven(), "{:?}", nk2.loi);
        nk2
    }

    #[test]
    fn lam_lai_doi_ten_chuyen_tao_moi() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        let tam = ThuMucTam::moi("tt_lam_lai_1");
        fs::create_dir(tam.p("dich")).unwrap();
        fs::write(tam.p("a.txt"), b"a").unwrap();
        lam_hoan_tac_lam_lai(&doi_ten(&tam.p("a.txt"), "b.txt").unwrap().unwrap());
        assert!(tam.p("b.txt").exists() && !tam.p("a.txt").exists());
        lam_hoan_tac_lam_lai(&dan(&[tam.p("b.txt")], &tam.p("dich"), true));
        assert!(tam.p("dich\\b.txt").exists() && !tam.p("b.txt").exists());
        lam_hoan_tac_lam_lai(&tao_thu_muc(&tam.0, "Thư mục mới").0);
        assert!(tam.p("Thư mục mới").is_dir());
        lam_hoan_tac_lam_lai(&tao_tep(&tam.0, "Tệp mới.txt").0);
        assert!(tam.p("Tệp mới.txt").is_file());
        let (kh, duong) = tao_tep_mau(&tam.0, "Mẫu.docx", b"PK mau".to_vec());
        let nk = lam_hoan_tac_lam_lai(&kh);
        assert_eq!(fs::read(&duong).unwrap(), b"PK mau");
        // Nhật ký đọc lại từ văn bản không có nội dung mẫu: không làm lại bước đó.
        let doc = crate::NhatKy::doc_van_ban(&nk.ghi_van_ban()).unwrap();
        assert!(hoan_tac(&doc).tron_ven() && !duong.exists());
        let lai = crate::ke_hoach_lam_lai(&doc);
        assert!(lai.buoc.is_empty() && lai.ghi_chu.len() == 1);
    }

    #[test]
    fn lam_lai_chep_dan_va_xoa_vao_thung_rac() {
        let tam = ThuMucTam::moi("tt_lam_lai_2");
        fs::create_dir_all(tam.p("nguon\\tm")).unwrap();
        fs::create_dir(tam.p("dich")).unwrap();
        fs::write(tam.p("nguon\\a.txt"), b"a").unwrap();
        fs::write(tam.p("nguon\\tm\\b.txt"), b"b").unwrap();
        // Dán (chép) cả tệp lẫn thư mục.
        lam_hoan_tac_lam_lai(&dan(&[tam.p("nguon\\a.txt"), tam.p("nguon\\tm")], &tam.p("dich"), false));
        assert_eq!(fs::read(tam.p("dich\\tm\\b.txt")).unwrap(), b"b");
        // Xoá vào Thùng rác: hoàn tác khôi phục, làm lại xoá lần nữa.
        let nk = lam_hoan_tac_lam_lai(&xoa(&[tam.p("dich\\a.txt")], false));
        assert!(!tam.p("dich\\a.txt").exists());
        assert!(hoan_tac(&nk).tron_ven() && tam.p("dich\\a.txt").exists());
        // Thay khi dán: làm lại thay lần nữa.
        fs::write(tam.p("nguon\\a.txt"), b"a moi").unwrap();
        let kh = dan_giai(&[tam.p("nguon\\a.txt")], &tam.p("dich"), false, &|_| CachGiai::Thay);
        lam_hoan_tac_lam_lai(&kh);
        assert_eq!(fs::read(tam.p("dich\\a.txt")).unwrap(), b"a moi");
    }

    #[test]
    fn nen_giai_nen_va_loi_tat_hoan_tac_lam_lai() {
        loi::ngon_ngu::dat(loi::ngon_ngu::NgonNgu::Vi);
        let tam = ThuMucTam::moi("tt_nen_lnk");
        fs::create_dir(tam.p("tm")).unwrap();
        fs::write(tam.p("tm\\a.txt"), b"noi dung").unwrap();
        let (kh, zip) = nen_zip(&[tam.p("tm")], &tam.0);
        assert_eq!(zip, tam.p("tm.zip"));
        lam_hoan_tac_lam_lai(&kh);
        assert!(zip.is_file());
        let (kh, ra) = giai_nen(&zip);
        // Đã có thư mục "tm" nên giải nén vào "tm (2)".
        assert_eq!(ra, tam.p("tm (2)"));
        lam_hoan_tac_lam_lai(&kh);
        assert_eq!(fs::read(tam.p("tm (2)\\tm\\a.txt")).unwrap(), b"noi dung");
        let kh = tao_loi_tat(&[tam.p("tm\\a.txt")], &tam.0);
        assert_eq!(kh.buoc[0].hanh_dong.dich().unwrap(), &tam.p("a.txt - Lối tắt.lnk"));
        lam_hoan_tac_lam_lai(&kh);
        assert!(fs::metadata(tam.p("a.txt - Lối tắt.lnk")).unwrap().len() > 0);
    }
}
