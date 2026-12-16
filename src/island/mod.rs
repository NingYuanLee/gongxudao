//! 主岛窗口：窗口过程、动作分发、消息循环与生命周期。
//! 绘制辅助在 paint，停靠交互在 dock，各面板是同级子模块。
use crate::commands::{
    ACTION, APP_ASSISTANT, APP_PET_FREE, APP_SETTINGS, CLOSE_WEATHER, EXIT, FIRST_THEME,
    FOLLOW_WEATHER, LAST_THEME, MENU, OPEN_NOTIFICATIONS, OPEN_WEATHER, PAT, PET_POINTER_DOWN,
    PET_POINTER_MOVE, PET_POINTER_UP, RELAYOUT,
};
use crate::config::dock::PetSlot;
use crate::config::theme::{bg, field, ink, jade, muted, rule};
use crate::{
    config::settings,
    notify::sources,
    pet,
    services::{battery_badge, bluetooth, calendar, codex, screen, weather},
    wide,
};
use std::{
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
        Arc,
    },
    thread::JoinHandle,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::DwmFlush, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

mod device_shelf;
mod dock;
mod information;
mod notification_window;
mod paint;
mod scrollbar;
mod settings_window;
#[cfg(test)]
mod tests;
mod weather_window;

use paint::*;

const RESET_HOME: usize = 202;
const NAV_FIRST: usize = 1000;
const DEFAULT_OUTPUT: &str =
    "输入问题后按 Enter 或点击「Codex 联网问答」，将本次主屏幕截图发送给 Codex。";
const QUESTION: usize = 14;
const OUTPUT: usize = 16;
const STATUS: usize = 17;
const CODEX: usize = 18;
const SPEED: usize = 19;
const TIME_ZONE: usize = 20;
const SETTINGS_STATUS: usize = 21;
const WEATHER_REFRESH: usize = 22;
const LOCATION_SETTINGS: usize = 23;
const WEATHER_OFF: usize = 24;
const WEATHER_SOURCE: usize = 25;
const BT_REFRESH: usize = 26;
const BT_SETTINGS: usize = 27;
const BT_LIST: usize = 28;
const BT_STATUS: usize = 29;
const BT_DETAILS: usize = 30;
const THEME: usize = 31;
const NOTIFICATION_MODE: usize = 32;
const FOLLOW_MODE: usize = 33;
const MODE_STATUS: usize = 34;
const TEST_NOTIFICATION: usize = 35;
const SYSTEM_NOTICE_SETTINGS: usize = 39;
/// 每个消息来源占用两个控件 ID：先是授权开关，再是该来源的状态行。
const SOURCE_CONTROL_BASE: usize = 40;
/// 授权开关在来源行里的纵向位置与行距。
const SOURCE_ROW_TOP: i32 = 118;
const SOURCE_ROW_STEP: i32 = 64;
const NOTICES_CHANGED: u32 = WM_APP + 11;
const DEFAULT_QUESTION: &str = "请概括我当前屏幕上显示的内容。";
const THEME_CHANGED: u32 = WM_APP + 9;
/// 主岛主体高度（逻辑像素）。
pub(super) const BODY_HEIGHT: i32 = 32;

thread_local! {
    /// UI 线程上的序仔状态：true 为自由活动，false 为钻入主岛。
    static PET_FREE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// UI 线程上钻入头部当前所在的插槽。
    static PET_SLOT: std::cell::Cell<PetSlot> = const { std::cell::Cell::new(PetSlot::Left) };
}
pub(super) fn pet_free() -> bool {
    PET_FREE.with(|flag| flag.get())
}
fn set_pet_free(free: bool) {
    PET_FREE.with(|flag| flag.set(free));
}
pub(super) fn pet_slot() -> PetSlot {
    PET_SLOT.with(|slot| slot.get())
}
fn set_pet_slot(slot: PetSlot) {
    PET_SLOT.with(|current| current.set(slot));
}
fn pointer_point(lp: LPARAM) -> POINT {
    POINT {
        x: (lp as u16) as i16 as i32,
        y: ((lp as usize >> 16) as u16) as i16 as i32,
    }
}
unsafe fn monitor_work_for(rect: RECT) -> RECT {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    GetMonitorInfoW(MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST), &mut info);
    info.rcWork
}

/// 控件 ID 是否属于消息来源：返回来源序号，以及它是不是授权开关。
fn source_control(id: usize) -> Option<(usize, bool)> {
    if id < SOURCE_CONTROL_BASE {
        return None;
    }
    let offset = id - SOURCE_CONTROL_BASE;
    let index = offset / 2;
    if index >= sources::SOURCES.len() {
        return None;
    }
    Some((index, offset.is_multiple_of(2)))
}

/// 来源的授权开关控件 ID。
fn source_toggle_id(index: usize) -> usize {
    SOURCE_CONTROL_BASE + index * 2
}

/// 来源的状态行控件 ID。
fn source_status_id(index: usize) -> usize {
    SOURCE_CONTROL_BASE + index * 2 + 1
}

/// 来源行在设置页正文里的纵向位置。
fn source_row(index: usize) -> i32 {
    SOURCE_ROW_TOP + index as i32 * SOURCE_ROW_STEP
}
unsafe fn window_text(hwnd: HWND) -> String {
    let mut buffer = vec![0u16; GetWindowTextLengthW(hwnd) as usize + 1];
    let len = GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32);
    String::from_utf16_lossy(&buffer[..len as usize])
}
unsafe fn paint_button(item: &DRAWITEMSTRUCT) {
    let d = dpi(item.hwndItem);
    let disabled = item.itemState & ODS_DISABLED != 0;
    let pressed = item.itemState & ODS_SELECTED != 0;
    let id = item.CtlID as usize;
    let navigation = (NAV_FIRST..NAV_FIRST + settings_window::PAGE_COUNT).contains(&id);
    let selected =
        navigation && settings_window::page(GetParent(item.hwndItem)) as usize == id - NAV_FIRST;
    let primary = id == CODEX || selected;
    let fill = if disabled {
        field()
    } else if pressed {
        crate::config::theme::pressed()
    } else if primary {
        jade()
    } else {
        field()
    };
    let color = if disabled {
        muted()
    } else if primary && !pressed {
        bg()
    } else {
        ink()
    };
    let dc = item.hDC;
    // Owner-drawn controls own their corners as well.
    let bg = CreateSolidBrush(bg());
    FillRect(dc, &item.rcItem, bg);
    DeleteObject(bg);
    rounded(
        dc,
        item.rcItem,
        scale(16, d),
        fill,
        if item.itemState & ODS_FOCUS != 0 {
            ink()
        } else {
            fill
        },
    );
    let f = font(
        d,
        if item.CtlID as usize == WEATHER_SOURCE {
            11
        } else {
            14
        },
        600,
        "Microsoft YaHei UI",
    );
    let old = SelectObject(dc, f);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, color);
    let mut label_bounds = item.rcItem;
    DrawTextW(
        dc,
        wide(&window_text(item.hwndItem)).as_ptr(),
        -1,
        &mut label_bounds,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOCLIP,
    );
    SelectObject(dc, old);
    DeleteObject(f);
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == crate::shell::tray::CALLBACK {
        crate::shell::tray::on_callback(hwnd, wp, lp);
        return 0;
    }
    if msg != 0 && msg == crate::shell::tray::taskbar_created() {
        PostMessageW(hwnd, crate::shell::tray::RECREATE, 0, 0);
        return 0;
    }
    if let Some(result) = crate::island::dock::handle(hwnd, msg, wp, lp) {
        return result;
    }
    match msg {
        WM_PAINT => {
            paint(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_RBUTTONUP | WM_CONTEXTMENU => {
            PostMessageW(hwnd, MENU, 0, 0);
            0
        }
        WM_COMMAND => {
            PostMessageW(hwnd, ACTION, wp & 0xffff, 0);
            0
        }
        WM_DEVICECHANGE => {
            PostMessageW(hwnd, ACTION, BT_REFRESH, 0);
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_WINDOWPOSCHANGED => {
            crate::shell::silhouette::sync(hwnd);
            // 天气卡片锚定在主岛天气区域上，主岛一动就要跟着重新定位。
            PostMessageW(hwnd, FOLLOW_WEATHER, 0, 0);
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_SHOWWINDOW => {
            if wp == 0 {
                crate::shell::silhouette::hide(hwnd);
                crate::pet::hide_for_owner(hwnd);
                device_shelf::hide_for_owner(hwnd);
            } else {
                PostMessageW(hwnd, RELAYOUT, 0, 0);
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE => {
            PostMessageW(hwnd, RELAYOUT, 0, 0);
            0
        }
        WM_SETTINGCHANGE => {
            PostMessageW(hwnd, THEME_CHANGED, 0, 0);
            PostMessageW(hwnd, RELAYOUT, 0, 0);
            0
        }
        WM_THEMECHANGED | WM_SYSCOLORCHANGE => {
            PostMessageW(hwnd, THEME_CHANGED, 0, 0);
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_DWMCOMPOSITIONCHANGED => {
            PostMessageW(hwnd, RELAYOUT, 0, 0);
            0
        }
        WM_DESTROY => {
            crate::shell::silhouette::uninstall(hwnd);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// 序仔指针拖拽在主岛一侧保存的起点状态，用于阈值切换、吸附与外扩判定。
struct PetDrag {
    pointer: POINT,
    rect: RECT,
    free_pos: Option<POINT>,
    grab: POINT,
    free_at_start: bool,
    moved: bool,
}
struct Island {
    hwnd: HWND,
    panel: Option<settings_window::Window>,
    pending: Option<Receiver<Result<String, String>>>,
    closing: Arc<AtomicBool>,
    codex_worker: Option<JoinHandle<()>>,
    weather: weather::Controller,
    bluetooth: bluetooth::Controller,
    bluetooth_devices: Vec<bluetooth::Device>,
    bluetooth_status: String,
    bluetooth_error: Option<String>,
    notices: Option<notification_window::Window>,
    weather_card: Option<weather_window::Window>,
    bubble: notification_window::Bubble,
    shelf: device_shelf::Window,
    last_announcement_revision: u64,
    system_notices: crate::notify::system_notifications::Controller,
    source_active: u32,
    pet_free: bool,
    pet_slot: PetSlot,
    pet_drag: Option<PetDrag>,
}
impl Island {
    unsafe fn new(hwnd: HWND) -> Result<Self, String> {
        crate::shell::silhouette::install(hwnd)?;
        let shelf = device_shelf::Window::new(hwnd)?;
        let preferences = settings::snapshot();
        let initial_free = preferences.pet_free;
        let initial_slot = preferences.pet_slot;
        set_pet_free(initial_free);
        set_pet_slot(initial_slot);
        let mut island = Self {
            hwnd,
            panel: None,
            pending: None,
            closing: Arc::new(AtomicBool::new(false)),
            codex_worker: None,
            weather: weather::Controller::new(),
            bluetooth: bluetooth::Controller::new(),
            bluetooth_devices: Vec::new(),
            bluetooth_status: "正在读取…".into(),
            bluetooth_error: None,
            notices: None,
            weather_card: None,
            bubble: notification_window::Bubble::new(hwnd)?,
            shelf,
            last_announcement_revision: 0,
            system_notices: crate::notify::system_notifications::Controller::new(),
            source_active: sources::active_mask(),
            pet_free: initial_free,
            pet_slot: initial_slot,
            pet_drag: None,
        };
        island.layout();
        Ok(island)
    }
    unsafe fn panel_hwnd(&self) -> HWND {
        self.panel.as_ref().map_or(self.hwnd, |p| p.hwnd)
    }
    unsafe fn child(&self, id: usize) -> HWND {
        self.panel
            .as_ref()
            .map_or(null_mut(), |p| GetDlgItem(p.hwnd, id as i32))
    }
    unsafe fn set(&self, id: usize, value: &str) {
        let child = self.child(id);
        if !child.is_null() {
            SetWindowTextW(child, wide(value).as_ptr());
        }
    }
    unsafe fn open_settings(&mut self, target: Option<settings_window::Page>) {
        if self.panel.is_none() {
            match settings_window::Window::new(self.hwnd) {
                Ok(panel) => {
                    self.panel = Some(panel);
                    self.sync_settings();
                    self.populate_bluetooth(None, 0);
                }
                Err(error) => {
                    MessageBoxW(
                        self.hwnd,
                        wide(&error).as_ptr(),
                        wide("设置窗口无法打开").as_ptr(),
                        MB_OK | MB_ICONERROR,
                    );
                    return;
                }
            }
        }
        self.panel.as_ref().unwrap().show(target);
    }
    unsafe fn toggle_notifications(&mut self) {
        if let Some(window) = self.notices.as_ref().filter(|window| window.visible()) {
            window.hide();
            return;
        }
        if self.notices.is_none() {
            match notification_window::Window::new(self.hwnd) {
                Ok(window) => self.notices = Some(window),
                Err(error) => {
                    MessageBoxW(
                        self.hwnd,
                        wide(&error).as_ptr(),
                        wide("消息列表无法打开").as_ptr(),
                        MB_OK | MB_ICONERROR,
                    );
                    return;
                }
            }
        }
        if let Some(window) = &mut self.notices {
            window.show(true);
        }
        self.bubble.hide();
    }
    unsafe fn toggle_weather(&mut self) {
        if let Some(card) = self.weather_card.as_ref().filter(|card| card.visible()) {
            card.hide();
            return;
        }
        let view = weather::view();
        if view.compact.is_empty() && view.icon.is_none() {
            return;
        }
        if self.weather_card.is_none() {
            match weather_window::Window::new(self.hwnd) {
                Ok(card) => self.weather_card = Some(card),
                Err(error) => {
                    MessageBoxW(
                        self.hwnd,
                        wide(&error).as_ptr(),
                        wide("天气卡片无法打开").as_ptr(),
                        MB_OK | MB_ICONERROR,
                    );
                    return;
                }
            }
        }
        if let Some(window) = &self.notices {
            window.hide();
        }
        if let Some(card) = &mut self.weather_card {
            card.show();
        }
    }
    unsafe fn close_weather(&mut self) {
        if let Some(card) = self.weather_card.as_ref().filter(|card| card.visible()) {
            card.hide();
        }
    }
    unsafe fn follow_weather(&mut self) {
        self.shelf.sync();
        if let Some(card) = &mut self.weather_card {
            card.sync();
        }
    }
    unsafe fn notification_frame(&mut self, pet: &pet::Pet) {
        self.bubble.update(
            pet.shouting()
                && IsWindowVisible(self.hwnd) != 0
                && !self.notices.as_ref().is_some_and(|w| w.visible()),
        );
    }
    unsafe fn notices_changed(&mut self) {
        if let Some(window) = &mut self.notices {
            window.sync();
        }
        InvalidateRect(self.hwnd, null(), 0);
    }
    unsafe fn poll_notifications(&mut self, pet: &mut pet::Pet) {
        let latest = crate::notify::notifications::snapshot().alert_revision;
        if latest > self.last_announcement_revision {
            self.last_announcement_revision = latest;
            pet.announce();
            self.notices_changed();
            self.sync_mode(pet);
        }
    }
    /// 把各消息来源的状态同步到设置页：状态行显示来源状态，开关按接收状态重绘。
    unsafe fn sync_sources(&mut self) {
        for (index, source) in sources::SOURCES.iter().enumerate() {
            let status_id = source_status_id(index);
            let status = self.child(status_id);
            if status.is_null() {
                continue;
            }
            let text = if source.id == sources::WINDOWS_ID {
                self.system_notices.status.as_str()
            } else {
                ""
            };
            if window_text(status) != text {
                self.set(status_id, text);
            }
        }
        let mask = sources::active_mask();
        if mask != self.source_active {
            self.source_active = mask;
            for index in 0..sources::SOURCES.len() {
                let toggle = self.child(source_toggle_id(index));
                if !toggle.is_null() {
                    InvalidateRect(toggle, null(), 0);
                }
            }
        }
    }
    unsafe fn sync_settings(&self) {
        let current = settings::snapshot();
        let speed = settings::SPEEDS
            .iter()
            .position(|&s| s == current.animation_speed)
            .unwrap_or(3);
        let zone = settings::time_zones()
            .iter()
            .position(|z| z.key == current.time_zone)
            .unwrap_or(0);
        SendMessageW(self.child(SPEED), CB_SETCURSEL, speed, 0);
        SendMessageW(self.child(TIME_ZONE), CB_SETCURSEL, zone, 0);
        let theme = crate::config::theme::CHOICES
            .iter()
            .position(|&choice| choice == current.theme)
            .unwrap_or(1);
        SendMessageW(self.child(THEME), CB_SETCURSEL, theme, 0);
    }
    unsafe fn sync_mode(&self, pet: &pet::Pet) {
        let child = self.child(MODE_STATUS);
        if child.is_null() {
            return;
        }
        let mode = pet.mode();
        let label = format!(
            "当前模式：{}{}",
            mode.label(),
            if mode == crate::pet::behavior::Mode::Notification {
                "（鼠标跟随已暂停）"
            } else {
                ""
            }
        );
        if window_text(child) != label {
            self.set(MODE_STATUS, &label);
        }
        EnableWindow(
            self.child(NOTIFICATION_MODE),
            (mode == crate::pet::behavior::Mode::Follow) as i32,
        );
        EnableWindow(
            self.child(FOLLOW_MODE),
            (mode == crate::pet::behavior::Mode::Notification) as i32,
        );
    }
    unsafe fn repaint_theme(&mut self, pet: &mut pet::Pet) {
        self.layout();
        pet.layout(false);
        pet.tick();
        UpdateWindow(pet.hwnd);
        InvalidateRect(self.hwnd, null(), 0);
        UpdateWindow(self.hwnd);
        if let Some(panel) = &self.panel {
            settings_window::apply_theme(panel.hwnd);
        }
        self.bubble.theme();
        if let Some(window) = &self.notices {
            window.theme();
        }
        if let Some(card) = &self.weather_card {
            card.theme();
        }
    }
    unsafe fn refresh_theme(&mut self, pet: &mut pet::Pet) {
        if crate::config::theme::apply(settings::snapshot().theme) {
            self.repaint_theme(pet);
        }
    }
    unsafe fn change_theme(&mut self, pet: &mut pet::Pet) {
        let selected = SendMessageW(self.child(THEME), CB_GETCURSEL, 0, 0);
        let Some(&choice) = crate::config::theme::CHOICES.get(selected as usize) else {
            return;
        };
        self.select_theme(choice, pet);
    }
    unsafe fn select_theme(&mut self, choice: crate::config::theme::Choice, pet: &mut pet::Pet) {
        let mut current = settings::snapshot();
        current.theme = choice;
        match settings::save(current) {
            Ok(()) => {
                self.refresh_theme(pet);
                if self.panel.is_some() {
                    self.sync_settings();
                }
                self.set(SETTINGS_STATUS, "主题已保存");
                InvalidateRect(self.panel_hwnd(), null(), 0);
            }
            Err(error) => {
                self.sync_settings();
                self.set(SETTINGS_STATUS, "保存失败，已恢复原主题");
                MessageBoxW(
                    self.panel_hwnd(),
                    wide(&error.to_string()).as_ptr(),
                    wide("主题设置").as_ptr(),
                    MB_OK | MB_ICONERROR,
                );
            }
        }
    }
    unsafe fn change_settings(&self, pet: &mut pet::Pet) {
        let speed = SendMessageW(self.child(SPEED), CB_GETCURSEL, 0, 0);
        let zone = SendMessageW(self.child(TIME_ZONE), CB_GETCURSEL, 0, 0);
        let (Some(&speed), Some(zone)) = (
            settings::SPEEDS.get(speed as usize),
            settings::time_zones().get(zone as usize),
        ) else {
            return;
        };
        match settings::save(settings::Settings {
            animation_speed: speed,
            time_zone: zone.key.clone(),
            ..settings::snapshot()
        }) {
            Ok(()) => {
                pet.set_playback_speed(speed);
                self.set(SETTINGS_STATUS, "设置已保存");
                PostMessageW(self.hwnd, RELAYOUT, 0, 0);
                InvalidateRect(self.hwnd, null(), 0);
                InvalidateRect(self.panel_hwnd(), null(), 0);
            }
            Err(error) => {
                self.sync_settings();
                self.set(SETTINGS_STATUS, "保存失败，已恢复原设置");
                MessageBoxW(
                    self.panel_hwnd(),
                    wide(&error.to_string()).as_ptr(),
                    wide("共序岛设置").as_ptr(),
                    MB_OK | MB_ICONERROR,
                );
            }
        }
    }
    unsafe fn persist_pet(&self, free: bool, position: Option<POINT>, slot: PetSlot) {
        let mut current = settings::snapshot();
        current.pet_free = free;
        current.pet_slot = slot;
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
        self.pet_free = free;
        set_pet_free(free);
        pet.set_free(free);
    }
    unsafe fn apply_pet_slot(&mut self, slot: PetSlot) {
        self.pet_slot = slot;
        set_pet_slot(slot);
    }
    unsafe fn reset_pet_layout(&mut self, pet: &mut pet::Pet) {
        self.layout();
        pet.layout(false);
        pet.tick();
    }
    unsafe fn toggle_pet_free(&mut self, pet: &mut pet::Pet) {
        if self.pet_free {
            self.apply_pet_free(pet, false);
            self.reset_pet_layout(pet);
            self.persist_pet(false, None, self.pet_slot);
            return;
        }
        let d = dpi(self.hwnd);
        let side = scale(pet::FREE_SIDE, d);
        let mut owner_rect = RECT::default();
        GetWindowRect(self.hwnd, &mut owner_rect);
        let body = crate::shell::silhouette::body_rect(owner_rect, d);
        let work = crate::island::dock::work_area(self.hwnd);
        let position = match pet.free_position() {
            Some(saved) => {
                let near = monitor_work_for(pet::rect_of(saved, side));
                pet::clamp_free_position(saved, side, near)
            }
            None => pet::default_free_position(body, side, work),
        };
        pet.set_free_position(Some(position));
        self.apply_pet_free(pet, true);
        self.reset_pet_layout(pet);
        self.persist_pet(true, Some(position), self.pet_slot);
    }
    unsafe fn pet_pointer_down(&mut self, pet: &mut pet::Pet, lp: LPARAM) {
        let pointer = pointer_point(lp);
        let mut rect = RECT::default();
        GetWindowRect(pet.hwnd, &mut rect);
        self.pet_drag = Some(PetDrag {
            pointer,
            rect,
            free_pos: pet.free_position(),
            grab: POINT {
                x: pointer.x - rect.left,
                y: pointer.y - rect.top,
            },
            free_at_start: pet.is_free(),
            moved: false,
        });
    }
    unsafe fn pet_pointer_move(&mut self, pet: &mut pet::Pet, lp: LPARAM) {
        let pointer = pointer_point(lp);
        let Some(drag) = self.pet_drag.as_ref() else {
            return;
        };
        if !drag.moved {
            let d = dpi(self.hwnd);
            let threshold = scale(4, d).max(4);
            if (pointer.x - drag.pointer.x).abs() < threshold
                && (pointer.y - drag.pointer.y).abs() < threshold
            {
                return;
            }
            let free_at_start = drag.free_at_start;
            let rect = drag.rect;
            let grab = if free_at_start {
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
                    x: pointer.x - initial.x,
                    y: pointer.y - initial.y,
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
                self.reset_pet_layout(pet);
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
        pet.tick();
    }
    unsafe fn pet_pointer_up(&mut self, pet: &mut pet::Pet, cancel: bool) {
        let Some(drag) = self.pet_drag.take() else {
            return;
        };
        pet.set_dragging(false);
        if cancel {
            let changed = self.pet_free != drag.free_at_start;
            self.apply_pet_free(pet, drag.free_at_start);
            pet.set_free_position(drag.free_pos);
            if changed {
                self.layout();
            }
            pet.layout(false);
            pet.tick();
            return;
        }
        if !drag.moved {
            pet.pat();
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
        let margin = scale(pet::TUCK_BACK_MARGIN, d);
        if pet::tuck_back(pet_rect, body, margin) {
            let center = position.x + (side as f32 * 0.46).round() as i32;
            let slot = self.slot_for_drop(d, center, body.left);
            self.apply_pet_free(pet, false);
            self.apply_pet_slot(slot);
            pet.set_free_position(drag.free_pos);
            self.reset_pet_layout(pet);
            self.persist_pet(false, None, slot);
        } else {
            if !self.pet_free {
                self.apply_pet_free(pet, true);
                self.layout();
            }
            let near = monitor_work_for(pet_rect);
            let clamped = pet::clamp_free_position(position, side, near);
            pet.set_free_position(Some(clamped));
            pet.layout(false);
            pet.tick();
            self.persist_pet(true, Some(clamped), self.pet_slot);
        }
    }
    unsafe fn slot_for_drop(&self, d: u32, screen_x: i32, body_left: i32) -> PetSlot {
        let t = settings::clock();
        let calendar = calendar::for_date(t.wYear, t.wMonth, t.wDay);
        let unread = crate::notify::notifications::snapshot().unread;
        let logical = ((screen_x - body_left) as f32 * 96.0 / d as f32).round() as i32;
        information::nearest_slot(d, &calendar, &weather::view(), unread, logical)
    }
    unsafe fn columns(&self, d: u32) -> information::Layout {
        let t = settings::clock();
        let calendar = calendar::for_date(t.wYear, t.wMonth, t.wDay);
        let unread = crate::notify::notifications::snapshot().unread;
        let columns = information::layout(
            d,
            &calendar,
            &weather::view(),
            unread,
            self.pet_free,
            self.pet_slot,
        );
        pet::set_tuck_x(columns.pet_x);
        columns
    }
    unsafe fn layout(&mut self) {
        let d = dpi(self.hwnd);
        let w = scale(self.columns(d).base_width, d);
        let h = scale(BODY_HEIGHT, d);
        if let Err(error) = crate::shell::silhouette::configure(
            self.hwnd,
            w,
            h,
            d,
            crate::island::dock::shape_edge(),
        ) {
            MessageBoxW(
                self.hwnd,
                wide(&error).as_ptr(),
                wide("共序岛轮廓").as_ptr(),
                MB_OK | MB_ICONERROR,
            );
            return;
        }
        crate::island::dock::place(self.hwnd, w, h);
        self.shelf.sync();
        InvalidateRect(self.hwnd, null(), 0);
        if let Some(window) = &mut self.notices {
            window.sync();
        }
        if let Some(card) = &mut self.weather_card {
            card.sync();
        }
    }
    unsafe fn populate_bluetooth(&self, identity: Option<String>, top: usize) {
        let list = self.child(BT_LIST);
        if list.is_null() {
            return;
        }
        self.set(BT_STATUS, &self.bluetooth_status);
        SendMessageW(list, WM_SETREDRAW, 0, 0);
        SendMessageW(list, LB_RESETCONTENT, 0, 0);
        if self.bluetooth_devices.is_empty() {
            let empty = self
                .bluetooth_error
                .as_deref()
                .unwrap_or("暂无已连接设备，请连接蓝牙设备后刷新");
            SendMessageW(list, LB_ADDSTRING, 0, wide(empty).as_ptr() as isize);
        } else {
            for device in &self.bluetooth_devices {
                SendMessageW(list, LB_ADDSTRING, 0, wide(&device.row()).as_ptr() as isize);
            }
        }
        if let Some(index) = identity.and_then(|key| {
            self.bluetooth_devices
                .iter()
                .position(|device| device.key == key)
        }) {
            SendMessageW(list, LB_SETCURSEL, index, 0);
        }
        SendMessageW(
            list,
            LB_SETTOPINDEX,
            top.min(self.bluetooth_devices.len().saturating_sub(1)),
            0,
        );
        SendMessageW(list, WM_SETREDRAW, 1, 0);
        InvalidateRect(list, null(), 0);
    }
    unsafe fn start(&mut self, pet: &mut pet::Pet) {
        if self.pending.is_some() || self.panel.is_none() {
            return;
        }
        let mut question = window_text(self.child(QUESTION)).trim().to_string();
        if question.is_empty() {
            question = DEFAULT_QUESTION.into();
        }
        let panel = self.panel.as_ref().unwrap();
        let visible = panel.visible();
        let notices_visible = self.notices.as_ref().is_some_and(|w| w.visible());
        let card_visible = self
            .weather_card
            .as_ref()
            .is_some_and(|card| card.visible());
        if let Some(window) = &self.notices {
            window.hide();
        }
        if let Some(card) = &self.weather_card {
            card.hide();
        }
        self.bubble.hide();
        panel.hide();
        ShowWindow(self.hwnd, SW_HIDE);
        DwmFlush();
        let captured = screen::capture(1600);
        ShowWindow(self.hwnd, SW_SHOWNA);
        if visible {
            panel.show(None);
        }
        if notices_visible {
            if let Some(window) = &mut self.notices {
                window.show(false);
            }
        }
        if card_visible {
            if let Some(card) = &mut self.weather_card {
                card.show();
            }
        }
        self.notification_frame(pet);
        let frame = match captured {
            Ok(f) => f,
            Err(e) => {
                pet.react(6, 3.0);
                self.set(STATUS, "截屏失败");
                self.set(OUTPUT, &e);
                return;
            }
        };
        self.set(STATUS, "正在等待 Codex…");
        self.set(OUTPUT, "");
        EnableWindow(self.child(CODEX), 0);
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        let closing = Arc::clone(&self.closing);
        self.codex_worker = Some(std::thread::spawn(move || {
            let _ = tx.send(codex::ask(frame, &question, &closing));
        }));
    }
    unsafe fn tick(&mut self, pet: &mut pet::Pet) {
        self.system_notices.tick();
        self.sync_sources();
        self.sync_mode(pet);
        self.poll_notifications(pet);
        if let Some(window) = &mut self.notices {
            window.sync();
        }
        self.weather.tick();
        if let Some(card) = &mut self.weather_card {
            card.sync();
        }
        if let Some(update) = self.bluetooth.tick() {
            if !update.pending {
                battery_badge::update(&update.devices, update.error.is_some());
            }
            let list = self.child(BT_LIST);
            let selected = SendMessageW(list, LB_GETCURSEL, 0, 0);
            let identity = self
                .bluetooth_devices
                .get(selected as usize)
                .map(|d| d.key.clone());
            let top = SendMessageW(list, LB_GETTOPINDEX, 0, 0).max(0) as usize;
            self.bluetooth_devices = update.devices;
            self.bluetooth_status = update.status;
            self.bluetooth_error = update.error;
            self.populate_bluetooth(identity, top);
            self.shelf.sync();
            if let Some(window) = self.notices.as_mut().filter(|window| window.visible()) {
                window.sync();
            }
            if let Some(card) = self.weather_card.as_mut().filter(|card| card.visible()) {
                card.sync();
            }
        }
        let button = self.child(WEATHER_REFRESH);
        let label = if settings::snapshot().weather_enabled {
            "刷新天气"
        } else {
            "定位天气"
        };
        if !button.is_null() && window_text(button) != label {
            self.set(WEATHER_REFRESH, label);
        }
        let d = dpi(self.hwnd);
        let padding = crate::shell::silhouette::padding(d);
        let mut bounds = RECT::default();
        GetClientRect(self.hwnd, &mut bounds);
        let columns = self.columns(d);
        if bounds.right - 2 * padding != scale(columns.base_width, d) {
            self.layout();
            pet.layout(false);
            pet.tick();
            GetClientRect(self.hwnd, &mut bounds);
        }
        bounds.left = scale(columns.calendar_x - 8, d) + padding;
        InvalidateRect(self.hwnd, &bounds, 0);
        if let Some(panel) = &self.panel {
            if panel.visible() && IsIconic(panel.hwnd) == 0 {
                InvalidateRect(panel.hwnd, null(), 0);
            }
        }
        let Some(rx) = &self.pending else {
            return;
        };
        let result = match rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(_) => Err("处理已中断，请重试。".into()),
        };
        self.pending = None;
        if let Some(worker) = self.codex_worker.take() {
            let _ = worker.join();
        }
        let (status, result) = match result {
            Ok(s) => {
                pet.react(4, 3.0);
                ("已完成", s)
            }
            Err(s) => {
                pet.react(7, 3.0);
                ("未完成", s)
            }
        };
        self.set(STATUS, status);
        self.set(OUTPUT, &result.replace("\r\n", "\n").replace('\n', "\r\n"));
        EnableWindow(self.child(CODEX), 1);
    }
    unsafe fn action(&mut self, id: usize, pet: &mut pet::Pet) {
        match id {
            APP_SETTINGS => {
                self.open_settings(None);
                self.sync_mode(pet);
            }
            APP_ASSISTANT => self.open_settings(Some(settings_window::Page::Assistant)),
            APP_PET_FREE => self.toggle_pet_free(pet),
            NOTIFICATION_MODE | FOLLOW_MODE => {
                pet.set_mode(if id == NOTIFICATION_MODE {
                    crate::pet::behavior::Mode::Notification
                } else {
                    crate::pet::behavior::Mode::Follow
                });
                pet.tick();
                self.sync_mode(pet);
            }
            OPEN_NOTIFICATIONS => self.toggle_notifications(),
            OPEN_WEATHER => self.toggle_weather(),
            TEST_NOTIFICATION => {
                let request = crate::notify::notifications::Request {
                    source: "共序岛测试".into(),
                    title: "通用通知测试".into(),
                    body: "这是一条人工测试消息，用于验证喇叭提醒、未读统计和消息列表。".into(),
                    key: None,
                };
                if matches!(crate::notify::notifications::submit(request), Ok(Some(_))) {
                    self.poll_notifications(pet);
                }
            }
            id if source_control(id).is_some_and(|(_, toggle)| toggle) => {
                let index = (id - SOURCE_CONTROL_BASE) / 2;
                if sources::SOURCES[index].id == sources::WINDOWS_ID {
                    if sources::active(index) {
                        self.system_notices.disable();
                    } else {
                        SetForegroundWindow(self.panel_hwnd());
                        self.system_notices.enable();
                    }
                    self.set(source_status_id(index), &self.system_notices.status);
                }
            }
            EXIT => {
                self.closing.store(true, Ordering::Relaxed);
                if let Some(panel) = &self.panel {
                    panel.hide();
                }
                DestroyWindow(self.hwnd);
            }
            RESET_HOME => {
                let mut current = settings::snapshot();
                current.dock = None;
                match settings::save(current) {
                    Ok(()) => {
                        self.layout();
                        pet.layout(false);
                        self.set(SETTINGS_STATUS, "已恢复主屏顶部居中");
                    }
                    Err(e) => {
                        MessageBoxW(
                            self.panel_hwnd(),
                            wide(&e.to_string()).as_ptr(),
                            wide("停靠位置保存失败").as_ptr(),
                            MB_OK | MB_ICONERROR,
                        );
                    }
                }
            }
            CODEX => self.start(pet),
            SPEED | TIME_ZONE if self.panel.is_some() => self.change_settings(pet),
            THEME if self.panel.is_some() => self.change_theme(pet),
            FIRST_THEME..=LAST_THEME => {
                self.select_theme(crate::config::theme::CHOICES[id - FIRST_THEME], pet)
            }
            WEATHER_REFRESH if self.panel.is_some() => {
                SetForegroundWindow(self.panel_hwnd());
                self.weather.request();
            }
            WEATHER_OFF => {
                if let Err(e) = self.weather.disable() {
                    MessageBoxW(
                        self.panel_hwnd(),
                        wide(&e).as_ptr(),
                        wide("天气设置保存失败").as_ptr(),
                        MB_OK | MB_ICONERROR,
                    );
                } else if let Some(card) = self.weather_card.as_mut() {
                    card.hide();
                }
            }
            LOCATION_SETTINGS | WEATHER_SOURCE | BT_SETTINGS | SYSTEM_NOTICE_SETTINGS => {
                let url = match id {
                    LOCATION_SETTINGS => "ms-settings:privacy-location",
                    BT_SETTINGS => "ms-settings:bluetooth",
                    SYSTEM_NOTICE_SETTINGS => "ms-settings:privacy-notifications",
                    _ => "https://open-meteo.com/",
                };
                windows_sys::Win32::UI::Shell::ShellExecuteW(
                    self.panel_hwnd(),
                    wide("open").as_ptr(),
                    wide(url).as_ptr(),
                    null(),
                    null(),
                    SW_SHOWNORMAL,
                );
            }
            BT_REFRESH => {
                if self.bluetooth.refresh() {
                    self.bluetooth_status = "正在读取…".into();
                    self.set(BT_STATUS, &self.bluetooth_status);
                }
            }
            BT_DETAILS if self.panel.is_some() => {
                let index = SendMessageW(self.child(BT_LIST), LB_GETCURSEL, 0, 0);
                if let Some(device) = self.bluetooth_devices.get(index as usize) {
                    MessageBoxW(
                        self.panel_hwnd(),
                        wide(&device.detail()).as_ptr(),
                        wide("蓝牙设备电量").as_ptr(),
                        MB_OK,
                    );
                }
            }
            pet::AUTOMATIC | pet::FIRST_MOOD..=pet::LAST_MOOD => pet.command(id),
            _ => {}
        }
    }
}

pub fn run() -> Result<(), String> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let class = wide(if cfg!(test) {
            "GongxudaoDesktopIslandTest"
        } else {
            "GongxudaoDesktopIsland"
        });
        let existing = FindWindowW(class.as_ptr(), null());
        if std::env::args_os().any(|arg| arg == "--quit") {
            if !existing.is_null() {
                PostMessageW(existing, ACTION, EXIT, 0);
            }
            return Ok(());
        }
        if !existing.is_null() {
            if std::env::args_os().any(|arg| arg == "--settings") {
                PostMessageW(existing, ACTION, APP_SETTINGS, 0);
            }
            SetForegroundWindow(existing);
            return Ok(());
        }
        crate::config::theme::apply(settings::snapshot().theme);
        let mut theme_monitor = crate::config::theme::Monitor::new();
        let _apartment = weather::Apartment::ui()?;
        // Resolve today's calendar before showing the window or starting
        // the frame clock, so first-use calendar work cannot stall a frame.
        let today = settings::clock();
        let _ = calendar::for_date(today.wYear, today.wMonth, today.wDay);
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            hIcon: LoadIconW(instance, crate::commands::APP_ICON),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class.as_ptr(),
            wide("共序岛").as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            0,
            0,
            152,
            44,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        crate::island::dock::install(hwnd);
        let mut island = Island::new(hwnd)?;
        let mut pet = pet::Pet::new(hwnd)?;
        let mut tray = crate::shell::tray::Tray::new(hwnd)?;
        SetTimer(hwnd, 1, 500, None);
        let mut frame_clock = crate::pet::performance::FrameClock::new()?;
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        if IsWindowVisible(hwnd) == 0 {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        if std::env::args_os().any(|arg| arg == "--settings") {
            island.open_settings(None);
            island.sync_mode(&pet);
        }
        let mut msg = MSG::default();
        let mut frame_ready = false;
        loop {
            if frame_ready || frame_clock.due() {
                pet.tick();
                island.notification_frame(&pet);
                UpdateWindow(pet.hwnd);
                frame_clock.advance()?;
                frame_ready = false;
            }
            if PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) == 0 {
                frame_ready = frame_clock.wait()?;
                continue;
            }
            if msg.message == WM_QUIT {
                break;
            }
            match msg.message {
                ACTION => island.action(msg.wParam, &mut pet),
                MENU => pet.menu(),
                PAT => pet.pat(),
                PET_POINTER_DOWN => island.pet_pointer_down(&mut pet, msg.lParam),
                PET_POINTER_MOVE => island.pet_pointer_move(&mut pet, msg.lParam),
                PET_POINTER_UP => island.pet_pointer_up(&mut pet, msg.wParam != 0),
                crate::shell::tray::MENU => tray.menu(msg.wParam, msg.lParam),
                crate::shell::tray::RECREATE => tray.recreate(),
                THEME_CHANGED => island.refresh_theme(&mut pet),
                NOTICES_CHANGED => island.notices_changed(),
                CLOSE_WEATHER => island.close_weather(),
                FOLLOW_WEATHER => island.follow_weather(),
                RELAYOUT => {
                    island.layout();
                    pet.layout(false);
                    pet.tick();
                }
                WM_TIMER if msg.hwnd == hwnd && msg.wParam == 1 => {
                    if theme_monitor.changed() {
                        island.refresh_theme(&mut pet);
                    }
                    tray.tick();
                    island.tick(&mut pet);
                }
                WM_KEYDOWN
                    if msg.wParam == VK_ESCAPE as usize
                        && island.panel.as_ref().is_some_and(|p| {
                            msg.hwnd == p.hwnd || IsChild(p.hwnd, msg.hwnd) != 0
                        }) =>
                {
                    island.panel.as_ref().unwrap().hide();
                }
                WM_KEYDOWN
                    if msg.wParam == VK_ESCAPE as usize
                        && island.notices.as_ref().is_some_and(|w| {
                            msg.hwnd == w.hwnd || IsChild(w.hwnd, msg.hwnd) != 0
                        }) =>
                {
                    island.notices.as_ref().unwrap().hide();
                }
                WM_KEYDOWN
                    if msg.wParam == VK_RETURN as usize && msg.hwnd == island.child(QUESTION) =>
                {
                    island.action(CODEX, &mut pet)
                }
                _ => {
                    let handled = island.panel.as_ref().is_some_and(|p| {
                        p.visible()
                            && (msg.hwnd == p.hwnd || IsChild(p.hwnd, msg.hwnd) != 0)
                            && IsDialogMessageW(p.hwnd, &msg) != 0
                    }) || island.notices.as_ref().is_some_and(|w| {
                        w.visible()
                            && (msg.hwnd == w.hwnd || IsChild(w.hwnd, msg.hwnd) != 0)
                            && IsDialogMessageW(w.hwnd, &msg) != 0
                    });
                    if !handled {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
            }
        }
        crate::island::dock::uninstall();
        drop(tray);
        drop(island.panel.take());
        island.closing.store(true, Ordering::Relaxed);
        if let Some(worker) = island.codex_worker.take() {
            let _ = worker.join();
        }
        Ok(())
    }
}
