//! 主岛绘制辅助：字体、圆角、文本与整窗合成。
//! 这里只负责把已经算好的布局画出来，不持有任何窗口状态。
use super::information;
use crate::config::settings;
use crate::config::theme::bg;
use crate::services::{calendar, weather};
use crate::wide;
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
};

pub(super) const fn rgb(r: u32, g: u32, b: u32) -> u32 {
    r | (g << 8) | (b << 16)
}

pub(super) fn scale(n: i32, dpi: u32) -> i32 {
    if n >= 0 {
        (n * dpi as i32 + 48) / 96
    } else {
        -((-n * dpi as i32 + 48) / 96)
    }
}
pub(super) unsafe fn dpi(hwnd: HWND) -> u32 {
    GetDpiForWindow(hwnd).max(96)
}
pub(super) unsafe fn font(d: u32, size: i32, weight: i32, face: &str) -> HFONT {
    CreateFontW(
        -scale(size, d),
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        0,
        0,
        CLEARTYPE_QUALITY as u32,
        0,
        wide(face).as_ptr(),
    )
}
pub(super) unsafe fn rounded(dc: HDC, rect: RECT, radius: i32, fill: u32, border: u32) {
    let old_brush = SelectObject(dc, GetStockObject(DC_BRUSH));
    let old_pen = SelectObject(dc, GetStockObject(DC_PEN));
    SetDCBrushColor(dc, fill);
    SetDCPenColor(dc, border);
    RoundRect(
        dc,
        rect.left,
        rect.top,
        rect.right,
        rect.bottom,
        radius,
        radius,
    );
    SelectObject(dc, old_pen);
    SelectObject(dc, old_brush);
}
pub(super) fn rect(d: u32, x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: scale(x, d),
        top: scale(y, d),
        right: scale(x + w, d),
        bottom: scale(y + h, d),
    }
}
// 固定木窗只合成一次，门帘共用同一张可复用画布，按可见进度与风相位失效。
pub(super) unsafe fn draw_perch(dc: HDC, d: u32, open: f32, seconds: f32) {
    #[derive(Default)]
    struct Window {
        side: i32,
        color: u32,
        wood: Vec<u8>,
        bitmap: Vec<u8>,
        cloth: Option<super::curtain::Cloth>,
        key: Option<(u8, u8)>,
    }
    thread_local! {static CACHE:std::cell::RefCell<Window>=std::cell::RefCell::default();}
    let side = scale(crate::pet::TUCK_SIDE, d);
    let color = bg();
    CACHE.with_borrow_mut(|cache| {
        if cache.side != side || cache.color != color {
            cache.side = side;
            cache.color = color;
            cache.key = None;
            cache.wood = crate::pet::character::window_pixels(side as u32).unwrap_or_else(|err| {
                eprintln!("绘制主岛小窗失败 {err}");
                Vec::new()
            });
            cache.cloth = Some(super::curtain::Cloth::new(side as u32));
            let [r, g, b] = crate::config::theme::channels(color);
            for pixel in cache.wood.as_chunks_mut::<4>().0 {
                let clear = 255 - u16::from(pixel[3]);
                for (component, background) in pixel[..3].iter_mut().zip([b, g, r]) {
                    *component = component
                        .saturating_add(((u16::from(background) * clear + 127) / 255) as u8);
                }
                pixel[3] = 255;
            }
        }
        if cache.wood.is_empty() {
            return;
        }
        let pull = (open.clamp(0., 1.) * 40.).round() as u8;
        let phase = if pull >= 36 {
            0
        } else {
            ((seconds * 15.).round() as u32 % 60) as u8
        };
        let key = (pull, phase);
        if cache.key != Some(key) {
            cache.bitmap.clone_from(&cache.wood);
            if let Some(cloth) = &cache.cloth {
                cloth.draw(
                    &mut cache.bitmap,
                    pull as f32 / 40.,
                    std::f32::consts::TAU * phase as f32 / 60.,
                );
            }
            cache.key = Some(key);
        }
        crate::icons::island_icons::blit(
            dc,
            scale(crate::pet::TUCK_X, d),
            scale(crate::pet::TUCK_Y, d),
            side,
            &cache.bitmap,
        );
    });
}

// 只为 UI 线程保留当前这一块画布。绘制期间从槽中取出，原生窗口重入时不会借用同一张位图。
thread_local! {static BOARD:std::cell::Cell<Option<Canvas>>=const{std::cell::Cell::new(None)};}
pub(super) fn release_board() {
    BOARD.set(None);
}
struct Backing {
    d: u32,
    color: u32,
    closed: bool,
    timer: bool,
    calendar: std::sync::Arc<calendar::CalendarInfo>,
    weather: std::sync::Arc<weather::View>,
    unread: usize,
    clipboard: bool,
    pixels: Vec<u8>,
}
struct Canvas {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    width: i32,
    height: i32,
    back: Option<Backing>,
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}
impl Canvas {
    unsafe fn new(dest: HDC, area: RECT) -> Option<Self> {
        let dc = CreateCompatibleDC(dest);
        if dc.is_null() {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: area.right,
                biHeight: -area.bottom,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = null_mut();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            if !bmp.is_null() {
                DeleteObject(bmp);
            }
            DeleteDC(dc);
            return None;
        }
        let old = SelectObject(dc, bmp);
        if old.is_null() {
            DeleteObject(bmp);
            DeleteDC(dc);
            return None;
        }
        Some(Self {
            dc,
            bmp,
            old,
            bits: bits.cast(),
            width: area.right,
            height: area.bottom,
            back: None,
        })
    }
    unsafe fn render(&mut self, d: u32, area: RECT) {
        use std::sync::Arc;
        let dc = self.dc;
        let size = self.width as usize * self.height as usize * 4;
        let state = super::home::view();
        let closed = state.closed();
        let color = bg();
        let inset = crate::shell::silhouette::padding(d);
        let seconds = crate::icons::seconds_now();
        if closed && !super::time_cards::ringing() {
            // 这一帧只有木窗。不枚举时区，不查询消息和剪贴板，也不修改背景缓存。
            self.clear(area, color);
            SetViewportOrgEx(dc, inset, inset, null_mut());
            draw_perch(dc, d, state.curtain, seconds);
        } else {
            let t = settings::clock();
            let calendar = calendar::for_date(t.wYear, t.wMonth, t.wDay);
            let weather = weather::view();
            let unread = crate::notify::notifications::snapshot().unread;
            let clipboard = crate::services::clipboard::has_history();
            let timer = super::time_cards::countdown().is_some();
            let layer = information::Board {
                d,
                calendar: &calendar,
                weather: &weather,
                unread,
                clipboard_active: clipboard,
            };
            let reusable = self.back.as_ref().filter(|b| {
                !state.moving()
                    && b.d == d
                    && b.color == color
                    && closed == b.closed
                    && b.timer == timer
                    && b.unread == unread
                    && b.clipboard == clipboard
                    && Arc::ptr_eq(&b.calendar, &calendar)
                    && Arc::ptr_eq(&b.weather, &weather)
            });
            if let Some(b) = reusable {
                GdiFlush();
                std::ptr::copy_nonoverlapping(b.pixels.as_ptr(), self.bits, size);
                SetViewportOrgEx(dc, inset, inset, null_mut());
            } else {
                self.clear(area, color);
                SetViewportOrgEx(dc, inset, inset, null_mut());
                layer.still(dc);
                if !state.moving() {
                    GdiFlush();
                    let mut pixels = self.back.take().map(|b| b.pixels).unwrap_or_default();
                    pixels.clear();
                    pixels.extend_from_slice(std::slice::from_raw_parts(self.bits, size));
                    self.back = Some(Backing {
                        d,
                        color,
                        closed,
                        timer,
                        calendar: calendar.clone(),
                        weather: weather.clone(),
                        unread,
                        clipboard,
                        pixels,
                    });
                }
            }
            layer.animate(dc, &t, seconds);
        }
        SetViewportOrgEx(dc, 0, 0, null_mut());
    }
    unsafe fn clear(&self, area: RECT, color: u32) {
        SetDCBrushColor(self.dc, color);
        FillRect(self.dc, &area, GetStockObject(DC_BRUSH));
    }
    unsafe fn present(&mut self, dest: HDC, r: RECT, d: u32, area: RECT) {
        use crate::shell::material;
        if material::active() {
            GdiFlush();
            let pixels = std::slice::from_raw_parts_mut(
                self.bits,
                self.width as usize * self.height as usize * 4,
            );
            material::finish_gdi(pixels);
            if material::present_ui(pixels, self.width, self.height) {
                return;
            }
            // 材质回退时以普通不透明颜色重画，不能把预乘后的半透明像素传给 BitBlt。
            self.render(d, area);
        }
        BitBlt(
            dest,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            self.dc,
            r.left,
            r.top,
            SRCCOPY,
        );
    }
}

pub(super) unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dest = BeginPaint(hwnd, &mut ps);
    let mut area = RECT::default();
    GetClientRect(hwnd, &mut area);
    if !dest.is_null() && area.right > 0 && area.bottom > 0 {
        let buffer = BOARD
            .take()
            .filter(|c| c.width == area.right && c.height == area.bottom);
        if let Some(mut c) = buffer.or_else(|| Canvas::new(dest, area)) {
            let d = dpi(hwnd);
            c.render(d, area);
            c.present(dest, ps.rcPaint, d, area);
            BOARD.set(Some(c));
        }
    }
    EndPaint(hwnd, &ps);
}
