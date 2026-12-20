//! 序仔悬停菜单的手绘图标。32 单位画稿使用圆头墨线、平涂和明暗两层笔触。
use super::shape;
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};

const INK: u32 = 0x154745;
const PAPER: u32 = 0xfff9e6;
const WHITE: u32 = 0xffffff;
const MINT: u32 = 0x86dfbc;
const JADE: u32 = 0x39ad92;
const LEAF: u32 = 0xb9dc72;
const HONEY: u32 = 0xffc653;
const ORANGE: u32 = 0xef853f;
const MELON: u32 = 0xff8774;
const RED: u32 = 0xdb584e;
const SKY: u32 = 0x8ed8ed;
const BLUE: u32 = 0x5496c6;
const GRAPE: u32 = 0xab9add;
const WOOD: u32 = 0xbc7450;

fn color(c: u32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, 255);
    p
}

struct Brush<F>(F);

impl<F: FnMut(&Path, Option<u32>, u32, f32)> Brush<F> {
    fn paint(&mut self, p: &Path, fill: Option<u32>, line: u32, width: f32) {
        (self.0)(p, fill, line, width);
    }
    fn block(&mut self, c: u32, d: &str) {
        self.paint(&shape(d), Some(c), INK, 1.65)
    }
    fn wash(&mut self, c: u32, d: &str) {
        self.paint(&shape(d), Some(c), INK, 0.)
    }
    fn line(&mut self, c: u32, w: f32, d: &str) {
        self.paint(&shape(d), None, c, w)
    }
    fn ink(&mut self, d: &str) {
        self.line(INK, 1.5, d)
    }
    fn spot(&mut self, x: f32, y: f32, r: f32, c: u32, w: f32) {
        self.paint(&PathBuilder::from_circle(x, y, r).unwrap(), Some(c), INK, w)
    }
    fn star(&mut self, x: f32, y: f32, r: f32) {
        let mut b = PathBuilder::new();
        b.move_to(x, y - r);
        for (u, v) in [
            (0.32, -0.32),
            (1., 0.),
            (0.32, 0.32),
            (0., 1.),
            (-0.32, 0.32),
            (-1., 0.),
            (-0.32, -0.32),
        ] {
            b.line_to(x + u * r, y + v * r);
        }
        b.close();
        self.paint(&b.finish().unwrap(), Some(HONEY), INK, 1.1)
    }
    /// 心情的小图标共用同一张脸。乳白色眉斑和口鼻保留，情绪通过眼形、嘴形和小动作表达。
    fn face(&mut self, key: &str) {
        let face="M5 14Q3 10 6 3Q9 4 12 8L15 7L15 5Q18 5 19 8L21 8Q24 4 27 3Q29 10 27 15Q28 19 30.7 21L27 22.5L29 24Q25 28.5 16 28.7Q7 28 3 24L5 22.5L1.6 21Q4.7 18 5 14Z";
        self.wash(MINT, face);
        self.wash(
            JADE,
            "M6.2 5L11 9Q8 10 5.8 13ZM26.2 5Q27.5 9 26.3 13L21.7 9Z",
        );
        self.wash(PAPER,"M3 21Q6 17 10 20Q13 17 16 18Q19 17 22 20Q26 17 29.5 21L26 22L28 24Q24 28 16 28Q8 28 4 24L6 22Z");
        self.line(INK, 1.5, face);
        if matches!(key, "tremble" | "wipe") {
            self.wash(0x68b6ba, "M5 14Q14 6 27 14L26 17Q16 14 6 18Z");
        }
        self.line(PAPER, 1.7, "M10.5 12L12.7 11.5M19.3 11.5L21.5 12");
        self.line(MELON, 2.4, "M7.2 21L9 21M23 21L24.8 21");
        self.wash(
            INK,
            "M14.2 19.1Q16 18.4 17.8 19.1Q17.8 20.4 16 20.7Q14.2 20.4 14.2 19.1Z",
        );
        match key {
            "breathe" => {
                self.line(
                    INK,
                    1.95,
                    "M8.2 16.3Q10.6 18.8 13 16.6M19 16.6Q21.4 18.8 23.8 16.3",
                );
                self.ink("M13.9 22Q16 23.5 18.1 22");
                self.line(JADE, 1.6, "M11.6 24Q16 26 20.4 24");
            }
            "chuckle" => {
                self.line(INK, 2., "M8 17Q10.4 13.3 12.7 17M19.3 17Q21.6 13.3 24 17");
                self.ink("M13.2 21.8Q16 25.3 18.9 21.8");
                self.block(PAPER, "M9 28Q8 24 12 22Q16 21 16 24Q16 27 13 29Z");
                self.line(INK, 1.1, "M11 23L12 24.5M13.6 22.7L14 24");
                self.wash(
                    RED,
                    "M10 5Q6.7 2.6 9.7 1.2Q11 1 12 2.6Q14.1 .3 15 2.4Q15.5 4.1 12 6.4Z",
                );
            }
            "stamp" => {
                self.line(INK, 2.1, "M7.7 14.5L13 17M19 17L24.3 14.5");
                self.spot(11., 17.4, 1.6, INK, 0.);
                self.spot(21., 17.4, 1.6, INK, 0.);
                self.line(INK, 1.8, "M13.5 24Q16 21 18.5 24");
                self.line(RED,1.85,"M2 7Q5.4 7 5.4 3.6M8.4 3.6Q8.4 7 11.7 7M11.7 10Q8.4 10 8.4 13.5M5.4 13.5Q5.4 10 2 10");
            }
            "sigh" => {
                self.ink("M7.5 15Q11.5 15 13 13.6M19 13.6Q20.5 15 24.5 15");
                self.line(INK, 2., "M9 18L12.8 17.5M19.2 17.5L23 18");
                self.spot(16., 23., 1.55, INK, 0.);
                self.block(WHITE,"M18.2 23.5L23.2 23Q25.5 19 28 22Q32.4 23.2 29.3 26.2Q28.4 30 25.6 28Q22.5 29 22 26Z");
            }
            "skip" => {
                self.line(
                    INK,
                    2.2,
                    "M9 14.2L12.7 16.6L8.7 18M23 14.2L19.3 16.6L23.3 18",
                );
                self.block(
                    RED,
                    "M11.7 21.5Q16 22.6 20.3 21.5C19.7 28.2 12.3 28.2 11.7 21.5Z",
                );
                self.line(MELON, 1.35, "M14.7 24.7Q16 24 17.3 24.7");
                self.star(5., 12.5, 4.1);
            }
            "startle" => {
                for x in [10.6, 21.4] {
                    self.spot(x, 16.4, 2.8, WHITE, 1.15);
                    self.spot(x, 16.4, 1.4, INK, 0.);
                }
                self.spot(16., 23.5, 2.1, INK, 0.);
                self.line(ORANGE, 2.2, "M11.7 5L10 2M18.9 4L20.6 1.6");
            }
            "tremble" => {
                self.line(INK, 1.45, "M8 14L12 13M20 13L24 14");
                for x in [10.8, 21.2] {
                    self.spot(x, 17.2, 2.45, INK, 0.);
                    self.spot(x - 0.8, 16.4, 0.88, WHITE, 0.);
                }
                self.ink("M11.8 24L14 22L16 24L18 22L20.2 24");
                self.block(SKY, "M5 10Q.3 15 3.1 17.6Q5 19.1 7 17.6Q9.1 15 5 10Z");
            }
            "wipe" => {
                self.line(
                    INK,
                    1.9,
                    "M7.6 17.2Q10.2 17 13.2 14.5M18.8 14.5Q21.8 17 24.4 17.2",
                );
                self.line(BLUE, 3.6, "M10 18L9 24M22 18L23 24");
                self.line(SKY, 1.65, "M9.7 18L8.8 23.5M21.7 18L22.7 23.5");
                self.block(MELON, "M13 24.5Q16 19 19 24.5Z");
                self.spot(6.2, 26., 1.6, SKY, 0.85);
                self.spot(25.8, 26., 1.6, SKY, 0.85);
            }
            _ => unreachable!(),
        }
    }
    fn shoe(&mut self, fill: u32) {
        self.block(fill,"M4 19L8 9Q9 7 11 9Q14 14 17 10L20 8L21 13Q23 17 27 19Q32 23 27 26Q20 28 5 24Q2 23 4 19Z");
        self.wash(PAPER, "M5 20Q18 24 28 22L28 24Q21 27 5 23Z");
        self.ink("M5 20Q17 24 28 22M21 14L17 15M23 17L19 18");
        self.line(WHITE, 1.8, "M8 15L11 17L15 15")
    }
    fn water(&mut self) {
        self.block(
            SKY,
            "M2 20Q6 23 10 19Q17 23 22 19Q26 22 30 20L28 25Q16 31 4 25Z",
        );
        self.line(WHITE, 1.7, "M8 24Q11 25 13 24M19 24Q21 25 24 23")
    }
}

pub(crate) fn draw(tile: &mut Pixmap, ts: Transform, key: &str) {
    paths(key, |p, fill, line, width| {
        if let Some(c) = fill {
            tile.fill_path(p, &color(c), FillRule::Winding, ts, None)
        }
        if width > 0. {
            let stroke = Stroke {
                width,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Default::default()
            };
            tile.stroke_path(p, &color(line), &stroke, ts, None)
        }
    })
}

/// 同一份笔触供窗口栅格化和分层 SVG 导出，保持覆盖关系。
pub(crate) fn paths(key: &str, paint: impl FnMut(&Path, Option<u32>, u32, f32)) {
    let mut b = Brush(paint);
    match key {
        "feeling" => {
            b.block(
                MELON,
                "M16 28C11 24 1 18 2 10C3 2 12 2.6 16 8.8C20 2.6 29 2.4 30 10C31 17 21 24 16 28Z",
            );
            b.wash(RED, "M5 16Q13 24 27.2 15.5Q24 20.6 16 26.9Q9.3 22.3 5 16Z");
            b.line(PAPER, 2.2, "M5.6 11.6Q6 7.6 9.8 7.2");
            b.ink("M9 14Q10.8 11.5 13 14M19 14Q21 11.5 23 14");
            b.block(INK, "M12.6 16.7Q16 18 19.4 16.7Q16 23.8 12.6 16.7Z");
            b.star(25.5, 22.6, 4.5);
        }
        "breathe" | "chuckle" | "stamp" | "sigh" | "skip" | "startle" | "tremble" | "wipe" => {
            b.face(key)
        }
        "day" => {
            b.line(
                ORANGE,
                2.25,
                "M15 2L15 5M5 6L7 9M25 5L23 8M2 15L5 15M28 14L30 14",
            );
            b.spot(15., 16., 8.7, HONEY, 1.7);
            b.line(PAPER, 2.2, "M10 14Q11 11 14 11");
            b.block(MINT, "M2 22Q8 16 17 22Q24 16 30 20Q26 28 16 29Q7 29 2 22Z");
            b.ink("M13 20Q18 22 21 25");
            b.wash(JADE, "M4 22Q12 26 18 27Q9 29 4 22Z")
        }
        "home" => {
            b.block(PAPER, "M6 14L16 6L26 13L26 26Q23 28 7 27Z");
            b.block(
                MELON,
                "M3 13L13 4Q16 2 19 4L29 13Q30 16 27 17L16 9L5 17Q1 16 3 13Z",
            );
            b.line(PAPER, 1.65, "M6 12L13 6");
            b.block(JADE, "M10 27L10 20Q14 15 17 20L17 27Z");
            b.spot(21.5, 19.5, 2.6, HONEY, 1.35);
            b.wash(RED, "M17 5L28 14L27 15L17 8Z");
            b.ink("M20 6L20 3L24 3L24 9");
        }
        "focus" => {
            b.block(JADE, "M3 10Q3 7 7 7L18 8L22 12L23 26Q19 29 4 26Z");
            b.block(PAPER, "M6 6Q13 4 21 7L22 23Q14 21 6 24Z");
            b.line(WOOD, 1.35, "M9 11L15 10M10 15L14 14");
            b.block(HONEY, "M13 21L14 15L25 3Q30 2 29 7L18 19Z");
            b.ink("M15 15L18 18M23 6L27 10");
            b.wash(MELON, "M24 6L26 4L28 5L27 8Z");
            b.star(26., 23., 3.6)
        }
        "sport" => {
            b.shoe(MELON);
            b.block(PAPER, "M12 18Q5 18 2 10L6 11L4 5Q15 6 15 14Z");
            b.line(ORANGE, 1.5, "M8 10L11 13M6 13L9 15");
            b.star(25., 6., 3.3)
        }
        "walk" => {
            b.block(HONEY,"M15 13Q10 2 4 6Q1 10 8 16Q3 22 10 24Q15 23 16 17Q19 26 25 22Q29 18 24 15Q32 8 25 4Q19 2 15 13Z");
            b.wash(
                MELON,
                "M6 9Q11 8 13 15Q6 15 6 9M19 14Q21 6 26 7Q27 12 19 14",
            );
            b.ink("M15 12L16 19M15 12Q13 6 11 5M16 12L19 5");
            b.line(JADE, 1.7, "M3 28L5 28M8 28Q16 30 19 26")
        }
        "bored" => {
            b.block(
                SKY,
                "M10 23Q2 23 3 16Q3 12 8 11Q12 2 20 7Q23 8 24 12Q31 12 29 18Q28 24 19 23Z",
            );
            b.ink("M9 15L12 15M20 15L23 15M14 19Q16 18 18 19");
            b.spot(8., 26., 2., PAPER, 1.4);
            b.spot(3.5, 29., 1.3, BLUE, 0.);
            b.line(PAPER, 1.7, "M12 10Q14 8 17 9")
        }
        "cute" => {
            b.block(MELON, "M16 27Q-1 17 4 9Q9 2 16 10Q23 1 28 10Q31 17 16 27Z");
            b.wash(RED, "M12 23Q22 21 28 13Q27 19 16 26Z");
            b.line(PAPER, 2.3, "M7 13Q7 9 10 10");
            b.star(25., 23., 3.5);
            b.star(4.5, 5., 2.5)
        }
        "rest" => {
            b.line(INK, 4., "M16 18L17 29");
            b.line(WOOD, 1.8, "M16 18L17 29");
            b.block(PAPER, "M16 23C-1 23 1 4 14 4C30 2 33 22 16 23Z");
            b.wash(MINT, "M5 14Q11 8 15 15Q22 9 27 13Q25 21 16 22Q8 22 5 14Z");
            b.ink("M9 14L16 22L22 14M16 13L16 24");
            b.spot(18., 9., 3., MELON, 0.);
            b.line(RED, 1.8, "M17 26L21 28")
        }
        "sleep" => {
            b.block(
                HONEY,
                "M20 3C8 1 1 13 6 22C12 32 26 28 29 17C19 23 11 12 20 3Z",
            );
            b.line(PAPER, 2.1, "M7 15Q8 10 12 8");
            b.ink("M10 18Q12 20 14 18");
            b.line(MELON, 1.9, "M11 22L13 22");
            b.star(24., 10., 4.7)
        }
        "loo" => {
            b.block(
                PAPER,
                "M4 12Q4 6 15 6L23 6L26 23L15 24L14 28L3 26Q6 20 4 12Z",
            );
            b.wash(SKY, "M6 13Q10 15 17 14L17 21L15 22Q14 16 6 16Z");
            b.block(WHITE, "M23 6C31 6 31 23 23 24C15 24 14 6 23 6Z");
            b.spot(23.1, 15., 3.1, WOOD, 1.4);
            b.ink("M6 20L8 20M11 20L13 20");
            b.star(6., 6., 3.3)
        }
        "shop" => {
            b.block(HONEY, "M6 10L25 9L29 25Q20 30 4 26Z");
            b.wash(ORANGE, "M22 11L25 11L28 24L23 26Z");
            b.ink("M10 12C10 1 20 1 21 12");
            b.wash(RED, "M14 23Q6 16 11 16Q13 15 14 18Q18 13 19 17Q19 19 14 23");
            b.line(PAPER, 1.4, "M8 14L7 20")
        }
        "drink" => {
            b.block(SKY, "M6 10L25 10L23 27Q17 30 10 27Z");
            b.wash(WHITE, "M8 12L24 12L23 16Q18 18 9 15Z");
            b.line(INK, 3.8, "M16 19L20 5L26 3");
            b.line(MELON, 1.85, "M16 19L20 5L26 3");
            b.ink("M5 10L26 10");
            b.spot(9., 10., 4.9, HONEY, 1.45);
            b.ink("M9 6L9 14M5 10L13 10");
            b.line(WHITE, 1.7, "M12 19L13 24M20 20L20 22")
        }
        "eat" => {
            b.line(INK, 2., "M13 14L24 3M16 16L29 6");
            b.block(WHITE, "M5 16Q4 10 10 10Q13 6 17 9Q21 8 23 12Q28 11 27 16Z");
            b.block(MELON, "M3 15Q16 18 29 15Q27 26 16 27Q5 27 3 15Z");
            b.ink("M11 27L12 29L21 29L21 27");
            b.line(PAPER, 2., "M7 19Q9 22 12 23");
            b.line(JADE, 1.8, "M10 12L12 13M16 12L18 11M20 14L22 13")
        }
        "cook" => {
            b.block(WOOD, "M18 12L27 3Q31 2 29 7L21 15Z");
            b.block(BLUE, "M3 18C3 5 23 5 25 16S4 34 3 18Z");
            b.block(
                PAPER,
                "M7 18Q6 13 11 13Q16 8 19 15Q25 16 19 21Q14 26 11 22Q7 23 7 18Z",
            );
            b.spot(14., 17., 3.6, HONEY, 1.2);
            b.line(WHITE, 1.3, "M13 16L14 15");
            b.line(RED, 1.75, "M4 8L3 5M8 6L9 3")
        }
        "sweep" => {
            b.line(INK, 5.2, "M13 17L26 4");
            b.line(WOOD, 2.35, "M13 17L26 4");
            b.block(HONEY, "M13 12Q11 17 3 19Q6 27 16 29Q22 23 19 16Z");
            b.wash(ORANGE, "M5 21L12 18L8 24M12 26L17 20L15 28Z");
            b.block(MELON, "M11 14L14 11L21 16L19 20Z");
            b.ink("M10 25L12 22M15 27L16 24");
            b.star(6., 9., 3.5);
            b.star(25., 24., 3.4)
        }
        "sort" => {
            b.block(MELON, "M3 17L15 16L16 27L4 28Z");
            b.block(MINT, "M16 17L28 16L29 27L16 27Z");
            b.block(HONEY, "M9 5L21 4L22 16L10 16Z");
            b.spot(15.6, 10., 2.9, PAPER, 1.25);
            b.wash(WHITE, "M6 24L9 19L13 24Z");
            b.ink("M20 22L25 21")
        }
        "carry" => {
            b.block(HONEY, "M4 9L16 4L29 9L28 24L16 29L4 24Z");
            b.wash(WOOD, "M17 14L28 10L27 23L17 27Z");
            b.wash(PAPER, "M8 8L12 6L24 11L24 17L21 18L21 12Z");
            b.ink("M5 9L16 14L29 9M16 14L16 28");
            b.wash(PAPER, "M6 14L12 16L12 20L6 18Z");
            b.line(WOOD, 1.35, "M7 21L11 22")
        }
        "plant" => {
            b.block(LEAF, "M15 17Q5 18 4 6Q15 5 15 17Z");
            b.block(MINT, "M16 15Q16 2 28 3Q28 15 16 15Z");
            b.ink("M15 20Q16 13 22 9M15 16L10 11");
            b.block(MELON, "M8 18L24 18L21 28Q16 30 11 28Z");
            b.block(ORANGE, "M6 17L26 17L25 21L7 21Z");
            b.line(PAPER, 1.9, "M12 23L13 26")
        }
        "study" => {
            b.block(
                JADE,
                "M3 7Q11 4 16 9Q21 5 29 7L30 25Q23 23 16 27Q9 23 2 25Z",
            );
            b.block(
                PAPER,
                "M5 5Q12 4 16 9Q20 4 27 5L27 22Q21 21 16 25Q11 21 5 22Z",
            );
            b.ink("M16 9L16 24");
            b.line(WOOD, 1.35, "M8 11Q11 11 13 13M8 16L13 17M19 17L24 16");
            b.wash(RED, "M20 7L24 6L24 14L22 12L20 14Z")
        }
        "work" => {
            b.block(JADE, "M4 7Q4 5 7 5L25 5Q28 5 28 8L27 22L5 22Z");
            b.block(SKY, "M7 8L25 8L24 19L8 19Z");
            b.block(PAPER, "M5 22L27 22L30 26Q23 28 2 26Z");
            b.ink("M13 24L19 24");
            b.line(WHITE, 1.75, "M10 13L13 10M11 17L16 11");
            b.star(22., 11., 3.4)
        }
        "play" => {
            b.line(INK, 4.4, "M5 28L12 18");
            b.line(MELON, 2.1, "M5 28L12 18");
            b.spot(14., 15., 6., MINT, 1.8);
            b.spot(22., 9., 6.4, SKY, 1.5);
            b.spot(25., 21., 3.3, GRAPE, 1.4);
            b.line(WHITE, 2., "M11 14L13 12M19 8L21 6M24 20L25 20");
            b.star(5., 6., 3.)
        }
        "game" => {
            b.block(
                GRAPE,
                "M4 13Q6 5 13 9L19 9Q26 5 28 14L30 23Q29 29 24 25L20 20L12 20L7 25Q1 29 2 22Z",
            );
            b.wash(
                BLUE,
                "M3 22L9 17L12 19L6 25Q3 26 3 22M21 19L27 17L29 24L26 25Z",
            );
            b.line(INK, 2.7, "M7 14L13 14M10 11L10 17");
            b.spot(21., 15., 2.1, HONEY, 1.15);
            b.spot(25., 12., 1.8, MELON, 1.15);
            b.line(WHITE, 1.35, "M14 11L17 11")
        }
        "music" => {
            b.line(INK, 5.6, "M5 16C5 0 27 0 27 16");
            b.line(JADE, 2.5, "M5 16C5 0 27 0 27 16");
            b.block(HONEY, "M3 15Q6 11 9 14L10 24Q7 27 4 24Q1 21 3 15Z");
            b.block(HONEY, "M23 14Q27 11 29 15Q31 22 26 25L22 24Z");
            b.line(PAPER, 1.5, "M5 16L5 19M26 16L26 19");
            b.line(INK, 2.1, "M17 24L17 13L21 15");
            b.spot(15., 25., 2.65, MELON, 1.45)
        }
        "paint" => {
            b.block(
                HONEY,
                "M4 20Q1 7 14 5Q24 3 28 13Q31 20 24 20Q17 18 19 24Q20 30 12 28Q6 27 4 20Z",
            );
            b.spot(10., 19., 2.8, JADE, 1.35);
            b.spot(11., 11.6, 2.8, MELON, 1.35);
            b.spot(18., 10., 2.3, SKY, 1.25);
            b.spot(14., 24., 1.9, PAPER, 1.15);
            b.block(WOOD, "M19 17L27 4Q31 2 29 7L21 19Z");
            b.block(JADE, "M20 16Q15 13 13 21Q20 22 22 18Z")
        }
        "photo" => {
            b.block(MINT,"M3 12Q3 9 6 9L10 9L12 5L20 5L22 9L26 9Q29 9 29 13L29 23Q29 26 25 26L6 26Q3 26 3 23Z");
            b.wash(JADE, "M4 15H28V23Q28 25 25 25H5Z");
            b.spot(16., 17., 7., PAPER, 1.5);
            b.spot(16., 17., 4.35, BLUE, 1.3);
            b.spot(14.5, 15.5, 1.5, WHITE, 0.);
            b.spot(25., 12., 1.5, MELON, 0.);
            b.ink("M6 7L8 7")
        }
        "stars" => {
            b.ink("M14 17L6 28M15 16L22 28M15 17L14 29");
            b.block(SKY, "M4 16L21 6L25 13L7 20Z");
            b.block(BLUE, "M11 11L20 6L24 14L14 17Z");
            b.block(HONEY, "M19 5L23 3L28 14L24 16Z");
            b.line(WHITE, 1.65, "M9 15L12 13");
            b.star(7., 6., 3.45);
            b.star(26., 22., 3.2)
        }
        "weights" => {
            b.line(INK, 6., "M9 22L23 10");
            b.line(SKY, 2.6, "M9 22L23 10");
            b.block(BLUE, "M2 20L6 16L16 27L12 30Z");
            b.block(MINT, "M5 15L9 12L20 24L16 28Z");
            b.block(BLUE, "M16 5L20 2L30 13L27 17Z");
            b.block(JADE, "M12 8L16 4L27 16L23 20Z");
            b.line(WHITE, 1.6, "M8 15L12 19M16 7L20 11")
        }
        "run" => {
            b.shoe(JADE);
            b.line(ORANGE, 2., "M3 5L11 5M2 10L5 10M14 5L17 5");
            b.ink("M13 9L16 6")
        }
        "rope" => {
            b.line(INK, 3.7, "M5 12C2 33 27 35 27 13");
            b.line(HONEY, 1.75, "M5 12C2 33 27 35 27 13");
            b.block(MELON, "M3 12L6 3Q9 2 11 5L8 15Z");
            b.block(MINT, "M21 5Q23 1 26 4L29 13L24 15Z");
            b.ink("M4 9L8 11M24 11L28 10");
            b.star(16., 17., 4.7)
        }
        "basket" => {
            b.spot(16., 16., 12.7, ORANGE, 1.8);
            b.wash(MELON, "M5 14Q12 19 25 9Q18 2 12 5Q6 7 5 14Z");
            b.ink("M4 13Q15 20 28 16M13 4Q19 16 17 28M6 8Q14 8 18 5M26 10Q16 12 24 25M7 24Q16 22 6 10");
            b.line(PAPER, 1.8, "M10 9Q12 7 15 7")
        }
        "football" => {
            b.spot(16., 16., 12.7, PAPER, 1.8);
            b.wash(SKY, "M5 20Q18 26 28 13Q29 24 19 28Q9 29 5 20");
            b.wash(INK,"M10 14L16 10L21 14L19 20L13 20ZM12 4L20 4L16 7ZM4 12L8 12L7 17L3 18ZM27 10L24 12L26 17L29 16ZM6 23L10 23L13 28L8 26ZM20 27L22 23L27 22L24 26Z");
            b.ink("M16 7V11M7 14L11 15M20 15L25 14M10 24L14 19M22 24L18 19")
        }
        "racket" => {
            b.line(INK, 3.4, "M6 27L15 17");
            b.block(MINT, "M25 4C36 12 21 26 13 19C5 12 17 -2 25 4Z");
            b.line(
                PAPER,
                1.25,
                "M12 11L20 19M15 6L25 16M20 4L27 11M12 14L21 5M16 18L26 8M21 18L26 13",
            );
            b.line(INK, 5., "M4 29L10 23");
            b.line(MELON, 2.4, "M4 29L10 23");
            b.block(WHITE, "M20 25L27 21L30 27L23 29Z");
            b.spot(21., 27., 2.6, HONEY, 1.15)
        }
        "bath" => {
            b.ink("M8 24L7 28M24 24L25 28");
            b.spot(10., 13., 5., WHITE, 1.6);
            b.spot(21., 13., 4., SKY, 1.5);
            b.spot(17., 7., 3., SKY, 1.3);
            b.spot(25., 5., 1.9, WHITE, 1.3);
            b.block(MINT, "M4 16L28 16Q27 27 17 26Q5 27 4 16Z");
            b.block(PAPER, "M4 14Q1 15 3 18L29 18Q31 15 28 14Z");
            b.line(WHITE, 1.9, "M9 21L13 23")
        }
        "wash" => {
            b.block(WOOD, "M10 20L14 4L27 6L23 22Z");
            b.line(HONEY, 1.75, "M16 8L23 9M15 12L22 13");
            b.block(SKY, "M3 16L29 16L26 26Q16 29 6 26Z");
            b.wash(BLUE, "M6 22Q17 25 26 21L25 25Q15 28 7 25Z");
            b.block(MELON, "M6 16Q10 10 18 17Q13 17 13 24L6 22Z");
            b.spot(6., 11., 3.1, WHITE, 1.45);
            b.spot(9., 5., 1.8, SKY, 1.1)
        }
        "swim" => {
            b.ink("M12 13Q16 10 20 13M6 11L3 8M26 10L29 7");
            b.block(
                SKY,
                "M3 12Q5 7 13 10Q17 19 8 19Q3 19 3 12ZM19 10Q28 7 29 12Q29 19 22 19Q16 18 19 10Z",
            );
            b.line(WHITE, 2., "M6 14L9 12M21 14L24 12");
            b.water()
        }
        "cycle" => {
            b.spot(8., 21., 6., PAPER, 1.95);
            b.spot(24., 21., 6., PAPER, 1.95);
            b.line(
                JADE,
                2.6,
                "M8 21L12 12L20 11L16 21L8 21L12 12L16 21M24 21L19 7",
            );
            b.ink("M16 21L19 22M19 7L23 6M11 12L10 9");
            b.line(INK, 3.6, "M8 9L13 9");
            b.line(RED, 1.85, "M8 9L13 9");
            b.spot(16., 21., 2., HONEY, 1.2);
            b.line(ORANGE, 1.6, "M2 12L5 12M4 5L9 5")
        }
        "chat" => {
            b.block(
                MINT,
                "M16 11C24 9 31 12 30 20Q30 24 26 26L27 30L20 27Q11 27 11 21Z",
            );
            b.line(JADE, 1.8, "M17 25Q26 26 28 20");
            b.block(
                PAPER,
                "M14 4C7 4 2 8 2 14Q2 19 8 21L6 27L14 22C22 22 26 18 26 13C26 7 21 4 14 4Z",
            );
            b.wash(0xffde95, "M5 17Q16 23 24 14Q23 21 14 21L8 25L10 20Z");
            b.line(WHITE, 1.8, "M6 11Q9 6 16 6");
            for x in [8.5, 14., 19.5] {
                b.spot(x, 13.4, 1.65, INK, 0.)
            }
            b.star(25.7, 5.4, 4.3);
        }
        "follow" => {
            b.block(MINT, "M5 3L27 17L17 18L21 26L16 29L12 20L6 26Z");
            b.line(PAPER, 2.1, "M9 10L9 17");
        }
        _ => b.star(16., 16., 12.),
    }
}
