//! 洞外双击，按屏幕上的实际落点滚到新位置，接一次卖萌。
use super::roll::{spin, travel};
use crate::pet::{
    behavior::Mode,
    character::{choices, Choice, Frame, HomeStep},
    monitor_work, rect_of, scale,
    wander::{Random, Stage},
    Pet, FREE_SIDE,
};
use std::time::{Duration, Instant};
use windows_sys::Win32::{
    Foundation::{POINT, RECT},
    Graphics::Gdi::{MonitorFromRect, MONITOR_DEFAULTTONEAREST},
    UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::GetWindowRect},
};

const CURL: f32 = 0.275;
const UNFOLD: f32 = 0.245;

const RECALL_TIME: Duration = Duration::from_secs(6);

/// 仅由洞外双击开启。滚动、卖萌和收势都可立即叫回，只有表演结束后才有截止时间。
#[derive(Default)]
pub(in crate::pet) enum PlayState {
    #[default]
    Idle,
    Rolling(Play),
    Showing,
    Settling,
    RecallUntil(Instant),
}

impl PlayState {
    pub(in crate::pet) fn rolling(&self) -> bool {
        matches!(self, Self::Rolling(_))
    }
    fn can_recall(&self, now: Instant) -> bool {
        match self {
            Self::Idle => false,
            Self::RecallUntil(deadline) => now < *deadline,
            Self::Rolling(_) | Self::Showing | Self::Settling => true,
        }
    }
    fn presented(&mut self, follow: bool, now: Instant) {
        match self {
            Self::Settling if follow => *self = Self::RecallUntil(now + RECALL_TIME),
            Self::RecallUntil(end) if now >= *end => *self = Self::Idle,
            _ => {}
        }
    }
}

pub(in crate::pet) struct Play {
    from: POINT,
    stop: POINT,
    show: Choice,
    turns: f32,
    arrival: f32,
    phase: f32,
    pause: Option<Instant>,
}
impl Play {
    fn new(from: POINT, stage: Stage, rng: &mut Random) -> Self {
        let stop = stage.roll_destination(from, rng);
        let dx = (stop.x - from.x) as f32;
        let dy = (stop.y - from.y) as f32;
        let span = dx.hypot(dy) / stage.core as f32;
        let sign = if dx.abs() >= dy.abs() {
            dx.signum()
        } else {
            dy.signum()
        };
        // 用整圈到达，打开耳朵和尾巴时头朝上。
        let turns = sign * (span / (std::f32::consts::TAU * 0.305)).round().max(1.);
        let key = if rng.next() & 1 == 0 {
            "cuteA"
        } else {
            "cuteB"
        };
        let show = *choices()
            .iter()
            .find(|clip| clip.key == key)
            .expect("卖萌动作");
        Self {
            from,
            stop,
            show,
            turns,
            arrival: 0.55 + (span * 0.052).min(0.78),
            phase: 0.,
            pause: None,
        }
    }
    fn step(&mut self, dt: f32, seen: Option<f32>) -> Option<Frame> {
        let displayed = seen.unwrap_or(0.);
        if displayed >= 1. {
            return None;
        }
        let duration = self.arrival + UNFOLD;
        let lead = if seen.is_none() {
            0.028
        } else {
            (self.arrival * 0.137 / self.turns.abs().max(1.)).min(0.062)
        };
        if self.pause.is_none_or(|until| Instant::now() >= until) {
            self.phase = (self.phase + dt / duration)
                .min(displayed + lead / duration)
                .min(1.);
        }
        let t = self.phase * duration;
        let distance = travel(t, CURL, self.arrival);
        let mut f = Frame::new(5, 0, 0, "playRoll");
        let folded = (t / CURL).min(1.);
        let up = ((t - self.arrival) / UNFOLD).clamp(0., 1.);
        f.progress = folded * (1. - up);
        f.live[0] = spin(self.turns, distance, folded);
        f.live[1] = 1.;
        f.live[3] = 0.048 * (std::f32::consts::PI * f.progress).sin();
        let at = |a: i32, b: i32| a + ((b - a) as f32 * distance).round() as i32;
        f.home = Some(HomeStep {
            origin: [at(self.from.x, self.stop.x), at(self.from.y, self.stop.y)],
            phase: self.phase,
            opening: 0.,
        });
        Some(f)
    }
}
impl Pet {
    pub fn can_recall_play(&self) -> bool {
        self.free && self.play.can_recall(Instant::now())
    }

    pub(in crate::pet) fn finish_selected_scene(&mut self) {
        let from_double = matches!(self.play, PlayState::Showing);
        self.change_mode(Mode::Follow);
        if from_double {
            self.play = PlayState::Settling;
        }
    }

    pub(in crate::pet) fn play_presented(&mut self) {
        if matches!(self.play, PlayState::Settling | PlayState::RecallUntil(_)) {
            // 切回跟随的逻辑帧可能比退场的末帧更早到达。等窗口真正显示常规姿态。
            let follow = matches!(self.play, PlayState::Settling)
                && self.mode() == Mode::Follow
                && self.window_settled();
            self.play.presented(follow, Instant::now());
        }
    }

    pub unsafe fn play_roll(&mut self) {
        if !self.free || self.announcing() {
            return;
        }
        self.finish_for_dock();
        self.set_mode(Mode::Scene);
        let d = GetDpiForWindow(self.owner).max(96);
        let core = scale(FREE_SIDE, d);
        let rect = self.contact_rect();
        let from = self.free_pos.unwrap_or(POINT {
            x: rect.left,
            y: rect.top,
        });
        let work = monitor_work(MonitorFromRect(
            &rect_of(from, core),
            MONITOR_DEFAULTTONEAREST,
        ));
        let mut owner = RECT::default();
        GetWindowRect(self.owner, &mut owner);
        let body = crate::shell::silhouette::body_rect(owner, d);
        self.play = PlayState::Rolling(Play::new(
            from,
            Stage { work, body, core },
            &mut Random::new(),
        ));
    }
    pub fn pause_play(&mut self, ms: u32) {
        if let PlayState::Rolling(p) = &mut self.play {
            p.pause = Some(Instant::now() + Duration::from_millis(ms.into()))
        }
    }
    pub(in crate::pet) fn stop_play(&mut self) {
        if self.play.rolling() {
            if let Some(h) = self
                .shown
                .filter(|f| f.clip == "playRoll")
                .and_then(|f| f.home)
            {
                self.free_pos = Some(POINT {
                    x: h.origin[0],
                    y: h.origin[1],
                });
            }
            self.behavior.set_mode(Mode::Follow);
        }
        if !matches!(self.play, PlayState::RecallUntil(_)) {
            self.play = PlayState::Idle;
        }
    }
    pub(in crate::pet) fn play_frame(&mut self, dt: f32) -> Option<Frame> {
        let PlayState::Rolling(p) = &mut self.play else {
            return None;
        };
        if !self.passage.out() || !self.playback.ready() || self.settle.is_some() {
            return None;
        }
        let seen = self
            .shown
            .filter(|f| f.clip == "playRoll")
            .and_then(|f| f.home);
        if let Some(h) = seen {
            self.free_pos = Some(POINT {
                x: h.origin[0],
                y: h.origin[1],
            });
        }
        let frame = p.step(dt * self.behavior.playback_speed(), seen.map(|h| h.phase));
        if frame.is_none() {
            self.free_pos = Some(p.stop);
            self.landed = self.free_pos;
            self.choice = Some(p.show);
            self.play = PlayState::Showing;
        }
        frame
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn recall_timer_starts_only_on_the_first_presented_follow_frame() {
        let start = Instant::now();
        let done = start + Duration::from_secs(45);
        let mut state = PlayState::Showing;
        state.presented(false, start);
        assert!(state.can_recall(done));
        state = PlayState::Settling;
        state.presented(false, done);
        let displayed = done + Duration::from_secs(7);
        assert!(state.can_recall(displayed));
        state.presented(true, displayed);
        state.presented(true, displayed + Duration::from_secs(3));
        assert!(state.can_recall(displayed + Duration::from_millis(5999)));
        let end = displayed + Duration::from_secs(6);
        assert!(!state.can_recall(end));
        state.presented(true, end);
        assert!(matches!(state, PlayState::Idle));
        state.presented(true, end + Duration::from_secs(1));
        assert!(!state.can_recall(end + Duration::from_secs(1)));
    }

    #[test]
    fn a_manually_selected_scene_has_no_double_click_recall() {
        let mut state = PlayState::Idle;
        let now = Instant::now();
        for visible in [true, false, false, true] {
            state.presented(visible, now);
            assert!(!state.can_recall(now));
        }
    }
    use super::*;
    use crate::pet::near_island;

    #[test]
    fn playful_roll_moves_during_the_curl_and_unfolds_upright_off_the_island() {
        let mut rng = Random::new();
        let mut stops = std::collections::HashSet::new();
        let mut clips = std::collections::HashSet::new();
        for core in [72, 108, 180] {
            let work = RECT {
                left: -2016,
                top: -80,
                right: -96,
                bottom: 1000,
            };
            let body = RECT {
                left: -1190,
                top: -80,
                right: -619,
                bottom: -15,
            };
            for _ in 0..24 {
                let start = POINT { x: -961, y: 307 };
                let mut roll = Play::new(start, Stage { work, body, core }, &mut rng);
                let (x, y) = (roll.stop.x, roll.stop.y);
                assert_ne!((x, y), (start.x, start.y));
                assert!(
                    work.left <= x
                        && x + core <= work.right
                        && work.top <= y
                        && y + core <= work.bottom
                );
                assert!(!near_island(
                    rect_of(roll.stop, core),
                    body,
                    Frame::stage_margin(core as u32) as i32
                ));
                stops.insert((x, y));
                assert!(matches!(roll.show.key, "cuteA" | "cuteB"));
                clips.insert(roll.show.key);
                let mut moved_early = false;
                let mut seen = None;
                let mut last = 0.;
                while let Some(f) = roll.step(1. / 60., seen) {
                    let h = f.home.unwrap();
                    moved_early |=
                        h.phase < 0.15 && f.progress < 0.82 && h.origin != [start.x, start.y];
                    assert!((f.live[0] - last).abs() < 90.);
                    assert_eq!(h.opening, 0.);
                    last = f.live[0];
                    if h.phase == 1. {
                        assert_eq!(h.origin, [x, y]);
                        assert!(f.progress < 0.001);
                        assert!((last % 360.).abs() < 0.01);
                    }
                    seen = Some(h.phase);
                }
                assert!(moved_early);
            }
        }
        assert!(stops.len() > 50);
        assert_eq!(clips.len(), 2);
    }
}
