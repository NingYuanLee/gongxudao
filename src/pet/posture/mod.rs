//! 姿态合成：把头部、身体、眼睛与四肢的部件图按动画通道拼成一帧。
use crate::pet::animation::{RigPose, STEP};
use crate::pet::atlas::PackedAtlas;
use std::io::Cursor;
const TILE: usize = 192;
const STRIDE: usize = TILE * 4;
/// 钻入胶囊只露头时的固定世界视口：左上角与边长（192 世界坐标），对应 44 DIP 头部窗口。
const HEAD_VIEW_X: f32 = 17.5;
const HEAD_VIEW_Y: f32 = -10.;
const HEAD_VIEW_SIZE: f32 = 160.;
#[derive(Clone, Copy)]
struct EyeTexel {
    pixel: usize,
    u: f32,
    v: f32,   // Relative to the iris center and half the socket extent.
    row: f32, // Relative to the local, sloping eyelid at this x.
    white: f32,
    cover: f32, // Includes the ink rim when the eye is closed.
    inner_sign: f32,
}

struct Painting {
    bounds: Bounds,
    base: Vec<u8>,
    painted: Vec<u8>,
    eyes: std::sync::Arc<[EyeTexel]>,
    appearance: Option<(usize, i32, i32, i32)>,
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0., 1.)
}

impl Painting {
    fn from_tile(id: usize, atlas: &[u8], mask: &[u8]) -> Result<Self, String> {
        let mut base = vec![0; TILE * TILE * 4];
        let mut eye_mask = vec![0; TILE * TILE];
        for y in 0..TILE {
            let i = (id / 4 * TILE + y) * STRIDE + id % 4 * TILE;
            base[y * TILE * 4..(y + 1) * TILE * 4].copy_from_slice(&atlas[i * 4..(i + TILE) * 4]);
            eye_mask[y * TILE..(y + 1) * TILE].copy_from_slice(&mask[i..i + TILE]);
        }
        Self::from_pixels(id, base, eye_mask)
    }

    fn from_pixels(id: usize, base: Vec<u8>, eye_mask: Vec<u8>) -> Result<Self, String> {
        let range = |x: usize| {
            let mut ys = (0..TILE).filter(|&y| eye_mask[y * TILE + x] > 95);
            let top = ys.next()?;
            Some((top, ys.next_back().unwrap_or(top)))
        };
        let ranges: Vec<_> = (0..TILE).map(range).collect();
        let range = |x: usize| ranges[x];
        let mut eyes = Vec::new();
        let mut x = 0;
        while x < TILE {
            if range(x).is_none() {
                x += 1;
                continue;
            }
            let l = x;
            while x < TILE && range(x).is_some() {
                x += 1;
            }
            let r = x - 1;
            if r - l < 2 {
                continue;
            }
            let top = (l..=r).filter_map(range).map(|v| v.0).min().unwrap();
            let bottom = (l..=r).filter_map(range).map(|v| v.1).max().unwrap();
            let rx = (r - l + 1) as f32 * 0.5;
            let ry = (bottom - top + 1) as f32 * 0.5;
            let (cx, cy) = ((l + r) as f32 * 0.5, (top + bottom) as f32 * 0.5);
            let inner_sign = if eyes.is_empty() { 1. } else { -1. };
            for xx in l.saturating_sub(3)..=(r + 3).min(TILE - 1) {
                let (yt, yb) = range(xx.clamp(l, r)).unwrap();
                for yy in top.saturating_sub(4)..=(bottom + 7).min(TILE - 1) {
                    let pixel = yy * TILE + xx;
                    let white = eye_mask[pixel] as f32 / 255.;
                    let mut cover = white;
                    // Extend over the painted socket rim for expressive closed lids.
                    for j in yy.saturating_sub(3)..=(yy + 3).min(TILE - 1) {
                        for i in xx.saturating_sub(3)..=(xx + 3).min(TILE - 1) {
                            let distance =
                                ((xx.abs_diff(i).pow(2) + yy.abs_diff(j).pow(2)) as f32).sqrt();
                            cover = cover.max(
                                eye_mask[j * TILE + i] as f32 / 255.
                                    * (3.2 - distance).clamp(0., 1.),
                            );
                        }
                    }
                    eyes.push(EyeTexel {
                        pixel,
                        u: (xx as f32 - cx) / rx,
                        v: (yy as f32 - cy) / ry,
                        row: (yy as f32 - (yt + yb) as f32 * 0.5) / ry,
                        white,
                        cover,
                        inner_sign,
                    });
                }
            }
        }
        if eyes.is_empty() && !matches!(id, 17 | 20 | 23) {
            return Err(format!("第 {} 个方向缺少眼部图层", id + 1));
        }
        Ok(Self {
            bounds: Bounds::measure(&base),
            painted: base.clone(),
            base,
            eyes: eyes.into(),
            appearance: None,
        })
    }

    fn expression(&mut self, mood: usize, gaze: (f32, f32), blink: f32) {
        let key = (
            mood,
            (gaze.0 * 96.).round() as i32,
            (gaze.1 * 96.).round() as i32,
            (blink * 255.).round() as i32,
        );
        if self.appearance == Some(key) {
            return;
        }
        self.appearance = Some(key);
        for e in self.eyes.iter() {
            let i = e.pixel * 4;
            let mut color = [
                self.base[i] as f32,
                self.base[i + 1] as f32,
                self.base[i + 2] as f32,
            ];
            let mut paint = |rgb: [f32; 3], opacity: f32| {
                for c in 0..3 {
                    color[c] = mix(color[c], rgb[c], opacity);
                }
            };
            let ink = [36., 39., 30.];
            let fur = [209., 234., 248.];
            if matches!(mood, 1 | 4 | 7) {
                paint(fur, e.cover);
                let arc = match mood {
                    4 => -0.42 + 0.85 * e.u * e.u,
                    7 => 0.22 - 0.58 * e.u * e.u,
                    _ => -0.20 + 0.60 * e.u * e.u,
                };
                let lid = (1.25 - (e.row - arc).abs() * 4.2).clamp(0., 1.)
                    * (1.15 - e.u.abs()).clamp(0., 0.25)
                    * 4.;
                paint(ink, lid * e.cover);
                if mood == 7 {
                    let tear = (1. - ((e.u + 0.45 * e.inner_sign) / 0.22).powi(2)).clamp(0., 1.)
                        * ((e.row - arc) * 5.).clamp(0., 1.)
                        * ((1.65 - e.v) * 6.).clamp(0., 1.);
                    paint([216., 178., 105.], tear * 0.88);
                }
            } else {
                let scale = match mood {
                    6 => 0.29,
                    5 => 0.57,
                    _ => 0.72,
                };
                let u = (e.u - 0.48 * gaze.0) / scale;
                let v = (e.v - 0.41 * gaze.1) / scale;
                let r = u * u + v * v;
                let amber = ((v + 0.04) * 1.5).clamp(0., 1.);
                let mut iris = [58. - 14. * amber, 61. + 61. * amber, 30. + 126. * amber];
                if r > 0.78 || u * u * 1.8 + (v + 0.20).powi(2) * 2.4 < 0.65 {
                    iris = ink;
                }
                let glint = ((0.085 - (u + 0.24).powi(2) - (v + 0.39).powi(2) * 1.4) * 16. + 0.5)
                    .clamp(0., 1.);
                for c in 0..3 {
                    iris[c] = mix(iris[c], [226., 249., 255.][c], glint);
                }
                paint(iris, ((1. - r) * 4. + 0.5).clamp(0., 1.) * e.white);
                if mood == 2 || mood == 3 {
                    let lid = if mood == 2 {
                        -0.26 + 0.60 * e.u * e.inner_sign
                    } else {
                        -0.21 - 0.36 * e.u * e.inner_sign
                    };
                    paint(fur, ((lid - e.row) * 6. + 0.5).clamp(0., 1.) * e.cover);
                    paint(
                        ink,
                        (1. - (lid - e.row).abs() * 4.8).clamp(0., 1.) * e.cover,
                    );
                }
            }
            if blink > 0. && !matches!(mood, 1 | 4 | 7) {
                // A soft upper lid closes over the independently painted iris.
                let edge = -1.05 + 2.05 * blink;
                let closure = ((edge - e.row) * 7. + 0.5).clamp(0., 1.) * e.cover;
                let line = (1. - ((e.row - edge) * 16.).abs()).clamp(0., 1.)
                    * ((blink - 0.58) / 0.34).clamp(0., 1.)
                    * e.cover;
                for c in 0..3 {
                    color[c] = mix(color[c], fur[c], closure);
                    color[c] = mix(color[c], ink[c], line);
                }
            }
            for c in 0..3 {
                self.painted[i + c] = color[c].round().min(self.base[i + 3] as f32) as u8;
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Bounds {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}
impl Bounds {
    fn measure(pixels: &[u8]) -> Self {
        let (mut l, mut r, mut t, mut b) = (TILE, 0, TILE, 0);
        for (i, p) in pixels.as_chunks::<4>().0.iter().enumerate() {
            if p[3] > 60 {
                let (x, y) = (i % TILE, i / TILE);
                l = l.min(x);
                t = t.min(y);
                r = r.max(x + 1);
                b = b.max(y + 1);
            }
        }
        Self {
            x: l as f32,
            y: t as f32,
            w: (r - l) as f32,
            h: (b - t) as f32,
        }
    }
}

struct Sprite {
    pixels: Vec<u8>,
    bounds: Bounds,
}
impl Sprite {
    fn at(atlas: &[u8], id: usize) -> Self {
        let mut pixels = Vec::with_capacity(TILE * TILE * 4);
        for y in 0..TILE {
            let i = ((id / 4 * TILE + y) * STRIDE + id % 4 * TILE) * 4;
            pixels.extend_from_slice(&atlas[i..i + TILE * 4]);
        }
        Self {
            bounds: Bounds::measure(&pixels),
            pixels,
        }
    }
}

type Point = (f32, f32);
#[derive(Clone, Copy)]
struct Placement {
    pos: Point,
    pivot: Point,
    w: f32,
    h: f32,
    cos: f32,
    sin: f32,
}
impl Placement {
    fn new(pos: Point, pivot: Point, w: f32, h: f32, angle: f32) -> Self {
        let (sin, cos) = angle.sin_cos();
        Self {
            pos,
            pivot,
            w,
            h,
            cos,
            sin,
        }
    }
    fn joint(self, u: f32, v: f32) -> Point {
        let (x, y) = ((u - self.pivot.0) * self.w, (v - self.pivot.1) * self.h);
        (
            self.pos.0 + x * self.cos - y * self.sin,
            self.pos.1 + x * self.sin + y * self.cos,
        )
    }
}

#[derive(Clone, Copy)]
enum BreathingDetail {
    None,
    Face {
        tuft: f32,
        whiskers: f32,
        nose: f32,
        nose_x: f32,
    },
    Torso {
        breath: f32,
        scarf: f32,
        lean: f32,
    },
}

struct Canvas<'a> {
    output: &'a mut [u8],
    size: usize,
    opacity: f32,
    origin: (f32, f32),
    scale: f32,
}
impl Canvas<'_> {
    fn draw(&mut self, pixels: &[u8], bounds: Bounds, p: Placement, detail: BreathingDetail) {
        #[cfg(test)]
        if model_sheets::skip_draw() {
            return;
        }
        let corners = [
            p.joint(-0.02, -0.02),
            p.joint(1.02, -0.02),
            p.joint(-0.02, 1.02),
            p.joint(1.02, 1.02),
        ];
        let scale = self.scale;
        let (ox, oy) = self.origin;
        let (mut l, mut t, mut r, mut b) = (192f32, 192f32, 0f32, 0f32);
        for (x, y) in corners {
            l = l.min(x);
            r = r.max(x);
            t = t.min(y);
            b = b.max(y);
        }
        let y0 = (((t - oy) * scale).floor().max(0.)) as usize;
        let y1 = ((((b - oy) * scale).ceil().max(0.)) as usize).min(self.size);
        let x0 = (((l - ox) * scale).floor().max(0.)) as usize;
        let x1 = ((((r - ox) * scale).ceil().max(0.)) as usize).min(self.size);
        for y in y0..y1 {
            let yy = oy + (y as f32 + 0.5) / scale - p.pos.1;
            for x in x0..x1 {
                let xx = ox + (x as f32 + 0.5) / scale - p.pos.0;
                let mut local_x = p.pivot.0 + (p.cos * xx + p.sin * yy) / p.w;
                let mut local_y = p.pivot.1 + (-p.sin * xx + p.cos * yy) / p.h;
                let bell = |x: f32, center: f32, radius: f32| {
                    (1. - ((x - center) / radius).powi(2)).max(0.)
                };
                match detail {
                    BreathingDetail::Face {
                        tuft,
                        whiskers,
                        nose,
                        nose_x,
                    } => {
                        let tuft_x = 0.50;
                        let tuft_weight = bell(local_x, tuft_x, 0.24) * bell(local_y, 0.10, 0.20);
                        // The forelock pivots at its root, the same way an ear does.
                        local_x += (local_y - 0.17) * tuft * tuft_weight;
                        local_y -= (local_x - tuft_x) * tuft * tuft_weight * 0.16;

                        let left = bell(local_x, 0.09, 0.25) * bell(local_y, 0.66, 0.30);
                        let right = bell(local_x, 0.91, 0.25) * bell(local_y, 0.66, 0.30);
                        local_x += (right - left) * whiskers * 0.025;
                        local_y += (left + right) * whiskers * 0.008;

                        let nose_weight = bell(local_x, nose_x, 0.115) * bell(local_y, 0.69, 0.14);
                        // Lift and quiver around the nose bridge without scaling its shape.
                        let nx = local_x - nose_x;
                        let ny = local_y - 0.69;
                        local_x = nose_x + nx - ny * nose * nose_weight;
                        local_y = 0.69 + ny + nx * nose * nose_weight * 0.20;
                    }
                    BreathingDetail::Torso {
                        breath,
                        scarf,
                        lean,
                    } => {
                        // Move the upper body very slightly while leaving the
                        // lower legs and both contact points untouched.
                        let upper = ((0.80 - local_y) / 0.60).clamp(0., 1.);
                        local_x -= lean * upper;
                        local_y -= lean.abs() * 0.12 * upper;
                        let left = bell(local_x, 0.055, 0.22) * bell(local_y, 0.11, 0.18);
                        let right = bell(local_x, 0.945, 0.22) * bell(local_y, 0.11, 0.18);
                        // The two scarf ends respond like loose cloth in a light breeze.
                        local_x += (right - left) * scarf * 0.030;
                        local_y += (left + right) * scarf * 0.010;

                        // Only the cream chest tuft expands with breathing.
                        let chest = bell(local_x, 0.52, 0.28) * bell(local_y, 0.47, 0.32);
                        let expansion = 1. - breath * chest * 0.025;
                        local_x = 0.52 + (local_x - 0.52) * expansion;
                        local_y = 0.47 + (local_y - 0.47) * expansion;
                    }
                    BreathingDetail::None => {}
                }
                // 每帧的缓冲边长随图集格子变（解包时四周留 1 像素），不能再用世界的 192 当步长。
                let side = ((pixels.len() / 4) as f64).sqrt().round() as usize;
                let u = bounds.x + local_x * bounds.w - 0.5;
                let v = bounds.y + local_y * bounds.h - 0.5;
                // 上限留到最后一个内容像素再加半个像素：双线性会取到它的右/下邻居，仍然在缓冲内。
                let limit = side as f32 - 1.5;
                if !(0.0..=limit).contains(&u) || !(0.0..=limit).contains(&v) {
                    continue;
                }
                let (ix, iy) = (u as usize, v as usize);
                let src = (iy * side + ix) * 4;
                let (fx, fy) = (u - ix as f32, v - iy as f32);
                let sample = |c: usize| {
                    let a = &pixels[src + c..];
                    let top = mix(a[0] as f32, a[4] as f32, fx);
                    let bottom = mix(a[side * 4] as f32, a[side * 4 + 4] as f32, fx);
                    mix(top, bottom, fy)
                };
                let alpha = sample(3) * self.opacity;
                if alpha < 0.5 {
                    continue;
                }
                let dst = (y * self.size + x) * 4;
                let remaining = 1. - alpha / 255.;
                for c in 0..3 {
                    self.output[dst + c] = (sample(c) * self.opacity
                        + self.output[dst + c] as f32 * remaining)
                        .round() as u8;
                }
                self.output[dst + 3] =
                    (alpha + self.output[dst + 3] as f32 * remaining).round() as u8;
            }
        }
    }
    fn sprite(&mut self, s: &Sprite, p: Placement) {
        self.draw(&s.pixels, s.bounds, p, BreathingDetail::None);
    }
}

// Intermediate cels are stored at the widget's display resolution. Expand
// only the current cel into the layout used by the existing sprite sampler.
const BETWEEN: usize = 30;
// direct-down-body.png is laid out as 24 horizontal edges and 18 stance
// edges, each with 30 in-between cels, followed by 9 headings × 3 poses.
// Keep these values in sync with examples/bake_upper.py.
const DOWN_STATES: usize = 3; // full quadruped, front half crouch, upright
const DOWN_HEADINGS: usize = 9; // left profile → front → right profile
const DOWN_HORIZONTAL_EDGES: usize = DOWN_STATES * (DOWN_HEADINGS - 1);
const DOWN_VERTICAL_EDGE_BASE: usize = DOWN_HORIZONTAL_EDGES;
const DOWN_ENDPOINT_BASE: usize =
    (DOWN_HORIZONTAL_EDGES + DOWN_HEADINGS * (DOWN_STATES - 1)) * BETWEEN;
const DOWN_POSE_COUNT: usize = DOWN_HEADINGS * DOWN_STATES;
const DOWN_ATLAS_ROWS: usize = (DOWN_ENDPOINT_BASE + DOWN_POSE_COUNT).div_ceil(4);

fn unpack_turn(atlas: &PackedAtlas, id: usize, channels: usize) -> Vec<u8> {
    atlas.unpack(id, channels)
}

/// 一帧在解包缓冲里的有效矩形：格子边长由图集决定，inset 按 96 像素格子的写法给（0 或 2），
/// 换算到实际格子。图集从 96 换到 256 时这里自动跟着走，不必逐处改数字。
fn frame_bounds(atlas: &PackedAtlas, inset: f32) -> Bounds {
    let cell = atlas.cell() as f32;
    let margin = inset * cell / 96.;
    Bounds {
        x: 1. + margin,
        y: 1. + margin,
        w: cell - 2. * margin,
        h: cell - 2. * margin,
    }
}

fn between_id(t: crate::pet::animation::Transition) -> Option<usize> {
    let step = (t.progress * (BETWEEN + 1) as f32).round() as usize;
    if (1..=BETWEEN).contains(&step) {
        Some(t.from * BETWEEN + step - 1)
    } else {
        None
    }
}

fn ground_head_proximity(ground: Option<crate::pet::animation::GroundPose>) -> f32 {
    ground.map_or(0., |ground| match ground.edge {
        14 | 15 => 0.,
        0 | 1 | 4 | 12 | 13 => {
            let t = ground.progress.clamp(0., 1.);
            t * t * (3. - 2. * t)
        }
        _ => 1.,
    })
}

fn ground_body_index(ground: crate::pet::animation::GroundPose) -> usize {
    if (14..=15).contains(&ground.edge) {
        12 * BETWEEN
            + 4
            + (ground.edge as usize - 14) * BETWEEN
            + ((ground.progress * (BETWEEN + 1) as f32).round() as usize).clamp(1, BETWEEN)
            - 1
    } else if (12..=13).contains(&ground.edge) {
        10 * BETWEEN
            + 4
            + (ground.edge as usize - 12) * BETWEEN
            + ((ground.progress * (BETWEEN + 1) as f32).round() as usize).clamp(1, BETWEEN)
            - 1
    } else if ground.edge == 2 && ground.progress > 0. && ground.progress < 0.5 {
        8 * BETWEEN
            + 4
            + ((ground.progress * 2. * (BETWEEN + 1) as f32).round() as usize).clamp(1, BETWEEN)
            - 1
    } else if ground.edge == 3 && ground.progress > 0.5 && ground.progress < 1. {
        9 * BETWEEN
            + 4
            + (((ground.progress - 0.5) * 2. * (BETWEEN + 1) as f32).round() as usize)
                .clamp(1, BETWEEN)
            - 1
    } else if ground.edge == 11 {
        8 * BETWEEN + 3
    } else if (8..=10).contains(&ground.edge) {
        5 * BETWEEN
            + 3
            + (ground.edge as usize - 8) * BETWEEN
            + ((ground.progress * (BETWEEN + 1) as f32).round() as usize).clamp(1, BETWEEN)
            - 1
    } else if ground.edge >= 5 {
        5 * BETWEEN + (ground.edge as usize - 5)
    } else {
        ground.edge as usize * BETWEEN
            + ((ground.progress * (BETWEEN + 1) as f32).round() as usize).clamp(1, BETWEEN)
            - 1
    }
}

fn ground_attachment(ground: crate::pet::animation::GroundPose) -> (f32, f32, f32, f32, f32) {
    // Neck and tail anchors in the same 192-unit world as the body atlas.
    let stand = (97.5, 108.6, 116., 161., 1.);
    let side_right = (102.2, 108.6, 75., 161., 0.);
    let side_left = (89.8, 108.6, 117., 161., 1.);
    let down_right = (134., 132., 80., 150., 0.);
    let down_front = (96., 130., 118., 150., 1.);
    let down_left = (58., 132., 112., 150., 1.);
    let (a, b) = match ground.edge {
        0 => (stand, down_front),
        1 => (side_right, down_right),
        2 => (down_right, down_front),
        3 => (down_front, down_left),
        4 => (side_left, down_left),
        5 => (down_right, down_right),
        6 => (down_front, down_front),
        7 => (down_left, down_left),
        8 => (down_front, (96., 133., 118., 150., 1.)),
        9 => ((115., 131., 99., 150., 0.5), (96., 133., 118., 150., 1.)),
        10 => ((96., 133., 118., 150., 1.), (77., 131., 115., 150., 1.)),
        11 => ((96., 133., 118., 150., 1.), (96., 133., 118., 150., 1.)),
        12 => ((118.7, 108.6, 74., 161., 0.), down_right),
        13 => ((73.8, 108.6, 116., 161., 1.), down_left),
        14 => ((87., 108.6, 115., 161., 1.), (73.8, 108.6, 116., 161., 1.)),
        15 => ((107., 108.6, 77.4, 161., 0.), (118.7, 108.6, 74., 161., 0.)),
        _ => (stand, stand),
    };
    let t = ground.progress;
    let smooth = |t: f32| {
        let t = t.clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let (head_x, head_y) = if matches!(ground.edge, 1 | 4 | 12 | 13) {
        // Lead with the neck, then load the forepaws. A single velocity
        // curve per axis keeps the head moving through the weight transfer.
        (
            mix(a.0, b.0, smooth(t)),
            mix(a.1, b.1, smooth((t - 0.08) / 0.92)),
        )
    } else if matches!(ground.edge, 14 | 15) {
        (mix(a.0, b.0, smooth(t)), mix(a.1, b.1, smooth(t)))
    } else {
        (mix(a.0, b.0, t), mix(a.1, b.1, t))
    };
    (
        head_x,
        head_y,
        mix(a.2, b.2, t),
        mix(a.3, b.3, t),
        mix(a.4, b.4, t),
    )
}

pub struct BodyArt {
    megaphone: Sprite,
    tuck_paw: Sprite,
    faces: Vec<Painting>,
    parts: Vec<Sprite>,
    turn_faces: PackedAtlas,
    turn_masks: PackedAtlas,
    center_faces: PackedAtlas,
    center_masks: PackedAtlas,
    turn_bodies: PackedAtlas,
    standing_back: PackedAtlas,
    low_back: PackedAtlas,
    down_bodies: PackedAtlas,
    side_bodies: PackedAtlas,
    grounded_bodies: PackedAtlas,
    face_cache: Option<(usize, Painting)>,
    eye_cache: Vec<Option<(Bounds, std::sync::Arc<[EyeTexel]>)>>,
    body_cache: Option<(usize, Sprite)>,
    front_midpoints: Vec<Painting>,
}
impl BodyArt {
    pub fn load() -> Result<Self, String> {
        let faces = super::load_pixels(
            include_bytes!("../../../assets/calibrated-rig-faces.png"),
            STRIDE as u32,
            (6 * TILE) as u32,
        )?;
        let parts = super::load_pixels(
            include_bytes!("../../../assets/aligned-rig-parts.png"),
            STRIDE as u32,
            (5 * TILE) as u32,
        )?;
        let mut reader = png::Decoder::new(Cursor::new(include_bytes!(
            "../../../assets/calibrated-rig-eyes.png"
        )))
        .read_info()
        .map_err(|e| e.to_string())?;
        let info = reader.info();
        if (info.width, info.height, info.color_type, info.bit_depth)
            != (
                STRIDE as u32,
                (6 * TILE) as u32,
                png::ColorType::Grayscale,
                png::BitDepth::Eight,
            )
        {
            return Err("眼部遮罩图集格式不正确".into());
        }
        let mut mask = vec![0; reader.output_buffer_size()];
        reader.next_frame(&mut mask).map_err(|e| e.to_string())?;
        macro_rules! atlas {
            ($name:literal, $channels:expr, $count:expr) => {{
                // Only tests instantiate the earlier bitmap renderer. Pack each atlas once
                // on first use and leave these PNGs out of normal builds entirely.
                static DATA: std::sync::OnceLock<Result<Vec<u8>, String>> =
                    std::sync::OnceLock::new();
                let data = DATA
                    .get_or_init(|| {
                        super::atlas::pack::pack_png(include_bytes!(concat!(
                            "../../../assets/",
                            $name,
                            ".png"
                        )))
                    })
                    .as_ref()
                    .map_err(Clone::clone)?;
                PackedAtlas::load(data, $channels, $count)?
            }};
        }
        let turn_faces = atlas!("adjacent-turn-face", 4, 16 * BETWEEN);
        let turn_bodies = atlas!("adjacent-turn-body", 4, 16 * BETWEEN);
        let center_faces = atlas!("center-head-transitions", 4, 14 * BETWEEN);
        let center_masks = atlas!("center-head-eyes", 1, 14 * BETWEEN);
        let low_back = atlas!("low-turn-back", 4, 2 * BETWEEN);
        let down_bodies = atlas!("direct-down-body", 4, DOWN_ATLAS_ROWS * 4);
        let side_rows = (8 * BETWEEN + 2).div_ceil(4);
        let side_bodies = atlas!("half-side-transitions", 4, side_rows * 4);
        let ground_rows = (14 * BETWEEN + 6).div_ceil(4);
        let grounded_bodies = atlas!("grounded-middle-transitions", 4, ground_rows * 4);
        let standing_back = atlas!("standing-turn-back", 4, 8 * BETWEEN);
        let turn_masks = atlas!("adjacent-turn-eyes", 1, 16 * BETWEEN);
        let front_faces = super::load_pixels(
            include_bytes!("../../../assets/rig-front-midpoints.png"),
            STRIDE as u32,
            (4 * TILE) as u32,
        )?;
        let mut decoder = png::Decoder::new(Cursor::new(include_bytes!(
            "../../../assets/rig-front-eyes.png"
        )))
        .read_info()
        .map_err(|e| e.to_string())?;
        let info = decoder.info();
        if (info.width, info.height, info.color_type, info.bit_depth)
            != (
                STRIDE as u32,
                (4 * TILE) as u32,
                png::ColorType::Grayscale,
                png::BitDepth::Eight,
            )
        {
            return Err("正面转头眼部遮罩格式不正确".into());
        }
        let mut front_mask = vec![0; decoder.output_buffer_size()];
        decoder
            .next_frame(&mut front_mask)
            .map_err(|e| e.to_string())?;
        let art = Self {
            megaphone: {
                let bytes = super::load_pixels(
                    include_bytes!("../../../assets/notification-megaphone.png"),
                    1536,
                    1024,
                )?;
                let mut pixels = vec![0; TILE * TILE * 4];
                // Area-average the prop once at load time, keeping alpha and
                // the same premultiplied format as the existing rig sprites.
                for y in 0..128 {
                    for x in 0..192 {
                        let mut rgba = [0u32; 4];
                        for yy in 0..8 {
                            for xx in 0..8 {
                                let i = ((y * 8 + yy) * 1536 + x * 8 + xx) * 4;
                                for c in 0..4 {
                                    rgba[c] += u32::from(bytes[i + c]);
                                }
                            }
                        }
                        let i = ((y + 32) * TILE + x) * 4;
                        for c in 0..4 {
                            pixels[i + c] = (rgba[c] / 64) as u8;
                        }
                    }
                }
                Sprite {
                    bounds: Bounds::measure(&pixels),
                    pixels,
                }
            },
            tuck_paw: {
                let pixels = super::load_pixels(
                    include_bytes!("../../../assets/tuck-paw.png"),
                    TILE as u32,
                    TILE as u32,
                )?;
                Sprite {
                    bounds: Bounds::measure(&pixels),
                    pixels,
                }
            },
            turn_faces,
            turn_masks,
            center_faces,
            center_masks,
            turn_bodies,
            standing_back,
            low_back,
            down_bodies,
            side_bodies,
            grounded_bodies,
            eye_cache: vec![None; 16 * BETWEEN + 14 * BETWEEN],
            face_cache: None,
            body_cache: None,
            front_midpoints: (0..16)
                .map(|id| Painting::from_tile(id, &front_faces, &front_mask))
                .collect::<Result<_, _>>()?,
            faces: (0..24)
                .map(|id| Painting::from_tile(id, &faces, &mask))
                .collect::<Result<_, _>>()?,
            parts: (0..20).map(|id| Sprite::at(&parts, id)).collect(),
        };
        Ok(art)
    }

    pub fn paint(&mut self, output: &mut [u8], size: usize, mood: usize, pose: RigPose) {
        self.paint_view(output, size, mood, pose, None, false, false);
    }

    /// 钻入主岛只露头与扒着胶囊边缘的两只小爪子：身体姿态归正为站立挂点，
    /// 按固定视口绘制耳朵、面部与爪子。
    pub fn paint_head(&mut self, output: &mut [u8], size: usize, mood: usize, pose: RigPose) {
        self.paint_tucked_head(output, size, mood, pose, true);
    }

    /// 只绘制耳朵与面部、不画爪子，供头部收在 32 DIP 胶囊内的约束测试使用。
    #[cfg(test)]
    pub(crate) fn paint_head_only(
        &mut self,
        output: &mut [u8],
        size: usize,
        mood: usize,
        pose: RigPose,
    ) {
        self.paint_tucked_head(output, size, mood, pose, false);
    }

    fn paint_tucked_head(
        &mut self,
        output: &mut [u8],
        size: usize,
        mood: usize,
        pose: RigPose,
        paws: bool,
    ) {
        let normalized = RigPose {
            body: crate::pet::animation::Turn::default(),
            body_transition: None,
            side_pose: None,
            ground_pose: None,
            side_lean: 0.,
            outer_side_tail: None,
            tail: 0.,
            breath: 0.,
            scarf_breeze: 0.,
            down_stance: None,
            down_turn: None,
            ..pose
        };
        self.paint_view(
            output,
            size,
            mood,
            normalized,
            Some((HEAD_VIEW_X, HEAD_VIEW_Y, HEAD_VIEW_SIZE)),
            true,
            paws,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_view(
        &mut self,
        output: &mut [u8],
        size: usize,
        mood: usize,
        pose: RigPose,
        view: Option<(f32, f32, f32)>,
        head_only: bool,
        tucked_paws: bool,
    ) {
        output.fill(0);
        let (origin, scale) = view.map_or(((0., 0.), size as f32 / TILE as f32), |(x, y, span)| {
            ((x, y), size as f32 / span)
        });
        let mut canvas = Canvas {
            output,
            size,
            opacity: 1.,
            origin,
            scale,
        };
        let bid = pose.body.direction.unwrap_or(12);
        let fid = pose.head.direction.unwrap_or(16 + mood);
        let angle =
            |dir: Option<usize>| dir.map(|i| (i as f32 * STEP).sin_cos()).unwrap_or((0., 0.));
        let smooth = |t: f32| {
            let t = t.clamp(0., 1.);
            t * t * (3. - 2. * t)
        };
        let head_angle = |direction: usize| match direction {
            11 => 11.70,
            13 => 12.30,
            _ => direction as f32,
        };
        let head_frame = pose.head_transition.map(|transition| {
            let progress = if matches!(transition.from, 10..=13) {
                smooth(transition.progress)
            } else {
                transition.progress
            };
            let from = head_angle(transition.from);
            let to = if transition.from == 15 {
                16.
            } else {
                head_angle(transition.from + 1)
            };
            (mix(from, to, progress) * STEP).sin_cos()
        });
        let (mut pitch, mut yaw) = head_frame.unwrap_or_else(|| {
            pose.head
                .direction
                .map(|id| (head_angle(id) * STEP).sin_cos())
                .unwrap_or((0., 0.))
        });
        if let Some(transition) = pose.head_front_transition {
            let remaining = 1. - transition.progress;
            let (from_pitch, from_yaw) = (head_angle(transition.from) * STEP).sin_cos();
            pitch = from_pitch * remaining;
            yaw = from_yaw * remaining;
        }
        if let Some(transition) = pose.center_head_transition {
            let progress = smooth(transition.progress);
            let (target_pitch, target_yaw) = (head_angle(transition.from) * STEP).sin_cos();
            pitch = target_pitch * progress;
            yaw = target_yaw * progress;
        }
        let body_position = pose.body_transition.map(|t| t.from as f32 + t.progress);
        let (mut bend, mut turn) = body_position
            .map(|v| (v * STEP).sin_cos())
            .unwrap_or_else(|| angle(pose.body.direction));
        let heights = [
            78., 61., 55., 49., 49., 49., 55., 61., 78., 78., 78., 78., 78., 78., 78., 78.,
        ];
        // Dimensions are calibrated in the common character coordinate system.
        // A crouch lowers the shoulders while retaining the torso's width.
        let widths = [
            68., 79., 81., 76., 76., 76., 81., 79., 68., 69., 70., 74., 74., 74., 70., 69.,
        ];
        let neck_positions = [
            0.63, 0.74, 0.70, 0.64, 0.49, 0.32, 0.27, 0.23, 0.36, 0.37, 0.40, 0.46, 0.52, 0.53,
            0.60, 0.66,
        ];
        let mut selected = bid;
        let mut height = heights[bid];
        let mut width = widths[bid];
        let mut neck_world = neck_positions[bid];
        if let Some(transition) = pose.body_transition {
            let next = (transition.from + 1) % 16;
            height = mix(heights[transition.from], heights[next], transition.progress);
            width = mix(widths[transition.from], widths[next], transition.progress);
            neck_world = mix(
                neck_positions[transition.from],
                neck_positions[next],
                transition.progress,
            );
            selected = if transition.progress < 0.5 {
                transition.from
            } else {
                next
            };
        }
        let down_stance = pose.down_stance.map(|value| value.clamp(0., 2.));
        if let Some(stance) = down_stance {
            selected = 4;
            bend = if stance < 1. {
                1.
            } else if stance < 2. {
                2. - stance
            } else {
                0.
            };
            turn = (1. - bend * bend).max(0.).sqrt();
            let yaw = (pose.down_turn.unwrap_or(0.) + 4.).clamp(0., 8.);
            let interpolate = [63., 59., 55., 50., 49., 52., 63., 67., 64.];
            let left = yaw.floor() as usize;
            let right = (left + 1).min(DOWN_HEADINGS - 1);
            let fraction = yaw - left as f32;
            let full_height = mix(interpolate[left], interpolate[right], fraction);
            let semi_profile = [75., 71., 67., 62., 61., 64., 75., 78., 75.];
            let semi_height = mix(semi_profile[left], semi_profile[right], fraction);
            let upright_height = 78.;
            height = if stance < 1. {
                mix(full_height, semi_height, stance)
            } else {
                mix(semi_height, upright_height, stance - 1.)
            };
            let directional_width = [74., 76., 78., 82., 76., 82., 81., 80., 81.];
            width = mix(directional_width[left], directional_width[right], fraction);
            let directional_neck = [0.20, 0.27, 0.34, 0.42, 0.49, 0.56, 0.63, 0.70, 0.78];
            neck_world = mix(directional_neck[left], directional_neck[right], fraction);
        }
        if let Some(side) = pose.side_pose {
            let (base_w, base_h, base_neck) = match (side.neighbor, side.left) {
                (0, _) => (74., 78., 0.52),
                (1, true) => (69., 78., 0.37),
                (1, false) => (69., 78., 0.66),
                (2, true) => (81., 78., 0.226),
                (3, true) => (74., 78., 0.46),
                (3, false) => (74., 78., 0.53),
                (2, false) => (81., 78., 0.78),
                _ => (74., 78., 0.52),
            };
            let target_neck = if side.left { 0.42 } else { 0.58 };
            width = mix(base_w, 78., side.progress);
            height = mix(base_h, 78., side.progress);
            neck_world = mix(base_neck, target_neck, side.progress);
            bend = 0.;
            turn = if side.left { -1. } else { 1. };
        }
        // Held side stands share the transition's world viewport: entering
        // the first frame must not rescale or resample the planted paw.
        let world_stand = if pose.side_pose.is_none()
            && pose.ground_pose.is_none()
            && down_stance.is_some_and(|stance| (stance - 2.).abs() <= 0.025)
        {
            let yaw = (pose.down_turn.unwrap_or(0.) + 4.).clamp(0., 8.);
            if yaw <= 0.025 {
                Some(14 * BETWEEN + 5)
            } else if yaw >= 7.975 {
                Some(14 * BETWEEN + 4)
            } else {
                None
            }
        } else {
            None
        };
        let (torso, mirror) =
            if let Some(index) = pose.ground_pose.map(ground_body_index).or(world_stand) {
                let key = 10000 + index;
                if self.body_cache.as_ref().map(|(cached, _)| *cached) != Some(key) {
                    self.body_cache = Some((
                        key,
                        Sprite {
                            pixels: unpack_turn(&self.grounded_bodies, index, 4),
                            bounds: frame_bounds(&self.grounded_bodies, 0.),
                        },
                    ));
                }
                (&self.body_cache.as_ref().unwrap().1, 1.)
            } else if let Some(side) = pose.side_pose {
                let index = if side.progress >= 1. {
                    6 * BETWEEN + usize::from(side.left)
                } else {
                    if side.neighbor == 3 {
                        6 * BETWEEN
                            + 2
                            + usize::from(side.left) * BETWEEN
                            + ((side.progress * (BETWEEN + 1) as f32).round() as usize)
                                .clamp(1, BETWEEN)
                            - 1
                    } else {
                        let edge = if side.neighbor == 2 {
                            4 + usize::from(side.left)
                        } else {
                            usize::from(side.left) * 2 + side.neighbor as usize
                        };
                        edge * BETWEEN
                            + ((side.progress * (BETWEEN + 1) as f32).round() as usize)
                                .clamp(1, BETWEEN)
                            - 1
                    }
                };
                let key = 9000 + index;
                if self.body_cache.as_ref().map(|(cached, _)| *cached) != Some(key) {
                    self.body_cache = Some((
                        key,
                        Sprite {
                            pixels: unpack_turn(&self.side_bodies, index, 4),
                            bounds: frame_bounds(&self.side_bodies, 2.),
                        },
                    ));
                }
                (&self.body_cache.as_ref().unwrap().1, 1.)
            } else if let Some(stance) = down_stance {
                let yaw = (pose.down_turn.unwrap_or(0.) + 4.).clamp(0., 8.);
                let stance_base = stance.round() as usize;
                let yaw_base = yaw.round() as usize;
                let transition = if (yaw - yaw_base as f32).abs() > 0.025 {
                    let segment = (yaw.floor() as usize).min(DOWN_HEADINGS - 2);
                    Some((
                        stance_base * (DOWN_HEADINGS - 1) + segment,
                        yaw - segment as f32,
                    ))
                } else if (stance - stance_base as f32).abs() > 0.025 {
                    let segment = usize::from(stance >= 1.);
                    let progress = if segment == 0 { stance } else { stance - 1. };
                    Some((
                        DOWN_VERTICAL_EDGE_BASE + yaw_base * (DOWN_STATES - 1) + segment,
                        progress,
                    ))
                } else {
                    None
                };
                let id = if let Some((edge, progress)) = transition {
                    edge * BETWEEN + ((progress * 31.).round() as usize).clamp(1, 30) - 1
                } else {
                    // The 27 endpoint poses follow the 42 transition strips.
                    DOWN_ENDPOINT_BASE + yaw_base * DOWN_STATES + stance_base
                };
                {
                    let cache_key = 5000 + id;
                    if self.body_cache.as_ref().map(|(key, _)| *key) != Some(cache_key) {
                        let cel = Sprite {
                            pixels: unpack_turn(&self.down_bodies, id, 4),
                            bounds: frame_bounds(&self.down_bodies, 2.),
                        };
                        self.body_cache = Some((cache_key, cel));
                    }
                    (&self.body_cache.as_ref().unwrap().1, 1.)
                }
            } else if let Some(id) = pose.body_transition.and_then(between_id) {
                let t = pose.body_transition.unwrap();
                let standing = t.from >= 8;
                // The source direction stays latched until the transition ends.
                // Reversing mid-step unwinds the current planted contact.
                let low = matches!(t.from, 3 | 4);
                let backward = (standing || low) && pose.body.direction == Some((t.from + 1) % 16);
                let (atlas, index, cache_key) = if low && backward {
                    (&self.low_back, id - 3 * BETWEEN, id + 16 * BETWEEN)
                } else if backward {
                    (&self.standing_back, id - 8 * BETWEEN, id + 16 * BETWEEN)
                } else {
                    (&self.turn_bodies, id, id)
                };
                if self.body_cache.as_ref().map(|(key, _)| *key) != Some(cache_key) {
                    let cel = Sprite {
                        pixels: unpack_turn(atlas, index, 4),
                        bounds: frame_bounds(atlas, 2.),
                    };
                    self.body_cache = Some((cache_key, cel));
                }
                (&self.body_cache.as_ref().unwrap().1, 1.)
            } else {
                (
                    &self.parts[selected],
                    if (8..12).contains(&selected) { -1. } else { 1. },
                )
            };
        let body_angle = 0.; // Keep planted contacts level throughout the crouch.
        let body = if pose.ground_pose.is_some() {
            Placement::new((96., 96.), (0.5, 0.5), 192., 192., 0.)
        } else {
            Placement::new((96., 178.), (0.5, 0.98), mirror * width, height, body_angle)
        };
        let neck_x = if mirror < 0. {
            1. - neck_world
        } else {
            neck_world
        };
        let mut neck = body.joint(neck_x, 0.09);
        let ground_anchor = pose.ground_pose.map(ground_attachment);
        if let Some(anchor) = ground_anchor {
            neck = (anchor.0, anchor.1);
            // Neck placement already contains the forward lean; do not add
            // an unrelated crouch offset from the generic direction rig.
            bend = 0.;
        }
        if pose.side_pose.is_some() || (pose.ground_pose.is_some() && pose.side_lean != 0.) {
            let (lean_width, lean_height) = if pose.ground_pose.is_some() {
                (192. * 0.3, 192. * 0.3)
            } else {
                (width, height)
            };
            neck.0 += pose.side_lean * lean_width;
            neck.1 += pose.side_lean.abs() * 0.12 * lean_height;
        }
        // Carry one tail around the hips. The previous standing/crouching
        // switch raised the attachment by roughly a third of the torso.
        let sector = if down_stance.is_some() {
            4.
        } else {
            body_position.unwrap_or(bid as f32)
        };
        let smooth = |t: f32| {
            let t = t.clamp(0., 1.);
            t * t * (3. - 2. * t)
        };
        let right = if let Some(anchor) = ground_anchor {
            anchor.4
        } else if let Some(side) = pose.side_pose {
            let origin = if matches!(side.neighbor, 1 | 2) && !side.left {
                0.
            } else {
                1.
            };
            mix(
                origin,
                if side.left { 1. } else { 0. },
                smooth(side.progress),
            )
        } else if let Some(faces_left) = pose.outer_side_tail {
            // The outer side poses share the down atlas; direction 4 would
            // put the tail under the torso and jump at the ring boundary.
            if faces_left {
                1.
            } else {
                0.
            }
        } else {
            smooth((sector - 2.) / 4.) * (1. - smooth((sector - 13.) / 2.))
        };
        let tail_side = 2. * right - 1.;
        let squat = bend.max(0.);
        let root = if let Some(anchor) = ground_anchor {
            (anchor.2, anchor.3)
        } else {
            body.joint(0.5 + tail_side * mirror * 0.27, 0.76 - 0.14 * squat)
        };
        if !head_only {
            canvas.sprite(
                &self.parts[18],
                Placement::new(
                    root,
                    (0.91, 0.94),
                    60.,
                    72. - 8. * squat,
                    pose.tail + right * 1.65 + 0.12 * squat * turn,
                ),
            );
            canvas.draw(
                &torso.pixels,
                torso.bounds,
                if world_stand.is_some() {
                    Placement::new((96., 96.), (0.5, 0.5), 192., 192., 0.)
                } else {
                    body
                },
                BreathingDetail::Torso {
                    breath: pose.breath,
                    scarf: pose.scarf_breeze,
                    lean: pose.side_lean,
                },
            );
        }
        let face = if let Some(transition) = pose.center_head_transition {
            let frame = ((smooth(transition.progress) * (BETWEEN + 1) as f32).round() as usize)
                .clamp(1, BETWEEN)
                - 1;
            let direction_index = match transition.from {
                0 => 7,
                8 => 8,
                2 => 12,
                6 => 13,
                3..=5 => transition.from + 6,
                9..=15 => transition.from - 9,
                _ => 0,
            };
            let id = direction_index * BETWEEN + frame;
            let key = 16 * BETWEEN + id;
            if self.face_cache.as_ref().map(|(cached, _)| *cached) != Some(key) {
                let image = unpack_turn(&self.center_faces, id, 4);
                let cel = if let Some((bounds, eyes)) = &self.eye_cache[key] {
                    Some(Painting {
                        bounds: *bounds,
                        eyes: eyes.clone(),
                        painted: image.clone(),
                        base: image,
                        appearance: None,
                    })
                } else {
                    let cel =
                        Painting::from_pixels(0, image, unpack_turn(&self.center_masks, id, 1))
                            .ok();
                    if let Some(face) = &cel {
                        self.eye_cache[key] = Some((face.bounds, face.eyes.clone()));
                    }
                    cel
                };
                self.face_cache = cel.map(|face| (key, face));
            }
            match &mut self.face_cache {
                Some((_, cel)) => cel,
                None => &mut self.faces[16 + mood],
            }
        } else if let Some(transition) = pose.head_front_transition {
            if transition.progress < 0.20 {
                &mut self.faces[transition.from]
            } else if transition.progress < 0.80 {
                &mut self.front_midpoints[transition.from]
            } else {
                &mut self.faces[16 + mood]
            }
        } else if let Some(transition) = pose.head_transition {
            let frame_id = if matches!(transition.from, 10..=13) {
                between_id(crate::pet::animation::Transition {
                    from: transition.from,
                    progress: smooth(transition.progress),
                })
            } else {
                between_id(transition)
            };
            if let Some(id) = frame_id {
                if self.face_cache.as_ref().map(|(key, _)| *key) != Some(id) {
                    let image = unpack_turn(&self.turn_faces, id, 4);
                    let cel = if let Some((bounds, eyes)) = &self.eye_cache[id] {
                        Some(Painting {
                            bounds: *bounds,
                            eyes: eyes.clone(),
                            painted: image.clone(),
                            base: image,
                            appearance: None,
                        })
                    } else {
                        let cel =
                            Painting::from_pixels(0, image, unpack_turn(&self.turn_masks, id, 1))
                                .ok();
                        if let Some(face) = &cel {
                            self.eye_cache[id] = Some((face.bounds, face.eyes.clone()));
                        }
                        cel
                    };
                    self.face_cache = cel.map(|cel| (id, cel));
                }
                match &mut self.face_cache {
                    Some((_, cel)) => cel,
                    None => &mut self.faces[transition.from],
                }
            } else {
                let end = usize::from(transition.progress > 0.5);
                &mut self.faces[(transition.from + end) % 16]
            }
        } else {
            &mut self.faces[fid]
        };
        // The frontal expression cels already contain inked lids and mouths.
        let eye_mood = if pose.head_transition.is_none()
            && pose.head_front_transition.is_none()
            && fid >= 16
            && !matches!(mood, 5 | 6)
        {
            0
        } else {
            mood
        };
        let face_nose_x = if yaw > 0.58 {
            0.93
        } else if yaw < -0.58 {
            0.07
        } else {
            0.52
        };
        face.expression(eye_mood, pose.gaze, pose.blink);
        let proximity = ground_head_proximity(pose.ground_pose);
        let width = (98. - 9. * yaw.abs() + 3. * pitch.max(0.)) * (1. + 0.05 * proximity);
        let fh = width * face.bounds.h / face.bounds.w;
        let position = (
            neck.0 + yaw * 6.,
            neck.1 + 4. + bend.max(0.) * 8. + pitch.max(0.) * 4.,
        );
        let roll = pose.head.offset * 0.042;
        let head = Placement::new(position, (0.50 - 0.055 * yaw, 0.96), width, fh, roll);
        if tucked_paws {
            // 两只小爪子从脸颊两侧探出、扒着胶囊边缘：按脸宽约 1/4 缩小，画在头部后方并
            // 随头部挂点移动；上部收在脸颊下缘后，爪尖向外下方倾斜并略微垂出胶囊下缘。
            let tilt = 0.25;
            let paw_w = 26.;
            let paw_h = paw_w * self.tuck_paw.bounds.h / self.tuck_paw.bounds.w;
            canvas.sprite(
                &self.tuck_paw,
                Placement::new(
                    head.joint(0.66, 0.96),
                    (0.5, 0.20),
                    paw_w,
                    paw_h,
                    roll - tilt,
                ),
            );
            canvas.sprite(
                &self.tuck_paw,
                Placement::new(
                    head.joint(0.34, 0.96),
                    (0.5, 0.20),
                    -paw_w,
                    paw_h,
                    roll + tilt,
                ),
            );
        }
        for i in 0..2 {
            // In profile both ears sit toward the back of the skull. The far
            // ear is foreshortened but retains its own attachment and motion.
            let sign = if i == 0 { -1. } else { 1. };
            let far = (sign * yaw).max(0.);
            let ex = 0.5 + sign * (0.29 - 0.105 * yaw.abs()) - 0.14 * yaw;
            let ey = 0.39 + 0.085 * (-pitch).max(0.) - far * 0.155;
            let base = head.joint(ex, ey);
            let w = (35. - 12. * far) * (1. - 0.1 * (-pitch).max(0.));
            let h = (46. - 8. * far) * (1. - 0.20 * (-pitch).max(0.));
            let ear_roll = roll + pose.ears[i] + sign * 0.13 * (-pitch).max(0.) - 0.08 * yaw;
            canvas.sprite(
                &self.parts[16 + i],
                Placement::new(
                    base,
                    (if i == 0 { 0.62 } else { 0.38 }, 0.85),
                    w,
                    h,
                    ear_roll,
                ),
            );
        }
        canvas.draw(
            &face.painted,
            face.bounds,
            head,
            BreathingDetail::Face {
                tuft: pose.tuft_twitch,
                whiskers: pose.whisker_breeze,
                nose: pose.nose_twitch,
                nose_x: face_nose_x,
            },
        );
    }

    pub fn paint_megaphone(&self, output: &mut [u8], size: usize, progress: f32, sway: f32) {
        if progress <= 0. {
            return;
        }
        // Retain the original foreground paw over the handle. This is an
        // occlusion change, not another generated limb or a stretched arm.
        let scale = size as f32 / 192.;
        let mut grip = Vec::new();
        for y in (126. * scale) as usize..((143. * scale) as usize).min(size) {
            for x in (110. * scale) as usize..((128. * scale) as usize).min(size) {
                let dx = (x as f32 / scale - 119.) / 8.;
                let dy = (y as f32 / scale - 134.) / 8.;
                let i = (y * size + x) * 4;
                if dx * dx + dy * dy < 1. && output[i + 3] > 240 {
                    grip.push((i, [output[i], output[i + 1], output[i + 2], output[i + 3]]));
                }
            }
        }
        let mut canvas = Canvas {
            output,
            size,
            opacity: (progress * 5.).min(1.),
            origin: (0., 0.),
            scale,
        };
        // The horn rises from the waist to the mouth; neither the body nor
        // its planted rear paws are scaled to make room for the prop.
        let horn = Placement::new(
            (100., 145. - 40. * progress),
            (0.05, 0.36),
            82.,
            55.,
            -0.08 + sway + (1. - progress) * 0.65,
        );
        canvas.sprite(&self.megaphone, horn);
        for (i, pixel) in grip {
            canvas.output[i..i + 4].copy_from_slice(&pixel);
        }
    }
}

#[cfg(test)]
mod model_sheets;
#[cfg(test)]
mod tests;
