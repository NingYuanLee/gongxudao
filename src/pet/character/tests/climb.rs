//! Verify the actual animated window pixels and the scale and padding of desktop actions.
use super::{perch::with_renderer, save, Frame, Instant};
use crate::pet::character::{choices, window_pixels};

fn crossing(back: bool, amount: f32) -> Frame {
    let mut f = Frame::new(0, 0, 0, if back { "climbIn" } else { "climbOut" });
    f.progress = if back { 1. - amount } else { amount };
    f
}

fn crop(pixels: &[u8], width: u32, left: u32, top: u32, side: u32) -> Vec<u8> {
    pixels
        .chunks_exact(width as usize * 4)
        .skip(top as usize)
        .take(side as usize)
        .flat_map(|line| {
            line[(left * 4) as usize..((left + side) * 4) as usize]
                .iter()
                .copied()
        })
        .collect()
}
fn changed(first: &[u8], last: &[u8]) -> usize {
    assert_eq!(first.len(), last.len());
    first
        .as_chunks::<4>()
        .0
        .iter()
        .zip(last.as_chunks::<4>().0)
        .filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > 27))
        .count()
}
pub(super) fn border(pixels: &[u8], side: usize) -> u8 {
    let a = |x: usize, y: usize| pixels[(y * side + x) * 4 + 3];
    (0..side)
        .flat_map(|k| [a(0, k), a(k, 0), a(side - 1, k), a(k, side - 1)])
        .max()
        .unwrap()
}

#[test]
fn climb_meets_both_the_perch_and_the_full_actor() {
    with_renderer(|e, r| {
        let mut stand = Frame::new(0, 0, 0, "stand");
        for face in [-1, 1, 6] {
            stand.face = face;
            let mut seat = stand;
            seat.tucked = true;
            let inside = r.paint(&seat, &e.frame(&seat).unwrap(), 88).unwrap();
            let outside = r.paint(&stand, &e.frame(&stand).unwrap(), 144).unwrap();
            for back in [false, true] {
                let mut sample = |a: f32| {
                    let mut f = crossing(back, a);
                    f.face = face;
                    let xml = e.frame(&f).unwrap();
                    assert!(!xml.xml.contains("NaN") && !xml.xml.contains("Infinity"));
                    let pixels = r.paint(&f, &xml, 144).unwrap();
                    assert_eq!(border(&pixels, 144), 0, "cropped {f:?}");
                    pixels
                };
                let start = sample(0.);
                let finish = sample(1.);
                let count = changed(&inside, &crop(&start, 144, 28, 0, 88));
                let end = changed(&outside, &finish);
                assert!(
                    count < 30 && end < 42,
                    "endpoint pixels: dock {count}, full {end}, face {face}, back {back}"
                );
                let mid = sample(0.446);
                assert!(changed(&mid, &start) > 1300);
                for a in [0.74, 0.61, 0.32, 0.19] {
                    sample(a);
                }
                assert_eq!(changed(&mid, &sample(0.446)), 0, "seek changed the pose");
            }
        }
    });
}

#[test]
fn reaching_left_right_and_up_changes_the_push_but_not_the_endpoints() {
    with_renderer(|engine, renderer| {
        for back in [false, true] {
            for progress in [0., 0.18, 0.39, 0.48, 0.68, 0.86, 1.] {
                let mut render = |bearing| {
                    let mut frame = crossing(back, progress);
                    frame.bearing = bearing;
                    let image = renderer
                        .paint(&frame, &engine.frame(&frame).unwrap(), 144)
                        .unwrap();
                    assert_eq!(border(&image, 144), 0);
                    image
                };
                let left = render([-1., 0.]);
                let right = render([1., 0.]);
                let up = render([0., -1.]);
                let down = render([0., 1.]);
                let still = render([0., 0.]);
                if progress == 0. || progress == 1. {
                    for other in [&right, &up, &down, &still] {
                        assert_eq!(changed(&left, other), 0)
                    }
                } else if progress == 0.48 {
                    assert!(changed(&left, &right) > 100);
                    assert!(changed(&up, &down) > 4);
                }
            }
        }
    });
}

#[test]
fn bigger_stages_add_pixels_outside_the_actor_without_scaling_it() {
    with_renderer(|e, r| {
        // Run one known neutral stack through each real camera to catch both zoom and translation.
        let front = Frame::new(0, 0, 0, "stand");
        let xml = e.frame(&front).unwrap();
        for dpi in [96, 120, 144, 168, 192, 216, 240, 288] {
            let core = (72 * dpi + 48) / 96;
            let normal = r.paint(&front, &xml, core).unwrap();
            for mode in [2, 3, 4] {
                for (from, to, t) in [(0, 0, 1.), (-1, 3, 0.21), (3, 3, 0.5), (3, -1, 0.92)] {
                    let mut f = Frame::new(mode, from, to, "transition");
                    f.progress = t;
                    let wide = r.paint(&f, &xml, core).unwrap();
                    let edge = f.surface_side(core);
                    let pad = f.inset(core);
                    assert_eq!(wide.len(), (edge * edge * 4) as usize);
                    let center = crop(&wide, edge, pad, pad, core);
                    let delta = changed(&normal, &center);
                    assert!(delta < 12, "{delta} shifted pixels at {dpi} dpi {f:?}");
                }
            }
        }
    });
}

#[test]
#[ignore = "Export native frames for motion review and check ink, clip boundaries and cost"]
fn climb_review() {
    with_renderer(|e, r| {
        let dir = std::env::var_os("GONGXUDAO_ART_CHECK").map(std::path::PathBuf::from);
        let mut costs = vec![];
        if let Some(out) = &dir {
            save(out.join("wood.png"), window_pixels(176).unwrap(), 176);
        }
        for (name, back) in [("out", false), ("in", true)] {
            let mut last = None;
            let mut largest = (0, 0);
            for i in 0..=120 {
                let t = i as f32 / 120.;
                let f = crossing(back, if back { 1. - t } else { t });
                let start = Instant::now();
                let xml = e.frame(&f).unwrap();
                let image = r.paint(&f, &xml, 162).unwrap();
                costs.push(start.elapsed().as_micros());
                assert_eq!(border(&image, 162), 0, "border {name} {i}");
                if let Some(before) = last.as_deref() {
                    let delta = changed(before, &image);
                    largest = largest.max((delta, i));
                    assert!(delta < 3900, "abrupt discontinuity {name} {i} {delta}");
                }
                last = Some(image);
            }
            eprintln!("{name} max changes {largest:?}");
        }
        costs.sort_unstable();
        eprintln!(
            "{} frames, median {} us p95 {} us max {} us",
            costs.len(),
            costs[121],
            costs[229],
            costs[241]
        );
        // 导出图采用更高分辨率。放在计时之后，避免每帧切换缩放比例并清空笔触缓存。
        if let Some(out) = &dir {
            for (name, back) in [("out", false), ("in", true)] {
                for i in 0..=120 {
                    let t = i as f32 / 120.;
                    let f = crossing(back, if back { 1. - t } else { t });
                    let xml = e.frame(&f).unwrap();
                    save(
                        out.join(format!("{name}-{i:03}.png")),
                        r.paint(&f, &xml, 288).unwrap(),
                        288,
                    );
                }
            }
        }
    });
}

#[test]
#[ignore = "Sweep each full-body loop and entry at desktop scale with real padding"]
fn padded_action_review() {
    with_renderer(|e, r| {
        let mut frames = 0;
        for &c in choices().iter().filter(|c| c.mode >= 3) {
            let origin = if c.mode == 4 { -1 } else { 0 };
            for (a, b, key) in [
                (c.pose, c.pose, c.key),
                (origin, c.pose, "transition"),
                (c.pose, origin, "transition"),
            ] {
                if key == "transition" && a == b {
                    continue;
                }
                let mut f = Frame::new(c.mode, a, b, key);
                for i in 0..=20 {
                    f.progress = i as f32 / 20.;
                    let draw = e.frame(&f).unwrap();
                    let pix = r.paint(&f, &draw, 108).unwrap();
                    assert!(
                        border(&pix, f.surface_side(108) as usize) < 30,
                        "clip {f:?}"
                    );
                    frames += 1;
                }
            }
        }
        eprintln!("{frames} padded loop and transition frames");
    });
}
