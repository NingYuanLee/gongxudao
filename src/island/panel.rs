//! 设置、天气、消息和剪贴板共用的界面部件。所有坐标按所在窗口的 DPI 换算。
use super::*;
use crate::icons::panels::{draw, Glyph};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};

/// 窗口表面与主岛使用同一亮暗选择。次级文字和分隔线在各自的底面上独立配色。
pub(super) fn tone(light: u32, dark: u32) -> u32 {
    let n = if crate::config::theme::is_light() {
        light
    } else {
        dark
    };
    rgb((n >> 16) & 255, (n >> 8) & 255, n & 255)
}
pub(super) fn canvas() -> u32 {
    tone(0xf5f5f7, 0x1c1c1e)
}
pub(super) fn sidebar() -> u32 {
    tone(0xececf0, 0x27272a)
}
pub(super) fn surface() -> u32 {
    tone(0xffffff, 0x2c2c2e)
}
pub(super) fn primary() -> u32 {
    tone(0x1d1d1f, 0xf5f5f7)
}
pub(super) fn secondary() -> u32 {
    tone(0x66666d, 0xb0b0b8)
}
pub(super) fn accent() -> u32 {
    tone(0x0066d6, 0x59a9ff)
}
pub(super) fn blue() -> u32 {
    tone(0x0072e8, 0x086bdf)
}
pub(super) fn danger() -> u32 {
    tone(0xcd3029, 0xff746c)
}
pub(super) fn separator() -> u32 {
    tone(0xe1e1e5, 0x424246)
}
pub(super) fn well() -> u32 {
    tone(0xededf0, 0x3b3b3e)
}
pub(super) fn selection() -> u32 {
    tone(0xe2f0ff, 0x223e5c)
}
pub(super) fn hover() -> u32 {
    tone(0xf0f5fc, 0x363c45)
}
pub(super) const WHITE: u32 = 0xffffff;

pub(super) unsafe fn solid(dc: HDC, bounds: RECT, fill: u32) {
    let old = SetDCBrushColor(dc, fill);
    FillRect(dc, &bounds, GetStockObject(DC_BRUSH));
    SetDCBrushColor(dc, old);
}

pub(super) unsafe fn divider(dc: HDC, d: u32, x: i32, y: i32, width: i32) {
    let mut r = rect(d, x, y, width, 1);
    r.bottom = r.top + 1;
    solid(dc, r, separator());
}

/// 非空的列表会独立绘制。父窗口带 WS_CLIPCHILDREN，重画整窗时直接利用系统的
/// 可见区裁剪。只在更新标题、计数或空状态时为相应区域分配临时缓冲。
pub(super) unsafe fn list_surface(
    dest: HDC,
    d: u32,
    dirty: RECT,
    empty: bool,
    paint: impl FnOnce(HDC),
) {
    if empty || dirty.bottom <= scale(65, d) {
        buffer(dest, dirty, paint);
    } else {
        paint(dest);
    }
}
/// 双缓冲只覆盖更新矩形，小图标、时钟和单行反馈无需申请整窗大小的位图。
pub(super) unsafe fn buffer(dest: HDC, dirty: RECT, paint: impl FnOnce(HDC)) {
    let (w, h) = (dirty.right - dirty.left, dirty.bottom - dirty.top);
    if w <= 0 || h <= 0 {
        return;
    }
    let dc = CreateCompatibleDC(dest);
    if dc.is_null() {
        paint(dest);
        return;
    }
    let bmp = CreateCompatibleBitmap(dest, w, h);
    if bmp.is_null() {
        DeleteDC(dc);
        paint(dest);
        return;
    }
    let old = SelectObject(dc, bmp);
    SetViewportOrgEx(dc, -dirty.left, -dirty.top, null_mut());
    paint(dc);
    SetViewportOrgEx(dc, 0, 0, null_mut());
    BitBlt(dest, dirty.left, dirty.top, w, h, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
}

pub(super) unsafe fn label(
    dc: HDC,
    d: u32,
    mut r: RECT,
    value: &str,
    style: (i32, i32, u32),
    align: u32,
) {
    if r.right <= r.left || r.bottom <= r.top || value.is_empty() {
        return;
    }
    let (size, weight, color) = style;
    let face = if value.is_ascii() {
        "Segoe UI"
    } else {
        "Microsoft YaHei UI"
    };
    let f = font(d, size, weight, face);
    let old = SelectObject(dc, f);
    SetTextColor(dc, color);
    SetBkMode(dc, TRANSPARENT as i32);
    DrawTextW(
        dc,
        wide(value).as_ptr(),
        -1,
        &mut r,
        DT_SINGLELINE | DT_NOPREFIX | DT_VCENTER | DT_END_ELLIPSIS | align,
    );
    SelectObject(dc, old);
    DeleteObject(f);
}

/// 浮窗在主岛位置不变时也会收到数据同步；无需重新排列窗口和触发 WM_SIZE。
pub(super) unsafe fn place(hwnd: HWND, target: POINT, w: i32, h: i32) {
    let mut r = RECT::default();
    GetWindowRect(hwnd, &mut r);
    if (r.left, r.top, r.right - r.left, r.bottom - r.top) != (target.x, target.y, w, h) {
        SetWindowPos(hwnd, HWND_TOPMOST, target.x, target.y, w, h, SWP_NOACTIVATE);
    }
}

pub(super) unsafe fn style(hwnd: HWND) {
    let attr = |id, n: u32| {
        windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            hwnd,
            id,
            (&n as *const u32).cast(),
            4,
        );
    };
    attr(20, (!crate::config::theme::is_light()) as u32);
    attr(33, 2);
    attr(34, tone(0xd6d6db, 0x444447));
    attr(35, canvas());
    attr(36, primary());
    RedrawWindow(
        hwnd,
        null(),
        null_mut(),
        RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_FRAME,
    );
}

pub(super) const LEAVE: u32 = 0x02a3; // WM_MOUSELEAVE
const HOT: &str = "GongxudaoPanelHover";
pub(super) unsafe fn hot(hwnd: HWND) -> usize {
    GetPropW(hwnd, wide(HOT).as_ptr()) as usize
}

pub(super) unsafe fn update_hot(hwnd: HWND, next: usize) -> bool {
    let old = hot(hwnd);
    if old == next {
        return false;
    }
    if next == 0 {
        RemovePropW(hwnd, wide(HOT).as_ptr());
    } else {
        if old == 0 {
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut t);
        }
        SetPropW(hwnd, wide(HOT).as_ptr(), next as HANDLE);
    }
    true
}

pub(super) unsafe fn track(hwnd: HWND, combo: bool) {
    SetWindowSubclass(hwnd, Some(control), 11, combo as usize);
}

unsafe extern "system" fn control(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    combo: usize,
) -> LRESULT {
    match msg {
        WM_SETCURSOR if IsWindowEnabled(hwnd) != 0 => {
            SetCursor(LoadCursorW(null_mut(), IDC_HAND));
            return 1;
        }
        WM_MOUSEMOVE | LEAVE | WM_CANCELMODE | WM_NCDESTROY => {
            if update_hot(hwnd, (msg == WM_MOUSEMOVE) as usize) && msg != WM_NCDESTROY {
                InvalidateRect(hwnd, null(), 0);
            }
        }
        WM_PAINT | WM_PRINTCLIENT if combo != 0 => {
            let mut ps = PAINTSTRUCT::default();
            let dc = if msg == WM_PAINT {
                BeginPaint(hwnd, &mut ps)
            } else {
                wp as HDC
            };
            let mut r = RECT::default();
            GetClientRect(hwnd, &mut r);
            if !dc.is_null() {
                buffer(dc, r, |dc| paint_combo(hwnd, dc, r));
            }
            if msg == WM_PAINT {
                EndPaint(hwnd, &ps);
            }
            return 0;
        }
        WM_ERASEBKGND if combo != 0 => return 1,
        WM_SETFOCUS | WM_KILLFOCUS | CB_SETCURSEL | CB_SHOWDROPDOWN | WM_KEYDOWN | WM_LBUTTONUP
            if combo != 0 =>
        {
            let result = DefSubclassProc(hwnd, msg, wp, lp);
            InvalidateRect(hwnd, null(), 0);
            return result;
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

unsafe fn paint_combo(hwnd: HWND, dc: HDC, mut r: RECT) {
    let d = dpi(hwnd);
    let focus = GetFocus() == hwnd || SendMessageW(hwnd, CB_GETDROPPEDSTATE, 0, 0) != 0;
    let fill = if hot(hwnd) > 0 {
        tone(0xe5e5eb, 0x4a4a51)
    } else {
        well()
    };
    solid(dc, r, surface());
    rounded(
        dc,
        r,
        scale(13, d),
        fill,
        if focus { accent() } else { fill },
    );
    let side = scale(14, d);
    let x = r.right - side - scale(7, d);
    draw(
        dc,
        x,
        (r.bottom - side) / 2,
        side,
        Glyph::Selector,
        fill,
        Some(if focus { accent() } else { secondary() }),
    );
    r.left += scale(9, d);
    r.right = x - scale(3, d);
    label(dc, d, r, &window_text(hwnd), (13, 400, primary()), DT_LEFT);
}

/// 鼠标高亮只覆盖旧行与新行。行号同时携带末端操作区标志，滚动后重置。
pub(super) unsafe fn track_row(list: HWND, msg: u32, lp: LPARAM, action_width: i32) {
    if !matches!(
        msg,
        WM_MOUSEMOVE
            | LEAVE
            | WM_MOUSEWHEEL
            | WM_VSCROLL
            | LB_RESETCONTENT
            | LB_SETTOPINDEX
            | WM_NCDESTROY
    ) {
        return;
    }
    let old = hot(list);
    let mut next = 0;
    let mut r = RECT::default();
    if msg == WM_MOUSEMOVE {
        let result = SendMessageW(list, LB_ITEMFROMPOINT, 0, lp) as usize;
        let pt = pointer_point(lp);
        if result >> 16 == 0
            && SendMessageW(list, LB_GETITEMRECT, result, (&mut r as *mut RECT) as isize)
                != LB_ERR as isize
            && PtInRect(&r, pt) != 0
        {
            next = (result + 1) * 2 + (pt.x >= r.right - scale(action_width, dpi(list))) as usize;
        }
    }
    if update_hot(list, next) && msg != WM_NCDESTROY {
        for state in [old, next] {
            if state >= 2
                && SendMessageW(
                    list,
                    LB_GETITEMRECT,
                    state / 2 - 1,
                    (&mut r as *mut RECT) as isize,
                ) != LB_ERR as isize
            {
                InvalidateRect(list, &r, 0);
            }
        }
    }
}

pub(super) unsafe fn close(dc: HDC, d: u32, r: RECT, base: u32, hovered: bool, focus: bool) {
    let s = scale(25, d).min(r.right - r.left).min(r.bottom - r.top);
    let x = (r.left + r.right - s) / 2;
    let y = (r.top + r.bottom - s) / 2;
    solid(dc, r, base);
    let color = if hovered {
        tone(0xdadade, 0x55555b)
    } else {
        tone(0xe6e6eb, 0x3c3c40)
    };
    rounded(
        dc,
        RECT {
            left: x,
            top: y,
            right: x + s,
            bottom: y + s,
        },
        s,
        color,
        if focus { accent() } else { color },
    );
    let size = scale(16, d);
    let gap = (s - size) / 2;
    draw(
        dc,
        x + gap,
        y + gap,
        size,
        Glyph::Close,
        color,
        Some(if hovered { primary() } else { secondary() }),
    );
}

pub(super) unsafe fn mark_mode(hwnd: HWND, active: bool) {
    if !hwnd.is_null() && GetWindowLongPtrW(hwnd, GWLP_USERDATA) != active as isize {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, active as isize);
        InvalidateRect(hwnd, null(), 0);
    }
}
pub(super) unsafe fn paint_button(item: &DRAWITEMSTRUCT) {
    let h = item.hwndItem;
    let id = item.CtlID as usize;
    let d = dpi(h);
    let disabled = item.itemState & ODS_DISABLED != 0;
    let pressed = item.itemState & ODS_SELECTED != 0;
    let focus = item.itemState & (ODS_FOCUS | ODS_NOFOCUSRECT) == ODS_FOCUS;
    let hovered = !disabled && hot(h) != 0;
    let r = item.rcItem;
    let name = window_text(h);
    let dc = item.hDC;
    if (NAV_FIRST..NAV_FIRST + settings_window::PAGE_COUNT).contains(&id) {
        let selected = settings_window::page(GetParent(h)) as usize == id - NAV_FIRST;
        let fill = if pressed {
            tone(0x0063cb, 0x035cc0)
        } else if selected {
            blue()
        } else if hovered {
            tone(0xdfdfe5, 0x38383b)
        } else {
            sidebar()
        };
        let color = if selected || pressed {
            WHITE
        } else {
            primary()
        };
        let glyphs = [
            Glyph::Sliders,
            Glyph::Appearance,
            Glyph::Paw,
            Glyph::Clock,
            Glyph::Weather,
            Glyph::Bluetooth,
            Glyph::Tasks,
            Glyph::Bell,
            Glyph::Clipboard,
            Glyph::Cuju,
        ];
        solid(dc, r, sidebar());
        if fill != sidebar() || focus {
            rounded(
                dc,
                r,
                scale(14, d),
                fill,
                if focus { accent() } else { fill },
            );
        }
        let s = scale(22, d);
        draw(
            dc,
            scale(10, d),
            (r.bottom - s) / 2,
            s,
            glyphs[id - NAV_FIRST],
            fill,
            None,
        );
        let mut t = r;
        t.left = scale(42, d);
        label(
            dc,
            d,
            t,
            &name,
            (14, if selected { 600 } else { 400 }, color),
            DT_LEFT,
        );
        return;
    }
    if name == "×" {
        close(dc, d, r, canvas(), hovered || pressed, focus);
        return;
    }
    let is_clear = id == clipboard_window::CLEAR as usize
        || id == CLIPBOARD_CLEAR
        || id == SCORE_CLEAR && name != "撤销清空";
    let flat = is_clear
        || id == SCORE_CLEAR
        || id == notification_window::ALL as usize
        || id == WEATHER_SOURCE;
    let mode_button = matches!(
        id,
        FOLLOW_MODE | NOTIFICATION_MODE | PET_ACTIONS | CUJU_MODE
    );
    let main = matches!(id, ADD_TASK | EDIT_SAVE | WEATHER_REFRESH)
        || ((mode_button || (LEVEL_FIRST..=LEVEL_LAST).contains(&id))
            && GetWindowLongPtrW(h, GWLP_USERDATA) != 0);
    let outer = if id == clipboard_window::CLEAR as usize
        || id == notification_window::ALL as usize
        || (LEVEL_FIRST..=LEVEL_LAST).contains(&id)
        || id == EDIT_SAVE
    {
        canvas()
    } else {
        surface()
    };
    let (fill, color) = if disabled {
        (if flat { outer } else { well() }, secondary())
    } else if main {
        (
            if pressed {
                rgb(0, 76, 165)
            } else if hovered {
                rgb(0, 126, 249)
            } else {
                blue()
            },
            WHITE,
        )
    } else if flat {
        (
            if pressed {
                tone(0xdbdbe0, 0x505054)
            } else if hovered {
                well()
            } else {
                outer
            },
            if is_clear { danger() } else { accent() },
        )
    } else {
        (
            if pressed {
                tone(0xdcdce0, 0x505054)
            } else if hovered {
                tone(0xe3e3e8, 0x48484e)
            } else {
                well()
            },
            primary(),
        )
    };
    solid(dc, r, outer);
    rounded(
        dc,
        r,
        scale(14, d),
        fill,
        if focus { accent() } else { fill },
    );
    let glyph = match id {
        WEATHER_SOURCE => Some(Glyph::Arrow),
        _ if mode_button => Some(Glyph::Expanded),
        _ if id == clipboard_window::CLEAR as usize => Some(Glyph::Trash),
        _ if id == notification_window::ALL as usize => Some(Glyph::Check),
        _ => None,
    };
    let mut t = r;
    if let Some(glyph) = glyph {
        let side = scale(15, d);
        let x = if mode_button || id == WEATHER_SOURCE {
            t.right -= side;
            r.right - side - scale(8, d)
        } else {
            t.left += side;
            scale(8, d)
        };
        draw(dc, x, (r.bottom - side) / 2, side, glyph, fill, Some(color));
    }
    label(
        dc,
        d,
        t,
        &name,
        (13, if main || flat { 600 } else { 400 }, color),
        DT_CENTER,
    );
}

/// 列表承载系统滚动条，分组外框额外留出圆角。按物理像素分配整行，避免尾行切字。
pub(super) struct ListFrame {
    pub inner: RECT,
    pub outer: RECT,
    pub row: i32,
}
impl ListFrame {
    pub fn new(bounds: RECT, d: u32, top: i32, row: i32) -> Self {
        let row = scale(row, d).clamp(1, 255);
        let pad = scale(8, d);
        let available = (bounds.bottom - scale(55, d) - scale(top, d)).max(1);
        let height = if available < row {
            available
        } else {
            available / row * row
        };
        let inner = RECT {
            left: scale(18, d),
            right: bounds.right - scale(18, d),
            top: scale(top, d),
            bottom: scale(top, d) + height,
        };
        let outer = RECT {
            left: scale(12, d),
            right: bounds.right - scale(12, d),
            top: inner.top - pad,
            bottom: inner.bottom + pad,
        };
        Self { inner, outer, row }
    }
    pub unsafe fn layout(&self, list: HWND) {
        let r = self.inner;
        SetWindowPos(
            list,
            null_mut(),
            r.left,
            r.top,
            (r.right - r.left).max(1),
            r.bottom - r.top,
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
    }
    pub unsafe fn draw(&self, dc: HDC, d: u32, empty: Option<(Glyph, &str, &str)>) {
        rounded(dc, self.outer, scale(26, d), surface(), separator());
        let Some((icon, title, detail)) = empty else {
            return;
        };
        let midx = (self.inner.left + self.inner.right) / 2;
        let midy = (self.inner.top + self.inner.bottom) / 2;
        let size = scale(40, d);
        if self.inner.bottom - self.inner.top > scale(126, d) {
            draw(
                dc,
                midx - size / 2,
                midy - scale(56, d),
                size,
                icon,
                surface(),
                Some(secondary()),
            );
        }
        let band = |y: i32, h: i32| RECT {
            top: midy + scale(y, d),
            bottom: midy + scale(y + h, d),
            ..self.inner
        };
        label(dc, d, band(-5, 26), title, (16, 600, primary()), DT_CENTER);
        label(
            dc,
            d,
            band(24, 22),
            detail,
            (12, 400, secondary()),
            DT_CENTER,
        );
    }
}

pub(super) unsafe fn row_color(item: &DRAWITEMSTRUCT) -> (u32, bool) {
    let state = hot(item.hwndItem);
    let hovered = state / 2 == item.itemID as usize + 1;
    let selected = item.itemState & ODS_SELECTED != 0 && GetFocus() == item.hwndItem;
    (
        if selected {
            selection()
        } else if hovered {
            hover()
        } else {
            surface()
        },
        hovered && state % 2 == 1,
    )
}

pub(super) unsafe fn row_action(dc: HDC, d: u32, r: RECT, fill: u32, hot: bool, destructive: bool) {
    let side = scale(20, d);
    let x = r.right - scale(17, d) - side / 2;
    let y = (r.top + r.bottom - side) / 2;
    let base = if hot && destructive {
        tone(0xffe8e6, 0x602f32)
    } else if hot {
        selection()
    } else {
        well()
    };
    let color = if hot && destructive {
        danger()
    } else if hot {
        accent()
    } else {
        secondary()
    };
    let size = scale(14, d);
    let gap = (side - size) / 2;
    if base != fill {
        rounded(
            dc,
            RECT {
                left: x,
                top: y,
                right: x + side,
                bottom: y + side,
            },
            side,
            base,
            base,
        );
    }
    draw(dc, x + gap, y + gap, size, Glyph::Close, base, Some(color));
}

/// 只有版本变化才更新列表。由本窗口发起的操作也同步版本，避免下一秒做第二次刷新。
const REVISION: &str = "GongxudaoListRevision";
pub(super) unsafe fn forget(hwnd: HWND) {
    RemovePropW(hwnd, wide(REVISION).as_ptr());
}
pub(super) unsafe fn remember(hwnd: HWND, revision: u64) {
    SetPropW(
        hwnd,
        wide(REVISION).as_ptr(),
        revision.wrapping_add(1) as HANDLE,
    );
}
pub(super) unsafe fn current(hwnd: HWND, revision: u64) -> bool {
    GetPropW(hwnd, wide(REVISION).as_ptr()) as usize == revision.wrapping_add(1) as usize
}
