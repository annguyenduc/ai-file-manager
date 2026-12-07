//! xem_trang <document> <output folder> [box size]: draws every page as PNG (to compare with Office).
//! xem_trang <tài liệu> <thư mục ra> [cỡ ô]: vẽ mọi trang ra PNG (để so với Office).
fn main() {
    let ts: Vec<String> = std::env::args().collect();
    // SAFETY: starts COM on the main thread. / SAFETY: mở COM cho luồng chính.
    let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
    let luc = std::time::Instant::now();
    let d = xem_truoc::TaiLieu::mo(std::path::Path::new(&ts[1])).expect("mở tài liệu");
    println!("so_trang={} ms={}", d.so_trang(), luc.elapsed().as_millis());
    let co = ts.get(3).and_then(|c| c.parse().ok()).unwrap_or(1000);
    for i in 0..d.so_trang().min(8) {
        let luc = std::time::Instant::now();
        let t = d.ve(i, (co, co)).expect("vẽ trang");
        println!("trang {} {} {}x{} ms={}", i + 1, t.ten, t.hinh.rong, t.hinh.cao, luc.elapsed().as_millis());
        let f = std::fs::File::create(format!("{}/t{}.png", ts[2], i + 1)).expect("tạo tệp");
        let mut e = png::Encoder::new(f, t.hinh.rong, t.hinh.cao);
        e.set_color(png::ColorType::Rgba);
        e.write_header().and_then(|mut w| w.write_image_data(&t.hinh.rgba)).expect("ghi png");
    }
}
