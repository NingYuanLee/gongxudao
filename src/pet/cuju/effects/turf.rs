//! 只在序仔实际滚过的位置落下独立的草簇，每簇单独淡出。本次滚动内循环使用小画布。
use super::*;
use std::collections::VecDeque;

const IMAGE: &str = include_str!("../../../../art/original/character/review/cuju-turf.svg");
const LIMIT: usize = 15;
const LIFE: f32 = 0.53;
const MIN_INTERVAL: f32 = 0.038;
const GAPS: [f32; 7] = [48., 56., 44., 51., 45., 54., 48.];

pub(super) struct Sprig {
    pub layer: Layer,
    center: POINT,
    age: f32,
}
fn opacity(age: f32) -> u8 {
    (210. * (1. - ease(age / LIFE))).round() as u8
}
impl Sprig {
    pub fn alpha(&self) -> u8 {
        opacity(self.age)
    }
}

#[derive(Default)]
pub(super) struct Turf {
    pub sprigs: VecDeque<Sprig>,
    free: Vec<Layer>,
    previous: Option<POINT>,
    elapsed: f32,
    until_next: f32,
    turn: usize,
    paths: Vec<Stroke>,
}

impl Turf {
    pub unsafe fn tick(&mut self, dt: f32) {
        self.elapsed = (self.elapsed + dt).min(0.1);
        for sprig in &mut self.sprigs {
            sprig.age += dt;
            sprig.layer.show(sprig.alpha());
        }
        while self.sprigs.front().is_some_and(|s| s.age >= LIFE) {
            let expired = self.sprigs.pop_front().unwrap();
            self.free.push(expired.layer);
        }
    }

    pub unsafe fn follow(&mut self, owner: HWND, behind: HWND, work: RECT, side: i32, at: POINT) {
        let dt = std::mem::take(&mut self.elapsed);
        let Some(last) = self.previous.replace(at) else {
            return;
        };
        let dx = (at.x - last.x) as f32;
        let dy = (at.y - last.y) as f32;
        let dist = dx.hypot(dy);
        if dist < 0.1 {
            return;
        }
        if dist > side as f32 * 4. {
            self.until_next = 0.;
            return;
        }
        let scale = side as f32 / FREE_SIDE as f32;
        let speed = (dist / dt.max(1. / 120.)).min(crate::pet::glide::MAX_LAUNCH_SPEED * scale);
        let tilt = dy / dist * dx.signum() * 14.;
        if self.paths.is_empty() {
            let doc = Document::parse(IMAGE).expect("cuju-turf.svg");
            self.paths = doc
                .descendants()
                .filter(|n| n.has_tag_name("path"))
                .map(Stroke::from)
                .collect();
        }
        while self.until_next <= dist {
            let u = self.until_next / dist;
            let k = self.turn % GAPS.len();
            let center = POINT {
                x: last.x + (dx * u).round() as i32,
                y: last.y + (dy * u + [4., 8., 3., 6., 1., 7., 5.][k] * scale).round() as i32,
            };
            // 折返或贴墙形变时不覆盖近处尚未消散的草簇，也不重置旧草的年龄。
            if !self.sprigs.iter().any(|s| {
                s.alpha() >= 38
                    && ((center.x - s.center.x) as f32).hypot((center.y - s.center.y) as f32)
                        < 30. * scale
            }) {
                let x = scale * [1., -0.82, 0.93, -1.06, 0.78, 1.02, -0.94][k];
                let y = scale * [1., 0.91, 1.16, 0.95, 0.78, 1.1, 0.87][k];
                let ts = Transform::from_scale(x, y)
                    .post_rotate(tilt + [-5., 4., -7., 7., 0., 3., -5.][k]);
                self.stamp((owner, behind), (work, side), center, ts, dt * (1. - u));
            }
            self.turn = self.turn.wrapping_add(1);
            self.until_next += (scale * GAPS[k]).max(speed * MIN_INTERVAL);
        }
        self.until_next -= dist;
    }

    unsafe fn stamp(
        &mut self,
        handles: (HWND, HWND),
        (work, side): (RECT, i32),
        center: POINT,
        ts: Transform,
        age: f32,
    ) {
        let size = side / 2;
        let origin = POINT {
            x: center.x - size / 2,
            y: center.y - size / 2,
        };
        let mut layer = if let Some(layer) = self.free.pop() {
            layer
        } else if self.sprigs.len() == LIMIT {
            self.sprigs.pop_front().unwrap().layer
        } else {
            let Ok(layer) =
                Layer::overlay(handles.0, handles.1, rect_of(origin, size), "序仔 · 草簇")
            else {
                return;
            };
            layer
        };
        layer.move_to(origin);
        let mut canvas = layer.canvas();
        canvas.fill(Color::TRANSPARENT);
        let h = size as f32 * 0.5;
        let pose = ts.post_translate(h, h);
        for stroke in &self.paths {
            stroke.draw(&mut canvas, pose, 1.);
        }
        clip_to_work(&mut canvas, origin, work);
        layer.show(opacity(age));
        self.sprigs.push_back(Sprig { layer, center, age });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprigs_have_space_and_fade_without_a_plateau() {
        assert!(GAPS.iter().all(|v| *v > 36.));
        const { assert!(LIMIT as f32 * MIN_INTERVAL > LIFE) };
        assert_eq!(opacity(0.), 210);
        assert_eq!(opacity(LIFE), 0);
        let mut last = opacity(0.);
        for step in 1..=10 {
            let value = opacity(LIFE * step as f32 / 10.);
            assert!(value < last);
            last = value;
        }
    }
}
