//! Biểu tượng thật của Windows theo loại tệp, như File Explorer: hỏi
//! `SHGetFileInfoW` theo đuôi tệp (xem `hicon.rs`), lưu đệm theo đuôi.
//!
//! Việc hỏi Windows chạy ở MỘT luồng nền: lần đầu nạp phần shell của
//! Windows mất vài chục mili giây, không được chặn khung hình đầu. Khi chưa
//! có trong đệm, hàm trả hình trống và gửi yêu cầu; có kết quả thì đệm được
//! bổ sung trên luồng giao diện rồi gọi `khi_co` để danh sách vẽ lại.
//!
//! Chỗ cho hình thu nhỏ: `theo_muc` là nơi duy nhất danh sách và khung xem
//! trước lấy hình của một mục; tác tử hình thu nhỏ thay ở đây (trả hình thu
//! nhỏ khi đã có, biểu tượng loại tệp khi chưa).

use crate::hicon::{self, DiemAnh};
use slint::Image;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, Sender};

/// Khoá đệm: (đuôi tệp viết thường hoặc "<thu_muc>", cỡ lớn).
type Khoa = (String, bool);

thread_local! {
    static DEM: RefCell<HashMap<Khoa, Image>> = RefCell::new(HashMap::new());
    static DANG_CHO: RefCell<HashSet<Khoa>> = RefCell::new(HashSet::new());
    static GUI: RefCell<Option<Sender<Khoa>>> = const { RefCell::new(None) };
    static KHI_CO: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
}

const THU_MUC: &str = "<thu_muc>";

fn khoa(ten: &str, la_thu_muc: bool) -> String {
    if la_thu_muc {
        return THU_MUC.to_string();
    }
    match ten.rfind('.') {
        Some(vi_tri) if vi_tri > 0 && vi_tri + 1 < ten.len() => ten[vi_tri + 1..].to_lowercase(),
        _ => String::new(),
    }
}

/// Đặt việc gọi khi có thêm biểu tượng mới trong đệm (vẽ lại danh sách).
pub fn dat_khi_co(viec: Rc<dyn Fn()>) {
    KHI_CO.with(|k| *k.borrow_mut() = Some(viec));
}

/// Bắt đầu luồng nền và hỏi sẵn biểu tượng thư mục (gọi lúc khởi động).
pub fn khoi_dong() {
    gui((THU_MUC.to_string(), false));
}

/// Hình của một mục (`lon` = cỡ lớn cho khung xem trước). Chưa có thì trả
/// hình trống và gửi yêu cầu cho luồng nền.
pub fn theo_muc(ten: &str, la_thu_muc: bool, lon: bool) -> Image {
    let k = (khoa(ten, la_thu_muc), lon);
    if let Some(hinh) = DEM.with(|d| d.borrow().get(&k).cloned()) {
        return hinh;
    }
    gui(k);
    Image::default()
}

fn gui(k: Khoa) {
    if !DANG_CHO.with(|d| d.borrow_mut().insert(k.clone())) {
        return;
    }
    GUI.with(|g| {
        let mut g = g.borrow_mut();
        let gui = g.get_or_insert_with(|| {
            let (gui, nhan) = channel();
            std::thread::spawn(move || luong_nen(nhan));
            gui
        });
        let _ = gui.send(k);
    });
}

/// Luồng nền: nhận yêu cầu theo lô, hỏi Windows, gửi điểm ảnh về luồng giao diện.
fn luong_nen(nhan: Receiver<Khoa>) {
    // SAFETY: khởi tạo COM cho luồng này (SHGetFileInfoW cần), một lần.
    unsafe {
        windows_sys::Win32::System::Com::CoInitializeEx(
            std::ptr::null(),
            windows_sys::Win32::System::Com::COINIT_APARTMENTTHREADED as u32,
        );
    }
    while let Ok(dau) = nhan.recv() {
        let mut lo = vec![dau];
        lo.extend(nhan.try_iter());
        let ket_qua: Vec<(Khoa, Option<DiemAnh>)> = lo
            .into_iter()
            .map(|(duoi, lon)| {
                let diem = hicon::lay(if duoi == THU_MUC { "" } else { &duoi }, duoi == THU_MUC, lon);
                ((duoi, lon), diem)
            })
            .collect();
        let _ = slint::invoke_from_event_loop(move || nhan_ket_qua(ket_qua));
    }
}

fn nhan_ket_qua(ket_qua: Vec<(Khoa, Option<DiemAnh>)>) {
    DEM.with(|d| {
        let mut d = d.borrow_mut();
        DANG_CHO.with(|c| {
            let mut c = c.borrow_mut();
            for (k, diem) in ket_qua {
                c.remove(&k);
                d.insert(k, diem.map(Image::from_rgba8).unwrap_or_default());
            }
        });
    });
    let viec = KHI_CO.with(|k| k.borrow().clone());
    if let Some(viec) = viec {
        viec();
    }
}
