//! Select authored clips, preserve the current footfall on reversal, and return to the latest cursor.
use super::Frame;
use crate::pet::animation::RigPose;
use serde_json::Value;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    pub mode: u8,
    pub pose: i32,
    pub title: &'static str,
    pub group: &'static str,
    pub name: &'static str,
    pub key: &'static str,
    ms: u32,
}

impl Choice {
    /// 心情沿用全身动作的原始轨道和过渡表。UI、单次播放和自由溜达共用情景规则。
    pub(crate) fn is_scene(self) -> bool {
        matches!(self.mode, 3 | 4)
    }
    pub(crate) fn scene_id(self) -> (u8, i32) {
        (self.mode, self.pose)
    }
}

/// 跟随表情只向现有角色的五官投射。转身期间保留脸型，回到站稳的姿态再起拍。
#[derive(Default)]
pub(crate) struct Expression {
    face: Option<usize>,
    period: f32,
    elapsed: f32,
}
impl Expression {
    pub fn apply(
        &mut self,
        frame: &mut Frame,
        dt: f32,
        follow: Option<crate::config::follow::Follow>,
        mood: usize,
    ) {
        let Some(prefs) = follow else {
            *self = Self::default();
            return;
        };
        let face = (mood != 0).then_some(mood).or(prefs.face);
        frame.motions = prefs.motions;
        frame.face = face.map_or(-1, |n| n as i32);
        if face != self.face {
            self.face = face;
            self.elapsed = 0.;
            self.period = face
                .filter(|n| *n > 0)
                .and_then(|n| choices().iter().find(|c| c.mode == 2 && c.pose == n as i32))
                .map_or(0., |c| c.ms as f32 / 1000.);
        }
        if frame.clip == "stand" && self.period > 0. {
            frame.progress = self.elapsed / self.period;
            self.elapsed = (self.elapsed + dt).rem_euclid(self.period);
        } else {
            self.elapsed = 0.;
        }
    }
}

struct Book {
    clips: Vec<Choice>,
    routes: Vec<Vec<Vec<i32>>>,
    transitions: Vec<Vec<Vec<f32>>>,
}

fn book() -> &'static Book {
    static DATA: OnceLock<Value> = OnceLock::new();
    static CATALOG: OnceLock<Book> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let data = DATA.get_or_init(|| {
            serde_json::from_str(include_str!("../../../assets/character/actions.json"))
                .expect("action catalog")
        });
        let clips = data["clips"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| Choice {
                mode: item[0].as_u64().unwrap() as u8,
                pose: item[1].as_i64().unwrap() as i32,
                title: item[2].as_str().unwrap(),
                group: if item[0].as_u64() == Some(3) {
                    "心情"
                } else {
                    item[3].as_str().unwrap()
                },
                key: item[4].as_str().unwrap(),
                name: item[5].as_str().unwrap(),
                ms: item[6].as_u64().unwrap() as u32,
            })
            .collect();
        Book {
            clips,
            routes: serde_json::from_value(data["routes"].clone()).unwrap(),
            transitions: serde_json::from_value(data["transitions"].clone()).unwrap(),
        }
    })
}
pub(crate) fn choices() -> &'static [Choice] {
    &book().clips
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Pose(u8, i32);
impl Pose {
    fn origin(self) -> Self {
        Self(self.0, if self.0 == 4 { -1 } else { 0 })
    }
    fn center(self) -> bool {
        self == self.origin()
    }
    fn distance(self, target: Self) -> usize {
        if self == target {
            return 0;
        }
        if self.0 != target.0 {
            return self.distance(self.origin()) + target.distance(target.origin());
        }
        if self.0 == 0 {
            return book().routes[self.1 as usize][target.1 as usize].len() - 1;
        }
        1
    }
}

#[derive(Clone, Copy, Debug)]
struct Segment {
    a: Pose,
    b: Pose,
    goal: Pose,
    remaining: &'static [i32],
    phase: f32,
    seconds: f32,
    ends: u8,
    reverse: bool,
}

impl Segment {
    fn new(a: Pose, goal: Pose, continuing: Option<Self>) -> Self {
        let mut b = goal;
        let mut ends = 3;
        let mut remaining: &[i32] = &[];
        let seconds = if a.0 == 0 {
            // A route through a waypoint can intentionally differ from a route that starts
            // at that waypoint. Follow the original suffix until the cursor changes direction.
            let keep = continuing.filter(|s| s.goal == goal && !s.reverse);
            let route = keep.map_or_else(
                || book().routes[a.1 as usize][goal.1 as usize].as_slice(),
                |s| s.remaining,
            );
            debug_assert_eq!(route.first(), Some(&a.1));
            remaining = &route[1..];
            b = Pose(0, route[1]);
            let count = route.len() - 1;
            if count > 1 {
                ends &= !2
            }
            if let Some(prev) = keep {
                ends &= !1;
                prev.seconds
            } else if count == 1 {
                1.08
            } else {
                1.50 / (count as f32)
            }
        } else if a.1 < 0 || b.1 < 0 {
            // The same put-away or setting-up motion used by transitions between scenes.
            1.38
        } else {
            book().transitions[a.0 as usize][a.1 as usize][b.1 as usize] / 1000.
        };
        Self {
            a,
            b,
            goal,
            remaining,
            phase: 0.,
            seconds,
            ends,
            reverse: false,
        }
    }
    fn frame(self) -> Frame {
        let mut f = Frame::new(self.a.0, self.a.1, self.b.1, "transition");
        f.progress = self.phase;
        f.ends = self.ends;
        f
    }
}

#[derive(Default)]
pub(crate) struct Playback {
    at: Pose,
    leg: Option<Segment>,
    cycle: Option<Choice>,
    elapsed: f32,
    wrapped: bool,
    exiting: Option<f32>,
    peek: f32,
    peeking: bool,
}
impl Playback {
    pub fn performing(&self) -> bool {
        self.cycle.is_some() || self.leg.is_some_and(|s| s.a.0 != 0) || self.at.0 != 0
    }
    pub fn ready(&self) -> bool {
        self.leg.is_none() && self.at.center() && self.cycle.is_none() && self.peek == 0.
    }

    pub fn advance(&mut self, dt: f32, region: i32, choice: Option<Choice>, peek: bool) -> Frame {
        self.wrapped = false;
        let target = choice.map_or(Pose(0, region), |c| Pose(c.mode, c.pose));
        let mut left = dt;
        // Let a gesture return to its own starting pose before the next clip takes the hands.
        if let Some(clip) = self.cycle {
            if choice != Some(clip) {
                let end = if self.elapsed > 0.5 { 1. } else { 0. };
                let rate = *self.exiting.get_or_insert_with(|| {
                    ((end - self.elapsed).abs() / 0.36).max(1000. / clip.ms as f32)
                });
                if (end - self.elapsed).abs() > left * rate {
                    self.elapsed += if end == 1. { left * rate } else { -left * rate };
                    return self.loop_frame(clip);
                }
                left -= (end - self.elapsed).abs() / rate;
                self.exiting = None;
                self.cycle = None;
                self.elapsed = 0.;
            } else {
                self.exiting = None
            }
        }
        if peek
            && !self.peeking
            && self.at == target
            && self.at.0 == 0
            && self.leg.is_none()
            && self.at.1 != 0
            && !(11..=15).contains(&self.at.1)
        {
            self.peek = 0.0001;
        }
        self.peeking = peek;
        if self.peek > 0. {
            if target == self.at && peek {
                self.peek = (self.peek + left / 1.82).min(1.)
            } else if self.peek < 0.5 {
                self.peek = (self.peek - left * 3.).max(0.)
            } else {
                self.peek = (self.peek + left * 3.).min(1.)
            }
            if self.peek > 0. && self.peek < 1. {
                let mut f = Frame::new(0, self.at.1, self.at.1, "peek");
                f.progress = self.peek;
                return f;
            }
            self.peek = 0.;
        }
        let mut previous = None;
        loop {
            if let Some(mut s) = self.leg.take() {
                if target != s.goal {
                    let start = s.a.distance(target) as f32 + s.phase;
                    let end = s.b.distance(target) as f32 + 1. - s.phase;
                    s.reverse = start < end;
                } else {
                    s.reverse = false
                }
                let rem = if s.reverse { s.phase } else { 1. - s.phase };
                if left < rem * s.seconds {
                    let delta = left / s.seconds;
                    s.phase = (s.phase + if s.reverse { -delta } else { delta }).clamp(0., 1.);
                    self.leg = Some(s);
                    return s.frame();
                }
                left -= rem * s.seconds;
                self.at = if s.reverse { s.a } else { s.b };
                previous = Some(s);
            }
            if self.at.0 != target.0 && self.at.center() {
                self.at = target.origin()
            }
            if self.at == target {
                break;
            }
            let goal = if self.at.0 != target.0 {
                self.at.origin()
            } else {
                target
            };
            self.leg = Some(Segment::new(self.at, goal, previous));
        }
        if let Some(clip) = choice {
            self.cycle = Some(clip);
            let elapsed = self.elapsed + left * 1000. / clip.ms as f32;
            self.wrapped = elapsed >= 1.;
            self.elapsed = elapsed.rem_euclid(1.);
            self.loop_frame(clip)
        } else {
            Frame::new(0, self.at.1, self.at.1, "stand")
        }
    }
    /// Stop a scene on its authored last frame before putting the props away.
    /// Only the active request can consume the end of a clip.
    pub fn finish_scene(&mut self, frame: &mut Frame, selected: Choice) -> bool {
        if !self.wrapped
            || !selected.is_scene()
            || self.cycle != Some(selected)
            || frame.clip != selected.key
        {
            return false;
        }
        self.wrapped = false;
        self.cycle = None;
        self.elapsed = 0.;
        frame.progress = 1.;
        true
    }
    fn loop_frame(&self, clip: Choice) -> Frame {
        let mut f = Frame::new(clip.mode, clip.pose, clip.pose, clip.key);
        f.progress = self.elapsed;
        f
    }
}
impl Frame {
    pub fn crossing(&self) -> bool {
        matches!(self.clip, "climbOut" | "climbIn")
    }

    /// The drawing's coordinate system is independent of stage margins and display scale.
    pub fn span(&self) -> f32 {
        if self.tucked {
            44.
        } else if self.crossing() {
            72.
        } else {
            600.
        }
    }

    pub fn stage_margin(core: u32) -> u32 {
        (core * 15).div_ceil(72)
    }

    /// Extra room on each side for a jump or prop, in physical pixels. Keep this out of
    /// hit geometry, saved desktop coordinates, collision bounds and cursor tracking.
    pub fn inset(&self, core: u32) -> u32 {
        match self.mode {
            1 if matches!(self.clip, "timerAlarm" | "letter") => (core * 5).div_ceil(72),
            3 => (core * 9).div_ceil(72),
            4 => Self::stage_margin(core),
            _ => 0,
        }
    }

    pub fn surface_side(&self, core: u32) -> u32 {
        let side = core + 2 * self.inset(core);
        (side as f32 * self.zoom[0].max(self.zoom[1]).max(1.)).ceil() as u32
    }
    pub fn attention(&mut self, pose: RigPose, face: Option<usize>, tuck: bool, press: f32) {
        self.face = face.map_or(-1, |n| n as i32);
        self.tucked = tuck;
        self.live = [
            pose.gaze.0 * 5.6,
            pose.gaze.1 * 4.3,
            pose.blink,
            pose.ears[0].to_degrees(),
            pose.ears[1].to_degrees(),
            pose.tail * 30.,
            pose.tuft_twitch.to_degrees(),
            pose.whisker_breeze * 3.,
            pose.scarf_breeze * 1.6,
            pose.breath,
            pose.nose_twitch * 42.,
            press,
        ];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_follow_route_reaches_its_requested_direction() {
        for a in 0..33 {
            for b in 0..33 {
                let mut p = Playback::default();
                p.advance(2., a, None, false);
                let route = &book().routes[a as usize][b as usize];
                assert_eq!(route.first(), Some(&a));
                assert_eq!(route.last(), Some(&b));
                let mut edges = vec![a];
                let mut f = p.advance(0., b, None, false);
                for _ in 0..200 {
                    if f.clip == "stand" {
                        break;
                    }
                    if edges.last() != Some(&f.to) {
                        assert_eq!(Some(&f.from), edges.last());
                        edges.push(f.to);
                    }
                    assert!((0.0..=1.0).contains(&f.progress));
                    f = p.advance(0.01, b, None, false);
                }
                assert_eq!(route, &edges);
                assert_eq!((f.mode, f.from, f.to, f.clip), (0, b, b, "stand"));
            }
        }
    }

    #[test]
    fn reverse_preserves_phase_and_continues_without_a_pose_jump() {
        let mut p = Playback::default();
        let a = p.advance(0.64, 1, None, false);
        let b = p.advance(0., 0, None, false);
        assert_eq!((a.from, a.to, a.progress), (b.from, b.to, b.progress));
        let c = p.advance(0.03, 0, None, false);
        assert!(c.progress < a.progress);
        let d = p.advance(0.02, 1, None, false);
        assert!(d.progress > c.progress);
        let mut p = Playback::default();
        for (t, x, y, flags) in [(0.12, 0, 2, 1), (0.50, 2, 3, 0), (0.50, 3, 4, 2)] {
            let f = p.advance(t, 4, None, false);
            assert_eq!((f.from, f.to, f.ends), (x, y, flags));
        }
        assert_eq!(p.advance(0.39, 4, None, false).clip, "stand");
    }

    #[test]
    fn only_the_selected_scene_finishes_and_it_finishes_exactly_once() {
        for &clip in choices() {
            for speed in [0.5, 1.75, 3.] {
                let dt = speed / 60.;
                let mut player = Playback::default();
                let mut duration = 0.;
                let mut wraps = 0;
                let other = *choices()
                    .iter()
                    .find(|other| other.is_scene() && **other != clip)
                    .unwrap();
                for _ in 0..3600 {
                    let mut frame = player.advance(dt, 17, Some(clip), false);
                    assert!(!player.finish_scene(&mut frame, other));
                    if frame.clip != clip.key {
                        assert!(!player.finish_scene(&mut frame, clip));
                        continue;
                    }
                    duration += dt;
                    wraps += usize::from(player.wrapped);
                    let done = player.finish_scene(&mut frame, clip);
                    if !clip.is_scene() {
                        assert!(!done);
                        if wraps == 2 {
                            break;
                        }
                    } else if done {
                        assert_eq!(frame.progress, 1.);
                        assert!(!player.finish_scene(&mut frame, clip));
                        assert!(
                            (duration - clip.ms as f32 / 1000.).abs() <= dt * 2.,
                            "{}",
                            clip.key
                        );
                        assert_eq!(player.advance(0., 17, None, false).clip, "transition");
                        let follow = player.advance(8., 17, None, false);
                        assert_eq!((follow.mode, follow.to, follow.clip), (0, 17, "stand"));
                        assert!(!player.performing());
                        break;
                    }
                }
                assert_eq!(wraps, if clip.is_scene() { 1 } else { 2 }, "{}", clip.key);
            }
        }
    }

    #[test]
    fn changing_modes_puts_away_props_and_does_not_lose_the_newest_goal() {
        let entries = choices();
        assert_eq!(
            [2, 3, 4].map(|mode| entries.iter().filter(|c| c.mode == mode).count()),
            [19, 16, 64]
        );
        let mut p = Playback::default();
        for &c in entries {
            let f = p.advance(7., 24, Some(c), false);
            assert_eq!(
                (f.mode, f.from, f.to, f.clip),
                (c.mode, c.pose, c.pose, c.key)
            );
            assert!(p.performing());
            let f = p.advance(0., 12, None, false);
            assert!((0.0..=1.0).contains(&f.progress));
            let f = p.advance(8., 0, None, false);
            assert_eq!((f.mode, f.to, f.clip), (0, 0, "stand"));
            assert!(!p.performing() && p.ready());
        }
        let mut seed = 43u32;
        for _ in 0..2000 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let id = seed as usize;
            let c = if id % 5 > 1 {
                Some(entries[id % entries.len()])
            } else {
                None
            };
            let f = p.advance(0.077, (id % 33) as i32, c, false);
            assert!((0.0..=1.0).contains(&f.progress));
        }
        let f = p.advance(8., 31, None, false);
        assert_eq!((f.mode, f.to, f.clip), (0, 31, "stand"));
    }
}
