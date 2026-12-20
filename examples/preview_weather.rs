//! 图标动画预览：把天气图标与消息喇叭的多个相位渲染成 PNG 供人工检查。
mod config {
    #[path = "../../src/config/theme.rs"]
    #[allow(dead_code)]
    pub(crate) mod theme;
}
mod icons {
    #[path = "../../src/icons/island_icons.rs"]
    #[allow(dead_code)]
    pub(crate) mod island_icons;
    #[path = "../../src/icons/weather_icon.rs"]
    #[allow(dead_code)]
    pub(crate) mod weather_icon;
}
use icons::{island_icons, weather_icon};

fn save(
    path: &str,
    width: usize,
    height: usize,
    rgba: &[u8],
) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all("target")?;
    let mut encoder = png::Encoder::new(std::fs::File::create(path)?, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(rgba)?;
    Ok(())
}

fn background(light: bool) -> [u8; 4] {
    let [r, g, b] = config::theme::channels(config::theme::for_mode(light).bg);
    [r, g, b, 255]
}

fn paste(canvas: &mut [u8], width: usize, x: usize, y: usize, side: usize, pixels: &[u8]) {
    for py in 0..side {
        for px in 0..side {
            let src = (py * side + px) * 4;
            let dst = ((y + py) * width + x + px) * 4;
            canvas[dst..dst + 4].copy_from_slice(&[
                pixels[src + 2],
                pixels[src + 1],
                pixels[src],
                255,
            ]);
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let kinds = [
        (0, false),
        (0, true),
        (2, false),
        (2, true),
        (3, false),
        (45, false),
        (63, false),
        (71, false),
        (95, false),
    ];
    let phases = 6usize;
    let columns = kinds.len() * phases;
    let cell = 56usize;
    let width = columns * cell + 8;
    let mut rows = Vec::new();
    for light in [false, true] {
        rows.push((48usize, light, false));
        rows.push((island_icons::SIDE as usize, light, false));
    }
    rows.push((32usize, true, true));
    let height: usize = rows.iter().map(|(side, _, _)| side + 12).sum::<usize>() + 8;
    let mut canvas = vec![0u8; width * height * 4];
    for pixel in canvas.as_chunks_mut::<4>().0 {
        let bg = background(false);
        pixel.copy_from_slice(&bg);
    }
    let mut y = 4usize;
    for (side, light, muted) in rows {
        let bg = background(light);
        let row_height = side + 12;
        for py in y - 4..y + side + 8 {
            for px in 0..width {
                let dst = (py * width + px) * 4;
                canvas[dst..dst + 4].copy_from_slice(&bg);
            }
        }
        for (col, (code, night)) in kinds.iter().enumerate() {
            let icon = weather_icon::from_code(*code, *night).unwrap();
            let period = weather_icon::period(icon);
            for phase in 0..phases {
                let seconds = period * phase as f32 / phases as f32;
                let texture = weather_icon::texture_at(side, icon, muted, light, seconds);
                let x = 4 + (col * phases + phase) * cell + (cell - side.min(cell)) / 2;
                paste(&mut canvas, width, x, y, side, &texture);
            }
        }
        y += row_height;
    }
    save("target/weather-icons-animation.png", width, height, &canvas)?;

    // 消息喇叭：明暗主题 × 空闲／未读 × 8 个相位的 96px 放大与主岛实际尺寸。
    let small_side = island_icons::SIDE as usize;
    let phases = 8usize;
    let cell = 104usize;
    let width = phases * cell + 8;
    let group_rows = 4usize;
    let height = group_rows * (96 + 12 + small_side + 12) + 8;
    let mut canvas = vec![0u8; width * height * 4];
    let mut y = 4usize;
    for (light, unread) in [(false, false), (false, true), (true, false), (true, true)] {
        let bg = background(light);
        for row_start in [y, y + 96 + 12] {
            let row_height = if row_start == y {
                96 + 12
            } else {
                small_side + 12
            };
            for py in row_start.saturating_sub(4)..(row_start + row_height - 4).min(height) {
                for px in 0..width {
                    let dst = (py * width + px) * 4;
                    canvas[dst..dst + 4].copy_from_slice(&bg);
                }
            }
        }
        let period = if unread {
            island_icons::UNREAD_PERIOD
        } else {
            island_icons::SLEEP_PERIOD
        };
        for phase in 0..phases {
            let seconds = period * phase as f32 / phases as f32;
            let big = island_icons::megaphone_texture(96, light, unread, seconds);
            paste(
                &mut canvas,
                width,
                4 + phase * cell + (cell - 96) / 2,
                y,
                96,
                &big,
            );
            let small = island_icons::megaphone_texture(small_side, light, unread, seconds);
            paste(
                &mut canvas,
                width,
                4 + phase * cell + (cell - small_side) / 2,
                y + 108,
                small_side,
                &small,
            );
        }
        y += 96 + 12 + small_side + 12;
    }
    save(
        "target/megaphone-icon-animation.png",
        width,
        height,
        &canvas,
    )?;
    Ok(())
}
