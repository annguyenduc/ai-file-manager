//! Read the EXIF orientation value (tag 0x0112) from the start of a file.
//! Supports JPEG (APP1 "Exif" segment), PNG (eXIf chunk), TIFF (IFD0), WebP (EXIF chunk).
//! Missing or on error returns 1 (unchanged).
//! Đọc giá trị hướng xoay EXIF (thẻ 0x0112) từ byte đầu tệp.
//! Hỗ trợ JPEG (đoạn APP1 "Exif"), PNG (khối eXIf), TIFF (IFD0), WebP (khối EXIF).
//! Không có hoặc lỗi thì trả 1 (giữ nguyên).

/// EXIF orientation, 1 to 8.
/// Hướng xoay EXIF, 1 tới 8.
pub(crate) fn huong_xoay(d: &[u8]) -> u16 {
    let h = if d.starts_with(&[0xFF, 0xD8]) {
        jpeg(d)
    } else if d.starts_with(b"\x89PNG\r\n\x1a\n") {
        png(d)
    } else if d.starts_with(b"II*\0") || d.starts_with(b"MM\0*") {
        tiff(d)
    } else if d.len() >= 12 && &d[0..4] == b"RIFF" && &d[8..12] == b"WEBP" {
        webp(d)
    } else {
        None
    };
    h.filter(|v| (1..=8).contains(v)).unwrap_or(1)
}

fn jpeg(d: &[u8]) -> Option<u16> {
    let mut i = 2;
    while i + 4 <= d.len() {
        if d[i] != 0xFF {
            return None;
        }
        let dau = d[i + 1];
        if dau == 0xFF {
            i += 1; // padding byte / byte đệm
            continue;
        }
        if dau == 0x01 || (0xD0..=0xD8).contains(&dau) {
            i += 2;
            continue;
        }
        if dau == 0xDA || dau == 0xD9 {
            return None; // reached image data without finding EXIF / tới dữ liệu ảnh mà chưa gặp EXIF
        }
        let dai = u16::from_be_bytes([d[i + 2], d[i + 3]]) as usize;
        let doan = d.get(i + 4..i + 2 + dai)?;
        if dau == 0xE1 && doan.starts_with(b"Exif\0\0") {
            return tiff(&doan[6..]);
        }
        i += 2 + dai;
    }
    None
}

fn png(d: &[u8]) -> Option<u16> {
    let mut i = 8;
    while i + 8 <= d.len() {
        let dai = u32::from_be_bytes(d[i..i + 4].try_into().ok()?) as usize;
        let kieu = &d[i + 4..i + 8];
        if kieu == b"eXIf" {
            return tiff(d.get(i + 8..i + 8 + dai)?);
        }
        if kieu == b"IEND" {
            return None;
        }
        i += 12 + dai;
    }
    None
}

fn webp(d: &[u8]) -> Option<u16> {
    let mut i = 12;
    while i + 8 <= d.len() {
        let dai = u32::from_le_bytes(d[i + 4..i + 8].try_into().ok()?) as usize;
        if &d[i..i + 4] == b"EXIF" {
            let k = d.get(i + 8..i + 8 + dai)?;
            let k = k.strip_prefix(b"Exif\0\0").unwrap_or(k);
            return tiff(k);
        }
        i += 8 + dai + (dai & 1);
    }
    None
}

/// Read IFD0 of a TIFF block, looking for tag 0x0112 of type SHORT.
/// Đọc IFD0 của một khối TIFF, tìm thẻ 0x0112 kiểu SHORT.
fn tiff(t: &[u8]) -> Option<u16> {
    let le = match t.get(0..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let u16_ = |o: usize| -> Option<u16> {
        let b: [u8; 2] = t.get(o..o + 2)?.try_into().ok()?;
        Some(if le { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) })
    };
    let u32_ = |o: usize| -> Option<u32> {
        let b: [u8; 4] = t.get(o..o + 4)?.try_into().ok()?;
        Some(if le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) })
    };
    if u16_(2)? != 42 {
        return None;
    }
    let ifd = u32_(4)? as usize;
    let so = u16_(ifd)? as usize;
    for k in 0..so.min(512) {
        let e = ifd + 2 + k * 12;
        if u16_(e)? == 0x0112 && u16_(e + 2)? == 3 {
            return u16_(e + 8);
        }
    }
    None
}

/// Small TIFF block with only the orientation tag (used when generating test files).
/// Khối TIFF nhỏ chỉ có thẻ hướng xoay (dùng khi tự sinh tệp thử).
#[cfg(test)]
pub(crate) fn khoi_tiff(huong: u16) -> Vec<u8> {
    let mut t = b"II*\0".to_vec();
    t.extend(8u32.to_le_bytes());
    t.extend(1u16.to_le_bytes());
    t.extend(0x0112u16.to_le_bytes());
    t.extend(3u16.to_le_bytes());
    t.extend(1u32.to_le_bytes());
    t.extend(huong.to_le_bytes());
    t.extend([0, 0]);
    t.extend(0u32.to_le_bytes());
    t
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn doc_jpeg_va_png() {
        let mut j = vec![0xFF, 0xD8, 0xFF, 0xE1];
        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend(khoi_tiff(6));
        j.extend(((app1.len() + 2) as u16).to_be_bytes());
        j.extend(app1);
        j.extend([0xFF, 0xD9]);
        assert_eq!(huong_xoay(&j), 6);

        let mut p = b"\x89PNG\r\n\x1a\n".to_vec();
        let k = khoi_tiff(8);
        p.extend((k.len() as u32).to_be_bytes());
        p.extend(b"eXIf");
        p.extend(&k);
        p.extend([0u8; 4]);
        assert_eq!(huong_xoay(&p), 8);
        assert_eq!(huong_xoay(b"khong phai anh"), 1);
    }
}
