//! Native owned flyouts for the message list and the pet's speech bubble.
use super::*;
use crate::notify::notifications;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
pub(super) const LIST: i32 = 901;
pub(super) const DETAILS: i32 = 902;
pub(super) const ALL: i32 = 904;
const CLOSE: i32 = 905;

pub(super) fn anchor(
    body: RECT,
    work: RECT,
    w: i32,
    h: i32,
    gap: i32,
    edge: Option<crate::config::dock::Edge>,
) -> POINT {
    let (x, y) = match edge {
        Some(crate::config::dock::Edge::Left) => (body.right + gap, body.top),
        Some(crate::config::dock::Edge::Right) => (body.left - w - gap, body.top),
        Some(crate::config::dock::Edge::Bottom) => (body.right - w, body.top - h - gap),
        _ => (
            body.right - w,
            if body.bottom + h + gap <= work.bottom {
                body.bottom + gap
            } else {
                body.top - h - gap
            },
        ),
    };
    POINT {
        x: x.clamp(work.left, (work.right - w).max(work.left)),
        y: y.clamp(work.top, (work.bottom - h).max(work.top)),
    }
}
unsafe fn position(hwnd: HWND, owner: HWND, bubble: bool) {
    let d = dpi(owner);
    let work = crate::island::dock::work_area(owner);
    let mut bounds = RECT::default();
    GetWindowRect(owner, &mut bounds);
    let body = crate::shell::silhouette::body_rect(bounds, d);
    let (w, h) = if bubble {
        (scale(210, d), scale(48, d))
    } else {
        (
            scale(380, d).min(work.right - work.left),
            scale(470, d).min(work.bottom - work.top),
        )
    };
    let mut target = anchor(
        body,
        work,
        w,
        h,
        scale(8, d),
        crate::island::dock::shape_edge(),
    );
    if bubble
        && !matches!(
            crate::island::dock::shape_edge(),
            Some(crate::config::dock::Edge::Left | crate::config::dock::Edge::Right)
        )
    {
        target.x = (body.left + scale(12, d)).clamp(work.left, (work.right - w).max(work.left));
    }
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
fn received(time: std::time::SystemTime) -> String {
    unsafe {
        let ticks = time
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            .saturating_add(11_644_473_600)
            * 10_000_000;
        let utc = FILETIME {
            dwLowDateTime: ticks as u32,
            dwHighDateTime: (ticks >> 32) as u32,
        };
        let mut universal = SYSTEMTIME::default();
        let mut t = SYSTEMTIME::default();
        windows_sys::Win32::System::Time::FileTimeToSystemTime(&utc, &mut universal);
        windows_sys::Win32::System::Time::SystemTimeToTzSpecificLocalTimeEx(
            null(),
            &universal,
            &mut t,
        );
        format!(
            "{:02}-{:02} {:02}:{:02}",
            t.wMonth, t.wDay, t.wHour, t.wMinute
        )
    }
}
const EXPANDED: &str = "GongxudaoExpandedNotice";
const ROW_HEIGHT: i32 = 52;
/// USER32 把列表框行高存放在一个字节里：`LB_SETITEMHEIGHT` 传入超过 255 的值会
/// 返回 `LB_ERR`（ERROR_INVALID_PARAMETER），`WM_MEASUREITEM` 给出的高度则按 256
/// 取模。实测 255 可以设置、256 被拒绝、1444 变成 164，所以更高的卡片必须切成
/// 若干连续的行；这些行共用同一个消息 id，视觉上仍是一张卡片。
const MAX_ITEM: i32 = 255;

/// 把一张卡片的高度切成若干行：首行放标题，其余行均分正文，每行都不超过 255。
fn split_card(card: i32, head: i32) -> Vec<i32> {
    if card <= MAX_ITEM {
        return vec![card.max(1)];
    }
    let first = head.clamp(1, MAX_ITEM);
    let rest = card - first;
    let count = (rest + MAX_ITEM - 1) / MAX_ITEM;
    let (base, extra) = (rest / count, rest % count);
    let mut rows = Vec::with_capacity(count as usize + 1);
    rows.push(first);
    for index in 0..count {
        rows.push(if index < extra { base + 1 } else { base });
    }
    rows
}

unsafe fn expanded(list: HWND) -> usize {
    GetPropW(list, wide(EXPANDED).as_ptr()) as usize
}

unsafe fn item_data(list: HWND, index: isize) -> isize {
    SendMessageW(list, LB_GETITEMDATA, index as usize, 0)
}

unsafe fn item_rect(list: HWND, index: isize) -> RECT {
    let mut rect = RECT::default();
    if SendMessageW(
        list,
        LB_GETITEMRECT,
        index as usize,
        &mut rect as *mut RECT as isize,
    ) == LB_ERR as isize
    {
        GetClientRect(list, &mut rect);
    }
    rect
}

/// 详情框铺满整张展开卡片：卡片可能由多行组成，所以从首行标题下沿一直铺到末行。
unsafe fn place_details(list: HWND) {
    let details = GetDlgItem(list, DETAILS);
    let id = expanded(list);
    let count = SendMessageW(list, LB_GETCOUNT, 0, 0);
    let first = (0..count).find(|&index| id != 0 && item_data(list, index) == id as isize);
    let Some(first) = first else {
        ShowWindow(details, SW_HIDE);
        return;
    };
    let mut last = first;
    while last + 1 < count && item_data(list, last + 1) == id as isize {
        last += 1;
    }
    let head = item_rect(list, first);
    let tail = item_rect(list, last);
    let d = dpi(list);
    let top = head.top + scale(ROW_HEIGHT, d);
    SetWindowPos(
        details,
        null_mut(),
        scale(25, d),
        top,
        (head.right - scale(40, d)).max(1),
        (tail.bottom - top - scale(8, d)).max(1),
        SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
}

unsafe fn change_row(list: HWND, index: usize, mark_read: bool) {
    let id = SendMessageW(list, LB_GETITEMDATA, index, 0);
    if id <= 0 {
        return;
    }
    let owner = GetParent(list);
    if mark_read {
        if notifications::read(id as u64) {
            refresh(owner);
            PostMessageW(GetWindow(owner, GW_OWNER), NOTICES_CHANGED, 0, 0);
        }
    } else {
        let next = if expanded(list) == id as usize {
            0
        } else {
            id as usize
        };
        SetPropW(list, wide(EXPANDED).as_ptr(), next as HANDLE);
        refresh(owner);
    }
}

unsafe extern "system" fn list_proc(
    list: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if msg == WM_LBUTTONUP {
        let hit = SendMessageW(list, LB_ITEMFROMPOINT, 0, lp) as u32;
        let index = (hit & 0xffff) as usize;
        let mut row = RECT::default();
        let valid = hit >> 16 == 0
            && SendMessageW(list, LB_GETITEMRECT, index, &mut row as *mut RECT as isize)
                != LB_ERR as isize;
        let result = DefSubclassProc(list, msg, wp, lp);
        let x = lp as i16 as i32;
        let y = (lp >> 16) as i16 as i32;
        let d = dpi(list);
        if valid && y >= row.top && y < row.top + scale(ROW_HEIGHT, d) {
            change_row(list, index, x >= row.right - scale(36, d));
        }
        return result;
    }
    if msg == WM_KEYDOWN && (wp == VK_RETURN as usize || wp == VK_DELETE as usize) {
        let index = SendMessageW(list, LB_GETCURSEL, 0, 0);
        if index >= 0 {
            change_row(list, index as usize, wp == VK_DELETE as usize);
        }
        return 0;
    }
    if matches!(msg, WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT) {
        return SendMessageW(GetParent(list), msg, wp, lp);
    }
    if matches!(
        msg,
        WM_VSCROLL | WM_MOUSEWHEEL | WM_KEYDOWN | LB_SETTOPINDEX
    ) {
        let result = DefSubclassProc(list, msg, wp, lp);
        place_details(list);
        return result;
    }
    if msg == WM_NCDESTROY {
        RemovePropW(list, wide(EXPANDED).as_ptr());
    }
    DefSubclassProc(list, msg, wp, lp)
}

unsafe fn refresh(hwnd: HWND) {
    let snapshot = notifications::snapshot();
    let list = GetDlgItem(hwnd, LIST);
    let selected = SendMessageW(list, LB_GETCURSEL, 0, 0);
    let old = item_data(list, selected);
    let expanded_id = expanded(list);
    let details = GetDlgItem(list, DETAILS);
    let d = dpi(list);
    let top = SendMessageW(list, LB_GETTOPINDEX, 0, 0).max(0);
    SendMessageW(list, WM_SETREDRAW, 0, 0);
    SendMessageW(list, LB_RESETCONTENT, 0, 0);
    let mut selection = 0;
    for message in snapshot.messages.iter() {
        let row = SendMessageW(
            list,
            LB_ADDSTRING,
            0,
            wide(&message.title).as_ptr() as isize,
        );
        SendMessageW(list, LB_SETITEMDATA, row as usize, message.id as isize);
        if message.id as isize == old {
            selection = row;
        }
        if message.id as usize != expanded_id {
            SendMessageW(
                list,
                LB_SETITEMHEIGHT,
                row as usize,
                scale(ROW_HEIGHT, d) as isize,
            );
            continue;
        }
        let body = if message.body.trim().is_empty() {
            "（无正文）".into()
        } else {
            message.body.replace("\r\n", "\n").replace("\n", "\r\n")
        };
        if window_text(details) != body {
            SetWindowTextW(details, wide(&body).as_ptr());
        }
        // 详情框按自己的宽度换行，这里量得略窄一些，卡片就不会比正文需要的行数矮。
        let width = (item_rect(list, row).right - scale(40, d)).max(1);
        let mut bounds = RECT {
            right: (width - scale(6, d)).max(1),
            ..Default::default()
        };
        let dc = GetDC(list);
        let previous = SelectObject(dc, SendMessageW(details, WM_GETFONT, 0, 0) as HGDIOBJ);
        DrawTextW(
            dc,
            wide(&body).as_ptr(),
            -1,
            &mut bounds,
            DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX,
        );
        SelectObject(dc, previous);
        ReleaseDC(list, dc);
        let head = scale(ROW_HEIGHT, d);
        let card = head + (bounds.bottom + scale(6, d)).max(scale(22, d)) + scale(8, d);
        for (index, height) in split_card(card, head).into_iter().enumerate() {
            let target = if index == 0 {
                row
            } else {
                let extra = SendMessageW(list, LB_ADDSTRING, 0, wide("").as_ptr() as isize);
                SendMessageW(list, LB_SETITEMDATA, extra as usize, message.id as isize);
                extra
            };
            SendMessageW(list, LB_SETITEMHEIGHT, target as usize, height as isize);
        }
    }
    if !snapshot
        .messages
        .iter()
        .any(|m| m.id as usize == expanded_id)
    {
        RemovePropW(list, wide(EXPANDED).as_ptr());
    }
    if !snapshot.messages.is_empty() {
        SendMessageW(list, LB_SETCURSEL, selection as usize, 0);
        SendMessageW(list, LB_SETTOPINDEX, top as usize, 0);
    }
    ShowWindow(
        list,
        if snapshot.messages.is_empty() {
            SW_HIDE
        } else {
            SW_SHOWNA
        },
    );
    EnableWindow(GetDlgItem(hwnd, ALL), (snapshot.unread > 0) as i32);
    SendMessageW(list, WM_SETREDRAW, 1, 0);
    place_details(list);
    scrollbar::sync(list);
    InvalidateRect(hwnd, null(), 0);
    InvalidateRect(list, null(), 0);
}
unsafe fn layout(hwnd: HWND) {
    if GetDlgItem(hwnd, LIST).is_null() {
        return;
    }
    let d = dpi(hwnd);
    let mut r = RECT::default();
    GetClientRect(hwnd, &mut r);
    let (w, h) = (r.right * 96 / d as i32, r.bottom * 96 / d as i32);
    if GetPropW(hwnd, wide("GongxudaoNoticeDpi").as_ptr()) as usize != d as usize {
        let old = GetPropW(hwnd, wide("GongxudaoNoticeFont").as_ptr()) as HFONT;
        let font = font(d, 12, 400, "Microsoft YaHei UI");
        SetPropW(hwnd, wide("GongxudaoNoticeFont").as_ptr(), font);
        SetPropW(
            hwnd,
            wide("GongxudaoNoticeDpi").as_ptr(),
            d as usize as HANDLE,
        );
        for id in [LIST, ALL, CLOSE] {
            SendMessageW(GetDlgItem(hwnd, id), WM_SETFONT, font as usize, 1);
        }
        SendMessageW(
            GetDlgItem(GetDlgItem(hwnd, LIST), DETAILS),
            WM_SETFONT,
            font as usize,
            1,
        );
        if !old.is_null() {
            DeleteObject(old);
        }
    }
    for (id, x, y, cw, ch) in [
        (CLOSE, w - 46, 15, 30, 28),
        (LIST, 16, 88, w - 32, (h - 150).max(1)),
        (ALL, 16, h - 46, 112, 30),
    ] {
        SetWindowPos(
            GetDlgItem(hwnd, id),
            null_mut(),
            scale(x, d),
            scale(y, d),
            scale(cw, d),
            scale(ch, d),
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
    }
    refresh(hwnd);
}
unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    let mut area = RECT::default();
    GetClientRect(hwnd, &mut area);
    let brush = CreateSolidBrush(bg());
    FillRect(dc, &area, brush);
    DeleteObject(brush);
    let d = dpi(hwnd);
    let w = area.right * 96 / d as i32;
    let snapshot = notifications::snapshot();
    text(dc, d, 18, 15, "消息", 22, ink(), "Microsoft YaHei UI", 600);
    line(
        dc,
        d,
        18,
        51,
        w - 36,
        &format!("{} 条未读 · 本次运行的消息", snapshot.unread),
        11,
        muted(),
    );
    if snapshot.messages.is_empty() {
        line(dc, d, 26, 112, w - 52, "还没有消息", 16, ink());
        line(
            dc,
            d,
            26,
            145,
            w - 52,
            "收到消息后，会由序仔在这里为你保留。",
            11,
            muted(),
        );
    }
    EndPaint(hwnd, &ps);
}
unsafe fn row(item: &DRAWITEMSTRUCT) {
    if item.itemID == u32::MAX {
        return;
    }
    let snapshot = notifications::snapshot();
    let Some(m) = snapshot
        .messages
        .iter()
        .find(|m| m.id == item.itemData as u64)
    else {
        return;
    };
    let d = dpi(item.hwndItem);
    // 一张展开的卡片可能由多行组成：后续行只铺正文底色，标题与按钮只画在首行。
    let continuation = item.itemID > 0
        && item_data(item.hwndItem, item.itemID as isize - 1) == item.itemData as isize;
    let fill = if continuation || item.itemState & ODS_SELECTED == 0 {
        bg()
    } else {
        field()
    };
    let brush = CreateSolidBrush(fill);
    FillRect(item.hDC, &item.rcItem, brush);
    DeleteObject(brush);
    if continuation {
        return;
    }
    let top = item.rcItem.top * 96 / d as i32;
    let width = (item.rcItem.right - item.rcItem.left) * 96 / d as i32;
    text(
        item.hDC,
        d,
        8,
        top + 5,
        if m.unread { "●" } else { "·" },
        10,
        if m.unread { jade() } else { muted() },
        "Segoe UI",
        400,
    );
    line(
        item.hDC,
        d,
        25,
        top + 3,
        width - 66,
        &format!("{} · {}", m.source, m.title),
        12,
        ink(),
    );
    line(
        item.hDC,
        d,
        25,
        top + 27,
        width - 66,
        &received(m.created),
        10,
        muted(),
    );
    text(
        item.hDC,
        d,
        width - 53,
        top + 8,
        if expanded(item.hwndItem) == m.id as usize {
            "⌃"
        } else {
            "⌄"
        },
        13,
        muted(),
        "Segoe UI",
        400,
    );
    if m.unread {
        rounded(
            item.hDC,
            rect(d, width - 33, top + 6, 28, 28),
            scale(10, d),
            information::tint(jade(), 0.1),
            information::tint(jade(), 0.1),
        );
        information::aligned_label(
            item.hDC,
            d,
            width - 33,
            top + 6,
            28,
            28,
            "×",
            information::SECONDARY,
            jade(),
            DT_CENTER,
        );
    }
}
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_SIZE => {
            layout(hwnd);
            0
        }
        WM_DPICHANGED => {
            position(hwnd, GetWindow(hwnd, GW_OWNER), false);
            layout(hwnd);
            0
        }
        WM_MEASUREITEM if lp != 0 => {
            (*(lp as *mut MEASUREITEMSTRUCT)).itemHeight =
                scale(ROW_HEIGHT, dpi(hwnd)).clamp(1, MAX_ITEM) as u32;
            1
        }
        WM_DRAWITEM if lp != 0 => {
            let item = &*(lp as *const DRAWITEMSTRUCT);
            if item.CtlID == LIST as u32 {
                row(item);
            } else {
                super::paint_button(item);
            }
            1
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let dc = wp as HDC;
            SetBkColor(dc, bg());
            SetTextColor(dc, ink());
            SetDCBrushColor(dc, bg());
            GetStockObject(DC_BRUSH) as LRESULT
        }
        WM_COMMAND => {
            let id = (wp & 0xffff) as i32;
            match id {
                ALL => {
                    notifications::read_all();
                    refresh(hwnd);
                    PostMessageW(GetWindow(hwnd, GW_OWNER), NOTICES_CHANGED, 0, 0);
                }
                CLOSE => {
                    ShowWindow(hwnd, SW_HIDE);
                }
                _ => {}
            }
            0
        }
        WM_KEYDOWN if wp == VK_ESCAPE as usize => {
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        WM_CLOSE => {
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        WM_NCDESTROY => {
            let font = RemovePropW(hwnd, wide("GongxudaoNoticeFont").as_ptr()) as HFONT;
            if !font.is_null() {
                DeleteObject(font);
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
pub struct Window {
    pub hwnd: HWND,
    owner: HWND,
    revision: u64,
}
impl Window {
    pub unsafe fn new(owner: HWND) -> Result<Self, String> {
        let class = wide("GongxudaoNotifications");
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
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class.as_ptr(),
            wide("共序岛 · 消息").as_ptr(),
            WS_POPUP | WS_BORDER | WS_CLIPCHILDREN,
            0,
            0,
            380,
            470,
            owner,
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let result = Self {
            hwnd,
            owner,
            revision: u64::MAX,
        };
        let font = font(dpi(owner), 12, 400, "Microsoft YaHei UI");
        SetPropW(hwnd, wide("GongxudaoNoticeFont").as_ptr(), font);
        SetPropW(
            hwnd,
            wide("GongxudaoNoticeDpi").as_ptr(),
            dpi(owner) as usize as HANDLE,
        );
        for (id, class, label, flags) in [
            (CLOSE, "BUTTON", "×", BS_OWNERDRAW as u32),
            (ALL, "BUTTON", "全部已读", BS_OWNERDRAW as u32),
            (
                LIST,
                "LISTBOX",
                "",
                LBS_NOTIFY as u32
                    | LBS_OWNERDRAWVARIABLE as u32
                    | LBS_HASSTRINGS as u32
                    | LBS_NOINTEGRALHEIGHT as u32
                    | WS_VSCROLL
                    | WS_CLIPCHILDREN,
            ),
            (
                DETAILS,
                "EDIT",
                "",
                ES_MULTILINE as u32 | ES_READONLY as u32,
            ),
        ] {
            let parent = if id == DETAILS {
                GetDlgItem(hwnd, LIST)
            } else {
                hwnd
            };
            let visibility = if id == DETAILS { 0 } else { WS_VISIBLE };
            let child = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(label).as_ptr(),
                WS_CHILD | visibility | WS_TABSTOP | flags,
                0,
                0,
                1,
                1,
                parent,
                id as HMENU,
                instance,
                null(),
            );
            if child.is_null() {
                return Err(std::io::Error::last_os_error().to_string());
            }
            SendMessageW(child, WM_SETFONT, font as usize, 1);
        }
        if SetWindowSubclass(GetDlgItem(hwnd, LIST), Some(list_proc), 1, 0) == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let list = GetDlgItem(hwnd, LIST);
        if !scrollbar::install(list) {
            return Err("无法初始化消息滚动条".into());
        }
        position(hwnd, owner, false);
        layout(hwnd);
        style(hwnd);
        Ok(result)
    }
    pub unsafe fn sync(&mut self) {
        let revision = notifications::snapshot().revision;
        if revision != self.revision {
            refresh(self.hwnd);
            self.revision = revision;
        }
        if self.visible() {
            position(self.hwnd, self.owner, false);
        }
    }
    pub unsafe fn show(&mut self, activate: bool) {
        self.sync();
        position(self.hwnd, self.owner, false);
        ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        if IsWindowVisible(self.hwnd) == 0 {
            ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
        if activate {
            SetForegroundWindow(self.hwnd);
        }
    }
    pub unsafe fn hide(&self) {
        ShowWindow(self.hwnd, SW_HIDE);
    }
    pub unsafe fn visible(&self) -> bool {
        IsWindowVisible(self.hwnd) != 0
    }
    pub unsafe fn theme(&self) {
        style(self.hwnd);
        RedrawWindow(
            self.hwnd,
            null(),
            null_mut(),
            RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN,
        );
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

unsafe fn paint_bubble(hwnd: HWND, dc: HDC) {
    let mut r = RECT::default();
    GetClientRect(hwnd, &mut r);
    let brush = CreateSolidBrush(bg());
    FillRect(dc, &r, brush);
    DeleteObject(brush);
    let d = dpi(hwnd);
    let f = font(d, 14, 600, "Microsoft YaHei UI");
    let old = SelectObject(dc, f);
    SetTextColor(dc, jade());
    SetBkMode(dc, TRANSPARENT as i32);
    DrawTextW(
        dc,
        wide(notifications::ANNOUNCEMENT).as_ptr(),
        -1,
        &mut r,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    SelectObject(dc, old);
    DeleteObject(f);
}
unsafe extern "system" fn bubble_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_PAINT {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        paint_bubble(hwnd, dc);
        EndPaint(hwnd, &ps);
        return 0;
    }
    if msg == WM_PRINTCLIENT || msg == WM_PRINT {
        paint_bubble(hwnd, wp as HDC);
        return 0;
    }
    if msg == WM_ERASEBKGND {
        return 1;
    }
    if msg == WM_NCHITTEST {
        return HTTRANSPARENT as isize;
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
pub struct Bubble {
    pub hwnd: HWND,
    owner: HWND,
}
impl Bubble {
    pub unsafe fn new(owner: HWND) -> Result<Self, String> {
        let class = wide("GongxudaoAnnouncement");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(bubble_proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
            class.as_ptr(),
            wide("共序岛 · 新消息").as_ptr(),
            WS_POPUP | WS_BORDER,
            0,
            0,
            1,
            1,
            owner,
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        style(hwnd);
        Ok(Self { hwnd, owner })
    }
    pub unsafe fn update(&self, visible: bool) {
        if visible {
            position(self.hwnd, self.owner, true);
            if IsWindowVisible(self.hwnd) == 0 {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                if IsWindowVisible(self.hwnd) == 0 {
                    ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                }
                UpdateWindow(self.hwnd);
            }
        } else if IsWindowVisible(self.hwnd) != 0 {
            ShowWindow(self.hwnd, SW_HIDE);
        }
    }
    pub unsafe fn hide(&self) {
        ShowWindow(self.hwnd, SW_HIDE);
    }
    pub unsafe fn theme(&self) {
        style(self.hwnd);
        InvalidateRect(self.hwnd, null(), 1);
    }
}
impl Drop for Bubble {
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
    fn tall_cards_split_into_rows_within_the_item_height_ceiling() {
        for card in [60, 255, 256, 300, 1444, 65_535] {
            let rows = split_card(card, 117);
            assert!(
                rows.iter().all(|&h| (1..=MAX_ITEM).contains(&h)),
                "card {card} -> {rows:?}"
            );
            assert_eq!(rows.iter().sum::<i32>(), card, "card {card} -> {rows:?}");
            assert_eq!(rows[0], if card <= MAX_ITEM { card } else { 117 });
        }
        assert_eq!(split_card(1444, 117).len(), 7);
    }
    #[test]
    fn flyouts_remain_inside_negative_coordinate_monitors() {
        let work = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1040,
        };
        for edge in [
            crate::config::dock::Edge::Left,
            crate::config::dock::Edge::Right,
            crate::config::dock::Edge::Top,
            crate::config::dock::Edge::Bottom,
        ] {
            let p = anchor(
                RECT {
                    left: -1850,
                    top: 0,
                    right: -1400,
                    bottom: 64,
                },
                work,
                380,
                470,
                8,
                Some(edge),
            );
            assert!(
                p.x >= work.left
                    && p.x + 380 <= work.right
                    && p.y >= work.top
                    && p.y + 470 <= work.bottom
            );
        }
    }
}
