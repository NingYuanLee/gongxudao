//! 洞口与撞击的分层 SVG 共用相同的路径与透明度合成。
use crate::icons::shape;
use roxmltree::Node;
use tiny_skia::{FillRule, Paint, Path, PixmapMut, Transform};

// SVG 里的颜色为 RGB。位图与缓存都直接使用 Windows 预乘 BGRA 通道顺序。
pub(super) fn ink(n: Node) -> u32 {
    let rgb =
        u32::from_str_radix(n.attribute("fill").unwrap().trim_start_matches('#'), 16).unwrap();
    rgb.swap_bytes() >> 8
}
pub(super) fn number(n: Node, key: &str) -> f32 {
    n.attribute(key).unwrap().parse().unwrap()
}
pub(super) struct Stroke {
    path: Path,
    color: u32,
    alpha: f32,
}
impl Stroke {
    pub(super) fn from(n: Node) -> Self {
        Self {
            path: shape(n.attribute("d").unwrap()),
            color: ink(n),
            alpha: n.attribute("opacity").map_or(1., |s| s.parse().unwrap()),
        }
    }
    pub(super) fn draw(&self, canvas: &mut PixmapMut, ts: Transform, alpha: f32) {
        let mut p = Paint::default();
        p.set_color_rgba8(
            (self.color >> 16) as u8,
            (self.color >> 8) as u8,
            self.color as u8,
            (self.alpha * alpha * 255.).round() as u8,
        );
        canvas.fill_path(&self.path, &p, FillRule::Winding, ts, None);
    }
}
