//! 设置窗口：分页导航与各页控件的创建、布局与消息处理。
use super::*;

const PAGE_PROP: &str = "GongxudaoSettingsPage";
const OWNER_PROP: &str = "GongxudaoSettingsOwner";
const FONT_PROP: &str = "GongxudaoSettingsFont";
const DPI_PROP: &str = "GongxudaoSettingsDpi";
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Theme,
    Animation,
    Clock,
    Weather,
    Bluetooth,
    Assistant,
    Notifications,
}
impl Page {
    fn from_index(i: usize) -> Self {
        match i {
            1 => Self::Theme,
            2 => Self::Animation,
            3 => Self::Clock,
            4 => Self::Weather,
            5 => Self::Bluetooth,
            6 => Self::Assistant,
            7 => Self::Notifications,
            _ => Self::General,
        }
    }
}
const TITLES: [&str; 8] = [
    "常规",
    "主题设置",
    "动画与互动",
    "时钟与日历",
    "天气与定位",
    "蓝牙设备",
    "屏幕助手",
    "消息通知",
];
const NOTES: [&str; 8] = [
    "移动、停靠与主岛操作",
    "选择奶油白或现有暗色，也可跟随 Windows 亮暗模式",
    "统一控制角色动画节奏，修改后立即生效",
    "时钟、农历、传统节日与二十四节气",
    "通过 Windows 设备定位获取当地天气",
    "查看当前已连接设备的系统电量",
    "向 Codex 提问当前屏幕上的内容",
    "按来源接收消息，交给序仔提醒并同步消息列表",
];
pub(super) const PAGE_COUNT: usize = TITLES.len();
/// 设置页的全部控件：固定控件，加上每个消息来源的授权开关与状态行。
fn control_ids() -> Vec<usize> {
    let mut ids = vec![
        QUESTION,
        CODEX,
        STATUS,
        OUTPUT,
        SPEED,
        TIME_ZONE,
        THEME,
        SETTINGS_STATUS,
        WEATHER_REFRESH,
        LOCATION_SETTINGS,
        WEATHER_OFF,
        WEATHER_SOURCE,
        BT_REFRESH,
        BT_SETTINGS,
        BT_LIST,
        BT_STATUS,
        RESET_HOME,
        NOTIFICATION_MODE,
        FOLLOW_MODE,
        MODE_STATUS,
        TEST_NOTIFICATION,
        SYSTEM_NOTICE_SETTINGS,
    ];
    for index in 0..sources::SOURCES.len() {
        ids.push(source_toggle_id(index));
        ids.push(source_status_id(index));
    }
    ids
}
pub(super) unsafe fn page(hwnd: HWND) -> Page {
    Page::from_index((GetPropW(hwnd, wide(PAGE_PROP).as_ptr()) as usize).saturating_sub(1))
}
unsafe fn select(hwnd: HWND, selected: Page) {
    let previous = page(hwnd);
    SetPropW(
        hwnd,
        wide(PAGE_PROP).as_ptr(),
        (selected as usize + 1) as HANDLE,
    );
    layout(hwnd);
    // 只有选中状态改变的两个导航项需要重画，其余控件保持原样。
    if previous != selected {
        for target in [previous, selected] {
            let nav = GetDlgItem(hwnd, (NAV_FIRST + target as usize) as i32);
            if !nav.is_null() {
                InvalidateRect(nav, null(), 0);
            }
        }
    }
    // 一次同步重绘：父窗口与子控件在同一帧里画完，切换时不会出现逐个重画的闪烁。
    RedrawWindow(
        hwnd,
        null(),
        null_mut(),
        RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW,
    );
}

fn control_page(id: usize) -> Option<Page> {
    if source_control(id).is_some() {
        return Some(Page::Notifications);
    }
    match id {
        RESET_HOME => Some(Page::General),
        SPEED | NOTIFICATION_MODE | FOLLOW_MODE | MODE_STATUS | TEST_NOTIFICATION => {
            Some(Page::Animation)
        }
        TIME_ZONE => Some(Page::Clock),
        THEME => Some(Page::Theme),
        SYSTEM_NOTICE_SETTINGS => Some(Page::Notifications),
        WEATHER_REFRESH | LOCATION_SETTINGS | WEATHER_OFF | WEATHER_SOURCE => Some(Page::Weather),
        BT_REFRESH | BT_SETTINGS | BT_LIST | BT_STATUS => Some(Page::Bluetooth),
        QUESTION | CODEX | STATUS | OUTPUT => Some(Page::Assistant),
        _ => None,
    }
}
unsafe fn layout(hwnd: HWND) {
    let d = dpi(hwnd);
    let mut bounds = RECT::default();
    GetClientRect(hwnd, &mut bounds);
    if bounds.right == 0 || bounds.bottom == 0 {
        return;
    }
    let (w, h) = (bounds.right * 96 / d as i32, bounds.bottom * 96 / d as i32);
    let content = (w - 256).max(300);
    // 字体按 DPI 缓存：换页时不重建也不重设，否则每个控件都会被无谓地重绘。
    let old = GetPropW(hwnd, wide(FONT_PROP).as_ptr()) as HFONT;
    let cached_dpi = GetPropW(hwnd, wide(DPI_PROP).as_ptr()) as u32;
    let font_changed = old.is_null() || cached_dpi != d;
    let f = if font_changed {
        font(d, 14, 400, "Microsoft YaHei UI")
    } else {
        old
    };
    SetPropW(hwnd, wide(FONT_PROP).as_ptr(), f);
    SetPropW(hwnd, wide(DPI_PROP).as_ptr(), d as HANDLE);
    for index in 0..PAGE_COUNT {
        let child = GetDlgItem(hwnd, (NAV_FIRST + index) as i32);
        if !child.is_null() {
            SetWindowPos(
                child,
                null_mut(),
                scale(16, d),
                scale(24 + index as i32 * 52, d),
                scale(164, d),
                scale(44, d),
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            if font_changed {
                SendMessageW(child, WM_SETFONT, f as usize, 1);
            }
        }
    }
    let selected = page(hwnd);
    for id in control_ids() {
        let child = GetDlgItem(hwnd, id as i32);
        if child.is_null() {
            continue;
        }
        let (x, y, cw, ch) = match source_control(id) {
            // 授权开关贴在来源行的右侧，状态行在名称下方。
            Some((index, true)) => (224 + content - 52, source_row(index), 52, 28),
            Some((index, false)) => (224, source_row(index) + 34, content, 22),
            None => match id {
                RESET_HOME => (224, 192, 190, 36),
                SPEED => (224, 120, 240, 280),
                TIME_ZONE => (224, 302, content, 320),
                MODE_STATUS => (224, 278, content, 26),
                NOTIFICATION_MODE => (224, 314, 154, 34),
                FOLLOW_MODE => (390, 314, 154, 34),
                TEST_NOTIFICATION => (224, 365, 154, 34),
                SYSTEM_NOTICE_SETTINGS => (224, source_row(sources::SOURCES.len()) + 8, 180, 32),
                THEME => (224, 120, 300, 180),
                WEATHER_REFRESH => (224, 210, 112, 34),
                LOCATION_SETTINGS => (348, 210, 112, 34),
                WEATHER_OFF => (472, 210, 76, 34),
                WEATHER_SOURCE => (224, 268, 136, 30),
                BT_REFRESH => (w - 250, 88, 90, 32),
                BT_SETTINGS => (w - 148, 88, 116, 32),
                BT_STATUS => (224, 94, (content - 230).max(150), 24),
                BT_LIST => (224, 136, content, (h - 208).max(160)),
                QUESTION => (238, 112, content - 28, 25),
                CODEX => (224, 160, content, 38),
                STATUS => (w - 310, 222, 278, 24),
                OUTPUT => (238, 270, content - 28, (h - 344).max(110)),
                SETTINGS_STATUS => (224, h - 42, content, 24),
                _ => (224, 96, content, 32),
            },
        };
        let visible = id == SETTINGS_STATUS || control_page(id) == Some(selected);
        SetWindowPos(
            child,
            null_mut(),
            scale(x, d),
            scale(y, d),
            scale(cw, d),
            scale(ch, d),
            SWP_NOZORDER
                | SWP_NOACTIVATE
                | if visible {
                    SWP_SHOWWINDOW
                } else {
                    SWP_HIDEWINDOW
                },
        );
        if font_changed {
            SendMessageW(child, WM_SETFONT, f as usize, 1);
        }
        if id == BT_LIST {
            let row = SendMessageW(child, LB_GETITEMHEIGHT, 0, 0) as i32;
            if row > 0 {
                let height = (scale(ch, d) / row).max(1) * row;
                SetWindowPos(
                    child,
                    null_mut(),
                    0,
                    0,
                    scale(cw, d),
                    height,
                    SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
    }
    if font_changed && !old.is_null() {
        DeleteObject(old);
    }
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dest = BeginPaint(hwnd, &mut ps);
    let mut area = RECT::default();
    GetClientRect(hwnd, &mut area);
    let dc = CreateCompatibleDC(dest);
    let bitmap = CreateCompatibleBitmap(dest, area.right.max(1), area.bottom.max(1));
    let old = SelectObject(dc, bitmap);
    let background = CreateSolidBrush(bg());
    FillRect(dc, &area, background);
    DeleteObject(background);
    let d = dpi(hwnd);
    let (w, h) = (area.right * 96 / d as i32, area.bottom * 96 / d as i32);
    let width = w - 256;
    rounded(dc, rect(d, 196, 16, 1, h - 32), 0, rule(), rule());
    let selected = page(hwnd);
    text(
        dc,
        d,
        224,
        26,
        TITLES[selected as usize],
        24,
        ink(),
        "Microsoft YaHei UI",
        600,
    );
    line(dc, d, 224, 64, width, NOTES[selected as usize], 13, muted());
    match selected {
        Page::Theme => {
            text(
                dc,
                d,
                224,
                92,
                "主题模式",
                15,
                ink(),
                "Microsoft YaHei UI",
                600,
            );
            line(
                dc,
                d,
                224,
                176,
                width,
                &format!(
                    "当前生效：{}",
                    if crate::config::theme::is_light() {
                        "亮浅色"
                    } else {
                        "暗深色"
                    }
                ),
                14,
                jade(),
            );
            let card = (width - 16) / 2;
            for (index, light) in [true, false].into_iter().enumerate() {
                let p = crate::config::theme::for_mode(light);
                let x = 224 + index as i32 * (card + 16);
                rounded(dc, rect(d, x, 220, card, 144), scale(16, d), p.bg, rule());
                text(
                    dc,
                    d,
                    x + 16,
                    234,
                    if light { "亮浅色" } else { "暗深色" },
                    16,
                    p.ink,
                    "Microsoft YaHei UI",
                    600,
                );
                text(dc, d, x + 16, 267, "12:30", 28, p.ink, "Segoe UI", 600);
                line(
                    dc,
                    d,
                    x + 16,
                    320,
                    card - 32,
                    if light {
                        "奶油白 · 青绿"
                    } else {
                        "深灰 · 浅青绿"
                    },
                    12,
                    p.jade,
                );
            }
            line(
                dc,
                d,
                224,
                400,
                width,
                "跟随 Windows 应用颜色模式，系统暗色时自动使用暗深色。",
                13,
                muted(),
            );
        }
        Page::General => {
            text(
                dc,
                d,
                224,
                104,
                "共序岛操作",
                17,
                jade(),
                "Microsoft YaHei UI",
                600,
            );
            line(
                dc,
                d,
                224,
                138,
                width,
                "左键按住拖动，松手后自动停靠到最近的屏幕边缘。",
                14,
                ink(),
            );
            line(
                dc,
                d,
                224,
                164,
                width,
                "关闭设置后可单击托盘图标重新打开；主岛会继续运行。",
                14,
                muted(),
            );
            line(
                dc,
                d,
                224,
                252,
                width,
                "停靠位置会自动保存；连接显示器或修改缩放后会保持在有效工作区。",
                13,
                muted(),
            );
            line(
                dc,
                d,
                224,
                284,
                width,
                "主岛继续显示时钟、农历、天气和已连接蓝牙设备电量。",
                13,
                muted(),
            );
        }
        Page::Animation => {
            text(
                dc,
                d,
                224,
                92,
                "动画倍速",
                15,
                ink(),
                "Microsoft YaHei UI",
                600,
            );
            line(
                dc,
                d,
                224,
                178,
                width,
                "眼神、头部与身体按原有次序跟随，所有角色动画统一调整。",
                14,
                muted(),
            );
            line(
                dc,
                d,
                224,
                210,
                width,
                "表情可在主岛的右键菜单中选择。",
                14,
                muted(),
            );
            text(
                dc,
                d,
                224,
                246,
                "行为模式",
                16,
                ink(),
                "Microsoft YaHei UI",
                600,
            );
            line(
                dc,
                d,
                390,
                373,
                width - 166,
                "测试喇叭提醒、未读统计和消息列表",
                12,
                muted(),
            );
        }
        Page::Clock => {
            let now = settings::clock();
            let info = calendar::for_date(now.wYear, now.wMonth, now.wDay);
            text(
                dc,
                d,
                224,
                108,
                &format!("{:02}:{:02}:{:02}", now.wHour, now.wMinute, now.wSecond),
                36,
                ink(),
                "Segoe UI",
                600,
            );
            line(
                dc,
                d,
                224,
                166,
                width,
                &format!("{}  {}", info.date, info.weekday),
                16,
                ink(),
            );
            line(dc, d, 224, 196, width, &info.lunar, 15, jade());
            line(dc, d, 224, 226, width, &info.term_hint, 14, muted());
            line(dc, d, 224, 252, width, &info.festival_hint, 14, muted());
            text(
                dc,
                d,
                224,
                278,
                "时钟时区",
                14,
                ink(),
                "Microsoft YaHei UI",
                600,
            );
            line(
                dc,
                d,
                224,
                354,
                width,
                "默认北京时间。农历与节气离线计算，不更改 Windows 系统时区。",
                13,
                muted(),
            );
        }
        Page::Weather => {
            let view = weather::view();
            line(dc, d, 224, 106, width, &view.heading, 16, jade());
            let x = if let Some(icon) = view.icon {
                crate::icons::weather_icon::draw(dc, d, 224, 134, 32, icon, view.stale);
                264
            } else {
                224
            };
            line(dc, d, x, 142, width - (x - 224), &view.summary, 18, ink());
            line(dc, d, 224, 178, width, &view.details, 14, muted());
            line(
                dc,
                d,
                224,
                320,
                width,
                "定位与天气在后台更新，不影响共序岛动画。",
                14,
                muted(),
            );
            line(
                dc,
                d,
                224,
                350,
                width,
                "位置仅用于查询当地天气，不保存坐标或位置历史。",
                13,
                muted(),
            );
        }
        Page::Bluetooth => {}
        Page::Notifications => {
            text(
                dc,
                d,
                224,
                92,
                "消息来源",
                15,
                ink(),
                "Microsoft YaHei UI",
                600,
            );
            // 每行一个来源：左边是名称，右边的授权开关是控件。
            for (index, source) in sources::SOURCES.iter().enumerate() {
                text(
                    dc,
                    d,
                    224,
                    source_row(index) + 6,
                    source.name,
                    15,
                    ink(),
                    "Microsoft YaHei UI",
                    600,
                );
            }
            let notes = source_row(sources::SOURCES.len()) + 72;
            line(
                dc,
                d,
                224,
                notes,
                width,
                "已有消息只同步到列表；收到新消息才会举起喇叭提醒。",
                13,
                muted(),
            );
            line(
                dc,
                d,
                224,
                notes + 28,
                width,
                "同一条消息更新不重复提醒；来源移除时列表同步移除。",
                13,
                muted(),
            );
            line(
                dc,
                d,
                224,
                notes + 56,
                width,
                "未读按共序岛中的阅读状态统计，标记已读不会清除来源里的消息。",
                12,
                muted(),
            );
        }
        Page::Assistant => {
            rounded(
                dc,
                rect(d, 224, 104, width, 43),
                scale(12, d),
                field(),
                rule(),
            );
            text(
                dc,
                d,
                224,
                222,
                "回答",
                16,
                ink(),
                "Microsoft YaHei UI",
                600,
            );
            rounded(
                dc,
                rect(d, 224, 258, width, (h - 320).max(134)),
                scale(12, d),
                field(),
                field(),
            );
        }
    }
    BitBlt(
        dest,
        ps.rcPaint.left,
        ps.rcPaint.top,
        ps.rcPaint.right - ps.rcPaint.left,
        ps.rcPaint.bottom - ps.rcPaint.top,
        dc,
        ps.rcPaint.left,
        ps.rcPaint.top,
        SRCCOPY,
    );
    SelectObject(dc, old);
    DeleteObject(bitmap);
    DeleteDC(dc);
    EndPaint(hwnd, &ps);
}

/// 授权开关的绘制：滑块在轨道上，开启时轨道为青绿，关闭时为分隔线色。
unsafe fn paint_switch(item: &DRAWITEMSTRUCT) {
    let d = dpi(item.hwndItem);
    let index = source_control(item.CtlID as usize).map_or(0, |(index, _)| index);
    let on = sources::active(index);
    let dc = item.hDC;
    let background = CreateSolidBrush(bg());
    FillRect(dc, &item.rcItem, background);
    DeleteObject(background);
    let track = if on { jade() } else { rule() };
    let border = if item.itemState & ODS_FOCUS != 0 {
        ink()
    } else {
        track
    };
    rounded(dc, item.rcItem, scale(14, d), track, border);
    let knob = scale(22, d);
    let inset = scale(3, d);
    let left = if on {
        item.rcItem.right - inset - knob
    } else {
        item.rcItem.left + inset
    };
    let top = item.rcItem.top + (item.rcItem.bottom - item.rcItem.top - knob) / 2;
    let brush = CreateSolidBrush(bg());
    let old_brush = SelectObject(dc, brush);
    let old_pen = SelectObject(dc, GetStockObject(DC_PEN));
    SetDCBrushColor(dc, bg());
    SetDCPenColor(dc, bg());
    Ellipse(dc, left, top, left + knob, top + knob);
    SelectObject(dc, old_pen);
    SelectObject(dc, old_brush);
    DeleteObject(brush);
}
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let owner = GetPropW(hwnd, wide(OWNER_PROP).as_ptr()) as HWND;
    match msg {
        WM_PAINT => {
            paint(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_DRAWITEM if lp != 0 => {
            let item = &*(lp as *const DRAWITEMSTRUCT);
            if source_control(item.CtlID as usize).is_some_and(|(_, toggle)| toggle) {
                paint_switch(item);
            } else {
                super::paint_button(item);
            }
            1
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let id = GetDlgCtrlID(lp as HWND) as usize;
            let status = [STATUS, SETTINGS_STATUS, BT_STATUS, MODE_STATUS].contains(&id)
                || source_control(id).is_some_and(|(_, toggle)| !toggle);
            let bg = if status { bg() } else { field() };
            let dc = wp as HDC;
            SetBkColor(dc, bg);
            SetTextColor(dc, if status { jade() } else { ink() });
            SetDCBrushColor(dc, bg);
            GetStockObject(DC_BRUSH) as LRESULT
        }
        WM_COMMAND => {
            let id = wp & 0xffff;
            let notification = wp >> 16;
            if (NAV_FIRST..NAV_FIRST + PAGE_COUNT).contains(&id)
                && notification == BN_CLICKED as usize
            {
                select(hwnd, Page::from_index(id - NAV_FIRST));
            } else if notification == BN_CLICKED as usize
                || (notification == CBN_SELCHANGE as usize
                    && [SPEED, TIME_ZONE, THEME].contains(&id))
            {
                PostMessageW(owner, ACTION, id, 0);
            } else if notification == LBN_DBLCLK as usize && id == BT_LIST {
                PostMessageW(owner, ACTION, BT_DETAILS, 0);
            }
            0
        }
        WM_SIZE if wp != SIZE_MINIMIZED as usize => {
            layout(hwnd);
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_DPICHANGED => {
            if lp != 0 {
                let r = &*(lp as *const RECT);
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            layout(hwnd);
            0
        }
        WM_GETMINMAXINFO if lp != 0 => {
            let limits = &mut *(lp as *mut MINMAXINFO);
            let d = dpi(hwnd);
            limits.ptMinTrackSize = POINT {
                x: scale(760, d),
                y: scale(500, d),
            };
            0
        }
        WM_CLOSE => {
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        WM_NCDESTROY => {
            let f = RemovePropW(hwnd, wide(FONT_PROP).as_ptr()) as HFONT;
            if !f.is_null() {
                DeleteObject(f);
            }
            RemovePropW(hwnd, wide(PAGE_PROP).as_ptr());
            RemovePropW(hwnd, wide(OWNER_PROP).as_ptr());
            RemovePropW(hwnd, wide(DPI_PROP).as_ptr());
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe fn logo(d: u32, small: bool) -> HICON {
    let size = GetSystemMetricsForDpi(if small { SM_CXSMICON } else { SM_CXICON }, d);
    LoadImageW(
        GetModuleHandleW(null()),
        crate::commands::APP_ICON,
        IMAGE_ICON,
        size,
        size,
        LR_DEFAULTCOLOR,
    ) as HICON
}
pub struct Window {
    pub hwnd: HWND,
    icon: HICON,
    small_icon: HICON,
}
pub(super) unsafe fn apply_theme(hwnd: HWND) {
    let dark = (!crate::config::theme::is_light()) as i32;
    windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
        hwnd,
        20,
        (&dark as *const i32).cast(),
        4,
    );
    for (attribute, color) in [(35, bg()), (36, ink())] {
        windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            hwnd,
            attribute,
            (&color as *const u32).cast(),
            4,
        );
    }
    RedrawWindow(
        hwnd,
        null(),
        null_mut(),
        RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_FRAME,
    );
}
impl Window {
    pub unsafe fn new(owner: HWND) -> Result<Self, String> {
        let class = wide("GongxudaoSettingsWindow");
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
        let d = dpi(owner);
        let work = crate::island::dock::work_area(owner);
        let (width, height) = (
            scale(900, d).min(work.right - work.left - scale(32, d)),
            scale(640, d).min(work.bottom - work.top - scale(32, d)),
        );
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            class.as_ptr(),
            wide("共序岛 · 设置").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            work.left + (work.right - work.left - width) / 2,
            work.top + (work.bottom - work.top - height) / 2,
            width,
            height,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        SetPropW(hwnd, wide(OWNER_PROP).as_ptr(), owner);
        SetPropW(hwnd, wide(PAGE_PROP).as_ptr(), 1usize as HANDLE);
        let icon = logo(d, false);
        let small_icon = logo(d, true);
        if !small_icon.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, small_icon as isize);
        }
        if !icon.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, icon as isize);
        }
        let result = Self {
            hwnd,
            icon,
            small_icon,
        };
        for id in (NAV_FIRST..NAV_FIRST + PAGE_COUNT).chain(control_ids()) {
            let (class, label, style) = if (NAV_FIRST..NAV_FIRST + PAGE_COUNT).contains(&id) {
                ("BUTTON", TITLES[id - NAV_FIRST], BS_OWNERDRAW as u32)
            } else if let Some((_, toggle)) = source_control(id) {
                if toggle {
                    // 授权开关自绘，控件本身没有文字。
                    ("BUTTON", "", BS_OWNERDRAW as u32)
                } else {
                    ("STATIC", "正在检查授权状态", 0)
                }
            } else {
                match id {
                    QUESTION => ("EDIT", DEFAULT_QUESTION, ES_AUTOHSCROLL as u32),
                    OUTPUT => (
                        "EDIT",
                        DEFAULT_OUTPUT,
                        (ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY) as u32 | WS_VSCROLL,
                    ),
                    STATUS => ("STATIC", "等待截屏", 2),
                    SETTINGS_STATUS => ("STATIC", "修改后自动保存", 0),
                    BT_STATUS => ("STATIC", "正在读取…", 0),
                    MODE_STATUS => ("STATIC", "当前模式：跟随", 0),
                    SPEED | TIME_ZONE | THEME => {
                        ("COMBOBOX", "", CBS_DROPDOWNLIST as u32 | WS_VSCROLL)
                    }
                    BT_LIST => (
                        "LISTBOX",
                        "",
                        (LBS_NOINTEGRALHEIGHT | LBS_NOTIFY) as u32 | WS_VSCROLL,
                    ),
                    _ => (
                        "BUTTON",
                        match id {
                            CODEX => "Codex 联网问答",
                            WEATHER_REFRESH => "定位天气",
                            LOCATION_SETTINGS => "定位设置",
                            WEATHER_OFF => "关闭天气",
                            WEATHER_SOURCE => "Open-Meteo",
                            BT_REFRESH => "刷新",
                            BT_SETTINGS => "蓝牙设置",
                            RESET_HOME => "恢复主屏顶部居中",
                            NOTIFICATION_MODE => "进入通知模式",
                            FOLLOW_MODE => "恢复跟随",
                            TEST_NOTIFICATION => "发送测试通知",
                            SYSTEM_NOTICE_SETTINGS => "系统通知访问设置",
                            _ => "",
                        },
                        BS_OWNERDRAW as u32,
                    ),
                }
            };
            let child = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(label).as_ptr(),
                WS_CHILD | WS_TABSTOP | style,
                0,
                0,
                1,
                1,
                hwnd,
                id as HMENU,
                instance,
                null(),
            );
            if child.is_null() {
                return Err(std::io::Error::last_os_error().to_string());
            }
        }
        for speed in settings::SPEEDS {
            SendMessageW(
                GetDlgItem(hwnd, SPEED as i32),
                CB_ADDSTRING,
                0,
                wide(&format!(
                    "{speed} 倍{}",
                    if *speed == crate::config::settings::PLAYBACK_SPEED {
                        "（默认）"
                    } else {
                        ""
                    }
                ))
                .as_ptr() as isize,
            );
        }
        for zone in settings::time_zones() {
            SendMessageW(
                GetDlgItem(hwnd, TIME_ZONE as i32),
                CB_ADDSTRING,
                0,
                wide(&zone.label).as_ptr() as isize,
            );
        }
        for choice in crate::config::theme::CHOICES {
            SendMessageW(
                GetDlgItem(hwnd, THEME as i32),
                CB_ADDSTRING,
                0,
                wide(choice.label()).as_ptr() as isize,
            );
        }
        layout(hwnd);
        apply_theme(hwnd);
        Ok(result)
    }
    pub unsafe fn show(&self, target: Option<Page>) {
        if let Some(page) = target {
            select(self.hwnd, page);
        }
        ShowWindow(
            self.hwnd,
            if IsIconic(self.hwnd) != 0 {
                SW_RESTORE
            } else {
                SW_SHOW
            },
        );
        // Explicitly requested windows must be visible even when a launcher
        // supplied SW_HIDE in STARTUPINFO for its first ShowWindow call.
        if IsWindowVisible(self.hwnd) == 0 {
            ShowWindow(self.hwnd, SW_SHOW);
        }
        SetForegroundWindow(self.hwnd);
    }
    pub unsafe fn hide(&self) {
        ShowWindow(self.hwnd, SW_HIDE);
    }
    pub unsafe fn visible(&self) -> bool {
        IsWindowVisible(self.hwnd) != 0
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(self.hwnd) != 0 {
                DestroyWindow(self.hwnd);
            }
            if !self.icon.is_null() {
                DestroyIcon(self.icon);
            }
            if !self.small_icon.is_null() {
                DestroyIcon(self.small_icon);
            }
        }
    }
}
