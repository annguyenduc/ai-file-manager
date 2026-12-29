//! Back/forward history of a pane, like a browser.
//! Lịch sử lùi/tới của một ngăn, giống trình duyệt.

use std::path::{Path, PathBuf};

/// Sequence of visited directories and the current position in it. Always has at least one entry.
/// Dãy thư mục đã ghé và vị trí hiện tại trong dãy. Luôn có ít nhất một mục.
#[derive(Debug, Clone)]
pub struct LichSu {
    cac_muc: Vec<PathBuf>,
    vi_tri: usize,
}

impl LichSu {
    pub fn moi(dau: PathBuf) -> Self {
        LichSu { cac_muc: vec![dau], vi_tri: 0 }
    }

    pub fn hien_tai(&self) -> &Path {
        &self.cac_muc[self.vi_tri]
    }

    /// Position of the current directory in the sequence.
    /// Vị trí của thư mục hiện tại trong dãy.
    pub fn vi_tri(&self) -> usize {
        self.vi_tri
    }

    pub fn co_the_lui(&self) -> bool {
        self.vi_tri > 0
    }

    pub fn co_the_toi(&self) -> bool {
        self.vi_tri + 1 < self.cac_muc.len()
    }

    /// Visit a new directory: drop the "forward" branch, then append. Revisiting the
    /// current directory adds nothing (treated as a refresh).
    /// Ghé một thư mục mới: bỏ nhánh "tới" rồi thêm vào cuối. Ghé lại đúng
    /// thư mục đang đứng thì không thêm (coi như làm mới).
    pub fn ghe(&mut self, duong_dan: PathBuf) {
        if self.hien_tai() == duong_dan {
            return;
        }
        self.cac_muc.truncate(self.vi_tri + 1);
        self.cac_muc.push(duong_dan);
        self.vi_tri += 1;
    }

    /// Go back one step; returns the new directory if possible.
    /// Lùi một bước; trả về thư mục mới nếu lùi được.
    pub fn lui(&mut self) -> Option<&Path> {
        if !self.co_the_lui() {
            return None;
        }
        self.vi_tri -= 1;
        Some(self.hien_tai())
    }

    /// Go forward one step; returns the new directory if possible.
    /// Tới một bước; trả về thư mục mới nếu tới được.
    pub fn toi(&mut self) -> Option<&Path> {
        if !self.co_the_toi() {
            return None;
        }
        self.vi_tri += 1;
        Some(self.hien_tai())
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[test]
    fn lui_toi_co_ban() {
        let mut ls = LichSu::moi(p("a"));
        assert!(!ls.co_the_lui() && !ls.co_the_toi());
        ls.ghe(p("b"));
        ls.ghe(p("c"));
        assert_eq!(ls.lui(), Some(p("b").as_path()));
        assert_eq!(ls.lui(), Some(p("a").as_path()));
        assert_eq!(ls.lui(), None);
        assert_eq!(ls.toi(), Some(p("b").as_path()));
        assert!(ls.co_the_toi());
    }

    #[test]
    fn ghe_moi_cat_nhanh_toi() {
        let mut ls = LichSu::moi(p("a"));
        ls.ghe(p("b"));
        ls.ghe(p("c"));
        ls.lui();
        ls.lui();
        ls.ghe(p("d"));
        assert!(!ls.co_the_toi());
        assert_eq!(ls.hien_tai(), p("d"));
        assert_eq!(ls.lui(), Some(p("a").as_path()));
    }

    #[test]
    fn ghe_lai_cho_cu_khong_them() {
        let mut ls = LichSu::moi(p("a"));
        ls.ghe(p("a"));
        assert!(!ls.co_the_lui());
    }
}
