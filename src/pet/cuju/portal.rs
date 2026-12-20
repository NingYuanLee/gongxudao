//! 洞口、飘分、撞痕和高速残影共用的鼠标穿透窗口。按需创建，随主岛隐藏。
use super::{
    super::{character, Surface},
    field::{Edge, Gate},
};
use crate::wide;
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

thread_local! {
    static VISIBLE:RefCell<Vec<(HWND,HWND)>>=const { RefCell::new(Vec::new()) };
}
pub(crate) unsafe fn hide_for_owner(owner: HWND) {
    // ShowWindow 可同步回调，不能一直持有借用。
    for (parent, window) in VISIBLE.with(|v| v.borrow().clone()) {
        if owner == parent && IsWindow(window) != 0 {
            ShowWindow(window, SW_HIDE);
        }
    }
}

pub(super) struct Layer {
    height: i32,
    dirty: bool,
    owner: HWND,
    pub(super) hwnd: HWND,
    pet: HWND,
    art: Surface,
    pub(super) origin: POINT,
    opacity: u8,
}

/// 裁去原画底部的透明留白后再旋转，主岛窗框的原始坐标不动。
pub(super) fn gate_pixels(dst: &mut [u8], gate: Gate) -> Result<(), String> {
    let n = gate.width() as usize;
    let mut src = if gate.edge.corner() {
        const CORNER: &str = include_str!("../../../art/original/character/review/cuju-corner.svg");
        character::scenery_pixels(
            n as u32,
            format!(r#"<g transform="scale({})">{CORNER}</g>"#, 44. / 96.),
        )?
    } else {
        character::window_pixels(n as u32)?
    };
    if !gate.edge.corner() {
        let rows = src
            .rchunks_exact(n * 4)
            .take_while(|row| row.as_chunks::<4>().0.iter().all(|p| p[3] < 64))
            .count();
        let gap = rows * n * 4;
        let end = src.len() - gap;
        src.copy_within(..end, gap);
        src[..gap].fill(0);
    }
    rotated(dst, &src, n, gate.edge);
    Ok(())
}
fn rotated(dst: &mut [u8], src: &[u8], n: usize, edge: Edge) {
    if edge.turns() == 0 {
        dst.copy_from_slice(src);
        return;
    }
    for y in 0..n {
        for x in 0..n {
            let (u, v) = match edge.turns() {
                1 => (n - 1 - y, x),
                2 => (n - 1 - x, n - 1 - y),
                _ => (y, n - 1 - x),
            };
            let i = (y * n + x) * 4;
            let j = (v * n + u) * 4;
            dst[j..j + 4].copy_from_slice(&src[i..i + 4]);
        }
    }
}

impl Layer {
    pub unsafe fn gate(owner: HWND, pet: HWND, gate: Gate) -> Result<Self, String> {
        let width = gate.width();
        let art = Surface::new(width)?;
        gate_pixels(
            std::slice::from_raw_parts_mut(art.bits, (width * width * 4) as usize),
            gate,
        )?;
        let mut window = Self::new(owner, pet, "序仔 · 蹴鞠洞口", gate.origin(), art, width)?;
        if !window.show(106) {
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(window)
    }
    pub unsafe fn score(owner: HWND, pet: HWND, bounds: RECT) -> Result<Self, String> {
        Self::overlay(owner, pet, bounds, "序仔 · 进球得分")
    }
    pub fn move_to(&mut self, p: POINT) {
        self.dirty |= p.x != self.origin.x || p.y != self.origin.y;
        self.origin = p;
    }
    pub unsafe fn overlay(
        owner: HWND,
        pet: HWND,
        bounds: RECT,
        title: &str,
    ) -> Result<Self, String> {
        let height = bounds.bottom - bounds.top;
        let art = Surface::rectangle(bounds.right - bounds.left, height)?;
        Self::new(
            owner,
            pet,
            title,
            POINT {
                x: bounds.left,
                y: bounds.top,
            },
            art,
            height,
        )
    }
    unsafe fn new(
        owner: HWND,
        pet: HWND,
        title: &str,
        origin: POINT,
        art: Surface,
        height: i32,
    ) -> Result<Self, String> {
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED,
            wide("STATIC").as_ptr(),
            wide(title).as_ptr(),
            WS_POPUP | WS_DISABLED,
            origin.x,
            origin.y,
            art.side,
            height,
            owner,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        if hwnd.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        VISIBLE.with(|list| list.borrow_mut().push((owner, hwnd)));
        Ok(Self {
            height,
            hwnd,
            owner,
            pet,
            art,
            origin,
            opacity: 0,
            dirty: true,
        })
    }

    /// 与木窗一样，像素直接写入预乘 BGRA 位图。
    pub fn canvas(&mut self) -> tiny_skia::PixmapMut<'_> {
        self.dirty = true;
        let w = self.art.side as u32;
        let h = self.height as u32;
        let pixels =
            unsafe { std::slice::from_raw_parts_mut(self.art.bits, w as usize * h as usize * 4) };
        tiny_skia::PixmapMut::from_bytes(pixels, w, h).unwrap()
    }

    pub unsafe fn show(&mut self, opacity: u8) -> bool {
        let hidden = IsWindowVisible(self.hwnd) == 0;
        if IsWindowVisible(self.owner) == 0 || opacity == 0 {
            if !hidden {
                ShowWindow(self.hwnd, SW_HIDE);
            }
            return true;
        }
        if self.opacity == opacity && !hidden && !self.dirty {
            return true;
        }
        let size = SIZE {
            cx: self.art.side,
            cy: self.height,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: opacity,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        if UpdateLayeredWindow(
            self.hwnd,
            null_mut(),
            &self.origin,
            &size,
            self.art.dc,
            &POINT::default(),
            0,
            &blend,
            ULW_ALPHA,
        ) == 0
        {
            return false;
        }
        self.opacity = opacity;
        self.dirty = false;
        if hidden {
            return SetWindowPos(
                self.hwnd,
                self.pet,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER,
            ) != 0;
        }
        true
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        VISIBLE.with(|v| v.borrow_mut().retain(|&(_, window)| window != self.hwnd));
        unsafe {
            if IsWindow(self.hwnd) != 0 {
                DestroyWindow(self.hwnd);
            }
        }
    }
}
