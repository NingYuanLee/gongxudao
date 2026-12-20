//! 固定门洞、门帘与右侧信息的横向收放。只在 UI 线程发布实际显示进度。
use super::*;
use crate::config::dock::Edge;
use std::{cell::Cell, time::Instant};

/// 44 DIP 的窗口，左右留出相同的边距。信息收起后不保留透明占位。
pub(super) const WIDTH: i32 = pet::TUCK_SIDE + 2 * pet::TUCK_X;
const DURATION: f32 = 0.265;
#[cfg(test)]
mod tests;
const PERCHED: f32 = 0.9;

#[derive(Clone, Copy)]
pub(super) struct View {
    pub curtain: f32,
    pub reveal: f32,
    pub collapsed: bool,
}
impl View {
    pub fn expanded(self) -> bool {
        self.reveal >= 1. && !self.collapsed
    }
    pub fn closed(self) -> bool {
        self.reveal <= 0. && self.collapsed
    }
    pub fn moving(self) -> bool {
        !self.expanded() && !self.closed()
    }
    pub(super) fn needs_animation(self) -> bool {
        !self.closed() || (self.curtain * 40.).round() < 36. || time_cards::ringing()
    }
}
thread_local! {
    static VIEW:Cell<View>=const { Cell::new(View{curtain:PERCHED,reveal:1.,collapsed:false}) };
}
pub(super) fn view() -> View {
    VIEW.get()
}

pub(super) struct Motion {
    last: Instant,
    fraction: f32,
    collapsed: bool,
    curtain: f32,
    ringing: bool,
}
impl Motion {
    pub fn new(free: bool, collapsed: bool) -> Self {
        let motion = Self {
            last: Instant::now(),
            fraction: if collapsed { 0. } else { 1. },
            collapsed,
            curtain: if free { 0. } else { PERCHED },
            ringing: false,
        };
        motion.publish();
        motion
    }
    fn publish(&self) {
        let f = self.fraction;
        VIEW.set(View {
            reveal: f * f * (3. - 2. * f),
            collapsed: self.collapsed,
            curtain: self.curtain,
        });
    }
    fn step(&mut self, dt: f32, target: Option<f32>, ringing: bool) {
        let travel = dt / DURATION;
        self.fraction =
            (self.fraction + if self.collapsed { -travel } else { travel }).clamp(0., 1.);
        if let Some(target) = target {
            // 拖出后立刻甩球时，爬窗的末帧可能被滚动代替。布帘仍会沿原方向收拢。
            let max_step = dt * 8.5;
            self.curtain += (target - self.curtain).clamp(-max_step, max_step);
        }
        self.ringing = ringing;
        self.publish();
    }
}

impl Island {
    pub(super) unsafe fn toggle_home(&mut self) {
        let mut prefs = settings::snapshot();
        let collapsed = !self.home.collapsed;
        // 横向贴边时保持入口的屏幕位置。右侧空间不足时只移动让内容回到工作区所需的距离。
        if let Some(dock) = prefs
            .dock
            .as_mut()
            .filter(|p| matches!(p.edge, Edge::Top | Edge::Bottom))
        {
            let d = dpi(self.hwnd);
            let mut rect = RECT::default();
            GetWindowRect(self.hwnd, &mut rect);
            let left = crate::shell::silhouette::body_rect(rect, d).left;
            let work = super::dock::work_area(self.hwnd);
            let w = scale(
                if collapsed {
                    WIDTH
                } else {
                    information::current(d).base_width
                },
                d,
            );
            let space = (work.right - work.left - w).max(1);
            dock.fraction = ((left - work.left) as f64 / space as f64).clamp(0., 1.);
        }
        prefs.island_collapsed = collapsed;
        if let Err(e) = settings::save(prefs) {
            eprintln!("主岛收放状态无法保存 {e}");
        }
        self.close_cards();
        if let Some(panel) = &self.notices {
            panel.hide();
        }
        if let Some(panel) = &self.clipboard_panel {
            panel.hide();
        }
        self.home.last = Instant::now();
        self.home.collapsed = collapsed;
        self.home.publish();
        self.shelf.sync();
    }
    pub(super) unsafe fn sync_home(&mut self, pet: &pet::Pet) {
        let now = Instant::now();
        let dt = (now - self.home.last).as_secs_f32().min(0.10);
        self.home.last = now;
        let old = view();
        let ringing = time_cards::ringing();
        let alarm_changed = ringing != self.home.ringing;
        self.home.step(dt, pet.curtain_opening(), ringing);
        // 已抓到帘脚时用手腕的实际开度，停住或反向时都不让布帘继续滑动。
        if pet.pulling_curtain() {
            if let Some(open) = pet.curtain_opening() {
                self.home.curtain = open;
                self.home.publish();
            }
        }
        let next = view();
        if old.reveal != next.reveal || (!next.expanded() && alarm_changed) {
            let mut rect = RECT::default();
            GetWindowRect(self.hwnd, &mut rect);
            self.layout();
            let mut moved = RECT::default();
            GetWindowRect(self.hwnd, &mut moved);
            crate::pet::offset_with_owner(self.hwnd, moved.left - rect.left, moved.top - rect.top);
        } else if (old.curtain * 40.).round() != (next.curtain * 40.).round()
            && IsWindowVisible(self.hwnd) != 0
        {
            InvalidateRect(self.hwnd, null(), 0);
        }
    }
}
