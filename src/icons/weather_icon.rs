//! 本地绘制的彩色天气图标：按类型与相位生成常驻微动画的单帧。
use std::f32::consts::{FRAC_PI_4, PI, TAU};
use windows_sys::Win32::Graphics::Gdi::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Clear,
    Partial,
    Cloud,
    Fog,
    Rain,
    Snow,
    Storm,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Icon {
    pub kind: Kind,
    pub night: bool,
}
pub fn from_code(code: i64, night: bool) -> Option<Icon> {
    let kind = match code {
        0 => Kind::Clear,
        1 | 2 => Kind::Partial,
        3 => Kind::Cloud,
        45 | 48 => Kind::Fog,
        51 | 53 | 55 | 56 | 57 | 61 | 63 | 65 | 66 | 67 | 80 | 81 | 82 => Kind::Rain,
        71 | 73 | 75 | 77 | 85 | 86 => Kind::Snow,
        95 | 96 | 97 | 99 => Kind::Storm,
        _ => return None,
    };
    Some(Icon {
        kind,
        night: night && matches!(kind, Kind::Clear | Kind::Partial),
    })
}

/// 各天气类型完整循环一次的周期（秒），所有子动画都使用它的整数倍相位。
pub fn period(icon: Icon) -> f32 {
    match icon.kind {
        Kind::Clear if icon.night => 4.8,
        Kind::Clear => 8.0,
        Kind::Partial => 4.4,
        Kind::Cloud => 5.0,
        Kind::Fog => 4.0,
        Kind::Rain => 2.1,
        Kind::Snow => 3.6,
        Kind::Storm => 2.4,
    }
}

fn cloud_shape(x: f32, y: f32) -> f32 {
    ((x + 4.5).hypot(y) - 4.5)
        .min((x - 1.0).hypot(y + 2.3) - 5.5)
        .min(crate::icons::island_icons::rounded(
            x, y, 1.2, 1.2, 17.2, 8.4, 4.2,
        ))
}
fn cloud_at(x: f32, y: f32, cx: f32, cy: f32, scale: f32) -> f32 {
    cloud_shape((x - cx) / scale, (y - cy) / scale) * scale
}
/// 一帧内所有像素共用笔画端点。包围盒额外留出半个物理像素的抗锯齿范围。
struct BrushLine {
    a: (f32, f32),
    b: (f32, f32),
    half: f32,
    bounds: [f32; 4],
}
impl BrushLine {
    fn new(a: (f32, f32), b: (f32, f32), half: f32, aa: f32) -> Self {
        let pad = half + aa;
        Self {
            a,
            b,
            half,
            bounds: [
                a.0.min(b.0) - pad,
                a.1.min(b.1) - pad,
                a.0.max(b.0) + pad,
                a.1.max(b.1) + pad,
            ],
        }
    }
    fn distance(&self, x: f32, y: f32) -> f32 {
        let [left, top, right, bottom] = self.bounds;
        if x < left || x > right || y < top || y > bottom {
            return f32::INFINITY;
        }
        crate::icons::island_icons::segment(x, y, self.a, self.b) - self.half
    }
}

struct Sun {
    x: f32,
    y: f32,
    r: f32,
    rays: [BrushLine; 8],
}
impl Sun {
    fn new(p: f32, partial: bool, aa: f32) -> Self {
        let wave = (TAU * 2. * p).sin();
        let (x, y, r, inner, outer, half) = if partial {
            (
                8.3 + 0.95 * (TAU * p).sin(),
                7.9 + 0.22 * (TAU * p + 0.8).sin(),
                2.80 + 0.08 * wave,
                0.90,
                2.05,
                0.62,
            )
        } else {
            (12., 12., 4.72 + 0.16 * wave, 1.12, 3.0, 0.80)
        };
        let rays = std::array::from_fn(|index| {
            let (s, c) = (TAU * p + index as f32 * FRAC_PI_4).sin_cos();
            let point = |len: f32| (x + c * (r + len), y + s * (r + len));
            BrushLine::new(point(inner), point(outer), half, aa)
        });
        Self { x, y, r, rays }
    }
    fn sample(&self, x: f32, y: f32, aa: f32) -> Option<(f32, f32)> {
        let radius = (x - self.x).hypot(y - self.y);
        let mut distance = radius - self.r;
        if distance > 4. + aa {
            return None;
        }
        if distance > 0.0 {
            for ray in &self.rays {
                distance = distance.min(ray.distance(x, y));
            }
        }
        (distance <= aa).then_some((radius, distance))
    }
}

struct Precipitation {
    lines: Vec<([u8; 3], BrushLine)>,
}
impl Precipitation {
    fn new(p: f32, kind: Kind, aa: f32, bg: [u8; 3], blue: [u8; 3], hi: [u8; 3]) -> Self {
        use crate::icons::island_icons::mix;
        let mut lines = Vec::new();
        let count = match kind {
            Kind::Storm => 2,
            Kind::Rain | Kind::Snow => 3,
            _ => 0,
        };
        for index in 0..count {
            let i = index as f32;
            let u = if kind == Kind::Storm {
                p * 2. + i * 0.5
            } else {
                p + i / 3.
            }
            .rem_euclid(1.);
            let fall = if kind == Kind::Snow { 0.22 } else { 0.20 };
            let fade = (u / 0.14).clamp(0., 1.) * ((1. - u) / fall).clamp(0., 1.);
            if fade <= 0.02 {
                continue;
            }
            match kind {
                Kind::Storm => {
                    let x = if index == 0 { 5.2 } else { 19. };
                    let y = 15.4 + 3.1 * u;
                    lines.push((
                        mix(bg, blue, fade),
                        BrushLine::new((x + 0.4, y), (x - 0.4, y + 1.8), 0.68, aa),
                    ));
                }
                Kind::Rain => {
                    let x = 7.9 + i * 5.;
                    let y = 16. + 3.2 * u;
                    lines.push((
                        mix(bg, mix(blue, hi, 0.28), fade),
                        BrushLine::new((x + 0.5, y), (x - 0.55, y + 2.25), 0.82, aa),
                    ));
                }
                Kind::Snow => {
                    let x = 7.8 + i * 4.5 + 0.62 * (TAU * (u * 1.35 + i * 0.31)).sin();
                    let y = 15.4 + 4.6 * u;
                    let rotation = TAU * (u * 0.45 + i * 0.21);
                    let color = mix(bg, mix(blue, [255; 3], 0.45), fade);
                    for arm in 0..3 {
                        let (s, c) = (rotation + arm as f32 * PI / 3.).sin_cos();
                        lines.push((
                            color,
                            BrushLine::new(
                                (x - c * 1.28, y - s * 1.28),
                                (x + c * 1.28, y + s * 1.28),
                                0.55,
                                aa,
                            ),
                        ));
                    }
                }
                _ => {}
            }
        }
        Self { lines }
    }
    fn draw(&self, x: f32, y: f32, step: usize, layer: &mut dyn FnMut([u8; 3], f32)) {
        for group in self.lines.chunks_exact(step) {
            let mut distance = f32::INFINITY;
            for (_, line) in group {
                distance = distance.min(line.distance(x, y));
            }
            if distance.is_finite() {
                layer(group[0].0, distance);
            }
        }
    }
}

fn moon(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> f32 {
    ((x - cx).hypot(y - cy) - r).max(-((x - cx - r * 0.58).hypot(y - cy + r * 0.43) - r * 0.85))
}
fn sparkle(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> f32 {
    let stroke = crate::icons::island_icons::stroke;
    let arm = r * 0.30;
    stroke(x, y, &[(cx, cy - r), (cx, cy + r)], arm).min(stroke(
        x,
        y,
        &[(cx - r, cy), (cx + r, cy)],
        arm,
    ))
}
fn lightning(x: f32, y: f32) -> f32 {
    let points = [
        (13.0, 13.2),
        (8.6, 19.4),
        (12.0, 19.4),
        (11.1, 22.25),
        (16.8, 17.2),
        (13.4, 17.2),
    ];
    crate::icons::island_icons::polygon(x, y, &points)
}
/// 雷雨循环内的双闪强度（0–1）。
fn flash(p: f32) -> f32 {
    let pulse = |center: f32, half: f32| {
        let v = (1. - (p - center).abs() / half).clamp(0., 1.);
        v * v * (3. - 2. * v)
    };
    (pulse(0.10, 0.08) + 0.85 * pulse(0.28, 0.06)).clamp(0., 1.)
}

/// 返回主岛底色上的完整单帧，应用与独立预览使用同一条绘制路径。
pub fn texture_at(side: usize, icon: Icon, muted: bool, light: bool, seconds: f32) -> Vec<u8> {
    render_on(
        side,
        icon,
        muted,
        light,
        seconds,
        crate::icons::island_icons::bg_color(light),
    )
}

pub(crate) fn render_on(
    side: usize,
    icon: Icon,
    muted: bool,
    light: bool,
    seconds: f32,
    bg: [u8; 3],
) -> Vec<u8> {
    use crate::icons::island_icons::{inv_rotate, mix, palette, render_on, stroke};
    let colors = palette(light);
    let p = (seconds / period(icon)).rem_euclid(1.0);
    let gold_hi = mix(
        colors.gold,
        [255, 244, 206],
        if light { 0.42 } else { 0.30 },
    );
    let blue_hi = mix(
        colors.blue,
        [228, 244, 255],
        if light { 0.28 } else { 0.20 },
    );
    let cloud_hi = mix(
        colors.cloud,
        [246, 251, 255],
        if light { 0.34 } else { 0.20 },
    );
    let aa = 12.0 / side.max(1) as f32 + 0.001;
    let sun = (!icon.night && matches!(icon.kind, Kind::Clear | Kind::Partial))
        .then(|| Sun::new(p, icon.kind == Kind::Partial, aa));
    let drops = Precipitation::new(p, icon.kind, aa, bg, colors.blue, blue_hi);
    let lit = flash(p);
    let wave = (TAU * p).sin();
    let drift = 0.95 * wave;
    let cloud = |x: f32, y: f32, cx: f32, cy: f32, s: f32| {
        if (x - cx).abs() > s * 10. + aa || (y - cy).abs() > s * 8. + aa {
            return f32::INFINITY;
        }
        cloud_at(x, y, cx, cy, s)
    };
    render_on(side, bg, muted, |x, y, layer| match icon.kind {
        Kind::Clear if icon.night => {
            let bob = 0.42 * (TAU * p).sin();
            let tilt = 0.09 * (TAU * p + 0.8).sin();
            let (qx, qy) = inv_rotate(x, y - bob, 10.8, 12.3, tilt);
            let shade = ((x - 6.5).hypot(y - 7.) / 16.).clamp(0., 1.);
            layer(
                mix(colors.blue, blue_hi, 0.15 + 0.40 * shade),
                moon(qx, qy, 10.8, 12.3, 7.15),
            );
            let large = 1.45 + 0.65 * (0.5 + 0.5 * (TAU * 2. * p).sin());
            layer(
                mix(colors.gold, gold_hi, 0.55),
                sparkle(x, y, 18.3, 6.3, large),
            );
            let small = 0.80 + 0.42 * (0.5 + 0.5 * (TAU * 2. * p + PI).sin());
            layer(
                mix(colors.gold, colors.cloud, 0.25),
                sparkle(x, y, 18.6, 15.9, small),
            );
        }
        Kind::Clear => {
            let sun = sun.as_ref().unwrap();
            if let Some((radius, shape)) = sun.sample(x, y, aa) {
                let glow = (1. - radius / (sun.r * 1.35)).clamp(0., 1.);
                layer(mix(colors.gold, gold_hi, 0.22 + 0.50 * glow), shape);
            }
        }
        Kind::Partial => {
            if icon.night {
                let mx = 8.2 + drift;
                let my = 8.05 + 0.25 * (TAU * p + 0.4).sin();
                let tilt = 0.08 * (TAU * p).sin();
                let (qx, qy) = inv_rotate(x, y, mx, my, tilt);
                layer(mix(colors.blue, blue_hi, 0.24), moon(qx, qy, mx, my, 4.5));
                let twinkle = 0.95 + 0.42 * (0.5 + 0.5 * (TAU * 2. * p + 0.7).sin());
                layer(
                    mix(colors.gold, gold_hi, 0.45),
                    sparkle(x, y, mx + 4.1, my - 3.5, twinkle),
                );
            } else {
                let sun = sun.as_ref().unwrap();
                if let Some((radius, shape)) = sun.sample(x, y, aa) {
                    let glow = (1. - radius / (sun.r * 1.4)).clamp(0., 1.);
                    layer(mix(colors.gold, gold_hi, 0.25 + 0.45 * glow), shape);
                }
            }
            let cloud_x = 13.9 - drift;
            let cloud_y = 14.6 - 0.22 * (TAU * p + 0.5).sin();
            let shape = cloud(x, y, cloud_x, cloud_y, 0.76);
            if shape > aa {
                return;
            }
            let flow = 0.5 + 0.5 * (TAU * (p + x * 0.05 + y * 0.035)).sin();
            let color = mix(
                mix(cloud_hi, colors.cloud, 0.35),
                mix(colors.cloud, colors.blue, 0.40),
                0.18 + 0.52 * flow,
            );
            layer(color, shape);
        }
        Kind::Cloud => {
            let dx = 0.68 * (TAU * p).sin();
            let dy = 0.32 * (TAU * 2. * p).sin();
            let cx = 11.85 + dx;
            let cy = 12.2 + dy;
            let shape = cloud(x, y, cx, cy, 1.);
            if shape > aa {
                return;
            }
            let flow = 0.5 + 0.5 * (TAU * (p + x * 0.045 + y * 0.032)).sin();
            let upper = (1. - (y - (cy - 6.5)) / 13.).clamp(0., 1.);
            let tone = mix(
                mix(cloud_hi, colors.cloud, 0.30),
                colors.blue,
                0.12 + 0.48 * flow,
            );
            layer(mix(tone, cloud_hi, 0.22 * upper), shape);
        }
        Kind::Fog => {
            let shape = cloud(x, y, 12., 9.3 + 0.28 * wave, 0.86);
            if shape <= aa {
                let flow = 0.5 + 0.5 * (TAU * (p + x * 0.04 + y * 0.03)).sin();
                layer(mix(colors.cloud, colors.blue, 0.15 + 0.25 * flow), shape);
            }
            if y < 16. - aa {
                return;
            }
            let slide = 1.25 * (TAU * p).sin();
            let upper = stroke(x, y, &[(5.7 + slide, 17.5), (18.3 + slide, 17.5)], 0.78);
            let slide_back = -1.05 * (TAU * p + 0.7).sin();
            let lower = stroke(
                x,
                y,
                &[(8.7 + slide_back, 20.9), (15.3 + slide_back, 20.9)],
                0.78,
            );
            layer(mix(colors.blue, cloud_hi, 0.20), upper.min(lower));
        }
        Kind::Rain | Kind::Snow | Kind::Storm => {
            if y >= 13. - aa {
                drops.draw(x, y, if icon.kind == Kind::Snow { 3 } else { 1 }, layer);
            }
            if icon.kind == Kind::Storm {
                let scale = 0.93 + 0.08 * lit;
                let bx = 12.6 + (x - 12.6) / scale;
                let by = 18.2 + (y - 18.2) / scale;
                if (8.6 - aa..=16.8 + aa).contains(&bx) && (13.2 - aa..=22.25 + aa).contains(&by) {
                    let dim = mix(colors.gold, bg, 0.35);
                    let bright = mix(colors.gold, [255, 252, 232], 0.62);
                    layer(mix(dim, bright, lit), lightning(bx, by));
                }
                let shape = cloud(x, y, 11.6, 9.2 + 0.22 * wave, 0.9);
                if shape > aa {
                    return;
                }
                let flow = 0.5 + 0.5 * (TAU * (p + x * 0.05 + y * 0.03)).sin();
                let base = mix(colors.cloud, colors.blue, 0.42 + 0.34 * flow);
                layer(mix(base, [236, 245, 255], 0.38 * lit), shape);
            } else {
                let snow = icon.kind == Kind::Snow;
                let dy = if snow { 0.27 } else { 0.26 } * wave;
                let shape = cloud(x, y, 12., 9.8 + dy, 0.9);
                if shape > aa {
                    return;
                }
                let flow = 0.5 + 0.5 * (TAU * (p + x * 0.04 + y * 0.025)).sin();
                let amount = if snow {
                    0.12 + 0.25 * flow
                } else {
                    0.14 + 0.28 * flow
                };
                layer(mix(colors.cloud, colors.blue, amount), shape);
            }
        }
    })
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn draw(
    dc: HDC,
    dpi: u32,
    x: i32,
    y: i32,
    size: i32,
    icon: Icon,
    muted: bool,
    seconds: f32,
) {
    let scale = |n: i32| (n * dpi as i32 + 48) / 96;
    let side = scale(size);
    let image = texture_at(
        side as usize,
        icon,
        muted,
        crate::config::theme::is_light(),
        seconds,
    );
    crate::icons::island_icons::blit(dc, scale(x), scale(y), side, &image);
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn draw_on(
    dc: HDC,
    dpi: u32,
    x: i32,
    y: i32,
    size: i32,
    icon: Icon,
    muted: bool,
    seconds: f32,
    background: u32,
) {
    let scale = |n: i32| (n * dpi as i32 + 48) / 96;
    let side = scale(size);
    let light = crate::config::theme::is_light();
    let image = render_on(
        side as usize,
        icon,
        muted,
        light,
        seconds,
        crate::config::theme::channels(background),
    );
    crate::icons::island_icons::blit(dc, scale(x), scale(y), side, &image);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons::island_icons::bg_color;

    fn border_is_background(pixels: &[u8], side: usize, light: bool) -> bool {
        let bg = bg_color(light);
        let expect = [bg[2], bg[1], bg[0], 255];
        let at = |x: usize, y: usize| -> [u8; 4] {
            let i = (y * side + x) * 4;
            [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
        };
        (0..side).all(|i| {
            at(i, 0) == expect
                && at(i, side - 1) == expect
                && at(0, i) == expect
                && at(side - 1, i) == expect
        })
    }

    fn samples() -> Vec<Icon> {
        let mut icons = vec![
            Icon {
                kind: Kind::Clear,
                night: false,
            },
            Icon {
                kind: Kind::Clear,
                night: true,
            },
            Icon {
                kind: Kind::Partial,
                night: false,
            },
            Icon {
                kind: Kind::Partial,
                night: true,
            },
            Icon {
                kind: Kind::Cloud,
                night: false,
            },
            Icon {
                kind: Kind::Fog,
                night: false,
            },
            Icon {
                kind: Kind::Rain,
                night: false,
            },
            Icon {
                kind: Kind::Snow,
                night: false,
            },
            Icon {
                kind: Kind::Storm,
                night: false,
            },
        ];
        // 非昼夜类型保持相同外观，补一个 night 标记确认不会改变造型。
        icons.push(Icon {
            kind: Kind::Rain,
            night: true,
        });
        icons
    }

    #[test]
    fn weather_icons_loop_and_animate() {
        for icon in samples() {
            let cycle = period(icon);
            let start = texture_at(32, icon, false, false, 0.);
            assert!(
                start == texture_at(32, icon, false, false, cycle),
                "loop {icon:?}"
            );
            assert!(
                start != texture_at(32, icon, false, false, cycle * 0.15),
                "dark {icon:?} should animate"
            );
            let start_light = texture_at(32, icon, false, true, 0.);
            assert!(
                start_light == texture_at(32, icon, false, true, cycle),
                "light loop {icon:?}"
            );
            assert!(
                start_light != texture_at(32, icon, false, true, cycle * 0.15),
                "light {icon:?} should animate"
            );
        }
    }

    #[test]
    fn weather_icons_keep_canvas_margin_for_all_phases() {
        for icon in samples() {
            let cycle = period(icon);
            for light in [false, true] {
                for side in [16usize, 44] {
                    for step in 0..12 {
                        let t = cycle * step as f32 / 12.;
                        let pixels = texture_at(side, icon, false, light, t);
                        assert_eq!(pixels.len(), side * side * 4);
                        assert!(
                            border_is_background(&pixels, side, light),
                            "icon={icon:?} light={light} side={side} t={t}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn muted_weather_icon_keeps_geometry() {
        let icon = from_code(63, false).unwrap();
        let normal = texture_at(32, icon, false, true, 0.4);
        let muted = texture_at(32, icon, true, true, 0.4);
        assert_ne!(normal, muted);
        assert!(border_is_background(&muted, 32, true));
        // 淡化只把颜色拉向背景：取任意一个不同像素，淡化后的色差应更小。
        let bg = bg_color(true);
        let distance = |pixels: &[u8]| -> i32 {
            pixels
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| {
                    (p[0] as i32 - bg[2] as i32).abs()
                        + (p[1] as i32 - bg[1] as i32).abs()
                        + (p[2] as i32 - bg[0] as i32).abs()
                })
                .sum()
        };
        assert!(distance(&muted) < distance(&normal));
    }

    #[test]
    fn unknown_weather_code_has_no_icon() {
        assert!(from_code(42, false).is_none());
        assert!(!from_code(95, true).unwrap().night);
        assert!(from_code(0, true).unwrap().night);
    }
}
