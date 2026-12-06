// Windows resources for quanlytep_chimuc.exe and quanlytep_chimuc_kiem.exe:
// the app icon and version info (so Task Manager and Windows Settings
// show the right name). Reuses giao_dien's .res builder, no rc.exe needed.
// Tài nguyên Windows cho quanlytep_chimuc.exe và quanlytep_chimuc_kiem.exe:
// biểu tượng của ứng dụng và thông tin phiên bản (để Task Manager, Cài đặt
// Windows hiện đúng tên). Dùng chung bộ dựng .res của giao_dien, không cần rc.exe.

use std::path::Path;

include!("../giao_dien/res/tai_nguyen.rs");

fn main() {
    println!("cargo:rerun-if-changed=../giao_dien/res/quanlytep.ico");
    println!("cargo:rerun-if-changed=../giao_dien/res/tai_nguyen.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let ico = std::fs::read("../giao_dien/res/quanlytep.ico").expect("thiếu giao_dien/res/quanlytep.ico");
    let ban = std::env::var("CARGO_PKG_VERSION").unwrap();
    let ra = Path::new(&std::env::var("OUT_DIR").unwrap()).to_path_buf();
    for (bin, mo_ta) in [("quanlytep_chimuc", "Quản lý tệp: chỉ mục nhanh"), ("quanlytep_chimuc_kiem", "Quản lý tệp: kiểm chỉ mục nhanh")] {
        let ten_tep = format!("{bin}.exe");
        let chuoi = [
            ("FileDescription", mo_ta),
            ("ProductName", "Quản lý tệp"),
            ("CompanyName", "Nguyễn Duy Tùng — duytung.vn"),
            ("LegalCopyright", "© Nguyễn Duy Tùng — duytung.vn"),
            ("FileVersion", ban.as_str()),
            ("ProductVersion", ban.as_str()),
            ("InternalName", bin),
            ("OriginalFilename", ten_tep.as_str()),
            ("Comments", "Bản dùng thử nội bộ"),
        ];
        let res = ra.join(format!("{bin}.res"));
        std::fs::write(&res, tai_nguyen(&ico, &chuoi, &ban, None)).expect("không ghi được tệp .res");
        println!("cargo:rustc-link-arg-bin={bin}={}", res.display());
    }
}
