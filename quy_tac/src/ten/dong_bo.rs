//! Đặt tên một nhóm tệp theo phần mô tả của một tệp mẫu (hàm thuần, theo đặc tả pha 2):
//! mỗi tệp nhận mô tả của mẫu, `YYYY-MM` theo ngày sửa của chính nó, đuôi của chính nó viết
//! thường; trùng với mẫu hoặc tệp đứng trước thì thêm " (2)", " (3)"... trước đuôi.
use std::collections::HashSet;

use super::tach::{ghep_ten, tach_duoi, tien_to_chuan};
use crate::tep::Ngay;
use crate::van_ban::nfc;

/// Phần mô tả của tệp mẫu: bỏ đuôi và bỏ `YYYY-MM ` (hoặc `YYYY-MM-DD `) ở đầu.
pub fn mo_ta_mau(mau: &str) -> String {
    let (goc, _) = tach_duoi(mau.trim());
    match tien_to_chuan(&goc) {
        Some((_, _, con_lai)) => con_lai.to_string(),
        None => goc.trim().to_string(),
    }
}

fn khoa(ten: &str) -> String {
    nfc(ten).to_lowercase()
}

/// `tep` là danh sách (tên, ngày sửa). Trả về tên mới theo đúng thứ tự.
/// Thiếu ngày sửa thì giữ tiền tố của tệp mẫu.
pub fn ten_dong_bo(mau: &str, tep: &[(String, Option<Ngay>)]) -> Vec<String> {
    let mau = nfc(mau);
    let mo_ta = mo_ta_mau(&mau);
    let (goc_mau, _) = tach_duoi(mau.trim());
    let tien_to_mau = tien_to_chuan(&goc_mau).map(|(n, t, _)| format!("{:04}-{:02}", n, t)).unwrap_or_default();
    let mut da_dung: HashSet<String> = HashSet::new();
    da_dung.insert(khoa(mau.trim()));
    let mut kq = Vec::with_capacity(tep.len());
    for (ten, sua) in tep {
        let (_, duoi) = tach_duoi(nfc(ten.trim()).as_str());
        let nt = sua.map(|n| n.nam_thang()).unwrap_or_else(|| tien_to_mau.clone());
        let mut ten_moi = ghep_ten(&nt, &mo_ta, &duoi);
        let mut so = 2;
        while da_dung.contains(&khoa(&ten_moi)) {
            ten_moi = ghep_ten(&nt, &format!("{} ({})", mo_ta, so), &duoi);
            so += 1;
        }
        da_dung.insert(khoa(&ten_moi));
        kq.push(ten_moi);
    }
    kq
}
