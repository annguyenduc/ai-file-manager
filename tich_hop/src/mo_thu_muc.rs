//! Tuỳ chọn "Mở thư mục bằng Quản lý tệp" (mặc định TẮT), chỉ trong
//! `HKCU\Software\Classes`, không cần quyền quản trị.
//!
//! Cách làm (nguồn ghi trong DOC_TRUOC và báo cáo):
//! - `Directory` (thư mục trên đĩa) và `Drive` (ổ đĩa): thêm động từ `open` vào
//!   `HKCU\Software\Classes\<Directory|Drive>\shell` và đặt nó làm động từ mặc định
//!   (giá trị mặc định của khoá `shell`). Đây là cách Explorer++ làm (chế độ
//!   "thư mục trên đĩa": `Directory\shell`, lệnh `"exe" "%1"`), cùng cách được
//!   khuyên cho Total Commander (Directory và Drive, tên động từ `open`), theo
//!   tài liệu Microsoft: động từ mặc định là giá trị mặc định của khoá `shell`,
//!   HKCU\Software\Classes đè lên HKLM trong HKEY_CLASSES_ROOT. Đặt tên `open`
//!   để cả lời gọi `ShellExecute(…, "open", thư mục)` của ứng dụng khác cũng
//!   tới đây. KHÔNG đụng `Folder`: Folder gồm cả thư mục ảo (Control Panel,
//!   Thùng rác, This PC) mà Quản lý tệp không mở được; các động từ `explore`,
//!   `opennewwindow` của Folder vẫn là File Explorer (lối thoát cho người dùng).
//! - Win+E: `HKCU\Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow\command`
//!   với `DelegateExecute` rỗng, như ứng dụng Files làm. Trên các bản Windows 11
//!   mới (26200 trở lên), Windows bỏ qua khoá này cho Win+E (Files #19192), nên
//!   đây chỉ là "làm được thì làm".
//!
//! Trước khi ghi, giá trị cũ của từng giá trị sẽ ghi và việc từng khoá có sẵn
//! hay chưa được lưu vào giá trị `MoThuMucSaoLuu` của khoá riêng người dùng
//! `HKCU\Software\QuanLyTep` ([`crate::noi_cai::KHOA_CA_NHAN`]), nên bật / tắt
//! trong ứng dụng không cần quyền quản trị dù ứng dụng cài cho cả máy. Bộ cài
//! cũ (cho riêng người dùng) để bản sao lưu ở mục gỡ trong HKCU
//! ([`crate::noi_cai::KHOA_GO`]): chỗ đó vẫn đọc được; bật lại thì chuyển sang
//! chỗ mới. Tắt thì trả lại đúng như cũ: giá trị cũ ghi lại,
//! giá trị mới thêm thì xoá, khoá mình tạo thì xoá nếu đã rỗng. Giá trị nào đã
//! bị chương trình khác đổi sau đó thì để nguyên (không giành lại).

use crate::dang_ky::{cac_khoa_cha, DangKy, GiaTri};
use crate::noi_cai::{KHOA_CA_NHAN, KHOA_GO};
use std::path::Path;

/// Giá trị (trong `HKCU\Software\QuanLyTep`) giữ bản sao lưu; có giá trị này
/// nghĩa là tuỳ chọn đang bật.
pub const TEN_SAO_LUU: &str = "MoThuMucSaoLuu";
/// Lớp của Windows mà Win+E mở (cửa sổ File Explorer mới).
pub const CLSID_WIN_E: &str = "{52205fd8-5dfb-447d-801a-d0b52f2e83e1}";
/// Cờ đánh dấu lần chạy do Windows gọi (để ứng dụng biết mà lùi về File Explorer khi hỏng).
pub const CO_TU_WINDOWS: &str = "--tu-windows";
/// Chữ của động từ trong menu chuột phải.
pub const CHU_DONG_TU: &str = "Mở bằng Quản lý tệp";
const DAU_SAO_LUU: &str = "QLT-SAOLUU 1";

/// Lệnh mở một thư mục / ổ đĩa (`%1` là đường dẫn).
pub fn lenh_mo(exe: &Path) -> String {
    format!("\"{}\" {CO_TU_WINDOWS} \"%1\"", exe.display())
}

/// Lệnh cho Win+E (không có đường dẫn: mở Trang chủ).
pub fn lenh_win_e(exe: &Path) -> String {
    format!("\"{}\" {CO_TU_WINDOWS}", exe.display())
}

/// Một giá trị tuỳ chọn này ghi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ghi {
    pub khoa: String,
    pub ten: &'static str,
    pub gia_tri: String,
}

/// Mọi giá trị tuỳ chọn ghi, theo thứ tự ghi.
pub fn cac_gia_tri(exe: &Path) -> Vec<Ghi> {
    let mut ra = Vec::new();
    let mut them = |khoa: String, ten: &'static str, gia_tri: String| ra.push(Ghi { khoa, ten, gia_tri });
    for lop in ["Directory", "Drive"] {
        let shell = format!(r"Software\Classes\{lop}\shell");
        them(format!(r"{shell}\open"), "", CHU_DONG_TU.to_string());
        them(format!(r"{shell}\open\command"), "", lenh_mo(exe));
        // HKCU và HKLM gộp từng giá trị một: ghi rỗng để không giá trị
        // DelegateExecute nào khác (của HKLM) chen vào.
        them(format!(r"{shell}\open\command"), "DelegateExecute", String::new());
        // Đặt làm động từ mặc định sau cùng, khi lệnh đã sẵn.
        them(shell, "", "open".to_string());
    }
    let win_e = format!(r"Software\Classes\CLSID\{CLSID_WIN_E}\shell\opennewwindow\command");
    them(win_e.clone(), "", lenh_win_e(exe));
    them(win_e, "DelegateExecute", String::new());
    ra
}

/// Giá trị hiện có là do tuỳ chọn này ghi (với bất kỳ đường dẫn exe nào).
fn la_cua_minh(g: &Ghi, hien_tai: &str) -> bool {
    if g.gia_tri.contains(CO_TU_WINDOWS) {
        hien_tai.contains(CO_TU_WINDOWS) && hien_tai.to_lowercase().contains("quanlytep")
    } else {
        hien_tai == g.gia_tri
    }
}

/// Bản sao lưu: khoá nào có sẵn, giá trị nào có sẵn (kèm giá trị cũ).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SaoLuu {
    /// (khoá, đã có trước khi bật).
    pub khoa: Vec<(String, bool)>,
    /// (khoá, tên giá trị, giá trị cũ; `None` là chưa có).
    pub gia_tri: Vec<(String, String, Option<GiaTri>)>,
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn tu_hex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

impl SaoLuu {
    /// Chụp trạng thái hiện tại của mọi khoá, giá trị sắp ghi.
    pub fn chup(dk: &dyn DangKy, exe: &Path) -> SaoLuu {
        let ghi = cac_gia_tri(exe);
        let mut sl = SaoLuu::default();
        for g in &ghi {
            // Từ cấp dưới Software\Classes trở xuống (Software\Classes luôn có).
            for khoa in cac_khoa_cha(&g.khoa).into_iter().skip(2) {
                if !sl.khoa.iter().any(|(k, _)| k.eq_ignore_ascii_case(&khoa)) {
                    let co = dk.co_khoa(&khoa);
                    sl.khoa.push((khoa, co));
                }
            }
            if !sl.gia_tri.iter().any(|(k, t, _)| k.eq_ignore_ascii_case(&g.khoa) && t.eq_ignore_ascii_case(g.ten)) {
                sl.gia_tri.push((g.khoa.clone(), g.ten.to_string(), dk.doc(&g.khoa, g.ten)));
            }
        }
        sl
    }

    pub fn ma_hoa(&self) -> String {
        let mut s = format!("{DAU_SAO_LUU}\n");
        for (k, co) in &self.khoa {
            s += &format!("K\t{}\t{k}\n", u8::from(*co));
        }
        for (k, t, g) in &self.gia_tri {
            let cu = match g {
                Some(g) => format!("{}:{}", g.kieu, hex(&g.du_lieu)),
                None => "-".to_string(),
            };
            s += &format!("V\t{k}\t{t}\t{cu}\n");
        }
        s
    }

    pub fn giai_ma(s: &str) -> Option<SaoLuu> {
        let mut dong = s.lines();
        if dong.next()? != DAU_SAO_LUU {
            return None;
        }
        let mut sl = SaoLuu::default();
        for d in dong.filter(|d| !d.is_empty()) {
            let p: Vec<&str> = d.split('\t').collect();
            match p.as_slice() {
                ["K", co, k] => sl.khoa.push((k.to_string(), *co == "1")),
                ["V", k, t, cu] => {
                    let cu = if *cu == "-" {
                        None
                    } else {
                        let (kieu, du_lieu) = cu.split_once(':')?;
                        Some(GiaTri { kieu: kieu.parse().ok()?, du_lieu: tu_hex(du_lieu)? })
                    };
                    sl.gia_tri.push((k.to_string(), t.to_string(), cu));
                }
                _ => return None,
            }
        }
        Some(sl)
    }
}

/// Tuỳ chọn đang bật (có bản sao lưu, ở chỗ mới hoặc ở chỗ của bộ cài cũ).
pub fn dang_bat(dk: &dyn DangKy) -> bool {
    dk.doc(KHOA_CA_NHAN, TEN_SAO_LUU).is_some() || dk.doc(KHOA_GO, TEN_SAO_LUU).is_some()
}

/// Bản sao lưu ở chỗ của bộ cài cũ thì chuyển sang chỗ mới.
fn chuyen_sao_luu_cu(dk: &dyn DangKy) -> Result<(), String> {
    if dk.doc(KHOA_CA_NHAN, TEN_SAO_LUU).is_some() {
        return Ok(());
    }
    if let Some(cu) = dk.doc(KHOA_GO, TEN_SAO_LUU) {
        dk.ghi(KHOA_CA_NHAN, TEN_SAO_LUU, &cu)?;
        dk.xoa_gia_tri(KHOA_GO, TEN_SAO_LUU)?;
    }
    Ok(())
}

/// Các giá trị đang trỏ về đúng `exe` này.
pub fn dang_tro_ve(dk: &dyn DangKy, exe: &Path) -> bool {
    cac_gia_tri(exe).iter().all(|g| dk.doc_chuoi(&g.khoa, g.ten).as_deref() == Some(g.gia_tri.as_str()))
}

/// Bật: lưu giá trị cũ (nếu chưa lưu) rồi ghi. Người gọi tự kiểm `exe` là bản
/// đã cài (ứng dụng: `noi_cai::la_ban_da_cai` với mục gỡ HKLM; bộ cài: vừa cài xong).
pub fn bat(dk: &dyn DangKy, exe: &Path) -> Result<(), String> {
    chuyen_sao_luu_cu(dk)?;
    if !dang_bat(dk) {
        // Lưu trước khi ghi: lỡ dừng giữa chừng thì vẫn trả lại được.
        let sl = SaoLuu::chup(dk, exe);
        dk.ghi(KHOA_CA_NHAN, TEN_SAO_LUU, &GiaTri::chuoi(&sl.ma_hoa()))?;
    }
    for g in cac_gia_tri(exe) {
        dk.ghi(&g.khoa, g.ten, &GiaTri::chuoi(&g.gia_tri))?;
    }
    Ok(())
}

/// Tắt: trả lại như trước khi bật. Trả `true` nếu đã có gì để trả.
pub fn tat(dk: &dyn DangKy) -> Result<bool, String> {
    let Some(chu) = dk.doc_chuoi(KHOA_CA_NHAN, TEN_SAO_LUU).or_else(|| dk.doc_chuoi(KHOA_GO, TEN_SAO_LUU)) else {
        return Ok(false);
    };
    let sl = SaoLuu::giai_ma(&chu).ok_or(loi::ngon_ngu::tr(
        "The backup of the open-folders option is damaged; see DOC_TRUOC.txt to restore it by hand.",
        "Bản sao lưu tuỳ chọn mở thư mục bị hỏng; xem DOC_TRUOC.txt để trả lại bằng tay.",
    ))?;
    // Mẫu giá trị mình ghi (đường dẫn exe không quan trọng khi so).
    let mau = cac_gia_tri(Path::new("quanlytep.exe"));
    for (k, t, cu) in sl.gia_tri.iter().rev() {
        let Some(g) = mau.iter().find(|g| g.khoa.eq_ignore_ascii_case(k) && g.ten.eq_ignore_ascii_case(t)) else { continue };
        let hien_tai = dk.doc(k, t);
        let cua_minh = hien_tai.as_ref().and_then(GiaTri::thanh_chuoi).map(|s| la_cua_minh(g, &s)).unwrap_or(false);
        if !cua_minh {
            // Đã có chương trình khác đổi: để nguyên.
            continue;
        }
        match cu {
            Some(cu) => dk.ghi(k, t, cu)?,
            None => dk.xoa_gia_tri(k, t)?,
        }
    }
    // Khoá mình tạo: xoá từ sâu lên, chỉ khi đã rỗng.
    let mut tao: Vec<&String> = sl.khoa.iter().filter(|(_, co)| !co).map(|(k, _)| k).collect();
    tao.sort_by_key(|k| std::cmp::Reverse(k.matches('\\').count()));
    for k in tao {
        dk.xoa_khoa_neu_rong(k)?;
    }
    dk.xoa_gia_tri(KHOA_CA_NHAN, TEN_SAO_LUU)?;
    dk.xoa_khoa_neu_rong(KHOA_CA_NHAN)?;
    dk.xoa_gia_tri(KHOA_GO, TEN_SAO_LUU)?;
    Ok(true)
}

/// Báo Windows rằng liên kết tệp đã đổi (để File Explorer đọc lại ngay).
#[cfg(windows)]
pub fn bao_windows() {
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    // SAFETY: SHCNE_ASSOCCHANGED không cần tham số mục.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()) };
}

#[cfg(test)]
mod kiem_thu {
    use super::*;
    use crate::dang_ky::DangKyGia;

    fn may_mau() -> DangKyGia {
        // Giống máy thật: HKCU đã có Directory\shell (không giá trị mặc định,
        // một động từ của chương trình khác), Drive\shell có giá trị mặc định
        // riêng, chưa có Classes\CLSID\{…}.
        let dk = DangKyGia::default();
        dk.ghi(r"Software\Classes\Directory\shell\WizTree\command", "", &GiaTri::chuoi("wiztree.exe \"%1\"")).unwrap();
        dk.ghi(r"Software\Classes\Drive\shell", "", &GiaTri::chuoi("cu")).unwrap();
        dk.tao_khoa(r"Software\Classes\CLSID");
        dk.ghi(KHOA_GO, "DisplayName", &GiaTri::chuoi("Quản lý tệp")).unwrap();
        dk
    }

    #[test]
    fn bat_roi_tat_tra_lai_nguyen_ven() {
        let dk = may_mau();
        let truoc = dk.clone();
        let exe = Path::new(r"C:\Users\a\AppData\Local\Programs\QuanLyTep\quanlytep.exe");
        bat(&dk, exe).unwrap();
        assert!(dang_bat(&dk) && dang_tro_ve(&dk, exe));
        assert_eq!(dk.doc_chuoi(r"Software\Classes\Directory\shell", "").as_deref(), Some("open"));
        assert_eq!(
            dk.doc_chuoi(r"Software\Classes\Drive\shell\open\command", "").as_deref(),
            Some(r#""C:\Users\a\AppData\Local\Programs\QuanLyTep\quanlytep.exe" --tu-windows "%1""#)
        );
        assert_eq!(dk.doc_chuoi(&format!(r"Software\Classes\CLSID\{CLSID_WIN_E}\shell\opennewwindow\command"), "DelegateExecute").as_deref(), Some(""));
        // Bật lần hai (cài đè) không ghi đè bản sao lưu.
        let sl = dk.doc_chuoi(KHOA_CA_NHAN, TEN_SAO_LUU);
        bat(&dk, exe).unwrap();
        assert_eq!(dk.doc_chuoi(KHOA_CA_NHAN, TEN_SAO_LUU), sl);
        assert!(sl.is_some());
        assert!(tat(&dk).unwrap());
        assert_eq!(dk, truoc, "tắt phải trả lại đúng như trước khi bật");
        assert!(!tat(&dk).unwrap());
    }

    #[test]
    fn khong_gianh_lai_gia_tri_chuong_trinh_khac_da_doi() {
        let dk = may_mau();
        bat(&dk, Path::new(r"C:\Q\quanlytep.exe")).unwrap();
        // Chương trình khác đặt động từ mặc định của Directory sau khi mình bật.
        dk.ghi(r"Software\Classes\Directory\shell", "", &GiaTri::chuoi("khac")).unwrap();
        tat(&dk).unwrap();
        assert_eq!(dk.doc_chuoi(r"Software\Classes\Directory\shell", "").as_deref(), Some("khac"));
        assert!(!dk.co_khoa(r"Software\Classes\Directory\shell\open"));
        assert_eq!(dk.doc_chuoi(r"Software\Classes\Drive\shell", "").as_deref(), Some("cu"));
        assert!(!dk.co_khoa(&format!(r"Software\Classes\CLSID\{CLSID_WIN_E}")));
        assert!(dk.co_khoa(r"Software\Classes\CLSID"));
    }

    #[test]
    fn sao_luu_o_khoa_rieng_nguoi_dung_khong_can_muc_go_hkcu() {
        // Bản cài cho cả máy: mục gỡ ở HKLM, HKCU không có mục gỡ nào.
        let dk = DangKyGia::default();
        dk.tao_khoa(r"Software\Classes");
        let truoc = dk.clone();
        let exe = Path::new(r"C:\Program Files\QuanLyTep\quanlytep.exe");
        bat(&dk, exe).unwrap();
        assert!(dk.doc(KHOA_CA_NHAN, TEN_SAO_LUU).is_some());
        assert!(!dk.co_khoa(KHOA_GO), "không tạo mục gỡ trong HKCU");
        assert_eq!(
            dk.doc_chuoi(r"Software\Classes\Directory\shell\open\command", "").as_deref(),
            Some(r#""C:\Program Files\QuanLyTep\quanlytep.exe" --tu-windows "%1""#)
        );
        assert!(tat(&dk).unwrap());
        assert_eq!(dk, truoc, "tắt trả lại nguyên vẹn, xoá cả khoá Software\\QuanLyTep");
    }

    #[test]
    fn sao_luu_cua_bo_cai_cu_van_tra_lai_duoc_va_chuyen_cho() {
        // Bộ cài cũ đã bật (sao lưu nằm ở mục gỡ HKCU), trỏ về bản cũ.
        let dk = may_mau();
        let truoc = dk.clone();
        let cu = Path::new(r"C:\Users\a\AppData\Local\Programs\QuanLyTep\quanlytep.exe");
        let sl = SaoLuu::chup(&dk, cu);
        dk.ghi(KHOA_GO, TEN_SAO_LUU, &GiaTri::chuoi(&sl.ma_hoa())).unwrap();
        for g in cac_gia_tri(cu) {
            dk.ghi(&g.khoa, g.ten, &GiaTri::chuoi(&g.gia_tri)).unwrap();
        }
        assert!(dang_bat(&dk));
        // Tắt bằng bản mới: trả lại như trước khi bộ cài cũ bật.
        let dk2 = dk.clone();
        assert!(tat(&dk2).unwrap());
        assert_eq!(dk2, truoc);
        // Bật bằng bản mới: chuyển sao lưu sang chỗ mới, vẫn giữ giá trị gốc.
        let moi = Path::new(r"C:\Program Files\QuanLyTep\quanlytep.exe");
        bat(&dk, moi).unwrap();
        assert!(dk.doc(KHOA_GO, TEN_SAO_LUU).is_none() && dk.doc(KHOA_CA_NHAN, TEN_SAO_LUU).is_some());
        assert!(dang_tro_ve(&dk, moi));
        assert!(tat(&dk).unwrap());
        assert_eq!(dk, truoc);
    }

    #[test]
    fn sao_luu_doc_lai_duoc() {
        let dk = may_mau();
        let sl = SaoLuu::chup(&dk, Path::new("x.exe"));
        assert_eq!(SaoLuu::giai_ma(&sl.ma_hoa()), Some(sl.clone()));
        assert!(sl.khoa.iter().any(|(k, co)| k == r"Software\Classes\Directory" && *co));
        assert!(sl.khoa.iter().any(|(k, co)| k.ends_with(CLSID_WIN_E) && !*co));
        assert_eq!(SaoLuu::giai_ma("rác"), None);
    }
}
