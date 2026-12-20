//! 滚开和回家时的脚下轨迹。速度取已显示的滚动帧，画面等待时不插入直线或重置草簇。
use super::*;
use crate::pet::{character::Frame, monitor_work, Pet};
use windows_sys::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTONEAREST};

#[derive(Default)]
pub(in crate::pet) struct Journey {
    trail: Option<Layer>,
    grass: turf::Turf,
    previous: Option<POINT>,
    kind: &'static str,
    side: i32,
    flight: Flight,
    elapsed: f32,
}
impl Pet {
    pub(in crate::pet) unsafe fn roll_marks(
        &mut self,
        dt: f32,
        shown: Frame,
        dst: POINT,
        fresh: bool,
    ) {
        if self.game.is_some() || self.announcing() || self.dragging {
            self.journey = None;
            return;
        }
        let live = matches!(shown.clip, "rollHome" | "playRoll")
            && shown.home.is_some()
            && shown.progress >= 0.49
            && shown.live[1] >= 0.92;
        if !live && self.journey.is_none() {
            return;
        }
        let n = self.surface.side;
        let j = self.journey.get_or_insert_with(Journey::default);
        j.grass.tick(dt);
        j.elapsed += dt;
        if !live {
            j.trail = None;
            j.previous = None;
            if j.grass.sprigs.is_empty() {
                self.journey = None;
            }
            return;
        }
        if !fresh {
            if j.elapsed >= 0.08 {
                j.trail = None;
            }
            return;
        }
        let center = POINT {
            x: dst.x + n / 2,
            y: dst.y + n / 2,
        };
        let work = monitor_work(MonitorFromPoint(center, MONITOR_DEFAULTTONEAREST));
        if j.kind != shown.clip || j.side != n || j.previous.is_none() {
            *j = Journey {
                kind: shown.clip,
                side: n,
                previous: Some(center),
                ..Default::default()
            };
            j.grass.follow(self.owner, self.hwnd, work, n, center);
            return;
        }
        let previous = j.previous.replace(center).unwrap();
        let dx = (center.x - previous.x) as f32;
        let dy = (center.y - previous.y) as f32;
        let delta = dx.hypot(dy);
        if delta < 0.5 {
            if j.elapsed > 0.04 {
                j.trail = None;
            }
            return;
        }
        j.grass.follow(self.owner, self.hwnd, work, n, center);
        let dt = std::mem::take(&mut j.elapsed).max(1. / 120.);
        if delta > 4. * n as f32 {
            j.trail = None;
            j.flight.distance = 0.;
            return;
        }
        let scale = n as f32 / FREE_SIDE as f32;
        let speed = delta / (scale * dt);
        let moving = ease((speed - 34.) / 200.);
        let intensity = (0.32 + 0.68 * ease((speed - 110.) / 870.))
            * moving
            * ease((shown.progress - 0.49) / 0.38);
        j.flight.distance += delta;
        if intensity < 0.005 {
            j.trail = None;
            return;
        }
        // 回家时速度较轻，保留近处一层浅残影。远处的影子逐层随速度增加。
        let reach = (speed + 265. * moving) * scale / delta;
        j.flight.velocity = [dx * reach, dy * reach];
        shadow(
            &mut j.trail,
            (self.owner, self.hwnd),
            work,
            center,
            &self.surface,
            &j.flight,
            intensity,
        );
    }

    #[cfg(test)]
    pub(crate) fn rolling_marks(&self) -> (usize, bool) {
        self.journey
            .as_ref()
            .map_or((0, false), |j| (j.grass.sprigs.len(), j.trail.is_some()))
    }
}
