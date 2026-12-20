//! 使用桌面端实际脚本和合成器逐角度检查蹴鞠、入洞和主岛探头。
use super::{climb::border, perch::with_renderer, save, Frame};
use crate::pet::character::window_pixels;

impl crate::pet::Pet {
    /// 保存分层窗口当前持有的画面，用于对照滚回和爬窗的交接。
    pub(crate) unsafe fn save_home_frame(&self, path: std::path::PathBuf) {
        let side = self.surface.side as u32;
        let pixels = std::slice::from_raw_parts(self.surface.bits, (side * side * 4) as usize);
        save(path, pixels.to_vec(), side);
    }
}

fn shot(fold: f32, angle: f32) -> Frame {
    let mut f = Frame::new(5, 0, 0, "cuju");
    f.progress = fold;
    f.live[0] = angle;
    f.live[1] = 1.;
    f
}

fn peek(t: f32) -> Frame {
    let mut f = Frame::new(5, 0, 0, "cujuRise");
    f.progress = t;
    f.tucked = true;
    f
}

fn density(pixels: &[u8]) -> usize {
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| px[3] > 64)
        .count()
}

#[test]
fn ball_keeps_its_outline_and_returns_to_the_actual_sill() {
    with_renderer(|engine, r| {
        let mut render = |f: Frame| {
            let xml = engine.frame(&f).unwrap();
            assert!(!xml.xml.contains("NaN") && !xml.xml.contains("Infinity"));
            let p = r.paint(&f, &xml, 108).unwrap();
            if !f.tucked {
                assert!(border(&p, 108) < 20, "clipped {f:?}");
            }
            p
        };
        let start = density(&render(shot(0., 0.)));
        let curled = density(&render(shot(1., 0.)));
        assert!(start > 2400 && curled > 2350);
        for angle in (0..360).step_by(30) {
            let diff = curled.abs_diff(density(&render(shot(1., angle as f32))));
            assert!(diff < curled / 24, "angle {angle} differs by {diff}");
        }
        let mut small = shot(1., 80.);
        small.live[1] = 0.1;
        assert!(density(&render(small)) < curled / 40);
        let low = density(&render(peek(0.)));
        let mid = density(&render(peek(0.47)));
        let high = density(&render(peek(1.)));
        assert!(
            low < 40 && low < mid && mid < high && high > 2500,
            "{low} -> {mid} -> {high}"
        );
    });
}

#[test]
fn warm_rotation_matches_direct_vector_paint() {
    with_renderer(|engine, r| {
        for (angle, scale, press) in [
            (0., 1., 0.),
            (44., 1., 0.),
            (-133., 1., 0.13),
            (227., 0.4, 0.),
        ] {
            let mut frame = shot(1., angle);
            frame.live[1] = scale;
            frame.live[2] = press;
            let xml = engine.frame(&frame).unwrap();
            let cached = r.paint(&frame, &xml, 108).unwrap();
            // 同一份 SVG，直接画全部分件作为基准，不触发静止球体缓存。
            frame.progress = 0.999;
            let direct = r.paint(&frame, &xml, 108).unwrap();
            let delta = cached
                .iter()
                .zip(&direct)
                .map(|(a, b)| u64::from(a.abs_diff(*b)))
                .sum::<u64>() as f32
                / cached.len() as f32;
            assert!(
                delta < 2.8,
                "球形位置或笔触偏移 {angle}°，平均通道差 {delta}"
            );
        }
    });
}

#[test]
#[ignore = "只导出到指定的蹴鞠原生画面验收目录"]
fn cuju_frame_review() {
    let out = std::path::PathBuf::from(std::env::var_os("GONGXUDAO_ART_CHECK").unwrap());
    with_renderer(|engine, r| {
        let mut seat = Frame::new(0, 0, 0, "stand");
        seat.tucked = true;
        let _ = r.paint(&seat, &engine.frame(&seat).unwrap(), 132).unwrap();
        let mut times = Vec::new();
        for i in 0..=24 {
            let f = shot(i as f32 / 24., 0.);
            let now = std::time::Instant::now();
            let pixels = r.paint(&f, &engine.frame(&f).unwrap(), 216).unwrap();
            times.push(now.elapsed().as_micros());
            if i == 24 {
                save(out.join("from-perch.png"), pixels, 216);
            }
        }
        let max = times[1..].iter().max().unwrap();
        eprintln!(
            "from perch 216px first {} us, next 24 frames max {max} us, cache {:?}",
            times[0],
            r.footprint()
        );
    });
    with_renderer(|engine, r| {
        let wood = window_pixels(132).unwrap();
        save(out.join("gate.png"), window_pixels(216).unwrap(), 216);
        // 先记录程序首次生成正面身形的代价，再模拟已经显示在桌面的序仔开始收身。
        let actor = Frame::new(0, 0, 0, "stand");
        let cold = std::time::Instant::now();
        let _ = r
            .paint(&actor, &engine.frame(&actor).unwrap(), 216)
            .unwrap();
        eprintln!(
            "first stand 216px {} us, cache {:?}",
            cold.elapsed().as_micros(),
            r.footprint()
        );
        for title in ["fold", "rolling", "peek"] {
            let side = if title == "peek" { 132 } else { 216 };
            let mut costs = vec![];
            for i in 0..=48 {
                let t = i as f32 / 48.;
                let frame = match title {
                    "fold" => shot(t, 0.),
                    "rolling" => shot(1., 360. * t),
                    _ => peek(t),
                };
                let start = std::time::Instant::now();
                let drawing = engine.frame(&frame).unwrap();
                let mut pixels = r.paint(&frame, &drawing, side).unwrap();
                costs.push(start.elapsed().as_micros());
                if frame.tucked {
                    for (front, behind) in pixels
                        .as_chunks_mut::<4>()
                        .0
                        .iter_mut()
                        .zip(wood.as_chunks::<4>().0)
                    {
                        let a = 255 - front[3] as u32;
                        for n in 0..4 {
                            front[n] =
                                front[n].saturating_add(((behind[n] as u32 * a + 127) / 255) as u8);
                        }
                    }
                } else {
                    assert!(border(&pixels, side as usize) < 34, "cropped {frame:?}");
                }
                save(out.join(format!("{title}-{i:02}.png")), pixels, side);
            }
            let longest = costs
                .iter()
                .enumerate()
                .max_by_key(|(_, cost)| *cost)
                .unwrap()
                .0;
            eprintln!("{title} max at {longest}, frame 34 {} us", costs[34]);
            costs.sort_unstable();
            eprintln!(
                "{title} {side}px median {} us, p95 {} us, max {} us, cache {:?}",
                costs[24],
                costs[46],
                costs[48],
                r.footprint()
            );
        }
    })
}
