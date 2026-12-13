// Giao diện Slint của bộ cài (dùng lại token và thành phần của ứng dụng) và
// tài nguyên Windows của bo_cai.exe: biểu tượng của ứng dụng, phiên bản, và
// manifest `requireAdministrator` (cài cho cả máy vào Program Files: Windows
// hỏi UAC đúng một lần khi mở bộ cài hoặc bộ gỡ). Tệp .res dựng bằng
// giao_dien/res/tai_nguyen.rs, không cần rc.exe.
//
// Bộ cài chạy quyền cao từ thư mục Tải về: `/DEPENDENTLOADFLAG:0x800` buộc
// Windows chỉ nạp các DLL nó cần từ System32 (không nạp DLL lạ đặt cạnh tệp cài).

use std::path::Path;

include!("../giao_dien/res/tai_nguyen.rs");

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="QuanLyTep.BoCai" version="1.2.2.0" processorArchitecture="amd64"/>
  <description>Cài đặt Quản lý tệp</description>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="requireAdministrator" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
</assembly>
"#;

fn main() {
    // English is the source language of @tr; Vietnamese comes from lang/vi/LC_MESSAGES/bo_cai.po.
    // No default context: the same English text has one translation unless @tr("ctx" => ...) says otherwise.
    // Tiếng Anh là ngôn ngữ gốc của @tr; tiếng Việt lấy từ lang/vi/LC_MESSAGES/bo_cai.po.
    // Không dùng ngữ cảnh mặc định: cùng một câu tiếng Anh có một bản dịch, trừ khi ghi @tr("ngữ cảnh" => ...).
    let cau_hinh = slint_build::CompilerConfiguration::new()
        .with_style("fluent".into())
        .with_bundled_translations("lang")
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    slint_build::compile_with_config("ui/bo_cai.slint", cau_hinh).expect("Không biên dịch được giao diện Slint của bộ cài");

    println!("cargo:rerun-if-changed=../giao_dien/res/quanlytep.ico");
    println!("cargo:rerun-if-changed=../giao_dien/res/tai_nguyen.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let ra = Path::new(&std::env::var("OUT_DIR").unwrap()).join("bo_cai.res");
        let ico = std::fs::read("../giao_dien/res/quanlytep.ico").expect("thiếu giao_dien/res/quanlytep.ico");
        let ban = std::env::var("CARGO_PKG_VERSION").unwrap();
        let ten_tep = format!("QuanLyTep-{ban}-setup.exe");
        let chuoi = [
            ("FileDescription", "Cài đặt Quản lý tệp"),
            ("ProductName", "Quản lý tệp"),
            ("CompanyName", "Nguyễn Duy Tùng — duytung.vn"),
            ("LegalCopyright", "© Nguyễn Duy Tùng — duytung.vn"),
            ("FileVersion", ban.as_str()),
            ("ProductVersion", ban.as_str()),
            ("InternalName", "bo_cai"),
            ("OriginalFilename", ten_tep.as_str()),
            ("Comments", "Bản dùng thử nội bộ"),
        ];
        std::fs::write(&ra, tai_nguyen(&ico, &chuoi, &ban, Some(MANIFEST))).expect("không ghi được tệp .res");
        // Chỉ bộ cài; công cụ ghep_goi không cần.
        println!("cargo:rustc-link-arg-bin=bo_cai={}", ra.display());
        println!("cargo:rustc-link-arg-bin=bo_cai=/DEPENDENTLOADFLAG:0x800");
    }
}
