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
// The parameter list mirrors the underlying Win32 call; grouping it into a
// struct would only add indirection at every call site.
#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn text(
    dc: HDC,
    d: u32,
    x: i32,
    y: i32,
    value: &str,
    size: i32,
    color: u32,
    face: &str,
    weight: i32,
) {
    let f = font(d, size, weight, face);
    let old = SelectObject(dc, f);
    SetTextColor(dc, color);
    SetBkMode(dc, TRANSPARENT as i32);
    let s = wide(value);
    TextOutW(
        dc,
        scale(x, d),
        scale(y, d),
        s.as_ptr(),
        (s.len() - 1) as i32,
    );
    SelectObject(dc, old);
    DeleteObject(f);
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
// The parameter list mirrors the underlying Win32 call; grouping it into a
// struct would only add indirection at every call site.
#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn line(
    dc: HDC,
    d: u32,
    x: i32,
    y: i32,
    width: i32,
    value: &str,
    size: i32,
    color: u32,
) {
    let f = font(d, size, 400, "Microsoft YaHei UI");
    let old = SelectObject(dc, f);
    SetTextColor(dc, color);
    SetBkMode(dc, TRANSPARENT as i32);
    let mut bounds = rect(d, x, y, width, size + 5);
    DrawTextW(
        dc,
        wide(value).as_ptr(),
        -1,
        &mut bounds,
        DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
    );
    SelectObject(dc, old);
    DeleteObject(f);
}
pub(super) fn rect(d: u32, x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: scale(x, d),
        top: scale(y, d),
        right: scale(x + w, d),
        bottom: scale(y + h, d),
    }
}
pub(super) unsafe fn notification_hit(hwnd: HWND, point: POINT) -> bool {
    let d = dpi(hwnd);
    let t = settings::clock();
    let calendar = calendar::for_date(t.wYear, t.wMonth, t.wDay);
    let unread = crate::notify::notifications::snapshot().unread;
    let columns = information::layout(
        d,
        &calendar,
        &weather::view(),
        unread,
        super::pet_free(),
        super::pet_slot(),
    );
    let p = crate::shell::silhouette::padding(d);
    point.x >= p + scale(columns.unread_x, d)
        && point.x < p + scale(columns.unread_x + columns.unread_width, d)
        && point.y >= p
        && point.y < p + scale(super::BODY_HEIGHT, d)
}
/// 主岛天气区域（图标与文字）的命中判定。
pub(super) unsafe fn weather_hit(hwnd: HWND, point: POINT) -> bool {
    let d = dpi(hwnd);
    let t = settings::clock();
    let calendar = calendar::for_date(t.wYear, t.wMonth, t.wDay);
    let unread = crate::notify::notifications::snapshot().unread;
    let columns = information::layout(
        d,
        &calendar,
        &weather::view(),
        unread,
        super::pet_free(),
        super::pet_slot(),
    );
    let p = crate::shell::silhouette::padding(d);
    columns.weather_width > 0
        && point.x >= p + scale(columns.weather_x, d)
        && point.x < p + scale(columns.weather_x + columns.weather_width, d)
        && point.y >= p
        && point.y < p + scale(super::BODY_HEIGHT, d)
}
pub(super) unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dest = BeginPaint(hwnd, &mut ps);
    let mut area = RECT::default();
    GetClientRect(hwnd, &mut area);
    let dc = CreateCompatibleDC(dest);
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
    if bmp.is_null() {
        DeleteDC(dc);
        EndPaint(hwnd, &ps);
        return;
    }
    let old = SelectObject(dc, bmp);
    let d = dpi(hwnd);
    let brush = CreateSolidBrush(bg());
    FillRect(dc, &area, brush);
    DeleteObject(brush);
    let t = settings::clock();
    let calendar = calendar::for_date(t.wYear, t.wMonth, t.wDay);
    let weather = weather::view();
    let free = super::pet_free();
    let slot = super::pet_slot();
    let unread = crate::notify::notifications::snapshot().unread;
    let inset = crate::shell::silhouette::padding(d);
    SetViewportOrgEx(dc, inset, inset, null_mut());
    information::draw(dc, d, &t, &calendar, &weather, unread, free, slot);
    SetViewportOrgEx(dc, 0, 0, null_mut());
    GdiFlush();
    let pixels =
        std::slice::from_raw_parts_mut(bits as *mut u8, (area.right * area.bottom * 4) as usize);
    crate::shell::material::finish_gdi(pixels);
    if !crate::shell::material::present_ui(pixels, area.right, area.bottom) {
        BitBlt(
            dest,
            ps.rcPaint.left,
            ps.rcPaint.top,
            ps.rcPaint.right - ps.rcPaint.left,
            ps.rcPaint.bottom - ps.rcPaint.top,
            dc,
            ps.rcPaint.left,
            ps.rcPaint.top,
            SRCCOPY,
        );
    }
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    EndPaint(hwnd, &ps);
}
