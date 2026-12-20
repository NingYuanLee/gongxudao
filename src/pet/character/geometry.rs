//! SVG paths shared by the ink renderer and the authored curve sampling code.
use svgtypes::{SimplePathSegment as Seg, SimplifyingPathParser};
use tiny_skia::{Path, PathBuilder};

// Keep the original f64 coordinates. QuickJS otherwise allocates one small array
// per sample for every pose even when the track needs only the part's box.
pub(super) fn place<'js>(
    ctx: rquickjs::Ctx<'js>,
    ring: rquickjs::TypedArray<'js, f64>,
    matrix: Vec<f64>,
) -> rquickjs::Result<rquickjs::TypedArray<'js, f64>> {
    let &[a, b, c, d, e, f] = matrix.as_slice() else {
        return Err(rquickjs::Error::new_from_js("transform", "matrix"));
    };
    let raw: &[f64] = ring.as_ref();
    let (points, rest) = raw.as_chunks::<4>();
    if points.is_empty() || !rest.is_empty() {
        return Err(rquickjs::Error::new_from_js("short contour", "part"));
    }
    let width = (a * d - b * c).abs().sqrt();
    let (mut l, mut t, mut r, mut bottom) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    let mut out = Vec::with_capacity(raw.len() + 4);
    for &[u, v, w, inset] in points {
        let x = a * u + c * v + e;
        let y = b * u + d * v + f;
        l = l.min(x);
        t = t.min(y);
        r = r.max(x);
        bottom = bottom.max(y);
        out.extend([x, y, width * w, width * inset]);
    }
    out.extend([l, t, r, bottom]);
    rquickjs::TypedArray::new(ctx, out)
}

/// Same border test as the viewer. No per-vertex allocations in the wag loop.
pub(super) fn outside(ring: rquickjs::TypedArray<f64>, matrix: Vec<f64>, bounds: Vec<f64>) -> bool {
    let (&[a, b, c, d, e, f], &[l, t, r, bottom]) = (matrix.as_slice(), bounds.as_slice()) else {
        return true;
    };
    let raw: &[f64] = ring.as_ref();
    raw.as_chunks::<4>().0.iter().any(|&[x, y, _, _]| {
        let u = a * x + c * y + e;
        let v = b * x + d * y + f;
        u < l || u > r || v < t || v > bottom
    })
}

pub(super) fn path(d: &str) -> Option<Path> {
    let mut p = PathBuilder::new();
    for cmd in SimplifyingPathParser::from(d) {
        match cmd.ok()? {
            Seg::MoveTo { x, y } => p.move_to(x as f32, y as f32),
            Seg::LineTo { x, y } => p.line_to(x as f32, y as f32),
            Seg::CurveTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => p.cubic_to(
                x1 as f32, y1 as f32, x2 as f32, y2 as f32, x as f32, y as f32,
            ),
            Seg::Quadratic { x1, y1, x, y } => p.quad_to(x1 as f32, y1 as f32, x as f32, y as f32),
            Seg::ClosePath => p.close(),
        }
    }
    p.finish()
}

/// Multi-command beziers and elliptical arcs are normalized once when constructing a track.
pub(super) fn curve(d: String) -> String {
    let mut result = Vec::new();
    let mut start = [0., 0.];
    let mut p = start;
    for cmd in SimplifyingPathParser::from(d.as_str()).flatten() {
        match cmd {
            Seg::MoveTo { x, y } => {
                start = [x, y];
                p = start;
            }
            Seg::LineTo { x, y } => p = [x, y],
            Seg::ClosePath => p = start,
            Seg::CurveTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                for i in 1..64 {
                    let t = f64::from(i) / 64.;
                    let u = 1. - t;
                    let f = |a, b, c, d| {
                        u * u * u * a + 3. * t * u * u * b + 3. * t * t * u * c + t * t * t * d
                    };
                    result.push([f(p[0], x1, x2, x), f(p[1], y1, y2, y)]);
                }
                p = [x, y];
            }
            Seg::Quadratic { x1, y1, x, y } => {
                for i in 1..48 {
                    let t = f64::from(i) / 48.;
                    let u = 1. - t;
                    let f = |a, b, c| u * u * a + 2. * t * u * b + t * t * c;
                    result.push([f(p[0], x1, x), f(p[1], y1, y)]);
                }
                p = [x, y];
            }
        }
        result.push(p);
    }
    serde_json::to_string(&result).unwrap()
}

/// Batched version of flex() in motion-feeling-rig.js. Keep absolute Bézier
/// controls and the viewer's two-decimal rounding, including negative ties.
pub(super) fn bend(d: String, arc: Vec<f64>) -> rquickjs::Result<String> {
    use std::fmt::Write;
    use svgtypes::PathSegment as Part;

    let &[length, span, angle, width, radius] = arc.as_slice() else {
        return Err(rquickjs::Error::new_from_js("flex", "arm arc"));
    };
    let project = |x: f64, y: f64| {
        let u = (y / span).clamp(0., 1.);
        let (s, c) = (angle * u).sin_cos();
        let beyond = y - u * span;
        let w = x * (1. + (width - 1.) * (u * u * (3. - 2. * u)));
        let along = if radius != 0. { s * radius } else { length * u };
        let round = |v: f64| {
            let v = v * 100.;
            let f = v.floor();
            (f + f64::from(v - f >= 0.5)) / 100.
        };
        (
            round(radius * (c - 1.) + w * c - beyond * s),
            round(along + w * s + beyond * c),
        )
    };
    let mut out = String::with_capacity(d.len() * 2);
    let mut segment = |cmd: char, controls: &[(f64, f64)]| {
        out.push(cmd);
        for &(x, y) in controls {
            let (u, v) = project(x, y);
            write!(out, "{u} {v} ").unwrap();
        }
    };
    for part in svgtypes::PathParser::from(d.as_str()) {
        match part {
            Ok(Part::MoveTo { abs: true, x, y }) => segment('M', &[(x, y)]),
            Ok(Part::LineTo { abs: true, x, y }) => segment('L', &[(x, y)]),
            Ok(Part::CurveTo {
                abs: true,
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            }) => segment('C', &[(x1, y1), (x2, y2), (x, y)]),
            Ok(Part::Quadratic {
                abs: true,
                x1,
                y1,
                x,
                y,
            }) => segment('Q', &[(x1, y1), (x, y)]),
            Ok(Part::ClosePath { .. }) => segment('Z', &[]),
            _ => return Err(rquickjs::Error::new_from_js("arm path", "absolute MLQCZ")),
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    Ok(out)
}
