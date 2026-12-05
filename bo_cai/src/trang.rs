//! Các trang của trình cài đặt và thứ tự đi qua chúng (phần thuần; giao diện
//! ở `ui/bo_cai.slint`, nối ở `main.rs`).

pub const CHAO: i32 = 0;
pub const GIAY_PHEP: i32 = 1;
pub const THU_MUC: i32 = 2;
pub const THANH_PHAN: i32 = 3;
pub const SAN_SANG: i32 = 4;
pub const DANG_LAM: i32 = 5;
pub const XONG: i32 = 6;
pub const BAO_TRI: i32 = 7;
pub const XAC_NHAN_GO: i32 = 8;

/// Việc người dùng chọn.
pub const VIEC_CAI_MOI: i32 = 0;
pub const VIEC_SUA_DOI: i32 = 1;
pub const VIEC_CAI_LAI: i32 = 2;
pub const VIEC_GO: i32 = 3;

/// Thứ tự trang cho một việc. `tu_bao_tri`: bắt đầu ở trang bảo trì (đã cài).
pub fn luong(viec: i32, tu_bao_tri: bool) -> Vec<i32> {
    let mut v = match viec {
        VIEC_CAI_MOI => vec![CHAO, GIAY_PHEP, THU_MUC, THANH_PHAN, SAN_SANG],
        VIEC_SUA_DOI | VIEC_CAI_LAI => vec![THANH_PHAN, SAN_SANG],
        _ => vec![XAC_NHAN_GO],
    };
    if tu_bao_tri {
        v.insert(0, BAO_TRI);
    }
    v.extend([DANG_LAM, XONG]);
    v
}

/// Trang kế tiếp (nút Tiếp).
pub fn sau(viec: i32, tu_bao_tri: bool, trang: i32) -> Option<i32> {
    let l = luong(viec, tu_bao_tri);
    let i = l.iter().position(|&t| t == trang)?;
    l.get(i + 1).copied()
}

/// Trang trước (nút Quay lại). Không quay lại từ trang đang làm hay xong.
pub fn truoc(viec: i32, tu_bao_tri: bool, trang: i32) -> Option<i32> {
    if trang == DANG_LAM || trang == XONG {
        return None;
    }
    let l = luong(viec, tu_bao_tri);
    let i = l.iter().position(|&t| t == trang)?;
    i.checked_sub(1).map(|j| l[j])
}

/// Chia văn bản thành dòng ngắn hơn `rong` ký tự (ngắt ở dấu cách nếu được),
/// để hiện trong danh sách cuộn có dòng cao cố định.
pub fn chia_dong(van_ban: &str, rong: usize) -> Vec<String> {
    let mut ra = Vec::new();
    for dong in van_ban.replace("\r\n", "\n").replace('\t', "    ").split('\n') {
        let ky: Vec<char> = dong.trim_end().chars().collect();
        if ky.is_empty() {
            ra.push(String::new());
            continue;
        }
        let mut dau = 0;
        while dau < ky.len() {
            if ky.len() - dau <= rong {
                ra.push(ky[dau..].iter().collect());
                break;
            }
            let het = dau + rong;
            let cat = (dau + 1..=het).rev().find(|&i| ky[i] == ' ').unwrap_or(het);
            ra.push(ky[dau..cat].iter().collect::<String>().trim_end().to_string());
            dau = cat;
            while dau < ky.len() && ky[dau] == ' ' {
                dau += 1;
            }
        }
    }
    while ra.last().is_some_and(|d| d.is_empty()) {
        ra.pop();
    }
    ra
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn thu_tu_trang() {
        assert_eq!(luong(VIEC_CAI_MOI, false), [CHAO, GIAY_PHEP, THU_MUC, THANH_PHAN, SAN_SANG, DANG_LAM, XONG]);
        assert_eq!(luong(VIEC_SUA_DOI, true), [BAO_TRI, THANH_PHAN, SAN_SANG, DANG_LAM, XONG]);
        assert_eq!(luong(VIEC_GO, false), [XAC_NHAN_GO, DANG_LAM, XONG]);
        assert_eq!(sau(VIEC_CAI_MOI, false, GIAY_PHEP), Some(THU_MUC));
        assert_eq!(sau(VIEC_CAI_LAI, true, BAO_TRI), Some(THANH_PHAN));
        assert_eq!(sau(VIEC_GO, true, BAO_TRI), Some(XAC_NHAN_GO));
        assert_eq!(truoc(VIEC_GO, true, XAC_NHAN_GO), Some(BAO_TRI));
        assert_eq!(truoc(VIEC_GO, false, XAC_NHAN_GO), None);
        assert_eq!(truoc(VIEC_CAI_MOI, false, CHAO), None);
        assert_eq!(truoc(VIEC_CAI_MOI, false, DANG_LAM), None);
        assert_eq!(sau(VIEC_CAI_MOI, false, XONG), None);
    }

    #[test]
    fn chia_dong_dai() {
        assert_eq!(chia_dong("một hai ba bốn", 7), ["một hai", "ba bốn"]);
        assert_eq!(chia_dong("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        assert_eq!(chia_dong("a\r\n\r\nb\n\n", 10), ["a", "", "b"]);
        assert!(chia_dong(&"x ".repeat(500), 88).iter().all(|d| d.chars().count() <= 88));
    }
}
