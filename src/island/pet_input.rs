//! 序仔窗口的模式菜单、拖放、插槽选择和位置保存。爬窗进度由序仔自己维护。
use super::*;

const HOLD_MS: u32 = 560;

#[derive(Clone, Copy, PartialEq)]
enum Target {
    Door,
    Outside,
}

pub(super) struct Tap {
    target: Target,
    point: POINT,
    at: u32,
}

impl Tap {
    fn pairs(&self, next: &Self, interval: u32, tolerance: [u32; 2]) -> bool {
        self.target == next.target
            && next.at.wrapping_sub(self.at) <= interval
            && next.point.x.abs_diff(self.point.x) <= tolerance[0]
            && next.point.y.abs_diff(self.point.y) <= tolerance[1]
    }
}

impl Island {
    // 门帘、门框与洞内序仔分别落在不同窗口，双击只按目标、时间和屏幕位置识别。
    unsafe fn double_tap(&mut self, target: Target, point: POINT, at: u32) -> bool {
        let tap = Tap { target, point, at };
        let slack = scale(5, dpi(self.hwnd)).max(4);
        let range = [SM_CXDOUBLECLK, SM_CYDOUBLECLK]
            .map(|key| (GetSystemMetrics(key) / 2).max(slack) as u32);
        if self
            .last_tap
            .take()
            .is_some_and(|prev| prev.pairs(&tap, GetDoubleClickTime(), range))
        {
            true
        } else {
            self.last_tap = Some(tap);
            false
        }
    }
    pub(super) unsafe fn home_tap(&mut self, pet: &mut pet::Pet, wp: WPARAM, lp: LPARAM) {
        if wp & 1 != 0 {
            self.last_tap = None;
        } else if self.double_tap(Target::Door, pointer_point(lp), (wp >> 1) as u32) {
            self.action(TOGGLE_ISLAND, pet);
        }
    }

    // 第二次双击在滚动和卖萌中立即生效，收势显示完以后仍有完整的叫回时间。
    unsafe fn outside_double(&mut self, pet: &mut pet::Pet) {
        if pet.can_recall_play() {
            self.return_home(pet, true);
            return;
        }
        if !self.pet_free {
            // 岛旁演出时也可直接从屏幕上看到的坐标出发。
            let r = pet.contact_rect();
            pet.set_free_position(Some(POINT {
                x: r.left,
                y: r.top,
            }));
            self.apply_pet_free(pet, true);
            self.persist_pet(true, pet.free_position());
        }
        pet.play_roll();
        pet.tick();
        self.sync_mode(pet);
    }

    unsafe fn return_home(&mut self, pet: &mut pet::Pet, reluctant: bool) {
        pet.finish_for_dock();
        let save = self.pet_free;
        if save {
            self.apply_pet_free(pet, false);
        }
        pet.roll_home(reluctant);
        pet.tick();
        if save {
            self.persist_pet(false, None);
        }
    }

    pub(super) unsafe fn pet_action(&mut self, id: usize, pet: &mut pet::Pet) {
        use crate::pet::behavior::Mode;
        let id = match id {
            FOLLOW_MODE => pet.choose_action(self.panel_hwnd(), self.child(id), Mode::Follow),
            NOTIFICATION_MODE => {
                pet.choose_action(self.panel_hwnd(), self.child(id), Mode::Notification)
            }
            PET_ACTIONS => pet.choose_action(self.panel_hwnd(), self.child(id), Mode::Scene),
            CUJU_MODE => pet.choose_action(self.panel_hwnd(), self.child(id), Mode::Cuju),
            other => other,
        };
        if id == 0 {
            return;
        }
        // 原生弹出菜单会运行嵌套消息循环。先接收期间到达的消息，再处理刚选中的模式。
        self.system_notices.tick();
        self.poll_notifications(pet);
        if id == CUJU_SCORES {
            self.open_settings(Some(settings_window::Page::Cuju));
        } else if id == CUJU_AUTO {
            let mut current = settings::snapshot();
            current.cuju_auto = !current.cuju_auto;
            if let Err(e) = settings::save(current) {
                MessageBoxW(
                    self.hwnd,
                    wide(&e.to_string()).as_ptr(),
                    wide("蹴鞠设置保存失败").as_ptr(),
                    MB_OK | MB_ICONERROR,
                );
            }
        } else if let Some(follow) = pet.preference(id) {
            let current = settings::snapshot();
            if current.follow != follow {
                if let Err(err) = settings::save(settings::Settings { follow, ..current }) {
                    MessageBoxW(
                        self.hwnd,
                        wide(&err.to_string()).as_ptr(),
                        wide("跟随偏好保存失败").as_ptr(),
                        MB_OK | MB_ICONERROR,
                    );
                    return;
                }
                pet.apply_follow(follow);
                self.set(SETTINGS_STATUS, "跟随偏好已保存");
            }
        } else {
            pet.command(id);
        }
        pet.tick();
        self.sync_mode(pet);
    }
    pub(super) unsafe fn persist_pet(&self, free: bool, position: Option<POINT>) {
        let mut current = settings::snapshot();
        current.pet_free = free;
        if let Some(position) = position {
            current.pet_position = Some(crate::config::dock::PetPosition {
                x: position.x,
                y: position.y,
            });
        }
        if let Err(error) = settings::save(current) {
            MessageBoxW(
                self.hwnd,
                wide(&format!("序仔状态无法保存：{error}")).as_ptr(),
                wide("共序岛").as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }
    unsafe fn apply_pet_free(&mut self, pet: &mut pet::Pet, free: bool) {
        self.last_tap = None;
        self.pet_free = free;
        pet.set_free(free);
    }
    pub(super) unsafe fn toggle_pet_free(&mut self, pet: &mut pet::Pet) {
        if pet.ringing() {
            return;
        }
        pet.interrupt_wander();
        if self.pet_free {
            self.return_home(pet, false);
            return;
        }
        let d = dpi(self.hwnd);
        let side = scale(pet::FREE_SIDE, d);
        let mut owner_rect = RECT::default();
        GetWindowRect(self.hwnd, &mut owner_rect);
        let body = crate::shell::silhouette::body_rect(owner_rect, d);
        let work = crate::island::dock::work_area(self.hwnd);
        let position = match pet.temporary_position().or_else(|| pet.free_position()) {
            Some(saved) => {
                let near = monitor_work_for(pet::rect_of(saved, side));
                pet::clamp_free_position(saved, side, near)
            }
            None => pet::default_free_position(body, side, work),
        };
        pet.set_free_position(Some(position));
        self.apply_pet_free(pet, true);
        pet.tick();
        self.persist_pet(true, Some(position));
    }
    // 保留鼠标捕获直到真正松手。越过拖动阈值和持续按住由先发生的一项独占这次手势。
    pub(super) fn hold_frame(&mut self, pet: &mut pet::Pet) {
        let Some(drag) = self.pet_drag.as_mut() else {
            return;
        };
        if !drag.free_at_start || !pet.is_free() || drag.moved || pet.announcing() {
            return;
        }
        if let Some(held) = drag
            .held
            .elapsed()
            .checked_sub(std::time::Duration::from_millis(HOLD_MS.into()))
        {
            if !drag.growing {
                drag.growing = true;
                self.last_tap = None;
                pet.clear_drag_samples();
            }
            pet.hold_for(held.as_secs_f32());
        }
    }
    pub(super) unsafe fn pet_pointer_down(&mut self, pet: &mut pet::Pet, lp: LPARAM, at: u32) {
        if pet.ringing() {
            self.last_tap = None;
            self.alarm.down = Some(pointer_point(lp));
            return;
        }
        if pet.goal_pending() {
            return;
        }
        pet.interrupt_wander();
        pet.pause_play(GetDoubleClickTime());
        let pointer = pointer_point(lp);
        if let Some(position) = pet.stop_glide() {
            self.persist_pet(true, Some(position));
        }
        pet.catch_ball();
        pet.clear_drag_samples();
        pet.record_drag_sample(pointer, 0.);
        let rect = pet.contact_rect();
        self.pet_drag = Some(PetDrag {
            down_ms: at,
            held: std::time::Instant::now(),
            pointer,
            rect,
            free_pos: pet.free_position(),
            grab: POINT {
                x: pointer.x - rect.left,
                y: pointer.y - rect.top,
            },
            free_at_start: pet.is_free(),
            moved: false,
            growing: false,
        });
    }
    pub(super) unsafe fn pet_pointer_move(&mut self, pet: &mut pet::Pet, lp: LPARAM, at: u32) {
        let pointer = pointer_point(lp);
        if pet.ringing() {
            self.alarm.moved(pointer, scale(4, dpi(self.hwnd)).max(4));
            return;
        }
        let Some(drag) = self.pet_drag.as_ref() else {
            return;
        };
        if drag.growing {
            return;
        }
        if !drag.moved {
            let d = dpi(self.hwnd);
            let threshold = scale(4, d).max(4);
            if (pointer.x - drag.pointer.x).abs() < threshold
                && (pointer.y - drag.pointer.y).abs() < threshold
            {
                return;
            }
            self.last_tap = None;
            let free_at_start = drag.free_at_start;
            let rect = drag.rect;
            let grab = if free_at_start {
                drag.grab
            } else if rect.right - rect.left == scale(pet::FREE_SIDE, d) {
                // A full-size action is already at the pointer. Preserve the grabbed paw.
                pet.set_free_position(Some(POINT {
                    x: rect.left,
                    y: rect.top,
                }));
                drag.grab
            } else {
                let side = scale(pet::FREE_SIDE, d);
                let cx = (rect.left + rect.right) / 2;
                let cy = (rect.top + rect.bottom) / 2;
                let initial = POINT {
                    x: cx - (side as f32 * 0.46).round() as i32,
                    y: cy - (side as f32 * 0.44).round() as i32,
                };
                let grab = POINT {
                    x: drag.pointer.x - initial.x,
                    y: drag.pointer.y - initial.y,
                };
                pet.set_free_position(Some(initial));
                grab
            };
            if let Some(drag) = self.pet_drag.as_mut() {
                drag.moved = true;
                drag.grab = grab;
            }
            pet.set_dragging(true);
            if !free_at_start {
                self.apply_pet_free(pet, true);
            }
        }
        let Some(drag) = self.pet_drag.as_ref() else {
            return;
        };
        let position = POINT {
            x: pointer.x - drag.grab.x,
            y: pointer.y - drag.grab.y,
        };
        pet.set_free_position(Some(position));
        pet.record_drag_sample(pointer, at.wrapping_sub(drag.down_ms) as f32 / 1000.);
        pet.aim_cuju(false);
        pet.tick();
    }
    pub(super) unsafe fn pet_pointer_up(
        &mut self,
        pet: &mut pet::Pet,
        lp: LPARAM,
        at: u32,
        cancel: bool,
    ) {
        if pet.ringing() {
            let point = pointer_point(lp);
            self.alarm.moved(point, scale(4, dpi(self.hwnd)).max(4));
            if self.alarm.down.take().is_some() && !cancel {
                self.alarm_tap(pet, alarm::Target::Pet, point, at);
            }
            return;
        }
        // Windows 可以合并连续移动消息，抬起点也可能是第一处越过拖动阈值的采样。
        if !cancel {
            self.pet_pointer_move(pet, lp, at);
        }
        let Some(drag) = self.pet_drag.take() else {
            return;
        };
        let pointer = pointer_point(lp);
        pet.set_dragging(false);
        if drag.growing {
            self.last_tap = None;
            pet.clear_drag_samples();
            pet.release_hold();
            return;
        }
        if cancel {
            self.last_tap = None;
            pet.cancel_cuju();
            self.apply_pet_free(pet, drag.free_at_start);
            pet.cancel_temporary_pull();
            pet.set_free_position(drag.free_pos);
            pet.clear_drag_samples();
            pet.tick();
            return;
        }
        if !drag.moved {
            pet.clear_drag_samples();
            if at.wrapping_sub(drag.down_ms) >= HOLD_MS {
                self.last_tap = None;
                return;
            }
            let target = if !drag.free_at_start && pet.at_window() {
                Target::Door
            } else {
                Target::Outside
            };
            if self.double_tap(target, pointer, at) {
                match target {
                    Target::Door => self.action(TOGGLE_ISLAND, pet),
                    Target::Outside if !pet.announcing() => self.outside_double(pet),
                    Target::Outside => {}
                }
            } else {
                pet.pat()
            }
            return;
        }
        let d = dpi(self.hwnd);
        let side = scale(pet::FREE_SIDE, d);
        let position = pet.free_position().unwrap_or(POINT {
            x: drag.rect.left,
            y: drag.rect.top,
        });
        let pet_rect = pet::rect_of(position, side);
        let mut owner_rect = RECT::default();
        GetWindowRect(self.hwnd, &mut owner_rect);
        let body = crate::shell::silhouette::body_rect(owner_rect, d);
        if pet::near_door(pet_rect, body, d) {
            pet.finish_for_dock();
            self.apply_pet_free(pet, false);
            pet.pull_home();
            pet.set_free_position(drag.free_pos);
            pet.tick();
            self.persist_pet(false, None);
        } else {
            let velocity =
                pet.release_velocity(pointer, at.wrapping_sub(drag.down_ms) as f32 / 1000.);
            if !self.pet_free {
                self.apply_pet_free(pet, true);
            }
            let near = monitor_work_for(pet_rect);
            let clamped = pet::clamp_free_position(position, side, near);
            pet.set_free_position(Some(clamped));
            let moving = pet.start_glide(velocity);
            pet.tick();
            // 运动中不在松手这一帧同步刷盘，落地、被抓住或进球时保存最终状态。
            if !moving {
                self.persist_pet(true, Some(clamped));
            }
        }
        pet.clear_drag_samples();
    }
    pub(super) unsafe fn dock_goal(&mut self, pet: &mut pet::Pet) {
        self.pet_free = false;
        pet.tick();
        self.persist_pet(false, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taps_must_be_nearby_in_time_position_and_destination() {
        let tap = |target, x, y, at| Tap {
            target,
            point: POINT { x, y },
            at,
        };
        let start = tap(Target::Door, -1150, 200, u32::MAX - 120);
        let pair = |t| start.pairs(&t, 500, [6, 6]);
        assert!(pair(tap(Target::Door, -1148, 201, 110)));
        assert!(!pair(tap(Target::Outside, -1148, 201, 110)));
        assert!(!pair(tap(Target::Door, -1148, 201, 710)));
        assert!(!pair(tap(Target::Door, -1148, 208, 110)));
        assert!(!pair(tap(Target::Door, -1190, 201, 110)));
    }
}
