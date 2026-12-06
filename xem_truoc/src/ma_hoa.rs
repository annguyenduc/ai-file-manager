//! Compress images for the store and decompress them on fetch.
//! Opaque images: JPEG (jpeg-encoder, 4:2:0, quality from the configuration), decoded with zune-jpeg.
//! Images with transparency: PNG (png crate), to keep the alpha channel.
//! Nén hình để lưu kho và giải nén khi lấy ra.
//! Hình đục: JPEG (jpeg-encoder, 4:2:0, chất lượng theo cấu hình), giải bằng zune-jpeg.
//! Hình có trong suốt: PNG (crate png), để giữ kênh alpha.
use crate::hinh::Hinh;
use std::io::Cursor;

/// The `dang` column in the store.
/// Cột `dang` trong kho.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dang {
    /// Remembers "no image".
    /// Ghi nhớ "không có hình".
    KhongCo = 0,
    Jpeg = 1,
    Png = 2,
}

/// Compress a straight-alpha RGBA image.
/// Nén hình RGBA alpha thẳng.
pub(crate) fn nen(h: &Hinh, duc: bool, chat_luong: u8) -> Result<(Dang, Vec<u8>), String> {
    if duc {
        let mut ra = Vec::with_capacity(24 * 1024);
        let mut may = jpeg_encoder::Encoder::new(&mut ra, chat_luong);
        may.set_sampling_factor(jpeg_encoder::SamplingFactor::F_2_2);
        may.encode(&h.rgba, h.rong as u16, h.cao as u16, jpeg_encoder::ColorType::Rgba)
            .map_err(|e| format!("jpeg-encoder: {e}"))?;
        Ok((Dang::Jpeg, ra))
    } else {
        let mut ra = Vec::with_capacity(64 * 1024);
        {
            let mut may = png::Encoder::new(&mut ra, h.rong, h.cao);
            may.set_color(png::ColorType::Rgba);
            may.set_depth(png::BitDepth::Eight);
            may.set_compression(png::Compression::Fast);
            let mut viet = may.write_header().map_err(|e| format!("png: {e}"))?;
            viet.write_image_data(&h.rgba).map_err(|e| format!("png: {e}"))?;
            viet.finish().map_err(|e| format!("png: {e}"))?;
        }
        Ok((Dang::Png, ra))
    }
}

/// Decompress an image stored in the store.
/// Giải nén một hình lưu trong kho.
pub(crate) fn giai(dang: i64, du: &[u8]) -> Result<Hinh, String> {
    match dang {
        1 => giai_jpeg(du),
        2 => giai_png(du),
        _ => Err(format!("dạng lưu {dang} không biết")),
    }
}

fn giai_jpeg(du: &[u8]) -> Result<Hinh, String> {
    use zune_jpeg::zune_core::bytestream::ZCursor;
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;
    let tuy = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut d = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(du), tuy);
    let rgba = d.decode().map_err(|e| format!("zune-jpeg: {e:?}"))?;
    let tt = d.info().ok_or("zune-jpeg: không có thông tin ảnh")?;
    Ok(Hinh { rong: tt.width as u32, cao: tt.height as u32, rgba })
}

fn giai_png(du: &[u8]) -> Result<Hinh, String> {
    let mut doc = png::Decoder::new(Cursor::new(du)).read_info().map_err(|e| format!("png: {e}"))?;
    let mut rgba = vec![0u8; doc.output_buffer_size().ok_or("png: cỡ quá lớn")?];
    let tt = doc.next_frame(&mut rgba).map_err(|e| format!("png: {e}"))?;
    if tt.color_type != png::ColorType::Rgba || tt.bit_depth != png::BitDepth::Eight {
        return Err("png: không phải RGBA 8 bit".into());
    }
    rgba.truncate(tt.buffer_size());
    Ok(Hinh { rong: tt.width, cao: tt.height, rgba })
}
