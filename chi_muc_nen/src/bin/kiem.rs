//! quanlytep_chimuc_kiem.exe: test tool (console) for the background indexer. Prints only
//! counts, timings and error codes; NEVER prints file names or paths.
//! quanlytep_chimuc_kiem.exe: công cụ kiểm (console) cho chỉ mục nền. Chỉ in
//! số đếm, thời gian, mã lỗi; KHÔNG in tên hay đường dẫn tệp.
//!
//! Commands (normal privileges, querying over the pipe):
//!   trang-thai [--ong h]          background index status
//!   so-khop [--ong h]             ask the (elevated) indexer to snapshot ENUM and reconcile
//!   tim <query> [--ong h]         search, printing only the result count and time
//!   tim-thu [query] [--ong h]     time searches over the pipe (default "e", limit 100):
//!                                 run 1 (cold after idle) then run 2 (warm);
//!                                 prints round-trip ms and result count, no names
//!   kiem-ong [--ong h]            print the pipe's ACL (user SID masked)
//!   thu-yeu-cau-sai [--ong h]     send malformed frames, check the indexer rejects them and stays alive
//! Commands needing drive read access (elevated for C:):
//!   so-khop-tai-cho <drive>       read MFT + catch up + ENUM + reconcile inside the process
//!   do-mft <drive> [runs]         time MFT reading, memory, search time
//!   do-nap <drive>                read MFT, then time building the file image and reloading (old CMNEN001 / new
//!                                 CMNEN002) entirely in memory: no file names written to disk
//!   do-nap-gia [entries]          like do-nap on a fake name table (default 3.7 million entries)
//!   do-nguoi-gia [entries]        fake name table: time warm search, after dropping the working set
//!                                 (EmptyWorkingSet), and with prefetch (PrefetchVirtualMemory)
//!   doc-lai <drive> [records]     compare FSCTL_GET_NTFS_FILE_RECORD records with the on-disk copy
//! Exit codes: 0 ok, 2 no background indexer, 3 elevation needed, 1 other error.
//! Lệnh (quyền thường, hỏi qua ống):
//!   trang-thai [--ong h]          trạng thái chỉ mục nền
//!   so-khop [--ong h]             nhờ chỉ mục nền (quyền cao) chụp ENUM và đối chiếu
//!   tim <truy vấn> [--ong h]      tìm, chỉ in số kết quả và thời gian
//!   tim-thu [truy vấn] [--ong h]  đo tìm qua ống (mặc định "e", giới hạn 100):
//!                                 lần 1 (nguội sau lúc nghỉ) rồi lần 2 (nóng);
//!                                 in ms khứ hồi và số kết quả, không in tên
//!   kiem-ong [--ong h]            in ACL của ống (SID người dùng được che)
//!   thu-yeu-cau-sai [--ong h]     gửi các khung hỏng, kiểm chỉ mục nền từ chối mà vẫn sống
//! Lệnh cần quyền đọc ổ (quyền cao với C:):
//!   so-khop-tai-cho <ổ>           đọc MFT + bắt kịp + ENUM + đối chiếu ngay trong tiến trình
//!   do-mft <ổ> [số lần]           đo đọc MFT, bộ nhớ, thời gian tìm
//!   do-nap <ổ>                    đọc MFT rồi đo dựng ảnh tệp và nạp lại (cũ CMNEN001 / mới
//!                                 CMNEN002) ngay trong bộ nhớ: không ghi tên tệp xuống đĩa
//!   do-nap-gia [số mục]           như do-nap trên bảng tên giả (mặc định 3,7 triệu mục)
//!   do-nguoi-gia [số mục]         bảng tên giả: đo tìm nóng, sau khi tự bỏ bộ nhớ làm việc
//!                                 (EmptyWorkingSet), và khi có nạp trước (PrefetchVirtualMemory)
//!   doc-lai <ổ> [số bản ghi]      so bản ghi FSCTL_GET_NTFS_FILE_RECORD với bản trên đĩa
//! Mã thoát: 0 được, 2 không có chỉ mục nền, 3 cần quyền cao, 1 lỗi khác.


use std::time::{Duration, Instant};

use chi_muc_nen::{dich_vu, luu, mft, ong, win};
use tim::ong_chi_muc::{self as oc, giao_thuc, LoiKhach};

fn lay_ong(a: &[String]) -> Option<String> {
    a.iter().position(|x| x == "--ong").and_then(|i| a.get(i + 1)).cloned()
}

fn bao_loi(e: &LoiKhach) -> i32 {
    match e {
        LoiKhach::KhongCoChiMucNen => {
            println!("ket_qua=KHONG_CO_CHI_MUC_NEN (tien trinh quanlytep_chimuc.exe khong chay, hoac chua dang ky tac vu)");
            2
        }
        LoiKhach::TraLoi(giao_thuc::Ma::ChuaSanSang) => {
            println!("ket_qua=CHUA_SAN_SANG (chi muc nen dang lap; thu lai sau it giay)");
            1
        }
        e => {
            println!("ket_qua=LOI {e:?}");
            1
        }
    }
}

fn mo_ong_tho(hau_to: Option<&str>) -> Result<win::H, u32> {
    let ten = oc::ten_ong(hau_to).map_err(|_| 0u32)?;
    let w = win::w(&ten);
    // GENERIC_READ | FILE_WRITE_DATA, OVERLAPPED, anonymous SQOS
    // GENERIC_READ | FILE_WRITE_DATA, OVERLAPPED, SQOS ẩn danh
    let h = unsafe { win::CreateFileW(w.as_ptr(), 0x8000_0002, 0, std::ptr::null_mut(), 3, 0x4000_0000 | 0x0010_0000, 0) };
    if h == win::INVALID {
        Err(win::loi_cuoi())
    } else {
        Ok(win::H(h))
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let lenh = a.first().map(String::as_str).unwrap_or("");
    let hau_to = lay_ong(&a);
    let ht = hau_to.as_deref();
    let ma = match lenh {
        "trang-thai" => match oc::trang_thai(ht) {
            Ok(s) => {
                print!("{s}");
                0
            }
            Err(e) => bao_loi(&e),
        },
        "so-khop" => {
            let t = Instant::now();
            match oc::so_khop(ht) {
                Ok(s) => {
                    print!("{s}");
                    println!("thoi_gian_cho_s={:.1}", t.elapsed().as_secs_f64());
                    0
                }
                Err(e) => bao_loi(&e),
            }
        }
        "tim" => {
            let Some(q) = a.get(1).filter(|q| *q != "--ong") else {
                println!("thieu truy van");
                std::process::exit(1)
            };
            match oc::tim_chi_tiet(q, 100, ht) {
                Ok(k) => {
                    println!("tong_so_khop={} so_muc_tra={} thoi_gian_ms={:.2}", k.tong_so, k.muc.len(), k.thoi_gian.as_secs_f64() * 1000.0);
                    0
                }
                Err(e) => bao_loi(&e),
            }
        }
        "tim-thu" => tim_thu(&a, ht),
        "do-nap" => do_nap(&a),
        "do-nap-gia" => do_nap_gia(&a),
        "do-nguoi-gia" => do_nguoi_gia(&a),
        "doc-lai" => {
            let Some(o) = a.get(1).and_then(|s| win::chuan_o(s)) else {
                println!("dung: doc-lai <o> [so_ban_ghi]");
                std::process::exit(1)
            };
            let n: usize = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(usize::MAX);
            match dich_vu::kiem_doc_lai(&o, n) {
                Ok(s) => {
                    print!("{s}");
                    0
                }
                Err(e) => {
                    println!("ket_qua=LOI {e}");
                    if e.contains("loi=5") {
                        3
                    } else {
                        1
                    }
                }
            }
        }
        "kiem-ong" => match mo_ong_tho(ht) {
            Ok(h) => {
                let sid = oc::sid_nguoi_dung().unwrap_or_default();
                let mong = ong::sddl(&sid, false).replace(&sid, "<SID_NGUOI_DUNG>");
                println!("acl_mong_doi={mong}");
                match ong::sddl_cua_tay(h.0, &sid) {
                    Ok(s) => {
                        println!("acl_ong={s}");
                        // "S:AI(" is only the label's auto-inherit flag, it does not change access
                        // "S:AI(" chỉ là cờ tự kế thừa của nhãn, không đổi quyền
                        let khop = s.replace("S:AI(", "S:(") == mong;
                        println!("acl_khop={}", if khop { "CO" } else { "KHONG" });
                        if khop {
                            0
                        } else {
                            1
                        }
                    }
                    Err(e) => {
                        println!("acl_ong=khong_doc_duoc loi={e}");
                        1
                    }
                }
            }
            Err(2) => bao_loi(&LoiKhach::KhongCoChiMucNen),
            Err(e) => {
                println!("ket_qua=LOI mo_ong={e}");
                1
            }
        },
        "thu-yeu-cau-sai" => thu_yeu_cau_sai(ht),
        "so-khop-tai-cho" => {
            let Some(o) = a.get(1).and_then(|s| win::chuan_o(s)) else {
                println!("dung: so-khop-tai-cho <o>");
                std::process::exit(1)
            };
            match dich_vu::so_khop_tai_cho(&o) {
                Ok(s) => {
                    print!("{s}");
                    0
                }
                Err(e) => {
                    println!("ket_qua=LOI {e}");
                    if e.contains("loi=5") || e.contains("loi=1 ") || e.ends_with("loi=1") {
                        println!("can_quyen_cao=CO (chay lenh nay trong cua so PowerShell quan tri)");
                        3
                    } else {
                        1
                    }
                }
            }
        }
        "do-mft" => do_mft(&a),
        _ => {
            println!("Lenh: trang-thai | so-khop | tim <q> | tim-thu [q] | kiem-ong | thu-yeu-cau-sai | so-khop-tai-cho <o> | do-mft <o> [so_lan] | do-nap <o> | doc-lai <o> [n]   (them --ong <hau_to> khi chay thu)");
            1
        }
    };
    std::process::exit(ma);
}

/// Time one search over the pipe, including the connection (round trip). Run 1 is the
/// "cold after idle" case if it runs before any other command; run 2 right after is "warm".
/// Prints only counts and timings, never names or the search string (only its character count).
/// Đo một lần tìm qua ống, tính cả kết nối (khứ hồi). Lần 1 là trường hợp
/// "nguội sau lúc nghỉ" nếu chạy trước mọi lệnh khác; lần 2 ngay sau là "nóng".
/// Chỉ in số đếm và thời gian, không in tên hay chuỗi tìm (chỉ số ký tự).
fn tim_thu(a: &[String], ht: Option<&str>) -> i32 {
    let q = a.get(1).filter(|q| *q != "--ong").map(String::as_str).unwrap_or("e");
    let gioi_han = 100usize;
    let mut ma = 0;
    for lan in 1..=2 {
        let t = Instant::now();
        let r = oc::tim_chi_tiet(q, gioi_han, ht);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        match r {
            Ok(k) => println!(
                "tim_thu lan={lan} {} so_ky_tu={} gioi_han={gioi_han} tong_so_khop={} so_muc_tra={} khu_hoi_ms={ms:.1}",
                if lan == 1 { "nguoi" } else { "nong" },
                q.chars().count(),
                k.tong_so,
                k.muc.len()
            ),
            Err(e) => {
                print!("tim_thu lan={lan} khu_hoi_ms={ms:.1} ");
                ma = bao_loi(&e);
                break;
            }
        }
    }
    ma
}

/// Time loading: build the table from the MFT, then build the old (CMNEN001) and new (CMNEN002)
/// file images in memory and reload each 3 times. Writes nothing to disk (a real drive has
/// real file names). The disk-read part at boot can only be measured on a real machine
/// (the TRANG_THAI_LUU line: mo_tep, doc_tep, dung_bang).
/// Đo nạp: dựng bảng từ MFT, rồi dựng ảnh tệp cũ (CMNEN001) và mới (CMNEN002)
/// trong bộ nhớ và nạp lại mỗi loại 3 lần. Không ghi gì xuống đĩa (ổ thật có
/// tên tệp thật). Phần đọc đĩa lúc khởi động máy chỉ đo được trên máy thật
/// (dòng TRANG_THAI_LUU: mo_tep, doc_tep, dung_bang).
fn do_nap(a: &[String]) -> i32 {
    let Some(o) = a.get(1).and_then(|s| win::chuan_o(s)) else {
        println!("dung: do-nap <o>");
        return 1;
    };
    println!("o={o} quyen_cao={}", if win::quyen_cao() { "CO" } else { "KHONG" });
    let (b, tk) = match mft::lap_tu_mft(&o) {
        Ok(x) => x,
        Err(e) => {
            println!("ket_qua=LOI {e}");
            return if e.contains("loi=5") { 3 } else { 1 };
        }
    };
    println!("doc_mft_tong_s={:.3} so_muc={} so_ban_ghi_song={} lien_ket_phu={}", tk.tong, b.so_muc_song, b.so_bg_song, b.phu.values().map(|v| v.len()).sum::<usize>());
    do_nap_bang(&b, &o)
}

#[link(name = "kernel32")]
extern "system" {
    fn K32EmptyWorkingSet(p: isize) -> i32;
}

/// Measure the effect of losing the working set on the first search, on a fake table
/// the size of drive C:. Page faults here are soft faults (pages still on the standby list); after
/// many hours of real idle, pages may have gone to the page file (hard faults, slower).
/// Đo ảnh hưởng của việc mất bộ nhớ làm việc lên lần tìm đầu, trên bảng giả
/// cỡ ổ C:. Lỗi trang ở đây là lỗi mềm (trang còn trong danh sách chờ); sau
/// nhiều giờ nghỉ thật, trang có thể đã ra tệp phân trang (lỗi cứng, chậm hơn).
fn do_nguoi_gia(a: &[String]) -> i32 {
    let n: u32 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(3_700_000).clamp(1000, 20_000_000);
    let b = bang_gia(n);
    let do_tim = |nhan: &str| {
        let lt = win::so_loi_trang();
        let t = Instant::now();
        let (tong, ds) = b.tim("e", 100);
        println!("{nhan} ms={:.1} tong_so_khop={tong} so_muc_tra={} loi_trang={}", t.elapsed().as_secs_f64() * 1000.0, ds.len(), win::so_loi_trang() - lt);
    };
    do_tim("nong_lan_1");
    do_tim("nong_lan_2");
    for lan in 1..=2 {
        unsafe { K32EmptyWorkingSet(-1) };
        std::thread::sleep(Duration::from_millis(300));
        do_tim(&format!("sau_bo_bo_nho_lam_viec_lan_{lan}"));
        unsafe { K32EmptyWorkingSet(-1) };
        std::thread::sleep(Duration::from_millis(300));
        fn v<T>(x: &[T]) -> (*const u8, usize) {
            (x.as_ptr() as *const u8, std::mem::size_of_val(x))
        }
        let t = Instant::now();
        let ok = win::nap_truoc(&[v(&b.gap), v(&b.vt_gap), v(&b.m_bg), v(&b.co), v(&b.dau), v(&b.m_cha), v(&b.vt_ten), v(&b.ten), v(&b.seq)]);
        println!("nap_truoc_lan_{lan} ms={:.1} ok={}", t.elapsed().as_secs_f64() * 1000.0, ok);
        do_tim(&format!("sau_bo_bo_nho_co_nap_truoc_lan_{lan}"));
    }
    let (ws, dinh, rieng) = win::bo_nho_mib();
    println!("bo_nho_mib={ws:.1} dinh_bo_nho_mib={dinh:.1} bo_nho_rieng_mib={rieng:.1}");
    0
}

/// Like `do-nap` but on a FAKE table of `so_muc` entries (generated names, with uppercase and
/// accented letters), to measure at drive-C: scale without touching real names.
/// Như `do-nap` nhưng trên bảng GIẢ `so_muc` mục (tên tự sinh, có chữ hoa và
/// chữ có dấu), để đo ở cỡ ổ C: mà không đụng tên thật.
fn do_nap_gia(a: &[String]) -> i32 {
    let n: u32 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(3_700_000).clamp(1000, 20_000_000);
    let b = bang_gia(n);
    let (r, g) = b.byte_ten();
    println!("bang_gia so_muc={} ten_rieng_mib={:.1} ten_gap_mib={:.1}", b.so_muc_song, r as f64 / 1048576.0, g as f64 / 1048576.0);
    do_nap_bang(&b, "C:")
}

/// Fake name table of `n` entries (generated, with uppercase, accented letters, nested directories).
/// Bảng tên giả `n` mục (tự sinh, có chữ hoa, chữ có dấu, thư mục lồng nhau).
fn bang_gia(n: u32) -> chi_muc_nen::bang::Bang {
    let mut b = chi_muc_nen::bang::Bang::moi("C:");
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let mut ngau = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    let am = ["tai", "lieu", "bao", "cao", "du", "an", "anh", "hop", "dong", "lib", "core", "test", "data", "img", "src", "win"];
    let co_dau = ["Tài", "liệu", "Báo", "cáo", "Dự", "án", "Ảnh", "Hợp", "đồng", "Quý", "Năm"];
    b.dat_mot_lien_ket(30, 1, chi_muc_nen::bang::GOC, b"goc", true);
    let mut thu_muc = vec![30u32];
    for i in 0..n {
        let r = ngau();
        let mut t = String::new();
        for k in 0..(2 + r % 4) {
            let v = ngau();
            if r % 7 == 0 {
                t.push_str(co_dau[(v % co_dau.len() as u64) as usize]);
            } else if r % 7 == 1 {
                let w = am[(v % am.len() as u64) as usize];
                t.push_str(&w[..1].to_uppercase());
                t.push_str(&w[1..]);
            } else {
                t.push_str(am[(v % am.len() as u64) as usize]);
            }
            if k > 0 && v % 3 == 0 {
                t.push('_');
            }
        }
        t.push_str(&format!("{}", r % 1000));
        let la_tm = r % 10 == 0;
        if !la_tm {
            t.push_str([".txt", ".dll", ".png", ".rs", ".docx"][(r % 5) as usize]);
        }
        let cha = thu_muc[(ngau() % thu_muc.len() as u64) as usize];
        let idx = 31 + i;
        b.dat_mot_lien_ket(idx, 1, cha, t.as_bytes(), la_tm);
        if la_tm {
            thu_muc.push(idx);
        }
    }
    b.thu_gon_bo_nho();
    b
}

fn do_nap_bang(b: &chi_muc_nen::bang::Bang, o: &str) -> i32 {
    let (b, o) = (b, o.to_string());
    let t = Instant::now();
    let cu = luu::cu::ma_hoa(&b);
    let t_cu = t.elapsed().as_secs_f64();
    let t = Instant::now();
    let moi = luu::ma_hoa(&b);
    let t_moi = t.elapsed().as_secs_f64();
    println!("anh_cu_CMNEN001_mib={:.1} dung_anh_cu_s={t_cu:.3}", cu.len() as f64 / 1048576.0);
    println!("anh_moi_CMNEN002_mib={:.1} dung_anh_moi_s={t_moi:.3} (= thoi gian giu khoa doc khi luu)", moi.len() as f64 / 1048576.0);
    let mut cu_s = Vec::new();
    let mut moi_s = Vec::new();
    let mut tg_moi = luu::ThoiGianNap::default();
    for _ in 0..3 {
        let t = Instant::now();
        let c = luu::cu::nap(&cu, &o).expect("nap cu");
        cu_s.push(t.elapsed().as_secs_f64());
        drop(c);
        let t = Instant::now();
        let mut tg = luu::ThoiGianNap::default();
        let c = luu::nap_tu(&moi[..], moi.len() as u64, &o, &mut tg).expect("nap moi");
        moi_s.push(t.elapsed().as_secs_f64());
        tg_moi = tg;
        if c.so_muc_song != b.so_muc_song || c.so_bg_song != b.so_bg_song {
            println!("ket_qua=LOI nap_lai_khac_so_muc");
            return 1;
        }
        drop(c);
    }
    let tt = |v: &mut Vec<f64>| {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v[v.len() / 2]
    };
    println!("nap_cu_CMNEN001_s_trung_vi={:.3} (doc + gap lai ten bang {} luong)", tt(&mut cu_s), std::thread::available_parallelism().map(|v| v.get()).unwrap_or(4).clamp(1, 16));
    println!("nap_moi_CMNEN002_s_trung_vi={:.3} (doc_s={:.3} dung_s={:.3})", tt(&mut moi_s), tg_moi.doc, tg_moi.dung);
    // searches give the same results on both tables
    // tìm như nhau trên hai bảng
    let c = luu::nap_tu(&moi[..], moi.len() as u64, &o, &mut luu::ThoiGianNap::default()).unwrap();
    let d = luu::cu::nap(&cu, &o).unwrap();
    let mut khop = true;
    for q in ["e", "a b", "zzqx", "1"] {
        if c.tim(q, 1_000_000).0 != d.tim(q, 1_000_000).0 || c.tim(q, 1_000_000).0 != b.tim(q, 1_000_000).0 {
            khop = false;
        }
    }
    println!("tim_giong_nhau_tren_3_bang={}", if khop { "CO" } else { "KHONG" });
    0
}

/// Send malformed frames, one connection each. The indexer must answer YeuCauSai or
/// disconnect, and afterwards still answer status requests normally.
/// Gửi khung hỏng: mỗi lần một kết nối. Chỉ mục nền phải trả YeuCauSai hoặc
/// ngắt, và sau đó vẫn trả lời trạng thái bình thường.
fn thu_yeu_cau_sai(ht: Option<&str>) -> i32 {
    let mut khung: Vec<(&str, Vec<u8>)> = Vec::new();
    let mut sai_dau = giao_thuc::ma_hoa_yeu_cau(&giao_thuc::YeuCau::TrangThai).unwrap();
    sai_dau[0] = b'X';
    khung.push(("sai_dau", sai_dau));
    let mut qua_dai = giao_thuc::ma_hoa_yeu_cau(&giao_thuc::YeuCau::TrangThai).unwrap();
    qua_dai[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    khung.push(("do_dai_4GiB", qua_dai));
    let mut lenh_la = giao_thuc::ma_hoa_yeu_cau(&giao_thuc::YeuCau::TrangThai).unwrap();
    lenh_la[5] = 9;
    khung.push(("lenh_ghi_gia_9", lenh_la));
    let mut khong_utf8 = giao_thuc::ma_hoa_yeu_cau(&giao_thuc::YeuCau::Tim { truy_van: "ab".into(), gioi_han: 5 }).unwrap();
    let n = khong_utf8.len();
    khong_utf8[n - 2] = 0xFF;
    khong_utf8[n - 1] = 0xFE;
    khung.push(("khong_utf8", khong_utf8));
    let mut ok = true;
    for (ten, k) in &khung {
        match mo_ong_tho(ht) {
            Ok(h) => {
                let _ = oc::io::ghi_du(h.0, k, Duration::from_secs(2));
                let mut d = [0u8; giao_thuc::DAI_DAU];
                let kq = match oc::io::doc_du(h.0, &mut d, Duration::from_secs(5)) {
                    Ok(()) => match giao_thuc::doc_dau_tra_loi(&d) {
                        Ok((m, _)) => format!("{m:?}"),
                        Err(e) => {
                            ok = false;
                            format!("tra_loi_hong {e:?}")
                        }
                    },
                    Err(e) => format!("bi_ngat loi={e}"),
                };
                if kq == "Duoc" {
                    ok = false;
                }
                println!("khung={ten} tra_loi={kq}");
            }
            Err(2) => return bao_loi(&LoiKhach::KhongCoChiMucNen),
            Err(e) => {
                println!("khung={ten} mo_ong_loi={e}");
                ok = false;
            }
        }
    }
    let song = oc::trang_thai(ht).is_ok();
    println!("van_tra_loi_trang_thai_sau_do={}", if song { "CO" } else { "KHONG" });
    println!("ket_qua={}", if ok && song { "DAT" } else { "KHONG_DAT" });
    if ok && song {
        0
    } else {
        1
    }
}

fn do_mft(a: &[String]) -> i32 {
    let Some(o) = a.get(1).and_then(|s| win::chuan_o(s)) else {
        println!("dung: do-mft <o> [so_lan]");
        return 1;
    };
    let so_lan: usize = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(1).clamp(1, 5);
    println!("o={o} quyen_cao={}", if win::quyen_cao() { "CO" } else { "KHONG" });
    for lan in 1..=so_lan {
        match mft::lap_tu_mft(&o) {
            Ok((b, tk)) => {
                let (ws, dinh, rieng) = win::bo_nho_mib();
                println!(
                    "lan={lan} chuan_bi={:.3}s (mo_o={:.3} boot={:.3} ban_ghi_0={:.3}) doc={:.3}s phan_tich={:.3}s ({} luong) ghep={:.3}s tong={:.3}s mib_doc={:.0} ban_ghi_mft={} so_ban_ghi_song={} so_muc={} lien_ket_phu={} fixup_hong={} ten_o_ban_ghi_phu={} muc_mo_coi={} ten_rieng_mib={:.1} ten_gap_mib={:.1} bo_nho_mib={ws:.1} dinh_bo_nho_mib={dinh:.1} bo_nho_rieng_mib={rieng:.1}",
                    tk.chuan_bi,
                    tk.mo_o,
                    tk.boot,
                    tk.ban_ghi_0,
                    tk.doc,
                    tk.phan_tich,
                    tk.so_luong_phan_tich,
                    tk.ghep,
                    tk.tong,
                    tk.byte_doc as f64 / 1048576.0,
                    tk.so_ban_ghi,
                    b.so_bg_song,
                    b.so_muc_song,
                    b.phu.values().map(|v| v.len()).sum::<usize>(),
                    tk.fixup_hong,
                    tk.ban_ghi_phu_co_ten,
                    b.dem_mo_coi(),
                    b.byte_ten().0 as f64 / 1048576.0,
                    b.byte_ten().1 as f64 / 1048576.0,
                );
                for q in ["e", "a b", "zzqx"] {
                    let t = Instant::now();
                    let (tong, ds) = b.tim(q, 100);
                    println!("  tim_mau=\"{q}\" tong_so_khop={tong} so_muc_tra={} thoi_gian_ms={:.2}", ds.len(), t.elapsed().as_secs_f64() * 1000.0);
                }
                let t = Instant::now();
                let mut c = b.clone();
                c.gon();
                println!("  gon_thu={:.3}s", t.elapsed().as_secs_f64());
            }
            Err(e) => {
                println!("lan={lan} ket_qua=LOI {e}");
                if e.contains("loi=5") {
                    println!("can_quyen_cao=CO");
                    return 3;
                }
                return 1;
            }
        }
    }

    0
}
