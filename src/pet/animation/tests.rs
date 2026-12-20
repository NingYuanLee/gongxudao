//! animation 模块的单元测试。
use super::*;
#[test]
fn twelve_follow_switches_control_their_own_channels_in_every_region() {
    let mut off = Motions::default();
    for (m, _) in Motion::ITEMS {
        off.toggle(m);
    }
    let dt = 1. / 40.;
    for region in 0..=32u8 {
        let angle = (region.saturating_sub(1) % 16) as f32 * STEP;
        let radius = if region == 0 {
            0.65
        } else if region < 17 {
            1.8
        } else {
            3.75
        };
        let (x, y) = (angle.cos() * radius, angle.sin() * radius);
        let mut parked = Animation::default();
        parked.set_motions(off);
        let mut neutral = RigPose::default();
        for _ in 0..200 {
            neutral = parked.update(x, y, dt, 0);
        }
        let (zone, dir) = parked.debug_region();
        assert_eq!(Animation::region_id(Some(zone), dir), Some(region));
        for (chosen, name) in Motion::ITEMS {
            let mut on = off;
            on.toggle(chosen);
            let mut a = Animation::default();
            a.set_motions(on);
            let mut seen = false;
            for frame in 0..520 {
                let p = a.update(x, y, dt, 0);
                if frame < 80 {
                    continue;
                }
                let (dx, dy) = (p.gaze.0 - neutral.gaze.0, p.gaze.1 - neutral.gaze.1);
                for (m, value) in [
                    (Motion::LeftEar, p.ears[0]),
                    (Motion::RightEar, p.ears[1]),
                    (Motion::Tail, p.tail),
                    (Motion::Tuft, p.tuft_twitch),
                    (Motion::Blink, p.blink),
                    (Motion::Horizontal, dx),
                    (Motion::Vertical, dy),
                    (Motion::Peek, if a.stealth_kind == 0 { 0. } else { 1. }),
                    (Motion::Whiskers, p.whisker_breeze),
                    (Motion::Nose, p.nose_twitch),
                    (Motion::Breath, p.breath),
                    (Motion::Ribbon, p.scarf_breeze),
                ] {
                    if chosen == m {
                        seen |= value.abs() > 0.0005;
                    } else if !(chosen == Motion::Peek
                        && matches!(m, Motion::Vertical | Motion::Horizontal))
                    {
                        assert!(
                            value.abs() < 0.0001,
                            "region {region} {name} leaks {m:?}: {value}"
                        );
                    }
                }
                assert_eq!(p.body.direction, neutral.body.direction);
            }
            assert!(seen, "region {region}, silent {name}");
        }
    }
}
#[test]
fn suspended_preferences_do_not_freeze_a_notification_or_lose_the_cursor() {
    let mut rig = Animation::default();
    let mut off = Motions::default();
    for (m, _) in Motion::ITEMS {
        off.toggle(m);
    }
    rig.set_motions(off);
    for _ in 0..150 {
        rig.update(-3., -1., 0.02, 0);
    }
    rig.reset_cursor_gestures();
    assert!((0..120).any(|_| rig.update_front(0.02, 0).tail.abs() > 0.0001));
    rig.reset_cursor_gestures();
    let mut final_pose = RigPose::default();
    for _ in 0..250 {
        final_pose = rig.update(3., 0.4, 0.02, 0);
    }
    assert!(final_pose.gaze.0 > 0.9);
    assert_eq!(final_pose.tail, 0.);
    assert_eq!(final_pose.ears, [0.; 2]);
}

#[test]
fn changing_speed_preserves_progress_and_all_detail_channels() {
    let mut reference = Animation::default();
    reference.set_playback_speed(1.0);
    let mut adjustable = Animation::default();
    for frame in 0..1200 {
        let speed = [0.5, 1.0, 2.0][(frame / 16) % 3];
        let before = adjustable.time;
        adjustable.set_playback_speed(speed);
        assert_eq!(adjustable.time, before);
        let (x, y) = match (frame / 200) % 3 {
            0 => (0., 0.5),
            1 => (0.7, 1.7),
            _ => (3.2, -1.2),
        };
        let a = reference.update(x, y, 1. / 64., 0);
        let b = adjustable.update(x, y, (1. / 64.) / speed, 0);
        assert_eq!(a.head.direction, b.head.direction);
        assert_eq!(a.body.direction, b.body.direction);
        assert_eq!(
            a.ground_pose.map(|p| (p.edge, p.progress)),
            b.ground_pose.map(|p| (p.edge, p.progress))
        );
        assert_eq!(
            [
                a.gaze.0,
                a.gaze.1,
                a.head.offset,
                a.body.offset,
                a.tail,
                a.breath,
                a.tuft_twitch,
                a.whisker_breeze,
                a.scarf_breeze,
                a.nose_twitch,
                a.blink,
                a.ears[0],
                a.ears[1]
            ],
            [
                b.gaze.0,
                b.gaze.1,
                b.head.offset,
                b.body.offset,
                b.tail,
                b.breath,
                b.tuft_twitch,
                b.whisker_breeze,
                b.scarf_breeze,
                b.nose_twitch,
                b.blink,
                b.ears[0],
                b.ears[1]
            ]
        );
    }
}

#[test]
fn distance_zones_hold_body_then_head_as_cursor_approaches() {
    let mut close = Animation::default();
    let mut inner = RigPose::default();
    for _ in 0..90 {
        inner = close.update(0.85, 0.28, 0.016, 0);
    }
    assert_eq!(inner.body.direction, None);
    assert_eq!(inner.head.direction, None);
    let mut head_followed = false;
    for _ in 0..65 {
        let middle = close.update(1.8, 0.45, 0.016, 0);
        head_followed |= middle.head.direction.is_some() || middle.head_transition.is_some();
        assert_eq!(middle.body.direction, None);
    }
    assert!(head_followed);
    let mut outer = RigPose::default();
    for _ in 0..120 {
        outer = close.update(3.6, 1.30, 0.016, 0);
    }
    assert!(outer.body.direction.is_some());
    assert!(outer.head.direction.is_some());
}

#[test]
fn looking_straight_down_selects_outer_crouch_middle_grounded_and_inner_standing() {
    let mut rig = Animation::default();
    let mut pose = RigPose::default();

    for _ in 0..100 {
        pose = rig.update(0., 0.8, 0.016, 0);
    }
    assert_eq!(pose.head.direction, None);
    assert_eq!(pose.body.direction, None);
    assert!(pose.down_stance.is_none());

    for _ in 0..100 {
        pose = rig.update(0., 1.8, 0.016, 0);
    }
    assert_eq!(pose.head.direction, Some(4));
    assert_eq!(pose.body.direction, None);
    assert_eq!(pose.ground_pose.unwrap().edge, 6);

    for _ in 0..100 {
        pose = rig.update(0., 3.2, 0.016, 0);
    }
    assert_eq!(pose.head.direction, Some(4));
    assert_eq!(pose.body.direction, None);
    assert_eq!(pose.ground_pose.unwrap().edge, 11);
}

#[test]
fn lower_left_and_lower_right_select_grounded_body_endpoints() {
    let mut rig = Animation::default();
    let mut pose = RigPose::default();
    for _ in 0..180 {
        pose = rig.update(1.0, 2.0, 0.016, 0);
    }
    assert_eq!(
        (
            pose.ground_pose.unwrap().edge,
            pose.ground_pose.unwrap().progress
        ),
        (2, 0.5)
    );
    assert!(pose.head.direction.is_some());
    assert_eq!(pose.body.direction, None);

    for _ in 0..120 {
        pose = rig.update(-1.0, 2.0, 0.016, 0);
    }
    assert_eq!(
        (
            pose.ground_pose.unwrap().edge,
            pose.ground_pose.unwrap().progress
        ),
        (3, 0.5)
    );
    assert!(pose.head.direction.is_some());
    assert_eq!(pose.body.direction, None);
}

#[test]
fn lower_side_poses_return_to_front_standing_in_the_inner_ring() {
    for side in [-1., 1.] {
        let mut rig = Animation::default();
        let mut pose = RigPose::default();
        for _ in 0..100 {
            pose = rig.update(side * 2.4, 1.0, 0.016, 0);
        }
        for _ in 0..100 {
            pose = rig.update(side * 0.30, 0.08, 0.016, 0);
        }
        assert!(pose.down_stance.is_none());
        assert!(pose.down_turn.is_none());
        assert_eq!(pose.body.direction, None);
    }
}

#[test]
fn center_keeps_front_pose_and_eyes_return_and_blink_when_idle() {
    let mut rig = Animation::default();
    for _ in 0..100 {
        rig.update(3., 2., 0.016, 0);
    }
    for direction in 0..16 {
        let angle = direction as f32 * STEP;
        let pose = rig.update(0.7 * angle.cos(), 0.7 * angle.sin(), 0.016, 0);
        assert!(pose.body.direction.is_none() && pose.body_transition.is_none());
        assert!(
            pose.head.direction.is_none()
                && pose.head_transition.is_none()
                && pose.head_front_transition.is_none()
        );
        assert!(pose.down_stance.is_none() && pose.down_turn.is_none());
    }
    let mut returned = false;
    let mut blinked = false;
    let mut detail_range = [(f32::INFINITY, f32::NEG_INFINITY); 4];
    for _ in 0..3000 {
        let pose = rig.update(0.7, 0., 0.016, 0);
        assert!(pose.body.direction.is_none() && pose.body_transition.is_none());
        assert!(
            pose.head.direction.is_none()
                && pose.head_transition.is_none()
                && pose.head_front_transition.is_none()
        );
        returned |= rig.stealth_kind == 1 && pose.gaze.0.abs() < 0.1;
        blinked |= pose.blink > 0.5;
        for (range, value) in detail_range.iter_mut().zip([
            pose.tail,
            pose.breath,
            pose.whisker_breeze,
            pose.scarf_breeze,
        ]) {
            range.0 = range.0.min(value);
            range.1 = range.1.max(value);
        }
    }
    assert!(returned && blinked);
    assert!(detail_range.iter().all(|(low, high)| high - low > 0.05));
}

#[test]
fn center_to_upper_middle_sectors_has_direct_reversible_transitions() {
    for direction in 9..=15 {
        let angle = direction as f32 * STEP;
        let point = |radius: f32| (radius * angle.cos(), radius * angle.sin());
        let (ix, iy) = point(0.8);
        let (ox, oy) = point(1.8);
        let mut rig = Animation::default();
        for _ in 0..60 {
            rig.update(ix, iy, 0.016, 0);
        }
        let mut previous = 0.;
        for _ in 0..12 {
            let pose = rig.update(ox, oy, 0.016, 0);
            let t = pose.center_head_transition.expect("direct entry frame");
            assert_eq!(t.from, direction);
            assert!(t.progress > previous);
            previous = t.progress;
            assert!(pose.down_stance.is_none());
        }
        let reversing = rig.update(ix, iy, 0.016, 0).center_head_transition.unwrap();
        assert!(reversing.progress < previous);
        for _ in 0..60 {
            rig.update(ox, oy, 0.016, 0);
        }
        let mut previous = 1.;
        for _ in 0..12 {
            let pose = rig.update(ix, iy, 0.016, 0);
            let t = pose.center_head_transition.expect("direct return frame");
            assert_eq!(t.from, direction);
            assert!(t.progress < previous);
            previous = t.progress;
        }
        let reversing = rig.update(ox, oy, 0.016, 0).center_head_transition.unwrap();
        assert!(reversing.progress > previous);
    }
}

#[test]
fn middle_upper_corners_share_the_corresponding_half_side_body_without_switches() {
    for (regions, left) in [([9u8, 10, 9, 10], true), ([1, 16, 1, 16], false)] {
        let mut rig = Animation::default();
        for (index, region) in regions.into_iter().enumerate() {
            let angle = (region - 1) as f32 * STEP;
            for _ in 0..80 {
                let pose = rig.update(1.8 * angle.cos(), 1.8 * angle.sin(), 0.016, 0);
                let side = pose.side_pose.expect("shared half-side body");
                assert_eq!((side.left, side.neighbor, side.progress), (left, 0, 1.));
                assert!(pose.ground_pose.is_none() && pose.down_stance.is_none());
                if index > 0 {
                    assert!(
                        rig.side_transition.is_none(),
                        "identical bodies started a needless turn"
                    );
                }
            }
        }
    }
}

#[test]
fn center_to_upper_corners_uses_the_reversible_half_side_body_arc() {
    for (direction, left) in [(9usize, true), (15, false)] {
        let mut rig = Animation::default();
        for _ in 0..60 {
            rig.update(0., 0.5, 0.016, 0);
        }
        let a = direction as f32 * STEP;
        let (x, y) = (1.8 * a.cos(), 1.8 * a.sin());
        let mut previous = 0.;
        for _ in 0..12 {
            let pose = rig.update(x, y, 0.016, 0);
            let side = pose.side_pose.unwrap();
            assert_eq!((side.left, side.neighbor), (left, 0));
            assert!(side.progress > previous);
            assert!(
                pose.body_transition.is_none(),
                "old full-standing arc leaked into new half-side gesture"
            );
            previous = side.progress;
        }
        let reverse = rig.update(0., 0.5, 0.016, 0).side_pose.unwrap();
        assert!(reverse.progress < previous);
        for _ in 0..80 {
            rig.update(x, y, 0.016, 0);
        }
        for _ in 0..80 {
            rig.update(0., 0.5, 0.016, 0);
        }
        let center = rig.update(0., 0.5, 0.016, 0);
        assert!(
            center.side_pose.is_none()
                && center.body.direction.is_none()
                && center.body_transition.is_none()
        );
    }
}

#[test]
fn direct_cursor_crossings_use_the_requested_asymmetric_ground_routes() {
    for (target, first_via, via_out) in [(4u8, 2u8, 3u8), (6, 8, 7)] {
        let angle = (target - 1) as f32 * STEP;
        let (x, y) = (1.8 * angle.cos(), 1.8 * angle.sin());
        let mut rig = Animation::default();
        for _ in 0..60 {
            rig.update(0., 0.5, 0.016, 0);
        }
        let mut entered = Vec::new();
        for _ in 0..110 {
            rig.update(x, y, 0.016, 0);
            let region = rig.displayed_region.unwrap();
            if entered.last() != Some(&region) {
                entered.push(region);
            }
        }
        assert_eq!(entered, vec![first_via, via_out, target]);
        assert_eq!(rig.displayed_region, Some(target));
        let mut returned = Vec::new();
        for _ in 0..110 {
            rig.update(0., 0.5, 0.016, 0);
            let region = rig.displayed_region.unwrap();
            if returned.last() != Some(&region) {
                returned.push(region);
            }
            assert_eq!(rig.debug_region().0, 0);
        }
        assert_eq!(returned, vec![5, 0]);
        assert_eq!(rig.displayed_region, Some(0));
    }
}

#[test]
fn two_and_three_action_center_routes_share_one_total_time_budget() {
    for dt in [1. / 120., 1. / 60., 1. / 24.] {
        let mut durations = Vec::new();
        for target in [3u8, 4, 6, 7] {
            let mut rig = Animation::default();
            for _ in 0..60 {
                rig.update(0., 0.5, dt, 0);
            }
            let angle = (target - 1) as f32 * STEP;
            let point = (1.8 * angle.cos(), 1.8 * angle.sin());
            for (destination, (x, y)) in [(target, point), (0, (0., 0.5))] {
                let mut finished = None;
                for frame in 1..=(2.0 / dt).ceil() as usize {
                    rig.update(x, y, dt, 0);
                    if rig.displayed_region == Some(destination)
                        && rig.ground_route.is_none()
                        && rig.ground_transition.is_none()
                        && rig.side_transition.is_none()
                    {
                        finished = Some(frame as f32 * dt);
                        break;
                    }
                }
                let elapsed = finished.expect("compound route did not finish within two seconds");
                assert!(
                    (elapsed - 1.2).abs() <= 2. * dt + 0.001,
                    "route to {destination}, dt {dt}, took {elapsed}s instead of 1.2s at 1.25x"
                );
                durations.push(elapsed);
            }
        }
        let (min, max) = durations
            .iter()
            .fold((f32::INFINITY, 0f32), |(lo, hi), &t| (lo.min(t), hi.max(t)));
        assert!(
            max - min <= 2. * dt + 0.001,
            "compound route totals differ: {durations:?}"
        );
    }
}

#[test]
fn compressed_three_action_route_cancels_when_cursor_changes_destination() {
    let mut rig = Animation::default();
    for _ in 0..60 {
        rig.update(0., 0.5, 0.016, 0);
    }
    let a = 3. * STEP;
    for _ in 0..35 {
        rig.update(1.8 * a.cos(), 1.8 * a.sin(), 0.016, 0);
    }
    assert!(rig.ground_route.is_some());
    rig.update(1.8, 0., 0.016, 0);
    assert!(rig.ground_route.is_none());
    assert_eq!(rig.displayed_region, Some(1));
}

#[test]
fn center_to_all_requested_half_side_regions_is_direct_and_reversible() {
    for region in [1u8, 2, 8, 9] {
        let angle = (region - 1) as f32 * STEP;
        let (x, y) = (1.8 * angle.cos(), 1.8 * angle.sin());
        let mut rig = Animation::default();
        for _ in 0..60 {
            rig.update(0., 0.2, 0.016, 0);
        }
        let first = rig
            .update(x, y, 0.016, 0)
            .side_pose
            .expect("entry transition");
        assert_eq!(first.left, region >= 7);
        assert!(first.progress > 0. && first.progress < 1.);
        let mut progress = first.progress;
        for _ in 0..8 {
            let pose = rig.update(x, y, 0.016, 0).side_pose.unwrap();
            assert!(pose.progress > progress);
            progress = pose.progress;
        }
        let reverse = rig
            .update(0., 0.2, 0.016, 0)
            .side_pose
            .expect("reverse transition");
        assert!(reverse.progress < progress);
        for _ in 0..70 {
            rig.update(x, y, 0.016, 0);
        }
        let returning = rig
            .update(0., 0.2, 0.016, 0)
            .side_pose
            .expect("return transition");
        assert!(returning.progress < 1. && returning.progress > 0.);
    }
}

#[test]
fn center_and_front_ground_transition_in_both_directions() {
    let mut rig = Animation::default();
    for _ in 0..60 {
        rig.update(0., 0.2, 0.016, 0);
    }
    let mut progress = 0.;
    for _ in 0..20 {
        let pose = rig.update(0., 1.8, 0.016, 0).ground_pose.unwrap();
        assert_eq!(pose.edge, 0);
        assert!(pose.progress > progress);
        progress = pose.progress;
    }
    let reverse = rig.update(0., 0.2, 0.016, 0).ground_pose.unwrap();
    assert_eq!(reverse.edge, 0);
    assert!(reverse.progress < progress);
    for _ in 0..80 {
        rig.update(0., 1.8, 0.016, 0);
    }
    let mut progress = 1.;
    for _ in 0..20 {
        let pose = rig.update(0., 0.2, 0.016, 0).ground_pose.unwrap();
        assert_eq!(pose.edge, 0);
        assert!(pose.progress < progress);
        progress = pose.progress;
    }
}

#[test]
fn grounded_regions_use_new_side_midpoint_and_front_order() {
    for (region, edge, progress) in [
        (3u8, 5u8, 1.),
        (4, 2, 0.5),
        (5, 6, 1.),
        (6, 3, 0.5),
        (7, 7, 1.),
    ] {
        let angle = (region - 1) as f32 * STEP;
        let mut rig = Animation::default();
        let (x, y) = (1.8 * angle.cos(), 1.8 * angle.sin());
        let mut pose = RigPose::default();
        for _ in 0..220 {
            pose = rig.update(x, y, 0.016, 0);
        }
        let ground = pose.ground_pose.expect("grounded endpoint");
        assert_eq!(
            (ground.edge, ground.progress),
            (edge, progress),
            "region {region}"
        );
    }
    for (a, b, edge, from, to) in [
        (3, 4, 2, 0., 0.5),
        (4, 5, 2, 0.5, 1.),
        (5, 6, 3, 0., 0.5),
        (6, 7, 3, 0.5, 1.),
    ] {
        assert_eq!(Animation::ground_edge(Some(a), Some(b)), Some(edge));
        assert_eq!(Animation::ground_position(edge, Some(a)), Some(from));
        assert_eq!(Animation::ground_position(edge, Some(b)), Some(to));
        let point = |region: u8| {
            let angle = (region - 1) as f32 * STEP;
            (1.8 * angle.cos(), 1.8 * angle.sin())
        };
        let mut rig = Animation::default();
        let (ax, ay) = point(a);
        let (bx, by) = point(b);
        for _ in 0..220 {
            rig.update(ax, ay, 0.016, 0);
        }
        let mut moved = rig.update(bx, by, 0.016, 0).ground_pose.unwrap();
        for _ in 0..4 {
            moved = rig.update(bx, by, 0.016, 0).ground_pose.unwrap();
        }
        assert_eq!(moved.edge, edge);
        assert!(moved.progress > from && moved.progress <= to);
        let reversed = rig.update(ax, ay, 0.016, 0).ground_pose.unwrap();
        assert_eq!(reversed.edge, edge);
        assert!(reversed.progress < moved.progress);
    }
}

#[test]
fn outer_grounded_regions_share_requested_poses_and_connect_to_kneeling() {
    for (region, edge, progress) in [
        (18u8, 5u8, 1.),
        (19, 5, 1.),
        (20, 2, 0.5),
        (21, 11, 1.),
        (22, 3, 0.5),
        (23, 7, 1.),
        (24, 7, 1.),
    ] {
        let angle = (region - 17) as f32 * STEP;
        let (x, y) = (3.2 * angle.cos(), 3.2 * angle.sin());
        let mut rig = Animation::default();
        let mut pose = RigPose::default();
        for _ in 0..220 {
            pose = rig.update(x, y, 0.016, 0);
        }
        let ground = pose.ground_pose.expect("outer grounded pose");
        assert_eq!(
            (ground.edge, ground.progress),
            (edge, progress),
            "region {region}"
        );
        if region != 21 {
            assert!(
                pose.side_lean.abs() > 0.001,
                "outer region {region} should lean"
            );
        }
    }
    for (a, b, edge) in [
        (20, 21, 9),
        (21, 22, 10),
        (5, 21, 8),
        (19, 20, 2),
        (22, 23, 3),
    ] {
        assert_eq!(Animation::ground_edge(Some(a), Some(b)), Some(edge));
        assert_eq!(Animation::ground_edge(Some(b), Some(a)), Some(edge));
    }
    for (side, edge) in [(20u8, 9u8), (22, 10)] {
        let point = |region: u8| {
            let angle = (region - 17) as f32 * STEP;
            (3.2 * angle.cos(), 3.2 * angle.sin())
        };
        let mut rig = Animation::default();
        let (sx, sy) = point(side);
        let (cx, cy) = point(21);
        for _ in 0..100 {
            rig.update(sx, sy, 0.016, 0);
        }
        for _ in 0..5 {
            rig.update(cx, cy, 0.016, 0);
        }
        let forward = rig.update(cx, cy, 0.016, 0).ground_pose.unwrap();
        assert_eq!(forward.edge, edge);
        let backward = rig.update(sx, sy, 0.016, 0).ground_pose.unwrap();
        assert_eq!(backward.edge, edge);
        assert!(if side == 20 {
            backward.progress < forward.progress
        } else {
            backward.progress > forward.progress
        });
    }
}

#[test]
fn outer_side_neighbors_transition_directly_and_reverse_without_detours() {
    for (standing, grounded, edge) in [(17u8, 18u8, 12u8), (25, 24, 13)] {
        let point = |region: u8| {
            let angle = (region - 17) as f32 * STEP;
            (3.2 * angle.cos(), 3.2 * angle.sin())
        };
        let (sx, sy) = point(standing);
        let (gx, gy) = point(grounded);
        let mut rig = Animation::default();
        for _ in 0..140 {
            rig.update(sx, sy, 0.016, 0);
        }
        let mut progress = 0.;
        for _ in 0..12 {
            let pose = rig.update(gx, gy, 0.016, 0);
            assert_eq!(rig.displayed_region, Some(grounded));
            let transition = pose.ground_pose.expect("direct outer transition");
            assert_eq!(transition.edge, edge);
            assert!(transition.progress > progress);
            progress = transition.progress;
        }
        let reversed = rig.update(sx, sy, 0.016, 0).ground_pose.unwrap();
        assert_eq!(rig.displayed_region, Some(standing));
        assert_eq!(reversed.edge, edge);
        assert!(reversed.progress < progress);
        for _ in 0..100 {
            rig.update(gx, gy, 0.016, 0);
        }
        let return_pose = rig.update(sx, sy, 0.016, 0).ground_pose.unwrap();
        assert_eq!(return_pose.edge, edge);
        assert!(return_pose.progress < 1.);
        assert_eq!(rig.displayed_region, Some(standing));
    }
}

#[test]
fn upper_outer_neighbors_transition_directly_and_reverse_without_detours() {
    for (upper, side, edge) in [(26u8, 25u8, 14u8), (32, 17, 15)] {
        let point = |region: u8| {
            let angle = (region - 17) as f32 * STEP;
            (3.2 * angle.cos(), 3.2 * angle.sin())
        };
        let (ux, uy) = point(upper);
        let (sx, sy) = point(side);
        let mut rig = Animation::default();
        for _ in 0..160 {
            rig.update(ux, uy, 0.016, 0);
        }
        let mut progress = 0.;
        for _ in 0..12 {
            let pose = rig.update(sx, sy, 0.016, 0);
            assert_eq!(rig.displayed_region, Some(side));
            let transition = pose.ground_pose.expect("direct outer standing transition");
            assert_eq!(transition.edge, edge);
            assert!(transition.progress > progress);
            progress = transition.progress;
        }
        let reversed = rig.update(ux, uy, 0.016, 0).ground_pose.unwrap();
        assert_eq!((rig.displayed_region, reversed.edge), (Some(upper), edge));
        assert!(reversed.progress < progress);
        for _ in 0..100 {
            rig.update(sx, sy, 0.016, 0);
        }
        let returning = rig.update(ux, uy, 0.016, 0).ground_pose.unwrap();
        assert_eq!((rig.displayed_region, returning.edge), (Some(upper), edge));
        assert!(returning.progress < 1.);
    }
}

#[test]
fn grounded_front_keeps_head_down_when_cursor_is_still() {
    let mut rig = Animation::default();
    for _ in 0..200 {
        rig.update(0., 1.8, 0.016, 0);
    }
    for _ in 0..2000 {
        let pose = rig.update(0., 1.8, 0.016, 0);
        assert_eq!(pose.ground_pose.unwrap().edge, 6);
        assert_eq!(pose.head.direction, Some(4));
        assert!(pose.head_front_transition.is_none());
    }
    for _ in 0..200 {
        rig.update(0., 3.2, 0.016, 0);
    }
    for _ in 0..2000 {
        let pose = rig.update(0., 3.2, 0.016, 0);
        assert_eq!(pose.ground_pose.unwrap().edge, 11);
        assert_eq!(pose.head.direction, Some(4));
        assert!(pose.head_front_transition.is_none());
    }
}

#[test]
fn side_pose_transitions_connect_requested_distinct_poses() {
    let point = |region: u8| {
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
    };
    for (neighbor, side, left, edge) in [
        (0, 1, false, 0),
        (0, 16, false, 0),
        (32, 16, false, 1),
        (15, 16, false, 3),
        (17, 1, false, 2),
        (0, 9, true, 0),
        (0, 10, true, 0),
        (26, 10, true, 1),
        (11, 10, true, 3),
        (25, 9, true, 2),
    ] {
        let mut rig = Animation::default();
        let (nx, ny) = point(neighbor);
        let (sx, sy) = point(side);
        for _ in 0..80 {
            rig.update(nx, ny, 0.016, 0);
        }
        let mut progress = 0.;
        for _ in 0..12 {
            let frame = rig.update(sx, sy, 0.016, 0).side_pose.unwrap();
            assert_eq!((frame.left, frame.neighbor), (left, edge));
            assert!(frame.progress > progress);
            progress = frame.progress;
        }
        let reversed = rig.update(nx, ny, 0.016, 0).side_pose.unwrap();
        assert!(reversed.progress < progress);
        for _ in 0..80 {
            rig.update(sx, sy, 0.016, 0);
        }
        let frame = rig.update(nx, ny, 0.016, 0).side_pose.unwrap();
        assert!(frame.progress < 1.);
        assert_eq!((frame.left, frame.neighbor), (left, edge));
        for _ in 0..80 {
            rig.update(nx, ny, 0.016, 0);
        }
        if neighbor == 17 || neighbor == 25 {
            let settled = rig.update(nx, ny, 0.016, 0);
            assert!(
                settled.side_pose.is_none(),
                "outer endpoint must use its existing pose"
            );
            assert!(settled.down_stance.is_some());
            assert_eq!(settled.outer_side_tail, Some(left));
        } else if matches!(neighbor, 11 | 15 | 26 | 32) {
            for _ in 0..20 {
                let settled = rig.update(nx, ny, 0.016, 0);
                assert!(settled.side_pose.is_none());
                assert_eq!(
                    settled.body.direction,
                    Some(match neighbor {
                        26 => 9,
                        32 => 15,
                        11 => 11,
                        _ => 13,
                    })
                );
                assert!(
                    settled.body_transition.is_none(),
                    "authored arc resumed a hidden old torso turn"
                );
            }
        }
    }
    assert!(Animation::side_edge(Some(1), Some(2)).is_none());
    assert!(Animation::side_edge(Some(1), Some(16)).is_none());
    assert!(Animation::side_edge(Some(9), Some(10)).is_none());
    assert!(Animation::side_edge(Some(9), Some(7)).is_none());
}

#[test]
fn middle_side_neighbors_share_pose_and_smoothly_lean_toward_cursor() {
    for (regions, left) in [([1, 2], false), ([9, 8], true)] {
        let mut rig = Animation::default();
        let mut previous = 0f32;
        for region in regions {
            let angle = (region - 1) as f32 * STEP;
            let (x, y) = (1.8 * angle.cos(), 1.8 * angle.sin());
            for _ in 0..90 {
                let pose = rig.update(x, y, 0.016, 0);
                let side = pose.side_pose.expect("same half-side body");
                assert_eq!(side.left, left);
                assert_eq!(side.progress, 1.);
                assert!(pose.down_stance.is_none());
                assert!((pose.side_lean - previous).abs() < 0.006);
                previous = pose.side_lean;
            }
            assert!(if left {
                pose_sign_negative(previous, region != 9)
            } else {
                pose_sign_positive(previous, region != 1)
            });
        }
    }
    fn pose_sign_positive(value: f32, tilted: bool) -> bool {
        if tilted {
            value > 0.01
        } else {
            value.abs() < 0.001
        }
    }
    fn pose_sign_negative(value: f32, tilted: bool) -> bool {
        if tilted {
            value < -0.01
        } else {
            value.abs() < 0.001
        }
    }
}

#[test]
fn lower_ring_pose_map_keeps_crouch_and_quadruped_classes_distinct() {
    assert_eq!(Animation::lower_pose_target(0, 3), (2., 0.));
    assert_eq!(Animation::lower_pose_target(1, 4), (1., 0.));
    assert_eq!(Animation::lower_pose_target(1, 3), (1., 1.));
    assert_eq!(Animation::lower_pose_target(1, 2), (0., 2.));
    assert_eq!(Animation::lower_pose_target(1, 0), (2., 0.35));
    assert_eq!(Animation::lower_pose_target(2, 4), (0., 0.));
    assert_eq!(Animation::lower_pose_target(2, 3), (0., 1.));
    assert_eq!(Animation::lower_pose_target(2, 2), (0., 2.));
    assert_eq!(Animation::lower_pose_target(2, 0), (2., 4.));
}

#[test]
fn middle_upper_sides_use_a_small_front_lean() {
    for (direction, expected) in [(10., 11), (14., 13)] {
        let angle = direction * STEP;
        let (y, x) = angle.sin_cos();
        let mut rig = Animation::default();
        let mut pose = RigPose::default();
        for _ in 0..100 {
            pose = rig.update(1.8 * x, 1.8 * y, 0.016, 0);
        }
        assert_eq!(pose.body.direction, Some(expected));
    }
}

#[test]
fn frontal_gaze_sits_slightly_below_the_screen_center() {
    let mut rig = Animation::default();
    let mut pose = RigPose::default();
    for _ in 0..30 {
        pose = rig.update(0., 0., 0.016, 0);
    }
    assert!(pose.gaze.1 > 0.08 && pose.gaze.1 < 0.20);
}

#[test]
fn idle_stealth_looks_leave_body_facing_the_same_direction() {
    let mut rig = Animation::default();
    let mut looked_forward = false;
    let mut looked_opposite = false;
    let mut pose = RigPose::default();
    for _ in 0..150 {
        pose = rig.update(3.6, 0.90, 0.016, 0);
    }
    let body = pose.body.direction;
    for _ in 0..1650 {
        pose = rig.update(3.6, 0.90, 0.016, 0);
        if pose.head_front_transition.is_some() && pose.body.direction.is_some() {
            looked_forward = true;
        }
        let projection = pose.gaze.0 * (-1.8 / 1.8556) + pose.gaze.1 * (-0.45 / 1.8556);
        if projection > 0.22 {
            looked_opposite = true;
        }
        assert_eq!(pose.body.direction, body);
    }
    assert!(looked_forward || looked_opposite);
}

#[test]
fn stealth_gestures_preserve_the_body_and_include_front_blink_and_reverse_glance() {
    let mut saw_front_blink = false;
    let mut saw_reverse_glance = false;
    for seed in 1..=2 {
        let mut rig = Animation {
            rng: seed,
            still_time: 2.,
            last_cursor: Some((3.6, 0.30)),
            next_stealth: 100.,
            stealth_kind: seed as u8,
            stealth_until: 10.,
            stealth_glance: (-0.33, -0.08),
            blink_started: 0.64,
            ..Default::default()
        };
        rig.head.pose.direction = Some(0);
        rig.body.pose.direction = Some(1);
        rig.history.push_back((
            0.,
            Aim {
                direction: Some(0),
                residual: 0.,
            },
            Aim {
                direction: Some(1),
                residual: 0.,
            },
        ));
        rig.time = 0.5;
        let before = rig.body.pose.direction;
        for _ in 0..100 {
            let pose = rig.update(3.6, 0.30, 0.016, 0);
            assert_eq!(pose.body.direction, before);
            saw_front_blink |= pose.blink > 0.25
                && (pose.head_front_transition.is_some()
                    || pose.head.direction == Some(12)
                    || pose.head.direction.is_none());
            let projection = pose.gaze.0 * (-1.8 / 1.8556) + pose.gaze.1 * (-0.45 / 1.8556);
            saw_reverse_glance |= projection > 0.14;
        }
        if saw_front_blink && saw_reverse_glance {
            break;
        }
    }
    assert!(saw_front_blink);
    assert!(saw_reverse_glance);
}

#[test]
fn eyes_then_head_then_torso() {
    // Measure cursor-follow latency independently of random idle looks.
    // At faster playback the warm-up can otherwise trigger a stealth
    // gesture, whose separate return-to-front channel owns the head.
    let mut rig = Animation {
        next_stealth: 100.,
        ..Default::default()
    };
    for _ in 0..125 {
        rig.update(4., 0., 0.016, 0);
    }
    let first = rig.update(-4., 0., 0.016, 0);
    assert!(first.gaze.0 < 1.0);
    assert_eq!(
        (first.head.direction, first.body.direction),
        (Some(0), Some(0))
    );
    let mut pose = first;
    for _ in 0..8 {
        pose = rig.update(-4., 0., 0.016, 0);
    }
    assert!(pose.head.direction != Some(0) || pose.head_transition.is_some());
    assert_eq!(pose.body.direction, Some(0));
    for _ in 0..165 {
        pose = rig.update(-4., 0., 0.016, 0);
    }
    assert_eq!(
        (pose.head.direction, pose.body.direction),
        (Some(8), Some(8))
    );
    for _ in 0..200 {
        pose = rig.update(0., 0., 0.016, 0);
    }
    assert_eq!((pose.head.direction, pose.body.direction), (None, None));
}
#[test]
fn head_turn_reverses_at_current_frame_and_retargets_without_queueing() {
    for edge in 0..DIRECTIONS {
        let mut follower = Follower::default();
        follower.pose.direction = Some(edge);
        let right = Aim {
            direction: Some((edge + 1) % DIRECTIONS),
            residual: 0.,
        };
        let left = Aim {
            direction: Some(edge),
            residual: 0.,
        };
        follower.advance(right, 1., 0.025, true);
        let first = follower.transition.unwrap().progress;
        follower.advance(right, 1.05, 0.025, true);
        let middle = follower.transition.unwrap().progress;
        assert!(middle > first);
        follower.advance(left, 1.10, 0.025, true);
        assert!(follower.transition.unwrap().progress < middle);
        follower.advance(left, 1.15, 0.025, true);
        assert_eq!(follower.pose.direction, Some(edge));
        assert!(follower.transition.is_none());
    }
}

#[test]
fn upper_neighbour_turn_from_front_uses_the_adjacent_pose() {
    for target in [11, 13] {
        let mut follower = Follower::default();
        follower.advance(
            Aim {
                direction: Some(target),
                residual: 0.,
            },
            0.1,
            0.016,
            true,
        );
        assert_eq!(follower.pose.direction, Some(12));
        let transition = follower
            .transition
            .expect("turn should use the neighbouring cel");
        assert_eq!(transition.from, if target == 11 { 11 } else { 12 });
        assert!(transition.progress > 0. && transition.progress < 1.);
    }
}

#[test]
fn crouch_transition_can_reverse_on_both_sides() {
    for edge in 0..DIRECTIONS {
        let mut follower = Follower::default();
        follower.pose.direction = Some(edge);
        let next = Aim {
            direction: Some((edge + 1) % DIRECTIONS),
            residual: 0.,
        };
        let origin = Aim {
            direction: Some(edge),
            residual: 0.,
        };
        follower.advance(next, 1., 0.02, false);
        follower.advance(next, 1.05, 0.02, false);
        let halfway = follower.transition.unwrap().progress;
        follower.advance(origin, 1.10, 0.02, false);
        assert!(follower.transition.unwrap().progress < halfway);
        follower.advance(origin, 1.15, 0.02, false);
        assert!(follower.transition.is_none());
        assert_eq!(follower.pose.direction, Some(edge));
    }
}

#[test]
fn all_directions_and_boundary_hysteresis() {
    for i in 0..16 {
        let (y, x) = (i as f32 * STEP).sin_cos();
        assert_eq!(Aim::from_cursor(x, y, None).direction, Some(i));
    }
    for (deg, expected) in [(12f32, 0), (13., 1), (-13., 15)] {
        let (y, x) = deg.to_radians().sin_cos();
        assert_eq!(Aim::from_cursor(x, y, Some(0)).direction, Some(expected));
    }
}
