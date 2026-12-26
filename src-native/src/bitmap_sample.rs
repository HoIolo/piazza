use cpui::Bitmap;

// Filter in premultiplied alpha at the actual display scale. The default CPUI
// nearest-neighbor sampler otherwise loses fine details at small sizes.
pub(crate) fn frame(strip: &Bitmap, index: usize, side: usize, aspect: usize) -> Option<Bitmap> {
    let (pitch, source) = strip.size();
    let n = source as usize;
    if side == 0 || aspect == 0 || (index + 1) * n * aspect > pitch as usize {
        return None;
    }
    let raw = strip.rgba();
    let width = side * aspect;
    let mut data = Vec::with_capacity(width * side * 4);
    for y in 0..side {
        for x in 0..width {
            let mut sum = [0usize; 4];
            for (j, wy) in coverage(y, n, side) {
                let row = j * pitch as usize + index * n * aspect;
                for (i, wx) in coverage(x, n, side) {
                    let p = (row + i) * 4;
                    let weight = wx * wy * raw[p + 3] as usize;
                    for c in 0..3 {
                        sum[c] += raw[p + c] as usize * weight;
                    }
                    sum[3] += weight;
                }
            }
            let a = sum[3];
            for &v in &sum[..3] {
                data.push(((v + a / 2) / a.max(1)) as u8);
            }
            data.push(((a + n * n / 2) / (n * n)) as u8);
        }
    }
    Bitmap::from_rgba(width as u32, side as u32, data)
}

fn coverage(coord: usize, src: usize, dst: usize) -> impl Iterator<Item = (usize, usize)> {
    let start = coord * src;
    let end = start + src;
    (start / dst..end.div_ceil(dst)).map(move |i| (i, end.min((i + 1) * dst) - start.max(i * dst)))
}
