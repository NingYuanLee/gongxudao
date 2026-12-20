//! 从实装绘制路径导出静态分层和角色表，仅在显式运行导出测试时写入临时目录。
use super::*;
use crate::pet::animation::Animation;
use std::{cell::Cell, path::Path};

const SIZE: usize = 448;
const LAYERS: [&str; 5] = ["tail", "body", "ear-left", "ear-right", "face"];
thread_local! {
    // Draw order for an untucked character: tail, torso, two ears, face.
    static FILTER: Cell<Option<(u8, usize)>> = const { Cell::new(None) };
}
pub(super) fn skip_draw() -> bool {
    FILTER.with(|filter| match filter.get() {
        None => false,
        Some((mask, index)) => {
            filter.set(Some((mask, index + 1)));
            mask & (1 << index) == 0
        }
    })
}

fn frame(art: &mut BodyArt, pose: RigPose, mood: usize, mask: u8, size: usize) -> Vec<u8> {
    let mut pixels = vec![0; size * size * 4];
    FILTER.set(Some((mask, 0)));
    // Extra margin retains the muzzle and tail tip at the extremes.
    art.paint_view(
        &mut pixels,
        size,
        mood,
        pose,
        Some((-16., -16., 224.)),
        false,
        false,
    );
    assert_eq!(FILTER.take(), Some((mask, LAYERS.len())));
    for p in pixels.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        let a = p[3] as u32;
        if let Some(alpha) = std::num::NonZeroU32::new(a) {
            for c in &mut p[..3] {
                *c = ((*c as u32 * 255 + a / 2) / alpha).min(255) as u8;
            }
        }
    }
    for (i, p) in pixels.as_chunks::<4>().0.iter().enumerate() {
        if p[3] > 0 {
            assert!(
                i % size > 0 && i % size < size - 1 && i / size > 0 && i / size < size - 1,
                "source touches canvas edge"
            );
        }
    }
    pixels
}

fn save(dir: &Path, name: &str, frames: &[Vec<u8>], cols: usize, size: usize) {
    assert_eq!(frames.len() % cols, 0);
    let mut atlas = vec![0; frames.len() * size * size * 4];
    for (id, frame) in frames.iter().enumerate() {
        assert_eq!(frame.len(), size * size * 4);
        for (y, row) in frame.chunks_exact(4 * size).enumerate() {
            let start = ((id / cols * size + y) * cols + id % cols) * size * 4;
            atlas[start..start + row.len()].copy_from_slice(row);
        }
    }
    let file = std::fs::File::create(dir.join(format!("{name}.png"))).unwrap();
    let mut encoder = png::Encoder::new(
        std::io::BufWriter::new(file),
        (cols * size) as u32,
        (frames.len() / cols * size) as u32,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&atlas)
        .unwrap();
}

fn region(id: usize) -> RigPose {
    if id == 0 {
        return RigPose::default();
    }
    let mut anim = Animation::default();
    let angle = ((id - 1) % 16) as f32 * STEP;
    let radius = if id <= 16 { 1.8 } else { 3.2 };
    let mut pose = RigPose::default();
    for _ in 0..180 {
        pose = anim.update(radius * angle.cos(), radius * angle.sin(), 1. / 60., 0);
    }
    let (zone, d) = anim.debug_region();
    assert_eq!(id, 1 + d.unwrap() + 16 * (zone as usize - 1));
    assert!(pose.head_transition.is_none() && pose.body_transition.is_none());
    RigPose {
        gaze: (angle.cos(), angle.sin()),
        ..still(pose)
    }
}
fn still(p: RigPose) -> RigPose {
    RigPose {
        blink: 0.,
        tail: 0.,
        ears: [0.; 2],
        whisker_breeze: 0.,
        tuft_twitch: 0.,
        nose_twitch: 0.,
        breath: 0.,
        scarf_breeze: 0.,
        ..p
    }
}

#[test]
#[ignore = "explicit static reference export"]
fn export_character_sheets() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/character-sheets");
    std::fs::create_dir_all(&dir).unwrap();
    let mut art = BodyArt::load().unwrap();
    let mut expressions = Vec::new();
    let mut faces = Vec::new();
    let mut directions = Vec::new();
    let mut stances = Vec::new();
    let mut breakdown = Vec::new();
    let mut layers: Vec<Vec<Vec<u8>>> = (0..5).map(|_| vec![]).collect();
    for id in 0usize..40 {
        let mood = id.saturating_sub(32);
        let pose = if id <= 32 {
            region(id)
        } else {
            let droop = match mood {
                3 => 0.15,
                6 | 7 => 0.31,
                _ => 0.,
            };
            RigPose {
                ears: [-droop, droop],
                ..Default::default()
            }
        };
        let full = frame(&mut art, pose, mood, 31, SIZE);
        save(
            &dir,
            &format!("{id:02}-full"),
            std::slice::from_ref(&full),
            1,
            SIZE,
        );
        if id == 0 {
            save(&dir, "mergedimage", std::slice::from_ref(&full), 1, SIZE);
            save(
                &dir,
                "thumbnail",
                &[frame(&mut art, pose, mood, 31, 192)],
                1,
                192,
            );
        }
        for (l, name) in LAYERS.iter().enumerate() {
            let pixels = frame(&mut art, pose, mood, 1 << l, SIZE);
            assert!(
                pixels.as_chunks::<4>().0.iter().any(|p| p[3] > 128),
                "{id}: {name}"
            );
            save(
                &dir,
                &format!("{id:02}-{name}"),
                std::slice::from_ref(&pixels),
                1,
                SIZE,
            );
            if id < 33 {
                layers[l].push(pixels);
            }
        }
        if id == 0 || id > 32 {
            expressions.push(full.clone());
            faces.push(frame(&mut art, pose, mood, 28, SIZE));
        }
        if (1..=16).contains(&id) {
            directions.push(frame(&mut art, pose, mood, 28, SIZE));
        }
        if id <= 32 {
            stances.push(full);
        }
    }
    for id in [0, 1, 17, 3] {
        breakdown.push(stances[id].clone());
        for layer in &layers {
            breakdown.push(layer[id].clone());
        }
    }
    save(&dir, "expressions", &expressions, 4, SIZE);
    save(&dir, "faces", &faces, 4, SIZE);
    save(&dir, "heads", &directions, 4, SIZE);
    save(&dir, "layers", &breakdown, 6, SIZE);
    for (idx, name) in LAYERS.iter().enumerate() {
        save(&dir, &format!("regions-{name}"), &layers[idx], 11, SIZE);
    }
    let mut details = Vec::new();
    for channel in 0..10 {
        for v in [-1., -0.5, 0., 0.5, 1.] {
            let mut pose = RigPose::default();
            let mask = match channel {
                0 => {
                    pose.ears[0] = v * 0.30;
                    4
                }
                1 => {
                    pose.ears[1] = v * 0.30;
                    8
                }
                2 => {
                    pose.tail = v * 0.26;
                    1
                }
                3 => {
                    pose.gaze = (v, 0.);
                    16
                }
                4 => {
                    pose.gaze = (0., v);
                    16
                }
                5 => {
                    pose.blink = (v + 1.) / 2.;
                    16
                }
                6 => {
                    pose.tuft_twitch = v * 0.14;
                    16
                }
                7 => {
                    pose.whisker_breeze = v * 0.42;
                    16
                }
                8 => {
                    pose.nose_twitch = v * 0.055;
                    16
                }
                _ => {
                    pose.breath = v;
                    2
                }
            };
            details.push(frame(&mut art, pose, 0, mask, SIZE));
        }
    }
    for v in [-1., -0.5, 0., 0.5, 1.] {
        details.push(frame(
            &mut art,
            RigPose {
                scarf_breeze: v * 0.55,
                ..Default::default()
            },
            0,
            2,
            SIZE,
        ));
    }
    save(&dir, "controls", &details, 5, SIZE);
}
