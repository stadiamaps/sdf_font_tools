#[derive(thiserror::Error, Debug)]
pub enum PbfFontError {
    #[error("Sub-process error: {0}")]
    JoinError(#[from] tokio::task::JoinError),
    #[error("Protobuf decoding error: {0}")]
    ProtobufError(#[from] prost::DecodeError),
    #[cfg(feature = "ttf-parser")]
    #[error("SDF glyph error: {0}")]
    SdfGlyphError(#[from] sdf_glyph_renderer::SdfGlyphError),
    #[error("Font family name is not set")]
    MissingFontFamilyName,
    #[cfg(feature = "ttf-parser")]
    #[error("Font parsing error: {0}")]
    FaceParsingError(#[from] crate::ttf_parser::FaceParsingError),
    #[error(transparent)]
    IoError(#[from] std::io::Error),
}
