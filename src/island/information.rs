//! 左端小窝固定占位。日历、时钟和状态板按日期、DPI、天气、未读数及计时状态缓存。
//! 收放仅改变窗口的可见宽度，出入小窝不触发布局变化。
use super::*;
use crate::icons::time_cards::almanac;
use crate::{icons::island_icons, services::pomodoro::Phase};

const PERCH_GAP: i32 = 6;
const CALENDAR_X: i32 = pet::TUCK_X + pet::TUCK_SIDE + PERCH_GAP;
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
const TOMATO_GAP: i32 = 8;
const DIGITS_GAP: i32 = 3;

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
const COUNTDOWN: Style = Style { size: 16, ..CLOCK };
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
const TERM: Style = Style {
    weight: 600,
    ..SECONDARY
};
const HINT_STYLES: [Style; 5] = [
    TERM,
    SECONDARY,
    Style {
        weight: 700,
        ..SECONDARY
    },
    SECONDARY,
    TERM,
];

#[derive(Clone, Copy)]
struct TimerColumn {
    icon_x: i32,
    baseline: i32,
}
impl TimerColumn {
    fn digits_x(self) -> i32 {
        self.icon_x + island_icons::SIDE + DIGITS_GAP
    }
}

#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub base_width: i32,
    pub calendar_x: i32,
    gregorian_width: i32,
    lunar_zone_width: i32,
    lunar_x: i32,
    clock_x: i32,
    clock_span: i32,
    clock_baseline: i32,
    seconds_x: i32,
    countdown: Option<TimerColumn>,
    pub weather_x: i32,
    pub weather_width: i32,
    pub unread_x: i32,
    pub unread_width: i32,
    pub clipboard_x: i32,
    pub clipboard_width: i32,
}
impl Layout {
    /// 收起时只在到点提醒期间给番茄留位。时分秒不参与这个紧凑布局。
    fn compact_alarm(&self) -> Option<(i32, i32)> {
        let column = self.countdown.filter(|_| time_cards::ringing())?;
        Some((
            home::WIDTH + 2,
            self.clock_x + self.clock_span - column.icon_x,
        ))
    }
    pub(super) fn visible_width(&self, d: u32) -> i32 {
        let short = self
            .compact_alarm()
            .map_or(home::WIDTH, |(x, w)| x + w + TRAILING);
        let start = scale(short, d);
        start + ((scale(self.base_width, d) - start) as f32 * home::view().reveal).round() as i32
    }
    /// 显示、点击和浮窗定位共用一次测量。收放过程中禁止命中被裁掉的内容。
    pub(super) fn spans(&self) -> [(usize, i32, i32); 5] {
        if !home::view().expanded() {
            let (x, w) = self
                .compact_alarm()
                .filter(|_| home::view().closed())
                .unwrap_or_default();
            return [
                (OPEN_ALMANAC, 0, 0),
                (OPEN_POMODORO, x, w),
                (OPEN_WEATHER, 0, 0),
                (OPEN_NOTIFICATIONS, 0, 0),
                (OPEN_CLIPBOARD, 0, 0),
            ];
        }
        [
            (OPEN_ALMANAC, self.lunar_x, self.lunar_zone_width),
            (OPEN_POMODORO, self.clock_x, self.clock_span),
            (OPEN_WEATHER, self.weather_x, self.weather_width),
            (OPEN_NOTIFICATIONS, self.unread_x, self.unread_width),
            (OPEN_CLIPBOARD, self.clipboard_x, self.clipboard_width),
        ]
    }

    pub(super) fn alarm_target(&self, d: u32, point: POINT) -> bool {
        self.countdown.is_some_and(|col| {
            time_cards::ringing()
                && self.hit(d, point) == Some(OPEN_POMODORO)
                && (home::view().closed()
                    || point.x >= crate::shell::silhouette::padding(d) + scale(col.icon_x, d))
        })
    }
    pub(super) fn hit(&self, d: u32, point: POINT) -> Option<usize> {
        let p = crate::shell::silhouette::padding(d);
        if !(p..p + scale(BODY_HEIGHT, d)).contains(&point.y) {
            return None;
        }
        if (0..scale(home::WIDTH, d)).contains(&(point.x - p)) {
            return Some(TOGGLE_ISLAND);
        }
        self.spans().into_iter().find_map(|(id, x, w)| {
            (scale(x, d)..scale(x + w, d))
                .contains(&(point.x - p))
                .then_some(id)
        })
    }
}

pub(super) unsafe fn current(d: u32) -> Layout {
    let t = settings::clock();
    let day = calendar::for_date(t.wYear, t.wMonth, t.wDay);
    let unread = crate::notify::notifications::snapshot().unread;
    layout(d, &day, &weather::view(), unread)
}

struct CachedLayout {
    dpi: u32,
    day: Arc<calendar::CalendarInfo>,
    weather: String,
    icon: bool,
    unread: usize,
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
unsafe fn digit_baseline(dc: HDC, d: u32, style: Style) -> i32 {
    let f = font(d, style.size, style.weight, style.face);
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
        let offset = (CLOCK_FALLBACK_BASELINE - BODY_HEIGHT / 2) * style.size / CLOCK.size;
        scale(BODY_HEIGHT / 2 + offset, d)
    }
}
fn logical_width(pixels: i32, d: u32) -> i32 {
    (pixels * 96 + d as i32 - 1) / d as i32
}
unsafe fn text_width(dc: HDC, d: u32, value: &str, style: Style) -> i32 {
    logical_width(measure(dc, d, value, style).cx, d)
}
fn hint_parts(value: &str) -> [&str; 5] {
    if let Some((current, rest)) = value.split_once('→') {
        if let Some((days, next)) = rest.split_once('→') {
            return [current, "→", days, "→", next];
        }
    }
    if let Some(name) = value.strip_prefix("当天是") {
        if let Some((festival, term)) = name.split_once(" · ") {
            ["", "当天是", festival, " · ", term]
        } else {
            ["", "当天是", name, "", ""]
        }
    } else {
        ["", value, "", "", ""]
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
/// 主时钟与倒计时都按最宽数字预留整列，数字走动时不改变岛宽。
unsafe fn mm_ss_width(dc: HDC, d: u32, style: Style) -> i32 {
    (0..=9)
        .map(|n| text_width(dc, d, &format!("{n}{n}:{n}{n}"), style))
        .max()
        .unwrap()
}
pub(super) unsafe fn layout(
    d: u32,
    calendar: &Arc<calendar::CalendarInfo>,
    weather: &weather::View,
    unread: usize,
) -> Layout {
    let show_timer = time_cards::countdown().is_some();
    CACHE.with(|cache| {
        if let Some(cached) = &*cache.borrow() {
            if cached.dpi == d
                && Arc::ptr_eq(&cached.day, calendar)
                && cached.weather == weather.compact
                && cached.icon == weather.icon.is_some()
                && cached.unread == unread
                && cached.layout.countdown.is_some() == show_timer
            {
                return cached.layout;
            }
        }
        let dc = GetDC(null_mut());
        let clock_baseline = digit_baseline(dc, d, CLOCK);
        let clock_width = mm_ss_width(dc, d, CLOCK);
        let seconds_width = (0..10)
            .map(|n| measure(dc, d, &format!(":{n}{n}"), SECONDS).cx)
            .max()
            .unwrap();
        let seconds_width = logical_width(seconds_width, d);
        let weekday_width = text_width(dc, d, &calendar.weekday, DATE);
        let wall_clock_span = clock_width + CLOCK_SECONDS_GAP + seconds_width;
        let timer = show_timer.then(|| {
            (
                mm_ss_width(dc, d, COUNTDOWN),
                digit_baseline(dc, d, COUNTDOWN),
            )
        });
        let clock_span = wall_clock_span
            + timer.map_or(0, |(width, _)| {
                TOMATO_GAP + island_icons::SIDE + DIGITS_GAP + width
            });
        let date_width = text_width(dc, d, month_day(&calendar.date), DATE);
        let gregorian_width = date_width.max(weekday_width);
        let lunar_width = if calendar.lunar.is_empty() {
            0
        } else {
            text_width(dc, d, &calendar.lunar, SECONDARY)
        };
        let hint_width = hint_width(dc, d, &calendar.compact_hint);
        let emblem_width = if calendar.emblem().is_some() {
            island_icons::SIDE + ICON_TEXT_GAP
        } else {
            0
        };
        let lunar_zone_width = lunar_width.max(hint_width) + emblem_width;
        let calendar_split = gregorian_width > 0 && lunar_zone_width > 0;
        let region_gap = if calendar_split {
            CALENDAR_REGION_GAP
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
        let clipboard_width = crate::icons::island_icons::SIDE;
        ReleaseDC(null_mut(), dc);
        let calendar_x = CALENDAR_X;
        let lunar_x = calendar_x + gregorian_width + region_gap;
        let calendar_end = calendar_x + calendar_content;
        let clock_x = calendar_end + BOARD_GAP;
        let clock_end = clock_x + clock_span;
        let board_x = clock_end + BOARD_GAP;
        let weather_x = board_x;
        let module_gap = if weather_width == 0 { 0 } else { MODULE_GAP };
        let unread_x = weather_x + weather_width + module_gap;
        let clipboard_x = unread_x + unread_width + MODULE_GAP;
        let board_width = weather_width + module_gap + unread_width + MODULE_GAP + clipboard_width;
        let base_width = board_x + board_width + TRAILING;
        let layout = Layout {
            base_width,
            calendar_x,
            gregorian_width,
            lunar_zone_width,
            lunar_x,
            clock_x,
            clock_span,
            clock_baseline,
            seconds_x: clock_x + clock_width + CLOCK_SECONDS_GAP,
            countdown: timer.map(|(_, baseline)| TimerColumn {
                icon_x: clock_x + wall_clock_span + TOMATO_GAP,
                baseline,
            }),
            weather_x,
            weather_width,
            unread_x,
            unread_width,
            clipboard_x,
            clipboard_width,
        };
        *cache.borrow_mut() = Some(CachedLayout {
            dpi: d,
            day: Arc::clone(calendar),
            weather: weather.compact.clone(),
            icon: weather.icon.is_some(),
            unread,
            layout,
        });
        layout
    })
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
fn phase_color(phase: Phase) -> u32 {
    match phase {
        Phase::Focus => accent([181, 53, 42], [255, 136, 115]),
        Phase::Short => accent([13, 114, 81], [102, 222, 173]),
        Phase::Long => accent([45, 92, 175], [139, 185, 255]),
    }
}

unsafe fn clock(dc: HDC, d: u32, t: &SYSTEMTIME, columns: Layout, icon_seconds: f32) {
    let compact = home::view().closed();
    let reading = columns.countdown.zip(time_cards::countdown());
    let align = SetTextAlign(dc, TA_LEFT | TA_BASELINE);
    SetBkMode(dc, TRANSPARENT as i32);
    let draw_digits = |x, baseline, style: Style, color, value: String| {
        let f = font(d, style.size, style.weight, style.face);
        let old = SelectObject(dc, f);
        SetTextColor(dc, color);
        let value = wide(&value);
        TextOutW(
            dc,
            scale(x, d),
            baseline,
            value.as_ptr(),
            (value.len() - 1) as i32,
        );
        SelectObject(dc, old);
        DeleteObject(f);
    };
    if !compact {
        draw_digits(
            columns.clock_x,
            columns.clock_baseline,
            CLOCK,
            ink(),
            format!("{:02}:{:02}", t.wHour, t.wMinute),
        );
        draw_digits(
            columns.seconds_x,
            columns.clock_baseline,
            SECONDS,
            muted(),
            format!(":{:02}", t.wSecond),
        );
    }
    if let Some((mut column, r)) = reading {
        if compact {
            column.icon_x = home::WIDTH + 2;
        }
        let offset = crate::icons::time_cards::draw_countdown(
            dc,
            scale(column.icon_x, d),
            scale(island_icons::TOP, d),
            scale(island_icons::SIDE, d),
            (r.running || r.ringing).then_some(icon_seconds),
            r.ringing,
        );
        draw_digits(
            column.digits_x(),
            column.baseline + offset,
            COUNTDOWN,
            phase_color(r.phase),
            time_cards::digits(r.seconds),
        );
    }
    SetTextAlign(dc, align);
}
pub(super) fn accent(light: [u32; 3], dark: [u32; 3]) -> u32 {
    let [r, g, b] = if crate::config::theme::is_light() {
        light
    } else {
        dark
    };
    rgb(r, g, b)
}
/// 主岛上的静态排版和活动层共用同一套裁切和横向位移。
pub(super) struct Board<'a> {
    pub d: u32,
    pub calendar: &'a Arc<calendar::CalendarInfo>,
    pub weather: &'a weather::View,
    pub unread: usize,
    pub clipboard_active: bool,
}
impl Board<'_> {
    unsafe fn projected(&self, dc: HDC, render: impl FnOnce(Layout)) {
        let state = home::view();
        if state.closed() && !time_cards::ringing() {
            return;
        }
        let columns = layout(self.d, self.calendar, self.weather, self.unread);
        let d = self.d;
        let saved = if state.moving() {
            // 只平移信息层，让内容从门洞背后滑出。窗框和门帘保持原尺寸。
            let saved = SaveDC(dc);
            let w = columns.visible_width(d);
            IntersectClipRect(
                dc,
                scale(home::WIDTH, d),
                0,
                (w - scale(6, d)).max(scale(home::WIDTH, d)),
                scale(BODY_HEIGHT, d),
            );
            OffsetViewportOrgEx(dc, w - scale(columns.base_width, d), 0, null_mut());
            saved
        } else {
            0
        };
        render(columns);
        if saved != 0 {
            RestoreDC(dc, saved);
        }
    }
    pub(super) unsafe fn still(&self, dc: HDC) {
        if home::view().closed() {
            return;
        }
        let Self {
            d,
            calendar,
            weather,
            unread,
            clipboard_active,
        } = *self;
        self.projected(dc, |columns| {
            let coral = accent([168, 79, 62], [246, 170, 144]);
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
            let light = crate::config::theme::is_light();
            let text = if light { ink() } else { rgb(255, 255, 255) };
            let left = if let Some(name) = calendar.emblem() {
                almanac::draw(
                    dc,
                    scale(columns.lunar_x, d),
                    scale(island_icons::TOP, d),
                    scale(island_icons::SIDE, d),
                    name,
                    light,
                );
                island_icons::SIDE + ICON_TEXT_GAP
            } else {
                0
            };
            let lunar_x = columns.lunar_x + left;
            let zone = columns.lunar_zone_width - left;
            let lunar_width = if calendar.lunar.is_empty() {
                0
            } else {
                logical_width(measure(dc, d, &calendar.lunar, SECONDARY).cx, d)
            };
            if !calendar.lunar.is_empty() {
                label(
                    dc,
                    d,
                    lunar_x + centered_offset(zone, lunar_width),
                    CALENDAR_TOP_RECT.0,
                    lunar_width + 1,
                    CALENDAR_TOP_RECT.1,
                    &calendar.lunar,
                    SECONDARY,
                    text,
                );
            }
            let parts = hint_parts(&calendar.compact_hint);
            let hint = hint_width(dc, d, &calendar.compact_hint);
            let mut x = lunar_x + centered_offset(zone, hint);
            for (part, style) in parts.into_iter().zip(HINT_STYLES) {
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
                    almanac::name_color(part, light).unwrap_or(text),
                );
                x += w;
            }
            if columns.weather_width > 0 {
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
            crate::icons::island_icons::draw_clipboard(
                dc,
                scale(columns.clipboard_x, d),
                scale(crate::icons::island_icons::TOP, d),
                scale(columns.clipboard_width, d),
                clipboard_active,
            );
        });
    }
    pub(super) unsafe fn animate(&self, dc: HDC, t: &SYSTEMTIME, icon_seconds: f32) {
        let Self {
            d, weather, unread, ..
        } = *self;
        let state = home::view();
        draw_perch(dc, d, state.curtain, icon_seconds);
        self.projected(dc, |columns| {
            clock(dc, d, t, columns, icon_seconds);
            if state.closed() {
                return;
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
                        icon_seconds,
                    );
                }
            }
            crate::icons::island_icons::draw_megaphone(
                dc,
                scale(columns.unread_x, d),
                scale(crate::icons::island_icons::TOP, d),
                scale(crate::icons::island_icons::SIDE, d),
                unread > 0,
                icon_seconds,
            );
        });
    }
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn draw(
    dc: HDC,
    d: u32,
    t: &SYSTEMTIME,
    calendar: &Arc<calendar::CalendarInfo>,
    weather: &weather::View,
    unread: usize,
    icon_seconds: f32,
    clipboard_active: bool,
) {
    let board = Board {
        d,
        calendar,
        weather,
        unread,
        clipboard_active,
    };
    board.still(dc);
    board.animate(dc, t, icon_seconds);
}

#[cfg(test)]
mod countdown_tests;
#[cfg(test)]
mod tests;
