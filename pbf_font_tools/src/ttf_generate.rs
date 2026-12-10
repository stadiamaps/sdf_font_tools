use std::path::Path;

use sdf_glyph_renderer::ttf_parser::{self, name_id, Face, PlatformId};
use sdf_glyph_renderer::{clamp_to_u8, render_sdf_from_face, SdfGlyphError};

use crate::error::PbfFontError;
use crate::{Fontstack, Glyph, Glyphs};

/// Renders a single glyph for the given [`ttf_parser::Face`] into a [`Glyph`] message
/// using exact Bézier curve distances.
pub fn render_sdf_glyph(
    face: &Face<'_>,
    char_code: u32,
    size: usize,
    buffer: usize,
    radius: usize,
    cutoff: f64,
) -> Result<Glyph, PbfFontError> {
    let glyph = render_sdf_from_face(face, char_code, size, buffer, radius)?;

    Ok(Glyph {
        id: char_code,
        bitmap: Some(clamp_to_u8(&glyph.sdf, cutoff)?),
        width: glyph.metrics.width as u32,
        height: glyph.metrics.height as u32,
        left: glyph.metrics.left_bearing,
        top: glyph.metrics.top_bearing - glyph.metrics.ascender,
        advance: glyph.metrics.h_advance,
    })
}

/// Extracts a font name record by `name_id`, preferring Windows English (0x0409) and Unicode
/// entries before falling back to any Unicode-decodable entry.
fn face_name_string(face: &Face<'_>, id: u16) -> Option<String> {
    let mut fallback: Option<String> = None;
    for name in face.names() {
        if name.name_id != id {
            continue;
        }
        let Some(value) = name.to_string() else {
            continue;
        };
        if value.is_empty() {
            continue;
        }
        if name.platform_id == PlatformId::Windows && name.language_id == 0x0409 {
            return Some(value);
        }
        if fallback.is_none() || name.platform_id == PlatformId::Unicode {
            fallback = Some(value);
        }
    }
    fallback
}

/// Renders a glyph range for the given [`ttf_parser::Face`] into a Mapbox-compatible [`Fontstack`].
///
/// The `radius` and `cutoff` parameters are exposed in case you are working with an
/// alternate renderer with tunable options, but you are probably best off sticking
/// with `8` and `0.25` respectively.
///
/// The `radius` controls how many pixels out from the font outline to record distances
/// from the font outline (the rest will be clamped to zero). `cutoff` controls what
/// percentage of values will be used to record the negative values (since the SDF is
/// encoded as a vector of bytes, which have no sign). The value selected must be
/// between 0 and 1.
pub fn glyph_range_for_face(
    face: &Face<'_>,
    start: u32,
    end: u32,
    size: usize,
    radius: usize,
    cutoff: f64,
) -> Result<Fontstack, PbfFontError> {
    let Some(mut family_name) = face_name_string(face, name_id::TYPOGRAPHIC_FAMILY)
        .or_else(|| face_name_string(face, name_id::FAMILY))
    else {
        return Err(PbfFontError::MissingFontFamilyName);
    };

    if let Some(style_name) = face_name_string(face, name_id::TYPOGRAPHIC_SUBFAMILY)
        .or_else(|| face_name_string(face, name_id::SUBFAMILY))
    {
        family_name.push(' ');
        family_name.push_str(&style_name);
    }

    let mut stack = Fontstack {
        name: family_name,
        range: format!("{start}-{end}"),
        glyphs: Vec::with_capacity((end.saturating_sub(start) + 1) as usize),
    };

    for char_code in start..=end {
        match render_sdf_glyph(face, char_code, size, 3, radius, cutoff) {
            Ok(glyph) => {
                stack.glyphs.push(glyph);
            }
            Err(PbfFontError::SdfGlyphError(SdfGlyphError::GlyphNotFound(_))) => {
                // Not all glyphs are present in every font.
            }
            Err(e) => {
                return Err(e);
            }
        }
    }

    Ok(stack)
}

/// Renders a glyph range for all faces in a font file (`.ttf`, `.otf`, `.ttc`) using `ttf-parser`.
pub fn glyph_range_for_font<P: AsRef<Path>>(
    font_path: P,
    start: u32,
    end: u32,
    size: usize,
    radius: usize,
    cutoff: f64,
) -> Result<Glyphs, PbfFontError> {
    let font_data = std::fs::read(font_path)?;
    let num_faces = ttf_parser::fonts_in_collection(&font_data).unwrap_or(1);

    let mut result = Glyphs::default();
    result.stacks.reserve(num_faces as usize);

    for face_index in 0..num_faces {
        let face = Face::parse(&font_data, face_index)?;
        let stack = glyph_range_for_face(&face, start, end, size, radius, cutoff)?;
        result.stacks.push(stack);
    }

    Ok(result)
}
