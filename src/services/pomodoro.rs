//! 番茄时钟按实际经过的时间运行。只记录本次进程的进度，不依赖窗口是否显示。
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Phase {
    #[default]
    Focus,
    Short,
    Long,
}
impl Phase {
    pub const ALL: [Self; 3] = [Self::Focus, Self::Short, Self::Long];
    pub fn name(self) -> &'static str {
        match self {
            Self::Focus => "专注",
            Self::Short => "短休息",
            Self::Long => "长休息",
        }
    }
}
#[derive(Clone, Copy, Default)]
enum State {
    #[default]
    Ready,
    Running(Instant),
    Paused(Duration),
    /// 等用户主动收起。当前阶段仍是刚才结束的那一段，下一段只在确认后选中。
    Ringing(Phase),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Completion {
    pub phase: Phase,
    pub minutes: u8,
    pub next: Phase,
    pub next_minutes: u8,
}
impl Completion {
    pub fn message(self) -> (String, String) {
        let title = format!("{}分钟{}完成", self.minutes, self.phase.name());
        let body = if self.phase == Phase::Focus {
            format!(
                "这一轮完成了。可以休息 {} 分钟，活动一下。",
                self.next_minutes
            )
        } else {
            format!(
                "休息结束了。准备好后，开始下一轮 {} 分钟的专注吧。",
                self.next_minutes
            )
        };
        (title, body)
    }
}

pub(crate) struct Timer {
    pub phase: Phase,
    pub minutes: [u8; 3],
    pub completed: u32,
    state: State,
}

impl Timer {
    pub fn new(minutes: [u8; 3]) -> Self {
        Self {
            phase: Phase::Focus,
            minutes,
            completed: 0,
            state: State::Ready,
        }
    }
    pub fn ready(&self) -> bool {
        matches!(self.state, State::Ready)
    }
    pub fn running(&self) -> bool {
        matches!(self.state, State::Running(_))
    }
    pub fn ringing(&self) -> bool {
        matches!(self.state, State::Ringing(_))
    }
    pub fn acknowledge(&mut self) -> bool {
        let State::Ringing(next) = self.state else {
            return false;
        };
        self.phase = next;
        self.state = State::Ready;
        true
    }
    pub fn seconds(&self) -> u64 {
        self.minutes[self.phase as usize] as u64 * 60
    }
    fn remaining(&self, now: Instant) -> Duration {
        match self.state {
            State::Running(end) => end.saturating_duration_since(now),
            State::Paused(remaining) => remaining,
            State::Ready => Duration::from_secs(self.seconds()),
            State::Ringing(_) => Duration::ZERO,
        }
    }
    pub fn display_seconds(&self, now: Instant) -> u64 {
        let remaining = self.remaining(now);
        remaining.as_secs() + u64::from(remaining.subsec_nanos() != 0)
    }
    pub fn select(&mut self, phase: Phase) {
        if self.ready() {
            self.phase = phase;
        }
    }
    pub fn reset(&mut self) {
        if !self.ringing() {
            self.state = State::Ready;
        }
    }
    pub fn toggle(&mut self, now: Instant) {
        if self.ringing() {
            return;
        }
        let remaining = self.remaining(now);
        self.state = if self.running() {
            State::Paused(remaining)
        } else {
            State::Running(now + remaining)
        };
    }
    /// 只有计时到点才结算一次，挂起恢复后不会连补无人启动的休息或专注。
    pub fn update(&mut self, now: Instant) -> Option<Completion> {
        let State::Running(end) = self.state else {
            return None;
        };
        if now < end {
            return None;
        }
        let phase = self.phase;
        let minutes = self.minutes[phase as usize];
        let next = match phase {
            Phase::Focus => {
                self.completed = self.completed.saturating_add(1);
                if self.completed.is_multiple_of(4) {
                    Phase::Long
                } else {
                    Phase::Short
                }
            }
            Phase::Short | Phase::Long => Phase::Focus,
        };
        self.state = State::Ringing(next);
        Some(Completion {
            phase,
            minutes,
            next,
            next_minutes: self.minutes[next as usize],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::settings::POMODORO_MINUTES;

    #[test]
    fn pause_resume_preserves_fraction_and_does_not_count_hidden_ticks() {
        let mut t = Timer::new(POMODORO_MINUTES);
        let at = Instant::now();
        t.toggle(at);
        assert!(t.running());
        assert_eq!(t.display_seconds(at + Duration::from_millis(999)), 1500);
        t.toggle(at + Duration::from_millis(1234));
        let later = at + Duration::from_secs(10000);
        assert_eq!(t.display_seconds(later), 1499);
        assert!(t.update(later).is_none());
        t.select(Phase::Short);
        assert_eq!(t.phase, Phase::Focus);
        t.toggle(later);
        assert!(t.update(later + Duration::from_millis(1498765)).is_none());
        let end = t.update(later + Duration::from_millis(1498766)).unwrap();
        assert_eq!(
            (end.minutes, end.next, end.next_minutes),
            (25, Phase::Short, 5)
        );
        assert!(t.update(later + Duration::from_secs(86400)).is_none());
        assert!(t.ringing());
        t.toggle(later);
        t.select(Phase::Long);
        t.reset();
        assert!(t.ringing());
        assert_eq!(t.display_seconds(later), 0);
        assert_eq!(t.phase, Phase::Focus);
        assert!(t.acknowledge());
        assert!(!t.acknowledge());
        assert!(t.ready());
        assert_eq!(t.phase, Phase::Short);
        assert_eq!(t.completed, 1);
    }

    #[test]
    fn four_focus_sessions_offer_a_long_break_and_resets_never_count() {
        let mut t = Timer::new([1, 2, 3]);
        let mut now = Instant::now();
        for i in 1..=9 {
            assert_eq!(t.phase, Phase::Focus);
            t.toggle(now);
            t.reset();
            assert_eq!(t.completed, i - 1);
            t.toggle(now);
            now += Duration::from_secs(60);
            let next = if i % 4 == 0 {
                Phase::Long
            } else {
                Phase::Short
            };
            assert_eq!(t.update(now).unwrap().next, next);
            assert!(t.ringing());
            assert!(t.acknowledge());
            assert!(t.ready());
            assert_eq!(t.completed, i);
            t.toggle(now);
            now += Duration::from_secs(t.seconds());
            assert_eq!(t.update(now).unwrap().next, Phase::Focus);
            assert!(t.acknowledge());
            assert_eq!(t.completed, i);
        }
        t.select(Phase::Long);
        t.toggle(now);
        assert_eq!(t.display_seconds(now), 180);
    }
}
