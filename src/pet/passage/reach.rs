//! 只在拖拽中向树洞伸爪。预备和撤回以实际显示的姿态为起点，只有松手确认后才能越沿。
use super::{scale, smooth, Frame, FREE_SIDE};
use crate::pet::{character::HomeStep, near_door, rect_of, Pet, DOOR_RADIUS};
use windows_sys::Win32::Foundation::{POINT, RECT};

// 转过半身、手够到帘边、完全拉开后等待、后脚入洞。待机帧在第一只脚离地之前。
pub(super) const SIDE: f32 = 0.125;
pub(super) const BACK: f32 = 0.268;
pub(super) const WAIT: f32 = 0.375;
pub(super) const INSIDE: f32 = WAIT + 0.314;
pub(super) const SHUT: f32 = 0.145;
pub(super) const PAUSE: f32 = 0.052;
pub(super) const OPEN: f32 = 0.15;
pub(super) const SPRING: f32 = 0.51;
pub(super) const DURATION: f32 = INSIDE + SHUT + PAUSE + OPEN + 0.035 + SPRING;
const REST: f32 = 0.574;
const UNDO: f32 = 0.245;

fn pose(at: f32) -> f32 {
    // 先顺着指针起步，身体跟上，搭住帘脚时手腕放缓。拉帘与后脚越沿分开计时。
    let knots = [
        (0., 0.),
        (SIDE, 0.21),
        (BACK, 0.444),
        (WAIT, REST),
        (INSIDE, 1.),
    ];
    for pair in knots.windows(2) {
        let [(a, y), (b, z)] = [pair[0], pair[1]];
        if at <= b {
            let t = ((at - a) / (b - a)).clamp(0., 1.);
            let w = if b == WAIT {
                t + t * t * (1. - t)
            } else if a == WAIT {
                t * t * (2. - t)
            } else {
                t
            };
            return y + (z - y) * w;
        }
    }
    1.
}

#[derive(Clone, Copy)]
pub(super) struct Reach {
    time: f32,
    entering: bool,
    pub(super) facing: f32,
}
impl Reach {
    fn advance(&mut self, dt: f32, near: bool, displayed: f32) {
        let at = displayed.clamp(0., WAIT);
        if near != self.entering {
            self.time = at;
            self.entering = near;
        }
        // 保持输入响应，同时限制提交的动作超前量，不能在装配首帧时直接跳到背面。
        let step = dt.min(0.07);
        if near {
            self.time = (self.time + step).min(WAIT).min(at + 0.118);
        } else {
            self.time = (self.time - step * WAIT / UNDO).max(0.).max(at - 0.125);
        }
    }
}

/// 预览缩小只影响画面。松手命中与蹴鞠的出手速度继续取原来抓住的点。
pub(in crate::pet) fn origin(hand: POINT, dock: POINT, dpi: u32, u: f32) -> POINT {
    let center = super::roll::center(dock, dpi);
    let dx = (center.x - hand.x) as f32;
    let dy = (center.y - hand.y) as f32;
    let t = (u / 0.43).clamp(0., 1.);
    let ease = smooth(t) + 0.80 * t * (1. - t).powi(2);
    // 拖远时不要把序仔留在洞口等待反播完成。偏移最多等于一个洞口的半径。
    let follow = (scale(DOOR_RADIUS, dpi) as f32 / dx.hypot(dy).max(1.)).min(1.);
    POINT {
        x: hand.x + (dx * follow * ease).round() as i32,
        y: hand.y + (dy * follow * ease).round() as i32,
    }
}

pub(super) fn frame(hand: POINT, dock: POINT, dpi: u32, at: f32, facing: f32) -> Frame {
    let mut f = Frame::new(5, 0, 0, "pullHome");
    f.progress = pose(at);
    let pos = origin(hand, dock, dpi, f.progress);
    let opening = smooth((f.progress - 0.43) / (REST - 0.43));
    f.live[0] = opening;
    f.live[1] = if facing != 0. {
        facing
    } else if super::roll::center(dock, dpi).x < hand.x {
        -1.
    } else {
        1.
    };
    f.home = Some(HomeStep {
        origin: [pos.x, pos.y],
        phase: at / DURATION,
        opening,
    });
    f
}

impl Pet {
    pub(in crate::pet) fn reach_frame(
        &mut self,
        dt: f32,
        dock: POINT,
        body: RECT,
        dpi: u32,
    ) -> Option<Frame> {
        if !self.free || self.announcing() || self.glide.is_some() || self.passage.home.is_some() {
            self.passage.reach = None;
            return None;
        }
        let hand = self.free_pos?;
        let near = self.dragging && near_door(rect_of(hand, scale(FREE_SIDE, dpi)), body, dpi);
        if near && self.passage.out() && self.passage.reach.is_none() {
            let facing = if super::roll::center(dock, dpi).x < hand.x {
                -1.
            } else {
                1.
            };
            self.passage.reach = Some(Reach {
                time: 0.,
                entering: true,
                facing,
            });
        }
        self.passage.reach?;
        let showing = self
            .shown
            .filter(|f| f.clip == "pullHome")
            .and_then(|f| f.home);
        if !near && showing.is_none() {
            self.passage.reach = None;
            return None;
        }
        if !self.passage.out() || !self.playback.ready() || self.settle.is_some() {
            return None;
        }
        let state = self.passage.reach.as_mut()?;
        let seen = showing.map_or(0., |h| h.phase * DURATION);
        state.advance(dt * self.behavior.playback_speed(), near, seen);
        if !near && state.time == 0. && seen <= 0.0001 {
            self.passage.reach = None;
            return None;
        }
        let mut f = frame(hand, dock, dpi, state.time, state.facing);
        if state.time >= WAIT {
            f.live[2] = (self.started.elapsed().as_secs_f32() * 4.6).sin();
        }
        Some(f)
    }
    pub(in crate::pet) fn correct_pull_frame(&self, current: Frame, drawn: Frame) -> bool {
        if current.clip != "pullHome" {
            return true;
        }
        let Some(prev) = self.shown.filter(|p| p.clip == "pullHome") else {
            return true;
        };
        if drawn.clip != "pullHome" {
            return false;
        }
        if self.passage.reach.is_some_and(|r| !r.entering) {
            drawn.progress <= prev.progress + 0.0001
        } else {
            drawn.progress + 0.0001 >= prev.progress
        }
    }
    pub fn pulling_curtain(&self) -> bool {
        self.shown
            .is_some_and(|f| f.clip == "pullHome" || f.clip == "homeVeil")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_is_reversible_at_every_pose_and_never_lifts_a_foot() {
        let dock = POINT { x: 150, y: 80 };
        let hand = POINT { x: 116, y: 72 };
        let mut state = Reach {
            time: 0.,
            entering: true,
            facing: 1.,
        };
        for i in 0..100 {
            let t = WAIT * i as f32 / 99.;
            state.advance(0., false, t);
            assert_eq!(state.time, t);
            state.advance(0., true, t);
            assert_eq!(state.time, t);
        }
        for _ in 0..360 {
            state.advance(1. / 60., true, state.time);
            assert!(state.time <= WAIT);
        }
        let held = frame(hand, dock, 96, state.time, state.facing);
        assert!((held.progress - REST).abs() < 0.0001 && held.progress < 0.58);
        assert_eq!(held.home.unwrap().opening, 1.);
        let mut last = held.progress;
        for _ in 0..20 {
            state.advance(1. / 60., false, state.time);
            let new = frame(hand, dock, 96, state.time, 1.);
            assert!(new.progress <= last);
            last = new.progress;
        }
        assert_eq!(last, 0.);
        let away = POINT { x: 900, y: 480 };
        let p = origin(away, dock, 96, REST);
        assert!(p.x.abs_diff(away.x) <= 28 && p.y.abs_diff(away.y) <= 28);
    }
}
