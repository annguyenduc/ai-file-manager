//! Lỗi của phiên CLI, nói bằng lời thường cho người dùng.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoiAgent {
    /// Không tìm thấy hoặc không chạy được chương trình (tên nơi chạy).
    KhongThay(String),
    /// Chưa đăng nhập hoặc phiên đăng nhập hết hạn.
    ChuaDangNhap,
    /// Hết lượt dùng hoặc bị giới hạn tần suất.
    HetLuot,
    /// Tiến trình CLI dừng giữa chừng (kèm chi tiết ngắn).
    DungGiuaChung(String),
    /// Người dùng bấm Dừng.
    DaDung,
    /// Lỗi khác (chi tiết nguyên văn, đã rút gọn).
    Khac(String),
}

fn rut(s: &str, toi_da: usize) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= toi_da {
        s
    } else {
        s.chars().take(toi_da).collect::<String>() + "…"
    }
}

impl fmt::Display for LoiAgent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoiAgent::KhongThay(ten) => f.write_str(&::loi::trf!(
                "{ten} wasn't found or couldn't run. Install {ten}, sign in, and try again.",
                "Không tìm thấy hoặc không chạy được {ten}. Cài và đăng nhập {ten} rồi thử lại."
            )),
            LoiAgent::ChuaDangNhap => f.write_str(::loi::ngon_ngu::tr(
                "Not signed in. Press Sign in on the CLI's card in Settings › Agent (or run `claude auth login` / `agy` in a command prompt), then send again.",
                "Chưa đăng nhập. Bấm Đăng nhập trên thẻ của CLI trong Cài đặt › Agent (hoặc chạy `claude auth login` / `agy` trong cửa sổ dòng lệnh), rồi gửi lại.",
            )),
            LoiAgent::HetLuot => f.write_str(::loi::ngon_ngu::tr(
                "The account is out of usage (or rate limited). Wait for the limit to reset and try again.",
                "Hết lượt dùng của tài khoản (hoặc bị giới hạn tần suất). Chờ hạn mức mới rồi thử lại.",
            )),
            LoiAgent::DungGiuaChung(ct) if ct.is_empty() => f.write_str(::loi::ngon_ngu::tr("The CLI stopped unexpectedly.", "CLI dừng giữa chừng.")),
            LoiAgent::DungGiuaChung(ct) => {
                let ct = rut(ct, 300);
                f.write_str(&::loi::trf!("The CLI stopped unexpectedly ({ct}).", "CLI dừng giữa chừng ({ct})."))
            }
            LoiAgent::DaDung => f.write_str(::loi::ngon_ngu::tr("Stopped.", "Đã dừng.")),
            LoiAgent::Khac(ct) => write!(f, "{}", rut(ct, 400)),
        }
    }
}

/// Xếp một lời báo lỗi nguyên văn (luồng lỗi, trường lỗi của kết quả) vào loại dễ hiểu.
/// `mac_dinh` dùng khi không nhận ra loại nào.
pub fn phan_loai(chu: &str, mac_dinh: LoiAgent) -> LoiAgent {
    let t = chu.to_lowercase();
    let co = |ds: &[&str]| ds.iter().any(|k| t.contains(k));
    if co(&[
        "not logged in",
        "please run /login",
        "log in",
        "sign in",
        "not authenticated",
        "unauthenticated",
        "invalid api key",
        "oauth token",
        "credential",
        "401",
        "đăng nhập",
    ]) {
        return LoiAgent::ChuaDangNhap;
    }
    if co(&["quota", "rate limit", "rate_limit", "ratelimit", "429", "usage limit", "limit reached", "resource_exhausted", "too many requests", "hết lượt"]) {
        return LoiAgent::HetLuot;
    }
    mac_dinh
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn xep_loai() {
        ::loi::ngon_ngu::dat(::loi::ngon_ngu::NgonNgu::Vi);
        assert_eq!(phan_loai("Invalid API key · Please run /login", LoiAgent::Khac(String::new())), LoiAgent::ChuaDangNhap);
        assert_eq!(phan_loai("Error 429: RESOURCE_EXHAUSTED quota", LoiAgent::Khac(String::new())), LoiAgent::HetLuot);
        assert_eq!(phan_loai("lạ", LoiAgent::DaDung), LoiAgent::DaDung);
        assert!(LoiAgent::KhongThay("Antigravity".into()).to_string().starts_with("Không tìm thấy"));
        assert_eq!(LoiAgent::DungGiuaChung(String::new()).to_string(), "CLI dừng giữa chừng.");
    }
}
