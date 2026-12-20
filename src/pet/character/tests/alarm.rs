//! 使用桌面端真实动作和抗锯齿合成验证举钟与连续振铃。
use super::{climb::border, perch::with_renderer, save, Frame};

#[test]
fn timer_alarm_holds_and_loops_without_losing_the_clock() {
    with_renderer(|engine, renderer| {
        let side = Frame::new(1, 2, 2, "timerAlarm").surface_side(144);
        let mut draw = |progress, lift| {
            let mut frame = Frame::new(1, 2, 2, "timerAlarm");
            frame.progress = progress;
            frame.live[0] = lift;
            let layers = engine.frame(&frame).unwrap();
            assert!(!layers.xml.contains("NaN"));
            // 原生序列化会剔除 data-*，检查表盘外圈的绘制属性以及下方的实装像素。
            assert_eq!(layers.xml.contains("#803b28"), lift > 0.8);
            let pixels = renderer.paint(&frame, &layers, 144).unwrap();
            assert!(
                border(&pixels, side as usize) < 60,
                "提醒图层被裁切 {progress}"
            );
            pixels
        };
        let first = draw(0., 1.);
        let mut moved = false;
        for i in 1..=36 {
            let frame = draw(i as f32 / 36., 1.);
            let red = frame
                .as_chunks::<4>()
                .0
                .get(97 * side as usize..138 * side as usize)
                .unwrap()
                .iter()
                .filter(|p| p[2] > 168 && p[1] < 126 && p[0] < 100)
                .count();
            assert!(red > 70, "第 {i} 帧缺少闹钟");
            moved |= frame != first;
            if i == 36 {
                let change = first
                    .iter()
                    .zip(&frame)
                    .map(|(a, b)| a.abs_diff(*b) as u64)
                    .sum::<u64>();
                assert!(change < first.len() as u64, "首尾帧没有接上");
            }
            if let Some(out) = std::env::var_os("GONGXUDAO_ART_CHECK") {
                save(
                    std::path::PathBuf::from(out).join(format!("ring-{i:02}.png")),
                    frame,
                    side,
                );
            }
        }
        assert!(moved);
        assert!(draw(0., 0.) != first);
    });
}
#[test]
fn reply_uses_a_letter_and_joins_neutral_at_both_ends() {
    with_renderer(|engine, renderer| {
        let mut first = None;
        for i in 0..=30 {
            let mut f = Frame::new(1, 0, 0, "letter");
            f.progress = i as f32 / 30.;
            let side = f.surface_side(216);
            let layers = engine.frame(&f).unwrap();
            assert!(!layers.xml.contains("NaN"));
            if (6..=24).contains(&i) {
                assert!(layers.xml.contains("#b73e32"), "信封没有蜡封 {i}")
            }
            let pixels = renderer.paint(&f, &layers, 216).unwrap();
            assert!(border(&pixels, side as usize) < 60, "裁边 {i}");
            if i == 0 {
                first = Some(pixels.clone())
            }
            if i == 30 {
                assert!(first.as_ref().unwrap() == &pixels);
            }
            if let Some(out) = std::env::var_os("GONGXUDAO_ART_CHECK") {
                save(
                    std::path::PathBuf::from(out).join(format!("note-{i:02}.png")),
                    pixels,
                    side,
                );
            }
        }
    });
}
