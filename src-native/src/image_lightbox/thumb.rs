use cpui::Bitmap;

/// Cover-crops `src` into a `size × size` square bitmap with antialiased rounded corners.
pub fn rounded_cover_thumb(src: &Bitmap, size: u32, radius: f32) -> Bitmap {
    let (sw, sh) = src.size();
    if sw == 0 || sh == 0 || size == 0 {
        return src.clone();
    }
    let raw = src.rgba();
    let (fw, fh, fs) = (sw as f32, sh as f32, size as f32);
    let scale = (fs / fw).max(fs / fh);
    let (ox, oy) = ((fw * scale - fs) * 0.5, (fh * scale - fs) * 0.5);
    let mut out = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        let sy = (((y as f32 + 0.5) + oy) / scale).clamp(0.0, fh - 1.0) as u32;
        for x in 0..size {
            let sx = (((x as f32 + 0.5) + ox) / scale).clamp(0.0, fw - 1.0) as u32;
            let cov = corner_alpha(x as f32 + 0.5, y as f32 + 0.5, fs, radius);
            let si = ((sy * sw + sx) * 4) as usize;
            let di = ((y * size + x) * 4) as usize;
            out[di] = raw[si];
            out[di + 1] = raw[si + 1];
            out[di + 2] = raw[si + 2];
            out[di + 3] = (raw[si + 3] as f32 * cov).round() as u8;
        }
    }
    Bitmap::from_rgba(size, size, out).unwrap_or_else(|| src.clone())
}

fn corner_alpha(x: f32, y: f32, s: f32, r: f32) -> f32 {
    let dx = (r - x).max(x - (s - r)).max(0.0);
    let dy = (r - y).max(y - (s - r)).max(0.0);
    if dx == 0.0 || dy == 0.0 {
        return 1.0;
    }
    let dist = dx.hypot(dy) - r;
    (0.5 - dist).clamp(0.0, 1.0)
}
