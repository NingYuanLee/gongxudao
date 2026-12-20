//! 设置窗口：分页导航与各页控件的创建、布局与消息处理。
use super::*;
mod content;
mod preview;
mod scores;
#[cfg(test)]
pub(super) use scores::check_clear;
const DEVICE_HEIGHT: i32 = 48;
const PREVIEW_LIGHT: usize = 64;
const PREVIEW_DARK: usize = 65;
use bluetooth::DeviceKind;
const KINDS: [DeviceKind; 7] = [
    DeviceKind::Keyboard,
    DeviceKind::Mouse,
    DeviceKind::Headphones,
    DeviceKind::Speaker,
    DeviceKind::Gamepad,
    DeviceKind::Phone,
    DeviceKind::Bluetooth,
];

/// 让原生列表仍保留完整的可读名称。类型编号只用于选择与主岛相同的设备图标。
pub(super) unsafe fn add_device(list: HWND, device: &bluetooth::Device, stale: bool) {
    let index = SendMessageW(
        list,
        LB_ADDSTRING,
        0,
        wide(&device.detail()).as_ptr() as isize,
    );
    let kind = KINDS
        .iter()
        .position(|k| *k == device.kind)
        .unwrap_or(KINDS.len() - 1);
    if index >= 0 {
        SendMessageW(
            list,
            LB_SETITEMDATA,
            index as usize,
            (kind + 1 + usize::from(stale) * KINDS.len()) as isize,
        );
    }
}

unsafe fn device_row(item: &DRAWITEMSTRUCT) {
    use crate::icons::panels::{draw, Glyph};
    if item.itemID == u32::MAX {
        return;
    }
    let list = item.hwndItem;
    let d = dpi(list);
    let r = item.rcItem;
    let dc = item.hDC;
    let (fill, _) = panel::row_color(item);
    panel::solid(dc, r, fill);
    let index = item.itemID as usize;
    let len = SendMessageW(list, LB_GETTEXTLEN, index, 0);
    if len <= 0 {
        return;
    }
    let mut buf = vec![0u16; len as usize + 1];
    if SendMessageW(list, LB_GETTEXT, index, buf.as_mut_ptr() as isize) < 0 {
        return;
    }
    let text = String::from_utf16_lossy(&buf[..len as usize]);
    let Some((name, meta)) = text.rsplit_once('　').filter(|_| item.itemData > 0) else {
        panel::label(dc, d, r, &text, (13, 400, panel::secondary()), DT_CENTER);
        return;
    };
    let stale = item.itemData > KINDS.len();
    let kind = KINDS[(item.itemData - 1) % KINDS.len()];
    let (level, status) = meta.rsplit_once(" · ").unwrap_or((meta, "已连接"));
    let status = if stale { "未更新" } else { status };
    let width = (r.right - r.left) * 96 / d as i32;
    let col = |x, y, w, h| {
        let mut c = rect(d, x, y, w, h);
        c.top += r.top;
        c.bottom += r.top;
        c
    };
    let side = scale(26, d);
    let mut glyph = battery_badge::device_texture(side as usize, kind, stale).to_vec();
    let [red, green, blue, _] = fill.to_le_bytes();
    for p in glyph.as_chunks_mut::<4>().0 {
        let weight = (255 - p[3]) as u16;
        for (c, bg) in p[..3].iter_mut().zip([blue, green, red]) {
            *c = c.saturating_add(((weight * bg as u16 + 127) / 255) as u8);
        }
        p[3] = 255;
    }
    crate::icons::island_icons::blit(dc, scale(4, d), (r.top + r.bottom - side) / 2, side, &glyph);
    panel::label(
        dc,
        d,
        col(42, 3, width - 149, 23),
        name,
        (14, 500, panel::primary()),
        DT_LEFT,
    );
    panel::label(
        dc,
        d,
        col(42, 25, width - 149, 19),
        status,
        (12, 400, panel::secondary()),
        DT_LEFT,
    );
    let actual = level.strip_suffix('%').and_then(|s| s.parse::<u8>().ok());
    let ([red, green, blue], _) =
        battery_badge::meter(actual, stale, crate::config::theme::is_light());
    let fg = if actual.is_some() && !stale {
        rgb(red as u32, green as u32, blue as u32)
    } else {
        panel::secondary()
    };
    panel::label(
        dc,
        d,
        col(width - 102, 0, 77, DEVICE_HEIGHT),
        level,
        (13, 500, fg),
        DT_RIGHT,
    );
    let s = scale(14, d);
    draw(
        dc,
        r.right - s - scale(3, d),
        (r.top + r.bottom - s) / 2,
        s,
        Glyph::Disclosure,
        fill,
        Some(panel::secondary()),
    );
    if index + 1 < SendMessageW(list, LB_GETCOUNT, 0, 0) as usize {
        panel::solid(
            dc,
            RECT {
                left: scale(42, d),
                top: r.bottom - 1,
                ..r
            },
            panel::separator(),
        );
    }
}

const PAGE_PROP: &str = "GongxudaoSettingsPage";
const PLACED_PROP: &str = "GongxudaoPlacedPages";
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
    Tasks,
    Notifications,
    Clipboard,
    Cuju,
}
impl Page {
    fn from_index(i: usize) -> Self {
        match i {
            1 => Self::Theme,
            2 => Self::Animation,
            3 => Self::Clock,
            4 => Self::Weather,
            5 => Self::Bluetooth,
            6 => Self::Tasks,
            7 => Self::Notifications,
            8 => Self::Clipboard,
            9 => Self::Cuju,
            _ => Self::General,
        }
    }
}
const TITLES: [&str; 10] = [
    "常规",
    "主题设置",
    "动画与互动",
    "时钟与日历",
    "天气与定位",
    "蓝牙设备",
    "代理与任务",
    "消息通知",
    "剪贴板",
    "蹴鞠积分",
];
const NOTES: [&str; 10] = [
    "管理主岛的位置，了解序仔的常用操作",
    "为主岛和窗口选择外观",
    "调整跟随表情、动作速度和甩动手感",
    "查看当前时间、农历、节气与节日",
    "使用 Windows 设备位置获取当地天气",
    "查看已连接设备的电量，双击设备可查看详情",
    "选择序仔的本机代理，安排每天的活动与提醒",
    "选择由序仔提醒你的消息来源",
    "在本机管理最近复制的文字和图片",
    "开挂可顺势转弯，挑战每局换风向。难度从下一局生效。",
];
pub(super) const PAGE_COUNT: usize = TITLES.len();
/// 设置页的全部控件：固定控件，加上每个消息来源的授权开关与状态行。
fn control_ids() -> Vec<usize> {
    let mut ids = vec![
        PROVIDERS,
        PROBE,
        ADD_TASK,
        TASK_LIST,
        TASK_STATUS,
        SPEED,
        DRAG_STRENGTH,
        DRAG_DAMPING,
        CUJU_WIND,
        DRAG_RESTITUTION,
        TIME_ZONE,
        THEME,
        PREVIEW_LIGHT,
        PREVIEW_DARK,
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
        PET_ACTIONS,
        CUJU_MODE,
        SCORE_LIST,
        SCORE_CLEAR,
        TEST_NOTIFICATION,
        SYSTEM_NOTICE_SETTINGS,
        CLIPBOARD_TOGGLE,
        CLIPBOARD_CLEAR,
        CLIPBOARD_STATUS,
    ];
    ids.extend(LEVEL_FIRST..=LEVEL_LAST);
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
    if previous == selected {
        return;
    }
    if selected == Page::Theme {
        preview::prepare(hwnd);
    }
    SetPropW(
        hwnd,
        wide(PAGE_PROP).as_ptr(),
        (selected as usize + 1) as HANDLE,
    );
    // 隐藏的页面保留控件和编辑状态，首次展示时才为本次窗口大小排版。
    let placed = GetPropW(hwnd, wide(PLACED_PROP).as_ptr()) as usize;
    let bit = 1usize << (selected as usize);
    let first = (placed & bit == 0).then(|| {
        (
            content::metrics(hwnd),
            dpi(hwnd),
            GetPropW(hwnd, wide(FONT_PROP).as_ptr()) as HFONT,
        )
    });
    for id in control_ids() {
        let Some(target) = control_page(id) else {
            continue;
        };
        if target != previous && target != selected {
            continue;
        }
        let child = GetDlgItem(hwnd, id as i32);
        if target == previous {
            panel::update_hot(child, 0);
        } else if let Some((geometry, d, f)) = &first {
            arrange_control(child, id, geometry, *d, *f, SWP_NOREDRAW);
        }
        SetWindowPos(
            child,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE
                | SWP_NOSIZE
                | SWP_NOZORDER
                | SWP_NOACTIVATE
                | SWP_NOREDRAW
                | if selected == target {
                    SWP_SHOWWINDOW
                } else {
                    SWP_HIDEWINDOW
                },
        );
        if matches!(id, BT_LIST | TASK_LIST | SCORE_LIST) {
            scrollbar::sync(child);
        }
    }
    ShowWindow(
        GetDlgItem(hwnd, SETTINGS_STATUS as i32),
        if matches!(selected, Page::Cuju | Page::Tasks) {
            SW_HIDE
        } else {
            SW_SHOWNOACTIVATE
        },
    );
    if selected == Page::Cuju {
        scores::sync(hwnd, true);
    }
    if first.is_some() {
        SetPropW(hwnd, wide(PLACED_PROP).as_ptr(), (placed | bit) as HANDLE);
    }
    for target in [previous, selected] {
        let nav = GetDlgItem(hwnd, (NAV_FIRST + target as usize) as i32);
        InvalidateRect(nav, null(), 0);
    }
    let mut body = RECT::default();
    GetClientRect(hwnd, &mut body);
    body.left = scale(content::RAIL, dpi(hwnd));
    if IsWindowVisible(hwnd) != 0 {
        RedrawWindow(
            hwnd,
            &body,
            null_mut(),
            RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_UPDATENOW,
        );
    } else {
        InvalidateRect(hwnd, &body, 0);
    }
}

fn control_page(id: usize) -> Option<Page> {
    if source_control(id).is_some() {
        return Some(Page::Notifications);
    }
    match id {
        RESET_HOME => Some(Page::General),
        SPEED | DRAG_STRENGTH | CUJU_WIND | DRAG_DAMPING | DRAG_RESTITUTION | NOTIFICATION_MODE
        | FOLLOW_MODE | MODE_STATUS | PET_ACTIONS | CUJU_MODE | TEST_NOTIFICATION => {
            Some(Page::Animation)
        }
        TIME_ZONE => Some(Page::Clock),
        THEME | PREVIEW_LIGHT | PREVIEW_DARK => Some(Page::Theme),
        SYSTEM_NOTICE_SETTINGS => Some(Page::Notifications),
        WEATHER_REFRESH | LOCATION_SETTINGS | WEATHER_OFF | WEATHER_SOURCE => Some(Page::Weather),
        BT_REFRESH | BT_SETTINGS | BT_LIST | BT_STATUS => Some(Page::Bluetooth),
        SCORE_LIST | SCORE_CLEAR | LEVEL_FIRST..=LEVEL_LAST => Some(Page::Cuju),
        PROVIDERS | PROBE | ADD_TASK | TASK_LIST | TASK_STATUS => Some(Page::Tasks),
        CLIPBOARD_TOGGLE | CLIPBOARD_CLEAR | CLIPBOARD_STATUS => Some(Page::Clipboard),
        _ => None,
    }
}
unsafe fn layout(hwnd: HWND) {
    if GetDlgItem(hwnd, THEME as i32).is_null() {
        return;
    }
    let d = dpi(hwnd);
    let mut bounds = RECT::default();
    GetClientRect(hwnd, &mut bounds);
    if bounds.right == 0 || bounds.bottom == 0 {
        return;
    }
    let (w, h) = (bounds.right * 96 / d as i32, bounds.bottom * 96 / d as i32);
    let geometry = content::Layout::new(w, h);
    // 字体按 DPI 缓存：换页时不重建也不重设，否则每个控件都会被无谓地重绘。
    let old = GetPropW(hwnd, wide(FONT_PROP).as_ptr()) as HFONT;
    let cached_dpi = GetPropW(hwnd, wide(DPI_PROP).as_ptr()) as u32;
    let font_changed = old.is_null() || cached_dpi != d;
    let f = if font_changed {
        font(d, 13, 400, "Microsoft YaHei UI")
    } else {
        old
    };
    SetPropW(hwnd, wide(FONT_PROP).as_ptr(), f);
    SetPropW(hwnd, wide(DPI_PROP).as_ptr(), d as HANDLE);
    for index in 0..PAGE_COUNT {
        let child = GetDlgItem(hwnd, (NAV_FIRST + index) as i32);
        if !child.is_null() {
            let (x, y, width, height) = geometry.nav(index);
            SetWindowPos(
                child,
                null_mut(),
                scale(x, d),
                scale(y, d),
                scale(width, d),
                scale(height, d),
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            if font_changed {
                SendMessageW(child, WM_SETFONT, f as usize, 1);
            }
        }
    }
    let selected = page(hwnd);
    SetPropW(
        hwnd,
        wide(PLACED_PROP).as_ptr(),
        (1usize << (selected as usize)) as HANDLE,
    );
    for id in control_ids() {
        let child = GetDlgItem(hwnd, id as i32);
        if child.is_null() {
            continue;
        }
        if id == SETTINGS_STATUS || control_page(id) == Some(selected) {
            // 隐藏状态栏时仍更新尺寸，否则从缩放后的积分页返回会复用旧的窗口底边。
            let flags = if id == SETTINGS_STATUS && matches!(selected, Page::Cuju | Page::Tasks) {
                SWP_HIDEWINDOW
            } else {
                SWP_SHOWWINDOW
            };
            arrange_control(child, id, &geometry, d, f, flags);
        } else if font_changed
            && !old.is_null()
            && SendMessageW(child, WM_GETFONT, 0, 0) == old as isize
        {
            // 换屏时，已访问的隐藏页也要先脱离旧字体，再销毁它。
            SendMessageW(child, WM_SETFONT, f as usize, 0);
        }
    }
    if selected == Page::Cuju {
        scores::sync(hwnd, true);
    }
    if font_changed && !old.is_null() {
        DeleteObject(old);
    }
}

unsafe fn arrange_control(
    child: HWND,
    id: usize,
    geometry: &content::Layout,
    d: u32,
    f: HFONT,
    flags: u32,
) {
    let (x, y, cw, ch) = geometry.bounds(id);
    SetWindowPos(
        child,
        null_mut(),
        scale(x, d),
        scale(y, d),
        scale(cw, d),
        scale(ch, d),
        SWP_NOZORDER | SWP_NOACTIVATE | flags,
    );
    if SendMessageW(child, WM_GETFONT, 0, 0) != f as isize {
        SendMessageW(child, WM_SETFONT, f as usize, 0);
    }
    if matches!(id, PROVIDERS | SPEED | DRAG_STRENGTH | TIME_ZONE | THEME) {
        let closed = (scale(28, d) - 6).max(16) as isize;
        let option = scale(25, d) as isize;
        if SendMessageW(child, CB_GETITEMHEIGHT, 0, 0) != option {
            SendMessageW(child, CB_SETITEMHEIGHT, 0, option);
        }
        if SendMessageW(child, CB_GETITEMHEIGHT, usize::MAX, 0) != closed {
            SendMessageW(child, CB_SETITEMHEIGHT, usize::MAX, closed);
        }
    }
    if matches!(id, TASK_LIST | BT_LIST | SCORE_LIST) {
        SendMessageW(
            child,
            LB_SETITEMHEIGHT,
            0,
            scale(
                if id == TASK_LIST {
                    58
                } else if id == BT_LIST {
                    DEVICE_HEIGHT
                } else {
                    scores::ROW
                },
                d,
            )
            .clamp(1, 255) as isize,
        );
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

/// 用圆形滑块表示当前实际启用状态。
unsafe fn paint_switch(item: &DRAWITEMSTRUCT) {
    let d = dpi(item.hwndItem);
    let on = if item.CtlID as usize == CLIPBOARD_TOGGLE {
        crate::services::clipboard::enabled()
    } else {
        let index = source_control(item.CtlID as usize).map_or(0, |(index, _)| index);
        sources::active(index)
    };
    let dc = item.hDC;
    panel::solid(dc, item.rcItem, panel::surface());
    let hover = panel::hot(item.hwndItem) != 0;
    let track = match (on, hover) {
        (true, false) => panel::tone(0x34c759, 0x30d158),
        (true, true) => panel::tone(0x28b950, 0x37dc63),
        (false, true) => panel::tone(0xbebec5, 0x666670),
        (false, false) => panel::tone(0xd6d6db, 0x55555a),
    };
    let border = if item.itemState & ODS_FOCUS != 0 {
        panel::accent()
    } else {
        track
    };
    let r = item.rcItem;
    rounded(dc, r, r.bottom, track, border);
    let inset = scale(2, d);
    let knob = r.bottom - 2 * inset;
    let width = knob
        + if item.itemState & ODS_SELECTED != 0 {
            scale(3, d)
        } else {
            0
        };
    let left = if on { r.right - width - inset } else { inset };
    rounded(
        dc,
        RECT {
            left,
            top: inset,
            right: left + width,
            bottom: inset + knob,
        },
        knob,
        panel::WHITE,
        panel::WHITE,
    );
}
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let owner = GetPropW(hwnd, wide(OWNER_PROP).as_ptr()) as HWND;
    match msg {
        preview::READY => {
            if page(hwnd) == Page::Theme {
                for id in [PREVIEW_LIGHT, PREVIEW_DARK] {
                    let button = GetDlgItem(hwnd, id as i32);
                    if !button.is_null() {
                        InvalidateRect(button, null(), 0);
                    }
                }
            }
            0
        }
        WM_PAINT => {
            content::paint(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_MEASUREITEM if lp != 0 && matches!(wp, TASK_LIST | BT_LIST | SCORE_LIST) => {
            (*(lp as *mut MEASUREITEMSTRUCT)).itemHeight = scale(
                if wp == TASK_LIST {
                    58
                } else if wp == BT_LIST {
                    DEVICE_HEIGHT
                } else {
                    scores::ROW
                },
                dpi(hwnd),
            )
            .clamp(1, 255) as u32;
            1
        }
        WM_DRAWITEM if lp != 0 => {
            let item = &*(lp as *const DRAWITEMSTRUCT);
            if matches!(item.CtlID as usize, PREVIEW_LIGHT | PREVIEW_DARK) {
                content::theme_tile(item);
            } else if item.CtlID as usize == BT_LIST {
                device_row(item);
            } else if item.CtlID as usize == TASK_LIST {
                assistant::task_row(item);
            } else if item.CtlID as usize == SCORE_LIST {
                scores::row(item);
            } else if item.CtlID as usize == CLIPBOARD_TOGGLE
                || source_control(item.CtlID as usize).is_some_and(|(_, toggle)| toggle)
            {
                paint_switch(item);
            } else {
                super::paint_button(item);
            }
            1
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let id = GetDlgCtrlID(lp as HWND) as usize;
            let status = [
                TASK_STATUS,
                SETTINGS_STATUS,
                BT_STATUS,
                MODE_STATUS,
                CLIPBOARD_STATUS,
            ]
            .contains(&id)
                || source_control(id).is_some_and(|(_, toggle)| !toggle);
            let bg = match id {
                SETTINGS_STATUS | TASK_STATUS => panel::canvas(),
                CUJU_WIND | DRAG_DAMPING | DRAG_RESTITUTION => panel::well(),
                _ => panel::surface(),
            };
            let dc = wp as HDC;
            SetBkColor(dc, bg);
            SetTextColor(
                dc,
                if status && id != MODE_STATUS {
                    panel::secondary()
                } else {
                    panel::primary()
                },
            );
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
            } else if (LEVEL_FIRST..=LEVEL_LAST).contains(&id)
                && notification == BN_CLICKED as usize
                && page(hwnd) == Page::Cuju
            {
                scores::set_difficulty(hwnd, settings::Difficulty::ALL[id - LEVEL_FIRST]);
            } else if id == SCORE_CLEAR
                && notification == BN_CLICKED as usize
                && page(hwnd) == Page::Cuju
            {
                scores::clear_or_undo(hwnd);
            } else if notification == BN_CLICKED as usize
                && matches!(id, PREVIEW_LIGHT | PREVIEW_DARK)
            {
                PostMessageW(
                    owner,
                    ACTION,
                    FIRST_THEME + usize::from(id == PREVIEW_DARK),
                    0,
                );
            } else if notification == BN_CLICKED as usize
                || (notification == CBN_SELCHANGE as usize
                    && [PROVIDERS, SPEED, DRAG_STRENGTH, TIME_ZONE, THEME].contains(&id))
                || (notification == EN_KILLFOCUS as usize
                    && [CUJU_WIND, DRAG_DAMPING, DRAG_RESTITUTION].contains(&id))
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
            if !owner.is_null() {
                PostMessageW(owner, ACTION, DRAG_DAMPING, 0);
            }
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        WM_NCDESTROY => {
            preview::clear();
            let f = RemovePropW(hwnd, wide(FONT_PROP).as_ptr()) as HFONT;
            if !f.is_null() {
                DeleteObject(f);
            }
            RemovePropW(hwnd, wide(PAGE_PROP).as_ptr());
            RemovePropW(hwnd, wide(PLACED_PROP).as_ptr());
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
    weather: std::sync::Weak<weather::View>,
    day: Option<(u16, u16, u16)>,
}
pub(super) unsafe fn apply_theme(hwnd: HWND) {
    panel::style(hwnd);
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
        // 在创建各页控件前设置标题栏与边框，避免对整棵控件树重复应用主题。
        apply_theme(hwnd);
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
            weather: std::sync::Weak::new(),
            day: None,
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
                    CUJU_WIND | DRAG_DAMPING | DRAG_RESTITUTION => {
                        ("EDIT", "", (ES_NUMBER | ES_AUTOHSCROLL) as u32)
                    }
                    TASK_STATUS => ("STATIC", "任务仅在共序岛运行时执行", 0x0100), // SS_NOTIFY，删除后点此撤销
                    SETTINGS_STATUS => ("STATIC", "修改后自动保存", 0),
                    BT_STATUS => ("STATIC", "正在读取…", 0),
                    MODE_STATUS => ("STATIC", "当前模式：跟随鼠标", 0),
                    CLIPBOARD_STATUS => ("STATIC", "还没有记录", 0),
                    PROVIDERS | SPEED | DRAG_STRENGTH | TIME_ZONE | THEME => {
                        ("COMBOBOX", "", CBS_DROPDOWNLIST as u32 | WS_VSCROLL)
                    }
                    SCORE_LIST => (
                        "LISTBOX",
                        "",
                        (LBS_NODATA | LBS_NOINTEGRALHEIGHT | LBS_NOSEL | LBS_OWNERDRAWFIXED) as u32
                            | WS_VSCROLL,
                    ),
                    TASK_LIST | BT_LIST => (
                        "LISTBOX",
                        "",
                        (LBS_NOINTEGRALHEIGHT | LBS_NOTIFY | LBS_HASSTRINGS | LBS_OWNERDRAWFIXED)
                            as u32
                            | WS_VSCROLL,
                    ),
                    _ => (
                        "BUTTON",
                        match id {
                            PREVIEW_LIGHT => "亮浅色",
                            PREVIEW_DARK => "暗深色",
                            PROBE => "重新检测",
                            ADD_TASK => "＋ 添加任务",
                            WEATHER_REFRESH => "定位天气",
                            LOCATION_SETTINGS => "定位设置",
                            WEATHER_OFF => "关闭天气",
                            WEATHER_SOURCE => "Open-Meteo",
                            BT_REFRESH => "刷新",
                            BT_SETTINGS => "蓝牙设置",
                            RESET_HOME => "恢复主屏顶部居中",
                            FOLLOW_MODE => crate::pet::behavior::Mode::Follow.label(),
                            NOTIFICATION_MODE => crate::pet::behavior::Mode::Notification.label(),
                            PET_ACTIONS => crate::pet::behavior::Mode::Scene.label(),
                            CUJU_MODE => crate::pet::behavior::Mode::Cuju.label(),
                            LEVEL_FIRST..=LEVEL_LAST => {
                                settings::Difficulty::ALL[id - LEVEL_FIRST].label()
                            }
                            SCORE_CLEAR => "清空记录",
                            TEST_NOTIFICATION => "发送测试通知",
                            SYSTEM_NOTICE_SETTINGS => "系统通知访问设置",
                            CLIPBOARD_CLEAR => "清空历史",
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
                WS_CHILD
                    | if class == "STATIC" {
                        0x0080 | 0x4000 | 0x0200 // SS_NOPREFIX | SS_ENDELLIPSIS | SS_CENTERIMAGE
                    } else {
                        WS_TABSTOP
                    }
                    | style,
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
            if class == "BUTTON" || class == "COMBOBOX" {
                panel::track(child, class == "COMBOBOX");
            }
            if matches!(id, BT_LIST | TASK_LIST | SCORE_LIST) && !scrollbar::install(child) {
                return Err("无法初始化设置滚动条".into());
            }
            if id == TASK_LIST
                && windows_sys::Win32::UI::Shell::SetWindowSubclass(
                    child,
                    Some(assistant::task_list_proc),
                    31,
                    owner as usize,
                ) == 0
            {
                return Err("无法初始化定时任务。".into());
            }
            if id == FOLLOW_MODE {
                panel::mark_mode(child, true);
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
        for value in settings::DRAG_STRENGTHS {
            let label = if *value == 0.0 {
                "0 倍（松手即停）".to_string()
            } else {
                format!(
                    "{value:.2} 倍{}",
                    if *value == settings::DEFAULT_DRAG_STRENGTH {
                        "（默认）"
                    } else {
                        ""
                    }
                )
            };
            SendMessageW(
                GetDlgItem(hwnd, DRAG_STRENGTH as i32),
                CB_ADDSTRING,
                0,
                wide(&label).as_ptr() as isize,
            );
        }
        let current = settings::snapshot();
        for (id, value, limit) in [
            (DRAG_DAMPING, current.drag_damping.to_string(), 10usize),
            (CUJU_WIND, current.cuju_wind.to_string(), 5usize),
            (
                DRAG_RESTITUTION,
                current.drag_restitution.to_string(),
                3usize,
            ),
        ] {
            let child = GetDlgItem(hwnd, id as i32);
            if !child.is_null() {
                SendMessageW(child, EM_SETLIMITTEXT, limit, 0);
                SetWindowTextW(child, wide(&value).as_ptr());
            }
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
        Ok(result)
    }
    pub unsafe fn show(&self, target: Option<Page>) {
        if let Some(page) = target {
            select(self.hwnd, page);
        }
        if page(self.hwnd) == Page::Cuju {
            scores::sync(self.hwnd, false);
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
    pub unsafe fn refresh(&mut self) {
        if !self.visible() || IsIconic(self.hwnd) != 0 {
            return;
        }
        match page(self.hwnd) {
            Page::Cuju => scores::sync(self.hwnd, false),
            Page::Clock => {
                let time = settings::clock();
                let today = (time.wYear, time.wMonth, time.wDay);
                let area = content::metrics(self.hwnd).clock_box(dpi(self.hwnd));
                InvalidateRect(
                    self.hwnd,
                    if self.day == Some(today) {
                        &area
                    } else {
                        null()
                    },
                    0,
                );
                self.day = Some(today);
            }
            Page::Weather => {
                let view = weather::view();
                if self.weather.as_ptr() != Arc::as_ptr(&view) {
                    self.weather = Arc::downgrade(&view);
                    InvalidateRect(self.hwnd, null(), 0);
                }
            }
            _ => {}
        }
    }
    /// 仅在天气页可见时刷新 32 DIP 的实况图标。
    pub unsafe fn animate(&self) {
        if IsWindowVisible(self.hwnd) == 0
            || IsIconic(self.hwnd) != 0
            || page(self.hwnd) != Page::Weather
            || weather::view().icon.is_none()
        {
            return;
        }
        let d = dpi(self.hwnd);
        let icon = content::metrics(self.hwnd).weather_box(d);
        InvalidateRect(self.hwnd, &icon, 0);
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
