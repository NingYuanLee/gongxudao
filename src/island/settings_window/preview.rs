//! 用主岛的真实木窗、趴窗角色和状态图标并排比较两种主题。预览不改变全局主题。
use super::*;
use crate::{config::theme, icons::island_icons};
use std::sync::OnceLock;

const RES: u32 = 176;
static PORTRAIT: OnceLock<Option<Vec<u8>>> = OnceLock::new();
static REQUESTED: AtomicBool = AtomicBool::new(false);
pub(super) const READY: u32 = WM_APP + 372;

fn portrait() -> Option<Vec<u8>> {
    let mut base = pet::character::window_pixels(RES).ok()?;
    let actor = pet::character::tucked_pixels(RES).ok()?;
    for (b, p) in base
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(actor.as_chunks::<4>().0)
    {
        for i in 0..4 {
            b[i] =
                p[i].saturating_add(((u16::from(b[i]) * u16::from(255 - p[3]) + 127) / 255) as u8);
        }
    }
    Some(base)
}

pub(super) fn prepare(window: HWND) {
    if PORTRAIT.get().is_some() {
        return;
    }
    if cfg!(test) {
        PORTRAIT.get_or_init(portrait);
        return;
    }
    if REQUESTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let handle = window as usize;
    if std::thread::Builder::new()
        .name("island-preview".into())
        .stack_size(4 * 1024 * 1024)
        .spawn(move || {
            PORTRAIT.get_or_init(portrait);
            unsafe {
                PostMessageW(handle as HWND, READY, 0, 0);
            }
        })
        .is_err()
    {
        REQUESTED.store(false, Ordering::Release);
    }
}

struct Landscape {
    w: i32,
    h: i32,
    d: u32,
    color: u32,
    pixels: Vec<u8>,
}
thread_local! {
    static SKY:std::cell::RefCell<[Option<Landscape>;2]>=const{std::cell::RefCell::new([None,None])};
}
pub(super) fn clear() {
    SKY.with_borrow_mut(|v| *v = [None, None]);
}

fn mix(a: [u8; 3], b: [u8; 3], amount: f32) -> [u8; 3] {
    let u = amount.clamp(0., 1.);
    std::array::from_fn(|i| (a[i] as f32 * (1. - u) + b[i] as f32 * u + 0.5) as u8)
}
impl Landscape {
    fn new(w: i32, h: i32, d: u32, light: bool, color: u32) -> Self {
        let mut pixels = vec![0; (w * h * 4) as usize];
        let [top, bottom, mist, meadow, trees, orb] = if light {
            [
                [139, 208, 232],
                [255, 236, 187],
                [140, 194, 178],
                [76, 156, 143],
                [39, 117, 109],
                [255, 250, 204],
            ]
        } else {
            [
                [18, 31, 69],
                [109, 99, 155],
                [59, 83, 128],
                [28, 64, 94],
                [17, 48, 61],
                [255, 234, 183],
            ]
        };
        let bg = theme::channels(color);
        let k = d as f32 / 96.;
        let ww = w as f32 / k;
        for x in 0..w {
            let xx = (x as f32 + 0.5) / k;
            let u = xx / ww;
            let ridge = 53. + 6. * (u * 11. - 0.9).sin() + 2.5 * (u * 23. + 1.2).cos();
            let middle = 60. + 6. * (u * 10. + 0.6).sin();
            let fore = 72. + 5. * (u * 9. - 2.2).sin();
            for y in 0..h {
                let yy = (y as f32 + 0.5) / k;
                let mut rgb = mix(top, bottom, yy / 62.);
                let disk = (xx - ww * 0.815).hypot(yy - 9.5);
                rgb = mix(rgb, orb, 0.27 * (1. - disk / 25.).max(0.));
                let cut = if light {
                    1.
                } else {
                    ((xx - ww * 0.815 - 3.4).hypot(yy - 7.0) - 5.8) * k + 0.5
                };
                rgb = mix(rgb, orb, ((6.2 - disk) * k + 0.5).min(cut));
                for (line, shade) in [(ridge, mist), (middle, meadow), (fore, trees)] {
                    rgb = mix(rgb, shade, (yy - line) * k + 0.5);
                }
                let dx = (8. - xx.min(ww - xx)).max(0.);
                let dy = (8. - yy.min(h as f32 / k - yy)).max(0.);
                let [r, g, b] = mix(bg, rgb, (8. - dx.hypot(dy)) * k + 0.5);
                let i = ((y * w + x) * 4) as usize;
                pixels[i..i + 4].copy_from_slice(&[b, g, r, 255]);
            }
        }
        if !light {
            for (s, t) in [
                (0.08, 14.),
                (0.18, 8.),
                (0.27, 17.),
                (0.49, 9.),
                (0.59, 15.),
                (0.72, 10.),
                (0.91, 19.),
            ] {
                let cx = (s * w as f32) as i32;
                let cy = (t * k) as i32;
                let e = scale(2, d);
                for dz in -e..=e {
                    for (px, py) in [(cx, cy + dz), (cx + dz, cy)] {
                        if (0..w).contains(&px) && (0..h).contains(&py) {
                            let i = ((py * w + px) * 4) as usize;
                            let c = 255 - (170 * dz.abs() / e) as u8;
                            pixels[i..i + 3].copy_from_slice(&[255, c, c]);
                        }
                    }
                }
            }
        }
        Self {
            w,
            h,
            d,
            color,
            pixels,
        }
    }
}
unsafe fn backdrop(dc: HDC, d: u32, r: RECT, light: bool, color: u32) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return;
    }
    SKY.with_borrow_mut(|slots| {
        let slot = &mut slots[usize::from(light)];
        if slot
            .as_ref()
            .is_some_and(|s| (s.w, s.h, s.d, s.color) != (w, h, d, color))
        {
            *slot = None;
        }
        let scene = slot.get_or_insert_with(|| Landscape::new(w, h, d, light, color));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        SetDIBitsToDevice(
            dc,
            r.left,
            r.top,
            w as u32,
            h as u32,
            0,
            0,
            0,
            h as u32,
            scene.pixels.as_ptr().cast(),
            &info,
            DIB_RGB_COLORS,
        );
    });
}
unsafe fn perch(dc: HDC, d: u32, x: i32, color: u32) {
    use tiny_skia::{FilterQuality, PixmapMut, PixmapPaint, PixmapRef, Transform};
    let side = scale(42, d);
    if let Some(raw) = PORTRAIT.get().and_then(Option::as_ref) {
        let [r, g, b] = theme::channels(color);
        let mut out = [b, g, r, 255].repeat((side * side) as usize);
        if let (Some(mut dst), Some(src)) = (
            PixmapMut::from_bytes(&mut out, side as u32, side as u32),
            PixmapRef::from_bytes(raw, RES, RES),
        ) {
            let ratio = side as f32 / RES as f32;
            dst.draw_pixmap(
                0,
                0,
                src,
                &PixmapPaint {
                    quality: FilterQuality::Bicubic,
                    ..Default::default()
                },
                Transform::from_scale(ratio, ratio),
                None,
            );
            let old = SaveDC(dc);
            IntersectClipRect(
                dc,
                scale(x + 1, d),
                scale(31, d),
                scale(x + 42, d),
                scale(67, d),
            );
            island_icons::blit(dc, scale(x, d), scale(28, d), side, &out);
            RestoreDC(dc, old);
            return;
        }
    }
    let s = scale(28, d);
    let icon = LoadImageW(
        GetModuleHandleW(null()),
        crate::commands::APP_ICON,
        IMAGE_ICON,
        s,
        s,
        LR_SHARED,
    );
    if !icon.is_null() {
        DrawIconEx(
            dc,
            scale(x + 7, d),
            scale(35, d),
            icon,
            s,
            s,
            0,
            null_mut(),
            DI_NORMAL,
        );
    }
}

pub(super) unsafe fn paint(dc: HDC, d: u32, width: i32, light: bool, fill: u32) {
    let palette = theme::for_mode(light);
    backdrop(dc, d, rect(d, 10, 10, width - 20, 78), light, fill);
    let large = width >= 273;
    let medium = width >= 227;
    let w = if large {
        237
    } else if medium {
        193
    } else {
        149
    };
    let x = (width - w) / 2;
    let pill = rect(d, x, 27, w, 44);
    rounded(dc, pill, scale(42, d), palette.bg, palette.rule);
    perch(dc, d, x + 11, palette.bg);
    if large {
        for (y, title) in [(34, "12月16日"), (48, "星期三")] {
            panel::label(
                dc,
                d,
                rect(d, x + 55, y, 44, 15),
                title,
                (10, 500, palette.ink),
                DT_CENTER,
            );
        }
    }
    let face = x + if large { 104 } else { 58 };
    panel::label(
        dc,
        d,
        rect(d, face, 28, 64, 41),
        "12:30",
        (23, 600, palette.ink),
        DT_CENTER,
    );
    panel::label(
        dc,
        d,
        rect(d, face + 64, 43, 18, 21),
        ":08",
        (10, 500, palette.muted),
        DT_LEFT,
    );
    if medium {
        let side = scale(20, d);
        let at = scale(39, d);
        let horn = island_icons::megaphone_texture(side as usize, light, true, 0.7);
        let clip = island_icons::clipboard_texture(side as usize, light, true);
        island_icons::blit(dc, scale(x + w - 52, d), at, side, &horn);
        island_icons::blit(dc, scale(x + w - 30, d), at, side, &clip);
    }
}
