use std::cell::RefCell;

use cpui::Bitmap;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(crate) enum Clip {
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
            Self::Rest => include_bytes!("../../assets/mascot/rest.png"),
            Self::Idle => include_bytes!("../../assets/mascot/idle.png"),
            Self::Wave => include_bytes!("../../assets/mascot/wave.png"),
            Self::Hop => include_bytes!("../../assets/mascot/hop.png"),
            Self::Perch => include_bytes!("../../assets/mascot/pet-rest.png"),
            Self::Blink => include_bytes!("../../assets/mascot/pet-idle.png"),
            Self::Type => include_bytes!("../../assets/mascot/pet-type.png"),
            Self::Watch => include_bytes!("../../assets/mascot/pet-watch.png"),
            Self::Love => include_bytes!("../../assets/mascot/pet-love.png"),
            Self::Sleep => include_bytes!("../../assets/mascot/pet-sleep.png"),
            Self::Joy => include_bytes!("../../assets/mascot/pet-joy.png"),
        }
    }

    pub(crate) fn count(self) -> usize {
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

    fn is_resting(self) -> bool {
        matches!(self, Self::Rest | Self::Perch)
    }
}

/// Keep resting poses (1 frame) plus at most one active animation clip and one source strip.
#[derive(Default)]
pub(super) struct Frames {
    side: usize,
    active_clip: Option<Clip>,
    rendered: [Vec<Option<Bitmap>>; Clip::Joy as usize + 1],
    source: Option<(Clip, Bitmap)>,
}

thread_local! {
    static PANDA_FRAMES: RefCell<Frames> = RefCell::default();
    static PET_FRAMES: RefCell<Frames> = RefCell::default();
}

pub(crate) fn panda_frame(clip: Clip, index: usize, side: usize) -> Option<Bitmap> {
    PANDA_FRAMES.with(|cell| cell.borrow_mut().get(clip, index, side))
}

pub(super) fn pet_frame(clip: Clip, index: usize, side: usize) -> Option<Bitmap> {
    PET_FRAMES.with(|cell| cell.borrow_mut().get(clip, index, side))
}

/// Immediately frees all decoded mascot/pet sprite frames and source strips when idle/minimized.
pub(crate) fn trim_idle() {
    PANDA_FRAMES.with(|cell| cell.borrow_mut().clear());
    PET_FRAMES.with(|cell| cell.borrow_mut().clear());
}

impl Frames {
    pub(super) fn clear(&mut self) {
        self.active_clip = None;
        self.rendered = Default::default();
        self.source = None;
    }

    pub(super) fn get(&mut self, clip: Clip, index: usize, side: usize) -> Option<Bitmap> {
        if self.side != side {
            self.side = side;
            self.clear();
        }
        if !clip.is_resting() && self.active_clip != Some(clip) {
            if let Some(prev) = self.active_clip.replace(clip) {
                self.rendered[prev as usize] = Vec::new();
            }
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
        let bitmap = crate::bitmap_sample::frame(strip, index, side, clip.aspect())?;
        frames.resize(clip.count(), None);
        frames[index] = Some(bitmap.clone());
        if frames.iter().all(Option::is_some) {
            self.source = None;
        }
        Some(bitmap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_retains_resting_pose_and_evicts_previous_active_clip() {
        let mut cache = Frames::default();
        assert!(cache.get(Clip::Perch, 0, 32).is_some());
        assert!(cache.get(Clip::Blink, 0, 32).is_some());
        assert!(!cache.rendered[Clip::Blink as usize].is_empty());

        // Switching to another animated clip drops the prior animated clip while keeping Perch.
        assert!(cache.get(Clip::Watch, 0, 32).is_some());
        assert!(cache.rendered[Clip::Blink as usize].is_empty());
        assert!(!cache.rendered[Clip::Watch as usize].is_empty());
        assert!(!cache.rendered[Clip::Perch as usize].is_empty());

        cache.clear();
        assert!(cache.rendered.iter().all(Vec::is_empty));
        assert!(cache.source.is_none());
    }
}
