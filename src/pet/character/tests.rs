//! Desktop playback checks use the embedded production resources and real motion code.
use super::{engine, Frame};
use std::time::Instant;

mod alarm;
mod climb;
mod cuju;
mod follow;
mod memory;
mod perch;
mod showcase;
mod travel;

#[test]
fn character_script_smoke() {
    let s = Instant::now();
    let data = engine::sections().unwrap();
    let e = engine::Engine::new(data[0]).unwrap();
    let bank = engine::decode(data[1]).unwrap();
    let doc = roxmltree::Document::parse(&bank).unwrap();
    let mut renderer = super::render::Renderer::new(&doc, &data[2..]);
    eprintln!("startup {:?}", s.elapsed());
    for (mode, a, b, clip) in [
        (0, 0, 0, "stand"),
        (0, 0, 1, "transition"),
        (0, 1, 17, "transition"),
        (0, 2, 3, "transition"),
        (0, 21, 21, "stand"),
        (1, 0, 0, "announce"),
        (2, 0, 3, "transition"),
        (3, 4, 4, "skip"),
        (4, 31, 31, "cycleA"),
        (4, 0, 1, "transition"),
        (4, -1, 4, "transition"),
        (4, 4, -1, "transition"),
        (0, 1, 0, "transition"),
    ] {
        let mut f = Frame::new(mode, a, b, clip);
        let start = Instant::now();
        if mode == 0 && a == 1 && b == 0 {
            f.face = 5;
            f.tucked = true;
        }
        f.progress = 0.5;
        let body = e.frame(&f).unwrap();
        let assembly = start.elapsed();
        let pixels = renderer.paint(&f, &body, 162).unwrap();
        let warm = start.elapsed();
        if let Some(dir) = std::env::var_os("GONGXUDAO_ART_CHECK") {
            save(
                std::path::Path::new(&dir).join(format!("native_{mode}_{a}_{b}.png")),
                pixels,
                f.surface_side(162),
            );
        }
        assert!(body.xml.len() > 120, "empty {f:?}");
        let mut last = 0;
        let mut js = std::time::Duration::ZERO;
        let mut paint = std::time::Duration::ZERO;
        for i in 1..13 {
            f.progress = 0.20 + i as f32 * 0.044;
            let time = Instant::now();
            let xml = e.frame(&f).unwrap();
            js += time.elapsed();
            last = xml.xml.len();
            assert!(
                !xml.xml.contains("NaN") && !xml.xml.contains("Infinity"),
                "invalid {f:?}"
            );
            let draw = Instant::now();
            renderer.paint(&f, &xml, 162).unwrap();
            paint += draw.elapsed();
        }
        eprintln!(
            "{mode} {a}->{b} {clip} setup {assembly:?}/{:?}, 162px js {:?}, raster {:?}, {last}",
            warm - assembly,
            js / 12,
            paint / 12
        );
    }
}
fn save(path: std::path::PathBuf, pixels: Vec<u8>, side: u32) {
    save_sheet(path, pixels, side, side)
}

fn save_sheet(path: std::path::PathBuf, mut pixels: Vec<u8>, width: u32, height: u32) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        let a = pixel[3];
        if a == 0 {
            continue;
        }
        for v in &mut pixel[..3] {
            *v = (u32::from(*v) * 255 / u32::from(a)).min(255) as u8
        }
    }
    let mut png = png::Encoder::new(std::fs::File::create(path).unwrap(), width, height);
    png.set_color(png::ColorType::Rgba);
    png.write_header()
        .unwrap()
        .write_image_data(&pixels)
        .unwrap();
}

#[test]
#[ignore = "render all embedded poses and clips, optionally exporting contact sheets"]
fn character_all_sheets() {
    let data = engine::sections().unwrap();
    let e = engine::Engine::new(data[0]).unwrap();
    let bank = engine::decode(data[1]).unwrap();
    let doc = roxmltree::Document::parse(&bank).unwrap();
    let mut render = super::render::Renderer::new(&doc, &data[2..]);
    let mut count = 0;
    for key in ["follow", "tucked", "actions", "enter", "change"] {
        let mut frames = Vec::new();
        match key {
            "follow" | "tucked" => {
                for i in 0..33 {
                    let mut f = Frame::new(0, i, i, "stand");
                    f.tucked = key == "tucked";
                    frames.push(f);
                }
            }
            "actions" | "enter" => {
                for &c in super::choices() {
                    let mut p = super::Playback::default();
                    let mut f = p.advance(0., 0, Some(c), false);
                    if key == "actions" {
                        for _ in 0..196 {
                            if f.from == f.to {
                                break;
                            }
                            f = p.advance(0.012, 0, Some(c), false);
                        }
                    } else if f.from == f.to {
                        continue;
                    }
                    frames.push(f);
                }
            }
            _ => {
                for i in 0..33 {
                    frames.push(Frame::new(
                        0,
                        i,
                        if i == 0 {
                            1
                        } else if i % 16 == 0 {
                            i - 15
                        } else {
                            i + 1
                        },
                        "transition",
                    ));
                }
            }
        }
        let grid = if frames.len() <= 36 { 6 } else { 10 };
        let side = if key == "tucked" { 88usize } else { 120usize };
        let edge = grid * side;
        let mut samples = vec![0; edge * edge * 4];
        let mut touch = Vec::new();
        for (n, f) in frames.iter_mut().enumerate() {
            let mut marked = false;
            for &phase in &[0.03, 0.233, 0.51, 0.817, 0.991] {
                f.progress = phase;
                let xml = e.frame(f).unwrap_or_else(|e| panic!("{n} {f:?} {e}"));
                assert!(
                    !xml.xml.contains("NaN") && !xml.xml.contains("Infinity"),
                    "{f:?}"
                );
                // Contact sheets intentionally fit each padded tile into the same cell.
                let core = (1..=side as u32)
                    .rev()
                    .find(|&k| f.surface_side(k) <= side as u32)
                    .unwrap();
                let pixels = render.paint(f, &xml, core).unwrap();
                let cell = side;
                let side = f.surface_side(core) as usize;
                count += 1;
                let alpha = |x: usize, y: usize| pixels[(y * side + x) * 4 + 3];
                if !marked
                    && (0..side).any(|k| {
                        [
                            alpha(k, 0),
                            alpha(k, side - 1),
                            alpha(0, k),
                            alpha(side - 1, k),
                        ]
                        .iter()
                        .any(|v| *v > 75)
                    })
                {
                    marked = true;
                    touch.push((n, f.clip, phase));
                }
                let solid = pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|s| s[3] > 160)
                    .count();
                assert!(solid > side * side / 35, "empty {solid} {n} {f:?}");
                if phase == 0.51 {
                    for (y, row) in pixels.chunks_exact(side * 4).enumerate() {
                        let pad = (cell - side) / 2;
                        let i = ((n / grid * cell + y + pad) * edge + n % grid * cell + pad) * 4;
                        samples[i..i + side * 4].copy_from_slice(row);
                    }
                }
                if key == "tucked" || key == "follow" {
                    f.live[2] = 0.1;
                }
            }
        }
        assert!(touch.is_empty(), "{key} clipped: {touch:?}");
        eprintln!("{key} {count} frames");
        if let Some(dir) = std::env::var_os("GONGXUDAO_ART_CHECK") {
            save(
                std::path::Path::new(&dir).join(format!("native_contact_{key}.png")),
                samples,
                edge as u32,
            );
        }
    }
}

#[test]
#[ignore = "sweep all scene, feeling and expression changes through one running motion engine"]
fn character_all_routes() {
    let data = engine::sections().unwrap();
    let e = engine::Engine::new(data[0]).unwrap();
    let bank = engine::decode(data[1]).unwrap();
    let doc = roxmltree::Document::parse(&bank).unwrap();
    let mut render = super::render::Renderer::new(&doc, &data[2..]);
    let mut checked = 0;
    let mut run = |mut f: Frame| {
        f.progress = 0.38;
        let xml = e
            .frame(&f)
            .unwrap_or_else(|e| panic!("before frame {checked} {f:?} {e}"));
        assert!(
            !xml.xml.contains("NaN") && !xml.xml.contains("Infinity"),
            "frame {checked} {f:?}"
        );
        let pixels = render
            .paint(&f, &xml, 72)
            .unwrap_or_else(|e| panic!("bad frame {checked} {f:?} {e}"));
        assert!(
            pixels
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] > 180)
                .count()
                > 112,
            "empty {checked} {f:?}"
        );
        checked += 1;
        if checked % 128 == 0 {
            eprintln!("checked {checked} / {} KiB", e.memory() / 1024);
        }
    };
    for a in 0..33 {
        for &tucked in &[true, false] {
            for b in [0, 1 + a % 16, if a < 17 { a + 16 } else { a - 16 }] {
                if a == b {
                    continue;
                }
                let mut p = super::Playback::default();
                p.advance(5., a, None, false);
                let mut f = p.advance(0.01, b, None, false);
                f.tucked = tucked;
                f.face = a % 8;
                run(f);
            }
            let mut f = Frame::new(0, a, a, "peek");
            f.tucked = tucked;
            run(f);
        }
    }
    for &clip in super::choices().iter().filter(|c| c.mode == 4) {
        let mut f = Frame::new(4, clip.pose, clip.pose, clip.key);
        f.face = clip.pose % 8;
        run(f);
    }
    for face in 0..8 {
        let mut f = Frame::new(1, 0, 0, "announce");
        f.face = face;
        run(f);
    }
    for (mode, n) in [(2, 8), (3, 8), (4, 32)] {
        for a in 0..n {
            for b in 0..n {
                if a != b {
                    run(Frame::new(mode, a, b, "transition"))
                }
            }
        }
    }
    eprintln!("validated {checked} changes");
}

#[test]
fn docked_paws_grip_both_sides_of_the_island_at_standard_dpis() {
    for dpi in [96, 120, 144, 168, 192, 216, 240, 288] {
        let side = (44 * dpi + 48) / 96;
        let edge = (32 * dpi + 48) / 96 + (6 * dpi + 48) / 96;
        let pixels = super::tucked_front(side);
        let alpha = |x: usize, y: usize| pixels[(y * side + x) * 4 + 3];
        for k in 0..side {
            assert_eq!(
                [
                    alpha(k, 0),
                    alpha(k, side - 1),
                    alpha(0, k),
                    alpha(side - 1, k)
                ],
                [0; 4],
                "border at {dpi}"
            );
        }
        for x in [0, side / 2] {
            assert!(
                (edge..side).any(|y| (x..x + side / 2).any(|i| alpha(i, y) > 80)),
                "paw at {dpi}, x={x}"
            );
        }
    }
}
