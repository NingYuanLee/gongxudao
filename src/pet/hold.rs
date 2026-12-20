//! 洞外长按时的吸气、膨胀与放气回弹。以屏幕上实际显示的尺寸和吞咽相位交接。
use super::{character::Frame, Pet};
use windows_sys::Win32::Foundation::{POINT, RECT};

#[derive(Default)]
pub(super) enum Hold {
    #[default]
    Idle,
    Growing(f32),
    Spring {
        from: f32,
        time: f32,
        held: f32,
    },
}

const REST: [f32; 2] = [1., 1.];

impl Hold {
    pub(super) fn active(&self) -> bool {
        !matches!(self, Self::Idle)
    }

    pub(super) fn advance(&mut self, dt: f32, limit: f32) -> [f32; 2] {
        match self {
            Self::Idle => REST,
            Self::Growing(seconds) => {
                // 起手清楚，越长越慢。即使一直按住，实际分配仍受工作区和画布预算限制。
                let room = (limit - 1.).max(0.);
                // 起始增长率为原来的 2.5 倍，额外速度自然衰减，不切换两段曲线。
                let t = *seconds + 0.66 * (1. - (-*seconds / 0.44).exp());
                let size = 1. + room * t / (t + room).max(0.001);
                [size, size]
            }
            Self::Spring { from, time, .. } => {
                // 松手第一拍即向内收，先泄气，再压扁、上弹，余震逐渐收小。
                *time += dt.min(0.05);
                let k = ((*from - 1.) * 1.8).clamp(0., 1.);
                let mut a = (0., [*from; 2]);
                for b in [
                    (0.052, [1. + (*from - 1.) * 0.67, 1. + (*from - 1.) * 0.74]),
                    (0.169, [1. + 0.061 * k, 1. - 0.20 * k]),
                    (0.271, [1. - 0.064 * k, 1. + 0.118 * k]),
                    (0.374, [1. + 0.034 * k, 1. - 0.052 * k]),
                    (0.465, [1. - 0.011 * k, 1. + 0.019 * k]),
                    (0.56, REST),
                ] {
                    if *time < b.0 {
                        let u = (*time - a.0) / (b.0 - a.0);
                        let w = u * u * (3. - 2. * u);
                        return std::array::from_fn(|i| a.1[i] + (b.1[i] - a.1[i]) * w);
                    }
                    a = b;
                }
                *self = Self::Idle;
                REST
            }
        }
    }
}

impl Pet {
    pub fn hold_for(&mut self, seconds: f32) {
        if self.free && !self.announcing() && !self.dragging && self.game.is_none() {
            if !matches!(self.hold, Hold::Growing(_)) && self.performing() {
                self.set_mode(super::behavior::Mode::Follow);
            }
            self.scene_menu.dismiss();
            self.hold = Hold::Growing(seconds.max(0.));
        }
    }
    pub fn release_hold(&mut self) {
        if !matches!(self.hold, Hold::Growing(_)) {
            return;
        }
        // 以屏幕上已经出现的大小为起点，避免把绘制队列里的大一帧带进松手动作。
        let from = self.shown.map_or(1., |f| f.zoom[0]);
        self.hold = if from > 1.001 && !self.announcing() {
            let held = self
                .shown
                .filter(|f| f.clip == "puffUp")
                .map_or(0., |f| f.live[0]);
            Hold::Spring {
                from,
                time: 0.,
                held,
            }
        } else {
            Hold::Idle
        };
    }
    pub(super) fn apply_hold(&mut self, frame: &mut Frame, dt: f32, core: u32, work: RECT) {
        if !self.hold.active() {
            return;
        }
        if !self.free
            || frame.tucked
            || self.announcing()
            || self.dragging
            || frame.crossing()
            || frame.mode == 5
            || frame.stride.is_some()
        {
            self.hold = Hold::Idle;
            return;
        }
        let edge = core + 2 * frame.inset(core);
        let room = (work.right - work.left)
            .min(work.bottom - work.top)
            .clamp(1, 1024);
        let limit = (room as f32 / edge as f32 - 0.05).clamp(1., 4.);
        let zoom = self.hold.advance(dt, limit);
        let pose = match self.hold {
            Hold::Growing(seconds) => Some((seconds, -1.)),
            Hold::Spring { time, held, .. } if held > 0. => Some((held, time)),
            _ => None,
        };
        if let Some((seconds, out)) = pose.filter(|_| self.playback.ready() && frame.mode == 0) {
            *frame = Frame::new(5, 0, 0, "puffUp");
            frame.live[0] = seconds;
            frame.live[1] = out;
        }
        frame.zoom = zoom;
    }
}

// 以足底或窗沿为支点。贴顶、贴底、负坐标副屏均向工作区内让位，回弹后精确归位。
pub(super) fn place(pos: POINT, frame: Frame, core: i32, side: i32, work: RECT) -> POINT {
    let original = core + frame.inset(core as u32) as i32 * 2;
    let shift = (side - original) / 2;
    let foot = (core as f32 * (frame.zoom[1] - 1.) * if frame.tucked { 0.30 } else { 0.38 }).round()
        as i32;
    let axis = |v: i32, delta: i32, min: i32, max: i32| {
        let lo = min.min(v);
        let hi = (max.max(v + original) - side).max(lo);
        (v - shift - delta).clamp(lo, hi)
    };
    POINT {
        x: axis(pos.x, 0, work.left, work.right),
        y: axis(pos.y, foot, work.top, work.bottom),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holds_keep_growing_and_land_at_exact_size() {
        let size = |t| Hold::Growing(t).advance(0., 4.)[0];
        assert!((1.022..1.026).contains(&size(0.01)));
        assert!((1.43..1.48).contains(&size(0.25)));
        assert!(size(0.50) - size(0.25) < size(0.25) - 1.);
        for limit in [1.2, 2.6, 4.] {
            let mut last = 1.;
            for t in [0.03, 0.25, 1., 3., 6., 12., 60., 600.] {
                let z = Hold::Growing(t).advance(0., limit);
                assert!(z[0] > last && z[0] < limit && z[0] == z[1]);
                last = z[0];
            }
            let mut press = Hold::Spring {
                from: last,
                time: 0.,
                held: 3.,
            };
            let mut squeezed = false;
            let mut bounced = false;
            for _ in 0..60 {
                let [x, y] = press.advance(1. / 60., limit);
                squeezed |= y < 0.98 && x > 1.;
                bounced |= squeezed && y > 1.02 && x < 1.;
            }
            assert!(squeezed && bounced && !press.active());
            assert_eq!(press.advance(0., limit), REST);
        }
    }

    #[test]
    fn corners_allow_growth_with_no_position_drift() {
        let work = RECT {
            left: -1920,
            top: -100,
            right: 0,
            bottom: 980,
        };
        for tucked in [false, true] {
            let core = if tucked { 88 } else { 144 };
            for (x, y) in [(-1920, -100), (-core, 980 - core), (-1260, 205)] {
                let mut frame = Frame::new(0, 0, 0, "stand");
                frame.tucked = tucked;
                let pos = POINT { x, y };
                for z in [[1.1, 1.1], [3.8, 3.8], [1.04, 0.79], [0.96, 1.12], REST] {
                    frame.zoom = z;
                    let side = frame.surface_side(core as u32) as i32;
                    let p = place(pos, frame, core, side, work);
                    assert!(
                        p.x >= work.left
                            && p.y >= work.top
                            && p.x + side <= work.right
                            && p.y + side <= work.bottom
                    );
                    if z == REST {
                        assert_eq!((p.x, p.y), (x, y));
                    }
                }
            }
        }
    }
}
