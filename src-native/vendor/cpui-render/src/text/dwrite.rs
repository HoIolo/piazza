//! Windows DirectWrite ClearType 3×1 RGB subpixel glyph rasterizer.
//!
//! Uses the exact same `IDWriteFactory::CreateGlyphRunAnalysis` + `DWRITE_TEXTURE_CLEARTYPE_3x1`
//! pipeline as Edge WebView2 / Chromium on Windows so text at 100%–150% DPI matches system clarity.

use std::mem::ManuallyDrop;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_FACE_TYPE, DWRITE_FONT_FILE_TYPE,
    DWRITE_FONT_SIMULATIONS_BOLD, DWRITE_FONT_SIMULATIONS_NONE,
    DWRITE_FONT_SIMULATIONS_OBLIQUE, DWRITE_GLYPH_OFFSET, DWRITE_GLYPH_RUN,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_RENDERING_MODE_CLEARTYPE_NATURAL_SYMMETRIC,
    DWRITE_TEXTURE_CLEARTYPE_3x1, DWriteCreateFactory, IDWriteFactory, IDWriteFontFace,
    IDWriteFontFile,
};
use windows::core::{BOOL, PCWSTR};

use super::glyphs::{Glyph, GlyphFormat};

thread_local! {
    static FACTORY: Option<IDWriteFactory> = unsafe {
        DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED).ok()
    };
}

pub(crate) struct DWriteFace {
    file: IDWriteFontFile,
    face_type: DWRITE_FONT_FACE_TYPE,
    face_index: u32,
    base_bold: bool,
    regular: IDWriteFontFace,
}

impl DWriteFace {
    pub(crate) fn open(path: &Path, face_index: u32, bold_sim: bool) -> Option<Self> {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        FACTORY.with(|factory| {
            let factory = factory.as_ref()?;
            unsafe {
                let file = factory
                    .CreateFontFileReference(PCWSTR(wide.as_ptr()), None)
                    .ok()?;
                let mut supported = BOOL(0);
                let mut file_type = DWRITE_FONT_FILE_TYPE::default();
                let mut face_type = DWRITE_FONT_FACE_TYPE::default();
                let mut num_faces = 0u32;
                file.Analyze(&mut supported, &mut file_type, Some(&mut face_type), &mut num_faces)
                    .ok()?;
                if !supported.as_bool() || face_index >= num_faces {
                    return None;
                }
                let sims = if bold_sim {
                    DWRITE_FONT_SIMULATIONS_BOLD
                } else {
                    DWRITE_FONT_SIMULATIONS_NONE
                };
                let files = [Some(file.clone())];
                let regular = factory
                    .CreateFontFace(face_type, &files, face_index, sims)
                    .ok()?;
                Some(Self {
                    file,
                    face_type,
                    face_index,
                    base_bold: bold_sim,
                    regular,
                })
            }
        })
    }

    pub(crate) fn rasterize(
        &self,
        glyph: u16,
        size_px: f32,
        dx: f32,
        oblique: bool,
        bold: bool,
    ) -> Option<Glyph> {
        if size_px <= 0.0 || !size_px.is_finite() {
            return None;
        }
        FACTORY.with(|factory| {
            let factory = factory.as_ref()?;
            unsafe {
                let face = if oblique || (bold && !self.base_bold) {
                    let mut sims = DWRITE_FONT_SIMULATIONS_NONE;
                    if self.base_bold || bold {
                        sims |= DWRITE_FONT_SIMULATIONS_BOLD;
                    }
                    if oblique {
                        sims |= DWRITE_FONT_SIMULATIONS_OBLIQUE;
                    }
                    let files = [Some(self.file.clone())];
                    factory
                        .CreateFontFace(self.face_type, &files, self.face_index, sims)
                        .ok()?
                } else {
                    self.regular.clone()
                };
                let indices = [glyph];
                let advances = [0.0f32];
                let offsets = [DWRITE_GLYPH_OFFSET::default()];
                let run = DWRITE_GLYPH_RUN {
                    fontFace: ManuallyDrop::new(Some(face)),
                    fontEmSize: size_px,
                    glyphCount: 1,
                    glyphIndices: indices.as_ptr(),
                    glyphAdvances: advances.as_ptr(),
                    glyphOffsets: offsets.as_ptr(),
                    isSideways: BOOL(0),
                    bidiLevel: 0,
                };
                let analysis = factory.CreateGlyphRunAnalysis(
                    &run,
                    1.0,
                    None,
                    DWRITE_RENDERING_MODE_CLEARTYPE_NATURAL_SYMMETRIC,
                    DWRITE_MEASURING_MODE_NATURAL,
                    dx,
                    0.0,
                );
                // Drop the ManuallyDrop fontFace explicitly before returning.
                let mut run = run;
                ManuallyDrop::drop(&mut run.fontFace);
                let analysis = analysis.ok()?;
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
                        format: GlyphFormat::Subpixel,
                        data: std::sync::Arc::default(),
                    });
                }
                let (wu, hu) = (w as usize, h as usize);
                let mut rgb = vec![0u8; wu * hu * 3];
                analysis
                    .CreateAlphaTexture(DWRITE_TEXTURE_CLEARTYPE_3x1, &bounds, &mut rgb)
                    .ok()?;
                let mut rgba = vec![255u8; wu * hu * 4];
                for (dst, src) in rgba.chunks_exact_mut(4).zip(rgb.chunks_exact(3)) {
                    dst[0] = src[0];
                    dst[1] = src[1];
                    dst[2] = src[2];
                }
                Some(Glyph {
                    width: w as u16,
                    height: h as u16,
                    left: bounds.left as i16,
                    top: (-bounds.top) as i16,
                    format: GlyphFormat::Subpixel,
                    data: rgba.into(),
                })
            }
        })
    }
}
