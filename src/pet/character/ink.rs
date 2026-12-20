//! Numeric kernels for motion-shapes.js. Keep arc-length correspondence, pen offsets and contact locks.
use rquickjs::TypedArray;
use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;
use tiny_skia::{Path, PathBuilder};
type Point = [f64; 4];

fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}
fn tangent(r: &[Point], i: usize) -> (f64, f64) {
    let a = r[(i + r.len() - 1) % r.len()];
    let b = r[(i + 1) % r.len()];
    let len = distance(a, b).sqrt();
    if len == 0. {
        (0., 0.)
    } else {
        ((b[0] - a[0]) / len, (b[1] - a[1]) / len)
    }
}

fn uniform(flat: &[f64], n: usize) -> Vec<Point> {
    let mut r: Vec<Point> = flat.as_chunks::<4>().0.to_vec();
    let area: f64 = (0..r.len())
        .map(|i| {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    if area < 0. {
        r.reverse()
    }
    r.push(r[0]);
    let mut levels = vec![0.];
    for win in r.windows(2) {
        levels.push(levels.last().unwrap() + distance(win[0], win[1]).sqrt());
    }
    let mut k = 0;
    (0..n)
        .map(|j| {
            let d = levels.last().unwrap() * j as f64 / n as f64;
            while k + 2 < levels.len() && levels[k + 1] < d {
                k += 1
            }
            let len = levels[k + 1] - levels[k];
            let t = if len > 0. { (d - levels[k]) / len } else { 0. };
            std::array::from_fn(|i| lerp(r[k][i], r[k + 1][i], t))
        })
        .collect()
}

/// Resample two contours, find their shared starting point, then match local curvature.
/// Return both directions together to keep the correspondence identical when reversing.
pub(super) fn links<'js>(
    ctx: rquickjs::Ctx<'js>,
    first: TypedArray<'js, f64>,
    second: TypedArray<'js, f64>,
    tip: bool,
) -> rquickjs::Result<TypedArray<'js, f64>> {
    let (one, two): (&[f64], &[f64]) = (first.as_ref(), second.as_ref());
    if one.len() < 8 || two.len() < 8 {
        return Err(rquickjs::Error::new_from_js("short contour", "pen"));
    }
    let n = (one.len().max(two.len()) / 4).clamp(100, 336);
    let mut left = uniform(one, n);
    let mut right = uniform(two, n);
    let (a, b) = (left.as_mut_slice(), right.as_mut_slice());
    let top = |r: &[Point]| (1..n).fold(0, |p, i| if r[i][1] < r[p][1] { i } else { p });
    let (s, t) = if tip {
        (top(a), top(b))
    } else {
        let mut best = f64::INFINITY;
        let mut shift = 0;
        for i in 0..n {
            let score: f64 = (0..n)
                .step_by(3)
                .map(|k| distance(a[k], b[(k + i) % n]))
                .sum();
            if score < best {
                shift = i;
                best = score;
            }
        }
        (0, shift)
    };
    a.rotate_left(s);
    b.rotate_left(t);
    let u: Vec<_> = (0..n).map(|i| tangent(a, i)).collect();
    let v: Vec<_> = (0..n).map(|i| tangent(b, i)).collect();
    let w = n + 1;
    let band = (n as f64 * 0.092).ceil() as usize;
    let mut cost = vec![f64::INFINITY; w * w];
    let mut step = vec![0u8; w * w];
    cost[0] = 0.;
    for i in 1..=n {
        for j in 1.max(i.saturating_sub(band))..=n.min(i + band) {
            let d = i * w + j;
            let (x, y) = u[i - 1];
            let (h, k) = v[j - 1];
            let (p, q) = (a[i - 1], b[j - 1]);
            let e =
                distance(p, q) + 0.016 * (1. - (x * h + y * k)) + 0.00022 * (p[2] - q[2]).powi(2);
            cost[d] = cost[d - w - 1] + e;
            if i > 1 {
                let other = cost[d - 2 * w - 1] + 1.5 * e + 0.0013;
                if other < cost[d] {
                    cost[d] = other;
                    step[d] = 1;
                }
            }
            if j > 1 {
                let other = cost[d - w - 2] + 1.5 * e + 0.0013;
                if other < cost[d] {
                    cost[d] = other;
                    step[d] = 2;
                }
            }
        }
    }
    let mut matches = Vec::with_capacity(n);
    let mid = |p: Point, q: Point| std::array::from_fn(|i| lerp(p[i], q[i], 0.5));
    let (mut i, mut j) = (n, n);
    while i != 0 && j != 0 {
        let dir = step[i * w + j];
        matches.push((a[i - 1], b[j - 1]));
        if dir == 1 {
            matches.push((a[i - 2], mid(b[j - 1], b[(n + j - 2) % n])))
        }
        if dir == 2 {
            matches.push((mid(a[i - 1], a[(n + i - 2) % n]), b[j - 2]))
        }
        i -= if dir == 1 { 2 } else { 1 };
        j -= if dir == 2 { 2 } else { 1 };
    }
    let mut out = Vec::with_capacity(16 * matches.len());
    for &(x, y) in matches.iter().rev() {
        out.extend(x);
        out.extend(y);
    }
    for &(x, y) in matches.iter().rev() {
        out.extend(y);
        out.extend(x);
    }
    TypedArray::new(ctx, out)
}
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
/// Each frame owns its outlines until the paint worker has finished. Send small references
/// through the script instead of printing and reparsing thousands of points as SVG path data.
#[derive(Default, Clone)]
pub(super) struct Pen(Rc<RefCell<Outlines>>);

#[derive(Default)]
pub(super) struct Outlines {
    start: usize,
    curves: Vec<Path>,
}
impl Outlines {
    pub fn path(&self, d: &str) -> Option<Cow<'_, Path>> {
        let mut keys = d.strip_prefix('@')?.split('@');
        let get = |k: &str| {
            self.curves
                .get(k.parse::<usize>().ok()?.checked_sub(self.start)?)
        };
        let first = get(keys.next()?)?;
        let Some(second) = keys.next() else {
            return Some(Cow::Borrowed(first));
        };
        let mut p = PathBuilder::new();
        p.push_path(first);
        p.push_path(get(second)?);
        for key in keys {
            p.push_path(get(key)?)
        }
        p.finish().map(Cow::Owned)
    }
}
impl Pen {
    pub fn take(&self) -> Outlines {
        let mut queue = self.0.borrow_mut();
        let start = queue.start + queue.curves.len();
        std::mem::replace(
            &mut *queue,
            Outlines {
                start,
                curves: Vec::new(),
            },
        )
    }
    fn keep(&self, path: PathBuilder) -> String {
        let Some(curve) = path.finish() else {
            return String::new();
        };
        let mut queue = self.0.borrow_mut();
        let key = queue.start + queue.curves.len();
        queue.curves.push(curve);
        format!("@{key}")
    }
    pub fn marking(&self, a: TypedArray<f64>, b: TypedArray<f64>, args: Vec<f64>) -> String {
        let &[t, x, y, w, h] = args.as_slice() else {
            return String::new();
        };
        let a: &[f64] = a.as_ref();
        let b: &[f64] = b.as_ref();
        let mut p = PathBuilder::new();
        for (i, (l, r)) in a
            .as_chunks::<2>()
            .0
            .iter()
            .zip(b.as_chunks::<2>().0)
            .enumerate()
        {
            vertex(
                &mut p,
                i,
                x + w * lerp(l[0], r[0], t),
                y + h * lerp(l[1], r[1], t),
            );
        }
        p.close();
        self.keep(p)
    }

    /// Generate one contour for the fill and two opposite windings for the variable width stroke.
    pub fn ink(&self, pairs: TypedArray<f64>, args: Vec<f64>) -> Vec<String> {
        let &[t, x, y, w, h, plant, ax, ay, aw, ah, bx, by, bw, bh] = args.as_slice() else {
            return vec![];
        };
        let src: &[f64] = pairs.as_ref();
        let n = src.len() / 8;
        let mut ring = Vec::with_capacity(n);
        for p in src.as_chunks::<8>().0 {
            let delta = |i: usize| lerp(p[i], p[i + 4], t);
            let v = delta(1);
            let mut a = [x + w * delta(0), y + h * v, 0.5 * delta(2), delta(3)];
            if plant >= 0. {
                let u = ((v + 0.27) / 0.46).clamp(0., 1.);
                let hold = u * u * (3. - 2. * u);
                a[0] = lerp(a[0], lerp(ax + aw * p[0], bx + bw * p[4], plant), hold);
                a[1] = lerp(a[1], lerp(ay + ah * p[1], by + bh * p[5], plant), hold);
                a[2] = lerp(a[2], lerp(p[2], p[6], plant) * 0.5, hold);
                a[3] = lerp(a[3], lerp(p[3], p[7], plant), hold);
            }
            ring.push(a);
        }
        let mut inner = Vec::with_capacity(n);
        let mut outer = PathBuilder::new();
        let mut rim = PathBuilder::new();
        let mut tips = Vec::new();
        for (i, &[x, y, w, offset]) in ring.iter().enumerate() {
            let (dx, dy) = tangent(&ring, i);
            let shift = offset.max(-w).min(w);
            let inside = w + shift;
            let outside = w - shift;
            inner.push((x - dy * inside, y + dx * inside));
            vertex(&mut rim, i, x, y);
            vertex(&mut outer, i, x + dy * outside, y - dx * outside);
            let prev = ring[(i + n - 1) % n];
            let next = ring[(i + 1) % n];
            let angle = (x - prev[0]) * (next[0] - x) + (y - prev[1]) * (next[1] - y);
            if w > 0.28
                && angle < 0.8 * distance(prev, ring[i]).sqrt() * distance(ring[i], next).sqrt()
            {
                tips.push(((x - dy * shift) as f32, (y + dx * shift) as f32, w as f32));
            }
        }
        rim.close();
        outer.close();
        let mut inside = PathBuilder::new();
        for (i, (x, y)) in inner.into_iter().rev().enumerate() {
            vertex(&mut inside, i, x, y);
            vertex(&mut outer, i, x, y);
        }
        inside.close();
        outer.close();
        for (x, y, r) in tips {
            outer.push_circle(x, y, r);
        }
        vec![self.keep(rim), self.keep(inside), self.keep(outer)]
    }
}

fn vertex(path: &mut PathBuilder, i: usize, x: f64, y: f64) {
    if i == 0 {
        path.move_to(x as f32, y as f32)
    } else {
        path.line_to(x as f32, y as f32)
    }
}
