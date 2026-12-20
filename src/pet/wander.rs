//! 工具或对话发起的自由溜达。只借用桌面位置，手动选择和保存的坐标仍归主岛管理。
use super::{
    behavior::Mode,
    character::{choices, Choice, Frame, Playback, Stride},
    clamp_axis, clamp_free_position, near_island, rect_of, Pet,
};
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{POINT, RECT};

#[cfg(test)]
mod tests;

const STEP_SECONDS: f32 = 0.205;

// Per-outing state, independent of the cursor, the animation clock and the saved settings.
pub(super) struct Random(u32);
impl Random {
    pub(super) fn new() -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u32;
        Self(seed.max(1))
    }
    pub(super) fn next(&mut self) -> u32 {
        let mut n = self.0;
        n ^= n << 13;
        n ^= n >> 17;
        n ^= n << 5;
        self.0 = n;
        n
    }
    fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16777216.
    }
    fn scene(&mut self, previous: Option<(u8, i32)>) -> Choice {
        let mut options = choices()
            .iter()
            .filter(|c| c.is_scene() && Some(c.scene_id()) != previous);
        let index = self.next() as usize % options.clone().count();
        *options.nth(index).expect("自动情景需要两种以上的姿态")
    }
}

#[derive(Clone, Copy)]
pub(super) struct Stage {
    pub work: RECT,
    pub body: RECT,
    pub core: i32,
}

impl Stage {
    fn contains(&self, point: POINT) -> bool {
        let p = clamp_free_position(point, self.core, self.work);
        p.x == point.x && p.y == point.y
    }

    // Sweep the core along the entire segment, including diagonals past an island corner.
    fn clears_island(&self, a: POINT, b: POINT) -> bool {
        let gap = (self.core / 24).max(1);
        let mut enter = 0f32;
        let mut exit = 1f32;
        for (start, end, lo, hi) in [
            (a.x, b.x, self.body.left, self.body.right),
            (a.y, b.y, self.body.top, self.body.bottom),
        ] {
            let low = lo - self.core - gap;
            let high = hi + gap;
            if start == end {
                if start <= low || start >= high {
                    return true;
                }
                continue;
            }
            let from = (low - start) as f32 / (end - start) as f32;
            let to = (high - start) as f32 / (end - start) as f32;
            enter = enter.max(from.min(to));
            exit = exit.min(from.max(to));
        }
        enter >= exit || (enter == 0. && exit < 1.)
    }

    pub(super) fn roll_destination(&self, from: POINT, random: &mut Random) -> POINT {
        let side = self.core;
        let gap = Frame::stage_margin(side as u32) as i32 + side / 12;
        let pick = |rng: &mut Random, lo: i32, hi: i32| {
            let free = (hi - lo - side).max(0);
            let margin = gap.min(free / 2);
            lo + margin + ((free - 2 * margin) as f32 * rng.unit()).round() as i32
        };
        let mut best = None;
        let mut reach = 0.;
        // 随机位置覆盖整个工作区。狭小显示器上退到能容纳完整表演的最远安全位置。
        for _ in 0..48 {
            let q = POINT {
                x: pick(random, self.work.left, self.work.right),
                y: pick(random, self.work.top, self.work.bottom),
            };
            if near_island(rect_of(q, side), self.body, gap) || !self.clears_island(from, q) {
                continue;
            }
            let dist = ((q.x - from.x) as f32).hypot((q.y - from.y) as f32);
            if dist > 2.45 * side as f32 {
                return q;
            }
            if dist > reach {
                best = Some(q);
                reach = dist;
            }
        }
        best.unwrap_or_else(|| self.destination(from, &[], random))
    }

    fn destination(&self, from: POINT, recent: &[POINT], random: &mut Random) -> POINT {
        let side = self.core;
        let pad = Frame::stage_margin(side as u32) as i32 + (side / 18).max(1);
        let axis = |value: i32, lo: i32, hi: i32| {
            let margin = pad.min(((hi - lo - side) / 2).max(0));
            clamp_axis(value, lo + margin, hi - side - margin)
        };
        let mut fallback = from;
        let mut best = 0.;
        for _ in 0..64 {
            // Prefer a readable horizontal stride, with enough depth to explore the screen.
            let distance = (1.35 + 2.15 * random.unit()) * side as f32;
            let dx = if random.next() & 1 == 0 {
                distance
            } else {
                -distance
            };
            let dy = (random.unit() * 1.24 - 0.62) * distance;
            let to = POINT {
                x: axis(from.x + dx.round() as i32, self.work.left, self.work.right),
                y: axis(from.y + dy.round() as i32, self.work.top, self.work.bottom),
            };
            if !self.clears_island(from, to) || near_island(rect_of(to, side), self.body, pad) {
                continue;
            }
            let x = (to.x - from.x).abs() as f32;
            let y = (to.y - from.y).abs() as f32;
            let clearance = recent
                .iter()
                .map(|p| ((p.x - to.x) as f32).hypot((p.y - to.y) as f32))
                .fold(1.4 * side as f32, f32::min);
            // Reject a clipped step when there is room for a full one. Otherwise the
            // random walk tends to hug the taskbar and bounce between the same two spots.
            let full_step = x >= distance - 1. && y >= dy.abs() - 1.;
            if full_step && clearance >= 1.2 * side as f32 {
                return to;
            }
            let score = x.min(2. * side as f32) + y * 0.45 + clearance;
            if score > best {
                best = score;
                fallback = to;
            }
        }
        // A very narrow work area may fit only one scene. Stay visible there.
        fallback
    }
}

#[derive(Clone, Copy)]
struct Walk {
    start: POINT,
    end: POINT,
    steps: f32,
    beat: f32,
}
impl Walk {
    fn new(start: POINT, end: POINT, core: i32) -> Self {
        let distance = ((end.x - start.x) as f32).hypot((end.y - start.y) as f32);
        let steps = (distance * 72. / (core as f32 * 5.4)).round().max(1.) + 1.;
        Self {
            start,
            end,
            steps,
            beat: 0.,
        }
    }
    fn direction(&self) -> i32 {
        if self.end.x >= self.start.x {
            17
        } else {
            25
        }
    }

    fn advance(&mut self, dt: f32, core: i32) -> Frame {
        self.beat = (self.beat + dt / STEP_SECONDS).min(self.steps);
        let index = self.beat.floor().min(self.steps - 1.);
        let u = self.beat - index;
        let odd = index as i32 % 2 != 0;
        // Both feet start together. One stays planted at the current mark while the other
        // swings from the previous mark to the next one. Only the last step closes the feet.
        let before = (index - 1.).max(0.);
        let after = (index + 1.).min(self.steps - 1.);
        let swing = before + (after - before) * smooth(u);
        let center = (swing + index) * 0.5 / (self.steps - 1.);
        let offset = (swing - index) * (if odd { -0.5 } else { 0.5 }) / (self.steps - 1.);
        let delta = [
            (self.end.x - self.start.x) as f32,
            (self.end.y - self.start.y) as f32,
        ];
        let mut frame = Frame::new(0, self.direction(), self.direction(), "walkTo");
        frame.progress = if odd { (1. + u) * 0.5 } else { u * 0.5 };
        frame.stride = Some(Stride {
            origin: [
                self.start.x + (delta[0] * center).round() as i32,
                self.start.y + (delta[1] * center).round() as i32,
            ],
            foot: delta.map(|d| d * offset * 600. / core as f32),
            weight: smooth(self.beat.min(self.steps - self.beat)),
        });
        frame
    }
}
fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

enum Phase {
    Walk(Walk),
    Perform(Choice),
}
pub(super) struct Tour {
    pub position: POINT,
    phase: Phase,
    random: Random,
    last_pose: Option<(u8, i32)>,
    recent: [POINT; 3],
    core: i32,
}

impl Tour {
    pub fn new(position: POINT, stage: Stage) -> Self {
        Self::seeded(position, stage, Random::new().0)
    }

    pub fn seeded(position: POINT, stage: Stage, seed: u32) -> Self {
        let mut random = Random(seed.max(1));
        let end = stage.destination(position, &[], &mut random);
        Self {
            position,
            phase: Phase::Walk(Walk::new(position, end, stage.core)),
            random,
            last_pose: None,
            recent: [position; 3],
            core: stage.core,
        }
    }

    fn depart(&mut self, stage: Stage) {
        self.core = stage.core;
        self.position = clamp_free_position(self.position, stage.core, stage.work);
        let end = stage.destination(self.position, &self.recent, &mut self.random);
        self.recent.rotate_right(1);
        self.recent[0] = self.position;
        self.phase = Phase::Walk(Walk::new(self.position, end, stage.core));
    }

    pub fn target(&self) -> (i32, Option<Choice>) {
        match self.phase {
            Phase::Walk(walk) => (walk.direction(), None),
            Phase::Perform(action) => (0, Some(action)),
        }
    }

    pub fn advance(&mut self, frame: &mut Frame, playback: &mut Playback, dt: f32, stage: Stage) {
        if self.core != stage.core
            || !stage.contains(self.position)
            || matches!(self.phase,Phase::Walk(walk) if !stage.contains(walk.end))
        {
            self.depart(stage);
            return;
        }
        match &mut self.phase {
            Phase::Walk(walk) => {
                // The normal playback path puts away props, then turns to the next direction.
                if frame.clip != "stand" || frame.from != walk.direction() {
                    return;
                }
                *frame = walk.advance(dt, stage.core);
                let [x, y] = frame.stride.unwrap().origin;
                self.position = POINT { x, y };
                if walk.beat >= walk.steps {
                    let action = self.random.scene(self.last_pose);
                    self.last_pose = Some(action.scene_id());
                    self.phase = Phase::Perform(action);
                }
            }
            Phase::Perform(c) => {
                if playback.finish_scene(frame, *c) {
                    self.depart(stage)
                }
            }
        }
    }
}

/// Keep the last presented leg and wrist angles on interruption. Ease back onto both feet
/// before turning to follow, putting a prop in the paws or returning through the window.
pub(super) struct Settle {
    frame: Frame,
    time: f32,
}
impl Settle {
    pub fn advance(slot: &mut Option<Self>, dt: f32) -> Option<Frame> {
        let stop = slot.as_mut()?;
        stop.time += dt / 0.16;
        let mut frame = stop.frame;
        let ease = 1. - smooth(stop.time);
        if let Some(stride) = frame.stride.as_mut() {
            stride.weight *= ease;
            stride.foot = stride.foot.map(|x| x * ease);
        }
        if stop.time >= 1. {
            *slot = None;
        }
        Some(frame)
    }
}

impl Pet {
    pub fn request_wander(&mut self) -> bool {
        if !self.can_wander() {
            return false;
        }
        self.wander_requested = true;
        true
    }
    pub fn is_wandering(&self) -> bool {
        self.wander_requested || self.tour.is_some()
    }

    pub(super) fn plant_feet(&mut self) {
        let Some(tour) = self.tour.as_mut() else {
            return;
        };
        if let Some(frame) = self.shown.filter(|f| f.stride.is_some()) {
            let [x, y] = frame.stride.unwrap().origin;
            tour.position = POINT { x, y };
            if let Phase::Walk(walk) = &mut tour.phase {
                *walk = Walk::new(tour.position, walk.end, tour.core);
            }
            self.settle = Some(Settle { frame, time: 0. });
        }
    }

    pub fn interrupt_wander(&mut self) {
        self.wander_requested = false;
        self.last_move = self.started.elapsed().as_secs_f32();
        if self.tour.is_none() {
            return;
        }
        self.plant_feet();
        let tour = self.tour.take().unwrap();
        if self.free {
            self.free_pos = Some(tour.position);
        } else {
            self.passage.source = Some(tour.position);
        }
        self.behavior.set_mode(Mode::Follow);
    }

    pub(crate) fn can_wander(&self) -> bool {
        self.mode() == Mode::Follow
            && self.tour.is_none()
            && self.announcement.is_none()
            && !self.performing()
            && !self.dragging
            && self.glide.is_none()
            && (if self.free {
                self.passage.out()
            } else {
                self.passage.perched()
            })
    }
}
