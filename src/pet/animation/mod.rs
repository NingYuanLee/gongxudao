//! Independent animation channels; angles are in radians and time in seconds.
use crate::config::{
    follow::{Motion, Motions},
    settings::PLAYBACK_SPEED,
};
use std::{
    collections::VecDeque,
    f32::consts::{PI, TAU},
};
pub const DIRECTIONS: usize = 16;
pub const STEP: f32 = TAU / DIRECTIONS as f32;
pub const INNER_RADIUS: f32 = 1.24;
pub const MIDDLE_RADIUS: f32 = 2.48;

#[derive(Clone, Copy, Default)]
struct Aim {
    direction: Option<usize>,
    residual: f32,
}
impl Aim {
    fn from_cursor(x: f32, y: f32, previous: Option<usize>) -> Self {
        if x.hypot(y) < if previous.is_some() { 0.055 } else { 0.09 } {
            return Self::default();
        }
        let angle = y.atan2(x);
        let difference = |id: usize| (angle - id as f32 * STEP + PI).rem_euclid(TAU) - PI;
        let nearest = ((angle / STEP).round() as i32).rem_euclid(DIRECTIONS as i32) as usize;
        let direction = previous
            .filter(|&id| difference(id).abs() < STEP * 0.5 + 1.5f32.to_radians())
            .unwrap_or(nearest);
        Self {
            direction: Some(direction),
            residual: (difference(direction) / (STEP * 0.5)).clamp(-1., 1.),
        }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Turn {
    pub direction: Option<usize>,
    pub offset: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transition {
    pub from: usize,
    pub progress: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrontTransition {
    pub from: usize,
    pub progress: f32,
}

fn center_body_pose(t: FrontTransition) -> (Turn, Option<Transition>) {
    // Middle 10/16 now use SidePose's half-side body arc. Only the
    // unchanged 11..15 middle sectors use these frontal lean cels.
    let transition = match t.from {
        10..=11 => Some(Transition {
            from: 11,
            progress: 1. - t.progress,
        }),
        13..=14 => Some(Transition {
            from: 12,
            progress: t.progress,
        }),
        _ => None,
    };
    (
        Turn {
            direction: Some(12),
            offset: 0.,
        },
        transition,
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidePose {
    pub left: bool,
    pub neighbor: u8,  // 0: center; 1: outer 26/32; 2: outer 17/25; 3: middle 11/15
    pub progress: f32, // zero = neighbor, one = new half-turned pose
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundPose {
    pub edge: u8, // transition or endpoint; atlas layout is defined in posture.rs
    pub progress: f32,
}

#[derive(Clone, Copy)]
struct GroundRoute {
    via: u8,
    next: Option<u8>,
    destination: u8,
    via_duration: f32,
    next_duration: f32,
    last_duration: f32,
    playback_rate: f32,
    elapsed: f32,
}

impl GroundRoute {
    fn new(previous: Option<u8>, via: u8, next: Option<u8>, destination: u8) -> Self {
        // Center/ground compound gestures share the existing two-action
        // budget. More actions get shorter frame intervals, not extra waits.
        let durations = match (previous, destination) {
            (Some(0), 3 | 7) => Some((0.55, 0., 0.95)),
            (Some(0), 4 | 6) => Some((0.55, 0.95, 0.65)),
            (Some(3 | 7), 0) => Some((0.95, 0., 0.55)),
            (Some(4 | 6), 0) => Some((0.65, 0., 0.65)),
            _ => None,
        };
        let (via_duration, next_duration, last_duration, playback_rate) =
            if let Some((a, b, c)) = durations {
                (a, b, c, (a + b + c) / 1.50)
            } else {
                let a = if matches!(
                    (previous, via),
                    (Some(2), 3) | (Some(8), 7) | (Some(3), 2) | (Some(7), 8)
                ) {
                    1.08
                } else {
                    0.72
                };
                (
                    a,
                    if next.is_some() { 1.08 } else { 0. },
                    if next.is_some() { 0.80 } else { 0.78 },
                    1.,
                )
            };
        Self {
            via,
            next,
            destination,
            via_duration,
            next_duration,
            last_duration,
            playback_rate,
            elapsed: 0.,
        }
    }
}

#[derive(Default)]
struct Follower {
    pose: Turn,
    next_step: f32,
    transition: Option<Transition>,
    front_transition: Option<FrontTransition>,
}
impl Follower {
    fn advance(&mut self, target: Aim, time: f32, dt: f32, head: bool) {
        // The neutral torso uses cel 12. Move through adjacent poses to or from
        // that cel when moving across the distance boundary.
        let mut target = target;
        if !head {
            if self.pose.direction.is_none() && target.direction.is_some() {
                self.pose.direction = Some(12);
            } else if target.direction.is_none()
                && self.pose.direction.is_some()
                && (self.pose.direction != Some(12) || self.transition.is_some())
            {
                target.direction = Some(12);
            }
        }
        if head {
            if let Some(mut transition) = self.front_transition {
                // While leaving the front, finish this turn if the pointer
                // enters another sector. Then track it along adjacent cels.
                let returning_to_source = target.direction == Some(transition.from)
                    || (self.pose.direction.is_none() && target.direction.is_some());
                let goal = if returning_to_source { 0. } else { 1. };
                let step = dt / 0.36;
                transition.progress = if goal > transition.progress {
                    (transition.progress + step).min(1.)
                } else {
                    (transition.progress - step).max(0.)
                };
                if transition.progress >= 1. {
                    self.pose.direction = None;
                    self.front_transition = None;
                } else if transition.progress <= 0. {
                    self.pose.direction = Some(transition.from);
                    self.front_transition = None;
                    self.next_step = time;
                } else {
                    self.front_transition = Some(transition);
                }
                return;
            }
            if self.transition.is_none()
                && self.pose.direction.is_some()
                && target.direction.is_none()
            {
                self.front_transition = Some(FrontTransition {
                    from: self.pose.direction.unwrap(),
                    progress: 0.,
                });
                self.advance(target, time, dt, head);
                return;
            }
            if self.pose.direction.is_none() {
                match target.direction {
                    Some(11..=13) => {
                        // Start near the straight-up cel so the subtle adjacent
                        // head-turn frames are used when the pointer enters the
                        // upper-left and upper-right sectors from the front.
                        self.pose.direction = Some(12);
                        self.next_step = time;
                    }
                    Some(direction) => {
                        self.front_transition = Some(FrontTransition {
                            from: direction,
                            progress: 1.,
                        });
                        self.advance(target, time, dt, head);
                        return;
                    }
                    None => {}
                }
            }
        }
        if let Some(mut transition) = self.transition {
            let to = (transition.from + 1) % DIRECTIONS;
            let goal = match target.direction {
                Some(id) => {
                    let distance = (id + DIRECTIONS - transition.from) % DIRECTIONS;
                    if distance == 0 || distance > DIRECTIONS / 2 {
                        0.
                    } else {
                        1.
                    }
                }
                None => {
                    if transition.progress < 0.5 {
                        0.
                    } else {
                        1.
                    }
                }
            };
            let remaining = target.direction.map_or(1, |id| {
                let endpoint = if goal == 1. { to } else { transition.from };
                let sectors = (id + DIRECTIONS - endpoint) % DIRECTIONS;
                1 + sectors.min(DIRECTIONS - sectors)
            });
            let base = if head {
                0.50
            } else if matches!(transition.from, 0 | 7) {
                0.78
            } else {
                0.54
            };
            let duration = base / remaining as f32;
            transition.progress = if goal > transition.progress {
                (transition.progress + dt / duration).min(1.)
            } else {
                (transition.progress - dt / duration).max(0.)
            };
            if transition.progress == 0. || transition.progress == 1. {
                self.pose.direction = Some(if transition.progress == 0. {
                    transition.from
                } else {
                    to
                });
                self.transition = None;
                self.next_step = time;
            } else {
                self.transition = Some(transition);
            }
            return;
        }
        if self.pose.direction != target.direction && time >= self.next_step {
            match (self.pose.direction, target.direction) {
                (Some(from), Some(to)) => {
                    let n = (to + DIRECTIONS - from) % DIRECTIONS;
                    let clockwise = n <= DIRECTIONS / 2;
                    let edge = if clockwise {
                        from
                    } else {
                        (from + DIRECTIONS - 1) % DIRECTIONS
                    };
                    self.transition = Some(Transition {
                        from: edge,
                        progress: if clockwise { 0. } else { 1. },
                    });
                    self.advance(target, time, dt, head);
                    return;
                }
                (_, to) => self.pose.direction = to,
            }
            self.next_step = time + if head { 0.035 } else { 0.055 };
        }
        let residual = if self.pose.direction == target.direction {
            target.residual
        } else {
            0.
        };
        self.pose.offset += (residual - self.pose.offset) * (1. - (-dt * 12.).exp());
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RigPose {
    pub gaze: (f32, f32),
    pub head: Turn,
    pub head_transition: Option<Transition>,
    pub head_front_transition: Option<FrontTransition>,
    pub center_head_transition: Option<FrontTransition>,
    pub side_pose: Option<SidePose>,
    pub ground_pose: Option<GroundPose>,
    pub side_lean: f32,
    pub body_transition: Option<Transition>,
    pub body: Turn,
    pub ears: [f32; 2],
    pub tail: f32,
    // Side-facing outer zones need an explicit tail direction. Their bodies
    // use the down-pose atlas, whose generic direction is otherwise front.
    pub outer_side_tail: Option<bool>, // true: pet faces left
    pub breath: f32,
    pub tuft_twitch: f32,
    pub whisker_breeze: f32,
    pub scarf_breeze: f32,
    pub nose_twitch: f32,
    pub blink: f32,
    pub down_stance: Option<f32>,
    pub down_turn: Option<f32>,
}

impl Default for RigPose {
    fn default() -> Self {
        Self {
            gaze: (0., 0.),
            head: Turn::default(),
            head_transition: None,
            head_front_transition: None,
            center_head_transition: None,
            side_pose: None,
            ground_pose: None,
            side_lean: 0.,
            body: Turn::default(),
            body_transition: None,
            ears: [0.; 2],
            tail: 0.,
            outer_side_tail: None,
            breath: 0.,
            tuft_twitch: 0.,
            whisker_breeze: 0.,
            scarf_breeze: 0.,
            nose_twitch: 0.,
            blink: 0.,
            down_stance: None,
            down_turn: None,
        }
    }
}

#[derive(Default)]
pub struct Animation {
    motions: Motions,
    time: f32,
    playback_speed: Option<f32>,
    history: VecDeque<(f32, Aim, Aim)>,
    zone: Option<u8>,
    debug_direction: Option<usize>,
    center_transition: Option<FrontTransition>,
    side_transition: Option<SidePose>,
    ground_transition: Option<GroundPose>,
    ground_route: Option<GroundRoute>,
    displayed_region: Option<u8>,
    side_lean: f32,
    head: Follower,
    body: Follower,
    gaze: (f32, f32),
    down_stance: f32,
    down_turn: f32,
    last_cursor: Option<(f32, f32)>,
    still_time: f32,
    glance_target: (f32, f32),
    glance_until: f32,
    next_glance: f32,
    stealth_kind: u8,
    stealth_until: f32,
    next_stealth: f32,
    stealth_glance: (f32, f32),
    blink_started: f32,
    next_blink: f32,
    rng: u32,
    tuft_started: f32,
    next_tuft: f32,
    tuft_sign: f32,
    tail_phase: f32,
    tail_amplitude: f32,
    twitch_time: f32,
    twitch_side: usize,
    next_twitch: f32,
    detail_current: [f32; 4],
    detail_target: [f32; 4],
    detail_next: [f32; 4],
}
impl Animation {
    pub(crate) fn set_motions(&mut self, motions: Motions) {
        if !motions.enabled(Motion::Peek) {
            self.stealth_until = self.time;
            self.stealth_kind = 0;
            self.next_stealth = 0.;
        }
        self.motions = motions;
    }
    pub(super) fn reset_cursor_gestures(&mut self) {
        self.still_time = 0.;
        self.stealth_kind = 0;
        self.stealth_until = self.time;
        self.glance_target = (0., 0.);
        self.glance_until = self.time;
        self.next_stealth = 0.;
        self.next_glance = 0.;
    }

    pub(super) fn update_front(&mut self, dt: f32, mood: usize) -> RigPose {
        self.update_attention(None, dt, mood)
    }

    pub fn playback_speed(&self) -> f32 {
        self.playback_speed.unwrap_or(PLAYBACK_SPEED)
    }

    pub fn set_playback_speed(&mut self, speed: f32) {
        if speed.is_finite() && (0.5..=3.0).contains(&speed) {
            self.playback_speed = Some(speed);
        }
    }

    fn random(&mut self) -> f32 {
        if self.rng == 0 {
            self.rng = 0x7A31_4D29;
        }
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng as f32 / u32::MAX as f32
    }

    fn zone(&mut self, radius: f32) -> u8 {
        // Radius is measured in pet window widths, independent of display DPI.
        let inner_limit = INNER_RADIUS
            + match self.zone {
                Some(0) => 0.08,
                Some(_) => -0.08,
                None => 0.,
            };
        let middle_limit = MIDDLE_RADIUS
            + match self.zone {
                Some(2) => -0.16,
                Some(_) => 0.16,
                None => 0.,
            };
        let next = if radius < inner_limit {
            0
        } else if radius < middle_limit {
            1
        } else {
            2
        };
        self.zone = Some(next);
        next
    }

    pub fn debug_region(&self) -> (u8, Option<usize>) {
        (self.zone.unwrap_or(0), self.debug_direction)
    }

    pub(crate) fn peeking(&self) -> bool {
        self.stealth_kind == 1 && self.time < self.stealth_until
    }

    fn lower_pose_target(zone: u8, direction: usize) -> (f32, f32) {
        if zone == 0 {
            // The center is directionless: face forward, standing straight.
            return (2., 0.);
        }
        let offset = direction.abs_diff(4).min(4) as f32;
        let side = if direction < 4 { 1. } else { -1. };
        if zone == 1 {
            // Middle ring: down is half-crouched; down-diagonal is
            // quadrupedal; forward-diagonal returns to a subtle front lean.
            let stance = match offset as usize {
                0 | 1 => 1.,
                2 => 0.,
                _ => 2.,
            };
            let turn = if offset >= 3. {
                side * 0.35
            } else {
                side * offset
            };
            (stance, turn)
        } else {
            // Outer ring: full crouch → side crouch → two distinct
            // quadrupedal headings → raised-paw profile stand.
            let stance = match offset as usize {
                0..=2 => 0.,
                3 => 1.,
                _ => 2.,
            };
            (stance, side * offset)
        }
    }

    fn region_id(zone: Option<u8>, direction: Option<usize>) -> Option<u8> {
        match zone {
            Some(0) => Some(0),
            Some(1) => direction.map(|d| d as u8 + 1),
            Some(2) => direction.map(|d| d as u8 + 17),
            _ => None,
        }
    }

    fn side_edge(a: Option<u8>, b: Option<u8>) -> Option<(bool, u8)> {
        match (a?, b?) {
            (0, 1) | (1, 0) => Some((false, 0)),
            (0, 2) | (2, 0) => Some((false, 0)),
            (0, 16) | (16, 0) => Some((false, 0)),
            (0, 10) | (10, 0) => Some((true, 0)),
            (16, 32) | (32, 16) => Some((false, 1)),
            (10, 26) | (26, 10) => Some((true, 1)),
            (15, 16) | (16, 15) => Some((false, 3)),
            (10, 11) | (11, 10) => Some((true, 3)),
            (0, 9) | (9, 0) => Some((true, 0)),
            (0, 8) | (8, 0) => Some((true, 0)),
            (1, 17) | (17, 1) => Some((false, 2)),
            (9, 25) | (25, 9) => Some((true, 2)),
            _ => None,
        }
    }

    fn grounded_region(region: u8) -> u8 {
        match region {
            18 | 19 => 3,
            20 => 4,
            22 => 6,
            23 | 24 => 7,
            _ => region,
        }
    }

    fn ground_edge(a: Option<u8>, b: Option<u8>) -> Option<u8> {
        let (raw_a, raw_b) = (a?, b?);
        match (raw_a.min(raw_b), raw_a.max(raw_b)) {
            (17, 18) => return Some(12),
            (24, 25) => return Some(13),
            (25, 26) => return Some(14),
            (17, 32) => return Some(15),
            _ => (),
        }
        let (a, b) = (Self::grounded_region(raw_a), Self::grounded_region(raw_b));
        match (a.min(b), a.max(b)) {
            (0, 5) => Some(0),
            (2, 3) => Some(1),
            (3, 4) | (4, 5) | (3, 5) => Some(2),
            (5, 6) | (6, 7) | (5, 7) => Some(3),
            (7, 8) => Some(4),
            (5, 21) => Some(8),
            (4, 21) => Some(9),
            (6, 21) => Some(10),
            _ => None,
        }
    }

    fn ground_position(edge: u8, region: Option<u8>) -> Option<f32> {
        match (edge, Self::grounded_region(region?)) {
            (0, 0) | (1, 2) | (2, 3) | (3, 5) | (4, 8) => Some(0.),
            (2, 4) | (3, 6) => Some(0.5),
            (0, 5) | (1, 3) | (2, 5) | (3, 7) | (4, 7) => Some(1.),
            (8, 5) | (9, 4) | (10, 21) => Some(0.),
            (8, 21) | (9, 21) | (10, 6) => Some(1.),
            (12, 17) | (13, 25) => Some(0.),
            (12, 3) | (13, 7) => Some(1.),
            (14, 26) | (15, 32) => Some(0.),
            (14, 25) | (15, 17) => Some(1.),
            _ => None,
        }
    }

    pub fn update(&mut self, x: f32, y: f32, dt: f32, mood: usize) -> RigPose {
        self.update_attention(Some((x, y)), dt, mood)
    }

    fn update_attention(&mut self, cursor: Option<(f32, f32)>, dt: f32, mood: usize) -> RigPose {
        // 通知与情景沿用回正路线，只有跟随模式接收指针目标。
        let (x, y) = cursor.unwrap_or((0., 0.));
        // Scale once at the animation boundary. Routes, follow delays,
        // interpolation, blinks and independent detail channels stay in sync.
        let dt = dt * self.playback_speed();
        let motions = if cursor.is_some() {
            self.motions
        } else {
            Motions::default()
        };
        self.time += dt;
        let now = self.time;
        let previous_head = self.history.back().and_then(|entry| entry.1.direction);
        let previous_body = self.history.back().and_then(|entry| entry.2.direction);
        let mut raw_head = Aim::from_cursor(x, y, previous_head);
        let mut raw_body = Aim::from_cursor(x, y, previous_body);
        self.debug_direction = raw_head.direction;
        // The lower half of the cursor arc has its own connected pose strip:
        // front crouch → down-facing quadruped → forward quadruped → profile.
        let actual_zone = self.zone(x.hypot(y));
        let actual_region = Self::region_id(Some(actual_zone), raw_head.direction);
        let previous_region = self.displayed_region;
        if self.ground_route.is_none() {
            let via = match (previous_region, actual_region) {
                (Some(0), Some(3)) => Some((2, None)),
                (Some(0), Some(4)) => Some((2, Some(3))),
                (Some(0), Some(7)) => Some((8, None)),
                (Some(0), Some(6)) => Some((8, Some(7))),
                (Some(3), Some(0)) => Some((2, None)),
                (Some(7), Some(0)) => Some((8, None)),
                (Some(4), Some(0)) | (Some(6), Some(0)) => Some((5, None)),
                (Some(4), Some(6)) | (Some(6), Some(4)) => Some((5, None)),
                (Some(2), Some(4)) | (Some(4), Some(2)) => Some((3, None)),
                (Some(8), Some(6)) | (Some(6), Some(8)) => Some((7, None)),
                (Some(3), Some(6)) => Some((4, Some(5))),
                (Some(7), Some(4)) => Some((6, Some(5))),
                (Some(3), Some(7)) => Some((4, Some(5))),
                (Some(7), Some(3)) => Some((6, Some(5))),
                (Some(4), Some(7)) => Some((5, Some(6))),
                (Some(6), Some(3)) => Some((5, Some(4))),
                (Some(0), Some(21)) | (Some(21), Some(0)) => Some((5, None)),
                _ => match (
                    previous_region.map(Self::grounded_region),
                    actual_region.map(Self::grounded_region),
                ) {
                    (Some(3), Some(21)) => Some((4, None)),
                    (Some(7), Some(21)) => Some((6, None)),
                    (Some(21), Some(3)) => Some((4, None)),
                    (Some(21), Some(7)) => Some((6, None)),
                    _ => None,
                },
            };
            if let (Some((via, next)), Some(destination)) = (via, actual_region) {
                let canonical_previous = previous_region.map(Self::grounded_region);
                self.ground_route =
                    Some(GroundRoute::new(canonical_previous, via, next, destination));
            }
        }
        if self
            .ground_route
            .is_some_and(|route| actual_region != Some(route.destination))
        {
            self.ground_route = None;
        }
        let mut region = actual_region;
        let mut motion_dt = dt;
        if let Some(mut route) = self.ground_route {
            motion_dt = dt * route.playback_rate;
            route.elapsed += motion_dt;
            if route.elapsed < route.via_duration {
                region = Some(route.via);
            } else if route.next.is_some()
                && route.elapsed < route.via_duration + route.next_duration
            {
                region = route.next;
            }
            let end = route.via_duration + route.next_duration + route.last_duration;
            if route.elapsed >= end {
                self.ground_route = None;
            } else {
                self.ground_route = Some(route);
            }
        }
        self.displayed_region = region;
        let previous_zone = previous_region.map(|r| {
            if r == 0 {
                0
            } else if r <= 16 {
                1
            } else {
                2
            }
        });
        let prior_direction = previous_region.and_then(|r| {
            if r == 0 {
                None
            } else if r <= 16 {
                Some((r - 1) as usize)
            } else {
                Some((r - 17) as usize)
            }
        });
        let zone = region
            .map(|r| {
                if r == 0 {
                    0
                } else if r <= 16 {
                    1
                } else {
                    2
                }
            })
            .unwrap_or(actual_zone);
        if region != actual_region {
            if let Some(r) = region.filter(|r| *r > 0) {
                let direction = if r <= 16 {
                    (r - 1) as usize
                } else {
                    (r - 17) as usize
                };
                raw_head = Aim {
                    direction: Some(direction),
                    residual: 0.,
                };
                raw_body = raw_head;
            }
        }
        let lower_pose_active = raw_head.direction.is_some_and(|direction| direction <= 8)
            && (y > 0.03 || matches!(raw_head.direction, Some(0 | 8)) || region != actual_region);
        if self.ground_transition.is_none() {
            if let Some(edge) = Self::ground_edge(previous_region, region) {
                self.ground_transition = Some(GroundPose {
                    edge,
                    progress: Self::ground_position(edge, previous_region).unwrap(),
                });
            }
        }
        if let Some(mut t) = self.ground_transition {
            let goal = Self::ground_position(t.edge, region);
            if let Some(goal) = goal {
                // Give the two-stage forward lean and paw landing enough
                // time to be seen without elongating the forelimbs.
                // Edges 2 and 3 span two region intervals; each half gets
                // the same time as an ordinary adjacent-region transition.
                let duration = if matches!(t.edge, 1 | 4 | 12 | 13) {
                    0.95
                } else if matches!(t.edge, 2 | 3) {
                    1.30
                } else {
                    0.65
                };
                let step = motion_dt / duration;
                t.progress = if goal > t.progress {
                    (t.progress + step).min(goal)
                } else {
                    (t.progress - step).max(goal)
                };
                self.ground_transition = if t.progress == goal { None } else { Some(t) };
            } else {
                self.ground_transition = None;
            }
        }
        let ground_pose =
            self.ground_transition
                .or_else(|| match region.map(Self::grounded_region) {
                    Some(3) => Some(GroundPose {
                        edge: 5,
                        progress: 1.,
                    }),
                    Some(4) => Some(GroundPose {
                        edge: 2,
                        progress: 0.5,
                    }),
                    Some(5) => Some(GroundPose {
                        edge: 6,
                        progress: 1.,
                    }),
                    Some(6) => Some(GroundPose {
                        edge: 3,
                        progress: 0.5,
                    }),
                    Some(7) => Some(GroundPose {
                        edge: 7,
                        progress: 1.,
                    }),
                    Some(21) => Some(GroundPose {
                        edge: 11,
                        progress: 1.,
                    }),
                    _ => None,
                });
        let mut settle_profile_stand = false;
        if self.side_transition.is_none() {
            if let Some((left, neighbor)) = Self::side_edge(previous_region, region) {
                let side_id = if left { 9 } else { 1 };
                self.side_transition = Some(SidePose {
                    left,
                    neighbor,
                    progress: if previous_region == Some(side_id)
                        || (left && matches!(previous_region, Some(7..=10)))
                        || (!left && matches!(previous_region, Some(2 | 3 | 16)))
                    {
                        1.
                    } else {
                        0.
                    },
                });
            }
        }
        if let Some(mut t) = self.side_transition {
            let neighbor_id = match (t.neighbor, t.left) {
                (0, _) => 0,
                (1, true) => 26,
                (1, false) => 32,
                (3, true) => 11,
                (3, false) => 15,
                (2, true) => 25,
                (2, false) => 17,
                _ => 0,
            };
            let same_side = if t.left {
                matches!(region, Some(8..=10))
            } else {
                matches!(region, Some(1..=2 | 16))
            };
            let goal = if same_side {
                Some(1.)
            } else if region == Some(neighbor_id) {
                Some(0.)
            } else {
                None
            };
            if let Some(goal) = goal {
                let step = motion_dt / 0.55;
                t.progress = if goal > t.progress {
                    (t.progress + step).min(1.)
                } else {
                    (t.progress - step).max(0.)
                };
                self.side_transition = if t.progress == goal {
                    if goal == 0. && matches!(t.neighbor, 1 | 3) {
                        // The authored arc owns the complete turn. Do not
                        // resume an older hidden torso turn on its last frame.
                        self.body = Follower::default();
                        self.body.pose.direction = Some(match (t.neighbor, t.left) {
                            (1, true) => 9,
                            (1, false) => 15,
                            (3, true) => 11,
                            _ => 13,
                        });
                    }
                    if goal == 0. && t.neighbor == 2 {
                        // The side arc already landed on the full-profile
                        // key. Snap the smoothed standing yaw to the region
                        // target on this frame; otherwise it still lags
                        // below the profile threshold and briefly shows the
                        // intermediate upright turn cels before settling.
                        settle_profile_stand = true;
                    }
                    None
                } else {
                    Some(t)
                };
            } else {
                self.side_transition = None;
            }
        }
        let side_pose = if ground_pose.is_some() {
            None
        } else {
            self.side_transition.or(match region {
                Some(1..=2 | 16) => Some(SidePose {
                    left: false,
                    neighbor: 0,
                    progress: 1.,
                }),
                Some(8..=10) => Some(SidePose {
                    left: true,
                    neighbor: 0,
                    progress: 1.,
                }),
                _ => None,
            })
        };
        let lean_target = match region {
            Some(2) => 0.025,
            Some(3) => 0.045,
            Some(8) => -0.025,
            Some(7) => -0.045,
            Some(18) => 0.020,
            Some(19) => 0.012,
            Some(20) => 0.008,
            Some(22) => -0.008,
            Some(23) => -0.012,
            Some(24) => -0.020,
            _ => 0.,
        };
        self.side_lean += (lean_target - self.side_lean) * (1. - (-dt * 5.).exp());
        if self.center_transition.is_none() {
            let direction = if previous_zone == Some(0) && zone == 1 {
                raw_head
                    .direction
                    .filter(|d| (9..=15).contains(d) || (2..=6).contains(d) || *d == 0 || *d == 8)
                    .map(|d| (d, 0.))
            } else if previous_zone == Some(1) && zone == 0 {
                prior_direction
                    .filter(|d| (9..=15).contains(d) || (2..=6).contains(d) || *d == 0 || *d == 8)
                    .map(|d| (d, 1.))
            } else {
                None
            };
            if let Some((from, progress)) = direction {
                self.center_transition = Some(FrontTransition { from, progress });
            }
        }
        if let Some(mut transition) = self.center_transition {
            let goal = if zone == 0 { 0. } else { 1. };
            let step = motion_dt / 0.50;
            transition.progress = if goal > transition.progress {
                (transition.progress + step).min(1.)
            } else {
                (transition.progress - step).max(0.)
            };
            if transition.progress == goal {
                self.center_transition = None;
                self.head = Follower::default();
                self.body = Follower::default();
                if goal == 1. {
                    self.head.pose.direction = Some(transition.from);
                    self.body.pose.direction = match transition.from {
                        10..=11 => Some(11),
                        13..=14 => Some(13),
                        _ => None,
                    };
                }
            } else {
                self.center_transition = Some(transition);
            }
        }
        let center_transition = self.center_transition;
        let front_region =
            zone == 0 || (zone == 1 && raw_head.direction.is_some_and(|d| (9..=15).contains(&d)));
        if front_region && self.stealth_kind == 2 {
            self.stealth_kind = 0;
            self.stealth_until = now;
        }
        let sweep = (x.atan2(y) / STEP).abs().clamp(0., 4.);
        // Outer ring turns the body and head, middle ring turns only the head,
        // inner ring leaves both facing forward while the eyes keep tracking.
        let head_aim =
            if zone == 0 || (zone != 1 && region != Some(21) && lower_pose_active && sweep < 0.2) {
                Aim::default()
            } else {
                raw_head
            };
        let body_aim = if zone == 2 && (!lower_pose_active || sweep > 3.) {
            raw_body
        } else if zone == 1 && !lower_pose_active {
            match raw_body.direction {
                Some(9 | 15) => Aim::default(),
                Some(10..=11) | Some(8) => Aim {
                    direction: Some(11),
                    residual: 0.,
                },
                Some(13..=14) | Some(0) => Aim {
                    direction: Some(13),
                    residual: 0.,
                },
                _ => Aim::default(),
            }
        } else {
            Aim::default()
        };
        // Follow the user-authored 16-direction map in the lower arc. The
        // adjacent 30-frame strips connect each direction and stance change.
        let direction = raw_head.direction.unwrap_or(4);
        let (stance_target, turn_target) = if lower_pose_active {
            Self::lower_pose_target(zone, direction)
        } else {
            (2., 0.)
        };
        if settle_profile_stand {
            self.down_stance = stance_target;
            self.down_turn = turn_target;
        } else {
            self.down_stance += (stance_target - self.down_stance) * (1. - (-dt * 5.).exp());
            self.down_turn += (turn_target - self.down_turn) * (1. - (-dt * 6.).exp());
        }
        self.history.push_back((now, head_aim, body_aim));
        while self.history.len() > 1 && self.history[1].0 < now - 0.25 {
            self.history.pop_front();
        }
        let delayed_head = delayed_aim(&self.history, now, 0.065, true);
        let delayed_body = delayed_aim(&self.history, now, 0.185, false);
        let cursor_moved = self
            .last_cursor
            .is_some_and(|(old_x, old_y)| (x - old_x).hypot(y - old_y) > 0.018);
        self.last_cursor = Some((x, y));
        if cursor_moved || cursor.is_none() {
            self.still_time = 0.;
            self.glance_target = (0., 0.);
        } else {
            self.still_time += dt;
        }
        if cursor.is_some() && motions.enabled(Motion::Peek) && self.next_stealth == 0. {
            self.next_stealth = now + 2.0 + self.random() * 2.0;
        }
        if cursor_moved && now < self.stealth_until {
            self.stealth_until = now;
            self.stealth_kind = 0;
        }
        if cursor.is_some()
            && motions.enabled(Motion::Peek)
            && self.still_time > 1.4
            && self.body.transition.is_none()
            && self.body.pose.direction == delayed_body.direction
            && now >= self.next_stealth
            && now >= self.stealth_until
        {
            self.stealth_kind = if front_region || self.random() < 0.52 {
                1
            } else {
                2
            };
            let angle = y.atan2(x) + PI;
            self.stealth_glance = (angle.cos() * 0.34, angle.sin() * 0.34);
            if self.stealth_kind == 1 {
                let facing = self.head.pose.direction.unwrap_or(12);
                let forward = (12 + DIRECTIONS - facing) % DIRECTIONS;
                let backward = (facing + DIRECTIONS - 12) % DIRECTIONS;
                let turn_time = forward.min(backward) as f32 * 0.12;
                self.blink_started = now + turn_time + 0.14;
                self.stealth_until = now + turn_time + 0.60;
            } else {
                self.stealth_until = now + 0.65 + self.random() * 0.55;
            }
            self.next_stealth = self.stealth_until + 2.7 + self.random() * 4.5;
        }
        if now >= self.stealth_until {
            self.stealth_kind = 0;
        }
        if cursor.is_some() && self.next_glance == 0. {
            self.next_glance = now + 1.0 + self.random() * 1.8;
        }
        // 正面和仰望也能短暂扫视。随机偏移与指针目标分开，开关只作用于对应轴。
        if cursor.is_some() && self.still_time > 0.65 && now >= self.next_glance {
            let angle = self.random() * TAU;
            let magnitude = if front_region {
                0.22 + self.random() * 0.17
            } else {
                0.19 + self.random() * 0.15
            };
            self.glance_target = (angle.cos() * magnitude, angle.sin() * magnitude);
            self.glance_until = now + 0.24 + self.random() * 0.40;
            self.next_glance = self.glance_until + 1.1 + self.random() * 2.5;
        }
        if now >= self.glance_until {
            self.glance_target = (0., 0.);
        }
        let length = x.hypot(y).max(0.33);
        let speed = 1. - (-28. * dt).exp();
        let mut gaze_target = if self.stealth_kind == 1 && now < self.stealth_until {
            if front_region {
                (0., 0.12)
            } else {
                (0., -0.28)
            }
        } else if self.stealth_kind == 2 && now < self.stealth_until {
            self.stealth_glance
        } else {
            (
                x / length
                    + if motions.enabled(Motion::Horizontal) {
                        self.glance_target.0
                    } else {
                        0.
                    },
                y / length
                    + if motions.enabled(Motion::Vertical) {
                        self.glance_target.1
                    } else {
                        0.
                    },
            )
        };
        if self.stealth_kind == 0
            && (head_aim.direction.is_none() || head_aim.direction == Some(12))
        {
            // The pet sits above the viewer's screen center, so a slight
            // downward eye line meets the person looking up at it.
            gaze_target.1 += 0.12;
        }
        if cursor.is_none() {
            gaze_target = (0., 0.12);
        }
        self.gaze.0 += (gaze_target.0 - self.gaze.0) * speed;
        self.gaze.1 += (gaze_target.1 - self.gaze.1) * speed;
        if self.next_blink == 0. {
            self.next_blink = now + 2.4 + self.random() * 2.4;
        }
        if now >= self.next_blink {
            self.blink_started = now;
            self.next_blink = now + 3.0 + self.random() * 4.0;
            if self.random() < 0.17 {
                self.next_blink = now + 0.24;
            }
        }
        let blink_t = (now - self.blink_started) / 0.15;
        let blink = if (0.0..1.0).contains(&blink_t) {
            if blink_t < 0.42 {
                let t = blink_t / 0.42;
                t * t * (3. - 2. * t)
            } else {
                let t = (1. - blink_t) / 0.58;
                t.clamp(0., 1.).powi(2) * (3. - 2. * t.clamp(0., 1.))
            }
        } else {
            0.
        };
        if self.next_tuft == 0. {
            self.next_tuft = now + 2.2 + self.random() * 2.0;
        }
        if now >= self.next_tuft {
            self.tuft_started = now;
            self.tuft_sign = if self.random() < 0.5 { -1. } else { 1. };
            self.next_tuft = now + 3.4 + self.random() * 4.1;
        }
        let tuft_t = now - self.tuft_started;
        let tuft_twitch = if tuft_t < 0.42 {
            (tuft_t * 23.).sin() * (-tuft_t * 8.).exp() * self.tuft_sign * 0.20
        } else {
            0.
        };
        let head_target = if !front_region
            && ground_pose.is_none()
            && self.stealth_kind == 1
            && now < self.stealth_until
        {
            Aim::default()
        } else {
            delayed_head
        };
        if center_transition.is_none() {
            self.head.advance(head_target, now, dt, true);
        }
        // An idle stealth gesture belongs to the head and eyes. Keep the
        // complete torso and leg pose fixed until the gesture has finished.
        if center_transition.is_none()
            && (front_region || self.stealth_kind == 0 || now >= self.stealth_until)
        {
            self.body.advance(delayed_body, now, dt, false);
        }
        let excited = matches!(mood, 1 | 4);
        let amplitude = if excited {
            0.44
        } else if matches!(mood, 3 | 7) {
            0.12
        } else {
            0.26
        };
        self.tail_amplitude += (amplitude - self.tail_amplitude) * (1. - (-dt * 5.).exp());
        self.tail_phase = (self.tail_phase + dt * if excited { 7.2 } else { 3.3 }).rem_euclid(TAU);
        let tail =
            self.tail_amplitude * (self.tail_phase.sin() + 0.12 * (2. * self.tail_phase).sin());
        if now >= self.next_twitch
            || (previous_head != raw_head.direction && now - self.twitch_time > 0.85)
        {
            self.twitch_time = now;
            self.twitch_side = if x.abs() > 0.3 {
                (x > 0.) as usize
            } else {
                1 - self.twitch_side
            };
            self.next_twitch = now
                + if front_region {
                    2.8 + self.random() * 3.8
                } else if self.twitch_side == 0 {
                    3.7
                } else {
                    4.8
                };
        }
        let elapsed = now - self.twitch_time;
        let flick = |t: f32| {
            if (0.0..0.52).contains(&t) {
                (t * 28.).sin() * (-t * 7.).exp() * 0.49
            } else {
                0.
            }
        };
        let mut ears = [0.; 2];
        for (i, ear) in ears.iter_mut().enumerate() {
            let sign = if i == 0 { -1. } else { 1. };
            let pulse = if i == self.twitch_side {
                flick(elapsed)
            } else {
                0.55 * flick(elapsed - 0.095)
            };
            let droop = match mood {
                6 | 7 => 0.31,
                3 => 0.15,
                _ => 0.,
            };
            *ear = sign * droop;
            if motions.enabled([Motion::LeftEar, Motion::RightEar][i]) {
                *ear = sign * (droop + pulse + 0.026 * (now * 2.2 + i as f32).sin());
            }
        }
        if front_region {
            for i in 0..4 {
                if now >= self.detail_next[i] {
                    self.detail_target[i] = 2. * self.random() - 1.;
                    self.detail_next[i] = now + 0.8 + self.random() * 2.8;
                }
                self.detail_current[i] +=
                    (self.detail_target[i] - self.detail_current[i]) * (1. - (-dt * 1.4).exp());
            }
        }
        let center_body = center_transition.map(center_body_pose);
        let mut pose = RigPose {
            gaze: self.gaze,
            head: if zone == 0 {
                Turn::default()
            } else {
                self.head.pose
            },
            head_transition: if zone == 0 || center_transition.is_some() {
                None
            } else {
                self.head.transition
            },
            head_front_transition: if zone == 0 || center_transition.is_some() {
                None
            } else {
                self.head.front_transition
            },
            center_head_transition: center_transition,
            side_pose,
            ground_pose,
            side_lean: if side_pose.is_some()
                || (ground_pose.is_some() && matches!(region, Some(18..=20 | 22..=24)))
            {
                self.side_lean
            } else {
                0.
            },
            body_transition: if let Some((_, transition)) = center_body {
                transition
            } else if zone == 0 {
                None
            } else {
                self.body.transition
            },
            body: if let Some((body, _)) = center_body {
                body
            } else if zone == 0 {
                Turn::default()
            } else {
                self.body.pose
            },
            tail: if front_region {
                self.detail_current[0] * 0.26
            } else {
                tail
            },
            outer_side_tail: if zone == 2 {
                match raw_head.direction {
                    Some(0) => Some(false),
                    Some(8) => Some(true),
                    _ => None,
                }
            } else {
                None
            },
            ears,
            breath: if front_region {
                self.detail_current[1]
            } else {
                (now * 3.6).sin()
            },
            tuft_twitch,
            whisker_breeze: if front_region {
                self.detail_current[2] * 0.42
            } else {
                (now * 1.35 + 0.4).sin() * 0.42
            },
            scarf_breeze: if front_region {
                self.detail_current[3] * 0.55
            } else {
                (now * 1.05 + 1.1).sin() * 0.55
            },
            nose_twitch: (now * 6.7).sin() * 0.032 + (now * 3.6).sin() * 0.024,
            blink,
            down_stance: (ground_pose.is_none()
                && side_pose.is_none()
                && zone != 0
                && lower_pose_active)
                .then_some(self.down_stance),
            down_turn: (ground_pose.is_none()
                && side_pose.is_none()
                && zone != 0
                && lower_pose_active)
                .then_some(self.down_turn),
        };
        if !motions.enabled(Motion::Blink) {
            pose.blink = 0.;
        }
        if !motions.enabled(Motion::Tail) {
            pose.tail = 0.;
        }
        if !motions.enabled(Motion::Tuft) {
            pose.tuft_twitch = 0.;
        }
        if !motions.enabled(Motion::Whiskers) {
            pose.whisker_breeze = 0.;
        }
        if !motions.enabled(Motion::Nose) {
            pose.nose_twitch = 0.;
        }
        if !motions.enabled(Motion::Breath) {
            pose.breath = 0.;
        }
        if !motions.enabled(Motion::Ribbon) {
            pose.scarf_breeze = 0.;
        }
        pose
    }
}

fn delayed_aim(history: &VecDeque<(f32, Aim, Aim)>, now: f32, delay: f32, head: bool) -> Aim {
    history
        .iter()
        .rev()
        .find(|entry| entry.0 <= now - delay)
        .map(|entry| if head { entry.1 } else { entry.2 })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
