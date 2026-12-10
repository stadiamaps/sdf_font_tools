//! This crate is a Rust implementation of the signed distance field generation techniques
//! demonstrated by [Valve](https://steamcdn-a.akamaihd.net/apps/valve/2007/SIGGRAPH2007_AlphaTestedMagnification.pdf)
//! and [Mapbox](https://blog.mapbox.com/drawing-text-with-signed-distance-fields-in-mapbox-gl-b0933af6f817).
//!
//! By default (`ttf-parser` feature), `render_sdf_from_face` computes exact signed distances
//! directly from TrueType/OpenType Bézier curve outlines using `ttf-parser` and `fdsm`, with no
//! native C/C++ dependencies. A generic bitmap-to-SDF API ([`BitmapGlyph`]) is also available for
//! arbitrary alpha bitmaps (using the algorithm from
//! [Felzenszwalb & Huttenlocher](http://cs.brown.edu/people/pfelzens/papers/dt-final.pdf)).
//!
//! This crate is used by [pbf_font_tools](https://github.com/stadiamaps/pbf_font_tools) to generate
//! SDF glyphs from fonts. If you're looking for a batch generation tool, check out
//! [build_pbf_glyphs](https://github.com/stadiamaps/build_pbf_glyphs).

mod core;
pub use crate::core::*;

mod error;
pub use crate::error::SdfGlyphError;

mod types;
pub use crate::types::*;

#[cfg(feature = "ttf-parser")]
mod ttf;

// Re-export ttf-parser crate if the feature is enabled
#[cfg(feature = "ttf-parser")]
pub use ttf_parser;

#[cfg(feature = "ttf-parser")]
pub use crate::ttf::*;
