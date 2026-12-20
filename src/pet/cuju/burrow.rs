//! 进球后的俯视回程。方向局部坐标的正 X 是前进方向，正 Y 是土脊侧方。
use super::{field::Gate, ink::Stroke, portal::Layer, Pet, FREE_SIDE};
use crate::pet::{rect_of, scale, TUCK_SIDE};
use std::time::Instant;
use tiny_skia::{Color, PixmapMut, Transform};
use windows_sys::Win32::Foundation::{HWND, POINT};

const SPEED: f64 = 1080.;
const RISE: f64 = 0.140;
const SETTLE: f64 = 0.120;
const LEAD: f32 = 32.;
const SVG: &str = include_str!("../../../art/original/character/review/cuju-mound.svg");

struct Trip {
    at: [f64; 2],
    scale: f64,
    travelled: f64,
    direction: [f32; 2],
    rise: f64,
    sink: f64,
}
impl Trip {
    fn new(start: POINT, side: i32) -> Self {
        Self {
            at: [start.x as f64, start.y as f64],
            scale: side as f64 / FREE_SIDE as f64,
            travelled: 0.,
            direction: [1., 0.],
            rise: 0.,
            sink: 0.,
        }
    }
    /// 逻辑坐标保留小数。实时读取小窗中心，收放或移动主岛时不追向一个过期的点。
    fn advance(&mut self, goal: POINT, dt: f64) -> bool {
        let dx = goal.x as f64 - self.at[0];
        let dy = goal.y as f64 - self.at[1];
        let left = dx.hypot(dy);
        let step = dt.max(0.) * SPEED * self.scale;
        self.travelled += left.min(step) / self.scale;
        if left > 0. {
            self.direction = [(dx / left) as f32, (dy / left) as f32];
        }
        if left <= step {
            self.at = [goal.x as f64, goal.y as f64];
            return true;
        }
        self.at[0] += step * dx / left;
        self.at[1] += step * dy / left;
        false
    }
    /// 起土、下沉各有独立节拍。跨过分界的那一帧只用余下时间前进。
    fn tick(&mut self, goal: POINT, dt: f64) -> bool {
        let lifting = dt.min((RISE - self.rise).max(0.));
        self.rise += lifting;
        let dt = dt - lifting;
        let before = self.travelled;
        if self.advance(goal, dt) && self.rise >= RISE {
            self.sink += (dt - (self.travelled - before) / SPEED).max(0.);
        } else {
            self.sink = 0.;
        }
        self.sink >= SETTLE
    }
    fn crest(&self, edge: f32) -> [f32; 2] {
        self.direction
            .map(|d| edge * 0.5 + LEAD * self.scale as f32 * d)
    }
    fn origin(&self, edge: i32) -> POINT {
        let [x, y] = self.crest(edge as f32);
        POINT {
            x: (self.at[0] - x as f64).round() as i32,
            y: (self.at[1] - y as f64).round() as i32,
        }
    }
}
struct Ink {
    shade: Vec<Stroke>,
    lip: Vec<Stroke>,
    wake: Vec<Stroke>,
    earth: Vec<Stroke>,
    stem: Vec<Stroke>,
    dust: Vec<Stroke>,
}
impl Ink {
    fn read() -> Self {
        let doc = roxmltree::Document::parse(SVG).expect("小土包 SVG");
        let group = |name: &str| {
            doc.descendants()
                .find(|n| n.attribute("id") == Some(name))
                .expect("土包图层")
                .children()
                .filter(|n| n.has_tag_name("path"))
                .map(Stroke::from)
                .collect()
        };
        Self {
            shade: group("shadow"),
            lip: group("lip"),
            wake: group("wake"),
            earth: group("ridge"),
            stem: group("sprout"),
            dust: group("crumb"),
        }
    }
    fn paint(&self, mut canvas: PixmapMut, trip: &Trip) {
        let [cx, cy] = trip.crest(canvas.width() as f32);
        let [dx, dy] = trip.direction;
        let s = trip.scale as f32;
        let wave = trip.travelled as f32 * std::f32::consts::TAU / 284.;
        let lift = wave.sin();
        let rise = super::ease((trip.rise / RISE) as f32);
        let settle = super::ease((trip.sink / SETTLE) as f32);
        let appear = (0.15 + 0.85 * rise) * (1. - settle);
        let footprint = 0.28 + 0.72 * appear;
        let ground = Transform::from_row(dx * s, dy * s, -dy * s, dx * s, cx, cy);
        canvas.fill(Color::TRANSPARENT);
        let mut draw = |strokes: &[Stroke], ts: Transform, alpha| {
            for path in strokes {
                path.draw(&mut canvas, ts, alpha);
            }
        };
        // 后方每 29 DIP 留下一道土纹，落点不随当前画面平移。窗口只在行进的后方多留空间。
        let distance = trip.travelled as f32;
        let fade = rise * (1. - settle);
        for i in (0..4).rev() {
            let behind = distance % 29. + i as f32 * 29.;
            if behind > distance || !(13.0..=101.0).contains(&behind) {
                continue;
            }
            let t = super::ease((behind - 16.) / 87.);
            let across = ((distance - behind) * 0.083).sin();
            let ts = ground
                .pre_translate(-behind, 3. * across)
                .pre_rotate(across * 13.)
                .pre_scale(1.16 - 0.7 * t, 1.18 - 0.58 * t);
            let strength = super::ease((behind - 13.) / 15.) * (1. - t) * fade;
            draw(&self.wake, ts, 0.81 * strength);
        }

        // 环状的地裂、前端挤出的土层、叶片分开起伏。投影在屏幕右下，不随路线转到上方。
        let rim = ground.pre_scale(footprint, footprint);
        draw(&self.shade, rim.post_translate(s, 2.5 * s), appear);
        draw(
            &self.lip,
            rim.pre_scale(1. - 0.04 * lift, 1. + 0.07 * lift),
            appear,
        );
        let wavefront = rim
            .pre_translate(2.2 * lift, 0.)
            .pre_scale(0.95 + 0.09 * lift, 0.94 + 0.08 * (wave - 0.78).sin());
        draw(&self.earth, wavefront, appear);
        let bend = wavefront
            .pre_translate(-4., 1.)
            .pre_rotate(14. * (wave - 1.2).sin())
            .pre_scale(1., 0.98 + 0.12 * lift)
            .pre_translate(4., -1.);
        draw(&self.stem, bend, appear);

        // 俯视碎土从两侧排开、向后落地。抛高时略放大，与地面投影拉开距离。
        for i in 0..10 {
            let t = (distance / 184. + i as f32 * 0.381 + rise * 0.24).fract();
            let side = if i % 2 == 0 { 1. } else { -1. };
            let arc = 4. * t * (1. - t);
            let x = 18. - 76. * t;
            let y = side * (12. + (16. + (i % 3) as f32 * 4.) * arc + 4. * t);
            let k = (0.56 + 0.19 * (i % 3) as f32) * (0.76 + 0.52 * arc);
            let opacity = appear * (1. - super::ease((t - 0.52) / 0.48));
            if opacity < 0.025 || t < 0.065 {
                continue;
            }
            let ts = rim
                .pre_translate(x, y)
                .pre_rotate(258. * t * side)
                .pre_scale(k, k);
            self.dust[0].draw(
                &mut canvas,
                ts.post_translate(s * arc, s * 3.5 * arc),
                opacity * 0.30,
            );
            for layer in &self.dust {
                layer.draw(&mut canvas, ts, opacity);
            }
        }
    }
}
pub(super) struct Burrow {
    pub(super) layer: Layer,
    ink: Ink,
    trip: Trip,
    last: Instant,
    edge: i32,
}
impl Burrow {
    pub(super) unsafe fn start(owner: HWND, pet: HWND, gate: Gate) -> Result<Self, String> {
        let start = POINT {
            x: gate.target.x + gate.side / 2,
            y: gate.target.y + gate.side / 2,
        };
        let edge = gate.side * 5 / 2;
        let trip = Trip::new(start, gate.side);
        let at = trip.origin(edge);
        let layer = Layer::overlay(owner, pet, rect_of(at, edge), "序仔 · 土包回家")?;
        let ink = Ink::read();
        let mut out = Self {
            layer,
            ink,
            trip,
            last: Instant::now(),
            edge,
        };
        out.ink.paint(out.layer.canvas(), &out.trip);
        if !out.layer.show(245) {
            return Err("未能显示地下回程".into());
        }
        Ok(out)
    }
    unsafe fn moving(&mut self, goal: POINT) -> bool {
        let time = Instant::now();
        let dt = time.duration_since(self.last).as_secs_f64();
        self.last = time;
        if self.trip.tick(goal, dt) {
            return false;
        }
        self.layer.move_to(self.trip.origin(self.edge));
        self.ink.paint(self.layer.canvas(), &self.trip);
        self.layer.show(255)
    }
}
impl Pet {
    pub(in crate::pet) unsafe fn travelling_below(&mut self, dock: POINT, dpi: u32) -> bool {
        let Some(game) = &mut self.game else {
            return false;
        };
        let Some(burrow) = &mut game.burrow else {
            return false;
        };
        let half = scale(TUCK_SIDE, dpi) / 2;
        if burrow.moving(POINT {
            x: dock.x + half,
            y: dock.y + half,
        }) {
            return true;
        }
        game.burrow = None;
        game.age = 0.;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_speed_at_every_distance_and_display_scale() {
        for k in [1, 2, 3] {
            for (x, y) in [
                (810, 1080),
                (1620, 2160),
                (-1620, -2160),
                (0, 4050),
                (270, 0),
            ] {
                let start = POINT { x: -1680, y: 120 };
                let goal = POINT {
                    x: start.x + x * k,
                    y: start.y + y * k,
                };
                let mut trip = Trip::new(start, FREE_SIDE * k);
                let length = (x as f64).hypot(y as f64);
                let time = length / SPEED;
                for i in 1..=17 {
                    assert!(!trip.advance(goal, time / 18.));
                    assert!((trip.travelled - length * i as f64 / 18.).abs() < 0.001);
                }
                assert!(trip.advance(goal, time / 18. + 1e-8));
                assert_eq!(trip.at, [goal.x as f64, goal.y as f64]);
            }
        }
    }
    #[test]
    fn moving_window_retargets_without_teleporting() {
        let mut p = Trip::new(POINT { x: 0, y: 0 }, 72);
        assert!(!p.advance(POINT { x: 1080, y: 0 }, 0.1));
        assert!(!p.advance(POINT { x: 108, y: 324 }, 0.2));
        assert_eq!(p.at, [108., 216.]);
        assert!(p.advance(POINT { x: 108, y: 324 }, 0.1));
    }
    #[test]
    fn reveal_and_sink_have_no_effect_on_running_speed() {
        for (length, seconds) in [(54, 0.05), (270, 0.25), (1080, 1.), (2160, 2.), (4320, 4.)] {
            for step in [0.008, 0.016, 0.037] {
                let start = POINT { x: -120, y: 100 };
                let goal = POINT {
                    x: -120,
                    y: 100 - length * 2,
                };
                let mut trip = Trip::new(start, 144);
                let mut time = 0.;
                loop {
                    time += step;
                    let done = trip.tick(goal, step);
                    let expected = ((time - RISE) * 1080.).clamp(0., length as f64);
                    assert!((trip.travelled - expected).abs() < 1e-5);
                    assert!(time < 5.);
                    if done {
                        break;
                    }
                }
                let total = 0.14 + seconds + 0.12;
                assert!(time >= total - 1e-6 && time <= total + step + 1e-6);
            }
        }
    }
    #[test]
    fn mound_stays_in_bounds_and_centre_follows_the_real_path() {
        let art = Ink::read();
        let mut pix = tiny_skia::Pixmap::new(180, 180).unwrap();
        for i in 0..8 {
            let (y, x) = (i as f64 * std::f64::consts::FRAC_PI_4).sin_cos();
            let goal = POINT {
                x: (x * 2100.) as i32,
                y: (y * 2100.) as i32,
            };
            let mut trip = Trip::new(POINT { x: -50, y: 0 }, 72);
            for dt in [0.052, 0.17, 0.068, 0.24, 0.035] {
                trip.tick(goal, dt);
                art.paint(pix.as_mut(), &trip);
                let p = trip.origin(180);
                let (cx, cy) = (
                    trip.at[0].round() as i32 - p.x,
                    trip.at[1].round() as i32 - p.y,
                );
                assert!(pix.pixel(cx as u32, cy as u32).unwrap().alpha() > 0);
                for j in 0..180 {
                    for (x, y) in [(0, j), (179, j), (j, 0), (j, 179)] {
                        assert_eq!(pix.pixel(x, y).unwrap().alpha(), 0);
                    }
                }
            }
        }
    }
    #[test]
    #[ignore = "逐帧导出进球回程土包供验收"]
    fn mound_review() {
        let dir = std::path::PathBuf::from(std::env::var_os("GONGXUDAO_ART_CHECK").unwrap())
            .join("mound");
        std::fs::create_dir_all(&dir).unwrap();
        let art = Ink::read();
        let mut trip = Trip::new(POINT { x: 0, y: 0 }, 216);
        let mut pix = tiny_skia::Pixmap::new(540, 540).unwrap();
        let mut cost = std::time::Duration::ZERO;
        for i in 0..=76 {
            trip.tick(POINT { x: -2592, y: -1944 }, 1. / 60.);
            let begin = std::time::Instant::now();
            art.paint(pix.as_mut(), &trip);
            cost += begin.elapsed();
            super::super::tests::write_frame(dir.join(format!("mound-{i:02}.png")), &pix);
        }
        eprintln!("俯视回程 288 DPI 绘制均值 {:?}", cost / 77);
        for i in 0..8 {
            let mut trip = Trip::new(POINT { x: 0, y: 0 }, 216);
            let (y, x) = (i as f64 * std::f64::consts::FRAC_PI_4).sin_cos();
            trip.tick(
                POINT {
                    x: (x * 5000.) as i32,
                    y: (y * 5000.) as i32,
                },
                0.65,
            );
            art.paint(pix.as_mut(), &trip);
            super::super::tests::write_frame(dir.join(format!("angle-{i}.png")), &pix);
        }
    }
}
