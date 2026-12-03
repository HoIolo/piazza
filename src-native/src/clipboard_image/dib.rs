pub fn dib_to_png(dib: &[u8]) -> Option<Vec<u8>> {
    if dib.len() < 40 {
        return None;
    }
    let header_size = u32_le(dib, 0)? as usize;
    let width = i32_le(dib, 4)?;
    let raw_height = i32_le(dib, 8)?;
    let bpp = u16_le(dib, 14)?;
    let compression = u32_le(dib, 16)?;
    let colors_used = u32_le(dib, 32)? as usize;
    if header_size < 40 || width <= 0 || raw_height == 0 || !matches!(bpp, 24 | 32) {
        return None;
    }
    let (w, h) = (width as usize, raw_height.unsigned_abs() as usize);
    if w > 16_384 || h > 16_384 || w.checked_mul(h)?.checked_mul(4)? > 128 * 1024 * 1024 {
        return None;
    }
    let top_down = raw_height < 0;
    let masks = match (bpp, compression) {
        (32, 3) => read_masks(dib, header_size)?,
        (32, 0) => (0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000),
        (24, 0) => (0, 0, 0, 0),
        _ => return None,
    };
    let mask_extra = if compression == 3 && header_size == 40 {
        12
    } else {
        0
    };
    let palette_bytes = colors_used.checked_mul(4)?;
    let pixel_off = header_size
        .checked_add(mask_extra)?
        .checked_add(palette_bytes)?;
    let stride = (w.checked_mul(usize::from(bpp) / 8)?.checked_add(3)?) & !3;
    let pixels = dib.get(pixel_off..pixel_off.checked_add(stride.checked_mul(h)?)?)?;

    let mut rgba = vec![0u8; w * h * 4];
    let mut any_alpha = false;
    for y in 0..h {
        let src_row = if top_down { y } else { h - 1 - y };
        let row = &pixels[src_row * stride..src_row * stride + stride];
        let dst = &mut rgba[y * w * 4..(y + 1) * w * 4];
        if bpp == 24 {
            for x in 0..w {
                dst[x * 4] = row[x * 3 + 2];
                dst[x * 4 + 1] = row[x * 3 + 1];
                dst[x * 4 + 2] = row[x * 3];
                dst[x * 4 + 3] = 255;
            }
            any_alpha = true;
        } else {
            for x in 0..w {
                let px = u32_le(row, x * 4)?;
                dst[x * 4] = extract_channel(px, masks.0);
                dst[x * 4 + 1] = extract_channel(px, masks.1);
                dst[x * 4 + 2] = extract_channel(px, masks.2);
                let a = if masks.3 != 0 {
                    extract_channel(px, masks.3)
                } else {
                    255
                };
                if a != 0 {
                    any_alpha = true;
                }
                dst[x * 4 + 3] = a;
            }
        }
    }
    if !any_alpha {
        for px in rgba.chunks_exact_mut(4) {
            px[3] = 255;
        }
    }
    encode_rgba_png(w as u32, h as u32, &rgba)
}

fn read_masks(dib: &[u8], header_size: usize) -> Option<(u32, u32, u32, u32)> {
    let r = u32_le(dib, 40)?;
    let g = u32_le(dib, 44)?;
    let b = u32_le(dib, 48)?;
    let a = if header_size >= 56 {
        u32_le(dib, 52).unwrap_or(0)
    } else {
        0
    };
    Some((r, g, b, a))
}

fn extract_channel(px: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 0;
    }
    let shift = mask.trailing_zeros();
    let max = mask >> shift;
    let val = (px & mask) >> shift;
    if max == 255 {
        val as u8
    } else {
        ((u64::from(val) * 255) / u64::from(max).max(1)) as u8
    }
}

fn encode_rgba_png(w: u32, h: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().ok()?;
    writer.write_image_data(rgba).ok()?;
    drop(writer);
    Some(out)
}

fn u16_le(buf: &[u8], off: usize) -> Option<u16> {
    Some(u16::from_le_bytes(buf.get(off..off + 2)?.try_into().ok()?))
}

fn u32_le(buf: &[u8], off: usize) -> Option<u32> {
    Some(u32::from_le_bytes(buf.get(off..off + 4)?.try_into().ok()?))
}

fn i32_le(buf: &[u8], off: usize) -> Option<i32> {
    Some(i32::from_le_bytes(buf.get(off..off + 4)?.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use super::dib_to_png;

    #[test]
    fn converts_32bit_dib_with_zero_alpha_into_opaque_png() {
        let mut dib = vec![0u8; 40 + 4];
        dib[0..4].copy_from_slice(&40u32.to_le_bytes());
        dib[4..8].copy_from_slice(&1i32.to_le_bytes());
        dib[8..12].copy_from_slice(&1i32.to_le_bytes());
        dib[12..14].copy_from_slice(&1u16.to_le_bytes());
        dib[14..16].copy_from_slice(&32u16.to_le_bytes());
        dib[40..44].copy_from_slice(&[10, 20, 30, 0]); // BGR0
        let png = dib_to_png(&dib).expect("png bytes");
        let bmp = cpui::Bitmap::from_png(&png).expect("valid png");
        assert_eq!(bmp.size(), (1, 1));
        assert_eq!(bmp.rgba(), &[30, 20, 10, 255]);
    }
}
