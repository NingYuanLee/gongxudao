//! 开挂档只规划路线。用真实走过的弧长确定位置、切线和残影，速度与碰撞由通用积分处理。
use super::{ball::rolling_area, field::Gate};
use crate::pet::glide::{Glide, Guide};

type V = [f32; 2];
fn add(p: V, v: V, t: f32) -> V {
    [p[0] + v[0] * t, p[1] + v[1] * t]
}
fn delta(p: V, q: V) -> V {
    [q[0] - p[0], q[1] - p[1]]
}
fn norm(v: V) -> f32 {
    v[0].hypot(v[1])
}
fn unit(v: V) -> V {
    let n = norm(v);
    if n > 1.0e-5 {
        [v[0] / n, v[1] / n]
    } else {
        [1., 0.]
    }
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
fn rotate(v: V, a: f32) -> V {
    let (s, c) = a.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

const N: usize = 128;
const RAMP: f32 = 0.165;
// 弯道入口、出口的曲率从零起落。对称的角度函数使整段弯道弦方向恰好平分总转角。
fn integral(t: f32) -> f32 {
    let edge = t.min(1. - t);
    let z = if edge < RAMP {
        edge * edge / (2. * RAMP)
    } else {
        edge - RAMP / 2.
    } / (1. - RAMP);
    if t > 0.5 {
        1. - z
    } else {
        z
    }
}
/// 从出手或墙面接触点到下一次触墙是完整的一段，途中不重选方向。
#[derive(Default)]
pub(super) enum Leg {
    #[default]
    Pending,
    Straight,
    Guided(Box<Route>),
}

impl Leg {
    pub fn plan(&mut self, gate: Gate, glide: &Glide, scale: f32) {
        if !matches!(self, Self::Pending) {
            return;
        }
        // 两者都以同一窗口的左上角为原点，差值就是球心指向洞心的向量。
        // 使用未取整的接触点。恰沿分界线时点积为零，属于可以引导的一侧。
        let aim = delta(
            glide.precise(),
            [gate.target.x as f32, gate.target.y as f32],
        );
        let v = glide.velocity();
        *self = if dot(v, aim) < 0. || v == [0., 0.] || aim == [0., 0.] {
            Self::Straight
        } else {
            Self::Guided(Box::new(Route::new(gate, glide, scale)))
        };
    }
}

pub(super) struct Route {
    path: [V; N + 1],
    initial: V,
    exit: V,
    turn: f32,
    bend: f32,
    s: f32,
    pub spin: f32,
}
impl Route {
    fn new(g: Gate, glide: &Glide, scale: f32) -> Self {
        let from = glide.precise();
        let target = [g.target.x as f32, g.target.y as f32];
        let diff = delta(from, target);
        let d = norm(diff);
        let direct = unit(diff);
        let velocity = glide.velocity();
        let speed = norm(velocity) / scale;
        let initial = unit(velocity);
        let area = rolling_area(g.work, g.side);
        let side = [-initial[1], initial[0]];
        let beta = dot(side, direct).atan2(dot(initial, direct));
        let mut path = [from; N + 1];
        let mut bend = 0.;
        let mut angle = 0.;
        if beta.abs() > 0.003 && d > 1. {
            // 在终点方向与出手方向之间求一条相切的出弯直线。小偏角平缓通过，
            // 大偏角给外弧留足半径。弦长由三角形决定，不随意添加横向控制点。
            let limit = 0.51 + 0.59 / (1. + (d / (scale * 365.)).powi(2));
            let span = limit * (beta.abs() * 0.93 / limit).tanh();
            let mut trace = |extra: f32| {
                let turn = beta.abs() + extra;
                let chord = d * extra.sin() / (0.5 * turn).sin();
                let mut trial = [[0.; 2]; N + 1];
                for i in 1..=N {
                    let t = (i as f32 - 0.5) / N as f32;
                    trial[i] = add(
                        trial[i - 1],
                        rotate(initial, beta.signum() * turn * integral(t)),
                        1.,
                    );
                }
                let factor = chord / norm(trial[N]).max(0.001);
                let curved = factor * N as f32;
                let r = curved * (1. - RAMP) / turn;
                for v in &mut trial {
                    *v = add(from, *v, factor)
                }
                let fits = trial.iter().all(|v| {
                    v[0] >= area.left as f32
                        && v[1] >= area.top as f32
                        && v[0] <= (area.right - g.side) as f32
                        && v[1] <= (area.bottom - g.side) as f32
                });
                // 空间容许就收小回旋，地形迫使过急转向时让球撞墙，沿反射切线另起一弯。
                if fits || extra == span {
                    if fits && extra != span && r < scale * (68. + speed * 0.022).max(speed / 12.) {
                        return false;
                    }
                    path = trial;
                    bend = curved;
                    angle = beta.signum() * turn;
                }
                fits
            };
            for gain in [1., 0.9, 0.8, 0.7, 0.6, 0.5, 0.4] {
                if trace(span * gain) {
                    break;
                }
            }
        }
        // 路线过门后继续沿切线延伸，让洞口按同一条扫过线段判定是否命中。
        let exit = if d <= 1. {
            initial
        } else if bend > 0. {
            unit(delta(path[N], target))
        } else {
            direct
        };
        let spin = if initial[0].abs() >= initial[1].abs() {
            initial[0].signum()
        } else {
            initial[1].signum()
        };
        Self {
            path,
            initial,
            exit,
            turn: angle,
            bend,
            s: 0.,
            spin,
        }
    }
    fn sample(&self, s: f32) -> V {
        if s >= self.bend {
            return add(self.path[N], self.exit, s - self.bend);
        }
        let r = s.max(0.) / self.bend * N as f32;
        let k = (r as usize).min(N - 1);
        add(
            self.path[k],
            delta(self.path[k], self.path[k + 1]),
            r - k as f32,
        )
    }
    pub fn offset(&self, back: f32) -> V {
        delta(self.sample(self.s), self.sample((self.s - back).max(0.)))
    }
}

impl Guide for Route {
    fn endpoint(&self, distance: f32) -> V {
        self.sample(self.s + distance)
    }

    fn commit(&mut self, distance: f32) -> V {
        self.s += distance;
        if self.s >= self.bend {
            self.exit
        } else {
            rotate(self.initial, self.turn * integral(self.s / self.bend))
        }
    }
}
