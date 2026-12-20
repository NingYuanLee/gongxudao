//! 主岛图标的调色板、共享矢量绘制基元与消息喇叭。
use windows_sys::Win32::Graphics::Gdi::*;

/// 主岛天气与消息图标的显示边长与顶边（逻辑像素），在右侧单行状态板内垂直居中。
pub const SIDE: i32 = 24;
pub const TOP: i32 = 4;
/// 图标路径按 24 单位设计坐标绘制，显示时按边长等比缩放。
const CANVAS: f32 = 24.;
/// 消息喇叭空闲（打盹）与有未读（播报）各自的循环周期（秒）。
pub const SLEEP_PERIOD: f32 = 6.4;
pub const UNREAD_PERIOD: f32 = 2.0;
/// 整个喇叭绕本体中段作刚体旋转：空闲时向下，未读时向上。
const TILT_PIVOT_X: f32 = 8.0;
const TILT_PIVOT_Y: f32 = 11.7;
const IDLE_TILT: f32 = 0.16;
const UNREAD_TILT: f32 = -0.15;
fn megaphone_tilt(unread: bool, p: f32) -> f32 {
    let tau = std::f32::consts::PI * 2.;
    if unread {
        UNREAD_TILT + 0.028 * (tau * p + 0.3).sin()
    } else {
        IDLE_TILT + 0.016 * (tau * p).sin()
    }
}
/// 无未读时只保留一个缓慢上飘的 z，有未读时依次飘出 a、b、c。
fn megaphone_letters(unread: bool) -> &'static [char] {
    if unread {
        &['a', 'b', 'c']
    } else {
        &['z']
    }
}
pub type Color = [u8; 3];

pub struct Palette {
    pub teal: Color,
    pub teal_shade: Color,
    pub coral_shade: Color,
    pub cloud: Color,
    pub blue: Color,
    pub gold: Color,
    pub coral: Color,
}

pub fn palette(light: bool) -> Palette {
    if light {
        Palette {
            teal: [43, 125, 105],
            teal_shade: [31, 95, 85],
            coral_shade: [122, 48, 38],
            cloud: [103, 139, 153],
            blue: [63, 114, 157],
            gold: [185, 112, 34],
            coral: [172, 75, 59],
        }
    } else {
        Palette {
            teal: [143, 220, 187],
            teal_shade: [85, 166, 144],
            coral_shade: [178, 84, 65],
            cloud: [177, 209, 221],
            blue: [126, 182, 233],
            gold: [255, 195, 106],
            coral: [246, 152, 127],
        }
    }
}

/// 按比例混合两种颜色，t 会被限制在 0–1。
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0., 1.);
    [
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t).round() as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t).round() as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t).round() as u8,
    ]
}

/// 指定主题的窗口底色，用于把图形边缘或飘字淡入淡出到背景。
pub fn bg_color(light: bool) -> Color {
    crate::config::theme::channels(crate::config::theme::for_mode(light).bg)
}

pub fn rounded(x: f32, y: f32, cx: f32, cy: f32, w: f32, h: f32, radius: f32) -> f32 {
    let dx = (x - cx).abs() - w / 2. + radius;
    let dy = (y - cy).abs() - h / 2. + radius;
    dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - radius
}

/// 轴对齐椭圆的有符号距离（中心为负、边界为零、外部为正）。
pub fn ellipse(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> f32 {
    let dx = x - cx;
    let dy = y - cy;
    let k0 = ((dx / rx).powi(2) + (dy / ry).powi(2)).sqrt();
    if k0 < 1e-5 {
        return -rx.min(ry);
    }
    let k1 = ((dx / (rx * rx)).powi(2) + (dy / (ry * ry)).powi(2)).sqrt();
    k0 * (k0 - 1.) / k1
}

/// 点到线段的距离。
pub fn segment(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy).max(0.0001)).clamp(0., 1.);
    (x - a.0 - t * dx).hypot(y - a.1 - t * dy)
}

/// 圆头折线的有符号距离：到折线的最小距离减去半宽。
pub fn stroke(x: f32, y: f32, points: &[(f32, f32)], half_width: f32) -> f32 {
    let mut distance = f32::INFINITY;
    for pair in points.windows(2) {
        distance = distance.min(segment(x, y, pair[0], pair[1]));
    }
    distance - half_width
}

/// 把画布坐标反向旋转回图形自身坐标，用于绕中心轻摆。
pub fn inv_rotate(x: f32, y: f32, cx: f32, cy: f32, angle: f32) -> (f32, f32) {
    let (s, c) = (-angle).sin_cos();
    let dx = x - cx;
    let dy = y - cy;
    (cx + dx * c - dy * s, cy + dx * s + dy * c)
}

/// 任意简单多边形的有符号距离（内部为负）。
pub fn polygon(x: f32, y: f32, points: &[(f32, f32)]) -> f32 {
    let mut inside = false;
    let mut distance = f32::INFINITY;
    for index in 0..points.len() {
        let (a, b) = (points[index], points[(index + 1) % points.len()]);
        distance = distance.min(segment(x, y, a, b));
        if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
    }
    if inside {
        -distance
    } else {
        distance
    }
}

pub fn render(
    side: usize,
    light: bool,
    muted: bool,
    draw: impl Fn(f32, f32, &mut dyn FnMut(Color, f32)),
) -> Vec<u8> {
    render_on(side, bg_color(light), muted, draw)
}

pub(super) fn render_on(
    side: usize,
    background: Color,
    muted: bool,
    draw: impl Fn(f32, f32, &mut dyn FnMut(Color, f32)),
) -> Vec<u8> {
    let bg = background.map(|c| c as f32);
    let scale = side as f32 / CANVAS;
    let mut pixels = Vec::with_capacity(side * side * 4);
    for y in 0..side {
        for x in 0..side {
            let mut rgb = bg;
            draw(
                (x as f32 + 0.5) / scale,
                (y as f32 + 0.5) / scale,
                &mut |color, distance| {
                    let coverage = (0.5 - distance * scale).clamp(0., 1.);
                    if coverage == 0. {
                        return;
                    }
                    for channel in 0..3 {
                        let delta = color[channel] as f32 - bg[channel];
                        let target = bg[channel] + delta * if muted { 0.45 } else { 1. };
                        rgb[channel] += (target - rgb[channel]) * coverage;
                    }
                },
            );
            pixels.extend([
                rgb[2].round() as u8,
                rgb[1].round() as u8,
                rgb[0].round() as u8,
                255,
            ]);
        }
    }
    pixels
}

pub unsafe fn blit(dc: HDC, x: i32, y: i32, side: i32, pixels: &[u8]) {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: side,
            biHeight: -side,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    SetDIBitsToDevice(
        dc,
        x,
        y,
        side as u32,
        side as u32,
        0,
        0,
        0,
        side as u32,
        pixels.as_ptr().cast(),
        &info,
        DIB_RGB_COLORS,
    );
}

/// 手绘小写字母的有符号距离；盒子中心为原点，y 向下，笔宽由 half 控制。
fn letter_distance(letter: char, x: f32, y: f32, w: f32, h: f32, wobble: f32, half: f32) -> f32 {
    let u = x / w;
    let v = y / h;
    // 对采样点做轻微波浪位移，让笔画歪歪扭扭但仍能辨认。
    let wx = x + 0.08 * (v * 5.2 + wobble).sin();
    let wy = y + 0.06 * (u * 5.8 - wobble * 0.7).sin();
    let hw = w * 0.5;
    let hh = h * 0.5;
    match letter {
        'z' => {
            let top = stroke(wx, wy, &[(-hw, -hh), (hw, -hh)], half);
            let diagonal = stroke(wx, wy, &[(hw, -hh), (-hw, hh)], half);
            let bottom = stroke(wx, wy, &[(-hw, hh), (hw, hh)], half);
            top.min(diagonal).min(bottom)
        }
        'a' => {
            let ring = ellipse(wx, wy, -w * 0.08, h * 0.12, w * 0.36, h * 0.34).abs() - half;
            let stem = stroke(wx, wy, &[(w * 0.30, -h * 0.08), (w * 0.30, hh)], half);
            ring.min(stem)
        }
        'b' => {
            let stem = stroke(wx, wy, &[(-w * 0.30, -hh), (-w * 0.30, hh)], half);
            let ring = ellipse(wx, wy, w * 0.06, h * 0.14, w * 0.37, h * 0.33).abs() - half;
            stem.min(ring)
        }
        'c' => {
            // The glyph uses seven equally spaced samples, in hundredths of a radian.
            let points = std::array::from_fn::<_, 7, _>(|i| {
                let angle = (95 + i * 73) as f32 / 100.;
                (w * 0.02 + w * 0.40 * angle.cos(), h * 0.40 * angle.sin())
            });
            stroke(wx, wy, &points, half)
        }
        _ => 1.,
    }
}

#[allow(clippy::too_many_arguments)]
fn letter_field(
    letter: char,
    x: f32,
    y: f32,
    cx: f32,
    cy: f32,
    w: f32,
    h: f32,
    rotation: f32,
    wobble: f32,
    half: f32,
) -> f32 {
    let (qx, qy) = inv_rotate(x, y, cx, cy, rotation);
    letter_distance(letter, qx - cx, qy - cy, w, h, wobble, half)
}

/// 渲染消息喇叭的一帧：无未读为青玉绿并飘出 z、z、z，有未读为珊瑚红并飘出 a、b、c。
pub fn megaphone_texture(side: usize, light: bool, unread: bool, seconds: f32) -> Vec<u8> {
    let colors = palette(light);
    let bg = bg_color(light);
    let cream: Color = if light {
        [248, 236, 214]
    } else {
        [247, 236, 216]
    };
    let white: Color = [255, 253, 246];
    let main = if unread { colors.coral } else { colors.teal };
    let shade = if unread {
        colors.coral_shade
    } else {
        colors.teal_shade
    };
    let highlight = mix(main, [255, 247, 228], if light { 0.38 } else { 0.25 });
    let period = if unread { UNREAD_PERIOD } else { SLEEP_PERIOD };
    let p = (seconds / period).rem_euclid(1.0);
    let tau = std::f32::consts::PI * 2.;
    let tilt = megaphone_tilt(unread, p);
    let bob = if unread {
        0.22 * (tau * 2. * p).sin()
    } else {
        0.20 * (tau * p).sin()
    };
    let letters = megaphone_letters(unread);
    // 喇叭口位置跟随本体整体旋转，字母从旋转后的口部向右上方飘出。
    let (mouth_sin, mouth_cos) = tilt.sin_cos();
    let (mouth_dx, mouth_dy) = (13.5 - TILT_PIVOT_X, 11.4 - TILT_PIVOT_Y);
    let mouth_x = TILT_PIVOT_X + mouth_dx * mouth_cos - mouth_dy * mouth_sin;
    let mouth_y = TILT_PIVOT_Y + mouth_dx * mouth_sin + mouth_dy * mouth_cos + bob;
    // 一帧中每个字母的位置、摆角和颜色都固定，不在每个采样点上重复计算。
    struct Letter {
        glyph: char,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        rotation: f32,
        wobble: f32,
        scale: f32,
        rim: Color,
        fill: Color,
    }
    let mut glyphs = [const { None }; 3];
    let lanes = letters.len() as f32;
    for (index, &letter) in letters.iter().enumerate() {
        let u = (p + index as f32 / lanes).rem_euclid(1.0);
        let fade = (u / 0.14).clamp(0., 1.) * ((1. - u) / 0.26).clamp(0., 1.);
        if fade <= 0.02 {
            continue;
        }
        let envelope = (u * std::f32::consts::PI).sin().max(0.);
        let cx = mouth_x
            + 0.35
            + 6.0 * u
            + 0.85 * envelope
            + 0.26 * envelope * (tau * (u * 1.35 + index as f32 * 0.37)).sin();
        let cy = mouth_y - 0.4 - 6.1 * u - 0.25 * envelope
            + 0.24 * envelope * (tau * (u * 1.15 + index as f32 * 0.53)).sin();
        let scale = 0.84 + 0.20 * u;
        let w = 1.95 * scale;
        let h = 2.6 * scale;
        let rotation = 0.15 * (tau * (u * 1.2 + index as f32 * 0.41)).sin();
        let wobble = tau * (u * 1.1 + index as f32 * 0.33);
        glyphs[index] = Some(Letter {
            glyph: letter,
            x: cx,
            y: cy,
            w,
            h,
            rotation,
            wobble,
            scale,
            rim: mix(bg, shade, fade),
            fill: mix(bg, white, fade),
        });
    }
    let aa = 12. / side.max(1) as f32 + 0.001;
    let grip_highlight = mix(shade, cream, 0.32);
    render(side, light, false, |x, y, layer| {
        // 反向旋转与平移：整个喇叭绕中段作刚体旋转并上下呼吸。
        let (hx, hy) = inv_rotate(x, y - bob, TILT_PIVOT_X, TILT_PIVOT_Y, tilt);
        if hx >= 1. - aa && hx <= 16. + aa && hy >= 4. - aa && hy <= 22. + aa {
            let handle = rounded(hx, hy, 5.0, 17.8, 2.7, 6.0, 1.2);
            layer(shade, handle);
            let grip = stroke(hx, hy, &[(5.0, 16.8), (5.0, 19.6)], 0.32);
            layer(grip_highlight, grip);
            let cone = polygon(
                hx,
                hy,
                &[(3.9, 9.0), (12.4, 6.3), (12.4, 17.1), (3.9, 14.4)],
            ) - 0.25;
            layer(main, cone);
            let sheen = stroke(hx, hy, &[(5.4, 10.2), (11.0, 8.35)], 0.5);
            layer(highlight, sheen);
            let neck = rounded(hx, hy, 4.3, 11.7, 1.7, 4.6, 0.8);
            layer(shade, neck);
            let cap = rounded(hx, hy, 2.75, 11.7, 1.9, 3.8, 0.95);
            layer(main, cap);
            let collar = rounded(hx, hy, 3.95, 11.75, 0.95, 5.2, 0.45);
            layer(colors.gold, collar);
            let rim_outer = ellipse(hx, hy, 12.8, 11.7, 2.0, 5.8);
            layer(shade, rim_outer);
            let rim_main = ellipse(hx, hy, 12.85, 11.7, 1.75, 5.5);
            layer(main, rim_main);
            let opening = ellipse(hx, hy, 12.95, 11.7, 1.05, 4.5);
            layer(cream, opening);
        }
        for g in glyphs.iter().flatten() {
            if (x - g.x).abs() > 3.5 + aa || (y - g.y).abs() > 3.5 + aa {
                continue;
            }
            let distance =
                letter_field(g.glyph, x, y, g.x, g.y, g.w, g.h, g.rotation, g.wobble, 0.);
            layer(g.rim, distance - 0.88 * g.scale);
            layer(g.fill, distance - 0.60 * g.scale);
        }
    })
}

pub unsafe fn draw_megaphone(dc: HDC, x: i32, y: i32, side: i32, unread: bool, seconds: f32) {
    let light = crate::config::theme::is_light();
    let pixels = megaphone_texture(side as usize, light, unread, seconds);
    blit(dc, x, y, side, &pixels);
}

/// 渲染主岛剪贴板图标：青玉绿板身、深一档夹子与奶油色纸片；无历史时整体淡化。
pub fn clipboard_texture(side: usize, light: bool, active: bool) -> Vec<u8> {
    let colors = palette(light);
    let cream: Color = if light {
        [248, 236, 214]
    } else {
        [247, 236, 216]
    };
    render(side, light, !active, |x, y, layer| {
        let board = rounded(x, y, 12.0, 13.0, 14.6, 16.6, 3.0);
        layer(colors.teal, board);
        let clip = rounded(x, y, 12.0, 4.6, 7.0, 4.0, 1.8);
        layer(colors.teal_shade, clip);
        let paper = rounded(x, y, 12.0, 13.6, 10.2, 11.4, 1.5);
        layer(cream, paper);
        let ink = mix(colors.teal_shade, cream, 0.45);
        let line_one = rounded(x, y, 12.0, 11.6, 6.2, 1.2, 0.6);
        layer(ink, line_one);
        let line_two = rounded(x, y, 12.0, 14.8, 4.4, 1.2, 0.6);
        layer(ink, line_two);
    })
}

pub unsafe fn draw_clipboard(dc: HDC, x: i32, y: i32, side: i32, active: bool) {
    let light = crate::config::theme::is_light();
    let pixels = clipboard_texture(side as usize, light, active);
    blit(dc, x, y, side, &pixels);
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn megaphone_animates_and_loops() {
        const {
            assert!(SLEEP_PERIOD >= 6.0, "idle z should drift slowly");
        }
        assert_eq!(megaphone_letters(false), &['z']);
        assert_eq!(megaphone_letters(true), &['a', 'b', 'c']);
        for unread in [false, true] {
            let period = if unread { UNREAD_PERIOD } else { SLEEP_PERIOD };
            let start = megaphone_texture(32, false, unread, 0.);
            let quarter = megaphone_texture(32, false, unread, period / 4.);
            assert_ne!(start, quarter, "unread={unread} must animate");
            assert_eq!(start, megaphone_texture(32, false, unread, period));
        }
    }

    #[test]
    fn megaphone_mouth_tilts_down_when_idle_and_up_when_unread() {
        for step in 0..60 {
            let p = step as f32 / 60.;
            let idle = megaphone_tilt(false, p);
            let unread = megaphone_tilt(true, p);
            assert!(idle > 0.13 && idle < 0.19, "idle tilt={idle}");
            assert!(unread < -0.11 && unread > -0.19, "unread tilt={unread}");
        }
    }

    #[test]
    fn megaphone_keeps_canvas_margin_for_animation_frames() {
        for light in [false, true] {
            for unread in [false, true] {
                let period = if unread { UNREAD_PERIOD } else { SLEEP_PERIOD };
                for step in 0..24 {
                    let t = period * step as f32 / 24.;
                    for side in [24usize, 22, 32, 44] {
                        let pixels = megaphone_texture(side, light, unread, t);
                        assert_eq!(pixels.len(), side * side * 4);
                        assert!(
                            border_is_background(&pixels, side, light),
                            "light={light} unread={unread} side={side} t={t}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn megaphone_state_uses_green_idle_and_red_unread() {
        for light in [false, true] {
            let bg = bg_color(light);
            let teal = palette(light).teal;
            let coral = palette(light).coral;
            let count = |unread: bool, color: Color| -> usize {
                let pixels = megaphone_texture(44, light, unread, 0.6);
                pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|p| {
                        let rgb = [p[2], p[1], p[0]];
                        rgb != bg
                            && (rgb[0] as i32 - color[0] as i32).abs() < 28
                            && (rgb[1] as i32 - color[1] as i32).abs() < 28
                            && (rgb[2] as i32 - color[2] as i32).abs() < 28
                    })
                    .count()
            };
            assert!(count(false, teal) > 80, "idle horn should be teal");
            assert!(count(true, coral) > 80, "unread horn should be coral red");
        }
    }

    #[test]
    fn clipboard_icon_has_two_states_and_keeps_canvas_margin() {
        for light in [false, true] {
            for side in [24usize, 32, 44] {
                for active in [false, true] {
                    let pixels = clipboard_texture(side, light, active);
                    assert_eq!(pixels.len(), side * side * 4);
                    assert!(
                        border_is_background(&pixels, side, light),
                        "light={light} side={side} active={active}"
                    );
                }
            }
            let active = clipboard_texture(32, light, true);
            let idle = clipboard_texture(32, light, false);
            assert_ne!(active, idle, "history state must be visible");
            let bg = bg_color(light);
            let teal = palette(light).teal;
            let near = |pixels: &[u8], color: Color| -> usize {
                pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|p| {
                        let rgb = [p[2], p[1], p[0]];
                        rgb != bg
                            && (rgb[0] as i32 - color[0] as i32).abs() < 24
                            && (rgb[1] as i32 - color[1] as i32).abs() < 24
                            && (rgb[2] as i32 - color[2] as i32).abs() < 24
                    })
                    .count()
            };
            assert!(
                near(&active, teal) > near(&idle, teal) + 60,
                "active icon should use the full teal palette"
            );
        }
    }
}
