//! SVG geometry, local gradients and inherited paint used by the desktop character.
use roxmltree::Node;
use std::borrow::Cow;
use tiny_skia::*;

pub(super) fn attr(node: Node, key: &str, default: f32) -> f32 {
    node.attribute(key)
        .and_then(|v| {
            if let Some(percent) = v.strip_suffix('%') {
                percent.parse::<f32>().ok().map(|x| x * 0.01)
            } else {
                v.parse().ok()
            }
        })
        .unwrap_or(default)
}

pub(super) fn transform(node: Node) -> Transform {
    let Some(s) = node.attribute("transform") else {
        return Transform::identity();
    };
    let t = s.parse::<svgtypes::Transform>().unwrap_or_default();
    Transform::from_row(
        t.a as f32, t.b as f32, t.c as f32, t.d as f32, t.e as f32, t.f as f32,
    )
}

fn rect_path(rect: Rect, rx: f32, ry: f32) -> Path {
    if rx <= 0. || ry <= 0. {
        return PathBuilder::from_rect(rect);
    }
    let (x, y, r, b) = (rect.x(), rect.y(), rect.right(), rect.bottom());
    let (a, h) = (rx.min(rect.width() / 2.), ry.min(rect.height() / 2.));
    let (u, v) = (a * 0.44771525, h * 0.44771525);
    let mut path = PathBuilder::new();
    path.move_to(x + a, y);
    path.line_to(r - a, y);
    path.cubic_to(r - u, y, r, y + v, r, y + h);
    path.line_to(r, b - h);
    path.cubic_to(r, b - v, r - u, b, r - a, b);
    path.line_to(x + a, b);
    path.cubic_to(x + u, b, x, b - v, x, b - h);
    path.line_to(x, y + h);
    path.cubic_to(x, y + v, x + u, y, x + a, y);
    path.close();
    path.finish()
        .unwrap_or_else(|| PathBuilder::from_rect(rect))
}

// A moving part frequently changes only its transform. Reuse the path itself
// across successive frames, without storing any paint, transform or clip state.
// One-shot watercolor definitions and native @ references bypass this cache.
#[derive(Default)]
pub(super) struct Literals(std::collections::HashMap<Box<str>, (Path, bool)>);
impl Literals {
    pub fn start(&mut self) {
        self.0.retain(|_, (_, used)| std::mem::take(used));
    }
    fn parse(&mut self, d: &str) -> Option<Cow<'_, Path>> {
        if !(36..=4096).contains(&d.len()) {
            return super::geometry::path(d).map(Cow::Owned);
        }
        if !self.0.contains_key(d) {
            let path = super::geometry::path(d)?;
            if self.0.len() >= 64 {
                return Some(Cow::Owned(path));
            }
            self.0.insert(d.into(), (path, true));
        }
        let (path, used) = self.0.get_mut(d)?;
        *used = true;
        Some(Cow::Borrowed(path))
    }
}

pub(super) fn shape<'s>(
    n: Node,
    paths: &'s super::ink::Outlines,
    live: &roxmltree::Document,
    cache: &'s mut Literals,
) -> Option<Cow<'s, Path>> {
    if n.tag_name().name() == "path" {
        let data = n.attribute("d")?;
        if data.starts_with('@') {
            let path = paths.path(data);
            debug_assert!(path.is_some(), "missing outline {data}");
            return path;
        }
        if std::ptr::eq(n.document(), live) {
            return cache.parse(data);
        }
        return super::geometry::path(data).map(Cow::Owned);
    }
    primitive(n).map(Cow::Owned)
}

fn primitive(n: Node) -> Option<Path> {
    let num = |k| attr(n, k, 0.);
    match n.tag_name().name() {
        "rect" => {
            let r = Rect::from_xywh(num("x"), num("y"), num("width"), num("height"))?;
            Some(rect_path(
                r,
                attr(n, "rx", num("ry")),
                attr(n, "ry", num("rx")),
            ))
        }
        "circle" => PathBuilder::from_circle(num("cx"), num("cy"), num("r")),
        "ellipse" => {
            let (x, y) = (num("rx"), num("ry"));
            PathBuilder::from_oval(Rect::from_xywh(
                num("cx") - x,
                num("cy") - y,
                2. * x,
                2. * y,
            )?)
        }
        "line" => {
            let mut p = PathBuilder::new();
            p.move_to(num("x1"), num("y1"));
            p.line_to(num("x2"), num("y2"));
            p.finish()
        }
        _ => None,
    }
}

fn color(s: &str, opacity: f32) -> Option<Color> {
    let c = s.parse::<svgtypes::Color>().ok()?;
    Some(Color::from_rgba8(
        c.red,
        c.green,
        c.blue,
        (opacity * c.alpha as f32).round() as u8,
    ))
}

fn gradient(el: Node, path: &Path) -> Option<Shader<'static>> {
    let unit = if el.attribute("gradientUnits") == Some("userSpaceOnUse") {
        Transform::identity()
    } else {
        Transform::from_bbox(path.compute_tight_bounds()?.to_non_zero_rect()?)
    };
    let stops: Vec<_> = el
        .children()
        .filter(|s| s.has_tag_name("stop"))
        .filter_map(|s| {
            Some(GradientStop::new(
                attr(s, "offset", 0.),
                color(s.attribute("stop-color")?, attr(s, "stop-opacity", 1.))?,
            ))
        })
        .collect();
    let v = |x, y, a, b| Point::from_xy(attr(el, x, a), attr(el, y, b));
    if el.has_tag_name("linearGradient") {
        LinearGradient::new(
            v("x1", "y1", 0., 0.),
            v("x2", "y2", 1., 0.),
            stops,
            SpreadMode::Pad,
            unit,
        )
    } else {
        let center = v("cx", "cy", 0.5, 0.5);
        RadialGradient::new(
            v("fx", "fy", center.x, center.y),
            center,
            attr(el, "r", 0.5),
            stops,
            SpreadMode::Pad,
            unit,
        )
    }
}
pub(super) fn reference(s: &str) -> Option<&str> {
    s.strip_prefix("url(#")?.strip_suffix(')')
}

#[derive(Clone, Copy)]
pub(super) struct Style<'a> {
    fill: &'a str,
    stroke: &'a str,
    thickness: f32,
    cap: LineCap,
    join: LineJoin,
}
impl Default for Style<'_> {
    fn default() -> Self {
        Self {
            fill: "#000000",
            stroke: "none",
            thickness: 1.,
            cap: LineCap::Round,
            join: LineJoin::Round,
        }
    }
}
impl<'a> Style<'a> {
    pub fn inherit(self, n: Node<'a, 'a>) -> Self {
        Self {
            fill: n.attribute("fill").unwrap_or(self.fill),
            stroke: n.attribute("stroke").unwrap_or(self.stroke),
            thickness: attr(n, "stroke-width", self.thickness),
            cap: match n.attribute("stroke-linecap") {
                Some("butt") => LineCap::Butt,
                Some("square") => LineCap::Square,
                Some("round") => LineCap::Round,
                _ => self.cap,
            },
            join: match n.attribute("stroke-linejoin") {
                Some("miter") => LineJoin::Miter,
                Some("bevel") => LineJoin::Bevel,
                Some("round") => LineJoin::Round,
                _ => self.join,
            },
        }
    }
    pub fn draw<'b>(
        self,
        pix: &mut Pixmap,
        n: Node,
        ts: Transform,
        alpha: f32,
        path: &Path,
        lookup: impl Fn(&str) -> Option<Node<'b, 'b>>,
    ) -> Option<Rect> {
        let bounds = || {
            path.bounds()
                .outset(self.thickness, self.thickness)?
                .transform(ts)
        };
        let paint = |s: &str, k: &str| -> Option<Paint<'static>> {
            if s == "none" {
                return None;
            }
            let mut shader = if let Some(id) = reference(s) {
                gradient(lookup(id)?, path)?
            } else {
                Shader::SolidColor(color(s, 1.)?)
            };
            shader.apply_opacity((alpha * attr(n, k, 1.)).clamp(0., 1.));
            Some(Paint {
                shader,
                ..Default::default()
            })
        };
        if let Some(ink) = paint(self.fill, "fill-opacity") {
            let rule = if n.attribute("fill-rule") == Some("evenodd") {
                FillRule::EvenOdd
            } else {
                FillRule::Winding
            };
            pix.fill_path(path, &ink, rule, ts, None);
        }
        if self.thickness <= 0. {
            return bounds();
        }
        if let Some(ink) = paint(self.stroke, "stroke-opacity") {
            let dash = n.attribute("stroke-dasharray").and_then(|pattern| {
                let lengths = pattern
                    .split([' ', ','])
                    .filter_map(|x| x.parse().ok())
                    .collect();
                StrokeDash::new(lengths, attr(n, "stroke-dashoffset", 0.))
            });
            let stroke = Stroke {
                width: self.thickness,
                line_cap: self.cap,
                line_join: self.join,
                dash,
                ..Default::default()
            };
            pix.stroke_path(path, &ink, &stroke, ts, None);
        }
        bounds()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_paths_expire_and_distinct_paths_have_a_fixed_limit() {
        let mut cache = Literals::default();
        let line = "M1 3 C 60 72 91 54 81 42 L 8 32 54 45 98 37 Z";
        assert!(matches!(cache.parse(line), Some(Cow::Borrowed(_))));
        for x in 0..100 {
            let d = format!("{line} M{x} 9 L 2 32");
            assert!(cache.parse(&d).is_some());
        }
        assert_eq!(cache.0.len(), 64);
        cache.start();
        assert!(matches!(cache.parse(line), Some(Cow::Borrowed(_))));
        cache.start();
        assert_eq!(cache.0.len(), 1);
        cache.start();
        assert!(cache.0.is_empty());
    }
}
