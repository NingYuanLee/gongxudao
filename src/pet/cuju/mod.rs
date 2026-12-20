//! 桌面蹴鞠。瞄准时仍可拖放，真正甩出才计次。滚动与普通滑行共用轨迹和碰撞子步。
mod assist;
mod ball;
mod burrow;
mod effects;
mod feedback;
mod field;
mod ink;
mod portal;
#[cfg(test)]
mod tests;
mod wind;
pub(super) use effects::journey::Journey;
pub(super) use feedback::Feedback;
pub(crate) use portal::hide_for_owner;

use super::{
    behavior::Mode,
    character::{Choice, Frame, Playback},
    glide::{Glide, Tuning},
    monitor_work,
    passage::Passage,
    rect_of, scale,
    wander::Random,
    Pet, FREE_SIDE,
};
use crate::{config::settings, services::cuju as scores};
use ball::{Event, Flight};
use effects::Effects;
use field::Gate;
use portal::Layer;
use windows_sys::Win32::{
    Foundation::{POINT, RECT},
    Graphics::Gdi::{MonitorFromRect, MONITOR_DEFAULTTONEAREST},
    UI::{
        HiDpi::GetDpiForWindow,
        WindowsAndMessaging::{GetWindowRect, ShowWindow, SW_HIDE},
    },
};

const FOLD: f32 = 0.14;
const FALL: f32 = 0.34;
const UNFOLD: f32 = 0.32;
const PEEK: f32 = 0.62;

#[derive(Clone, Copy)]
enum Phase {
    Aim,
    Roll(scores::Ticket),
    Sink(POINT),
    Miss,
    Peek,
}

pub(super) struct Game {
    gate: Gate,
    portal: Option<Layer>,
    burrow: Option<burrow::Burrow>,
    wind: Option<wind::Wind>,
    vane: Option<Layer>,
    resume: Option<Choice>,
    phase: Phase,
    age: f32,
    elapsed: f32,
    flight: Flight,
    effects: Effects,
    fold: f32,
    bounces: u32,
}

fn ease(value: f32) -> f32 {
    let t = value.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Game {
    fn new(gate: Gate, portal: Layer, resume: Option<Choice>, effects: Effects) -> Self {
        Self {
            gate,
            resume,
            portal: Some(portal),
            burrow: None,
            wind: None,
            vane: None,
            phase: Phase::Aim,
            age: 0.,
            elapsed: 0.,
            flight: Flight::default(),
            effects,
            fold: 0.,
            bounces: 0,
        }
    }
    pub(super) fn status(&self) -> &'static str {
        match self.phase {
            Phase::Aim if self.wind.is_some_and(|w| w.strength == 0) => "挑战 · 当前无风",
            Phase::Aim if self.wind.is_some() => "挑战 · 箭头指向风吹去的方向",
            Phase::Aim if self.gate.difficulty == settings::Difficulty::Assist => {
                "开挂 · 背向直滚，反弹后重新判断"
            }
            Phase::Aim => "拖住序仔，朝屏幕边缘的洞口甩出",
            Phase::Roll(_) => "滚动中",
            Phase::Peek if self.burrow.is_some() => "进球！正在钻回小窝",
            Phase::Sink(_) | Phase::Peek => "进球！",
            Phase::Miss => "停稳啦",
        }
    }

    pub(super) fn launch(&mut self) {
        if matches!(self.phase, Phase::Aim) {
            self.age = 0.;
            self.phase = Phase::Roll(scores::kick());
        }
    }

    unsafe fn advance(
        &mut self,
        glide: &mut Glide,
        dt: f32,
        scale: f32,
        side: i32,
        work: RECT,
        tuning: Tuning,
    ) -> (bool, Option<scores::Goal>) {
        let Phase::Roll(ticket) = self.phase else {
            return (false, None);
        };
        if !self.gate.same_screen(work, side) {
            // 分辨率、DPI 或工作区中途变化时不把旧洞口映射成一次假进球。
            self.miss();
            return (false, None);
        }
        // 位置从松手起立即推进。按收身进度渐入每一步的转角，避免跨过 360° 时倒转。
        let angle = self.flight.angle;
        let event = self.flight.advance(glide, dt, scale, self.gate, tuning);
        let spin = ease((self.fold - 0.18) / 0.82);
        self.flight.angle = (angle + (self.flight.angle - angle) * spin) % 360.;
        match event {
            Event::Rolling => (true, None),
            Event::Bounce(hit) => {
                self.bounces = self.bounces.saturating_add(1);
                if let Err(e) = self.effects.impact(hit, self.bounces) {
                    eprintln!("蹴鞠撞痕显示失败 {e}");
                }
                (true, None)
            }
            Event::Score(accuracy) => {
                self.phase = Phase::Sink(glide.position());
                self.vane = None;
                self.age = 0.;
                self.effects.clear();
                (false, scores::goal(ticket, accuracy, self.bounces))
            }
            Event::Stopped => {
                self.miss();
                (false, None)
            }
        }
    }
    fn miss(&mut self) {
        self.portal = None;
        self.vane = None;
        self.phase = Phase::Miss;
        self.age = 0.;
        self.effects.clear();
        self.flight.angle = (self.flight.angle + 180.).rem_euclid(360.) - 180.;
    }
    /// 只取真实经过的时间，不能用倍速改变滚动距离或计分。
    unsafe fn tick(&mut self, dt: f32, position: &mut Option<POINT>, shown: Option<Frame>) -> bool {
        // 只限制收身、缩入和探头的视觉进度。滚动不等异步绘制，短球从当下姿态展开。
        let ball = shown.filter(|f| f.clip == "cuju");
        let curled = ball.is_some_and(|f| f.progress >= 0.85);
        let next = self.age + dt;
        self.age = match self.phase {
            Phase::Aim | Phase::Roll(_) => next,
            Phase::Sink(_) if self.age == 0. && !curled => 0.,
            Phase::Sink(_) => {
                let size = ball.map_or(1., |f| f.live[1]);
                if size > 0.8 {
                    next.min(FALL * 0.50)
                } else if size > 0.18 {
                    next.min(FALL * 0.86)
                } else {
                    next
                }
            }
            Phase::Peek => {
                let seen = shown
                    .filter(|f| f.clip == "cujuRise")
                    .map_or(0., |f| f.progress);
                next.min((seen + 0.22) * PEEK)
            }
            Phase::Miss if ball.is_some_and(|f| f.progress > 0.3) => next.min(UNFOLD * 0.93),
            Phase::Miss => next,
        };
        self.elapsed += dt;
        self.flight.tick(dt, ball);
        self.effects.tick(dt);
        let mut alpha = 0.42 + 0.58 * ease(self.elapsed / 0.15);
        if let Phase::Roll(_) | Phase::Sink(_) = self.phase {
            let delivered = ball.map_or(0., |f| f.progress);
            self.fold = (self.fold + dt / FOLD)
                .min(1.)
                .min((delivered + 0.49).max(self.fold));
        }
        match self.phase {
            Phase::Aim | Phase::Roll(_) => {}
            Phase::Miss => return self.age >= UNFOLD,
            Phase::Peek => return self.age >= PEEK,
            Phase::Sink(from) => {
                let t = self.age / FALL;
                let pull = ease(t * 1.6);
                let blend = |a: i32, b: i32| a + ((b - a) as f32 * pull).round() as i32;
                *position = Some(POINT {
                    x: blend(from.x, self.gate.target.x),
                    y: blend(from.y, self.gate.target.y),
                });
                alpha *= 1. - ease((t - 0.60) / 0.40);
            }
        }
        if let Some(vane) = &mut self.vane {
            vane.show(if matches!(self.phase, Phase::Aim) {
                242
            } else {
                212
            });
        }
        if let Some(portal) = &mut self.portal {
            portal.show((alpha * 255.) as u8);
        }
        false
    }
    pub(super) fn frame(&self) -> Option<Frame> {
        let mut f = Frame::new(5, 0, 0, "cuju");
        let mut curl = self.fold;
        let mut size = 1.;
        let mut angle = self.flight.angle;
        match self.phase {
            Phase::Aim => return None,
            Phase::Roll(_) => {}
            Phase::Miss => {
                let t = self.age / UNFOLD;
                angle *= 1. - ease(t / 0.65);
                curl *= 1. - ease((t - 0.20) / 0.80);
            }
            Phase::Sink(_) => {
                let t = self.age / FALL;
                size = 1. - 0.995 * ease((t - 0.11) / 0.78);
                angle += self.flight.angle.signum() * 118. * ease(t);
            }
            Phase::Peek => {
                f.clip = "cujuRise";
                f.tucked = true;
                f.progress = (self.age / PEEK).min(1.);
                return Some(f);
            }
        }
        f.progress = curl;
        let [squeeze_x, squeeze_y] = self.flight.squash();
        f.live[..4].copy_from_slice(&[angle, size, squeeze_x, squeeze_y]);
        Some(f)
    }
    pub(super) unsafe fn place(&mut self, dst: &mut POINT, surface: &super::Surface, shown: Frame) {
        if shown.clip != "cuju" || surface.side != self.gate.side {
            return;
        }
        if matches!(self.phase, Phase::Miss) {
            // 站起前让透明留白回到工作区，正常落脚点与持久化位置始终一致。
            let k = 1. - ease(self.age / UNFOLD);
            dst.x += (self.flight.return_delta[0] as f32 * k).round() as i32;
            dst.y += (self.flight.return_delta[1] as f32 * k).round() as i32;
        }
        if matches!(self.phase, Phase::Roll(_) | Phase::Miss) {
            self.effects.position(
                dst,
                surface,
                &self.flight,
                matches!(self.phase, Phase::Roll(_)) && shown.progress >= 0.94,
            );
        }
    }
}

impl Pet {
    pub fn cancel_cuju(&mut self) {
        let Some(game) = self.game.as_ref() else {
            return;
        };
        if matches!(game.phase, Phase::Aim) && game.resume.is_some() {
            self.choice = game.resume;
            self.set_mode(Mode::Scene);
        } else {
            self.set_mode(Mode::Follow);
        }
    }
    pub fn goal_pending(&self) -> bool {
        self.game
            .as_ref()
            .is_some_and(|game| matches!(game.phase, Phase::Sink(_)) || game.burrow.is_some())
    }
    /// 只有手动开局或真实拖动才创建窗口。鼠标事件频率远高于帧率，同屏不重绘门框。
    pub unsafe fn aim_cuju(&mut self, manual: bool) {
        if self.announcing() || crate::region_debug_enabled() {
            return;
        }
        if !manual && self.game.is_none() && !settings::snapshot().cuju_auto {
            return;
        }
        let side = scale(FREE_SIDE, GetDpiForWindow(self.owner).max(96));
        let actor = if self.free {
            self.free_pos.map(|pos| rect_of(pos, side))
        } else {
            None
        }
        .unwrap_or_else(|| self.contact_rect());
        let work = monitor_work(MonitorFromRect(&actor, MONITOR_DEFAULTTONEAREST));
        if self
            .game
            .as_ref()
            .is_some_and(|g| g.gate.same_screen(work, side))
        {
            return;
        }
        let mut body = RECT::default();
        GetWindowRect(self.owner, &mut body);
        let mut random = Random::new();
        let mut gate = Gate::random(work, side, body, actor, &mut random);
        let prefs = settings::snapshot();
        gate.difficulty = self
            .game
            .as_ref()
            .map_or(prefs.cuju_difficulty, |game| game.gate.difficulty);
        let wind = if gate.difficulty == settings::Difficulty::Challenge {
            Some(
                self.game
                    .as_ref()
                    .and_then(|game| game.wind)
                    .unwrap_or_else(|| wind::Wind::new(&mut random, prefs.cuju_wind)),
            )
        } else {
            None
        };
        let portal = match Layer::gate(self.owner, self.hwnd, gate) {
            Ok(portal) => portal,
            Err(error) => {
                eprintln!("蹴鞠洞口无法显示：{error}");
                self.cancel_cuju();
                return;
            }
        };
        if let Some(point) = self.stop_glide() {
            self.landed = Some(point);
        }
        // 只有瞄准，最终慢放或取消时，保留用户此前手动点播的情景。
        let resume = if manual {
            None
        } else {
            self.choice.or_else(|| self.game.as_ref()?.resume)
        };
        self.set_mode(Mode::Cuju);
        let effects = Effects::new(self.owner, self.hwnd, gate, portal.hwnd);
        let mut game = Game::new(gate, portal, resume, effects);
        if let Some(breeze) = wind {
            game.wind = Some(breeze);
            game.flight.breeze = breeze.acceleration();
            match breeze.layer(self.owner, self.hwnd, gate) {
                Ok(vane) => game.vane = Some(vane),
                Err(e) => eprintln!("风向标显示失败 {e}"),
            }
        }
        self.game = Some(game);
    }
    pub(super) unsafe fn advance_glide(
        &mut self,
        glide: &mut Glide,
        dt: f32,
        scale: f32,
        side: i32,
        work: RECT,
        tuning: Tuning,
    ) -> bool {
        let Some(game) = &mut self.game else {
            return glide.advance(dt, scale, side, work, tuning);
        };
        let (moving, goal) = game.advance(glide, dt, scale, side, work, tuning);
        if let Some(goal) = goal {
            // 计分成功才播放。计分签比洞口和回岛动作更长，不延长游戏占用。
            match Feedback::start(self.owner, self.hwnd, game.gate, &goal) {
                Ok(effect) => self.score_feedback = Some(effect),
                Err(error) => eprintln!("飘分无法显示：{error}"),
            }
        }
        moving
    }
    pub(super) unsafe fn tick_cuju(&mut self, dt: f32) {
        if let Some(game) = &mut self.game {
            if game.burrow.is_none() && game.tick(dt, &mut self.free_pos, self.shown) {
                self.set_mode(Mode::Follow);
            }
        }
    }
    pub(super) fn release_cuju(&mut self) {
        if self.glide.is_none() {
            self.cancel_cuju();
            return;
        }
        if let Some(game) = &mut self.game {
            self.landed = None;
            self.settle = None;
            self.passage = Passage::new(true);
            self.playback = Playback::default();
            game.launch();
        }
    }
    pub fn catch_ball(&mut self) {
        if self
            .game
            .as_ref()
            .is_some_and(|g| !matches!(g.phase, Phase::Aim))
        {
            self.cancel_cuju();
        }
    }
    /// 进球后先隐藏球。土包抵达左侧小窗，再开始掀帘探头。
    pub unsafe fn take_goal(&mut self) -> bool {
        let Some(game) = self.game.as_mut() else {
            return false;
        };
        if !matches!(game.phase, Phase::Sink(_)) || game.age < FALL {
            return false;
        }
        game.phase = Phase::Peek;
        game.burrow = burrow::Burrow::start(self.owner, self.hwnd, game.gate)
            .map_err(|e| eprintln!("地下回程不可用 {e}"))
            .ok();
        game.portal = None;
        game.age = 0.;
        self.shown = None;
        ShowWindow(self.hwnd, SW_HIDE);
        self.set_free(false);
        self.passage = Passage::new(false);
        self.playback = Playback::default();
        self.settle = None;
        self.landed = None;
        true
    }
}
