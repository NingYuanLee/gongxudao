//! 二级情景菜单的屏幕几何。中心留给序仔，外圈受当前显示器工作区约束。
use super::{scenes, Item, Target, GROUPS};
use crate::pet::scale;
use windows_sys::Win32::Foundation::{POINT, RECT};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Dot {
    pub x: i32,
    pub y: i32,
}
impl From<POINT> for Dot {
    fn from(p: POINT) -> Self {
        Self { x: p.x, y: p.y }
    }
}
impl Dot {
    pub fn shift(self, x: i32, y: i32) -> Self {
        Self {
            x: self.x + x,
            y: self.y + y,
        }
    }
    fn orbit(self, d: u32, angle: f32, radius: i32) -> Self {
        let (s, c) = angle.to_radians().sin_cos();
        let r = scale(radius, d) as f32;
        self.shift((r * c).round() as i32, (r * s).round() as i32)
    }
    pub fn distance(self, p: Self) -> f32 {
        ((self.x - p.x) as f32).hypot((self.y - p.y) as f32)
    }
    // 间隙只延续悬停，不作为按钮的点击范围。
    fn near_line(self, a: Self, b: Self, r: f32) -> bool {
        let (x, y) = ((b.x - a.x) as f32, (b.y - a.y) as f32);
        let (u, v) = ((self.x - a.x) as f32, (self.y - a.y) as f32);
        let t = ((x * u + y * v) / (x * x + y * y).max(1.)).clamp(0., 1.);
        (u - x * t).hypot(v - y * t) <= r
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Anchor {
    pub center: Dot,
    pub dpi: u32,
    pub work: [i32; 4],
}
impl Anchor {
    pub fn new(center: Dot, work: RECT, dpi: u32) -> Self {
        let [w, h] = [work.right - work.left, work.bottom - work.top];
        // 仅在很小的工作区缩小菜单，保持序仔自身的缩放。
        let dpi = dpi.min((w.min(h) * 96 / 452).max(48) as u32);
        Self {
            center,
            dpi,
            work: [work.left, work.top, work.right, work.bottom],
        }
    }
    fn fits(self, p: Dot, margin: i32) -> bool {
        let [l, t, r, b] = self.work;
        let pad = scale(margin, self.dpi);
        p.x >= l + pad && p.x <= r - pad && p.y >= t + pad && p.y <= b - pad
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Button {
    pub at: Dot,
    pub item: Item,
}
impl Button {
    pub fn hit(self, p: Dot, d: u32, hot: Option<Target>) -> Option<Target> {
        let x = (p.x - self.at.x) as f32 * 96. / d as f32;
        let y = (p.y - self.at.y) as f32 * 96. / d as f32;
        if self.item == Item::Follow {
            return (x.abs() <= 33. && y.abs() <= 12.).then(|| self.item.main());
        }
        if let Item::Scene(_, second) = self.item {
            if (x - 17.).hypot(y + 16.) <= 10.5 {
                return Some(Target::Play(second));
            }
        }
        (x.hypot(y) <= 22.5
            || ((13.0..=32.).contains(&y)
                && x.abs()
                    <= self.item.label_width(hot).max(self.item.label_width(None)) as f32 / 2.))
            .then(|| self.item.main())
    }
}

pub(super) fn hit(buttons: &[Button], p: Dot, d: u32, hot: Option<Target>) -> Option<Target> {
    buttons.iter().rev().find_map(|b| b.hit(p, d, hot))
}

#[derive(Debug)]
pub(super) struct Layout {
    pub anchor: Anchor,
    pub buttons: Vec<Button>,
    pub group: Option<usize>,
    angles: [f32; GROUPS.len() + 1],
    radius: i32,
}

impl Layout {
    pub fn new(anchor: Anchor, show_follow: bool) -> Self {
        let d = anchor.dpi;
        let c = anchor.center;
        // 心情在上，对话在下。贴边或贴角时六枚图标向工作区内展开。
        let ring = (96, [210., 330., 150., 30., 270., 90.]);
        let mut choices = vec![ring];
        let [l, t, r, b] = anchor.work;
        let mut inward = [
            (r - c.x, 0.),
            (b - c.y, 90.),
            (c.x - l, 180.),
            (c.y - t, 270.),
        ];
        inward.sort_by_key(|v| std::cmp::Reverse(v.0));
        for (_, dir) in inward {
            choices.push((116, [-90., -54., 54., 90., -18., 18.].map(|q| q + dir)))
        }
        for dir in [0., 90., 180., 270.] {
            choices.push((208, [0., 18., 72., 90., 36., 54.].map(|q| q + dir)))
        }
        let (radius, angles) = choices
            .into_iter()
            .find(|(r, a)| a.iter().all(|q| anchor.fits(c.orbit(d, *q, *r), 34)))
            .unwrap_or(ring);
        let mut buttons = Vec::with_capacity(GROUPS.len() + 10);
        for (n, angle) in angles.iter().enumerate() {
            buttons.push(Button {
                at: c.orbit(d, *angle, radius),
                item: if n == GROUPS.len() {
                    Item::Chat
                } else {
                    Item::Group(n)
                },
            });
        }
        if show_follow {
            let y = if c.y + scale(60, d) <= b { 47 } else { -47 };
            buttons.push(Button {
                at: c.shift(0, scale(y, d)),
                item: Item::Follow,
            });
        }
        Self {
            anchor,
            buttons,
            angles,
            radius,
            group: None,
        }
    }

    fn fan(&self, index: usize) -> Vec<Dot> {
        let Anchor {
            center: c, dpi: d, ..
        } = self.anchor;
        let r = self.radius + 73;
        let at = self.buttons[index].at;
        // 两道短弧，每道四枚。转动扇面让出任务栏和相邻屏幕，图标和字始终正立。
        let angles = |r: i32| 2. * (36.0 / r as f32).asin().to_degrees();
        let inner = angles(r);
        let outer = angles(r + 73);
        for n in 0..72 {
            let turn = ((n + 1) / 2) as f32 * if n % 2 == 0 { -5. } else { 5. };
            let a = self.angles[index] + turn;
            let mut points = [Dot::default(); 8];
            for (i, p) in points.iter_mut().enumerate() {
                let (radius, step) = if i < 4 { (r, inner) } else { (r + 73, outer) };
                *p = c.orbit(d, a + ((i % 4) as f32 - 1.5) * step, radius);
            }
            if points.iter().all(|p| self.anchor.fits(*p, 37)) {
                return points.to_vec();
            }
        }
        // 窄工作区可能放不下完整扇面。优先使用离选中分类近的空位，保留每个点击目标。
        let [l, t, right, bottom] = self.anchor.work;
        let pad = scale(37, d);
        let step = scale(65, d);
        let mut free = Vec::new();
        for x in 0..=(right - l - 2 * pad) / step {
            for y in 0..=(bottom - t - 2 * pad) / step {
                let p = Dot {
                    x: l + pad + x * step,
                    y: t + pad + y * step,
                };
                if c.distance(p) > scale(77, d) as f32
                    && self
                        .buttons
                        .iter()
                        .all(|k| p.distance(k.at) >= scale(65, d) as f32)
                {
                    free.push(p);
                }
            }
        }
        free.sort_by_key(|p| p.distance(at) as i32);
        free.truncate(8);
        free.sort_by_key(|p| (p.y, p.x));
        free
    }

    pub fn expand(&mut self, index: usize) {
        assert!(index < GROUPS.len());
        self.buttons
            .retain(|button| !matches!(button.item, Item::Scene(..)));
        let points = self.fan(index);
        self.buttons.extend(
            points
                .into_iter()
                .zip(scenes(index))
                .map(|(at, item)| Button { at, item }),
        );
        self.group = Some(index);
    }
    pub fn nearby(&self, p: Dot) -> bool {
        let d = self.anchor.dpi;
        let c = self.anchor.center;
        let radius = scale(39, d) as f32;
        if p.distance(c) < scale(45, d) as f32 {
            return true;
        }
        self.buttons.iter().any(|b| {
            let start = match (self.group, b.item) {
                (Some(group), Item::Scene(..)) => self.buttons[group].at,
                _ => c,
            };
            p.near_line(start, b.at, radius)
        })
    }
}
