//! 对话记录在一块纸面内滚动。每条消息仍是 Windows 只读编辑框，支持选择和复制。
use super::*;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};

const TEXT_ID: usize = 900;
struct Row {
    handle: HWND,
    text: String,
    reply: bool,
    bubble: RECT,
}
#[derive(Default)]
pub(super) struct Feed {
    rows: RefCell<Vec<Row>>,
    top: Cell<i32>,
    total: Cell<i32>,
    height: Cell<i32>,
    line: Cell<i32>,
    d: Cell<u32>,
    thumb: Cell<Option<i32>>,
    wheel: Cell<i32>,
    tail: Cell<bool>,
}
impl Feed {
    pub(super) unsafe fn attach(&self, w: HWND) -> Result<(), String> {
        if SetWindowSubclass(w, Some(feed_proc), 91, std::ptr::from_ref(self) as usize) == 0 {
            return Err("无法创建对话记录。".into());
        }
        Ok(())
    }
    pub(super) fn empty(&self) -> bool {
        self.rows.borrow().is_empty()
    }
    fn end(&self) -> i32 {
        (self.total.get() - self.height.get()).max(0)
    }
    pub(super) unsafe fn replace(&self, w: HWND, messages: &[(&str, bool)], d: u32, font: HFONT) {
        let mut current = self.rows.borrow_mut();
        let size_changed = current.len() != messages.len();
        let mut changed = size_changed;
        while current.len() > messages.len() {
            if let Some(old) = current.pop() {
                DestroyWindow(old.handle);
            }
        }
        let mut full = String::new();
        for (index, &(text, reply)) in messages.iter().enumerate() {
            let value = text.replace("\r\n", "\n").replace('\n', "\r\n");
            full.push_str(if reply { "序仔　" } else { "你　" });
            full.push_str(&value);
            full.push_str("\r\n");
            if current.len() <= index {
                let h = CreateWindowExW(
                    0,
                    wide("EDIT").as_ptr(),
                    null(),
                    WS_CHILD
                        | WS_CLIPSIBLINGS
                        | (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL | ES_NOHIDESEL) as u32,
                    0,
                    0,
                    1,
                    1,
                    w,
                    (TEXT_ID + index * 2 + usize::from(reply)) as HMENU,
                    GetModuleHandleW(null()),
                    null(),
                );
                if h.is_null() {
                    break;
                }
                SetWindowSubclass(h, Some(row_proc), 92, 0);
                current.push(Row {
                    handle: h,
                    text: String::new(),
                    reply,
                    bubble: RECT::default(),
                });
            }
            let row = &mut current[index];
            if row.text != value {
                row.text = value;
                changed = true;
                SetWindowTextW(row.handle, wide(&row.text).as_ptr());
                SendMessageW(row.handle, EM_SETSEL, 0, 0);
            }
        }
        // 屏幕阅读器和窗口测试可取得连续文本。自绘只负责气泡，正文由原生控件排版。
        if changed {
            SetWindowTextW(w, wide(&full).as_ptr());
        }
        drop(current);
        if changed {
            self.tail.set(size_changed || self.top.get() >= self.end());
            self.layout(w, d, font);
        }
    }
    pub(super) unsafe fn layout(&self, w: HWND, d: u32, font: HFONT) {
        if font.is_null() {
            return;
        }
        let mut area = RECT::default();
        GetClientRect(w, &mut area);
        if area.right < 50 || area.bottom < 20 {
            return;
        }
        let follow = self.tail.get() || self.top.get() >= self.end();
        self.d.set(d);
        self.height.set(area.bottom);
        let dc = GetDC(w);
        let old = SelectObject(dc, font);
        let mut tm = TEXTMETRICW::default();
        GetTextMetricsW(dc, &mut tm);
        let line = tm.tmHeight.max(1);
        self.line.set(line);
        let pad = scale(12, d);
        let wrap = (area.right - scale(113, d)).max(pad);
        let mut y = scale(8, d);
        for row in &mut *self.rows.borrow_mut() {
            let h = row.handle;
            let mut width = scale(26, d);
            if row.text.len() > 480 || row.text.contains('\t') {
                width = wrap
            } else {
                for s in row.text.lines() {
                    let mut m = SIZE::default();
                    let data = wide(s);
                    GetTextExtentPoint32W(dc, data.as_ptr(), data.len() as i32 - 1, &mut m);
                    width = width.max(m.cx + scale(4, d)).min(wrap);
                }
            }
            SendMessageW(h, WM_SETFONT, font as usize, 0);
            SendMessageW(
                h,
                EM_SETMARGINS,
                (EC_LEFTMARGIN | EC_RIGHTMARGIN) as usize,
                0,
            );
            SetWindowPos(
                h,
                null_mut(),
                0,
                0,
                width,
                line * 2,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOREDRAW,
            );
            let lines = (SendMessageW(h, EM_GETLINECOUNT, 0, 0) as i32).max(1);
            let x = if row.reply {
                scale(44, d)
            } else {
                area.right - scale(14, d) - width - 2 * pad
            };
            row.bubble = RECT {
                left: x,
                top: y,
                right: x + width + 2 * pad,
                bottom: y + line * lines + scale(20, d),
            };
            y = row.bubble.bottom + scale(13, d);
        }
        SelectObject(dc, old);
        ReleaseDC(w, dc);
        self.total.set(y);
        self.move_to(w, if follow { self.end() } else { self.top.get() });
    }

    unsafe fn move_to(&self, w: HWND, value: i32) {
        let offset = value.clamp(0, self.end());
        self.top.set(offset);
        self.tail.set(offset == self.end());
        let d = self.d.get();
        let pad = scale(12, d);
        let edge = scale(10, d);
        let line = self.line.get().max(1);
        // 只让可见行进入窗口，超长回复不创建超过系统坐标上限的子窗口。
        for row in &*self.rows.borrow() {
            let h = row.handle;
            let r = row.bubble;
            let y = r.top - offset + edge;
            let bottom = r.bottom - offset - edge;
            if bottom <= 0 || y >= self.height.get() {
                ShowWindow(h, SW_HIDE);
                continue;
            }
            let skip = (-y).max(0) / line;
            let top = y + skip * line;
            let height =
                (bottom - top).min((self.height.get() - top).div_euclid(line) * line + line);
            SetWindowPos(
                h,
                null_mut(),
                r.left + pad,
                top,
                r.right - r.left - 2 * pad,
                height,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOREDRAW | SWP_SHOWWINDOW,
            );
            let first = SendMessageW(h, EM_GETFIRSTVISIBLELINE, 0, 0) as i32;
            if first != skip {
                SendMessageW(h, EM_LINESCROLL, 0, (skip - first) as isize);
            }
        }
        RedrawWindow(w, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
    }
    fn bar(&self, width: i32) -> RECT {
        let d = self.d.get();
        let h = self.height.get();
        let available = h - scale(10, d);
        let length = ((h as f64 * available as f64 / self.total.get().max(1) as f64) as i32)
            .max(scale(22, d));
        let top = scale(5, d)
            + (f64::from(available - length) * f64::from(self.top.get())
                / f64::from(self.end().max(1)))
            .round() as i32;
        RECT {
            left: width - scale(6, d),
            right: width - scale(2, d),
            top,
            bottom: top + length,
        }
    }
    unsafe fn paint(&self, w: HWND, dc: HDC, r: RECT) {
        panel::solid(dc, r, paper());
        let d = self.d.get();
        let offset = self.top.get();
        let Ok(rows) = self.rows.try_borrow() else {
            return;
        };
        for row in &*rows {
            let mut b = row.bubble;
            OffsetRect(&mut b, 0, -offset);
            if b.bottom < 0 || b.top > r.bottom {
                continue;
            }
            let fill = message(row.reply);
            let edge = if row.reply {
                line_ink()
            } else {
                tone(0x9bceaa, 0x438370)
            };
            let corner = scale(28, d);
            rounded(dc, b, corner, fill, edge);
            if row.reply {
                let shell = RECT {
                    left: scale(4, d),
                    top: b.top + scale(2, d),
                    right: scale(36, d),
                    bottom: b.top + scale(34, d),
                };
                rounded(
                    dc,
                    shell,
                    scale(32, d),
                    tone(0xe1eed3, 0x345848),
                    tone(0xc4d9af, 0x5d8666),
                );
                emblem(
                    dc,
                    scale(9, d),
                    shell.top + scale(5, d),
                    scale(22, d),
                    "paw",
                    tone(0xe1eed3, 0x345848),
                );
            }
        }
        if self.end() > 0 {
            let color = if self.thumb.get().is_some() {
                ink()
            } else {
                tone(0x98b9a2, 0x59837b)
            };
            rounded(dc, self.bar(r.right), scale(5, d), color, color)
        }
        if GetFocus() == w && GetWindowLongW(w, GWL_STYLE) as u32 & WS_VISIBLE != 0 {
            let mut edge = r;
            InflateRect(&mut edge, -1, -1);
            DrawFocusRect(dc, &edge);
        }
    }
}
unsafe extern "system" fn row_proc(
    h: HWND,
    m: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if m == WM_MOUSEWHEEL
        || m == WM_KEYDOWN
            && matches!(wp as u16, VK_PRIOR | VK_NEXT | VK_UP | VK_DOWN)
            && GetKeyState(VK_SHIFT as i32) >= 0
    {
        return SendMessageW(GetParent(h), m, wp, lp);
    }
    if m == WM_KEYDOWN && wp == b'A' as usize && GetKeyState(VK_CONTROL as i32) < 0 {
        SendMessageW(h, EM_SETSEL, 0, -1);
        return 0;
    }
    DefSubclassProc(h, m, wp, lp)
}
unsafe extern "system" fn feed_proc(
    w: HWND,
    m: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    ptr: usize,
) -> LRESULT {
    let f = &*(ptr as *const Feed);
    let mut r = RECT::default();
    GetClientRect(w, &mut r);
    let d = f.d.get();
    let line = f.line.get().max(1);
    let (x, y) = (lp as i16 as i32, (lp >> 16) as i16 as i32);
    match m {
        // 原生 STATIC 会在 WM_SETTEXT 中越过 WM_PAINT 立即画一次未排版的整段文字。
        // 只交给 DefWindowProc 保留可访问名称，气泡与内容由本层和只读子控件合成。
        WM_SETTEXT | WM_GETTEXT | WM_GETTEXTLENGTH => return DefWindowProcW(w, m, wp, lp),
        WM_ERASEBKGND => return 1,
        WM_PAINT | WM_PRINTCLIENT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = if m == WM_PAINT {
                BeginPaint(w, &mut ps)
            } else {
                wp as HDC
            };
            if !dc.is_null() {
                panel::buffer(dc, r, |dc| f.paint(w, dc, r))
            }
            if m == WM_PAINT {
                EndPaint(w, &ps);
            }
            return 0;
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT => {
            let dc = wp as HDC;
            let bg = message(GetDlgCtrlID(lp as HWND) % 2 == 1);
            SetBkColor(dc, bg);
            SetTextColor(dc, ink());
            SetDCBrushColor(dc, bg);
            return GetStockObject(DC_BRUSH) as isize;
        }
        WM_MOUSEWHEEL => {
            let total = f.wheel.get() + ((wp >> 16) as i16 as i32) * line * 3;
            f.wheel.set(total % 120);
            f.move_to(w, f.top.get() - total / 120);
            return 0;
        }
        WM_KEYDOWN => {
            let p = f.top.get();
            let desired = match wp as u16 {
                VK_HOME => 0,
                VK_END => f.end(),
                VK_UP => p - line,
                VK_DOWN => p + line,
                VK_PRIOR => p - r.bottom + line,
                VK_NEXT => p + r.bottom - line,
                _ => return DefSubclassProc(w, m, wp, lp),
            };
            f.move_to(w, desired);
            return 0;
        }
        WM_LBUTTONDOWN => {
            if f.end() > 0 && x > r.right - scale(14, d) {
                let bar = f.bar(r.right);
                if y >= bar.top && y < bar.bottom {
                    f.thumb.set(Some(y - bar.top));
                    SetCapture(w);
                    InvalidateRect(w, null(), 0);
                } else {
                    f.move_to(
                        w,
                        f.top.get()
                            + if y < bar.top {
                                -r.bottom + line
                            } else {
                                r.bottom - line
                            },
                    );
                }
            } else {
                SetFocus(w);
            }
            return 0;
        }
        WM_MOUSEMOVE if f.thumb.get().is_some() => {
            let b = f.bar(r.right);
            let track = (r.bottom - scale(10, d) - (b.bottom - b.top)).max(1);
            let p = f64::from(y - f.thumb.get().unwrap_or_default() - scale(5, d))
                * f64::from(f.end())
                / f64::from(track);
            f.move_to(w, p.round() as i32);
            return 0;
        }
        WM_LBUTTONUP | WM_CANCELMODE | WM_CAPTURECHANGED => {
            if f.thumb.take().is_some() {
                if GetCapture() == w {
                    ReleaseCapture();
                }
                InvalidateRect(w, null(), 0);
            }
        }
        WM_SETFOCUS | WM_KILLFOCUS => {
            InvalidateRect(w, null(), 0);
        }
        _ => {}
    }
    DefSubclassProc(w, m, wp, lp)
}
