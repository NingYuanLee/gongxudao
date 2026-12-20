//! 蹴鞠、滚开与回家的残影和草簇。碰撞只在蹴鞠触墙时分配窄画布。
//! 旧痕迹直接留在这张位图，持续反弹不会积累窗口或保存无限轨迹。
use super::{
    ball::{Flight, Impact, RADIUS},
    ease,
    field::{Edge, Gate},
    ink::Stroke,
    portal::Layer,
};
use crate::pet::{rect_of, Surface, FREE_SIDE};
use roxmltree::Document;
use tiny_skia::{Color, FilterQuality, PixmapMut, PixmapPaint, PixmapRef, Transform};
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};

mod digits;
pub(super) mod journey;
#[cfg(test)]
mod tests;
mod turf;

const ART: &str = include_str!("../../../art/original/character/review/cuju-impact.svg");
const PULSE: f32 = 0.225;
struct Flash {
    layer: Layer,
    strokes: Vec<Stroke>,
    pose: Transform,
    age: f32,
}
impl Flash {
    unsafe fn draw(&mut self) {
        let t = self.age / PULSE;
        let scale = 0.57 + 0.46 * (1. - (1. - t).powi(3));
        let pose = self.pose.pre_scale(scale, scale);
        let mut canvas = self.layer.canvas();
        canvas.fill(Color::TRANSPARENT);
        for path in &self.strokes {
            path.draw(&mut canvas, pose, 1.);
        }
        self.layer
            .show(((1. - ease((t - 0.26) / 0.74)) * 255.) as u8);
    }
}
struct Wall {
    rail: Layer,
    flash: Option<Flash>,
}

pub(super) struct Effects {
    owner: HWND,
    pet: HWND,
    gate: Gate,
    behind: HWND,
    walls: [Option<Wall>; 4],
    numbers: Vec<digits::Number>,
    turf: turf::Turf,
    trail: Option<Layer>,
}

fn strip(work: RECT, edge: Edge, depth: i32) -> RECT {
    match edge {
        Edge::Bottom => RECT {
            top: work.bottom - depth,
            ..work
        },
        Edge::Top => RECT {
            bottom: work.top + depth,
            ..work
        },
        Edge::Left => RECT {
            right: work.left + depth,
            ..work
        },
        Edge::Right => RECT {
            left: work.right - depth,
            ..work
        },
        _ => unreachable!("撞击只能发生在直边上"),
    }
}
fn origin(work: RECT, edge: Edge, center: POINT) -> POINT {
    match edge {
        Edge::Bottom => POINT {
            x: center.x,
            y: work.bottom,
        },
        Edge::Top => POINT {
            x: center.x,
            y: work.top,
        },
        Edge::Left => POINT {
            x: work.left,
            y: center.y,
        },
        Edge::Right => POINT {
            x: work.right,
            y: center.y,
        },
        _ => unreachable!("撞击只能发生在直边上"),
    }
}
fn stroke_group(svg: &Document, id: &str) -> Vec<Stroke> {
    svg.descendants()
        .find(|n| n.attribute("id") == Some(id))
        .unwrap()
        .children()
        .filter(|n| n.has_tag_name("path"))
        .map(Stroke::from)
        .collect()
}

impl Effects {
    pub fn new(owner: HWND, pet: HWND, gate: Gate, behind: HWND) -> Self {
        Self {
            owner,
            behind,
            pet,
            gate,
            walls: Default::default(),
            numbers: Vec::new(),
            turf: turf::Turf::default(),
            trail: None,
        }
    }
    pub fn clear(&mut self) {
        self.numbers.clear();
        self.turf = turf::Turf::default();
        self.trail = None;
        self.walls = Default::default();
    }
    pub unsafe fn impact(&mut self, hit: Impact, count: u32) -> Result<(), String> {
        if self.numbers.len() >= 4 {
            self.numbers.remove(0);
        }
        match digits::Number::new(self.owner, self.pet, self.gate, hit, count) {
            Ok(label) => self.numbers.push(label),
            Err(err) => eprintln!("本球碰撞序号绘制失败 {err}"),
        }
        self.trail = None;
        let scale = self.gate.side as f32 / FREE_SIDE as f32;
        let work = self.gate.work;
        let svg = Document::parse(ART).map_err(|e| e.to_string())?;
        for (i, n) in hit.normal.into_iter().enumerate() {
            let edge = match (i, n) {
                (0, -1) => Edge::Left,
                (0, 1) => Edge::Right,
                (1, -1) => Edge::Top,
                (1, 1) => Edge::Bottom,
                _ => continue,
            };
            let wall = &mut self.walls[edge.turns()];
            let bounds = strip(work, edge, (22. * scale).ceil() as i32);
            if wall.is_none() {
                let mut rail = Layer::overlay(self.owner, self.pet, bounds, "序仔 · 蹴鞠撞痕")?;
                rail.canvas().fill(Color::TRANSPARENT);
                *wall = Some(Wall { rail, flash: None });
            }
            let wall = wall.as_mut().unwrap();
            let p = origin(work, edge, hit.center);
            let size = scale * (0.53 + hit.power[i] * 1.55);
            let pose = |r: RECT| {
                Transform::from_scale(size, size)
                    .post_rotate(edge.angle())
                    .post_translate((p.x - r.left) as f32, (p.y - r.top) as f32)
            };
            let mut canvas = wall.rail.canvas();
            for stroke in stroke_group(&svg, "cuju-print") {
                stroke.draw(&mut canvas, pose(bounds), 1.);
            }
            wall.rail.show(235);
            let reach = (50. * scale).ceil() as i32;
            let block = RECT {
                left: (p.x - reach).max(work.left),
                top: (p.y - reach).max(work.top),
                right: (p.x + reach).min(work.right),
                bottom: (p.y + reach).min(work.bottom),
            };
            let mut flash = Flash {
                layer: Layer::overlay(self.owner, self.pet, block, "序仔 · 蹴鞠撞击")?,
                strokes: stroke_group(&svg, "cuju-flare"),
                pose: pose(block),
                age: 0.,
            };
            flash.draw();
            wall.flash = Some(flash);
        }
        Ok(())
    }
    pub unsafe fn tick(&mut self, dt: f32) {
        self.numbers.retain_mut(|n| n.tick(dt));
        self.turf.tick(dt);
        for wall in self.walls.iter_mut().flatten() {
            // 同一透明度且位图未改时 show 不会提交像素。可在截屏后恢复留痕。
            wall.rail.show(235);
            if let Some(flash) = &mut wall.flash {
                flash.age += dt;
                if flash.age >= PULSE {
                    wall.flash = None;
                } else {
                    flash.draw();
                }
            }
        }
    }
    pub unsafe fn position(
        &mut self,
        dst: &mut POINT,
        surface: &Surface,
        flight: &Flight,
        rolled: bool,
    ) {
        let n = surface.side;
        let work = self.gate.work;
        let bytes = std::slice::from_raw_parts(surface.bits, (n * n * 4) as usize);
        let pin = flight.pinned();
        if pin != [0; 2]
            || dst.x < work.left
            || dst.y < work.top
            || dst.x + n > work.right
            || dst.y + n > work.bottom
        {
            fit_ink(dst, n, work, pin, bytes);
        }
        let center = POINT {
            x: dst.x + n / 2,
            y: dst.y + n / 2,
        };
        if rolled {
            // 草簇压在木窗和残影下方，跟随实际绘出的球心。
            self.turf.follow(
                self.owner,
                self.behind,
                self.gate.work,
                self.gate.side,
                center,
            );
        }
        let [vx, vy] = flight.velocity;
        let speed = vx.hypot(vy);
        let strength = ease((speed / (n as f32 / FREE_SIDE as f32) - 385.) / 1020.);
        if !rolled || strength <= 0. || flight.distance < n as f32 * 0.12 || pin != [0; 2] {
            self.trail = None;
            return;
        }
        shadow(
            &mut self.trail,
            (self.owner, self.pet),
            work,
            center,
            surface,
            flight,
            strength,
        );
    }
}

unsafe fn shadow(
    trail: &mut Option<Layer>,
    handles: (HWND, HWND),
    work: RECT,
    center: POINT,
    surface: &Surface,
    flight: &Flight,
    strength: f32,
) {
    let n = surface.side;
    let speed = flight.velocity[0].hypot(flight.velocity[1]);
    let bytes = std::slice::from_raw_parts(surface.bits, (n * n * 4) as usize);
    // 把残影画布中心放在第二枚残影上，让远端第四枚有足够空间。
    let distance = spacing(speed, n as f32) * 2.;
    let [x, y] = flight.trail(distance).0;
    let at = POINT {
        x: center.x - n + x.round() as i32,
        y: center.y - n + y.round() as i32,
    };
    if trail.is_none() {
        *trail = Layer::overlay(handles.0, handles.1, rect_of(at, n * 2), "序仔 · 蹴鞠残影").ok();
    }
    let Some(layer) = trail else { return };
    layer.move_to(at);
    let src = PixmapRef::from_bytes(bytes, n as u32, n as u32).unwrap();
    let mut canvas = layer.canvas();
    canvas.fill(Color::TRANSPARENT);
    echoes(&mut canvas, src, flight, strength);
    clip_to_work(&mut canvas, at, work);
    layer.show(255);
}

// 形变过程按当前已绘出的毛发轮廓贴墙，不能用正方形窗口代替球身。
fn fit_ink(dst: &mut POINT, n: i32, r: RECT, pin: [i32; 2], bytes: &[u8]) {
    let mut lo = [n; 2];
    let mut hi = [0; 2];
    for (row, line) in bytes.chunks_exact(n as usize * 4).enumerate() {
        let pixels = line.as_chunks::<4>().0;
        let Some(left) = pixels.iter().position(|p| p[3] >= 36) else {
            continue;
        };
        let right = pixels.iter().rposition(|p| p[3] >= 36).unwrap();
        lo[0] = lo[0].min(left as i32);
        lo[1] = lo[1].min(row as i32);
        hi[0] = hi[0].max(right as i32 + 1);
        hi[1] = row as i32 + 1;
    }
    if lo[0] >= hi[0] {
        return;
    }
    let fit = |i: usize, x: i32, min: i32, max: i32| {
        let start = min - lo[i];
        let end = (max - hi[i]).max(start);
        match pin[i] {
            -1 => start,
            1 => end,
            _ => x.clamp(start, end),
        }
    };
    dst.x = fit(0, dst.x, r.left, r.right);
    dst.y = fit(1, dst.y, r.top, r.bottom);
}

fn spacing(speed: f32, side: f32) -> f32 {
    (speed * 0.0128).min(side * 0.238)
}
fn echoes(canvas: &mut PixmapMut, src: PixmapRef, flight: &Flight, strength: f32) {
    let [vx, vy] = flight.velocity;
    let speed = vx.hypot(vy);
    if speed <= 0. || strength <= 0. {
        return;
    }
    let side = src.width() as f32;
    let step = spacing(speed, side);
    let ([cx, cy], roll) = flight.trail(2. * step);
    for (i, alpha) in [(4., 0.105), (3., 0.19), (2., 0.30), (1., 0.47)] {
        let d = step * i;
        let opacity = alpha * strength * ease((flight.distance - d) / (side * 0.19));
        if opacity < 0.006 {
            continue;
        }
        let radius = 1. - 0.035 * i;
        let [dx, dy] = flight.trail(d).0;
        let ts = Transform::from_translate(-side * 0.5, -side * 0.5)
            .post_scale(radius, radius)
            .post_rotate(-roll * (d / (side * RADIUS)).to_degrees())
            .post_translate(side + dx - cx, side + dy - cy);
        let paint = PixmapPaint {
            opacity,
            quality: FilterQuality::Bilinear,
            ..Default::default()
        };
        canvas.draw_pixmap(0, 0, src, &paint, ts, None);
    }
}

fn clip_to_work(canvas: &mut PixmapMut, at: POINT, work: RECT) {
    let n = canvas.width() as i32;
    let l = (work.left - at.x).clamp(0, n);
    let r = (work.right - at.x).clamp(0, n);
    if l == 0 && r == n && at.y >= work.top && at.y + n <= work.bottom {
        return;
    }
    for (y, line) in canvas
        .data_mut()
        .chunks_exact_mut(n as usize * 4)
        .enumerate()
    {
        if !(work.top..work.bottom).contains(&(at.y + y as i32)) {
            line.fill(0);
        } else {
            line[..l as usize * 4].fill(0);
            line[r as usize * 4..].fill(0);
        }
    }
}
