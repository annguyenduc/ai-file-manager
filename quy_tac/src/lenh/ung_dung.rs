// Nhận ra ứng dụng được nêu trong câu "mở ...", đối chiếu với danh sách ứng dụng có trên máy.
use super::cau::Cau;
use crate::van_ban::{bo_dau, nfc};
use super::tu_khoa::BI_DANH;

// Chữ chỉ hãng: không dùng riêng để gọi ứng dụng, trừ khi chỉ một ứng dụng trong danh sách có nó.
const HANG: &[&str] = &["microsoft", "ms", "adobe", "autodesk", "google", "corel", "apple", "windows", "office", "mozilla"];
// Chữ chung chung trong tên ứng dụng.
const CHUNG: &[&str] = &[
    "reader", "viewer", "player", "editor", "studio", "desktop", "app", "pro", "dc", "cc", "lt", "x64", "x86",
    "bit", "professional", "standard", "premium", "free", "portable", "for", "the", "plus", "home", "max",
];

fn tach(s: &str) -> Vec<String> {
    bo_dau(&nfc(s).to_lowercase())
        .split(|k: char| !(k.is_alphanumeric() || k == '+' || k == '#'))
        .filter(|x| !x.is_empty())
        .map(|x| x.to_string())
        .collect()
}

fn la_phien_ban(chu: &str) -> bool {
    chu.chars().all(|k| k.is_ascii_digit()) || (chu.starts_with('v') && chu[1..].chars().all(|k| k.is_ascii_digit()) && chu.len() > 1)
}

// Mọi cách gọi (dãy chữ không dấu) của một ứng dụng.
fn cach_goi(ten: &str, tat_ca: &[Vec<String>]) -> Vec<Vec<String>> {
    let chu = tach(ten);
    let mut kq: Vec<Vec<String>> = Vec::new();
    let mut them = |ds: Vec<String>| {
        if !ds.is_empty() && !kq.contains(&ds) {
            kq.push(ds);
        }
    };
    them(chu.clone());
    let khong_so: Vec<String> = chu.iter().filter(|c| !la_phien_ban(c)).cloned().collect();
    them(khong_so.clone());
    let mut loi: Vec<String> = khong_so
        .iter()
        .filter(|c| !HANG.contains(&c.as_str()) && !CHUNG.contains(&c.as_str()))
        .cloned()
        .collect();
    if loi.is_empty() {
        loi = khong_so.clone();
    }
    them(loi.clone());
    them(vec![loi.concat()]);
    for c in &loi {
        if c.chars().count() >= 3 {
            them(vec![c.clone()]);
        }
        for (khoa, ds) in BI_DANH {
            if khoa == c || *khoa == loi.concat() {
                for bd in ds.split(';') {
                    them(tach(bd));
                }
            }
        }
    }
    // Tên hãng dùng được khi chỉ một ứng dụng trong danh sách mang tên hãng đó
    for c in &khong_so {
        if HANG.contains(&c.as_str()) && c != "ms" {
            let so = tat_ca.iter().filter(|t| t.contains(c)).count();
            if so == 1 {
                them(vec![c.clone()]);
            }
        }
    }
    kq
}

// Chữ đứng trước cho biết đang nói "bằng ứng dụng nào".
fn la_gioi_tu(c: &Cau, i: usize) -> bool {
    if c.acc[i] == "bảng" {
        return false;
    }
    matches!(c.kd[i].as_str(), "bang" | "trong" | "voi" | "qua" | "tren" | "dung" | "sang" | "vao" | "o" | "tu" | "len" | "xai" | "by" | "with" | "in")
}

// Chữ đứng trước cho biết đang nói "loại tệp nào" (tệp excel, mấy cái pdf, 2 bản word).
fn la_danh_tu_tep(c: &Cau, i: usize) -> bool {
    c.acc[i] == "bảng"
        || c.kd[i].chars().all(|k| k.is_ascii_digit())
        || matches!(
            c.kd[i].as_str(),
            "tep" | "file" | "tin" | "lieu" | "ve" | "ban" | "may" | "cac" | "nhung" | "ca" | "moi" | "het" | "vai"
                | "cai" | "hai" | "ba" | "bon" | "nam" | "duoi" | "dang" | "loai" | "kieu" | "toan"
        )
}

struct Khop {
    vt: usize,
    dai: usize,
    ung: usize,
    manh: bool,
    loai_tep: bool, // "tệp excel": chỉ loại tệp, không phải ứng dụng
}

/// Trả về tên ứng dụng (đúng như trong danh sách) nếu câu có nêu; đánh dấu các chữ đã dùng làm tên ứng dụng.
pub fn tim(c: &Cau, ds: &[String], da_dung: &mut [bool]) -> Option<String> {
    let tat_ca: Vec<Vec<String>> = ds.iter().map(|t| tach(t)).collect();
    let mut khop: Vec<Khop> = Vec::new();
    for (ung, ten) in ds.iter().enumerate() {
        for goi in cach_goi(ten, &tat_ca) {
            let dai = goi.len();
            if dai > c.n() {
                continue;
            }
            for vt in 0..=(c.n() - dai) {
                if c.kd[vt..vt + dai] != goi[..] {
                    continue;
                }
                // Nhìn chữ đứng trước, bỏ qua "phần mềm", "chương trình", "ứng dụng", "app"
                let mut q = vt as isize - 1;
                while q >= 0 && matches!(c.kd[q as usize].as_str(), "mem" | "phan" | "trinh" | "chuong" | "app" | "ung") {
                    q -= 1;
                }
                let co_dem = q != vt as isize - 1;
                let (manh, la_loai_tep) = if q < 0 {
                    (co_dem, false)
                } else {
                    let q = q as usize;
                    (la_gioi_tu(c, q) || co_dem, !co_dem && la_danh_tu_tep(c, q))
                };
                // Tên gọi quá ngắn (ps, ai, su, pp) chỉ nhận khi đi sau "bằng", "trong"...
                if !manh && dai == 1 && goi[0].chars().count() <= 2 {
                    continue;
                }
                khop.push(Khop { vt, dai, ung, manh, loai_tep: la_loai_tep });
            }
        }
    }
    // "tệp word với excel", "tệp word, excel": chữ đi liền sau một loại tệp cũng là loại tệp.
    khop.sort_by_key(|k| k.vt);
    for i in 0..khop.len() {
        if khop[i].loai_tep {
            continue;
        }
        let vt = khop[i].vt;
        let noi = vt >= 1 && matches!(c.kd[vt - 1].as_str(), "voi" | "va" | "hoac" | "lan" | "hay" | "cung");
        let moc = if noi { vt - 1 } else { vt };
        if khop.iter().any(|k| k.loai_tep && k.vt + k.dai == moc) {
            khop[i].loai_tep = true;
        }
    }
    khop.retain(|k| !k.loai_tep);
    if khop.is_empty() {
        return None;
    }
    for k in &khop {
        da_dung[k.vt..k.vt + k.dai].iter_mut().for_each(|x| *x = true);
    }
    // Ưu tiên: đi sau giới từ, rồi tới vị trí sớm nhất, rồi tên gọi dài nhất, rồi thứ tự trong danh sách.
    khop.sort_by(|a, b| {
        b.manh
            .cmp(&a.manh)
            .then(a.vt.cmp(&b.vt))
            .then(b.dai.cmp(&a.dai))
            .then(a.ung.cmp(&b.ung))
    });
    Some(ds[khop[0].ung].clone())
}
