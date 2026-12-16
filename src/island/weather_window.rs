//! 天气卡片：锚定在主岛天气区域下方的原生顶层窗口。
//!
//! 只读取 `weather::view()` 绘制当前天气与未来 7 天预报，不自行发起网络请求；
//! 定位、主题与关闭方式沿用 `notification_window` 的做法。
use super::*;

const WIDTH: i32 = 340;
/// 当前天气区高度：图标占 74..118、湿度风速一行到 110，首条预报从 126 开始。
const HEADER: i32 = 126;
const ROW: i32 = 34;
const FOOTER: i32 = 34;
const CLOSE: i32 = 30;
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
    let t = settings::clock();
    let calendar = calendar::for_date(t.wYear, t.wMonth, t.wDay);
    let unread = crate::notify::notifications::snapshot().unread;
    let columns = information::layout(
        d,
        &calendar,
        &weather::view(),
        unread,
        pet_free(),
        pet_slot(),
    );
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
    SetWindowPos(hwnd, HWND_TOPMOST, target.x, target.y, w, h, SWP_NOACTIVATE);
}

unsafe fn style(hwnd: HWND) {
    settings_window::apply_theme(hwnd);
    let preference = 2i32;
    windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
        hwnd,
        33,
        (&preference as *const i32).cast(),
        4,
    );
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

/// 卡片可见内容的签名：任一字段变化都要重绘。
fn signature(view: &weather::View) -> String {
    let mut text = format!(
        "{}|{}|{}|{}|{}|{}|{}",
        view.heading,
        view.summary,
        view.details,
        place_line(view),
        view.stale,
        view.icon.is_some(),
        view.daily.len()
    );
    for day in &view.daily {
        text.push_str(&format!(
            "|{} {} {:.1} {:.1} {} {:.1}",
            day.weekday, day.description, day.high, day.low, day.precipitation, day.wind
        ));
    }
    text
}

unsafe fn close_rect(hwnd: HWND) -> RECT {
    let d = dpi(hwnd);
    let mut area = RECT::default();
    GetClientRect(hwnd, &mut area);
    let width = area.right * 96 / d as i32;
    rect(d, width - 46, 15, CLOSE, 28)
}

unsafe fn paint(hwnd: HWND, dc: HDC) {
    let mut area = RECT::default();
    GetClientRect(hwnd, &mut area);
    let brush = CreateSolidBrush(bg());
    FillRect(dc, &area, brush);
    DeleteObject(brush);
    let d = dpi(hwnd);
    let width = area.right * 96 / d as i32;
    let view = weather::view();
    text(dc, d, 18, 15, "天气", 22, ink(), "Microsoft YaHei UI", 600);
    line(dc, d, 18, 51, width - 36, &place_line(&view), 11, muted());
    let close = close_rect(hwnd);
    rounded(
        dc,
        close,
        scale(10, d),
        information::tint(muted(), 0.1),
        information::tint(muted(), 0.1),
    );
    information::aligned_label(
        dc,
        d,
        close.left * 96 / d as i32,
        close.top * 96 / d as i32,
        CLOSE,
        28,
        "×",
        information::SECONDARY,
        muted(),
        DT_CENTER,
    );
    if let Some(icon) = view.icon {
        crate::icons::weather_icon::draw(dc, d, 18, 74, 44, icon, view.stale);
    }
    let color = if view.stale || view.icon.is_none() {
        muted()
    } else {
        ink()
    };
    // 地点已经写在上一行，这里去掉摘要开头的地名，避免同一张卡片里出现两次。
    let summary = view
        .summary
        .split_once(" · ")
        .map_or(view.summary.as_str(), |(_, rest)| rest);
    line(dc, d, 74, 72, width - 92, summary, 13, color);
    line(dc, d, 74, 94, width - 92, &view.details, 11, muted());
    if view.daily.is_empty() {
        line(dc, d, 18, HEADER + 8, width - 36, "暂无预报", 13, muted());
        return;
    }
    for (index, day) in view.daily.iter().enumerate() {
        let top = HEADER + ROW * index as i32;
        if index > 0 {
            let mut rule = rect(d, 18, top, width - 36, 1);
            rule.bottom = rule.top + scale(1, d).max(1);
            let pen = CreateSolidBrush(information::tint(muted(), 0.18));
            FillRect(dc, &rule, pen);
            DeleteObject(pen);
        }
        let weekday_color = if index == 0 { jade() } else { ink() };
        line(dc, d, 18, top + 10, 40, &day.weekday, 12, weekday_color);
        if let Some(icon) = day.icon {
            crate::icons::weather_icon::draw(dc, d, 60, top + 6, 22, icon, false);
        }
        line(dc, d, 88, top + 10, 60, &day.description, 12, ink());
        line(
            dc,
            d,
            152,
            top + 10,
            70,
            &format!("{:.0}～{:.0}℃", day.low, day.high),
            12,
            ink(),
        );
        line(
            dc,
            d,
            226,
            top + 10,
            36,
            &format!("{:.0}%", day.precipitation),
            11,
            muted(),
        );
        line(
            dc,
            d,
            266,
            top + 10,
            56,
            &format!("{:.1}m/s", day.wind),
            11,
            muted(),
        );
    }
    line(
        dc,
        d,
        18,
        HEADER + ROW * view.daily.len() as i32 + 10,
        width - 36,
        "数据来源 Open-Meteo",
        10,
        muted(),
    );
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            paint(hwnd, dc);
            EndPaint(hwnd, &ps);
            0
        }
        WM_ERASEBKGND => 1,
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
    shown: String,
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
        style(hwnd);
        Ok(Self {
            hwnd,
            owner,
            shown: String::new(),
        })
    }
    pub unsafe fn sync(&mut self) {
        if !self.visible() {
            return;
        }
        let shown = signature(&weather::view());
        if shown != self.shown {
            self.shown = shown;
            InvalidateRect(self.hwnd, null(), 0);
        }
        position(self.hwnd, self.owner);
    }
    pub unsafe fn show(&mut self) {
        self.shown = signature(&weather::view());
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
    pub unsafe fn theme(&self) {
        style(self.hwnd);
        InvalidateRect(self.hwnd, null(), 1);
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
