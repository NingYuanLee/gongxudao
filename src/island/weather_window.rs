//! 天气卡片：锚定在主岛天气区域下方的原生顶层窗口。
//!
//! 只读取 `weather::view()` 绘制当前天气与未来 7 天预报，不自行发起网络请求；
//! 定位、主题与关闭方式沿用 `notification_window` 的做法。
use super::*;
use crate::icons::panels::{draw, Glyph};
use panel::{accent, divider, label, primary, secondary, solid, surface, tone, well};

const WIDTH: i32 = 340;
/// 预报第一行、行距和来源行。完整七天仍为 340 × 398 DIP。
const HEADER: i32 = 144;
const ROW: i32 = 31;
const FOOTER: i32 = 37;
const CURRENT_X: i32 = 148;
const GAP: i32 = 8;

fn height(days: usize) -> i32 {
    HEADER + ROW * days as i32 + FOOTER
}

/// 卡片左上角的屏幕坐标：优先放在天气区域正下方，放不下时翻到主岛上方。
unsafe fn anchor(owner: HWND, w: i32, h: i32) -> POINT {
    let d = dpi(owner);
    let work = crate::island::dock::work_area(owner);
    let mut bounds = RECT::default();
    GetWindowRect(owner, &mut bounds);
    let body = crate::shell::silhouette::body_rect(bounds, d);
    let columns = information::current(d);
    let x = body.left + scale(columns.weather_x, d);
    let below = body.bottom + scale(GAP, d);
    let y = if below + h <= work.bottom {
        below
    } else {
        (body.top - h - scale(GAP, d)).max(work.top)
    };
    POINT {
        x: x.clamp(work.left, (work.right - w).max(work.left)),
        y: y.clamp(work.top, (work.bottom - h).max(work.top)),
    }
}

unsafe fn position(hwnd: HWND, owner: HWND) {
    let d = dpi(owner);
    let work = crate::island::dock::work_area(owner);
    let w = scale(WIDTH, d).min(work.right - work.left);
    let h = scale(height(weather::view().daily.len().max(1)), d).min(work.bottom - work.top);
    let target = anchor(owner, w, h);
    panel::place(hwnd, target, w, h);
}

/// 定位地点一行：城市名与两位小数经纬度；都没有时退回「设备所在地」。
fn place_line(view: &weather::View) -> String {
    let coordinates = view
        .coordinates
        .map(|(latitude, longitude)| format!("{latitude:.2}, {longitude:.2}"));
    match (&view.place, coordinates) {
        (Some(place), Some(coordinates)) => format!("{place} · {coordinates}"),
        (Some(place), None) => place.clone(),
        (None, Some(coordinates)) => coordinates,
        (None, None) => "设备所在地".into(),
    }
}

unsafe fn close_rect(hwnd: HWND) -> RECT {
    let d = dpi(hwnd);
    let mut area = RECT::default();
    GetClientRect(hwnd, &mut area);
    rect(d, area.right * 96 / d as i32 - 43, 9, 30, 28)
}

fn sky(view: &weather::View) -> u32 {
    use crate::icons::weather_icon::Kind;
    match view.icon {
        _ if view.stale || view.icon.is_none() => panel::canvas(),
        Some(i) if i.night => tone(0xe6e7fb, 0x222640),
        Some(i) if matches!(i.kind, Kind::Clear | Kind::Partial) => tone(0xdcefff, 0x172e49),
        _ => tone(0xe5edf4, 0x24313e),
    }
}

fn icon_rect(d: u32, index: Option<usize>) -> RECT {
    let (x, y, size) = match index {
        None => (CURRENT_X, 40, 44),
        Some(i) => (53, HEADER + ROW * i as i32 + 4, 22),
    };
    let (left, top, s) = (scale(x, d), scale(y, d), scale(size, d));
    RECT {
        left,
        top,
        right: left + s,
        bottom: top + s,
    }
}

/// 只有当天气图标以外没有任何无效像素时才走快速路径。窗口被遮挡后露出的一小块正文也会补画。
unsafe fn only_icons(dc: HDC, d: u32, v: &weather::View, dirty: RECT) -> bool {
    if dirty.left < scale(53, d) || dirty.right > scale(CURRENT_X + 45, d) {
        return false;
    }
    let saved = SaveDC(dc);
    if saved == 0 {
        return false;
    }
    let exclude = |index| {
        let r = icon_rect(d, index);
        ExcludeClipRect(dc, r.left, r.top, r.right, r.bottom)
    };
    if v.icon.is_some() && v.current.is_some() {
        exclude(None);
    }
    for (i, day) in v.daily.iter().enumerate() {
        if day.icon.is_some() {
            exclude(Some(i));
        }
    }
    let empty = GetClipBox(dc, &mut RECT::default()) == NULLREGION;
    RestoreDC(dc, saved);
    empty
}

unsafe fn icons(dc: HDC, d: u32, v: &weather::View) {
    let time = crate::icons::seconds_now();
    if let Some(icon) = v.icon.filter(|_| v.current.is_some()) {
        crate::icons::weather_icon::draw_on(dc, d, CURRENT_X, 40, 44, icon, v.stale, time, sky(v));
    }
    // 同相位、同尺寸的同类天气只绘制一次，复制到本周相同行；不保留上一帧。
    let side = scale(22, d);
    let tint = crate::config::theme::channels(surface());
    for (i, day) in v.daily.iter().enumerate() {
        let Some(icon) = day.icon else { continue };
        if v.daily[..i].iter().any(|other| other.icon == Some(icon)) {
            continue;
        }
        let pixels = crate::icons::weather_icon::render_on(
            side as usize,
            icon,
            v.stale,
            crate::config::theme::is_light(),
            time,
            tint,
        );
        for (row, _) in v
            .daily
            .iter()
            .enumerate()
            .skip(i)
            .filter(|(_, other)| other.icon == day.icon)
        {
            let r = icon_rect(d, Some(row));
            crate::icons::island_icons::blit(dc, r.left, r.top, side, &pixels);
        }
    }
}

/// 预报表在同一周内共用高低温刻度。温度相同也保留一枚短圆点。
fn temperature_span(day: &weather::Day, lo: f64, hi: f64) -> (i32, i32) {
    let range = (hi - lo).max(1.);
    let pos = |t: f64| (((t - lo) / range).clamp(0., 1.) * 27.).round() as i32;
    (pos(day.low), (pos(day.high) - pos(day.low) + 3).max(3))
}

unsafe fn forecast(dc: HDC, d: u32, w: i32, v: &weather::View) {
    let count = v.daily.len();
    let bottom = HEADER + ROW * count.max(1) as i32;
    let card = rect(d, 10, 114, w - 20, bottom + 5 - 114);
    rounded(dc, card, scale(27, d), surface(), surface());
    let head = |x, width, name, align| {
        label(
            dc,
            d,
            rect(d, x, 117, width, 25),
            name,
            (11, 500, secondary()),
            align,
        )
    };
    head(
        22,
        97,
        if count == 7 {
            "7 日预报"
        } else {
            "逐日预报"
        },
        DT_LEFT,
    );
    if count == 0 {
        label(
            dc,
            d,
            rect(d, 22, HEADER, w - 44, ROW),
            "暂无预报",
            (13, 400, secondary()),
            DT_CENTER,
        );
    } else {
        head(125, 91, "低温  ℃  高温", DT_CENTER);
        head(218, 41, "降水", DT_RIGHT);
        head(260, w - 282, "风速 m/s", DT_RIGHT);
    }
    let lo = v
        .daily
        .iter()
        .map(|day| day.low)
        .fold(f64::INFINITY, f64::min);
    let hi = v
        .daily
        .iter()
        .map(|day| day.high)
        .fold(f64::NEG_INFINITY, f64::max);
    for (i, day) in v.daily.iter().enumerate() {
        let y = HEADER + ROW * i as i32;
        divider(dc, d, 22, y, w - 44);
        let cell = |x, width, value: &str, weight, color, align| {
            label(
                dc,
                d,
                rect(d, x, y, width, ROW),
                value,
                (12, weight, color),
                align,
            )
        };
        cell(
            22,
            30,
            &day.weekday,
            if i == 0 { 600 } else { 400 },
            if i == 0 { accent() } else { primary() },
            DT_LEFT,
        );
        cell(79, 50, &day.description, 400, primary(), DT_LEFT);
        cell(
            125,
            26,
            &format!("{:.0}", day.low),
            400,
            secondary(),
            DT_RIGHT,
        );
        let (start, width) = temperature_span(day, lo, hi);
        let bar = |offset, length, color| {
            rounded(
                dc,
                rect(d, 156 + offset, y + 14, length, 4),
                scale(4, d),
                color,
                color,
            )
        };
        bar(0, 30, well());
        bar(
            start,
            width,
            if day.high <= 0. {
                tone(0x5299d7, 0x81b9ff)
            } else if day.high >= 25. {
                tone(0xf69d3c, 0xffb550)
            } else {
                tone(0x41b7ae, 0x58c7bb)
            },
        );
        cell(
            191,
            27,
            &format!("{:.0}", day.high),
            600,
            primary(),
            DT_LEFT,
        );
        cell(
            216,
            43,
            &format!("{}%", day.precipitation),
            400,
            if day.precipitation > 0 {
                accent()
            } else {
                secondary()
            },
            DT_RIGHT,
        );
        cell(
            260,
            w - 282,
            &format!("{:.1}", day.wind),
            400,
            secondary(),
            DT_RIGHT,
        );
    }
    let status = v
        .heading
        .split_once(" · ")
        .map_or(v.heading.as_str(), |(_, s)| s);
    label(
        dc,
        d,
        rect(d, 17, bottom + 6, w - 137, 26),
        status,
        (
            11,
            400,
            if v.stale {
                panel::danger()
            } else {
                secondary()
            },
        ),
        DT_LEFT,
    );
    label(
        dc,
        d,
        rect(d, w - 118, bottom + 6, 100, 26),
        "Open-Meteo",
        (11, 400, secondary()),
        DT_RIGHT,
    );
}

unsafe fn paint(hwnd: HWND, dc: HDC, dirty: RECT) {
    let d = dpi(hwnd);
    let v = weather::view();
    if only_icons(dc, d, &v, dirty) {
        icons(dc, d, &v);
        return;
    }
    let mut area = RECT::default();
    GetClientRect(hwnd, &mut area);
    let w = area.right * 96 / d as i32;
    let background = sky(&v);
    let close = close_rect(hwnd);
    let draw_close =
        |target| panel::close(target, d, close, background, panel::hot(hwnd) != 0, false);
    if dirty.left >= close.left
        && dirty.right <= close.right
        && dirty.top >= close.top
        && dirty.bottom <= close.bottom
    {
        panel::buffer(dc, dirty, draw_close);
        return;
    }
    panel::buffer(dc, dirty, |dc| {
        solid(dc, area, background);
        let position = place_line(&v);
        let (city, coords) = position.rsplit_once(" · ").unwrap_or((&position, ""));
        let city_width = if coords.is_empty() {
            w - 86
        } else {
            ((city.chars().count() as i32) * 19 + 3).min(w - 188)
        };
        draw(
            dc,
            scale(16, d),
            scale(16, d),
            scale(15, d),
            Glyph::Pin,
            background,
            Some(accent()),
        );
        label(
            dc,
            d,
            rect(d, 35, 8, city_width, 30),
            city,
            (17, 600, primary()),
            DT_LEFT,
        );
        label(
            dc,
            d,
            rect(d, 40 + city_width, 11, w - city_width - 88, 27),
            coords,
            (11, 400, secondary()),
            DT_LEFT,
        );
        draw_close(dc);
        if let Some(c) = v.current {
            let color = if v.stale { secondary() } else { primary() };
            label(
                dc,
                d,
                rect(d, 17, 32, 130, 54),
                &format!("{:.1}°", c.temperature),
                (37, 400, color),
                DT_LEFT,
            );
            label(
                dc,
                d,
                rect(d, 201, 39, w - 216, 23),
                c.description,
                (15, 600, color),
                DT_LEFT,
            );
            label(
                dc,
                d,
                rect(d, 201, 62, w - 216, 20),
                &format!("体感 {:.1}℃", c.feels),
                (12, 400, secondary()),
                DT_LEFT,
            );
            if v.stale {
                label(
                    dc,
                    d,
                    rect(d, 18, 85, w - 36, 23),
                    &format!("天气待更新  {}", v.details),
                    (12, 500, panel::danger()),
                    DT_LEFT,
                );
            } else {
                let mut stats = format!("湿度 {:.0}%    风速 {:.1} m/s", c.humidity, c.wind);
                if let Some(today) = v.daily.first() {
                    stats.push_str(&format!(
                        "    最高 {:.0}°  最低 {:.0}°",
                        today.high, today.low
                    ));
                }
                label(
                    dc,
                    d,
                    rect(d, 18, 85, w - 36, 23),
                    &stats,
                    (12, 400, primary()),
                    DT_LEFT,
                );
            }
        } else {
            label(
                dc,
                d,
                rect(d, 18, 44, w - 36, 26),
                &v.summary,
                (13, 600, primary()),
                DT_LEFT,
            );
            if v.details != v.summary {
                label(
                    dc,
                    d,
                    rect(d, 18, 73, w - 36, 24),
                    &v.details,
                    (12, 400, secondary()),
                    DT_LEFT,
                );
            }
        }
        forecast(dc, d, w, &v);
        icons(dc, d, &v);
    });
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            paint(hwnd, dc, ps.rcPaint);
            EndPaint(hwnd, &ps);
            0
        }
        WM_ERASEBKGND => 1,
        WM_MOUSEMOVE | panel::LEAVE => {
            let r = close_rect(hwnd);
            let hover = msg == WM_MOUSEMOVE && PtInRect(&r, pointer_point(lp)) != 0;
            if panel::update_hot(hwnd, hover as usize) {
                InvalidateRect(hwnd, &r, 0);
            }
            if hover {
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = (lp as u16) as i16 as i32;
            let y = ((lp as usize >> 16) as u16) as i16 as i32;
            let close = close_rect(hwnd);
            if x >= close.left && x < close.right && y >= close.top && y < close.bottom {
                ShowWindow(hwnd, SW_HIDE);
            }
            0
        }
        WM_CLOSE => {
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

pub struct Window {
    pub hwnd: HWND,
    owner: HWND,
    shown: std::sync::Weak<weather::View>,
}
impl Window {
    pub unsafe fn new(owner: HWND) -> Result<Self, String> {
        let class = wide("GongxudaoWeatherCard");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            class.as_ptr(),
            wide("共序岛 · 天气").as_ptr(),
            WS_POPUP | WS_BORDER | WS_CLIPCHILDREN,
            0,
            0,
            WIDTH,
            height(7),
            owner,
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        panel::style(hwnd);
        Ok(Self {
            hwnd,
            owner,
            shown: std::sync::Weak::new(),
        })
    }
    pub unsafe fn sync(&mut self) {
        if !self.visible() {
            return;
        }
        let shown = weather::view();
        if self.shown.as_ptr() != Arc::as_ptr(&shown) {
            self.shown = Arc::downgrade(&shown);
            InvalidateRect(self.hwnd, null(), 0);
        }
        position(self.hwnd, self.owner);
    }
    pub unsafe fn show(&mut self) {
        self.shown = Arc::downgrade(&weather::view());
        panel::update_hot(self.hwnd, 0);
        position(self.hwnd, self.owner);
        ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        if IsWindowVisible(self.hwnd) == 0 {
            ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
        InvalidateRect(self.hwnd, null(), 0);
    }
    pub unsafe fn hide(&self) {
        ShowWindow(self.hwnd, SW_HIDE);
    }
    pub unsafe fn visible(&self) -> bool {
        IsWindowVisible(self.hwnd) != 0
    }
    /// 卡片可见时只让当前天气与各预报图标矩形失效，文字区域不重绘。
    pub unsafe fn animate(&self) {
        if !self.visible() {
            return;
        }
        let d = dpi(self.hwnd);
        let v = weather::view();
        if v.icon.is_some() && v.current.is_some() {
            InvalidateRect(self.hwnd, &icon_rect(d, None), 0);
        }
        for (i, day) in v.daily.iter().enumerate() {
            if day.icon.is_some() {
                InvalidateRect(self.hwnd, &icon_rect(d, Some(i)), 0);
            }
        }
    }
    pub unsafe fn theme(&self) {
        panel::style(self.hwnd);
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(self.hwnd) != 0 {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn place_line_prefers_city_then_coordinates() {
        let mut view = weather::View::default();
        assert_eq!(place_line(&view), "设备所在地");
        view.coordinates = Some((39.90, 116.41));
        assert_eq!(place_line(&view), "39.90, 116.41");
        view.place = Some("北京市".into());
        assert_eq!(place_line(&view), "北京市 · 39.90, 116.41");
    }

    #[test]
    fn card_height_grows_with_the_forecast_length() {
        assert_eq!(height(0), HEADER + FOOTER);
        assert_eq!(height(7), HEADER + ROW * 7 + FOOTER);
    }
}
