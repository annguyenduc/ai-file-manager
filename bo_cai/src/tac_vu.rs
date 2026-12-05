//! Tác vụ Task Scheduler "QuanLyTep ChiMuc" chạy chỉ mục nhanh (phần thuần).
//!
//! Cùng nội dung tối giản đã chạy được bằng `thu_nghiem\dang_ky_chi_muc.ps1`:
//! một bộ kích hoạt lúc CHÍNH người dùng đã cài đăng nhập, một lệnh chạy,
//! quyền cao nhất (InteractiveToken, HighestAvailable: Task Scheduler chạy thẳng
//! bằng quyền quản trị, không hiện hộp UAC). Không kích hoạt theo mạng, lịch hay
//! sự kiện; không đánh thức máy. Ba thiết lập để tiến trình chạy suốt phiên:
//! ExecutionTimeLimit PT0S (không tự tắt sau 72 giờ), không dừng khi chạy pin,
//! Priority 6 (mức thường). IgnoreNew: đang chạy thì không chạy thêm bản nữa.
//!
//! Đăng ký bằng `%SystemRoot%\System32\schtasks.exe /Create /XML` (đường tuyệt
//! đối). Tệp XML ghi tạm trong `%ProgramData%\QuanLyTep` (chỉ quản trị ghi
//! được) để không ai tráo được nội dung giữa lúc ghi và lúc đăng ký.

use crate::quyen::{sid_hop_le, Lenh};
use std::path::Path;
use tich_hop::noi_cai::TEN_TAC_VU;

/// Tên tệp XML tạm (trong thư mục dữ liệu của máy).
pub const TEP_XML: &str = "tac_vu.xml";

/// Thoát ký tự đặc biệt của XML.
pub fn thoat_xml(s: &str) -> String {
    let mut ra = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => ra.push_str("&amp;"),
            '<' => ra.push_str("&lt;"),
            '>' => ra.push_str("&gt;"),
            '"' => ra.push_str("&quot;"),
            '\'' => ra.push_str("&apos;"),
            c => ra.push(c),
        }
    }
    ra
}

/// Nội dung tác vụ. `exe` là quanlytep_chimuc.exe trong Program Files, `du_lieu`
/// là `%ProgramData%\QuanLyTep\ChiMuc`.
pub fn xml(sid: &str, exe: &Path, du_lieu: &Path) -> Result<String, String> {
    if !sid_hop_le(sid) {
        return Err(loi::trf!("Invalid user SID ({sid}).", "SID người dùng không hợp lệ ({sid})."));
    }
    let sid = thoat_xml(sid);
    let exe = thoat_xml(&exe.to_string_lossy());
    let du_lieu = thoat_xml(&du_lieu.to_string_lossy());
    Ok(format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Quan ly tep: chi muc ten tep quyen cao, chi doc o C:, tra loi ung dung qua ong co ten chi doc.</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{sid}</UserId>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="NguoiDung">
      <UserId>{sid}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>6</Priority>
  </Settings>
  <Actions Context="NguoiDung">
    <Exec>
      <Command>{exe}</Command>
      <Arguments>--o C: --du-lieu "{du_lieu}"</Arguments>
    </Exec>
  </Actions>
</Task>
"#
    ))
}

/// UTF-16LE có BOM, xuống dòng CRLF (khớp `encoding="UTF-16"` của tệp).
pub fn ma_hoa(xml: &str) -> Vec<u8> {
    let crlf = xml.replace("\r\n", "\n").replace('\n', "\r\n");
    let mut ra = vec![0xFF, 0xFE];
    ra.extend(crlf.encode_utf16().flat_map(u16::to_le_bytes));
    ra
}

pub fn lenh_dang_ky(he_thong: &Path, tep_xml: &Path) -> Lenh {
    Lenh {
        exe: he_thong.join("schtasks.exe"),
        tham_so: vec!["/Create".into(), "/TN".into(), TEN_TAC_VU.into(), "/XML".into(), tep_xml.to_string_lossy().into_owned(), "/F".into()],
    }
}

pub fn lenh_chay(he_thong: &Path) -> Lenh {
    Lenh { exe: he_thong.join("schtasks.exe"), tham_so: vec!["/Run".into(), "/TN".into(), TEN_TAC_VU.into()] }
}

pub fn lenh_xoa(he_thong: &Path) -> Lenh {
    Lenh { exe: he_thong.join("schtasks.exe"), tham_so: vec!["/Delete".into(), "/TN".into(), TEN_TAC_VU.into(), "/F".into()] }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    const SID: &str = "S-1-5-21-1111111111-2222222222-3333333333-1001";

    #[test]
    fn xml_toi_gian_dung_nguoi_dung_va_duong() {
        let x = xml(SID, Path::new(r"C:\Program Files\QuanLyTep\quanlytep_chimuc.exe"), Path::new(r"C:\ProgramData\QuanLyTep\ChiMuc")).unwrap();
        assert_eq!(x.matches(&format!("<UserId>{SID}</UserId>")).count(), 2);
        for can in [
            "<LogonTrigger>",
            "<LogonType>InteractiveToken</LogonType>",
            "<RunLevel>HighestAvailable</RunLevel>",
            "<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>",
            "<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>",
            "<StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>",
            "<Priority>6</Priority>",
            "<MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>",
            r"<Command>C:\Program Files\QuanLyTep\quanlytep_chimuc.exe</Command>",
            r#"<Arguments>--o C: --du-lieu "C:\ProgramData\QuanLyTep\ChiMuc"</Arguments>"#,
        ] {
            assert!(x.contains(can), "thiếu {can}");
        }
        // Tối giản: không kích hoạt nào khác, không đánh thức máy, không cần mạng.
        for khong in ["TimeTrigger", "CalendarTrigger", "EventTrigger", "BootTrigger", "WakeToRun", "RunOnlyIfNetworkAvailable", "ChiMuc\\quanlytep_chimuc"] {
            assert!(!x.contains(khong), "không được có {khong}");
        }
        assert!(xml("S-1-5-21-1</UserId>", Path::new("a"), Path::new("b")).is_err());
    }

    #[test]
    fn thoat_ky_tu_va_ma_hoa_utf16() {
        assert_eq!(thoat_xml(r#"a&b<c>"d'"#), "a&amp;b&lt;c&gt;&quot;d&apos;");
        let b = ma_hoa("<a>\nb</a>");
        assert_eq!(&b[..2], &[0xFF, 0xFE]);
        let chu = String::from_utf16(&b[2..].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).unwrap();
        assert_eq!(chu, "<a>\r\nb</a>");
    }

    #[test]
    fn lenh_schtasks() {
        let ht = Path::new(r"C:\Windows\System32");
        assert_eq!(
            lenh_dang_ky(ht, Path::new(r"C:\ProgramData\QuanLyTep\tac_vu.xml")).hien(),
            r#"C:\Windows\System32\schtasks.exe /Create /TN "QuanLyTep ChiMuc" /XML C:\ProgramData\QuanLyTep\tac_vu.xml /F"#
        );
        assert_eq!(lenh_chay(ht).hien(), r#"C:\Windows\System32\schtasks.exe /Run /TN "QuanLyTep ChiMuc""#);
        assert_eq!(lenh_xoa(ht).hien(), r#"C:\Windows\System32\schtasks.exe /Delete /TN "QuanLyTep ChiMuc" /F"#);
    }
}
