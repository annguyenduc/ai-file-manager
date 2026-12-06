// Compiles the .slint files into Rust code. Uses the "fluent" style (not locked to
// light) so scrollbars follow the light / dark mode the window sets on Palette.
//
// Embeds the app icon (res/quanlytep.ico) and version info into the exe: writes the
// .res resource file itself (res/tai_nguyen.rs, shared with the installer) and hands it
// straight to the MSVC linker. No rc.exe needed, no extra crates.
// Biên dịch các tệp .slint thành mã Rust. Dùng kiểu "fluent" (không khoá
// sáng) để thanh cuộn đổi theo chế độ sáng / tối mà cửa sổ đặt cho Palette.
//
// Nhúng biểu tượng ứng dụng (res/quanlytep.ico) và thông tin phiên bản vào
// exe: tự viết tệp tài nguyên .res (res/tai_nguyen.rs, dùng chung với bộ cài)
// rồi đưa thẳng cho trình liên kết MSVC. Không cần rc.exe, không thêm crate nào.

use std::path::Path;

include!("res/tai_nguyen.rs");

fn main() {
    // English is the source language of @tr; Vietnamese comes from lang/vi/LC_MESSAGES/giao_dien.po.
    // No default context: the same English text has one translation unless @tr("ctx" => ...) says otherwise.
    // Tiếng Anh là ngôn ngữ gốc của @tr; tiếng Việt lấy từ lang/vi/LC_MESSAGES/giao_dien.po.
    // Không dùng ngữ cảnh mặc định: cùng một câu tiếng Anh có một bản dịch, trừ khi ghi @tr("ngữ cảnh" => ...).
    let cau_hinh = slint_build::CompilerConfiguration::new()
        .with_style("fluent".into())
        .with_bundled_translations("lang")
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    slint_build::compile_with_config("ui/cua_so.slint", cau_hinh).expect("Không biên dịch được giao diện Slint");

    println!("cargo:rerun-if-changed=res/quanlytep.ico");
    println!("cargo:rerun-if-changed=res/tai_nguyen.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let ra = Path::new(&std::env::var("OUT_DIR").unwrap()).join("quanlytep.res");
        let ico = std::fs::read("res/quanlytep.ico").expect("thiếu res/quanlytep.ico");
        let ban = std::env::var("CARGO_PKG_VERSION").unwrap();
        let chuoi = [
            ("FileDescription", "Quản lý tệp"),
            ("ProductName", "Quản lý tệp"),
            ("CompanyName", "Nguyễn Duy Tùng — duytung.vn"),
            ("LegalCopyright", "© Nguyễn Duy Tùng — duytung.vn"),
            ("FileVersion", ban.as_str()),
            ("ProductVersion", ban.as_str()),
            ("InternalName", "quanlytep"),
            ("OriginalFilename", "quanlytep.exe"),
            ("Comments", "Bản dùng thử nội bộ"),
        ];
        std::fs::write(&ra, tai_nguyen(&ico, &chuoi, &ban, None)).expect("không ghi được tệp .res");
        println!("cargo:rustc-link-arg-bins={}", ra.display());
    }
}
