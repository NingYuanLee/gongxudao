//! 主岛和小贴士按同一个名称绘制岁时图案。紧凑尺寸强调轮廓，卡片补充物候与习俗细节。
mod scenery;
use super::{native, Picture};
use crate::config::theme;
use std::cell::RefCell;
use tiny_skia::Transform;
use windows_sys::Win32::Graphics::Gdi::HDC;

#[derive(Clone, Copy)]
struct Tone {
    light: u32,
    dark: u32,
    paint: u32,
}
fn tone(name: &str) -> Option<Tone> {
    let (light, dark, paint) = match name {
        "小寒" => (0x276582, 0x9cdef0, 0x63b6d8),
        "大寒" => (0x3c588f, 0x9bbfff, 0x6d97dc),
        "立春" => (0x3c6c22, 0xabe57e, 0x81bf46),
        "雨水" => (0x22628b, 0x85cff8, 0x489fdb),
        "惊蛰" => (0x865402, 0xffc558, 0xf7ad30),
        "春分" => (0x415b93, 0xaec7ff, 0x597bb2),
        "清明" => (0x237156, 0x87dcb5, 0x37a779),
        "谷雨" => (0x22675d, 0x7addcc, 0x36b5a3),
        "立夏" => (0x9d4424, 0xffa976, 0xee7445),
        "小满" => (0x596812, 0xc5db70, 0xb3cf45),
        "芒种" => (0x83520e, 0xf9c46b, 0xdea43e),
        "夏至" => (0x995008, 0xffc55c, 0xffab25),
        "小暑" => (0xae3955, 0xffa7b9, 0xf07591),
        "大暑" => (0xb34036, 0xff9284, 0xf55f4d),
        "立秋" => (0x9e4803, 0xffae59, 0xe27b31),
        "处暑" => (0x935704, 0xffcc79, 0xedb34c),
        "白露" => (0x0f696e, 0x74dbda, 0x44bac3),
        "秋分" => (0x9e4f08, 0xffb860, 0xe98933),
        "寒露" => (0x466481, 0xb1d6eb, 0x6499ba),
        "霜降" => (0xaa4314, 0xff9c63, 0xf37b3e),
        "立冬" => (0x1b6b63, 0x83d9c7, 0x30937c),
        "小雪" => (0x37688a, 0x9dd4f7, 0x78b5dc),
        "大雪" => (0x375998, 0xbaddff, 0x6d96d5),
        "冬至" => (0x654b9a, 0xbfb4ff, 0x958ad8),
        "春节" => (0xb3322b, 0xff8778, 0xef4336),
        "元宵节" => (0x994220, 0xffad77, 0xe96a3b),
        "龙抬头" => (0x146c50, 0x72d5a8, 0x37ac7b),
        "上巳节" => (0xa4315a, 0xffa0bc, 0xf3759c),
        "清明节" => (0x40711e, 0xa8df82, 0x83bb49),
        "端午节" => (0x136a48, 0x6ed89a, 0x2caa6c),
        "七夕节" => (0x7e4697, 0xe1adff, 0xa371d5),
        "中元节" => (0x9c435d, 0xffadc9, 0xe37595),
        "中秋节" => (0x8b550d, 0xffce70, 0xf1ba4e),
        "重阳节" => (0x994c05, 0xffaf4e, 0xec8b25),
        "冬至节" => (0x79502b, 0xf6d8a4, 0xe2a867),
        "腊八节" => (0x924050, 0xff9cae, 0xc95271),
        "除夕" => (0xb63521, 0xff9263, 0xf55136),
        _ => return None,
    };
    Some(Tone { light, dark, paint })
}
pub(crate) fn name_color(name: &str, light: bool) -> Option<u32> {
    let t = tone(name)?;
    Some(native(if light { t.light } else { t.dark }))
}
/// 返回适合浅色或深色卡片的浅染底和文字色。输入颜色为 RGB，输出为 GDI COLORREF。
pub(crate) fn card_colors(name: &str, light: bool) -> Option<(u32, u32)> {
    let t = tone(name)?;
    let (base, strength) = if light {
        (0xffffffu32, 10)
    } else {
        (0x19191bu32, 16)
    };
    let mut wash = 0;
    for shift in [0, 8, 16] {
        let bg = (base >> shift) & 255;
        let hue = (t.paint >> shift) & 255;
        wash |= ((bg * (100 - strength) + hue * strength + 50) / 100) << shift;
    }
    Some((native(wash), native(if light { t.light } else { t.dark })))
}

/// 卡片和目录的底色随选中、悬停改变，独立绘制，不覆盖主岛的单图缓存。
pub(crate) unsafe fn card(dc: HDC, x: i32, y: i32, side: i32, name: &str, bg: u32, detail: bool) {
    if let Some(p) = render(name, theme::is_light(), side, bg, detail) {
        p.place(dc, x, y);
    }
}

struct Cached {
    name: String,
    light: bool,
    picture: Picture,
}
thread_local! {
    // 跨日、切换主题和缩放时替换同一张小图，平时直接贴到岛体。
    static LAST:RefCell<Option<Cached>>=const{RefCell::new(None)};
}
pub(crate) unsafe fn draw(dc: HDC, x: i32, y: i32, side: i32, name: &str, light: bool) {
    LAST.with(|cache| {
        let mut last = cache.borrow_mut();
        if last.as_ref().is_none_or(|c| {
            c.name != name || c.light != light || c.picture.pix.width() != side as u32
        }) {
            let Some(mut picture) = paint(name, light, side) else {
                return;
            };
            for p in picture.pix.data_mut().as_chunks_mut::<4>().0 {
                p.swap(0, 2);
            }
            *last = Some(Cached {
                name: name.into(),
                light,
                picture,
            });
        }
        if let Some(icon) = last.as_ref() {
            super::blit(dc, x, y, side, icon.picture.pix.data());
        }
    });
}

const CREAM: u32 = 0xfff0be;
const SNOW: u32 = 0xe9f6ff;
const GOLD: u32 = 0xffc350;
const GREEN: u32 = 0x42a879;
const LEAF: u32 = 0x94cf68;
const JADE: u32 = 0x186b51;
const WATER: u32 = 0x59b3da;
fn frost(p: &mut Picture, x: f32, y: f32, scale: f32, c: u32) {
    let original = p.ts;
    for i in 0..6 {
        p.ts = Transform::from_scale(scale, scale)
            .post_rotate(i as f32 * 60.)
            .post_translate(x, y)
            .post_concat(original);
        p.line("M0 0V-8M-2-6L0-4L2-6", c, 1.85);
    }
    p.ts = original;
    p.dot(x, y, 1.45 * scale, SNOW);
}
fn flower(p: &mut Picture, x: f32, y: f32, n: u32, scale: f32, c: u32) {
    let original = p.ts;
    for i in 0..n {
        p.ts = Transform::from_scale(scale, scale)
            .post_rotate(360. * i as f32 / n as f32)
            .post_translate(x, y)
            .post_concat(original);
        p.fill("M0 0C-5-5-3.8-11 0-8C3.5-11 5-5 0 0Z", c);
        p.fill("M0 0Q-2.4-5.5 0-7Q-0.8-5.8 0 0", 0xffc897);
    }
    p.ts = original;
    p.dot(x, y, 2.75 * scale, 0xc47018);
    p.dot(x, y, 2.1 * scale, 0xffd065);
}
fn green_wheat(p: &mut Picture, c: u32) {
    p.line("M5 21Q14 15 17 6", 0x8c8139, 1.45);
    p.fill("M15 9C14 5 17 2 20 2Q20 8 15 9ZM13 13Q8 8 12 4Q15 6 13 13ZM13 14Q17 9 22 10Q20 15 13 14ZM9 17Q4 13 7 8Q11 10 9 17ZM9 18Q15 13 19 16Q15 20 9 18Z",c);
    p.fill(
        "M6 20Q1.5 18 2.4 10Q6 14 6 20ZM7 20Q13 18 15 21Q9 23.4 7 20Z",
        GREEN,
    );
}
fn harvest(p: &mut Picture, c: u32) {
    // 金色的长芒麦穗从右侧弯下，左下冒出新秧。
    p.line("M20 21C21 10 17 4 8 7L3 11", 0xab7431, 1.35);
    p.line(
        "M6 9L2 12M10 7L4 5M12 10L8 15M16 8L12 3M16 12L14 16",
        0xe48a24,
        1.05,
    );
    p.fill("M8 7Q8 11 3 11Q3 7 8 7ZM11 6Q7 7 5 4Q9 2 11 6ZM12 7Q13 12 8 13Q7 9 12 7ZM17 8Q12 7 12 2.5Q17 3 17 8ZM16 9Q19 12 15 15Q12 12 16 9ZM19 10Q16 6 19 4Q22 8 19 10Z",c);
    p.fill(
        "M8 22Q8 17 3 15Q3 20 8 22ZM8 22Q8 16 13 16Q13 21 8 22Z",
        GREEN,
    );
}
fn chrysanthemum(p: &mut Picture, c: u32) {
    let original = p.ts;
    for (n, scale, offset, color) in [
        (15, 1., 0., 0xd46717),
        (13, 0.84, 14., c),
        (10, 0.6, 8., 0xffbc3e),
    ] {
        for i in 0..n {
            p.ts = Transform::from_scale(scale, scale)
                .post_rotate(360. * i as f32 / n as f32 + offset)
                .post_translate(12., 11.)
                .post_concat(original);
            p.fill("M0 0C-0.6-3-3.3-9.2-1.2-9.2C1.1-9.2 2.1-5.6 0 0Z", color);
            p.fill("M0-1Q1-7-1.7-8.5Q-0.4-7.5 0-1Z", 0xffdb63);
        }
    }
    p.ts = original;
    p.dot(12., 11., 2.7, 0xe67b1a);
    p.dot(11.8, 10.7, 1.8, 0xffbe38);
}
fn bowl(p: &mut Picture, c: u32) {
    p.fill(
        "M2 12Q12 8 22 12Q21 18 15.6 20L15 22H9L8.4 20Q3 18 2 12Z",
        c,
    );
    p.fill("M2 12Q12 8 22 12Q19 15.5 12 15.5Q4 15.5 2 12Z", 0x8d473c);
    p.line("M3 13Q11 17 21 13M9 20H15", CREAM, 1.25);
    p.line("M6.5 16.4L8.3 17.6", 0xffad76, 1.4);
}
fn paint(name: &str, light: bool, side: i32) -> Option<Picture> {
    render(name, light, side, theme::for_mode(light).bg, false)
}
fn render(name: &str, light: bool, side: i32, bg: u32, detail: bool) -> Option<Picture> {
    let t = tone(name)?;
    let mut p = Picture::new(side, 112., bg)?;
    let front = scenery::arrange(&mut p, name, detail);
    if matches!(name, "立春" | "冬至") {
        scenery::blossom(&mut p, name == "冬至", detail);
        return Some(p);
    }
    p.ts = front;
    let c = t.paint;
    let ink = match name {
        "小寒" | "小雪" => {
            if light {
                0x4895c6
            } else {
                0xf4fbff
            }
        }
        "元宵节" | "冬至节" => 0xffefd0,
        "雨水" | "谷雨" => 0x1a6588,
        "大雪" => 0x8bbee4,
        _ => t.light,
    };
    let snow = if light { 0xd0e9ff } else { SNOW };
    match name {
        "小寒" => {
            p.line("M3 21Q9 15 10 6M7 15L4 11M8 14L14 16", 0x98683e, 1.6);
            p.fill(
                "M7 16Q1.5 15 2.5 9Q7 10 7 16ZM9 15Q15 13 19 19Q12 20 9 15Z",
                GREEN,
            );
            frost(&mut p, 15.4, 8.8, 0.74, ink);
            p.dot(7., 5.8, 2.1, 0xe46877);
            p.dot(4., 8., 1.25, 0xfa9d88);
        }
        "大寒" => {
            p.fill("M2 17L9 3Q10 1.3 11.3 3.7L14.5 10L17 7L22 18H2Z", c);
            p.fill("M9.9 3L17.6 18H11L8.5 14L10.7 10Z", 0x4c76bb);
            p.fill("M5.5 10L9.2 3Q10 1.6 11 3.7L14 10L11.3 9L10 11L8 8.5ZM14.9 11L17 7L19.8 13L17 11L16 13Z",SNOW);
            p.line("M3 18H21M6 21H16", ink, 1.4);
        }
        "雨水" => {
            p.fill(
                "M6 14C0 14 1 6 6 7C8 0 16 1 17.5 7Q22 6.5 22 11Q22 14 18 14Z",
                snow,
            );
            p.fill("M2 11Q8 14 14 12Q18 13 22 10Q22 14 18 14H6Q3 14 2 11Z", c);
            p.line("M7 16L5 19M13 16L10 21M18 16L16 19", ink, 2.);
        }
        "惊蛰" => {
            p.fill("M9 2H17L11.4 9H17L5 21L8 13H3Z", c);
            p.fill("M9 2L7 11L11 9H8L14 2Z", 0xffdf79);
            p.fill("M10 21Q12 15 22 16Q19 22 10 21Z", GREEN);
            p.dot(17.9, 14.9, 3.05, 0xee5336);
            p.dot(15.1, 15.4, 1.68, 0x293442);
            p.line("M17 12.8L18 17", 0x4b3931, 0.83);
            p.dot(19.2, 14.3, 0.7, 0x452c37);
        }
        "春分" => {
            p.fill(
                "M2 4Q10 6 12 11Q15 9 18.5 12L22 12L18 14Q15 16 11 15L3 21L6 15L2 16L7 12Z",
                c,
            );
            p.fill("M8 14Q10 11 14 12L17.8 13Q12.6 16 8 14Z", SNOW);
            p.fill("M9 12L8.8 3L15 12Z", 0x40567c);
            p.dot(16.3, 11.6, 0.7, 0x23334b);
        }
        "清明" => {
            p.line(
                "M2.6 7Q14 7 21.8 2.9M7 7Q7 15 3 19M14 6Q14 16 10 21M19 5L18 17",
                0x21573e,
                1.15,
            );
            p.fill("M7 7Q3 8 2 13Q6 13 7 7ZM6 12Q11 14 7 19ZM13 8Q10 9 9 14Q12 13 13 8ZM13 14Q17 17 13 21ZM19 10Q23 11 21 16ZM18 14Q15 15 16 20Q19 18 18 14Z",c);
        }
        "谷雨" => {
            p.fill(
                "M2 13Q10 12 11 19Q4 20 2 13ZM11 18Q12 10 21 10Q20 18 11 18Z",
                GREEN,
            );
            p.line("M11 21L11 17", JADE, 1.6);
            p.line("M7 4L5 8M13 2L10 8M19 3L17 6", ink, 1.85);
            p.dot(6.8, 10.4, 1.55, c);
        }
        "立夏" => {
            // 彩绳蛋套。挂绳、蛋壳、网兜和流苏在主岛尺寸仍能分开。
            p.line(
                "M7 11L10 3Q12 1 14 3L18 12M10 18L9 21M12 18V22M14 18L15 21",
                0x32916b,
                1.4,
            );
            p.fill(
                "M12 4C16 4 19 11 18.8 14C18.6 21 5.4 21 5.2 14C5 10 8 4 12 4Z",
                c,
            );
            p.fill("M6 12Q13 18 18 10C22 21 5 23 6 12Z", 0xd94c2f);
            p.line(
                "M5.6 11L14 18.4M8.6 9.7L18 16M18 11L10 18.6M15.3 9.8L6 16",
                0xffd273,
                1.,
            );
            p.line("M6 10Q11 8 18 10M10 19H14", JADE, 1.4);
            p.line("M8.7 8L10 6.7", CREAM, 1.3);
        }
        "小满" => green_wheat(&mut p, c),
        "芒种" => harvest(&mut p, c),
        "夏至" => {
            for a in 0..8 {
                let ts = p.ts;
                p.ts = Transform::from_rotate_at(a as f32 * 45., 12., 12.).post_concat(ts);
                p.line("M12 2V4", 0xee8a28, 1.8);
                p.ts = ts;
            }
            p.dot(12., 12., 6.35, c);
            p.dot(11.2, 11.1, 5.2, 0xffcd54);
            p.line("M8 11Q8.7 9 10 8.7", CREAM, 1.45);
        }
        "小暑" => {
            p.fill(
                "M12 17Q4 14 6 5Q12 6 12 17ZM12 17Q14 7 19 6Q20 14 12 17Z",
                0xcf4875,
            );
            p.fill("M12 16Q5 10 12 2Q19 10 12 16Z", 0xffadc0);
            p.fill("M12 17Q3 17 2 9Q10 10 12 15Q14 10 22 9Q21 17 12 17Z", c);
            p.fill(
                "M11 17Q17 15 22 18Q16 23 9 20L12 19Q6 21 2 19Q5 15 11 17Z",
                GREEN,
            );
        }
        "大暑" => {
            p.fill("M3 6L21 5Q23 16 14 19Q2.5 22 2 9Z", JADE);
            p.fill("M3 6L20 5Q22 14 13 17Q3 19 3 6Z", LEAF);
            p.fill("M3 6L20.3 5Q20 15 12 16Q4 16 3 6Z", c);
            p.line("M7 9L7.3 10M11.2 11V12M15.7 8L15.3 9", 0x603331, 1.55);
        }
        "立秋" => {
            p.fill("M5 17C1.7 8.5 10.5 5 20 2Q19 7 21 10Q20 18.4 5 17Z", c);
            p.fill("M5 17L19.6 3.7Q20.8 16 5 17Z", 0xffbb52);
            p.line("M3 20L17 6M10 13L9 9M11 13L16 13", 0xa54c23, 1.3);
            p.line("M11 21Q19 21 21 16.7", ink, 1.2);
        }
        "处暑" => {
            p.line("M10.6 14L15 21", 0x87512d, 2.1);
            p.fill("M8 16Q3 15 3 9C3 3 13 1 17 3Q25 7 18 15Q14 18 8 16Z", c);
            p.fill("M4 9C5 4 15 2.4 18 5Q23 10 16 14Q8 18 4 9Z", 0xffdf96);
            p.line(
                "M11.6 15.6L9 7M11.6 15.6L16 6M11.6 15.6L6 11M11.6 15.6L18 11",
                0xb97734,
                1.,
            );
            p.line("M15 19Q21 16 21 20", 0xe26c47, 1.35);
        }
        "白露" => {
            p.fill("M2 19Q10 10 22 13Q16 24 2 19Z", GREEN);
            p.line("M3 20L17 15", JADE, 1.15);
            p.fill("M12 2Q18 8 17.1 11.2C16 17 7 16 7 10Q7 7 12 2Z", c);
            p.line("M9 10L10.2 7.8", SNOW, 1.65);
            p.dot(19.6, 8.9, 1.8, ink);
        }
        "秋分" => {
            p.line("M12 15V21", 0x873a20, 1.65);
            p.fill("M12 1.6L15.2 6.2L14 11L20 6.6L19 11L22 10L20 15L16 16L18 19L12 17L5 19L8 16L3 14L2 10L6 11L5 6L10 10L9 6Z",0xe64b29);
            p.fill(
                "M12 2V16.6L6 18L8 16L3 13L2.5 10L6.8 12L5.6 7L10 11L9 6Z",
                0xff9c2e,
            );
            p.line("M12 16V8M7 12L12 16L17 12", 0xa23924, 1.03);
        }
        "寒露" => {
            p.line("M6 21Q11 13 12 5M11 21L16 9", 0xb88142, 1.5);
            p.fill(
                "M10 13Q5 8 13 2Q16 7 10 13ZM14 16Q11 8 19 5Q20 12 14 16Z",
                0xe0ae61,
            );
            p.fill("M6 21Q3 19 2 13Q9 15 6 21Z", GREEN);
            p.fill("M18 13Q25 21 18 21Q12 21 18 13Z", c);
            p.dot(17.1, 17.8, 1., SNOW);
        }
        "霜降" => {
            p.fill("M11 9C1 5 0 19 8 21Q19.2 24 21 14Q21 6 11 9Z", c);
            p.fill("M4 16Q12 23 20 13Q17 25 6 20Z", 0xcd4324);
            p.fill(
                "M12 10Q7 10 6 7L11 7L10 4L14 7L18 6L16 10Q14 11 12 10",
                GREEN,
            );
            p.line("M6 14L7 12.6", CREAM, 1.8);
            frost(&mut p, 17.3, 5.45, 0.46, WATER);
        }
        "立冬" => {
            p.line("M12 17V21", 0xa2754c, 2.35);
            p.fill("M12 2L18 10H16L20 15H18L22 19H2L6 15H4L8 10H6Z", c);
            p.fill(
                "M12 2L18 10L13 8L11 10L9 8L6 10ZM6 13L10 12L12 14L17 12L19 14L12 15.8L9 14L4 15Z",
                snow,
            );
            p.dot(4.3, 5.3, 1.6, 0x81c2e3);
            p.dot(19.9, 8., 1.2, 0x81c2e3);
        }
        "小雪" => {
            frost(&mut p, 9.4, 12.5, 0.85, ink);
            frost(&mut p, 18., 6., 0.44, c);
            p.dot(17.2, 17.9, 1.8, c);
            p.dot(20.9, 13., 1., ink);
        }
        "大雪" => {
            p.line("M6 15L2.7 12M18 15L21.3 11.9", 0x976247, 1.2);
            p.dot(12., 15.9, 6.5, c);
            p.dot(12., 15.7, 5.35, SNOW);
            p.dot(12., 8.8, 5.6, c);
            p.dot(12., 8.9, 4.65, 0xf6fcff);
            p.fill("M7 6.9Q7 2 11.5 2.5Q17 2.3 17.5 6.4Z", 0x3f65a8);
            p.dot(15.4, 3.2, 1.9, 0x88bae8);
            p.line("M6.8 6.3Q13 5.5 17.4 6.7", 0x73aae5, 1.9);
            p.fill(
                "M5.8 11Q12 13 18 11L18 14L16 14.3L18.4 18L15.6 19L13 14.7Q9 15 5.8 14Z",
                0xe8573d,
            );
            p.dot(10., 8.8, 0.83, 0x233948);
            p.dot(14., 8.8, 0.83, 0x233948);
            p.fill("M11.4 9.3L15 10.3L11.4 11Z", 0xf49534);
            p.dot(10.8, 17.1, 0.93, 0x39517c);
            p.dot(3.6, 8., 1.2, c);
            p.dot(20.7, 4.9, 1.1, ink);
        }
        "春节" => {
            p.line("M12 2V22M9 18L8 21M15 18L16 21", 0xda7726, 1.5);
            p.fill("M12 4C-1 4-1 18 12 18C25 18 25 4 12 4Z", c);
            p.line("M9 5Q5 11 9 17M15 5Q19 11 15 17", 0xff8663, 1.3);
            p.line("M8 4H16M8 18H16", GOLD, 2.35);
            p.fill("M12 7L15 11L12 15L9 11Z", CREAM);
        }
        "元宵节" => {
            bowl(&mut p, c);
            p.line("M8 6Q6 5 8 2M15 5Q13 4 15 2", ink, 1.3);
            for (x, y) in [(7., 10.3), (16.6, 9.6), (11.8, 11.7)] {
                p.dot(x, y, 3.65, 0xe9b87c);
                p.dot(x, y - 0.5, 3.1, 0xfff2d6);
            }
        }
        "龙抬头" => {
            p.fill("M3 21Q6 19 2 16L5 15L2 11L6 10L5 5L10 7Q15 5 18 10Q21 8 22 11Q23 15 18 15L13 15.3Q14 17 19 16L17 19L12 19L13 21Z",c);
            p.fill(
                "M3 21Q6 19 2 16L6 15L3 11L10 12L8 15L11 17L10 20Z",
                0x188063,
            );
            p.line("M9 8L6 5L6 2M6 5L3 4M13 7.2L14 3.2L17 2", 0xe5a12f, 1.8);
            p.fill(
                "M8 13Q8 16 10 21H14Q11 18 12 15ZM13 13Q18 9 22 11V13Q19 15 13 13Z",
                CREAM,
            );
            p.dot(13., 10.7, 2.55, 0xffeda0);
            p.dot(13.9, 10.1, 1.39, 0x14383b);
            p.dot(19.9, 11.6, 0.83, JADE);
            p.line("M16 13Q18 17 21 15.8", GOLD, 1.);
        }
        "上巳节" => {
            flower(&mut p, 8.9, 9., 5, 0.82, c);
            p.fill("M12 12Q12 6 19 6Q18 12 12 12Z", GREEN);
            p.fill(
                "M11 12.7Q16 11 21.6 12.6Q21 17 16 17Q11.7 16.6 11 12.7Z",
                0x985034,
            );
            p.line("M11 12.7Q16 14 21.6 12.6", 0xffb860, 1.38);
            p.line("M2.8 17Q6 15.8 12 18Q16 20 21 17M7 21H15", WATER, 1.33);
        }
        "清明节" => {
            // 青团切面露出豆沙，下面一片箬叶。
            p.fill("M2 12Q10 16 22 11Q21 21 13 21Q3 21 2 12Z", JADE);
            p.fill("M3 13C1.5 3 15.5 0 18 10Q20 16 11 17Q3 17 3 13Z", c);
            p.line("M6 10Q6.2 8 9.1 7", 0xd5ef98, 1.6);
            p.fill("M10 17C8 9 18 4 21.2 13Q22 17.3 18 18H12Z", 0x60a03c);
            p.fill("M10.5 16C10 9 18 6.1 20.4 13.8Q21.5 17 10.5 16Z", 0xc6e788);
            p.fill("M12.3 15C13.2 9 17.8 10 19 14.3Q16.6 16 12.3 15Z", 0x8b4345);
            p.line("M3.1 16.6Q12 21 21 15.9", GREEN, 1.35);
        }
        "端午节" => {
            p.fill("M2 16L9 3Q12 .5 15 4L22 16Q23 21 17 21H6Q1 21 2 16Z", JADE);
            p.fill("M3 16L10 3.4Q12 2 14 4L21 16L11 20L4 19Z", c);
            p.fill("M6 11L10 3.4Q12 1.6 14 4L17 9Q13 13 6 11Z", 0xffecb8);
            p.fill("M3 16L5 10L19 19L14 20Z", LEAF);
            p.line("M4 14Q11 18 19 11M6 9L18 19", 0xf7c36b, 1.35);
            p.dot(12., 15., 1.8, 0xaf6740);
        }
        "七夕节" => {
            // 两颗星分列鹊桥两端。桥洞、栏杆和两只相向的喜鹊共用一条弧线。
            p.fill("M2 19C5 6.5 19 6.5 22 19L19 20Q12 8 5 20Z", c);
            p.line("M2.7 17C6 7.3 18 7.3 21.3 17", 0xdf95cf, 1.15);
            p.fill(
                "M7 8L2 7L6.8 12Q11 13 11.6 8Q9 6 7 8ZM17 8L22 7L17 12Q13 13 12.4 8Q15 6 17 8Z",
                0x273a63,
            );
            p.fill(
                "M6 8.7L10.2 9.8Q8.5 13.3 6 8.7ZM18 8.7L13.8 9.8Q15.5 13.3 18 8.7Z",
                SNOW,
            );
            p.dot(10.2, 8.6, 0.49, CREAM);
            p.dot(13.8, 8.6, 0.49, CREAM);
            p.fill("M5 1.7L5.8 3.7L8 4.6L5.8 5.2L5 7L4 5.2L2 4.5L4 3.7ZM18 2L19 3.9L21 4.5L19 5.1L18 7L17 5L15 4.4L17 3.7Z",GOLD);
            p.line("M8.5 20Q11.5 21.7 15.8 20", 0x8bb6e6, 1.3);
        }
        "中元节" => {
            p.fill("M12 2Q18 8 12 12Q5 10 12 2Z", 0xf68a38);
            p.dot(12., 9., 1.85, GOLD);
            p.fill("M12 16L5 8Q2 18 12 18Q21 19 19 8Z", c);
            p.fill(
                "M2 12Q9 11 12 17Q15 11 22 12Q18 21 12 18Q5 19 2 12Z",
                0xffac9b,
            );
            p.line("M5 20.5H17M13 19H20", WATER, 1.2);
        }
        "中秋节" => {
            let rabbit = "M6 12Q2 7 4.5 5.2Q6.2 4.6 9 10C8 6 8 2.4 9.6 2.4Q12.3 2.6 11.2 10.7Q14.3 12.6 13 15.3C20 9.5 23.6 20.6 16 20.9Q6 22 4.4 17.2Q1 14.2 6 12Z";
            if light {
                p.line(rabbit, 0xe8ab65, 0.84);
                p.dot(19., 16.9, 2.66, 0xe8ab65);
            }
            p.fill(rabbit, 0xfffae1);
            p.dot(5.8, 14.1, 0.84, 0x74443d);
            p.dot(19., 16.9, 2.28, SNOW);
            p.fill(
                "M5 6Q7 7 8 11Q6 10 5 6ZM9.6 4.5Q10.7 5.1 10.1 10.7Q9 8 9.6 4.5Z",
                0xf7aa9c,
            );
            p.dot(7., 16., 1., 0xffb8a2);
        }
        "重阳节" => {
            p.fill(
                "M12 18Q4 12 2 17Q6 22 12 20Q18 23 22 17Q19 14 12 18Z",
                GREEN,
            );
            chrysanthemum(&mut p, c);
        }
        "冬至节" => {
            p.fill("M2.3 17Q1.6 12.3 5.6 10.2Q6 8 8.5 8.2Q10.5 5.4 13 7Q16 6.2 17.3 9Q20.6 9.2 20.6 13L22 16Q20.4 19.8 13.5 20.2Q6 20.8 2.3 17Z",c);
            p.fill("M3.6 16.5C4 13 6 12.6 7 10Q8.7 10 10 8.3L12.6 8.7Q14.8 7.5 16 10L18.4 11.1Q18 13 20.6 15.7Q14 20 3.6 16.5Z",0xffebc7);
            p.fill("M4.8 16C8 11.8 16 10 19.6 15.6Q14 18.5 4.8 16Z", 0xffcd88);
            p.line(
                "M5.8 10.7L7.8 12.8M9.3 8.5L11 11.1M13.2 7.8L14 10.6M17.2 9.8L16.7 11.5",
                0xc27b3c,
                1.13,
            );
            p.line("M7.4 5.7Q6 4.6 7.4 2.7M15.4 4.7Q14.3 3.4 15.5 2", ink, 1.33);
        }
        "腊八节" => {
            bowl(&mut p, c);
            p.fill("M3 12Q5 5 12 7Q19 5 21 12Q14 16 3 12Z", 0xe9a583);
            for (x, y, color) in [
                (7., 10., 0xaf372d),
                (11., 8., CREAM),
                (14., 11., 0x964344),
                (17., 9., GOLD),
                (10., 12., 0x72454e),
            ] {
                p.dot(x, y, 1.75, color);
            }
            p.line("M16 9L21 3", 0xb77540, 2.);
        }
        "除夕" => {
            p.line("M6 5Q8 7 10 5L14 2M10 5L13 12", 0xb07d35, 1.3);
            p.fill("M6 5L12 7L8 20L2 18ZM12 11L18 9L22 19L15 22Z", c);
            p.line(
                "M6 6.7L11 8.3M3 16.5L8 18.2M13.5 12L18.1 10.4M15 20L21 17.5",
                GOLD,
                1.7,
            );
            p.fill("M18 2L19 4L22 5L19 6L18 8L17 6L14 5L17 4Z", 0xffb930);
        }
        _ => return None,
    }
    if detail {
        accents(&mut p, name);
    }
    Some(p)
}

// 卡片尺度才出现的叶脉、器皿花纹、丝线和水面反光。缩小后保留大色块。
fn accents(p: &mut Picture, name: &str) {
    match name {
        "小寒" => {
            p.line("M2.9 10.2L5.5 13.2M11 15.5L15.9 17.2", 0x94d690, 0.46);
            p.dot(6.5, 5.1, 0.65, 0xffcbc4);
        }
        "大寒" => p.line(
            "M5 14L8 11M11 4L12.4 8M16 15L17.2 12M15 20.6H20",
            0xc5e8f4,
            0.65,
        ),
        "雨水" => {
            p.line(
                "M7.3 7.8C9.1 2.8 14 3.7 15.2 6.4M3.6 10Q3.8 8.5 5.4 8.4",
                0xffffff,
                0.94,
            );
            p.line("M17 17.1L16.4 18M6.7 16.6L6.1 17.5", 0x8ed2f6, 0.51);
        }
        "惊蛰" => {
            p.dot(14.8, 14.8, 0.45, SNOW);
            p.line(
                "M13 20L19 18M14.6 14L13.6 12.8M16 14L15.4 12.5",
                0x225638,
                0.44,
            );
        }
        "春分" => {
            p.line("M4 5.6L9 10.3M3 15.3L8 14.2", 0x97c1e3, 0.5);
            p.fill("M15 13L18 12.6L17.4 13.8L14.3 14.7Z", 0xd57353);
        }
        "清明" => p.fill(
            "M9 7Q11 8 10 11Q8 10 9 7ZM15 6Q17 11 16 13Q14 11 15 6ZM18 9Q14 10 15 12Q17 12 18 9Z",
            0x85c863,
        ),
        "谷雨" => p.line(
            "M4 14.4L9 17.1M13 16.6L19 11.8M12 20Q14 18.5 16 19",
            0xacdf92,
            0.57,
        ),
        "立夏" => p.line(
            "M7.4 11Q11.9 9.8 16.6 11M10 19.9L9.9 21.5M13.8 19.6L14.6 21.2",
            0xffeca3,
            0.55,
        ),
        "小满" => p.line(
            "M8 10L9.2 14M11.8 6L12 10M16.2 7.1L18.8 3.6M16 13L20 11.5M11 17.4L15.9 16.4",
            0xe7ef86,
            0.61,
        ),
        "芒种" => p.line(
            "M8.8 5L6.5 4.7M14 4.6L15.2 6M9.5 11L11 9.2M18.7 6.4L18.9 8M16 11L15.5 13",
            0xffef90,
            0.57,
        ),
        "夏至" => p.line("M14.4 15.1Q16.4 13.7 15.7 11.6", 0xffe790, 0.66),
        "小暑" => {
            p.fill("M9 14Q9.8 11 12 8Q14.2 11 14.6 14Q12 17 9 14Z", 0xffccd1);
            p.line(
                "M12 18L8 19M12 18L18 18.5M9 14L5 11M15 14L19 11",
                0xffc19b,
                0.39,
            );
        }
        "大暑" => {
            p.line("M5 7.6L11 7.1M7 14.9Q12 18 17.5 14.1", 0xffd593, 0.51);
            p.line(
                "M9.6 8L10 8.8M14 12.6L14.5 11.8M18 7.4L17.6 8",
                0x753b36,
                0.67,
            );
        }
        "立秋" => p.line(
            "M7.7 15.3L6.8 11.7M13.2 9L12.8 6.8M14 10L17.2 9M9 15.7L13 15.5",
            0xffdc77,
            0.73,
        ),
        "处暑" => {
            p.line("M7 13Q9 6 14 5M12 15L17 8", 0xffefa3, 0.6);
            p.line("M20 19L19.3 21M21 19L21 21", 0xe44832, 0.89);
        }
        "白露" => {
            p.fill("M8.7 12Q13 14 16 9Q16 16 8.7 12Z", 0xa2e3e2);
            p.dot(18.9, 8.4, 0.57, SNOW);
            p.line("M10 18L12.8 18.1M15.8 15.5L19 14", 0xb3dd6f, 0.43);
        }
        "秋分" => p.line("M8.6 13L7.3 9M14.9 14L17 10M12 7V4.8", 0xffc46d, 0.5),
        "寒露" => p.line(
            "M7.8 17Q10.6 10 12.6 4.1M16 12L18 7M13 9L11 9M15 11L14 9",
            0xffebaf,
            0.52,
        ),
        "霜降" => {
            p.fill("M5 16Q11 23 18 14Q15 21.6 8 19.6Z", 0xffae45);
            p.line("M13 8L11 6.3M12 9L9 8", 0xaace61, 0.54);
        }
        "立冬" => p.line("M6.6 17.1L9 16.7L12 18L15 16.5L18 17.1", 0x99d9ca, 0.67),
        "小雪" => p.line(
            "M7 12.6L8 10.7L10.3 10.6L11.6 12.6L10.5 14.5L8 14.5Z",
            SNOW,
            0.55,
        ),
        "大雪" => {
            p.line(
                "M6.8 12.5Q11 14 17 12.6M14.6 15.2L16.1 17.2",
                0xffbe73,
                0.62,
            );
            p.dot(8.5, 10.1, 0.68, 0xfda684);
            p.dot(15.7, 10.1, 0.68, 0xfda684);
        }
        "春节" => {
            p.line("M3 11H8M16 11H21M11 19V22M13 19V22", GOLD, 0.61);
            p.line("M12 9L13.3 11L12 13L10.7 11Z", 0xda3f20, 0.69);
        }
        "元宵节" => {
            p.line(
                "M8 17.3Q12 19.4 17 17M5.5 9.6Q5.7 8 7.4 8M15 9.3L16 8",
                0xfffeea,
                0.7,
            );
            p.dot(12.3, 16.9, 0.71, 0xffcb67);
        }
        "龙抬头" => {
            p.line(
                "M14 13Q16 17.2 20.9 18.1Q22 19 20.8 19.8M7 10L10 9",
                0xfbc45f,
                0.5,
            );
            p.dot(13.6, 9.7, 0.38, SNOW);
        }
        "上巳节" => p.line(
            "M3.6 20L5 19.7M17 20.7L20 20M13 14.1L14.8 15.4M15.8 9L18 7",
            0xf6d889,
            0.5,
        ),
        "清明节" => {
            p.dot(15.4, 12.3, 0.68, 0xd98067);
            p.dot(17.4, 13.3, 0.47, 0xf3aea2);
            p.line("M5 15L7 16.3M12 19.5Q16 19.7 20 17", 0xa1dc67, 0.5);
        }
        "端午节" => {
            p.line(
                "M6 12L10 14M6 16L11 18M14 13L18 10M16 15L19 13",
                0x89c969,
                0.5,
            );
            p.line(
                "M12 15C9 13 11 11 12 15C14 12 16 15 12 15L13.1 18.5M12 15L10.6 18",
                0xffdd75,
                0.56,
            );
        }
        "七夕节" => p.line(
            "M5.8 13L6.8 15M9 11L9.7 13M14.5 11L14 13M18.5 14L17.2 15.8",
            0xffb7d1,
            0.62,
        ),
        "中元节" => p.line("M5.3 13.9L10.1 17M17.7 13L13 17M8 21.9H14", 0xffd098, 0.6),
        "中秋节" => p.line(
            "M11.4 19.5Q12.3 16.4 15 16M4.8 15.2L2.7 15.7M5.1 15.8L3.4 16.8",
            0xe7b578,
            0.48,
        ),
        "重阳节" => p.line("M3.6 17.8L8 19.1M16 19.1L20 17.2", 0xc1dd76, 0.58),
        "冬至节" => p.line("M6.7 15.3Q13 12 16 13.6M11.1 5Q12 4 11 2.8", 0xfff8db, 0.83),
        "腊八节" => {
            p.line(
                "M8 17.4Q12 19 16 17.4M14.1 8.4L15 8M6.8 11.5L8 12.4",
                0xffe6a9,
                0.63,
            );
            p.dot(12.8, 12.7, 0.83, 0xffdcac);
        }
        "除夕" => p.line(
            "M7.8 10.2L8.7 12.4L6.5 13.6L5.5 11.6ZM16.5 13L18.8 14.6L17.4 16.3L15.6 15.1Z",
            0xffec98,
            0.61,
        ),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::calendar::guide::Group;
    fn names() -> impl Iterator<Item = &'static str> {
        [Group::Terms, Group::Festivals]
            .into_iter()
            .flat_map(|g| g.stories())
            .map(|s| s.name)
    }
    fn luminance(bgr: u32) -> f32 {
        let [r, g, b] = theme::channels(bgr).map(|v| {
            let n = v as f32 / 255.;
            if n <= 0.04045 {
                n / 12.92
            } else {
                ((n + 0.055) / 1.055).powf(2.4)
            }
        });
        r * 0.2126 + g * 0.7152 + b * 0.0722
    }
    #[test]
    fn almanac_emblems_match_all_names_and_keep_their_margins() {
        assert_eq!(names().count(), 37);
        assert!(name_color("当天是", true).is_none());
        assert!(name_color("14天", false).is_none());
        for light in [false, true] {
            let bg = theme::for_mode(light).bg;
            let l = luminance(bg);
            let mut images = std::collections::HashSet::new();
            for name in names() {
                let c = luminance(name_color(name, light).unwrap());
                let ratio = (l.max(c) + 0.05) / (l.min(c) + 0.05);
                assert!(ratio >= 4.5, "{name} light={light} 文字对比 {ratio}");
                let (wash, label) = card_colors(name, light).unwrap();
                let ink_l = luminance(label);
                let bg_l = luminance(wash);
                assert!(
                    (ink_l.max(bg_l) + 0.05) / (ink_l.min(bg_l) + 0.05) >= 4.5,
                    "{name} 卡片对比度不足"
                );
                for n in [22usize, 24, 30, 36, 48, 54, 60, 72] {
                    let p = paint(name, light, n as i32).unwrap();
                    let pixels = p.pix.pixels();
                    let mut ink = 0;
                    for (i, p) in pixels.iter().enumerate() {
                        if *p == pixels[0] {
                            continue;
                        }
                        ink += 1;
                        assert!(
                            i >= n && i < n * (n - 1) && i % n > 0 && i % n < n - 1,
                            "{name} light={light} {n} 被裁切 {i}"
                        );
                    }
                    assert!(ink > n * n / 8, "{name} 缺少图形");
                    if n == 24 {
                        assert!(images.insert(p.pix.take()), "重复图标 {name}");
                    }
                }
            }
        }
    }
    #[test]
    fn circular_scenes_keep_the_view_and_an_uncropped_foreground() {
        let mut issues = Vec::new();
        for name in names() {
            for (n, detail) in [
                (22usize, false),
                (24, false),
                (48, true),
                (66, true),
                (110, true),
                (275, true),
            ] {
                let wash = card_colors(name, true).unwrap().0;
                let pic = render(name, true, n as i32, wash, detail).unwrap();
                let pixels = pic.pix.pixels();
                let mut outside = 0;
                let mut border = false;
                for (i, px) in pixels.iter().enumerate() {
                    if *px == pixels[0] {
                        continue;
                    }
                    let (x, y) = (i % n, i / n);
                    border |= x == 0 || y == 0 || x == n - 1 || y == n - 1;
                    let unit = 112. / n as f32;
                    let r = ((x as f32 + 0.5) * unit - 52.).hypot((y as f32 + 0.5) * unit - 56.);
                    if r > 48. {
                        outside += 1;
                    }
                }
                if border || outside == 0 {
                    issues.push((name, n, border, outside));
                }
                assert_ne!(pixels[n / 2 * n + n / 5], pixels[0], "{name} 圆内缺少远景");
            }
        }
        assert!(issues.is_empty(), "窗沿、画布边界 {issues:?}");
    }

    #[test]
    #[ignore = "仅在 GONGXUDAO_ART_CHECK 目录下导出节气与节日两套配色"]
    fn almanac_emblem_review() {
        let out = std::path::PathBuf::from(std::env::var_os("GONGXUDAO_ART_CHECK").unwrap());
        let mut html=String::from("<!doctype html><meta charset=utf-8><title>共序岛 · 岁时图标</title><style>body{font:16px 'Microsoft YaHei UI';margin:0}section{display:grid;grid-template-columns:repeat(8,1fr);gap:13px 6px;padding:24px}div{display:flex;align-items:center;gap:6px;font-weight:600}img{width:48px;height:48px}</style>");
        for light in [false, true] {
            html.push_str(&format!(
                "<section style='background:#{:06x}'>",
                native(theme::for_mode(light).bg)
            ));
            for (i, name) in names().enumerate() {
                let (wash, _) = card_colors(name, light).unwrap();
                let large = render(name, light, 110, wash, true).unwrap();
                let mut tile = png::Encoder::new(
                    std::fs::File::create(out.join(format!("card-{light}-{i}.png"))).unwrap(),
                    110,
                    110,
                );
                tile.set_color(png::ColorType::Rgba);
                tile.write_header()
                    .unwrap()
                    .write_image_data(large.pix.data())
                    .unwrap();
                let p = paint(name, light, 48).unwrap();
                let file = format!("{light}-{i}.png");
                let mut png =
                    png::Encoder::new(std::fs::File::create(out.join(&file)).unwrap(), 48, 48);
                png.set_color(png::ColorType::Rgba);
                png.write_header()
                    .unwrap()
                    .write_image_data(p.pix.data())
                    .unwrap();
                let c = native(name_color(name, light).unwrap());
                html.push_str(&format!(
                    "<div style='color:#{c:06x}'><img alt='{name}' src='{file}'>{name}</div>"
                ));
            }
            html.push_str("</section>");
        }
        std::fs::write(out.join("almanac.html"), html).unwrap();
    }
}
