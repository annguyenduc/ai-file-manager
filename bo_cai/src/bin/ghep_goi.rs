//! Công cụ đóng gói (chỉ dùng trong dong_goi.ps1):
//!
//! ```text
//! ghep_goi <bo_cai.exe> <ra.exe> <tệp>...
//! ```
//!
//! Nối các tệp (nén deflate) vào sau `bo_cai.exe` thành bộ cài tự chứa. Chỉ nhận
//! đúng các tên trong `bo_cai::goi::TEP_DUOC_GOI` (quanlytep.exe,
//! quanlytep_chimuc.exe, quanlytep_chimuc_kiem.exe, DOC_TRUOC.txt,
//! GIAY_PHEP_BEN_THU_BA.txt). In danh sách tệp đã gói để dong_goi.ps1 kiểm.

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let tham_so: Vec<String> = std::env::args().skip(1).collect();
    if tham_so.len() < 3 {
        eprintln!("Cách dùng: ghep_goi <bo_cai.exe> <ra.exe> <tệp>...");
        return ExitCode::from(2);
    }
    match chay(&tham_so) {
        Ok(()) => ExitCode::SUCCESS,
        Err(loi) => {
            eprintln!("{loi}");
            ExitCode::FAILURE
        }
    }
}

fn chay(tham_so: &[String]) -> Result<(), String> {
    let doc = |p: &str| std::fs::read(p).map_err(|e| format!("Không đọc được {p}: {e}"));
    let ban = doc(&tham_so[0])?;
    // Lỡ đưa vào một bộ cài đã có gói: chỉ lấy phần bộ gỡ.
    let ban_go = match bo_cai::goi::tach(ban.clone())? {
        Some(goi) => goi.ban_go().to_vec(),
        None => ban,
    };
    let mut tep = Vec::new();
    for p in &tham_so[2..] {
        let ten = PathBuf::from(p).file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
        tep.push((ten, doc(p)?));
    }
    let ra = bo_cai::goi::dong_goi(&ban_go, &tep)?;
    // Kiểm lại ngay: tách và giải nén được, khớp từng byte.
    let thu = bo_cai::goi::tach(ra.clone())?.ok_or("Gói vừa dựng không đọc lại được.")?;
    if thu.giai_nen()? != tep {
        return Err("Gói vừa dựng giải nén ra không khớp.".into());
    }
    std::fs::write(&tham_so[1], &ra).map_err(|e| format!("Không ghi được {}: {e}", tham_so[1]))?;
    for (ten, noi_dung) in &thu.giai_nen()? {
        println!("tep={ten} byte={}", noi_dung.len());
    }
    let goc: usize = tep.iter().map(|(_, n)| n.len()).sum();
    println!("bo_go={} goc={} nen={} tong={}", ban_go.len(), goc, ra.len() - ban_go.len() - bo_cai::goi::DUOI, ra.len());
    Ok(())
}
