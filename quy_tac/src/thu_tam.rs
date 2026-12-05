//! Thư mục giả cho kiểm thử đơn vị (giống `tests\chung\mod.rs::ThuMucTam`): nằm trong
//! `ung_dung\thu_nghiem\tam_kiem_thu\quy_tac\<mã tiến trình>_<tên>\`, tự xoá khi xong,
//! xoá luôn thư mục `quy_tac` ở đó nếu đã rỗng. Không đụng chỗ nào khác trên máy.
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub struct ThuMucTam(pub PathBuf);

impl ThuMucTam {
    pub fn moi(ten: &str) -> Self {
        let goc = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("thu_nghiem").join("tam_kiem_thu").join("quy_tac");
        let goc = std::path::absolute(&goc).unwrap_or(goc);
        let duong = goc.join(format!("{}_{}", std::process::id(), ten));
        let _ = fs::remove_dir_all(&duong);
        let mut lan = 0;
        while let Err(e) = fs::create_dir_all(&duong) {
            lan += 1;
            assert!(lan < 10, "không tạo được thư mục giả: {e}");
            std::thread::sleep(Duration::from_millis(5));
        }
        ThuMucTam(duong)
    }

    pub fn p(&self, ten: &str) -> PathBuf {
        self.0.join(ten)
    }
}

impl Drop for ThuMucTam {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
        if let Some(cha) = self.0.parent() {
            let _ = fs::remove_dir(cha);
        }
    }
}
