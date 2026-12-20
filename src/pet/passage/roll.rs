//! 两种回家方式共用同一小窗。角色完全入洞后合帘、停一拍、开帘，再探头趴稳。
use super::{reach, scale, smooth, Frame, FREE_SIDE};
use crate::pet::{character::HomeStep, Pet, TUCK_SIDE};
use windows_sys::Win32::Foundation::{POINT, RECT};

const CURL: f32 = 0.58;
const FIDGET: f32 = 1.52;
#[derive(Clone, Copy, PartialEq, Eq)]
enum Entry {
    Menu,
    Reluctant,
    Pull,
}
const CLOSE: f32 = 0.235;
const PAUSE: f32 = 0.16;
const OPEN: f32 = 0.265;
fn roll_distance(p: f32) -> f32 {
    0.5 * (1. - (std::f32::consts::PI * p).cos())
}

// 开始收腿就前移。衔接处速度连续，前半段轻轻前倾，只有收圆时才进入完整滚转。
pub(super) fn travel(t: f32, curl: f32, end: f32) -> f32 {
    let elapsed = if t < curl {
        t * (0.48 + 0.26 * t / curl)
    } else {
        t - 0.26 * curl
    };
    roll_distance((elapsed / (end - 0.26 * curl)).clamp(0., 1.))
}
pub(super) fn spin(turns: f32, travel: f32, fold: f32) -> f32 {
    turns * 360. * travel * (0.075 + 0.925 * smooth(fold / 0.93))
}

pub(super) struct Roll {
    from: POINT,
    phase: f32,
    kind: Entry,
    start_fold: f32,
    angle: f32,
    facing: f32,
}

fn arc(t: f32, a: f32, b: f32) -> f32 {
    let x = ((t - a) / (b - a)).clamp(0., 1.);
    let k = 4. * x * (1. - x);
    k * k
}

pub(super) fn center(dock: POINT, dpi: u32) -> POINT {
    let inset = (scale(FREE_SIDE, dpi) - scale(TUCK_SIDE, dpi)) / 2;
    POINT {
        x: dock.x - inset,
        y: dock.y - inset,
    }
}

// 沿窗台顶起，前爪先搭稳，耳朵和头肩再回弹。终态与普通趴窗使用同一个比例。
fn rise(dock: POINT, phase: f32, t: f32) -> Frame {
    let mut f = Frame::new(5, 0, 0, "homeRise");
    let grow = smooth(t / 0.50);
    let lift = arc(t, 0.07, 0.48);
    let catch = arc(t, 0.36, 0.68);
    let settle = arc(t, 0.58, 0.91);
    let size = 0.075 + 0.925 * grow + 0.053 * arc(t, 0.37, 0.60) - 0.03 * arc(t, 0.54, 0.77)
        + 0.011 * arc(t, 0.69, 0.94);
    f.tucked = true;
    f.progress = t;
    f.live[0] = -3.6 * lift + 1.6 * catch - 0.65 * settle;
    f.live[1] = size * (1. - 0.11 * lift + 0.046 * catch - 0.014 * settle);
    f.live[2] = size * (1. + 0.14 * lift - 0.078 * catch + 0.023 * settle);
    f.live[3] = -7.4 * (1. - grow) - 1.15 * lift + 0.62 * catch - 0.18 * settle;
    f.home = Some(HomeStep {
        origin: [dock.x, dock.y],
        phase,
        opening: 1. - 0.1 * smooth((t - 0.58) / 0.42),
    });
    f
}

impl Roll {
    fn new(from: POINT) -> Self {
        Self {
            from,
            phase: 0.,
            kind: Entry::Menu,
            start_fold: 0.,
            angle: 0.,
            facing: 0.,
        }
    }

    fn step(
        &mut self,
        dt: f32,
        dock: POINT,
        dpi: u32,
        work: RECT,
        displayed: Option<HomeStep>,
    ) -> Option<Frame> {
        let seen = displayed.map_or(0., |s| s.phase);
        if seen >= 1. {
            return None;
        }
        let end = center(dock, dpi);
        let dx = (end.x - self.from.x) as f32;
        let dy = (end.y - self.from.y) as f32;
        let length = dx.hypot(dy) * 96. / dpi as f32;
        let radius = FREE_SIDE as f32 * 0.305;
        let turns = length / (std::f32::consts::TAU * radius);
        let pull = self.kind == Entry::Pull;
        let shy = self.kind == Entry::Reluctant;
        let unfold = if shy && self.start_fold > 0.01 {
            0.135 + 0.20 * self.start_fold
        } else {
            0.
        };
        let prelude = if shy { unfold + FIDGET } else { 0. };
        let pace = if shy { 1.36 } else { 1. };
        let run = (0.54 + length / 880.).clamp(0.68, 3.4) * pace;
        let start = if shy { 0. } else { self.start_fold };
        let curl = CURL * (1. - start) * pace;
        let arrival = prelude + curl + run;
        let entry = if pull { reach::INSIDE } else { arrival + 0.30 };
        let (close, pause, open, rebound) = if pull {
            (reach::SHUT, reach::PAUSE, reach::OPEN, reach::SPRING)
        } else {
            (CLOSE, PAUSE, OPEN, 0.78)
        };
        let behind = close + pause + open + 0.035;
        let emerge = entry + behind;
        let duration = if pull {
            reach::DURATION
        } else {
            emerge + rebound
        };
        let elapsed = seen * duration;
        // 锚点以实际画面为准。菜单驻留、首次装配转身等耗时不允许跳过收身、闭帘和开帘。
        let lead = if displayed.is_none() {
            0.025
        } else if pull {
            // 双线程交付常落后两三帧。把余量与实际步长挂钩，同时限制跨过的最大动作弧段。
            (dt * 3.6).clamp(0.075, 0.122)
        } else if elapsed < prelude {
            0.047
        } else if !pull && elapsed < arrival {
            (run * 0.115 / turns.max(0.1)).min(0.095)
        } else {
            0.060
        };
        let mut target = (self.phase + dt / duration)
            .min((seen + lead / duration).max(self.phase))
            .min(1.);
        for key in [
            unfold,
            prelude,
            if pull { reach::SIDE } else { prelude + curl },
            if pull { reach::BACK } else { entry },
            if pull { reach::WAIT } else { entry },
            entry,
            entry + close,
            emerge,
        ] {
            if seen < key / duration {
                target = target.min(key / duration);
                break;
            }
        }
        self.phase = target;
        let t = self.phase * duration;
        if self.phase > emerge / duration {
            return Some(rise(
                dock,
                self.phase,
                ((t - emerge) / rebound).clamp(0., 1.),
            ));
        }
        if self.phase > entry / duration {
            let u = t - entry;
            let mut f = Frame::new(5, 0, 0, "homeVeil");
            f.tucked = true;
            f.progress = (u / behind).clamp(0., 1.);
            f.home = Some(HomeStep {
                origin: [dock.x, dock.y],
                phase: self.phase,
                opening: 1. - smooth(u / close) + smooth((u - close - pause) / open),
            });
            return Some(f);
        }
        if shy && self.phase <= prelude / duration {
            // 第二次双击可能发生在第一次的滚动中。先在接管点顺势站起，再完整地搓一次爪。
            let mut f = if unfold > 0. && t < unfold {
                let u = t / unfold;
                let mut f = Frame::new(5, 0, 0, "uncurlHome");
                let upright = (self.angle / 360.).round() * 360.;
                f.progress = self.start_fold * (1. - smooth((u - 0.18) / 0.82));
                f.live[0] = self.angle + (upright - self.angle) * smooth(u / 0.72);
                f.live[1] = 1.;
                f
            } else {
                let mut f = Frame::new(5, 0, 0, "shyHome");
                f.progress = ((t - unfold) / FIDGET).clamp(0., 1.);
                f
            };
            f.home = Some(HomeStep {
                origin: [self.from.x, self.from.y],
                phase: self.phase,
                opening: 0.,
            });
            return Some(f);
        }
        if pull {
            return Some(reach::frame(
                self.from,
                dock,
                dpi,
                t.min(entry),
                self.facing,
            ));
        }
        // 半个余弦周期的位移曲线在两端速度均为零，中段没有匀速平台。
        let travel = travel((t - prelude).max(0.), curl, arrival - prelude);
        let sign = if dx.abs() >= dy.abs() {
            dx.signum()
        } else {
            dy.signum()
        };
        let sink = ((t - arrival + 0.085) / 0.385).clamp(0., 1.);
        let squash = 0.206 * arc(sink, 0., 0.34) - 0.117 * arc(sink, 0.26, 0.56)
            + 0.075 * arc(sink, 0.49, 0.83);
        let mut f = Frame::new(5, 0, 0, "rollHome");
        f.progress = (start + (t - prelude).max(0.) / (CURL * pace)).min(1.);
        f.live[0] = if shy { 0. } else { self.angle }
            + sign * (spin(turns, travel, f.progress) + 42. * smooth((sink - 0.24) / 0.76));
        f.live[1] =
            1. - 0.93 * smooth(sink) - 0.05 * arc(sink, 0., 0.26) + 0.066 * arc(sink, 0.18, 0.44);
        let ax = dx.abs() / (dx.abs() + dy.abs()).max(1.);
        f.live[2] = squash * ax;
        f.live[3] = squash * (1. - ax) + 0.053 * arc(f.progress, 0., 1.);
        // 只让透明留白越过工作区，跨屏出发时保留原显示器上的起点。
        let side = scale(FREE_SIDE, dpi);
        let pad = (side as f32 * (0.5 - 0.32 * f.live[1] * (1. + squash.abs() * 0.7)))
            .max(0.)
            .floor() as i32;
        let pos = |from: i32, delta: f32, min: i32, max: i32| {
            (from + (delta * travel).round() as i32)
                .clamp((min - pad).min(from), (max - side + pad).max(from))
        };
        f.home = Some(HomeStep {
            origin: [
                pos(self.from.x, dx, work.left, work.right),
                pos(self.from.y, dy, work.top, work.bottom),
            ],
            phase: self.phase,
            opening: smooth((t - arrival + 0.43) / 0.30),
        });
        Some(f)
    }
}

impl Pet {
    pub fn at_window(&self) -> bool {
        !self.free
            && self
                .shown
                .map_or_else(|| self.passage.perched(), |f| super::distance(f) < 0.5)
    }
    /// 没有指针采样也要先交付回家或演出的收尾。模式先变回跟随，绘制队列稍后才会换回小画布。
    pub(in crate::pet) fn window_settled(&self) -> bool {
        let reached = if self.free {
            self.passage.out()
        } else {
            self.passage.perched()
        };
        reached
            && !self.playback.performing()
            && !self.hold.active()
            && self.shown.is_some_and(|f| {
                f.mode == 0
                    && f.zoom == [1.; 2]
                    && !f.crossing()
                    && f.tucked != self.free
                    && f.home.is_none()
            })
    }
    pub(in crate::pet) fn cancel_roll(&mut self) {
        self.passage.home = None;
        self.passage.reach = None;
    }
    pub unsafe fn roll_home(&mut self, reluctant: bool) {
        self.begin_return(if reluctant {
            Entry::Reluctant
        } else {
            Entry::Menu
        })
    }
    pub unsafe fn pull_home(&mut self) {
        // 最后一拍的拖拽标记可能已经被跟随逻辑清除。用拖拽的收势速度完成转正。
        self.passage.pulled = true;
        self.begin_return(Entry::Pull)
    }
    unsafe fn begin_return(&mut self, kind: Entry) {
        let pull = kind == Entry::Pull;
        if self.free
            || (!pull && !self.passage.out())
            || self.passage.home.is_some()
            || self.announcing()
        {
            return;
        }
        let from = self.passage.source.unwrap_or_else(|| {
            let r = self.contact_rect();
            POINT {
                x: r.left,
                y: r.top,
            }
        });
        self.passage.source = Some(from);
        let poised = self.passage.reach.take().filter(|_| pull);
        let shown = self
            .shown
            .filter(|f| f.clip == "pullHome")
            .and_then(|f| f.home);
        let phase = if poised.is_some() {
            shown.map_or(0., |s| s.phase.min(reach::WAIT / reach::DURATION))
        } else {
            0.
        };
        let moving = self.shown.filter(|f| !pull && f.clip == "playRoll");
        self.passage.home = Some(Roll {
            phase,
            facing: poised.map_or(0., |r| r.facing),
            start_fold: moving.map_or(0., |f| f.progress),
            angle: moving.map_or(0., |f| f.live[0]),
            kind,
            ..Roll::new(from)
        });
        self.follow_owner(false);
    }
    pub(in crate::pet) fn home_frame(
        &mut self,
        dt: f32,
        dock: POINT,
        dpi: u32,
        work: RECT,
    ) -> Option<Frame> {
        if !self.passage.out() {
            return None;
        }
        let roll = self.passage.home.as_mut()?;
        let displayed = self
            .shown
            .filter(|f| f.clip != "playRoll")
            .and_then(|frame| frame.home);
        if let Some(HomeStep { origin: [x, y], .. }) = displayed {
            self.passage.source = Some(POINT { x, y });
        }
        if self.announcement.is_some()
            || self.alarm.is_some()
            || self.choice.is_some()
            || self.tour.is_some()
        {
            // 已经到达窗内则从窗台响应。途中则保留显示位置，解除提醒后继续滚回。
            if self.shown.is_some_and(|f| f.home.is_some() && f.tucked) {
                self.passage = super::Passage::new(false);
                self.follow_owner(true);
                return None;
            }
            if let Some(p) = self.passage.source {
                roll.from = p;
                roll.phase = 0.;
                roll.start_fold = 0.;
                roll.angle = 0.;
            }
            return None;
        }
        if !self.playback.ready() || self.settle.is_some() {
            return None;
        }
        let frame = roll.step(
            dt * self.behavior.playback_speed(),
            dock,
            dpi,
            work,
            displayed,
        );
        if frame.is_none() {
            self.passage = super::Passage::new(false);
            self.perch_press = 1.;
            self.follow_owner(true);
        }
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pull_follows_first_step_and_arrives_before_the_curtain_closes() {
        for dpi in [96, 144, 240, 288] {
            let d = |a| scale(a, dpi);
            let work = RECT {
                left: d(-920),
                top: 0,
                right: d(1200),
                bottom: d(710),
            };
            let dock = POINT { x: d(0), y: d(-6) };
            let target = center(dock, dpi);
            for off in [-20, 18] {
                for speed in [0.5, 1.25, 3.] {
                    let from = POINT {
                        x: target.x + d(off),
                        y: target.y + d(11),
                    };
                    let mut roll = Roll {
                        kind: Entry::Pull,
                        ..Roll::new(from)
                    };
                    let mut last = None;
                    let mut seen = [false; 6];
                    let mut moved = 0.;
                    let mut entered = 0.;
                    let mut pulled = 0.;
                    let mut distance = i32::MAX;
                    for i in 1..440 {
                        let Some(f) = roll.step(speed / 60., dock, dpi, work, last) else {
                            break;
                        };
                        let s = f.home.unwrap();
                        let time = i as f32 * speed / 60.;
                        if f.clip == "pullHome" {
                            let x = (s.origin[0] - target.x).abs();
                            assert!(
                                x <= distance && s.origin[1] <= from.y,
                                "靠近时不能先滑离门口"
                            );
                            distance = x;
                            if x < d(off).abs() && moved == 0. {
                                moved = time;
                            }
                            if s.opening > 0.05 && pulled == 0. {
                                pulled = time;
                            }
                            seen[0] |= (0.19..0.23).contains(&f.progress);
                            seen[1] |= f.progress >= 0.44 && f.progress <= 0.46 && x == 0;
                            seen[2] |= s.opening > 0.99;
                            if f.progress > 0.995 {
                                entered = time;
                            }
                        } else if f.clip == "homeVeil" {
                            assert!(entered > 0.);
                            seen[3] |= s.opening < 0.001;
                            seen[4] |= seen[3] && s.opening > 0.995;
                        } else if f.clip == "homeRise" {
                            assert!(seen[4]);
                            seen[5] |= f.live[1] > 1.04;
                        }
                        last = Some(s);
                    }
                    assert!(seen.into_iter().all(|v| v));
                    assert!(
                        moved > 0. && moved <= 0.11 && pulled > 0. && pulled < 0.46,
                        "首步 {moved} 拉帘 {pulled}"
                    );
                    assert!((0.67..0.88).contains(&entered), "入洞 {entered}");
                }
            }
        }
    }
    #[test]
    fn return_curls_into_the_opening_and_springs_up_on_any_monitor() {
        for dpi in [96, 120, 144, 192, 240, 288] {
            let s = |v| scale(v, dpi);
            let work = RECT {
                left: s(-1320),
                top: s(-75),
                right: s(0),
                bottom: s(705),
            };
            for (x, y) in [(-1319, 160), (-860, -81), (-480, 667), (-450, 150)] {
                let dock = POINT { x: s(x), y: s(y) };
                for (x, y) in [(-80, 225), (-1250, 560), (1450, 366), (-730, 111)] {
                    let from = POINT { x: s(x), y: s(y) };
                    let end = center(dock, dpi);
                    let mut small = false;
                    let mut rebounded = false;
                    let mut shut = false;
                    let mut reopened = false;
                    let mut last_open = 0.;
                    let mut roll = Roll::new(from);
                    let mut step = None;
                    let mut last_angle = 0.;
                    let mut count = 0;
                    let mut curled = false;
                    let mut shifted = false;
                    while let Some(f) = roll.step(1. / 60., dock, dpi, work, step) {
                        let h = f.home.unwrap();
                        assert!((0. ..=1.).contains(&h.opening));
                        if f.clip == "homeVeil" {
                            assert!(small);
                            assert_eq!(h.origin, [dock.x, dock.y]);
                            shut |= h.opening < 0.001;
                            reopened |= shut && h.opening > 0.999;
                        } else if f.tucked {
                            assert!(reopened);
                            assert!(small, "未缩进窗内就探头");
                            assert_eq!(h.origin, [dock.x, dock.y]);
                            assert_eq!(f.clip, "homeRise");
                            rebounded |= f.live[1] > 1.05;
                            if h.phase == 1. {
                                assert_eq!(f.live[1..=2], [1., 1.]);
                                assert!((h.opening - 0.90).abs() < 0.001);
                            }
                        } else {
                            assert!((f.live[0] - last_angle).abs() < 85.);
                            let [ox, oy] = h.origin;
                            shifted |= f.progress < 0.8 && [ox, oy] != [from.x, from.y];
                            assert!((from.x.min(end.x)..=from.x.max(end.x)).contains(&ox));
                            assert!((from.y.min(end.y)..=from.y.max(end.y)).contains(&oy));
                            assert!(h.opening >= last_open);
                            last_open = h.opening;
                            if f.progress == 1. && (f.live[0] - last_angle).abs() > 1. {
                                curled = true;
                            }
                            if curled {
                                assert_eq!(f.progress, 1.);
                            }
                            if f.live[1] < 0.08 {
                                small = true;
                                assert_eq!(h.origin, [end.x, end.y]);
                                assert_eq!(h.opening, 1.);
                            }
                        }
                        step = Some(h);
                        last_angle = f.live[0];
                        count += 1;
                        assert!(count < 470);
                    }
                    assert!(
                        shifted && curled && rebounded && step.is_some_and(|h| h.phase == 1.),
                        "{x} {y} {dpi}"
                    );
                }
            }
        }
    }

    #[test]
    fn smooth_speed_rises_then_drops_all_the_way_to_the_sill() {
        let distance = |i| roll_distance(i as f32 / 20.);
        let ds: Vec<_> = (0..20).map(|i| distance(i + 1) - distance(i)).collect();
        assert!(ds[..10].windows(2).all(|v| v[0] < v[1]));
        assert!(ds[10..].windows(2).all(|v| v[0] > v[1]));
        assert!(ds[9] > ds[0] * 10. && ds[10] > ds[19] * 10.);
        assert_eq!(distance(0), 0.);
        assert_eq!(distance(20), 1.);
    }

    #[test]
    fn slow_paint_cannot_skip_the_roll_or_drop_the_handoff() {
        let start = POINT { x: 872, y: 340 };
        let end = POINT { x: 90, y: 86 };
        let work = RECT {
            left: 0,
            top: 0,
            right: 1280,
            bottom: 980,
        };
        let mut roll = Roll::new(start);
        for _ in 0..50 {
            let f = roll.step(0.1, end, 96, work, None).unwrap();
            assert!(f.home.unwrap().phase < 0.2);
            assert!(f.progress < 0.25, "要保留收身前段");
        }
        let mut displayed = None;
        let mut seen = false;
        for _ in 0..120 {
            let Some(f) = roll.step(0.1, end, 96, work, displayed) else {
                break;
            };
            seen |= f.progress == 1.;
            displayed = f.home;
        }
        assert!(seen && displayed.is_some_and(|s| s.phase == 1.));
    }
}
