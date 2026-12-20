//! Transparent device shelf below the main island capsule. It only draws
//! device glyphs and battery percentages through an owned layered window.
use super::paint::{dpi, scale};
use crate::config::theme;
use crate::services::{battery_badge, bluetooth::DeviceKind};
use crate::wide;
use std::{
    cell::Cell,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

pub(super) const GLYPH: i32 = 14;
pub(super) const ICON_TEXT_GAP: i32 = 3;
pub(super) const ITEM_GAP: i32 = 12;
pub(super) const ROW_HEIGHT: i32 = 20;
pub(super) const SHELF_GAP: i32 = 3;
const TEXT_SIZE: i32 = 10;
const TEXT_WEIGHT: i32 = 600;
const OUTLINE: i32 = 1;
const OUTLINE_OPACITY: u32 = 150;

#[derive(Clone, Copy)]
struct TextStyle {
    size: i32,
    weight: i32,
    face: &'static str,
}
const PERCENT: TextStyle = TextStyle {
    size: TEXT_SIZE,
    weight: TEXT_WEIGHT,
    face: "Segoe UI",
};
const PERCENT_CJK: TextStyle = TextStyle {
    size: TEXT_SIZE,
    weight: TEXT_WEIGHT,
    face: "Microsoft YaHei UI",
};

struct RowItem {
    kind: Option<DeviceKind>,
    stale: bool,
    color: [u8; 3],
    style: TextStyle,
    text: String,
    text_width: i32,
    width: i32,
    baseline: i32,
}
struct PreparedRow {
    width: i32,
    height: i32,
    pad: i32,
    outline_radius: i32,
    glyph_px: i32,
    icon_gap_px: i32,
    item_gap_px: i32,
    items: Vec<RowItem>,
}
struct Raster {
    width: i32,
    height: i32,
    pixels: Vec<u8>,
}

fn fit_devices(
    available: i32,
    widths: &[i32],
    gap: i32,
    overflow_width: impl Fn(usize) -> i32,
) -> (i32, usize, usize) {
    let count = widths.len();
    if count == 0 {
        return (0, 0, 0);
    }
    let row_width = |shown: usize, hidden: usize| -> i32 {
        let mut width = if shown > 0 {
            widths[..shown].iter().sum::<i32>() + gap * (shown as i32 - 1)
        } else {
            0
        };
        if hidden > 0 {
            if shown > 0 {
                width += gap;
            }
            width += overflow_width(hidden);
        }
        width
    };
    let all = row_width(count, 0);
    if all <= available {
        return (all, count, 0);
    }
    for shown in (1..count).rev() {
        let hidden = count - shown;
        let width = row_width(shown, hidden);
        if width <= available {
            return (width, shown, hidden);
        }
    }
    let hidden = count - 1;
    (row_width(1, hidden), 1, hidden)
}

fn place(body: RECT, work: RECT, width: i32, height: i32, d: u32) -> POINT {
    let gap = scale(SHELF_GAP, d);
    let below = body.bottom + gap;
    let above = body.top - gap - height;
    let y = if below + height <= work.bottom {
        below
    } else if above >= work.top {
        above
    } else {
        (work.bottom - height).max(work.top)
    };
    let centered = body.left + (body.right - body.left - width) / 2;
    let max_x = (work.right - width).max(work.left);
    let max_y = (work.bottom - height).max(work.top);
    POINT {
        x: centered.clamp(work.left, max_x),
        y: y.clamp(work.top, max_y),
    }
}

unsafe fn create_font(d: u32, style: TextStyle) -> HFONT {
    CreateFontW(
        -scale(style.size, d),
        0,
        0,
        0,
        style.weight,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        0,
        0,
        ANTIALIASED_QUALITY as u32,
        0,
        wide(style.face).as_ptr(),
    )
}

unsafe fn measure_text(
    dc: HDC,
    d: u32,
    value: &str,
    style: TextStyle,
    row_height: i32,
) -> (i32, i32) {
    let font = create_font(d, style);
    let old = SelectObject(dc, font);
    let text = wide(value);
    let mut extent = SIZE::default();
    GetTextExtentPoint32W(dc, text.as_ptr(), (text.len() - 1) as i32, &mut extent);
    let mut metrics = TEXTMETRICW::default();
    GetTextMetricsW(dc, &mut metrics);
    SelectObject(dc, old);
    DeleteObject(font);
    let baseline = row_height / 2 + (metrics.tmAscent - metrics.tmDescent) / 2;
    (extent.cx, baseline)
}

unsafe fn text_mask(
    value: &str,
    style: TextStyle,
    d: u32,
    width: i32,
    height: i32,
    baseline: i32,
) -> Vec<u8> {
    if width <= 0 || height <= 0 {
        return Vec::new();
    }
    let dc = CreateCompatibleDC(null_mut());
    if dc.is_null() {
        return vec![0; (width * height) as usize];
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = null_mut();
    let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if bitmap.is_null() {
        DeleteDC(dc);
        return vec![0; (width * height) as usize];
    }
    let old = SelectObject(dc, bitmap);
    std::ptr::write_bytes(bits as *mut u8, 0, (width * height * 4) as usize);
    let font = create_font(d, style);
    let old_font = SelectObject(dc, font);
    SetBkMode(dc, OPAQUE as i32);
    SetBkColor(dc, 0);
    SetTextColor(dc, 0x00FF_FFFF);
    SetTextAlign(dc, TA_LEFT | TA_BASELINE);
    let text = wide(value);
    TextOutW(dc, 0, baseline, text.as_ptr(), (text.len() - 1) as i32);
    GdiFlush();
    let raw = std::slice::from_raw_parts(bits as *const u8, (width * height * 4) as usize);
    let mut mask = vec![0u8; (width * height) as usize];
    for (index, coverage) in mask.iter_mut().enumerate() {
        *coverage = raw[index * 4 + 2];
    }
    SelectObject(dc, old_font);
    DeleteObject(font);
    SelectObject(dc, old);
    DeleteObject(bitmap);
    DeleteDC(dc);
    mask
}

unsafe fn prepare(
    dc: HDC,
    d: u32,
    available: i32,
    snapshot: &battery_badge::Snapshot,
    light: bool,
) -> Option<PreparedRow> {
    if snapshot.devices.is_empty() {
        return None;
    }
    let row_height = scale(ROW_HEIGHT, d);
    let glyph_px = scale(GLYPH, d);
    let icon_gap_px = scale(ICON_TEXT_GAP, d);
    let item_gap_px = scale(ITEM_GAP, d);
    let outline_radius = scale(OUTLINE, d).max(1);
    let pad = outline_radius + 1;
    let overflow_color = theme::channels(theme::for_mode(light).jade);
    let mut specs = Vec::with_capacity(snapshot.devices.len());
    let mut widths = Vec::with_capacity(snapshot.devices.len());
    for device in snapshot.devices.iter() {
        let (color, label) = battery_badge::meter(device.level, snapshot.stale, light);
        let style = if label.is_ascii() {
            PERCENT
        } else {
            PERCENT_CJK
        };
        let (measured, baseline) = measure_text(dc, d, &label, style, row_height);
        let text_width = measured + 1;
        let width = glyph_px + icon_gap_px + text_width;
        widths.push(width);
        specs.push(RowItem {
            kind: Some(device.kind),
            stale: snapshot.stale,
            color,
            style,
            text: label,
            text_width,
            width,
            baseline,
        });
    }
    let (_, shown, hidden) = fit_devices(
        (available - 2 * pad).max(0),
        &widths,
        item_gap_px,
        |hidden| {
            let label = format!("+{hidden}");
            measure_text(dc, d, &label, PERCENT, row_height).0 + 1
        },
    );
    let mut items = specs.into_iter().take(shown).collect::<Vec<_>>();
    if hidden > 0 {
        let label = format!("+{hidden}");
        let (measured, baseline) = measure_text(dc, d, &label, PERCENT, row_height);
        let text_width = measured + 1;
        items.push(RowItem {
            kind: None,
            stale: false,
            color: overflow_color,
            style: PERCENT,
            text: label,
            text_width,
            width: text_width,
            baseline,
        });
    }
    let content_width = items.iter().map(|item| item.width).sum::<i32>()
        + item_gap_px * (items.len() as i32 - 1).max(0);
    Some(PreparedRow {
        width: content_width + 2 * pad,
        height: row_height,
        pad,
        outline_radius,
        glyph_px,
        icon_gap_px,
        item_gap_px,
        items,
    })
}

fn over_premultiplied(dst: &mut [u8], src: &[u8]) {
    let alpha = src[3] as u32;
    if alpha == 0 {
        return;
    }
    if alpha == 255 {
        dst.copy_from_slice(src);
        return;
    }
    let inverse = 255 - alpha;
    for channel in 0..3 {
        let value = src[channel] as u32 + (dst[channel] as u32 * inverse + 127) / 255;
        dst[channel] = value.min(255) as u8;
    }
    let value = alpha + (dst[3] as u32 * inverse + 127) / 255;
    dst[3] = value.min(255) as u8;
}

struct Canvas {
    width: i32,
    height: i32,
    pixels: Vec<u8>,
}

impl Canvas {
    fn new(width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            pixels: vec![0u8; (width * height * 4) as usize],
        }
    }
    fn paint_premultiplied(&mut self, x: i32, y: i32, sw: i32, sh: i32, src: &[u8]) {
        for sy in 0..sh {
            let dy = y + sy;
            if dy < 0 || dy >= self.height {
                continue;
            }
            for sx in 0..sw {
                let dx = x + sx;
                if dx < 0 || dx >= self.width {
                    continue;
                }
                let src_offset = ((sy * sw + sx) * 4) as usize;
                if src[src_offset + 3] == 0 {
                    continue;
                }
                let dst_offset = ((dy * self.width + dx) * 4) as usize;
                over_premultiplied(
                    &mut self.pixels[dst_offset..dst_offset + 4],
                    &src[src_offset..src_offset + 4],
                );
            }
        }
    }
    fn paint_mask(&mut self, x: i32, y: i32, mw: i32, mh: i32, mask: &[u8], color: [u8; 3]) {
        for my in 0..mh {
            let dy = y + my;
            if dy < 0 || dy >= self.height {
                continue;
            }
            for mx in 0..mw {
                let dx = x + mx;
                if dx < 0 || dx >= self.width {
                    continue;
                }
                let coverage = mask[(my * mw + mx) as usize] as u32;
                if coverage == 0 {
                    continue;
                }
                let channel = |value: u8| ((value as u32 * coverage + 127) / 255) as u8;
                let pixel = [
                    channel(color[2]),
                    channel(color[1]),
                    channel(color[0]),
                    coverage as u8,
                ];
                let dst_offset = ((dy * self.width + dx) * 4) as usize;
                over_premultiplied(&mut self.pixels[dst_offset..dst_offset + 4], &pixel);
            }
        }
    }
    fn alpha(&self, x: i32, y: i32) -> u8 {
        self.pixels[((y * self.width + x) * 4 + 3) as usize]
    }
}

unsafe fn render(row: &PreparedRow, d: u32, light: bool) -> Raster {
    let (w, h) = (row.width, row.height);
    let mut content = Canvas::new(w, h);
    let mut x = row.pad;
    for (index, item) in row.items.iter().enumerate() {
        if index > 0 {
            x += row.item_gap_px;
        }
        let text_x;
        if let Some(kind) = item.kind {
            let glyph = battery_badge::device_texture(row.glyph_px as usize, kind, item.stale);
            let gy = (h - row.glyph_px) / 2;
            content.paint_premultiplied(x, gy, row.glyph_px, row.glyph_px, &glyph);
            text_x = x + row.glyph_px + row.icon_gap_px;
        } else {
            text_x = x;
        }
        let mask = text_mask(&item.text, item.style, d, item.text_width, h, item.baseline);
        content.paint_mask(text_x, 0, item.text_width, h, &mask, item.color);
        x += item.width;
    }
    let radius = row.outline_radius;
    let mut offsets = Vec::with_capacity(32);
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            if dx * dx + dy * dy <= radius * radius {
                offsets.push((dx, dy));
            }
        }
    }
    let [r, g, b] = theme::channels(theme::for_mode(light).bg);
    let outline_color = [b, g, r];
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let mut max_alpha = 0u8;
            for &(dx, dy) in &offsets {
                let nx = x + dx;
                let ny = y + dy;
                if nx < 0 || ny < 0 || nx >= w || ny >= h {
                    continue;
                }
                let alpha = content.alpha(nx, ny);
                if alpha > max_alpha {
                    max_alpha = alpha;
                }
            }
            let offset = ((y * w + x) * 4) as usize;
            if max_alpha > 0 {
                let alpha = ((max_alpha as u32 * OUTLINE_OPACITY + 127) / 255) as u8;
                let channel = |value: u8| ((value as u32 * alpha as u32 + 127) / 255) as u8;
                pixels[offset] = channel(outline_color[0]);
                pixels[offset + 1] = channel(outline_color[1]);
                pixels[offset + 2] = channel(outline_color[2]);
                pixels[offset + 3] = alpha;
            }
            let source = &content.pixels[offset..offset + 4];
            if source[3] != 0 {
                over_premultiplied(&mut pixels[offset..offset + 4], source);
            }
        }
    }
    Raster {
        width: w,
        height: h,
        pixels,
    }
}

struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    original: HGDIOBJ,
    bits: *mut u8,
    width: i32,
    height: i32,
}

impl Surface {
    unsafe fn new(width: i32, height: i32) -> Result<Self, String> {
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() {
            let error = std::io::Error::last_os_error();
            DeleteDC(dc);
            return Err(error.to_string());
        }
        let original = SelectObject(dc, bitmap);
        Ok(Self {
            dc,
            bitmap,
            original,
            bits: bits.cast(),
            width,
            height,
        })
    }
    unsafe fn write(&mut self, pixels: &[u8]) {
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), self.bits, pixels.len());
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.original);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
struct RenderKey {
    dpi: u32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    light: bool,
    stale: bool,
    devices: Vec<(DeviceKind, Option<u8>)>,
}

#[derive(Clone, Copy)]
struct Link {
    owner: HWND,
    shelf: HWND,
}
thread_local! {
    static LINK: Cell<Option<Link>> = const { Cell::new(None) };
}

/// 主岛隐藏（截图或最小化）时同步隐藏设备行分层窗口。
pub(super) unsafe fn hide_for_owner(owner: HWND) {
    LINK.with(|slot| {
        let Some(link) = slot.get() else {
            return;
        };
        if link.owner == owner && !link.shelf.is_null() && IsWindow(link.shelf) != 0 {
            ShowWindow(link.shelf, SW_HIDE);
        }
    });
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as isize,
        WM_NCHITTEST => HTTRANSPARENT as isize,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            BeginPaint(hwnd, &mut ps);
            EndPaint(hwnd, &ps);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

pub(super) struct Window {
    hwnd: HWND,
    owner: HWND,
    surface: Option<Surface>,
    key: Option<RenderKey>,
}

impl Window {
    pub(super) unsafe fn new(owner: HWND) -> Result<Self, String> {
        let class = wide("GongxudaoDeviceShelf");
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
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
            class.as_ptr(),
            wide("共序岛 · 蓝牙设备").as_ptr(),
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
            return Err(std::io::Error::last_os_error().to_string());
        }
        LINK.with(|slot| slot.set(Some(Link { owner, shelf: hwnd })));
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
        Ok(Self {
            hwnd,
            owner,
            surface: None,
            key: None,
        })
    }
    unsafe fn hide(&mut self) {
        if IsWindowVisible(self.hwnd) != 0 {
            ShowWindow(self.hwnd, SW_HIDE);
        }
        self.key = None;
    }
    pub(super) unsafe fn sync(&mut self) {
        if IsWindow(self.hwnd) == 0 {
            return;
        }
        let snapshot = battery_badge::snapshot();
        if !super::home::view().expanded()
            || snapshot.devices.is_empty()
            || IsWindowVisible(self.owner) == 0
        {
            self.hide();
            return;
        }
        let d = dpi(self.owner);
        let light = theme::is_light();
        let work = crate::island::dock::work_area(self.owner);
        let mut bounds = RECT::default();
        GetWindowRect(self.owner, &mut bounds);
        let body = crate::shell::silhouette::body_rect(bounds, d);
        let dc = GetDC(null_mut());
        let row = prepare(dc, d, (body.right - body.left).max(0), &snapshot, light);
        ReleaseDC(null_mut(), dc);
        let Some(row) = row else {
            self.hide();
            return;
        };
        let pos = place(body, work, row.width, row.height, d);
        let key = RenderKey {
            dpi: d,
            x: pos.x,
            y: pos.y,
            width: row.width,
            height: row.height,
            light,
            stale: snapshot.stale,
            devices: snapshot
                .devices
                .iter()
                .map(|device| (device.kind, device.level))
                .collect(),
        };
        if self.key.as_ref() == Some(&key) && IsWindowVisible(self.hwnd) != 0 {
            return;
        }
        let raster = render(&row, d, light);
        if self
            .surface
            .as_ref()
            .is_none_or(|surface| surface.width != raster.width || surface.height != raster.height)
        {
            match Surface::new(raster.width, raster.height) {
                Ok(surface) => self.surface = Some(surface),
                Err(_) => return,
            }
        }
        let Some(surface) = self.surface.as_mut() else {
            return;
        };
        surface.write(&raster.pixels);
        let size = SIZE {
            cx: raster.width,
            cy: raster.height,
        };
        let dst = POINT { x: pos.x, y: pos.y };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        if UpdateLayeredWindow(
            self.hwnd,
            null_mut(),
            &dst,
            &size,
            surface.dc,
            &src,
            0,
            &blend,
            ULW_ALPHA,
        ) != 0
        {
            if IsWindowVisible(self.hwnd) == 0 {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            self.key = Some(key);
        }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        LINK.with(|slot| {
            if slot.get().is_some_and(|link| link.shelf == self.hwnd) {
                slot.set(None);
            }
        });
        unsafe {
            if IsWindow(self.hwnd) != 0 {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

#[cfg(test)]
pub(super) struct Preview {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u8>,
}

#[cfg(test)]
pub(super) unsafe fn preview_pixels(
    d: u32,
    available: i32,
    snapshot: &battery_badge::Snapshot,
    light: bool,
) -> Option<Preview> {
    let dc = GetDC(null_mut());
    let row = prepare(dc, d, available, snapshot, light);
    ReleaseDC(null_mut(), dc);
    let row = row?;
    let raster = render(&row, d, light);
    Some(Preview {
        width: raster.width,
        height: raster.height,
        pixels: raster.pixels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::bluetooth::Device;

    fn device(key: &str, level: Option<u8>, kind: DeviceKind) -> Device {
        Device {
            key: key.into(),
            name: key.into(),
            connected: Some(true),
            level,
            kind,
        }
    }

    #[test]
    fn fit_devices_keeps_measured_labels_and_explicit_overflow() {
        let widths = [48, 56, 50, 44, 60, 52];
        let overflow = |hidden: usize| 12 + hidden as i32;
        let all = 310 + 5 * ITEM_GAP;
        let gap = ITEM_GAP;
        assert_eq!(fit_devices(500, &widths, gap, overflow), (all, 6, 0));
        assert_eq!(fit_devices(all, &widths, gap, overflow), (all, 6, 0));
        assert_eq!(fit_devices(500, &[], gap, overflow), (0, 0, 0));
        assert_eq!(
            fit_devices(300, &widths, gap, overflow),
            (198 + 3 * gap + gap + overflow(2), 4, 2)
        );
        assert_eq!(
            fit_devices(230, &widths, gap, overflow),
            (154 + 2 * gap + gap + overflow(3), 3, 3)
        );
        assert_eq!(
            fit_devices(10, &widths, gap, overflow),
            (48 + gap + overflow(5), 1, 5)
        );
    }

    #[test]
    fn shelf_sits_below_and_flips_above_at_the_bottom_edge() {
        let work = RECT {
            left: 0,
            top: 0,
            right: 1280,
            bottom: 800,
        };
        let body = RECT {
            left: 400,
            top: 16,
            right: 900,
            bottom: 112,
        };
        let top = place(body, work, 200, 20, 96);
        assert_eq!((top.x, top.y), (550, 115));
        let bottom_body = RECT {
            left: 400,
            top: 688,
            right: 900,
            bottom: 784,
        };
        let flipped = place(bottom_body, work, 200, 20, 96);
        assert_eq!((flipped.x, flipped.y), (550, 665));
        let offscreen = RECT {
            left: -300,
            top: 16,
            right: 200,
            bottom: 112,
        };
        let clamped = place(offscreen, work, 200, 20, 96);
        assert_eq!(clamped.x, 0);
        let negative_work = RECT {
            left: -1920,
            top: -200,
            right: 0,
            bottom: 880,
        };
        let negative_body = RECT {
            left: -900,
            top: -200,
            right: -300,
            bottom: -104,
        };
        let monitor = place(negative_body, negative_work, 200, 20, 96);
        assert!(monitor.x >= -1920 && monitor.x + 200 <= 0);
        assert!(monitor.y >= -200 && monitor.y + 20 <= 880);
    }

    #[test]
    fn preview_row_is_transparent_without_a_background_block() {
        let light = theme::is_light();
        let snapshot = battery_badge::Snapshot {
            devices: vec![
                device("mouse", Some(86), DeviceKind::Mouse),
                device("headset", Some(28), DeviceKind::Headphones),
            ]
            .into(),
            stale: false,
        };
        let preview = unsafe { preview_pixels(96, 500, &snapshot, light) }.unwrap();
        assert_eq!(preview.height, scale(ROW_HEIGHT, 96));
        assert!(preview.width <= 500);
        assert_eq!(
            preview.pixels.len(),
            (preview.width * preview.height * 4) as usize
        );
        let (w, h) = (preview.width, preview.height);
        let alpha_at = |x: i32, y: i32| preview.pixels[((y * w + x) * 4 + 3) as usize];
        for x in 0..w {
            assert_eq!(alpha_at(x, 0), 0, "顶边不得有底色");
            assert_eq!(alpha_at(x, h - 1), 0, "底边不得有底色");
        }
        for y in 0..h {
            assert_eq!(alpha_at(0, y), 0, "左边不得有底色");
            assert_eq!(alpha_at(w - 1, y), 0, "右边不得有底色");
        }
        let total = (w * h) as usize;
        let clear = preview
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[3] == 0)
            .count();
        assert!(clear * 100 >= total * 35, "透明区域过少：{clear}/{total}");
        assert!(preview
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[3] > 200));
        for pixel in preview.pixels.as_chunks::<4>().0 {
            let alpha = pixel[3] as u16;
            assert!(pixel[0] as u16 <= alpha);
            assert!(pixel[1] as u16 <= alpha);
            assert!(pixel[2] as u16 <= alpha);
        }
    }

    #[test]
    fn overflow_and_unknown_labels_fit_the_shelf_row() {
        let light = theme::is_light();
        let stale = battery_badge::Snapshot {
            devices: vec![
                device("keyboard", Some(80), DeviceKind::Keyboard),
                device("headset", None, DeviceKind::Headphones),
                device("mouse", Some(15), DeviceKind::Mouse),
            ]
            .into(),
            stale: true,
        };
        let dc = unsafe { GetDC(null_mut()) };
        let row = unsafe { prepare(dc, 96, 120, &stale, light) }.unwrap();
        unsafe { ReleaseDC(null_mut(), dc) };
        assert_eq!(row.items[0].text, "80%旧");
        assert!(row.items.last().unwrap().text.starts_with('+'));
        for item in &row.items {
            assert!(item.width >= item.text_width);
            if item.kind.is_some() {
                assert_eq!(item.width, row.glyph_px + row.icon_gap_px + item.text_width);
            }
        }
        let unknown = battery_badge::Snapshot {
            devices: vec![device("phone", None, DeviceKind::Phone)].into(),
            stale: false,
        };
        let preview = unsafe { preview_pixels(96, 400, &unknown, light) }.unwrap();
        assert!(preview.width > 0);
    }

    #[test]
    #[ignore = "renders transparent device shelf samples for visual inspection"]
    fn device_shelf_previews() {
        unsafe {
            let original = theme::is_light();
            let folder = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
                .join("Gongxudao/DeviceShelf");
            std::fs::create_dir_all(&folder).unwrap();
            let all_kinds = vec![
                device("keyboard", Some(100), DeviceKind::Keyboard),
                device("mouse", Some(50), DeviceKind::Mouse),
                device("headphones", Some(15), DeviceKind::Headphones),
                device("speaker", Some(0), DeviceKind::Speaker),
                device("phone", None, DeviceKind::Phone),
                device("gamepad", Some(70), DeviceKind::Gamepad),
                device("bluetooth", Some(86), DeviceKind::Bluetooth),
            ];
            let stale_devices = vec![
                device("keyboard", Some(100), DeviceKind::Keyboard),
                device("mouse", Some(80), DeviceKind::Mouse),
                device("headphones", None, DeviceKind::Headphones),
                device("phone", Some(15), DeviceKind::Phone),
            ];
            let single = vec![device("mouse", Some(86), DeviceKind::Mouse)];
            const TILE_W: i32 = 440;
            const TILE_H: i32 = 48;
            let rows = 4;
            let themes = 2;
            for d in [96, 120, 144, 192] {
                let tile_w = scale(TILE_W, d);
                let tile_h = scale(TILE_H, d);
                let width = tile_w * 2;
                let height = tile_h * rows * themes;
                let mut sheet = vec![0u8; (width * height * 4) as usize];
                for y in 0..height {
                    for x in 0..width {
                        let light_tile = x < tile_w;
                        let fx = if light_tile {
                            x as f32 / tile_w as f32
                        } else {
                            (x - tile_w) as f32 / tile_w as f32
                        };
                        let fy = (y % tile_h) as f32 / tile_h as f32;
                        let t = (fx * 0.55 + fy * 0.45).clamp(0., 1.);
                        let (a, b) = if light_tile {
                            ([238., 241., 236.], [196., 208., 220.])
                        } else {
                            ([28., 36., 46.], [64., 74., 86.])
                        };
                        let offset = ((y * width + x) * 4) as usize;
                        for c in 0..3 {
                            sheet[offset + c] = (a[c] + (b[c] - a[c]) * t).round() as u8;
                        }
                        sheet[offset + 3] = 255;
                    }
                }
                for (theme_index, choice) in [(0, theme::Choice::Dark), (1, theme::Choice::Light)] {
                    theme::apply(choice);
                    let light = theme::is_light();
                    let dark = battery_badge::Snapshot {
                        devices: all_kinds.clone().into(),
                        stale: false,
                    };
                    let stale = battery_badge::Snapshot {
                        devices: stale_devices.clone().into(),
                        stale: true,
                    };
                    let single_row = battery_badge::Snapshot {
                        devices: single.clone().into(),
                        stale: false,
                    };
                    for (row_index, (snapshot, available)) in [
                        (&dark, TILE_W - 24),
                        (&stale, TILE_W - 24),
                        (&dark, 190),
                        (&single_row, TILE_W - 24),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let preview =
                            preview_pixels(d, scale(available, d), snapshot, light).unwrap();
                        let row = theme_index * rows + row_index as i32;
                        for tile in 0..2i32 {
                            let ox = tile * tile_w + (tile_w - preview.width) / 2;
                            let oy = row * tile_h + (tile_h - preview.height) / 2;
                            for py in 0..preview.height {
                                for px in 0..preview.width {
                                    let source = ((py * preview.width + px) * 4) as usize;
                                    let alpha = preview.pixels[source + 3] as f32 / 255.;
                                    if alpha == 0. {
                                        continue;
                                    }
                                    let dest = (((oy + py) * width + ox + px) * 4) as usize;
                                    for c in 0..3 {
                                        let src = preview.pixels[source + 2 - c] as f32;
                                        sheet[dest + c] = (src
                                            + sheet[dest + c] as f32 * (1. - alpha))
                                            .round()
                                            .min(255.)
                                            as u8;
                                    }
                                }
                            }
                        }
                    }
                }
                let path = folder.join(format!("shelf-{d}.png"));
                let mut encoder = png::Encoder::new(
                    std::fs::File::create(&path).unwrap(),
                    width as u32,
                    height as u32,
                );
                encoder.set_color(png::ColorType::Rgba);
                encoder.set_depth(png::BitDepth::Eight);
                encoder
                    .write_header()
                    .unwrap()
                    .write_image_data(&sheet)
                    .unwrap();
                eprintln!("{}", path.display());
            }
            theme::apply(if original {
                theme::Choice::Light
            } else {
                theme::Choice::Dark
            });
        }
    }
}
