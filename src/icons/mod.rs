//! 界面图标：共享动画节拍、主岛番茄、消息喇叭与天气图标。
pub(crate) mod island_icons;
pub(crate) mod panels;
pub(crate) mod scene;
pub(crate) mod time_cards;
pub(crate) mod weather_icon;

use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub(crate) fn shape(d: &str) -> tiny_skia::Path {
    use svgtypes::{SimplePathSegment as Seg, SimplifyingPathParser};
    use tiny_skia::PathBuilder;
    let mut b = PathBuilder::new();
    for part in SimplifyingPathParser::from(d) {
        match part.expect("local icon stroke") {
            Seg::MoveTo { x, y } => b.move_to(x as f32, y as f32),
            Seg::LineTo { x, y } => b.line_to(x as f32, y as f32),
            Seg::CurveTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => b.cubic_to(
                x1 as f32, y1 as f32, x2 as f32, y2 as f32, x as f32, y as f32,
            ),
            Seg::Quadratic { x1, y1, x, y } => b.quad_to(x1 as f32, y1 as f32, x as f32, y as f32),
            Seg::ClosePath => b.close(),
        }
    }
    b.finish().expect("nonempty icon path")
}

/// 番茄、天气与消息图标微动画的固定节拍（帧／秒），独立于序仔的逐帧绘制。
pub(crate) const ANIMATION_FPS: u64 = 15;

fn origin() -> Instant {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    *ORIGIN.get_or_init(Instant::now)
}

/// 由经过时间计算已经到达的动画节拍序号；不足一帧的余量留到下一帧。
pub(crate) fn frame_for_elapsed(elapsed: Duration) -> u64 {
    (elapsed.as_nanos() * ANIMATION_FPS as u128 / 1_000_000_000) as u64
}

/// 当前图标动画节拍序号。
pub(crate) fn frame_index() -> u64 {
    frame_for_elapsed(origin().elapsed())
}

/// 指定节拍序号对应的动画时间（秒）。
pub(crate) fn seconds_at(frame: u64) -> f32 {
    frame as f32 / ANIMATION_FPS as f32
}

/// 当前动画时间（秒）；同一节拍内取到相同值，用于绘制各窗口的图标相位。
pub(crate) fn seconds_now() -> f32 {
    seconds_at(frame_index())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_quantizes_to_fixed_icon_fps() {
        assert_eq!(ANIMATION_FPS, 15);
        assert_eq!(frame_for_elapsed(Duration::ZERO), 0);
        assert_eq!(frame_for_elapsed(Duration::from_millis(66)), 0);
        assert_eq!(frame_for_elapsed(Duration::from_millis(67)), 1);
        assert_eq!(frame_for_elapsed(Duration::from_secs(1)), 15);
        assert_eq!(frame_for_elapsed(Duration::from_secs(2)), 30);
    }

    #[test]
    fn seconds_match_frame_number() {
        assert_eq!(seconds_at(0), 0.);
        assert!((seconds_at(15) - 1.).abs() < 1e-6);
        assert!((seconds_at(45) - 3.).abs() < 1e-6);
    }

    #[test]
    #[ignore = "local release icon renderer timing"]
    fn icon_timing() {
        use weather_icon::{texture_at, Kind};
        let icons = [
            ("clear-day", Kind::Clear, false),
            ("clear-night", Kind::Clear, true),
            ("partial", Kind::Partial, false),
            ("cloud", Kind::Cloud, false),
            ("fog", Kind::Fog, false),
            ("rain", Kind::Rain, false),
            ("snow", Kind::Snow, false),
            ("storm", Kind::Storm, false),
        ];
        let stats = |mut samples: Vec<f64>| -> (f64, f64) {
            samples.sort_by(|a, b| a.total_cmp(b));
            (
                samples[samples.len() / 2],
                samples[samples.len() * 95 / 100],
            )
        };
        for side in [24, 22, 32, 44, 54, 50, 72, 99] {
            let mut worst = ("", 0f64, 0f64);
            for (name, kind, night) in icons {
                let icon = weather_icon::Icon { kind, night };
                let mut samples = Vec::new();
                for frame in 0..45 {
                    let seconds = seconds_at(frame);
                    let start = Instant::now();
                    let pixels = texture_at(side, icon, false, false, seconds);
                    let us = start.elapsed().as_secs_f64() * 1e6;
                    std::hint::black_box(&pixels);
                    samples.push(us);
                }
                let (p50, p95) = stats(samples);
                if p95 > worst.2 {
                    worst = (name, p50, p95);
                }
                println!("weather side={side} icon={name} p50={p50:.1}us p95={p95:.1}us");
            }
            println!(
                "weather side={side} worst={} p50={:.1}us p95={:.1}us",
                worst.0, worst.1, worst.2
            );
        }
        for side in [24, 54] {
            for unread in [false, true] {
                let mut samples = Vec::new();
                for frame in 0..45 {
                    let seconds = seconds_at(frame);
                    let start = Instant::now();
                    let pixels = island_icons::megaphone_texture(side, false, unread, seconds);
                    let us = start.elapsed().as_secs_f64() * 1e6;
                    std::hint::black_box(&pixels);
                    samples.push(us);
                }
                let (p50, p95) = stats(samples);
                println!("megaphone side={side} unread={unread} p50={p50:.1}us p95={p95:.1}us");
            }
            let storm = weather_icon::Icon {
                kind: Kind::Storm,
                night: false,
            };
            let mut samples = Vec::new();
            for frame in 0..45 {
                let seconds = seconds_at(frame);
                let start = Instant::now();
                let weather = texture_at(side, storm, false, false, seconds);
                let megaphone = island_icons::megaphone_texture(side, false, true, seconds);
                let us = start.elapsed().as_secs_f64() * 1e6;
                std::hint::black_box((&weather, &megaphone));
                samples.push(us);
            }
            let (p50, p95) = stats(samples);
            println!(
                "island-tick side={side} storm+megaphone-unread p50={p50:.1}us p95={p95:.1}us"
            );
        }
        let start = Instant::now();
        let mut frame = 0;
        for _ in 0..10_000 {
            frame = std::hint::black_box(frame_index());
        }
        let per_call = start.elapsed().as_secs_f64() * 1e9 / 10_000.;
        println!("frame_index calls=10000 last={frame} per_call={per_call:.0}ns");
    }
}
