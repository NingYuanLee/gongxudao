//! 喊话气泡：独立透明的分层窗口，用同一张手绘卡通气泡切出的九宫格拼装，
//! 尖角朝向序仔所在的一侧，对角挂着铃铛；按序仔窗口位置逐帧摆放在它身边。
//! 只负责气泡容器、文字排版与跟随定位，不持有通知状态。
use super::paint::{dpi, scale};
use crate::notify::notifications;
use crate::wide;
use std::{
    io::Cursor,
    ptr::{null, null_mut},
    sync::OnceLock,
};
use windows_sys::Win32::{
    Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

const BODY_TOP_LEFT: &[u8] = include_bytes!("../../assets/announcement-bubble/body-top-left.png");
const BODY_TOP: &[u8] = include_bytes!("../../assets/announcement-bubble/body-top.png");
const BODY_TOP_RIGHT: &[u8] = include_bytes!("../../assets/announcement-bubble/body-top-right.png");
const BODY_LEFT: &[u8] = include_bytes!("../../assets/announcement-bubble/body-left.png");
const BODY_CENTER: &[u8] = include_bytes!("../../assets/announcement-bubble/body-center.png");
const BODY_RIGHT: &[u8] = include_bytes!("../../assets/announcement-bubble/body-right.png");
const BODY_BOTTOM_LEFT: &[u8] =
    include_bytes!("../../assets/announcement-bubble/body-bottom-left.png");
const BODY_BOTTOM: &[u8] = include_bytes!("../../assets/announcement-bubble/body-bottom.png");
const BODY_BOTTOM_RIGHT: &[u8] =
    include_bytes!("../../assets/announcement-bubble/body-bottom-right.png");
const LAYOUT: &str = include_str!("../../assets/announcement-bubble/layout.json");

/// 源图主体高度按这个 DIP 基准缩放；四角列宽与上下行高由此固定换算。
const BODY_BASE_DIP: i32 = 56;
const HPAD: i32 = 16;
const MIN_CENTER_WIDTH: i32 = 24;
const MAX_TEXT_WIDTH: i32 = 240;
const TEXT_SIZE: i32 = 14;
const TEXT_WEIGHT: i32 = 600;
const TEXT_FACE: &str = "Microsoft YaHei UI";
/// 奶油纸面上的深青墨色，在亮暗主题下都保持足够对比度。
const TEXT_COLOR: [u8; 3] = [31, 61, 58];
const PET_GAP: i32 = 2;
/// 气泡主体垂直中心对齐序仔窗口高度的百分比（靠近头部）。
const PET_ANCHOR_PERCENT: i32 = 38;
const SUBSAMPLES: i32 = 8;

struct Piece {
    width: i32,
    height: i32,
    /// 预乘 BGRA，与 UpdateLayeredWindow 接受的格式一致。
    pixels: Vec<u8>,
}

impl Piece {
    fn decode(data: &[u8]) -> Result<Self, String> {
        let mut reader = png::Decoder::new(Cursor::new(data))
            .read_info()
            .map_err(|e| e.to_string())?;
        let info = reader.info();
        if (info.color_type, info.bit_depth) != (png::ColorType::Rgba, png::BitDepth::Eight) {
            return Err("喊话气泡素材格式不正确。".into());
        }
        let (width, height) = (info.width as i32, info.height as i32);
        if width <= 0 || height <= 0 {
            return Err("喊话气泡素材尺寸为空。".into());
        }
        let mut bytes = vec![0; reader.output_buffer_size()];
        reader.next_frame(&mut bytes).map_err(|e| e.to_string())?;
        for pixel in bytes.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
            let alpha = pixel[3] as u16;
            for channel in &mut pixel[..3] {
                *channel = ((*channel as u16 * alpha + 127) / 255) as u8;
            }
        }
        Ok(Self {
            width,
            height,
            pixels: bytes,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Grid {
    body_height: i32,
    top_margin: i32,
    left_col: i32,
    right_col: i32,
    top_row: i32,
    bottom_row: i32,
}

struct Assets {
    top_left: Piece,
    top: Piece,
    top_right: Piece,
    left: Piece,
    center: Piece,
    right: Piece,
    bottom_left: Piece,
    bottom: Piece,
    bottom_right: Piece,
    grid: Grid,
}

impl Assets {
    fn load() -> Result<Self, String> {
        let top_left = Piece::decode(BODY_TOP_LEFT)?;
        let top = Piece::decode(BODY_TOP)?;
        let top_right = Piece::decode(BODY_TOP_RIGHT)?;
        let left = Piece::decode(BODY_LEFT)?;
        let center = Piece::decode(BODY_CENTER)?;
        let right = Piece::decode(BODY_RIGHT)?;
        let bottom_left = Piece::decode(BODY_BOTTOM_LEFT)?;
        let bottom = Piece::decode(BODY_BOTTOM)?;
        let bottom_right = Piece::decode(BODY_BOTTOM_RIGHT)?;
        let parsed: serde_json::Value = serde_json::from_str(LAYOUT).map_err(|e| e.to_string())?;
        let body_height = parsed
            .get("body_height")
            .and_then(|value| value.as_i64())
            .filter(|&value| value > 0)
            .ok_or("喊话气泡布局缺少 body_height。")? as i32;
        let top_margin = parsed
            .get("top_margin")
            .and_then(|value| value.as_i64())
            .filter(|&value| value >= 0)
            .ok_or("喊话气泡布局缺少 top_margin。")? as i32;
        let grid = Grid {
            body_height,
            top_margin,
            left_col: top_left.width,
            right_col: top_right.width,
            top_row: top_left.height,
            bottom_row: bottom_left.height,
        };
        let consistent = top.height == grid.top_row
            && top_right.height == grid.top_row
            && left.width == grid.left_col
            && bottom_left.width == grid.left_col
            && right.width == grid.right_col
            && bottom_right.width == grid.right_col
            && bottom.height == grid.bottom_row
            && bottom_right.height == grid.bottom_row
            && center.width == top.width
            && bottom.width == top.width
            && center.height == left.height
            && right.height == left.height;
        if !consistent {
            return Err("喊话气泡九宫格素材尺寸不一致。".into());
        }
        Ok(Self {
            top_left,
            top,
            top_right,
            left,
            center,
            right,
            bottom_left,
            bottom,
            bottom_right,
            grid,
        })
    }
}

fn assets() -> Result<&'static Assets, String> {
    static ASSETS: OnceLock<Result<Assets, String>> = OnceLock::new();
    ASSETS
        .get_or_init(Assets::load)
        .as_ref()
        .map_err(|error| error.clone())
}

fn sample_bilinear(piece: &Piece, x: f32, y: f32) -> [f32; 4] {
    let max_x = (piece.width - 1).max(0) as f32;
    let max_y = (piece.height - 1).max(0) as f32;
    let x = x.clamp(0.0, max_x);
    let y = y.clamp(0.0, max_y);
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let x1 = (x0 + 1).min(piece.width - 1);
    let y1 = (y0 + 1).min(piece.height - 1);
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let at = |px: i32, py: i32| -> [f32; 4] {
        let offset = ((py * piece.width + px) * 4) as usize;
        [
            piece.pixels[offset] as f32,
            piece.pixels[offset + 1] as f32,
            piece.pixels[offset + 2] as f32,
            piece.pixels[offset + 3] as f32,
        ]
    };
    let a = at(x0, y0);
    let b = at(x1, y0);
    let c = at(x0, y1);
    let d = at(x1, y1);
    let mut out = [0.0f32; 4];
    for channel in 0..4 {
        let top = a[channel] + (b[channel] - a[channel]) * fx;
        let bottom = c[channel] + (d[channel] - c[channel]) * fx;
        out[channel] = top + (bottom - top) * fy;
    }
    out
}

/// 对预乘 BGRA 素材做面积平均缩放。
fn resample(piece: &Piece, width: i32, height: i32) -> Vec<u8> {
    let width = width.max(1);
    let height = height.max(1);
    let mut out = vec![0u8; (width * height * 4) as usize];
    if piece.width <= 0 || piece.height <= 0 {
        return out;
    }
    let step_x = piece.width as f32 / width as f32;
    let step_y = piece.height as f32 / height as f32;
    let subsamples = step_x.max(step_y).ceil().clamp(1.0, SUBSAMPLES as f32) as i32;
    let sample_count = (subsamples * subsamples) as f32;
    for dy in 0..height {
        for dx in 0..width {
            let mut sum = [0.0f32; 4];
            for sy in 0..subsamples {
                let fy = (dy as f32 + (sy as f32 + 0.5) / subsamples as f32) * step_y - 0.5;
                for sx in 0..subsamples {
                    let fx = (dx as f32 + (sx as f32 + 0.5) / subsamples as f32) * step_x - 0.5;
                    let pixel = sample_bilinear(piece, fx, fy);
                    for channel in 0..4 {
                        sum[channel] += pixel[channel];
                    }
                }
            }
            let offset = ((dy * width + dx) * 4) as usize;
            for channel in 0..4 {
                out[offset + channel] =
                    (sum[channel] / sample_count).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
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

    fn blit(&mut self, x: i32, y: i32, width: i32, height: i32, source: &[u8]) {
        for sy in 0..height {
            let dy = y + sy;
            if dy < 0 || dy >= self.height {
                continue;
            }
            for sx in 0..width {
                let dx = x + sx;
                if dx < 0 || dx >= self.width {
                    continue;
                }
                let src_offset = ((sy * width + sx) * 4) as usize;
                let alpha = source[src_offset + 3] as u32;
                if alpha == 0 {
                    continue;
                }
                let dst_offset = ((dy * self.width + dx) * 4) as usize;
                if alpha == 255 {
                    self.pixels[dst_offset..dst_offset + 4]
                        .copy_from_slice(&source[src_offset..src_offset + 4]);
                    continue;
                }
                let inverse = 255 - alpha;
                for channel in 0..4 {
                    let value = source[src_offset + channel] as u32
                        + (self.pixels[dst_offset + channel] as u32 * inverse + 127) / 255;
                    self.pixels[dst_offset + channel] = value.min(255) as u8;
                }
            }
        }
    }

    fn paint_mask(&mut self, x: i32, y: i32, width: i32, height: i32, mask: &[u8], color: [u8; 3]) {
        for my in 0..height {
            let dy = y + my;
            if dy < 0 || dy >= self.height {
                continue;
            }
            for mx in 0..width {
                let dx = x + mx;
                if dx < 0 || dx >= self.width {
                    continue;
                }
                let coverage = mask[(my * width + mx) as usize] as u32;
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
                let offset = ((dy * self.width + dx) * 4) as usize;
                if coverage == 255 {
                    self.pixels[offset..offset + 4].copy_from_slice(&pixel);
                    continue;
                }
                let inverse = 255 - coverage;
                for index in 0..4 {
                    let value = pixel[index] as u32
                        + (self.pixels[offset + index] as u32 * inverse + 127) / 255;
                    self.pixels[offset + index] = value.min(255) as u8;
                }
            }
        }
    }

    /// 整张气泡水平镜像：尖角换到右下，铃铛换到左上。
    fn flip_horizontal(&mut self) {
        for y in 0..self.height {
            let row = (y * self.width * 4) as usize;
            for x in 0..self.width / 2 {
                let a = row + (x * 4) as usize;
                let b = row + ((self.width - 1 - x) * 4) as usize;
                for channel in 0..4 {
                    self.pixels.swap(a + channel, b + channel);
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TextMetrics {
    /// 绘制蒙版时的换行宽度：单行等于文字宽，多行等于最大文本宽。
    box_width: i32,
    /// 实际最宽一行的宽度，用于决定气泡宽度。
    glyph_width: i32,
    height: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Layout {
    width: i32,
    height: i32,
    /// 画面中左列的固定宽度（镜像后会与原图右列互换）。
    left_col: i32,
    right_col: i32,
    top_row: i32,
    bottom_row: i32,
    center_w: i32,
    center_h: i32,
    text_x: i32,
    text_y: i32,
    text_w: i32,
    text_h: i32,
    /// 气泡主体相对窗口顶边的偏移与高度，用于对齐序仔而不是对齐尾尖。
    body_top: i32,
    body_h: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Placement {
    x: i32,
    y: i32,
    tail_left: bool,
}

fn layout(metrics: TextMetrics, d: u32, tail_left: bool, grid: &Grid) -> Layout {
    let base = scale(BODY_BASE_DIP, d).max(1) as f32;
    let scale_factor = base / grid.body_height.max(1) as f32;
    let scaled = |master: i32| ((master as f32 * scale_factor).round() as i32).max(1);
    let canonical_left = scaled(grid.left_col);
    let canonical_right = scaled(grid.right_col);
    let (left_col, right_col) = if tail_left {
        (canonical_left, canonical_right)
    } else {
        (canonical_right, canonical_left)
    };
    let top_row = scaled(grid.top_row);
    let bottom_row = scaled(grid.bottom_row);
    let hpad = scale(HPAD, d);
    let glyph_width = metrics.glyph_width.max(1);
    let text_height = metrics.height.max(1);
    let minimum_width = left_col + right_col + scale(MIN_CENTER_WIDTH, d).max(1);
    let body_width = (glyph_width + 2 * hpad).max(minimum_width);
    let center_w = (body_width - left_col - right_col).max(1);
    let width = left_col + center_w + right_col;
    let height = top_row + text_height + bottom_row;
    let text_x = left_col + (center_w - metrics.box_width) / 2;
    Layout {
        width,
        height,
        left_col,
        right_col,
        top_row,
        bottom_row,
        center_w,
        center_h: text_height,
        text_x,
        text_y: top_row,
        text_w: metrics.box_width,
        text_h: text_height,
        body_top: ((grid.top_margin as f32 * scale_factor).round() as i32).max(0),
        body_h: ((grid.body_height as f32 * scale_factor).round() as i32).max(1),
    }
}

/// 优先放在序仔右侧（气泡尖角在左下并指向序仔），右侧放不下改左侧
/// （整张镜像，尖角换到右下）；两侧都放不下时选空位较大的一侧，再把窗口钳制进工作区。
fn choose_side(pet: RECT, work: RECT, window_width: i32, gap: i32) -> (bool, i32) {
    let right_x = pet.right + gap;
    let left_x = pet.left - gap - window_width;
    let right_space = work.right - right_x;
    let left_space = (pet.left - gap) - work.left;
    let tail_left = if right_space >= window_width {
        true
    } else if left_space >= window_width {
        false
    } else {
        right_space >= left_space
    };
    let raw_x = if tail_left { right_x } else { left_x };
    let max_x = (work.right - window_width).max(work.left);
    (tail_left, raw_x.clamp(work.left, max_x))
}

fn place(
    pet: RECT,
    work: RECT,
    window_width: i32,
    window_height: i32,
    body_top: i32,
    body_height: i32,
    gap: i32,
) -> Placement {
    let (tail_left, x) = choose_side(pet, work, window_width, gap);
    let pet_height = (pet.bottom - pet.top).max(0);
    let anchor_y = pet.top + (pet_height * PET_ANCHOR_PERCENT + 50) / 100;
    let max_y = (work.bottom - window_height).max(work.top);
    let y = (anchor_y - body_top - body_height / 2).clamp(work.top, max_y);
    Placement { x, y, tail_left }
}

unsafe fn create_font(d: u32) -> HFONT {
    CreateFontW(
        -scale(TEXT_SIZE, d),
        0,
        0,
        0,
        TEXT_WEIGHT,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        0,
        0,
        ANTIALIASED_QUALITY as u32,
        0,
        wide(TEXT_FACE).as_ptr(),
    )
}

unsafe fn measure_text(text: &str, d: u32) -> TextMetrics {
    let max_width = scale(MAX_TEXT_WIDTH, d).max(1);
    let fallback = TextMetrics {
        box_width: max_width,
        glyph_width: max_width,
        height: scale(TEXT_SIZE + 6, d).max(1),
    };
    let dc = CreateCompatibleDC(null_mut());
    if dc.is_null() {
        return fallback;
    }
    let f = create_font(d);
    let old = SelectObject(dc, f);
    let encoded = wide(text);
    let mut single = RECT::default();
    DrawTextW(
        dc,
        encoded.as_ptr(),
        -1,
        &mut single,
        DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
    );
    let metrics = if single.right > 0 && single.bottom > 0 && single.right <= max_width {
        TextMetrics {
            box_width: single.right,
            glyph_width: single.right,
            height: single.bottom,
        }
    } else {
        let mut wrapped = RECT {
            left: 0,
            top: 0,
            right: max_width,
            bottom: 0,
        };
        DrawTextW(
            dc,
            encoded.as_ptr(),
            -1,
            &mut wrapped,
            DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX,
        );
        let glyph_width = wrapped.right.clamp(1, max_width);
        TextMetrics {
            box_width: max_width,
            glyph_width,
            height: wrapped.bottom.max(1),
        }
    };
    SelectObject(dc, old);
    DeleteObject(f);
    DeleteDC(dc);
    if metrics.glyph_width <= 0 || metrics.height <= 0 {
        fallback
    } else {
        metrics
    }
}

unsafe fn text_mask(text: &str, d: u32, width: i32, height: i32) -> Vec<u8> {
    let width = width.max(1);
    let height = height.max(1);
    let mut mask = vec![0u8; (width * height) as usize];
    let dc = CreateCompatibleDC(null_mut());
    if dc.is_null() {
        return mask;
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
        return mask;
    }
    let old = SelectObject(dc, bitmap);
    std::ptr::write_bytes(bits as *mut u8, 0, (width * height * 4) as usize);
    let f = create_font(d);
    let old_font = SelectObject(dc, f);
    SetBkMode(dc, OPAQUE as i32);
    SetBkColor(dc, 0);
    SetTextColor(dc, 0x00FF_FFFF);
    let encoded = wide(text);
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };
    DrawTextW(
        dc,
        encoded.as_ptr(),
        -1,
        &mut rect,
        DT_CENTER | DT_WORDBREAK | DT_NOPREFIX,
    );
    GdiFlush();
    let raw = std::slice::from_raw_parts(bits as *const u8, (width * height * 4) as usize);
    for (index, coverage) in mask.iter_mut().enumerate() {
        *coverage = raw[index * 4 + 2];
    }
    SelectObject(dc, old_font);
    DeleteObject(f);
    SelectObject(dc, old);
    DeleteObject(bitmap);
    DeleteDC(dc);
    mask
}

unsafe fn render_with_metrics(
    text: &str,
    d: u32,
    tail_left: bool,
    metrics: TextMetrics,
) -> Result<(Layout, Vec<u8>), String> {
    let assets = assets()?;
    let canonical = layout(metrics, d, true, &assets.grid);
    let final_layout = layout(metrics, d, tail_left, &assets.grid);
    let mut canvas = Canvas::new(canonical.width, canonical.height);
    let col_x = [
        0,
        canonical.left_col,
        canonical.left_col + canonical.center_w,
    ];
    let col_w = [canonical.left_col, canonical.center_w, canonical.right_col];
    let row_y = [0, canonical.top_row, canonical.top_row + canonical.center_h];
    let row_h = [canonical.top_row, canonical.center_h, canonical.bottom_row];
    let cells: [[&Piece; 3]; 3] = [
        [&assets.top_left, &assets.top, &assets.top_right],
        [&assets.left, &assets.center, &assets.right],
        [&assets.bottom_left, &assets.bottom, &assets.bottom_right],
    ];
    for (row, pieces) in cells.iter().enumerate() {
        for (col, piece) in pieces.iter().enumerate() {
            let pixels = resample(piece, col_w[col], row_h[row]);
            canvas.blit(col_x[col], row_y[row], col_w[col], row_h[row], &pixels);
        }
    }
    if !tail_left {
        canvas.flip_horizontal();
    }
    let mask = text_mask(text, d, final_layout.text_w, final_layout.text_h);
    canvas.paint_mask(
        final_layout.text_x,
        final_layout.text_y,
        final_layout.text_w,
        final_layout.text_h,
        &mask,
        TEXT_COLOR,
    );
    Ok((final_layout, canvas.pixels))
}

#[cfg(test)]
unsafe fn render_preview(text: &str, d: u32, tail_left: bool) -> (Layout, Vec<u8>) {
    let metrics = measure_text(text, d);
    render_with_metrics(text, d, tail_left, metrics).unwrap()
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

pub struct Bubble {
    pub hwnd: HWND,
    caption: String,
    owner: HWND,
    surface: Option<Surface>,
    rendered: Option<(u32, bool)>,
    metrics: Option<(u32, TextMetrics)>,
    shown: Option<(u32, bool, i32, i32)>,
}

impl Bubble {
    pub unsafe fn new(owner: HWND) -> Result<Self, String> {
        let class = wide("GongxudaoAnnouncementBubble");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
            class.as_ptr(),
            wide("共序岛 · 新消息").as_ptr(),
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
            caption: notifications::ANNOUNCEMENT.into(),
            rendered: None,
            metrics: None,
            shown: None,
        })
    }

    /// 系统消息、番茄提醒与序仔回信复用气泡。字数变化时，测量、渲染和窗口位置都需要重新计算。
    pub(super) fn caption(&mut self, text: &str) {
        if self.caption != text {
            self.caption = text.to_owned();
            self.rendered = None;
            self.metrics = None;
            self.shown = None;
        }
    }

    pub unsafe fn update(&mut self, visible: bool, pet: RECT, work: RECT) {
        if !visible {
            self.hide();
            return;
        }
        if IsWindow(self.hwnd) == 0 {
            return;
        }
        let d = dpi(self.owner);
        let metrics = match self.metrics {
            Some((cached, metrics)) if cached == d => metrics,
            _ => {
                let metrics = measure_text(&self.caption, d);
                self.metrics = Some((d, metrics));
                metrics
            }
        };
        let Ok(loaded) = assets() else {
            self.hide();
            return;
        };
        let probe = layout(metrics, d, true, &loaded.grid);
        let placement = place(
            pet,
            work,
            probe.width,
            probe.height,
            probe.body_top,
            probe.body_h,
            scale(PET_GAP, d),
        );
        let key = (d, placement.tail_left, placement.x, placement.y);
        if self.shown == Some(key) && IsWindowVisible(self.hwnd) != 0 {
            return;
        }
        let target = layout(metrics, d, placement.tail_left, &loaded.grid);
        let needs_render = self.rendered != Some((d, placement.tail_left))
            || self.surface.as_ref().is_none_or(|surface| {
                surface.width != target.width || surface.height != target.height
            });
        if needs_render {
            match render_with_metrics(&self.caption, d, placement.tail_left, metrics) {
                Ok((rendered_layout, pixels)) => {
                    if self.surface.as_ref().is_none_or(|surface| {
                        surface.width != rendered_layout.width
                            || surface.height != rendered_layout.height
                    }) {
                        match Surface::new(rendered_layout.width, rendered_layout.height) {
                            Ok(surface) => self.surface = Some(surface),
                            Err(_) => {
                                self.hide();
                                return;
                            }
                        }
                    }
                    let Some(surface) = self.surface.as_mut() else {
                        self.hide();
                        return;
                    };
                    surface.write(&pixels);
                    self.rendered = Some((d, placement.tail_left));
                }
                Err(_) => {
                    self.hide();
                    return;
                }
            }
        }
        let Some(surface) = self.surface.as_ref() else {
            return;
        };
        let size = SIZE {
            cx: target.width,
            cy: target.height,
        };
        let dst = POINT {
            x: placement.x,
            y: placement.y,
        };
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
                SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
            self.shown = Some(key);
        }
    }

    pub unsafe fn hide(&mut self) {
        if IsWindow(self.hwnd) != 0 && IsWindowVisible(self.hwnd) != 0 {
            ShowWindow(self.hwnd, SW_HIDE);
        }
        self.shown = None;
    }

    pub unsafe fn theme(&mut self) {
        // 手绘奶油纸面与深青墨字在亮暗主题下保持一致，切换主题时只需清除已显示记录。
        self.shown = None;
    }
}

impl Drop for Bubble {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(self.hwnd) != 0 {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metrics(width: i32, height: i32) -> TextMetrics {
        TextMetrics {
            box_width: width,
            glyph_width: width,
            height,
        }
    }

    fn grid() -> Grid {
        Grid {
            body_height: 746,
            top_margin: 9,
            left_col: 314,
            right_col: 323,
            top_row: 263,
            bottom_row: 356,
        }
    }

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn text_growth_only_stretches_center_and_edges() {
        let g = grid();
        let single = layout(metrics(112, 20), 96, true, &g);
        assert_eq!(
            (
                single.left_col,
                single.right_col,
                single.top_row,
                single.bottom_row
            ),
            (24, 24, 20, 27)
        );
        assert_eq!(single.width, 112 + 2 * 16);
        assert_eq!(single.center_w, single.width - 24 - 24);
        assert_eq!(single.height, 20 + 20 + 27);
        assert_eq!(single.body_h, 56);
        assert_eq!(single.body_top, 1);
        let wrapped = layout(metrics(112, 64), 96, true, &g);
        assert_eq!(wrapped.left_col, single.left_col);
        assert_eq!(wrapped.right_col, single.right_col);
        assert_eq!(wrapped.top_row, single.top_row);
        assert_eq!(wrapped.bottom_row, single.bottom_row);
        assert_eq!(wrapped.center_w, single.center_w);
        assert_eq!(wrapped.center_h - single.center_h, 44);
        assert_eq!(wrapped.height - single.height, 44);
        let wider = layout(metrics(200, 20), 96, false, &g);
        assert_eq!(wider.width, 200 + 2 * 16);
        assert_eq!(
            wider.center_w,
            wider.width - wider.left_col - wider.right_col
        );
        assert_eq!(
            (wider.left_col, wider.right_col),
            (single.right_col, single.left_col)
        );
        let narrow = layout(metrics(20, 20), 96, true, &g);
        assert_eq!(narrow.width, narrow.left_col + narrow.right_col + 24);
    }

    #[test]
    fn mirrored_layout_centres_text_symmetrically_across_uneven_columns() {
        let g = Grid {
            right_col: 430,
            ..grid()
        };
        let right_side = layout(metrics(112, 20), 96, true, &g);
        let left_side = layout(metrics(112, 20), 96, false, &g);
        assert_eq!(left_side.width, right_side.width);
        assert_eq!(left_side.left_col, right_side.right_col);
        assert_eq!(left_side.right_col, right_side.left_col);
        assert_eq!(
            left_side.text_x,
            left_side.width - right_side.text_x - right_side.text_w
        );
        assert_eq!(left_side.text_y, left_side.top_row);
    }

    #[test]
    fn scaling_keeps_dip_proportions_at_higher_dpi() {
        let g = grid();
        let at_96 = layout(metrics(112, 20), 96, true, &g);
        let at_144 = layout(metrics(168, 30), 144, true, &g);
        assert!(at_144.left_col > at_96.left_col);
        assert!(at_144.top_row > at_96.top_row);
        assert!(at_144.bottom_row > at_96.bottom_row);
        assert_eq!(at_144.center_h, 30);
        assert_eq!(at_144.height, at_144.top_row + 30 + at_144.bottom_row);
        assert_eq!(at_144.body_h, scale(56, 144));
        assert!(at_144.center_w > 0);
    }

    #[test]
    fn bubble_prefers_the_pet_right_then_left_then_larger_space() {
        let work = rect(0, 0, 1920, 1040);
        let pet = rect(800, 300, 872, 372);
        let (tail_left, x) = choose_side(pet, work, 173, 2);
        assert!(tail_left);
        assert_eq!(x, pet.right + 2);
        let near_right = rect(1800, 300, 1872, 372);
        let (tail_left, x) = choose_side(near_right, work, 173, 2);
        assert!(!tail_left);
        assert_eq!(x + 173, near_right.left - 2);
        let tiny = rect(0, 0, 120, 500);
        let (tail_left, x) = choose_side(tiny, rect(0, 0, 120, 500), 173, 2);
        assert!(tail_left);
        assert_eq!(x, 0);
    }

    #[test]
    fn placement_follows_the_pet_and_clamps_into_work_area() {
        let work = rect(0, 0, 1920, 1040);
        let pet = rect(800, 300, 872, 372);
        let placed = place(pet, work, 173, 72, 1, 56, 2);
        assert!(placed.tail_left);
        assert_eq!(placed.x, 874);
        let anchor = pet.top + (72 * 38 + 50) / 100;
        assert_eq!(placed.y, anchor - 1 - 28);
        let low = rect(800, 990, 872, 1062);
        let clamped = place(low, work, 173, 72, 1, 56, 2);
        assert_eq!(clamped.y, 1040 - 72);
        let moved = rect(860, 400, 932, 472);
        let moved_placed = place(moved, work, 173, 72, 1, 56, 2);
        assert_eq!(moved_placed.x - placed.x, 60);
        assert_eq!(moved_placed.y - placed.y, 100);
    }

    #[test]
    fn long_chinese_text_wraps_within_the_maximum_width() {
        unsafe {
            let short = measure_text(notifications::ANNOUNCEMENT, 96);
            assert!(short.glyph_width < scale(MAX_TEXT_WIDTH, 96));
            assert_eq!(short.box_width, short.glyph_width);
            let long_text = notifications::ANNOUNCEMENT.repeat(4);
            let wrapped = measure_text(&long_text, 96);
            assert_eq!(wrapped.box_width, scale(MAX_TEXT_WIDTH, 96));
            assert!(wrapped.glyph_width <= wrapped.box_width);
            assert!(
                wrapped.height > short.height + short.height / 2,
                "long text should occupy multiple lines: {} vs {}",
                wrapped.height,
                short.height
            );
        }
    }

    fn extract(pixels: &[u8], stride: i32, x: i32, y: i32, width: i32, height: i32) -> Vec<u8> {
        let mut block = Vec::with_capacity((width * height * 4) as usize);
        for row in 0..height {
            let start = (((y + row) * stride + x) * 4) as usize;
            block.extend_from_slice(&pixels[start..start + (width * 4) as usize]);
        }
        block
    }

    fn corner_blocks(layout: &Layout, pixels: &[u8]) -> Vec<Vec<u8>> {
        vec![
            extract(pixels, layout.width, 0, 0, layout.left_col, layout.top_row),
            extract(
                pixels,
                layout.width,
                layout.width - layout.right_col,
                0,
                layout.right_col,
                layout.top_row,
            ),
            extract(
                pixels,
                layout.width,
                0,
                layout.height - layout.bottom_row,
                layout.left_col,
                layout.bottom_row,
            ),
            extract(
                pixels,
                layout.width,
                layout.width - layout.right_col,
                layout.height - layout.bottom_row,
                layout.right_col,
                layout.bottom_row,
            ),
        ]
    }

    fn flip_block(block: &[u8], width: i32, height: i32) -> Vec<u8> {
        let mut out = vec![0u8; block.len()];
        for y in 0..height {
            for x in 0..width {
                let src = ((y * width + x) * 4) as usize;
                let dst = ((y * width + (width - 1 - x)) * 4) as usize;
                out[dst..dst + 4].copy_from_slice(&block[src..src + 4]);
            }
        }
        out
    }

    #[test]
    fn rendered_corners_stay_pixel_identical_when_text_grows() {
        unsafe {
            let short = notifications::ANNOUNCEMENT;
            let long_text = notifications::ANNOUNCEMENT.repeat(4);
            let (short_right, pixels_short_right) = render_preview(short, 96, true);
            let (long_right, pixels_long_right) = render_preview(&long_text, 96, true);
            assert!(long_right.height > short_right.height);
            assert_eq!(
                corner_blocks(&short_right, &pixels_short_right),
                corner_blocks(&long_right, &pixels_long_right)
            );
            assert_eq!(
                (
                    short_right.left_col,
                    short_right.right_col,
                    short_right.top_row,
                    short_right.bottom_row
                ),
                (
                    long_right.left_col,
                    long_right.right_col,
                    long_right.top_row,
                    long_right.bottom_row
                )
            );
            let (short_left, pixels_short_left) = render_preview(short, 96, false);
            let (long_left, pixels_long_left) = render_preview(&long_text, 96, false);
            assert_eq!(
                corner_blocks(&short_left, &pixels_short_left),
                corner_blocks(&long_left, &pixels_long_left)
            );
            assert_eq!(short_left.width, short_right.width);
            let right_corners = corner_blocks(&short_right, &pixels_short_right);
            let left_corners = corner_blocks(&short_left, &pixels_short_left);
            assert_eq!(
                left_corners[0],
                flip_block(
                    &right_corners[1],
                    short_right.right_col,
                    short_right.top_row
                )
            );
            assert_eq!(
                left_corners[1],
                flip_block(&right_corners[0], short_right.left_col, short_right.top_row)
            );
            assert_eq!(
                left_corners[2],
                flip_block(
                    &right_corners[3],
                    short_right.right_col,
                    short_right.bottom_row
                )
            );
            assert_eq!(
                left_corners[3],
                flip_block(
                    &right_corners[2],
                    short_right.left_col,
                    short_right.bottom_row
                )
            );
            assert_eq!(pixels_short_right[3], 0, "window corner stays transparent");
        }
    }

    #[test]
    #[ignore = "creates a layered window for desktop integration checks"]
    fn layered_window_follows_pet_rect() {
        unsafe {
            let class = wide("GongxudaoBubbleOwnerTest");
            let instance = GetModuleHandleW(null());
            let wc = WNDCLASSW {
                lpfnWndProc: Some(DefWindowProcW),
                hInstance: instance,
                lpszClassName: class.as_ptr(),
                ..Default::default()
            };
            RegisterClassW(&wc);
            let owner = CreateWindowExW(
                0,
                class.as_ptr(),
                wide("bubble owner test").as_ptr(),
                WS_POPUP,
                0,
                0,
                10,
                10,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            assert!(!owner.is_null());
            let mut bubble = Bubble::new(owner).unwrap();
            let d = dpi(owner);
            let work = rect(0, 0, 1920, 1040);
            let size = scale(72, d);
            let gap = scale(PET_GAP, d);
            let pet = rect(800, 300, 800 + size, 300 + size);
            bubble.update(true, pet, work);
            assert_ne!(IsWindowVisible(bubble.hwnd), 0);
            let style = GetWindowLongPtrW(bubble.hwnd, GWL_EXSTYLE) as u32;
            assert_ne!(style & WS_EX_LAYERED, 0);
            assert_ne!(style & WS_EX_TRANSPARENT, 0);
            let mut bounds = RECT::default();
            GetWindowRect(bubble.hwnd, &mut bounds);
            assert_eq!(bounds.left, pet.right + gap);
            let moved = rect(
                pet.left + 200,
                pet.top + 120,
                pet.right + 200,
                pet.bottom + 120,
            );
            bubble.update(true, moved, work);
            let mut moved_bounds = RECT::default();
            GetWindowRect(bubble.hwnd, &mut moved_bounds);
            assert_eq!(moved_bounds.left - bounds.left, 200);
            assert_eq!(moved_bounds.top - bounds.top, 120);
            assert_eq!(
                moved_bounds.right - moved_bounds.left,
                bounds.right - bounds.left
            );
            assert_eq!(
                moved_bounds.bottom - moved_bounds.top,
                bounds.bottom - bounds.top
            );
            let near_edge = rect(1800, 300, 1800 + size, 300 + size);
            bubble.update(true, near_edge, work);
            let mut flipped = RECT::default();
            GetWindowRect(bubble.hwnd, &mut flipped);
            assert_eq!(flipped.right, near_edge.left - gap);
            bubble.hide();
            assert_eq!(IsWindowVisible(bubble.hwnd), 0);
            DestroyWindow(owner);
        }
    }

    fn write_preview_png(path: &std::path::Path, layout: &Layout, pixels: &[u8]) {
        let mut rgba = Vec::with_capacity(pixels.len());
        for pixel in pixels.as_chunks::<4>().0 {
            let alpha = pixel[3] as u32;
            for channel in [2usize, 1, 0] {
                let value = (pixel[channel] as u32 * 255 + alpha / 2)
                    .checked_div(alpha)
                    .unwrap_or(0)
                    .min(255) as u8;
                rgba.push(value);
            }
            rgba.push(pixel[3]);
        }
        let mut encoder = png::Encoder::new(
            std::fs::File::create(path).unwrap(),
            layout.width as u32,
            layout.height as u32,
        );
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&rgba)
            .unwrap();
    }

    #[test]
    #[ignore = "writes local bubble preview PNGs for manual visual acceptance"]
    fn bubble_previews() {
        unsafe {
            let folder = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
                .join("Gongxudao/Themes");
            std::fs::create_dir_all(&folder).unwrap();
            let cases = [
                (
                    "bubble-single-right-96",
                    notifications::ANNOUNCEMENT.to_string(),
                    96,
                    true,
                ),
                (
                    "bubble-single-left-96",
                    notifications::ANNOUNCEMENT.to_string(),
                    96,
                    false,
                ),
                (
                    "bubble-multiline-right-96",
                    "主人，有新消息！这一条消息比较长，用来检查气泡在文字增多时自动换行、把容器撑高以后，四角和描边仍然保持原来的形状不变形。".to_string(),
                    96,
                    true,
                ),
                (
                    "bubble-single-right-144",
                    notifications::ANNOUNCEMENT.to_string(),
                    144,
                    true,
                ),
            ];
            for (name, text, d, tail_left) in cases {
                let (layout, pixels) = render_preview(&text, d, tail_left);
                write_preview_png(&folder.join(format!("{name}.png")), &layout, &pixels);
            }
        }
    }
}
