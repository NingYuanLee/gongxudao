//! 跟随中的短暂回应。临时表情不改菜单选择，指针速度以每秒移动的角色宽度计。
#[derive(Default)]
pub(super) struct Reaction {
    face: usize,
    until: f32,
}
impl Reaction {
    pub fn show(&mut self, face: usize, seconds: f32, now: f32, speed: f32) {
        self.face = face;
        self.until = now + seconds / speed;
    }
    pub fn retime(&mut self, now: f32, ratio: f32) {
        if self.until > now {
            self.until = now + (self.until - now) * ratio;
        }
    }
    pub fn pat(&mut self, now: f32, speed: f32) {
        self.show(1, 2., now, speed);
    }
    pub fn pointer(
        &mut self,
        now: f32,
        dt: f32,
        speed: f32,
        (x, y): (f32, f32),
        (dx, dy): (f32, f32),
    ) {
        // 一帧内已从左边划到右边时，取线段与序仔的最近距离。跳过菜单停顿后的首帧。
        let length = dx.hypot(dy);
        if dt >= 0.1 || length < (dt * 16.).max(0.16) {
            return;
        }
        let t = ((x * dx + y * dy) / (length * length)).clamp(0., 1.);
        if (x - t * dx).hypot(y - t * dy) >= 2. {
            return;
        }
        let near = x.hypot(y) < 0.5 && (x - dx).hypot(y - dy) > x.hypot(y);
        if now >= self.until || (near && self.face == 5) {
            self.show(if near { 6 } else { 5 }, 1.1, now, speed);
        }
    }
    pub fn face(&self, now: f32, manual: Option<usize>, idle: f32) -> usize {
        if now < self.until {
            self.face
        } else {
            manual.unwrap_or(if idle > 40. { 3 } else { 0 })
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_and_automatic_faces_return_after_taps_and_a_fast_pass() {
        for manual in [None, Some(0), Some(4), Some(7)] {
            let mut r = Reaction::default();
            let face = |r: &Reaction, t| r.face(t, manual, 0.);
            r.pat(0., 1.);
            assert_eq!(face(&r, 0.2), 1);
            r.pat(0.25, 1.);
            r.pointer(0.26, 0.016, 1., (0., 0.), (1., 1.));
            assert_eq!(face(&r, 0.27), 1);
            r.retime(1.25, 0.5);
            assert_eq!(face(&r, 1.7), 1);
            assert_eq!(face(&r, 1.76), manual.unwrap_or(0));
            r.pat(2., 1.);
            assert_eq!(face(&r, 2.), 1);
            r.pointer(5., 0.02, 1., (4., 1.), (8., 0.));
            assert_eq!(face(&r, 5.), 5);
            r.pointer(5.03, 0.02, 1., (0., 0.), (-4., -1.));
            assert_eq!(face(&r, 5.03), 6);
            assert_eq!(face(&r, 6.2), manual.unwrap_or(0));
            assert_eq!(r.face(7., manual, 41.), manual.unwrap_or(3));
        }
    }
    #[test]
    fn ignores_slow_distant_and_stale_samples_at_different_frame_rates() {
        for hz in [30., 60., 120.] {
            let dt = 1. / hz;
            let mut r = Reaction::default();
            r.pointer(0., dt, 1., (1., 0.), (dt * 6., 0.));
            r.pointer(0., dt, 1., (1., 4.), (dt * 38., 0.));
            r.pointer(0., 0.1, 1., (0., 0.), (6., 0.));
            assert_eq!(r.face(0., None, 0.), 0);
            r.pointer(1., dt, 1., (0., 0.), (dt * 30., 0.));
            assert_eq!(r.face(1., None, 0.), 6);
        }
    }
}
