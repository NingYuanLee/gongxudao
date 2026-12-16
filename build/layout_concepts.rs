//! Preview-only art direction studies. These do not change the installed UI.
use super::*;

fn color(light: bool, light_rgb: [u32; 3], dark_rgb: [u32; 3]) -> u32 {
    let [r, g, b] = if light { light_rgb } else { dark_rgb };
    rgb(r, g, b)
}
fn soft(accent: u32, amount: f32) -> u32 {
    let a = crate::config::theme::channels(accent);
    let b = crate::config::theme::channels(bg());
    let c = std::array::from_fn::<_, 3, _>(|i| {
        (b[i] as f32 + (a[i] as f32 - b[i] as f32) * amount).round() as u32
    });
    rgb(c[0], c[1], c[2])
}
// The parameter list mirrors the underlying Win32 call; grouping it into a
// struct would only add indirection at every call site.
#[allow(clippy::too_many_arguments)]
unsafe fn words(
    dc: HDC,
    d: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    value: &str,
    size: i32,
    color: u32,
    weight: i32,
) {
    label(
        dc,
        d,
        x,
        y,
        w,
        h,
        value,
        Style {
            size,
            weight,
            face: "Microsoft YaHei UI",
        },
        color,
    );
}
// The parameter list mirrors the underlying Win32 call; grouping it into a
// struct would only add indirection at every call site.
#[allow(clippy::too_many_arguments)]
unsafe fn pill(dc: HDC, d: u32, x: i32, y: i32, w: i32, h: i32, value: &str, accent: u32) {
    let fill = soft(
        accent,
        if crate::config::theme::is_light() {
            0.09
        } else {
            0.13
        },
    );
    rounded(dc, rect(d, x, y, w, h), scale(h, d), fill, fill);
    let f = font(d, 10, 400, "Microsoft YaHei UI");
    let old = SelectObject(dc, f);
    SetTextColor(dc, accent);
    SetBkMode(dc, TRANSPARENT as i32);
    let mut bounds = rect(d, x, y, w, h);
    DrawTextW(
        dc,
        wide(value).as_ptr(),
        -1,
        &mut bounds,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    SelectObject(dc, old);
    DeleteObject(f);
}
unsafe fn big_time(dc: HDC, d: u32, x: i32, baseline: i32, size: i32) {
    let align = SetTextAlign(dc, TA_LEFT | TA_BASELINE);
    SetBkMode(dc, TRANSPARENT as i32);
    let f = font(d, size, 600, "Segoe UI");
    let old = SelectObject(dc, f);
    SetTextColor(dc, ink());
    let value = wide("18:48");
    TextOutW(dc, scale(x, d), scale(baseline, d), value.as_ptr(), 5);
    let mut extent = SIZE::default();
    GetTextExtentPoint32W(dc, value.as_ptr(), 5, &mut extent);
    let small = font(d, 10, 400, "Segoe UI");
    SelectObject(dc, small);
    SetTextColor(dc, muted());
    let seconds = wide(":08");
    TextOutW(
        dc,
        scale(x + 4, d) + extent.cx,
        scale(baseline, d),
        seconds.as_ptr(),
        3,
    );
    SetTextAlign(dc, align);
    SelectObject(dc, old);
    DeleteObject(small);
    DeleteObject(f);
}
unsafe fn concept(dc: HDC, d: u32, id: usize, cal: &calendar::CalendarInfo) -> i32 {
    let light = crate::config::theme::is_light();
    let coral = color(light, [168, 79, 62], [246, 170, 144]);
    let honey = color(light, [140, 98, 31], [232, 195, 124]);
    let icon = crate::icons::weather_icon::from_code(2, false).unwrap();
    match id {
        0 => {
            // Two generous lines; weekday and weather sit beside the clock.
            big_time(dc, d, 78, 41, 26);
            pill(dc, d, 178, 19, 44, 19, &cal.weekday, coral);
            crate::icons::weather_icon::draw(dc, d, 238, 18, 22, icon, false);
            words(dc, d, 264, 16, 70, 26, "多云 12℃", 11, ink(), 400);
            let date_width = logical_width(
                measure(
                    dc,
                    d,
                    &cal.date,
                    Style {
                        size: 10,
                        weight: 400,
                        face: "Microsoft YaHei UI",
                    },
                )
                .cx,
                d,
            ) + 1;
            words(dc, d, 78, 46, date_width, 15, &cal.date, 10, muted(), 400);
            let lunar_x = 78 + date_width + 12;
            let lunar_width = logical_width(
                measure(
                    dc,
                    d,
                    &cal.lunar,
                    Style {
                        size: 10,
                        weight: 400,
                        face: "Microsoft YaHei UI",
                    },
                )
                .cx,
                d,
            ) + 1;
            words(
                dc,
                d,
                lunar_x,
                46,
                lunar_width,
                15,
                &cal.lunar,
                10,
                jade(),
                400,
            );
            let hint_x = lunar_x + lunar_width + 12;
            let hint_width = logical_width(
                measure(
                    dc,
                    d,
                    &cal.compact_hint,
                    Style {
                        size: 10,
                        weight: 400,
                        face: "Microsoft YaHei UI",
                    },
                )
                .cx,
                d,
            ) + 2;
            words(
                dc,
                d,
                hint_x,
                46,
                hint_width,
                15,
                &cal.compact_hint,
                10,
                honey,
                400,
            );
            (hint_x + hint_width + 14).max(348)
        }
        1 => {
            // A quiet jade clock tile and a light, unboxed diary column.
            let fill = soft(jade(), 0.045);
            rounded(dc, rect(d, 72, 5, 106, 54), scale(26, d), fill, fill);
            words(dc, d, 82, 6, 88, 16, &cal.weekday, 10, jade(), 400);
            big_time(dc, d, 81, 47, 26);
            words(dc, d, 194, 5, 114, 17, &cal.date, 11, ink(), 500);
            crate::icons::weather_icon::draw(dc, d, 193, 25, 18, icon, false);
            words(dc, d, 215, 24, 65, 20, "多云 12℃", 11, ink(), 400);
            words(dc, d, 283, 25, 58, 18, &cal.lunar, 10, muted(), 400);
            words(dc, d, 194, 45, 145, 16, &cal.compact_hint, 10, honey, 400);
            354
        }
        _ => {
            // The weather has its own small warm pocket beside a calendar.
            pill(dc, d, 78, 6, 43, 17, &cal.weekday, coral);
            big_time(dc, d, 78, 48, 26);
            words(dc, d, 185, 5, 110, 18, &cal.date, 11, ink(), 500);
            words(dc, d, 185, 24, 110, 17, &cal.lunar, 10, jade(), 400);
            words(dc, d, 185, 43, 110, 17, &cal.compact_hint, 10, honey, 400);
            let fill = soft(honey, 0.08);
            rounded(dc, rect(d, 309, 33, 60, 23), scale(23, d), fill, fill);
            crate::icons::weather_icon::draw(dc, d, 327, 8, 24, icon, false);
            words(dc, d, 316, 35, 48, 16, "多云 12℃", 10, ink(), 400);
            380
        }
    }
}

#[test]
#[ignore = "writes three warm layout studies without replacing the installed app"]
fn warm_layout_studies() {
    unsafe {
        let original = crate::config::theme::is_light();
        let mut art = crate::pet::posture::BodyArt::load().unwrap();
        let d = 144;
        let calendar = calendar::for_date(2026, 12, 10);
        let folder = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("dist/design");
        std::fs::create_dir_all(&folder).unwrap();
        let (w, h) = (scale(492, d), scale(528, d));
        let mut sheet = vec![0u8; (w * h * 4) as usize];
        for pixel in sheet.as_chunks_mut::<4>().0 {
            pixel.copy_from_slice(&[231, 228, 221, 255]);
        }
        for (id, title) in ["A · 两行布局", "B · 时钟卡片", "C · 独立天气"]
            .into_iter()
            .enumerate()
        {
            for (theme_index, choice) in [
                crate::config::theme::Choice::Light,
                crate::config::theme::Choice::Dark,
            ]
            .into_iter()
            .enumerate()
            {
                crate::config::theme::apply(choice);
                let bw = scale(460, d);
                let bh = scale(92, d);
                let dc = CreateCompatibleDC(null_mut());
                let info = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: bw,
                        biHeight: -bh,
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
                let brush = CreateSolidBrush(bg());
                FillRect(
                    dc,
                    &RECT {
                        left: 0,
                        top: 0,
                        right: bw,
                        bottom: bh,
                    },
                    brush,
                );
                DeleteObject(brush);
                let base = concept(dc, d, id, &calendar);
                let width = base + 64;
                let first = base + battery_badge::GAP + battery_badge::PITCH / 2;
                // Show a real battery glyph to judge the complete island's balance.
                device_badge(
                    dc,
                    d,
                    first,
                    bluetooth::DeviceKind::Headphones,
                    Some(86),
                    false,
                    "86%",
                );
                GdiFlush();
                let pixels =
                    std::slice::from_raw_parts_mut(bits as *mut u8, (bw * bh * 4) as usize);
                let side = scale(60, d) as usize;
                let mut pet = vec![0; side * side * 4];
                art.paint(&mut pet, side, 0, Default::default());
                for y in 0..side {
                    for x in 0..side {
                        let src = (y * side + x) * 4;
                        let dst =
                            (((y as i32 + scale(2, d)) * bw + x as i32 + scale(7, d)) * 4) as usize;
                        let a = pet[src + 3] as f32 / 255.;
                        for c in 0..3 {
                            pixels[dst + c] = (pet[src + c] as f32
                                + pixels[dst + c] as f32 * (1. - a))
                                .round()
                                .min(255.) as u8;
                        }
                    }
                }
                let body_w = scale(width, d);
                let body_h = scale(64, d);
                let mask = crate::shell::silhouette::mask(body_w, body_h, d, None);
                let p = crate::shell::silhouette::padding(d);
                let ox = scale(16, d);
                let oy = scale(29 + id as i32 * 173 + theme_index as i32 * 70, d);
                for y in 0..body_h {
                    for x in 0..body_w {
                        let src = ((y * bw + x) * 4) as usize;
                        let dst = (((oy + y) * w + ox + x) * 4) as usize;
                        let a = mask.alpha[((y + p) * mask.width + x + p) as usize] as f32 / 255.;
                        for c in 0..3 {
                            sheet[dst + c] = (pixels[src + 2 - c] as f32 * a
                                + sheet[dst + c] as f32 * (1. - a))
                                .round() as u8;
                        }
                    }
                }
                if theme_index == 0 {
                    // Render headings separately; they are labels on the review
                    // sheet, never extra copy inside the product.
                    let heading_bg = CreateSolidBrush(rgb(231, 228, 221));
                    FillRect(
                        dc,
                        &RECT {
                            left: 0,
                            top: 0,
                            right: bw,
                            bottom: scale(22, d),
                        },
                        heading_bg,
                    );
                    DeleteObject(heading_bg);
                    words(dc, d, 0, 0, 400, 22, title, 12, rgb(67, 70, 61), 600);
                    GdiFlush();
                    let hy = scale(3 + id as i32 * 173, d);
                    for y in 0..scale(22, d) {
                        for x in 0..bw {
                            let src = ((y * bw + x) * 4) as usize;
                            let dst = (((hy + y) * w + ox + x) * 4) as usize;
                            for c in 0..3 {
                                sheet[dst + c] = pixels[src + 2 - c];
                            }
                        }
                    }
                }
                SelectObject(dc, old);
                DeleteObject(bitmap);
                DeleteDC(dc);
            }
        }
        let path = folder.join("warm-layouts.png");
        let mut encoder =
            png::Encoder::new(std::fs::File::create(&path).unwrap(), w as u32, h as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&sheet)
            .unwrap();
        crate::config::theme::apply(if original {
            crate::config::theme::Choice::Light
        } else {
            crate::config::theme::Choice::Dark
        });
        eprintln!("{}", path.display());
    }
}
