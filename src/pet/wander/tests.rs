//! Route selection, anchoring and one-shot playback share the desktop's real motion catalog.
use super::*;
use crate::pet::character;
use crate::pet::passage::{Intent, Passage};

fn stage() -> Stage {
    Stage {
        work: RECT {
            left: -1920,
            top: -300,
            right: 0,
            bottom: 780,
        },
        body: RECT {
            left: -1200,
            top: 708,
            right: -370,
            bottom: 780,
        },
        core: 162,
    }
}

#[test]
fn support_foot_stays_planted_in_both_directions_and_on_slopes() {
    for side in [72, 90, 144, 162, 216] {
        for (dx, dy) in [(156, -94), (-152, 47), (-257, -68), (167, 0)] {
            let start = POINT { x: -1920, y: -400 };
            let end = POINT {
                x: start.x + dx * side / 72,
                y: start.y + dy * side / 72,
            };
            let mut walk = Walk::new(start, end, side);
            let count = walk.steps as i32;
            assert_eq!(walk.direction(), if dx > 0 { 17 } else { 25 });
            for i in 0..count {
                for j in 0..=20 {
                    walk.beat = i as f32 + j as f32 / 20.;
                    let frame = walk.advance(0., side);
                    let step = frame.stride.unwrap();
                    let sign = if i % 2 == 0 { -1. } else { 1. };
                    let frac = i as f32 / (count - 1) as f32;
                    let x = start.x as f32 + (end.x - start.x) as f32 * frac;
                    let y = start.y as f32 + (end.y - start.y) as f32 * frac;
                    for (k, v) in [x, y].iter().enumerate() {
                        let foot = step.origin[k] as f32 + sign * step.foot[k] * side as f32 / 600.;
                        assert!((foot - v).abs() <= 0.501, "support moved {foot} != {v}");
                    }
                    assert!((0.0..=1.).contains(&frame.progress));
                }
            }
            let final_step = walk.advance(1., side).stride.unwrap();
            assert_eq!(final_step.origin, [end.x, end.y]);
            assert_eq!(final_step.foot, [0.; 2]);
            assert_eq!(final_step.weight, 0.);
        }
    }
}

#[test]
fn each_landing_leaves_room_for_props_and_avoids_the_island() {
    let mut stage = stage();
    let mut rng = Random(925);
    for (left, top, right, bottom) in [
        (-1200, 708, -370, 780),
        (-1400, -300, -420, -228),
        (-1920, 0, -1300, 72),
        (-902, 310, 0, 382),
    ] {
        stage.body = RECT {
            left,
            top,
            right,
            bottom,
        };
        let mut pos = POINT { x: -1680, y: 510 };
        let pad = Frame::stage_margin(stage.core as u32) as i32;
        for _ in 0..600 {
            let p = stage.destination(pos, &[], &mut rng);
            assert!((p.x - pos.x).abs() + (p.y - pos.y).abs() > stage.core / 2);
            assert!(p.x >= stage.work.left + pad && p.y >= stage.work.top + pad);
            assert!(
                p.x + stage.core + pad <= stage.work.right
                    && p.y + stage.core + pad <= stage.work.bottom
            );
            for n in 0..=40 {
                let t = POINT {
                    x: pos.x + (p.x - pos.x) * n / 40,
                    y: pos.y + (p.y - pos.y) * n / 40,
                };
                assert!(!near_island(rect_of(t, stage.core), stage.body, 0));
            }
            pos = p;
        }
    }
    stage.work = RECT {
        left: 0,
        top: 0,
        right: 142,
        bottom: 152,
    };
    let p = stage.destination(POINT::default(), &[], &mut rng);
    assert_eq!((p.x, p.y), (0, 0));
}

#[test]
fn scenes_are_random_without_immediate_pose_repeats() {
    let mut rng = Random(5345);
    let mut previous = None;
    let mut seen = std::collections::HashSet::new();
    for _ in 0..2000 {
        let c = rng.scene(previous);
        assert!(c.is_scene());
        assert_ne!(Some(c.scene_id()), previous);
        previous = Some(c.scene_id());
        seen.insert(c.key);
    }
    assert_eq!(seen.len(), 80);
}

#[test]
fn prefer_new_places_over_hugging_the_same_edge() {
    let mut stage = stage();
    stage.body = RECT {
        left: -964,
        top: 710,
        right: -116,
        bottom: 780,
    };
    let start = POINT { x: -1210, y: 580 };
    let mut tour = Tour::seeded(start, stage, 242);
    let mut repeated = 0;
    let mut deep = 0;
    for _ in 0..500 {
        let Phase::Walk(walk) = tour.phase else {
            unreachable!()
        };
        if tour.recent.iter().any(|p| {
            ((p.x - walk.end.x) as f32).hypot((p.y - walk.end.y) as f32) < stage.core as f32
        }) {
            repeated += 1;
        }
        if walk.end.y < 100 {
            deep += 1;
        }
        tour.position = walk.end;
        tour.depart(stage);
    }
    assert!(
        repeated < 12 && deep > 50,
        "repeats {repeated}, upper screen {deep}"
    );
}

/// 单击、双击、快速掠过和快速靠近都应短暂覆盖跟随表情，再恢复用户选择。
unsafe fn follow_replies(p: &mut Pet, free: bool) {
    use crate::config::follow::{Follow, Motion};
    use std::time::{Duration, Instant};
    let mut fixed = Follow {
        face: Some(7),
        ..Default::default()
    };
    fixed.motions.toggle(Motion::Blink);
    p.apply_follow(fixed);
    p.set_playback_speed(0.5);
    let expect = |p: &mut Pet, face: i32| {
        let deadline = Instant::now() + Duration::from_secs(4);
        loop {
            p.tick_with_cursor(Some(p.last_mouse));
            if let Some(f) = p
                .shown
                .filter(|f| f.tucked != free && f.face == face && f.motions == fixed.motions)
            {
                assert_eq!(f.live[2], 0., "blink disabled");
                assert_eq!(p.follow, fixed);
                assert_eq!(p.mode(), Mode::Follow);
                return;
            }
            assert!(
                Instant::now() < deadline,
                "free={free} expected {face}, got {:?}",
                p.shown
            );
            std::thread::sleep(Duration::from_millis(4));
        }
    };
    let restore = |p: &mut Pet| {
        p.started -= Duration::from_secs(5);
        expect(p, 7);
    };
    restore(p);
    p.pat();
    expect(p, 1);
    restore(p);
    p.pat();
    p.pat();
    expect(p, 1);
    restore(p);
    let r = p.contact_rect();
    let point = |offset: i32| POINT {
        x: (r.left + r.right) / 2 + offset * (r.right - r.left),
        y: (r.top + r.bottom) / 2,
    };
    let step = |p: &mut Pet, x| {
        p.last_tick = p.started.elapsed().as_secs_f64() - 0.016;
        p.tick_with_cursor(Some(point(x)));
    };
    p.last_mouse = point(-3);
    step(p, 3);
    expect(p, 5);
    step(p, 0);
    expect(p, 6);
    restore(p);
    eprintln!("free={free} 7 -> 1 -> 7 -> 2 -> 7 -> 5 -> 6 -> 7, blink off");
}

/// Use the live pet, renderer and Windows message state. Only the test's private clock
/// and cursor samples change. No global pointer movement or writes to the user's settings.
#[test]
#[ignore = "creates a temporary Windows host and animated pet"]
fn wander_cursor_and_notification_interruptions() {
    use crate::commands::{PET_CALL, PET_CLIP_FIRST, PET_FOLLOW};
    use crate::wide;
    use std::ptr::{null, null_mut};
    use std::time::Duration;
    use windows_sys::Win32::{System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*};
    unsafe fn tick(p: &mut Pet, x: i32, millis: u64) {
        p.started -= Duration::from_millis(millis);
        p.tick_with_cursor(Some(POINT { x, y: 386 }));
    }
    unsafe fn until(p: &mut Pet, x: i32, done: impl Fn(&Pet) -> bool) {
        for _ in 0..320 {
            if done(p) {
                return;
            }
            tick(p, x, 60);
        }
        panic!("timed out in {}", p.mode_status());
    }
    unsafe {
        let owner = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
            wide("STATIC").as_ptr(),
            null(),
            WS_POPUP,
            100,
            100,
            480,
            112,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!owner.is_null());
        SetLayeredWindowAttributes(owner, 0, 0, LWA_ALPHA);
        ShowWindow(owner, SW_SHOWNOACTIVATE);
        let mut pet = Pet::new(owner).unwrap();
        let p = &mut pet;
        p.free = false;
        p.passage = Passage::new(false);
        let home = p.free_position().map(|p| (p.x, p.y));
        for speed in [0.5, 1.75, 3.] {
            p.set_playback_speed(speed);
            tick(p, 100, 10);
            tick(p, 100, 29500);
            assert_eq!(p.mode(), Mode::Follow);
            tick(p, 100, 505);
            assert_eq!(p.mode(), Mode::Follow, "静止本身不能启动情景或代理");
            assert!(p.request_wander());
            tick(p, 100, 16);
            assert_eq!(p.mode(), Mode::Scene);
            assert!(!p.is_free());
            until(p, 100, |p| !p.passage.perched());
            tick(p, 101, 17);
            assert_eq!(p.mode(), Mode::Follow);
            until(p, 101, |p| p.passage.perched());
        }

        p.set_playback_speed(1.75);
        assert!(p.request_wander());
        tick(p, 101, 30001);
        until(
            p,
            101,
            |p| matches!(p.tour.as_ref().map(|t|&t.phase),Some(Phase::Walk(w)) if w.beat>4.),
        );
        let tour = p.tour.as_mut().unwrap();
        let Phase::Walk(w) = &mut tour.phase else {
            unreachable!()
        };
        let frame = w.advance(0., tour.core);
        p.shown = Some(frame);
        tick(p, 102, 17);
        assert_eq!(p.mode(), Mode::Follow);
        assert!(p.settle.is_some() && p.tour.is_none());
        let pos = p.passage.source.unwrap();
        assert_eq!([pos.x, pos.y], frame.stride.unwrap().origin);
        until(p, 102, |p| p.passage.perched());
        assert_eq!(p.free_position().map(|p| (p.x, p.y)), home);
        p.shown = None;

        assert!(p.request_wander());
        tick(p, 102, 30001);
        until(p, 102, |p| p.tour.is_some() && p.playback.performing());
        tick(p, 103, 17);
        assert_eq!(p.mode(), Mode::Follow);
        until(p, 103, |p| p.passage.perched());
        assert!(!p.playback.performing());

        assert!(p.request_wander());
        tick(p, 103, 30001);
        until(p, 103, |p| p.passage.out());
        p.announce();
        until(p, 103, |p| p.shouting());
        tick(p, 104, 17);
        assert!(p.shouting() && p.tour.is_none());
        until(p, 104, |p| p.passage.perched() && p.announcement.is_none());
        assert_eq!(p.mode(), Mode::Follow);

        p.set_free(true);
        tick(p, 104, 60);
        until(p, 104, |p| p.passage.out());
        assert!(p.request_wander());
        tick(p, 104, 30001);
        until(p, 104, |p| p.tour.is_some() && p.playback.performing());
        let end = p.tour.as_ref().unwrap().position;
        tick(p, 105, 17);
        assert_eq!(p.mode(), Mode::Follow);
        assert!(p.free && p.passage.out());
        assert_eq!(p.free_position().map(|p| (p.x, p.y)), Some((end.x, end.y)));
        until(p, 105, |p| !p.playback.performing());

        tick(p, 105, 600000);
        assert_eq!(p.mode(), Mode::Follow);
        assert!(p.request_wander());
        tick(p, 105, 30100);
        assert!(p.tour.is_some());
        p.announce();
        assert!(p.tour.is_none() && p.mode() == Mode::Notification);
        until(p, 105, |p| p.announcement.is_none());
        assert!(p.tour.is_none() && p.mode() == Mode::Follow);
        tick(p, 105, 29000);
        assert!(p.tour.is_none());
        let choice = character::choices()
            .iter()
            .position(|c| c.key == "cycleA")
            .unwrap();
        p.command(PET_CLIP_FIRST + choice);
        tick(p, 106, 90000);
        tick(p, 106, 90000);
        assert!(p.tour.is_none() && p.choice.unwrap().key == "cycleA");
        p.command(PET_FOLLOW);
        assert_eq!(p.mode(), Mode::Follow);
        assert!(p.choice.is_none());
        p.command(PET_CALL);
        assert!(p.announcing());
        assert_eq!(p.mode(), Mode::Notification);
        until(p, 106, |p| !p.announcing());
        assert_eq!(p.mode(), Mode::Follow);
        tick(p, 106, 29000);
        assert_eq!(p.mode(), Mode::Follow);

        // Both stage layouts return to follow without a second click or a pointer move.
        let mood = character::choices()
            .iter()
            .position(|c| c.key == "sob")
            .unwrap();
        for (free, choice, interrupted) in [
            (true, choice, true),
            (false, mood, true),
            (true, mood, false),
            (false, choice, false),
        ] {
            p.set_free(free);
            until(p, 106, |p| {
                (if free {
                    p.passage.out()
                } else {
                    p.passage.perched()
                }) && !p.playback.performing()
            });
            let origin = p.free_position().map(|p| (p.x, p.y));
            p.command(PET_CLIP_FIRST + choice);
            until(p, 106, |p| p.playback.performing());
            assert_eq!(p.mode(), Mode::Scene);
            if interrupted {
                p.announce();
                assert_eq!(p.mode(), Mode::Notification);
                assert!(p.choice.is_none() && p.tour.is_none());
                until(p, 107, |p| p.shouting());
                for id in [PET_FOLLOW, PET_CALL, PET_CLIP_FIRST + mood] {
                    p.command(id);
                    assert!(p.shouting());
                    assert_eq!(p.mode(), Mode::Notification);
                    assert!(p.choice.is_none() && p.tour.is_none());
                }
                until(p, 107, |p| !p.announcing());
                assert_eq!(p.mode(), Mode::Follow);
            }
            until(p, 107, |p| p.mode() == Mode::Follow);
            assert!(p.choice.is_none() && p.tour.is_none());
            assert!(p.started.elapsed().as_secs_f32() - p.last_move < 1.);
            until(p, 107, |p| {
                (if free {
                    p.passage.out()
                } else {
                    p.passage.perched()
                }) && !p.playback.performing()
            });
            assert_eq!(p.free, free);
            assert_eq!(p.free_position().map(|p| (p.x, p.y)), origin);
            tick(p, 107, 15000);
            assert_eq!(p.mode(), Mode::Follow);
        }
        // 只给测试窗口注入指针采样，不移动系统鼠标。等真正提交到分层窗口的帧，
        // 避免只检查逻辑表情正确却没有传给异步绘制线程。
        ShowWindow(owner, SW_HIDE);
        for free in [false, true] {
            p.set_free(free);
            until(p, 107, |p| {
                if free {
                    p.passage.out()
                } else {
                    p.passage.perched()
                }
            });
            follow_replies(p, free);
        }
        drop(pet);
        DestroyWindow(owner);
    }
}

#[test]
fn climb_walk_once_pack_and_move_again_for_many_rounds() {
    for (outside, dt) in [(false, 0.0075), (true, 0.029), (false, 0.15)] {
        let stage = stage();
        let start = POINT { x: -1600, y: 500 };
        let mut tour = Tour::seeded(start, stage, 249);
        let mut play = Playback::default();
        let mut passage = Passage::new(outside);
        let mut climbed = false;
        let mut walked = false;
        let mut last_pose = None;
        let mut last_progress = 0.;
        let mut rounds = 0;
        for _ in 0..160000 {
            let (region, choice) = tour.target();
            let mut f = passage.advance(
                &mut play,
                dt,
                Intent {
                    outside: true,
                    region,
                    choice,
                    peek: false,
                    dragging: false,
                    offset: [210., 0.],
                },
            );
            if f.crossing() {
                climbed = true;
                continue;
            }
            tour.advance(&mut f, &mut play, dt, stage);
            if f.stride.is_some() {
                assert_eq!(f.clip, "walkTo");
                walked = true;
            } else if matches!(f.mode, 3 | 4) && f.clip != "transition" {
                assert!(walked);
                assert_ne!(last_pose, Some((f.mode, f.from)));
                assert!(f.progress >= last_progress);
                last_progress = f.progress;
                if f.progress == 1. {
                    rounds += 1;
                    last_pose = Some((f.mode, f.from));
                    last_progress = 0.;
                    walked = false;
                    assert!(tour.target().1.is_none());
                    if rounds == 32 {
                        break;
                    }
                }
            }
        }
        assert_eq!(climbed, !outside);
        assert_eq!(rounds, 32);
    }
}
