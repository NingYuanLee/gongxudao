//! 设置侧栏、操作与空状态图标。几何以 24 单位描述，直接合成到目标控件的底色上。
use super::{island_icons::blit, shape};
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, Pixmap, Point,
    SpreadMode, Stroke, Transform,
};
use windows_sys::Win32::Graphics::Gdi::HDC;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Glyph {
    Sliders,
    Appearance,
    Paw,
    Clock,
    Weather,
    Bluetooth,
    Tasks,
    Bell,
    Clipboard,
    Cuju,
    Close,
    Disclosure,
    Expanded,
    Selector,
    Pin,
    Check,
    Messages,
    Copy,
    Trash,
    Arrow,
    Mouse,
}

impl Glyph {
    fn artwork(self) -> (&'static str, &'static str) {
        // 先铺实心部分，再画圆端线段；线段与色块都使用调用方的前景色。
        match self {
            Self::Sliders => (
                "M8.7 4.6a2.5 2.5 0 1 0 .01 0 M15.3 9.5a2.5 2.5 0 1 0 .01 0 M10.6 14.4a2.5 2.5 0 1 0 .01 0",
                "M5 7.1H19M5 12H19M5 16.9H19"),
            Self::Appearance => (
                "M12 4.8 A7.2 7.2 0 0 0 12 19.2Z",
                "M12 4.8 A7.2 7.2 0 0 1 12 19.2 A7.2 7.2 0 0 1 12 4.8Z"),
            Self::Paw => (
                "M8 12Q12 7.8 16 12L18 15C20 18 17.3 20.2 14.8 19.3Q12 18.2 9.2 19.3C6.7 20.2 4 18 6 15Z M5.9 8.2C3.5 8.6 4 13.4 6.4 12.5S7.9 7.7 5.9 8.2Z M9.1 4.5C6.6 5.1 8 10 10.2 9.3S11.7 3.8 9.1 4.5Z M14.9 4.5C17.4 5.1 16 10 13.8 9.3S12.3 3.8 14.9 4.5Z M18.1 8.2C20.5 8.6 20 13.4 17.6 12.5S16.1 7.7 18.1 8.2Z", ""),
            Self::Clock => ("", "M12 4.4A7.6 7.6 0 1 1 12 19.6A7.6 7.6 0 1 1 12 4.4ZM12 7V12L15.5 14.3"),
            Self::Weather => ("M8.3 8.7a3.4 3.4 0 1 1 6.6-1.3a6.3 6.3 0 0 0-5.3 3.1ZM7.1 17.9a3.2 3.2 0 1 1 1-6.3c2-5.3 9.1-4.3 9.4 1a2.7 2.7 0 0 1-.2 5.3Z", ""),
            Self::Bluetooth => ("", "M6.9 7.1L17.1 16.4 11.5 20.5V3.5L17.1 7.6 6.9 16.9"),
            Self::Tasks => ("M15 2.5Q15 7 20.9 7.7Q15.6 8.4 15 13.5Q14.5 8.7 9.4 7.7Q14.3 7 15 2.5Z", "M8.2 5.5H6.5Q4 5.5 4 8V16Q4 18.5 6.4 18.5H8L8 21L12.2 18.5H17.4Q20 18.5 20 15.6V12.8M7.4 11H10M7.4 14.5H14"),
            Self::Bell => ("M10.9 5.4a1.1 1.1 0 1 1 2.2 0c6.6 1.5 3.1 7.1 6 9.6q1 1.6-1 1.8H5.9q-2-.2-1-1.8C7.8 12.5 4.3 6.9 10.9 5.4ZM9.8 18.1H14.2a2.2 2.2 0 0 1-4.4 0", ""),
            Self::Clipboard => ("", "M8.8 6.5H6.9Q5.6 6.5 5.6 7.9V18Q5.6 19.6 7.1 19.6H16.9Q18.4 19.6 18.4 18V7.9Q18.4 6.5 17.1 6.5H15.2M9.4 4.4H14.6Q15.2 4.4 15.2 5V7.5H8.8V5Q8.8 4.4 9.4 4.4ZM9 11.6H15M9 15H13"),
            Self::Cuju => ("M12 8.3L15.55 10.95L14.2 15.1H9.8L8.45 10.95Z","M12 4.15A7.85 7.85 0 1 1 12 19.85A7.85 7.85 0 1 1 12 4.15ZM12 4.5V8.6M4.9 9.4L8.8 11M7.6 18L10 14.7M16.4 18L14 14.7M19.1 9.4L15.2 11"),
            Self::Close => ("", "M6 6L18 18M18 6L6 18"),
            Self::Disclosure => ("", "M9 5.5L15.5 12 9 18.5"),
            Self::Expanded => ("", "M5.5 9L12 15.5 18.5 9"),
            Self::Selector => ("", "M6.7 9L12 3.9 17.3 9M6.7 15L12 20.1 17.3 15"),
            Self::Pin => ("M2.7 11.7L20.3 3.2Q21.4 2.6 20.9 4L12.5 21.3Q11.8 22.3 11.5 20.7L10.1 14 3 12.6Q1.6 12.3 2.7 11.7Z",""),
            Self::Check => ("", "M4 12L9.2 17.2 20 6.4"),
            Self::Messages => ("", "M9.4 18L4 21 5 16.2C-1.2 9.3 6 3 12 3C17 3 21.7 6 21.7 10.5C21.7 15.8 16.7 18.8 9.4 18ZM7 9H17M7 13H13"),
            Self::Copy => ("", "M6 15H5Q3 15 3 13V5Q3 3 5 3H13Q15 3 15 5V6M10 9H19Q21 9 21 11V19Q21 21 19 21H10Q8 21 8 19V11Q8 9 10 9Z"),
            Self::Trash => ("", "M3.6 6.2H20.4M9 6V4.8Q9 3.4 10.4 3.4H13.6Q15 3.4 15 4.8V6M5.7 6.8L6.5 19Q6.6 20.8 8.4 20.8H15.6Q17.4 20.8 17.5 19L18.3 6.8M10 10V17M14 10V17"),
            Self::Arrow => ("", "M5 19L18.5 5.5M7.5 5.5H18.5V16.5"),
            Self::Mouse => ("", "M12 2.5C6 2.5 5 6.5 5 12S6.5 21.5 12 21.5S19 17.5 19 12S18 2.5 12 2.5ZM12 6.2V10"),
        }
    }

    fn tile(self) -> (u32, u32) {
        match self {
            Self::Sliders => (0xa7aab3, 0x696d7a),
            Self::Appearance => (0x8279ff, 0x5446c8),
            Self::Paw => (0x4dd7a1, 0x00a37a),
            Self::Clock => (0x5a5c67, 0x21212b),
            Self::Weather => (0x5bcaff, 0x1880ed),
            Self::Bluetooth => (0x4595ff, 0x1259e5),
            Self::Tasks => (0xb28aff, 0x8442d6),
            Self::Bell => (0xff7470, 0xf02843),
            Self::Clipboard => (0xffc04f, 0xf48517),
            Self::Cuju => (0x36cabc, 0x007f83),
            _ => (0x60b4ff, 0x007aff),
        }
    }
}

fn as_rgb(color: u32) -> Color {
    Color::from_rgba8((color >> 16) as u8, (color >> 8) as u8, color as u8, 255)
}
fn bitmap(side: u32, glyph: Glyph, bg: u32, fg: Option<u32>) -> Option<Pixmap> {
    let mut map = Pixmap::new(side, side)?;
    let scale = side as f32 / 24.;
    let t = Transform::from_scale(scale, scale);
    let color = |c: u32| Color::from_rgba8(c as u8, (c >> 8) as u8, (c >> 16) as u8, 255);
    map.fill(color(bg));
    let mut paint = Paint::default();
    if fg.is_none() {
        let (a, b) = glyph.tile();
        paint.shader = LinearGradient::new(
            Point::from_xy(12., 0.),
            Point::from_xy(12., 24.),
            vec![
                GradientStop::new(0., as_rgb(a)),
                GradientStop::new(1., as_rgb(b)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )?;
        let tile=shape("M8 0H16C21.8 0 24 2.2 24 8V16C24 21.8 21.8 24 16 24H8C2.2 24 0 21.8 0 16V8C0 2.2 2.2 0 8 0Z");
        map.fill_path(&tile, &paint, FillRule::Winding, t, None);
    }
    paint.set_color(color(fg.unwrap_or(0xffffff)));
    let (fill, line) = glyph.artwork();
    if !fill.is_empty() {
        map.fill_path(&shape(fill), &paint, FillRule::Winding, t, None);
    }
    if !line.is_empty() {
        let pen = Stroke {
            width: if fg.is_none() {
                1.65
            } else if matches!(
                glyph,
                Glyph::Close | Glyph::Selector | Glyph::Disclosure | Glyph::Expanded | Glyph::Check
            ) {
                2.65
            } else {
                1.8
            },
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        map.stroke_path(&shape(line), &paint, &pen, t, None);
    }
    for p in map.data_mut().as_chunks_mut::<4>().0 {
        p.swap(0, 2)
    }
    Some(map)
}

/// 前景留空时绘制彩色分类底板；传入前景时只绘制符号。参数颜色均为 COLORREF。
pub(crate) unsafe fn draw(
    dc: HDC,
    x: i32,
    y: i32,
    side: i32,
    glyph: Glyph,
    bg: u32,
    fg: Option<u32>,
) {
    if side <= 0 {
        return;
    }
    if side <= 48
        && matches!(
            glyph,
            Glyph::Copy | Glyph::Close | Glyph::Disclosure | Glyph::Expanded
        )
    {
        // 同一屏每行重复使用这几个符号。仅四个位置，至多 36 KiB，不缓存记录内容。
        type Tile = (Glyph, i32, u32, Option<u32>, Pixmap);
        thread_local! {static ROWS:std::cell::RefCell<std::collections::VecDeque<Tile>>=const{std::cell::RefCell::new(std::collections::VecDeque::new())};}
        ROWS.with_borrow_mut(|cache| {
            if let Some(tile) = cache
                .iter()
                .find(|t| (t.0, t.1, t.2, t.3) == (glyph, side, bg, fg))
            {
                blit(dc, x, y, side, tile.4.data());
            } else if let Some(map) = bitmap(side as u32, glyph, bg, fg) {
                blit(dc, x, y, side, map.data());
                if cache.len() >= 4 {
                    cache.pop_front();
                }
                cache.push_back((glyph, side, bg, fg, map));
            }
        });
    } else if let Some(map) = bitmap(side as u32, glyph, bg, fg) {
        blit(dc, x, y, side, map.data());
    }
}
