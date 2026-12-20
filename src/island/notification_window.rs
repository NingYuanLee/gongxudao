//! Native owned flyout for the message list; the pet's speech bubble lives in bubble.rs.
use super::*;
use crate::icons::panels::{draw, Glyph};
use crate::notify::notifications;
use panel::{label, primary, secondary};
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
unsafe fn position(hwnd: HWND, owner: HWND) {
    let d = dpi(owner);
    let work = crate::island::dock::work_area(owner);
    let mut bounds = RECT::default();
    GetWindowRect(owner, &mut bounds);
    let body = crate::shell::silhouette::body_rect(bounds, d);
    let (w, h) = (
        scale(380, d).min(work.right - work.left),
        scale(470, d).min(work.bottom - work.top),
    );
    let target = anchor(
        body,
        work,
        w,
        h,
        scale(8, d),
        crate::island::dock::shape_edge(),
    );
    panel::place(hwnd, target, w, h);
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
const ROW_HEIGHT: i32 = 55;
const TOP: i32 = 76;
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

pub(super) unsafe fn expanded(list: HWND) -> usize {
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

const FIRST: &str = "GongxudaoDetailStart";
const PARTS: &str = "GongxudaoDetailParts";

/// 正文只用一个可选择文字的 EDIT。记录展开范围，滚动时不扫描整张列表。
unsafe fn place_details(list: HWND) {
    let id = expanded(list);
    if id == 0 {
        return;
    }
    let first = GetPropW(list, wide(FIRST).as_ptr()) as isize - 1;
    let parts = GetPropW(list, wide(PARTS).as_ptr()) as isize;
    if first < 0 || parts == 0 {
        return;
    }
    let head = item_rect(list, first);
    let tail = item_rect(list, first + parts - 1);
    let d = dpi(list);
    let top = head.top + scale(ROW_HEIGHT, d).min(MAX_ITEM);
    let edit = GetDlgItem(list, DETAILS);
    SetWindowPos(
        edit,
        null_mut(),
        scale(24, d),
        top,
        (head.right - scale(37, d)).max(1),
        (tail.bottom - top - scale(8, d)).max(1),
        SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
}

unsafe fn close_details(list: HWND, discarding: bool) -> (usize, usize) {
    let first = RemovePropW(list, wide(FIRST).as_ptr()) as usize;
    let parts = RemovePropW(list, wide(PARTS).as_ptr()) as usize;
    RemovePropW(list, wide(EXPANDED).as_ptr());
    if first == 0 {
        return (0, 0);
    }
    let edit = GetDlgItem(list, DETAILS);
    ShowWindow(edit, SW_HIDE);
    if !discarding {
        SetWindowTextW(edit, wide("").as_ptr());
        for _ in 1..parts {
            SendMessageW(list, LB_DELETESTRING, first, 0);
        }
        SendMessageW(
            list,
            LB_SETITEMHEIGHT,
            first - 1,
            scale(ROW_HEIGHT, dpi(list)).min(MAX_ITEM) as isize,
        );
    }
    (first - 1, parts.saturating_sub(1))
}

unsafe fn open_details(list: HWND, row: usize, message: &notifications::Message) -> i32 {
    let edit = GetDlgItem(list, DETAILS);
    let body = if message.body.trim().is_empty() {
        "（无正文）".into()
    } else {
        message.body.replace("\r\n", "\n").replace('\n', "\r\n")
    };
    let body = wide(&body);
    let d = dpi(list);
    // 用正文 EDIT 自己的换行结果算高度。预留滚动条，避免展开后才出现滚动条把最后一行挤掉。
    let mut area = RECT::default();
    GetWindowRect(list, &mut area);
    let width =
        (area.right - area.left - GetSystemMetricsForDpi(SM_CXVSCROLL, d) - scale(37, d)).max(1);
    SetWindowPos(
        edit,
        null_mut(),
        0,
        0,
        width,
        scale(40, d),
        SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
    );
    SetWindowTextW(edit, body.as_ptr());
    let lines = SendMessageW(edit, EM_GETLINECOUNT, 0, 0).max(1) as i32;
    let dc = GetDC(edit);
    let old = SelectObject(dc, SendMessageW(edit, WM_GETFONT, 0, 0) as HGDIOBJ);
    let mut metrics = TEXTMETRICW::default();
    let line_height = if GetTextMetricsW(dc, &mut metrics) != 0 {
        metrics.tmHeight + metrics.tmExternalLeading
    } else {
        scale(18, d)
    };
    SelectObject(dc, old);
    ReleaseDC(edit, dc);
    let head = scale(ROW_HEIGHT, d).min(MAX_ITEM);
    let height = head + (lines * line_height + scale(3, d)).max(scale(22, d)) + scale(8, d);
    let parts = split_card(height, head);
    let blank = wide("");
    for (offset, height) in parts.iter().enumerate() {
        let slot = row + offset;
        if offset != 0 {
            SendMessageW(list, LB_INSERTSTRING, slot, blank.as_ptr() as isize);
            SendMessageW(list, LB_SETITEMDATA, slot, message.id as isize);
        }
        SendMessageW(list, LB_SETITEMHEIGHT, slot, *height as isize);
    }
    SetPropW(list, wide(EXPANDED).as_ptr(), message.id as HANDLE);
    SetPropW(list, wide(FIRST).as_ptr(), (row + 1) as HANDLE);
    SetPropW(list, wide(PARTS).as_ptr(), parts.len() as HANDLE);
    height
}

unsafe fn sync_header(hwnd: HWND, snapshot: &notifications::Snapshot) {
    panel::remember(hwnd, snapshot.revision);
    let all = GetDlgItem(hwnd, ALL);
    if (IsWindowEnabled(all) != 0) != (snapshot.unread > 0) {
        EnableWindow(all, (snapshot.unread > 0) as i32);
    }
    InvalidateRect(hwnd, &rect(dpi(hwnd), 0, 0, 330, 64), 0);
}

/// 已读标记不影响顺序或正文高度，仅更新计数和对应的标记。
unsafe fn mark_read(hwnd: HWND, one: Option<(usize, u64)>) {
    let list = GetDlgItem(hwnd, LIST);
    let prior = notifications::snapshot().revision;
    if let Some((_, id)) = one {
        if !notifications::read(id) {
            return;
        }
    } else {
        notifications::read_all();
    }
    let snapshot = notifications::snapshot();
    if panel::current(hwnd, prior) && snapshot.revision == prior.wrapping_add(1) {
        sync_header(hwnd, &snapshot);
        let r = one.map(|(row, _)| item_rect(list, row as isize));
        InvalidateRect(list, r.as_ref().map_or(null(), std::ptr::from_ref), 0);
    } else {
        refresh(hwnd);
    }
    PostMessageW(GetWindow(hwnd, GW_OWNER), NOTICES_CHANGED, 0, 0);
}

/// 一次只折叠上一条并展开当前条。其余项目仍留在原生列表内。
unsafe fn change_row(list: HWND, index: usize, mark: bool) {
    let id = item_data(list, index as isize);
    if id <= 0 {
        return;
    }
    let owner = GetParent(list);
    let old = expanded(list);
    let index = if old == id as usize {
        (GetPropW(list, wide(FIRST).as_ptr()) as usize).saturating_sub(1)
    } else {
        index
    };
    if mark {
        mark_read(owner, Some((index, id as u64)));
        return;
    }
    let snapshot = notifications::snapshot();
    let Some(message) = snapshot.messages.iter().find(|m| m.id == id as u64) else {
        refresh(owner);
        return;
    };
    let top = SendMessageW(list, LB_GETTOPINDEX, 0, 0).max(0) as usize;
    SendMessageW(list, WM_SETREDRAW, 0, 0);
    let (first, extra) = close_details(list, false);
    let adjusted = |i: usize| i - (i.saturating_sub(first)).min(extra);
    let row = adjusted(index);
    let mut target_top = adjusted(top).min(row);
    if old != id as usize {
        let height = open_details(list, row, message);
        // 保留当前可见的上文。仅在正文被底部挡住时滚动，长消息从标题开始。
        let mut bounds = RECT::default();
        GetClientRect(list, &mut bounds);
        let compact = scale(ROW_HEIGHT, dpi(list)).clamp(1, MAX_ITEM);
        let above = (bounds.bottom - height).max(0) / compact;
        target_top = target_top.max(row.saturating_sub(above as usize));
    }
    SendMessageW(list, LB_SETCURSEL, row, 0);
    SendMessageW(list, LB_SETTOPINDEX, target_top, 0);
    SendMessageW(list, WM_SETREDRAW, 1, 0);
    place_details(list);
    InvalidateRect(list, null(), 0);
    if old != id as usize && message.unread && expanded(list) == id as usize {
        // 先释放只读快照，更新这条消息时无需复制整份历史。
        drop(snapshot);
        mark_read(owner, Some((row, id as u64)));
    }
}

unsafe extern "system" fn details_proc(
    edit: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if msg == WM_MOUSEWHEEL {
        return SendMessageW(GetParent(edit), msg, wp, lp);
    }
    DefSubclassProc(edit, msg, wp, lp)
}

unsafe extern "system" fn list_proc(
    list: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    panel::track_row(list, msg, lp, 0);
    if msg == WM_GETDLGCODE && matches!(wp as u16, VK_RETURN | VK_DELETE) {
        return DLGC_WANTALLKEYS as isize;
    }
    if matches!(
        msg,
        WM_CANCELMODE | WM_CAPTURECHANGED | LB_RESETCONTENT | WM_MOUSEWHEEL | WM_VSCROLL
    ) {
        SetWindowLongPtrW(list, GWLP_USERDATA, 0);
    }
    if matches!(msg, WM_LBUTTONDOWN | WM_LBUTTONUP) {
        let hit = SendMessageW(list, LB_ITEMFROMPOINT, 0, lp) as u32;
        let index = (hit & 0xffff) as usize;
        let mut row = RECT::default();
        let valid = hit >> 16 == 0
            && SendMessageW(list, LB_GETITEMRECT, index, &mut row as *mut RECT as isize)
                != LB_ERR as isize
            && PtInRect(&row, pointer_point(lp)) != 0;
        let continuation = valid
            && index > 0
            && item_data(list, index as isize) == item_data(list, index as isize - 1);
        let id = if valid
            && !continuation
            && pointer_point(lp).y < row.top + scale(ROW_HEIGHT, dpi(list))
        {
            item_data(list, index as isize).max(0)
        } else {
            0
        };
        if msg == WM_LBUTTONDOWN {
            SetWindowLongPtrW(list, GWLP_USERDATA, id);
        } else {
            let pressed = SetWindowLongPtrW(list, GWLP_USERDATA, 0);
            let result = DefSubclassProc(list, msg, wp, lp);
            if id > 0 && id == pressed && item_data(list, index as isize) == id {
                change_row(list, index, false);
            }
            return result;
        }
    }
    if msg == WM_KEYDOWN && (wp == VK_RETURN as usize || wp == VK_DELETE as usize) {
        if lp & (1 << 30) != 0 {
            return 0;
        }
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
    let top = SendMessageW(list, LB_GETTOPINDEX, 0, 0).max(0);
    let scrolling = if top > 0 { item_data(list, top) } else { -1 };
    SendMessageW(list, WM_SETREDRAW, 0, 0);
    let (old_first, _) = close_details(list, true);
    SendMessageW(list, LB_RESETCONTENT, 0, 0);
    SendMessageW(list, LB_INITSTORAGE, snapshot.messages.len(), 0);
    let (mut selection, mut first) = (0, 0);
    let mut expand = None;
    for m in snapshot.messages.iter() {
        let n = SendMessageW(list, LB_ADDSTRING, 0, wide(&m.title).as_ptr() as isize);
        if n < 0 {
            continue;
        }
        let i = n as usize;
        SendMessageW(list, LB_SETITEMDATA, i, m.id as isize);
        if old == m.id as isize {
            selection = i
        }
        if scrolling == m.id as isize {
            first = i
        }
        if m.id as usize == expanded_id {
            expand = Some((i, m));
        }
    }
    if let Some((slot, m)) = expand {
        open_details(list, slot, m);
        let extras = (GetPropW(list, wide(PARTS).as_ptr()) as usize).saturating_sub(1);
        // 同一长正文跨多个 USER32 行。新消息插到列表头时还原用户正在看的具体段落。
        if old == expanded_id as isize {
            selection += (selected as usize).saturating_sub(old_first).min(extras);
        } else if slot < selection {
            selection += extras;
        }
        if scrolling == expanded_id as isize {
            first += (top as usize).saturating_sub(old_first).min(extras);
        } else if slot < first {
            first += extras;
        }
    } else if expanded_id != 0 {
        SetWindowTextW(GetDlgItem(list, DETAILS), wide("").as_ptr());
    }
    let empty = snapshot.messages.is_empty();
    if !empty {
        SendMessageW(list, LB_SETCURSEL, selection, 0);
        SendMessageW(list, LB_SETTOPINDEX, first, 0);
    }
    SendMessageW(list, WM_SETREDRAW, 1, 0);
    ShowWindow(list, if empty { SW_HIDE } else { SW_SHOWNA });
    sync_header(hwnd, &snapshot);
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
    panel::ListFrame::new(r, d, TOP, ROW_HEIGHT).layout(GetDlgItem(hwnd, LIST));
    for (id, x, y, cw, ch) in [(CLOSE, w - 44, 13, 30, 28), (ALL, w - 120, h - 42, 105, 31)] {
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
    if IsWindowVisible(hwnd) != 0 {
        refresh(hwnd)
    } else {
        panel::forget(hwnd);
    }
}
unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dest = BeginPaint(hwnd, &mut ps);
    let mut area = RECT::default();
    GetClientRect(hwnd, &mut area);
    let d = dpi(hwnd);
    let (w, h) = (area.right * 96 / d as i32, area.bottom * 96 / d as i32);
    let snapshot = notifications::snapshot();
    let empty = snapshot.messages.is_empty();
    panel::list_surface(dest, d, ps.rcPaint, empty, |dc| {
        panel::solid(dc, ps.rcPaint, panel::canvas());
        label(
            dc,
            d,
            rect(d, 19, 10, 60, 32),
            "消息",
            (23, 600, primary()),
            DT_LEFT,
        );
        let (badge, base, color) = if snapshot.unread == 0 {
            ("全部已读".into(), panel::well(), secondary())
        } else {
            (
                format!("{} 条未读", snapshot.unread),
                panel::selection(),
                panel::accent(),
            )
        };
        let badge_rect = rect(d, 78, 17, 76, 22);
        if !empty {
            rounded(dc, badge_rect, scale(22, d), base, base);
            label(dc, d, badge_rect, &badge, (12, 600, color), DT_CENTER);
        }
        label(
            dc,
            d,
            rect(d, 20, 42, w - 44, 19),
            &format!("本次运行 · {} 条消息", snapshot.messages.len()),
            (12, 400, secondary()),
            DT_LEFT,
        );
        if ps.rcPaint.bottom > scale(64, d) {
            panel::ListFrame::new(area, d, TOP, ROW_HEIGHT).draw(
                dc,
                d,
                empty.then_some((Glyph::Messages, "还没有消息", "新消息会由序仔提醒你")),
            );
            if !empty {
                label(
                    dc,
                    d,
                    rect(d, 20, h - 42, w - 150, 31),
                    "展开详情即标为已读",
                    (12, 400, secondary()),
                    DT_LEFT,
                );
            }
        }
    });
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
    let list = item.hwndItem;
    let d = dpi(list);
    let r = item.rcItem;
    let open = expanded(list) == m.id as usize;
    let (bg, _) = panel::row_color(item);
    let fill = if open { panel::selection() } else { bg };
    let dc = item.hDC;
    panel::solid(dc, r, fill);
    if open
        && item.itemID > 0
        && item_data(list, item.itemID as isize - 1) == item.itemData as isize
    {
        return;
    }
    let width = (r.right - r.left) * 96 / d as i32;
    let col = |x, y, w, h| {
        let mut t = rect(d, x, y, w, h);
        t.top += r.top;
        t.bottom += r.top;
        t
    };
    let right = width - 29;
    if m.unread {
        let dot = col(8, 14, 8, 8);
        rounded(dc, dot, scale(8, d), panel::blue(), panel::blue());
    }
    label(
        dc,
        d,
        col(24, 7, right - 115, 21),
        &m.source,
        (12, 500, secondary()),
        DT_LEFT,
    );
    label(
        dc,
        d,
        col(right - 90, 7, 90, 21),
        &received(m.created),
        (11, 400, secondary()),
        DT_RIGHT,
    );
    label(
        dc,
        d,
        col(24, 26, right - 22, 23),
        &m.title,
        (14, if m.unread { 600 } else { 400 }, primary()),
        DT_LEFT,
    );
    let head = RECT {
        bottom: r.top + scale(ROW_HEIGHT, d).min(MAX_ITEM),
        ..r
    };
    let size = scale(14, d);
    draw(
        dc,
        scale(right + 6, d),
        (head.top + head.bottom - size) / 2,
        size,
        if open {
            Glyph::Expanded
        } else {
            Glyph::Disclosure
        },
        fill,
        Some(secondary()),
    );
    if !open && item.itemID as isize + 1 < SendMessageW(list, LB_GETCOUNT, 0, 0) {
        panel::solid(
            dc,
            RECT {
                left: scale(24, d),
                top: r.bottom - 1,
                right: r.right - scale(6, d),
                bottom: r.bottom,
            },
            panel::separator(),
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
            position(hwnd, GetWindow(hwnd, GW_OWNER));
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
            let fill = if GetDlgCtrlID(lp as HWND) == DETAILS {
                panel::selection()
            } else {
                panel::surface()
            };
            SetBkColor(dc, fill);
            SetTextColor(dc, primary());
            SetDCBrushColor(dc, fill);
            GetStockObject(DC_BRUSH) as LRESULT
        }
        WM_COMMAND => {
            let id = (wp & 0xffff) as i32;
            match id {
                ALL => mark_read(hwnd, None),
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
            panel::forget(hwnd);
            RemovePropW(hwnd, wide("GongxudaoNoticeDpi").as_ptr());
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
        let result = Self { hwnd, owner };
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
            if class == "BUTTON" {
                panel::track(child, false);
            }
            if id == DETAILS && SetWindowSubclass(child, Some(details_proc), 1, 0) == 0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
            SendMessageW(child, WM_SETFONT, font as usize, 0);
        }
        if SetWindowSubclass(GetDlgItem(hwnd, LIST), Some(list_proc), 1, 0) == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let list = GetDlgItem(hwnd, LIST);
        if !scrollbar::install(list) {
            return Err("无法初始化消息滚动条".into());
        }
        position(hwnd, owner);
        layout(hwnd);
        panel::style(hwnd);
        Ok(result)
    }
    unsafe fn update(&self) {
        if !panel::current(self.hwnd, notifications::snapshot().revision) {
            refresh(self.hwnd);
        }
    }
    pub unsafe fn sync(&mut self) {
        if self.visible() {
            position(self.hwnd, self.owner);
            self.update();
        }
    }
    pub unsafe fn show(&mut self, activate: bool) {
        self.update();
        position(self.hwnd, self.owner);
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
