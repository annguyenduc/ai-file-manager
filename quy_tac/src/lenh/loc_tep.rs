// Chọn các tệp mà câu nhắm tới: theo loại tệp, theo tên được nhắc, theo số lượng/thứ tự, và phần loại trừ.
use std::sync::OnceLock;

use super::cau::{Cau, Cum};
use crate::van_ban::{bo_dau, nfc};
use super::tu_khoa::LOAI_TEP;

struct Tep {
    duoi: String,     // đuôi viết thường
    ten_kd: String,   // tên bỏ đuôi, không dấu, các chữ cách nhau một dấu cách
    chu: Vec<String>, // các chữ của tên (không dấu)
}

fn bang_loai() -> &'static Vec<(Cum, &'static [&'static str])> {
    static B: OnceLock<Vec<(Cum, &'static [&'static str])>> = OnceLock::new();
    B.get_or_init(|| {
        let mut b = Vec::new();
        for (ds, duoi) in LOAI_TEP {
            for s in ds.split(';') {
                if !s.trim().is_empty() {
                    b.push((Cum::tao(s.trim()), *duoi));
                }
            }
        }
        b
    })
}

fn la_danh_tu(c: &Cau, i: usize, la_loai: &[bool]) -> bool {
    // "tấm" so có dấu: bỏ dấu thì "tạm", "tâm" ("trung tâm") cũng thành "tam".
    la_loai[i]
        || c.la(i, "tấm")
        || matches!(c.kd[i].as_str(), "tep" | "file" | "cai" | "ban" | "buc" | "to" | "tin" | "lieu" | "ve" | "anh" | "hinh")
}

const SO_DEM: &[(&str, usize)] = &[
    ("một", 1), ("hai", 2), ("ba", 3), ("bốn", 4), ("năm", 5), ("sáu", 6), ("bảy", 7), ("tám", 8), ("chín", 9), ("mười", 10),
];

// Số ở vị trí i: (giá trị, viết bằng chữ số).
fn so(c: &Cau, i: usize) -> Option<(usize, bool)> {
    if i >= c.n() {
        return None;
    }
    let t = c.kd[i].as_str();
    if t.len() <= 3 && t.chars().all(|k| k.is_ascii_digit()) {
        return t.parse().ok().map(|v| (v, true));
    }
    SO_DEM.iter().find(|(w, _)| c.la(i, w)).map(|(_, v)| (*v, false))
}

// Ngữ cảnh cho các từ chỉ loại tệp dễ lẫn. true = nhận.
fn nhan_loai(c: &Cau, i: usize, cum: &Cum) -> bool {
    let truoc = c.o(i as isize - 1);
    let sau = c.o((i + cum.kd.len()) as isize);
    let go_khong_dau = c.acc[i] == c.kd[i];
    match cum.kd.join(" ").as_str() {
        "anh" => {
            if !go_khong_dau {
                return true; // gõ rõ "ảnh"
            }
            if c.acc != c.kd {
                return false; // câu gõ có dấu mà chữ này là "anh": xưng hô
            }
            let truoc_la_so = !truoc.is_empty() && truoc.chars().all(|k| k.is_ascii_digit());
            let dau_hieu = truoc_la_so
                || matches!(truoc, "tam" | "buc" | "tep" | "file" | "cai" | "hinh" | "may" | "cac" | "nhung" | "ca" | "het" | "moi" | "mo" | "xem")
                || matches!(sau, "chup" | "nay" | "hien" | "scan" | "do" | "kia" | "jpg" | "png" | "cho");
            dau_hieu && !matches!(truoc, "cho" | "voi" | "toi" | "den" | "cua" | "bao" | "nho")
        }
        "hinh" => !matches!(truoc, "tinh" | "mo" | "dia" | "cau" | "man" | "dien" | "loai" | "dang" | "truyen"),
        "nhac" => !go_khong_dau || matches!(truoc, "tep" | "file" | "bai" | "ban"),
        "cai dat" => matches!(truoc, "tep" | "file" | "bo" | "goi" | "trinh"),
        "van ban" => truoc != "bien",
        "text" | "notepad" | "setup" | "photo" | "image" | "clip" | "phim" | "video" | "audio" | "slide" => true,
        _ => true,
    }
}

// Đuôi hay trùng với chữ thường gặp trong câu: chỉ nhận khi đi sau "tệp", "đuôi"...
const DUOI_DE_LAN: &[&str] = &["doc", "dat", "tin", "bin", "ai", "ps", "db", "md", "bat", "cab", "log", "bak", "tmp", "part", "ini", "one"];

// Kết quả dò tên tệp trong một đoạn câu.
struct TheoTen {
    dich_danh: Vec<usize>, // câu ghi đủ tên kèm đuôi ("mở du_toan.xlsx")
    nhac_toi: Vec<usize>,  // câu nhắc cả tên, hoặc ít nhất hai chữ liền nhau của tên
}

// Với mỗi tệp tìm đoạn chữ dài nhất của tên xuất hiện liền nhau trong câu. Tệp nào có đoạn khớp
// nằm lọt trong đoạn khớp dài hơn của tệp khác thì bỏ ("báo cáo" lọt trong "báo cáo tiến độ").
fn khop_ten(c: &Cau, tu: usize, den: usize, tep: &[Tep], da_dung: &[bool]) -> TheoTen {
    let cau = &c.kd[tu..den];
    let co_nghia = |s: &String| s.chars().count() >= 2 && s.chars().any(|k| k.is_alphabetic());
    let mut dich_danh: Vec<usize> = Vec::new();
    let mut doan: Vec<Option<(usize, usize)>> = Vec::new();
    for (i, t) in tep.iter().enumerate() {
        let mut tot: Option<(usize, usize)> = None;
        let nt = t.chu.len();
        for a in 0..cau.len() {
            for b in 0..nt {
                let mut l = 0;
                while a + l < cau.len() && b + l < nt && cau[a + l] == t.chu[b + l] && !da_dung[tu + a + l] {
                    l += 1;
                }
                if l == 0 {
                    continue;
                }
                let ca_ten = b == 0 && l == nt;
                if ca_ten && !t.duoi.is_empty() && a + l < cau.len() && cau[a + l] == t.duoi && !dich_danh.contains(&i) {
                    dich_danh.push(i);
                }
                let du = if l >= 2 {
                    t.chu[b..b + l].iter().filter(|x| co_nghia(x)).count() >= 2
                } else {
                    ca_ten && t.chu[b].chars().count() >= 4 && co_nghia(&t.chu[b])
                };
                if du && tot.is_none_or(|(_, dai)| l > dai) {
                    tot = Some((a, l));
                }
            }
        }
        doan.push(tot);
    }
    let mut nhac_toi = Vec::new();
    for (i, d) in doan.iter().enumerate() {
        if let Some((a, l)) = *d {
            let bi_che = doan
                .iter()
                .enumerate()
                .any(|(j, e)| j != i && matches!(*e, Some((a2, l2)) if l2 > l && a2 <= a && a2 + l2 >= a + l));
            if !bi_che {
                nhac_toi.push(i);
            }
        }
    }
    TheoTen { dich_danh, nhac_toi }
}

// Lọc trong đoạn câu [tu, den). None = đoạn này không nêu giới hạn nào.
fn loc(c: &Cau, tu: usize, den: usize, tep: &[Tep], da_dung: &[bool], cau_tho: &str, xet_so_luong: bool) -> Option<Vec<usize>> {
    let n = c.n();
    let mut duoi: Vec<&str> = Vec::new();
    let mut theo_ban_ve = false;
    let mut la_loai = vec![false; n];
    for i in tu..den {
        if da_dung[i] {
            continue;
        }
        for (cum, ds) in bang_loai() {
            if i + cum.kd.len() <= den && c.khop(i, cum) && nhan_loai(c, i, cum) {
                duoi.extend(ds.iter());
                theo_ban_ve |= cum.kd.join(" ") == "ban ve";
                la_loai[i..i + cum.kd.len()].iter_mut().for_each(|x| *x = true);
            }
        }
        // Người dùng gõ thẳng đuôi của một tệp đang chọn (ví dụ "tệp json")
        let chu = c.kd[i].as_str();
        if c.acc[i] == chu && chu.len() >= 2 && tep.iter().any(|t| t.duoi == chu) {
            let truoc = c.o(i as isize - 1);
            let sau_danh_tu = matches!(truoc, "tep" | "file" | "duoi" | "dang" | "cac" | "may" | "nhung" | "het" | "ca");
            if sau_danh_tu || (chu.len() >= 3 && !DUOI_DE_LAN.contains(&chu)) || cau_tho.contains(&format!(".{}", chu)) {
                if let Some(t) = tep.iter().find(|t| t.duoi == chu) {
                    duoi.push(t.duoi.as_str());
                    la_loai[i] = true;
                }
            }
        }
    }
    let tat_ca: Vec<usize> = (0..tep.len()).collect();
    let mut co_loc = false;
    let mut goc: Vec<usize> = Vec::new();
    // Chữ đã dùng làm tên ứng dụng hoặc tên loại tệp thì không dùng để dò tên tệp nữa.
    let che: Vec<bool> = (0..n).map(|i| da_dung[i] || la_loai[i]).collect();
    let theo_ten = khop_ten(c, tu, den, tep, &che);
    if !theo_ten.dich_danh.is_empty() {
        goc = theo_ten.dich_danh.clone();
        co_loc = true;
    } else if !duoi.is_empty() {
        goc = tat_ca
            .iter()
            .copied()
            .filter(|&i| duoi.contains(&tep[i].duoi.as_str()) || (theo_ban_ve && format!(" {} ", tep[i].ten_kd).contains(" ban ve ")))
            .collect();
        co_loc = !goc.is_empty();
        // "bản vẽ kiến trúc": trong các tệp đúng loại, ưu tiên tệp có tên được nhắc
        let giao: Vec<usize> = goc.iter().copied().filter(|i| theo_ten.nhac_toi.contains(i)).collect();
        if !giao.is_empty() {
            goc = giao;
        }
    }
    if !co_loc {
        if !theo_ten.nhac_toi.is_empty() && theo_ten.nhac_toi.len() < tep.len() {
            goc = theo_ten.nhac_toi.clone();
            co_loc = true;
        } else {
            goc = tat_ca;
        }
    }
    // Số lượng và thứ tự: "2 tệp đầu", "tệp cuối cùng", "tệp thứ ba", "3 tệp pdf"
    let so_truoc = |i: usize| -> Option<usize> {
        let dau = tu.max(i.saturating_sub(5));
        (dau..i).rev().find_map(|j| match so(c, j) {
            Some((v, la_chu_so)) if la_chu_so || la_danh_tu(c, j + 1, &la_loai) => Some(v),
            _ => None,
        })
    };
    let mut vi_tri: Vec<usize> = Vec::new();
    let mut co_dem = false;
    for i in tu..(if xet_so_luong { den } else { tu }) {
        let sau_danh_tu = i > tu && (la_danh_tu(c, i - 1, &la_loai) || so(c, i - 1).is_some());
        if c.la(i, "đầu") && (c.la(i + 1, "tiên") || sau_danh_tu) {
            let k = so_truoc(i).unwrap_or(1).min(goc.len());
            vi_tri.extend(0..k);
            co_dem = true;
        } else if c.la(i, "cuối") && (c.la(i + 1, "cùng") || sau_danh_tu) {
            let k = so_truoc(i).unwrap_or(1).min(goc.len());
            vi_tri.extend(goc.len() - k..goc.len());
            co_dem = true;
        } else if c.la(i, "thứ") && i > tu && la_danh_tu(c, i - 1, &la_loai) {
            let thu = if c.la(i + 1, "nhất") {
                Some(1)
            } else if c.la(i + 1, "nhì") {
                Some(2)
            } else if c.la(i + 1, "tư") {
                Some(4)
            } else {
                so(c, i + 1).map(|(v, _)| v)
            };
            if let Some(k) = thu {
                if k >= 1 && k <= goc.len() {
                    vi_tri.push(k - 1);
                }
                co_dem = true;
            }
        } else if c.la(i, "số") && i > tu && la_danh_tu(c, i - 1, &la_loai) {
            // "tệp số 2"
            if let Some((k, true)) = so(c, i + 1) {
                if k >= 1 && k <= goc.len() {
                    vi_tri.push(k - 1);
                    co_dem = true;
                }
            }
        } else if c.la(i, "cùng") && i > tu && !goc.is_empty() {
            // "tệp trên cùng", "cái dưới cùng"
            if c.la(i - 1, "trên") {
                vi_tri.push(0);
                co_dem = true;
            } else if c.la(i - 1, "dưới") {
                vi_tri.push(goc.len() - 1);
                co_dem = true;
            }
        }
    }
    if !co_dem && xet_so_luong {
        for i in tu..den.saturating_sub(1) {
            if let Some((k, _)) = so(c, i) {
                if la_danh_tu(c, i + 1, &la_loai) && k >= 1 && k < goc.len() {
                    vi_tri.extend(0..k);
                    co_dem = true;
                    break;
                }
            }
        }
    }
    if co_dem {
        vi_tri.sort();
        vi_tri.dedup();
        return Some(vi_tri.into_iter().map(|k| goc[k]).collect());
    }
    if co_loc {
        Some(goc)
    } else {
        None
    }
}

// Chỗ bắt đầu phần loại trừ: "trừ", "ngoại trừ", "bỏ qua", "không tính"... Trả về (vị trí, số chữ).
fn tim_loai_tru(c: &Cau, den: usize) -> Option<(usize, usize)> {
    for i in 0..den {
        if (c.la(i, "ngoại") && c.la(i + 1, "trừ")) || (c.la(i, "bỏ") && c.la(i + 1, "qua")) {
            return Some((i, 2));
        }
        if c.la(i, "không") && matches!(c.o(i as isize + 1), "tinh" | "gom" | "lay" | "phai" | "ke") {
            return Some((i, 2));
        }
        if c.la(i, "trừ") && c.o(i as isize - 1) != "luu" && c.o(i as isize + 1) != "so" {
            return Some((i, 1));
        }
        if c.la(i, "chừa") {
            return Some((i, 1));
        }
    }
    None
}

/// Các tệp câu nhắm tới, giữ thứ tự gốc. Chỉ xét phần câu trước vị trí `den`.
pub fn chon(c: &Cau, den: usize, ds_tep: &[String], da_dung: &[bool], cau_goc: &str, xet_so_luong: bool) -> Vec<String> {
    let cau_tho = nfc(cau_goc).to_lowercase();
    let tep: Vec<Tep> = ds_tep
        .iter()
        .map(|t| {
            let day_du = nfc(t).to_lowercase();
            let (goc, duoi) = match day_du.rfind('.') {
                Some(vt) if vt > 0 => (day_du[..vt].to_string(), day_du[vt + 1..].to_string()),
                _ => (day_du.clone(), String::new()),
            };
            let chu: Vec<String> = bo_dau(&goc)
                .split(|k: char| !k.is_alphanumeric())
                .filter(|x| !x.is_empty())
                .map(|x| x.to_string())
                .collect();
            Tep { duoi, ten_kd: chu.join(" "), chu }
        })
        .collect();
    let (het_nhan, bat_dau_bo) = match tim_loai_tru(c, den) {
        Some((vt, dai)) => (vt, vt + dai),
        None => (den, den),
    };
    let nhan = loc(c, 0, het_nhan, &tep, da_dung, &cau_tho, xet_so_luong).unwrap_or_else(|| (0..tep.len()).collect());
    let bo = if bat_dau_bo < den {
        loc(c, bat_dau_bo, den, &tep, da_dung, &cau_tho, xet_so_luong).unwrap_or_default()
    } else {
        Vec::new()
    };
    nhan.into_iter().filter(|i| !bo.contains(i)).map(|i| ds_tep[i].clone()).collect()
}
