//! 自由活动序仔松手后的惯性滑行：沿拖动切线方向继续运动，受反向加速度减速，
//! 碰到工作区边缘按镜面反射并瞬时损失一部分动能。纯运动学，不含窗口句柄与渲染。
use crate::config::settings::{
    Settings, DEFAULT_DRAG_DAMPING, DEFAULT_DRAG_RESTITUTION, DEFAULT_DRAG_STRENGTH,
};
use windows_sys::Win32::Foundation::{POINT, RECT};

/// 松手速度只采样松手前这段时间（秒）内的拖动轨迹。
pub const SAMPLE_WINDOW: f32 = 0.10;
/// 估算切线速度所需的最小采样时间跨度（秒）。
const MIN_SAMPLE_SPAN: f32 = 0.020;
/// 单个采样器的最大样本数，避免高频鼠标事件无限占用内存。
const MAX_SAMPLES: usize = 256;
/// 起滑的最低速度（逻辑像素／秒）；低于它松手即停下。
pub const MIN_LAUNCH_SPEED: f32 = 80.0;
/// 起滑的最高速度上限（逻辑像素／秒），超过时按比例缩小。
pub const MAX_LAUNCH_SPEED: f32 = 2400.0;
/// 低于该速度（逻辑像素／秒）即视为停下。
pub const REST_SPEED: f32 = 10.0;
/// 单次积分的最长时间子步（秒），保证高速下也不会穿过边缘。
const MAX_SUBSTEP: f32 = 1.0 / 120.0;
/// 单帧最多推进的时间（秒），与逐帧动画的 dt 上限一致。
const MAX_FRAME: f32 = 0.10;

/// 用户可调的松手惯性参数：拖拽力度缩放初速度（0 表示松手即停），阻尼是
/// 反向加速度（DIP/s²，0 表示不减速），恢复系数是每次碰撞后保留的速度比例
///（1.0 为完全弹性碰撞）。无效值回退各项默认。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    pub strength: f32,
    pub damping: f32,
    pub restitution: f32,
}
impl Default for Tuning {
    fn default() -> Self {
        Self {
            strength: DEFAULT_DRAG_STRENGTH,
            damping: DEFAULT_DRAG_DAMPING as f32,
            restitution: DEFAULT_DRAG_RESTITUTION as f32 / 100.0,
        }
    }
}
impl Tuning {
    pub fn from_settings(settings: &Settings) -> Self {
        Self {
            strength: settings.drag_strength,
            damping: settings.drag_damping as f32,
            restitution: settings.drag_restitution as f32 / 100.0,
        }
    }
    fn strength(self) -> f32 {
        if self.strength.is_finite() && self.strength >= 0.0 {
            self.strength
        } else {
            DEFAULT_DRAG_STRENGTH
        }
    }
    fn damping(self) -> f32 {
        if self.damping.is_finite() && self.damping >= 0.0 {
            self.damping
        } else {
            DEFAULT_DRAG_DAMPING as f32
        }
    }
    fn restitution(self) -> f32 {
        if self.restitution.is_finite() {
            self.restitution.clamp(0.0, 1.0)
        } else {
            DEFAULT_DRAG_RESTITUTION as f32 / 100.0
        }
    }
}

#[derive(Clone, Copy)]
struct Sample {
    t: f32,
    x: f32,
    y: f32,
}

/// 记录拖动期间的指针采样，用松手前最后一段轨迹估算切线初速度。
#[derive(Default)]
pub struct Sampler {
    samples: Vec<Sample>,
}
impl Sampler {
    pub fn clear(&mut self) {
        self.samples.clear();
    }
    /// 记录一次物理像素坐标的指针采样，同时丢弃采样窗之外的旧样本。
    pub fn record(&mut self, time: f32, x: i32, y: i32) {
        let cutoff = time - SAMPLE_WINDOW;
        self.samples.retain(|sample| sample.t >= cutoff);
        self.samples.push(Sample {
            t: time,
            x: x as f32,
            y: y as f32,
        });
        if self.samples.len() > MAX_SAMPLES {
            let excess = self.samples.len() - MAX_SAMPLES;
            self.samples.drain(..excess);
        }
    }
    /// 末段位移按消息时间与 DPI 换算。起滑、力度和限速统一交给 Glide::launch。
    pub fn velocity(&self, time: f32, x: i32, y: i32, scale: f32) -> (f32, f32) {
        if !time.is_finite() || !scale.is_finite() || scale <= 0. {
            return (0., 0.);
        }
        let Some(first) = self
            .samples
            .iter()
            .find(|s| s.t >= time - SAMPLE_WINDOW && time - s.t >= MIN_SAMPLE_SPAN)
        else {
            return (0., 0.);
        };
        let span = time - first.t;
        let vx = (x as f32 - first.x) / span / scale;
        let vy = (y as f32 - first.y) / span / scale;
        if vx.is_finite() && vy.is_finite() {
            (vx, vy)
        } else {
            (0., 0.)
        }
    }
}

/// 以物理像素记录反射前的扫过线段。观察者可在碰到目标的那一刻截停。
#[derive(Clone, Copy)]
pub(super) struct Step {
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub wall: [bool; 2],
}

/// 仅在蹴鞠需要显示触墙帧时中断积分。普通滑行沿用连续反射。
#[derive(Clone, Copy)]
pub(super) enum Contact {
    Goal(f32),
    Wall { fraction: f32, normal: [i32; 2] },
}
/// 路线只按弧长提供终点和单位切线。碰撞时只提交真正走到的那一段。
pub(super) trait Guide {
    fn endpoint(&self, distance: f32) -> [f32; 2];
    fn commit(&mut self, distance: f32) -> [f32; 2];
}

/// 滑行状态：坐标为窗口左上角物理像素，速度为物理像素／秒。
/// 启动时接收逻辑像素／秒的初速度，并按帧推进减速、边缘反射与停止。
#[derive(Clone, Copy, Debug)]
pub struct Glide {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    // 每秒平方的逻辑像素。仅挑战档会施加风力，普通拖动保持原有积分。
    breeze: [f32; 2],
}
impl Glide {
    /// 以逻辑像素／秒的初速度启动滑行：先乘以拖拽力度系数（0 表示松手即停），再以起滑下限与
    /// 最高速度上限约束；低于下限或数值无效时返回 None，超过上限时按比例缩小并保持方向。
    pub fn launch(
        position: POINT,
        velocity: (f32, f32),
        scale: f32,
        tuning: Tuning,
    ) -> Option<Self> {
        let (vx, vy) = velocity;
        let boost = tuning.strength();
        let (vx, vy) = (vx * boost, vy * boost);
        let speed = vx.hypot(vy);
        if !speed.is_finite() || speed < MIN_LAUNCH_SPEED || !scale.is_finite() || scale <= 0.0 {
            return None;
        }
        let factor = if speed > MAX_LAUNCH_SPEED {
            MAX_LAUNCH_SPEED / speed
        } else {
            1.0
        };
        Some(Self {
            x: position.x as f32,
            y: position.y as f32,
            vx: vx * factor * scale,
            vy: vy * factor * scale,
            breeze: [0.; 2],
        })
    }
    /// 当前窗口左上角位置（物理像素，四舍五入到最近整数）。
    pub fn position(&self) -> POINT {
        POINT {
            x: self.x.round() as i32,
            y: self.y.round() as i32,
        }
    }
    pub(super) fn velocity(&self) -> [f32; 2] {
        [self.vx, self.vy]
    }

    pub(super) fn wind(&mut self, acceleration: [f32; 2]) {
        self.breeze = acceleration
    }
    pub(super) fn precise(&self) -> [f32; 2] {
        [self.x, self.y]
    }

    pub(super) fn fit(&mut self, work: RECT, side: i32) {
        self.x = clamp_axis(self.x, work.left as f32, (work.right - side) as f32);
        self.y = clamp_axis(self.y, work.top as f32, (work.bottom - side) as f32);
    }
    /// 推进 dt 秒并返回是否仍在滑行。速度沿自身方向受 damping（DIP/s²）的
    /// 恒定反向加速度减小，damping 为 0 时保持匀速；碰到 work 边缘时把越界位移镜像回工作区、
    /// 反转对应速度分量做镜面反射，并把整个速度矢量乘以 restitution 以损失一部分动能
    ///（1.0 为完全弹性碰撞）。速度降到 REST_SPEED 以下即停稳并钳制在工作区内。
    pub fn advance(&mut self, dt: f32, scale: f32, side: i32, work: RECT, tuning: Tuning) -> bool {
        self.advance_traced(dt, scale, (side, work), tuning, None, |_, _| None)
    }
    pub(super) fn advance_traced(
        &mut self,
        dt: f32,
        scale: f32,
        (side, work): (i32, RECT),
        tuning: Tuning,
        mut guide: Option<&mut dyn Guide>,
        mut visit: impl FnMut(Step, f32) -> Option<Contact>,
    ) -> bool {
        if !scale.is_finite() || scale <= 0.0 || !dt.is_finite() || dt <= 0.0 {
            return self.vx.hypot(self.vy) > REST_SPEED;
        }
        let decel = tuning.damping() * scale;
        let restitution = tuning.restitution();
        let rest = REST_SPEED * scale;
        let min_x = work.left as f32;
        let max_x = (work.right - side) as f32;
        let min_y = work.top as f32;
        let max_y = (work.bottom - side) as f32;
        let mut remaining = dt.min(MAX_FRAME);
        while remaining > 0.0 {
            if self.vx.hypot(self.vy) <= rest {
                return self.settle(min_x, max_x, min_y, max_y);
            }
            let substep = remaining.min(MAX_SUBSTEP);
            remaining -= substep;
            // 风在碰撞、减速积分的两端各作用半步。缓慢抵住墙时由墙面平衡法向风力，
            // 仍能沿着墙滚动，避免把贴墙滑行反复计成新碰撞。
            let kick = |a: f32, p: f32, v: f32, min: f32, max: f32| {
                if v.abs() < rest
                    && ((p <= min + 0.12 * scale && a < 0.) || (p >= max - 0.12 * scale && a > 0.))
                {
                    0.
                } else {
                    a * scale * substep * 0.5
                }
            };
            let ax = kick(self.breeze[0], self.x, self.vx, min_x, max_x);
            let ay = kick(self.breeze[1], self.y, self.vy, min_y, max_y);
            self.vx += ax;
            self.vy += ay;
            let speed = self.vx.hypot(self.vy);
            if speed <= rest {
                return self.settle(min_x, max_x, min_y, max_y);
            }
            let (ux, uy) = (self.vx / speed, self.vy / speed);
            let time = if decel > 0.0 {
                substep.min(speed / decel)
            } else {
                substep
            };
            let from = [self.x, self.y];
            let next = speed - decel * time;
            let stopping = decel > 0.0 && next <= rest;
            let tail = if stopping {
                next * next / (2.0 * decel)
            } else {
                0.0
            };
            let travel = speed * time - 0.5 * decel * time * time + tail;
            [self.x, self.y] = match &guide {
                Some(path) => path.endpoint(travel),
                None => [self.x + ux * travel, self.y + uy * travel],
            };
            let step = Step {
                from,
                to: [self.x, self.y],
                wall: [
                    max_x > min_x && (self.x < min_x || self.x > max_x),
                    max_y > min_y && (self.y < min_y || self.y > max_y),
                ],
            };
            if let Some(hit) = visit(step, travel) {
                let t = match hit {
                    Contact::Goal(t) => t,
                    Contact::Wall { fraction, .. } => fraction,
                }
                .clamp(0., 1.);
                self.x = from[0] + (self.x - from[0]) * t;
                self.y = from[1] + (self.y - from[1]) * t;
                let [ux, uy] = guide
                    .as_deref_mut()
                    .map_or([ux, uy], |g| g.commit(travel * t));
                if let Contact::Wall {
                    normal: [nx, ny], ..
                } = hit
                {
                    // 截在真实触点。形变结束后再由触点起飞，不能先镜像到墙外位移的终点。
                    let at_hit =
                        (speed * speed - 2. * decel * travel * t).max(0.).sqrt() * restitution;
                    self.vx = (ux * at_hit + ax * t * restitution) * if nx == 0 { 1. } else { -1. };
                    self.vy = (uy * at_hit + ay * t * restitution) * if ny == 0 { 1. } else { -1. };
                    if nx != 0 && self.breeze[0] != 0. && self.vx.abs() < rest {
                        self.vx = 0.
                    }
                    if ny != 0 && self.breeze[1] != 0. && self.vy.abs() < rest {
                        self.vy = 0.
                    }
                    if nx != 0 {
                        self.x = if nx > 0 { max_x } else { min_x };
                    }
                    if ny != 0 {
                        self.y = if ny > 0 { max_y } else { min_y };
                    }
                    return true;
                }
                return self.settle(min_x, max_x, min_y, max_y);
            }
            let [ux, uy] = guide.as_deref_mut().map_or([ux, uy], |g| g.commit(travel));
            if stopping {
                return self.settle(min_x, max_x, min_y, max_y);
            }
            self.vx = ux * next + ax;
            self.vy = uy * next + ay;
            let hit_x = bounce_axis(&mut self.x, &mut self.vx, min_x, max_x);
            let hit_y = bounce_axis(&mut self.y, &mut self.vy, min_y, max_y);
            if hit_x || hit_y {
                self.vx *= restitution;
                self.vy *= restitution;
            }
            if self.vx.hypot(self.vy) <= rest {
                return self.settle(min_x, max_x, min_y, max_y);
            }
        }
        true
    }
    fn settle(&mut self, min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> bool {
        self.vx = 0.0;
        self.vy = 0.0;
        self.x = clamp_axis(self.x, min_x, max_x);
        self.y = clamp_axis(self.y, min_y, max_y);
        false
    }
}

/// 单轴边缘反射：越界位移镜像回边界内并反转该轴速度，返回是否发生反弹；
/// 动能损失由调用方对整个速度矢量统一缩放。工作区小于窗口时该轴钳制到起点
/// 并清零速度，不算反弹。
fn bounce_axis(pos: &mut f32, vel: &mut f32, min: f32, max: f32) -> bool {
    if max <= min {
        *pos = min;
        *vel = 0.0;
        return false;
    }
    let width = max - min;
    if *pos < min {
        let overshoot = min - *pos;
        *pos = if overshoot <= width {
            min + overshoot
        } else {
            min
        };
        *vel = -*vel;
        true
    } else if *pos > max {
        let overshoot = *pos - max;
        *pos = if overshoot <= width {
            max - overshoot
        } else {
            max
        };
        *vel = -*vel;
        true
    } else {
        false
    }
}

fn clamp_axis(value: f32, min: f32, max: f32) -> f32 {
    if max <= min {
        min
    } else {
        value.clamp(min, max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn release_preserves_the_measured_speed_before_strength_and_damping() {
        for dpi in [96, 120, 144, 192, 216, 240, 288] {
            let scale = dpi as f32 / 96.;
            let px = |n: i32| (n as f32 * scale).round() as i32;
            let mut sampler = Sampler::default();
            sampler.record(0., 0, 0);
            sampler.record(0.045, px(12), 0);
            sampler.record(0.060, px(12), 0);
            let v = sampler.velocity(0.060, px(12), 0, scale);
            assert!((v.0 - 200.).abs() < 0.01 && v.1 == 0., "dpi={dpi}");
            for strength in [0., 0.25, 0.5, 1., 2.] {
                let t = Tuning {
                    strength,
                    ..Default::default()
                };
                let shot = Glide::launch(POINT::default(), v, scale, t);
                let speed = 200. * strength;
                if speed < MIN_LAUNCH_SPEED {
                    assert!(shot.is_none());
                    continue;
                }
                let mut g = shot.unwrap();
                assert!((g.vx / scale - speed).abs() < 0.01);
                let work = rect(0, 0, 1600, 900);
                for _ in 0..20 {
                    if !g.advance(0.016, scale, 72, work, t) {
                        break;
                    }
                }
                assert_eq!(g.velocity(), [0., 0.]);
                assert!((g.x / scale - speed * speed / (2. * t.damping)).abs() < 0.01);
            }
            // 重复抬起坐标不吞掉合并前的一段正常连续甩动。
            sampler.record(0.20, px(48), px(48));
            sampler.record(0.24, px(96), px(12));
            let v = sampler.velocity(0.26, px(96), px(12), scale);
            assert!((v.0 - 800.).abs() < 0.01 && (v.1 + 600.).abs() < 0.01);
            assert_eq!(sampler.velocity(0.46, px(96), px(12), scale), (0., 0.));
        }
    }

    #[test]
    fn velocity_follows_recent_tangent_and_respects_dpi() {
        let mut sampler = Sampler::default();
        sampler.record(0.00, 100, 100);
        sampler.record(0.03, 130, 140);
        sampler.record(0.06, 160, 180);
        let (vx, vy) = sampler.velocity(0.09, 190, 220, 1.0);
        assert!((vx - 1000.0).abs() < 0.01, "{vx}");
        assert!((vy - 1333.333).abs() < 0.01, "{vy}");
        let (vx, vy) = sampler.velocity(0.09, 190, 220, 2.0);
        assert!((vx - 500.0).abs() < 0.01, "{vx}");
        assert!((vy - 666.666).abs() < 0.01, "{vy}");
    }

    #[test]
    fn stale_short_or_reset_samples_do_not_produce_speed() {
        let mut sampler = Sampler::default();
        sampler.record(0.0, 0, 0);
        sampler.record(0.03, 60, 0);
        // 停顿超过采样窗后松手。
        assert_eq!(sampler.velocity(0.5, 60, 0, 1.0), (0.0, 0.0));
        // 采样跨度不足。
        let mut short = Sampler::default();
        short.record(0.10, 0, 0);
        assert_eq!(short.velocity(0.11, 10, 0, 1.0), (0.0, 0.0));
        // 旧动作不会混入新一段拖动。
        let mut reset = Sampler::default();
        reset.record(0.0, 0, 0);
        reset.clear();
        reset.record(0.50, 100, 100);
        reset.record(0.53, 130, 100);
        let (vx, vy) = reset.velocity(0.56, 160, 100, 1.0);
        assert!((vx - 1000.0).abs() < 0.01, "{vx}");
        assert!(vy.abs() < 0.01, "{vy}");
        assert_eq!(reset.velocity(0.56, 160, 100, 0.0), (0.0, 0.0));
    }

    #[test]
    fn launch_filters_slow_speed_and_caps_fast_flings() {
        let pos = POINT { x: 10, y: 20 };
        let tuning = Tuning::default();
        assert!(Glide::launch(pos, (79.0, 0.0), 1.0, tuning).is_none());
        assert!(Glide::launch(pos, (f32::NAN, 0.0), 1.0, tuning).is_none());
        assert!(Glide::launch(pos, (100.0, 0.0), 0.0, tuning).is_none());
        let capped = Glide::launch(pos, (0.0, 9999.0), 1.0, tuning).unwrap();
        let speed = capped.vx.hypot(capped.vy);
        assert!((speed - MAX_LAUNCH_SPEED).abs() < 0.01, "{speed}");
        assert_eq!(capped.vx, 0.0);
        assert!(capped.vy > 0.0);
        let scaled = Glide::launch(pos, (1000.0, 0.0), 2.0, tuning).unwrap();
        assert!((scaled.vx - 2000.0).abs() < 0.01, "{}", scaled.vx);
    }

    #[test]
    fn tuning_scales_strength_at_launch_and_falls_back_on_invalid_values() {
        let pos = POINT { x: 10, y: 20 };
        let default = Glide::launch(pos, (1000.0, 0.0), 1.0, Tuning::default()).unwrap();
        assert!((default.vx - 1000.0).abs() < 0.01);
        let weak = Tuning {
            strength: 0.5,
            ..Tuning::default()
        };
        let slow = Glide::launch(pos, (1000.0, 0.0), 1.0, weak).unwrap();
        assert!((slow.vx - 500.0).abs() < 0.01);
        assert!(Glide::launch(pos, (100.0, 0.0), 1.0, weak).is_none());
        let strong = Tuning {
            strength: 2.0,
            ..Tuning::default()
        };
        let fast = Glide::launch(pos, (1000.0, 0.0), 1.0, strong).unwrap();
        assert!((fast.vx - 2000.0).abs() < 0.01);
        let capped = Glide::launch(pos, (2000.0, 0.0), 1.0, strong).unwrap();
        assert!((capped.vx - MAX_LAUNCH_SPEED).abs() < 0.01);
        let zero = Tuning {
            strength: 0.0,
            ..Tuning::default()
        };
        assert_eq!(zero.strength(), 0.0);
        assert!(Glide::launch(pos, (1000.0, 0.0), 1.0, zero).is_none());
        let smooth = Tuning {
            damping: 0.0,
            ..Tuning::default()
        };
        assert_eq!(smooth.damping(), 0.0);
        let elastic = Tuning {
            restitution: 1.0,
            ..Tuning::default()
        };
        assert_eq!(elastic.restitution(), 1.0);
        let invalid = Tuning {
            strength: f32::NAN,
            damping: -1.0,
            restitution: f32::NAN,
        };
        assert_eq!(invalid.strength(), DEFAULT_DRAG_STRENGTH);
        assert_eq!(invalid.damping(), DEFAULT_DRAG_DAMPING as f32);
        assert_eq!(
            invalid.restitution(),
            DEFAULT_DRAG_RESTITUTION as f32 / 100.0
        );
        let negative = Tuning {
            strength: -1.0,
            damping: f32::INFINITY,
            restitution: 1.5,
        };
        assert_eq!(negative.strength(), DEFAULT_DRAG_STRENGTH);
        assert_eq!(negative.damping(), DEFAULT_DRAG_DAMPING as f32);
        assert_eq!(negative.restitution(), 1.0);
    }

    #[test]
    fn tuning_scales_damping_distance_and_applies_to_live_glide() {
        let work = rect(0, 0, 4000, 4000);
        let stop = |tuning: Tuning| {
            let mut glide =
                Glide::launch(POINT { x: 100, y: 100 }, (1000.0, 0.0), 1.0, tuning).unwrap();
            while glide.advance(1.0 / 60.0, 1.0, 72, work, tuning) {}
            glide.x - 100.0
        };
        let base = stop(Tuning::default());
        let soft = stop(Tuning {
            damping: 1000.0,
            ..Tuning::default()
        });
        let hard = stop(Tuning {
            damping: 4000.0,
            ..Tuning::default()
        });
        // 恒定反向加速度下停止距离 v²/(2a)，与阻尼（实际反向加速度）成反比。
        assert!((base - 250.0).abs() < 0.5, "{base}");
        assert!((soft - 500.0).abs() < 1.0, "{soft}");
        assert!((hard - 125.0).abs() < 0.5, "{hard}");
        // 同一滑行中传入新的阻尼（反向加速度）立即按新减速度减速。
        let mut live = Glide::launch(
            POINT { x: 100, y: 100 },
            (1000.0, 0.0),
            1.0,
            Tuning::default(),
        )
        .unwrap();
        assert!(live.advance(0.01, 1.0, 72, work, Tuning::default()));
        let before = live.vx;
        assert!(live.advance(
            0.01,
            1.0,
            72,
            work,
            Tuning {
                damping: 4000.0,
                ..Tuning::default()
            }
        ));
        assert!(
            (before - live.vx - 40.0).abs() < 0.01,
            "{}",
            before - live.vx
        );
    }

    #[test]
    fn glide_decelerates_along_the_launch_tangent_and_stops() {
        let work = rect(0, 0, 4000, 4000);
        let tuning = Tuning::default();
        let mut glide =
            Glide::launch(POINT { x: 100, y: 100 }, (600.0, 800.0), 1.0, tuning).unwrap();
        let (mut last_x, mut last_y) = (glide.x, glide.y);
        let mut moving = true;
        let mut steps = 0;
        while moving {
            moving = glide.advance(1.0 / 60.0, 1.0, 72, work, tuning);
            assert!(glide.x >= last_x && glide.y >= last_y);
            last_x = glide.x;
            last_y = glide.y;
            steps += 1;
            assert!(steps < 600, "滑行必须停下");
        }
        // 1000 DIP/s、反向加速度 2000 DIP/s²：沿 v=(0.6, 0.8) 滑行 250 DIP。
        let dx = glide.x - 100.0;
        let dy = glide.y - 100.0;
        assert!((dx - 150.0).abs() < 0.5, "{dx}");
        assert!((dy - 200.0).abs() < 0.5, "{dy}");
        assert_eq!((glide.vx, glide.vy), (0.0, 0.0));
        let stopped = glide.position();
        assert!(!glide.advance(1.0 / 60.0, 1.0, 72, work, tuning));
        let after = glide.position();
        assert_eq!((after.x, after.y), (stopped.x, stopped.y));
    }

    #[test]
    fn edge_bounce_reflects_specularly_and_loses_kinetic_energy() {
        let work = rect(0, 0, 900, 1000);
        let side = 72;
        let dt = 0.005;
        let tuning = Tuning::default();
        let mut control =
            Glide::launch(POINT { x: 100, y: 100 }, (1200.0, 300.0), 1.0, tuning).unwrap();
        assert!(control.advance(dt, 1.0, side, work, tuning));
        let control_speed = control.vx.hypot(control.vy);
        // 贴近右边缘并向右滑出，撞墙后 x 反向、y 保持，比例不变。
        let max_x = work.right - side;
        let mut glide = Glide::launch(
            POINT {
                x: max_x - 1,
                y: 100,
            },
            (1200.0, 300.0),
            1.0,
            tuning,
        )
        .unwrap();
        assert!(glide.advance(dt, 1.0, side, work, tuning));
        assert!(glide.vx < 0.0 && glide.vy > 0.0);
        assert!((glide.x - max_x as f32).abs() <= 8.0);
        assert!(glide.x >= 0.0 && glide.x <= max_x as f32);
        assert!((glide.vx.abs() / glide.vy - 4.0).abs() < 0.05);
        let bounced_speed = glide.vx.hypot(glide.vy);
        let expected = control_speed * tuning.restitution;
        assert!(
            (bounced_speed / expected - 1.0).abs() < 0.02,
            "{bounced_speed} vs {expected}"
        );
        assert!(bounced_speed < control_speed * 0.8);
        // 同时撞到右边缘与下边缘：两轴同时反向，速度乘一次恢复系数。
        let max_y = work.bottom - side;
        let mut corner = Glide::launch(
            POINT {
                x: max_x - 1,
                y: max_y - 1,
            },
            (600.0, 800.0),
            1.0,
            tuning,
        )
        .unwrap();
        assert!(corner.advance(dt, 1.0, side, work, tuning));
        assert!(corner.vx < 0.0 && corner.vy < 0.0);
        assert!((corner.vx / corner.vy - 0.75).abs() < 0.03);
        let corner_speed = corner.vx.hypot(corner.vy);
        assert!(corner_speed < 1000.0 * tuning.restitution);
    }

    #[test]
    fn tuning_restitution_controls_bounce_loss() {
        let work = rect(0, 0, 900, 1000);
        let side = 72;
        let dt = 0.005;
        let tuning = Tuning {
            restitution: 0.4,
            ..Tuning::default()
        };
        let mut control =
            Glide::launch(POINT { x: 100, y: 100 }, (1200.0, 300.0), 1.0, tuning).unwrap();
        assert!(control.advance(dt, 1.0, side, work, tuning));
        let control_speed = control.vx.hypot(control.vy);
        let max_x = work.right - side;
        let mut glide = Glide::launch(
            POINT {
                x: max_x - 1,
                y: 100,
            },
            (1200.0, 300.0),
            1.0,
            tuning,
        )
        .unwrap();
        assert!(glide.advance(dt, 1.0, side, work, tuning));
        assert!(glide.vx < 0.0 && glide.vy > 0.0);
        assert!((glide.vx.abs() / glide.vy - 4.0).abs() < 0.05);
        let bounced_speed = glide.vx.hypot(glide.vy);
        let expected = control_speed * 0.4;
        assert!(
            (bounced_speed / expected - 1.0).abs() < 0.02,
            "{bounced_speed} vs {expected}"
        );
        assert!(bounced_speed < control_speed * 0.45);
    }

    #[test]
    fn zero_damping_keeps_constant_speed_without_decelerating() {
        let work = rect(0, 0, 100000, 100000);
        let tuning = Tuning {
            damping: 0.0,
            ..Tuning::default()
        };
        let mut glide =
            Glide::launch(POINT { x: 100, y: 100 }, (1000.0, 0.0), 1.0, tuning).unwrap();
        for _ in 0..60 {
            assert!(glide.advance(1.0 / 60.0, 1.0, 72, work, tuning));
        }
        assert!((glide.vx - 1000.0).abs() < 0.01, "{}", glide.vx);
        assert!(glide.vy.abs() < 0.01);
        assert!((glide.x - 1100.0).abs() < 0.5, "{}", glide.x);
    }

    #[test]
    fn full_restitution_bounce_keeps_speed_and_ratio() {
        let work = rect(0, 0, 900, 1000);
        let side = 72;
        let dt = 0.005;
        let tuning = Tuning {
            damping: 0.0,
            restitution: 1.0,
            ..Tuning::default()
        };
        let mut control =
            Glide::launch(POINT { x: 100, y: 100 }, (1200.0, 300.0), 1.0, tuning).unwrap();
        assert!(control.advance(dt, 1.0, side, work, tuning));
        let control_speed = control.vx.hypot(control.vy);
        let max_x = work.right - side;
        let mut glide = Glide::launch(
            POINT {
                x: max_x - 1,
                y: 100,
            },
            (1200.0, 300.0),
            1.0,
            tuning,
        )
        .unwrap();
        assert!(glide.advance(dt, 1.0, side, work, tuning));
        assert!(glide.vx < 0.0 && glide.vy > 0.0);
        assert!((glide.vx.abs() / glide.vy - 4.0).abs() < 0.05);
        let bounced_speed = glide.vx.hypot(glide.vy);
        assert!(
            (bounced_speed - control_speed).abs() < 0.01,
            "{bounced_speed} vs {control_speed}"
        );
    }

    #[test]
    fn large_steps_stay_inside_negative_monitor_until_stopped() {
        let work = rect(-1920, 0, 0, 1040);
        let side = 144;
        let tuning = Tuning::default();
        let mut glide =
            Glide::launch(POINT { x: -300, y: 100 }, (-2400.0, 2000.0), 2.0, tuning).unwrap();
        let mut stopped = false;
        for _ in 0..100 {
            if !glide.advance(0.1, 2.0, side, work, tuning) {
                stopped = true;
                break;
            }
            let p = glide.position();
            assert!(p.x >= work.left && p.x + side <= work.right, "x={}", p.x);
            assert!(p.y >= work.top && p.y + side <= work.bottom, "y={}", p.y);
        }
        assert!(stopped, "滑行必须最终停稳");
        let p = glide.position();
        assert!(p.x >= work.left && p.x + side <= work.right);
        assert!(p.y >= work.top && p.y + side <= work.bottom);
    }

    #[test]
    fn work_area_smaller_than_pet_stops_without_panicking() {
        let work = rect(10, 20, 40, 50);
        let tuning = Tuning::default();
        let mut glide = Glide::launch(POINT { x: 10, y: 20 }, (500.0, 300.0), 1.0, tuning).unwrap();
        assert!(!glide.advance(0.05, 1.0, 72, work, tuning));
        let position = glide.position();
        assert_eq!((position.x, position.y), (10, 20));
        assert_eq!((glide.vx, glide.vy), (0.0, 0.0));
    }
}
