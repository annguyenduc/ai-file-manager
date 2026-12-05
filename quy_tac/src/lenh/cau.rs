// Câu lệnh đã tách chữ (lấy lại từ pha 2).
// Câu được tách thành chữ; mỗi chữ giữ hai dạng: như người dùng gõ (viết thường) và không dấu.
// Từ khoá ghi có dấu; một chữ khớp khi người dùng gõ đúng dạng có dấu đó hoặc gõ không dấu.
use crate::van_ban::{bo_dau, nfc};

pub struct Cau {
    pub acc: Vec<String>, // như người dùng gõ, viết thường
    pub kd: Vec<String>,  // không dấu
}

pub struct Cum {
    pub acc: Vec<String>,
    pub kd: Vec<String>,
    pub can_dau: bool, // chỉ khớp khi người dùng gõ có dấu (từ dễ lẫn khi bỏ dấu)
}

impl Cum {
    pub fn tao(s: &str) -> Cum {
        let can_dau = s.starts_with('!');
        let s = nfc(s.trim_start_matches('!')).to_lowercase();
        let acc: Vec<String> = s.split_whitespace().map(|x| x.to_string()).collect();
        let kd = acc.iter().map(|x| bo_dau(x)).collect();
        Cum { acc, kd, can_dau }
    }
}

impl Cau {
    pub fn tao(cau: &str) -> Cau {
        let thuong = nfc(cau).to_lowercase().replace('=', " bằng ");
        let mut acc: Vec<String> = Vec::new();
        let mut chu = String::new();
        for k in thuong.chars() {
            if k.is_alphanumeric() || k == '+' || k == '#' {
                chu.push(k);
            } else if !chu.is_empty() {
                acc.push(std::mem::take(&mut chu));
            }
        }
        if !chu.is_empty() {
            acc.push(chu);
        }
        let kd = acc.iter().map(|x| bo_dau(x)).collect();
        Cau { acc, kd }
    }

    pub fn n(&self) -> usize {
        self.kd.len()
    }

    /// Chữ không dấu ở vị trí i; ngoài phạm vi thì trả chuỗi rỗng.
    pub fn o(&self, i: isize) -> &str {
        if i < 0 || i as usize >= self.kd.len() {
            ""
        } else {
            self.kd[i as usize].as_str()
        }
    }

    /// Chữ ở vị trí i có phải là từ `co_dau` (gõ có dấu hoặc không dấu).
    pub fn la(&self, i: usize, co_dau: &str) -> bool {
        i < self.acc.len() && (self.acc[i] == co_dau || self.acc[i] == bo_dau(co_dau))
    }

    pub fn khop(&self, i: usize, cum: &Cum) -> bool {
        if i + cum.kd.len() > self.kd.len() {
            return false;
        }
        for k in 0..cum.kd.len() {
            let a = &self.acc[i + k];
            let dung_dau = *a == cum.acc[k];
            let khong_dau = *a == cum.kd[k] && !cum.can_dau;
            if !dung_dau && !khong_dau {
                return false;
            }
        }
        true
    }

    pub fn co(&self, tu: usize, den: usize, chu_kd: &[&str]) -> bool {
        (tu..den.min(self.n())).any(|i| chu_kd.contains(&self.kd[i].as_str()))
    }
}
