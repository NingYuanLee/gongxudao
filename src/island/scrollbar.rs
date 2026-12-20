//! 列表滚动条的覆盖窗口：用一层自绘窗口盖住系统自带的滚动条。
use super::*;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};

pub(super) const COVER: &str = "GongxudaoScrollbarCover";

pub(super) unsafe fn install(hwnd: HWND) -> bool {
    let class = wide(COVER);
    let instance = GetModuleHandleW(null());
    let registration = WNDCLASSW {
        lpfnWndProc: Some(cover_proc),
        hInstance: instance,
        lpszClassName: class.as_ptr(),
        ..Default::default()
    };
    if RegisterClassW(&registration) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
        return false;
    }
    let cover = CreateWindowExW(
        0,
        class.as_ptr(),
        null(),
        WS_CHILD | WS_CLIPSIBLINGS,
        0,
        0,
        0,
        0,
        GetParent(hwnd),
        null_mut(),
        instance,
        hwnd,
    );
    if cover.is_null() {
        return false;
    }

    // Treat the styled scrollbar as an opaque sibling. USER32 clips the
    // native control's direct drawing against this window during tracking.
    let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
    SetWindowLongPtrW(hwnd, GWL_STYLE, style | WS_CLIPSIBLINGS as isize);
    if SetWindowSubclass(hwnd, Some(procedure), 2, cover as usize) == 0 {
        DestroyWindow(cover);
        return false;
    }
    SetPropW(hwnd, class.as_ptr(), cover);
    true
}

pub(super) unsafe fn sync(hwnd: HWND) {
    let cover = GetPropW(hwnd, wide(COVER).as_ptr());
    if !cover.is_null() {
        update(hwnd, cover);
    }
}

unsafe fn geometry(hwnd: HWND) -> Option<SCROLLBARINFO> {
    let mut bar = SCROLLBARINFO {
        cbSize: size_of::<SCROLLBARINFO>() as u32,
        ..Default::default()
    };
    (GetScrollBarInfo(hwnd, OBJID_VSCROLL, &mut bar) != 0
        && bar.rgstate[0] & (STATE_SYSTEM_INVISIBLE | STATE_SYSTEM_OFFSCREEN) == 0
        && bar.rcScrollBar.right > bar.rcScrollBar.left
        && bar.rcScrollBar.bottom > bar.rcScrollBar.top)
        .then_some(bar)
}

unsafe fn update(hwnd: HWND, cover: HWND) {
    if GetWindowLongPtrW(hwnd, GWL_STYLE) & WS_VISIBLE as isize == 0 {
        ShowWindow(cover, SW_HIDE);
        return;
    }
    let Some(bar) = geometry(hwnd) else {
        ShowWindow(cover, SW_HIDE);
        return;
    };
    let target = bar.rcScrollBar;
    let mut current = RECT::default();
    GetWindowRect(cover, &mut current);
    let coords = |r: RECT| (r.left, r.top, r.right, r.bottom);
    if coords(current) != coords(target)
        || GetWindow(cover, GW_HWNDFIRST) != cover
        || GetWindowLongPtrW(cover, GWL_STYLE) & WS_VISIBLE as isize == 0
    {
        let mut origin = POINT {
            x: target.left,
            y: target.top,
        };
        ScreenToClient(GetParent(cover), &mut origin);
        SetWindowPos(
            cover,
            HWND_TOP,
            origin.x,
            origin.y,
            target.right - target.left,
            target.bottom - target.top,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
    // 让连续的滚轮和指针消息共用一次 WM_PAINT，不在消息处理期间同步回调绘制。
    InvalidateRect(cover, null(), 0);
}

unsafe fn paint(cover: HWND, dc: HDC) {
    let hwnd = GetWindowLongPtrW(cover, GWLP_USERDATA) as HWND;
    let mut bounds = RECT::default();
    GetClientRect(cover, &mut bounds);
    let bg = if GetDlgCtrlID(hwnd) == assistant::TASK_PROMPT as i32 {
        panel::well()
    } else {
        panel::surface()
    };
    panel::solid(dc, bounds, bg);
    let Some(bar) = geometry(hwnd) else {
        return;
    };
    if bar.rgstate[0] & STATE_SYSTEM_UNAVAILABLE != 0 {
        return;
    }
    let screen = bar.rcScrollBar;

    let mut cursor = POINT::default();
    let hovered = GetCursorPos(&mut cursor) != 0 && PtInRect(&screen, cursor) != 0;
    let active = hovered || bar.rgstate[3] & STATE_SYSTEM_PRESSED != 0;
    let d = dpi(hwnd);
    let center = (bounds.left + bounds.right) / 2;
    let width = scale(if active { 7 } else { 5 }, d).max(2);
    let top = bounds.top + bar.dxyLineButton;
    let bottom = bounds.bottom - bar.dxyLineButton;
    if bottom <= top {
        return;
    }

    let thumb = if active {
        panel::secondary()
    } else {
        panel::tone(0xbdbdc3, 0x65656d)
    };
    let pill = |top, bottom, color| {
        let bounds = RECT {
            left: center - width / 2,
            right: center - width / 2 + width,
            top,
            bottom,
        };
        rounded(dc, bounds, width, color, color);
    };
    let thumb_top = (bounds.top + bar.xyThumbTop).clamp(top, bottom);
    let thumb_bottom = (bounds.top + bar.xyThumbBottom).clamp(thumb_top, bottom);
    if thumb_bottom > thumb_top {
        pill(thumb_top, thumb_bottom, thumb);
    }

    if hovered {
        let pen = CreatePen(PS_SOLID, scale(1, d).max(1), panel::secondary());
        let old = SelectObject(dc, pen);
        let arm = scale(2, d).max(1);
        for (y, direction) in [
            (bounds.top + bar.dxyLineButton / 2, -1),
            (bounds.bottom - bar.dxyLineButton / 2, 1),
        ] {
            MoveToEx(dc, center - arm, y, null_mut());
            LineTo(dc, center, y + direction * arm);
            LineTo(dc, center + arm, y);
        }
        SelectObject(dc, old);
        DeleteObject(pen);
    }
}

unsafe extern "system" fn cover_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCCREATE => {
            let create = &*(lp as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
            1
        }
        // The sibling owns pixels only. Windows still performs native scrollbar hit testing.
        WM_NCHITTEST => HTTRANSPARENT as isize,
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            paint(hwnd, dc);
            EndPaint(hwnd, &ps);
            0
        }
        WM_PRINTCLIENT => {
            paint(hwnd, wp as HDC);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    reference: usize,
) -> LRESULT {
    let cover = reference as HWND;
    if GetDlgCtrlID(hwnd) == BT_LIST as i32 {
        panel::track_row(hwnd, msg, lp, 0);
    }
    if msg == WM_NCDESTROY {
        RemovePropW(hwnd, wide(COVER).as_ptr());
        if IsWindow(cover) != 0 {
            DestroyWindow(cover);
        }
        return DefSubclassProc(hwnd, msg, wp, lp);
    }
    const BATCH: &str = "GongxudaoListBatch";
    if msg == WM_SETREDRAW {
        if wp == 0 {
            SetPropW(hwnd, wide(BATCH).as_ptr(), 1usize as HANDLE);
        } else {
            RemovePropW(hwnd, wide(BATCH).as_ptr());
        }
    }
    // 让系统计算最终位置和选择，合并系统逐像素平滑滚动产生的一系列同步重绘。
    let navigate = msg == WM_KEYDOWN
        && matches!(
            wp as u16,
            VK_UP | VK_DOWN | VK_HOME | VK_END | VK_PRIOR | VK_NEXT
        );
    if (matches!(msg, LB_SETTOPINDEX | WM_MOUSEWHEEL | WM_VSCROLL) || navigate)
        && GetDlgCtrlID(hwnd) != assistant::TASK_PROMPT as i32
        && IsWindowVisible(hwnd) != 0
        && GetPropW(hwnd, wide(BATCH).as_ptr()).is_null()
    {
        let old = SendMessageW(hwnd, LB_GETTOPINDEX, 0, 0);
        if msg == LB_SETTOPINDEX && wp as isize == old {
            return 0;
        }
        // 整行滚动只重画露出的区域。存在待绘内容、悬停、变高卡片时沿用整表重绘。
        let can_shift = !navigate
            && old >= 0
            && panel::hot(hwnd) == 0
            && GetUpdateRect(hwnd, null_mut(), 0) == 0
            && (GetDlgCtrlID(hwnd) != notification_window::LIST
                || notification_window::expanded(hwnd) == 0);
        let selected = if can_shift {
            SendMessageW(hwnd, LB_GETCURSEL, 0, 0)
        } else {
            -1
        };
        SendMessageW(hwnd, WM_SETREDRAW, 0, 0);
        let result = DefSubclassProc(hwnd, msg, wp, lp);
        SendMessageW(hwnd, WM_SETREDRAW, 1, 0);
        if can_shift && selected == SendMessageW(hwnd, LB_GETCURSEL, 0, 0) {
            let new = SendMessageW(hwnd, LB_GETTOPINDEX, 0, 0);
            let row = SendMessageW(hwnd, LB_GETITEMHEIGHT, 0, 0);
            let mut bounds = RECT::default();
            GetClientRect(hwnd, &mut bounds);
            let distance = (old - new) * row;
            if row > 0 && new >= 0 && distance.abs() < (bounds.bottom as isize) {
                ValidateRect(hwnd, null());
                if distance == 0
                    || ScrollWindowEx(
                        hwnd,
                        0,
                        distance as i32,
                        null(),
                        null(),
                        null_mut(),
                        null_mut(),
                        SW_INVALIDATE,
                    ) != 0
                {
                    return result;
                }
            }
        }
        InvalidateRect(hwnd, null(), 0);
        return result;
    }
    let result = DefSubclassProc(hwnd, msg, wp, lp);
    if matches!(
        msg,
        WM_NCPAINT
            | WM_VSCROLL
            | WM_MOUSEWHEEL
            | WM_KEYDOWN
            | WM_NCLBUTTONDOWN
            | WM_NCMOUSELEAVE
            | WM_WINDOWPOSCHANGED
            | WM_SHOWWINDOW
            | LB_SETTOPINDEX
            | EM_LINESCROLL
            | WM_SETTEXT
    ) || (msg == WM_SETREDRAW && wp != 0)
        || (msg == WM_NCMOUSEMOVE && wp == HTVSCROLL as usize)
    {
        if msg == WM_NCMOUSEMOVE {
            let mut tracking = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE | TME_NONCLIENT,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut tracking);
        }
        update(hwnd, cover);
    }
    result
}
