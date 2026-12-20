//! 官网与宣传片用的原生主岛画面。由隔离进程填入固定的日期、天气和通知，不读取本机桌面。
use super::*;
use crate::services::pomodoro::Phase;

#[test]
#[ignore = "单独运行，仅导出合成演示数据"]
fn launch_strips() {
    let root = std::path::PathBuf::from(std::env::var_os("GONGXUDAO_ART_CHECK").unwrap());
    assert!(root.starts_with(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target")));
    let dir = root.join("ribbon");
    std::fs::create_dir_all(&dir).unwrap();
    test_content();
    unsafe {
        let d = 384;
        let day = calendar::for_date(2026, 12, 19);
        let view = weather::view();
        use bluetooth::DeviceKind::{Headphones, Mouse};
        let devices = [("耳机", Headphones, 82), ("鼠标", Mouse, 45)].map(|(name, kind, level)| {
            bluetooth::Device {
                key: name.into(),
                name: name.into(),
                connected: Some(true),
                kind,
                level: Some(level),
            }
        });
        battery_badge::update(&devices, false);
        for (name, light) in [("light", true), ("dark", false)] {
            let preview =
                device_shelf::preview_pixels(d, scale(440, d), &battery_badge::snapshot(), light)
                    .unwrap();
            let mut rgba = preview.pixels;
            for p in rgba.as_chunks_mut::<4>().0 {
                p.swap(0, 2);
                let a = u32::from(p[3]);
                for v in &mut p[..3] {
                    *v = (u32::from(*v) * 255).checked_div(a).unwrap_or(0).min(255) as u8;
                }
            }
            let file = std::fs::File::create(dir.join(format!("devices-{name}.png"))).unwrap();
            let mut encoder = png::Encoder::new(file, preview.width as u32, preview.height as u32);
            encoder.set_color(png::ColorType::Rgba);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&rgba)
                .unwrap();
        }
        battery_badge::update(&[], false);
        for (tag, free, light, n) in [
            ("day", false, true, 45),
            ("night", false, false, 45),
            ("out", true, true, 45),
            ("dark", true, false, 45),
            ("focus", true, false, 90),
            ("ring", true, false, 30),
        ] {
            let _home = home::Motion::new(free, false);
            theme::apply(if light { Choice::Light } else { Choice::Dark });
            for i in 0..n {
                let count = match tag {
                    "focus" => Some((1500 - i * 1500 / n).max(1)),
                    "ring" => Some(0),
                    _ => None,
                };
                time_cards::preview_countdown(count.map(|v| time_cards::Countdown {
                    phase: Phase::Focus,
                    seconds: v,
                    running: v != 0,
                    ringing: v == 0,
                }));
                let band = information::Board {
                    d,
                    calendar: &day,
                    weather: &view,
                    unread: 3,
                    clipboard_active: true,
                };
                let t = SYSTEMTIME {
                    wHour: 18,
                    wMinute: 48,
                    wSecond: 8 + (i / 15) as u16,
                    ..Default::default()
                };
                let layout = information::layout(d, &day, &view, 3);
                let (w, h) = (layout.visible_width(d), scale(BODY_HEIGHT, d));

                let dc = CreateCompatibleDC(null_mut());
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
                let mut bits = null_mut();
                let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
                assert!(!bitmap.is_null());
                let old = SelectObject(dc, bitmap);
                let brush = CreateSolidBrush(crate::config::theme::bg());
                FillRect(
                    dc,
                    &RECT {
                        left: 0,
                        top: 0,
                        right: w,
                        bottom: h,
                    },
                    brush,
                );
                DeleteObject(brush);
                band.still(dc);
                band.animate(dc, &t, i as f32 / 15.);
                GdiFlush();
                let mask = crate::shell::silhouette::mask(w, h, d, None);
                let pad = crate::shell::silhouette::padding(d);
                let extra = scale(6, d);
                let stride = w as usize * 4;
                let mut rgba = vec![0; stride * (h + extra * 2) as usize];
                let raw = std::slice::from_raw_parts(bits as *const u8, stride * h as usize);
                for (i, pixel) in raw.as_chunks::<4>().0.iter().enumerate() {
                    let y = i / w as usize;
                    let x = i % w as usize;
                    let mask_at = (y + pad as usize) * mask.width as usize + x + pad as usize;
                    let at = i * 4 + extra as usize * stride;
                    rgba[at..at + 4].copy_from_slice(&[
                        pixel[2],
                        pixel[1],
                        pixel[0],
                        mask.alpha[mask_at],
                    ]);
                }
                SelectObject(dc, old);
                DeleteObject(bitmap);
                DeleteDC(dc);
                let file = std::fs::File::create(dir.join(format!("{tag}-{i:03}.png"))).unwrap();
                let mut encoder = png::Encoder::new(file, w as u32, (h + 2 * extra) as u32);
                encoder.set_color(png::ColorType::Rgba);
                encoder
                    .write_header()
                    .unwrap()
                    .write_image_data(&rgba)
                    .unwrap();
            }
        }
        time_cards::preview_countdown(None);
    }
}
