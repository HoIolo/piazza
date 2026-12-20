//! Match DirectWrite's weight and grid fitting to the selected OpenType face.

use super::super::glyphs::{Glyph, GlyphFormat};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_AXIS_TAG_WEIGHT, DWRITE_FONT_AXIS_VALUE, DWRITE_FONT_SIMULATIONS,
    DWRITE_GRID_FIT_MODE, DWRITE_GRID_FIT_MODE_DISABLED, DWRITE_GRID_FIT_MODE_ENABLED,
    DWRITE_RENDERING_MODE, DWRITE_RENDERING_MODE_NATURAL, DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC,
    DWRITE_TEXTURE_CLEARTYPE_3x1, IDWriteFontFace, IDWriteFontFace5, IDWriteGlyphRunAnalysis,
};
use windows::core::Interface;

/// A variable font's default instance can be Thin. Use the same wght as layout.
/// On older DirectWrite versions the caller falls back to swash with its original coordinates.
pub(super) fn with_weight(
    face: IDWriteFontFace,
    simulations: DWRITE_FONT_SIMULATIONS,
    weight: Option<f32>,
) -> Option<IDWriteFontFace> {
    let Some(value) = weight else {
        return Some(face);
    };
    let axis = DWRITE_FONT_AXIS_VALUE {
        axisTag: DWRITE_FONT_AXIS_TAG_WEIGHT,
        value,
    };
    unsafe {
        let resource = face
            .cast::<IDWriteFontFace5>()
            .ok()?
            .GetFontResource()
            .ok()?;
        resource
            .CreateFontFace(simulations, &[axis])
            .ok()?
            .cast()
            .ok()
    }
}

/// Version 1 gasp records list a maximum pixels-per-em followed by rendering flags.
#[derive(Default)]
pub(super) struct GridFit(Vec<(u16, u16)>);

impl GridFit {
    pub(super) fn read(table: Option<&[u8]>) -> Self {
        let Some([0, 1, hi, lo, ranges @ ..]) = table else {
            return Self::default();
        };
        let count = u16::from_be_bytes([*hi, *lo]) as usize;
        if ranges.len() < count * 4 {
            return Self::default();
        }
        Self(
            ranges
                .chunks_exact(4)
                .take(count)
                .map(|r| {
                    (
                        u16::from_be_bytes([r[0], r[1]]),
                        u16::from_be_bytes([r[2], r[3]]),
                    )
                })
                .collect(),
        )
    }

    pub(super) fn modes(
        &self,
        size: f32,
        hint: bool,
    ) -> (DWRITE_RENDERING_MODE, DWRITE_GRID_FIT_MODE) {
        const GRIDFIT: u16 = 1;
        const SYMMETRIC_GRIDFIT: u16 = 4;
        const SYMMETRIC_SMOOTHING: u16 = 8;
        let unhinted = (
            DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC,
            DWRITE_GRID_FIT_MODE_DISABLED,
        );
        if !hint {
            return unhinted;
        }
        let ppem = size.round() as u16;
        match self.0.iter().find(|(max, _)| ppem <= *max) {
            Some((_, flags)) if flags & (GRIDFIT | SYMMETRIC_SMOOTHING) == GRIDFIT => {
                (DWRITE_RENDERING_MODE_NATURAL, DWRITE_GRID_FIT_MODE_ENABLED)
            }
            Some((_, flags)) if flags & SYMMETRIC_GRIDFIT != 0 => (
                DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC,
                DWRITE_GRID_FIT_MODE_ENABLED,
            ),
            _ => unhinted,
        }
    }
}

pub(super) fn grayscale(analysis: &IDWriteGlyphRunAnalysis) -> Option<Glyph> {
    unsafe {
        let bounds = analysis
            .GetAlphaTextureBounds(DWRITE_TEXTURE_CLEARTYPE_3x1)
            .ok()?;
        let w = bounds.right - bounds.left;
        let h = bounds.bottom - bounds.top;
        if w <= 0 || h <= 0 || w > 4096 || h > 4096 {
            return Some(Glyph {
                width: 0,
                height: 0,
                left: 0,
                top: 0,
                format: GlyphFormat::Alpha,
                data: std::sync::Arc::default(),
            });
        }
        let (wu, hu) = (w as usize, h as usize);
        let mut rgb = vec![0u8; wu * hu * 3];
        analysis
            .CreateAlphaTexture(DWRITE_TEXTURE_CLEARTYPE_3x1, &bounds, &mut rgb)
            .ok()?;
        // Use all three horizontal samples but store one mask, independent of LCD order.
        let coverage: Vec<u8> = rgb
            .chunks_exact(3)
            .map(|sample| {
                ((u16::from(sample[0]) + u16::from(sample[1]) + u16::from(sample[2]) + 1) / 3) as u8
            })
            .collect();
        Some(Glyph {
            width: w as u16,
            height: h as u16,
            left: bounds.left as i16,
            top: (-bounds.top) as i16,
            format: GlyphFormat::Alpha,
            data: coverage.into(),
        })
    }
}
