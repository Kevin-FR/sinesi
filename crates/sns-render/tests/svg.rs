use resvg::{tiny_skia as sk, usvg};
use sns_render::*;

#[test]
fn svg_preserves_the_annotated_scene_as_autonomous_vectors() {
    let mut project =
        sns_project::parse_project(include_bytes!("../../../fixtures/valid/annotations.json"))
            .unwrap();
    let annotation = project.annotations.first_mut().unwrap();
    annotation.x = -300.;
    annotation.y = -200.;
    annotation.text = "<script> & réseau".into();
    let mut pictures = Vec::new();
    for diagram in [false, true] {
        let scene = Scene::build(&project, diagram).unwrap();
        let bytes = render_svg(&scene, true).unwrap();
        assert_eq!(bytes, render_svg(&scene, true).unwrap());
        let source = std::str::from_utf8(&bytes).unwrap();
        for required in ["<path", "<line", "<clipPath", "<use", "viewBox="] {
            assert!(source.contains(required), "{required}");
        }
        for excluded in ["<image", "<text", "<script", "& réseau", "href=\"http"] {
            assert!(!source.contains(excluded), "{excluded}");
        }
        assert_eq!(source.matches("<svg ").count(), 1, "nested icon viewport");
        let tree = usvg::Tree::from_data(&bytes, &Default::default()).unwrap();
        let options = PngOptions {
            longest_side: 2400,
            transparent: true,
        };
        let (w, h) = options.dimensions(&scene).unwrap();
        let mut svg = sk::Pixmap::new(w, h).unwrap();
        resvg::render(
            &tree,
            sk::Transform::from_scale(
                w as f32 / tree.size().width(),
                h as f32 / tree.size().height(),
            ),
            &mut svg.as_mut(),
        );
        let png = render_png(&scene, options).unwrap();
        let png = sk::Pixmap::decode_png(&png.bytes).unwrap();
        let mut shared = 0;
        let mut either = 0;
        for (a, b) in svg.pixels().iter().zip(png.pixels()) {
            either += usize::from(a.alpha() > 125 || b.alpha() > 125);
            shared += usize::from(a.alpha() > 125 && b.alpha() > 125);
        }
        assert!(shared > 10_000);
        assert!(shared * 100 > either * 90, "{shared}/{either}");
        if !diagram {
            let is_monitor = |pixel: &sk::PremultipliedColorU8| {
                pixel.red() == 56 && pixel.green() == 189 && pixel.blue() == 248
            };
            let reference = png
                .pixels()
                .iter()
                .filter(|pixel| is_monitor(pixel))
                .count();
            let matching = svg
                .pixels()
                .iter()
                .zip(png.pixels())
                .filter(|(a, b)| is_monitor(a) && is_monitor(b))
                .count();
            assert!(reference > 100, "monitor color missing: {reference} pixels");
            assert!(
                matching * 100 > reference * 90,
                "monitor pixels: {matching}/{reference}"
            );
        }
        assert_eq!(svg.pixels()[0].alpha(), 0);
        let opaque = render_svg(&scene, false).unwrap();
        assert_ne!(opaque, bytes);
        pictures.push(bytes);
    }
    assert_ne!(pictures[0], pictures[1]);
}
