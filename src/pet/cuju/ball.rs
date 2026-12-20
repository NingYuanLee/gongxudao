//! 球的位移、压缩和回弹共用触点及墙面法线。
use super::{assist::Leg, ease, field::Gate};
use crate::pet::{
    character::Frame,
    glide::{Contact, Glide, Guide, Step, Tuning},
};
use windows_sys::Win32::Foundation::{POINT, RECT};

const PRESS: f32 = 0.045;
const SETTLE: f32 = 0.295;
pub(super) const RADIUS: f32 = 0.305;

/// 只扩大允许透明留白进入的区域。主体的半径按完整蜷身原画测得。
pub(super) fn rolling_area(work: RECT, side: i32) -> RECT {
    let pad = (side as f32 * (0.5 - RADIUS)).round() as i32;
    RECT {
        left: work.left - pad,
        right: work.right + pad,
        top: work.top - pad,
        bottom: work.bottom + pad,
    }
}

#[derive(Clone, Copy)]
pub(super) struct Impact {
    pub normal: [i32; 2],
    pub center: POINT,
    pub power: [f32; 2],
}
struct Spring {
    hit: Impact,
    elapsed: f32,
    holding: bool,
}

fn deformation(t: f32) -> f32 {
    // 接触、压到底、离墙伸展、两次衰减摆动。每个极值处速度连续。
    let keys = [
        (0., 0.36),
        (PRESS, 1.),
        (0.118, -0.415),
        (0.182, 0.175),
        (0.239, -0.063),
        (SETTLE, 0.),
    ];
    for pair in keys.windows(2) {
        let [(a, x), (b, y)] = [pair[0], pair[1]];
        if t <= b {
            return x + (y - x) * ease((t - a) / (b - a));
        }
    }
    0.
}

impl Spring {
    fn tick(&mut self, dt: f32, shown: Option<Frame>) {
        self.elapsed += dt;
        if self.holding && self.elapsed >= PRESS {
            // 工作线程繁忙时给峰值一个实际提交的机会。限时释放，不停住消息循环。
            let pressed = shown.is_some_and(|f| {
                (0..2).any(|i| self.hit.normal[i] != 0 && f.live[i + 2] >= self.hit.power[i] * 0.75)
            });
            if pressed || self.elapsed >= 0.115 {
                self.holding = false;
                self.elapsed = PRESS;
            }
        }
    }
    fn squash(&self) -> [f32; 2] {
        let t = if self.holding {
            self.elapsed.min(PRESS)
        } else {
            self.elapsed
        };
        self.hit.power.map(|p| p * deformation(t))
    }
}

/// 大子步内可能先碰一面墙再碰另一面，只有同时碰到才作为同一次角反射。
pub(super) fn first_wall(step: Step, area: RECT, side: i32) -> Option<(f32, [i32; 2])> {
    let mut at = [f32::INFINITY; 2];
    let mut normal = [0, 0];
    for axis in 0..2 {
        if !step.wall[axis] {
            continue;
        }
        let d = step.to[axis] - step.from[axis];
        if d.abs() < f32::EPSILON {
            continue;
        }
        normal[axis] = if d > 0. { 1 } else { -1 };
        let limit = if d > 0. {
            [area.right, area.bottom][axis] - side
        } else {
            [area.left, area.top][axis]
        };
        at[axis] = ((limit as f32 - step.from[axis]) / d).clamp(0., 1.);
    }
    let t = at[0].min(at[1]);
    if !t.is_finite() {
        return None;
    }
    for i in 0..2 {
        if at[i] - t > 1.0e-4 {
            normal[i] = 0;
        }
    }
    Some((t, normal))
}

#[derive(Default)]
pub(super) struct Flight {
    spring: Option<Spring>,
    leg: Leg,
    pub breeze: [f32; 2],
    pub angle: f32,
    pub velocity: [f32; 2],
    pub distance: f32,
    pub return_delta: [i32; 2],
}

pub(super) enum Event {
    Rolling,
    Bounce(Impact),
    Score(u8),
    Stopped,
}
impl Flight {
    pub fn tick(&mut self, dt: f32, shown: Option<Frame>) {
        if let Some(s) = &mut self.spring {
            s.tick(dt, shown);
            if s.elapsed >= SETTLE {
                self.spring = None;
            }
        }
    }
    pub fn pinned(&self) -> [i32; 2] {
        self.spring
            .as_ref()
            .filter(|s| s.holding)
            .map_or([0; 2], |s| s.hit.normal)
    }
    pub fn squash(&self) -> [f32; 2] {
        self.spring.as_ref().map_or([0.; 2], Spring::squash)
    }
    pub fn advance(
        &mut self,
        glide: &mut Glide,
        dt: f32,
        scale: f32,
        gate: Gate,
        tuning: Tuning,
    ) -> Event {
        if self.spring.as_ref().is_some_and(|s| s.holding) {
            return Event::Rolling;
        }
        let side = gate.side;
        let area = rolling_area(gate.work, side);
        let incident = glide.velocity();
        if gate.difficulty == crate::config::settings::Difficulty::Assist {
            self.leg.plan(gate, glide, scale);
        }
        glide.wind(self.breeze);
        let mut scored = None;
        let mut contact = None;
        let (guide, guided_spin) = match &mut self.leg {
            Leg::Guided(route) => {
                let spin = route.spin;
                (Some(route.as_mut() as &mut dyn Guide), Some(spin))
            }
            _ => (None, None),
        };
        let moving = glide.advance_traced(dt, scale, (side, area), tuning, guide, |step, arc| {
            let wall = first_wall(step, area, side);
            let goal = gate
                .hit(step)
                .filter(|(t, _)| wall.is_none_or(|(w, _)| *t <= w));
            let t = goal
                .map(|(t, _)| t)
                .or_else(|| wall.map(|(t, _)| t))
                .unwrap_or(1.);
            let dx = step.to[0] - step.from[0];
            let dy = step.to[1] - step.from[1];
            let spin = guided_spin.unwrap_or(if dx.abs() >= dy.abs() {
                dx.signum()
            } else {
                dy.signum()
            });
            let travel = arc * t;
            self.distance = (self.distance + travel).min(side as f32 * 2.);
            self.angle += spin * (travel / (side as f32 * RADIUS)).to_degrees();
            if let Some((_, quality)) = goal {
                scored = Some(quality);
                return Some(Contact::Goal(t));
            }
            if let Some((fraction, normal)) = wall {
                contact = Some(normal);
                return Some(Contact::Wall { fraction, normal });
            }
            None
        });
        self.velocity = glide.velocity();
        if let Some(score) = scored {
            self.spring = None;
            return Event::Score(score);
        }
        if let Some(normal) = contact {
            // 积分器已把球截在触点并扣除反弹损失。下一段从这里和新速度重新分半区。
            self.leg = Leg::Pending;
            return self.bounce(glide, normal, side, incident, scale);
        }
        if moving {
            return Event::Rolling;
        }
        let p = glide.position();
        glide.fit(gate.work, gate.side);
        let q = glide.position();
        self.return_delta = [p.x - q.x, p.y - q.y];
        Event::Stopped
    }
    fn bounce(
        &mut self,
        glide: &Glide,
        normal: [i32; 2],
        side: i32,
        incident: [f32; 2],
        scale: f32,
    ) -> Event {
        self.distance = 0.;
        let p = glide.position();
        let center = POINT {
            x: p.x + side / 2,
            y: p.y + side / 2,
        };
        let power = std::array::from_fn(|i| {
            if normal[i] == 0 {
                0.
            } else {
                0.115 + 0.18 * ease(incident[i].abs() / (scale * 1800.))
            }
        });
        let hit = Impact {
            normal,
            center,
            power,
        };
        self.spring = Some(Spring {
            hit,
            elapsed: 0.,
            holding: true,
        });
        Event::Bounce(hit)
    }
    pub(super) fn trail(&self, d: f32) -> ([f32; 2], f32) {
        if let Leg::Guided(c) = &self.leg {
            return (c.offset(d), c.spin);
        }
        let [vx, vy] = self.velocity;
        let k = -d / vx.hypot(vy).max(0.001);
        (
            [vx * k, vy * k],
            if vx.abs() >= vy.abs() {
                vx.signum()
            } else {
                vy.signum()
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::cuju::field::Edge;

    #[test]
    fn assist_rechecks_the_new_center_after_each_rebound() {
        use crate::config::settings::Difficulty;
        for scale in [1, 2, 3] {
            let pixels = |x, y| POINT {
                x: (x - 1250) * scale,
                y: (y - 200) * scale,
            };
            let work = RECT {
                left: -1250 * scale,
                top: -200 * scale,
                right: 30 * scale,
                bottom: 560 * scale,
            };
            let mut gate = Gate::new(work, 72 * scale, Edge::Right, 0);
            gate.difficulty = Difficulty::Assist;
            let standard = Gate {
                difficulty: Difficulty::Standard,
                ..gate
            };
            let tune = Tuning {
                strength: 1.25,
                damping: 240.,
                restitution: 0.84,
            };
            let d = scale as f32;
            let start = pixels(50, 242);
            let mut curved = Glide::launch(start, (-316., 1440.), d, tune).unwrap();
            let mut line = curved;
            let mut flight = Flight::default();
            let mut control = Flight::default();
            let mut walls = 0;
            let mut guided = false;
            let mut scored = false;
            let dt = 1. / 120.;
            for _ in 0..460 {
                flight.tick(dt, None);
                control.tick(dt, None);
                let before = curved.velocity();
                let force = before[0].hypot(before[1]);
                let event = flight.advance(&mut curved, dt, d, gate, tune);
                let [vx, vy] = curved.velocity();
                assert!(vx.hypot(vy) <= force + 0.01);
                if walls < 2 {
                    // 第一面是左墙。若错误地沿用甩出点，反弹后的朝向会被误判为面向球门。
                    let ordinary = control.advance(&mut line, dt, d, standard, tune);
                    assert_eq!(
                        std::mem::discriminant(&event),
                        std::mem::discriminant(&ordinary)
                    );
                    assert_eq!(line.precise(), curved.precise());
                    assert_eq!(line.velocity(), curved.velocity());
                    assert!(!matches!(flight.leg, Leg::Guided(_)));
                    if let Event::Bounce(hit) = event {
                        assert_eq!(hit.normal, if walls == 0 { [-1, 0] } else { [0, 1] });
                        assert!(vx.hypot(vy) <= force * tune.restitution + 0.01);
                        let [x, y] = curved.precise();
                        let projection = |x: f32, y: f32| {
                            (gate.target.x as f32 - x) * vx + (gate.target.y as f32 - y) * vy
                        };
                        if walls == 0 {
                            assert!(projection(start.x as f32, start.y as f32) > 0.);
                            assert!(projection(x, y) < 0.);
                        } else {
                            assert!(projection(x, y) > 0.);
                        }
                        walls += 1;
                    }
                } else {
                    guided |= matches!(flight.leg, Leg::Guided(_));
                    if matches!(event, Event::Score(_)) {
                        scored = true;
                        break;
                    }
                    assert!(matches!(event, Event::Rolling));
                }
            }
            assert_eq!(walls, 2);
            assert!(guided && scored);
        }
    }

    #[test]
    fn separating_line_belongs_to_the_assisted_half_on_all_eight_gates() {
        use crate::config::settings::Difficulty;
        let work = RECT {
            left: -1100,
            top: -565,
            right: 880,
            bottom: 900,
        };
        let origin = POINT { x: -184, y: 120 };
        for side in Edge::STRAIGHT.into_iter().chain(Edge::CORNERS) {
            let mut gate = Gate::new(work, 72, side, 150);
            gate.difficulty = Difficulty::Assist;
            let x = (gate.target.x - origin.x) as f32;
            let y = (gate.target.y - origin.y) as f32;
            for tangent in [-1., 1.] {
                for bias in [-0.0001, 0., 0.0001] {
                    let v = (-tangent * y + bias * x, tangent * x + bias * y);
                    let glide = Glide::launch(
                        origin,
                        v,
                        1.,
                        Tuning {
                            strength: 1.,
                            ..Default::default()
                        },
                    )
                    .unwrap();
                    let mut leg = Leg::Pending;
                    leg.plan(gate, &glide, 1.);
                    assert_eq!(matches!(leg, Leg::Guided(_)), bias >= 0., "{side:?} {bias}");
                }
            }
        }
    }

    #[test]
    fn reverse_shot_with_too_little_energy_stops_on_the_original_ray() {
        use crate::config::settings::Difficulty;
        let mut gate = Gate::new(
            RECT {
                left: 0,
                top: 0,
                right: 1280,
                bottom: 760,
            },
            72,
            Edge::Right,
            268,
        );
        gate.difficulty = Difficulty::Assist;
        let t = Tuning {
            strength: 1.,
            damping: 2000.,
            restitution: 0.52,
        };
        let mut g = Glide::launch(POINT { x: 500, y: 340 }, (-200., 0.), 1., t).unwrap();
        let mut flight = Flight::default();
        for _ in 0..30 {
            if matches!(
                flight.advance(&mut g, 1. / 60., 1., gate, t),
                Event::Stopped
            ) {
                break;
            }
        }
        assert_eq!(g.velocity(), [0., 0.]);
        assert!((g.precise()[0] - 490.).abs() < 0.01);
        assert_eq!(g.precise()[1], 340.);
        assert!(matches!(flight.leg, Leg::Straight));
    }

    #[test]
    fn spring_moves_out_from_the_wall_then_settles() {
        assert!(deformation(PRESS) > 0.99 && deformation(0.118) < -0.4 && deformation(0.182) > 0.);
        assert_eq!(deformation(SETTLE + 0.001), 0.);
        let work = RECT {
            left: -1400,
            top: -300,
            right: -300,
            bottom: 700,
        };
        let tune = Tuning {
            strength: 1.,
            damping: 0.,
            restitution: 0.75,
        };
        let gate = Gate::new(work, 72, Edge::Top, 200);
        for axis in 0..2 {
            let mut f = Flight::default();
            let speed = if axis == 0 { (2200., 0.) } else { (0., 2200.) };
            let mut g = Glide::launch(POINT { x: -470, y: 530 }, speed, 1., tune).unwrap();
            let Event::Bounce(hit) = f.advance(&mut g, 0.09, 1., gate, tune) else {
                panic!("未停在撞击点")
            };
            assert_eq!(hit.normal[axis], 1);
            assert_eq!(g.velocity()[axis], -1650.);
            let at = g.position();
            assert_eq!([at.x, at.y][axis], [work.right, work.bottom][axis] - 58);
            f.tick(0.047, None);
            f.advance(&mut g, 0.02, 1., gate, tune);
            assert!(f.squash()[axis] > 0.28 && f.squash()[1 - axis] == 0.);
            assert_eq!(at.x, g.position().x);
            assert_eq!(at.y, g.position().y);
            let mut shown = Frame::new(5, 0, 0, "cuju");
            shown.live[2 + axis] = 0.28;
            f.tick(0.016, Some(shown));
            assert_eq!(f.pinned(), [0, 0]);
            f.advance(&mut g, 0.02, 1., gate, tune);
            assert_eq!([at.x - g.position().x, at.y - g.position().y][axis], 33);
            f.tick(0.075, None);
            assert!(f.squash()[axis] < -0.10);
            f.tick(0.20, None);
            assert_eq!(f.squash(), [0., 0.]);
        }
    }
    #[test]
    fn three_rebounds_before_entering_the_gate_keep_the_actual_count() {
        use crate::services::cuju::Goal;

        let work = RECT {
            left: 0,
            top: 0,
            right: 380,
            bottom: 680,
        };
        let gate = Gate::new(work, 72, Edge::Left, 435);
        let tune = Tuning {
            strength: 1.,
            damping: 0.,
            restitution: 1.,
        };
        let mut glide = Glide::launch(POINT { x: 154, y: 100 }, (2000., 700.), 1., tune).unwrap();
        let mut flight = Flight::default();
        let mut hits = Vec::new();
        for _ in 0..400 {
            flight.tick(1. / 120., None);
            match flight.advance(&mut glide, 1. / 120., 1., gate, tune) {
                Event::Rolling => {}
                Event::Bounce(hit) => hits.push(hit.normal),
                Event::Stopped => panic!("提前停下"),
                Event::Score(accuracy) => {
                    assert_eq!(hits, [[1, 0], [-1, 0], [1, 0]]);
                    assert!(accuracy > 90, "accuracy={accuracy}");
                    let goal = Goal {
                        shot: 1,
                        time: String::new(),
                        accuracy,
                        bounces: hits.len() as u32,
                    };
                    assert_eq!((goal.bounces, goal.points()), (3, 100));
                    return;
                }
            }
        }
        panic!("未进球");
    }

    #[test]
    fn glancing_wall_reflection_enters_the_goal_before_the_next_wall() {
        // 在门右侧约 62 DIP 处先碰上沿，随后以近乎平行的角度横切门内。
        let work = RECT {
            left: -500,
            top: -300,
            right: 500,
            bottom: 400,
        };
        let tune = Tuning {
            strength: 1.,
            damping: 0.,
            restitution: 0.85,
        };
        for dt in [1. / 120., 1. / 60., 1. / 24., 0.10] {
            for edge in Edge::STRAIGHT {
                let gate = Gate::new(work, 72, edge, 240);
                let [nx, ny] = edge.direction();
                for dir in [-1, 1] {
                    let at = POINT {
                        x: gate.target.x + 212 * ny * dir - nx,
                        y: gate.target.y + 212 * nx * dir - ny,
                    };
                    let speed = (
                        (190 * nx - 1900 * ny * dir) as f32,
                        (190 * ny - 1900 * nx * dir) as f32,
                    );
                    let mut glide = Glide::launch(at, speed, 1., tune).unwrap();
                    let mut f = Flight::default();
                    let mut hits = Vec::new();
                    let mut goal = false;
                    for _ in 0..100 {
                        f.tick(dt, None);
                        match f.advance(&mut glide, dt, 1., gate, tune) {
                            Event::Rolling => {}
                            Event::Bounce(hit) => {
                                hits.push(hit.normal);
                                if hits.len() > 1 {
                                    break;
                                }
                            }
                            Event::Score(_) => {
                                goal = true;
                                break;
                            }
                            Event::Stopped => break,
                        }
                    }
                    assert!(goal, "漏判 {edge:?} dt={dt} dir={dir} {hits:?}");
                    assert_eq!(hits, [[nx, ny]]);
                }
            }
        }
    }

    #[test]
    fn fan_goals_require_incoming_arc_and_grade_the_bisector() {
        let work = RECT {
            left: -1500,
            top: -1120,
            right: -200,
            bottom: -100,
        };
        for corner in Edge::CORNERS {
            let gate = Gate::new(work, 144, corner, 0);
            let [nx, ny] = corner.direction();
            let at = |r: f32, q: f32| {
                [
                    gate.target.x as f32 - r * nx as f32,
                    gate.target.y as f32 - q * ny as f32,
                ]
            };
            let step = |from, to| Step {
                from,
                to,
                wall: [false; 2],
            };
            let goal = gate.hit(step(at(130., 130.), at(-4., -4.))).unwrap();
            assert!(goal.0 > 0.7 && goal.0 < 0.88);
            assert_eq!(goal.1, 100);
            assert!(gate.hit(step(at(0., 0.), at(50., 50.))).is_none());
            assert!(gate.hit(step(at(150., 140.), at(110., 0.))).is_none());
            let (_, score) = gate.hit(step(at(210., -15.), at(0., -15.))).unwrap();
            assert!(score < 50);
        }
    }
    #[test]
    fn diagonal_contacts_use_earliest_wall_or_one_corner() {
        let area = RECT {
            left: -60,
            top: 50,
            right: 740,
            bottom: 850,
        };
        let step = |to| Step {
            from: [660., 770.],
            to,
            wall: [true, true],
        };
        assert_eq!(
            first_wall(step([676., 786.]), area, 72),
            Some((0.5, [1, 1]))
        );
        assert_eq!(
            first_wall(step([676., 782.]), area, 72),
            Some((0.5, [1, 0]))
        );
    }
}
