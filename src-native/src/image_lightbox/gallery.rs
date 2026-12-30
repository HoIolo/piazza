use std::{rc::Rc, sync::Arc};

use base64::Engine;
use cpui::Bitmap;

use super::LightboxImage;

pub(crate) fn decode(data: &str) -> Option<(Vec<u8>, Bitmap)> {
    let raw = base64::engine::general_purpose::STANDARD
        .decode(data)
        .ok()?;
    let bitmap = if raw.starts_with(&[0xff, 0xd8]) {
        Bitmap::from_jpeg(&raw)
    } else {
        Bitmap::from_png(&raw)
    }
    .ok()?;
    Some((raw, bitmap))
}

// Long runs of screenshots should only hold one full-size decoded bitmap.
enum Source {
    Ready(Rc<LightboxImage>),
    Encoded(usize, Arc<String>),
}

impl Source {
    fn load(&self) -> Option<Rc<LightboxImage>> {
        match self {
            Self::Ready(image) => Some(image.clone()),
            Self::Encoded(i, data) => {
                let (raw_bytes, bitmap) = decode(data)?;
                let ext = if raw_bytes.starts_with(&[0xff, 0xd8]) {
                    "jpg"
                } else {
                    "png"
                };
                Some(Rc::new(LightboxImage {
                    name: format!("image-{}.{ext}", i + 1),
                    bitmap,
                    raw_bytes,
                }))
            }
        }
    }
}

pub(super) struct Gallery {
    sources: Vec<Source>,
    pub index: usize,
    pub current: Rc<LightboxImage>,
}

impl Gallery {
    pub fn ready(images: Vec<LightboxImage>, index: usize) -> Option<Self> {
        let index = index.min(images.len().saturating_sub(1));
        let sources = images
            .into_iter()
            .map(|image| Source::Ready(Rc::new(image)))
            .collect();
        Self::new(sources, index)
    }

    pub fn encoded(images: Vec<(usize, Arc<String>)>, clicked: usize) -> Option<Self> {
        let index = images.iter().position(|(i, _)| *i == clicked)?;
        let sources = images
            .into_iter()
            .map(|(i, data)| Source::Encoded(i, data))
            .collect();
        Self::new(sources, index)
    }

    fn new(sources: Vec<Source>, index: usize) -> Option<Self> {
        let current = sources.get(index)?.load()?;
        Some(Self {
            sources,
            index,
            current,
        })
    }

    pub fn len(&self) -> usize {
        self.sources.len()
    }

    pub fn step(&mut self, direction: isize) -> bool {
        while let Some(next) = self
            .index
            .checked_add_signed(direction)
            .filter(|&i| i < self.len())
        {
            if let Some(image) = self.sources[next].load() {
                self.index = next;
                self.current = image;
                return true;
            }
            // A thumbnail may still have been decoding when the gallery opened.
            self.sources.remove(next);
            if next < self.index {
                self.index -= 1;
            }
        }
        false
    }
}
