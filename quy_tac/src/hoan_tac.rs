//! Hoàn tác theo nhật ký, đi ngược từ việc làm sau cùng.
//!
//! Đổi tên, chuyển: đổi/chuyển ngược lại (không ghi đè; khác ổ thì chép rồi xoá có kiểm).
//! Tạo thư mục: xoá nếu còn rỗng. Tạo tệp: xoá nếu tệp vẫn rỗng (0 byte).
//! Chép: đưa bản chép vào Thùng rác. Xoá vĩnh viễn: không hoàn tác được, báo rõ.
//! Vào Thùng rác: khôi phục bằng động từ "undelete" của shell nếu tìm lại được mục (đường dẫn gốc +
//! thời điểm xoá); không thì báo rõ tệp nào người dùng phải tự khôi phục, không đoán.
//! Một việc hỏng không chặn các việc khác; mọi kết quả được báo lại.
use std::fs;
use std::path::PathBuf;

use crate::ap_dung::thung_rac::{dua_vao_thung_rac, khoi_phuc_nhieu};
use crate::ap_dung::win::doi_ten_khong_de;
use crate::ap_dung::{BanTrongThung, NhatKy, ViecDaLam};
use crate::kiem_tra::khoa;

/// Kết quả hoàn tác một việc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KetQuaViec {
    pub viec: ViecDaLam,
    pub thanh_cong: bool,
    pub thong_bao: String,
}

/// Kết quả hoàn tác cả nhật ký.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KetQua {
    /// Theo thứ tự đã hoàn tác (ngược với thứ tự đã làm).
    pub viec: Vec<KetQuaViec>,
    /// Tệp người dùng phải tự khôi phục từ Thùng rác (mở Thùng rác, chọn tệp, bấm "Restore").
    pub can_tu_khoi_phuc: Vec<PathBuf>,
}

impl KetQua {
    pub fn tron_ven(&self) -> bool {
        self.viec.iter().all(|v| v.thanh_cong)
    }

    pub fn so_loi(&self) -> usize {
        self.viec.iter().filter(|v| !v.thanh_cong).count()
    }
}

fn dao_doi_ten(tu: &PathBuf, den: &PathBuf) -> Result<String, String> {
    if fs::symlink_metadata(den).is_err() {
        return Err(loi::trf!("can't find \"{}\" to rename it back", "không thấy \"{}\" để đổi lại", den.display()));
    }
    if khoa(tu) != khoa(den) && fs::symlink_metadata(tu).is_ok() {
        return Err(loi::trf!("the original location \"{}\" already has another file; not overwritten", "chỗ cũ \"{}\" đã có tệp khác; không ghi đè", tu.display()));
    }
    doi_ten_khong_de(den, tu).map_err(|e| e.to_string())?;
    Ok(loi::trf!("Restored \"{}\"", "Đã trả lại \"{}\"", tu.display()))
}

/// Hoàn tác một loạt việc Thùng rác liền nhau (duyệt Thùng rác một lần cho cả loạt).
fn hoan_tac_thung_rac(loat: &[&ViecDaLam], kq: &mut KetQua) {
    let can: Vec<(PathBuf, BanTrongThung)> = loat
        .iter()
        .filter_map(|v| match v {
            ViecDaLam::VaoThungRac { duong, trong_thung: Some(b) } => Some((duong.clone(), *b)),
            _ => None,
        })
        .collect();
    let mut ket = if can.is_empty() { Vec::new() } else { khoi_phuc_nhieu(&can) }.into_iter();
    for v in loat {
        let ViecDaLam::VaoThungRac { duong, trong_thung } = v else { continue };
        let r = match trong_thung {
            Some(_) => ket
                .next()
                .unwrap_or_else(|| Err(loi::ngon_ngu::tr("couldn't restore", "không khôi phục được").into()))
                .map(|_| loi::trf!("Restored \"{}\" from the Recycle Bin", "Đã khôi phục \"{}\" từ Thùng rác", duong.display())),
            None => Err(loi::ngon_ngu::tr("couldn't find the file in the Recycle Bin (the log has no Recycle Bin location)", "không tìm lại được tệp trong Thùng rác (nhật ký không ghi vị trí trong Thùng rác)").into()),
        };
        if r.is_err() {
            kq.can_tu_khoi_phuc.push(duong.clone());
        }
        let r = r.map_err(|e| loi::trf!("{}; please restore \"{}\" from the Recycle Bin yourself", "{}; hãy tự khôi phục \"{}\" từ Thùng rác", e, duong.display()));
        let (thanh_cong, thong_bao) = match r {
            Ok(s) => (true, s),
            Err(s) => (false, s),
        };
        kq.viec.push(KetQuaViec { viec: (*v).clone(), thanh_cong, thong_bao });
    }
}

/// Hoàn tác mọi việc trong nhật ký.
pub fn hoan_tac(nhat_ky: &NhatKy) -> KetQua {
    let mut kq = KetQua::default();
    let viec: Vec<&ViecDaLam> = nhat_ky.da_lam.iter().rev().collect();
    let mut i = 0;
    while i < viec.len() {
        if matches!(viec[i], ViecDaLam::VaoThungRac { .. }) {
            let mut j = i;
            while j < viec.len() && matches!(viec[j], ViecDaLam::VaoThungRac { .. }) {
                j += 1;
            }
            hoan_tac_thung_rac(&viec[i..j], &mut kq);
            i = j;
            continue;
        }
        let v = viec[i];
        let r: Result<String, String> = match v {
            ViecDaLam::DoiTen { tu, den } | ViecDaLam::Chuyen { tu, den } => dao_doi_ten(tu, den),
            ViecDaLam::TaoThuMuc { duong } => match fs::remove_dir(duong) {
                Ok(()) => Ok(loi::trf!("Deleted empty folder \"{}\"", "Đã xoá thư mục rỗng \"{}\"", duong.display())),
                Err(_) if duong.is_dir() => Err(loi::trf!("folder \"{}\" is no longer empty; kept", "thư mục \"{}\" không còn rỗng; giữ lại", duong.display())),
                Err(e) => Err(loi::trf!("couldn't delete folder \"{}\": {}", "không xoá được thư mục \"{}\": {}", duong.display(), e)),
            },
            ViecDaLam::Chep { den, .. } => {
                if fs::symlink_metadata(den).is_err() {
                    Err(loi::trf!("the copy \"{}\" no longer exists", "bản chép \"{}\" không còn", den.display()))
                } else {
                    dua_vao_thung_rac(den)
                        .map(|_| loi::trf!("Moved the copy \"{}\" to the Recycle Bin", "Đã đưa bản chép \"{}\" vào Thùng rác", den.display()))
                        .map_err(|e| loi::trf!("couldn't move the copy \"{}\" to the Recycle Bin: {}", "không đưa được bản chép \"{}\" vào Thùng rác: {}", den.display(), e))
                }
            }
            ViecDaLam::TaoTep { duong } => match fs::symlink_metadata(duong) {
                Ok(m) if m.is_file() && m.len() == 0 => fs::remove_file(duong)
                    .map(|_| loi::trf!("Deleted empty file \"{}\"", "Đã xoá tệp rỗng \"{}\"", duong.display()))
                    .map_err(|e| loi::trf!("couldn't delete file \"{}\": {}", "không xoá được tệp \"{}\": {}", duong.display(), e)),
                Ok(_) => Err(loi::trf!("file \"{}\" is no longer empty; kept", "tệp \"{}\" không còn rỗng; giữ lại", duong.display())),
                Err(_) => Err(loi::trf!("file \"{}\" no longer exists", "tệp \"{}\" không còn", duong.display())),
            },
            ViecDaLam::XoaVinhVien { duong } => {
                Err(loi::trf!("\"{}\" was deleted permanently; it can't be undone", "\"{}\" đã bị xoá vĩnh viễn; không hoàn tác được", duong.display()))
            }
            ViecDaLam::XoaThuMucRong { duong } => match fs::create_dir(duong) {
                Ok(()) => Ok(loi::trf!("Re-created folder \"{}\"", "Đã tạo lại thư mục \"{}\"", duong.display())),
                Err(_) if duong.is_dir() => Ok(loi::trf!("Folder \"{}\" already exists", "Thư mục \"{}\" đã có sẵn", duong.display())),
                Err(e) => Err(loi::trf!("couldn't re-create folder \"{}\": {}", "không tạo lại được thư mục \"{}\": {}", duong.display(), e)),
            },
            ViecDaLam::TaoTepMau { duong, co, bam, .. } => match fs::read(duong) {
                Ok(nd) if nd.len() as u64 == *co && crate::ap_dung::bam(&nd) == *bam => fs::remove_file(duong)
                    .map(|_| loi::trf!("Deleted new file \"{}\"", "Đã xoá tệp mới \"{}\"", duong.display()))
                    .map_err(|e| loi::trf!("couldn't delete file \"{}\": {}", "không xoá được tệp \"{}\": {}", duong.display(), e)),
                Ok(_) => Err(loi::trf!("file \"{}\" has been modified; kept", "tệp \"{}\" đã được sửa; giữ lại", duong.display())),
                Err(_) => Err(loi::trf!("file \"{}\" no longer exists", "tệp \"{}\" không còn", duong.display())),
            },
            ViecDaLam::TaoLoiTat { duong, .. } | ViecDaLam::NenZip { den: duong, .. } | ViecDaLam::GiaiNen { den: duong, .. } => {
                if fs::symlink_metadata(duong).is_err() {
                    Err(loi::trf!("\"{}\" no longer exists", "\"{}\" không còn", duong.display()))
                } else {
                    dua_vao_thung_rac(duong)
                        .map(|_| loi::trf!("Moved \"{}\" to the Recycle Bin", "Đã đưa \"{}\" vào Thùng rác", duong.display()))
                        .map_err(|e| loi::trf!("couldn't move \"{}\" to the Recycle Bin: {}", "không đưa được \"{}\" vào Thùng rác: {}", duong.display(), e))
                }
            }
            ViecDaLam::VaoThungRac { .. } => unreachable!("đã xử lý theo loạt ở trên"),
        };
        let (thanh_cong, thong_bao) = match r {
            Ok(s) => (true, s),
            Err(s) => (false, s),
        };
        kq.viec.push(KetQuaViec { viec: v.clone(), thanh_cong, thong_bao });
        i += 1;
    }
    kq
}

/// Kế hoạch để LÀM LẠI những việc vừa hoàn tác (Ctrl+Y): cùng các bước theo đúng thứ tự đã làm.
/// Đưa vào Thùng rác thì đưa lại; tạo từ mẫu cần nội dung trong bộ nhớ (nhật ký đọc từ đĩa
/// không có nội dung thì bỏ bước đó, ghi chú lại). Xoá vĩnh viễn không có trong kế hoạch.
pub fn ke_hoach_lam_lai(nhat_ky: &NhatKy) -> crate::KeHoach {
    use crate::{Buoc, HanhDong};
    let mut kh = crate::KeHoach::moi(crate::LoaiViec::ThaoTacTep);
    let mut thieu = 0usize;
    for v in &nhat_ky.da_lam {
        let hd = match v {
            ViecDaLam::DoiTen { tu, den } => HanhDong::DoiTen { tu: tu.clone(), den: den.clone() },
            ViecDaLam::Chuyen { tu, den } => HanhDong::Chuyen { tu: tu.clone(), den: den.clone() },
            ViecDaLam::TaoThuMuc { duong } => HanhDong::TaoThuMuc { duong: duong.clone() },
            ViecDaLam::VaoThungRac { duong, .. } => HanhDong::VaoThungRac { duong: duong.clone() },
            ViecDaLam::Chep { tu, den } => HanhDong::Chep { tu: tu.clone(), den: den.clone() },
            ViecDaLam::TaoTep { duong } => HanhDong::TaoTep { duong: duong.clone() },
            ViecDaLam::XoaThuMucRong { duong } => HanhDong::XoaThuMucRong { duong: duong.clone() },
            ViecDaLam::TaoTepMau { duong, co, noi_dung, .. } if noi_dung.len() as u64 == *co => {
                HanhDong::TaoTepMau { duong: duong.clone(), noi_dung: noi_dung.clone() }
            }
            ViecDaLam::TaoLoiTat { duong, dich } => HanhDong::TaoLoiTat { duong: duong.clone(), dich: dich.clone() },
            ViecDaLam::NenZip { cac_muc, den } => HanhDong::NenZip { cac_muc: cac_muc.clone(), den: den.clone() },
            ViecDaLam::GiaiNen { tu, den } => HanhDong::GiaiNen { tu: tu.clone(), den: den.clone() },
            ViecDaLam::TaoTepMau { .. } | ViecDaLam::XoaVinhVien { .. } => {
                thieu += 1;
                continue;
            }
        };
        kh.buoc.push(Buoc::moi(hd, loi::ngon_ngu::tr("Redo", "Làm lại"), false));
    }
    if thieu > 0 {
        kh.ghi_chu.push(if thieu == 1 {
            loi::trf!("{thieu} step can't be redone (its content is gone or it was deleted permanently)", "{thieu} bước không làm lại được (không còn nội dung hoặc đã xoá vĩnh viễn)")
        } else {
            loi::trf!("{thieu} steps can't be redone (their content is gone or they were deleted permanently)", "{thieu} bước không làm lại được (không còn nội dung hoặc đã xoá vĩnh viễn)")
        });
    }
    crate::kiem_tra::kiem_tra(&mut kh);
    kh
}
