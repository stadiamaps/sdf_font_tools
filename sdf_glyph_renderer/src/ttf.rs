use fdsm::bezier::scanline::FillRule;
use fdsm::bezier::{Order, Point};
use fdsm::shape::{Contour, Shape};
use fdsm::transform::Transform;
use nalgebra::{Affine2, Matrix3};
use ttf_parser::Face;

use crate::{GlyphMetrics, SdfGlyph, SdfGlyphError};

/// Renders a signed distance field glyph directly from a [`ttf_parser::Face`] outline
/// using exact Bézier curve distances (via [`fdsm`]).
///
/// The returned SDF is normalized to `[-1.0, 1.0]` in units of `radius` (negative inside
/// the glyph, positive outside), matching [`BitmapGlyph::render_sdf`](crate::BitmapGlyph::render_sdf)
/// and ready to pass to [`clamp_to_u8`](crate::clamp_to_u8).
pub fn render_sdf_from_face(
    face: &Face<'_>,
    char_code: u32,
    size: usize,
    buffer: usize,
    radius: usize,
) -> Result<SdfGlyph, SdfGlyphError> {
    let units_per_em = f64::from(face.units_per_em());
    if units_per_em <= 0.0 {
        return Err(SdfGlyphError::MissingSizeMetrics);
    }

    let ch = char::from_u32(char_code).ok_or(SdfGlyphError::GlyphNotFound(char_code))?;
    let glyph_id = face
        .glyph_index(ch)
        .filter(|id| id.0 != 0)
        .ok_or(SdfGlyphError::GlyphNotFound(char_code))?;

    let scale = size as f64 / units_per_em;
    let ascender = (f64::from(face.ascender()) * scale).round() as i32;
    let h_advance = face
        .glyph_hor_advance(glyph_id)
        .map(|adv| (f64::from(adv) * scale).round().max(0.0) as u32)
        .unwrap_or(0);

    let Some(mut shape) = fdsm_ttf_parser::load_shape_from_face(face, glyph_id) else {
        return Ok(empty_glyph(buffer, h_advance, ascender));
    };

    strip_degenerate_segments(&mut shape);
    if shape.contours.iter().all(|c| c.segments.is_empty()) {
        return Ok(empty_glyph(buffer, h_advance, ascender));
    }

    let Some(bbox) = face.glyph_bounding_box(glyph_id) else {
        return Ok(empty_glyph(buffer, h_advance, ascender));
    };

    let left_bearing = (f64::from(bbox.x_min) * scale).floor() as i32;
    let right = (f64::from(bbox.x_max) * scale).ceil() as i32;
    let bottom = (f64::from(bbox.y_min) * scale).floor() as i32;
    let top_bearing = (f64::from(bbox.y_max) * scale).ceil() as i32;

    let width = (right - left_bearing).max(0) as usize;
    let height = (top_bearing - bottom).max(0) as usize;

    if width == 0 || height == 0 {
        return Ok(empty_glyph(buffer, h_advance, ascender));
    }

    // Transform from font coordinates (Y-up) into buffered bitmap coordinates (Y-down),
    // placing the glyph bounding box inside [buffer..buffer+width] x [buffer..buffer+height].
    let tx = buffer as f64 - f64::from(left_bearing);
    let ty = buffer as f64 + f64::from(top_bearing);
    let transform = Affine2::from_matrix_unchecked(Matrix3::new(
        scale, 0.0, tx, //
        0.0, -scale, ty, //
        0.0, 0.0, 1.0,
    ));
    shape.transform(&transform);

    let sdf = render_sdf_from_shape(&shape, width, height, buffer, radius);
    let metrics = GlyphMetrics {
        width,
        height,
        left_bearing,
        top_bearing,
        h_advance,
        ascender,
    };

    Ok(SdfGlyph { sdf, metrics })
}

fn empty_glyph(buffer: usize, h_advance: u32, ascender: i32) -> SdfGlyph {
    let buffered_dim = buffer * 2;
    SdfGlyph {
        sdf: vec![1.0; buffered_dim * buffered_dim],
        metrics: GlyphMetrics {
            width: 0,
            height: 0,
            left_bearing: 0,
            top_bearing: 0,
            h_advance,
            ascender,
        },
    }
}

/// Removes zero-length segments so linear distance evaluation cannot divide by zero.
fn strip_degenerate_segments(shape: &mut Shape<Contour>) {
    for contour in &mut shape.contours {
        contour.segments.retain(|seg| match seg.order() {
            Order::Linear => (seg.end() - seg.start()).norm_squared() > 0.0,
            Order::Quadratic => {
                (seg.control_point(1) - seg.start()).norm_squared() > 0.0
                    || (seg.end() - seg.start()).norm_squared() > 0.0
            }
            Order::Cubic => {
                (seg.control_point(1) - seg.start()).norm_squared() > 0.0
                    || (seg.control_point(2) - seg.start()).norm_squared() > 0.0
                    || (seg.end() - seg.start()).norm_squared() > 0.0
            }
        });
    }
}

/// Evaluates the signed distance field of a transformed [`Shape<Contour>`] on a buffered pixel grid.
///
/// Distances are normalized to `[-1.0, 1.0]` in units of `radius` (negative inside, positive outside).
pub(crate) fn render_sdf_from_shape(
    shape: &Shape<Contour>,
    width: usize,
    height: usize,
    buffer: usize,
    radius: usize,
) -> Vec<f64> {
    let buffered_width = width + buffer * 2;
    let buffered_height = height + buffer * 2;
    let prepared = shape.prepare();
    let inv_radius = if radius > 0 { 1.0 / radius as f64 } else { 0.0 };

    // Distances beyond `radius` are clamped anyway, so each tile of pixels only needs the
    // segments whose control-point bounding box (which contains the curve) is within `radius`.
    const TILE: usize = 4;
    let tiles_x = buffered_width.div_ceil(TILE);
    let tiles_y = buffered_height.div_ceil(TILE);
    let segments: Vec<_> = shape
        .contours
        .iter()
        .flat_map(|c| c.segments.iter())
        .map(|seg| {
            let n = match seg.order() {
                Order::Linear => 2,
                Order::Quadratic => 3,
                Order::Cubic => 4,
            };
            let (mut lo, mut hi) = (seg.start(), seg.start());
            for i in 1..n {
                let p = seg.control_point(i);
                lo = lo.inf(&p);
                hi = hi.sup(&p);
            }
            (seg, lo, hi)
        })
        .collect();
    let r = radius as f64;
    let tile_shapes: Vec<_> = (0..tiles_y * tiles_x)
        .map(|t| {
            // Pixel-center extent of this tile.
            let x0 = (t % tiles_x * TILE) as f64 + 0.5;
            let y0 = (t / tiles_x * TILE) as f64 + 0.5;
            let x1 = (((t % tiles_x + 1) * TILE).min(buffered_width)) as f64 - 0.5;
            let y1 = (((t / tiles_x + 1) * TILE).min(buffered_height)) as f64 - 0.5;
            let near: Vec<_> = segments
                .iter()
                .filter(|(_, lo, hi)| {
                    let dx = (lo.x - x1).max(x0 - hi.x).max(0.0);
                    let dy = (lo.y - y1).max(y0 - hi.y).max(0.0);
                    dx * dx + dy * dy <= r * r
                })
                .map(|(seg, _, _)| **seg)
                .collect();
            (!near.is_empty()).then(|| {
                Shape {
                    contours: vec![Contour { segments: near }],
                }
                .prepare()
            })
        })
        .collect();

    let mut sdf = Vec::with_capacity(buffered_width * buffered_height);
    for y in 0..buffered_height {
        let py = y as f64 + 0.5;
        let scanline = prepared.scanline(py);
        let mut cursor = scanline.cursor();
        for x in 0..buffered_width {
            let px = x as f64 + 0.5;
            let inside = cursor.filled(px, FillRule::Nonzero);
            let value = if radius == 0 {
                if inside {
                    -1.0
                } else {
                    1.0
                }
            } else {
                let dist = tile_shapes[y / TILE * tiles_x + x / TILE]
                    .as_ref()
                    .map_or(f64::INFINITY, |p| {
                        p.distance(Point::new(px, py)).value.distance().abs()
                    });
                let signed = if inside { -dist } else { dist };
                (signed * inv_radius).clamp(-1.0, 1.0)
            };
            sdf.push(value);
        }
    }
    sdf
}

#[cfg(test)]
mod tests {
    use fdsm::bezier::{Point, Segment};
    use fdsm::shape::{Contour, Shape};

    use super::{render_sdf_from_shape, strip_degenerate_segments};
    use crate::clamp_to_u8;

    #[test]
    fn test_square_exact_distances() {
        // 10x10 square inside [3..13] x [3..13] (width=10, height=10, buffer=3)
        let p0 = Point::new(3.0, 3.0);
        let p1 = Point::new(13.0, 3.0);
        let p2 = Point::new(13.0, 13.0);
        let p3 = Point::new(3.0, 13.0);
        let shape = Shape {
            contours: vec![Contour {
                segments: vec![
                    Segment::line(p0, p1),
                    Segment::line(p1, p2),
                    Segment::line(p2, p3),
                    Segment::line(p3, p0),
                ],
            }],
        };

        let sdf = render_sdf_from_shape(&shape, 10, 10, 3, 8);
        assert_eq!(sdf.len(), 16 * 16);

        // Center pixel (8, 8) -> (8.5, 8.5): 4.5 px inside nearest edge (x=13 or y=13)
        let center = sdf[8 * 16 + 8];
        assert!(
            (center - (-4.5 / 8.0)).abs() < 1e-9,
            "expected {}, got {center}",
            -4.5 / 8.0
        );

        // Just inside left edge: pixel (3, 8) -> (3.5, 8.5): 0.5 px inside
        let just_in = sdf[8 * 16 + 3];
        assert!((just_in - (-0.5 / 8.0)).abs() < 1e-9);

        // Just outside left edge: pixel (2, 8) -> (2.5, 8.5): 0.5 px outside
        let just_out = sdf[8 * 16 + 2];
        assert!((just_out - (0.5 / 8.0)).abs() < 1e-9);

        // Verify clamp_to_u8 produces expected values around cutoff=0.25
        let bytes = clamp_to_u8(&sdf, 0.25).unwrap();
        assert_eq!(bytes[8 * 16 + 8], 255);
        assert!(bytes[8 * 16 + 3] > 191);
        assert!(bytes[8 * 16 + 2] < 192);
    }

    #[test]
    fn test_strip_degenerate_segments_prevents_nan() {
        let p0 = Point::new(3.0, 3.0);
        let p1 = Point::new(7.0, 3.0);
        let p2 = Point::new(7.0, 7.0);
        let p3 = Point::new(3.0, 7.0);
        let mut shape = Shape {
            contours: vec![Contour {
                segments: vec![
                    Segment::line(p0, p0), // degenerate zero-length segment
                    Segment::line(p0, p1),
                    Segment::line(p1, p2),
                    Segment::line(p2, p3),
                    Segment::line(p3, p0),
                ],
            }],
        };
        strip_degenerate_segments(&mut shape);
        let sdf = render_sdf_from_shape(&shape, 4, 4, 3, 8);
        assert!(sdf.iter().all(|v| v.is_finite()));
    }
}
