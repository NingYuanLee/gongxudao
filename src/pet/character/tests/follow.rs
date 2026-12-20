//! 用桌宠实际动作引擎逐格检查 33 个跟随姿态的面部适配、眼神与可见的局部动作。
use super::{engine, save_sheet, Frame};
use crate::config::follow::Follow;
use crate::pet::character::{render::Renderer, Expression};

#[test]
#[ignore = "measure each local motion in all 33 follow poses, in the real renderer"]
fn local_motion_coverage() {
    use crate::config::follow::Motion;
    let data = engine::sections().unwrap();
    let e = engine::Engine::new(data[0]).unwrap();
    let bank = engine::decode(data[1]).unwrap();
    let doc = roxmltree::Document::parse(&bank).unwrap();
    let mut render = Renderer::new(&doc, &data[2..]);
    let mut draw = |f: &Frame| {
        let xml = e.frame(f).unwrap_or_else(|s| panic!("{s} {f:?}"));
        assert!(
            !xml.xml.contains("NaN") && !xml.xml.contains("Infinity"),
            "{f:?}"
        );
        render.paint(f, &xml, 180).unwrap()
    };
    let mut missing = vec![];
    for tucked in [false, true] {
        for i in 0..33 {
            let mut f = Frame::new(0, i, i, "stand");
            f.tucked = tucked;
            f.live[11] = 1.;
            let base = draw(&f);
            let mut changed = Vec::new();
            for (motion, name) in Motion::ITEMS {
                use Motion::*;
                let mut test = f;
                match motion {
                    LeftEar => test.live[3] = -10.,
                    RightEar => test.live[4] = 10.,
                    Tail if tucked => {
                        changed.push(0);
                        continue;
                    }
                    Tail => test.live[5] = 6.5,
                    Tuft => test.live[6] = 10.,
                    Blink => test.live[2] = 0.98,
                    Horizontal => test.live[0] = 6.,
                    Vertical => test.live[1] = -4.5,
                    Peek => {
                        test.clip = "peek";
                        test.progress = 0.47;
                    }
                    Whiskers => test.live[7] = 1.2,
                    Nose => test.live[10] = 2.2,
                    Breath => test.live[9] = 1.,
                    Ribbon => test.live[8] = 0.85,
                }
                let p = draw(&test);
                let pixels = p
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(base.as_chunks::<4>().0)
                    .filter(|(a, b)| a.iter().zip(b.iter()).any(|(x, y)| x.abs_diff(*y) >= 8))
                    .count();
                if pixels < 2 {
                    missing.push((i, tucked, name));
                }
                changed.push(pixels);
            }
            eprintln!("motion {tucked} {i:02} {changed:?}");
        }
    }
    assert!(missing.is_empty(), "{missing:?}");
    // 偷看和转身有自己的闭眼轨道。关闭眨眼要同时关闭这些轨道。
    for (from, to, clip, t) in [
        (0, 4, "transition", 0.45),
        (17, 17, "peek", 0.51),
        (13, 13, "peek", 0.44),
    ] {
        for tucked in [false, true] {
            let mut f = Frame::new(0, from, to, clip);
            f.tucked = tucked;
            f.progress = t;
            let enabled = draw(&f);
            f.motions.toggle(Motion::Blink);
            let off = draw(&f);
            assert!(
                enabled != off,
                "{clip} blink switch has no effect at {from}->{to} tucked={tucked}"
            );
            f.motions.toggle(Motion::Blink);
            assert!(draw(&f) == enabled, "{clip} did not restore blink");
        }
    }
}

#[test]
fn expressions_share_the_follow_rig_and_leave_scene_clocks_alone() {
    let mut track = Expression::default();
    for n in 0..8 {
        let prefs = Follow {
            face: Some(n),
            ..Default::default()
        };
        let mut frame = Frame::new(0, 18, 18, "stand");
        track.apply(&mut frame, 0.16, Some(prefs), 0);
        assert_eq!(frame.face, n as i32);
        assert_eq!(frame.progress, 0.);
        track.apply(&mut frame, 0.16, Some(prefs), 0);
        assert_eq!(frame.progress > 0., n != 0);
        track.apply(&mut frame, 0.16, Some(prefs), 1);
        assert_eq!(frame.face, 1, "tap preempts the saved choice");
        track.apply(&mut frame, 0.16, Some(prefs), 0);
        assert_eq!(frame.face, n as i32);
        let mut turn = Frame::new(0, 18, 19, "transition");
        turn.progress = 0.68;
        track.apply(&mut turn, 0.16, Some(prefs), 0);
        assert_eq!(turn.face, n as i32);
        assert_eq!(turn.progress, 0.68);
        for mode in [0, 1, 3, 4] {
            let mut show = Frame::new(mode, 0, 0, "transition");
            show.progress = 0.39;
            track.apply(&mut show, 0.16, None, 4);
            assert_eq!((show.face, show.progress), (-1, 0.39));
        }
    }
}

#[test]
#[ignore = "native expression sheets in the actual window and free-stage rigs"]
fn follow_sheets() {
    let data = engine::sections().unwrap();
    let e = engine::Engine::new(data[0]).unwrap();
    let bank = engine::decode(data[1]).unwrap();
    let doc = roxmltree::Document::parse(&bank).unwrap();
    let mut render = Renderer::new(&doc, &data[2..]);
    let dir = std::env::var_os("GONGXUDAO_ART_CHECK").map(std::path::PathBuf::from);
    let mut count = 0;
    for (tucked, key, cell) in [(false, "free", 180usize), (true, "perch", 128)] {
        let width = 8 * cell;
        for (start, end) in [(0, 6), (6, 11), (11, 17), (17, 22), (22, 27), (27, 33)] {
            let height = (end - start) * cell;
            let mut sheet = vec![0u8; width * height * 4];
            for pose in start..end {
                for face in 0..8 {
                    let mut f = Frame::new(0, pose as i32, pose as i32, "stand");
                    f.face = face as i32;
                    f.tucked = tucked;
                    f.live[11] = 1.;
                    let droop: f32 = match face {
                        3 => 0.15,
                        6 | 7 => 0.31,
                        _ => 0.,
                    };
                    f.live[3] = -droop.to_degrees();
                    f.live[4] = droop.to_degrees();
                    let mut start_pixels = Vec::new();
                    for phase in [0., 0.43, 0.76] {
                        f.progress = phase;
                        if phase > 0.7 {
                            f.live[0] = 4.;
                            f.live[1] = -2.;
                            f.live[2] = 0.63;
                        }
                        let xml = e.frame(&f).unwrap_or_else(|s| panic!("{s} {f:?}"));
                        assert!(
                            !xml.xml.contains("NaN") && !xml.xml.contains("Infinity"),
                            "{f:?}"
                        );
                        let p = render.paint(&f, &xml, cell as u32).unwrap();
                        assert_eq!(p.len(), cell * cell * 4);
                        assert!(
                            p.as_chunks::<4>().0.iter().filter(|q| q[3] > 190).count()
                                > cell * cell / 14,
                            "{f:?}"
                        );
                        if phase == 0. {
                            start_pixels = p;
                        } else if phase < 0.7 {
                            if face > 0 {
                                assert!(
                                    p != start_pixels,
                                    "no facial animation in pose {pose}, face {face}, {key}"
                                );
                            }
                            let off = (pose - start) * width * cell + face * cell;
                            for (j, row) in p.chunks_exact(cell * 4).enumerate() {
                                let pos = (off + j * width) * 4;
                                sheet[pos..pos + cell * 4].copy_from_slice(row);
                            }
                        }
                        count += 1;
                    }
                }
            }
            if let Some(dir) = &dir {
                save_sheet(
                    dir.join(format!("expressions-{key}-{start:02}.png")),
                    sheet,
                    width as u32,
                    height as u32,
                );
            }
        }
    }
    eprintln!("checked {count} follow expression samples");
}

#[test]
#[ignore = "逐格比较站稳后保留的画面和未合帧的真实像素"]
fn resting_follow_pixels() {
    use crate::config::follow::Motion;
    use crate::pet::{behavior::Controller, performance::RestPaint};
    let data = engine::sections().unwrap();
    let e = engine::Engine::new(data[0]).unwrap();
    let bank = engine::decode(data[1]).unwrap();
    let doc = roxmltree::Document::parse(&bank).unwrap();
    let mut render = Renderer::new(&doc, &data[2..]);
    let mut prefs = Follow::default();
    prefs.motions.toggle(Motion::Peek);
    for (tucked, core) in [(true, 110), (false, 180)] {
        let mut errors = Vec::new();
        for pose in 0..33 {
            let angle = (pose - 1) as f32 * std::f32::consts::TAU / 16.;
            let r = if pose == 0 {
                0.
            } else if pose <= 16 {
                1.8
            } else {
                4.
            };
            let mut input = Controller::default();
            input.set_motions(prefs.motions);
            let mut policy = RestPaint::default();
            let mut shown = Vec::new();
            // 固定每个方向的指针，错开采样时间，覆盖不同的耳尖、眼睑和呼吸相位。
            let start = 108 + pose * 11;
            for i in 0..start + 30 {
                let p = input.update(angle.cos() * r, angle.sin() * r, 1. / 60., 0);
                if i < start {
                    continue;
                }
                assert_eq!(input.region(), pose);
                let mut f = Frame::new(0, pose, pose, "stand");
                f.attention(p, None, tucked, 1.);
                f.motions = prefs.motions;
                let raw = render.paint(&f, &e.frame(&f).unwrap(), core).unwrap();
                if policy.required(f, core, i as f64 / 60., true) {
                    shown = raw;
                    continue;
                }
                assert_eq!(shown.len(), raw.len());
                // 只统计两帧中至少有一次着墨的像素，不拿透明边距稀释误差。
                let (mut delta, mut count) = (0usize, 0usize);
                for (a, b) in raw.as_chunks::<4>().0.iter().zip(shown.as_chunks::<4>().0) {
                    if a[3] != 0 || b[3] != 0 {
                        delta += a
                            .iter()
                            .zip(b)
                            .map(|(u, v)| u.abs_diff(*v) as usize)
                            .sum::<usize>();
                        count += 4;
                    }
                }
                assert!(count > 0);
                let mean = delta as f32 / count as f32;
                assert!(
                    mean < 7.,
                    "pose={pose}, tucked={tucked}, i={i}, error={mean}"
                );
                errors.push(mean);
            }
        }
        assert!(!errors.is_empty());
        errors.sort_by(f32::total_cmp);
        let p95 = errors[errors.len() * 95 / 100];
        eprintln!(
            "tucked={tucked}, merged {}/990, visible RGBA MAE p95={p95:.3} max={:.3}",
            errors.len(),
            errors.last().unwrap()
        );
        assert!(p95 < 3.);
    }
}
