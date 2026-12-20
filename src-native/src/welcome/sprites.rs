use cpui::Bitmap;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(super) enum Clip {
    #[default]
    Rest,
    Idle,
    Wave,
    Hop,
    Perch,
    Blink,
    Type,
    Watch,
    Love,
    Sleep,
    Joy,
}

impl Clip {
    fn bytes(self) -> &'static [u8] {
        match self {
            Self::Rest => include_bytes!("../../../src/assets/mascot/rest.png"),
            Self::Idle => include_bytes!("../../../src/assets/mascot/idle.png"),
            Self::Wave => include_bytes!("../../../src/assets/mascot/wave.png"),
            Self::Hop => include_bytes!("../../../src/assets/mascot/hop.png"),
            Self::Perch => include_bytes!("../../../src/assets/mascot/pet-rest.png"),
            Self::Blink => include_bytes!("../../../src/assets/mascot/pet-idle.png"),
            Self::Type => include_bytes!("../../../src/assets/mascot/pet-type.png"),
            Self::Watch => include_bytes!("../../../src/assets/mascot/pet-watch.png"),
            Self::Love => include_bytes!("../../../src/assets/mascot/pet-love.png"),
            Self::Sleep => include_bytes!("../../../src/assets/mascot/pet-sleep.png"),
            Self::Joy => include_bytes!("../../../src/assets/mascot/pet-joy.png"),
        }
    }

    pub(super) fn count(self) -> usize {
        match self {
            Self::Rest | Self::Perch => 1,
            Self::Idle | Self::Blink => 20,
            Self::Wave | Self::Love => 30,
            Self::Hop => 25,
            Self::Type => 14,
            Self::Watch => 24,
            Self::Sleep => 32,
            Self::Joy => 22,
        }
    }

    fn aspect(self) -> usize {
        match self {
            Self::Rest | Self::Idle | Self::Wave | Self::Hop => 1,
            _ => 2,
        }
    }
}

/// Keep only scaled frames and at most one source strip per mascot.
#[derive(Default)]
pub(super) struct Frames {
    side: usize,
    rendered: [Vec<Option<Bitmap>>; Clip::Joy as usize + 1],
    source: Option<(Clip, Bitmap)>,
}

impl Frames {
    pub(super) fn get(&mut self, clip: Clip, index: usize, side: usize) -> Option<Bitmap> {
        if self.side != side {
            self.side = side;
            self.rendered = Default::default();
        }
        let frames = &mut self.rendered[clip as usize];
        if let Some(Some(ready)) = frames.get(index) {
            return Some(ready.clone());
        }
        if self.source.as_ref().is_none_or(|(key, _)| *key != clip) {
            self.source = Some((clip, Bitmap::from_png(clip.bytes()).ok()?));
        }
        let (_, strip) = self.source.as_ref()?;
        let (w, h) = strip.size();
        if w != h * (clip.count() * clip.aspect()) as u32 || index >= clip.count() {
            return None;
        }
        let bitmap = sample(strip, index, side, clip.aspect())?;
        frames.resize(clip.count(), None);
        frames[index] = Some(bitmap.clone());
        if frames.iter().all(Option::is_some) {
            self.source = None;
        }
        Some(bitmap)
    }
}

// Filter in premultiplied alpha at the actual display scale. The default CPUI
// nearest-neighbor sampler otherwise loses fine whiskers and eye highlights.
fn sample(strip: &Bitmap, index: usize, side: usize, aspect: usize) -> Option<Bitmap> {
    let (pitch, source) = strip.size();
    let n = source as usize;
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
