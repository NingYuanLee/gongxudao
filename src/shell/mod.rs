//! 窗口外壳：形状、材质背景与系统入口。
//!
//! silhouette 决定一个窗口的轮廓与抗锯齿边，material 决定它的半透明背景，
//! tray 提供托盘入口。轮廓与材质互相配合才能画出一个完整窗口，因此两者
//! 放在同一层，而不是拆成上下两层。
pub(crate) mod material;
pub(crate) mod silhouette;
pub(crate) mod tray;

use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

/// 把子窗口收到的鼠标消息换算到父窗口坐标后转发过去。
pub(crate) unsafe fn forward_child(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let parent = GetParent(hwnd);
    let mut point = POINT {
        x: (lp as u16) as i16 as i32,
        y: ((lp as usize >> 16) as u16) as i16 as i32,
    };
    MapWindowPoints(hwnd, parent, &mut point, 1);
    let packed = ((point.x as u16 as u32) | ((point.y as u16 as u32) << 16)) as LPARAM;
    SendMessageW(parent, msg, wp, packed)
}
