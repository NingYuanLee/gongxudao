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
        elapsed: f32,
        held: f32,
    },
}

const REST: [f32; 2] = [1., 1.];
const LAND: f32 = 0.56;

impl Hold {
    pub(super) fn active(&self) -> bool {
        !matches!(self, Self::Idle)
    }

    /// 放气沿用最后已显示的吞咽相位。后台晚到的吸气帧不能再把肚皮撑大。
    pub(super) fn accepts(&self, frame: &Frame) -> bool {
        if frame.clip != "puffUp" {
            return self.active() || frame.zoom == REST;
        }
        match self {
            Self::Idle => false,
            Self::Growing(_) => frame.live[1] < 0.,
            Self::Spring { held, .. } => frame.live[0] == *held && frame.live[1] >= 0.,
        }
    }

    fn advance(&mut self, dt: f32, limit: f32, shown: Option<&Frame>) -> [f32; 2] {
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
            Self::Spring {
                from,
                time,
                held,
                elapsed,
            } => {
                *elapsed += dt;
                let mut next = *time + dt.min(0.05);
                // 只在后台落后时保留关键姿态。三个数依次为已显示相位、保留点、最晚放行时刻。
                // 最后一拍用现有装配画回原尺寸，避免把落地延迟到下个朝向完成装配。
                if *held > 0. {
                    let seen = shown
                        .filter(|f| f.clip == "puffUp" && f.live[0] == *held)
                        .map_or(-1., |f| f.live[1]);
                    for (visible, peak, until) in [
                        (0.046, 0.096, 0.205),
                        (0.156, 0.169, 0.365),
                        (0.249, 0.271, 0.535),
                        (LAND, LAND, 0.96),
                    ] {
                        if seen < visible && *elapsed < until && *time <= peak {
                            next = next.min(peak);
                            break;
                        }
                    }
                }
                *time = next;
                let k = ((*from - 1.) * 1.8).clamp(0., 1.);
                let mut a = (0., [*from; 2]);
                for b in [
                    (0.052, [1. + (*from - 1.) * 0.67, 1. + (*from - 1.) * 0.74]),
                    (0.169, [1. + 0.061 * k, 1. - 0.20 * k]),
                    (0.271, [1. - 0.064 * k, 1. + 0.118 * k]),
                    (0.374, [1. + 0.034 * k, 1. - 0.052 * k]),
                    (0.465, [1. - 0.011 * k, 1. + 0.019 * k]),
                    (LAND, REST),
                ] {
                    if *time < b.0 {
                        let u = (*time - a.0) / (b.0 - a.0);
                        let w = u * u * (3. - 2. * u);
                        return std::array::from_fn(|i| a.1[i] + (b.1[i] - a.1[i]) * w);
                    }
                    a = b;
                }
                if *time > LAND || *held <= 0. {
                    *self = Self::Idle;
                }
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
                elapsed: 0.,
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
        let zoom = self.hold.advance(dt, limit, self.shown.as_ref());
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
        let size = |t| Hold::Growing(t).advance(0., 4., None)[0];
        assert!((1.022..1.026).contains(&size(0.01)));
        assert!((1.43..1.48).contains(&size(0.25)));
        assert!(size(0.50) - size(0.25) < size(0.25) - 1.);
        for limit in [1.2, 2.6, 4.] {
            let mut last = 1.;
            for t in [0.03, 0.25, 1., 3., 6., 12., 60., 600.] {
                let z = Hold::Growing(t).advance(0., limit, None);
                assert!(z[0] > last && z[0] < limit && z[0] == z[1]);
                last = z[0];
            }
            let mut press = Hold::Spring {
                from: last,
                time: 0.,
                elapsed: 0.,
                held: 3.,
            };
            let mut squeezed = false;
            let mut bounced = false;
            for _ in 0..60 {
                let [x, y] = press.advance(1. / 60., limit, None);
                squeezed |= y < 0.98 && x > 1.;
                bounced |= squeezed && y > 1.02 && x < 1.;
            }
            assert!(squeezed && bounced && !press.active());
            assert_eq!(press.advance(0., limit, None), REST);
        }
    }

    #[test]
    fn slow_paint_keeps_exhale_squash_bounce_and_landing_in_order() {
        for cadence in [1, 2, 3, 5, 7, 9, 10] {
            for offset in 0..cadence {
                let mut spring = Hold::Spring {
                    from: 3.9,
                    time: 0.,
                    held: 3.,
                    elapsed: 0.,
                };
                let mut shown = Frame::new(5, 0, 0, "puffUp");
                shown.live[0] = 3.;
                shown.live[1] = -1.;
                shown.zoom = [3.9; 2];
                let mut stage = 0;
                assert!(!spring.accepts(&shown));
                for n in 0..66 {
                    let zoom = spring.advance(1. / 60., 4., Some(&shown));
                    let Hold::Spring { time, .. } = spring else {
                        break;
                    };
                    if n % cadence != offset {
                        continue;
                    }
                    shown.live[1] = time;
                    shown.zoom = zoom;
                    assert!(spring.accepts(&shown));
                    let [x, y] = zoom;
                    if match stage {
                        0 => time > 0.045 && time < 0.174,
                        1 => x > 1. && y < 0.92,
                        2 => x < 1. && y > 1.06,
                        3 => zoom == REST,
                        _ => false,
                    } {
                        stage += 1;
                    }
                }
                assert_eq!(stage, 4, "cadence={cadence}, offset={offset}");
                assert!(!spring.active());
                assert!(!spring.accepts(&shown));
            }
        }
    }

    #[test]
    fn missing_paint_has_a_deadline_and_a_late_inhale_cannot_restart_it() {
        let mut spring = Hold::Spring {
            from: 2.,
            time: 0.,
            held: 1.,
            elapsed: 0.,
        };
        let mut stale = Frame::new(5, 0, 0, "puffUp");
        stale.live[0] = 1.;
        stale.live[1] = -1.;
        stale.zoom = [2.; 2];
        for _ in 0..61 {
            assert!(!spring.accepts(&stale));
            spring.advance(1. / 60., 4., None);
        }
        assert!(!spring.active());
        assert!(spring.accepts(&Frame::new(0, 0, 0, "stand")));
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
