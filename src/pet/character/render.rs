//! Paint a live SVG layer stack into a transparent premultiplied desktop surface.
use super::{
    composite::{downsample, Brush},
    engine,
    paint::{attr, reference, shape, transform, Literals, Style},
    Frame,
};
use roxmltree::{Document, Node};
use std::collections::HashMap;
use tiny_skia::*;

// Charge each brush at its original RGBA size, even when the storage is sparse.
const STAMP_BUDGET: usize = 28 * 1024 * 1024;
const STAMP_LIFETIME: u64 = 90;

type Map<'a> = HashMap<&'a str, Node<'a, 'a>>;
fn index<'a>(doc: &'a Document) -> Map<'a> {
    doc.descendants()
        .filter_map(|n| Some((n.attribute("id")?, n)))
        .collect()
}
struct Stamp {
    pix: Brush,
    local: Transform,
    scale: f32,
    last: u64,
    oversized: bool,
}

// 原尺寸的最后一拍仍是放气动画。等这一拍显示后才恢复跟随的采样精度。
fn zoom_pass(frame: &Frame) -> bool {
    frame.clip == "puffUp" || frame.zoom != [1.; 2]
}

#[derive(Default)]
struct Storage {
    tick: u64,
    weight: usize,
    pixel_ratio: f32,
    zooming: bool,
    oversized: bool,
    stamps: HashMap<String, Stamp>,
    layers: Vec<(Pixmap, u64)>,
    literals: Literals,
}
impl Storage {
    fn start(&mut self, frame: &Frame, size: u32, edge: u32) {
        let side = if frame.tucked {
            super::super::TUCK_SIDE
        } else {
            super::super::FREE_SIDE
        };
        let ratio = size as f32 / side as f32;
        // Integer window sizes can differ by a fraction of a DIP when entering the window.
        let zooming = zoom_pass(frame);
        if (self.pixel_ratio - ratio).abs() > 0.025 {
            self.stamps.clear();
            self.weight = 0;
            self.pixel_ratio = ratio;
        } else if self.zooming && !zooming {
            // 回归跟随时只丢弃大画布临时生成的笔触，保留普通眼睛、毛发和配饰的采样。
            self.stamps.retain(|_, mark| {
                if mark.oversized {
                    self.weight -= mark.pix.weight();
                }
                !mark.oversized
            });
        }
        self.zooming = zooming;
        self.oversized = zooming && edge > 3 * size;
        // A prop or an isolated fade can temporarily need more layers than
        // the following pose, even when the window dimensions stay identical.
        self.layers
            .retain(|(p, last)| p.width() == edge && p.height() == edge && self.tick - *last < 15);
        self.tick += 1;
        self.literals.start();
    }

    // A burst of turns may use many views. Keep them hot briefly, then retain only
    // the ink that the current pose is actually using.
    fn trim(&mut self) {
        if !self.tick.is_multiple_of(30) {
            return;
        }
        self.stamps.retain(|_, s| {
            if self.tick - s.last <= STAMP_LIFETIME {
                return true;
            }
            self.weight -= s.pix.weight();
            false
        });
    }
    fn insert(&mut self, id: &str, stamp: Stamp) {
        if let Some(old) = self.stamps.remove(id) {
            self.weight -= old.pix.weight()
        }
        self.weight += stamp.pix.weight();
        while self.weight > STAMP_BUDGET && !self.stamps.is_empty() {
            let oldest = self
                .stamps
                .iter()
                .min_by(|(id_a, a), (id_b, b)| a.last.cmp(&b.last).then_with(|| id_a.cmp(id_b)))
                .unwrap()
                .0
                .clone();
            self.weight -= self.stamps.remove(&oldest).unwrap().pix.weight();
        }
        self.stamps.insert(id.to_owned(), stamp);
    }
    fn layer(&mut self, target: &Pixmap) -> Pixmap {
        if let Some(i) = self
            .layers
            .iter()
            .rposition(|(p, _)| p.width() == target.width() && p.height() == target.height())
        {
            let (mut p, _) = self.layers.swap_remove(i);
            p.data_mut().fill(0);
            return p;
        }
        Pixmap::new(target.width(), target.height()).unwrap()
    }
    fn recycle(&mut self, pix: Pixmap) {
        if self.layers.len() < 8 && pix.width() <= 576 && pix.height() <= 576 {
            self.layers.push((pix, self.tick));
        }
    }
}

pub(super) struct Renderer<'a> {
    bank: Map<'a>,
    washes: &'a [&'static [u8]],
    cache: Storage,
    curled: Option<Brush>,
}
impl<'a> Renderer<'a> {
    #[cfg(test)]
    pub fn footprint(&self) -> (usize, usize, usize) {
        (
            self.cache.stamps.len(),
            self.cache
                .stamps
                .values()
                .map(|s| s.pix.bytes())
                .sum::<usize>()
                + self.curled.as_ref().map_or(0, Brush::bytes),
            self.cache.layers.iter().map(|(p, _)| p.data().len()).sum(),
        )
    }
    pub fn new(bank: &'a Document<'a>, washes: &'a [&'static [u8]]) -> Self {
        Self {
            bank: index(bank),
            washes,
            cache: Storage::default(),
            curled: None,
        }
    }

    pub fn paint(
        &mut self,
        frame: &Frame,
        art: &engine::Drawing,
        size: u32,
    ) -> Result<Vec<u8>, String> {
        let external = Document::parse(&art.xml).map_err(|e| format!("无效动作图层 {e}"))?;
        let side = frame.surface_side(size);
        let zooming = zoom_pass(frame);
        // 大尺寸直接按实际像素栅格化矢量原稿，避免为放大时的每一帧申请四倍画布。
        let sampling = if zooming && side > 256 { 1 } else { 2 };
        let edge = side * sampling;
        self.cache.start(frame, size, edge);
        let root = external.root_element();
        let s = sampling as f32 * size as f32 / frame.span();
        let mut high = Pixmap::new(edge, edge).ok_or("序仔画布大小无效")?;
        // 只有完全蜷身且耳、爪、尾都已经收好，关节才静止。保留外层压缩和内层滚转两套实时变换。
        let ball = frame.mode == 5 && matches!(frame.clip, "cuju" | "rollHome" | "playRoll");
        let rolled = if ball && frame.progress >= 1. {
            root.first_element_child()
                .and_then(|spin| Some((spin, spin.first_element_child()?)))
        } else {
            None
        };
        if rolled.is_none() || self.curled.as_ref().is_some_and(|v| v.width() != edge) {
            self.curled = None;
        }
        let mut draw = Drawing {
            paths: &art.paths,
            live: &external,
            bank: &self.bank,
            local: index(&external),
            washes: self.washes,
            cache: &mut self.cache,
            extent: Extent::default(),
            // 从小窗直接抛出时，肩背笔触的采样密度介于 1.5 与 2 倍物理像素之间。
            // 这段运动允许沿用已有的过采样，缺少原稿时仍按完整规格生成。
            sample_floor: if ball || zooming { 0.75 } else { 1. },
        };
        if let Some((spin, body)) = rolled {
            if self.curled.is_none() {
                let mut still = Pixmap::new(edge, edge).ok_or("蹴鞠画布大小无效")?;
                draw.node(
                    &mut still,
                    body,
                    Transform::from_scale(s, s),
                    Style::default().inherit(root).inherit(spin),
                    0,
                );
                self.curled = Some(Brush::new(&still));
            }
            let ts = Transform::from_scale(s, s)
                .pre_concat(transform(root))
                .pre_concat(transform(spin))
                .pre_scale(1. / s, 1. / s);
            let area = Rect::from_xywh(0., 0., edge as f32, edge as f32).unwrap();
            super::composite::brush(&mut high, self.curled.as_ref().unwrap(), area, ts, 1.);
        } else {
            let [sx, sy] = frame.zoom;
            let offset = |z: f32| (edge as f32 - (size * sampling) as f32 * z) * 0.5;
            draw.node(
                &mut high,
                root,
                Transform::from_translate(offset(sx), offset(sy)).pre_scale(s * sx, s * sy),
                Style::default(),
                0,
            );
        }
        self.cache.trim();
        if sampling == 1 {
            let mut pixels = high.take();
            for pixel in pixels.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
            Ok(pixels)
        } else {
            Ok(downsample(&high))
        }
    }
}

/// 用角色的矢量画笔单独栅格化装饰图层。坐标以该图层自身的原点为准。
pub(crate) fn paint_decoration(
    doc: &Document<'_>,
    id: &str,
    w: u32,
    h: u32,
    scale: f32,
) -> Option<Vec<u8>> {
    let nodes = index(doc);
    let node = *nodes.get(id)?;
    let mut surface = Pixmap::new(w.checked_mul(2)?, h.checked_mul(2)?)?;
    let mut draw = Drawing {
        paths: &Default::default(),
        live: doc,
        bank: &nodes,
        local: Default::default(),
        washes: &[],
        cache: &mut Storage::default(),
        extent: Extent::default(),
        sample_floor: 1.,
    };
    draw.node(
        &mut surface,
        node,
        Transform::from_scale(scale * 2., scale * 2.),
        Style::default(),
        0,
    );
    Some(downsample(&surface))
}

// Track the painted extent so a tiny clipped eye never requires blending a full window.
#[derive(Default, Clone, Copy)]
struct Extent(Option<Rect>);
impl Extent {
    fn add(&mut self, r: Option<Rect>) {
        if let Some(b) = r {
            self.0 = if let Some(a) = self.0 {
                Rect::from_ltrb(
                    a.left().min(b.left()),
                    a.top().min(b.top()),
                    a.right().max(b.right()),
                    a.bottom().max(b.bottom()),
                )
            } else {
                Some(b)
            };
        }
    }
}
struct Drawing<'a, 'c> {
    paths: &'c super::ink::Outlines,
    live: &'a Document<'a>,
    bank: &'a Map<'a>,
    local: Map<'a>,
    washes: &'a [&'static [u8]],
    cache: &'c mut Storage,
    extent: Extent,
    sample_floor: f32,
}
impl<'a> Drawing<'a, '_> {
    fn get(&self, id: &str) -> Option<Node<'a, 'a>> {
        self.local.get(id).or_else(|| self.bank.get(id)).copied()
    }
    fn node(&mut self, dst: &mut Pixmap, n: Node, outer: Transform, parent: Style, depth: u8) {
        if depth > 55
            || !n.is_element()
            || n.attribute("style") == Some("display:none")
            || n.attribute("visibility") == Some("hidden")
        {
            return;
        }
        let tag = n.tag_name().name();
        if matches!(
            tag,
            "defs" | "clipPath" | "mask" | "linearGradient" | "radialGradient" | "stop" | "text"
        ) {
            return;
        }
        let opacity = attr(n, "alpha", attr(n, "opacity", 1.)).clamp(0., 1.);
        if opacity <= 0. {
            return;
        }
        let ts = outer.pre_concat(transform(n));
        if !ts.is_valid() {
            return;
        }
        let style = parent.inherit(n);
        let clip = n
            .attribute("clip-path")
            .and_then(reference)
            .and_then(|id| self.get(id));
        let shade = n
            .attribute("mask")
            .and_then(reference)
            .and_then(|id| self.get(id));
        if clip.is_none() && shade.is_none() && (opacity == 1. || tag != "g") {
            self.content(dst, n, ts, style, opacity, depth);
            return;
        }
        // Isolate a group before applying alpha or clipping. Applying it per stroke produces seams.
        let before = std::mem::take(&mut self.extent);
        let mut layer = self.cache.layer(dst);
        self.content(&mut layer, n, ts, style, 1., depth);
        let dirty = self
            .extent
            .0
            .and_then(|r| r.outset(1., 1.)?.round_out())
            .map(|r| r.to_rect());
        self.extent = before;
        let Some(area) = dirty else {
            self.cache.recycle(layer);
            return;
        };
        let mut matte = None;
        if let Some(c) = clip {
            let mut mask = Mask::new(dst.width(), dst.height()).unwrap();
            for p in c.children().filter(Node::is_element) {
                if let Some(line) = shape(p, self.paths, self.live, &mut self.cache.literals) {
                    mask.fill_path(
                        &line,
                        FillRule::Winding,
                        true,
                        ts.pre_concat(transform(c)).pre_concat(transform(p)),
                    );
                }
            }
            matte = Some(mask);
        }
        let light = shade.map(|shade| {
            let old = self.extent;
            let mut paint = self.cache.layer(dst);
            for child in shade.children().filter(Node::is_element) {
                self.node(&mut paint, child, ts, Style::default(), depth + 1);
            }
            self.extent = old;
            paint
        });
        self.extent.add(Some(area));
        super::composite::layer(dst, &layer, area, opacity, matte.as_ref(), light.as_ref());
        if let Some(paint) = light {
            self.cache.recycle(paint)
        }
        self.cache.recycle(layer);
    }
    fn content(
        &mut self,
        dst: &mut Pixmap,
        n: Node,
        ts: Transform,
        style: Style,
        alpha: f32,
        depth: u8,
    ) {
        match n.tag_name().name() {
            "g" | "svg" => {
                for c in n.children().filter(Node::is_element) {
                    self.node(dst, c, ts, style, depth + 1)
                }
            }
            "use" => {
                let Some(id) = n.attribute("href").and_then(|s| s.strip_prefix('#')) else {
                    return;
                };
                let Some(target) = self.get(id) else { return };
                if let Some(bounds) = target.attribute("box") {
                    self.stamp(dst, (id, target, bounds), ts, alpha, depth);
                } else {
                    self.node(dst, target, ts, style, depth + 1);
                }
            }
            _ => {
                let Some(path) = shape(n, self.paths, self.live, &mut self.cache.literals) else {
                    return;
                };
                let rect = style.draw(dst, n, ts, alpha, &path, |id| {
                    self.local.get(id).or_else(|| self.bank.get(id)).copied()
                });
                self.extent.add(rect);
            }
        }
    }

    // Expand a watercolor run only on first use. Larger screen scales request finer samples.
    // Store only the isolated color, leaving the moving silhouette, transforms and clips live.
    fn stamp(
        &mut self,
        dst: &mut Pixmap,
        (id, el, bounds): (&str, Node, &str),
        ts: Transform,
        opacity: f32,
        depth: u8,
    ) {
        let need = ts.sx.hypot(ts.ky).max(ts.kx.hypot(ts.sy));
        if self
            .cache
            .stamps
            .get(id)
            .is_none_or(|s| s.scale < need * self.sample_floor)
        {
            self.prepare(id, el, bounds, need, depth);
        }
        let Some(mark) = self.cache.stamps.get_mut(id) else {
            return;
        };
        mark.last = self.cache.tick;
        let ts = ts.pre_concat(mark.local);
        let bounds = Rect::from_xywh(0., 0., mark.pix.width() as f32, mark.pix.height() as f32);
        if let Some(area) = bounds.and_then(|r| r.transform(ts)) {
            self.extent.add(Some(area));
            super::composite::brush(dst, &mark.pix, area, ts, opacity);
        }
    }
    fn prepare(&mut self, id: &str, el: Node, bounds: &str, need: f32, depth: u8) {
        let mut numbers = bounds
            .split_whitespace()
            .filter_map(|s| s.parse::<f32>().ok());
        let [Some(x), Some(y), Some(r), Some(b)] = std::array::from_fn(|_| numbers.next()) else {
            return;
        };
        let scale = (need * 1.8)
            .max(0.125)
            .min(768. / (r - x).max(b - y).max(1.));
        let gap = 3. + scale * 7.;
        let (w, h) = (
            ((r - x) * scale + 2. * gap).ceil() as u32,
            ((b - y) * scale + 2. * gap).ceil() as u32,
        );
        let Some(mut pix) = Pixmap::new(w, h) else {
            return;
        };
        let to = Transform::from_row(scale, 0., 0., scale, gap - x * scale, gap - y * scale);
        let Some(local) = to.invert() else { return };
        let before = self.extent;
        if let Some(k) = id
            .strip_prefix("wash")
            .and_then(|s| s.parse::<usize>().ok())
        {
            let Some(bin) = self.washes.get(k) else {
                return;
            };
            let Ok(xml) = engine::decode(bin) else { return };
            let Ok(doc) = Document::parse(&xml) else {
                return;
            };
            self.node(
                &mut pix,
                doc.root_element(),
                to,
                Style::default(),
                depth + 1,
            );
        } else {
            self.node(&mut pix, el, to, Style::default(), depth + 1);
        }
        self.extent = before;
        self.cache.insert(
            id,
            Stamp {
                pix: Brush::new(&pix),
                local,
                scale: scale.max(need),
                last: self.cache.tick,
                oversized: self.cache.oversized,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(cache: &mut Storage, key: &str) {
        cache.insert(
            key,
            Stamp {
                pix: Brush::new(&Pixmap::new(12, 9).unwrap()),
                local: Transform::identity(),
                scale: 1.,
                last: cache.tick,
                oversized: cache.oversized,
            },
        );
    }

    #[test]
    fn hold_lands_warm_and_only_releases_oversized_brushes() {
        let mut cache = Storage::default();
        let stand = Frame::new(0, 0, 0, "stand");
        cache.start(&stand, 162, 324);
        touch(&mut cache, "eye");
        let before = cache.weight;
        let mut puff = Frame::new(5, 0, 0, "puffUp");
        puff.zoom = [3.8; 2];
        cache.start(&puff, 162, puff.surface_side(162));
        touch(&mut cache, "large");
        puff.zoom = [1.; 2];
        cache.start(&puff, 162, 324);
        assert_eq!(cache.weight, 2 * before);
        assert!(cache.stamps.contains_key("eye"));
        assert!(cache.stamps.contains_key("large"));
        cache.start(&stand, 162, 324);
        assert_eq!(cache.weight, before);
        assert!(cache.stamps.contains_key("eye"));
        assert!(!cache.stamps.contains_key("large"));
    }

    #[test]
    fn only_layers_still_in_use_survive_a_stationary_pose() {
        let mut cache = Storage::default();
        let frame = Frame::new(0, 0, 0, "stand");
        let target = Pixmap::new(144, 144).unwrap();
        cache.start(&frame, 72, 144);
        cache.recycle(target.clone());
        cache.recycle(target.clone());
        for _ in 0..20 {
            cache.start(&frame, 72, 144);
            let layer = cache.layer(&target);
            cache.recycle(layer);
        }
        assert_eq!(cache.layers.len(), 1);
    }

    #[test]
    fn unused_brushwork_expires_and_display_changes_release_large_buffers() {
        let mut cache = Storage::default();
        let mut frame = Frame::new(0, 0, 0, "stand");
        cache.start(&frame, 162, 324);
        touch(&mut cache, "old");
        touch(&mut cache, "live");
        let one = 12 * 9 * 4;
        cache.recycle(Pixmap::new(324, 324).unwrap());
        frame.tucked = true;
        cache.start(&frame, 99, 198);
        assert!(cache.layers.is_empty());
        assert_eq!(cache.weight, 2 * one);
        for _ in 0..120 {
            cache.start(&frame, 99, 198);
            cache.stamps.get_mut("live").unwrap().last = cache.tick;
            cache.trim();
        }
        assert!(!cache.stamps.contains_key("old"));
        assert!(cache.stamps.contains_key("live"));
        assert_eq!(cache.weight, one);
        cache.start(&frame, 44, 88);
        assert_eq!(cache.weight, 0);
        assert!(cache.stamps.is_empty());
    }
}
