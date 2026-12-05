//! Nhận ra tên ảnh, video do máy ảnh và điện thoại tự đặt (IMG_1234.jpg, PXL_20261118_083012.jpg,
//! 20261118_083012.mp4, GX010123.MP4...). Người dùng đã chốt: chuẩn hoá tên GIỮ NGUYÊN các tên này
//! (tên gốc của máy giữ thứ tự chụp, ghép được với tệp đi kèm như .xmp, .lrv, .thm, .srt).
//!
//! Chỉ xét tên (không xét đuôi), để tệp đi kèm cùng tên gốc cũng được giữ.

use regex::Regex;
use std::sync::OnceLock;

fn mau() -> &'static Regex {
    static MAU: OnceLock<Regex> = OnceLock::new();
    MAU.get_or_init(|| {
        Regex::new(
            r"(?ix)^(?:
                (?:img|vid)[_-]                       # IMG_1234, IMG-20261118-WA0001, VID_...
              | (?:img|vid)\d{8}                      # IMG20261118083012 (Oppo, Realme, Xiaomi...)
              | dsc[_n0-9]                            # DSC_0001, DSCN0001, DSC00001
              | pxl_ | mvimg_ | dji_ | mov_           # Pixel, ảnh chuyển động, DJI, MOV_0001
              | gopr\d | g[xhp]\d{6}                  # GoPro: GOPR0123, GX010123, GH010123
              | screenshot_                           # Screenshot_20261118-083012_...
              | screenshot\x20\d{4}-\d{2}-\d{2}       # Screenshot 2026-11-18 083012 (Windows)
              | screen\x20recording                   # Screen Recording 2026-11-18 at ...
              | \d{8}[_-]\d{6}                        # 20261118_083012 (Samsung...)
            )",
        )
        .expect("mẫu tên máy ảnh hợp lệ")
    })
}

/// Tên (có hoặc không có đuôi) do máy ảnh, điện thoại, máy quay hay công cụ chụp màn hình tự đặt.
pub fn la_ten_may_anh(ten: &str) -> bool {
    mau().is_match(ten.trim())
}

#[cfg(test)]
mod kiem_thu {
    use super::la_ten_may_anh;

    #[test]
    fn nhan_ra_ten_may_anh_dien_thoai() {
        for ten in [
            "IMG_1234.JPG",
            "img_20261118_083012.heic",
            "IMG-20261118-WA0001.jpg",
            "VID_20261118_083012.mp4",
            "VID-20261118-WA0002.mp4",
            "DSC_0001.NEF",
            "DSCN0042.JPG",
            "DSC00017.ARW",
            "PXL_20261118_083012345.jpg",
            "PXL_20261118_083012345.MP.jpg",
            "MVIMG_20261118_083012.jpg",
            "Screenshot_20261118-083012_Zalo.jpg",
            "Screenshot 2026-11-18 083012.png",
            "Screen Recording 2026-11-18 at 08.30.12.mov",
            "GOPR0123.JPG",
            "GX010123.MP4",
            "GH010123.LRV",
            "DJI_0001.JPG",
            "DJI_20261118083012_0001_D.MP4",
            "MOV_0001.mp4",
            "20261118_083012.jpg",
            "20261118-083012.mp4",
            "IMG20261118083012.jpg",
            "VID20261118083012.mp4",
            "IMG_1234.xmp",
        ] {
            assert!(la_ten_may_anh(ten), "phải nhận ra: {ten}");
        }
    }

    #[test]
    fn khong_nham_ten_nguoi_dat() {
        for ten in [
            "Báo cáo tiến độ.docx",
            "image_dep.png",
            "Imagine.pdf",
            "video cuoi.mp4",
            "Screenshot bao cao.png",
            "2026-11 Nhat ky.docx",
            "20261118 bien ban.pdf",
            "GX12.dwg",
            "Dscuoi.txt",
            "movie.mov",
            "djing.mp3",
        ] {
            assert!(!la_ten_may_anh(ten), "không được nhận nhầm: {ten}");
        }
    }
}
