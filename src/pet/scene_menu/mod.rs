//! 自由活动时的快捷菜单。五类情景和对话入口共享布局，对话不占情景编号。
mod layout;
mod render;
mod window;

use super::character::{choices, Choice};
use crate::commands::{PET_CLIP_FIRST, PET_FOLLOW};
use layout::{Anchor, Dot, Layout};
use windows_sys::Win32::{
    Foundation::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

use super::character::menu::{self, GROUPS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Group(usize),
    Play(usize),
    Follow,
    Chat,
}
impl Target {
    fn command(self) -> Option<usize> {
        match self {
            Self::Play(index) => Some(PET_CLIP_FIRST + index),
            Self::Follow => Some(PET_FOLLOW),
            Self::Chat => Some(crate::commands::APP_ASSISTANT),
            Self::Group(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Group(usize),
    Scene(usize, usize),
    Follow,
    Chat,
}
impl Item {
    fn main(self) -> Target {
        match self {
            Self::Group(index) => Target::Group(index),
            Self::Scene(first, _) => Target::Play(first),
            Self::Follow => Target::Follow,
            Self::Chat => Target::Chat,
        }
    }
    fn contains(self, target: Target) -> bool {
        self.main() == target
            || matches!(self, Self::Scene(_,second) if target==Target::Play(second))
    }
    fn key(self) -> &'static str {
        match self {
            Self::Group(i) => GROUPS[i].2,
            Self::Scene(i, _) => choices()[i].key.trim_end_matches('A'),
            Self::Follow => "follow",
            Self::Chat => "chat",
        }
    }
    fn label(self, hot: Option<Target>) -> &'static str {
        match (self, hot) {
            (Self::Group(i), Some(Target::Group(j))) if i == j => GROUPS[i].0,
            (Self::Group(i), _) => GROUPS[i].1,
            (Self::Scene(a, b), Some(Target::Play(k))) if k == a || k == b => choices()[k].name,
            (Self::Scene(a, _), _) => choices()[a].title,
            (Self::Follow, _) => "恢复跟随",
            (Self::Chat, _) => "对话",
        }
    }
    fn label_width(self, hot: Option<Target>) -> i32 {
        self.label(hot).chars().count() as i32 * 11 + 12
    }
}

fn scenes(group: usize) -> impl Iterator<Item = Item> {
    menu::scenes(group).map(|(a, b)| Item::Scene(a, b))
}

const ENTER: f32 = 0.16;
const OPEN_GROUP: f32 = 0.115;
const LEAVE: f32 = 0.26;

struct Open {
    layout: Layout,
    entered: f32,
    expanded: f32,
    last_inside: f32,
    hot: Option<Target>,
    hot_since: f32,
    selected: Option<Target>,
}
impl Open {
    fn new(anchor: Anchor, choice: Option<Choice>, now: f32) -> Self {
        let selected = choice
            .and_then(|current| choices().iter().position(|c| *c == current))
            .map(Target::Play);
        Self {
            layout: Layout::new(anchor, choice.is_some()),
            entered: now,
            expanded: now,
            last_inside: now,
            hot: None,
            hot_since: now,
            selected,
        }
    }
    fn update(&mut self, p: Dot, on_pet: bool, now: f32) -> bool {
        let hit = layout::hit(&self.layout.buttons, p, self.layout.anchor.dpi, self.hot);
        if hit.is_some() || on_pet || self.layout.nearby(p) {
            self.last_inside = now;
        }
        if self.hot != hit {
            self.hot = hit;
            self.hot_since = now;
        }
        if hit == Some(Target::Chat) && now - self.hot_since >= OPEN_GROUP {
            self.layout.group = None;
            self.layout
                .buttons
                .retain(|k| !matches!(k.item, Item::Scene(..)));
        }
        if let Some(Target::Group(i)) = hit {
            // 穿过其他分类去找外圈按钮时留出余量。
            let delay = if self.layout.group.is_some() {
                0.18
            } else {
                OPEN_GROUP
            };
            if self.layout.group != Some(i) && now - self.hot_since >= delay {
                self.layout.expand(i);
                self.expanded = now;
            }
        }
        now - self.last_inside < LEAVE
    }
}

#[derive(Default)]
pub(super) struct Menu {
    since: Option<f32>,
    blocked: bool,
    open: Option<Open>,
    popup: Option<window::Popup>,
    canvas: render::Canvas,
}
impl Menu {
    fn close(&mut self) {
        if self.since.take().is_some() {
            self.canvas = render::Canvas::default();
        }
        self.open = None;
        self.popup = None;
    }
    pub(super) fn finished(&mut self) {
        if let Some(open) = &mut self.open {
            open.selected = None;
            open.layout.buttons.retain(|b| b.item != Item::Follow);
        }
    }
    pub(super) fn dismiss(&mut self) {
        self.close();
        // 轻点、拖动释放或关闭右键菜单后，需先离开序仔再悬停。
        self.blocked = true;
    }

    unsafe fn update(&mut self, input: Input, key_down: impl Fn(u16) -> bool) {
        let Input {
            owner,
            on_pet,
            cursor,
            center,
            dpi,
            now,
            choice,
        } = input;
        if self.open.is_none() {
            if !on_pet {
                self.blocked = false;
                self.close();
                return;
            }
            if self.blocked || key_down(VK_LBUTTON) || key_down(VK_RBUTTON) {
                self.close();
                return;
            }
            let elapsed = now - *self.since.get_or_insert(now);
            if elapsed < 0.055 {
                return;
            }
            let work = super::monitor_work(windows_sys::Win32::Graphics::Gdi::MonitorFromPoint(
                POINT {
                    x: center.x,
                    y: center.y,
                },
                windows_sys::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST,
            ));
            let anchor = Anchor::new(center, work, dpi);
            if elapsed < ENTER {
                let light = crate::config::theme::is_light();
                if self
                    .canvas
                    .prepare_group(anchor.dpi, light, choice.is_some())
                    .is_err()
                {
                    self.dismiss();
                }
                return;
            }
            let Some(popup) = window::Popup::new(owner) else {
                self.dismiss();
                return;
            };
            self.open = Some(Open::new(anchor, choice, now));
            self.popup = Some(popup);
        }
        let (Some(open), Some(popup)) = (&mut self.open, &mut self.popup) else {
            return;
        };
        if key_down(VK_ESCAPE)
            || center.distance(open.layout.anchor.center) > super::scale(12, dpi) as f32
        {
            self.dismiss();
            return;
        }
        if !open.update(cursor, on_pet, now) && !popup.pressed() {
            self.close();
            return;
        }
        if !popup.present(&mut self.canvas, open, now) {
            self.dismiss()
        }
    }
}

struct Input {
    owner: HWND,
    on_pet: bool,
    cursor: Dot,
    center: Dot,
    dpi: u32,
    now: f32,
    choice: Option<Choice>,
}

impl super::Pet {
    pub(super) unsafe fn update_scene_menu(
        &mut self,
        cursor: Option<POINT>,
        dst: POINT,
        now: f32,
        dpi: u32,
        hit_test: impl FnOnce(POINT) -> HWND,
        key_down: impl Fn(u16) -> bool,
    ) {
        let enabled = self.free
            && !self.dragging
            && !self.play.rolling()
            && !self.hold.active()
            && self.glide.is_none()
            && self.game.is_none()
            && self.tour.is_none()
            && self.settle.is_none()
            && !self.announcing()
            && self.passage.out()
            && self.shown.is_some_and(|f| {
                f.zoom == [1.; 2] && !f.tucked && !f.crossing() && f.stride.is_none()
            })
            && !crate::region_debug_enabled()
            && !super::PET_PRESSED.with(std::cell::Cell::get)
            && IsWindowVisible(self.hwnd) != 0
            && IsWindowVisible(self.owner) != 0;
        let Some(p) = cursor.filter(|_| enabled) else {
            self.scene_menu.close();
            return;
        };
        let half = self.surface.side / 2;
        self.scene_menu.update(
            Input {
                owner: self.owner,
                on_pet: p.x >= dst.x
                    && p.y >= dst.y
                    && p.x < dst.x + self.surface.side
                    && p.y < dst.y + self.surface.side
                    && hit_test(p) == self.hwnd,
                cursor: p.into(),
                center: Dot::from(dst).shift(half, half),
                dpi,
                now,
                choice: self.choice,
            },
            key_down,
        );
    }
}

pub(super) unsafe fn hide_for_owner(owner: HWND) {
    window::hide_for_owner(owner)
}

#[cfg(test)]
mod sheet;
#[cfg(test)]
mod tests;
