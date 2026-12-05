//! Lập kế hoạch gom các tệp vào một thư mục (tạo thư mục nếu chưa có).
use std::path::Path;

use crate::ke_hoach::{Buoc, HanhDong, KeHoach, LoaiViec};
use crate::kiem_tra::{hoan_thien, khoa};
use crate::tep::TepChon;

/// Chuyển các tệp vào `thu_muc_dich`. Tệp đã nằm sẵn trong đó thì bỏ qua.
pub fn gom_vao_thu_muc(cac_tep: &[TepChon], thu_muc_dich: &Path, ly_do: &str) -> KeHoach {
    let mut kh = KeHoach::moi(LoaiViec::GomVaoThuMuc);
    if !thu_muc_dich.exists() {
        kh.buoc.push(Buoc::moi(
            HanhDong::TaoThuMuc { duong: thu_muc_dich.to_path_buf() },
            loi::ngon_ngu::tr("The destination folder doesn't exist, so it is created", "Thư mục đích chưa có nên tạo mới"),
            false,
        ));
    }
    let mut da_o_do = 0usize;
    for t in cac_tep {
        if t.duong_dan.parent().is_some_and(|p| khoa(p) == khoa(thu_muc_dich)) {
            da_o_do += 1;
            continue;
        }
        let den = thu_muc_dich.join(t.ten());
        kh.buoc.push(Buoc::moi(HanhDong::Chuyen { tu: t.duong_dan.clone(), den }, ly_do, false));
    }
    if da_o_do > 0 {
        kh.ghi_chu.push(loi::trf!("{} file(s) already in the destination folder; unchanged", "{} tệp đã nằm trong thư mục đích, giữ nguyên", da_o_do));
    }
    hoan_thien(&mut kh);
    kh
}
