//! 进球后的计分签与短促星芒。只使用这一球的计分结果，独立于角色和木窗的播放时间。
use super::{
    ease,
    field::{Edge, Gate},
    ink::{ink, number, Stroke},
    portal::Layer,
};
use crate::{
    pet::{caption::Caption, overlaps, FREE_SIDE},
    services::cuju::Goal,
};
use roxmltree::{Document, Node};
use std::time::Instant;
use tiny_skia::{Color, Pixmap, PixmapMut, PixmapPaint, Transform};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    UI::WindowsAndMessaging::{GetWindowRect, IsWindowVisible},
};

#[cfg(test)]
mod tests;

const ART: &str = include_str!("../../../art/original/character/review/cuju-score.svg");
const SECONDS: f32 = 2.05;
const END_BURST: f32 = 0.80;
const FADE: f32 = 1.63;
const HZ: f32 = 30.;

struct Layout {
    bounds: RECT,
    center: POINT,
    tag: POINT,
    width: i32,
    height: i32,
    scale: f32,
    below: bool,
    edge: Edge,
}
impl Layout {
    fn new(gate: Gate, island: RECT, w: f32, h: f32) -> Self {
        let work = gate.work;
        let scale = (gate.side as f32 / FREE_SIDE as f32)
            .min((work.right - work.left) as f32 / (w + 12.))
            .min((work.bottom - work.top) as f32 / 204.);
        let px = |n: f32| (scale * n).round() as i32;
        let width = px(w);
        let height = px(h);
        let margin = px(5.);
        let cx = gate.target.x + gate.side / 2;
        let cy = gate.target.y + gate.side / 2;
        let left = work.left + margin;
        let right = (work.right - margin - width).max(left);
        let top = work.top + margin + px(10.);
        let bottom = (work.bottom - margin - height - px(10.)).max(top);
        let x = (cx - width / 2).clamp(left, right);
        let gap = px(if gate.edge.corner() { 59. } else { 56. });
        let upper = cy - gap - height;
        let lower = cy + gap;
        // 先在洞口正上方留出一整段漂移空间。被主岛占用时优先就近挪开，
        // 不能为了避开漂移起点的透明边角，把字挪到屏幕另一端。
        let mut options = Vec::with_capacity(10);
        for (y, below) in [(upper, false), (lower, true)] {
            let from = px(if below { 16. } else { 9. });
            let to = px(if below { 9. } else { 16. });
            for (x0, y0) in [
                (x, y),
                (island.left - width - margin, y),
                (island.right + margin, y),
                (x, island.top - margin - height - to),
                (x, island.bottom + margin + from),
            ] {
                let x0 = x0.clamp(left, right);
                let y0 = y0.clamp(top, bottom);
                let swept = RECT {
                    left: x0,
                    top: y0 - from,
                    right: x0 + width,
                    bottom: y0 + height + to,
                };
                // 移到主岛上沿时最多偏移一张签的宽度，水平仍需靠近洞口。
                if (x0 - x).abs() > width / 2 || (y0 - y.clamp(top, bottom)).abs() > width {
                    continue;
                }
                let blocked = overlaps(swept, island);
                let covers_ball = if below {
                    y0 < cy + gate.side / 2
                } else {
                    y0 + height > cy - gate.side / 2
                };
                let error = (y0 - y).abs() + (x0 - x).abs() + i32::from(below) * px(14.);
                options.push(((covers_ball, blocked, error), x0, y0, below));
            }
        }
        let (_, x, y, below) = options.into_iter().min_by_key(|choice| choice.0).unwrap();
        let reach = px(84.);
        let bounds = RECT {
            left: (cx - reach).min(x).max(work.left),
            right: (cx + reach).max(x + width).min(work.right),
            top: (cy - reach).min(y - px(17.)).max(work.top),
            bottom: (cy + reach).max(y + height + px(17.)).min(work.bottom),
        };
        Self {
            bounds,
            center: POINT {
                x: cx - bounds.left,
                y: cy - bounds.top,
            },
            tag: POINT {
                x: x - bounds.left,
                y: y - bounds.top,
            },
            width,
            height,
            scale,
            below,
            edge: gate.edge,
        }
    }
    fn tag_y(&self, t: f32) -> i32 {
        let a = (t / 0.32).clamp(0., 1.);
        let drift = 16. * (1. - a).powi(3)
            - 2.1 * (std::f32::consts::PI * a).sin()
            - 9. * ease((t - FADE) / (SECONDS - FADE));
        self.tag.y + ((if self.below { -drift } else { drift }) * self.scale).round() as i32
    }
}

struct Spark {
    paths: Vec<Stroke>,
    // 以底边球门为原点，零向量表示弧光，其他组从洞口沿母稿指示的方向飞散。
    end: Option<(f32, f32)>,
    delay: f32,
    spin: f32,
}
impl Spark {
    fn from(n: Node) -> Self {
        let end = n.attribute("transform").map(|s| {
            let coords = s
                .strip_prefix("translate(")
                .unwrap()
                .strip_suffix(')')
                .unwrap();
            let (x, y) = coords.split_once(' ').unwrap();
            (x.parse().unwrap(), y.parse().unwrap())
        });
        Self {
            paths: n
                .children()
                .filter(|p| p.has_tag_name("path"))
                .map(Stroke::from)
                .collect(),
            end,
            delay: end.map_or(0., |_| number(n, "data-delay")),
            spin: end.map_or(0., |_| number(n, "data-spin")),
        }
    }
    fn draw(&self, dst: &mut PixmapMut, l: &Layout, t: f32) {
        let a = l.edge.angle();
        let (dx, dy, s, theta, alpha) = if let Some((x, y)) = self.end {
            let u = ((t - self.delay) / 0.64).clamp(0., 1.);
            if u <= 0. || u >= 1. {
                return;
            }
            let travel = 1. - 0.69 * (1. - u).powi(3);
            let (sin, cos) = a.to_radians().sin_cos();
            let size = ease(u / 0.18) * (1. - 0.65 * ease((u - 0.55) / 0.45));
            (
                (x * cos - y * sin) * travel,
                (x * sin + y * cos) * travel + 14. * u * u,
                size,
                self.spin * (u - 0.35),
                1. - ease((u - 0.47) / 0.53),
            )
        } else {
            let u = (t / 0.39).clamp(0., 1.);
            if u >= 1. {
                return;
            }
            (
                0.,
                0.,
                0.52 + 0.55 * (1. - (1. - u).powi(3)),
                a + 12. * (u - 0.5),
                1. - ease((u - 0.20) / 0.80),
            )
        };
        let ts = Transform::from_scale(l.scale * s, l.scale * s)
            .post_rotate(theta)
            .post_translate(
                l.center.x as f32 + dx * l.scale,
                l.center.y as f32 + dy * l.scale,
            );
        for path in &self.paths {
            path.draw(dst, ts, alpha);
        }
    }
}

struct Art {
    layout: Layout,
    plate: Pixmap,
    sparks: Vec<Spark>,
}
impl Art {
    unsafe fn new(gate: Gate, island: RECT, goal: &Goal) -> Result<Self, String> {
        let svg = Document::parse(ART).map_err(|e| e.to_string())?;
        let group = |id: &str| {
            svg.descendants()
                .find(|n| n.attribute("id") == Some(id))
                .unwrap()
        };
        let tag = group("cuju-result");
        let layout = Layout::new(
            gate,
            island,
            number(tag, "data-width"),
            number(tag, "data-height"),
        );
        let mut plate =
            Pixmap::new(layout.width as u32, layout.height as u32).ok_or("无效计分签尺寸")?;
        let s = layout.scale;
        for n in tag.descendants().filter(|p| p.is_element()) {
            if n.has_tag_name("path") {
                Stroke::from(n).draw(&mut plate.as_mut(), Transform::from_scale(s, s), 1.);
            } else if n.has_tag_name("text") {
                let px = |k| (number(n, k) * s).round() as i32;
                let label = match n.attribute("id") {
                    Some("cuju-grade") => goal.grade().to_owned(),
                    Some("cuju-points") => format!("{} 分", goal.points()),
                    Some("cuju-hits") => format!("碰撞 {} 次", goal.bounces),
                    _ => continue,
                };
                let mut size = px("font-size");
                if n.attribute("id") == Some("cuju-hits") {
                    let len = goal.bounces.to_string().len() as f32;
                    size = size.min((s * 65. / (3.5 + len * 0.65)) as i32);
                }
                let caption = Caption::new(layout.width, layout.height, size.max(1), 700)?;
                caption.place(&mut plate, &label, px("x"), px("y"), ink(n));
            }
        }
        let sparks = group("cuju-burst")
            .children()
            .filter(|n| n.has_tag_name("g"))
            .map(Spark::from)
            .collect();
        Ok(Self {
            layout,
            plate,
            sparks,
        })
    }
    fn draw(&self, mut canvas: PixmapMut, t: f32) {
        canvas.fill(Color::TRANSPARENT);
        let l = &self.layout;
        if t < END_BURST {
            for spark in &self.sparks {
                spark.draw(&mut canvas, l, t);
            }
        }
        let paint = PixmapPaint {
            opacity: ease(t / 0.13),
            ..Default::default()
        };
        canvas.draw_pixmap(
            l.tag.x,
            l.tag_y(t),
            self.plate.as_ref(),
            &paint,
            Transform::identity(),
            None,
        );
    }
}

pub(in crate::pet) struct Feedback {
    layer: Layer,
    art: Art,
    start: Instant,
    last: u32,
}

impl Feedback {
    pub(super) unsafe fn start(
        owner: HWND,
        pet: HWND,
        gate: Gate,
        goal: &Goal,
    ) -> Result<Self, String> {
        let mut island = RECT::default();
        GetWindowRect(owner, &mut island);
        let art = Art::new(gate, island, goal)?;
        let mut layer = Layer::score(owner, pet, art.layout.bounds)?;
        art.draw(layer.canvas(), 0.);
        if !layer.show(255) {
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(Self {
            layer,
            art,
            start: Instant::now(),
            last: 0,
        })
    }
    pub(in crate::pet) unsafe fn update(&mut self) -> bool {
        let t = self.start.elapsed().as_secs_f32();
        if t >= SECONDS || IsWindowVisible(self.layer.hwnd) == 0 {
            return false;
        }
        let phase = if (END_BURST..FADE).contains(&t) {
            END_BURST
        } else {
            t
        };
        let frame = (phase * HZ) as u32;
        if frame == self.last {
            return true;
        }
        self.last = frame;
        self.art.draw(self.layer.canvas(), t);
        self.layer
            .show(((1. - ease((t - FADE) / (SECONDS - FADE))) * 255.).round() as u8)
    }
}
