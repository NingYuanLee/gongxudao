//! 主岛信息区的排版、绘制及各类缩放下的预览验收。
use super::*;

#[test]
fn hint_emphasis_keeps_both_terms_and_today_message() {
    assert_eq!(
        hint_parts("大雪→12天→冬至"),
        ["大雪", "→", "12天", "→", "冬至"]
    );
    assert_eq!(hint_parts("当天是春节"), ["", "当天是", "春节", "", ""]);
    assert_eq!(
        hint_parts("当天是春节 · 雨水"),
        ["", "当天是", "春节", " · ", "雨水"]
    );
    assert_eq!(hint_parts("节气暂不可用").concat(), "节气暂不可用");
}

#[test]
fn dpi_scale_rounds_negative_offsets_symmetrically() {
    for d in [96, 120, 144, 168, 192, 216, 240, 288] {
        for n in [1, 2, 4, 12, 16] {
            assert_eq!(scale(-n, d), -scale(n, d), "{d} DPI, -{n}");
        }
    }
    assert_eq!(scale(-4, 144), -6);
    assert_eq!(scale(-4, 216), -9);
}

#[test]
fn compact_rows_fit_the_32_dip_body() {
    const {
        use crate::icons::island_icons::{SIDE, TOP};
        assert!(BODY_HEIGHT == 32);
        assert!(TOP == 4);
        assert!(TOP + SIDE / 2 == 16);
        assert!(TOP + SIDE <= BODY_HEIGHT);
        assert!(BOARD_ROW_RECT.0 >= 0 && BOARD_ROW_RECT.0 + BOARD_ROW_RECT.1 <= BODY_HEIGHT);
        assert!(BOARD_ROW_RECT.0 + BOARD_ROW_RECT.1 / 2 == 16);
        assert!(CALENDAR_REGION_GAP > 0);
        assert!(centered_offset(44, 28) == 8);
        assert!(centered_offset(28, 44) == 0);
        assert!(CLOCK_FALLBACK_BASELINE < BODY_HEIGHT);
        assert!(
            CALENDAR_TOP_RECT.0 >= 0 && CALENDAR_TOP_RECT.0 + CALENDAR_TOP_RECT.1 <= BODY_HEIGHT
        );
        assert!(CALENDAR_TOP_RECT.1 == CALENDAR_DOWN_RECT.1);
        assert!(CALENDAR_DOWN_RECT.0 + CALENDAR_DOWN_RECT.1 <= BODY_HEIGHT);
        assert!(PERCH_GAP == 6);
        assert!(CALENDAR_X == 51);
        assert!(home::WIDTH == 46);
        assert!(pet::TUCK_X + pet::TUCK_SIDE < home::WIDTH);
        assert!(crate::pet::TUCK_Y <= 0);
        assert!(crate::pet::TUCK_Y + crate::pet::TUCK_SIDE >= BODY_HEIGHT);
        assert!(crate::pet::FREE_SIDE == 72);
    }
}

#[test]
fn clock_digits_are_vertically_centered_in_the_capsule() {
    unsafe {
        let calendar = calendar::for_date(2026, 12, 16);
        let weather = weather::View {
            compact: "晴 16℃".into(),
            ..Default::default()
        };
        let t = SYSTEMTIME {
            wHour: 18,
            wMinute: 48,
            wSecond: 8,
            ..Default::default()
        };
        for d in [96, 120, 144, 168, 192, 216, 240, 288] {
            let columns = layout(d, &calendar, &weather, 0);
            let (bw, bh) = (scale(columns.base_width, d), scale(BODY_HEIGHT, d));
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
            let brush = CreateSolidBrush(rgb(1, 2, 3));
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
            clock(dc, d, &t, columns, 0.);
            GdiFlush();
            let pixels = std::slice::from_raw_parts(bits as *const u8, (bw * bh * 4) as usize);
            let base = [pixels[0] as i32, pixels[1] as i32, pixels[2] as i32];
            let (mut top, mut bottom) = (bh, -1);
            for y in 0..bh {
                for x in 0..bw {
                    let i = ((y * bw + x) * 4) as usize;
                    let diff = (pixels[i] as i32 - base[0]).abs()
                        + (pixels[i + 1] as i32 - base[1]).abs()
                        + (pixels[i + 2] as i32 - base[2]).abs();
                    if diff > 60 {
                        top = top.min(y);
                        bottom = bottom.max(y);
                    }
                }
            }
            assert!(bottom >= top, "{d} DPI 下未绘制时钟字形");
            let ink_center = (top + bottom) as f32 / 2.;
            let body_center = (bh - 1) as f32 / 2.;
            assert!(
                (ink_center - body_center).abs() <= 1.0,
                "{d} DPI 时钟未垂直居中：字形 y={top}..{bottom}，中心 {ink_center}，主体中心 {body_center}"
            );
            SelectObject(dc, old);
            DeleteObject(bitmap);
            DeleteDC(dc);
        }
    }
}

#[test]
fn head_only_art_stays_inside_the_32_dip_capsule() {
    use crate::pet::animation::{FrontTransition, GroundPose, RigPose, SidePose, Transition, Turn};
    let mut art = crate::pet::posture::BodyArt::load().unwrap();
    for d in [96, 120, 144, 168, 192, 216, 240, 288] {
        let body_height = scale(BODY_HEIGHT, d);
        let p = crate::shell::silhouette::padding(d);
        let size = scale(crate::pet::TUCK_SIDE, d) as usize;
        let masks = unsafe {
            let calendar = calendar::for_date(2026, 12, 16);
            let weather = weather::View {
                compact: "晴 16℃".into(),
                ..Default::default()
            };
            let full = layout(d, &calendar, &weather, 3).base_width;
            [("展开", full), ("收起", home::WIDTH)].map(|(label, width)| {
                (
                    label,
                    pet::TUCK_X,
                    crate::shell::silhouette::mask(scale(width, d), body_height, d, None),
                )
            })
        };
        let mut pet = vec![0; size * size * 4];
        let check = |pixels: &[u8], label: &str| {
            let mut cropped = 0;
            let mut edge = None;
            for y in 0..size {
                for x in 0..size {
                    if pixels[(y * size + x) * 4 + 3] == 0 {
                        continue;
                    }
                    if x == 0 || y == 0 || x + 1 == size || y + 1 == size {
                        cropped += 1;
                        edge = Some((x, y, pixels[(y * size + x) * 4 + 3]));
                    }
                }
            }
            assert_eq!(
                cropped, 0,
                "钻入头部在 {d} DPI、{label} 下被固定视口裁切，首个边界像素 {edge:?}"
            );
            for (opening, pet_x, mask) in &masks {
                let mut visible = 0;
                let mut clipped = 0;
                let mut worst = 0u8;
                for y in 0..size {
                    for x in 0..size {
                        let alpha = pixels[(y * size + x) * 4 + 3];
                        if alpha == 0 {
                            continue;
                        }
                        visible += 1;
                        let wx = p + scale(*pet_x, d) + x as i32;
                        let wy = p + scale(crate::pet::TUCK_Y, d) + y as i32;
                        if mask.alpha[(wy * mask.width + wx) as usize] < 255 {
                            clipped += 1;
                            worst = worst.max(alpha);
                        }
                    }
                }
                assert!(
                    visible > 0,
                    "钻入头部在 {d} DPI、{opening:?}、{label} 下没有绘制内容"
                );
                assert_eq!(
                    worst, 0,
                    "钻入头部在 {d} DPI、{opening:?}、{label} 下超出 32 DIP 胶囊：{clipped}/{visible} 像素，最大 alpha {worst}"
                );
            }
        };
        for mood in 0..=7 {
            art.paint_head_only(&mut pet, size, mood, RigPose::default());
            check(&pet, &format!("情绪 {mood}"));
        }
        for i in 0..16 {
            art.paint_head_only(
                &mut pet,
                size,
                0,
                RigPose {
                    head: Turn {
                        direction: Some(i),
                        offset: 0.,
                    },
                    ..Default::default()
                },
            );
            check(&pet, &format!("头部方向 {i}"));
            art.paint_head_only(
                &mut pet,
                size,
                0,
                RigPose {
                    head_transition: Some(Transition {
                        from: i,
                        progress: 0.5,
                    }),
                    ..Default::default()
                },
            );
            check(&pet, &format!("头部过渡 {i}"));
            let transition = Some(FrontTransition {
                from: i,
                progress: 0.5,
            });
            art.paint_head_only(
                &mut pet,
                size,
                0,
                RigPose {
                    head_front_transition: transition,
                    ..Default::default()
                },
            );
            check(&pet, &format!("正面头部过渡 {i}"));
            art.paint_head_only(
                &mut pet,
                size,
                0,
                RigPose {
                    center_head_transition: transition,
                    ..Default::default()
                },
            );
            check(&pet, &format!("居中头部过渡 {i}"));
        }
        for (ears, tuft, breeze, nose) in [
            ([-0.4, -0.4], 1., 1., 1.),
            ([0.4, 0.4], -1., -1., -1.),
            ([-0.4, 0.4], 1., -1., 1.),
            ([0.4, -0.4], -1., 1., -1.),
            ([-0.83, 0.83], 1., 1., 1.),
            ([0.83, -0.83], -1., -1., -1.),
            ([-0.83, -0.83], 1., -1., 1.),
            ([0.83, 0.83], -1., 1., -1.),
        ] {
            art.paint_head_only(
                &mut pet,
                size,
                0,
                RigPose {
                    ears,
                    gaze: (-1., -1.),
                    blink: 0.,
                    tuft_twitch: tuft,
                    whisker_breeze: breeze,
                    nose_twitch: nose,
                    ..Default::default()
                },
            );
            check(&pet, &format!("头部微动作 {ears:?}"));
        }
        // 真实耳朵最大幅度（droop 0.31 + flick 0.49 + 呼吸 0.03）与方向、情绪叠加。
        for i in 0..16 {
            for ears in [[-0.83, 0.83], [0.83, -0.83]] {
                art.paint_head_only(
                    &mut pet,
                    size,
                    0,
                    RigPose {
                        head: Turn {
                            direction: Some(i),
                            offset: 0.,
                        },
                        ears,
                        gaze: (-1., -1.),
                        blink: 0.,
                        tuft_twitch: 1.,
                        whisker_breeze: 1.,
                        nose_twitch: 1.,
                        ..Default::default()
                    },
                );
                check(&pet, &format!("头部方向 {i} 耳朵最大幅度"));
            }
        }
        for mood in [6, 7] {
            for ears in [[-0.83, 0.83], [0.83, -0.83], [-0.18, 0.18], [0.18, -0.18]] {
                art.paint_head_only(
                    &mut pet,
                    size,
                    mood,
                    RigPose {
                        ears,
                        gaze: (1., -1.),
                        blink: 0.,
                        tuft_twitch: -1.,
                        whisker_breeze: -1.,
                        nose_twitch: -1.,
                        ..Default::default()
                    },
                );
                check(&pet, &format!("情绪 {mood} 耳朵最大幅度"));
            }
        }
        // 身体姿态归正为站立挂点：只改变身体字段不应改变钻入头部像素。
        let mut baseline = vec![0; size * size * 4];
        let mut body_variant = vec![0; size * size * 4];
        art.paint_head_only(&mut baseline, size, 0, RigPose::default());
        art.paint_head_only(
            &mut body_variant,
            size,
            0,
            RigPose {
                body: Turn {
                    direction: Some(3),
                    offset: 0.5,
                },
                body_transition: Some(Transition {
                    from: 2,
                    progress: 0.5,
                }),
                side_pose: Some(SidePose {
                    left: true,
                    neighbor: 1,
                    progress: 0.5,
                }),
                ground_pose: Some(GroundPose {
                    edge: 3,
                    progress: 0.5,
                }),
                side_lean: 0.5,
                tail: 2.5,
                ..Default::default()
            },
        );
        assert_eq!(baseline, body_variant, "{d} DPI 下身体姿态影响了钻入头部");
    }
}

#[test]
fn tucked_paws_overflow_the_capsule_without_being_clipped() {
    use crate::pet::animation::{FrontTransition, RigPose, Transition, Turn};
    let mut art = crate::pet::posture::BodyArt::load().unwrap();
    for d in [96, 120, 144, 168, 192, 216, 240, 288] {
        let body_height = scale(BODY_HEIGHT, d);
        let p = crate::shell::silhouette::padding(d);
        let size = scale(crate::pet::TUCK_SIDE, d) as usize;
        let masks = unsafe {
            let calendar = calendar::for_date(2026, 12, 16);
            let weather = weather::View {
                compact: "晴 16℃".into(),
                ..Default::default()
            };
            let full = layout(d, &calendar, &weather, 3).base_width;
            [("展开", full), ("收起", home::WIDTH)].map(|(label, width)| {
                (
                    label,
                    pet::TUCK_X,
                    crate::shell::silhouette::mask(scale(width, d), body_height, d, None),
                )
            })
        };
        let mut pet = vec![0; size * size * 4];
        let check_border = |pixels: &[u8], label: &str| {
            let mut cropped = 0;
            let mut edge = None;
            for i in 0..size {
                for (x, y) in [(i, 0), (i, size - 1), (0, i), (size - 1, i)] {
                    let alpha = pixels[(y * size + x) * 4 + 3];
                    if alpha != 0 {
                        cropped += 1;
                        edge = Some((x, y, alpha));
                    }
                }
            }
            assert_eq!(
                cropped, 0,
                "钻入头部与爪子被 44 DIP 窗口裁切：{d} DPI、{label}，首个边界像素 {edge:?}"
            );
        };
        art.paint_head(&mut pet, size, 0, RigPose::default());
        check_border(&pet, "默认");
        let mut head = vec![0; size * size * 4];
        art.paint_head_only(&mut head, size, 0, RigPose::default());
        assert_ne!(pet, head, "{d} DPI 下钻入图案未绘制爪子");
        for (opening, pet_x, mask) in &masks {
            let mut visible = 0;
            let mut outside = 0;
            for y in 0..size {
                for x in 0..size {
                    let alpha = pet[(y * size + x) * 4 + 3];
                    if alpha == 0 {
                        continue;
                    }
                    visible += 1;
                    let wx = p + scale(*pet_x, d) + x as i32;
                    let wy = p + scale(crate::pet::TUCK_Y, d) + y as i32;
                    if mask.alpha[(wy * mask.width + wx) as usize] < 255 {
                        outside += 1;
                    }
                }
            }
            assert!(
                visible > 0,
                "钻入头部与爪子在 {d} DPI、{opening:?} 下没有绘制内容"
            );
            assert!(
                outside > 0,
                "钻入爪子没有溢出 32 DIP 胶囊：{d} DPI、{opening:?}"
            );
        }
        for mood in 0..=7 {
            art.paint_head(&mut pet, size, mood, RigPose::default());
            check_border(&pet, &format!("情绪 {mood}"));
        }
        for i in 0..16 {
            art.paint_head(
                &mut pet,
                size,
                0,
                RigPose {
                    head: Turn {
                        direction: Some(i),
                        offset: 0.,
                    },
                    ..Default::default()
                },
            );
            check_border(&pet, &format!("头部方向 {i}"));
            art.paint_head(
                &mut pet,
                size,
                0,
                RigPose {
                    head_transition: Some(Transition {
                        from: i,
                        progress: 0.5,
                    }),
                    ..Default::default()
                },
            );
            check_border(&pet, &format!("头部过渡 {i}"));
            let transition = Some(FrontTransition {
                from: i,
                progress: 0.5,
            });
            art.paint_head(
                &mut pet,
                size,
                0,
                RigPose {
                    head_front_transition: transition,
                    ..Default::default()
                },
            );
            check_border(&pet, &format!("正面头部过渡 {i}"));
            art.paint_head(
                &mut pet,
                size,
                0,
                RigPose {
                    center_head_transition: transition,
                    ..Default::default()
                },
            );
            check_border(&pet, &format!("居中头部过渡 {i}"));
        }
        for (ears, tuft, breeze, nose) in [
            ([-0.4, -0.4], 1., 1., 1.),
            ([0.4, 0.4], -1., -1., -1.),
            ([-0.4, 0.4], 1., -1., 1.),
            ([0.4, -0.4], -1., 1., -1.),
            ([-0.83, 0.83], 1., 1., 1.),
            ([0.83, -0.83], -1., -1., -1.),
            ([-0.83, -0.83], 1., -1., 1.),
            ([0.83, 0.83], -1., 1., -1.),
        ] {
            art.paint_head(
                &mut pet,
                size,
                0,
                RigPose {
                    ears,
                    gaze: (-1., -1.),
                    blink: 0.,
                    tuft_twitch: tuft,
                    whisker_breeze: breeze,
                    nose_twitch: nose,
                    ..Default::default()
                },
            );
            check_border(&pet, &format!("头部微动作 {ears:?}"));
        }
        for offset in [-1., 1.] {
            art.paint_head(
                &mut pet,
                size,
                0,
                RigPose {
                    head: Turn {
                        direction: None,
                        offset,
                    },
                    ..Default::default()
                },
            );
            check_border(&pet, &format!("头部倾斜 {offset}"));
        }
        for i in 0..16 {
            for ears in [[-0.83, 0.83], [0.83, -0.83]] {
                art.paint_head(
                    &mut pet,
                    size,
                    0,
                    RigPose {
                        head: Turn {
                            direction: Some(i),
                            offset: 0.,
                        },
                        ears,
                        gaze: (-1., -1.),
                        blink: 0.,
                        tuft_twitch: 1.,
                        whisker_breeze: 1.,
                        nose_twitch: 1.,
                        ..Default::default()
                    },
                );
                check_border(&pet, &format!("头部方向 {i} 耳朵最大幅度"));
            }
        }
        for mood in [6, 7] {
            for ears in [[-0.83, 0.83], [0.83, -0.83], [-0.18, 0.18], [0.18, -0.18]] {
                art.paint_head(
                    &mut pet,
                    size,
                    mood,
                    RigPose {
                        ears,
                        gaze: (1., -1.),
                        blink: 0.,
                        tuft_twitch: -1.,
                        whisker_breeze: -1.,
                        nose_twitch: -1.,
                        ..Default::default()
                    },
                );
                check_border(&pet, &format!("情绪 {mood} 耳朵最大幅度"));
            }
        }
    }
}

#[test]
fn columns_fit_calendar_weather_and_clock_at_display_scales() {
    unsafe {
        let dc = GetDC(null_mut());
        for d in [96, 120, 144, 168, 192, 216, 240, 288] {
            for day in [(2026, 12, 10), (2026, 4, 5), (2026, 12, 31), (2026, 2, 17)] {
                let calendar = calendar::for_date(day.0, day.1, day.2);
                for (value, icon) in [
                    ("冻毛毛雨 -40℃", true),
                    ("天气未知 50℃", true),
                    ("", false),
                    ("天气待更新", true),
                    ("多云 -12℃", true),
                ] {
                    let weather = weather::View {
                        compact: value.into(),
                        icon: if icon {
                            crate::icons::weather_icon::from_code(2, false)
                        } else {
                            None
                        },
                        ..Default::default()
                    };
                    for unread in [0usize, 3, 120] {
                        let columns = layout(d, &calendar, &weather, unread);
                        let padding = crate::shell::silhouette::padding(d);
                        let tap = |x, y| {
                            columns.hit(
                                d,
                                POINT {
                                    x: padding + scale(x, d),
                                    y: padding + scale(y, d),
                                },
                            )
                        };
                        for (action, x, width) in columns.spans() {
                            if width > 0 {
                                for y in [4, 16, 26] {
                                    assert_eq!(tap(x + width / 2, y), Some(action));
                                }
                            }
                        }
                        assert_eq!(tap(columns.seconds_x + 1, 17), Some(OPEN_POMODORO));
                        assert_eq!(tap(columns.calendar_x + 1, 9), None);
                        assert_eq!(tap(columns.clock_x - 3, 15), None);
                        assert_eq!(tap(columns.clock_x, 32), None);
                        for x in [1, pet::TUCK_X + pet::TUCK_SIDE / 2, home::WIDTH - 1] {
                            assert_eq!(tap(x, 15), Some(TOGGLE_ISLAND));
                        }
                        assert_eq!(tap(home::WIDTH, 15), None);
                        let state = "固定小窗";
                        use crate::icons::island_icons::SIDE;
                        let date = month_day(&calendar.date);
                        assert!(!date.contains('年'), "主岛日历不得显示年份");
                        let date_width = logical_width(measure(dc, d, date, DATE).cx, d);
                        let weekday_width = text_width(dc, d, &calendar.weekday, DATE);
                        let gregorian_width = date_width.max(weekday_width);
                        let lunar = if calendar.lunar.is_empty() {
                            0
                        } else {
                            logical_width(measure(dc, d, &calendar.lunar, SECONDARY).cx, d)
                        };
                        let hints = hint_width(dc, d, &calendar.compact_hint);
                        let symbol = if calendar.emblem().is_some() {
                            SIDE + ICON_TEXT_GAP
                        } else {
                            0
                        };
                        let lunar_zone_width = lunar.max(hints) + symbol;
                        if symbol > 0 {
                            assert_eq!(tap(columns.lunar_x + SIDE / 2, 16), Some(OPEN_ALMANAC));
                        }
                        let region_gap = if gregorian_width > 0 && lunar_zone_width > 0 {
                            CALENDAR_REGION_GAP
                        } else {
                            0
                        };
                        let calendar_content = gregorian_width + region_gap + lunar_zone_width;
                        let calendar_gap = BOARD_GAP;
                        let expected_content = columns.clock_x - columns.calendar_x - calendar_gap;
                        assert_eq!(
                            expected_content, calendar_content,
                            "日历应分为公历与农历两个并排区域 ({state}, {d} DPI)"
                        );
                        let clock_gap = BOARD_GAP;
                        assert_eq!(
                            columns.lunar_x,
                            columns.calendar_x + gregorian_width + region_gap
                        );
                        assert!(date_width <= gregorian_width);
                        assert!(weekday_width <= gregorian_width);
                        assert!(lunar <= lunar_zone_width);
                        assert!(hints <= lunar_zone_width);
                        let clock_width = logical_width(
                            (0..10)
                                .map(|n| measure(dc, d, &format!("{n}{n}:{n}{n}"), CLOCK).cx)
                                .max()
                                .unwrap(),
                            d,
                        );
                        for hour in [0, 11, 18, 23] {
                            for minute in [0, 11, 48, 59] {
                                assert!(
                                    logical_width(
                                        measure(dc, d, &format!("{hour:02}:{minute:02}"), CLOCK).cx,
                                        d
                                    ) <= clock_width
                                );
                            }
                        }
                        assert_eq!(
                            columns.seconds_x,
                            columns.clock_x + clock_width + CLOCK_SECONDS_GAP
                        );
                        assert!(
                            columns.seconds_x + logical_width(measure(dc, d, ":59", SECONDS).cx, d)
                                <= columns.weather_x - clock_gap,
                            "时钟列与状态板重叠 ({state}, {d} DPI)"
                        );
                        if weather.compact.is_empty() && !icon {
                            assert_eq!(columns.weather_width, 0);
                            assert_eq!(columns.unread_x, columns.weather_x);
                        } else {
                            let weather_text_width = if icon {
                                columns.weather_width - SIDE - ICON_TEXT_GAP
                            } else {
                                columns.weather_width
                            };
                            assert_eq!(
                                weather_text_width,
                                text_width(dc, d, &weather.compact, LABEL)
                            );
                            assert!(
                                measure(dc, d, &weather.compact, LABEL).cx
                                    <= scale(weather_text_width, d),
                                "天气文字被截断 ({state}, {d} DPI): {value}"
                            );
                            let module_gap = MODULE_GAP;
                            assert_eq!(
                                columns.unread_x - columns.weather_x - columns.weather_width,
                                module_gap,
                                "状态板内部间距 ({state}, {d} DPI)"
                            );
                        }
                        let unread_text = unread_label(unread);
                        let unread_text_width = text_width(dc, d, &unread_text, LABEL);
                        assert_eq!(
                            columns.unread_width,
                            SIDE + ICON_TEXT_GAP + unread_text_width
                        );
                        assert!(
                            measure(dc, d, &unread_text, LABEL).cx <= scale(unread_text_width, d),
                            "未读文字被截断 ({state}, {d} DPI): {unread_text}"
                        );
                        let trailing = TRAILING;
                        assert_eq!(columns.clipboard_width, SIDE);
                        assert_eq!(
                            columns.clipboard_x,
                            columns.unread_x + columns.unread_width + MODULE_GAP,
                            "剪贴板图标位置 ({state}, {d} DPI)"
                        );
                        assert_eq!(
                            columns.base_width,
                            columns.clipboard_x + columns.clipboard_width + trailing,
                            "尾部留白 ({state}, {d} DPI)"
                        );
                        assert_eq!(columns.calendar_x, CALENDAR_X);
                        assert_eq!(columns.visible_width(d), scale(columns.base_width, d));
                        let end = pet::TUCK_X + pet::TUCK_SIDE;
                        assert_eq!(columns.calendar_x - end, PERCH_GAP);
                    }
                }
            }
        }
        ReleaseDC(null_mut(), dc);
        for d in [96, 216] {
            let empty_lunar = Arc::new(calendar::CalendarInfo {
                date: "2026年12月16日".into(),
                weekday: "星期三".into(),
                lunar: String::new(),
                current_term: None,
                festival: None,
                festival_hint: String::new(),
                term_hint: String::new(),
                compact_hint: String::new(),
            });
            let view = weather::View {
                compact: "晴 16℃".into(),
                ..Default::default()
            };
            let columns = layout(d, &empty_lunar, &view, 3);
            assert_eq!(
                columns.clock_x,
                CALENDAR_X + columns.gregorian_width + BOARD_GAP
            );
            assert_eq!(columns.lunar_zone_width, 0);
        }
    }
}

#[test]
fn disabled_weather_hides_the_block_and_pulls_unread_forward() {
    unsafe {
        let calendar = calendar::for_date(2026, 12, 16);
        let off = weather::View::default();
        assert!(off.compact.is_empty(), "关闭天气不应再带提示语");
        assert!(off.icon.is_none());
        let on = weather::View {
            compact: "晴 16℃".into(),
            icon: crate::icons::weather_icon::from_code(2, false),
            ..Default::default()
        };
        for d in [96, 120, 144, 168, 192, 216, 240, 288] {
            for unread in [0usize, 3, 120] {
                let hidden = layout(d, &calendar, &off, unread);
                let shown = layout(d, &calendar, &on, unread);
                assert_eq!(hidden.weather_width, 0, "{d} DPI 关闭天气不得占位");
                assert_eq!(hidden.unread_x, hidden.weather_x);
                let shown_gap = MODULE_GAP;
                assert_eq!(
                    shown.unread_x - shown.weather_x,
                    shown.weather_width + shown_gap
                );
                let expected_delta = shown.weather_width + MODULE_GAP;
                assert_eq!(
                    shown.base_width - hidden.base_width,
                    expected_delta,
                    "天气区块宽度变化 ({d} DPI)"
                );
                let trailing = TRAILING;
                assert_eq!(
                    hidden.base_width,
                    hidden.clipboard_x + hidden.clipboard_width + trailing
                );
            }
        }
    }
}

#[test]
fn folded_home_has_no_invisible_commands_and_keeps_the_ringing_target() {
    use time_cards::{preview_countdown, Countdown};
    unsafe {
        let calendar = calendar::for_date(2026, 12, 22);
        let conditions = weather::View::default();
        for d in [96, 120, 144, 216, 240, 288] {
            let pad = crate::shell::silhouette::padding(d);
            let point = |x| POINT {
                x: pad + scale(x, d),
                y: pad + scale(16, d),
            };
            for free in [false, true] {
                let _ = home::Motion::new(free, true);
                let dormant = layout(d, &calendar, &conditions, 4);
                assert_eq!(dormant.visible_width(d), scale(home::WIDTH, d));
                assert_eq!(dormant.hit(d, point(23)), Some(TOGGLE_ISLAND));
                for x in home::WIDTH..dormant.base_width {
                    assert_eq!(dormant.hit(d, point(x)), None);
                }
                for ringing in [false, true] {
                    preview_countdown(Some(Countdown {
                        phase: Phase::Focus,
                        seconds: if ringing { 0 } else { 90 },
                        running: !ringing,
                        ringing,
                    }));
                    let alert = layout(d, &calendar, &conditions, 4);
                    assert_eq!(alert.hit(d, point(23)), Some(TOGGLE_ISLAND));
                    assert_eq!(alert.hit(d, point(57)), ringing.then_some(OPEN_POMODORO));
                    assert_eq!(alert.alarm_target(d, point(57)), ringing);
                    assert_eq!(alert.visible_width(d) > scale(home::WIDTH, d), ringing);
                    assert_eq!(alert.hit(d, point(alert.clock_x)), None);
                }
                preview_countdown(None);
            }
        }
        let _ = home::Motion::new(false, false);
    }
}

#[test]
#[ignore = "renders the production information layout for visual inspection"]
fn information_previews() {
    unsafe {
        let original = crate::config::theme::is_light();
        let mut portraits = std::collections::HashMap::new();
        let folder = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
            .join("Gongxudao/Layout");
        std::fs::create_dir_all(&folder).unwrap();
        let devices = [
            bluetooth::Device {
                key: "mouse".into(),
                name: "Mouse".into(),
                connected: Some(true),
                level: Some(86),
                kind: bluetooth::DeviceKind::Mouse,
            },
            bluetooth::Device {
                key: "headset".into(),
                name: "Headset".into(),
                connected: Some(true),
                level: Some(28),
                kind: bluetooth::DeviceKind::Headphones,
            },
            bluetooth::Device {
                key: "keyboard".into(),
                name: "Keyboard".into(),
                connected: Some(true),
                level: Some(64),
                kind: bluetooth::DeviceKind::Keyboard,
            },
            bluetooth::Device {
                key: "speaker".into(),
                name: "Speaker".into(),
                connected: Some(true),
                level: None,
                kind: bluetooth::DeviceKind::Speaker,
            },
        ];
        let compact = std::env::var_os("GONGXUDAO_ART_CHECK").is_some();
        let home_preview = std::env::var_os("GONGXUDAO_HOME_PREVIEW").is_some();
        let timer_preview = home_preview || std::env::var_os("GONGXUDAO_TIMER_PREVIEW").is_some();
        for d in [96, 120, 144, 192, 216] {
            if d == 216 && !compact {
                continue;
            }
            let rows = if compact && timer_preview {
                12
            } else if compact {
                6
            } else {
                2 * 6 * 2
            };
            let pitch = BODY_HEIGHT + 32;
            let (w, h) = (
                scale(
                    if compact && timer_preview {
                        672
                    } else if compact {
                        564
                    } else {
                        720
                    },
                    d,
                ),
                scale(12 + rows * pitch, d),
            );
            let mut sheet = vec![0u8; (w * h * 4) as usize];
            for pixel in sheet.as_chunks_mut::<4>().0 {
                pixel.copy_from_slice(&[202, 205, 202, 255]);
            }
            let mut row = 0;
            for choice in [
                crate::config::theme::Choice::Dark,
                crate::config::theme::Choice::Light,
            ] {
                crate::config::theme::apply(choice);
                for (case, day) in [
                    (2026, 12, 10),
                    (2026, 4, 5),
                    (2026, 2, 17),
                    (2026, 12, 11),
                    (2026, 12, 12),
                    (2026, 12, 13),
                ]
                .into_iter()
                .enumerate()
                {
                    if compact && !timer_preview && !matches!(case, 0 | 1 | 4) {
                        continue;
                    }
                    let cases = [
                        ("晴 16℃", 0, false, true, false, 3, 2, false),
                        ("晴 8℃", 0, true, true, false, 0, 0, false),
                        ("雨 -4℃", 57, false, true, false, 120, 4, true),
                        ("天气待更新", 2, false, true, true, 0, 2, false),
                        ("", 0, false, false, false, 120, 0, false),
                        ("冻毛毛雨 -12℃", 56, false, true, false, 3, 4, false),
                    ];
                    let (label, code, night, has_icon, stale, unread, device_count, constrained) =
                        cases[case];
                    let weather = weather::View {
                        compact: label.into(),
                        icon: if has_icon {
                            crate::icons::weather_icon::from_code(code, night)
                        } else {
                            None
                        },
                        stale,
                        ..Default::default()
                    };
                    let calendar = calendar::for_date(day.0, day.1, day.2);
                    for free in [false, true] {
                        if compact && free != matches!(case, 1 | 3 | 4) {
                            continue;
                        }
                        let _ =
                            home::Motion::new(free, home_preview && matches!(case, 1 | 2 | 4 | 5));
                        if timer_preview {
                            use time_cards::{preview_countdown, Countdown};
                            let (phase, seconds, running) = [
                                (Phase::Focus, 1499, true),
                                (Phase::Short, 271, true),
                                (Phase::Long, 898, true),
                                (Phase::Focus, 119, false),
                                (Phase::Focus, 0, false),
                                (Phase::Focus, 0, false),
                            ][case];
                            preview_countdown((case != 5).then_some(Countdown {
                                phase,
                                seconds,
                                running,
                                ringing: case == 4,
                            }));
                        }
                        let shown = if home::view().expanded() {
                            device_count
                        } else {
                            0
                        };
                        battery_badge::update(&devices[..shown], false);
                        let columns = layout(d, &calendar, &weather, unread);
                        let (bw, bh) = (columns.visible_width(d), scale(BODY_HEIGHT, d));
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
                        let bitmap =
                            CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
                        assert!(!bitmap.is_null());
                        let old = SelectObject(dc, bitmap);
                        let brush = CreateSolidBrush(crate::config::theme::bg());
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
                        let t = SYSTEMTIME {
                            wHour: 18,
                            wMinute: 48,
                            wSecond: 8,
                            ..Default::default()
                        };
                        draw(
                            dc,
                            d,
                            &t,
                            &calendar,
                            &weather,
                            unread,
                            0.6 + row as f32 * 0.41,
                            row % 2 == 0,
                        );
                        GdiFlush();
                        let pixels =
                            std::slice::from_raw_parts_mut(bits as *mut u8, (bw * bh * 4) as usize);
                        let mask = crate::shell::silhouette::mask(bw, bh, d, None);
                        let p = crate::shell::silhouette::padding(d);
                        let ox = if compact && !home_preview {
                            (w - bw) / 2
                        } else {
                            scale(12, d)
                        };
                        assert!(ox >= 0);
                        let oy = scale(12 + row * pitch, d);
                        for y in 0..bh {
                            for x in 0..bw {
                                let src = ((y * bw + x) * 4) as usize;
                                let dst = (((oy + y) * w + ox + x) * 4) as usize;
                                let alpha = mask.alpha[((y + p) * mask.width + x + p) as usize]
                                    as f32
                                    / 255.;
                                for c in 0..3 {
                                    sheet[dst + c] = (pixels[src + 2 - c] as f32 * alpha
                                        + sheet[dst + c] as f32 * (1. - alpha))
                                        .round()
                                        as u8;
                                }
                            }
                        }
                        let snapshot = battery_badge::snapshot();
                        let light = crate::config::theme::is_light();
                        let shelf_available = if constrained { scale(150, d) } else { bw };
                        if let Some(preview) = super::super::device_shelf::preview_pixels(
                            d,
                            shelf_available,
                            &snapshot,
                            light,
                        ) {
                            let sx = ox + (bw - preview.width) / 2;
                            let sy = oy + bh + scale(super::super::device_shelf::SHELF_GAP, d);
                            for py in 0..preview.height {
                                for px in 0..preview.width {
                                    let source = ((py * preview.width + px) * 4) as usize;
                                    let alpha = preview.pixels[source + 3] as f32 / 255.;
                                    if alpha == 0. {
                                        continue;
                                    }
                                    let dest = (((sy + py) * w + sx + px) * 4) as usize;
                                    for c in 0..3 {
                                        let src = preview.pixels[source + 2 - c] as f32;
                                        sheet[dest + c] = (src
                                            + sheet[dest + c] as f32 * (1. - alpha))
                                            .round()
                                            .min(255.)
                                            as u8;
                                    }
                                }
                            }
                        }
                        if !free {
                            let size = scale(crate::pet::TUCK_SIDE, d) as usize;
                            let pet = portraits
                                .entry(size)
                                .or_insert_with(|| crate::pet::character::tucked_front(size));
                            let px0 = ox + scale(pet::TUCK_X, d);
                            let py0 = oy + scale(crate::pet::TUCK_Y, d);
                            for y in 0..size as i32 {
                                let sy = py0 + y;
                                if sy < 0 || sy >= h {
                                    continue;
                                }
                                for x in 0..size as i32 {
                                    let sx = px0 + x;
                                    if sx < 0 || sx >= w {
                                        continue;
                                    }
                                    let src = (y as usize * size + x as usize) * 4;
                                    let alpha = pet[src + 3] as f32 / 255.;
                                    if alpha == 0. {
                                        continue;
                                    }
                                    let dst = (sy as usize * w as usize + sx as usize) * 4;
                                    for c in 0..3 {
                                        sheet[dst + c] = (pet[src + 2 - c] as f32
                                            + sheet[dst + c] as f32 * (1. - alpha))
                                            .round()
                                            .min(255.)
                                            as u8;
                                    }
                                }
                            }
                        }
                        SelectObject(dc, old);
                        DeleteObject(bitmap);
                        DeleteDC(dc);
                        row += 1;
                    }
                }
            }
            let path = folder.join(format!("information-{d}.png"));
            let mut encoder =
                png::Encoder::new(std::fs::File::create(&path).unwrap(), w as u32, h as u32);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&sheet)
                .unwrap();
            eprintln!("{}", path.display());
        }
        let _ = home::Motion::new(false, false);
        time_cards::preview_countdown(None);
        battery_badge::update(&[], false);
        crate::config::theme::apply(if original {
            crate::config::theme::Choice::Light
        } else {
            crate::config::theme::Choice::Dark
        });
    }
}
