//! Tham số dòng lệnh của bộ cài / bộ gỡ (ở thư viện để kiểm thử được: tệp
//! chạy bo_cai.exe có manifest requireAdministrator nên không chạy kiểm thử được).

use crate::ke_hoach::ThanhPhan;
use std::path::PathBuf;

pub const HUONG_DAN: &str = "\
Cài đặt Quản lý tệp (cho cả máy; Windows hỏi quyền quản trị một lần)
  (không tham số)            mở trình cài đặt từng bước (đã cài thì mở trang Sửa đổi / Cài lại / Gỡ)
  /S, --im-lang              không giao diện, không hỏi gì (cài; với --sua: sửa đổi; với --go: gỡ)
  --thu-muc=<thư mục>        nơi cài (mặc định C:\\Program Files\\QuanLyTep). Ngoài Program Files
                             thì thư mục phải mới hoặc trống, thư mục cha có sẵn và chỉ quản trị
                             đổi được; bộ cài khoá quyền chỉ cho quản trị ghi
  --khong-chi-muc            không cài chỉ mục nhanh (tác vụ tự chạy khi đăng nhập); --chi-muc: có
  --khong-loi-tat-start      không tạo lối tắt menu Start; --loi-tat-start: có
  --loi-tat-desktop          tạo lối tắt trên màn hình nền chung; --khong-loi-tat-desktop: không
  --mo-thu-muc-mac-dinh      bật «Mở thư mục bằng Quản lý tệp thay File Explorer» cho người đang
                             đăng nhập; --tat-mo-thu-muc: tắt. Không ghi cờ nào thì để như đang có
  --khong-mo                 không mở ứng dụng sau khi cài
  --sua                      sửa đổi thành phần của bản đang cài (không chép lại tệp)
  --go                       gỡ (có cửa sổ hỏi; thêm /S thì gỡ không giao diện)
  --xoa-du-lieu              (gỡ) xoá cả cài đặt cá nhân %LOCALAPPDATA%\\QuanLyTep; mặc định giữ
  --giu-chi-muc              (gỡ) giữ chỉ mục nhanh đã lập ở %ProgramData%\\QuanLyTep; mặc định xoá
  --cho <giây>               (im lặng) Quản lý tệp đang mở thì chờ đóng tối đa bấy nhiêu giây (mặc định 30)
  --thu-khong-ghi            chỉ in mọi bước sẽ làm với đúng các tuỳ chọn trên, không ghi gì,
                             không cần quyền quản trị
  --tu-chup <tệp.png> [--trang <số>]   vẽ cửa sổ ngoài màn hình, không kích hoạt, chụp ra PNG rồi
                             thoát (không cài gì); --trang chọn trang 0..8 của trình cài đặt
Thành phần không ghi cờ: cài mới thì theo mặc định (chỉ mục nhanh, lối tắt Start); cài lại,
cập nhật, sửa đổi thì giữ như bản đang cài.
Tên cũ vẫn nhận: --loi-tat-man-hinh (= --loi-tat-desktop), --mo-thu-muc (= --mo-thu-muc-mac-dinh).
Mã thoát: 0 xong, 1 lỗi, 2 sai tham số, 3 tệp cài hỏng, 5 Quản lý tệp đang mở.";

#[derive(Debug, Default)]
pub struct ThamSo {
    pub im_lang: bool,
    pub khong_mo: bool,
    pub thu_muc: Option<PathBuf>,
    pub chi_muc: Option<bool>,
    pub loi_tat_start: Option<bool>,
    pub loi_tat_man_hinh: Option<bool>,
    pub mo_thu_muc: Option<bool>,
    pub sua: bool,
    pub go: bool,
    pub xoa_du_lieu: bool,
    pub giu_chi_muc: bool,
    pub cho_giay: u64,
    pub tu_chup: Option<PathBuf>,
    pub trang: Option<i32>,
    pub thu_khong_ghi: bool,
}

impl ThamSo {
    /// Thành phần chọn theo cờ; cờ nào không ghi thì lấy `mac_dinh` (cài mới:
    /// [`ThanhPhan::MAC_DINH`]; đã cài: thành phần của bản đang cài).
    pub fn thanh_phan(&self, mac_dinh: ThanhPhan) -> ThanhPhan {
        ThanhPhan {
            chi_muc: self.chi_muc.unwrap_or(mac_dinh.chi_muc),
            loi_tat_start: self.loi_tat_start.unwrap_or(mac_dinh.loi_tat_start),
            loi_tat_man_hinh: self.loi_tat_man_hinh.unwrap_or(mac_dinh.loi_tat_man_hinh),
        }
    }
}

pub fn doc_tham_so(mut it: impl Iterator<Item = String>) -> Result<ThamSo, String> {
    let mut ts = ThamSo { cho_giay: 30, ..Default::default() };
    while let Some(co) = it.next() {
        // `--ten=giá trị` hay `--ten giá trị`.
        let (ten, gan) = match co.split_once('=') {
            Some((t, g)) if t.starts_with("--") => (t.to_string(), Some(g.to_string())),
            _ => (co.clone(), None),
        };
        let mut gia_tri = |vi_du: &str| -> Result<String, String> {
            match gan.clone() {
                Some(g) => Ok(g),
                None => it.next().ok_or_else(|| format!("{ten} cần {vi_du}")),
            }
        };
        match ten.as_str() {
            "--im-lang" | "/S" | "/s" | "/SILENT" | "/silent" => ts.im_lang = true,
            "--khong-mo" => ts.khong_mo = true,
            "--thu-muc" => {
                let g = gia_tri("đường dẫn thư mục")?;
                let g = g.trim().trim_matches('"').trim_end_matches('\\');
                if g.is_empty() {
                    return Err("--thu-muc cần đường dẫn thư mục".into());
                }
                ts.thu_muc = Some(PathBuf::from(if g.len() == 2 && g.ends_with(':') { format!("{g}\\") } else { g.to_string() }));
            }
            "--chi-muc" => ts.chi_muc = Some(true),
            "--khong-chi-muc" => ts.chi_muc = Some(false),
            "--loi-tat-start" => ts.loi_tat_start = Some(true),
            "--khong-loi-tat-start" => ts.loi_tat_start = Some(false),
            "--loi-tat-desktop" | "--loi-tat-man-hinh" => ts.loi_tat_man_hinh = Some(true),
            "--khong-loi-tat-desktop" | "--khong-loi-tat-man-hinh" => ts.loi_tat_man_hinh = Some(false),
            "--mo-thu-muc-mac-dinh" | "--mo-thu-muc" => ts.mo_thu_muc = Some(true),
            "--tat-mo-thu-muc" => ts.mo_thu_muc = Some(false),
            "--sua" => ts.sua = true,
            "--go" => ts.go = true,
            "--xoa-du-lieu" => ts.xoa_du_lieu = true,
            "--giu-chi-muc" => ts.giu_chi_muc = true,
            "--cho" => ts.cho_giay = gia_tri("số giây")?.parse().map_err(|_| "--cho cần số giây")?,
            "--tu-chup" => ts.tu_chup = Some(PathBuf::from(gia_tri("tên tệp")?)),
            "--trang" => ts.trang = Some(gia_tri("số trang")?.parse().ok().filter(|t| (0..=8).contains(t)).ok_or("--trang cần số 0..8")?),
            "--thu-khong-ghi" => ts.thu_khong_ghi = true,
            "--help" | "-h" | "/?" => return Err(HUONG_DAN.into()),
            khac => return Err(format!("Không biết tham số «{khac}»\n{HUONG_DAN}")),
        }
    }
    if ts.go && ts.sua {
        return Err("Chọn một: --go hoặc --sua.".into());
    }
    Ok(ts)
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    fn doc(s: &[&str]) -> Result<ThamSo, String> {
        doc_tham_so(s.iter().map(|x| x.to_string()))
    }

    #[test]
    fn doc_co() {
        let t = doc(&["--im-lang", "--khong-mo", "--mo-thu-muc"]).unwrap();
        assert!(t.im_lang && t.khong_mo && !t.go);
        assert_eq!(t.mo_thu_muc, Some(true));
        assert_eq!(t.cho_giay, 30);
        let t = doc(&["--go", "--im-lang", "--cho", "0"]).unwrap();
        assert!(t.go && t.im_lang && !t.xoa_du_lieu && t.cho_giay == 0 && !t.thu_khong_ghi);
        let t = doc(&["--thu-khong-ghi", "--go", "--xoa-du-lieu", "--giu-chi-muc"]).unwrap();
        assert!(t.thu_khong_ghi && t.go && t.xoa_du_lieu && t.giu_chi_muc);
        assert_eq!(doc(&["--tat-mo-thu-muc"]).unwrap().mo_thu_muc, Some(false));
        assert!(doc(&["--la"]).is_err());
        assert!(doc(&["--cho", "x"]).is_err());
        assert!(doc(&["--go", "--sua"]).is_err());
    }

    #[test]
    fn co_moi_va_thanh_phan() {
        let t = doc(&["/S", r#"--thu-muc="E:\Ung dung\QuanLyTep\""#, "--khong-chi-muc", "--loi-tat-desktop", "--mo-thu-muc-mac-dinh"]).unwrap();
        assert!(t.im_lang);
        assert_eq!(t.thu_muc, Some(PathBuf::from(r"E:\Ung dung\QuanLyTep")));
        assert_eq!(t.mo_thu_muc, Some(true));
        assert_eq!(t.thanh_phan(ThanhPhan::MAC_DINH), ThanhPhan { chi_muc: false, loi_tat_start: true, loi_tat_man_hinh: true });
        // Không ghi cờ: giữ như bản đang cài.
        let dang = ThanhPhan { chi_muc: false, loi_tat_start: false, loi_tat_man_hinh: true };
        assert_eq!(doc(&["--sua"]).unwrap().thanh_phan(dang), dang);
        let t = doc(&["--sua", "--chi-muc", "--khong-loi-tat-desktop", "--loi-tat-start"]).unwrap();
        assert_eq!(t.thanh_phan(dang), ThanhPhan { chi_muc: true, loi_tat_start: true, loi_tat_man_hinh: false });
        assert_eq!(doc(&["--thu-muc", r"D:\QLT"]).unwrap().thu_muc, Some(PathBuf::from(r"D:\QLT")));
        assert!(doc(&["--thu-muc="]).is_err());
        assert!(doc(&["--thu-muc"]).is_err());
        assert_eq!(doc(&["--tu-chup", "a.png", "--trang=3"]).unwrap().trang, Some(3));
        assert!(doc(&["--trang", "9"]).is_err());
    }
}
