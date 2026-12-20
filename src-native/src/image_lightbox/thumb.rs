use cpui::Bitmap;

/// Cover-crops `src` into a `size × size` square bitmap with antialiased rounded corners.
pub fn rounded_cover_thumb(src: &Bitmap, size: u32, radius: f32) -> Bitmap {
    rounded_cover(src, size, size, radius)
}

pub fn rounded_cover(src: &Bitmap, width: u32, height: u32, radius: f32) -> Bitmap {
    let (sw, sh) = src.size();
    if sw == 0 || sh == 0 || width == 0 || height == 0 {
        return src.clone();
    }
    let raw = src.rgba();
    let (fw, fh) = (sw as f32, sh as f32);
    let (w, h) = (width as f32, height as f32);
    let scale = (w / fw).max(h / fh);
    let (ox, oy) = ((fw * scale - w) * 0.5, (fh * scale - h) * 0.5);
    let mut out = vec![0u8; (width * height * 4) as usize];
    for y in 0..height {
        let sy = (((y as f32 + 0.5) + oy) / scale).clamp(0.0, fh - 1.0) as u32;
        for x in 0..width {
            let sx = (((x as f32 + 0.5) + ox) / scale).clamp(0.0, fw - 1.0) as u32;
            let cov = corner_alpha(x as f32 + 0.5, y as f32 + 0.5, w, h, radius);
            let si = ((sy * sw + sx) * 4) as usize;
            let di = ((y * width + x) * 4) as usize;
            out[di] = raw[si];
            out[di + 1] = raw[si + 1];
            out[di + 2] = raw[si + 2];
            out[di + 3] = (raw[si + 3] as f32 * cov).round() as u8;
        }
    }
    Bitmap::from_rgba(width, height, out).unwrap_or_else(|| src.clone())
}

fn corner_alpha(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let dx = (r - x).max(x - (w - r)).max(0.0);
    let dy = (r - y).max(y - (h - r)).max(0.0);
    if dx == 0.0 || dy == 0.0 {
        return 1.0;
    }
    let dist = dx.hypot(dy) - r;
    (0.5 - dist).clamp(0.0, 1.0)
}
