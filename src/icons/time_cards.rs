//! 岁时图标、番茄时钟进度环和主岛的动态番茄。按显示尺寸直接栅格化。
pub(crate) mod almanac;
use super::{island_icons::blit, shape};
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform,
};
use windows_sys::Win32::Graphics::Gdi::HDC;

struct Picture {
    pix: Pixmap,
    ts: Transform,
}
fn rgb(hex: u32) -> Color {
    Color::from_rgba8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255)
}
fn native(c: u32) -> u32 {
    (c & 255) << 16 | (c & 0xff00) | (c >> 16 & 255)
}
impl Picture {
    fn new(side: i32, base: f32, bg: u32) -> Option<Self> {
        if side <= 0 {
            return None;
        }
        let mut pix = Pixmap::new(side as u32, side as u32)?;
        pix.fill(rgb(native(bg)));
        Some(Self {
            pix,
            ts: Transform::from_scale(side as f32 / base, side as f32 / base),
        })
    }
    fn draw(&mut self, path: Path, color: u32, width: f32) {
        let mut paint = Paint::default();
        paint.set_color(rgb(color));
        paint.anti_alias = true;
        if width > 0. {
            let stroke = Stroke {
                width,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Default::default()
            };
            self.pix.stroke_path(&path, &paint, &stroke, self.ts, None);
        } else {
            self.pix
                .fill_path(&path, &paint, FillRule::Winding, self.ts, None);
        }
    }
    fn dot(&mut self, x: f32, y: f32, r: f32, c: u32) {
        if let Some(path) = PathBuilder::from_circle(x, y, r) {
            self.draw(path, c, 0.);
        }
    }
    fn fill(&mut self, d: &str, c: u32) {
        self.draw(shape(d), c, 0.)
    }
    fn line(&mut self, d: &str, c: u32, w: f32) {
        self.draw(shape(d), c, w)
    }
    fn arc(&mut self, ratio: f32, width: f32, c: u32) {
        let n = (ratio * 180.).ceil().max(1.) as usize;
        let mut b = PathBuilder::new();
        b.move_to(100., 10.);
        for i in 1..=n {
            let a = ratio * std::f32::consts::TAU * i as f32 / n as f32;
            b.line_to(100. + 90. * a.sin(), 100. - 90. * a.cos());
        }
        if let Some(p) = b.finish() {
            self.draw(p, c, width);
        }
    }
    unsafe fn place(mut self, dc: HDC, x: i32, y: i32) {
        for pixel in self.pix.data_mut().as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        blit(dc, x, y, self.pix.width() as i32, self.pix.data());
    }
}

/// 进度按剩余秒数重绘，圆头在上方闭合。分钟数字交给系统字体绘制。
pub(crate) unsafe fn dial(dc: HDC, x: i32, y: i32, side: i32, bg: u32, color: u32, ratio: f32) {
    let Some(mut p) = Picture::new(side, 200., bg) else {
        return;
    };
    let base = rgb(native(bg));
    let c = rgb(native(color));
    let mix = |a: f32, b: f32| ((a * 0.83 + b * 0.17) * 255.).round() as u32;
    let track = (mix(base.red(), c.red()) << 16)
        | (mix(base.green(), c.green()) << 8)
        | mix(base.blue(), c.blue());
    p.arc(1., 9., track);
    if ratio > 0. {
        p.arc(ratio.min(1.), 9., native(color));
    }
    for i in 0..60 {
        let a = std::f32::consts::TAU * i as f32 / 60.;
        p.dot(
            100. + 78. * a.sin(),
            100. - 78. * a.cos(),
            if i % 5 == 0 { 1.35 } else { 0.65 },
            if i % 5 == 0 { native(color) } else { track },
        );
    }
    p.place(dc, x, y);
}

// 24 DIP 主岛图标。果实微微弹起时收窄，叶冠略滞后。暂停后回到静止姿态。
const TOMATO_PERIOD: f32 = 2.4;
/// 每 9 个图标节拍一次抛物线起落。图标和数字共用位移，不改变主岛的命中范围。
fn jump(seconds: f32) -> f32 {
    let u = seconds.rem_euclid(0.60) / 0.60;
    4. * u * (1. - u)
}
#[cfg(test)]
fn island_tomato(side: i32, light: bool, seconds: Option<f32>) -> Option<Picture> {
    tomato_frame(side, light, seconds, false)
}
fn tomato_frame(side: i32, light: bool, seconds: Option<f32>, ringing: bool) -> Option<Picture> {
    let bg = crate::config::theme::for_mode(light).bg;
    let mut p = Picture::new(side, 24., bg)?;
    let at = seconds.unwrap_or_default();
    let t = at.rem_euclid(TOMATO_PERIOD) * std::f32::consts::TAU / TOMATO_PERIOD;
    let hop = (0.5 - 0.5 * t.cos()).powi(2);
    let (tilt, leaves, sx, sy, dy) = if ringing {
        let air = jump(at);
        let land = (1. - air).powi(4);
        (
            14. * (t * 2.).sin() + 5. * (t * 8.).sin(),
            -18. * (t * 6. - 0.36).sin(),
            0.98 + 0.082 * land - 0.058 * air,
            0.97 - 0.16 * land + 0.051 * air,
            1.1 * land,
        )
    } else if seconds.is_some() {
        (
            6.5 * t.sin(),
            -10. * (t - 0.55).sin(),
            1. - 0.042 * hop,
            1. + 0.03 * hop,
            -1.15 * hop,
        )
    } else {
        (0., 0., 1., 1., 0.)
    };
    p.ts = Transform::from_translate(-12., -14.)
        .post_scale(sx, sy)
        .post_rotate(tilt)
        .post_translate(12., 14. + dy)
        .post_concat(p.ts);
    let (rim, fruit, glow, stem, sprout) = if light {
        (0xc23729, 0xf14a35, 0xff7350, 0x156447, 0x359a50)
    } else {
        (0xd93b2e, 0xff6047, 0xff865c, 0x218957, 0x7adc76)
    };
    p.fill("M12 7.4C6.3 4.2 1.9 8.4 2.1 13.6C2.2 18.2 6 22.2 11.9 21.4C18.5 22.2 22.1 17.6 21.9 12.9C21.8 8.2 17.3 4.2 12 7.4Z",rim);
    p.fill("M12 7.4C6.3 4.2 2 8.6 2.6 13.3C3.4 19.1 8.5 20 12 19.4C18.2 19.2 21.3 15.7 20.7 11.1C20 7.1 16.1 5.2 12 7.4Z",fruit);
    p.fill(
        "M3.1 13C3 8 8.1 5.5 11.8 8.3C8.6 9.4 9.7 14.6 5.9 15.4Q3.9 15.9 3.1 13Z",
        glow,
    );
    if seconds.is_none() {
        p.line("M10 12.5V17.3M14 12.5V17.3", 0xfffae4, 2.25);
    } else {
        p.line("M5.6 13.6Q5.6 11.7 6.9 10.9", 0xffefd5, 1.65);
        p.dot(6.1, 15.7, 0.58, 0xffd5a8);
    }
    p.ts = Transform::from_rotate_at(leaves, 12., 7.5).post_concat(p.ts);
    p.fill("M12.5 6.1Q13 3.2 15.2 3Q15.7 5.5 13.6 7.1Q17.1 5.9 19.5 8.6Q16.7 9.6 13.8 8.4Q15.3 10.5 14.3 11.6Q12 10.8 11.2 8.8Q9.6 10.5 7.1 9.8Q7.3 8.1 9.7 7.5Q6.9 7.4 6.2 5.2Q9.1 4.1 12.5 6.1Z",stem);
    p.fill(
        "M6.6 5.3Q9.6 4.2 12.3 6.2Q10.4 7.4 6.6 5.3ZM12.1 7.3Q16.7 5.8 19.4 8.5Q15.4 8.2 12.1 7.3Z",
        sprout,
    );
    Some(p)
}

pub(crate) unsafe fn draw_countdown(
    dc: HDC,
    x: i32,
    y: i32,
    side: i32,
    seconds: Option<f32>,
    ringing: bool,
) -> i32 {
    let dy = if ringing {
        ((4. - 8. * jump(seconds.unwrap_or_default())) * side as f32 / 24.).round() as i32
    } else {
        0
    };
    if let Some(p) = tomato_frame(side, crate::config::theme::is_light(), seconds, ringing) {
        p.place(dc, x, y + dy);
    }
    dy
}

pub(crate) unsafe fn tomato(dc: HDC, x: i32, y: i32, side: i32, bg: u32) {
    let Some(mut p) = Picture::new(side, 28., bg) else {
        return;
    };
    p.fill("M14 8C-3 1 -1 27 14 26C29 27 31 1 14 8Z", 0xe64a3e);
    p.fill("M14 8Q7 1 3 13Q3 22 13 23C25 23 28 5 14 8Z", 0xff6852);
    p.fill(
        "M14 9Q7 10 5 7Q11 6 13 7Q10 4 10 2L15 6L17 1Q19 2 17 7Q21 4 25 7L18 10L19 14L13 10L9 13Z",
        0x278362,
    );
    p.line("M6 16Q6 14 8 13", 0xffc9a4, 1.8);
    p.place(dc, x, y);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn countdown_icon_moves_loops_and_stays_in_bounds() {
        for light in [true, false] {
            for side in [24, 30, 36, 42, 48, 54, 60, 72] {
                let frame = |t| island_tomato(side, light, t).unwrap().pix;
                let rest = frame(Some(0.));
                assert!(rest.data() == frame(Some(TOMATO_PERIOD)).data());
                assert!(rest.data() != frame(Some(0.73)).data());
                assert!(rest.data() != frame(None).data());
                let s = side as usize;
                for f in 0..=36 {
                    let alarm = tomato_frame(side, light, Some(crate::icons::seconds_at(f)), true)
                        .unwrap()
                        .pix;
                    assert!(alarm.data() != rest.data());
                    let p = frame((f < 36).then(|| crate::icons::seconds_at(f)));
                    let data = p.pixels();
                    for i in 0..s {
                        for at in [i, s * (s - 1) + i, i * s, i * s + s - 1] {
                            assert_eq!(data[at], data[0], "裁切了番茄 {light} {side} {f} {at}");
                            assert_eq!(
                                alarm.pixels()[at],
                                alarm.pixels()[0],
                                "裁切到点动画 {light} {side} {f} {at}"
                            );
                        }
                    }
                }
            }
        }
    }
    #[test]
    #[ignore = "独立计时并导出实装图标各节拍"]
    fn countdown_icon_review() {
        let root = std::path::PathBuf::from(std::env::var_os("GONGXUDAO_ART_CHECK").unwrap());
        for side in [24, 36, 54, 60, 72] {
            let mut samples = Vec::new();
            let n = side as usize;
            let mut strip = vec![0u8; n * n * 2 * 7 * 4];
            for (row, light) in [false, true].into_iter().enumerate() {
                for f in 0..=36 * 3 {
                    let now = std::time::Instant::now();
                    let p = island_tomato(
                        side,
                        light,
                        (f > 0).then(|| crate::icons::seconds_at(f - 1)),
                    )
                    .unwrap();
                    samples.push(now.elapsed());
                    std::hint::black_box(&p);
                    if f == 0 || (f <= 36 && (f - 1) % 6 == 0) {
                        let col = if f == 0 { 6 } else { (f - 1) as usize / 6 };
                        for y in 0..n {
                            let i = ((row * n + y) * 7 + col) * n * 4;
                            strip[i..i + 4 * n]
                                .copy_from_slice(&p.pix.data()[y * n * 4..(y + 1) * n * 4]);
                        }
                    }
                }
            }
            samples.sort();
            eprintln!(
                "番茄 {side}px，{} 帧，P50 {:?}，P95 {:?}",
                samples.len(),
                samples[samples.len() / 2],
                samples[samples.len() * 95 / 100]
            );
            let path = root.join(format!("tomato-{side}.png"));
            let mut png = png::Encoder::new(
                std::fs::File::create(path).unwrap(),
                side as u32 * 7,
                side as u32 * 2,
            );
            png.set_color(png::ColorType::Rgba);
            png.write_header()
                .unwrap()
                .write_image_data(&strip)
                .unwrap();
        }
    }
}
