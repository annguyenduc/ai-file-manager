// Phân loại câu lệnh theo từ khoá (lấy lại nguyên từ pha 2, do2\quy_tac\src\lenh.rs).
// Kết quả là một trong: mo, gui, chuan_hoa, dong_bo, don_rac, khong_ro.
use std::sync::OnceLock;

use super::cau::{Cau, Cum};
use super::{loc_tep, tu_khoa, ung_dung};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Loai {
    Mo,
    Gui,
    Ten,     // nói tới việc sửa/đổi/đặt tên
    Chuan,   // nói tới "chuẩn"
    Dong,    // đồng bộ, thống nhất
    DongMau, // nhắc tới tệp mẫu: giống, theo tệp, cùng kiểu...
    Rac,     // rác, dọn
    RacYeu,  // tệp tạm, tệp thừa, trùng lặp...
    Xoa,     // xoá: ngoài phạm vi, trừ khi nói xoá rác
    Ngoai,   // việc ngoài năm việc được phép
}

pub struct TimThay {
    pub vt: usize,
    pub dai: usize,
    pub loai: Loai,
}

fn bang_tu_khoa() -> &'static Vec<(Cum, Loai)> {
    static B: OnceLock<Vec<(Cum, Loai)>> = OnceLock::new();
    B.get_or_init(|| {
        let mut b = Vec::new();
        for (ds, loai) in tu_khoa::NHOM {
            for s in ds.split(';') {
                let s = s.trim();
                if !s.is_empty() {
                    b.push((Cum::tao(s), *loai));
                }
            }
        }
        b
    })
}

// "chuyển", "đưa" là gửi khi có "cho <ai đó>" và không nói tới thư mục, ổ đĩa, định dạng.
fn la_chuyen_cho(c: &Cau, i: usize) -> bool {
    let n = c.n();
    c.co(i + 1, n, &["cho"]) && !c.co(i + 1, n, &["muc", "folder", "dia", "dang", "usb"])
}

// Loại trừ theo ngữ cảnh cho các từ khoá dễ lẫn. Trả về loại (có thể đổi) hoặc None nếu bỏ.
fn xet_ngu_canh(c: &Cau, i: usize, cum: &Cum, loai: Loai) -> Option<Loai> {
    let truoc = c.o(i as isize - 1);
    let sau = c.o((i + cum.kd.len()) as isize);
    let go_khong_dau = c.acc[i] == c.kd[i];
    let khoa = cum.kd.join(" ");
    let bo = match khoa.as_str() {
        "mo" => go_khong_dau && sau == "ta",
        "doc" => go_khong_dau && matches!(truoc, "tep" | "file" | "duoi" | "dang" | "cac" | "may"),
        "chay" => matches!(truoc, "phong" | "chua"),
        "bat" => go_khong_dau && !matches!(sau, "len" | "cai" | "tep" | "file" | "giup" | "ho"),
        "goi" => c.acc[i] != "gởi" && !c.co(i + 1, c.n(), &["cho"]),
        "chuyen" | "dua" | "ban" | "quang" | "day" | "nem" => {
            return if la_chuyen_cho(c, i) {
                Some(Loai::Gui)
            } else if khoa == "chuyen" {
                Some(Loai::Ngoai)
            } else {
                None
            };
        }
        "ten" => matches!(truoc, "ky" | "ho" | "theo"),
        "chuan" => matches!(truoc, "tieu" | "quy") || sau == "bi",
        "don" => go_khong_dau && (truoc == "hoa" || matches!(sau, "gia" | "hang" | "xin" | "vi" | "de" | "thuoc" | "dat")),
        "nen" => matches!(truoc, "tep" | "file" | "goi" | "cai" | "ban" | "thu"),
        "in" => matches!(truoc, "ban" | "may"),
        "zip" | "rar" => matches!(truoc, "tep" | "file" | "duoi" | "cac" | "may" | "dang" | "nhung"),
        "dich" => matches!(truoc, "ban" | "giao" | "chien" | "phien"),
        "xuat" => matches!(truoc, "de" | "san" | "phieu") || matches!(sau, "kho" | "khau" | "nhap" | "xu"),
        "tai" => go_khong_dau && !matches!(sau, "ve" | "xuong" | "len"),
        "luu" => truoc == "sao" || sau == "y",
        "scan" | "copy" => matches!(truoc, "ban" | "tep" | "file"),
        "cai dat" => matches!(truoc, "bo" | "tep" | "file" | "goi" | "trinh"),
        "dong bo" => {
            // đồng bộ lên đám mây, máy chủ, điện thoại là việc khác
            if co_cum(c, tu_khoa::NOI_DONG_BO_KHAC) && !c.co(0, c.n(), &["ten"]) {
                return Some(Loai::Ngoai);
            }
            false
        }
        _ => false,
    };
    if bo {
        None
    } else {
        Some(loai)
    }
}

/// Tìm mọi từ khoá hành động trong câu, theo thứ tự xuất hiện.
pub fn quet(c: &Cau) -> Vec<TimThay> {
    let mut kq: Vec<TimThay> = Vec::new();
    let mut i = 0;
    while i < c.n() {
        let mut tot: Option<TimThay> = None;
        for (cum, loai) in bang_tu_khoa() {
            let dai = cum.kd.len();
            if tot.as_ref().is_some_and(|t| t.dai >= dai) || !c.khop(i, cum) {
                continue;
            }
            if let Some(l) = xet_ngu_canh(c, i, cum, *loai) {
                tot = Some(TimThay { vt: i, dai, loai: l });
            }
        }
        match tot {
            Some(t) => {
                i += t.dai;
                kq.push(t);
            }
            None => i += 1,
        }
    }
    kq
}

fn co_cum(c: &Cau, ds: &str) -> bool {
    ds.split(';').map(|s| Cum::tao(s.trim())).any(|cum| (0..c.n()).any(|i| c.khop(i, &cum)))
}

fn hanh_dong(c: &Cau, ds: &[TimThay]) -> &'static str {
    let dau = match ds.first() {
        Some(d) => d,
        None => return "khong_ro",
    };
    // Câu hỏi thông tin, không phải yêu cầu làm việc
    if co_cum(c, tu_khoa::CAU_HOI) {
        return "khong_ro";
    }
    // Phủ định ngay trước động từ: "đừng mở", "không gửi được"
    if dau.vt > 0 {
        let t = c.o(dau.vt as isize - 1);
        let dung = c.acc[dau.vt - 1] == "đừng" || (c.acc[dau.vt - 1] == "dung" && dau.loai != Loai::Ngoai);
        if matches!(t, "khong" | "ko" | "khoi" | "chua") || dung {
            return "khong_ro";
        }
    }
    let co = |l: Loai| ds.iter().any(|x| x.loai == l);
    let co_rac = co(Loai::Rac);
    // "mở tệp này rồi in ra": có thêm việc ngoài phạm vi sau từ nối
    let them_viec_ngoai = ds.iter().skip(1).any(|x| {
        matches!(x.loai, Loai::Ngoai | Loai::Xoa)
            && (matches!(c.o(x.vt as isize - 1), "roi" | "xong" | "va" | "thoi")
                || (c.o(x.vt as isize - 2) == "sau" && c.o(x.vt as isize - 1) == "do"))
    });
    match dau.loai {
        Loai::Mo => {
            if (co_rac || co(Loai::RacYeu)) && matches!(c.kd[dau.vt].as_str(), "xem" | "coi") {
                "don_rac"
            } else if them_viec_ngoai {
                "khong_ro"
            } else {
                "mo"
            }
        }
        Loai::Gui => {
            if them_viec_ngoai {
                "khong_ro"
            } else {
                "gui"
            }
        }
        Loai::Rac | Loai::RacYeu => "don_rac",
        Loai::Xoa => {
            if co_rac || co(Loai::RacYeu) {
                "don_rac"
            } else {
                "khong_ro"
            }
        }
        Loai::Ngoai => {
            if co_rac {
                "don_rac"
            } else {
                "khong_ro"
            }
        }
        Loai::Ten | Loai::Chuan | Loai::Dong | Loai::DongMau => {
            if them_viec_ngoai {
                "khong_ro"
            } else if co(Loai::Dong) || co(Loai::DongMau) {
                "dong_bo"
            } else if dau.loai == Loai::Ten && !co(Loai::Chuan) && (0..c.n()).any(|i| c.la(i, "thành")) {
                "khong_ro" // đổi tên thành một tên cụ thể: không phải chuẩn hoá
            } else {
                "chuan_hoa"
            }
        }
    }
}

/// Trả về (hành động, ứng dụng, các tệp câu nhắm tới).
pub fn lenh(cau: &str, tep_dang_chon: &[String], ds_ung_dung: &[String]) -> (&'static str, Option<String>, Vec<String>) {
    let c = Cau::tao(cau);
    let ds = quet(&c);
    let hd = hanh_dong(&c, &ds);
    if hd == "khong_ro" {
        return (hd, None, Vec::new());
    }
    let mut da_dung = vec![false; c.n()];
    let mut ung = None;
    if hd == "mo" {
        ung = ung_dung::tim(&c, ds_ung_dung, &mut da_dung);
    }
    // Với đồng bộ, phần câu sau chỗ nhắc tệp mẫu ("giống tệp đầu tiên") không dùng để lọc tệp.
    let mut den = c.n();
    if hd == "dong_bo" {
        if let Some(m) = ds.iter().find(|x| x.loai == Loai::DongMau) {
            den = m.vt;
        }
    }
    // Với đồng bộ, "tệp đầu tiên", "tệp thứ hai" thường chỉ tệp mẫu chứ không giới hạn tệp cần đổi.
    let tep = loc_tep::chon(&c, den, tep_dang_chon, &da_dung, cau, hd != "dong_bo");
    (hd, ung, tep)
}
