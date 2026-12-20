//! 对话与任务编辑用独立的原生窗口。输入、候选词、滚动和键盘导航交由系统控件。
use super::tasks::{combo, fill_providers, Draft};
use super::*;
use crate::icons::panels::{draw, Glyph};
use std::cell::Cell;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
pub(in crate::island) const CHAT_SEND: usize = 310;
pub(in crate::island) const CHAT_STOP: usize = 311;
pub(in crate::island) const CHAT_INPUT: usize = 312;
pub(in crate::island) const CHAT_OUTPUT: usize = 313;
pub(in crate::island) const CHAT_TASKS: usize = 314;
pub(in crate::island) const CHAT_CLEAR: usize = 315;
pub(in crate::island) const EDIT_SAVE: usize = 320;
pub(in crate::island) const EDIT_CANCEL: usize = 321;
pub(in crate::island) const EDIT_RUN: usize = 322;
pub(super) const NAME: usize = 323;
pub(super) const PROVIDER: usize = 324;
pub(super) const PLAN: usize = 325;
pub(super) const WHEN: usize = 326;
pub(in crate::island) const PROMPT: usize = 327;
pub(super) const ENABLED: usize = 328;
pub(super) const TOOLBOX: usize = 329;
const HINT: usize = 330;
const ALL: usize = 331;
const GROUP: usize = 340;
const LAST: usize = GROUP + 4;
const KINDS: [&str; 4] = ["daily", "interval", "once", "idle"];
const FORM_W: i32 = 790;
const FORM_H: i32 = 554;

struct View {
    owner: HWND,
    editor: bool,
    d: Cell<u32>,
    group: Cell<usize>,
    mask: Cell<u64>,
    enabled: Cell<bool>,
    focus: Cell<usize>,
    working: Cell<bool>,
    font: Cell<HFONT>,
    chat: Option<chat::Chat>,
}
impl View {
    fn edit(&self) -> bool {
        self.editor
    }
    fn dimensions(&self) -> (i32, i32) {
        if self.edit() {
            (FORM_W, FORM_H)
        } else {
            (chat::W, chat::H)
        }
    }
    fn tools(&self) -> impl Iterator<Item = (usize, &'static tools::Tool)> {
        let g = self.group.get();
        tools::ALL
            .iter()
            .enumerate()
            .filter(move |(_, t)| t.scheduled() && t.group() == g)
    }
    fn selected(&self) -> Vec<String> {
        tools::ALL
            .iter()
            .enumerate()
            .filter(|(i, t)| t.scheduled() && self.mask.get() & (1u64 << i) != 0)
            .map(|(_, t)| t.name.to_owned())
            .collect()
    }
    fn all(&self) -> bool {
        self.tools().all(|(i, _)| self.mask.get() & (1 << i) != 0)
    }
    unsafe fn update_list(&self, w: HWND) {
        let list = GetDlgItem(w, TOOLBOX as i32);
        SendMessageW(list, LB_RESETCONTENT, 0, 0);
        for (i, t) in self.tools() {
            let row = SendMessageW(list, LB_ADDSTRING, 0, wide(t.title).as_ptr() as isize);
            if row >= 0 {
                SendMessageW(list, LB_SETITEMDATA, row as usize, i as isize);
            }
        }
        SendMessageW(list, LB_SETTOPINDEX, 0, 0);
        scrollbar::sync(list);
        self.mark(w);
    }
    unsafe fn mark(&self, w: HWND) {
        SetWindowTextW(
            GetDlgItem(w, ALL as i32),
            wide(if self.all() {
                "清空本组"
            } else {
                "全选本组"
            })
            .as_ptr(),
        );
        for i in GROUP..=LAST {
            InvalidateRect(GetDlgItem(w, i as i32), null(), 0);
        }
        InvalidateRect(GetDlgItem(w, TOOLBOX as i32), null(), 0);
        InvalidateRect(w, null(), 0);
    }
    unsafe fn position(&self, w: HWND) {
        let d = self.d.get();
        let new = font(d, 14, 400, "Microsoft YaHei UI");
        let place = |id: usize, x: i32, y: i32, width: i32, height: i32| {
            let child = GetDlgItem(w, id as i32);
            if child.is_null() {
                return;
            }
            SendMessageW(child, WM_SETFONT, new as usize, 0);
            SetWindowPos(
                child,
                null_mut(),
                scale(x, d),
                scale(y, d),
                scale(width, d).max(1),
                scale(height, d).max(1),
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
            if matches!(id, PLAN | PROVIDER) {
                SendMessageW(child, CB_SETITEMHEIGHT, 0, scale(25, d) as isize);
                SendMessageW(
                    child,
                    CB_SETITEMHEIGHT,
                    usize::MAX,
                    (scale(29, d) - 6).max(12) as isize,
                );
            }
            if id == TOOLBOX {
                SendMessageW(
                    child,
                    LB_SETITEMHEIGHT,
                    0,
                    scale(49, d).clamp(1, 255) as isize,
                );
            }
            if matches!(id, PROMPT | TOOLBOX) {
                scrollbar::sync(child)
            }
        };
        if self.edit() {
            place(NAME, 38, 54, 225, 22);
            place(ENABLED, 278, 48, 76, 32);
            place(PROVIDER, 30, 116, 324, 172);
            place(PLAN, 30, 181, 161, 176);
            place(WHEN, 215, 186, 128, 22);
            place(PROMPT, 38, 254, 307, 201);
            place(ALL, 675, 25, 82, 29);
            for k in 0..5 {
                place(GROUP + k, 398 + k as i32 * 73, 66, 69, 32)
            }
            place(TOOLBOX, 399, 107, 356, 344);
            place(HINT, 23, 499, 444, 33);
            place(EDIT_RUN, 475, 499, 88, 34);
            place(EDIT_CANCEL, 573, 499, 88, 34);
            place(EDIT_SAVE, 671, 499, 98, 34);
        } else if let Some(chat) = &self.chat {
            chat.layout(w, d, new, &place, HINT);
        }
        let old = self.font.replace(new);
        if !old.is_null() {
            DeleteObject(old);
        }
    }
    unsafe fn draw(&self, w: HWND, dc: HDC, dirty: RECT) {
        use panel::{accent, canvas, label, primary, secondary, separator, surface, well};
        let d = self.d.get();
        if let Some(chat) = &self.chat {
            chat.paint(
                dc,
                d,
                dirty,
                self.focus.get() == CHAT_INPUT,
                self.working.get(),
            );
            return;
        }
        panel::solid(dc, dirty, canvas());
        let card = |x, y, b, h| {
            rounded(
                dc,
                rect(d, x, y, b, h),
                scale(21, d),
                surface(),
                separator(),
            )
        };
        let field = |x, y, b, h, k| {
            rounded(
                dc,
                rect(d, x, y, b, h),
                scale(12, d),
                well(),
                if self.focus.get() == k {
                    accent()
                } else {
                    well()
                },
            )
        };
        let caption = |x, y, b, s: &str| {
            label(
                dc,
                d,
                rect(d, x, y, b, 21),
                s,
                (13, 600, primary()),
                DT_LEFT,
            )
        };
        if self.edit() {
            card(16, 13, 352, 467);
            card(382, 13, 392, 467);
            caption(30, 23, 186, "任务名称");
            field(30, 48, 242, 34, NAME);
            caption(30, 89, 304, "执行代理");
            caption(30, 155, 160, "触发条件");
            let kind = SendMessageW(GetDlgItem(w, PLAN as i32), CB_GETCURSEL, 0, 0);
            caption(
                206,
                155,
                152,
                match kind {
                    1 => "间隔（分钟）",
                    3 => "静止（秒）",
                    _ => "时间（24 小时）",
                },
            );
            field(206, 180, 148, 33, WHEN);
            caption(30, 221, 305, "给序仔的提示词");
            field(30, 246, 324, 220, PROMPT);
            caption(
                399,
                28,
                236,
                &format!("可用工具   ·   已选 {} 项", self.mask.get().count_ones()),
            );
            label(
                dc,
                d,
                rect(d, 398, 454, 360, 21),
                "定时任务不能查看私人内容或操作电脑。",
                (12, 400, secondary()),
                DT_LEFT,
            );
        }
    }
    unsafe fn draw_control(&self, item: &DRAWITEMSTRUCT) {
        let id = item.CtlID as usize;
        let dc = item.hDC;
        let d = self.d.get();
        let r = item.rcItem;
        if let Some(chat) = &self.chat {
            chat.button(item, d, self.working.get());
            return;
        }
        if id == TOOLBOX {
            if item.itemID == u32::MAX {
                return;
            }
            let Some(t) = tools::ALL.get(item.itemData) else {
                return;
            };
            let checked = self.mask.get() & (1 << item.itemData) != 0;
            let active = item.itemState & ODS_SELECTED != 0 && GetFocus() == item.hwndItem;
            let bg = if active {
                panel::selection()
            } else {
                panel::surface()
            };
            panel::solid(dc, r, bg);
            let col = |x, y, w, h| {
                let mut c = rect(d, x, y, w, h);
                c.top += r.top;
                c.bottom += r.top;
                c
            };
            let fill = if checked {
                panel::blue()
            } else {
                panel::well()
            };
            rounded(
                dc,
                col(3, 14, 20, 20),
                scale(9, d),
                fill,
                if checked { fill } else { panel::separator() },
            );
            if checked {
                draw(
                    dc,
                    scale(4, d),
                    r.top + scale(15, d),
                    scale(18, d),
                    Glyph::Check,
                    fill,
                    Some(0xffffff),
                )
            }
            let width = (r.right - r.left) * 96 / d as i32 - 36;
            panel::label(
                dc,
                d,
                col(33, 3, width, 22),
                t.title,
                (14, 550, panel::primary()),
                DT_LEFT,
            );
            panel::label(
                dc,
                d,
                col(33, 24, width, 20),
                match t.name {
                    "island_status" => "查看位置、当前活动、主岛状态与鼠标静止时长。",
                    "calendar_get" => "查看主岛时间、农历、节气和传统节日。",
                    "pet_play" => "从 80 段动作中选一段，演完恢复跟随。",
                    "pet_wander" => "随机走动、表演，鼠标一动就恢复跟随。",
                    "pet_say" => "允许序仔将本次文字回复递给你并记入消息。",
                    "pet_preferences" => "修改常用表情和各项微动作的开关。",
                    "settings_get" => "查看主题、时区、互动偏好和功能开关。",
                    "timer_start" => "仅空闲时可以开始专注、短休息或长休息。",
                    "cuju_scores" => "查看进球、命中率、得分和碰撞次数。",
                    _ => t.detail,
                },
                (11, 400, panel::secondary()),
                DT_LEFT,
            );
            panel::solid(
                dc,
                RECT {
                    top: r.bottom - 1,
                    ..r
                },
                panel::separator(),
            );
            return;
        }
        if (GROUP..=LAST).contains(&id) || id == ENABLED {
            let bg = panel::surface();
            panel::solid(dc, r, bg);
            let (text, selected) = if id == ENABLED {
                let on = self.enabled.get();
                (
                    if on {
                        "已开启".into()
                    } else {
                        "已关闭".into()
                    },
                    on,
                )
            } else {
                let g = id - GROUP;
                let n = tools::ALL
                    .iter()
                    .enumerate()
                    .filter(|(i, t)| {
                        t.group() == g && t.scheduled() && self.mask.get() & (1 << i) != 0
                    })
                    .count();
                (format!("{} {n}", tools::GROUPS[g]), g == self.group.get())
            };
            let col = if selected {
                if id == ENABLED {
                    panel::tone(0x199d55, 0x23864a)
                } else {
                    panel::blue()
                }
            } else if panel::hot(item.hwndItem) != 0 {
                panel::hover()
            } else {
                panel::well()
            };
            rounded(
                dc,
                r,
                scale(14, d),
                col,
                if item.itemState & ODS_FOCUS != 0 {
                    panel::accent()
                } else {
                    col
                },
            );
            panel::label(
                dc,
                d,
                r,
                &text,
                (12, 600, if selected { 0xffffff } else { panel::primary() }),
                DT_CENTER,
            );
            return;
        }
        paint_button(item);
    }
}

unsafe extern "system" fn checklist(
    list: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    let parent = GetParent(list);
    let hit = || {
        let at = SendMessageW(list, LB_ITEMFROMPOINT, 0, lp);
        if at >> 16 != 0 {
            return -1;
        }
        let mut r = RECT::default();
        if SendMessageW(
            list,
            LB_GETITEMRECT,
            at as usize,
            (&mut r as *mut RECT) as isize,
        ) >= 0
            && PtInRect(&r, pointer_point(lp)) != 0
        {
            at
        } else {
            -1
        }
    };
    // 拖动浏览、滚动分组和失去捕获都不能改变已授予的工具。
    if msg == WM_LBUTTONDOWN {
        SetWindowLongPtrW(list, GWLP_USERDATA, hit() + 1);
    } else if matches!(msg, WM_CAPTURECHANGED | WM_CANCELMODE | LB_RESETCONTENT) {
        SetWindowLongPtrW(list, GWLP_USERDATA, 0);
    }
    if msg == WM_LBUTTONUP || msg == WM_KEYDOWN && wp == VK_SPACE as usize {
        let idx = if msg == WM_LBUTTONUP {
            let down = SetWindowLongPtrW(list, GWLP_USERDATA, 0) - 1;
            if down == hit() {
                down
            } else {
                -1
            }
        } else {
            if lp & (1 << 30) != 0 {
                return 0;
            }
            SendMessageW(list, LB_GETCURSEL, 0, 0)
        };
        if idx >= 0 {
            let key = SendMessageW(list, LB_GETITEMDATA, idx as usize, 0) as usize;
            if let Some(state) = (GetWindowLongPtrW(parent, GWLP_USERDATA) as *const View).as_ref()
            {
                if key < 64 && tools::ALL.get(key).is_some_and(|t| t.scheduled()) {
                    state.mask.set(state.mask.get() ^ (1u64 << key));
                    state.mark(parent)
                }
            }
        }
        if msg == WM_KEYDOWN {
            return 0;
        }
    }
    DefSubclassProc(list, msg, wp, lp)
}
unsafe extern "system" fn proc(w: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(v) = (GetWindowLongPtrW(w, GWLP_USERDATA) as *const View).as_ref() else {
        return DefWindowProcW(w, msg, wp, lp);
    };
    match msg {
        chat::READY if !v.editor => {
            RedrawWindow(w, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
            0
        }
        WM_NCHITTEST if !v.editor => {
            let mut point = POINT {
                x: lp as i16 as i32,
                y: (lp >> 16) as i16 as i32,
            };
            ScreenToClient(w, &mut point);
            if point.y < scale(98, v.d.get())
                && ChildWindowFromPointEx(w, point, CWP_SKIPINVISIBLE) == w
            {
                HTCAPTION as isize
            } else {
                HTCLIENT as isize
            }
        }
        WM_NCLBUTTONDBLCLK if !v.editor => 0,
        WM_MOUSEWHEEL if v.chat.as_ref().is_some_and(|c| c.has_messages()) => {
            SendMessageW(GetDlgItem(w, CHAT_OUTPUT as i32), msg, wp, lp)
        }
        WM_NCDESTROY => {
            SetWindowLongPtrW(w, GWLP_USERDATA, 0);
            DefWindowProcW(w, msg, wp, lp)
        }
        WM_ERASEBKGND => 1,
        WM_CLOSE => {
            ShowWindow(w, SW_HIDE);
            if let Some(c) = &v.chat {
                c.release()
            }
            if v.editor {
                PostMessageW(v.owner, ACTION, EDIT_CANCEL, 0);
            }
            0
        }
        WM_COMMAND => {
            let id = wp & 0xffff;
            let info = (wp >> 16) as u32;
            if info == BN_CLICKED {
                match id {
                    chat::CLOSE => {
                        PostMessageW(w, WM_CLOSE, 0, 0);
                    }
                    chat::FIRST..=chat::LAST => {
                        if !v.working.get() {
                            chat::use_idea(w, id)
                        }
                    }
                    ENABLED => {
                        v.enabled.set(!v.enabled.get());
                        InvalidateRect(lp as HWND, null(), 0);
                    }
                    GROUP..=LAST => {
                        v.group.set(id - GROUP);
                        v.update_list(w);
                    }
                    ALL => {
                        let all = v.all();
                        for (i, _) in v.tools() {
                            v.mask.set(if all {
                                v.mask.get() & !(1 << i)
                            } else {
                                v.mask.get() | (1 << i)
                            })
                        }
                        v.mark(w)
                    }
                    CHAT_SEND | CHAT_STOP | CHAT_TASKS | CHAT_CLEAR | EDIT_SAVE | EDIT_CANCEL
                    | EDIT_RUN => {
                        let action = if id == CHAT_SEND && v.working.get() {
                            CHAT_STOP
                        } else {
                            id
                        };
                        PostMessageW(v.owner, ACTION, action, 0);
                    }
                    _ => {}
                }
            } else if id == PLAN && info == CBN_SELCHANGE {
                let idx = SendMessageW(lp as HWND, CB_GETCURSEL, 0, 0);
                let edit = GetDlgItem(w, WHEN as i32);
                let prev = window_text(edit);
                let value = match idx {
                    1 => "60",
                    3 => "30",
                    _ if prev.contains(':') => &prev,
                    _ => "09:00",
                };
                SetWindowTextW(edit, wide(value).as_ptr());
                InvalidateRect(w, null(), 0);
            } else if matches!(info, EN_SETFOCUS | EN_KILLFOCUS) {
                v.focus.set(if info == EN_SETFOCUS { id } else { 0 });
                InvalidateRect(w, null(), 0);
            }
            0
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(w, &mut ps);
            panel::buffer(dc, ps.rcPaint, |dc| v.draw(w, dc, ps.rcPaint));
            EndPaint(w, &ps);
            0
        }
        WM_MEASUREITEM if wp == TOOLBOX && lp != 0 => {
            (*(lp as *mut MEASUREITEMSTRUCT)).itemHeight =
                scale(49, v.d.get()).clamp(1, 255) as u32;
            1
        }
        WM_DRAWITEM if lp != 0 => {
            v.draw_control(&*(lp as *const DRAWITEMSTRUCT));
            1
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let dc = wp as HDC;
            let id = GetDlgCtrlID(lp as HWND) as usize;
            if !v.editor {
                return chat::colors(dc, id == HINT);
            }
            let bg = match id {
                HINT => panel::canvas(),
                NAME | PROMPT | WHEN => panel::well(),
                _ => panel::surface(),
            };
            SetTextColor(
                dc,
                if id == HINT {
                    panel::secondary()
                } else {
                    panel::primary()
                },
            );
            SetBkColor(dc, bg);
            SetDCBrushColor(dc, bg);
            GetStockObject(DC_BRUSH) as isize
        }
        WM_DPICHANGED if lp != 0 => {
            let r = *(lp as *const RECT);
            fit(
                w,
                v,
                Some(POINT {
                    x: r.left,
                    y: r.top,
                }),
                wp as u32 & 0xffff,
            );
            0
        }
        _ => DefWindowProcW(w, msg, wp, lp),
    }
}
unsafe fn fit(w: HWND, v: &View, near: Option<POINT>, d: u32) {
    let area = if let Some(p) = near {
        monitor_work_for(RECT {
            left: p.x,
            top: p.y,
            right: p.x + 1,
            bottom: p.y + 1,
        })
    } else {
        dock::work_area(v.owner)
    };
    let (cw, ch) = v.dimensions();
    let (width, height) = (area.right - area.left, area.bottom - area.top);
    let mut frame = RECT::default();
    AdjustWindowRectExForDpi(
        &mut frame,
        GetWindowLongW(w, GWL_STYLE) as u32,
        0,
        GetWindowLongW(w, GWL_EXSTYLE) as u32,
        d,
    );
    let (extra_x, extra_y) = (frame.right - frame.left, frame.bottom - frame.top);
    let fit = d.min(
        ((width - extra_x - 16) * 96 / cw)
            .min((height - extra_y - 16) * 96 / ch)
            .max(55) as u32,
    );
    v.d.set(fit);
    let (sx, sy) = (scale(cw, fit) + extra_x, scale(ch, fit) + extra_y);
    let mut p = near.unwrap_or(POINT {
        x: area.left + (width - sx) / 2,
        y: area.top + (height - sy) / 2,
    });
    if !v.editor {
        if p.x + sx > area.right {
            p.x -= sx + scale(92, fit)
        }
        if p.y + sy > area.bottom {
            p.y -= sy - scale(56, fit)
        }
    }
    p.x =
        p.x.clamp(area.left + 4, (area.right - 4 - sx).max(area.left + 4));
    p.y =
        p.y.clamp(area.top + 4, (area.bottom - 4 - sy).max(area.top + 4));
    SetWindowPos(w, HWND_TOPMOST, p.x, p.y, sx, sy, SWP_NOACTIVATE);
    v.position(w);
    InvalidateRect(w, null(), 0);
}

pub(super) struct Form {
    pub hwnd: HWND,
    v: Box<View>,
    pub id: u32,
    choices: Vec<String>,
}
impl Drop for Form {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(self.hwnd) != 0 {
                DestroyWindow(self.hwnd);
            }
            let f = self.v.font.get();
            if !f.is_null() {
                DeleteObject(f);
            }
        }
    }
}
impl Form {
    unsafe fn new(owner: HWND, editor: bool, title: &str) -> Result<Self, String> {
        let class = wide(if editor {
            "GongxudaoTaskEditor"
        } else {
            "GongxudaoChat"
        });
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            style: if editor { 0 } else { CS_DROPSHADOW },
            lpfnWndProc: Some(proc),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_CONTROLPARENT,
            class.as_ptr(),
            wide(title).as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN | if editor { WS_CAPTION | WS_SYSMENU } else { 0 },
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
            return Err("无法创建序仔窗口。".into());
        }
        let v = Box::new(View {
            owner,
            editor,
            d: Cell::new(dpi(owner)),
            group: Cell::new(0),
            mask: Cell::new(0),
            enabled: Cell::new(false),
            focus: Cell::new(0),
            working: Cell::new(false),
            font: Cell::new(null_mut()),
            chat: (!editor).then(chat::Chat::default),
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, std::ptr::from_ref(&*v) as isize);
        let form = Self {
            hwnd,
            v,
            id: 0,
            choices: Vec::new(),
        };
        panel::style(hwnd);
        let ids: &[usize] = if editor {
            &[
                NAME,
                ENABLED,
                PROVIDER,
                PLAN,
                WHEN,
                PROMPT,
                GROUP,
                GROUP + 1,
                GROUP + 2,
                GROUP + 3,
                GROUP + 4,
                ALL,
                TOOLBOX,
                EDIT_RUN,
                EDIT_CANCEL,
                EDIT_SAVE,
                HINT,
            ]
        } else {
            &[
                CHAT_INPUT,
                CHAT_SEND,
                CHAT_CLEAR,
                CHAT_TASKS,
                chat::CLOSE,
                chat::FIRST,
                chat::FIRST + 1,
                chat::LAST,
                CHAT_OUTPUT,
                HINT,
            ]
        };
        for &id in ids {
            let (kind, caption, style) = match id {
                PLAN | PROVIDER => ("COMBOBOX", "", CBS_DROPDOWNLIST as u32 | WS_VSCROLL),
                NAME | WHEN => ("EDIT", "", ES_AUTOHSCROLL as u32),
                PROMPT => (
                    "EDIT",
                    "",
                    (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32 | WS_VSCROLL,
                ),
                CHAT_INPUT => (
                    "EDIT",
                    "",
                    (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32,
                ),
                CHAT_OUTPUT => ("STATIC", "", WS_CLIPCHILDREN | 0x0100),
                TOOLBOX => (
                    "LISTBOX",
                    "",
                    (LBS_OWNERDRAWFIXED | LBS_HASSTRINGS | LBS_NOINTEGRALHEIGHT | LBS_NOTIFY)
                        as u32
                        | WS_VSCROLL,
                ),
                HINT => ("STATIC", "", 0x0080 | 0x0200 | 0x4000), // SS_NOPREFIX | SS_CENTERIMAGE | SS_ENDELLIPSIS
                _ => (
                    "BUTTON",
                    match id {
                        ENABLED => "启用任务",
                        GROUP..=LAST => tools::GROUPS[id - GROUP],
                        ALL => "全选本组",
                        EDIT_RUN => "试跑",
                        EDIT_CANCEL => "取消",
                        EDIT_SAVE => "保存",
                        chat::CLOSE => "关闭对话",
                        chat::FIRST..=chat::LAST => chat::IDEAS[id - chat::FIRST].0,
                        CHAT_SEND => "发送",
                        CHAT_CLEAR => "新对话",
                        CHAT_TASKS => "代理与任务",
                        _ => "",
                    },
                    BS_OWNERDRAW as u32,
                ),
            };
            let flags = WS_CHILD
                | WS_CLIPSIBLINGS
                | style
                | WS_VISIBLE
                | if id != HINT { WS_TABSTOP } else { 0 };
            let child = CreateWindowExW(
                0,
                wide(kind).as_ptr(),
                wide(caption).as_ptr(),
                flags,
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
                return Err(format!("创建控件 {id} 失败。"));
            }
            if kind == "BUTTON" || kind == "COMBOBOX" {
                panel::track(child, kind == "COMBOBOX")
            }
            if matches!(id, TOOLBOX | PROMPT) {
                scrollbar::install(child);
            }
            if id == TOOLBOX && SetWindowSubclass(child, Some(checklist), 4, 0) == 0 {
                return Err("工具列表无法启动。".into());
            }
            if matches!(id, CHAT_INPUT | NAME | WHEN | PROMPT) {
                SendMessageW(
                    child,
                    EM_SETLIMITTEXT,
                    match id {
                        NAME => 40,
                        WHEN => 8,
                        _ => plan::MAX_PROMPT,
                    },
                    0,
                );
            }
        }
        if let Some(c) = &form.v.chat {
            c.setup(hwnd)?;
        }
        Ok(form)
    }
    pub fn control(&self, id: usize) -> HWND {
        unsafe { GetDlgItem(self.hwnd, id as i32) }
    }
    pub unsafe fn set(&self, id: usize, s: &str) {
        let child = self.control(id);
        if window_text(child) != s {
            SetWindowTextW(child, wide(s).as_ptr());
        }
    }
    pub unsafe fn visible(&self) -> bool {
        IsWindowVisible(self.hwnd) != 0
    }
    pub unsafe fn hint(&self, s: &str) {
        self.set(HINT, s)
    }
    pub unsafe fn set_run_result(&self, s: &str) {
        self.hint(s);
        self.set(EDIT_RUN, "试跑");
        EnableWindow(self.control(EDIT_SAVE), 1);
    }
    unsafe fn present(&self, at: Option<POINT>) {
        #[cfg(test)]
        crate::island::panel_review::cloak(self.hwnd);
        if !self.v.editor {
            chat::load_portrait(self.hwnd);
        }
        fit(self.hwnd, &self.v, at, dpi(self.v.owner));
        if cfg!(test) {
            ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        } else {
            ShowWindow(self.hwnd, SW_SHOW);
            SetForegroundWindow(self.hwnd);
            SetFocus(self.control(if self.v.editor { NAME } else { CHAT_INPUT }));
        }
        for id in [PROMPT, TOOLBOX] {
            let c = self.control(id);
            if !c.is_null() {
                scrollbar::sync(c)
            }
        }
    }
    unsafe fn populate(&mut self, draft: &Draft, available: &[agent::Provider]) {
        self.id = draft.id;
        self.set(NAME, &draft.name);
        self.set(
            PROMPT,
            &draft.prompt.replace("\r\n", "\n").replace('\n', "\r\n"),
        );
        self.choices = available.iter().map(|p| p.id.to_owned()).collect();
        if !self.choices.contains(&draft.provider) {
            self.choices.push(draft.provider.clone())
        }
        fill_providers(self.control(PROVIDER), available, &draft.provider);
        let kind = self.control(PLAN);
        for label in ["每天", "每隔一段时间", "仅下一次", "鼠标静止后"] {
            combo(kind, label)
        }
        let (k, time) = draft.plan.fields();
        SendMessageW(
            kind,
            CB_SETCURSEL,
            KINDS.iter().position(|s| *s == k).unwrap_or_default(),
            0,
        );
        self.set(WHEN, &time);
        self.v.enabled.set(draft.enabled);
        self.v.mask.set(
            tools::ALL
                .iter()
                .enumerate()
                .filter(|(_, t)| t.scheduled() && draft.tools.iter().any(|s| s == t.name))
                .fold(0, |a, (i, _)| a | (1u64 << i)),
        );
        self.v.update_list(self.hwnd);
        self.hint("试跑使用当前草稿，只执行一次，不保存更改。");
    }
    pub(super) unsafe fn sync_choices(&mut self, available: &[agent::Provider], default: &str) {
        let popup = self.control(PROVIDER);
        let index = SendMessageW(popup, CB_GETCURSEL, 0, 0) as usize;
        let key = self
            .choices
            .get(index)
            .filter(|k| !k.is_empty())
            .cloned()
            .unwrap_or_else(|| default.into());
        self.choices = available.iter().map(|p| p.id.to_owned()).collect();
        if !self.choices.contains(&key) {
            self.choices.push(key.clone());
        }
        fill_providers(popup, available, &key);
    }
    pub unsafe fn draft(&self) -> Result<Draft, String> {
        let get = |id| window_text(self.control(id));
        let index = |id| SendMessageW(self.control(id), CB_GETCURSEL, 0, 0) as usize;
        let mut provider = self
            .choices
            .get(index(PROVIDER))
            .cloned()
            .unwrap_or_default();
        if provider == "none" {
            provider.clear()
        }
        Ok(Draft {
            id: self.id,
            name: get(NAME),
            prompt: get(PROMPT).replace("\r\n", "\n"),
            enabled: self.v.enabled.get(),
            tools: self.v.selected(),
            provider,
            plan: Plan::parse(
                KINDS.get(index(PLAN)).copied().ok_or("缺少触发条件。")?,
                &get(WHEN),
            )?,
        })
    }
    unsafe fn key(&self, msg: &MSG) -> bool {
        if !self.visible() || msg.hwnd != self.hwnd && IsChild(self.hwnd, msg.hwnd) == 0 {
            return false;
        }
        let active = GetDlgCtrlID(msg.hwnd) as usize;
        if active == CHAT_INPUT && self.v.chat.as_ref().is_some_and(|c| c.composing.get()) {
            return false;
        }
        if msg.message == WM_KEYDOWN {
            let key = msg.wParam as u16;
            let combo = matches!(active, PROVIDER | PLAN)
                && SendMessageW(msg.hwnd, CB_GETDROPPEDSTATE, 0, 0) != 0;
            if key == VK_ESCAPE && !combo {
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
                return true;
            }
            if key == VK_RETURN && active == CHAT_INPUT && GetKeyState(VK_SHIFT as i32) >= 0 {
                if !self.v.working.get() {
                    PostMessageW(self.v.owner, ACTION, CHAT_SEND, 0);
                }
                return true;
            }
            if key == VK_RETURN && self.v.editor && GetKeyState(VK_CONTROL as i32) < 0 {
                PostMessageW(self.v.owner, ACTION, EDIT_SAVE, 0);
                return true;
            }
        }
        IsDialogMessageW(self.hwnd, msg) != 0
    }
}

impl Island {
    pub(in crate::island) unsafe fn open_chat(&mut self, pet: &mut pet::Pet) {
        if pet.ringing() {
            return;
        }
        self.close_cards();
        pet.dismiss_menu();
        pet.interrupt_wander();
        if self.assistant.providers.is_empty() {
            self.probe_providers()
        }
        if self.assistant.chat.is_none() {
            match Form::new(self.hwnd, false, "和序仔对话") {
                Ok(f) => self.assistant.chat = Some(f),
                Err(e) => {
                    MessageBoxW(self.hwnd, wide(&e).as_ptr(), wide("共序岛").as_ptr(), MB_OK);
                    return;
                }
            }
        }
        if self
            .assistant
            .active
            .as_ref()
            .is_some_and(|a| a.task.is_some() && !a.test)
        {
            self.cancel_request()
        }
        let r = pet.contact_rect();
        self.refresh_chat();
        let f = self.assistant.chat.as_ref().unwrap();
        if !f.visible() {
            f.present(Some(POINT {
                x: r.right + scale(12, dpi(self.hwnd)),
                y: r.top,
            }))
        } else {
            if !cfg!(test) {
                SetForegroundWindow(f.hwnd);
            }
            SetFocus(f.control(CHAT_INPUT));
        }
    }
    pub(super) unsafe fn refresh_chat(&self) {
        let a = &self.assistant;
        let Some(f) = &a.chat else { return };
        let busy = a.active.is_some();
        let label = a
            .providers
            .iter()
            .find(|p| p.id == a.prefs.provider)
            .map_or(
                if a.probe.is_some() {
                    "正在检测本机代理…"
                } else {
                    "请先选择可用的代理"
                },
                |p| p.name,
            );
        let mut turns: Vec<(&str, bool)> = Vec::new();
        for (q, s) in &a.history.messages {
            turns.push((q, false));
            turns.push((s, true));
        }
        if let Some(active) = a.active.as_ref().filter(|x| x.task.is_none()) {
            turns.push((&active.prompt, false));
            turns.push((&a.status, true));
        }
        if let Some(c) = &f.v.chat {
            c.set(f.hwnd, f.v.d.get(), f.v.font.get(), label, &turns, busy);
        }
        f.v.working.set(busy);
        f.set(CHAT_SEND, if busy { "停止" } else { "发送" });
        InvalidateRect(f.control(CHAT_SEND), null(), 0);
        EnableWindow(f.control(CHAT_CLEAR), i32::from(!busy));
        f.hint(if busy {
            if turns.is_empty() {
                &a.status
            } else {
                "可以先写下一条，完成后再发送"
            }
        } else {
            "Enter 发送     Shift + Enter 换行"
        });
        RedrawWindow(
            f.hwnd,
            null(),
            null_mut(),
            RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_UPDATENOW,
        );
    }
    pub(super) unsafe fn edit_task(&mut self, t: Option<&Task>) -> Result<(), String> {
        if let Some(ref w) = self.assistant.editor {
            if w.visible() {
                SetForegroundWindow(w.hwnd);
                return Ok(());
            }
        }
        if self.assistant.providers.is_empty() {
            self.probe_providers()
        }
        let draft = Draft::from_task(t, &self.assistant.prefs.provider);
        let mut f = Form::new(
            self.hwnd,
            true,
            if t.is_some() {
                "编辑定时任务"
            } else {
                "添加定时任务"
            },
        )?;
        f.populate(&draft, &self.assistant.providers);
        f.present(None);
        self.assistant.editor = Some(f);
        Ok(())
    }
    pub(in crate::island) unsafe fn assistant_key(&self, msg: &MSG) -> bool {
        self.assistant.editor.as_ref().is_some_and(|f| f.key(msg))
            || self.assistant.chat.as_ref().is_some_and(|f| f.key(msg))
    }
    pub(in crate::island) unsafe fn assistant_theme(&self) {
        for f in [&self.assistant.chat, &self.assistant.editor]
            .into_iter()
            .flatten()
        {
            panel::style(f.hwnd);
            InvalidateRect(f.hwnd, null(), 1);
        }
    }
    unsafe fn commit_task(&mut self, pet: &mut pet::Pet, trial: bool) -> Result<(), String> {
        let form = self
            .assistant
            .editor
            .as_ref()
            .ok_or("请先打开任务编辑器。")?;
        if self.assistant.active.as_ref().is_some_and(|a| a.test) {
            self.cancel_request();
            return Ok(());
        }
        let mut draft = form.draft()?;
        if trial {
            if draft.name.trim().is_empty() {
                draft.name = "临时试跑".into()
            }
            let mut sandbox = self.assistant.prefs.clone();
            let id = draft.apply(&mut sandbox)?;
            let task = sandbox.task_mut(id)?.clone();
            self.start_request(pet, task.prompt.clone(), Some(task), true)?;
            if let Some(f) = &self.assistant.editor {
                f.hint("试跑中，按「停止」取消。");
                f.set(EDIT_RUN, "停止");
                EnableWindow(f.control(EDIT_SAVE), 0);
            }
        } else {
            self.save_draft(draft)?;
            self.assistant.editor = None;
            self.set(TASK_STATUS, "任务已保存。");
        }
        Ok(())
    }
    pub(in crate::island) unsafe fn assistant_action(&mut self, id: usize, pet: &mut pet::Pet) {
        let result = match id {
            CHAT_STOP => {
                self.cancel_request();
                return;
            }
            CHAT_TASKS => {
                if let Some(chat) = &self.assistant.chat {
                    SendMessageW(chat.hwnd, WM_CLOSE, 0, 0);
                }
                self.open_settings(Some(settings_window::Page::Tasks));
                return;
            }
            CHAT_CLEAR => {
                if self.assistant.active.is_none() {
                    self.assistant.history = Transcript::default();
                    self.refresh_chat();
                }
                return;
            }
            CHAT_SEND => {
                let Some(chat) = &self.assistant.chat else {
                    return;
                };
                if self.assistant.probe.is_some() && self.assistant.providers.is_empty() {
                    chat.hint("正在查找代理，输入内容已保留");
                    return;
                }
                let input = chat.control(CHAT_INPUT);
                let prompt = window_text(input).trim().to_owned();
                match self.start_request(pet, prompt, None, false) {
                    Ok(()) => {
                        SetWindowTextW(input, wide("").as_ptr());
                        SetFocus(input);
                    }
                    Err(e) => {
                        if let Some(chat) = &self.assistant.chat {
                            chat.hint(&e)
                        }
                    }
                }
                return;
            }
            PROVIDERS => self.select_provider(),
            PROBE => {
                self.probe_providers();
                self.refresh_chat();
                return;
            }
            ADD_TASK => self.edit_task(None),
            TASK_STATUS => self.restore_task(),
            EDIT_SAVE | EDIT_RUN => self.commit_task(pet, id == EDIT_RUN),
            EDIT_CANCEL => {
                if self.assistant.active.as_ref().is_some_and(|a| a.test) {
                    self.cancel_request()
                }
                self.assistant.editor = None;
                return;
            }
            _ => return,
        };
        if let Err(e) = result {
            if matches!(id, EDIT_RUN | EDIT_SAVE) {
                if let Some(f) = &self.assistant.editor {
                    f.hint(&e)
                }
            } else {
                self.set(TASK_STATUS, &e)
            }
        }
    }
}
