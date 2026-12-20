//! 图片分段按行滚动，同一套方格坐标用于绘图、命中与悬停。列表里只存每行首项编号。
use super::*;
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::Rc,
};

pub(super) const COLUMNS: usize = 4;
pub(super) const HEIGHT: i32 = 73;
pub(super) const HOVER_TIMER: usize = 0x394;
const DWELL: u32 = 280;
const GAP: i32 = 5;
const CORNER: i32 = 7;

#[derive(Default)]
pub(super) struct State {
    pub ids: RefCell<Vec<usize>>,
    pub column: Cell<usize>,
    pub preview: preview::Preview,
    cursor: Cell<Option<LPARAM>>,
}

thread_local! {
    static VIEWS:RefCell<BTreeMap<usize,Rc<State>>>=const{RefCell::new(BTreeMap::new())};
}

pub(super) fn state(hwnd: HWND) -> Rc<State> {
    VIEWS.with(|v| v.borrow_mut().entry(hwnd as usize).or_default().clone())
}

pub(super) fn forget(hwnd: HWND) {
    VIEWS.with(|v| v.borrow_mut().remove(&(hwnd as usize)));
}

#[derive(Clone, Copy)]
pub(super) struct Tile {
    pub area: RECT,
    pub delete: RECT,
}

pub(super) fn tile(r: RECT, col: usize, d: u32) -> Tile {
    let w = (r.right - r.left).max(1);
    let h = (r.bottom - r.top).max(1);
    // 使用实际客户区宽度，滚动条显隐时不另加居中补白。逐列取整，首尾恰好贴边。
    let count = COLUMNS as i32;
    let gap = scale(GAP, d)
        .min((w - count).max(0) / (count - 1))
        .min(h - 1);
    let content = (w - gap * (count - 1)).max(count);
    let x = |i: i32| r.left + (i * content + count / 2) / count + i * gap;
    let area = RECT {
        left: x(col as i32),
        right: x(col as i32 + 1) - gap,
        top: r.top + gap / 2,
        bottom: r.bottom - (gap - gap / 2),
    };
    let side = (area.right - area.left).min(area.bottom - area.top);
    let b = scale(16, d).min(side);
    let margin = scale(4, d).min((side - b) / 2);
    let right = area.right - margin;
    let top = area.top + margin;
    Tile {
        area,
        delete: RECT {
            left: right - b,
            top,
            right,
            bottom: top + b,
        },
    }
}

impl Tile {
    fn radius(self, d: u32) -> i32 {
        scale(CORNER, d)
            .min((self.area.right - self.area.left) / 2)
            .min((self.area.bottom - self.area.top) / 2)
    }
    fn contains(self, p: POINT, d: u32) -> bool {
        let r = self.area;
        if p.x < r.left || p.y < r.top || p.x >= r.right || p.y >= r.bottom {
            return false;
        }
        let radius = self.radius(d);
        let dx = (p.x - p.x.clamp(r.left + radius, r.right - radius)).abs();
        let dy = (p.y - p.y.clamp(r.top + radius, r.bottom - radius)).abs();
        dx * dx + dy * dy <= radius * radius
    }
}

unsafe fn paint_tile(
    dc: HDC,
    t: Tile,
    d: u32,
    image: &Thumb,
    selected: bool,
    hot: bool,
    erase: bool,
) {
    let fill = panel::tone(0xf1f1f4, 0x39393d);
    let diameter = t.radius(d) * 2;
    let mut inner = t.area;
    let width = if hot {
        scale(2, d)
    } else if selected {
        scale(1, d)
    } else {
        0
    };
    if width > 0 {
        let color = if hot {
            panel::accent()
        } else {
            panel::secondary()
        };
        rounded(dc, t.area, diameter, color, color);
        InflateRect(&mut inner, -width, -width);
    }
    let curve = (diameter - 2 * width).max(1);
    rounded(dc, inner, curve, fill, fill);
    let saved = SaveDC(dc);
    if saved > 0 {
        clip_picture(dc, inner, curve);
        draw_thumb(dc, d, t.area, image, fill, true);
        RestoreDC(dc, saved);
    }
    let plate = if erase {
        panel::danger()
    } else {
        panel::tone(0xfefefe, 0x2a2a2d)
    };
    let stroke = if erase {
        plate
    } else {
        panel::tone(0xd1d1d6, 0x68686d)
    };
    let color = if erase {
        panel::WHITE
    } else {
        panel::primary()
    };
    let size = (t.delete.right - t.delete.left).min(t.delete.bottom - t.delete.top);
    rounded(dc, t.delete, size, plate, stroke);
    let icon = scale(11, d).min(size);
    let margin = (size - icon) / 2;
    draw(
        dc,
        t.delete.left + margin,
        t.delete.top + margin,
        icon,
        Glyph::Close,
        plate,
        Some(color),
    );
}

pub(super) unsafe fn row(item: &DRAWITEMSTRUCT) {
    let list = item.hwndItem;
    let state = state(GetParent(list));
    let d = dpi(list);
    let first = item.itemID as usize * COLUMNS;
    let ids = state.ids.borrow();
    let snapshot = clipboard::snapshot();
    let r = item.rcItem;
    let focus = item.itemState & ODS_SELECTED != 0 && GetFocus() == list;
    let hovered = panel::hot(list);
    let col = state.column.get().min(ids.len().saturating_sub(first + 1));
    panel::buffer(item.hDC, r, |dc| {
        panel::solid(dc, r, panel::surface());
        for i in first..(first + COLUMNS).min(ids.len()) {
            let Some(entry) = snapshot.entries.iter().find(|e| e.id == ids[i] as u64) else {
                continue;
            };
            let Content::Image { thumb, .. } = entry.content.as_ref() else {
                continue;
            };
            let hot = hovered / 2 == i + 1;
            paint_tile(
                dc,
                tile(r, i - first, d),
                d,
                thumb,
                focus && i - first == col,
                hot,
                hot && hovered % 2 == 1,
            );
        }
    });
}

unsafe fn item_rect(list: HWND, row: usize) -> Option<RECT> {
    let mut r = RECT::default();
    (SendMessageW(list, LB_GETITEMRECT, row, &mut r as *mut RECT as isize) != LB_ERR as isize)
        .then_some(r)
}

unsafe fn redraw(list: HWND, index: usize) {
    if let Some(r) = item_rect(list, index / COLUMNS) {
        InvalidateRect(list, &r, 0);
    }
}

#[derive(Clone, Copy)]
struct Hit {
    index: usize,
    id: usize,
    delete: bool,
}

unsafe fn hit(list: HWND, lp: LPARAM) -> Option<Hit> {
    let row = SendMessageW(list, LB_ITEMFROMPOINT, 0, lp) as usize;
    if row >> 16 != 0 {
        return None;
    }
    let r = item_rect(list, row)?;
    let pt = pointer_point(lp);
    if PtInRect(&r, pt) == 0 {
        return None;
    }
    let state = state(GetParent(list));
    let d = dpi(list);
    for col in 0..COLUMNS {
        let t = tile(r, col, d);
        if t.contains(pt, d) {
            let index = row * COLUMNS + col;
            let id = *state.ids.borrow().get(index)?;
            return Some(Hit {
                index,
                id,
                delete: PtInRect(&t.delete, pt) != 0,
            });
        }
    }
    None
}

unsafe fn hover(list: HWND, next: Option<Hit>) {
    let old = panel::hot(list);
    let key = next.map_or(0, |h| (h.index + 1) * 2 + usize::from(h.delete));
    if !panel::update_hot(list, key) {
        return;
    }
    KillTimer(list, HOVER_TIMER);
    let state = state(GetParent(list));
    if old >= 2 {
        redraw(list, old / 2 - 1);
    }
    if let Some(h) = next {
        redraw(list, h.index);
        if state.preview.active().is_some() && GetCapture() != list {
            reveal(list);
        } else if !h.delete && GetCapture() != list {
            SetTimer(list, HOVER_TIMER, DWELL, None);
        }
    }
}

pub(super) unsafe fn reset_hit(list: HWND) {
    if !list.is_null() {
        hover(list, None);
        SetWindowLongPtrW(list, GWLP_USERDATA, 0);
    }
}

pub(super) unsafe fn leave(list: HWND) {
    if list.is_null() {
        return;
    }
    reset_hit(list);
    let view = state(GetParent(list));
    view.cursor.set(None);
    view.preview.hide();
}

// 每次移动只改变悬停项。跨过格缝时保留最后一张预览，整面墙离开才关闭。
pub(super) unsafe fn refresh_hover(list: HWND) {
    let view = state(GetParent(list));
    if let Some(pos) = view.cursor.get() {
        let next = hit(list, pos);
        hover(list, next);
        if let Some(id) = view.preview.active() {
            if next.is_some() {
                reveal(list);
            } else if !view.ids.borrow().contains(&(id as usize)) {
                let last = view.ids.borrow().last().copied();
                if let Some(last) = last {
                    view.preview.show(GetParent(list), last as u64);
                }
            }
        }
    }
}

unsafe fn reveal(list: HWND) {
    KillTimer(list, HOVER_TIMER);
    let key = panel::hot(list);
    if key < 2 || IsWindowVisible(list) == 0 || GetCapture() == list {
        return;
    }
    let index = key / 2 - 1;
    let state = state(GetParent(list));
    let Some(id) = state.ids.borrow().get(index).copied() else {
        return;
    };
    let Some(row) = item_rect(list, index / COLUMNS) else {
        return;
    };
    let mut client = RECT::default();
    GetClientRect(list, &mut client);
    if row.top >= client.bottom || row.bottom <= 0 {
        return;
    }
    state.preview.show(GetParent(list), id as u64);
}

unsafe fn selected(list: HWND, state: &State) -> Option<usize> {
    let row = SendMessageW(list, LB_GETCURSEL, 0, 0);
    let last = state.ids.borrow().len().checked_sub(1)?;
    (row >= 0).then(|| (row as usize * COLUMNS + state.column.get()).min(last))
}

unsafe fn select(list: HWND, state: &State, index: usize) {
    let old = selected(list, state);
    state.column.set(index % COLUMNS);
    SendMessageW(list, LB_SETCURSEL, index / COLUMNS, 0);
    if let Some(i) = old {
        redraw(list, i);
    }
    redraw(list, index);
}

unsafe fn key(list: HWND, k: u16) -> bool {
    let state = state(GetParent(list));
    let Some(index) = selected(list, &state) else {
        return false;
    };
    let len = state.ids.borrow().len();
    let page = SendMessageW(list, LB_GETITEMHEIGHT, 0, 0).max(1) as i32;
    let mut client = RECT::default();
    GetClientRect(list, &mut client);
    let count = (client.bottom / page).max(1) as usize * COLUMNS;
    let next = match k {
        VK_LEFT => index.saturating_sub(1),
        VK_RIGHT => index + 1,
        VK_UP => {
            if index >= COLUMNS {
                index - COLUMNS
            } else {
                index
            }
        }
        VK_DOWN => {
            if (index / COLUMNS + 1) * COLUMNS < len {
                index + COLUMNS
            } else {
                index
            }
        }
        VK_PRIOR => index.saturating_sub(count),
        VK_NEXT => index + count,
        VK_HOME => 0,
        VK_END => len - 1,
        VK_RETURN | VK_DELETE => {
            let id = state.ids.borrow()[index] as u64;
            if k == VK_RETURN {
                copy_and_close(list, id)
            } else {
                delete_entry(list, id)
            }
            return true;
        }
        _ => return false,
    };
    select(list, &state, next.min(len - 1));
    true
}

#[cfg(test)]
pub(in crate::island) unsafe fn review_grid(hwnd: HWND, name: &str, photo: unsafe fn(HWND, &str)) {
    let list = GetDlgItem(hwnd, LIST);
    let state = state(hwnd);
    let d = dpi(list);
    let point = |r: RECT| {
        (((r.left + r.right) / 2) as u16 as u32 | (((r.top + r.bottom) / 2) as u16 as u32) << 16)
            as LPARAM
    };
    let mut panel_bounds = RECT::default();
    GetWindowRect(hwnd, &mut panel_bounds);
    let before = GetFocus();
    let mut fixed = None;
    let bounds = item_rect(list, 0).unwrap();
    let cells: [Tile; COLUMNS] = std::array::from_fn(|col| tile(bounds, col, d));
    assert_eq!(cells[0].area.left, bounds.left);
    assert_eq!(cells[COLUMNS - 1].area.right, bounds.right);
    for pair in cells.windows(2) {
        assert_eq!(pair[1].area.left - pair[0].area.right, scale(GAP, d));
    }
    let second = tile(item_rect(list, 1).unwrap(), 0, d);
    assert_eq!(second.area.top - cells[0].area.bottom, scale(GAP, d));
    for t in cells {
        assert!(!t.contains(
            POINT {
                x: t.area.left,
                y: t.area.top
            },
            d
        ));
    }
    for col in 0..COLUMNS {
        let t = tile(item_rect(list, 0).unwrap(), col, d);
        let pos = point(t.area);
        let h = hit(list, pos).unwrap();
        assert_eq!(h.index, col);
        assert!(!h.delete && hit(list, point(t.delete)).unwrap().delete);
        SendMessageW(list, WM_MOUSEMOVE, 0, pos);
        let start = std::time::Instant::now();
        let mut msg = MSG::default();
        if col == 0 {
            assert!(state.preview.empty());
            while PeekMessageW(&mut msg, list, WM_TIMER, WM_TIMER, PM_REMOVE) == 0 {
                assert!(start.elapsed().as_secs() < 3, "图片悬停计时器没有触发");
                std::thread::sleep(std::time::Duration::from_millis(7));
            }
            assert!(start.elapsed().as_millis() >= 220);
            DispatchMessageW(&msg);
        }
        assert_eq!(state.preview.active(), Some(h.id as u64));
        let popup = state.preview.window_handle();
        assert!(!popup.is_null() && IsWindowVisible(popup) != 0);
        assert_eq!(GetFocus(), before);
        let mut bounds = RECT::default();
        GetWindowRect(popup, &mut bounds);
        let place = (
            popup,
            bounds.left,
            bounds.top,
            bounds.right,
            bounds.bottom,
            state.preview.visibility_changes.get(),
        );
        assert_eq!(
            *fixed.get_or_insert(place),
            place,
            "卡片被重新打开或改变位置"
        );
        let mut overlap = RECT::default();
        assert_eq!(IntersectRect(&mut overlap, &bounds, &panel_bounds), 0);
        if col == 0 {
            while !state.preview.loaded() {
                if PeekMessageW(&mut msg, popup, preview::LOADED, preview::LOADED, PM_REMOVE) != 0 {
                    DispatchMessageW(&msg);
                }
                assert!(start.elapsed().as_secs() < 5, "没有按需加载预览图");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        photo(popup, &format!("card-{name}-{col}"));
        if col == 0 {
            photo(hwnd, &format!("grid-hover-{name}"));
        }
        SendMessageW(list, WM_MOUSEMOVE, 0, point(t.delete));
        assert_eq!(state.preview.active(), Some(h.id as u64));
        // 穿过格缝时仍保留上一格。下一张只替换已打开卡片中的内容。
        let gap = t.area.right as u16 as u32 | ((t.area.top + scale(23, d)) as u16 as u32) << 16;
        assert!(hit(list, gap as isize).is_none());
        SendMessageW(list, WM_MOUSEMOVE, 0, gap as isize);
        assert_eq!(state.preview.active(), Some(h.id as u64));
        assert_ne!(IsWindowVisible(popup), 0);
    }
    // 短时间扫过多张图片，旧结果不能覆盖最后停住的那一格。
    for i in 0..64 {
        SendMessageW(list, WM_MOUSEMOVE, 0, point(cells[i % COLUMNS].area));
    }
    assert_eq!(
        state.preview.active(),
        Some(state.ids.borrow()[COLUMNS - 1] as u64)
    );
    let end = std::time::Instant::now() + std::time::Duration::from_secs(4);
    let mut event = MSG::default();
    while !state.preview.loaded() {
        if PeekMessageW(
            &mut event,
            state.preview.window_handle(),
            preview::LOADED,
            preview::LOADED,
            PM_REMOVE,
        ) != 0
        {
            DispatchMessageW(&event);
        }
        assert!(
            std::time::Instant::now() < end,
            "连续切图后未收到最后一张大图"
        );
        std::thread::sleep(std::time::Duration::from_millis(4));
    }
    let pos = point(tile(item_rect(list, 0).unwrap(), 0, d).area);
    SendMessageW(list, WM_MOUSEMOVE, 0, pos);
    for i in [1, 3, 2, 0] {
        SendMessageW(list, LB_SETTOPINDEX, i, 0);
        assert_eq!(
            state.preview.active(),
            Some(state.ids.borrow()[i * COLUMNS] as u64)
        );
    }
    assert_eq!(fixed.unwrap().5, state.preview.visibility_changes.get());
    SendMessageW(list, panel::LEAVE, 0, 0);
    assert!(state.preview.empty() && IsWindowVisible(state.preview.window_handle()) == 0);
    SendMessageW(list, WM_MOUSEMOVE, 0, pos);
    reveal(list);
    assert!(!state.preview.empty());
    ShowWindow(hwnd, SW_HIDE);
    assert!(state.preview.empty() && IsWindowVisible(state.preview.window_handle()) == 0);
    eprintln!("{name} 宫格：四列圆角、两端贴齐，跨缝、删除区、滚动换图均未重开或移动预览，焦点及离开回收通过");
}

#[cfg(test)]
pub(in crate::island) unsafe fn verify_last_row(list: HWND) {
    let state = state(GetParent(list));
    let key = |k: u16| {
        SendMessageW(list, WM_KEYDOWN, k as usize, 0);
    };
    key(VK_END);
    assert_eq!(selected(list, &state), Some(28));
    key(VK_DOWN);
    assert_eq!(selected(list, &state), Some(28));
    let d = dpi(list);
    let point = |r: RECT| {
        (((r.left + r.right) / 2) as u16 as u32 | (((r.top + r.bottom) / 2) as u16 as u32) << 16)
            as LPARAM
    };
    let row = item_rect(list, 7).unwrap();
    assert!(hit(list, point(tile(row, 2, d).area)).is_none());
    let lp = point(tile(row, 0, d).delete);
    let h = hit(list, lp).unwrap();
    assert!(h.index == 28 && h.delete);
    SendMessageW(list, WM_LBUTTONDOWN, 1, lp);
    SendMessageW(list, WM_LBUTTONUP, 0, lp);
    assert!(!state.ids.borrow().contains(&h.id));
    assert_eq!(selected(list, &state), Some(27));
    assert!(hit(list, lp).is_none_or(|next| next.id != h.id));
}

pub(super) unsafe fn input(list: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            if GetCapture() != list {
                state(GetParent(list)).cursor.set(Some(lp));
                hover(list, hit(list, lp));
            }
            return 0;
        }
        panel::LEAVE | WM_NCDESTROY => leave(list),
        WM_CAPTURECHANGED | WM_CANCELMODE => {
            SetWindowLongPtrW(list, GWLP_USERDATA, 0);
        }
        WM_VSCROLL | WM_MOUSEWHEEL | LB_SETTOPINDEX => {
            let result = DefSubclassProc(list, msg, wp, lp);
            refresh_hover(list);
            return result;
        }
        LB_RESETCONTENT => reset_hit(list),
        WM_SETREDRAW if wp != 0 => {
            let result = DefSubclassProc(list, msg, wp, lp);
            refresh_hover(list);
            return result;
        }
        WM_TIMER if wp == HOVER_TIMER => {
            reveal(list);
            return 0;
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP => {
            let h = hit(list, lp);
            let action = h.map_or(0, |h| {
                if h.delete {
                    -(h.id as isize)
                } else {
                    h.id as isize
                }
            });
            if msg == WM_LBUTTONDOWN {
                KillTimer(list, HOVER_TIMER);
                if let Some(h) = h {
                    SetFocus(list);
                    select(list, &state(GetParent(list)), h.index);
                    SetCapture(list);
                    SetWindowLongPtrW(list, GWLP_USERDATA, action);
                }
            } else {
                let pressed = SetWindowLongPtrW(list, GWLP_USERDATA, 0);
                if GetCapture() == list {
                    ReleaseCapture();
                }
                if action != 0 && pressed == action {
                    if action < 0 {
                        delete_entry(list, (-action) as u64)
                    } else {
                        copy_and_close(list, action as u64)
                    }
                }
            }
            return 0;
        }
        WM_GETDLGCODE
            if matches!(
                wp as u16,
                VK_RETURN
                    | VK_DELETE
                    | VK_LEFT
                    | VK_RIGHT
                    | VK_UP
                    | VK_DOWN
                    | VK_HOME
                    | VK_END
                    | VK_PRIOR
                    | VK_NEXT
            ) =>
        {
            return DLGC_WANTALLKEYS as isize
        }
        WM_KEYDOWN => {
            KillTimer(list, HOVER_TIMER);
            if key(list, wp as u16) {
                refresh_hover(list);
                return 0;
            }
        }
        _ => {}
    }
    DefSubclassProc(list, msg, wp, lp)
}
