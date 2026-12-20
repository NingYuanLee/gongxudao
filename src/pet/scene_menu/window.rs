//! 不激活的分层窗口。只接收手绘按钮上的点击，交给与右键菜单相同的命令链。
use super::{
    layout::{self, Button, Dot},
    render::Canvas,
    Open, Target,
};
use crate::{
    commands::{ACTION, MENU},
    wide,
};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub(super) const CLASS: &str = "GongxudaoSceneMenu";

struct Route {
    hwnd: HWND,
    owner: HWND,
    buttons: Vec<Button>,
    dpi: u32,
    down: Option<Target>,
    hot: Option<Target>,
}
thread_local! {
    static ROUTE:RefCell<Option<Route>>=const{RefCell::new(None)};
}
fn hit(hwnd: HWND, p: POINT) -> Option<Target> {
    ROUTE.with_borrow(|slot| {
        let r = slot.as_ref().filter(|r| r.hwnd == hwnd)?;
        layout::hit(&r.buttons, Dot::from(p), r.dpi, r.hot)
    })
}

fn point(l: LPARAM) -> POINT {
    POINT {
        x: l as i16 as i32,
        y: (l >> 16) as i16 as i32,
    }
}
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as isize,
        WM_NCHITTEST => {
            if hit(hwnd, point(l)).is_some() {
                HTCLIENT as isize
            } else {
                HTTRANSPARENT as isize
            }
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP => {
            let mut p = point(l);
            ClientToScreen(hwnd, &mut p);
            let target = hit(hwnd, p);
            let previous = ROUTE.with_borrow_mut(|slot| {
                let r = slot.as_mut().filter(|r| r.hwnd == hwnd)?;
                let old = r.down.take();
                if msg == WM_LBUTTONDOWN {
                    r.down = target;
                }
                old
            });
            if msg == WM_LBUTTONDOWN {
                if target.is_some() {
                    SetCapture(hwnd);
                }
            } else {
                if GetCapture() == hwnd {
                    ReleaseCapture();
                }
                if let Some(cmd) = target
                    .filter(|_| target == previous)
                    .and_then(Target::command)
                {
                    PostMessageW(GetWindow(hwnd, GW_OWNER), ACTION, cmd, 0);
                }
            }
            0
        }
        WM_CAPTURECHANGED | WM_CANCELMODE => {
            ROUTE.with_borrow_mut(|slot| {
                if let Some(r) = slot.as_mut().filter(|r| r.hwnd == hwnd) {
                    r.down = None;
                }
            });
            if msg == WM_CANCELMODE && GetCapture() == hwnd {
                ReleaseCapture();
            }
            0
        }
        WM_RBUTTONUP | WM_CONTEXTMENU => {
            PostMessageW(GetWindow(hwnd, GW_OWNER), MENU, 0, 0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

pub(super) unsafe fn hide_for_owner(owner: HWND) {
    let hwnd = ROUTE.with_borrow(|r| r.as_ref().filter(|r| r.owner == owner).map(|r| r.hwnd));
    if let Some(hwnd) = hwnd {
        ShowWindow(hwnd, SW_HIDE);
    }
}

pub(super) struct Popup {
    pub(super) hwnd: HWND,
}

impl Popup {
    pub unsafe fn new(owner: HWND) -> Option<Self> {
        let instance = GetModuleHandleW(null());
        let class = wide(CLASS);
        let wc = WNDCLASSW {
            hInstance: instance,
            lpfnWndProc: Some(procedure),
            hCursor: LoadCursorW(null_mut(), IDC_HAND),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return None;
        }
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class.as_ptr(),
            wide("序仔 · 情景演绎").as_ptr(),
            WS_POPUP,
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
            return None;
        }
        ROUTE.set(Some(Route {
            hwnd,
            owner,
            dpi: 96,
            buttons: vec![],
            down: None,
            hot: None,
        }));
        Some(Self { hwnd })
    }
    pub fn pressed(&self) -> bool {
        ROUTE.with_borrow(|r| {
            r.as_ref()
                .is_some_and(|r| r.hwnd == self.hwnd && r.down.is_some())
        })
    }
    pub unsafe fn present(&mut self, canvas: &mut Canvas, view: &Open, now: f32) -> bool {
        let light = crate::config::theme::is_light();
        let Ok(dirty) = canvas.update(view, now, light) else {
            return false;
        };
        if !dirty {
            return IsWindowVisible(self.hwnd) != 0;
        }
        let Some(frame) = &canvas.frame else {
            return false;
        };
        ROUTE.with_borrow_mut(|slot| {
            if let Some(r) = slot.as_mut() {
                r.dpi = view.layout.anchor.dpi;
                r.hot = view.hot;
                r.buttons.clone_from(&frame.buttons);
            }
        });
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        if UpdateLayeredWindow(
            self.hwnd,
            null_mut(),
            &frame.pos,
            &frame.size,
            frame.surface.dc,
            &POINT::default(),
            0,
            &blend,
            ULW_ALPHA,
        ) == 0
        {
            return false;
        }
        if IsWindowVisible(self.hwnd) == 0 {
            ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOMOVE,
            );
        }
        true
    }
}

impl Drop for Popup {
    fn drop(&mut self) {
        ROUTE.set(None);
        unsafe {
            if IsWindow(self.hwnd) != 0 {
                DestroyWindow(self.hwnd);
            }
        }
    }
}
