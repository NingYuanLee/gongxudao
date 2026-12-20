//! 桌面蹴鞠的四道边与四个角。球心、触墙点、门框都使用实际工作区内的物理像素。
use super::super::{glide::Step, overlaps, rect_of, wander::Random};
use crate::config::settings::Difficulty;
use windows_sys::Win32::Foundation::{POINT, RECT};

/// 顺时针将原画木窗的窗台朝向所在边。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Edge {
    Bottom,
    Left,
    Top,
    Right,
    BottomLeft,
    TopLeft,
    TopRight,
    BottomRight,
}

impl Edge {
    pub const STRAIGHT: [Self; 4] = [Self::Bottom, Self::Left, Self::Top, Self::Right];
    pub const CORNERS: [Self; 4] = [
        Self::BottomLeft,
        Self::TopLeft,
        Self::TopRight,
        Self::BottomRight,
    ];
    pub fn corner(self) -> bool {
        self as u8 >= 4
    }
    pub fn turns(self) -> usize {
        self as usize % 4
    }
    pub fn angle(self) -> f32 {
        self.turns() as f32 * 90. + if self.corner() { 45. } else { 0. }
    }
    /// 指向屏幕外的两个轴向符号。角门的入射中线沿对角线。
    pub fn direction(self) -> [i32; 2] {
        match self {
            Self::Bottom => [0, 1],
            Self::Left => [-1, 0],
            Self::Top => [0, -1],
            Self::Right => [1, 0],
            Self::BottomLeft => [-1, 1],
            Self::TopLeft => [-1, -1],
            Self::TopRight => [1, -1],
            Self::BottomRight => [1, 1],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Gate {
    pub edge: Edge,
    pub work: RECT,
    pub side: i32,
    pub difficulty: Difficulty,
    // 序仔窗口左上角落在此处时，球心和门心重合。
    pub target: POINT,
}

impl Gate {
    pub fn random(work: RECT, side: i32, island: RECT, actor: RECT, random: &mut Random) -> Self {
        let mut best = None;
        let mut penalty = i32::MAX;
        for _ in 0..40 {
            let pick = random.next() as usize % 16;
            let edge = if pick < 4 {
                Edge::CORNERS[pick]
            } else {
                Edge::STRAIGHT[pick % 4]
            };
            let gate = Self::new(work, side, edge, random.next());
            let bounds = rect_of(gate.origin(), gate.width());
            let cost = 2 * i32::from(overlaps(bounds, island)) + i32::from(overlaps(bounds, actor));
            if cost == 0 {
                return gate;
            }
            if cost < penalty {
                best = Some(gate);
                penalty = cost;
            }
        }
        best.unwrap()
    }
    pub(super) fn new(work: RECT, side: i32, edge: Edge, pick: u32) -> Self {
        let tangent = |lo: i32, hi: i32| {
            let span = (hi - lo - side).max(0);
            let gap = side.min(span / 2);
            lo + gap + (pick % (span - 2 * gap + 1) as u32) as i32
        };
        let x = tangent(work.left, work.right);
        let y = tangent(work.top, work.bottom);
        let right = (work.right - side).max(work.left);
        let bottom = (work.bottom - side).max(work.top);
        let [dx, dy] = edge.direction();
        let target = POINT {
            x: if dx < 0 {
                work.left
            } else if dx > 0 {
                right
            } else {
                x
            },
            y: if dy < 0 {
                work.top
            } else if dy > 0 {
                bottom
            } else {
                y
            },
        };
        Self {
            edge,
            work,
            side,
            difficulty: Difficulty::default(),
            target,
        }
    }
    pub fn same_screen(&self, work: RECT, side: i32) -> bool {
        let a = self.work;
        side == self.side
            && a.left == work.left
            && a.top == work.top
            && a.right == work.right
            && a.bottom == work.bottom
    }
    pub fn width(&self) -> i32 {
        if self.edge.corner() {
            (self.side * 13 + 6) / 12
        } else {
            (self.side * 14 + 5) / 10
        }
    }
    pub fn origin(&self) -> POINT {
        // 原画的透明留白先在栅格阶段对齐。这里将有木沿的一侧直接贴住工作区。
        let width = self.width();
        let [dx, dy] = self.edge.direction();
        let start = |lo: i32, hi: i32, at: i32, dir: i32| {
            if dir < 0 {
                lo
            } else if dir > 0 {
                hi - width
            } else {
                at + (self.side - width) / 2
            }
        };
        POINT {
            x: start(self.work.left, self.work.right, self.target.x, dx),
            y: start(self.work.top, self.work.bottom, self.target.y, dy),
        }
    }

    /// 四分之一圆的入球轨迹与弧线做连续相交测试。中线满分，沿任一木沿滚入时降分。
    fn corner_hit(&self, s: Step) -> Option<(f32, u8)> {
        let [nx, ny] = self.edge.direction();
        let x = if nx < 0 {
            self.work.left
        } else {
            self.work.right
        };
        let y = if ny < 0 {
            self.work.top
        } else {
            self.work.bottom
        };
        let half = self.side as f32 * 0.5;
        let px = s.from[0] + half - x as f32;
        let py = s.from[1] + half - y as f32;
        let dx = s.to[0] - s.from[0];
        let dy = s.to[1] - s.from[1];
        let dot = px * dx + py * dy;
        if dot >= 0. {
            return None;
        }
        let radius = self.side as f32
            * match self.difficulty {
                Difficulty::Challenge => 0.947,
                Difficulty::Standard => 1.035,
                Difficulty::Assist => 1.15,
            };
        let a = dx * dx + dy * dy;
        let c = px * px + py * py - radius * radius;
        let delta = dot * dot - a * c;
        if delta < 0. {
            return None;
        }
        let t = if c <= 0. {
            0.
        } else {
            c / (-dot + delta.sqrt())
        };
        if t > 1. {
            return None;
        }
        let error =
            ((px + t * dx).abs() - (py + t * dy).abs()).abs() * std::f32::consts::FRAC_1_SQRT_2;
        let accuracy = (1. - error / self.tolerance()).clamp(0., 1.);
        Some((t, (accuracy * 100.).round() as u8))
    }
    /// 每局瞄准时锁定档位。
    fn tolerance(self) -> f32 {
        self.side as f32
            * match self.difficulty {
                Difficulty::Challenge => 0.44,
                Difficulty::Standard => 0.62,
                Difficulty::Assist => 0.76,
            }
    }
    /// 直门同时接受正面穿线、沿墙侧切，以及反弹后进入拱内的球。
    pub fn hit(&self, s: Step) -> Option<(f32, u8)> {
        if self.edge.corner() {
            return self.corner_hit(s);
        }
        let dir = self.edge.direction();
        let axis = usize::from(dir[0] == 0);
        let sign = dir[axis] as f32;
        let center = [self.target.x as f32, self.target.y as f32];
        let dist = (center[axis] - s.from[axis]) * sign;
        let travel = (s.to[axis] - s.from[axis]) * sign;
        let cross = 1 - axis;
        let offset = s.from[cross] - center[cross];
        let across = s.to[cross] - s.from[cross];
        let radius = self.tolerance();
        let score = |t: f32| {
            let quality = (1. - (offset + across * t).abs() / radius).clamp(0., 1.);
            (t, (quality * 100.).round() as u8)
        };

        // 迎面到达时仍在门线上取准度。即使被切成很多小步，也不提前在拱顶截走正中的球。
        if travel > 0. {
            let plane = dist.max(0.) / travel;
            if (offset + plane * across).abs() <= radius {
                return (plane <= 1.).then(|| score(plane));
            }
        }
        // 球越过门线之后仍有一段路才贴墙。连同反弹后的这段路，一起检测从两侧进入的时刻。
        let inward = -offset.signum() * across;
        if inward <= 0. {
            return None;
        }
        let side = (offset.abs() - radius) / inward;
        if (0.0..=1.0).contains(&side) && dist - travel * side <= 0. {
            return Some(score(side));
        }

        // 横切木拱的内侧时，门线与拱顶之间也有开口。两侧随离墙距离收窄，
        // 过拱顶、从里面离开、方向背离中线都不触发。使用线段交点，不抽帧检查球心。
        let reach = self.side as f32 * 0.30;
        let slope = radius / reach;
        let approach = inward + travel * slope;
        if inward <= travel.abs() || approach <= 0. {
            return None;
        }
        let t = (offset.abs() + dist * slope - radius) / approach;
        ((0.0..=1.0).contains(&t) && dist - travel * t >= 0. && offset.abs() >= t * inward)
            .then(|| score(t))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn work() -> RECT {
        RECT {
            left: -1920,
            top: -170,
            right: 0,
            bottom: 910,
        }
    }
    #[test]
    fn glancing_entries_cover_both_sides_without_counting_departures() {
        for edge in Edge::STRAIGHT {
            for level in [
                Difficulty::Assist,
                Difficulty::Standard,
                Difficulty::Challenge,
            ] {
                for n in [72, 90, 108, 144, 180, 216] {
                    let mut gate = Gate::new(work(), n, edge, 230);
                    gate.difficulty = level;
                    let [nx, ny] = edge.direction().map(|v| v as f32);
                    for dir in [-1., 1.] {
                        let at = |depth: f32, offset: f32| {
                            let v = offset * dir * gate.tolerance();
                            let u = depth * n as f32;
                            [
                                gate.target.x as f32 + v * ny - u * nx,
                                gate.target.y as f32 + v * nx - u * ny,
                            ]
                        };
                        let step = |from, to| Step {
                            from,
                            to,
                            wall: [false; 2],
                        };
                        // 反弹后的速度法向分量已反转，仍会从侧面切进门内。
                        let (t, _) = gate
                            .hit(step(at(-0.18, 1.2), at(-0.13, 0.7)))
                            .expect("斜弹进洞");
                        assert!((t - 0.4).abs() < 0.001);
                        assert!(gate.hit(step(at(-0.03, 1.1), at(-0.12, 0.85))).is_some());
                        assert!(gate.hit(step(at(0.12, 1.3), at(0.12, -1.3))).is_some());
                        assert!(gate.hit(step(at(0.38, 1.4), at(0.38, -1.4))).is_none());
                        assert!(gate.hit(step(at(-0.1, 0.1), at(0.3, 0.65))).is_none());
                        assert!(gate.hit(step(at(-0.18, 1.1), at(-0.1, 1.4))).is_none());
                        assert!(gate.hit(step(at(0., 0.), at(0., 0.))).is_none());
                    }
                }
            }
        }
    }

    #[test]
    fn difficulty_allows_grazing_and_keeps_corner_sills_compact() {
        for edge in Edge::STRAIGHT.into_iter().chain(Edge::CORNERS) {
            let mut g = Gate::new(work(), 72, edge, 40);
            assert_eq!(g.difficulty, Difficulty::Standard);
            assert_eq!(g.width(), if edge.corner() { 78 } else { 101 });
            let [nx, ny] = edge.direction();
            let at = |offset: f32| {
                let [a, b] = [nx as f32, ny as f32];
                let base = [g.target.x as f32, g.target.y as f32];
                let p = if edge.corner() {
                    let d = offset * std::f32::consts::FRAC_1_SQRT_2 - 36.;
                    [base[0] - d * a, base[1] - d * b]
                } else {
                    [base[0] + offset * b, base[1] + offset * a]
                };
                Step {
                    from: [p[0] - 40. * a, p[1] - 40. * b],
                    to: p,
                    wall: [false; 2],
                }
            };
            let near = at(if edge.corner() { 71. } else { 40. });
            let far = at(if edge.corner() { 80. } else { 51. });
            assert!(g.hit(near).is_some() && g.hit(far).is_none());
            g.difficulty = Difficulty::Assist;
            assert!(g.hit(near).is_some() && g.hit(far).is_some());
            g.difficulty = Difficulty::Challenge;
            assert!(g.hit(near).is_none() && g.hit(far).is_none());
        }
    }
    #[test]
    fn scoring_uses_precise_crossing_and_not_end_of_tick() {
        for (edge, normal) in [
            (Edge::Bottom, [0., 1.]),
            (Edge::Left, [-1., 0.]),
            (Edge::Top, [0., -1.]),
            (Edge::Right, [1., 0.]),
        ] {
            let mut gate = Gate::new(work(), 144, edge, 408);
            gate.difficulty = Difficulty::Challenge;
            let mut p = [gate.target.x as f32, gate.target.y as f32];
            let line = |p: [f32; 2]| {
                let dir = [
                    normal[0] * 20. + normal[1] * 4.,
                    normal[1] * 20. + normal[0] * 4.,
                ];
                Step {
                    from: [p[0] - dir[0], p[1] - dir[1]],
                    to: [p[0] + dir[0], p[1] + dir[1]],
                    wall: [true, true],
                }
            };
            let step = line(p);
            assert_eq!(gate.hit(step), Some((0.5, 100)));
            assert_eq!(
                gate.hit(Step {
                    from: step.to,
                    to: step.from,
                    ..step
                }),
                None
            );
            for i in 0..2 {
                p[i] += normal[1 - i] * 60.;
            }
            assert_eq!(gate.hit(line(p)), Some((0.5, 5)));
            for i in 0..2 {
                p[i] += normal[1 - i] * 5.;
            }
            assert_eq!(gate.hit(line(p)), None);
        }
    }
    #[test]
    fn gate_keeps_island_clear_and_reaches_every_edge() {
        let mut random = Random::new();
        let cover = RECT {
            left: -1200,
            top: -170,
            right: -750,
            bottom: -80,
        };
        let actor = rect_of(POINT { x: -220, y: 670 }, 144);
        let mut edges = [false; 8];
        for i in 0..512 {
            // 右下角有序仔时必须避开它，移走后验证四角都能选到。
            let actor = if i < 256 {
                actor
            } else {
                rect_of(POINT { x: -860, y: 420 }, 144)
            };
            let g = Gate::random(work(), 144, cover, actor, &mut random);
            let r = rect_of(g.origin(), g.width());
            assert!(!overlaps(r, cover) && !overlaps(r, actor));
            if i < 256 {
                assert_ne!(g.edge, Edge::BottomRight);
            }
            let b = rect_of(g.target, g.side);
            assert!(
                b.left >= work().left
                    && b.right <= work().right
                    && b.top >= work().top
                    && b.bottom <= work().bottom
            );
            edges[g.edge as usize] = true;
        }
        assert!(edges.into_iter().all(|v| v));
    }
}
