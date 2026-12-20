use cpui::TextFade;

#[derive(Clone, Copy)]
pub struct FadeWindow {
    pub solid: f32,
    pub tip: f32,
}

impl FadeWindow {
    pub fn slice(self, offset: usize, len: usize) -> Option<TextFade> {
        let start = offset as f32;
        if (offset + len) as f32 <= self.solid {
            None
        } else {
            Some(TextFade::tail(self.solid - start, self.tip - start))
        }
    }

    pub fn element_opacity(self, at: f32) -> f32 {
        if at <= self.solid {
            return 1.0;
        }
        let u = ((self.tip - at) / (self.tip - self.solid).max(0.001)).clamp(0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    }

    pub fn shifted(self, offset: usize) -> Self {
        let d = offset as f32;
        Self {
            solid: self.solid - d,
            tip: self.tip - d,
        }
    }
}
