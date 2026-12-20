//! Check the two real surfaces separately. Painting the wood in the pet window
//! would make the entire opening a drag handle for the character.
use super::{engine, save_sheet, Frame, Instant};
use crate::pet::character::{render::Renderer, window_pixels};

fn dock(id: i32) -> Frame {
    let mut f = Frame::new(0, id, id, "stand");
    f.tucked = true;
    f
}
pub(super) fn with_renderer(run: impl FnOnce(&engine::Engine, &mut Renderer)) {
    let data = engine::sections().unwrap();
    let engine = engine::Engine::new(data[0]).unwrap();
    let bank = engine::decode(data[1]).unwrap();
    let doc = roxmltree::Document::parse(&bank).unwrap();
    run(&engine, &mut Renderer::new(&doc, &data[2..]))
}
fn check_paws(f: &Frame, side: usize, pet: &[u8]) {
    let start = side * 38 / 44;
    let alpha = |x: usize, y: usize| pet[(y * side + x) * 4 + 3];
    for x in [0, side / 2] {
        let touching = (x..x + side / 2).any(|i| (start..side).any(|y| alpha(i, y) > 128));
        assert!(touching, "lost paw at {x} {f:?}");
    }
    for i in 0..side {
        assert_eq!(
            [
                alpha(i, 0),
                alpha(0, i),
                alpha(side - 1, i),
                alpha(i, side - 1)
            ],
            [0; 4],
            "cropped {f:?}"
        );
    }
}

#[test]
fn perched_head_moves_independently_of_the_window() {
    let side = 99;
    let wood = window_pixels(side).unwrap();
    let at = |x: usize, y: usize| (y * side as usize + x) * 4;
    let border = at(11, 61);
    assert!(wood[border + 3] > 220);
    // The cutout is darker and cooler than the ledge. The space below stays transparent.
    let middle = at(49, 48);
    assert!(wood[middle] > wood[middle + 2]);
    let rail = at(49, 81);
    assert!(wood[rail] < wood[rail + 2]);
    assert_eq!(wood[at(49, 90) + 3], 0);
    with_renderer(|e, r| {
        let mut neutral = None;
        for i in (0..33).chain([0]) {
            let mut f = dock(i);
            let normal = r.paint(&f, &e.frame(&f).unwrap(), side).unwrap();
            assert_eq!(normal[border + 3], 0, "frame captured mouse {i}");
            check_paws(&f, side as usize, &normal);
            if i == 0 {
                if let Some(initial) = neutral.as_ref() {
                    assert!(initial == &normal, "front pose changed after a turn");
                }
                neutral = Some(normal.clone());
            }
            f.live[11] = 0.155;
            let pressed = r.paint(&f, &e.frame(&f).unwrap(), side).unwrap();
            check_paws(&f, side as usize, &pressed);
            let delta = normal
                .iter()
                .zip(&pressed)
                .filter(|(a, b)| a.abs_diff(**b) > 10)
                .count();
            assert!(delta > 650, "no response in pose {i}");
        }
    });
}

// The supplied layers are premultiplied BGRA, exactly as delivered to the UI.
fn compose(wood: &[u8], pet: &[u8], light: bool) -> Vec<u8> {
    use crate::config::theme::{channels, DARK, LIGHT};
    let [r, g, b] = channels(if light { LIGHT.bg } else { DARK.bg });
    let side = ((pet.len() / 4) as f64).sqrt() as usize;
    let mut out = vec![0; pet.len()];
    for (i, p) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let y = i / side;
        let base = if y >= (side * 6 + 22) / 44 && y < (side * 38 + 22) / 44 {
            [b, g, r]
        } else {
            [202, 205, 202]
        };
        p[..3].copy_from_slice(&base);
        for layer in [wood, pet] {
            let j = i * 4;
            let clear = 255 - u16::from(layer[j + 3]);
            for c in 0..3 {
                p[c] = layer[j + c].saturating_add(((clear * u16::from(p[c]) + 127) / 255) as u8)
            }
        }
        p[3] = 255;
    }
    out
}

#[test]
#[ignore = "inspect every orientation and expression, including turns, nods and ear flicks"]
fn perch_review() {
    with_renderer(|e, r| {
        let folder = std::env::var_os("GONGXUDAO_ART_CHECK").map(std::path::PathBuf::from);
        let mut total = 0;
        for (name, ids, side, cols) in [
            (
                "angles",
                (0..33).chain([0, 1, 5]).collect::<Vec<_>>(),
                99,
                6,
            ),
            ("portraits", vec![0, 1, 17, 5, 9, 13], 264, 3),
            ("faces", vec![0; 8], 154, 4),
            ("touch", vec![0; 5], 176, 5),
        ] {
            let wood = window_pixels(side as u32).unwrap();
            let (width, height) = (side * cols, side * ids.len().div_ceil(cols));
            let mut sheet = vec![0; width * height * 4];
            for (n, id) in ids.into_iter().enumerate() {
                let mut f = dock(id);
                if name == "faces" {
                    f.face = n as i32
                }
                if name == "touch" {
                    f.live[11] = [0., 0.155, 0.34, 0.515, 0.92][n];
                    if n > 0 {
                        f.face = 1
                    }
                }
                let draw = e.frame(&f).unwrap();
                let pet = r.paint(&f, &draw, side as u32).unwrap();
                check_paws(&f, side, &pet);
                let image = compose(&wood, &pet, (n / cols) % 2 == 1);
                for (y, line) in image.chunks_exact(side * 4).enumerate() {
                    let i = ((n / cols * side + y) * width + n % cols * side) * 4;
                    sheet[i..i + line.len()].copy_from_slice(line);
                }
                total += 1;
            }
            if let Some(dir) = &folder {
                save_sheet(
                    dir.join(format!("perch-{name}.png")),
                    sheet,
                    width as u32,
                    height as u32,
                );
            }
        }
        let mut top = usize::MAX;
        let mut pose = None;
        for a in 0..33 {
            for face in 0..8 {
                let sign = if a % 2 == 0 { 1. } else { -1. };
                let mut f = dock(a);
                f.face = face;
                f.live = [
                    sign * 5.6,
                    -4.3,
                    0.,
                    -15.,
                    7.,
                    0.,
                    -6.,
                    1.5,
                    0.81,
                    1.,
                    0.68,
                    0.49,
                ];
                let draw = e.frame(&f).unwrap();
                let pet = r.paint(&f, &draw, 99).unwrap();
                check_paws(&f, 99, &pet);
                let y = pet
                    .as_chunks::<{ 99 * 4 }>()
                    .0
                    .iter()
                    .position(|row| row.as_chunks::<4>().0.iter().any(|p| p[3] > 100))
                    .unwrap();
                if y < top {
                    top = y;
                    pose = Some((a, face))
                }
                total += 1;
            }
            let next = if a == 0 {
                1
            } else if a % 16 == 0 {
                a - 15
            } else {
                a + 1
            };
            for (clip, to) in [("peek", a), ("transition", next)] {
                let mut f = dock(a);
                f.to = to;
                f.clip = clip;
                for q in [0.01, 0.26, 0.5, 0.82, 0.99] {
                    f.progress = q;
                    let draw = e.frame(&f).unwrap();
                    assert!(!draw.xml.contains("NaN") && !draw.xml.contains("Infinity"));
                    let pet = r.paint(&f, &draw, 99).unwrap();
                    check_paws(&f, 99, &pet);
                    total += 1;
                }
            }
        }
        eprintln!("{total} perched frames, top at {top}/99 on {pose:?}");
    });
}

#[test]
#[ignore = "steady state 225% docked portrait, excluding warm-up, scheduling and display"]
fn perch_profile() {
    with_renderer(|e, r| {
        let time = Instant::now();
        let _ = window_pixels(99).unwrap();
        eprintln!("initial wooden window {:?}", time.elapsed());
        let mut times = Vec::new();
        let mut f = dock(0);
        for i in 0..330 {
            let t = i as f32 * 0.042;
            f.live = [
                t.sin() * 5.,
                t.cos() * 3.,
                t.cos().max(0.).powi(55),
                -3.,
                4.,
                0.,
                t.sin() * 2.,
                0.,
                t.sin(),
                t.cos(),
                0.5,
                1.,
            ];
            let start = Instant::now();
            let drawing = e.frame(&f).unwrap();
            let pixels = r.paint(&f, &drawing, 99).unwrap();
            std::hint::black_box(pixels);
            if i >= 30 {
                times.push(start.elapsed().as_micros())
            }
        }
        times.sort_unstable();
        eprintln!(
            "300 frames, median {} us, p95 {} us, worst {} us",
            times[149], times[284], times[299]
        );
    });
}
