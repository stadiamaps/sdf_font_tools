//! This crate is a Rust implementation of the signed distance field generation techniques
//! demonstrated by [Valve](https://steamcdn-a.akamaihd.net/apps/valve/2007/SIGGRAPH2007_AlphaTestedMagnification.pdf)
//! and [Mapbox](https://blog.mapbox.com/drawing-text-with-signed-distance-fields-in-mapbox-gl-b0933af6f817).
//! The generic interface works with any bitmap, and high-level interfaces enable operation with
//! FreeType faces (`freetype` / `freetype-system` features) or directly from font Bézier outlines
//! (`ttf-parser` feature, backed by `fdsm`).
//!
//! The bitmap-based approach taken by this crate is similar to [TinySDF](https://github.com/mapbox/tiny-sdf);
//! it works from a raster bitmap rather than directly from vector outlines. The SDF is calculated
//! using the same algorithm described in [this paper](http://cs.brown.edu/people/pfelzens/papers/dt-final.pdf)
//! by Felzenszwalb & Huttenlocher.
//!
//! When the `ttf-parser` feature is enabled, `render_sdf_from_ttf_face` computes exact signed
//! distances directly from the font's Bézier curve outlines without intermediate rasterization.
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

#[cfg(feature = "freetype")]
mod ft;

// Re-export freetype crate if the feature is enabled
#[cfg(feature = "freetype")]
pub use freetype;

#[cfg(feature = "freetype")]
pub use crate::ft::*;

#[cfg(feature = "ttf-parser")]
mod ttf;

// Re-export ttf-parser crate if the feature is enabled
#[cfg(feature = "ttf-parser")]
pub use ttf_parser;

#[cfg(feature = "ttf-parser")]
pub use crate::ttf::*;
