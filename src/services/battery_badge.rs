//! Small antialiased device glyphs and battery percentage labels. These are
//! cached UI images, independent of the pet's animation and artwork.
use crate::services::bluetooth::{Device, DeviceKind};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, OnceLock},
};

#[derive(Clone, Default)]
pub struct Snapshot {
    pub devices: Arc<[Device]>,
    pub stale: bool,
}
fn state() -> &'static Mutex<Snapshot> {
    static STATE: OnceLock<Mutex<Snapshot>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(Snapshot::default()))
}
pub fn snapshot() -> Snapshot {
    state().lock().unwrap().clone()
}
pub fn update(devices: &[Device], stale: bool) {
    *state().lock().unwrap() = Snapshot {
        devices: devices
            .iter()
            .filter(|d| d.connected == Some(true))
            .cloned()
            .collect(),
        stale,
    };
}

pub const GREEN: [u8; 3] = [136, 224, 176];
pub const YELLOW: [u8; 3] = [246, 197, 101];
pub const RED: [u8; 3] = [244, 119, 121];
pub const GREY: [u8; 3] = [123, 140, 137];
const LIGHT_NEUTRAL: [u8; 3] = [133, 141, 130];
const LIGHT_RED: [u8; 3] = [193, 73, 72];
const LIGHT_YELLOW: [u8; 3] = [185, 132, 35];
const LIGHT_GREEN: [u8; 3] = [55, 132, 88];

/// Battery label and level color for the active theme mode. Percentages keep
/// their threshold color; unknown and stale values stay neutral grey.
pub fn meter(level: Option<u8>, stale: bool, light: bool) -> ([u8; 3], String) {
    match level.filter(|&v| v <= 100) {
        Some(level) => {
            let color = if stale {
                if light {
                    LIGHT_NEUTRAL
                } else {
                    GREY
                }
            } else if level <= 20 {
                if light {
                    LIGHT_RED
                } else {
                    RED
                }
            } else if level <= 50 {
                if light {
                    LIGHT_YELLOW
                } else {
                    YELLOW
                }
            } else if light {
                LIGHT_GREEN
            } else {
                GREEN
            };
            (color, format!("{level}%{}", if stale { "旧" } else { "" }))
        }
        None => (
            if light { LIGHT_NEUTRAL } else { GREY },
            if stale {
                "未更新".into()
            } else {
                "未知".into()
            },
        ),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct TextureKey {
    side: usize,
    kind: DeviceKind,
    stale: bool,
    light: bool,
}
type Textures = VecDeque<(TextureKey, Arc<[u8]>)>;

/// Premultiplied, transparent BGRA pixels for the device shelf's layered window.
pub fn device_texture(side: usize, kind: DeviceKind, stale: bool) -> Arc<[u8]> {
    cached_texture(TextureKey {
        side,
        kind,
        stale,
        light: crate::config::theme::is_light(),
    })
}
fn cached_texture(key: TextureKey) -> Arc<[u8]> {
    static CACHE: OnceLock<Mutex<Textures>> = OnceLock::new();
    let mut cache = CACHE
        .get_or_init(|| Mutex::new(VecDeque::new()))
        .lock()
        .unwrap();
    if let Some(index) = cache.iter().position(|(stored, _)| *stored == key) {
        let entry = cache.remove(index).unwrap();
        let pixels = Arc::clone(&entry.1);
        cache.push_front(entry);
        return pixels;
    }
    let pixels: Arc<[u8]> = render(key).into();
    cache.push_front((key, Arc::clone(&pixels)));
    cache.truncate(24);
    pixels
}

fn segment(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (vx, vy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * vx + (y - a.1) * vy) / (vx * vx + vy * vy).max(0.0001)).clamp(0., 1.);
    (x - a.0 - t * vx).hypot(y - a.1 - t * vy)
}
fn rectangle(x: f32, y: f32, cx: f32, cy: f32, w: f32, h: f32, r: f32) -> f32 {
    let (qx, qy) = ((x - cx).abs() - w * 0.5 + r, (y - cy).abs() - h * 0.5 + r);
    qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - r
}
fn icon_distance(kind: DeviceKind, x: f32, y: f32) -> f32 {
    let pill = |cx, cy, w, h, r| rectangle(x, y, cx, cy, w, h, r);
    match kind {
        DeviceKind::Keyboard => {
            let mut keys = f32::INFINITY;
            for yy in [-2., 0.8] {
                for xx in [-6., -2., 2., 6.] {
                    keys = keys.min(pill(xx, yy, 2., 1.35, 0.45));
                }
            }
            keys = keys.min(pill(0., 3.2, 8., 1.3, 0.6));
            pill(0., 0., 19., 12., 3.).max(-keys)
        }
        DeviceKind::Mouse => pill(0., 0., 13., 19., 6.5).max(-pill(0., -4.6, 2.4, 4.9, 1.2)),
        DeviceKind::Headphones => {
            let arch = if y < 1. {
                (x.hypot(y) - 7.2).abs() - 1.45
            } else {
                f32::INFINITY
            };
            arch.min(pill(-6.6, 2.6, 5.2, 8.5, 2.4))
                .min(pill(6.6, 2.6, 5.2, 8.5, 2.4))
        }
        DeviceKind::Speaker => {
            pill(0., 0., 13., 19., 3.).max(-((x.hypot(y - 3.) - 3.1).min(x.hypot(y + 4.) - 1.5)))
        }
        DeviceKind::Phone => pill(0., 0., 12., 20., 3.).max(-pill(0., -0.8, 8.2, 13.5, 1.3)),
        DeviceKind::Gamepad => {
            let controls = pill(-4.6, 0., 5.1, 1.6, 0.8)
                .min(pill(-4.6, 0., 1.6, 5.1, 0.8))
                .min((x - 4.).hypot(y + 1.3) - 1.)
                .min((x - 6.).hypot(y - 1.3) - 1.);
            pill(0., 0., 21., 12., 5.).max(-controls)
        }
        DeviceKind::Bluetooth => [
            ((0., -8.), (0., 8.)),
            ((0., -8.), (5., -3.)),
            ((5., -3.), (-5., 5.)),
            ((0., 8.), (5., 3.)),
            ((5., 3.), (-5., -5.)),
        ]
        .into_iter()
        .map(|(a, b)| segment(x, y, a, b) - 1.)
        .fold(f32::INFINITY, f32::min),
    }
}
fn render(key: TextureKey) -> Vec<u8> {
    let mut pixels = vec![0u8; key.side * key.side * 4];
    let scale = key.side as f32 / 40.;
    let palette = crate::icons::island_icons::palette(key.light);
    let color = if key.stale { GREY } else { palette.teal };
    for y in 0..key.side {
        for x in 0..key.side {
            let (xx, yy) = (
                (x as f32 + 0.5) / scale - 20.,
                (y as f32 + 0.5) / scale - 20.,
            );
            let distance = icon_distance(key.kind, xx * 0.58, yy * 0.58) / 0.58;
            let coverage = (0.5 - distance * scale).clamp(0., 1.);
            if coverage <= 0. {
                continue;
            }
            let alpha = (coverage * 255.).round() as u8;
            let offset = (y * key.side + x) * 4;
            let channel = |value: u8| ((value as u32 * alpha as u32 + 127) / 255) as u8;
            pixels[offset] = channel(color[2]);
            pixels[offset + 1] = channel(color[1]);
            pixels[offset + 2] = channel(color[0]);
            pixels[offset + 3] = alpha;
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zero_and_unknown_are_distinct_and_thresholds_have_meaning() {
        assert_eq!(meter(Some(0), false, false), (RED, "0%".into()));
        assert_eq!(meter(None, false, false), (GREY, "未知".into()));
        assert_eq!(meter(Some(20), false, false).0, RED);
        assert_eq!(meter(Some(21), false, false).0, YELLOW);
        assert_eq!(meter(Some(51), false, false).0, GREEN);
        assert_eq!(meter(Some(80), true, false), (GREY, "80%旧".into()));
        assert_eq!(meter(Some(255), false, false).0, GREY);
        assert_eq!(meter(Some(51), false, true), (LIGHT_GREEN, "51%".into()));
        assert_eq!(meter(None, true, true), (LIGHT_NEUTRAL, "未更新".into()));
    }
    #[test]
    fn device_glyphs_are_premultiplied_with_transparent_corners() {
        for kind in [
            DeviceKind::Keyboard,
            DeviceKind::Mouse,
            DeviceKind::Headphones,
            DeviceKind::Speaker,
            DeviceKind::Phone,
            DeviceKind::Gamepad,
            DeviceKind::Bluetooth,
        ] {
            let side = 14usize;
            let glyph = device_texture(side, kind, false);
            assert_eq!(glyph.len(), side * side * 4);
            for corner in [
                0,
                (side - 1) * 4,
                (side - 1) * side * 4,
                (side * side - 1) * 4,
            ] {
                assert_eq!(glyph[corner + 3], 0, "{kind:?} 的角像素必须透明");
            }
            assert!(
                glyph.as_chunks::<4>().0.iter().any(|pixel| pixel[3] > 200),
                "{kind:?} 必须绘制可见图形"
            );
            for pixel in glyph.as_chunks::<4>().0 {
                let alpha = pixel[3] as u16;
                assert!(pixel[0] as u16 <= alpha);
                assert!(pixel[1] as u16 <= alpha);
                assert!(pixel[2] as u16 <= alpha);
            }
        }
        let active = device_texture(14, DeviceKind::Mouse, false);
        let stale = device_texture(14, DeviceKind::Mouse, true);
        assert_ne!(active, stale);
    }
}
