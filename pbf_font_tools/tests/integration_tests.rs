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

#[cfg(feature = "ttf-parser")]
#[tokio::test]
async fn test_ttf_glyph_generation() {
    let font_path = Path::new("tests").join("glyphs");
    let font_name = "Open Sans Light";
    let ttf_path = font_path.join(font_name).join(format!("{font_name}.ttf"));
    let rendered_glyphs = pbf_font_tools::glyph_range_for_ttf_font(&ttf_path, 0, 255, 24, 8, 0.25)
        .expect("Unable to render glyphs via ttf-parser");
    let fixture_glyphs = pbf_font_tools::load_glyphs(font_path.as_path(), font_name, 0, 255)
        .await
        .expect("Unable to load fixtures");

    let rendered_stack = &rendered_glyphs.stacks[0];
    let fixture_stack = &fixture_glyphs.stacks[0];

    assert_eq!(rendered_stack.name, fixture_stack.name);
    assert_eq!(rendered_stack.range, fixture_stack.range);
    assert_eq!(rendered_stack.glyphs.len(), fixture_stack.glyphs.len());

    for (glyph, fixture) in rendered_stack
        .glyphs
        .iter()
        .zip(fixture_stack.glyphs.iter())
    {
        assert_eq!(glyph.id, fixture.id);
        let bitmap = glyph.bitmap.as_ref().expect("glyph bitmap present");
        let expected_len = ((glyph.width + 6) * (glyph.height + 6)) as usize;
        assert_eq!(bitmap.len(), expected_len, "glyph id={}", glyph.id);

        assert!(
            glyph.width.abs_diff(fixture.width) <= 1,
            "width mismatch for id={}: ttf={} ft={}",
            glyph.id,
            glyph.width,
            fixture.width
        );
        assert!(
            glyph.height.abs_diff(fixture.height) <= 1,
            "height mismatch for id={}: ttf={} ft={}",
            glyph.id,
            glyph.height,
            fixture.height
        );
        assert!(
            (glyph.left - fixture.left).abs() <= 1,
            "left mismatch for id={}: ttf={} ft={}",
            glyph.id,
            glyph.left,
            fixture.left
        );
        assert!(
            (glyph.top - fixture.top).abs() <= 1,
            "top mismatch for id={}: ttf={} ft={}",
            glyph.id,
            glyph.top,
            fixture.top
        );
        assert!(
            glyph.advance.abs_diff(fixture.advance) <= 1,
            "advance mismatch for id={}: ttf={} ft={}",
            glyph.id,
            glyph.advance,
            fixture.advance
        );

        if glyph.id == 0x20 {
            assert_eq!(glyph.width, 0);
            assert_eq!(glyph.height, 0);
            assert!(bitmap.iter().all(|&b| b == 0));
        } else if glyph.width > 0 && glyph.height > 0 {
            assert!(
                bitmap.iter().any(|&b| b > 191),
                "expected inside pixels for glyph id={}",
                glyph.id
            );
            assert!(
                bitmap.iter().any(|&b| b < 192),
                "expected outside pixels for glyph id={}",
                glyph.id
            );
        }
    }
}
