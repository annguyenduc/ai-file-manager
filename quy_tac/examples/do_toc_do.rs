//! Đo tốc độ (chạy bản release):  cargo run --release --example do_toc_do
//! 1. Lập kế hoạch cho các bộ 20 ca của pha 2 (chỉ đọc do2\an_vong1\ca_an.jsonl, do2\an_vong2\ca_an2.jsonl
//!    và đáp án), kèm chấm đúng/sai; ca đáp án có dấu mà tên gốc không dấu được đếm riêng.
//! 2. Lập kế hoạch dọn rác và chuẩn hoá tên trên thư mục giả 5000 tệp.
//! 3. Áp dụng rồi hoàn tác 200 bước đổi tên trên thư mục giả.
//!
//! Mọi thư mục giả nằm trong ung_dung\thu_nghiem\tam_kiem_thu\quy_tac\<mã tiến trình>_<tên>\
//! và được xoá khi xong (thư mục `quy_tac` ở đó cũng xoá nếu đã rỗng).
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use quy_tac::rac::{tim_rac, TepXet};
use quy_tac::ten::{de_xuat_ten, ten_dong_bo, NguonNgay};
use quy_tac::tep::doc_ngay;
use quy_tac::van_ban::{bo_dau, nfc};
use quy_tac::*;
use serde_json::{json, Value};

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

/// Chạy một ca theo đặc tả pha 2, trả kết quả dạng JSON như pha 2.
fn chay_ca(v: &Value) -> Value {
    let tep = v.get("tep").and_then(Value::as_array).cloned().unwrap_or_default();
    match s(v, "viec").as_str() {
        "chuan_hoa" => json!({"ten_moi": de_xuat_ten(&s(v, "ten"), doc_ngay(&s(v, "sua")), NguonNgay::NgaySua).ten_moi}),
        "dong_bo" => {
            let ds: Vec<(String, Option<Ngay>)> = tep.iter().map(|t| (s(t, "ten"), doc_ngay(&s(t, "sua")))).collect();
            json!({"ten_moi": ten_dong_bo(&s(v, "mau"), &ds)})
        }
        "don_rac" => {
            let ds: Vec<TepXet> = tep
                .iter()
                .map(|t| TepXet {
                    ten: s(t, "ten"),
                    // Thiếu cỡ thì coi như không rõ (không phải 0 byte).
                    kich_thuoc: t.get("kb").and_then(Value::as_f64).map_or(u64::MAX, |kb| (kb * 1024.0) as u64),
                    ngay_sua: doc_ngay(&s(t, "sua")),
                })
                .collect();
            let rac: Vec<String> = tim_rac(doc_ngay(&s(v, "hom_nay")).unwrap(), &ds).into_iter().map(|(i, _)| ds[i].ten.clone()).collect();
            json!({"rac": rac})
        }
        _ => {
            let mang = |k: &str| -> Vec<String> {
                v.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
            };
            let y = phan_tich_lenh(&s(v, "cau"), &mang("tep_dang_chon"), &mang("ung_dung"));
            let hd = match y.viec {
                ViecLenh::Mo => "mo",
                ViecLenh::Gui => "gui",
                ViecLenh::ChuanHoa => "chuan_hoa",
                ViecLenh::DongBo => "dong_bo",
                ViecLenh::DonRac => "don_rac",
                ViecLenh::KhongRo => "khong_ro",
            };
            json!({"hanh_dong": hd, "ung_dung": y.ung_dung, "tep": y.tep})
        }
    }
}

fn chuan(v: &Value, bo: bool) -> Value {
    match v {
        Value::String(x) => Value::String(if bo { bo_dau(&nfc(x)) } else { nfc(x) }),
        Value::Array(a) => {
            let mut a: Vec<Value> = a.iter().map(|x| chuan(x, bo)).collect();
            a.sort_by_key(|x| x.to_string());
            Value::Array(a)
        }
        khac => khac.clone(),
    }
}

fn doc_jsonl(p: &Path) -> Vec<Value> {
    fs::read_to_string(p).unwrap().lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l.trim_start_matches('\u{feff}')).unwrap()).collect()
}

fn do_bo_ca(ten: &str, ca: &Path, dap_an: &Path) {
    let ca = doc_jsonl(ca);
    let da = doc_jsonl(dap_an);
    let t = Instant::now();
    let kq: Vec<Value> = ca.iter().map(chay_ca).collect();
    let lan_dau = t.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    for _ in 0..100 {
        std::hint::black_box(ca.iter().map(chay_ca).count());
    }
    let tb = t.elapsed().as_secs_f64() * 1000.0 / 100.0;
    let (mut dung, mut dung_bo_dau) = (0, 0);
    let mut sai = Vec::new();
    for (c, k) in ca.iter().zip(&kq) {
        let d = da.iter().find(|d| d["id"] == c["id"]).unwrap();
        let khop = |bo: bool| d.as_object().unwrap().iter().filter(|(k2, _)| *k2 != "id").all(|(k2, v)| chuan(v, bo) == chuan(&k[k2.as_str()], bo));
        if khop(false) {
            dung += 1;
        } else if khop(true) {
            dung_bo_dau += 1;
        } else {
            sai.push(format!("{}: nhận {} ; đáp án {}", c["id"], k, d));
        }
    }
    println!(
        "{ten}: {} ca, lượt đầu {:.3} ms (lượt đầu của cả chương trình gồm dựng regex), trung bình {:.3} ms/lượt cả bộ; đúng {} ca, \
         chỉ khác dấu (đáp án pha 2 có thêm dấu) {} ca, sai {} ca",
        ca.len(),
        lan_dau,
        tb,
        dung,
        dung_bo_dau,
        sai.len()
    );
    for x in sai {
        println!("   SAI {x}");
    }
}

/// Thư mục chung cho mọi thư mục giả của crate này.
fn goc_tam() -> PathBuf {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("thu_nghiem").join("tam_kiem_thu").join("quy_tac");
    std::path::absolute(&p).unwrap_or(p)
}

fn thu_muc_gia(ten: &str) -> PathBuf {
    let p = goc_tam().join(format!("{}_{}", std::process::id(), ten));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

fn do_5000() {
    let p = thu_muc_gia("do_5000");
    let mau = ["Bao cao tien do", "Mặt_bằng_tầng", "du_toan_v2", "Hop dong (1)", "IMG_", "~$Thu moi", "tai_lieu.pdf"];
    let duoi = ["docx", "dwg", "xlsx", "pdf", "jpg", "docx", "part"];
    for i in 0..5000 {
        let k = i % mau.len();
        let ten = format!("{} {} final.{}", mau[k], i, duoi[k]);
        fs::write(p.join(ten), if i % 50 == 0 { &b""[..] } else { &b"noi dung"[..] }).unwrap();
    }
    let t = Instant::now();
    let kh_rac = don_rac(&p).unwrap();
    let ms_rac = t.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    let nc = NguCanh::doc(&p, &[]).unwrap();
    let ms_liet_ke = t.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    let kh_ten = chuan_hoa_ten(&nc.tep_trong_thu_muc);
    let ms_ten = t.elapsed().as_secs_f64() * 1000.0;
    println!(
        "Thư mục giả 5000 tệp: dọn rác (gồm liệt kê) {:.1} ms -> {} bước; liệt kê {:.1} ms; \
         chuẩn hoá tên 5000 tệp {:.1} ms -> {} bước, {} không chắc, {} xung đột",
        ms_rac,
        kh_rac.buoc.len(),
        ms_liet_ke,
        ms_ten,
        kh_ten.buoc.len(),
        kh_ten.so_khong_chac(),
        kh_ten.buoc.iter().filter(|b| b.xung_dot.is_some()).count()
    );
    // Tách phần thời gian: quy tắc tên thuần, đổi giờ địa phương, kiểm xung đột.
    let t = Instant::now();
    for x in &nc.tep_trong_thu_muc {
        std::hint::black_box(de_xuat_ten(&x.ten(), Some(Ngay::moi(2026, 11, 2)), NguonNgay::NgaySua));
    }
    let ms_quy_tac = t.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    for x in &nc.tep_trong_thu_muc {
        std::hint::black_box(x.ngay());
    }
    let ms_gio = t.elapsed().as_secs_f64() * 1000.0;
    let mut kh2 = kh_ten.clone();
    let t = Instant::now();
    quy_tac::kiem_tra(&mut kh2);
    let ms_kiem = t.elapsed().as_secs_f64() * 1000.0;
    println!("   trong đó: quy tắc tên {:.1} ms, đổi giờ địa phương {:.1} ms, kiểm xung đột {:.1} ms", ms_quy_tac, ms_gio, ms_kiem);
    fs::remove_dir_all(&p).unwrap();
}

fn do_200() {
    let p = thu_muc_gia("do_200");
    let ds: Vec<TepChon> = (0..200)
        .map(|i| {
            let f = p.join(format!("bien_ban_nghiem_thu_{:03} final.docx", i));
            fs::write(&f, b"x").unwrap();
            TepChon::doc(&f).unwrap()
        })
        .collect();
    let kh = chuan_hoa_ten(&ds);
    assert_eq!(kh.buoc.len(), 200);
    assert!(!kh.co_xung_dot());
    let t = Instant::now();
    let nk = ap_dung(&kh);
    let ms_ap = t.elapsed().as_secs_f64() * 1000.0;
    assert!(nk.tron_ven(), "{:?}", nk.loi);
    let t = Instant::now();
    let kq = hoan_tac(&nk);
    let ms_hoan = t.elapsed().as_secs_f64() * 1000.0;
    assert!(kq.tron_ven());
    let con: usize = ds.iter().filter(|t| t.duong_dan.exists()).count();
    println!("200 bước đổi tên: áp dụng {:.1} ms (gồm kiểm lại), hoàn tác {:.1} ms; sau hoàn tác còn đúng tên cũ {}/200", ms_ap, ms_hoan, con);
    fs::remove_dir_all(&p).unwrap();
}

fn main() {
    let do2 = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("do2");
    do_bo_ca("Bộ 8 ví dụ công khai", &do2.join("vi_du_ca.jsonl"), &do2.join("vi_du_dap_an.jsonl"));
    do_bo_ca("Bộ 20 ca ẩn vòng 1", &do2.join("an_vong1").join("ca_an.jsonl"), &do2.join("an_vong1").join("dap_an.jsonl"));
    do_bo_ca("Bộ 20 ca ẩn vòng 2", &do2.join("an_vong2").join("ca_an2.jsonl"), &do2.join("an_vong2").join("dap_an2.jsonl"));
    do_5000();
    do_200();
    let _ = fs::remove_dir(goc_tam());
}
