//! Serialize the frozen scene as self-contained vector shapes.
use super::*;
use resvg::usvg::WriteOptions;
use sns_fonts::PathVerb;
use std::fmt::Write as _;

const MAX_BYTES: usize = 64 * 1024 * 1024;

fn paint(color: Color, property: &str) -> String {
    let [r, g, b, a] = color;
    format!(
        r##"{property}="#{r:02x}{g:02x}{b:02x}" {property}-opacity="{}""##,
        f32::from(a) / 255.
    )
}

fn rectangle(out: &mut String, b: Bounds, radius: f32, attributes: &str) {
    write!(
        out,
        r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{radius}" {attributes}/>"#,
        b.x, b.y, b.width, b.height,
    )
    .unwrap();
}

fn line(out: &mut String, points: [f32; 4], width: f32, attributes: &str) {
    let [x, y, end_x, end_y] = points;
    write!(
        out,
        r#"<line x1="{x}" y1="{y}" x2="{end_x}" y2="{end_y}" stroke-width="{width}" {attributes}/>"#
    )
    .unwrap();
}

fn glyph_path(out: &mut String, glyph: &str, verbs: &[PathVerb]) {
    write!(out, r#"<path id="{glyph}" d=""#).unwrap();
    for verb in verbs {
        match *verb {
            PathVerb::Move(x, y) => write!(out, "M{x} {y} "),
            PathVerb::Line(x, y) => write!(out, "L{x} {y} "),
            PathVerb::Quad(x, y, a, b) => write!(out, "Q{x} {y} {a} {b} "),
            PathVerb::Cubic(x, y, a, b, c, d) => write!(out, "C{x} {y} {a} {b} {c} {d} "),
            PathVerb::Close => write!(out, "Z"),
        }
        .unwrap();
    }
    out.push_str("\"/>");
}

pub fn render_svg(scene: &Scene, transparent: bool) -> Result<Vec<u8>, Diagnostic> {
    let bounds = scene.bounds();
    let page = bounds.inset(-bounds.width.max(bounds.height) * (16. / 2368.));
    let mut defs = String::new();
    let mut body = String::new();
    let mut symbols = BTreeMap::new();
    let mut glyphs = BTreeMap::new();
    let mut outline_verbs = 0;
    if !transparent {
        let background = if scene.diagram() {
            [246, 249, 251, 255]
        } else {
            [20, 28, 38, 255]
        };
        rectangle(&mut body, page, 0., &paint(background, "fill"));
    }
    for (index, item) in scene.items().iter().enumerate() {
        match &item.primitive {
            Primitive::Rect {
                bounds,
                fill,
                border,
                border_width,
                radius,
            } => {
                rectangle(&mut body, *bounds, *radius, &paint(*fill, "fill"));
                if *border_width > 0. && border[3] > 0 {
                    let attributes = format!(
                        r#"fill="none" stroke-width="{border_width}" {}"#,
                        paint(*border, "stroke"),
                    );
                    rectangle(
                        &mut body,
                        bounds.inset(*border_width / 2.),
                        (*radius - *border_width / 2.).max(0.),
                        &attributes,
                    );
                }
            }
            Primitive::Line {
                points,
                color,
                width,
                dashed,
            } => {
                let attributes = paint(*color, "stroke");
                if *dashed {
                    let [x, y, end_x, end_y] = *points;
                    let dx = (end_x - x) / 12.;
                    let dy = (end_y - y) / 12.;
                    for piece in 0..12 {
                        let start = piece as f32;
                        let end = start + 0.55;
                        line(
                            &mut body,
                            [x + dx * start, y + dy * start, x + dx * end, y + dy * end],
                            *width,
                            &attributes,
                        );
                    }
                } else {
                    line(&mut body, *points, *width, &attributes);
                }
            }
            Primitive::Symbol {
                bounds,
                symbol,
                diagram,
            } => {
                let key = (*diagram, *symbol as u8);
                let id = format!("symbol-{}-{}", u8::from(key.0), key.1);
                if let std::collections::btree_map::Entry::Vacant(slot) = symbols.entry(key) {
                    let tree = assets::parse_symbol(*symbol, *diagram)?;
                    let svg = tree.to_string(&WriteOptions {
                        id_prefix: Some(format!("{id}-")),
                        ..Default::default()
                    });
                    // Keep the normalized paths in the scene viewport. A nested SVG
                    // would introduce a second viewport when referenced by <use>.
                    let paths = svg
                        .strip_prefix("<svg ")
                        .and_then(|svg| svg.split_once('>'))
                        .and_then(|(_, content)| content.trim_end().strip_suffix("</svg>"))
                        .ok_or_else(|| {
                            Diagnostic::new("render.invalid_asset", "embedded_symbol")
                        })?;
                    write!(defs, r#"<g id="{id}">{paths}</g>"#).unwrap();
                    slot.insert(tree.size());
                }
                let size = symbols[&key];
                write!(
                    body,
                    r##"<use xlink:href="#{id}" transform="matrix({} 0 0 {} {} {})"/>"##,
                    bounds.width / size.width(),
                    bounds.height / size.height(),
                    bounds.x,
                    bounds.y,
                )
                .unwrap();
            }
            Primitive::Text {
                bounds,
                origin,
                layout,
                color,
                italic,
                underline,
            } => {
                if color[3] == 0 {
                    continue;
                }
                write!(defs, r#"<clipPath id="clip-{index}">"#).unwrap();
                rectangle(&mut defs, *bounds, 0., "");
                defs.push_str("</clipPath>");
                write!(
                    body,
                    r##"<g clip-path="url(#clip-{index})" {}>"##,
                    paint(*color, "fill")
                )
                .unwrap();
                for row in &layout.lines {
                    let size = layout.size;
                    let slant = if *italic { size * 0.21256 } else { 0. };
                    for glyph in &row.glyphs {
                        let key = (layout.face, glyph.id);
                        let id = format!("glyph-{}-{}", layout.face as u8, glyph.id);
                        if let std::collections::btree_map::Entry::Vacant(slot) = glyphs.entry(key)
                        {
                            let outline =
                                sns_fonts::outline(layout.face, glyph.id, 1.).map_err(|_| {
                                    Diagnostic::new("render.invalid_font", "glyph_outline")
                                })?;
                            outline_verbs += outline.len();
                            if outline_verbs > 2_000_000 {
                                return Err(limit("scene_path_verbs"));
                            }
                            if !outline.is_empty() {
                                glyph_path(&mut defs, &id, &outline);
                            }
                            slot.insert(!outline.is_empty());
                        }
                        if glyphs[&key] {
                            write!(body, r##"<use xlink:href="#{id}" transform="matrix({size} 0 {slant} {} {} {})"/>"##,
                                -size, origin[0] + glyph.x, origin[1] + row.baseline + glyph.y,
                            ).unwrap();
                        }
                    }
                    if *underline && row.width > 0. {
                        let y = origin[1] + row.baseline + size * 0.12;
                        line(
                            &mut body,
                            [origin[0], y, origin[0] + row.width, y],
                            size * 0.06,
                            &paint(*color, "stroke"),
                        );
                    }
                }
                body.push_str("</g>");
            }
        }
        if defs.len() + body.len() > MAX_BYTES {
            return Err(limit("svg_document"));
        }
    }
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="{} {} {} {}"><defs>"#,
        page.x, page.y, page.width, page.height,
    );
    svg.push_str(&defs);
    svg.push_str("</defs>");
    svg.push_str(&body);
    svg.push_str("</svg>");
    if svg.len() > MAX_BYTES {
        return Err(limit("svg_document"));
    }
    Ok(svg.into_bytes())
}
