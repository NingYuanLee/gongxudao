//! Small colored weather symbols rendered locally, independent of emoji fonts.
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, OnceLock},
};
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
#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    side: usize,
    icon: Icon,
    muted: bool,
    light: bool,
}
type Cache = VecDeque<(Key, Arc<[u8]>)>;
pub fn texture(side: usize, icon: Icon, muted: bool) -> Arc<[u8]> {
    texture_for_mode(side, icon, muted, crate::config::theme::is_light())
}
pub fn texture_for_mode(side: usize, icon: Icon, muted: bool, light: bool) -> Arc<[u8]> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    let key = Key {
        side,
        icon,
        muted,
        light,
    };
    let mut cache = CACHE
        .get_or_init(|| Mutex::new(VecDeque::new()))
        .lock()
        .unwrap();
    if let Some(index) = cache.iter().position(|(k, _)| *k == key) {
        let entry = cache.remove(index).unwrap();
        let image = Arc::clone(&entry.1);
        cache.push_front(entry);
        return image;
    }
    let image: Arc<[u8]> = render(key).into();
    cache.push_front((key, Arc::clone(&image)));
    cache.truncate(24);
    image
}
fn segment(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy).max(0.0001)).clamp(0., 1.);
    (x - a.0 - t * dx).hypot(y - a.1 - t * dy)
}
fn cloud(x: f32, y: f32) -> f32 {
    ((x - 7.5).hypot(y - 12.) - 4.5)
        .min((x - 13.).hypot(y - 9.7) - 5.5)
        .min(crate::icons::island_icons::rounded(
            x, y, 13.2, 13.2, 17.2, 8.4, 4.2,
        ))
}
fn sun(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> f32 {
    let mut shape = (x - cx).hypot(y - cy) - r;
    for i in 0..8 {
        let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        shape = shape.min(
            segment(
                x,
                y,
                (cx + c * (r + 1.8), cy + s * (r + 1.8)),
                (cx + c * (r + 3.3), cy + s * (r + 3.3)),
            ) - 0.95,
        );
    }
    shape
}
fn moon(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> f32 {
    ((x - cx).hypot(y - cy) - r).max(-((x - cx - r * 0.58).hypot(y - cy + r * 0.43) - r * 0.85))
}
fn lightning(x: f32, y: f32) -> f32 {
    let points = [
        (13., 14.5),
        (8.5, 20.),
        (12., 20.),
        (11., 23.4),
        (17., 17.7),
        (13.5, 17.7),
    ];
    let mut inside = false;
    let mut distance = f32::INFINITY;
    for i in 0..points.len() {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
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
fn render(key: Key) -> Vec<u8> {
    use crate::icons::island_icons::{palette, render};
    let colors = palette(key.light);
    render(key.side, key.light, key.muted, |x, y, layer| {
        match key.icon.kind {
            Kind::Clear if key.icon.night => {
                layer(colors.blue, moon(x, y, 11., 12.1, 8.));
                layer(colors.gold, segment(x, y, (18.5, 4.), (18.5, 8.)) - 0.75);
                layer(colors.gold, segment(x, y, (16.5, 6.), (20.5, 6.)) - 0.75);
            }
            Kind::Clear => layer(colors.gold, sun(x, y, 12., 12., 5.4)),
            kind => {
                if kind == Kind::Partial {
                    if key.icon.night {
                        layer(colors.blue, moon(x, y, 7.8, 8., 5.3));
                    } else {
                        layer(colors.gold, sun(x, y, 8.2, 8.3, 3.2));
                    }
                }
                let offset = if kind == Kind::Partial { 1.3 } else { 0. };
                let vertical = if matches!(kind, Kind::Cloud | Kind::Partial) {
                    1.4
                } else {
                    -1.0
                };
                layer(
                    if kind == Kind::Storm {
                        colors.blue
                    } else {
                        colors.cloud
                    },
                    cloud(x - offset, y - vertical),
                );
                match kind {
                    Kind::Rain => {
                        for cx in [8., 13., 18.] {
                            layer(
                                colors.blue,
                                segment(x, y, (cx + 0.7, 17.7), (cx - 0.7, 20.8)) - 1.0,
                            );
                        }
                    }
                    Kind::Snow => {
                        for (cx, cy) in [(8., 19.), (13., 21.), (18., 19.)] {
                            layer(colors.blue, (x - cx).hypot(y - cy) - 1.35);
                        }
                    }
                    Kind::Storm => layer(colors.gold, lightning(x, y)),
                    Kind::Fog => {
                        layer(colors.blue, segment(x, y, (5.5, 18.2), (18.5, 18.2)) - 0.85);
                        layer(colors.blue, segment(x, y, (8.5, 21.2), (15.5, 21.2)) - 0.85);
                    }
                    _ => {}
                }
            }
        }
    })
}
pub unsafe fn draw(dc: HDC, dpi: u32, x: i32, y: i32, size: i32, icon: Icon, muted: bool) {
    let scale = |n: i32| (n * dpi as i32 + 48) / 96;
    let side = scale(size);
    let image = texture(side as usize, icon, muted);
    crate::icons::island_icons::blit(dc, scale(x), scale(y), side, &image);
}
