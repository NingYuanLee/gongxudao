//! 番茄时钟的持续通知与系统消息共用一个模式。两件道具分开收放，互不覆盖。
use super::{behavior::Mode, character::Frame, Pet};

#[derive(Default)]
pub(super) struct Alarm {
    time: f32,
    lift: f32,
    closing: bool,
}
impl Pet {
    pub fn ringing(&self) -> bool {
        self.alarm.as_ref().is_some_and(|a| !a.closing)
    }
    pub fn showing_alarm(&self) -> bool {
        self.announcement.is_none()
            && self
                .alarm
                .as_ref()
                .is_some_and(|a| !a.closing && a.lift > 0.80)
    }
    pub fn ring_timer(&mut self) {
        if self.ringing() {
            return;
        }
        self.scene_menu.dismiss();
        self.dragging = false;
        self.clear_drag_samples();
        if let Some(point) = self.stop_glide() {
            self.landed = Some(point);
        }
        self.letter = None;
        if !self.system_call {
            self.announcement = None;
        }
        self.change_mode(Mode::Notification);
        self.alarm = Some(Alarm::default());
    }
    pub fn dismiss_timer(&mut self) {
        if let Some(a) = self.alarm.as_mut() {
            a.closing = true;
        }
    }
    pub fn system_message(&mut self) {
        if self.letter.take().is_some() {
            self.announcement = None;
        }
        self.system_call = true;
        self.begin_call();
    }
    pub(super) fn advance_notice(&mut self, frame: &mut Frame, dt: f32, speed: f32) -> bool {
        if !self.announcing() {
            return false;
        }
        let ready = self.passage.out()
            && !frame.crossing()
            && self.playback.ready()
            && frame.stride.is_none();
        if !ready {
            return false;
        }
        let call = self.announcement.is_some();
        if let Some(alarm) = self.alarm.as_mut() {
            let lowering = call || alarm.closing;
            alarm.lift = if lowering {
                (alarm.lift - dt * speed / 0.205).max(0.)
            } else {
                (alarm.lift + dt * speed / 0.285).min(1.)
            };
            if alarm.lift > 0. {
                // 插播期间只收下番茄钟，保留下一个循环的位置。
                if !lowering {
                    alarm.time = (alarm.time + dt * speed).rem_euclid(1.8);
                }
                *frame = Frame::new(1, 2, 2, "timerAlarm");
                frame.progress = alarm.time / 1.8;
                return false;
            }
            if alarm.closing {
                self.alarm = None;
                if !call {
                    return true;
                }
            }
        }
        if let Some(action) = &mut self.announcement {
            let done = action.advance(dt, speed, true);
            *frame = Frame::new(
                1,
                0,
                0,
                if self.letter.is_some() {
                    "letter"
                } else {
                    "announce"
                },
            );
            frame.progress = action.progress();
            return done;
        }
        false
    }
    pub(super) fn alarm_lift(&self) -> f32 {
        self.alarm.as_ref().map_or(0., |a| a.lift)
    }
}
