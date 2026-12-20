//! 透明菜单的绘图缓存。按按钮状态重画小图，展开结束后不再提交相同画面。
use super::{
    layout::{Button, Dot},
    Item, Open, Target,
};
use crate::{
    icons::scene,
    pet::{caption::Caption, scale, Surface},
};
use std::slice;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};
use windows_sys::Win32::Foundation::*;

const INK: u32 = 0x123e3c;
const PAPER: u32 = 0xfff9e6;
const TEAL: u32 = 0x186256;
const GOLD: u32 = 0xffca58;

fn pen(rgb: u32, alpha: u8) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, alpha);
    p
}

struct Card<'a> {
    p: &'a mut Pixmap,
    ts: Transform,
}
impl Card<'_> {
    fn disc(&mut self, x: f32, y: f32, r: f32, c: u32, alpha: u8) {
        let p = PathBuilder::from_circle(x, y, r).unwrap();
        self.p
            .fill_path(&p, &pen(c, alpha), FillRule::Winding, self.ts, None)
    }
    fn tag(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32, edge: u32) {
        let (l, r, t, b) = (x - w / 2., x + w / 2., y - h / 2., y + h / 2.);
        let a = h / 2.;
        let mut q = PathBuilder::new();
        q.move_to(l + a, t);
        q.line_to(r - a, t);
        q.cubic_to(r + a * 0.33, t, r + a * 0.33, b, r - a, b);
        q.line_to(l + a, b);
        q.cubic_to(l - a * 0.33, b, l - a * 0.33, t, l + a, t);
        q.close();
        let shape = q.finish().unwrap();
        self.p
            .fill_path(&shape, &pen(c, 255), FillRule::Winding, self.ts, None);
        self.p.stroke_path(
            &shape,
            &pen(edge, 255),
            &Stroke {
                width: 1.25,
                ..Default::default()
            },
            self.ts,
            None,
        )
    }
    fn plate(&mut self, key: SpriteKey) {
        let hot = key.hot.is_some();
        let active = key.selected.is_some();
        let ring = if active || hot {
            GOLD
        } else if key.light {
            PAPER
        } else {
            0xabe6ce
        };
        let paper = match key.item {
            Item::Group(0) => 0xffefbd,
            Item::Group(1) => 0xcaf1d9,
            Item::Group(2) => 0xdbeefa,
            Item::Group(3) => 0xffdfcc,
            Item::Group(4) => 0xffdeeb,
            Item::Chat => 0xe5e1ff,
            _ if hot => 0xffefb9,
            _ => PAPER,
        };
        let r = if hot { 22. } else { 20.6 };
        self.disc(0., 2., r + 1.8, INK, 38);
        self.disc(0., 1.2, r + 0.8, INK, 85);
        self.disc(0., 0., r + 0.6, INK, 255);
        self.disc(0., 0., r - 0.9, ring, 255);
        self.disc(
            0.,
            0.,
            r - 2.5,
            if active || hot { 0xeaa54b } else { 0xb2ceaf },
            255,
        );
        self.disc(0., -0.6, r - 3., paper, 255);
        let extent = if hot { 32. } else { 30. };
        let art = Transform::from_scale(extent / 32., extent / 32.)
            .post_translate(-extent / 2., -extent / 2. - 1.3)
            .post_concat(self.ts);
        scene::draw(self.p, art, key.item.key());
        if let Item::Scene(_, second) = key.item {
            let accent =
                key.hot == Some(Target::Play(second)) || key.selected == Some(Target::Play(second));
            self.disc(17., -15., 9.6, INK, 48);
            self.disc(17., -16., 9.35, INK, 255);
            self.disc(
                17.,
                -16.,
                8.05,
                if accent {
                    GOLD
                } else if key.light {
                    0xe1f7e3
                } else {
                    TEAL
                },
                255,
            );
            self.disc(
                17.,
                -16.,
                6.5,
                if accent {
                    GOLD
                } else if key.light {
                    PAPER
                } else {
                    TEAL
                },
                255,
            );
            let mut two = PathBuilder::new();
            two.move_to(14.1, -18.3);
            two.cubic_to(14.6, -21.7, 20.5, -21.4, 19.6, -17.7);
            two.quad_to(19.3, -16.2, 14., -12.2);
            two.quad_to(17.6, -12.1, 20., -12.5);
            let style = Stroke {
                width: 1.95,
                line_cap: tiny_skia::LineCap::Round,
                line_join: tiny_skia::LineJoin::Round,
                ..Default::default()
            };
            self.p.stroke_path(
                &two.finish().unwrap(),
                &pen(if accent || key.light { INK } else { PAPER }, 255),
                &style,
                self.ts,
                None,
            );
        }
        if active {
            self.disc(-16., -14., 5.1, INK, 255);
            self.disc(-16., -14., 3.8, GOLD, 255);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SpriteKey {
    item: Item,
    light: bool,
    hot: Option<Target>,
    selected: Option<Target>,
}
impl SpriteKey {
    unsafe fn draw(self, d: u32, caption: &mut Option<Caption>) -> Result<Pixmap, String> {
        let half = scale(40, d);
        let unit = d as f32 / 96.;
        let ts = Transform::from_scale(unit, unit).post_translate(half as f32, half as f32);
        let mut tile = Pixmap::new((half * 2) as u32, (half * 2) as u32).ok_or("菜单图标")?;
        let label = self.item.label(self.hot);
        let focus = self.hot.is_some();
        let (base, ink, edge) = if focus {
            (GOLD, INK, INK)
        } else if self.light {
            (PAPER, INK, TEAL)
        } else {
            (INK, PAPER, 0x98dbc0)
        };
        let mut b = Card { p: &mut tile, ts };
        let (x, y) = if self.item == Item::Follow {
            b.tag(0., 0., 66., 22., base, edge);
            scene::draw(
                b.p,
                Transform::from_scale(0.5, 0.5)
                    .post_translate(-29., -8.)
                    .post_concat(ts),
                "follow",
            );
            (6, 0)
        } else {
            b.plate(self);
            let width = self.item.label_width(self.hot) as f32;
            b.tag(0., 22., width, 17., base, edge);
            (0, 22)
        };
        if caption.is_none() {
            *caption = Some(Caption::new(half * 2, scale(24, d), scale(11, d), 600)?);
        }
        caption.as_ref().unwrap().place(
            &mut tile,
            label,
            half + scale(x, d),
            half + scale(y, d),
            ink,
        );
        // 小图只交换一次通道。后续合成直接写入 Windows 的预乘 BGRA。
        for px in tile.data_mut().as_chunks_mut::<4>().0 {
            px.swap(0, 2)
        }
        Ok(tile)
    }
}

pub(super) struct Frame {
    pub surface: Surface,
    pub pos: POINT,
    pub size: SIZE,
    pub buttons: Vec<Button>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Phase {
    enter: u8,
    open: u8,
    light: bool,
    group: Option<usize>,
    hot: Option<Target>,
    selected: Option<Target>,
}

// 已经是预乘 BGRA，无需让矢量管线再对整张透明小图做一次纹理取样。
fn blit(dst: &mut [u8], stride: usize, x: i32, y: i32, src: &Pixmap, alpha: u8) {
    let w = src.width() as usize;
    let h = src.height() as usize;
    let width = stride / 4;
    let height = dst.len() / stride;
    let sx = (-x).max(0) as usize;
    let sy = (-y).max(0) as usize;
    let dx = x.max(0) as usize;
    let dy = y.max(0) as usize;
    let cols = w.saturating_sub(sx).min(width.saturating_sub(dx));
    let rows = h.saturating_sub(sy).min(height.saturating_sub(dy));
    if cols == 0 || rows == 0 {
        return;
    }
    let input = src.data().as_chunks::<4>().0;
    let output = dst.as_chunks_mut::<4>().0;
    for j in 0..rows {
        let a = (sy + j) * w + sx;
        let b = (dy + j) * width + dx;
        let row = &input[a..a + cols];
        let target = &mut output[b..b + cols];
        for (p, q) in row.iter().zip(target) {
            if p[3] == 0 {
                continue;
            }
            if alpha == 255 && (p[3] == 255 || q[3] == 0) {
                *q = *p;
                continue;
            }
            let k = alpha as u32;
            let back = 255 - (p[3] as u32 * k + 127) / 255;
            for c in 0..4 {
                q[c] = ((p[c] as u32 * k + q[c] as u32 * back + 127) / 255).min(255) as u8;
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Canvas {
    dpi: u32,
    caption: Option<Caption>,
    sprites: Vec<(SpriteKey, Pixmap)>,
    preview: Vec<(SpriteKey, Pixmap)>,
    highlight: Option<(SpriteKey, Pixmap)>,
    state: Option<Phase>,
    pub frame: Option<Frame>,
}
impl Canvas {
    fn set_dpi(&mut self, dpi: u32) {
        if self.dpi != dpi {
            *self = Self {
                dpi,
                ..Self::default()
            };
        }
    }
    // 确认不是快速掠过后，每帧准备一个入口。到达悬停时间才创建窗口。
    pub unsafe fn prepare_group(
        &mut self,
        dpi: u32,
        light: bool,
        follow: bool,
    ) -> Result<(), String> {
        self.set_dpi(dpi);
        let i = self.sprites.len();
        let item = if i < super::GROUPS.len() {
            Item::Group(i)
        } else if i == super::GROUPS.len() {
            Item::Chat
        } else if i == super::GROUPS.len() + 1 && follow {
            Item::Follow
        } else {
            return Ok(());
        };
        let key = SpriteKey {
            item,
            light,
            hot: None,
            selected: None,
        };
        self.sprites.push((key, key.draw(dpi, &mut self.caption)?));
        Ok(())
    }

    // 在分类的悬停等待期分批准备图标，只为指针所在的一组工作。
    // 离开分类或切到下一组后，即可丢弃尚未展示的小图。
    unsafe fn prepare(&mut self, view: &Open, light: bool) -> Result<(), String> {
        let Some(Target::Group(g)) = view.hot else {
            return Ok(());
        };
        if view.layout.group == Some(g) {
            return Ok(());
        }
        let start = std::time::Instant::now();
        for item in super::scenes(g).skip(self.preview.len()).take(2) {
            let key = SpriteKey {
                item,
                light,
                hot: None,
                selected: view.selected.filter(|t| item.contains(*t)),
            };
            self.preview
                .push((key, key.draw(view.layout.anchor.dpi, &mut self.caption)?));
            if start.elapsed().as_millis() >= 7 {
                break;
            }
        }
        Ok(())
    }
    pub unsafe fn update(&mut self, view: &Open, now: f32, light: bool) -> Result<bool, String> {
        let stage = |start: f32| (((now - start) / 0.155).clamp(0., 1.) * 9.).floor() as u8;
        let l = &view.layout;
        self.set_dpi(l.anchor.dpi);
        let phase = Phase {
            enter: stage(view.entered),
            open: stage(view.expanded),
            light,
            group: l.group,
            hot: view.hot,
            selected: view.selected,
        };
        if self.state == Some(phase) {
            self.prepare(view, light)?;
            return Ok(false);
        }
        let d = l.anchor.dpi;
        let half = scale(40, d);
        let left = l.buttons.iter().map(|b| b.at.x).min().unwrap() - half;
        let top = l.buttons.iter().map(|b| b.at.y).min().unwrap() - half;
        let width = l.buttons.iter().map(|b| b.at.x).max().unwrap() + half - left;
        let height = l.buttons.iter().map(|b| b.at.y).max().unwrap() + half - top;
        if self
            .frame
            .as_ref()
            .is_none_or(|f| f.size.cx != width || f.size.cy != height)
        {
            self.frame = Some(Frame {
                surface: Surface::rectangle(width, height)?,
                pos: POINT::default(),
                size: SIZE {
                    cx: width,
                    cy: height,
                },
                buttons: Vec::new(),
            });
        }
        let frame = self.frame.as_mut().unwrap();
        frame.pos = POINT { x: left, y: top };
        frame.buttons.clear();
        let data = slice::from_raw_parts_mut(frame.surface.bits, (width * height * 4) as usize);
        data.fill(0);
        if self
            .state
            .is_some_and(|prev| prev.hot != phase.hot || prev.light != phase.light)
        {
            self.preview.clear();
        }
        if self.state.is_some_and(|prev| prev.selected.is_some()) && phase.selected.is_none() {
            self.sprites.retain(|(key, _)| key.item != Item::Follow);
        }
        self.sprites.truncate(l.buttons.len());
        for (i, b) in l.buttons.iter().enumerate() {
            let key = SpriteKey {
                item: b.item,
                light,
                hot: if l.group == Some(i) {
                    Some(b.item.main())
                } else if matches!(b.item, Item::Scene(..)) {
                    None
                } else {
                    view.hot.filter(|t| b.item.contains(*t))
                },
                selected: view.selected.filter(|t| b.item.contains(*t)),
            };
            if self.sprites.get(i).is_none_or(|(k, _)| *k != key) {
                let pair = if let Some(index) = self.preview.iter().position(|v| v.0 == key) {
                    self.preview.swap_remove(index)
                } else {
                    (key, key.draw(d, &mut self.caption)?)
                };
                if i >= self.sprites.len() {
                    self.sprites.push(pair)
                } else {
                    self.sprites[i] = pair
                }
            }
            let secondary = matches!(b.item, Item::Scene(..));
            let sprite = if secondary && view.hot.is_some_and(|t| b.item.contains(t)) {
                let hover = SpriteKey {
                    hot: view.hot,
                    ..key
                };
                if self.highlight.as_ref().is_none_or(|v| v.0 != hover) {
                    self.highlight = Some((hover, hover.draw(d, &mut self.caption)?));
                }
                &self.highlight.as_ref().unwrap().1
            } else {
                &self.sprites[i].1
            };
            let t = if secondary { phase.open } else { phase.enter } as f32 / 9.;
            let origin = if secondary {
                l.buttons[l.group.unwrap()].at
            } else {
                l.anchor.center
            };
            let a = scale(if secondary { 15 } else { 10 }, d) as f32 * (1. - t).powi(3)
                / b.at.distance(origin).max(1.);
            let at = Dot {
                x: b.at.x + ((origin.x - b.at.x) as f32 * a).round() as i32,
                y: b.at.y + ((origin.y - b.at.y) as f32 * a).round() as i32,
            };
            frame.buttons.push(Button { at, item: b.item });
            let opacity = ((1. - 0.74 * (1. - t).powi(2)) * 255.).round() as u8;
            blit(
                data,
                width as usize * 4,
                at.x - left - half,
                at.y - top - half,
                sprite,
                opacity,
            );
        }
        self.state = Some(phase);
        Ok(true)
    }
}
