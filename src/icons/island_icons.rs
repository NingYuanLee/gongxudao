//! 主岛图标的调色板与矢量绘制：铃铛等小图形的渲染与缓存。
use std::sync::OnceLock;
use windows_sys::Win32::Graphics::Gdi::*;

/// 主岛天气与通知图标的显示边长与顶边（逻辑像素），在右侧单行状态板内垂直居中。
pub const SIDE: i32 = 16;
pub const TOP: i32 = 8;
/// 图标路径按 24 单位设计坐标绘制，显示时按边长等比缩放。
const CANVAS: f32 = 24.;
pub type Color = [u8; 3];

pub struct Palette {
    pub teal: Color,
    pub teal_shade: Color,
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
            cloud: [103, 139, 153],
            blue: [63, 114, 157],
            gold: [185, 112, 34],
            coral: [172, 75, 59],
        }
    } else {
        Palette {
            teal: [143, 220, 187],
            teal_shade: [85, 166, 144],
            cloud: [177, 209, 221],
            blue: [126, 182, 233],
            gold: [255, 195, 106],
            coral: [246, 152, 127],
        }
    }
}

pub fn rounded(x: f32, y: f32, cx: f32, cy: f32, w: f32, h: f32, radius: f32) -> f32 {
    let dx = (x - cx).abs() - w / 2. + radius;
    let dy = (y - cy).abs() - h / 2. + radius;
    dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - radius
}

pub fn render(
    side: usize,
    light: bool,
    muted: bool,
    draw: impl Fn(f32, f32, &mut dyn FnMut(Color, f32)),
) -> Vec<u8> {
    let bg =
        crate::config::theme::channels(crate::config::theme::for_mode(light).bg).map(|c| c as f32);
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

pub unsafe fn draw_bell(dc: HDC, x: i32, y: i32, side: i32, unread: bool) {
    type Cache = (i32, bool, bool, Vec<u8>);
    static CACHE: OnceLock<std::sync::Mutex<Option<Cache>>> = OnceLock::new();
    let light = crate::config::theme::is_light();
    let mut cache = CACHE.get_or_init(Default::default).lock().unwrap();
    if !cache
        .as_ref()
        .is_some_and(|(s, l, u, _)| (*s, *l, *u) == (side, light, unread))
    {
        let colors = palette(light);
        let pixels = render(side as usize, light, false, |x, y, layer| {
            layer(colors.teal_shade, (x - 12.).hypot(y - 18.5) - 2.8);
            layer(colors.teal, rounded(x, y, 12., 11., 13., 15., 6.5));
            layer(colors.teal, rounded(x, y, 12., 16.6, 17., 4.6, 2.3));
            layer(colors.teal_shade, rounded(x, y, 12., 16.7, 12., 1.5, 0.75));
            if unread {
                let dot = (x - 19.5).hypot(y - 5.5);
                layer(
                    crate::config::theme::channels(crate::config::theme::for_mode(light).bg)
                        .map(|c| c),
                    dot - 3.5,
                );
                layer(colors.coral, dot - 2.5);
            }
        });
        *cache = Some((side, light, unread, pixels));
    }
    blit(dc, x, y, side, &cache.as_ref().unwrap().3);
}
