//! 用菜单的实际矢量笔触生成分组 SVG。画板、文字和图标可分别编辑。
use super::{scenes, Item, GROUPS};
use crate::icons::scene;
use std::fmt::Write;
use tiny_skia::PathSegment;

fn outline(p: &tiny_skia::Path) -> String {
    let mut d = String::new();
    for s in p.segments() {
        match s {
            PathSegment::MoveTo(a) => write!(d, "M{} {}", a.x, a.y),
            PathSegment::LineTo(a) => write!(d, "L{} {}", a.x, a.y),
            PathSegment::QuadTo(a, b) => write!(d, "Q{} {} {} {}", a.x, a.y, b.x, b.y),
            PathSegment::CubicTo(a, b, c) => {
                write!(d, "C{} {} {} {} {} {}", a.x, a.y, b.x, b.y, c.x, c.y)
            }
            PathSegment::Close => write!(d, "Z"),
        }
        .unwrap();
    }
    d
}

fn icon(out: &mut String, item: Item, x: i32, y: i32, size: f32) {
    let name = match item {
        Item::Group(i) => GROUPS[i].0,
        _ => item.label(None),
    };
    let key = item.key();
    writeln!(out,r#"<g id="icon-{key}" inkscape:label="{name}" inkscape:groupmode="layer" transform="translate({x} {y})"><title>{name}</title>"#).unwrap();
    let dx = -16. * size;
    writeln!(
        out,
        r#"<g id="art-{key}" inkscape:label="图形" transform="translate({dx} {dx}) scale({size})">"#
    )
    .unwrap();
    let mut parts = 0;
    scene::paths(key, |p, fill, line, width| {
        parts += 1;
        let color = fill.map_or_else(|| "none".to_string(), |c| format!("#{c:06x}"));
        let d = outline(p);
        let edge = if width > 0. {
            format!(r##" stroke="#{line:06x}" stroke-width="{width}""##)
        } else {
            String::new()
        };
        writeln!(
            out,
            r#"<path id="{key}-{parts}" fill="{color}"{edge} d="{d}"/>"#
        )
        .unwrap();
    });
    assert!(parts > 1, "missing or placeholder icon for {key}");
    let (tx, ty, align) = if matches!(item, Item::Follow | Item::Chat) {
        (25, 7, "start")
    } else {
        (0, 64, "middle")
    };
    writeln!(out,r#"</g><text id="label-{key}" inkscape:label="名称" x="{tx}" y="{ty}" text-anchor="{align}">{name}</text></g>"#).unwrap();
}

#[test]
fn scene_menu_svg_sheet() {
    let mut out = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" viewBox="0 0 1280 885" width="1280" height="885" font-family="Microsoft YaHei UI, Microsoft YaHei, sans-serif" font-size="20" font-weight="600" fill="#154745" stroke-linecap="round" stroke-linejoin="round">
<title>序仔 · 情景演绎</title>
<g id="paper" inkscape:groupmode="layer" inkscape:label="画板">
<rect width="1280" height="885" fill="#fffbf0"/>
<path d="M40 93H1240M40 246H1240M40 399H1240M40 552H1240M40 705H1240" stroke="#dddfcc" stroke-width="2"/>
<path d="M42 71Q83 65 164 70" stroke="#ffcd69" stroke-width="9"/>
<text x="40" y="64" font-size="34" font-weight="700">序仔 · 情景演绎</text>
</g>
"##,
    );
    icon(&mut out, Item::Chat, 977, 50, 1.15);
    icon(&mut out, Item::Follow, 1126, 50, 1.08);
    let colors = ["ffefbd", "caf1d9", "dbeefa", "ffdfcc", "ffdeeb"];
    for (i, &(name, _, key)) in GROUPS.iter().enumerate() {
        let y = 153 + 153 * i as i32;
        let color = colors[i];
        writeln!(
            out,
            r##"<g id="group-{key}" inkscape:label="{name}" inkscape:groupmode="layer">
<rect x="32" y="{}" width="162" height="132" rx="30" fill="#{color}"/>"##,
            y - 50
        )
        .unwrap();
        icon(&mut out, Item::Group(i), 113, y, 2.1);
        for (j, item) in scenes(i).enumerate() {
            icon(&mut out, item, 264 + 132 * j as i32, y, 2.);
        }
        out.push_str("</g>\n");
    }
    out.push_str("</svg>\n");
    let doc = roxmltree::Document::parse(&out).unwrap();
    let ids = doc
        .descendants()
        .filter_map(|n| n.attribute("id"))
        .filter(|id| id.starts_with("icon-"))
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(ids.len(), 2 + GROUPS.len() * 9);
    if let Some(dir) = std::env::var_os("GONGXUDAO_ART_CHECK") {
        std::fs::write(std::path::Path::new(&dir).join("scene-icons.svg"), out).unwrap();
    }
}
