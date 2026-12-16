//! Owns the pet's attention. Notification presentation and message sources
//! use this boundary instead of writing directly into mouse-follow channels.
use crate::pet::animation::{Animation, HeldAttention, RigPose};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Follow,
    Notification,
}
impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Follow => "跟随",
            Self::Notification => "通知",
        }
    }
}

#[derive(Default)]
pub struct Controller {
    animation: Animation,
    held: Option<HeldAttention>,
}
impl Controller {
    pub fn mode(&self) -> Mode {
        if self.held.is_some() {
            Mode::Notification
        } else {
            Mode::Follow
        }
    }
    /// Idempotent: repeated requests do not restart an action or change its aim.
    pub fn set_mode(&mut self, mode: Mode) -> bool {
        if self.mode() == mode {
            return false;
        }
        match mode {
            Mode::Follow => {
                self.animation.resume_attention();
                self.held = None;
            }
            Mode::Notification => self.held = Some(self.animation.hold_attention()),
        }
        true
    }
    pub fn update(&mut self, x: f32, y: f32, dt: f32, mood: usize) -> RigPose {
        match self.held {
            Some(held) => self.animation.update_held(held, dt, mood),
            None => self.animation.update(x, y, dt, mood),
        }
    }
    pub fn face_front_for_notification(&mut self) {
        self.held = Some(self.animation.front_attention());
    }
    pub fn playback_speed(&self) -> f32 {
        self.animation.playback_speed()
    }
    pub fn set_playback_speed(&mut self, speed: f32) {
        self.animation.set_playback_speed(speed);
    }
    pub fn debug_region(&self) -> (u8, Option<usize>) {
        self.animation.debug_region()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f32 = 1. / 60.;
    #[test]
    fn following_is_identical_to_existing_animation() {
        let mut behavior = Controller::default();
        let mut original = Animation::default();
        for frame in 0..1800 {
            let (x, y) =
                [(0., 0.4), (4., -3.), (1., 1.8), (-1., 1.8), (-4., -3.)][(frame / 180) % 5];
            let speed = [0.5, 1.25, 3.][(frame / 150) % 3];
            behavior.set_playback_speed(speed);
            original.set_playback_speed(speed);
            assert_eq!(behavior.update(x, y, DT, 0), original.update(x, y, DT, 0));
            assert_eq!(behavior.mode(), Mode::Follow);
        }
    }
    #[test]
    fn notification_ignores_mouse_and_repeated_entry_does_not_restart() {
        let mut a = Controller::default();
        let mut b = Controller::default();
        for _ in 0..180 {
            a.update(1., 1.8, DT, 0);
            b.update(1., 1.8, DT, 0);
        }
        assert!(a.set_mode(Mode::Notification));
        assert!(b.set_mode(Mode::Notification));
        for frame in 0..1200 {
            assert!(!a.set_mode(Mode::Notification));
            let actual = a.update(6. * (frame as f32 * 0.1).cos(), -7., DT, 0);
            assert_eq!(actual, b.update(-9., 10., DT, 0));
            assert_eq!(a.mode(), Mode::Notification);
        }
    }
    #[test]
    fn notification_keeps_pose_and_gaze_but_micro_animations_continue() {
        let mut behavior = Controller::default();
        let mut before = RigPose::default();
        for _ in 0..180 {
            before = behavior.update(0.2, 0.3, DT, 0);
        }
        behavior.set_mode(Mode::Notification);
        let mut blink = false;
        let mut breathing = false;
        let mut ears = false;
        for _ in 0..1200 {
            let pose = behavior.update(6., 5., DT, 0);
            assert_eq!(pose.gaze, before.gaze);
            assert_eq!(pose.head, before.head);
            assert_eq!(pose.body, before.body);
            assert!(pose.ground_pose.is_none() && pose.side_pose.is_none());
            blink |= pose.blink > 0.5;
            breathing |= (pose.breath - before.breath).abs() > 0.1;
            ears |= pose.ears != before.ears;
        }
        assert!(blink && breathing && ears);
    }
    #[test]
    fn grounding_finishes_before_holding_and_resume_uses_latest_cursor() {
        let mut behavior = Controller::default();
        for _ in 0..180 {
            behavior.update(0., 0.3, DT, 0);
        }
        for _ in 0..18 {
            behavior.update(1., 1.8, DT, 0);
        }
        behavior.set_mode(Mode::Notification);
        let gaze = behavior.update(-8., -8., DT, 0).gaze;
        let mut pose = RigPose::default();
        for _ in 0..240 {
            pose = behavior.update(-8., -8., DT, 0);
        }
        assert_eq!(pose.gaze, gaze);
        assert_eq!(behavior.debug_region(), (1, Some(3)));
        assert_eq!(
            pose.ground_pose.map(|p| (p.edge, p.progress)),
            Some((2, 0.5))
        );
        assert!(behavior.set_mode(Mode::Follow));
        assert!(!behavior.set_mode(Mode::Follow));
        for _ in 0..360 {
            pose = behavior.update(0., 0.3, DT, 0);
        }
        assert_eq!(behavior.debug_region().0, 0);
        assert!(pose.ground_pose.is_none() && pose.side_pose.is_none());
        assert_eq!(pose.body.direction, None);
    }
    #[test]
    fn announcement_reaches_front_without_reading_new_mouse_targets() {
        for target in [(5., -2.), (-4., -3.), (1., 1.8), (-1., 1.8), (0., 4.)] {
            let mut c = Controller::default();
            for _ in 0..180 {
                c.update(target.0, target.1, DT, 0);
            }
            c.face_front_for_notification();
            let mut pose = RigPose::default();
            for _ in 0..600 {
                pose = c.update(8., 8., DT, 0);
            }
            assert_eq!(c.mode(), Mode::Notification);
            assert_eq!(pose.head.direction, None);
            assert_eq!(pose.body.direction, None);
            assert!(
                pose.ground_pose.is_none()
                    && pose.side_pose.is_none()
                    && pose.center_head_transition.is_none()
            );
            assert!(pose.gaze.0.abs() < 0.01 && (pose.gaze.1 - 0.12).abs() < 0.01);
        }
    }
}
