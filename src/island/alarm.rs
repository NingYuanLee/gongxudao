//! 番茄到点提醒。图标与序仔均支持双击，序仔上的拖动不能转为蹴鞠或误认成点击。
use super::*;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Target {
    Timer,
    Pet,
}
struct Tap {
    target: Target,
    at: u32,
    point: POINT,
    received: Instant,
}
#[derive(Default)]
pub(super) struct Controls {
    pub down: Option<POINT>,
    first: Option<Tap>,
}
impl Controls {
    pub fn moved(&mut self, point: POINT, threshold: i32) {
        if self.down.is_some_and(|start| {
            start.x.abs_diff(point.x) >= threshold as u32
                || start.y.abs_diff(point.y) >= threshold as u32
        }) {
            self.down = None;
            self.first = None;
        }
    }
}
impl Island {
    pub(super) unsafe fn sync_alarm(&mut self, pet: &mut pet::Pet) {
        let ringing = time_cards::ringing();
        if ringing != pet.ringing() {
            self.last_tap = None;
            self.alarm = Controls::default();
            if ringing {
                // 在拖动途中到点，撤销这次未完成的手势，再锁定角色。
                if self.pet_drag.is_some() {
                    self.pet_pointer_up(pet, 0, 0, true);
                    SendMessageW(pet.hwnd, WM_CANCELMODE, 0, 0);
                }
                pet.ring_timer();
                self.notices_changed();
            } else {
                pet.dismiss_timer();
                self.bubble.hide();
            }
            self.sync_mode(pet);
        }
        let expired = self.alarm.first.take_if(|a| {
            ringing && a.received.elapsed() >= Duration::from_millis(GetDoubleClickTime() as u64)
        });
        if expired.is_some_and(|a| a.target == Target::Timer) {
            self.toggle_time_card(OPEN_POMODORO);
        }
    }
    pub(super) unsafe fn alarm_tap(
        &mut self,
        pet: &mut pet::Pet,
        target: Target,
        point: POINT,
        at: u32,
    ) {
        if !time_cards::ringing() {
            return;
        }
        let is_double = self.alarm.first.as_ref().is_some_and(|f| {
            f.target == target
                && at.wrapping_sub(f.at) <= GetDoubleClickTime()
                && point.x.abs_diff(f.point.x) <= GetSystemMetrics(SM_CXDOUBLECLK).max(4) as u32 / 2
                && point.y.abs_diff(f.point.y) <= GetSystemMetrics(SM_CYDOUBLECLK).max(4) as u32 / 2
        });
        if is_double {
            if let Some(card) = &self.time_card {
                card.dismiss_alarm();
            }
            self.sync_alarm(pet);
        } else {
            self.alarm.first = Some(Tap {
                target,
                point,
                at,
                received: Instant::now(),
            });
        }
    }
}
