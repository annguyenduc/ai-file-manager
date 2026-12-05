//! Luồng nền của chỉ mục: nạp hoặc lập cây, theo nhật ký liên tục, duyệt lại
//! khi mất dấu, thử lại thư mục không mở được, lưu định kỳ và khi đóng.
//!
//! Đây là luồng DUY NHẤT ghi vào cây. Lúc duyệt cả gốc nó mượn thêm các luồng
//! tạm (`CauHinh::so_luong`) rồi trả lại.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::cap_nhat::{cap_nhat, doc_khoa, ghi_khoa, LoiCapNhat};
use crate::chi_muc::{Chung, Pha};
use crate::duyet::duyet;
use crate::nhat_ky::{self, NhatKy};
use crate::win::{mo_thu_muc, Tay};
use crate::{luu, o_dia};

/// Một thư mục chờ thử lại.
struct ChoThuLai {
    x: u32,
    frn: u64,
    lan: u32,
    ke: Instant,
}

/// Trạng thái riêng của luồng nền cho một gốc.
struct TheoDoi {
    ntfs: bool,
    nk: Option<NhatKy>,
    goi_y: Option<Tay>,
    thu_lai: Vec<ChoThuLai>,
    /// Cây có đổi chưa lưu.
    ban: bool,
    /// Đã có cây dùng được (nạp hoặc lập xong).
    co_cay: bool,
    lan_duyet: Instant,
    /// Lý do phải duyệt lại cả gốc ở vòng tới.
    can_duyet_lai: Option<String>,
}

/// Tên tệp lưu của một gốc: "o_C.tim" cho ổ, "thu_muc_<băm>.tim" cho thư mục.
pub(crate) fn ten_tep(goc: &str) -> String {
    if goc.len() == 2 {
        return format!("o_{}.tim", &goc[..1].to_ascii_uppercase());
    }
    // FNV-1a 64 bit trên đường dẫn chữ thường.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in goc.to_lowercase().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("thu_muc_{h:016x}.tim")
}

fn duong_tep(chung: &Chung, i: usize) -> PathBuf {
    chung.cau_hinh.thu_muc_luu.join(ten_tep(&chung.cac_goc[i].ten))
}

/// Mở nhật ký và tay cầm gốc (gợi ý cho OpenFileById). Không mở được thì gốc chạy kiểu duyệt định kỳ.
fn mo_nhat_ky(chung: &Chung, i: usize, td: &mut TheoDoi) {
    td.nk = None;
    td.goi_y = None;
    if !td.ntfs {
        return;
    }
    let ten = &chung.cac_goc[i].ten;
    let Some(o) = o_dia::ky_tu_o(ten) else { return };
    let duong: Vec<u16> = format!("\\\\?\\{ten}").encode_utf16().collect();
    if let (Ok(nk), Ok(gy)) = (nhat_ky::mo(&o), mo_thu_muc(&duong)) {
        td.nk = Some(nk);
        td.goi_y = Some(gy);
    }
}

/// Nạp tệp đã lưu vào cây. Trả true nếu nạp được và đúng gốc.
fn nap_tep(chung: &Chung, i: usize) -> bool {
    let tep = duong_tep(chung, i);
    if !tep.exists() {
        return false;
    }
    match luu::nap(&tep) {
        Ok(c) if c.goc.eq_ignore_ascii_case(&chung.cac_goc[i].ten) => {
            let cu = std::mem::replace(&mut *ghi_khoa(&chung.cac_goc[i].cay), c);
            drop(cu);
            true
        }
        _ => false, // tệp hỏng hoặc của gốc khác: lập lại
    }
}

/// Lưu bản gọn của cây rồi thay cây trong bộ nhớ bằng bản gọn đó.
fn luu_goc(chung: &Chung, i: usize, td: &mut TheoDoi) {
    let goc = &chung.cac_goc[i];
    let tep = duong_tep(chung, i);
    let co_thu_muc = std::fs::create_dir_all(&chung.cau_hinh.thu_muc_luu).is_ok();
    {
        // Cây đã gọn (vừa duyệt, chưa đổi gì): ghi thẳng dưới khoá đọc, khỏi dựng lại.
        let c = doc_khoa(&goc.cay);
        if c.them.is_empty() && c.so_song == c.vt_ten.len() as u64 {
            if co_thu_muc && luu::ghi(&c, &tep).is_ok() {
                td.ban = false;
            }
            return;
        }
    }
    let gon = doc_khoa(&goc.cay).xay_lai();
    if co_thu_muc && luu::ghi(&gon, &tep).is_ok() {
        td.ban = false;
    }
    let cu = std::mem::replace(&mut *ghi_khoa(&goc.cay), gon);
    drop(cu);
    // Bản gọn đánh số lại thư mục: tra lại hàng chờ thử lại theo mã tệp.
    let c = doc_khoa(&goc.cay);
    td.thu_lai.retain_mut(|t| match c.tim_frn(t.frn) {
        Some(x) => {
            t.x = x;
            true
        }
        None => false,
    });
}

/// Duyệt cả gốc (lần đầu, hoặc lại khi mất dấu / gốc không có nhật ký).
/// Trong lúc duyệt lại, cây cũ vẫn nằm nguyên trong khoá nên tìm vẫn chạy.
fn lap(chung: &Chung, i: usize, td: &mut TheoDoi) {
    let goc = &chung.cac_goc[i];
    goc.tien_do.store(0, Ordering::Relaxed);
    chung.dat_pha(i, if td.co_cay { Pha::DuyetLai } else { Pha::LapLanDau });
    // Ghi nhận vị trí nhật ký TRƯỚC khi duyệt: thay đổi trong lúc duyệt sẽ được đọc lại sau.
    mo_nhat_ky(chung, i, td);
    let (ma_nk, usn) = td.nk.as_ref().map_or((0, 0), |n| (n.ma, n.ke));
    let (mut c, tk) = duyet(&goc.ten, chung.cau_hinh.so_luong, td.ntfs, &goc.tien_do, &chung.dung);
    td.lan_duyet = Instant::now();
    td.can_duyet_lai = None;
    if tk.bi_dung {
        return;
    }
    if let Some(&(_, ma)) = tk.tm_loi.iter().find(|p| p.0 == 0) {
        if !td.co_cay {
            let ten = &goc.ten;
            chung.dat_pha(i, Pha::Loi(loi::trf!("couldn't open root {ten}: Windows error code {ma}", "không mở được gốc {ten}: mã lỗi Windows {ma}")));
        }
        return;
    }
    c.ma_nk = ma_nk;
    c.usn = usn;
    let bay_gio = Instant::now();
    td.thu_lai = tk
        .tm_loi
        .iter()
        .filter(|&&(x, _)| c.d_frn[x as usize] != 0)
        .map(|&(x, _)| ChoThuLai { x, frn: c.d_frn[x as usize], lan: 0, ke: bay_gio + Duration::from_secs(2) })
        .collect();
    let cu = std::mem::replace(&mut *ghi_khoa(&goc.cay), c);
    drop(cu);
    td.co_cay = true;
    td.ban = true;
    // Báo sẵn sàng trước, rồi mới lưu (cây vừa duyệt đã gọn, ghi thẳng không dựng lại).
    chung.dat_pha(i, Pha::SanSang);
    luu_goc(chung, i, td);
}

/// Một vòng theo nhật ký cho gốc `i`.
fn vong(chung: &Chung, i: usize, td: &mut TheoDoi, dem: &mut [u8]) {
    let (Some(nk), Some(gy)) = (&td.nk, &td.goi_y) else { return };
    let bay_gio = Instant::now();
    let den_han: Vec<(u32, u64)> = td.thu_lai.iter().filter(|t| t.ke <= bay_gio).map(|t| (t.x, t.frn)).collect();
    let ch = &chung.cau_hinh;
    match cap_nhat(&chung.cac_goc[i].cay, nk, gy.0, dem, &den_han, ch.tran_thu_muc_doi, ch.so_luong) {
        Ok(kq) => {
            td.ban |= kq.co_doi;
            // Thư mục đến hạn đã được thử trong vòng này: bỏ khỏi hàng chờ; cái nào
            // vẫn hỏng (kể cả hỏng lần đầu) thì xếp lại với khoảng chờ dài dần 2, 8, 32 giây.
            let lan_cu: HashMap<u32, u32> = td.thu_lai.iter().map(|t| (t.x, t.lan)).collect();
            let hong: std::collections::HashSet<u32> = kq.tm_loi.iter().map(|p| p.0).collect();
            td.thu_lai.retain(|t| t.ke > bay_gio && !hong.contains(&t.x));
            for (x, frn, _ma) in kq.tm_loi {
                let lan = lan_cu.get(&x).map_or(1, |l| l + 1);
                if lan <= ch.so_lan_thu_lai {
                    let cho = Duration::from_secs(2u64 << (2 * (lan - 1)).min(20));
                    td.thu_lai.push(ChoThuLai { x, frn, lan, ke: bay_gio + cho });
                }
            }
            chung.danh_dau_cap_nhat(i);
        }
        Err(LoiCapNhat::MatDau(l)) => td.can_duyet_lai = Some(l),
        Err(LoiCapNhat::QuaTran(n)) => td.can_duyet_lai = Some(format!("{n} thư mục đổi, vượt mức trần")),
    }
}

pub(crate) fn chay(chung: Arc<Chung>) {
    let n = chung.cac_goc.len();
    let mut td: Vec<TheoDoi> = chung
        .cac_goc
        .iter()
        .map(|g| TheoDoi {
            ntfs: !chung.cau_hinh.ep_khong_nhat_ky && o_dia::he_tep(&g.ten).is_some_and(|h| h.eq_ignore_ascii_case("NTFS")),
            nk: None,
            goi_y: None,
            thu_lai: Vec::new(),
            ban: false,
            co_cay: false,
            lan_duyet: Instant::now(),
            can_duyet_lai: None,
        })
        .collect();
    let mut dem = vec![0u8; 1 << 16];
    let dung = || chung.dung.load(Ordering::SeqCst);

    // 1. Nạp mọi gốc đã có tệp lưu và đưa về hiện tại (nhanh), trước khi lập gốc mới (chậm).
    for i in 0..n {
        if dung() {
            break;
        }
        if !nap_tep(&chung, i) {
            continue;
        }
        td[i].co_cay = true;
        mo_nhat_ky(&chung, i, &mut td[i]);
        if td[i].nk.is_some() {
            vong(&chung, i, &mut td[i], &mut dem);
            if td[i].can_duyet_lai.is_none() {
                chung.dat_pha(i, Pha::SanSang);
                continue;
            }
        } else {
            // Không có nhật ký: không biết gì đổi trong lúc đóng, duyệt lại ở nền.
            td[i].can_duyet_lai = Some("gốc không có nhật ký".into());
        }
        chung.dat_pha(i, Pha::DuyetLai);
    }
    // 2. Lập lần đầu các gốc chưa có tệp lưu.
    for i in 0..n {
        if dung() {
            break;
        }
        if !td[i].co_cay {
            lap(&chung, i, &mut td[i]);
        }
    }
    // 3. Theo dõi liên tục.
    let mut lan_luu = Instant::now();
    let ch = &chung.cau_hinh;
    while !dung() {
        for i in 0..n {
            if dung() {
                break;
            }
            let t = &mut td[i];
            if t.can_duyet_lai.is_some() {
                lap(&chung, i, t);
            } else if t.nk.is_some() && t.co_cay {
                vong(&chung, i, t, &mut dem);
            } else if t.lan_duyet.elapsed() >= ch.chu_ky_duyet_khong_nhat_ky {
                t.can_duyet_lai = Some("tới kỳ duyệt lại".into());
            }
        }
        if lan_luu.elapsed() >= ch.chu_ky_luu {
            for i in 0..n {
                if td[i].ban && td[i].co_cay {
                    luu_goc(&chung, i, &mut td[i]);
                }
            }
            lan_luu = Instant::now();
        }
        chung.ngu(ch.chu_ky_theo_doi);
    }
    // 4. Đóng: lưu các gốc có đổi.
    for i in 0..n {
        if td[i].ban && td[i].co_cay {
            luu_goc(&chung, i, &mut td[i]);
        }
    }
}
