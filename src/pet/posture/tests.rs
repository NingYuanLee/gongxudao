//! posture 模块的单元测试。
use super::*;
#[test]
#[ignore = "writes the actual rig and megaphone assembly for visual review"]
fn notification_pose_preview() {
    let mut art = BodyArt::load().unwrap();
    let mut pixels = vec![0; 384 * 384 * 4];
    art.paint(&mut pixels, 384, 4, RigPose::default());
    art.paint_megaphone(&mut pixels, 384, 1., 0.);
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let a = u32::from(pixel[3]);
        pixel.swap(0, 2);
        if let Some(a) = std::num::NonZeroU32::new(a) {
            for channel in &mut pixel[..3] {
                *channel = (u32::from(*channel) * 255 / a).min(255) as u8;
            }
        }
    }
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("dist/design/notification-pose.png");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut encoder = png::Encoder::new(std::fs::File::create(&path).unwrap(), 384, 384);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&pixels)
        .unwrap();
    eprintln!("{}", path.display());
}
use crate::pet::animation::{Animation, Turn};

use std::{
    collections::HashSet,
    hash::{DefaultHasher, Hasher},
};

#[test]
fn center_head_transition_preserves_endpoint_proportions() {
    let art = BodyArt::load().unwrap();
    let aspect = |b: Bounds| b.h / b.w;
    let frontal = aspect(art.faces[16].bounds);
    for direction in 9..=15 {
        let target = aspect(art.faces[direction].bounds);
        let mut previous = frontal;
        for frame in 0..BETWEEN {
            let id = (direction - 9) * BETWEEN + frame;
            let bounds = Bounds::measure(&unpack_turn(&art.center_faces, id, 4));
            let current = aspect(bounds);
            assert!((current - previous).abs() < 0.055,
                "direction {direction} frame {frame}: head aspect jumped from {previous} to {current}");
            previous = current;
        }
        assert!((previous - target).abs() < 0.055,
            "direction {direction}: final transition aspect {previous} differs from target {target}");
    }
}

#[test]
fn center_to_half_side_keeps_opposite_toe_at_front_contact() {
    let art = BodyArt::load().unwrap();
    // The center pose's left paw toe is x=79 in its normalized 192-unit
    // body. The mirrored right toe is the reference for the left turn.
    let expected_left = (79. / 192. - 0.5) * 74.;
    let expected_right = (117. / 192. - 0.5) * 74.;
    for left in [false, true] {
        for frame in 0..BETWEEN {
            let edge = if left { 2 } else { 0 };
            let pixels = unpack_turn(&art.side_bodies, edge * BETWEEN + frame, 4);
            let xs = if left { 53..95 } else { 3..46 };
            let mut bottom = 0usize;
            for y in 70..97 {
                for x in xs.clone() {
                    if pixels[(y * TILE + x) * 4 + 3] > 60 {
                        bottom = bottom.max(y);
                    }
                }
            }
            assert!(
                bottom >= 92,
                "toe lifted off ground: edge {edge}, frame {frame}"
            );
            let mut toe = if left { usize::MAX } else { 0 };
            for y in bottom.saturating_sub(2)..=bottom {
                for x in xs.clone() {
                    if pixels[(y * TILE + x) * 4 + 3] > 60 {
                        toe = if left { toe.min(x) } else { toe.max(x) };
                    }
                }
            }
            assert_ne!(toe, usize::MAX);
            let t = (frame + 1) as f32 / (BETWEEN + 1) as f32;
            let width = mix(74., 78., t);
            let world = ((toe as f32 - 3.) / 92. - 0.5) * width;
            let desired = if left { expected_right } else { expected_left };
            assert!(
                (world - desired).abs() < 1.8,
                "toe shifted: edge {edge}, frame {frame}, {world} vs {desired}"
            );
        }
    }
}

#[test]
fn side_lean_does_not_move_lower_legs_or_paws() {
    let art = BodyArt::load().unwrap();
    for left in [false, true] {
        let id = 6 * BETWEEN + usize::from(left);
        let sprite = Sprite {
            pixels: unpack_turn(&art.side_bodies, id, 4),
            bounds: Bounds {
                x: 3.,
                y: 3.,
                w: 92.,
                h: 92.,
            },
        };
        let placement = Placement::new((96., 178.), (0.5, 0.98), 78., 78., 0.);
        let mut neutral = vec![0; TILE * TILE * 4];
        let mut tilted = vec![0; TILE * TILE * 4];
        Canvas {
            output: &mut neutral,
            size: TILE,
            opacity: 1.,
            origin: (0., 0.),
            scale: 1.,
        }
        .draw(
            &sprite.pixels,
            sprite.bounds,
            placement,
            BreathingDetail::Torso {
                breath: 0.,
                scarf: 0.,
                lean: 0.,
            },
        );
        Canvas {
            output: &mut tilted,
            size: TILE,
            opacity: 1.,
            origin: (0., 0.),
            scale: 1.,
        }
        .draw(
            &sprite.pixels,
            sprite.bounds,
            placement,
            BreathingDetail::Torso {
                breath: 0.,
                scarf: 0.,
                lean: if left { -0.045 } else { 0.045 },
            },
        );
        assert_eq!(
            &neutral[165 * TILE * 4..],
            &tilted[165 * TILE * 4..],
            "the lower legs or paws moved when leaning"
        );
        assert_ne!(
            &neutral[..150 * TILE * 4],
            &tilted[..150 * TILE * 4],
            "the upper torso did not lean"
        );
    }
}

#[test]
fn visible_rear_toes_stay_at_standing_contacts_while_grounding() {
    let art = BodyArt::load().unwrap();
    let atlas = &art.grounded_bodies;
    let side = (atlas.cell() + 2).max(192);
    let k = atlas.cell() / 96;
    for (edge, left) in [(1, false), (4, true)] {
        for frame in 0..BETWEEN {
            let pixels = unpack_turn(atlas, edge * BETWEEN + frame, 4);
            let xs = if left { 50 * k..65 * k } else { 33 * k..48 * k };
            let mut bottom = 0;
            for y in 78 * k..95 * k {
                for x in xs.clone() {
                    if pixels[(y * side + x) * 4 + 3] > 60 {
                        bottom = bottom.max(y);
                    }
                }
            }
            assert!(
                (89 * k..=91 * k).contains(&bottom),
                "rear toe moved vertically: edge {edge}, frame {frame}, y {bottom}"
            );
            let mut toe = if left { usize::MAX } else { 0 };
            for y in bottom.saturating_sub(2 * k)..=bottom {
                for x in xs.clone() {
                    if pixels[(y * side + x) * 4 + 3] > 60 {
                        toe = if left { toe.min(x) } else { toe.max(x) };
                    }
                }
            }
            let allowed = if left {
                51 * k..=53 * k
            } else {
                45 * k..=47 * k
            };
            assert!(
                allowed.contains(&toe),
                "rear toe moved sideways: edge {edge}, frame {frame}, x {toe}"
            );
        }
    }
}

#[test]
fn grounded_head_proximity_is_gradual_and_stays_consistent_between_grounded_poses() {
    use crate::pet::animation::GroundPose;
    assert_eq!(ground_head_proximity(None), 0.);
    for edge in [0, 1, 4] {
        let mut previous = 0.;
        for frame in 0..=30 {
            let p = ground_head_proximity(Some(GroundPose {
                edge,
                progress: frame as f32 / 30.,
            }));
            assert!(p >= previous && p - previous < 0.06);
            previous = p;
        }
        assert_eq!(previous, 1.);
    }
    for edge in [2, 3, 5, 6, 7] {
        assert_eq!(
            ground_head_proximity(Some(GroundPose {
                edge,
                progress: 0.5
            })),
            1.
        );
    }
}

#[test]
fn grounded_side_arcs_use_all_thirty_new_frames_and_keep_endpoints() {
    use crate::pet::animation::GroundPose;
    for (edge, base, start) in [(2, 8 * BETWEEN + 4, 0.), (3, 9 * BETWEEN + 4, 0.5)] {
        for i in 1..=BETWEEN {
            let progress = start + 0.5 * i as f32 / (BETWEEN + 1) as f32;
            assert_eq!(
                ground_body_index(GroundPose { edge, progress }),
                base + i - 1
            );
        }
    }
    assert_eq!(
        ground_body_index(GroundPose {
            edge: 2,
            progress: 0.5
        }),
        2 * BETWEEN + 15
    );
    assert_eq!(
        ground_body_index(GroundPose {
            edge: 3,
            progress: 0.5
        }),
        3 * BETWEEN + 15
    );
    let art = BodyArt::load().unwrap();
    for (base, first, last) in [
        (8 * BETWEEN + 4, 5 * BETWEEN, 2 * BETWEEN + 15),
        (9 * BETWEEN + 4, 3 * BETWEEN + 15, 5 * BETWEEN + 2),
    ] {
        assert_eq!(
            unpack_turn(&art.grounded_bodies, base, 4),
            unpack_turn(&art.grounded_bodies, first, 4),
            "first turn frame differs from held pose"
        );
        assert_eq!(
            unpack_turn(&art.grounded_bodies, base + BETWEEN - 1, 4),
            unpack_turn(&art.grounded_bodies, last, 4),
            "last turn frame differs from held pose"
        );
    }
}

#[test]
fn lowering_finishes_with_the_held_limbs_and_decelerates_before_arrival() {
    let art = BodyArt::load().unwrap();
    let k = art.grounded_bodies.cell() / 96;
    for (base, end) in [
        (BETWEEN, 5 * BETWEEN),
        (4 * BETWEEN, 5 * BETWEEN + 2),
        (10 * BETWEEN + 4, 5 * BETWEEN),
        (11 * BETWEEN + 4, 5 * BETWEEN + 2),
    ] {
        let before = unpack_turn(&art.grounded_bodies, base + BETWEEN - 2, 4);
        let last = unpack_turn(&art.grounded_bodies, base + BETWEEN - 1, 4);
        let held = unpack_turn(&art.grounded_bodies, end, 4);
        assert_eq!(
            last, held,
            "lowering strip {base} still contains old limbs at arrival"
        );
        let difference: u32 = before
            .iter()
            .zip(&last)
            .map(|(a, b)| a.abs_diff(*b) as u32)
            .sum();
        assert!(
            difference < 100 * 255 * (k * k) as u32,
            "strip {base} jumps into its final leg shape: {difference}"
        );
    }
}

#[test]
fn outer_upper_standing_arcs_have_thirty_frames_and_do_not_enlarge_head() {
    use crate::pet::animation::GroundPose;
    for (edge, base) in [(14, 12 * BETWEEN + 4), (15, 13 * BETWEEN + 4)] {
        for i in 1..=BETWEEN {
            let pose = GroundPose {
                edge,
                progress: i as f32 / (BETWEEN + 1) as f32,
            };
            assert_eq!(ground_body_index(pose), base + i - 1);
            assert_eq!(ground_head_proximity(Some(pose)), 0.);
        }
    }
}

#[test]
fn always_exposed_support_paw_texels_stay_fixed_between_standing_and_grounded() {
    let art = BodyArt::load().unwrap();
    // Only the always-exposed toe core must match. The hidden part should
    // be REVEALED by the moving near leg, not erased to freeze visibility.
    // examples/check_rear_leg_rig.py checks the complete fixed layer and
    // the synchronized occlusion independently of these composited cels.
    let atlas = &art.grounded_bodies;
    let side = (atlas.cell() + 2).max(192);
    let k = atlas.cell() / 96;
    for (base, stand, end, x) in [
        (10 * BETWEEN + 4, 14 * BETWEEN + 4, 5 * BETWEEN, 55..61),
        (11 * BETWEEN + 4, 14 * BETWEEN + 5, 5 * BETWEEN + 2, 37..43),
    ] {
        let x = x.start * k..x.end * k;
        let reference = unpack_turn(atlas, stand, 4);
        for index in (base..base + BETWEEN).chain(std::iter::once(end)) {
            let pixels = unpack_turn(atlas, index, 4);
            for y in 86 * k..91 * k {
                let row = (y * side + x.start) * 4..(y * side + x.end) * 4;
                assert_eq!(
                    &pixels[row.clone()],
                    &reference[row],
                    "support foot changed at tile {index}, row {y}"
                );
            }
        }
    }
}

#[test]
fn side_standing_and_grounding_render_the_same_planted_paw() {
    use crate::pet::animation::GroundPose;
    let mut art = BodyArt::load().unwrap();
    for (left, edge, end, xs) in [(false, 12, 5, 108..118), (true, 13, 7, 74..84)] {
        let reference = render(
            &mut art,
            RigPose {
                down_stance: Some(2.),
                down_turn: Some(if left { -4. } else { 4. }),
                ..Default::default()
            },
            0,
            192,
        );
        for ground in (1..=BETWEEN)
            .map(|frame| GroundPose {
                edge,
                progress: frame as f32 / (BETWEEN + 1) as f32,
            })
            .chain(std::iter::once(GroundPose {
                edge: end,
                progress: 0.,
            }))
        {
            let pixels = render(
                &mut art,
                RigPose {
                    ground_pose: Some(ground),
                    ..Default::default()
                },
                0,
                192,
            );
            let mut checked = 0;
            for y in 172..178 {
                for x in xs.clone() {
                    let i = (y * 192 + x) * 4;
                    if reference[i + 3] > 250 {
                        // Source ink is ~98% opaque. The moving leg behind
                        // it may contribute at most the remaining alpha;
                        // the atlas test above checks the foot itself exactly.
                        let background = 255 - reference[i + 3];
                        assert!(pixels[i..i+4].iter().zip(&reference[i..i+4])
                            .all(|(a,b)| a.abs_diff(*b)<=background),
                            "render moved/scaled the support paw: edge {edge}, progress {}, ({x},{y})",ground.progress);
                        checked += 1;
                    }
                }
            }
            assert!(checked > 20);
        }
    }
}

#[test]
fn upper_side_steps_hold_each_support_paw_until_weight_transfer() {
    let art = BodyArt::load().unwrap();
    let atlas = &art.grounded_bodies;
    let side = (atlas.cell() + 2).max(192);
    let k = atlas.cell() / 96;
    for (base, near_x, far_x) in [
        (12 * BETWEEN + 4, 49..53, 37..45),
        (13 * BETWEEN + 4, 45..49, 53..61),
    ] {
        let near_x = near_x.start * k..near_x.end * k;
        let far_x = far_x.start * k..far_x.end * k;
        for (frames, xs) in [(0..15, near_x), (15..BETWEEN, far_x)] {
            let reference = unpack_turn(atlas, base + frames.start, 4);
            for frame in frames {
                let pixels = unpack_turn(atlas, base + frame, 4);
                for y in 87 * k..90 * k {
                    let row = (y * side + xs.start) * 4..(y * side + xs.end) * 4;
                    assert_eq!(
                        &pixels[row.clone()],
                        &reference[row],
                        "step support paw changed at tile {}, row {y}",
                        base + frame
                    );
                }
            }
        }
    }
}

#[test]
fn outer_near_hind_paw_remains_visible_through_the_backward_swing() {
    let art = BodyArt::load().unwrap();
    let atlas = &art.grounded_bodies;
    let side = (atlas.cell() + 2).max(192);
    let k = atlas.cell() / 96;
    // The gap can contain the newly revealed far paw. Check the moving
    // near paw itself instead of wrongly requiring that gap to be empty.
    for (base, xs) in [(10 * BETWEEN + 4, 31..47), (11 * BETWEEN + 4, 51..67)] {
        let xs = xs.start * k..xs.end * k;
        for frame in 8..23 {
            let pixels = unpack_turn(atlas, base + frame, 4);
            let mut paw_pixels = 0;
            for y in 83 * k..91 * k {
                for x in xs.clone() {
                    let i = (y * side + x) * 4;
                    if pixels[i + 3] > 180 && pixels[i..i + 3].iter().all(|&c| c > 140) {
                        paw_pixels += 1;
                    }
                }
            }
            assert!(
                paw_pixels >= 5,
                "near paw disappeared during lift: tile {}, area {paw_pixels}",
                base + frame
            );
        }
    }
}

#[test]
fn grounded_neck_reaches_forward_and_down_without_jumps() {
    use crate::pet::animation::GroundPose;
    for (edge, sign) in [(1, 1.), (4, -1.), (12, 1.), (13, -1.)] {
        let start = ground_attachment(GroundPose { edge, progress: 0. });
        let mut previous = start;
        for i in 1..=100 {
            let current = ground_attachment(GroundPose {
                edge,
                progress: i as f32 / 100.,
            });
            assert!((current.0 - previous.0) * sign >= -0.001);
            assert!(current.1 >= previous.1 - 0.001);
            assert!((current.0 - previous.0).abs() < 0.5 && (current.1 - previous.1).abs() < 0.4);
            previous = current;
        }
        assert!((previous.0 - start.0) * sign > if edge < 12 { 25. } else { 15. });
        assert!(previous.1 - start.1 > 20.);
    }
}
fn render(art: &mut BodyArt, pose: RigPose, mood: usize, size: usize) -> Vec<u8> {
    let mut pixels = vec![0; size * size * 4];
    art.paint(&mut pixels, size, mood, pose);
    pixels
}
#[test]
#[ignore = "local release renderer timing"]
fn render_timing() {
    let mut art = BodyArt::load().unwrap();
    for size in [86, 135, 194, 256] {
        let mut pixels = vec![0; size * size * 4];
        for turning in [false, true] {
            let mut samples = Vec::new();
            for i in 0..1920 {
                let edge = (i / 30) % 16;
                let change = turning.then_some(crate::pet::animation::Transition {
                    from: edge,
                    progress: ((i % 30) + 1) as f32 / 31.,
                });
                let pose = RigPose {
                    body_transition: change,
                    head_transition: change,
                    breath: (i as f32 * 0.1).sin(),
                    gaze: ((i as f32 * 0.08).sin(), 0.),
                    ..Default::default()
                };
                let start = std::time::Instant::now();
                art.paint(&mut pixels, size, 0, pose);
                samples.push(start.elapsed().as_micros());
            }
            samples.sort_unstable();
            println!(
                "size={size} turning={turning} p50={}us p95={}us",
                samples[960], samples[1824]
            );
        }
    }
}

#[test]
fn independent_channels_change_separate_parts() {
    let mut art = BodyArt::load().unwrap();
    let base = RigPose::default();
    let first = render(&mut art, base, 0, 192);
    for pose in [
        RigPose {
            gaze: (1., 0.),
            ..base
        },
        RigPose {
            head: Turn {
                direction: Some(8),
                offset: 0.,
            },
            ..base
        },
        RigPose {
            body: Turn {
                direction: Some(2),
                offset: 0.,
            },
            ..base
        },
        RigPose {
            ears: [0.34, 0.],
            ..base
        },
        RigPose {
            ears: [0., -0.34],
            ..base
        },
        RigPose { tail: 0.38, ..base },
    ] {
        let next = render(&mut art, pose, 0, 192);
        assert!(first != next);
        if pose.body.direction == base.body.direction {
            let feet = |bytes: &[u8]| {
                bytes
                    .as_chunks::<{ 192 * 4 }>()
                    .0
                    .iter()
                    .skip(170)
                    .flat_map(|row| row[83 * 4..108 * 4].iter().copied())
                    .collect::<Vec<_>>()
            };
            assert!(feet(&first) == feet(&next));
        }
    }
    let mut hashes = HashSet::new();
    for i in 0..16 {
        let turn = Turn {
            direction: Some(i),
            offset: 0.,
        };
        for mood in 0..8 {
            let pixels = render(
                &mut art,
                RigPose {
                    head: turn,
                    body: turn,
                    ..base
                },
                mood,
                86,
            );
            assert!(
                pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|p| p[3] > 180)
                    .count()
                    > 900
            );
            let mut hash = DefaultHasher::new();
            hash.write(&pixels);
            assert!(hashes.insert(hash.finish()), "pose {i} mood {mood}");
        }
    }
    for mood in 0..8 {
        assert!(render(&mut art, base, mood, 60)
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[3] > 200));
    }
}
#[test]
fn all_adjacent_head_frames_and_crouches_are_drawable() {
    let mut art = BodyArt::load().unwrap();
    for edge in 0..16 {
        for mood in 0..8 {
            for progress in [0., 0.5, 1.] {
                let pose = RigPose {
                    head: Turn {
                        direction: Some(edge),
                        offset: 0.,
                    },
                    head_transition: Some(crate::pet::animation::Transition {
                        from: edge,
                        progress,
                    }),
                    body: Turn {
                        direction: Some(edge),
                        offset: 0.,
                    },
                    gaze: (0.4, -0.5),
                    ..Default::default()
                };
                let pixels = render(&mut art, pose, mood, 60);
                assert!(
                    pixels
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .filter(|pixel| pixel[3] > 180)
                        .count()
                        > 350
                );
            }
        }
    }
    for edge in 0..16 {
        for progress in [0., 0.25, 0.5, 0.75, 1.] {
            let pose = RigPose {
                body: Turn {
                    direction: Some(edge),
                    offset: 0.,
                },
                body_transition: Some(crate::pet::animation::Transition {
                    from: edge,
                    progress,
                }),
                ..Default::default()
            };
            let pixels = render(&mut art, pose, 0, 86);
            assert!(
                pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|pixel| pixel[3] > 180)
                    .count()
                    > 700
            );
        }
    }
}

#[test]
fn upper_neighbour_turns_keep_the_rear_paws_planted() {
    let art = BodyArt::load().unwrap();
    for edge in [11, 12] {
        let first = unpack_turn(&art.turn_bodies, edge * BETWEEN, 4);
        for step in 1..BETWEEN {
            let current = unpack_turn(&art.turn_bodies, edge * BETWEEN + step, 4);
            let bottom = 70 * TILE * 4..TILE * TILE * 4;
            assert_eq!(
                &current[bottom.clone()],
                &first[bottom.clone()],
                "direction edge {edge}, frame {step} moved the planted feet"
            );
        }
    }
}

#[test]
fn downward_crouch_has_distinct_left_center_and_right_poses() {
    let mut art = BodyArt::load().unwrap();
    let mut poses = Vec::new();
    for stance in [0., 1., 2.] {
        for yaw in [-1., 0., 1.] {
            poses.push(render(
                &mut art,
                RigPose {
                    down_stance: Some(stance),
                    down_turn: Some(yaw),
                    ..Default::default()
                },
                0,
                96,
            ));
        }
    }
    for base in [0, 3, 6] {
        assert_ne!(poses[base], poses[base + 1]);
        assert_ne!(poses[base + 1], poses[base + 2]);
    }
    for yaw in 0..3 {
        assert_ne!(poses[yaw], poses[3 + yaw]);
        assert_ne!(poses[3 + yaw], poses[6 + yaw]);
    }
}

#[test]
fn preview_upward_turn() {
    let Some(path) = std::env::var_os("GONGXUDAO_UP_PREVIEW") else {
        return;
    };
    let mut art = BodyArt::load().unwrap();
    let mut enc = png::Encoder::new(std::fs::File::create(path).unwrap(), 192, 192);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_animated(48, 0).unwrap();
    enc.set_frame_delay(1, 24).unwrap();
    let mut out = enc.write_header().unwrap();
    for i in 0..48 {
        let progress = if i < 12 {
            0.
        } else if i < 20 {
            (i - 12) as f32 / 8.
        } else if i < 32 {
            1.
        } else if i < 40 {
            1. - (i - 32) as f32 / 8.
        } else {
            0.
        };
        let pose = RigPose {
            head: Turn {
                direction: Some(12),
                offset: 0.,
            },
            head_transition: Some(crate::pet::animation::Transition { from: 12, progress }),
            body: Turn {
                direction: Some(12),
                offset: 0.,
            },
            gaze: (0.25, -0.8),
            ..Default::default()
        };
        let mut pose = pose;
        pose.blink = if (20..24).contains(&i) || (34..38).contains(&i) {
            (0.5 - ((i % 4) as f32 - 1.5).abs() * 0.25).max(0.)
        } else {
            0.
        };
        let pixels = render(&mut art, pose, 0, 192);
        let mut rgb = Vec::with_capacity(192 * 192 * 3);
        for pixel in pixels.as_chunks::<4>().0 {
            for c in 0..3 {
                rgb.push(
                    pixel[2 - c]
                        .saturating_add(((255 - pixel[3]) as u32 * [18, 27, 30][c] / 255) as u8),
                );
            }
        }
        out.write_image_data(&rgb).unwrap();
    }
}

// Export the same frames as the widget without taking over the desktop pointer.
#[test]
fn preview_tracking_sequence() {
    let Some(path) = std::env::var_os("GONGXUDAO_RIG_PREVIEW") else {
        return;
    };
    let mut art = BodyArt::load().unwrap();
    let mut controller = Animation::default();
    let mut enc = png::Encoder::new(std::fs::File::create(path).unwrap(), 192, 192);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let route_check = std::env::var_os("GONGXUDAO_BALANCED_GROUND_CHECK").is_some();
    let corner_check = std::env::var_os("GONGXUDAO_UPPER_MIDDLE_CHECK").is_some();
    let frame_count: usize = if route_check || corner_check {
        400
    } else {
        300
    };
    enc.set_animated(frame_count as u32, 0).unwrap();
    enc.set_frame_delay(1, 24).unwrap();
    let mut out = enc.write_header().unwrap();
    for i in 0..frame_count {
        let (x, y) = if corner_check {
            let regions = if std::env::var_os("GONGXUDAO_CHECK_LEFT").is_some() {
                [11, 10, 9, 10, 0, 26, 10, 0]
            } else {
                [15, 16, 1, 16, 0, 32, 16, 0]
            };
            let region = regions[(i / 50).min(7)];
            if region == 0 {
                (0., 0.5)
            } else {
                let (direction, radius) = if region >= 17 {
                    (region - 17, 3.2)
                } else {
                    (region - 1, 1.8)
                };
                let angle = direction as f32 * STEP;
                (radius * angle.cos(), radius * angle.sin())
            }
        } else if route_check {
            let regions = if std::env::var_os("GONGXUDAO_CHECK_LEFT").is_some() {
                [0, 7, 6, 7, 0, 6, 0, 7]
            } else {
                [0, 3, 4, 3, 0, 4, 0, 3]
            };
            let region = regions[(i / 50).min(7)];
            if region == 0 {
                (0., 0.5)
            } else {
                let angle = (region - 1) as f32 * STEP;
                (1.8 * angle.cos(), 1.8 * angle.sin())
            }
        } else if std::env::var_os("GONGXUDAO_OUTER_UPPER_NEIGHBORS").is_some() {
            let regions = [26, 25, 26, 32, 17, 32];
            let region = regions[(i / 50).min(5)];
            let angle = (region - 17) as f32 * STEP;
            (3.2 * angle.cos(), 3.2 * angle.sin())
        } else if std::env::var_os("GONGXUDAO_OUTER_ADJACENT").is_some() {
            let regions = [17, 18, 17, 25, 24, 25];
            let region = regions[(i / 50).min(5)];
            let angle = (region - 17) as f32 * STEP;
            (3.2 * angle.cos(), 3.2 * angle.sin())
        } else if std::env::var_os("GONGXUDAO_OUTER_GROUND_ORDER").is_some() {
            let regions = [18, 19, 20, 21, 22, 23, 24];
            let region = regions[(i / 42).min(6)];
            let angle = (region - 17) as f32 * STEP;
            (3.2 * angle.cos(), 3.2 * angle.sin())
        } else if std::env::var_os("GONGXUDAO_GROUND_ORDER").is_some() {
            let regions = [3, 4, 5, 6, 7];
            let region = regions[(i / 60).min(4)];
            let angle = (region - 1) as f32 * STEP;
            (1.8 * angle.cos(), 1.8 * angle.sin())
        } else if std::env::var_os("GONGXUDAO_GROUNDED_ROUTE").is_some() {
            let regions = [0, 4, 0, 6, 0];
            let region = regions[(i / 60).min(4)];
            if region == 0 {
                (0., 0.5)
            } else {
                let angle = (region - 1) as f32 * STEP;
                (1.8 * angle.cos(), 1.8 * angle.sin())
            }
        } else if std::env::var_os("GONGXUDAO_GROUNDED_MIDDLE").is_some() {
            let regions = [0, 5, 4, 3, 4, 5, 6, 7, 6, 5];
            let region = regions[(i / 30).min(9)];
            if region == 0 {
                (0., 0.5)
            } else {
                let angle = (region - 1) as f32 * STEP;
                (1.8 * angle.cos(), 1.8 * angle.sin())
            }
        } else if std::env::var_os("GONGXUDAO_MIDDLE_SIDES").is_some() {
            let regions = [1, 2, 3, 2, 1, 9, 8, 7, 8, 9];
            let angle = (regions[(i / 30).min(9)] - 1) as f32 * STEP;
            (1.8 * angle.cos(), 1.8 * angle.sin())
        } else if std::env::var_os("GONGXUDAO_SIDE_PAIRS").is_some() {
            let paths = if std::env::var_os("GONGXUDAO_SIDE_OUTER").is_some() {
                [[0, 1, 17], [17, 1, 0], [0, 9, 25], [25, 9, 0]]
            } else {
                [[0, 1, 16], [16, 1, 0], [0, 9, 8], [8, 9, 0]]
            };
            let region = paths[(i / 75).min(3)][(i % 75) / 25];
            if region == 0 {
                (0.2, 0.)
            } else {
                let (direction, radius) = if region >= 17 {
                    (region - 17, 3.2)
                } else {
                    (region - 1, 1.8)
                };
                let angle = direction as f32 * STEP;
                (radius * angle.cos(), radius * angle.sin())
            }
        } else if std::env::var_os("GONGXUDAO_CENTER_SECTORS").is_some() {
            let direction = 9 + (i / 42).min(6);
            let angle = direction as f32 * STEP;
            let radius = if (12..30).contains(&(i % 42)) {
                1.8
            } else {
                0.7
            };
            (radius * angle.cos(), radius * angle.sin())
        } else if std::env::var_os("GONGXUDAO_LOW_CROUCH_SEQUENCE").is_some() {
            let direction = [4., 3., 2., 1., 0., 4., 5., 6., 7., 8.][i / 30];
            let angle = direction * STEP;
            (3.2 * angle.cos(), 3.2 * angle.sin())
        } else if std::env::var_os("GONGXUDAO_DOWN_STANCES").is_some() {
            match i {
                0..=24 => (0., 3.2),
                25..=49 => (0.8, 2.3),
                50..=74 => (1.8, 1.8),
                75..=99 => (0., 3.2),
                100..=124 => (-0.8, 2.3),
                125..=149 => (-1.8, 1.8),
                150..=174 => (0., 3.2),
                175..=199 => (0., 1.8),
                200..=224 => (-0.7, 1.8),
                225..=249 => (0., 0.8),
                250..=274 => (0.6, 1.8),
                _ => (0., 3.2),
            }
        } else if std::env::var_os("GONGXUDAO_SIDE_STANCE").is_some() {
            let sector = match i {
                0..=59 | 150.. => 0.,
                60..=119 => 15.,
                120..=149 => 8.,
            };
            let (y, x) = (sector * STEP).sin_cos();
            (4.5 * x, 4.5 * y)
        } else if std::env::var_os("GONGXUDAO_TOP_HEAD_ENTRY").is_some() {
            match i {
                0..=59 | 120..=149 | 210.. => (0., 0.),
                60..=119 => (0.75, -1.8),
                150..=209 => (-0.75, -1.8),
            }
        } else if std::env::var_os("GONGXUDAO_TOP_HEAD_SWEEP").is_some() {
            let sector = match i {
                0..=79 | 190.. => 12.,
                80..=189 => 13.,
            };
            let (y, x) = (sector * STEP).sin_cos();
            (1.8 * x, 1.8 * y)
        } else if std::env::var_os("GONGXUDAO_LOW_TURN").is_some() {
            let sector = match i {
                0..=65 | 180..=215 => 3.,
                100..=142 | 250.. => 5.,
                _ => 4.,
            };
            let (y, x) = (sector * STEP).sin_cos();
            (4. * x, 4. * y)
        } else if std::env::var_os("GONGXUDAO_RIGHT_SQUAT").is_some() {
            let sector = if (70..155).contains(&i) || i >= 215 {
                1.
            } else {
                0.
            };
            let (y, x) = (sector * STEP).sin_cos();
            (4. * x, 4. * y)
        } else if std::env::var_os("GONGXUDAO_PLANTED_TURN").is_some() {
            let sector = match i {
                0..=35 | 130..=164 | 265.. => 12.,
                36..=129 => 13.,
                _ => 11.,
            };
            let (y, x) = (sector * STEP).sin_cos();
            (4. * x, 4. * y)
        } else if std::env::var_os("GONGXUDAO_SQUAT_SWEEP").is_some() {
            let angle = i as f32 * std::f32::consts::TAU / 240.;
            (4. * angle.cos(), 4. * angle.sin())
        } else if std::env::var_os("GONGXUDAO_UPPER_SWEEP").is_some() {
            let phase = i as f32 * std::f32::consts::TAU / 120.;
            (4.8 * phase.sin(), -2.)
        } else {
            match i {
                0..=95 => (3.6, 0.90),
                96..=155 => (1.7, 0.56),
                156..=215 => (0.28, 0.06),
                216..=251 => (-1.6, -0.8),
                _ => (0.28, 0.06),
            }
        };
        let pose = controller.update(x, y, 1. / 24., 0);
        let pix = render(&mut art, pose, 0, 192);
        let mut rgb = Vec::with_capacity(192 * 192 * 3);
        for p in pix.as_chunks::<4>().0 {
            for c in 0..3 {
                rgb.push(
                    p[2 - c].saturating_add(((255 - p[3]) as u32 * [18, 27, 30][c] / 255) as u8),
                );
            }
        }
        out.write_image_data(&rgb).unwrap();
    }
}
