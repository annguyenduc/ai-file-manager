//! Nhận ra câu "gom/chuyển/đưa ... vào thư mục X" và tách tên thư mục đúng như người dùng gõ.
//! Việc này mới so với pha 2 (pha 2 coi "chuyển vào" là việc ngoài phạm vi).
use regex::Regex;
use std::sync::OnceLock;

use super::cau::{Cau, Cum};
use crate::van_ban::{bo_dau, nfc};

/// Một câu gom đã hiểu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CauGom {
    /// Phần câu nói tới tệp nào ("các tệp pdf"), để lọc tệp.
    pub doan_tep: String,
    /// Tên (hoặc đường dẫn) thư mục đích, giữ nguyên chữ người dùng gõ.
    pub thu_muc: String,
}

/// Hai mẫu, chạy trên câu đã viết thường và bỏ dấu (vị trí ký tự khớp 1-1 với câu gốc):
/// mẫu đầu bắt buộc có chữ "thư mục"/"folder"; mẫu sau cho các động từ tự đủ nghĩa ("gom", "xếp").
fn mau() -> &'static [Regex; 2] {
    static R: OnceLock<[Regex; 2]> = OnceLock::new();
    R.get_or_init(|| {
        let dau = r"^(?:(?:hay|giup|lam on|vui long)\s+)*";
        let toi = r"\b(?:vao|sang|toi|den|qua|into|to)\s+(?:trong\s+)?";
        let co_thu_muc = format!(
            r"{dau}(?:gom|gop|don|chuyen|di chuyen|dua|bo|cho|xep|sap xep|cat|move|nhet)\b(.*?){toi}(?:thu muc|folder)\s+(.+)$"
        );
        let tu_du = format!(r"{dau}(?:gom|xep|sap xep|move|nhet)\b(.*?){toi}(.+)$");
        [Regex::new(&co_thu_muc).unwrap(), Regex::new(&tu_du).unwrap()]
    })
}

/// Chữ đệm cuối câu không thuộc tên thư mục (ghi có dấu; khớp theo luật của `Cau::khop`:
/// đúng dạng có dấu, hoặc người dùng gõ không dấu). Nhờ vậy "Hồ sơ nhà" giữ chữ "nhà".
const DEM_CUOI: &[&str] = &[
    "giúp tôi", "giúp mình", "giúp em", "cho tôi", "cho mình", "giúp", "giùm", "hộ", "nhé", "nha", "đi", "với", "luôn",
];

/// Chữ dùng trong mẫu câu gom (dạng bỏ dấu) và dạng có dấu được nhận. Chữ trong câu gõ CÓ dấu mà
/// bỏ dấu thì trùng một chữ ở đây nhưng không phải dạng được nhận ("tôi" với "tới", "sáng" với
/// "sang", "đơn" với "dọn", "bộ" với "bỏ") bị che trước khi chạy mẫu, để không khớp nhầm.
/// Chữ gõ không dấu thì vẫn khớp như cũ.
const CHU_MAU: &[(&str, &[&str])] = &[
    ("hay", &["hãy"]),
    ("giup", &["giúp"]),
    ("gom", &["gom"]),
    ("lam", &["làm"]),
    ("on", &["ơn"]),
    ("long", &["lòng"]),
    ("gop", &["gộp"]),
    ("don", &["dọn"]),
    ("chuyen", &["chuyển"]),
    ("di", &["di"]),
    ("dua", &["đưa"]),
    ("bo", &["bỏ"]),
    ("cho", &["cho"]),
    ("xep", &["xếp"]),
    ("sap", &["sắp"]),
    ("cat", &["cắt"]),
    ("nhet", &["nhét"]),
    ("vao", &["vào"]),
    ("sang", &["sang"]),
    ("toi", &["tới"]),
    ("den", &["đến"]),
    ("qua", &["qua"]),
    ("trong", &["trong"]),
    ("thu", &["thư"]),
    ("muc", &["mục"]),
];

// Gập từng ký tự (viết thường, bỏ dấu) để giữ vị trí 1-1 với câu gốc.
fn gap_tung_ky_tu(chu: &[char]) -> String {
    chu.iter()
        .map(|c| bo_dau(&c.to_string()).chars().next().unwrap_or(' '))
        .collect()
}

/// Che (thay bằng '#', giữ số ký tự) các chữ gõ có dấu mà chỉ trùng chữ của mẫu khi bỏ dấu.
fn che_chu_lech_dau(goc: &[char], gap: &mut [char]) {
    let mut i = 0;
    while i < goc.len() {
        if !goc[i].is_alphanumeric() {
            i += 1;
            continue;
        }
        let dau = i;
        while i < goc.len() && goc[i].is_alphanumeric() {
            i += 1;
        }
        let chu: String = goc[dau..i].iter().collect::<String>().to_lowercase();
        let gap_chu: String = gap[dau..i].iter().collect();
        if chu == gap_chu {
            continue; // gõ không dấu
        }
        if let Some((_, nhan)) = CHU_MAU.iter().find(|(k, _)| *k == gap_chu) {
            if !nhan.contains(&chu.as_str()) {
                gap[dau..i].iter_mut().for_each(|c| *c = '#');
            }
        }
    }
}

/// Tên kết thúc bằng chữ đệm `d` (đúng dấu hoặc gõ không dấu): trả số ký tự cần cắt (gồm dấu cách trước).
fn cat_dem_cuoi(ten: &str, d: &str) -> Option<usize> {
    let cum = Cum::tao(d);
    let so_ky_tu = d.chars().count() + 1;
    let n = ten.chars().count();
    if n <= so_ky_tu || !bo_dau(ten).ends_with(&format!(" {}", bo_dau(d))) {
        return None;
    }
    let duoi: String = ten.chars().skip(n - so_ky_tu).collect();
    let c = Cau::tao(&duoi);
    (c.n() == cum.kd.len() && c.khop(0, &cum)).then_some(so_ky_tu)
}

/// Hiểu câu gom. Không phải câu gom thì trả None.
pub fn hieu(cau: &str) -> Option<CauGom> {
    let goc: Vec<char> = nfc(cau.trim()).chars().collect();
    let mut gap: Vec<char> = gap_tung_ky_tu(&goc).chars().collect();
    che_chu_lech_dau(&goc, &mut gap);
    let gap_s: String = gap.iter().collect();
    let c = mau().iter().find_map(|r| r.captures(&gap_s))?;
    // Đổi vị trí byte trong chuỗi gập sang vị trí ký tự (chuỗi gập có thể còn ký tự nhiều byte).
    let ky_tu = |byte: usize| gap_s[..byte].chars().count();
    let (a, b) = (ky_tu(c.get(1)?.start()), ky_tu(c.get(1)?.end()));
    let t = ky_tu(c.get(2)?.start());
    let doan_tep: String = goc[a..b].iter().collect();
    let mut ten: String = goc[t..].iter().collect();
    // Bỏ dấu câu, ngoặc kép, chữ đệm ở cuối.
    loop {
        let truoc = ten.clone();
        ten = ten.trim().trim_end_matches(['.', '!', '?', ',', ';']).trim().to_string();
        ten = ten.trim_matches(['"', '\'', '“', '”', '‘', '’', '«', '»']).trim().to_string();
        if let Some(so_ky_tu) = DEM_CUOI.iter().find_map(|d| cat_dem_cuoi(&ten, d)) {
            let n = ten.chars().count();
            ten = ten.chars().take(n - so_ky_tu).collect();
        }
        if ten == truoc {
            break;
        }
    }
    if ten.is_empty() {
        return None;
    }
    Some(CauGom { doan_tep: doan_tep.trim().to_string(), thu_muc: ten })
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn hieu_cau_gom() {
        let g = hieu("gom các tệp pdf vào thư mục Hồ sơ PDF").unwrap();
        assert_eq!(g.thu_muc, "Hồ sơ PDF");
        assert_eq!(g.doan_tep, "các tệp pdf");
        let g = hieu("Chuyển mấy file ảnh sang folder \"Ảnh hiện trường\" giúp tôi").unwrap();
        assert_eq!(g.thu_muc, "Ảnh hiện trường");
        assert_eq!(hieu("gom tất cả vào Lưu trữ 2026 nhé").unwrap().thu_muc, "Lưu trữ 2026");
        assert!(hieu("chuyển tệp này cho anh Nam").is_none());
        assert!(hieu("mở tệp này bằng word").is_none());
    }

    /// Chữ có dấu khác nghĩa không được khớp với từ khoá chỉ vì giống nhau khi bỏ dấu.
    #[test]
    fn khong_khop_nham_khi_bo_dau() {
        // "tôi" không phải "tới", "sáng" không phải "sang".
        assert_eq!(hieu("gom tất cả tệp của tôi vào Lưu trữ").unwrap().thu_muc, "Lưu trữ");
        assert_eq!(hieu("gom các tệp sáng nay vào Lưu trữ").unwrap().thu_muc, "Lưu trữ");
        // "nhà" ở cuối là một phần tên thư mục, không phải chữ đệm "nha".
        assert_eq!(hieu("gom các tệp pdf vào thư mục Hồ sơ nhà").unwrap().thu_muc, "Hồ sơ nhà");
        assert_eq!(hieu("gom các tệp pdf vào thư mục Hồ sơ nha").unwrap().thu_muc, "Hồ sơ");
        // "Đơn", "Bộ", "Gồm" đầu câu không phải "dọn", "bỏ", "gom".
        assert!(hieu("Gồm các tệp vào thư mục Lưu trữ").is_none());
        assert!(hieu("Đơn xin nghỉ vào thư mục Nhân sự").is_none());
        assert!(hieu("Bộ hồ sơ này vào thư mục Lưu trữ").is_none());
        // Gõ không dấu vẫn hiểu như cũ.
        let g = hieu("gom cac tep pdf vao thu muc Ho so giup toi").unwrap();
        assert_eq!((g.doan_tep.as_str(), g.thu_muc.as_str()), ("cac tep pdf", "Ho so"));
        assert_eq!(hieu("dọn các tệp vào thư mục Cũ giúp tôi nhé").unwrap().thu_muc, "Cũ");
    }
}
