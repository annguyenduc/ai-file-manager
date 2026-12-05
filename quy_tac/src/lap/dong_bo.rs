//! Lập kế hoạch đồng bộ tên các tệp cùng bộ theo một tệp mẫu.
use crate::ke_hoach::{Buoc, HanhDong, KeHoach, LoaiViec};
use crate::kiem_tra::hoan_thien;
use crate::ten::tach::{tach_duoi, tien_to_chuan};
use crate::ten::{de_xuat_ten, mo_ta_mau, ten_dong_bo, NguonNgay};
use crate::tep::TepChon;
use crate::van_ban::khoa_ten;

/// Chọn mẫu khi người dùng không chỉ: tệp đầu tiên trong nhóm đã có dạng chuẩn
/// `YYYY-MM <mô tả>.đuôi`. Không có thì lấy tên chuẩn hoá của tệp đầu tiên (không chắc).
fn chon_mau(cac_tep: &[TepChon]) -> Option<(String, bool)> {
    for t in cac_tep.iter().filter(|t| !t.la_thu_muc) {
        let ten = t.ten();
        let (goc, _) = tach_duoi(&ten);
        if tien_to_chuan(&goc).is_some_and(|(_, _, mo_ta)| !mo_ta.is_empty()) {
            return Some((ten, false));
        }
    }
    let dau = cac_tep.iter().find(|t| !t.la_thu_muc)?;
    Some((de_xuat_ten(&dau.ten(), dau.ngay(), NguonNgay::NgaySua).ten_moi, true))
}

/// Đặt tên các tệp theo mẫu chung. `mau` là tên tệp mẫu (đã chuẩn); `None` thì tự chọn.
/// Tệp mang đúng tên mẫu được giữ nguyên.
pub fn dong_bo_ten(cac_tep: &[TepChon], mau: Option<&str>) -> KeHoach {
    let mut kh = KeHoach::moi(LoaiViec::DongBoTen);
    let (mau, mau_doan) = match mau {
        Some(m) => (m.to_string(), false),
        None => match chon_mau(cac_tep) {
            Some(x) => x,
            None => {
                kh.ghi_chu.push(loi::ngon_ngu::tr("No files to sync", "Không có tệp nào để đồng bộ").into());
                return kh;
            }
        },
    };
    let mo_ta = mo_ta_mau(&mau);
    if mau_doan {
        kh.ghi_chu.push(loi::trf!("No file follows the standard yet; using \"{}\" as the template for now (uncertain)", "Chưa có tệp mẫu đã chuẩn; tạm lấy \"{}\" làm mẫu (không chắc)", mau));
    } else {
        kh.ghi_chu.push(loi::trf!("Template file: \"{}\"", "Tệp mẫu: \"{}\"", mau));
    }
    let can_doi: Vec<&TepChon> =
        cac_tep.iter().filter(|t| !t.la_thu_muc && khoa_ten(&t.ten()) != khoa_ten(mau.trim())).collect();
    let vao: Vec<(String, Option<crate::tep::Ngay>)> = can_doi.iter().map(|t| (t.ten(), t.ngay())).collect();
    let ten_moi = ten_dong_bo(&mau, &vao);
    for (t, moi) in can_doi.iter().zip(ten_moi) {
        if moi == t.ten() {
            continue;
        }
        let mut ly_do = loi::trf!("Following the template: shared description \"{}\"", "Theo tệp mẫu: mô tả chung \"{}\"", mo_ta);
        let mut khong_chac = mau_doan;
        match t.ngay() {
            Some(n) => ly_do.push_str(&loi::trf!(", prefix {} from the file's own modified date", ", tiền tố {} theo ngày sửa của chính tệp", n.nam_thang())),
            None => {
                ly_do.push_str(loi::ngon_ngu::tr(". Uncertain because: the modified date couldn't be read, so the template's prefix is used", ". Không chắc vì: không đọc được ngày sửa, dùng tiền tố của mẫu"));
                khong_chac = true;
            }
        }
        let den = t.duong_dan.with_file_name(&moi);
        kh.buoc.push(Buoc::moi(HanhDong::DoiTen { tu: t.duong_dan.clone(), den }, ly_do, khong_chac));
    }
    hoan_thien(&mut kh);
    kh
}
