//! 剪贴板面板：跟随主岛停靠边定位的原生悬浮窗，展示文字与图片剪贴板历史。
//! 只读取剪贴板服务的快照，写回、删除或清空均交由服务处理。
mod grid;
#[cfg(test)]
pub(super) use grid::{review_grid, verify_last_row};
mod preview;
use super::*;
use crate::{
    icons::panels::{draw, Glyph},
    services::clipboard::{self, Content, Thumb},
};
use panel::{label, primary, secondary};
use windows_sys::w;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};

pub(super) const LIST: i32 = 911;
pub(super) const CLEAR: i32 = 912;
const CLOSE: i32 = 913;
const TAB_TEXT: i32 = 914;
const TAB_IMAGE: i32 = 915;
const TAB_PROP: &str = "GongxudaoClipboardTab";
const TOP: i32 = 118;
const ROW_HEIGHT: i32 = 58;
/// 单行预览最多保留的字符数，避免超长文本每帧都参与排版测量。
const PREVIEW_CHARS: usize = 360;
const FONT_PROP: &str = "GongxudaoClipboardFont";
const DPI_PROP: &str = "GongxudaoClipboardDpi";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Text,
    Image,
}
impl Tab {
    fn matches(self, content: &Content) -> bool {
        matches!(
            (self, content),
            (Tab::Text, Content::Text(_)) | (Tab::Image, Content::Image { .. })
        )
    }
    fn columns(self) -> usize {
        if self == Tab::Image {
            grid::COLUMNS
        } else {
            1
        }
    }
    fn height(self) -> i32 {
        if self == Tab::Image {
            grid::HEIGHT
        } else {
            ROW_HEIGHT
        }
    }
    fn property(self) -> usize {
        match self {
            Tab::Text => 1,
            Tab::Image => 2,
        }
    }
    fn button(self) -> i32 {
        match self {
            Tab::Text => TAB_TEXT,
            Tab::Image => TAB_IMAGE,
        }
    }
}

unsafe fn current_tab(hwnd: HWND) -> Tab {
    if GetPropW(hwnd, wide(TAB_PROP).as_ptr()) as usize == Tab::Image.property() {
        Tab::Image
    } else {
        Tab::Text
    }
}

/// 每个分段只保存可见首项和选中项的编号、位置。历史有插入或删除时尽量跟住同一条。
#[derive(Default)]
struct Cursor {
    top: usize,
    selected: usize,
    first_id: usize,
    selected_id: usize,
}
impl Cursor {
    unsafe fn from_list(list: HWND) -> Self {
        let top = SendMessageW(list, LB_GETTOPINDEX, 0, 0).max(0) as usize;
        let row = SendMessageW(list, LB_GETCURSEL, 0, 0).max(0) as usize;
        let hwnd = GetParent(list);
        let state = grid::state(hwnd);
        let ids = state.ids.borrow();
        let cols = current_tab(hwnd).columns();
        let top = top * cols;
        let selected = (row * cols + state.column.get()).min(ids.len().saturating_sub(1));
        Self {
            top,
            selected,
            first_id: if top == 0 {
                0
            } else {
                ids.get(top).copied().unwrap_or(0)
            },
            selected_id: ids.get(selected).copied().unwrap_or(0),
        }
    }
    unsafe fn save(self, button: HWND) {
        for (name, n) in [
            (w!("ClipTop"), self.top),
            (w!("ClipSelection"), self.selected),
            (w!("ClipFirstId"), self.first_id),
            (w!("ClipSelectedId"), self.selected_id),
        ] {
            if n > 0 {
                SetPropW(button, name, n as HANDLE);
            } else {
                RemovePropW(button, name);
            }
        }
    }
    unsafe fn saved(button: HWND) -> Self {
        Self {
            top: GetPropW(button, w!("ClipTop")) as usize,
            selected: GetPropW(button, w!("ClipSelection")) as usize,
            first_id: GetPropW(button, w!("ClipFirstId")) as usize,
            selected_id: GetPropW(button, w!("ClipSelectedId")) as usize,
        }
    }
}

unsafe fn select_tab(hwnd: HWND, tab: Tab) {
    let old = current_tab(hwnd);
    if old == tab {
        return;
    }
    let list = GetDlgItem(hwnd, LIST);
    Cursor::from_list(list).save(GetDlgItem(hwnd, old.button()));
    grid::leave(list);
    SetPropW(hwnd, wide(TAB_PROP).as_ptr(), tab.property() as HANDLE);
    layout(hwnd);
    reload(hwnd, Cursor::saved(GetDlgItem(hwnd, tab.button())));
    if GetFocus() == GetDlgItem(hwnd, tab.button()) && IsWindowVisible(list) != 0 {
        SetFocus(list);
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
    let target = super::notification_window::anchor(
        body,
        work,
        w,
        h,
        scale(8, d),
        crate::island::dock::shape_edge(),
    );
    panel::place(hwnd, target, w, h);
}

/// 把换行与连续空白压成空格，截断到预览长度。
fn preview_text(text: &str) -> String {
    let mut result = String::with_capacity(text.len().min(PREVIEW_CHARS));
    let mut pending_space = false;
    let mut count = 0usize;
    for ch in text.chars() {
        if ch.is_whitespace() {
            pending_space = !result.is_empty();
            continue;
        }
        if pending_space {
            result.push(' ');
            pending_space = false;
            count += 1;
            if count >= PREVIEW_CHARS {
                break;
            }
        }
        result.push(ch);
        count += 1;
        if count >= PREVIEW_CHARS {
            result.push('…');
            break;
        }
    }
    result
}

unsafe fn item_data(list: HWND, index: isize) -> isize {
    if index < 0 {
        return 0;
    }
    SendMessageW(list, LB_GETITEMDATA, index as usize, 0)
}

unsafe fn draw_preview(dc: HDC, list: HWND, d: u32, mut r: RECT, value: &str) -> bool {
    let f = SendMessageW(list, WM_GETFONT, 0, 0) as HGDIOBJ;
    let old = SelectObject(dc, f);
    SetTextColor(dc, primary());
    SetBkMode(dc, TRANSPARENT as i32);
    let mut metrics = TEXTMETRICW::default();
    if GetTextMetricsW(dc, &mut metrics) != 0 {
        r.bottom = r.bottom.min(r.top + 2 * metrics.tmHeight);
    }
    let value = wide(value);
    let mut size = SIZE::default();
    let single = value.len() <= 80
        && GetTextExtentPoint32W(dc, value.as_ptr(), (value.len() - 1) as i32, &mut size) != 0
        && size.cx <= r.right - r.left;
    if single {
        r.top += scale(6, d);
    }
    DrawTextW(
        dc,
        value.as_ptr(),
        -1,
        &mut r,
        DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX | DT_EDITCONTROL,
    );
    SelectObject(dc, old);
    single
}

/// 源缩略图保留透明度。只对当前可见的行合成背景，无需让两套主题长期各存一张副本。
fn image_pixels(thumb: &Thumb, background: u32) -> Vec<u8> {
    let [red, green, blue, _] = background.to_le_bytes();
    let mut pixels = Vec::with_capacity(thumb.rgba.len());
    for &[r, g, b, a] in thumb.rgba.as_chunks::<4>().0 {
        if a == 255 {
            pixels.extend_from_slice(&[b, g, r, 255]);
            continue;
        }
        let t = u16::from(a);
        let mix =
            |c: u8, bg: u8| ((u16::from(c) * t + u16::from(bg) * (255 - t) + 127) / 255) as u8;
        pixels.extend_from_slice(&[mix(b, blue), mix(g, green), mix(r, red), 255]);
    }
    pixels
}
fn fit_thumb(area: RECT, width: u32, height: u32) -> RECT {
    let (w, h) = (
        (area.right - area.left).max(1),
        (area.bottom - area.top).max(1),
    );
    let factor = (w as f32 / width.max(1) as f32).min(h as f32 / height.max(1) as f32);
    let (sw, sh) = (
        ((width as f32 * factor).round() as i32).clamp(1, w),
        ((height as f32 * factor).round() as i32).clamp(1, h),
    );
    let left = area.left + (w - sw) / 2;
    let top = area.top + (h - sh) / 2;
    RECT {
        left,
        top,
        right: left + sw,
        bottom: top + sh,
    }
}
// GDI 区域采用设备坐标。逐行双缓冲时，记入视口偏移才能正确裁剪第二行及以后的图片。
unsafe fn clip_picture(dc: HDC, r: RECT, radius: i32) {
    let mut origin = POINT::default();
    GetViewportOrgEx(dc, &mut origin);
    let clip = CreateRoundRectRgn(
        r.left + origin.x,
        r.top + origin.y,
        r.right + origin.x + 1,
        r.bottom + origin.y + 1,
        radius,
        radius,
    );
    if !clip.is_null() {
        ExtSelectClipRgn(dc, clip, RGN_AND);
        DeleteObject(clip);
    }
}

unsafe fn draw_thumb(dc: HDC, d: u32, area: RECT, thumb: &Thumb, fill: u32, curved: bool) {
    if thumb.width == 0
        || thumb.height == 0
        || thumb.rgba.len() != thumb.width as usize * thumb.height as usize * 4
    {
        return;
    }
    let target = fit_thumb(area, thumb.width, thumb.height);
    let pixels = image_pixels(thumb, fill);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: thumb.width as i32,
            biHeight: -(thumb.height as i32),
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let (w, h) = (target.right - target.left, target.bottom - target.top);
    let state = SaveDC(dc);
    let radius = scale(10, d).min(w).min(h);
    if curved && state > 0 && radius >= 3 {
        clip_picture(dc, target, radius);
    }
    SetStretchBltMode(dc, HALFTONE);
    SetBrushOrgEx(dc, 0, 0, null_mut());
    StretchDIBits(
        dc,
        target.left,
        target.top,
        w,
        h,
        0,
        0,
        thumb.width as i32,
        thumb.height as i32,
        pixels.as_ptr().cast(),
        &info,
        DIB_RGB_COLORS,
        SRCCOPY,
    );
    if state > 0 {
        RestoreDC(dc, state);
    }
}
unsafe fn row(item: &DRAWITEMSTRUCT) {
    if item.itemID == u32::MAX {
        return;
    }
    if current_tab(GetParent(item.hwndItem)) == Tab::Image {
        grid::row(item);
        return;
    }
    let snapshot = clipboard::snapshot();
    let Some(entry) = snapshot
        .entries
        .iter()
        .find(|v| v.id == item.itemData as u64)
    else {
        return;
    };
    let list = item.hwndItem;
    let d = dpi(list);
    let dc = item.hDC;
    let r = item.rcItem;
    let (fill, hot) = panel::row_color(item);
    panel::solid(dc, r, fill);
    let width = (r.right - r.left) * 96 / d as i32;
    let col = |x, y, w, h| {
        let mut c = rect(d, x, y, w, h);
        c.top += r.top;
        c.bottom += r.top;
        c
    };
    let Content::Text(body) = &*entry.content else {
        return;
    };
    let size = scale(16, d);
    let left = scale(8, d);
    draw(
        dc,
        left,
        r.top + scale(10, d),
        size,
        Glyph::Copy,
        fill,
        Some(panel::accent()),
    );
    let one = draw_preview(dc, list, d, col(32, 5, width - 69, 35), &preview_text(body));
    label(
        dc,
        d,
        col(32, if one { 31 } else { 38 }, width - 69, 17),
        &format!("{} 字", body.chars().count()),
        (11, 400, secondary()),
        DT_LEFT,
    );
    panel::row_action(dc, d, r, fill, hot, true);
    if item.itemID as isize + 1 < SendMessageW(list, LB_GETCOUNT, 0, 0) {
        panel::solid(
            dc,
            RECT {
                left: scale(32, d),
                right: r.right - scale(6, d),
                top: r.bottom - 1,
                bottom: r.bottom,
            },
            panel::separator(),
        );
    }
}

unsafe fn refresh(hwnd: HWND) {
    let list = GetDlgItem(hwnd, LIST);
    if !list.is_null() {
        reload(hwnd, Cursor::from_list(list));
    }
}

fn counts(snapshot: &clipboard::Snapshot) -> (usize, usize) {
    let text = snapshot
        .entries
        .iter()
        .filter(|entry| Tab::Text.matches(&entry.content))
        .count();
    (text, snapshot.entries.len() - text)
}

unsafe fn reload(hwnd: HWND, cursor: Cursor) {
    let list = GetDlgItem(hwnd, LIST);
    let tab = current_tab(hwnd);
    let snapshot = clipboard::snapshot();
    let (texts, images) = counts(&snapshot);
    let count = match tab {
        Tab::Text => texts,
        Tab::Image => images,
    };
    let ids: Vec<usize> = snapshot
        .entries
        .iter()
        .filter(|e| tab.matches(&e.content))
        .map(|e| e.id as usize)
        .collect();
    let state = grid::state(hwnd);
    let previous_count = SendMessageW(list, LB_GETCOUNT, 0, 0);
    let cols = tab.columns();
    let rows = count.div_ceil(cols);
    let changed = previous_count != rows as isize || *state.ids.borrow() != ids;
    if changed {
        grid::reset_hit(list);
        SendMessageW(list, WM_SETREDRAW, 0, 0);
        SendMessageW(list, LB_RESETCONTENT, 0, 0);
        state.column.set(0);
        *state.ids.borrow_mut() = ids;
        if count > 0 {
            SendMessageW(list, LB_INITSTORAGE, rows, 0);
            let mut selected = cursor.selected.min(count - 1);
            let mut top = cursor.top.min(count - 1);
            for (i, &id) in state.ids.borrow().iter().enumerate() {
                if i % cols == 0 {
                    SendMessageW(list, LB_ADDSTRING, 0, id as isize);
                }
                if id == cursor.selected_id {
                    selected = i;
                }
                if id == cursor.first_id {
                    top = i;
                }
            }
            state.column.set(selected % cols);
            SendMessageW(list, LB_SETCURSEL, selected / cols, 0);
            SendMessageW(list, LB_SETTOPINDEX, top / cols, 0);
        }
        SendMessageW(list, WM_SETREDRAW, 1, 0);
    }
    if count == 0 {
        grid::leave(list);
        if GetFocus() == list {
            SetFocus(GetDlgItem(hwnd, tab.button()));
        }
        ShowWindow(list, SW_HIDE);
    } else if GetWindowLongW(list, GWL_STYLE) as u32 & WS_VISIBLE == 0 {
        ShowWindow(list, SW_SHOWNA);
    }
    let clear = GetDlgItem(hwnd, CLEAR);
    let can_clear = !snapshot.entries.is_empty() || snapshot.warning.is_some();
    if (IsWindowEnabled(clear) != 0) != can_clear {
        EnableWindow(clear, i32::from(can_clear));
    }
    scrollbar::sync(list);
    for (id, name, n) in [(TAB_TEXT, "文本", texts), (TAB_IMAGE, "图片", images)] {
        let button = GetDlgItem(hwnd, id);
        let title = format!("{name}  {n}");
        if window_text(button) != title {
            SetWindowTextW(button, wide(&title).as_ptr());
        }
        if n == 0 {
            Cursor::default().save(button);
        }
        InvalidateRect(button, null(), 0);
    }
    let new_revision = !panel::current(hwnd, snapshot.revision);
    panel::remember(hwnd, snapshot.revision);
    if changed {
        if count > 0 && tab == Tab::Image {
            grid::refresh_hover(list);
        }
        InvalidateRect(list, null(), 0);
    }
    if previous_count <= 0 || count == 0 {
        InvalidateRect(hwnd, null(), 0);
    } else if new_revision {
        InvalidateRect(hwnd, &rect(dpi(hwnd), 0, 0, 380, 65), 0);
    }
}

/// 两个原生按钮共享一条圆角底轨。选中段独立浮起，仍可用键盘聚焦。
unsafe fn paint_tab(item: &DRAWITEMSTRUCT) {
    let h = item.hwndItem;
    let d = dpi(h);
    let left = item.CtlID == TAB_TEXT as u32;
    let active = current_tab(GetParent(h)).button() == item.CtlID as i32;
    let focus = item.itemState & (ODS_FOCUS | ODS_NOFOCUSRECT) == ODS_FOCUS;
    let pressed = item.itemState & ODS_SELECTED != 0;
    let hovered = panel::hot(h) != 0;
    let r = item.rcItem;
    let dc = item.hDC;
    let radius = scale(18, d);
    let base = panel::tone(0xe6e6ea, 0x363638);
    let fill = if pressed {
        panel::tone(0xd4d4da, 0x59595f)
    } else if active {
        panel::tone(0xffffff, 0x646468)
    } else if hovered {
        panel::tone(0xededf1, 0x444449)
    } else {
        base
    };
    let outer = if left {
        RECT {
            right: r.right + radius,
            ..r
        }
    } else {
        RECT {
            left: r.left - radius,
            ..r
        }
    };
    panel::solid(dc, r, panel::canvas());
    rounded(dc, outer, radius, base, base);
    let gap = scale(2, d);
    let pill = RECT {
        top: r.top + gap,
        bottom: r.bottom - gap,
        left: r.left + gap,
        right: r.right - gap,
    };
    if fill != base || focus {
        rounded(
            dc,
            pill,
            scale(14, d),
            fill,
            if focus {
                panel::accent()
            } else if active && !pressed {
                panel::tone(0xd8d8dd, 0x707075)
            } else {
                fill
            },
        );
    }
    let color = if active || hovered {
        primary()
    } else {
        secondary()
    };
    label(
        dc,
        d,
        pill,
        &window_text(h),
        (13, if active { 600 } else { 400 }, color),
        DT_CENTER,
    );
}

unsafe fn copy_and_close(list: HWND, id: u64) {
    let hwnd = GetParent(list);
    if clipboard::copy_entry(id).is_ok() {
        ShowWindow(hwnd, SW_HIDE);
    } else {
        MessageBoxW(
            hwnd,
            wide("无法写回剪贴板，请稍后重试。").as_ptr(),
            wide("共序岛 · 剪贴板").as_ptr(),
            MB_OK | MB_ICONWARNING,
        );
    }
}

unsafe fn delete_entry(list: HWND, id: u64) {
    clipboard::remove(id);
    let hwnd = GetParent(list);
    refresh(hwnd);
    InvalidateRect(GetWindow(hwnd, GW_OWNER), null(), 0);
}

unsafe extern "system" fn list_proc(
    list: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if current_tab(GetParent(list)) == Tab::Image {
        return grid::input(list, msg, wp, lp);
    }
    panel::track_row(list, msg, lp, 34);
    if msg == WM_GETDLGCODE && matches!(wp as u16, VK_RETURN | VK_DELETE) {
        return DLGC_WANTALLKEYS as isize;
    }
    if matches!(msg, WM_LBUTTONDOWN | WM_LBUTTONUP) {
        let hit = SendMessageW(list, LB_ITEMFROMPOINT, 0, lp) as u32;
        let index = hit as u16 as usize;
        let point = pointer_point(lp);
        let mut row = RECT::default();
        let valid = hit >> 16 == 0
            && SendMessageW(
                list,
                LB_GETITEMRECT,
                index,
                (&mut row as *mut RECT) as isize,
            ) != LB_ERR as isize
            && PtInRect(&row, point) != 0;
        let id = if valid {
            item_data(list, index as isize).max(0)
        } else {
            0
        };
        let action = if point.x >= row.right - scale(34, dpi(list)) {
            -id
        } else {
            id
        };
        if msg == WM_LBUTTONDOWN {
            SetWindowLongPtrW(list, GWLP_USERDATA, action);
        } else {
            let down = SetWindowLongPtrW(list, GWLP_USERDATA, 0);
            let result = DefSubclassProc(list, msg, wp, lp);
            if id > 0 && action == down {
                if action < 0 {
                    delete_entry(list, id as u64);
                } else {
                    copy_and_close(list, id as u64);
                }
            }
            return result;
        }
    }
    if msg == WM_KEYDOWN && wp == VK_RETURN as usize {
        let index = SendMessageW(list, LB_GETCURSEL, 0, 0);
        let id = item_data(list, index);
        if id > 0 {
            copy_and_close(list, id as u64);
        }
        return 0;
    }
    if msg == WM_KEYDOWN && wp == VK_DELETE as usize {
        let index = SendMessageW(list, LB_GETCURSEL, 0, 0);
        let id = item_data(list, index);
        if id > 0 {
            delete_entry(list, id as u64);
        }
        return 0;
    }
    if matches!(msg, WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT) {
        return SendMessageW(GetParent(list), msg, wp, lp);
    }
    DefSubclassProc(list, msg, wp, lp)
}

unsafe fn layout(hwnd: HWND) {
    if GetDlgItem(hwnd, LIST).is_null() {
        return;
    }
    let d = dpi(hwnd);
    let mut bounds = RECT::default();
    GetClientRect(hwnd, &mut bounds);
    let (w, h) = (bounds.right * 96 / d as i32, bounds.bottom * 96 / d as i32);
    if GetPropW(hwnd, wide(DPI_PROP).as_ptr()) as usize != d as usize {
        let old = GetPropW(hwnd, wide(FONT_PROP).as_ptr()) as HFONT;
        let f = font(d, 12, 400, "Microsoft YaHei UI");
        SetPropW(hwnd, wide(FONT_PROP).as_ptr(), f);
        SetPropW(hwnd, wide(DPI_PROP).as_ptr(), d as usize as HANDLE);
        for id in [LIST, CLEAR, CLOSE, TAB_TEXT, TAB_IMAGE] {
            SendMessageW(GetDlgItem(hwnd, id), WM_SETFONT, f as usize, 1);
        }
        if !old.is_null() {
            DeleteObject(old);
        }
    }
    let frame = panel::ListFrame::new(bounds, d, TOP, current_tab(hwnd).height());
    let list = GetDlgItem(hwnd, LIST);
    SendMessageW(list, LB_SETITEMHEIGHT, 0, frame.row as isize);
    frame.layout(list);
    let edge = scale(12, d);
    let mid = bounds.right / 2;
    for (id, r) in [
        (CLOSE, rect(d, w - 44, 13, 30, 28)),
        (
            TAB_TEXT,
            RECT {
                left: edge,
                right: mid,
                top: scale(68, d),
                bottom: scale(100, d),
            },
        ),
        (
            TAB_IMAGE,
            RECT {
                left: mid,
                right: bounds.right - edge,
                top: scale(68, d),
                bottom: scale(100, d),
            },
        ),
        (CLEAR, rect(d, w - 93, h - 42, 78, 31)),
    ] {
        SetWindowPos(
            GetDlgItem(hwnd, id),
            null_mut(),
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
    }
    scrollbar::sync(list);
    InvalidateRect(hwnd, null(), 0);
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dest = BeginPaint(hwnd, &mut ps);
    let d = dpi(hwnd);
    let mut area = RECT::default();
    GetClientRect(hwnd, &mut area);
    let (w, h) = (area.right * 96 / d as i32, area.bottom * 96 / d as i32);
    let snapshot = clipboard::snapshot();
    let (texts, images) = counts(&snapshot);
    let empty = match current_tab(hwnd) {
        Tab::Text if texts == 0 => Some((Glyph::Copy, "还没有文字记录", "复制文字后会显示在这里")),
        Tab::Image if images == 0 => {
            Some((Glyph::Clipboard, "还没有图片记录", "复制图片后会显示在这里"))
        }
        _ => None,
    };
    panel::list_surface(dest, d, ps.rcPaint, empty.is_some(), |dc| {
        panel::solid(dc, ps.rcPaint, panel::canvas());
        label(
            dc,
            d,
            rect(d, 19, 10, w - 72, 32),
            "剪贴板",
            (23, 600, primary()),
            DT_LEFT,
        );
        let meta = format!(
            "{texts} 条文字 · {images} 张图片 · 本地占用 {}",
            clipboard_size(snapshot.bytes)
        );
        label(
            dc,
            d,
            rect(d, 20, 42, w - 40, 19),
            snapshot.warning.unwrap_or(&meta),
            (
                12,
                400,
                if snapshot.warning.is_some() {
                    panel::danger()
                } else {
                    secondary()
                },
            ),
            DT_LEFT,
        );
        let hint = if !clipboard::enabled() {
            "剪贴板记录已暂停"
        } else if empty.is_some() {
            if snapshot.entries.is_empty() {
                "记录仅保存在本机"
            } else {
                "切换分段查看其他记录"
            }
        } else if current_tab(hwnd) == Tab::Image {
            "悬停预览，点按复制"
        } else {
            "点按复制，× 删除单条"
        };
        panel::ListFrame::new(area, d, TOP, current_tab(hwnd).height()).draw(
            dc,
            d,
            empty.map(|(icon, title, msg)| {
                (
                    icon,
                    title,
                    if clipboard::enabled() {
                        msg
                    } else {
                        "可在设置中开启剪贴板记录"
                    },
                )
            }),
        );
        label(
            dc,
            d,
            rect(d, 20, h - 42, w - 116, 31),
            hint,
            (12, 400, secondary()),
            DT_LEFT,
        );
    });
    EndPaint(hwnd, &ps);
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_MOVE | WM_SHOWWINDOW if msg == WM_MOVE || wp == 0 => {
            grid::leave(GetDlgItem(hwnd, LIST));
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_SIZE => {
            grid::leave(GetDlgItem(hwnd, LIST));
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
                scale(current_tab(hwnd).height(), dpi(hwnd)).clamp(1, 255) as u32;
            1
        }
        WM_DRAWITEM if lp != 0 => {
            let item = &*(lp as *const DRAWITEMSTRUCT);
            let id = item.CtlID as i32;
            if id == LIST {
                row(item);
            } else if id == TAB_TEXT || id == TAB_IMAGE {
                paint_tab(item);
            } else {
                super::paint_button(item);
            }
            1
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let dc = wp as HDC;
            SetBkColor(dc, panel::surface());
            SetTextColor(dc, primary());
            SetDCBrushColor(dc, panel::surface());
            GetStockObject(DC_BRUSH) as LRESULT
        }
        WM_COMMAND => {
            let id = (wp & 0xffff) as i32;
            match id {
                CLEAR => {
                    clipboard::clear();
                    refresh(hwnd);
                }
                CLOSE => {
                    ShowWindow(hwnd, SW_HIDE);
                }
                TAB_TEXT => select_tab(hwnd, Tab::Text),
                TAB_IMAGE => select_tab(hwnd, Tab::Image),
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
            grid::forget(hwnd);
            panel::forget(hwnd);
            let f = RemovePropW(hwnd, wide(FONT_PROP).as_ptr()) as HFONT;
            if !f.is_null() {
                DeleteObject(f);
            }
            RemovePropW(hwnd, wide(DPI_PROP).as_ptr());
            RemovePropW(hwnd, wide(TAB_PROP).as_ptr());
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
        let class = wide("GongxudaoClipboard");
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
            wide("共序岛 · 剪贴板").as_ptr(),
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
        let f = font(dpi(owner), 12, 400, "Microsoft YaHei UI");
        SetPropW(hwnd, wide(FONT_PROP).as_ptr(), f);
        SetPropW(hwnd, wide(DPI_PROP).as_ptr(), dpi(owner) as usize as HANDLE);
        SetPropW(
            hwnd,
            wide(TAB_PROP).as_ptr(),
            Tab::Text.property() as HANDLE,
        );
        for (id, class, label, flags) in [
            (CLOSE, "BUTTON", "×", BS_OWNERDRAW as u32),
            (TAB_TEXT, "BUTTON", "", BS_OWNERDRAW as u32),
            (TAB_IMAGE, "BUTTON", "", BS_OWNERDRAW as u32),
            (CLEAR, "BUTTON", "清空", BS_OWNERDRAW as u32),
            (
                LIST,
                "LISTBOX",
                "",
                LBS_NOTIFY as u32
                    | LBS_OWNERDRAWFIXED as u32
                    | LBS_NOINTEGRALHEIGHT as u32
                    | WS_VSCROLL
                    | WS_CLIPCHILDREN,
            ),
        ] {
            let child = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(label).as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | flags,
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
            if id != LIST {
                panel::track(child, false);
            }
            SendMessageW(child, WM_SETFONT, f as usize, 0);
        }
        if SetWindowSubclass(GetDlgItem(hwnd, LIST), Some(list_proc), 1, 0) == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let list = GetDlgItem(hwnd, LIST);
        if !scrollbar::install(list) {
            return Err("无法初始化剪贴板滚动条".into());
        }
        position(hwnd, owner);
        layout(hwnd);
        panel::style(hwnd);
        Ok(result)
    }
    unsafe fn update(&self) {
        if !panel::current(self.hwnd, clipboard::snapshot().revision) {
            refresh(self.hwnd);
        }
    }
    pub unsafe fn sync(&mut self) {
        if self.visible() {
            position(self.hwnd, self.owner);
            self.update();
        }
    }
    pub unsafe fn show(&mut self) {
        position(self.hwnd, self.owner);
        self.update();
        ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        if IsWindowVisible(self.hwnd) == 0 {
            ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
    }
    pub unsafe fn hide(&self) {
        ShowWindow(self.hwnd, SW_HIDE);
    }
    pub unsafe fn visible(&self) -> bool {
        IsWindowVisible(self.hwnd) != 0
    }
    pub unsafe fn theme(&self) {
        grid::leave(GetDlgItem(self.hwnd, LIST));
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
    fn preview_collapses_whitespace_and_truncates() {
        assert_eq!(
            preview_text("  第一行\r\n\r\n第二行  末尾 "),
            "第一行 第二行 末尾"
        );
        assert_eq!(preview_text(""), "");
        let long = "字".repeat(PREVIEW_CHARS + 40);
        let preview = preview_text(&long);
        assert!(preview.ends_with('…'));
        assert_eq!(preview.chars().count(), PREVIEW_CHARS + 1);
        assert_eq!(clipboard_size(0), "0 B");
        assert_eq!(clipboard_size(1536), "1.5 KB");
        assert_eq!(clipboard_size(2 * 1024 * 1024), "2.0 MB");
    }

    #[test]
    fn tab_matches_only_its_own_content_kind() {
        let text = Content::Text("a".into());
        let image = Content::Image {
            width: 1,
            height: 1,
            png: Vec::new().into(),
            thumb: Thumb {
                width: 1,
                height: 1,
                rgba: vec![0; 4],
            },
        };
        assert!(Tab::Text.matches(&text));
        assert!(!Tab::Image.matches(&text));
        assert!(Tab::Image.matches(&image));
        assert!(!Tab::Text.matches(&image));
    }

    #[test]
    #[ignore = "renders the clipboard panel with synthetic entries for visual inspection"]
    fn clipboard_panel_preview() {
        unsafe {
            let base = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("target/preview-env-clipboard");
            std::fs::create_dir_all(&base).unwrap();
            std::env::set_var("LOCALAPPDATA", &base);
            clipboard::fill_for_test();
            let class = wide("GongxudaoClipboardPreviewOwner");
            let instance = GetModuleHandleW(null());
            let wc = WNDCLASSW {
                lpfnWndProc: Some(DefWindowProcW),
                hInstance: instance,
                lpszClassName: class.as_ptr(),
                ..Default::default()
            };
            RegisterClassW(&wc);
            let owner = CreateWindowExW(
                0,
                class.as_ptr(),
                wide("owner").as_ptr(),
                WS_POPUP,
                120,
                120,
                420,
                44,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            assert!(!owner.is_null());
            let mut window = Window::new(owner).unwrap();
            window.show();
            let folder = base.join("Gongxudao/ClipboardPreview");
            std::fs::create_dir_all(&folder).unwrap();
            #[link(name = "user32")]
            unsafe extern "system" {
                #[link_name = "PrintWindow"]
                fn print_window(hwnd: HWND, dc: HDC, flags: u32) -> i32;
            }
            for (suffix, tab) in [("text", Tab::Text), ("images", Tab::Image)] {
                let command = if tab == Tab::Text {
                    TAB_TEXT
                } else {
                    TAB_IMAGE
                };
                SendMessageW(window.hwnd, WM_COMMAND, command as usize, 0);
                window.sync();
                for (name, choice) in [
                    ("dark", crate::config::theme::Choice::Dark),
                    ("light", crate::config::theme::Choice::Light),
                ] {
                    crate::config::theme::apply(choice);
                    window.theme();
                    window.sync();
                    RedrawWindow(
                        window.hwnd,
                        null(),
                        null_mut(),
                        RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN | RDW_UPDATENOW,
                    );
                    DwmFlush();
                    let mut bounds = RECT::default();
                    GetWindowRect(window.hwnd, &mut bounds);
                    let (w, h) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
                    let dc = CreateCompatibleDC(null_mut());
                    let info = BITMAPINFO {
                        bmiHeader: BITMAPINFOHEADER {
                            biSize: size_of::<BITMAPINFOHEADER>() as u32,
                            biWidth: w,
                            biHeight: -h,
                            biPlanes: 1,
                            biBitCount: 32,
                            ..Default::default()
                        },
                        ..Default::default()
                    };
                    let mut bits = null_mut();
                    let bitmap =
                        CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
                    assert!(!bitmap.is_null());
                    let old = SelectObject(dc, bitmap);
                    assert_ne!(print_window(window.hwnd, dc, 2), 0);
                    GdiFlush();
                    let mut pixels =
                        std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize)
                            .to_vec();
                    for pixel in pixels.as_chunks_mut::<4>().0 {
                        pixel.swap(0, 2);
                        pixel[3] = 255;
                    }
                    SelectObject(dc, old);
                    DeleteObject(bitmap);
                    DeleteDC(dc);
                    let mut encoder = png::Encoder::new(
                        std::fs::File::create(
                            folder.join(format!("clipboard-{suffix}-{name}.png")),
                        )
                        .unwrap(),
                        w as u32,
                        h as u32,
                    );
                    encoder.set_color(png::ColorType::Rgba);
                    encoder.set_depth(png::BitDepth::Eight);
                    encoder
                        .write_header()
                        .unwrap()
                        .write_image_data(&pixels)
                        .unwrap();
                }
            }
            window.hide();
            DestroyWindow(owner);
            clipboard::clear();
            crate::config::theme::apply(crate::config::theme::Choice::Dark);
        }
    }
}
