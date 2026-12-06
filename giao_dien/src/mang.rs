//! Network (`::{F02C1A0D-…}`, like File Explorer): the computers Windows finds on the local network,
//! and the shared folders of a computer (`\\name`). Both are read from the Windows shell (the same
//! Network folder Explorer shows, network discovery included) on an STA thread, with a time limit:
//! a slow network never blocks the UI.
//! Mạng (`::{F02C1A0D-…}`, như File Explorer): các máy Windows thấy trong mạng nội bộ, và các thư
//! mục chia sẻ của một máy (`\\tên`). Cả hai đọc từ shell của Windows (đúng thư mục Mạng mà Explorer
//! hiện, gồm cả dò tìm mạng) trên luồng STA, có giới hạn thời gian: mạng chậm không làm treo giao diện.

use loi::{LoiLietKe, MucTep};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Network discovery can take several seconds; past this the page shows what it has (nothing).
/// Dò tìm mạng có thể mất vài giây; quá chừng này thì trang hiện những gì đã có (không có gì).
const CHO_MANG: Duration = Duration::from_secs(20);
/// At most this many entries read.
/// Đọc tối đa chừng này mục.
const TOI_DA: usize = 1000;

/// Children of a shell folder: (display name, path). `he_thong_tep`: keep only file system items
/// (shared folders; printers dropped), otherwise keep items whose parsing name is `\\name` (computers).
/// Con của một thư mục shell: (tên hiện, đường dẫn). `he_thong_tep`: chỉ giữ mục hệ thống tệp
/// (thư mục chia sẻ; bỏ máy in), không thì giữ mục có tên phân tích dạng `\\tên` (máy tính).
#[cfg(windows)]
fn con_cua(goc: String, he_thong_tep: bool) -> Option<Vec<(String, PathBuf)>> {
    use crate::trang_ao::{ten_cua, tren_sta};
    use windows::core::HSTRING;
    use windows::Win32::UI::Shell::{IEnumShellItems, IShellItem, SHCreateItemFromParsingName, BHID_EnumItems, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY};
    tren_sta(CHO_MANG, move || {
        let mut ra = Vec::new();
        // SAFETY: every COM object is owned by windows-rs and released on drop; strings are freed in `ten_cua`.
        // SAFETY: mọi đối tượng COM do windows-rs giữ và thả khi ra khỏi phạm vi; chuỗi được giải phóng ở `ten_cua`.
        unsafe {
            let Ok(thu_muc) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(goc.as_str()), None) else { return ra };
            let Ok(ds) = thu_muc.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else { return ra };
            while ra.len() < TOI_DA {
                let mut mot = [None];
                let mut so = 0u32;
                if ds.Next(&mut mot, Some(&mut so)).is_err() || so == 0 {
                    break;
                }
                let Some(it) = mot[0].take() else { break };
                let duong = if he_thong_tep {
                    ten_cua(&it, SIGDN_FILESYSPATH)
                } else {
                    ten_cua(&it, SIGDN_DESKTOPABSOLUTEPARSING).filter(|p| la_may_chu(Path::new(p)))
                };
                let Some(duong) = duong else { continue };
                let duong = PathBuf::from(duong);
                let ten = ten_cua(&it, SIGDN_NORMALDISPLAY).unwrap_or_else(|| duong.to_string_lossy().trim_start_matches('\\').to_string());
                ra.push((ten, duong));
            }
        }
        ra
    })
}

#[cfg(not(windows))]
fn con_cua(_: String, _: bool) -> Option<Vec<(String, PathBuf)>> {
    None
}

/// `\\name` (a computer, no shared folder): listed by `chia_se`, not by the file system.
/// `\\tên` (một máy, chưa có thư mục chia sẻ): liệt kê bằng `chia_se`, không bằng hệ thống tệp.
pub fn la_may_chu(duong: &Path) -> bool {
    loi::vi_tri_ao::la_may_chu(duong)
}

/// Items of the Network page: one folder per computer, opening `\\name` (empty in privacy mode).
/// Mục của trang Mạng: mỗi máy một thư mục, mở ra `\\tên` (rỗng ở chế độ riêng tư).
pub fn muc_trang(rieng_tu: bool) -> Vec<MucTep> {
    if rieng_tu {
        return Vec::new();
    }
    con_cua(loi::ViTriAo::Mang.duong().to_string_lossy().into_owned(), false)
        .unwrap_or_default()
        .into_iter()
        .map(|(ten, duong)| MucTep::moi(ten, true, false, 0, None).voi_duong(duong, String::new()))
        .collect()
}

/// Shared folders of the computer `may` (`\\name`), as plain folders of that path.
/// Thư mục chia sẻ của máy `may` (`\\tên`), như các thư mục thường của đường dẫn đó.
pub fn chia_se(may: &Path) -> Result<Vec<MucTep>, LoiLietKe> {
    let goc = may.to_string_lossy().trim_end_matches('\\').to_string();
    let Some(ds) = con_cua(goc.clone(), true) else {
        return Err(LoiLietKe::Khac(loi::trf!("{goc} didn't answer in time.", "{goc} không trả lời kịp.")));
    };
    Ok(ds
        .into_iter()
        .filter_map(|(_, duong)| {
            let ten = duong.to_string_lossy().trim_end_matches('\\').rsplit('\\').next()?.to_string();
            (!ten.is_empty()).then(|| MucTep::moi(ten, true, false, 0, None))
        })
        .collect())
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    /// Reads the real Network folder and the shares of this machine (ignored by default: needs the
    /// Windows shell and may wait for network discovery).
    /// Đọc thư mục Mạng thật và các thư mục chia sẻ của máy này (bỏ qua mặc định: cần shell của
    /// Windows và có thể phải chờ dò tìm mạng).
    #[test]
    #[ignore]
    fn doc_mang_that() {
        let may = muc_trang(false);
        println!("Mạng: {} máy", may.len());
        assert!(may.iter().all(|m| m.la_thu_muc && la_may_chu(&m.phu.as_ref().unwrap().duong)));
        let ten = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "localhost".into());
        let cs = chia_se(Path::new(&format!(r"\\{ten}"))).unwrap();
        println!("Chia sẻ của {ten}: {:?}", cs.iter().map(|m| &m.ten).collect::<Vec<_>>());
    }
}
