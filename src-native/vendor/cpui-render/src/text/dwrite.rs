//! DirectWrite grayscale masks avoid RGB fringes on composited Windows surfaces.

use std::mem::ManuallyDrop;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_FACE_TYPE, DWRITE_FONT_FILE_TYPE,
    DWRITE_FONT_SIMULATIONS_BOLD, DWRITE_FONT_SIMULATIONS_NONE, DWRITE_FONT_SIMULATIONS_OBLIQUE,
    DWRITE_GLYPH_OFFSET, DWRITE_GLYPH_RUN, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_TEXT_ANTIALIAS_MODE_CLEARTYPE, DWriteCreateFactory, IDWriteFactory2, IDWriteFontFace,
    IDWriteFontFile,
};
use windows::core::{BOOL, PCWSTR};

use super::glyphs::Glyph;

#[path = "dwrite_policy.rs"]
mod policy;
use policy::{GridFit, with_weight};

thread_local! {
    static FACTORY: Option<IDWriteFactory2> = unsafe {
        DWriteCreateFactory::<IDWriteFactory2>(DWRITE_FACTORY_TYPE_SHARED).ok()
    };
}

pub(crate) struct DWriteFace {
    file: IDWriteFontFile,
    face_type: DWRITE_FONT_FACE_TYPE,
    face_index: u32,
    base_bold: bool,
    weight: Option<f32>,
    grid_fit: GridFit,
    regular: IDWriteFontFace,
}

impl DWriteFace {
    pub(crate) fn open(
        path: &Path,
        face_index: u32,
        bold_sim: bool,
        weight: Option<f32>,
        gasp: Option<&[u8]>,
    ) -> Option<Self> {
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
                file.Analyze(
                    &mut supported,
                    &mut file_type,
                    Some(&mut face_type),
                    &mut num_faces,
                )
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
                    weight,
                    grid_fit: GridFit::read(gasp),
                    regular: with_weight(regular, sims, weight)?,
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
        hinting: bool,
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
                    let face = factory
                        .CreateFontFace(self.face_type, &files, self.face_index, sims)
                        .ok()?;
                    with_weight(face, sims, self.weight)?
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
                let (mode, grid) = self.grid_fit.modes(size_px, hinting);
                let analysis = factory.CreateGlyphRunAnalysis(
                    &run,
                    None,
                    mode,
                    DWRITE_MEASURING_MODE_NATURAL,
                    grid,
                    DWRITE_TEXT_ANTIALIAS_MODE_CLEARTYPE,
                    dx,
                    0.0,
                );
                // Drop the ManuallyDrop fontFace explicitly before returning.
                let mut run = run;
                ManuallyDrop::drop(&mut run.fontFace);
                let analysis = analysis.ok()?;
                policy::grayscale(&analysis)
            }
        })
    }
}
