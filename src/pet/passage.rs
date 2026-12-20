//! 小窗与桌面之间的动作进度和落点。保留目标位置，出入途中可从当前帧折返。
use super::{
    character::{Choice, Frame, Playback},
    scale, FREE_SIDE,
};
use windows_sys::Win32::Foundation::{POINT, RECT};

mod play;
pub(super) use play::PlayState;
pub(super) mod reach;
mod roll;

#[cfg(test)]
mod tests;

pub(super) struct Passage {
    // 0 = both paws on the sill, 1 = standing on the desktop.
    amount: f32,
    returning: bool,
    pulled: bool,
    pub source: Option<POINT>,
    home: Option<roll::Roll>,
    reach: Option<reach::Reach>,
}

pub(super) struct Intent {
    pub outside: bool,
    pub region: i32,
    pub choice: Option<Choice>,
    pub peek: bool,
    pub dragging: bool,
    pub offset: [f32; 2],
}

impl Passage {
    pub fn new(outside: bool) -> Self {
        Self {
            amount: if outside { 1. } else { 0. },
            returning: false,
            pulled: false,
            source: None,
            home: None,
            reach: None,
        }
    }

    pub(super) fn approaching(&self) -> bool {
        self.reach.is_some()
    }
    pub fn out(&self) -> bool {
        self.amount == 1.
    }

    pub(super) fn finishing_pull(&self) -> bool {
        self.home.is_some() && !self.out()
    }

    pub fn perched(&self) -> bool {
        self.amount == 0.
    }

    pub fn advance(&mut self, playback: &mut Playback, dt: f32, intent: Intent) -> Frame {
        let Intent {
            outside,
            region,
            choice,
            peek,
            dragging,
            offset,
        } = intent;
        if self.perched() && !outside || self.out() && outside {
            self.pulled = false;
            if self.perched() {
                self.source = None;
            }
            return playback.advance(dt, region, choice, peek);
        }

        // Finish the grip or the turn on the same side of the window. A new selection
        // can replace the destination at any time, without resetting the current pose.
        self.pulled |= dragging;
        if !playback.ready() {
            let rate = if self.pulled {
                6.
            } else if playback.performing() {
                1.6
            } else {
                3.4
            };
            return playback.advance(dt * rate, 0, None, false);
        }
        if self.perched() || self.out() {
            self.returning = !outside;
        }
        // A saved free position may be an entire monitor away. Stretch only the airborne
        // beat so a long flight remains legible without slowing down the shoulder and paws.
        let airborne = smooth((self.amount - 0.39) / 0.12) * smooth((0.88 - self.amount) / 0.12);
        let travel = offset[0].hypot(offset[1]);
        let extra = if self.pulled {
            0.
        } else {
            ((travel - 360.) / 380.).clamp(0., 4.5)
        };
        let base = if self.returning { 1.58 } else { 1.50 };
        let seconds = base + airborne * extra;
        let speed = if self.pulled { 3.7 } else { 1. };
        let delta = speed * dt / seconds;
        self.amount = (self.amount + if outside { delta } else { -delta }).clamp(0., 1.);
        let mut frame = Frame::new(
            0,
            0,
            0,
            if self.returning {
                "climbIn"
            } else {
                "climbOut"
            },
        );
        frame.progress = if self.returning {
            1. - self.amount
        } else {
            self.amount
        };
        frame.bearing = offset.map(|v| v / travel.max(72.));
        frame
    }
}

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

pub(super) fn distance(frame: Frame) -> f32 {
    match frame.clip {
        "climbOut" => frame.progress,
        "climbIn" => 1. - frame.progress,
        _ if frame.tucked => 0.,
        _ => 1.,
    }
}

/// 趴窗时帘布拢在两侧。越沿时再让出一点，落地前合拢。途中折返使用同一个距离函数。
pub(super) fn curtain_opening(frame: Frame) -> f32 {
    if let Some(home) = frame.home {
        return home.opening;
    }
    if frame.clip == "cujuRise" {
        return smooth(frame.progress / 0.33) * (1. - 0.1 * smooth((frame.progress - 0.7) / 0.3));
    }
    let a = distance(frame);
    (0.9 + 0.1 * smooth((a - 0.05) / 0.23)) * (1. - smooth((a - 0.425) / 0.37))
}

pub(super) fn offset(dock: POINT, goal: POINT, dpi: u32) -> [f32; 2] {
    [goal.x + scale(14, dpi) - dock.x, goal.y - dock.y].map(|px| px as f32 * 96. / dpi as f32)
}

pub(super) fn position(frame: Frame, dock: POINT, goal: POINT, dpi: u32, work: RECT) -> POINT {
    if let Some(step) = frame.home {
        let [x, y] = step.origin;
        return POINT { x, y };
    }
    if frame.tucked {
        return dock;
    }
    if !frame.crossing() {
        return goal;
    }
    // The 44 DIP opening is centred horizontally in a 72 DIP travelling pose. Start
    // moving the window only after both wrists have released, land before the knees bend.
    let side = scale(FREE_SIDE, dpi);
    let start_x = dock.x - scale(14, dpi);
    let a = distance(frame);
    let t = smooth((a - 0.415) / 0.435);
    let dx = (goal.x - start_x) as f32;
    let dy = (goal.y - dock.y) as f32;
    let room = dock.y - work.top;
    let height = (dx.abs() * 0.22).min(scale(48, dpi) as f32);
    // Pass clear of a top-docked island on the lower side. Else arc up off the feet.
    let sweep = if room < scale(28, dpi) {
        height
    } else {
        -height
    };
    // At the bottom there is no room for the feet to clear the ledge downwards.
    // Lift with the first released paw, before the main sideways movement.
    let lift = (dock.y + side - work.bottom).max(0) as f32 * smooth((a - 0.255) / 0.298);
    let y = dock.y as f32 + t * dy + 4. * t * (1. - t) * sweep - lift * (1. - t);
    let left = (start_x as f32 + t * dx).round() as i32;
    let ear_room = (smooth((a - 0.24) / 0.16) * scale(2, dpi) as f32).round() as i32;
    let top = (y.round() as i32).clamp(
        work.top.min(dock.y + ear_room).min(goal.y),
        (work.bottom - side).max(dock.y).max(goal.y),
    );
    POINT { x: left, y: top }
}

// Ease only the small displacement needed beside a monitor edge. In the interior, changing
// stage or pose has no effect on the actor's origin. Never write this correction to settings.
pub(super) fn protect_edges(frame: Frame, pos: POINT, core: i32, work: RECT) -> POINT {
    let pad = frame.inset(core as u32) as i32;
    if pad == 0 {
        return pos;
    }
    let phase = match (frame.mode, frame.from, frame.to) {
        (3, 0, 0) => 0.,
        (3, 0, _) | (4, -1, _) => frame.progress,
        (3, _, 0) | (4, _, -1) => 1. - frame.progress,
        _ => 1.,
    };
    let f = smooth(phase / 0.42);
    let adjust = |v: i32, start: i32, end: i32| {
        let target = super::clamp_axis(v, start + pad, end - core - pad);
        v + ((target - v) as f32 * f).round() as i32
    };
    POINT {
        x: adjust(pos.x, work.left, work.right),
        y: adjust(pos.y, work.top, work.bottom),
    }
}
