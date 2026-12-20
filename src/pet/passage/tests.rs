//! Transfer timing, reversals, off-screen safety and the handoff to normal desktop playback.
use super::*;
use crate::pet::character::choices;

fn intent(outside: bool) -> Intent {
    Intent {
        outside,
        region: 0,
        choice: None,
        peek: false,
        dragging: false,
        offset: [200., 0.],
    }
}

#[test]
fn curtain_follows_the_displayed_pose_even_when_reversed() {
    let mut exit = Frame::new(0, 0, 0, "climbOut");
    let mut entry = Frame::new(0, 0, 0, "climbIn");
    for i in 0..=100 {
        exit.progress = i as f32 / 100.;
        entry.progress = 1. - exit.progress;
        let a = curtain_opening(exit);
        assert!((a - curtain_opening(entry)).abs() < 0.0001);
        if i <= 42 {
            assert!(a >= 0.9);
        }
        if i >= 80 {
            assert_eq!(a, 0.);
        }
    }
    let mut peek = Frame::new(5, 0, 0, "cujuRise");
    peek.tucked = true;
    assert_eq!(curtain_opening(peek), 0.);
    peek.progress = 0.35;
    assert_eq!(curtain_opening(peek), 1.);
    peek.progress = 1.;
    assert_eq!(curtain_opening(peek), 0.9);
}
#[test]
fn selection_waits_for_both_paws_and_packs_away_before_returning() {
    let clips = choices();
    for id in 0..33 {
        let mut p = Playback::default();
        let mut slot = Passage::new(false);
        p.advance(2., id, None, false);
        let clip = clips[id as usize * 3];
        let mut passed = false;
        for _ in 0..300 {
            let f = slot.advance(
                &mut p,
                0.03,
                Intent {
                    choice: Some(clip),
                    ..intent(true)
                },
            );
            if f.crossing() {
                assert!(p.ready() && f.clip == "climbOut");
                passed = true;
            }
            if f.mode != 0 {
                assert!(passed && slot.out() && f.mode == clip.mode);
            }
        }
        let f = slot.advance(
            &mut p,
            0.01,
            Intent {
                choice: Some(clip),
                ..intent(true)
            },
        );
        assert_eq!(f.clip, clip.key);
        let mut back = false;
        for _ in 0..265 {
            let f = slot.advance(
                &mut p,
                0.03,
                Intent {
                    region: 17,
                    ..intent(false)
                },
            );
            if f.crossing() {
                assert!(!p.performing() && f.clip == "climbIn");
                back = true;
            }
            if back {
                assert_eq!(f.mode, 0);
            }
        }
        let f = slot.advance(
            &mut p,
            0.,
            Intent {
                region: 17,
                ..intent(false)
            },
        );
        assert!(back && slot.perched());
        assert_eq!((f.from, f.to, f.clip), (17, 17, "stand"));
    }
}

#[test]
fn interruption_retraces_the_same_pose_and_uses_the_last_choice() {
    let mut slot = Passage::new(false);
    let mut p = Playback::default();
    for i in 0..60 {
        let a = i < 30;
        let f = slot.advance(&mut p, 0.025, intent(a));
        assert!(f.crossing());
        let t = if a { i + 1 } else { 59 - i };
        assert!((distance(f) - t as f32 / 60.).abs() < 0.0001);
        assert_eq!(f.clip, "climbOut");
    }
    let mut slot = Passage::new(true);
    let start = slot.advance(&mut p, 0.7, intent(false));
    assert_eq!(start.clip, "climbIn");
    let mut request = intent(true);
    request.choice = Some(choices()[71]);
    let same = slot.advance(&mut p, 0., request);
    assert_eq!((same.clip, same.progress), (start.clip, start.progress));
    let mut f = same;
    for _ in 0..230 {
        f = slot.advance(
            &mut p,
            0.03,
            Intent {
                choice: Some(choices()[48]),
                ..intent(true)
            },
        );
        if f.crossing() {
            assert_eq!(f.clip, "climbIn")
        }
    }
    assert_eq!(f.clip, choices()[48].key);
}

#[test]
fn speed_changes_only_affect_elapsed_time_and_longer_trips_slow_in_flight() {
    for back in [false, true] {
        for speed in [0.5, 1.25, 1.75, 3.] {
            let mut slot = Passage::new(back);
            let mut p = Playback::default();
            let mut seconds = 0.;
            while slot.out() != !back || slot.perched() != back {
                slot.advance(&mut p, speed / 120., intent(!back));
                seconds += 1. / 120.;
                assert!(seconds < 4.);
            }
            let basis = if back { 1.58 } else { 1.50 };
            assert!((seconds * speed - basis).abs() < 0.027);
        }
    }
    let mut p = Playback::default();
    let mut near = Passage::new(false);
    let mut far = Passage::new(false);
    for i in 0..65 {
        near.advance(&mut p, 1. / 60., intent(true));
        far.advance(
            &mut p,
            1. / 60.,
            Intent {
                offset: [1200., 0.],
                ..intent(true)
            },
        );
        if i < 34 {
            assert_eq!(near.amount, far.amount);
        }
    }
    assert!(far.amount + 0.08 < near.amount);
}

#[test]
fn travelling_pose_stays_anchored_and_lands_on_either_monitor() {
    for dpi in [96, 120, 144, 168, 192, 216, 240, 288] {
        let px = |n| scale(n, dpi);
        let w = RECT {
            left: px(-1600),
            top: px(-150),
            right: 0,
            bottom: px(840),
        };
        let goal = POINT {
            x: px(-132),
            y: px(250),
        };
        for y in [-156, 100, 802] {
            let dock = POINT {
                x: px(-1200),
                y: px(y),
            };
            let mut f = Frame::new(0, 0, 0, "climbOut");
            for i in 0..=100 {
                f.progress = i as f32 / 100.;
                let pos = position(f, dock, goal, dpi, w);
                if i <= 23 {
                    assert_eq!((pos.x, pos.y), (dock.x - px(14), dock.y));
                }
                if i >= 85 {
                    assert_eq!((pos.x, pos.y), (goal.x, goal.y));
                }
                if i >= 55 {
                    assert!(pos.y + px(72) <= w.bottom);
                }
                let mut back = f;
                back.clip = "climbIn";
                back.progress = 1. - f.progress;
                let other = position(back, dock, goal, dpi, w);
                assert!((pos.y - other.y).abs() <= 1 && (pos.x - other.x).abs() <= 1);
            }
        }
        for mode in [3, 4] {
            let a = Frame::new(mode, 4, 4, "loop");
            for x in [w.left, w.right - px(72)] {
                let end = protect_edges(a, POINT { x, y: w.top }, px(72), w);
                let pad = a.inset(px(72) as u32) as i32;
                assert!(end.x >= w.left + pad && end.x + px(72) + pad <= w.right);
                assert_eq!(end.y, w.top + pad);
            }
            let free = protect_edges(a, goal, px(72), w);
            assert_eq!((free.x, free.y), (goal.x, goal.y));
        }
    }
}
