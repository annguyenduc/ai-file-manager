//! Tiện ích chung cho kiểm thử: thư mục giả riêng cho mỗi kiểm thử, nằm trong
//! `ung_dung\thu_nghiem\tam_kiem_thu\quy_tac\<mã tiến trình>_<tên>\`, tự xoá khi xong
//! (xoá luôn thư mục `quy_tac` ở đó nếu đã rỗng). Không đụng chỗ nào khác trên máy.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use quy_tac::{Ngay, TepChon};

pub struct ThuMucTam(pub PathBuf);

impl ThuMucTam {
    pub fn moi(ten: &str) -> Self {
        let goc = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("thu_nghiem").join("tam_kiem_thu").join("quy_tac");
        // Đường dẫn tuyệt đối đã gọn (bỏ ".."), để so được với đường dẫn ap_dung ghi vào nhật ký.
        let goc = std::path::absolute(&goc).unwrap_or(goc);
        let duong = goc.join(format!("{}_{}", std::process::id(), ten));
        let _ = fs::remove_dir_all(&duong);
        // Kiểm thử chạy song song có thể vừa xoá thư mục cha rỗng: thử lại vài lần.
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
        // Xoá luôn thư mục cha (tam_kiem_thu\quy_tac) nếu đã rỗng; không đụng gì khác.
        if let Some(cha) = self.0.parent() {
            let _ = fs::remove_dir(cha);
        }
    }
}

/// Tạo tệp giả với nội dung và ngày sửa cho trước (12 giờ trưa UTC để không lệch ngày theo múi giờ).
pub fn tao_tep(thu_muc: &ThuMucTam, ten: &str, noi_dung: &[u8], ngay: Option<Ngay>) -> PathBuf {
    let p = thu_muc.p(ten);
    fs::write(&p, noi_dung).unwrap();
    if let Some(n) = ngay {
        let giay = n.so_ngay() * 86_400 + 12 * 3600;
        let f = fs::File::options().write(true).open(&p).unwrap();
        f.set_modified(UNIX_EPOCH + Duration::from_secs(giay as u64)).unwrap();
    }
    p
}

pub fn ngay(s: &str) -> Ngay {
    quy_tac::tep::doc_ngay(s).unwrap()
}

pub fn doc(p: &Path) -> TepChon {
    TepChon::doc(p).unwrap()
}

/// Tên các mục đang có trong thư mục, đã sắp.
pub fn ds_ten(thu_muc: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(thu_muc).unwrap().flatten().map(|m| m.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}
