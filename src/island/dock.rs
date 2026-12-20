//! 主岛窗口的停靠交互：拖拽、吸附到最近的屏幕边，并把结果落盘。
use super::information;
use crate::commands::{ACTION, CLOSE_CARDS, RELAYOUT};
use crate::config::dock::{Edge, Position};
use crate::config::settings;
use crate::shell::silhouette;
use std::{cell::RefCell, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

fn clamp(value: i32, start: i32, span: i32) -> i32 {
    value.clamp(start, start + span.max(0))
}
pub fn anchored(work: RECT, w: i32, h: i32, edge: Edge, fraction: f64) -> POINT {
    let horizontal = (work.right - work.left - w).max(0);
    let vertical = (work.bottom - work.top - h).max(0);
    let fraction = fraction.clamp(0., 1.);
    match edge {
        Edge::Top => POINT {
            x: work.left + (horizontal as f64 * fraction).round() as i32,
            y: work.top,
        },
        Edge::Bottom => POINT {
            x: work.left + (horizontal as f64 * fraction).round() as i32,
            y: work.top + vertical,
        },
        Edge::Left => POINT {
            x: work.left,
            y: work.top + (vertical as f64 * fraction).round() as i32,
        },
        Edge::Right => POINT {
            x: work.left + horizontal,
            y: work.top + (vertical as f64 * fraction).round() as i32,
        },
    }
}
pub fn nearest(window: RECT, work: RECT) -> (Edge, f64, POINT) {
    let w = window.right - window.left;
    let h = window.bottom - window.top;
    let candidates = [
        (Edge::Top, (window.top - work.top).abs()),
        (Edge::Bottom, (work.bottom - window.bottom).abs()),
        (Edge::Left, (window.left - work.left).abs()),
        (Edge::Right, (work.right - window.right).abs()),
    ];
    let edge = candidates
        .into_iter()
        .min_by_key(|(_, distance)| *distance)
        .unwrap()
        .0;
    let (value, start, span) = match edge {
        Edge::Top | Edge::Bottom => (window.left, work.left, (work.right - work.left - w).max(0)),
        _ => (window.top, work.top, (work.bottom - work.top - h).max(0)),
    };
    let fraction = if span == 0 {
        0.
    } else {
        (clamp(value, start, span) - start) as f64 / span as f64
    };
    (edge, fraction, anchored(work, w, h, edge, fraction))
}

struct Drag {
    mouse: POINT,
    window: RECT,
    moved: bool,
    action: Option<usize>,
    alarm: bool,
}
struct State {
    hwnd: HWND,
    drag: Option<Drag>,
}
thread_local! {static STATE:RefCell<Option<State>>=const {RefCell::new(None)};}
pub fn install(hwnd: HWND) {
    STATE.with(|state| *state.borrow_mut() = Some(State { hwnd, drag: None }));
}
pub fn uninstall() {
    STATE.with(|state| *state.borrow_mut() = None);
}
pub fn shape_edge() -> Option<Edge> {
    if crate::region_debug_enabled() {
        return None;
    }
    let moving = STATE.with(|s| {
        s.try_borrow().ok().is_some_and(|s| {
            s.as_ref()
                .is_some_and(|s| s.drag.as_ref().is_some_and(|d| d.moved))
        })
    });
    if moving {
        None
    } else {
        settings::snapshot().dock.map(|p| p.edge)
    }
}
unsafe fn monitor_work(monitor: HMONITOR) -> RECT {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    GetMonitorInfoW(monitor, &mut info);
    info.rcWork
}
pub unsafe fn work_area(hwnd: HWND) -> RECT {
    let dragging = STATE.with(|s| {
        s.try_borrow()
            .ok()
            .is_some_and(|s| s.as_ref().is_some_and(|s| s.drag.is_some()))
    });
    if dragging {
        return monitor_work(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST));
    }
    let saved = settings::snapshot().dock;
    let point = saved.map_or(POINT { x: 0, y: 0 }, |p| POINT {
        x: p.monitor_x,
        y: p.monitor_y,
    });
    monitor_work(MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST))
}
pub unsafe fn place(hwnd: HWND, w: i32, h: i32, full_width: i32) {
    let work = work_area(hwnd);
    let dragging = STATE.with(|s| {
        s.try_borrow()
            .ok()
            .is_some_and(|s| s.as_ref().is_some_and(|s| s.drag.is_some()))
    });
    let p = silhouette::padding(GetDpiForWindow(hwnd).max(96));
    let point = if dragging {
        let mut current = RECT::default();
        GetWindowRect(hwnd, &mut current);
        POINT {
            x: current.left,
            y: current.top,
        }
    } else {
        let body = if let Some(saved) = settings::snapshot().dock {
            let home = super::home::view();
            let mut point = anchored(work, w, h, saved.edge, saved.fraction);
            if matches!(saved.edge, Edge::Top | Edge::Bottom) && !home.expanded() {
                let mut current = RECT::default();
                GetWindowRect(hwnd, &mut current);
                let fixed = if home.moving() && current.right > current.left {
                    current.left + p
                } else {
                    let entry =
                        super::paint::scale(super::home::WIDTH, GetDpiForWindow(hwnd).max(96));
                    anchored(work, entry, h, saved.edge, saved.fraction).x
                };
                point.x = clamp(fixed, work.left, work.right - work.left - w);
            }
            point
        } else {
            POINT {
                x: work.left + (work.right - work.left - full_width).max(0) / 2,
                y: work.top + (12 * GetDpiForWindow(hwnd).max(96) as i32 + 48) / 96,
            }
        };
        POINT {
            x: body.x - p,
            y: body.y - p,
        }
    };
    SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        point.x,
        point.y,
        w + 2 * p,
        h + 2 * p,
        SWP_NOACTIVATE,
    );
}
unsafe fn cursor_from_message(hwnd: HWND, lp: LPARAM) -> POINT {
    let mut point = POINT {
        x: (lp as u16) as i16 as i32,
        y: ((lp as usize >> 16) as u16) as i16 as i32,
    };
    ClientToScreen(hwnd, &mut point);
    point
}
pub unsafe fn handle(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if !matches!(
        msg,
        WM_LBUTTONDOWN
            | WM_LBUTTONUP
            | WM_MOUSEMOVE
            | WM_CAPTURECHANGED
            | WM_CANCELMODE
            | WM_KEYDOWN
    ) {
        return None;
    }
    STATE.with(|slot| {
        let Ok(mut guard) = slot.try_borrow_mut() else {
            return None;
        };
        let state = guard.as_mut()?;
        if state.hwnd != hwnd {
            return None;
        }
        match msg {
            WM_LBUTTONDOWN => {
                let mut window = RECT::default();
                GetWindowRect(hwnd, &mut window);
                let mouse = cursor_from_message(hwnd, lp);
                let mut client = mouse;
                ScreenToClient(hwnd, &mut client);
                let d = GetDpiForWindow(hwnd).max(96);
                let layout = information::current(d);
                let action = layout.hit(d, client);
                state.drag = Some(Drag {
                    mouse,
                    window,
                    moved: false,
                    action,
                    alarm: layout.alarm_target(d, client),
                });
                SetCapture(hwnd);
                Some(0)
            }
            WM_MOUSEMOVE | WM_LBUTTONUP if state.drag.is_some() => {
                let point = cursor_from_message(hwnd, lp);
                let drag = state.drag.as_mut().unwrap();
                let (dx, dy) = (point.x - drag.mouse.x, point.y - drag.mouse.y);
                let threshold = (4 * GetDpiForWindow(hwnd).max(96) as i32 / 96).max(4);
                let was_moved = drag.moved;
                if dx.abs() >= threshold || dy.abs() >= threshold {
                    drag.moved = true;
                }
                if drag.moved && !was_moved {
                    PostMessageW(hwnd, RELAYOUT, 0, 0);
                }
                if drag.moved {
                    let (x, y) = (drag.window.left + dx, drag.window.top + dy);
                    let mut current = RECT::default();
                    GetWindowRect(hwnd, &mut current);
                    SetWindowPos(
                        hwnd,
                        null_mut(),
                        x,
                        y,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                    crate::pet::offset_with_owner(hwnd, x - current.left, y - current.top);
                }
                if msg == WM_LBUTTONUP {
                    let completed = state.drag.take().unwrap();
                    let moved = completed.moved;
                    if GetCapture() == hwnd {
                        ReleaseCapture();
                    }
                    if !moved {
                        if completed.alarm {
                            PostMessageW(
                                hwnd,
                                crate::commands::TIMER_TAP,
                                GetMessageTime() as u32 as usize,
                                lp,
                            );
                        } else if completed.action == Some(crate::commands::TOGGLE_ISLAND) {
                            // 第二击可能落在上层序仔窗口，与它使用同一屏幕坐标系。
                            let screen =
                                (point.x as u16 as u32 | (point.y as u16 as u32) << 16) as LPARAM;
                            PostMessageW(
                                hwnd,
                                crate::commands::HOME_TAP,
                                (GetMessageTime() as u32 as usize) << 1,
                                screen,
                            );
                        } else if let Some(id) = completed.action {
                            PostMessageW(hwnd, ACTION, id, 0);
                        } else {
                            PostMessageW(hwnd, CLOSE_CARDS, 0, 0);
                        }
                    }
                    if moved {
                        PostMessageW(hwnd, crate::commands::HOME_TAP, 1, 0);
                        let mut window = RECT::default();
                        GetWindowRect(hwnd, &mut window);
                        let body = silhouette::body_rect(window, GetDpiForWindow(hwnd).max(96));
                        let work = monitor_work(MonitorFromRect(&body, MONITOR_DEFAULTTONEAREST));
                        let (edge, fraction, point) = nearest(body, work);
                        let p = silhouette::padding(GetDpiForWindow(hwnd).max(96));
                        let target = (point.x - p, point.y - p);
                        SetWindowPos(
                            hwnd,
                            null_mut(),
                            target.0,
                            target.1,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                        crate::pet::offset_with_owner(
                            hwnd,
                            target.0 - window.left,
                            target.1 - window.top,
                        );
                        let mut settings = settings::snapshot();
                        settings.dock = Some(Position {
                            edge,
                            fraction,
                            monitor_x: (work.left + work.right) / 2,
                            monitor_y: (work.top + work.bottom) / 2,
                        });
                        if let Err(error) = settings::save(settings) {
                            MessageBoxW(
                                hwnd,
                                crate::wide(&format!("停靠位置无法保存：{error}")).as_ptr(),
                                crate::wide("共序岛").as_ptr(),
                                MB_OK | MB_ICONERROR,
                            );
                        }
                        PostMessageW(hwnd, RELAYOUT, 0, 0);
                    }
                }
                Some(0)
            }
            WM_CAPTURECHANGED | WM_CANCELMODE | WM_KEYDOWN
                if state.drag.is_some() && (msg != WM_KEYDOWN || wp == VK_ESCAPE as usize) =>
            {
                let drag = state.drag.take().unwrap();
                PostMessageW(hwnd, crate::commands::HOME_TAP, 1, 0);
                if drag.moved {
                    let mut current = RECT::default();
                    GetWindowRect(hwnd, &mut current);
                    SetWindowPos(
                        hwnd,
                        null_mut(),
                        drag.window.left,
                        drag.window.top,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                    crate::pet::offset_with_owner(
                        hwnd,
                        drag.window.left - current.left,
                        drag.window.top - current.top,
                    );
                }
                if drag.moved {
                    PostMessageW(hwnd, RELAYOUT, 0, 0);
                }
                if GetCapture() == hwnd {
                    ReleaseCapture();
                }
                Some(0)
            }
            _ => None,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
        RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        }
    }
    #[test]
    fn all_four_edges_are_nearest_and_avoid_the_taskbar() {
        let work = rect(0, 0, 1920, 1040);
        for (r, expected) in [
            (rect(500, 5, 400, 64), Edge::Top),
            (rect(500, 970, 400, 64), Edge::Bottom),
            (rect(8, 400, 400, 64), Edge::Left),
            (rect(1500, 400, 400, 64), Edge::Right),
        ] {
            let (edge, _, p) = nearest(r, work);
            assert_eq!(edge, expected);
            assert!(
                p.x >= work.left
                    && p.y >= work.top
                    && p.x + 400 <= work.right
                    && p.y + 64 <= work.bottom
            );
        }
    }
    #[test]
    fn negative_monitor_coordinates_and_resizing_preserve_the_anchor() {
        let work = rect(-1920, -200, 1920, 1040);
        let (_, fraction, point) = nearest(rect(-410, 200, 400, 64), work);
        assert_eq!(point.x, -400);
        let resized = anchored(work, 600, 64, Edge::Right, fraction);
        assert_eq!(resized.x, -600);
        assert_eq!(resized.y, point.y);
    }
    #[test]
    fn oversized_windows_and_offscreen_positions_do_not_overflow_clamps() {
        let work = rect(0, 0, 300, 200);
        let (edge, fraction, _) = nearest(rect(-400, -300, 500, 250), work);
        let point = anchored(work, 500, 250, edge, fraction);
        assert_eq!((point.x, point.y), (0, 0));
    }
}
