//! End-to-end checks of body and window movement with the embedded production SVG player.
use super::{climb::border, perch::with_renderer, save};
use crate::pet::{
    announcement_position,
    behavior::{Controller, Mode},
    character::{window_pixels, Frame, Playback, Stride},
    passage::{offset, position, Intent, Passage},
    wander::{Stage, Tour},
};
use windows_sys::Win32::Foundation::{POINT, RECT};

#[test]
fn both_walking_profiles_have_room_for_the_moving_feet() {
    with_renderer(|engine, renderer| {
        for dir in [17, 25] {
            let mut f = Frame::new(0, dir, dir, "walkTo");
            for i in 0..=12 {
                f.progress = i as f32 / 12.;
                f.stride = Some(Stride {
                    origin: [0, 0],
                    foot: [if dir == 17 { 20. } else { -20. }, 11.],
                    weight: 1.,
                });
                f.live[2] = if i == 4 { 1. } else { 0. };
                if i == 8 {
                    f.face = 1;
                }
                let image = renderer.paint(&f, &engine.frame(&f).unwrap(), 162).unwrap();
                assert_eq!(border(&image, 162), 0, "clipped profile {dir} phase {i}");
                assert!(
                    image
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .filter(|p| p[3] > 120)
                        .count()
                        > 6500
                );
            }
        }
    });
}

#[test]
#[ignore = "full native two-stop outing with optional PNG and screen-coordinate trace"]
fn automatic_outing_review() {
    use std::fmt::Write;
    let dir =
        std::env::var_os("GONGXUDAO_ART_CHECK").map(|p| std::path::PathBuf::from(p).join("outing"));
    // The island extends beyond the left edge of the filmed area. The pet uses its right slot.
    let stage = Stage {
        work: RECT {
            left: 0,
            top: 0,
            right: 1120,
            bottom: 560,
        },
        body: RECT {
            left: -822,
            top: 232,
            right: 172,
            bottom: 328,
        },
        core: 216,
    };
    let dock = POINT { x: 26, y: 214 };
    let pad = Frame::stage_margin(stage.core as u32) as i32;
    let landing = announcement_position(stage.body, stage.core + 2 * pad, stage.work);
    let mut tour = Tour::seeded(
        POINT {
            x: landing.x + pad,
            y: landing.y + pad,
        },
        stage,
        18038,
    );
    let mut playback = Playback::default();
    let mut passage = Passage::new(false);
    let mut behavior = Controller::default();
    behavior.set_playback_speed(1.75);
    let dt = 1.75 / 60.;
    let mut stops = 0;
    let mut rest = 0;
    let mut trace = String::from("frame,x,y,size,clip,pose,t\n");
    let mut directions = [false; 2];
    let mut times = Vec::new();
    if let Some(dir) = &dir {
        std::fs::create_dir_all(dir).unwrap();
        save(dir.join("window.png"), window_pixels(132).unwrap(), 132);
    }
    with_renderer(|engine, renderer| {
        for i in 0..1800 {
            let outside = i >= 30 && stops < 2;
            behavior.set_mode(if outside { Mode::Scene } else { Mode::Follow });
            let pose = behavior.update(0., 0., 1. / 60., 0);
            let goal = tour.position;
            let (region, choice) = if outside { tour.target() } else { (0, None) };
            let mut f = passage.advance(
                &mut playback,
                dt,
                Intent {
                    outside,
                    region,
                    choice,
                    dragging: false,
                    peek: false,
                    offset: offset(dock, goal, 288),
                },
            );
            if outside && passage.out() && !f.crossing() {
                tour.advance(&mut f, &mut playback, dt, stage);
                if choice.is_some() && tour.target().1.is_none() {
                    eprintln!("stop {i}: {} at {},{}", f.clip, goal.x, goal.y);
                    stops += 1;
                }
            }
            f.attention(pose, None, passage.perched() && !f.crossing(), 1.);
            let core = if f.tucked { 132 } else { stage.core as u32 };
            let pad = f.inset(core) as i32;
            let size = f.surface_side(core);
            let pos = if let Some(step) = f.stride {
                directions[usize::from(f.from == 25)] = true;
                let [x, y] = step.origin;
                POINT { x, y }
            } else {
                position(f, dock, goal, 288, stage.work)
            };
            let start = std::time::Instant::now();
            let image = renderer
                .paint(&f, &engine.frame(&f).unwrap(), core)
                .unwrap();
            if f.stride.is_some() {
                times.push(start.elapsed().as_micros());
            }
            assert_eq!(
                border(&image, size as usize),
                0,
                "{i} {} {}",
                f.clip,
                f.progress
            );
            if let Some(dir) = &dir {
                save(dir.join(format!("pet-{i:04}.png")), image, size);
                writeln!(
                    trace,
                    "{i},{},{},{size},{},{},{:.6}",
                    pos.x - pad,
                    pos.y - pad,
                    f.clip,
                    f.from,
                    f.progress
                )
                .unwrap();
            }
            if stops == 2 && f.tucked {
                rest += 1;
                if rest == 36 {
                    break;
                }
            }
        }
    });
    if let Some(dir) = &dir {
        std::fs::write(dir.join("route.csv"), trace).unwrap();
    }
    assert_eq!((stops, rest, directions), (2, 36, [true, true]));
    times.sort_unstable();
    let n = times.len();
    eprintln!(
        "{n} walking frames, median {} us p95 {} us max {} us",
        times[n / 2],
        times[n * 95 / 100],
        times[n - 1]
    );
}
