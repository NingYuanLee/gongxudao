//! Main-island information layout: centered clock, two-zone calendar wing and single-row status board.
//! The tucked pet occupies a slot at either end or between adjacent blocks; measurements are cached
//! per day/DPI/weather/unread/state/slot, and device items live below the capsule.
use super::*;
use crate::config::dock::PetSlot;

/// 钻入头部与相邻内容之间的留白（逻辑像素）。
pub(super) const SLOT_GAP: i32 = 6;
/// 区块之间插槽的完整宽度：6 + 44 + 6。
pub(super) const SLOT_WIDTH: i32 = crate::pet::TUCK_SIDE + 2 * SLOT_GAP;
/// 左端插槽的总占位：1 + 44 + 6。
pub(super) const LEFT_TUCKED: i32 = crate::pet::TUCK_X + crate::pet::TUCK_SIDE + SLOT_GAP;
/// 右端插槽的总占位：6 + 44 + 1。
pub(super) const RIGHT_TUCKED: i32 = SLOT_GAP + crate::pet::TUCK_SIDE + crate::pet::TUCK_X;
pub(super) const LEFT_FREE: i32 = 12;
pub(super) const BOARD_GAP: i32 = 16;
pub(super) const MODULE_GAP: i32 = 10;
pub(super) const ICON_TEXT_GAP: i32 = 4;
pub(super) const TRAILING: i32 = 10;
const CALENDAR_REGION_GAP: i32 = 10;
const CALENDAR_TOP_RECT: (i32, i32) = (2, 14);
const CALENDAR_DOWN_RECT: (i32, i32) = (16, 14);
const BOARD_ROW_RECT: (i32, i32) = (9, 14);
const CLOCK_FALLBACK_BASELINE: i32 = 26;
const CLOCK_SECONDS_GAP: i32 = 3;

#[derive(Clone, Copy)]
pub(super) struct Style {
    size: i32,
    weight: i32,
    face: &'static str,
}
const CLOCK: Style = Style {
    size: 28,
    weight: 600,
    face: "Segoe UI",
};
const SECONDS: Style = Style {
    size: 11,
    weight: 500,
    face: "Segoe UI",
};
const DATE: Style = Style {
    size: 10,
    weight: 500,
    face: "Microsoft YaHei UI",
};
const LABEL: Style = Style {
    size: 10,
    weight: 400,
    face: "Microsoft YaHei UI",
};
pub(super) const SECONDARY: Style = Style {
    size: 9,
    weight: 400,
    face: "Microsoft YaHei UI",
};
const HINT_STYLES: [Style; 4] = [
    SECONDARY,
    Style {
        weight: 600,
        ..SECONDARY
    },
    SECONDARY,
    Style {
        weight: 700,
        ..SECONDARY
    },
];

#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub base_width: i32,
    pub calendar_x: i32,
    gregorian_width: i32,
    lunar_zone_width: i32,
    lunar_x: i32,
    clock_x: i32,
    clock_baseline: i32,
    seconds_x: i32,
    pub weather_x: i32,
    pub weather_width: i32,
    pub unread_x: i32,
    pub unread_width: i32,
    pub pet_x: i32,
}
struct CachedLayout {
    dpi: u32,
    day: Arc<calendar::CalendarInfo>,
    weather: String,
    icon: bool,
    unread: usize,
    free: bool,
    slot: PetSlot,
    layout: Layout,
}
thread_local! {
    static CACHE:std::cell::RefCell<Option<CachedLayout>>=const{std::cell::RefCell::new(None)};
}
unsafe fn measure(dc: HDC, d: u32, value: &str, style: Style) -> SIZE {
    let f = font(d, style.size, style.weight, style.face);
    let old = SelectObject(dc, f);
    let value = wide(value);
    let mut extent = SIZE::default();
    GetTextExtentPoint32W(dc, value.as_ptr(), (value.len() - 1) as i32, &mut extent);
    SelectObject(dc, old);
    DeleteObject(f);
    extent
}
/// Baseline in physical pixels that vertically centers the tallest digit ink
/// inside the capsule body. GDI text alignment uses the font cell, which puts
/// Segoe UI digits visibly low; measure the real glyph bounds instead.
unsafe fn clock_baseline(dc: HDC, d: u32) -> i32 {
    let f = font(d, CLOCK.size, CLOCK.weight, CLOCK.face);
    let old = SelectObject(dc, f);
    let matrix = MAT2 {
        eM11: FIXED { fract: 0, value: 1 },
        eM12: FIXED::default(),
        eM21: FIXED::default(),
        eM22: FIXED { fract: 0, value: 1 },
    };
    let (mut above, mut below) = (0, 0);
    for digit in b'0'..=b'9' {
        let mut metrics = GLYPHMETRICS::default();
        if GetGlyphOutlineW(
            dc,
            digit as u32,
            GGO_METRICS,
            &mut metrics,
            0,
            null_mut(),
            &matrix,
        ) != GDI_ERROR as u32
        {
            let top = metrics.gmptGlyphOrigin.y;
            above = above.max(top);
            below = below.max(metrics.gmBlackBoxY as i32 - top);
        }
    }
    SelectObject(dc, old);
    DeleteObject(f);
    if above > 0 {
        (scale(BODY_HEIGHT, d) + above - below) / 2
    } else {
        scale(CLOCK_FALLBACK_BASELINE, d)
    }
}
fn logical_width(pixels: i32, d: u32) -> i32 {
    (pixels * 96 + d as i32 - 1) / d as i32
}
unsafe fn text_width(dc: HDC, d: u32, value: &str, style: Style) -> i32 {
    logical_width(measure(dc, d, value, style).cx, d)
}
fn hint_parts(value: &str) -> [&str; 4] {
    if let Some((name, days)) = value
        .strip_prefix("距离")
        .and_then(|s| s.split_once("还有"))
    {
        ["距离", name, "还有", days]
    } else if let Some(name) = value.strip_prefix("今日是") {
        ["今日是", name, "", ""]
    } else {
        [value, "", "", ""]
    }
}
unsafe fn hint_width(dc: HDC, d: u32, value: &str) -> i32 {
    hint_parts(value)
        .into_iter()
        .zip(HINT_STYLES)
        .filter(|(part, _)| !part.is_empty())
        .map(|(part, style)| logical_width(measure(dc, d, part, style).cx, d))
        .sum()
}
fn unread_label(unread: usize) -> String {
    format!(
        "未读 {}",
        if unread > 99 {
            "99+".into()
        } else {
            unread.to_string()
        }
    )
}
fn month_day(date: &str) -> &str {
    date.split_once('年').map_or(date, |(_, rest)| rest)
}
pub(super) unsafe fn layout(
    d: u32,
    calendar: &Arc<calendar::CalendarInfo>,
    weather: &weather::View,
    unread: usize,
    free: bool,
    slot: PetSlot,
) -> Layout {
    CACHE.with(|cache| {
        if let Some(cached) = &*cache.borrow() {
            if cached.dpi == d
                && Arc::ptr_eq(&cached.day, calendar)
                && cached.weather == weather.compact
                && cached.icon == weather.icon.is_some()
                && cached.unread == unread
                && cached.free == free
                && cached.slot == slot
            {
                return cached.layout;
            }
        }
        let dc = GetDC(null_mut());
        let clock_baseline = clock_baseline(dc, d);
        let clock_width = (0..10)
            .map(|n| measure(dc, d, &format!("{n}{n}:{n}{n}"), CLOCK).cx)
            .max()
            .unwrap();
        let seconds_width = (0..10)
            .map(|n| measure(dc, d, &format!(":{n}{n}"), SECONDS).cx)
            .max()
            .unwrap();
        let clock_width = logical_width(clock_width, d);
        let seconds_width = logical_width(seconds_width, d);
        let weekday_width = text_width(dc, d, &calendar.weekday, DATE);
        let clock_span = clock_width + CLOCK_SECONDS_GAP + seconds_width;
        let date_width = text_width(dc, d, month_day(&calendar.date), DATE);
        let gregorian_width = date_width.max(weekday_width);
        let lunar_width = if calendar.lunar.is_empty() {
            0
        } else {
            text_width(dc, d, &calendar.lunar, SECONDARY)
        };
        let hint_width = hint_width(dc, d, &calendar.compact_hint);
        let lunar_zone_width = lunar_width.max(hint_width);
        let calendar_split = gregorian_width > 0 && lunar_zone_width > 0;
        let region_gap = if calendar_split {
            if !free && slot == PetSlot::AfterGregorian {
                SLOT_WIDTH
            } else {
                CALENDAR_REGION_GAP
            }
        } else {
            0
        };
        let calendar_content = gregorian_width + region_gap + lunar_zone_width;
        let weather_shown = !weather.compact.is_empty() || weather.icon.is_some();
        let weather_text = if weather_shown {
            text_width(dc, d, &weather.compact, LABEL)
        } else {
            0
        };
        let weather_icon = if weather_shown && weather.icon.is_some() {
            crate::icons::island_icons::SIDE + ICON_TEXT_GAP
        } else {
            0
        };
        let weather_width = weather_icon + weather_text;
        let unread_text = unread_label(unread);
        let unread_text_width = text_width(dc, d, &unread_text, LABEL);
        let unread_width = crate::icons::island_icons::SIDE + ICON_TEXT_GAP + unread_text_width;
        ReleaseDC(null_mut(), dc);
        let tucked = !free;
        let calendar_x = if tucked && slot == PetSlot::Left {
            LEFT_TUCKED
        } else {
            LEFT_FREE
        };
        let lunar_x = calendar_x + gregorian_width + region_gap;
        let calendar_end = calendar_x + calendar_content;
        let after_calendar = tucked
            && (slot == PetSlot::AfterCalendar
                || (slot == PetSlot::AfterGregorian && !calendar_split));
        let calendar_gap = if after_calendar {
            SLOT_WIDTH
        } else {
            BOARD_GAP
        };
        let clock_x = calendar_end + calendar_gap;
        let clock_end = clock_x + clock_span;
        let after_clock = tucked
            && (slot == PetSlot::AfterClock || (slot == PetSlot::AfterWeather && !weather_shown));
        let clock_gap = if after_clock { SLOT_WIDTH } else { BOARD_GAP };
        let board_x = clock_end + clock_gap;
        let weather_x = board_x;
        let module_gap = if weather_width == 0 {
            0
        } else if tucked && slot == PetSlot::AfterWeather {
            SLOT_WIDTH
        } else {
            MODULE_GAP
        };
        let unread_x = weather_x + weather_width + module_gap;
        let board_width = weather_width + module_gap + unread_width;
        let trailing = if tucked && slot == PetSlot::Right {
            RIGHT_TUCKED
        } else {
            TRAILING
        };
        let base_width = board_x + board_width + trailing;
        let pet_x = if !tucked {
            crate::pet::TUCK_X
        } else {
            match slot {
                PetSlot::Left => crate::pet::TUCK_X,
                PetSlot::AfterGregorian => {
                    if calendar_split {
                        calendar_x + gregorian_width + SLOT_GAP
                    } else {
                        calendar_end + SLOT_GAP
                    }
                }
                PetSlot::AfterCalendar => calendar_end + SLOT_GAP,
                PetSlot::AfterClock => clock_end + SLOT_GAP,
                PetSlot::AfterWeather => {
                    if weather_shown {
                        weather_x + weather_width + SLOT_GAP
                    } else {
                        clock_end + SLOT_GAP
                    }
                }
                PetSlot::Right => base_width - crate::pet::TUCK_X - crate::pet::TUCK_SIDE,
            }
        };
        let layout = Layout {
            base_width,
            calendar_x,
            gregorian_width,
            lunar_zone_width,
            lunar_x,
            clock_x,
            clock_baseline,
            seconds_x: clock_x + clock_width + CLOCK_SECONDS_GAP,
            weather_x,
            weather_width,
            unread_x,
            unread_width,
            pet_x,
        };
        *cache.borrow_mut() = Some(CachedLayout {
            dpi: d,
            day: Arc::clone(calendar),
            weather: weather.compact.clone(),
            icon: weather.icon.is_some(),
            unread,
            free,
            slot,
            layout,
        });
        layout
    })
}
/// 拖动松手时按序仔中心的横向位置选择最近的钻入插槽（相对主岛主体左缘的逻辑坐标）。
pub(super) unsafe fn nearest_slot(
    d: u32,
    calendar: &Arc<calendar::CalendarInfo>,
    weather: &weather::View,
    unread: usize,
    x: i32,
) -> PetSlot {
    let free = layout(d, calendar, weather, unread, true, PetSlot::Left);
    let weather_shown = !weather.compact.is_empty() || weather.icon.is_some();
    let mut best = PetSlot::Left;
    let mut distance = u32::MAX;
    let mut consider = |slot: PetSlot, center: i32| {
        let current = center.abs_diff(x);
        if current < distance {
            distance = current;
            best = slot;
        }
    };
    let head_center = crate::pet::TUCK_X + crate::pet::TUCK_SIDE / 2;
    consider(PetSlot::Left, head_center);
    if free.gregorian_width > 0 && free.lunar_zone_width > 0 {
        consider(
            PetSlot::AfterGregorian,
            free.calendar_x + free.gregorian_width + CALENDAR_REGION_GAP / 2,
        );
    }
    consider(PetSlot::AfterCalendar, free.clock_x - BOARD_GAP / 2);
    consider(PetSlot::AfterClock, free.weather_x - BOARD_GAP / 2);
    if weather_shown {
        consider(
            PetSlot::AfterWeather,
            free.weather_x + free.weather_width + MODULE_GAP / 2,
        );
    }
    consider(PetSlot::Right, free.base_width - head_center);
    best
}
/// 行内容在所属区域内的水平居中偏移（取整到像素，误差不超过半个像素）。
const fn centered_offset(region: i32, content: i32) -> i32 {
    let difference = region - content;
    if difference > 0 {
        difference / 2
    } else {
        0
    }
}
// The parameter list mirrors the underlying Win32 call; grouping it into a
// struct would only add indirection at every call site.
#[allow(clippy::too_many_arguments)]
unsafe fn label(
    dc: HDC,
    d: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    value: &str,
    style: Style,
    color: u32,
) {
    aligned_label(dc, d, x, y, w, h, value, style, color, 0);
}
// The parameter list mirrors the underlying Win32 call; grouping it into a
// struct would only add indirection at every call site.
#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn aligned_label(
    dc: HDC,
    d: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    value: &str,
    style: Style,
    color: u32,
    alignment: u32,
) {
    let f = font(d, style.size, style.weight, style.face);
    let old = SelectObject(dc, f);
    SetTextColor(dc, color);
    SetBkMode(dc, TRANSPARENT as i32);
    let mut bounds = rect(d, x, y, w, h);
    DrawTextW(
        dc,
        wide(value).as_ptr(),
        -1,
        &mut bounds,
        DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX | alignment,
    );
    SelectObject(dc, old);
    DeleteObject(f);
}
unsafe fn clock(dc: HDC, d: u32, t: &SYSTEMTIME, columns: Layout) {
    let f = font(d, CLOCK.size, CLOCK.weight, CLOCK.face);
    let old = SelectObject(dc, f);
    let align = SetTextAlign(dc, TA_LEFT | TA_BASELINE);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, ink());
    let value = wide(&format!("{:02}:{:02}", t.wHour, t.wMinute));
    TextOutW(
        dc,
        scale(columns.clock_x, d),
        columns.clock_baseline,
        value.as_ptr(),
        (value.len() - 1) as i32,
    );
    let small = font(d, SECONDS.size, SECONDS.weight, SECONDS.face);
    SelectObject(dc, small);
    SetTextColor(dc, muted());
    let value = wide(&format!(":{:02}", t.wSecond));
    TextOutW(
        dc,
        scale(columns.seconds_x, d),
        columns.clock_baseline,
        value.as_ptr(),
        (value.len() - 1) as i32,
    );
    SetTextAlign(dc, align);
    SelectObject(dc, old);
    DeleteObject(small);
    DeleteObject(f);
}
pub(super) fn accent(light: [u32; 3], dark: [u32; 3]) -> u32 {
    let [r, g, b] = if crate::config::theme::is_light() {
        light
    } else {
        dark
    };
    rgb(r, g, b)
}
pub(super) fn tint(accent: u32, amount: f32) -> u32 {
    let a = crate::config::theme::channels(accent);
    let b = crate::config::theme::channels(bg());
    let c = std::array::from_fn::<_, 3, _>(|i| {
        (b[i] as f32 + (a[i] as f32 - b[i] as f32) * amount).round() as u32
    });
    rgb(c[0], c[1], c[2])
}
// The parameter list mirrors the underlying draw inputs; grouping them would
// only add indirection at the call sites.
#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn draw(
    dc: HDC,
    d: u32,
    t: &SYSTEMTIME,
    calendar: &Arc<calendar::CalendarInfo>,
    weather: &weather::View,
    unread: usize,
    free: bool,
    slot: PetSlot,
) {
    let columns = layout(d, calendar, weather, unread, free, slot);
    let coral = accent([168, 79, 62], [246, 170, 144]);
    clock(dc, d, t, columns);
    let date = month_day(&calendar.date);
    let date_width = logical_width(measure(dc, d, date, DATE).cx, d);
    aligned_label(
        dc,
        d,
        columns.calendar_x + centered_offset(columns.gregorian_width, date_width),
        CALENDAR_TOP_RECT.0,
        date_width + 1,
        CALENDAR_TOP_RECT.1,
        date,
        DATE,
        ink(),
        DT_LEFT,
    );
    if !calendar.weekday.is_empty() {
        let weekday_width = logical_width(measure(dc, d, &calendar.weekday, DATE).cx, d);
        aligned_label(
            dc,
            d,
            columns.calendar_x + centered_offset(columns.gregorian_width, weekday_width),
            CALENDAR_DOWN_RECT.0,
            weekday_width + 1,
            CALENDAR_DOWN_RECT.1,
            &calendar.weekday,
            DATE,
            ink(),
            DT_LEFT,
        );
    }
    let lunar_width = if calendar.lunar.is_empty() {
        0
    } else {
        logical_width(measure(dc, d, &calendar.lunar, SECONDARY).cx, d)
    };
    if !calendar.lunar.is_empty() {
        label(
            dc,
            d,
            columns.lunar_x + centered_offset(columns.lunar_zone_width, lunar_width),
            CALENDAR_TOP_RECT.0,
            lunar_width + 1,
            CALENDAR_TOP_RECT.1,
            &calendar.lunar,
            SECONDARY,
            jade(),
        );
    }
    let parts = hint_parts(&calendar.compact_hint);
    let hint = hint_width(dc, d, &calendar.compact_hint);
    let hint_colors = [muted(), jade(), muted(), jade()];
    let mut x = columns.lunar_x + centered_offset(columns.lunar_zone_width, hint);
    for ((part, style), color) in parts.into_iter().zip(HINT_STYLES).zip(hint_colors) {
        if part.is_empty() {
            continue;
        }
        let w = logical_width(measure(dc, d, part, style).cx, d);
        label(
            dc,
            d,
            x,
            CALENDAR_DOWN_RECT.0,
            w + 1,
            CALENDAR_DOWN_RECT.1,
            part,
            style,
            color,
        );
        x += w;
    }
    if columns.weather_width > 0 {
        if let Some(icon) = weather.icon {
            crate::icons::weather_icon::draw(
                dc,
                d,
                columns.weather_x,
                crate::icons::island_icons::TOP,
                crate::icons::island_icons::SIDE,
                icon,
                weather.stale,
            );
        }
        let weather_text_width = if weather.icon.is_some() {
            columns.weather_width - crate::icons::island_icons::SIDE - ICON_TEXT_GAP
        } else {
            columns.weather_width
        };
        let weather_color = if weather.stale || weather.icon.is_none() {
            muted()
        } else {
            ink()
        };
        aligned_label(
            dc,
            d,
            columns.weather_x
                + if weather.icon.is_some() {
                    crate::icons::island_icons::SIDE + ICON_TEXT_GAP
                } else {
                    0
                },
            BOARD_ROW_RECT.0,
            weather_text_width + 1,
            BOARD_ROW_RECT.1,
            &weather.compact,
            LABEL,
            weather_color,
            DT_LEFT,
        );
    }
    let unread_color = if unread > 0 { coral } else { muted() };
    crate::icons::island_icons::draw_bell(
        dc,
        scale(columns.unread_x, d),
        scale(crate::icons::island_icons::TOP, d),
        scale(crate::icons::island_icons::SIDE, d),
        unread > 0,
    );
    let label = unread_label(unread);
    aligned_label(
        dc,
        d,
        columns.unread_x + crate::icons::island_icons::SIDE + ICON_TEXT_GAP,
        BOARD_ROW_RECT.0,
        columns.unread_width - crate::icons::island_icons::SIDE - ICON_TEXT_GAP + 1,
        BOARD_ROW_RECT.1,
        &label,
        LABEL,
        unread_color,
        DT_LEFT,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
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
            assert!(TOP == 8);
            assert!(TOP + SIDE / 2 == 16);
            assert!(TOP + SIDE <= BODY_HEIGHT);
            assert!(BOARD_ROW_RECT.0 >= 0 && BOARD_ROW_RECT.0 + BOARD_ROW_RECT.1 <= BODY_HEIGHT);
            assert!(BOARD_ROW_RECT.0 + BOARD_ROW_RECT.1 / 2 == 16);
            assert!(CALENDAR_REGION_GAP > 0);
            assert!(centered_offset(44, 28) == 8);
            assert!(centered_offset(28, 44) == 0);
            assert!(CLOCK_FALLBACK_BASELINE < BODY_HEIGHT);
            assert!(
                CALENDAR_TOP_RECT.0 >= 0
                    && CALENDAR_TOP_RECT.0 + CALENDAR_TOP_RECT.1 <= BODY_HEIGHT
            );
            assert!(CALENDAR_TOP_RECT.1 == CALENDAR_DOWN_RECT.1);
            assert!(CALENDAR_DOWN_RECT.0 + CALENDAR_DOWN_RECT.1 <= BODY_HEIGHT);
            assert!(SLOT_GAP == 6);
            assert!(SLOT_WIDTH == crate::pet::TUCK_SIDE + 2 * SLOT_GAP);
            assert!(LEFT_TUCKED == crate::pet::TUCK_X + crate::pet::TUCK_SIDE + SLOT_GAP);
            assert!(RIGHT_TUCKED == SLOT_GAP + crate::pet::TUCK_SIDE + crate::pet::TUCK_X);
            assert!(crate::pet::TUCK_X + crate::pet::TUCK_SIDE <= LEFT_TUCKED);
            assert!(crate::pet::TUCK_Y <= 0);
            assert!(crate::pet::TUCK_Y + crate::pet::TUCK_SIDE >= BODY_HEIGHT);
            assert!(LEFT_FREE < LEFT_TUCKED);
            assert!(LEFT_TUCKED - LEFT_FREE == 39);
            assert!(RIGHT_TUCKED - TRAILING == 41);
            assert!(SLOT_WIDTH - BOARD_GAP == 40);
            assert!(SLOT_WIDTH - CALENDAR_REGION_GAP == 46);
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
                let columns = layout(d, &calendar, &weather, 0, false, PetSlot::Left);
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
                clock(dc, d, &t, columns);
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
        use crate::pet::animation::{
            FrontTransition, GroundPose, RigPose, SidePose, Transition, Turn,
        };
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
                [
                    PetSlot::Left,
                    PetSlot::AfterGregorian,
                    PetSlot::AfterCalendar,
                    PetSlot::AfterClock,
                    PetSlot::AfterWeather,
                    PetSlot::Right,
                ]
                .map(|slot| {
                    let columns = layout(d, &calendar, &weather, 3, false, slot);
                    assert!(
                        columns.pet_x >= 0
                            && columns.pet_x + crate::pet::TUCK_SIDE <= columns.base_width,
                        "{d} DPI、{slot:?} 头部超出主体范围"
                    );
                    (
                        slot,
                        columns.pet_x,
                        crate::shell::silhouette::mask(
                            scale(columns.base_width, d),
                            body_height,
                            d,
                            None,
                        ),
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
                for (slot, pet_x, mask) in &masks {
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
                        "钻入头部在 {d} DPI、{slot:?}、{label} 下没有绘制内容"
                    );
                    assert_eq!(
                        worst, 0,
                        "钻入头部在 {d} DPI、{slot:?}、{label} 下超出 32 DIP 胶囊：{clipped}/{visible} 像素，最大 alpha {worst}"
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
                [
                    PetSlot::Left,
                    PetSlot::AfterGregorian,
                    PetSlot::AfterCalendar,
                    PetSlot::AfterClock,
                    PetSlot::AfterWeather,
                    PetSlot::Right,
                ]
                .map(|slot| {
                    let columns = layout(d, &calendar, &weather, 3, false, slot);
                    (
                        slot,
                        columns.pet_x,
                        crate::shell::silhouette::mask(
                            scale(columns.base_width, d),
                            body_height,
                            d,
                            None,
                        ),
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
            for (slot, pet_x, mask) in &masks {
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
                    "钻入头部与爪子在 {d} DPI、{slot:?} 下没有绘制内容"
                );
                assert!(
                    outside > 0,
                    "钻入爪子没有溢出 32 DIP 胶囊：{d} DPI、{slot:?}"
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
                            let weather_shown =
                                !weather.compact.is_empty() || weather.icon.is_some();
                            let free = layout(d, &calendar, &weather, unread, true, PetSlot::Left);
                            let placements = [
                                (
                                    None,
                                    layout(d, &calendar, &weather, unread, true, PetSlot::Left),
                                ),
                                (
                                    Some(PetSlot::Left),
                                    layout(d, &calendar, &weather, unread, false, PetSlot::Left),
                                ),
                                (
                                    Some(PetSlot::AfterGregorian),
                                    layout(
                                        d,
                                        &calendar,
                                        &weather,
                                        unread,
                                        false,
                                        PetSlot::AfterGregorian,
                                    ),
                                ),
                                (
                                    Some(PetSlot::AfterCalendar),
                                    layout(
                                        d,
                                        &calendar,
                                        &weather,
                                        unread,
                                        false,
                                        PetSlot::AfterCalendar,
                                    ),
                                ),
                                (
                                    Some(PetSlot::AfterClock),
                                    layout(
                                        d,
                                        &calendar,
                                        &weather,
                                        unread,
                                        false,
                                        PetSlot::AfterClock,
                                    ),
                                ),
                                (
                                    Some(PetSlot::AfterWeather),
                                    layout(
                                        d,
                                        &calendar,
                                        &weather,
                                        unread,
                                        false,
                                        PetSlot::AfterWeather,
                                    ),
                                ),
                                (
                                    Some(PetSlot::Right),
                                    layout(d, &calendar, &weather, unread, false, PetSlot::Right),
                                ),
                            ];
                            for (slot, columns) in placements {
                                let state = match slot {
                                    None => "自由",
                                    Some(PetSlot::Left) => "左端",
                                    Some(PetSlot::AfterGregorian) => "公历–农历",
                                    Some(PetSlot::AfterCalendar) => "日历–时钟",
                                    Some(PetSlot::AfterClock) => "时钟–状态板",
                                    Some(PetSlot::AfterWeather) => "天气–未读",
                                    Some(PetSlot::Right) => "右端",
                                };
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
                                let lunar_zone_width = lunar.max(hints);
                                let region_gap = if gregorian_width > 0 && lunar_zone_width > 0 {
                                    if slot == Some(PetSlot::AfterGregorian) {
                                        SLOT_WIDTH
                                    } else {
                                        CALENDAR_REGION_GAP
                                    }
                                } else {
                                    0
                                };
                                let calendar_content =
                                    gregorian_width + region_gap + lunar_zone_width;
                                let calendar_gap = if slot == Some(PetSlot::AfterCalendar) {
                                    SLOT_WIDTH
                                } else {
                                    BOARD_GAP
                                };
                                let expected_content =
                                    columns.clock_x - columns.calendar_x - calendar_gap;
                                assert_eq!(
                                    expected_content, calendar_content,
                                    "日历应分为公历与农历两个并排区域 ({state}, {d} DPI)"
                                );
                                let clock_gap = if slot == Some(PetSlot::AfterClock)
                                    || (slot == Some(PetSlot::AfterWeather) && !weather_shown)
                                {
                                    SLOT_WIDTH
                                } else {
                                    BOARD_GAP
                                };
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
                                        .map(|n| {
                                            measure(dc, d, &format!("{n}{n}:{n}{n}"), CLOCK).cx
                                        })
                                        .max()
                                        .unwrap(),
                                    d,
                                );
                                for hour in [0, 11, 18, 23] {
                                    for minute in [0, 11, 48, 59] {
                                        assert!(
                                            logical_width(
                                                measure(
                                                    dc,
                                                    d,
                                                    &format!("{hour:02}:{minute:02}"),
                                                    CLOCK
                                                )
                                                .cx,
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
                                    columns.seconds_x
                                        + logical_width(measure(dc, d, ":59", SECONDS).cx, d)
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
                                    let module_gap = if slot == Some(PetSlot::AfterWeather) {
                                        SLOT_WIDTH
                                    } else {
                                        MODULE_GAP
                                    };
                                    assert_eq!(
                                        columns.unread_x
                                            - columns.weather_x
                                            - columns.weather_width,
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
                                    measure(dc, d, &unread_text, LABEL).cx
                                        <= scale(unread_text_width, d),
                                    "未读文字被截断 ({state}, {d} DPI): {unread_text}"
                                );
                                let trailing = if slot == Some(PetSlot::Right) {
                                    RIGHT_TUCKED
                                } else {
                                    TRAILING
                                };
                                assert_eq!(
                                    columns.base_width,
                                    columns.unread_x + columns.unread_width + trailing,
                                    "尾部留白 ({state}, {d} DPI)"
                                );
                                assert_eq!(
                                    columns.calendar_x,
                                    if slot == Some(PetSlot::Left) {
                                        LEFT_TUCKED
                                    } else {
                                        LEFT_FREE
                                    },
                                    "左侧起点 ({state}, {d} DPI)"
                                );
                                let calendar_end = columns.clock_x - calendar_gap;
                                let clock_end = columns.weather_x - clock_gap;
                                let weather_end = columns.weather_x + columns.weather_width;
                                let unread_end = columns.unread_x + columns.unread_width;
                                let expected_pet_x = match slot {
                                    None | Some(PetSlot::Left) => crate::pet::TUCK_X,
                                    Some(PetSlot::AfterGregorian) => {
                                        columns.calendar_x + gregorian_width + SLOT_GAP
                                    }
                                    Some(PetSlot::AfterCalendar) => calendar_end + SLOT_GAP,
                                    Some(PetSlot::AfterClock) => clock_end + SLOT_GAP,
                                    Some(PetSlot::AfterWeather) if weather_shown => {
                                        weather_end + SLOT_GAP
                                    }
                                    Some(PetSlot::AfterWeather) => clock_end + SLOT_GAP,
                                    Some(PetSlot::Right) => {
                                        columns.base_width
                                            - crate::pet::TUCK_X
                                            - crate::pet::TUCK_SIDE
                                    }
                                };
                                assert_eq!(
                                    columns.pet_x, expected_pet_x,
                                    "插槽头部位置 ({state}, {d} DPI)"
                                );
                                if let Some(slot) = slot {
                                    assert!(
                                        columns.pet_x >= 0
                                            && columns.pet_x + crate::pet::TUCK_SIDE
                                                <= columns.base_width
                                    );
                                    let right_gap =
                                        columns.pet_x + crate::pet::TUCK_SIDE + SLOT_GAP;
                                    match slot {
                                        PetSlot::Left => {
                                            assert_eq!(columns.pet_x, crate::pet::TUCK_X);
                                            assert_eq!(right_gap, columns.calendar_x);
                                        }
                                        PetSlot::AfterGregorian => {
                                            assert_eq!(
                                                columns.pet_x - SLOT_GAP,
                                                columns.calendar_x + gregorian_width
                                            );
                                            assert_eq!(right_gap, columns.lunar_x);
                                        }
                                        PetSlot::AfterCalendar => {
                                            assert_eq!(columns.pet_x - SLOT_GAP, calendar_end);
                                            assert_eq!(right_gap, columns.clock_x);
                                        }
                                        PetSlot::AfterClock => {
                                            assert_eq!(columns.pet_x - SLOT_GAP, clock_end);
                                            assert_eq!(right_gap, columns.weather_x);
                                        }
                                        PetSlot::AfterWeather => {
                                            if weather_shown {
                                                assert_eq!(columns.pet_x - SLOT_GAP, weather_end);
                                            } else {
                                                assert_eq!(columns.pet_x - SLOT_GAP, clock_end);
                                            }
                                            assert_eq!(right_gap, columns.unread_x);
                                        }
                                        PetSlot::Right => {
                                            assert_eq!(columns.pet_x - SLOT_GAP, unread_end);
                                            assert_eq!(
                                                columns.pet_x
                                                    + crate::pet::TUCK_SIDE
                                                    + crate::pet::TUCK_X,
                                                columns.base_width
                                            );
                                        }
                                    }
                                    let extra = columns.base_width - free.base_width;
                                    let expected_extra = match slot {
                                        PetSlot::Left => LEFT_TUCKED - LEFT_FREE,
                                        PetSlot::AfterGregorian => SLOT_WIDTH - CALENDAR_REGION_GAP,
                                        PetSlot::AfterCalendar | PetSlot::AfterClock => {
                                            SLOT_WIDTH - BOARD_GAP
                                        }
                                        PetSlot::AfterWeather if weather_shown => {
                                            SLOT_WIDTH - MODULE_GAP
                                        }
                                        PetSlot::AfterWeather => SLOT_WIDTH - BOARD_GAP,
                                        PetSlot::Right => RIGHT_TUCKED - TRAILING,
                                    };
                                    assert_eq!(
                                        extra, expected_extra,
                                        "插槽加宽 ({state}, {d} DPI)"
                                    );
                                }
                            }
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
                    festival: None,
                    festival_hint: String::new(),
                    term_hint: String::new(),
                    compact_hint: String::new(),
                });
                let view = weather::View {
                    compact: "晴 16℃".into(),
                    ..Default::default()
                };
                let collapsed = layout(d, &empty_lunar, &view, 3, false, PetSlot::AfterGregorian);
                let after = layout(d, &empty_lunar, &view, 3, false, PetSlot::AfterCalendar);
                assert_eq!(
                    (collapsed.pet_x, collapsed.clock_x, collapsed.base_width),
                    (after.pet_x, after.clock_x, after.base_width),
                    "{d} DPI 公历–农历插槽在农历区为空时应退化为日历–时钟插槽"
                );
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
                for slot in [
                    None,
                    Some(PetSlot::Left),
                    Some(PetSlot::AfterGregorian),
                    Some(PetSlot::AfterCalendar),
                    Some(PetSlot::AfterClock),
                    Some(PetSlot::AfterWeather),
                    Some(PetSlot::Right),
                ] {
                    let (free, current) = match slot {
                        None => (true, PetSlot::Left),
                        Some(slot) => (false, slot),
                    };
                    for unread in [0usize, 3, 120] {
                        let hidden = layout(d, &calendar, &off, unread, free, current);
                        let shown = layout(d, &calendar, &on, unread, free, current);
                        assert_eq!(hidden.weather_width, 0, "{d} DPI 关闭天气不得占位");
                        assert_eq!(hidden.unread_x, hidden.weather_x);
                        let shown_gap = if slot == Some(PetSlot::AfterWeather) {
                            SLOT_WIDTH
                        } else {
                            MODULE_GAP
                        };
                        assert_eq!(
                            shown.unread_x - shown.weather_x,
                            shown.weather_width + shown_gap
                        );
                        let expected_delta = if slot == Some(PetSlot::AfterWeather) {
                            shown.weather_width + BOARD_GAP
                        } else {
                            shown.weather_width + MODULE_GAP
                        };
                        assert_eq!(
                            shown.base_width - hidden.base_width,
                            expected_delta,
                            "天气区块宽度变化 ({slot:?}, {d} DPI)"
                        );
                        let trailing = if slot == Some(PetSlot::Right) {
                            RIGHT_TUCKED
                        } else {
                            TRAILING
                        };
                        assert_eq!(
                            hidden.base_width,
                            hidden.unread_x + hidden.unread_width + trailing
                        );
                        if slot == Some(PetSlot::AfterWeather) {
                            let collapsed =
                                layout(d, &calendar, &off, unread, false, PetSlot::AfterClock);
                            assert_eq!(hidden.pet_x, collapsed.pet_x);
                            assert_eq!(hidden.base_width, collapsed.base_width);
                            assert_eq!(
                                (
                                    hidden.calendar_x,
                                    hidden.clock_x,
                                    hidden.weather_x,
                                    hidden.unread_x
                                ),
                                (
                                    collapsed.calendar_x,
                                    collapsed.clock_x,
                                    collapsed.weather_x,
                                    collapsed.unread_x
                                )
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn nearest_slot_picks_the_closest_gap_and_collapses_hidden_weather() {
        unsafe {
            let calendar = calendar::for_date(2026, 12, 16);
            let on = weather::View {
                compact: "晴 16℃".into(),
                icon: crate::icons::weather_icon::from_code(2, false),
                ..Default::default()
            };
            let off = weather::View::default();
            for d in [96, 144, 216, 288] {
                let free = layout(d, &calendar, &on, 3, true, PetSlot::Left);
                let weather_end = free.weather_x + free.weather_width;
                let head_center = crate::pet::TUCK_X + crate::pet::TUCK_SIDE / 2;
                let centers = [
                    (PetSlot::Left, head_center),
                    (
                        PetSlot::AfterGregorian,
                        free.lunar_x - CALENDAR_REGION_GAP / 2,
                    ),
                    (PetSlot::AfterCalendar, free.clock_x - BOARD_GAP / 2),
                    (PetSlot::AfterClock, free.weather_x - BOARD_GAP / 2),
                    (PetSlot::AfterWeather, weather_end + MODULE_GAP / 2),
                    (PetSlot::Right, free.base_width - head_center),
                ];
                for (expected, center) in centers {
                    for x in [center - 2, center, center + 1] {
                        assert_eq!(
                            nearest_slot(d, &calendar, &on, 3, x),
                            expected,
                            "{d} DPI 应在 x={x} 选中 {expected:?}"
                        );
                    }
                }
                assert_eq!(nearest_slot(d, &calendar, &on, 3, 0), PetSlot::Left);
                assert_eq!(
                    nearest_slot(d, &calendar, &on, 3, free.base_width + 40),
                    PetSlot::Right
                );

                let off_free = layout(d, &calendar, &off, 3, true, PetSlot::Left);
                assert_eq!(
                    nearest_slot(
                        d,
                        &calendar,
                        &off,
                        3,
                        off_free.lunar_x - CALENDAR_REGION_GAP / 2
                    ),
                    PetSlot::AfterGregorian
                );
                let off_gap = off_free.weather_x - BOARD_GAP / 2;
                assert_eq!(
                    nearest_slot(d, &calendar, &off, 3, off_gap),
                    PetSlot::AfterClock
                );
                assert_eq!(
                    nearest_slot(d, &calendar, &off, 3, off_free.unread_x + 2),
                    PetSlot::AfterClock
                );
                assert_eq!(
                    nearest_slot(d, &calendar, &off, 3, off_free.base_width - head_center),
                    PetSlot::Right
                );
                assert_eq!(nearest_slot(d, &calendar, &off, 3, 0), PetSlot::Left);
            }
        }
    }

    #[test]
    #[ignore = "renders the production information layout for visual inspection"]
    fn information_previews() {
        unsafe {
            let original = crate::config::theme::is_light();
            let mut art = crate::pet::posture::BodyArt::load().unwrap();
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
            for d in [96, 120, 144, 192] {
                let rows = 2 * 6 * 7;
                let pitch = BODY_HEIGHT + 32;
                let (w, h) = (scale(720, d), scale(12 + rows * pitch, d));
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
                        let cases = [
                            ("晴 16℃", 0, false, true, false, 3, 2, false),
                            ("晴 8℃", 0, true, true, false, 0, 0, false),
                            ("雨 -4℃", 57, false, true, false, 120, 4, true),
                            ("天气待更新", 2, false, true, true, 0, 2, false),
                            ("", 0, false, false, false, 120, 0, false),
                            ("冻毛毛雨 -12℃", 56, false, true, false, 3, 4, false),
                        ];
                        let (
                            label,
                            code,
                            night,
                            has_icon,
                            stale,
                            unread,
                            device_count,
                            constrained,
                        ) = cases[case];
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
                        for state in [
                            None,
                            Some(PetSlot::Left),
                            Some(PetSlot::AfterGregorian),
                            Some(PetSlot::AfterCalendar),
                            Some(PetSlot::AfterClock),
                            Some(PetSlot::AfterWeather),
                            Some(PetSlot::Right),
                        ] {
                            battery_badge::update(&devices[..device_count], false);
                            let free = state.is_none();
                            let slot = state.unwrap_or(PetSlot::Left);
                            let columns = layout(d, &calendar, &weather, unread, free, slot);
                            let width = columns.base_width;
                            let (bw, bh) = (scale(width, d), scale(BODY_HEIGHT, d));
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
                            let bitmap = CreateDIBSection(
                                dc,
                                &info,
                                DIB_RGB_COLORS,
                                &mut bits,
                                null_mut(),
                                0,
                            );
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
                            let t = SYSTEMTIME {
                                wHour: 18,
                                wMinute: 48,
                                wSecond: 8,
                                ..Default::default()
                            };
                            draw(dc, d, &t, &calendar, &weather, unread, free, slot);
                            GdiFlush();
                            let pixels = std::slice::from_raw_parts_mut(
                                bits as *mut u8,
                                (bw * bh * 4) as usize,
                            );
                            let mask = crate::shell::silhouette::mask(bw, bh, d, None);
                            let p = crate::shell::silhouette::padding(d);
                            let ox = scale(12, d);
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
                            if state.is_some() {
                                let size = scale(crate::pet::TUCK_SIDE, d) as usize;
                                let mut pet = vec![0; size * size * 4];
                                art.paint_head(&mut pet, size, 0, Default::default());
                                let px0 = ox + scale(columns.pet_x, d);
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
            battery_badge::update(&[], false);
            crate::config::theme::apply(if original {
                crate::config::theme::Choice::Light
            } else {
                crate::config::theme::Choice::Dark
            });
        }
    }
}
