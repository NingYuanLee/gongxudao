//! 只给主岛小窝装帘子。按原画控制点收拢布幅和绣纹，底边不贴窗台，边缘球门只用裸窗。
use crate::icons::shape;
use tiny_skia::{
    FillRule, Mask, Paint, Path, PathBuilder, PathSegment, PixmapMut, Point, Transform,
};

const MASTER: &str = include_str!("../../art/original/character/review/island-curtain.svg");
struct Fold {
    left: bool,
    path: Path,
    paint: Paint<'static>,
}

pub(super) struct Cloth {
    clip: Mask,
    scale: Transform,
    folds: Vec<Fold>,
}
fn smooth(v: f32) -> f32 {
    let t = v.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn bend(x: f32, y: f32, left: bool, open: f32, phase: f32) -> [f32; 2] {
    // 窗楣固定，腰褶先向两边束紧，帘脚稍稍放开。风从一侧吹入，布脚晚于上方。
    let edge = if left { 65. } else { 374. };
    let t = smooth((y - 136.) / 173.);
    let gather = 0.87 * smooth((y - 112.) / 122.) - 0.15 * smooth((y - 232.) / 68.);
    let sway = t * (1. - open / 0.9).max(0.);
    let at = (x - 220.) / 145.;
    let angle = phase - 0.84 * t;
    let wind = (angle + 0.46 * at).sin() + 0.25 * (phase * 2. + at).sin();
    let wave = (angle + at * 1.96 + 0.64).sin() + 0.27 * (2. * angle - at).sin();
    [
        x + (edge - x) * open * gather + 10.8 * wind * sway,
        y - (13. + at * 3.) * open * gather + 8.2 * wave * sway,
    ]
}

impl Cloth {
    pub fn new(side: u32) -> Self {
        let xml = roxmltree::Document::parse(MASTER).expect("island-curtain.svg");
        let source = xml
            .descendants()
            .find(|n| n.has_tag_name("clipPath"))
            .unwrap()
            .first_element_child()
            .unwrap();
        let scale = Transform::from_scale(side as f32 / 440., side as f32 / 440.);
        let mut clip = Mask::new(side, side).unwrap();
        clip.fill_path(
            &shape(source.attribute("d").unwrap()),
            FillRule::Winding,
            true,
            scale,
        );
        let mut folds = Vec::new();
        for panel in xml.descendants().filter(|n| n.has_attribute("data-wing")) {
            let left = panel.attribute("data-wing") == Some("left");
            for n in panel.descendants().filter(|n| n.has_tag_name("path")) {
                let c =
                    u32::from_str_radix(n.attribute("fill").unwrap().trim_start_matches('#'), 16)
                        .unwrap();
                let alpha = n
                    .attribute("opacity")
                    .unwrap_or("1")
                    .parse::<f32>()
                    .unwrap();
                let mut paint = Paint::default();
                // 主岛的 GDI 画布为 BGRA，输入颜色在此处调换红蓝通道。
                paint.set_color_rgba8(
                    c as u8,
                    (c >> 8) as u8,
                    (c >> 16) as u8,
                    (255. * alpha).round() as u8,
                );
                folds.push(Fold {
                    left,
                    path: shape(n.attribute("d").unwrap()),
                    paint,
                });
            }
        }
        Self { clip, scale, folds }
    }

    pub fn draw(&self, pixels: &mut [u8], open: f32, phase: f32) {
        let mut canvas =
            PixmapMut::from_bytes(pixels, self.clip.width(), self.clip.height()).unwrap();
        for fold in &self.folds {
            let point = |p: Point| bend(p.x, p.y, fold.left, open, phase);
            let mut path = PathBuilder::new();
            for segment in fold.path.segments() {
                match segment {
                    PathSegment::MoveTo(a) => {
                        let [x, y] = point(a);
                        path.move_to(x, y);
                    }
                    PathSegment::LineTo(a) => {
                        let [x, y] = point(a);
                        path.line_to(x, y);
                    }
                    PathSegment::QuadTo(a, b) => {
                        let [x, y] = point(a);
                        let [u, v] = point(b);
                        path.quad_to(x, y, u, v);
                    }
                    PathSegment::CubicTo(a, b, c) => {
                        let [x, y] = point(a);
                        let [u, v] = point(b);
                        let [i, j] = point(c);
                        path.cubic_to(x, y, u, v, i, j);
                    }
                    PathSegment::Close => path.close(),
                }
            }
            if let Some(line) = path.finish() {
                canvas.fill_path(
                    &line,
                    &fold.paint,
                    FillRule::Winding,
                    self.scale,
                    Some(&self.clip),
                );
            }
        }
    }
}
