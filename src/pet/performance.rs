//! 帧时钟、静息时的绘制调度和按需开启的性能采样。
use std::{path::PathBuf, time::Instant};
use std::{ptr::null, time::Duration};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, WAIT_FAILED, WAIT_OBJECT_0},
    System::Threading::*,
    UI::WindowsAndMessaging::*,
};

const FRAME: Duration = Duration::from_nanos(16_666_667);

/// A one-shot waitable timer shares the UI thread's input wait. It does not
/// change the system timer resolution, spin, or enqueue catch-up frames.
pub struct FrameClock {
    timer: HANDLE,
    next: Instant,
}

impl FrameClock {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let mut timer = CreateWaitableTimerExW(
                null(),
                null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS,
            );
            if timer.is_null() {
                timer = CreateWaitableTimerExW(null(), null(), 0, TIMER_ALL_ACCESS);
            }
            if timer.is_null() {
                return Err(std::io::Error::last_os_error().to_string());
            }
            let mut result = Self {
                timer,
                next: Instant::now(),
            };
            result.advance()?;
            Ok(result)
        }
    }

    pub fn due(&self) -> bool {
        Instant::now() >= self.next
    }

    pub fn advance(&mut self) -> Result<(), String> {
        let now = Instant::now();
        self.next += FRAME;
        if self.next <= now {
            self.next = now + FRAME;
        }
        let ns = self
            .next
            .saturating_duration_since(Instant::now())
            .as_nanos();
        let due = -(ns.div_ceil(100).max(1) as i64);
        if unsafe { SetWaitableTimerEx(self.timer, &due, 0, None, null(), null(), 0) } == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(())
    }

    pub fn wait(&self) -> Result<bool, String> {
        let result = unsafe {
            MsgWaitForMultipleObjectsEx(1, &self.timer, INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
        };
        if result == WAIT_FAILED {
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(result == WAIT_OBJECT_0)
    }
}

impl Drop for FrameClock {
    fn drop(&mut self) {
        unsafe {
            CancelWaitableTimer(self.timer);
            CloseHandle(self.timer);
        }
    }
}

pub struct FrameProfile {
    path: PathBuf,
    last: Option<Instant>,
    intervals: Vec<f64>,
    draws: Vec<f64>,
    finished: bool,
    last_presented: Option<Instant>,
    deliveries: Vec<f64>,
}

impl FrameProfile {
    pub fn from_env() -> Option<Self> {
        Some(Self {
            path: std::env::var_os("GONGXUDAO_PROFILE_PATH")?.into(),
            last: None,
            intervals: Vec::with_capacity(600),
            draws: Vec::with_capacity(600),
            finished: false,
            last_presented: None,
            deliveries: Vec::with_capacity(600),
        })
    }

    pub fn record(&mut self, started: Instant, fresh: bool) {
        if self.finished {
            return;
        }
        if let Some(last) = self.last {
            self.intervals
                .push(started.duration_since(last).as_secs_f64() * 1000.);
        }
        self.last = Some(started);
        if fresh {
            if let Some(last) = self.last_presented.replace(started) {
                self.deliveries
                    .push(started.duration_since(last).as_secs_f64() * 1000.);
            }
        }
        self.draws.push(started.elapsed().as_secs_f64() * 1000.);
        if self.intervals.len() < 600 {
            return;
        }
        let mean = self.intervals.iter().sum::<f64>() / self.intervals.len() as f64;
        let over_25 = self.intervals.iter().filter(|&&t| t > 25.).count();
        self.intervals.sort_by(f64::total_cmp);
        self.draws.sort_by(f64::total_cmp);
        let mut report = format!("samples={}\nfps={:.2}\ninterval_p50_ms={:.3}\ninterval_p95_ms={:.3}\ninterval_max_ms={:.3}\ninterval_over_25ms={}\ndraw_p50_ms={:.3}\ndraw_p95_ms={:.3}\ndraw_max_ms={:.3}\n",
            self.intervals.len(),1000./mean,self.intervals[300],self.intervals[570],self.intervals[599],over_25,
            self.draws[300],self.draws[570],self.draws[self.draws.len()-1]);
        let samples = self.deliveries.len();
        self.deliveries.sort_by(f64::total_cmp);
        report.push_str(&format!(
            "fresh_frames={}\nfresh_fps={:.2}\n",
            samples,
            1000. * samples as f64 / (mean * self.intervals.len() as f64)
        ));
        if samples > 0 {
            report.push_str(&format!(
                "fresh_p95_ms={:.3}\nfresh_max_ms={:.3}\n",
                self.deliveries[samples * 95 / 100],
                self.deliveries[samples - 1]
            ));
        }
        let _ = std::fs::write(&self.path, report);
        self.deliveries = Vec::new();
        self.finished = true;
        self.intervals.clear();
        self.intervals.shrink_to_fit();
        self.draws.clear();
        self.draws.shrink_to_fit();
    }
}

/// 仿真和命中仍逐拍更新。光标静止后只合并肉眼难辨的站姿变化；比较上一次提交的姿态，
/// 让缓慢变化可以累积。对眨眼、表情、迈步和交互一律立即交付。
#[derive(Default)]
pub(super) struct RestPaint {
    last: Option<(super::character::Frame, u32, f64)>,
}
impl RestPaint {
    pub(super) fn required(
        &mut self,
        f: super::character::Frame,
        core: u32,
        now: f64,
        quiet: bool,
    ) -> bool {
        if !quiet
            || f.mode != 0
            || f.clip != "stand"
            || f.home.is_some()
            || f.stride.is_some()
            || f.zoom != [1.; 2]
        {
            self.last = None;
            return true;
        }
        if let Some((old, size, at)) = self.last {
            if now >= at
                && now - at < 0.5
                && core == size
                && f.from == old.from
                && f.to == old.to
                && f.tucked == old.tucked
                && f.face == old.face
                && f.motions == old.motions
                && f.live[2] == old.live[2]
                && (f.progress - old.progress).abs() <= 0.013
                && f.live[11] == old.live[11]
            {
                // 旋转用耳尖与尾尖相对转轴的距离估计像素位移。趴窗时尾巴由窗台挡住。
                let factor = core as f32 / if f.tucked { 110. } else { 180. };
                let weights = [
                    0.33,
                    0.33,
                    0.,
                    0.61,
                    0.61,
                    if f.tucked { 0. } else { 1.05 },
                    0.26,
                    0.48,
                    0.64,
                    if f.tucked { 0.65 } else { 2.3 },
                    0.43,
                    0.,
                ];
                let shift = old
                    .live
                    .iter()
                    .zip(f.live)
                    .zip(weights)
                    .map(|((&a, b), k)| (a - b).abs() * k)
                    .fold(0.0, f32::max);
                // 完全静止时只做低频保底重画。表情有独立时间轴，保留原来的更新精度。
                let (window, pixels) = if f.face > 0 {
                    (0.048, 0.18)
                } else {
                    (0.092, 0.30)
                };
                if (shift == 0. && f.progress == old.progress)
                    || (now - at < window && shift * factor < pixels)
                {
                    return false;
                }
            }
        }
        self.last = Some((f, core, now));
        true
    }
}
#[cfg(test)]
mod tests {
    use super::RestPaint;
    use crate::pet::character::Frame;
    #[test]
    fn merged_rests_keep_full_input_and_visible_motion() {
        let mut q = RestPaint::default();
        let mut f = Frame::new(0, 0, 0, "stand");
        assert!(q.required(f, 180, 0., true));
        f.live[9] = 0.01;
        assert!(!q.required(f, 180, 0.016, true));
        assert!(!q.required(f, 180, 0.033, true));
        assert!(!q.required(f, 180, 0.050, true));
        f.live[2] = 0.1;
        assert!(q.required(f, 180, 0.066, true));
        f.face = 1;
        assert!(q.required(f, 180, 0.083, true));
        f.live[5] += 0.8;
        assert!(q.required(f, 180, 0.100, true));
        assert!(q.required(f, 180, 0.116, false));
        assert!(q.required(f, 180, 0.132, true));
        f.tucked = true;
        assert!(q.required(f, 110, 0.149, true));
        f.live[5] += 4.;
        assert!(!q.required(f, 110, 0.165, true));
        f.clip = "transition";
        assert!(q.required(f, 110, 0.18, true));
        assert!(q.required(f, 110, 0.2, true));
    }
    #[test]
    fn rest_budget_is_cumulative_and_applies_only_to_visible_channels() {
        let mut q = RestPaint::default();
        let mut f = Frame::new(0, 0, 0, "stand");
        f.tucked = true;
        assert!(q.required(f, 110, 0., true));
        f.live[5] = 40.;
        assert!(!q.required(f, 110, 0.42, true));
        assert!(q.required(f, 110, 0.51, true));
        f.live[3] = 0.25;
        assert!(!q.required(f, 110, 0.526, true));
        f.live[3] = 0.5;
        assert!(q.required(f, 110, 0.543, true));
        f.live[4] = 0.07;
        assert!(!q.required(f, 110, 0.6, true));
        assert!(q.required(f, 110, 0.643, true));
        f.face = 2;
        assert!(q.required(f, 110, 0.660, true));
        f.progress = 0.01;
        assert!(q.required(f, 110, 0.710, true));
        assert!(q.required(f, 220, 0.726, true));
        f.live[3] += 0.26;
        assert!(q.required(f, 220, 0.743, true));
        f.motions.toggle(crate::config::follow::Motion::RightEar);
        assert!(q.required(f, 220, 0.760, true));
        assert!(q.required(f, 220, 0.761, false));
    }
}
