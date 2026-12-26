extern crate pbf_font_tools;

use std::collections::HashMap;
use std::path::Path;

use futures::future::join3;

#[tokio::test]
async fn test_load_glyphs() {
    let font_path = Path::new("tests").join("glyphs");
    let font_name = "SeoulNamsan L";
    let result = pbf_font_tools::load_glyphs(font_path.as_path(), font_name, 0, 255).await;

    match result {
        Ok(glyphs) => {
            let stack = &glyphs.stacks[0];
            let glyph_count = stack.glyphs.len();
            assert_eq!(stack.name, String::from(font_name));
            assert_eq!(glyph_count, 170);
        }
        Err(e) => panic!("Encountered error {e:#?}."),
    }
}

#[tokio::test]
async fn test_get_named_font_stack() {
    let font_path = Path::new("tests").join("glyphs");
    let fonts = &["Empty Light", "SeoulNamsan L"];
    let result = pbf_font_tools::get_named_font_stack(
        font_path.as_path(),
        fonts,
        "Test".to_string(),
        0,
        255,
    )
    .await;

    match result {
        Ok(glyphs) => {
            let stack = &glyphs.stacks[0];
            let glyph_count = stack.glyphs.len();
            assert_eq!(stack.name, String::from(fonts[1]));
            assert_eq!(glyph_count, 170);
        }
        Err(e) => panic!("Encountered error {e:#?}."),
    }
}

#[tokio::test]
async fn test_get_font_stack() {
    let font_path = Path::new("tests").join("glyphs");
    let font_names = vec!["SeoulNamsan L", "Open Sans Light"];

    let namsan_font = pbf_font_tools::load_glyphs(font_path.as_path(), "SeoulNamsan L", 0, 255);

    let open_sans_font =
        pbf_font_tools::load_glyphs(font_path.as_path(), "Open Sans Light", 0, 255);

    let font_stack = pbf_font_tools::get_font_stack(font_path.as_path(), &font_names, 0, 255);

    match join3(namsan_font, open_sans_font, font_stack).await {
        (Ok(namsan_glyphs), Ok(open_sans_glyphs), Ok(combined_glyphs)) => {
            // Make sure we have a font stack, and that it has the expected name
            // and glyph count.
            let stack = &combined_glyphs.stacks[0];
            let glyph_count = stack.glyphs.len();

            assert_eq!(stack.name, String::from("SeoulNamsan L, Open Sans Light"));
            assert_eq!(glyph_count, 228);

            let namsan_stack = &namsan_glyphs.stacks[0];
            let namsan_mapping: HashMap<u32, Vec<u8>> = namsan_stack
                .glyphs
                .iter()
                .map(|x| (x.id, x.bitmap.clone().expect("No bitmap")))
                .collect();

            let open_sans_stack = &open_sans_glyphs.stacks[0];
            let open_sans_mapping: HashMap<u32, Vec<u8>> = open_sans_stack
                .glyphs
                .iter()
                .map(|x| (x.id, x.bitmap.clone().unwrap()))
                .collect();

            let mut has_open_sans_glyph = false;

            // Make sure the Namsan font glyphs took precedence over the Open Sans ones.
            for glyph in &stack.glyphs {
                if let Some(namsan_glyph) = namsan_mapping.get(&glyph.id) {
                    assert!(
                        namsan_glyph.eq(&glyph.bitmap.clone().unwrap()),
                        "Encountered glyph where Namsan was overwritten by Open Sans."
                    );
                } else if open_sans_mapping.contains_key(&glyph.id) {
                    has_open_sans_glyph = true;
                } else {
                    panic!("Uh, where did this glyph come from?");
                }
            }

            assert!(
                has_open_sans_glyph,
                "Should have at least one Open Sans glyph"
            );
        }
        _ => {
            panic!("One of the futures failed to complete successfully.");
        }
    }
}

#[cfg(feature = "freetype")]
#[tokio::test]
async fn test_glyph_generation() {
    let font_path = Path::new("tests").join("glyphs");
    let font_name = "Open Sans Light";
    let otf_path = font_path.join(font_name).join(format!("{font_name}.ttf"));
    let rendered_glyphs = pbf_font_tools::glyph_range_for_font(&otf_path, 0, 255, 24, 8, 0.25)
        .expect("Unable to render glyphs");
    let fixture_glyphs = pbf_font_tools::load_glyphs(font_path.as_path(), font_name, 0, 255)
        .await
        .expect("Unable to load fixtures");

    let rendered_stack = &rendered_glyphs.stacks[0];
    let fixture_stack = &fixture_glyphs.stacks[0];

    let rendered_glyph_count = rendered_stack.glyphs.len();
    let fixture_glyph_count = fixture_stack.glyphs.len();
    assert_eq!(rendered_glyph_count, fixture_glyph_count);

    rendered_stack
        .glyphs
        .iter()
        .zip(fixture_stack.glyphs.iter())
        .for_each(|(glyph, fixture)| assert_eq!(glyph, fixture));
}

/// The rendering functions take a face that owns its bytes as any type, not only the default
/// `Rc<Vec<u8>>`. A caller that maps a font file and keeps the mapping alive in the face relies
/// on this, so the generic functions must render exactly what the default face renders.
#[cfg(feature = "freetype")]
#[test]
fn test_faces_that_own_custom_bytes_render_the_same_glyphs() {
    use std::sync::Arc;

    use pbf_font_tools::freetype::Library;
    use pbf_font_tools::{glyph_range_for_face, render_sdf_glyph};

    let font_path = Path::new("tests")
        .join("glyphs")
        .join("Open Sans Light")
        .join("Open Sans Light.ttf");
    let lib = Library::init().expect("Unable to init FreeType");

    let by_path = lib
        .new_face(&font_path, 0)
        .expect("Unable to open the font by path");
    // `Arc<[u8]>` is not the default owner, so this only compiles against generic signatures.
    let font_bytes = std::fs::read(&font_path).expect("Unable to read the font");
    let owned_bytes = lib
        .new_memory_face2(Arc::<[u8]>::from(font_bytes), 0)
        .expect("Unable to open the font from memory");

    let by_path_stack =
        glyph_range_for_face(&by_path, 0, 255, 24, 8, 0.25).expect("Unable to render by path");
    let owned_bytes_stack = glyph_range_for_face(&owned_bytes, 0, 255, 24, 8, 0.25)
        .expect("Unable to render from memory");
    assert_eq!(by_path_stack, owned_bytes_stack);
    assert!(!owned_bytes_stack.glyphs.is_empty());

    for char_code in [0x20, 0x41, 0x7e, 0xe9] {
        let by_path_glyph =
            render_sdf_glyph(&by_path, char_code, 3, 8, 0.25).expect("Unable to render by path");
        let owned_bytes_glyph = render_sdf_glyph(&owned_bytes, char_code, 3, 8, 0.25)
            .expect("Unable to render from memory");
        assert_eq!(by_path_glyph, owned_bytes_glyph);
    }
}
