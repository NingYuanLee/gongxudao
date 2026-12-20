//! 主岛窗口：窗口过程、动作分发、消息循环与生命周期。
//! 绘制辅助在 paint，停靠交互在 dock，各面板是同级子模块。
use crate::commands::{
    ACTION, APP_ASSISTANT, APP_PET_FREE, APP_SETTINGS, CLIPBOARD_CHANGED, CLOSE_CARDS, CUJU_AUTO,
    CUJU_SCORES, EXIT, FIRST_THEME, FOLLOW_PANELS, HOME_TAP, LAST_THEME, MENU, OPEN_ALMANAC,
    OPEN_CLIPBOARD, OPEN_NOTIFICATIONS, OPEN_POMODORO, OPEN_WEATHER, PET_ACTIONS, PET_CALL,
    PET_CLIP_FIRST, PET_CLIP_LAST, PET_CUJU, PET_FACE_AUTO, PET_FACE_CALM, PET_FOLLOW,
    PET_POINTER_DOWN, PET_POINTER_MOVE, PET_POINTER_UP, RELAYOUT, TOGGLE_ISLAND,
};
use crate::config::theme::{ink, muted};
use crate::{
    config::settings,
    notify::sources,
    pet,
    services::{battery_badge, bluetooth, calendar, weather},
    wide,
};
use std::{
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::DwmFlush, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

mod alarm;
mod assistant;
use assistant::{ADD_TASK, EDIT_SAVE, PROBE, PROVIDERS, TASK_LIST, TASK_STATUS};
mod bubble;
mod clipboard_window;
mod curtain;
mod device_shelf;
mod dock;
mod home;
mod information;
mod notification_window;
mod paint;
mod panel;
#[cfg(test)]
mod panel_review;
mod pet_input;
mod scrollbar;
mod settings_window;
#[cfg(test)]
mod tests;
mod time_cards;
mod weather_window;

use paint::*;
use panel::paint_button;

fn clipboard_size(bytes: usize) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn clipboard_status() -> String {
    let snapshot = crate::services::clipboard::snapshot();
    if let Some(message) = snapshot.warning {
        return message.to_owned();
    }
    if snapshot.entries.is_empty() {
        "还没有记录".to_string()
    } else {
        format!(
            "已保存 {} 条 · 本地占用 {}",
            snapshot.entries.len(),
            clipboard_size(snapshot.bytes)
        )
    }
}

const RESET_HOME: usize = 202;
const NAV_FIRST: usize = 1000;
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
const CLIPBOARD_TOGGLE: usize = 60;
const CLIPBOARD_CLEAR: usize = 61;
const CLIPBOARD_STATUS: usize = 62;
const CUJU_MODE: usize = 66;
const SCORE_LIST: usize = 67;
const SCORE_CLEAR: usize = 68;
const LEVEL_FIRST: usize = 69;
const LEVEL_LAST: usize = 71;
const THEME: usize = 31;
const NOTIFICATION_MODE: usize = 32;
const FOLLOW_MODE: usize = 33;
const MODE_STATUS: usize = 34;
const TEST_NOTIFICATION: usize = 35;
const DRAG_STRENGTH: usize = 36;
const DRAG_DAMPING: usize = 37;
const DRAG_RESTITUTION: usize = 38;
const CUJU_WIND: usize = 260;
const SYSTEM_NOTICE_SETTINGS: usize = 39;
/// 每个消息来源占用两个控件 ID：先是授权开关，再是该来源的状态行。
const SOURCE_CONTROL_BASE: usize = 40;
/// 授权开关在来源行里的纵向位置与行距。
const SOURCE_ROW_TOP: i32 = 102;
const SOURCE_ROW_STEP: i32 = 64;
const NOTICES_CHANGED: u32 = WM_APP + 11;
const THEME_CHANGED: u32 = WM_APP + 9;
/// 主岛主体高度（逻辑像素）。
pub(super) const BODY_HEIGHT: i32 = 32;

fn option_index(values: &[f32], value: f32, fallback: f32) -> usize {
    values
        .iter()
        .position(|&v| v == value)
        .or_else(|| values.iter().position(|&v| v == fallback))
        .unwrap_or(0)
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
            // 主岛与浮窗在同一轮移动时重新定位。
            PostMessageW(hwnd, FOLLOW_PANELS, 0, 0);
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
            release_board();
            crate::shell::silhouette::uninstall(hwnd);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// 序仔指针拖拽在主岛一侧保存的起点状态，用于阈值切换、吸附与外扩判定。
struct PetDrag {
    down_ms: u32,
    held: std::time::Instant,
    pointer: POINT,
    rect: RECT,
    free_pos: Option<POINT>,
    grab: POINT,
    free_at_start: bool,
    moved: bool,
    growing: bool,
}
struct Island {
    hwnd: HWND,
    panel: Option<settings_window::Window>,
    assistant: assistant::Assistant,
    closing: Arc<AtomicBool>,
    weather: weather::Controller,
    bluetooth: bluetooth::Controller,
    bluetooth_devices: Vec<bluetooth::Device>,
    bluetooth_status: String,
    bluetooth_error: Option<String>,
    notices: Option<notification_window::Window>,
    clipboard_panel: Option<clipboard_window::Window>,
    weather_card: Option<weather_window::Window>,
    alarm: alarm::Controls,
    time_card: Option<time_cards::Window>,
    bubble: bubble::Bubble,
    shelf: device_shelf::Window,
    last_announcement_revision: u64,
    system_notices: crate::notify::system_notifications::Controller,
    source_active: u32,
    pet_free: bool,
    home: home::Motion,
    pet_drag: Option<PetDrag>,
    last_tap: Option<pet_input::Tap>,
    icon_frame: u64,
}
impl Island {
    unsafe fn new(hwnd: HWND) -> Result<Self, String> {
        crate::shell::silhouette::install(hwnd)?;
        let shelf = device_shelf::Window::new(hwnd)?;
        let preferences = settings::snapshot();
        let initial_free = preferences.pet_free;
        let home = home::Motion::new(initial_free, preferences.island_collapsed);
        crate::services::clipboard::init(hwnd, preferences.clipboard_enabled);
        let mut island = Self {
            hwnd,
            panel: None,
            assistant: assistant::Assistant::new(),
            closing: Arc::new(AtomicBool::new(false)),
            weather: weather::Controller::new(),
            bluetooth: bluetooth::Controller::new(),
            bluetooth_devices: Vec::new(),
            bluetooth_status: "正在读取…".into(),
            bluetooth_error: None,
            notices: None,
            clipboard_panel: None,
            weather_card: None,
            alarm: alarm::Controls::default(),
            time_card: None,
            bubble: bubble::Bubble::new(hwnd)?,
            shelf,
            last_announcement_revision: 0,
            system_notices: crate::notify::system_notifications::Controller::new(hwnd),
            source_active: sources::active_mask(),
            pet_free: initial_free,
            home,
            pet_drag: None,
            last_tap: None,
            icon_frame: u64::MAX,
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
                    self.set(BT_STATUS, &self.bluetooth_status);
                    self.populate_bluetooth(None, 0);
                    self.probe_providers();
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
        self.close_cards();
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
        if let Some(panel) = &self.clipboard_panel {
            panel.hide();
        }
        self.bubble.hide();
    }
    unsafe fn toggle_clipboard(&mut self) {
        if let Some(card) = &self.time_card {
            card.hide();
        }
        if let Some(window) = self.clipboard_panel.as_ref().filter(|w| w.visible()) {
            window.hide();
            return;
        }
        if self.clipboard_panel.is_none() {
            match clipboard_window::Window::new(self.hwnd) {
                Ok(window) => self.clipboard_panel = Some(window),
                Err(error) => {
                    MessageBoxW(
                        self.hwnd,
                        wide(&error).as_ptr(),
                        wide("剪贴板面板无法打开").as_ptr(),
                        MB_OK | MB_ICONERROR,
                    );
                    return;
                }
            }
        }
        if let Some(window) = &mut self.clipboard_panel {
            window.show();
        }
        if let Some(window) = &self.notices {
            window.hide();
        }
        if let Some(card) = &self.weather_card {
            card.hide();
        }
        self.bubble.hide();
    }
    unsafe fn toggle_clipboard_enabled(&mut self) {
        let mut current = settings::snapshot();
        let enabled = !current.clipboard_enabled;
        current.clipboard_enabled = enabled;
        match settings::save(current) {
            Ok(()) => {
                crate::services::clipboard::set_enabled(enabled);
                if let Some(w) = self.clipboard_panel.as_ref().filter(|w| w.visible()) {
                    InvalidateRect(w.hwnd, null(), 0);
                }
                let toggle = self.child(CLIPBOARD_TOGGLE);
                if !toggle.is_null() {
                    InvalidateRect(toggle, null(), 0);
                }
                self.sync_clipboard();
            }
            Err(error) => {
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
    unsafe fn toggle_weather(&mut self) {
        if let Some(card) = &self.time_card {
            card.hide();
        }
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
        if let Some(panel) = &self.clipboard_panel {
            panel.hide();
        }
        if let Some(card) = &mut self.weather_card {
            card.show();
        }
    }
    unsafe fn close_cards(&self) {
        if let Some(card) = &self.time_card {
            card.hide();
        }
        if let Some(card) = self.weather_card.as_ref().filter(|card| card.visible()) {
            card.hide();
        }
    }
    unsafe fn follow_panels(&mut self) {
        if let Some(card) = &self.time_card {
            card.sync();
        }
        if let Some(window) = &mut self.notices {
            window.sync();
        }
        self.shelf.sync();
        if let Some(card) = &mut self.weather_card {
            card.sync();
        }
        if let Some(panel) = &mut self.clipboard_panel {
            panel.sync();
        }
    }
    unsafe fn notification_frame(&mut self, pet: &mut pet::Pet) {
        self.animate_icons();
        self.sync_alarm(pet);
        self.hold_frame(pet);
        self.assistant_frame(pet);
        if pet.take_goal() {
            self.dock_goal(pet);
        }
        self.sync_home(pet);
        if let Some(position) = pet.take_landed() {
            if self.pet_free && pet.is_free() {
                self.persist_pet(true, Some(position));
            }
        }
        if !pet.shouting() {
            self.bubble.hide();
            return;
        }
        let caption = if let Some(line) = pet.letter_caption() {
            line
        } else if pet.showing_alarm() {
            match time_cards::countdown().map(|c| c.phase) {
                Some(crate::services::pomodoro::Phase::Focus) => "专注完成，休息一下吧！",
                _ => "休息结束，准备好了吗？",
            }
        } else {
            crate::notify::notifications::ANNOUNCEMENT
        };
        self.bubble.caption(caption);
        let pet_rect = pet.contact_rect();
        let work = monitor_work_for(pet_rect);
        self.bubble.update(
            IsWindowVisible(self.hwnd) != 0
                && !self.notices.as_ref().is_some_and(|w| w.visible())
                && !self.clipboard_panel.as_ref().is_some_and(|w| w.visible()),
            pet_rect,
            work,
        );
    }
    /// 图标微动画按独立的 15 帧／秒节拍推进，只在节拍变化时让可见的图标区域失效。
    unsafe fn animate_icons(&mut self) {
        let frame = crate::icons::frame_index();
        if frame == self.icon_frame {
            return;
        }
        self.icon_frame = frame;
        if let Some(card) = &self.time_card {
            card.tick(std::time::Instant::now());
        }
        if home::view().needs_animation() && IsWindowVisible(self.hwnd) != 0 {
            InvalidateRect(self.hwnd, null(), 0);
        }
        if let Some(card) = self.weather_card.as_ref() {
            card.animate();
        }
        if let Some(panel) = self.panel.as_ref() {
            panel.animate();
        }
    }
    unsafe fn notices_changed(&mut self) {
        if let Some(window) = &mut self.notices {
            window.sync();
        }
        InvalidateRect(self.hwnd, null(), 0);
    }
    unsafe fn clipboard_changed(&mut self) {
        if let Some(window) = &mut self.clipboard_panel {
            window.sync();
        }
        self.sync_clipboard();
        InvalidateRect(self.hwnd, null(), 0);
    }
    unsafe fn poll_notifications(&mut self, pet: &mut pet::Pet) {
        self.sync_alarm(pet);
        let snapshot = crate::notify::notifications::snapshot();
        if snapshot.alert_revision > self.last_announcement_revision {
            let system = snapshot.last_system_alert > self.last_announcement_revision;
            self.last_announcement_revision = snapshot.alert_revision;
            if system {
                pet.system_message();
            } else if !pet.ringing() {
                pet.announce();
            }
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
        let strength = option_index(
            settings::DRAG_STRENGTHS,
            current.drag_strength,
            settings::DEFAULT_DRAG_STRENGTH,
        );
        SendMessageW(self.child(DRAG_STRENGTH), CB_SETCURSEL, strength, 0);
        self.set(DRAG_DAMPING, &current.drag_damping.to_string());
        self.set(CUJU_WIND, &current.cuju_wind.to_string());
        self.set(DRAG_RESTITUTION, &current.drag_restitution.to_string());
        SendMessageW(self.child(TIME_ZONE), CB_SETCURSEL, zone, 0);
        let theme = crate::config::theme::CHOICES
            .iter()
            .position(|&choice| choice == current.theme)
            .unwrap_or(1);
        SendMessageW(self.child(THEME), CB_SETCURSEL, theme, 0);
        self.sync_clipboard();
    }
    /// 把剪贴板历史条数与本地占用同步到设置页状态行。
    unsafe fn sync_clipboard(&self) {
        let status = self.child(CLIPBOARD_STATUS);
        if status.is_null() {
            return;
        }
        let clear = self.child(CLIPBOARD_CLEAR);
        let data = crate::services::clipboard::snapshot();
        let can_clear = !data.entries.is_empty() || data.warning.is_some();
        if !clear.is_null() && (IsWindowEnabled(clear) != 0) != can_clear {
            EnableWindow(clear, i32::from(can_clear));
        }
        let label = clipboard_status();
        if window_text(status) != label {
            self.set(CLIPBOARD_STATUS, &label);
        }
    }
    unsafe fn sync_mode(&self, pet: &pet::Pet) {
        let child = self.child(MODE_STATUS);
        if child.is_null() {
            return;
        }
        let mode = pet.mode();
        let label = pet.mode_status();
        if window_text(child) != label {
            self.set(MODE_STATUS, &label);
        }
        use crate::pet::behavior::Mode;
        for (id, target) in [
            (FOLLOW_MODE, Mode::Follow),
            (NOTIFICATION_MODE, Mode::Notification),
            (PET_ACTIONS, Mode::Scene),
            (CUJU_MODE, Mode::Cuju),
        ] {
            let button = self.child(id);
            panel::mark_mode(button, mode == target);
            let enabled = !pet.announcing() || target == Mode::Follow;
            if (IsWindowEnabled(button) != 0) != enabled {
                EnableWindow(button, enabled as i32);
            }
        }
    }
    unsafe fn repaint_theme(&mut self, pet: &mut pet::Pet) {
        self.layout();
        pet.tick();
        UpdateWindow(pet.hwnd);
        InvalidateRect(self.hwnd, null(), 0);
        UpdateWindow(self.hwnd);
        if let Some(panel) = &self.panel {
            settings_window::apply_theme(panel.hwnd);
        }
        self.bubble.theme();
        self.assistant_theme();
        if let Some(window) = &self.notices {
            window.theme();
        }
        if let Some(window) = &self.clipboard_panel {
            window.theme();
        }
        if let Some(card) = &self.time_card {
            card.theme();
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
        let strength = SendMessageW(self.child(DRAG_STRENGTH), CB_GETCURSEL, 0, 0);
        let (Some(&speed), Some(zone), Some(&strength)) = (
            settings::SPEEDS.get(speed as usize),
            settings::time_zones().get(zone as usize),
            settings::DRAG_STRENGTHS.get(strength as usize),
        ) else {
            return;
        };
        let Some(damping) = settings::parse_drag_damping(&window_text(self.child(DRAG_DAMPING)))
        else {
            self.sync_settings();
            self.set(SETTINGS_STATUS, "阻尼系数请输入大于等于 0 的整数");
            InvalidateRect(self.panel_hwnd(), null(), 0);
            return;
        };
        let Some(wind) = settings::parse_wind(&window_text(self.child(CUJU_WIND))) else {
            self.sync_settings();
            self.set(SETTINGS_STATUS, "挑战风力请输入 0–4000 的整数");
            InvalidateRect(self.panel_hwnd(), null(), 0);
            return;
        };
        let Some(restitution) =
            settings::parse_drag_restitution(&window_text(self.child(DRAG_RESTITUTION)))
        else {
            self.sync_settings();
            self.set(SETTINGS_STATUS, "恢复系数请输入 0–100 的整数");
            InvalidateRect(self.panel_hwnd(), null(), 0);
            return;
        };
        let current = settings::snapshot();
        if current.animation_speed == speed
            && current.time_zone == zone.key
            && current.drag_strength == strength
            && current.drag_damping == damping
            && current.cuju_wind == wind
            && current.drag_restitution == restitution
        {
            self.sync_settings();
            return;
        }
        match settings::save(settings::Settings {
            animation_speed: speed,
            drag_strength: strength,
            drag_damping: damping,
            cuju_wind: wind,
            drag_restitution: restitution,
            time_zone: zone.key.clone(),
            ..current
        }) {
            Ok(()) => {
                pet.set_playback_speed(speed);
                self.sync_settings();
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
    unsafe fn columns(&self, d: u32) -> information::Layout {
        information::current(d)
    }
    unsafe fn layout(&mut self) {
        let d = dpi(self.hwnd);
        let columns = self.columns(d);
        let w = columns.visible_width(d);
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
        crate::island::dock::place(self.hwnd, w, h, scale(columns.base_width, d));
        self.follow_panels();
        InvalidateRect(self.hwnd, null(), 0);
    }
    unsafe fn populate_bluetooth(&self, identity: Option<String>, top: usize) {
        let list = self.child(BT_LIST);
        if list.is_null() {
            return;
        }
        let active = IsWindowVisible(list) != 0;
        if active {
            SendMessageW(list, WM_SETREDRAW, 0, 0);
        }
        SendMessageW(list, LB_RESETCONTENT, 0, 0);
        if self.bluetooth_devices.is_empty() {
            let empty = self
                .bluetooth_error
                .as_deref()
                .unwrap_or("暂无已连接设备，请连接蓝牙设备后刷新");
            SendMessageW(list, LB_ADDSTRING, 0, wide(empty).as_ptr() as isize);
        } else {
            for device in &self.bluetooth_devices {
                settings_window::add_device(list, device, self.bluetooth_error.is_some());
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
        if active {
            SendMessageW(list, WM_SETREDRAW, 1, 0);
        }
        scrollbar::sync(list);
        InvalidateRect(list, null(), 0);
    }
    unsafe fn tick(&mut self, pet: &mut pet::Pet) {
        if let Some(w) = &self.time_card {
            w.sync();
        }
        self.system_notices.tick();
        self.sync_sources();
        self.sync_mode(pet);
        self.poll_notifications(pet);
        if let Some(window) = &mut self.notices {
            window.sync();
        }
        if let Some(window) = &mut self.clipboard_panel {
            window.sync();
        }
        self.sync_clipboard();
        self.weather.tick();
        if let Some(card) = &mut self.weather_card {
            card.sync();
        }
        if let Some(update) = self.bluetooth.tick() {
            if !update.pending {
                battery_badge::update(&update.devices, update.error.is_some());
            }
            let changed =
                self.bluetooth_devices != update.devices || self.bluetooth_error != update.error;
            let list = self.child(BT_LIST);
            if !list.is_null() && self.bluetooth_status != update.status {
                self.set(BT_STATUS, &update.status);
            }
            self.bluetooth_status = update.status;
            if changed {
                let (identity, top) = if list.is_null() {
                    (None, 0)
                } else {
                    let selected = SendMessageW(list, LB_GETCURSEL, 0, 0);
                    (
                        self.bluetooth_devices
                            .get(selected as usize)
                            .map(|d| d.key.clone()),
                        SendMessageW(list, LB_GETTOPINDEX, 0, 0).max(0) as usize,
                    )
                };
                self.bluetooth_devices = update.devices;
                self.bluetooth_error = update.error;
                self.populate_bluetooth(identity, top);
            }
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
        if bounds.right - 2 * padding != columns.visible_width(d) {
            self.layout();
            pet.tick();
            GetClientRect(self.hwnd, &mut bounds);
        }
        // 仅有门洞时，时间与设备数据没有对应的可见区域。收放、帘子和到点通知独立触发刷新。
        if !home::view().closed() {
            bounds.left = scale(columns.calendar_x - 8, d) + padding;
            InvalidateRect(self.hwnd, &bounds, 0);
        }
        if let Some(panel) = &mut self.panel {
            panel.refresh();
        }
        self.poll_tasks(pet);
    }
    unsafe fn action(&mut self, id: usize, pet: &mut pet::Pet) {
        self.last_tap = None;
        match id {
            APP_SETTINGS => {
                self.open_settings(None);
                self.sync_mode(pet);
            }
            APP_ASSISTANT => self.open_chat(pet),
            PROVIDERS
            | PROBE
            | ADD_TASK
            | TASK_STATUS
            | assistant::CHAT_SEND
            | assistant::CHAT_STOP
            | assistant::CHAT_CLEAR
            | assistant::CHAT_TASKS
            | assistant::EDIT_SAVE
            | assistant::EDIT_CANCEL
            | assistant::EDIT_RUN => self.assistant_action(id, pet),
            APP_PET_FREE => self.toggle_pet_free(pet),
            TOGGLE_ISLAND => self.toggle_home(),
            PET_ACTIONS
            | NOTIFICATION_MODE
            | FOLLOW_MODE
            | PET_CALL
            | PET_FOLLOW
            | PET_FACE_AUTO
            | PET_FACE_CALM
            | PET_CUJU
            | CUJU_AUTO
            | CUJU_SCORES
            | CUJU_MODE
            | PET_CLIP_FIRST..=PET_CLIP_LAST => self.pet_action(id, pet),
            OPEN_ALMANAC | OPEN_POMODORO => self.toggle_time_card(id),
            OPEN_NOTIFICATIONS => self.toggle_notifications(),
            OPEN_CLIPBOARD => self.toggle_clipboard(),
            OPEN_WEATHER => self.toggle_weather(),
            CLIPBOARD_TOGGLE if self.panel.is_some() => self.toggle_clipboard_enabled(),
            CLIPBOARD_CLEAR if self.panel.is_some() => {
                crate::services::clipboard::clear();
                if let Some(panel) = &mut self.clipboard_panel {
                    panel.sync();
                }
                self.sync_clipboard();
                InvalidateRect(self.hwnd, null(), 0);
            }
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
                self.cancel_request();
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
            SPEED | TIME_ZONE | DRAG_STRENGTH | DRAG_DAMPING | DRAG_RESTITUTION | CUJU_WIND
                if self.panel.is_some() =>
            {
                self.change_settings(pet)
            }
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
        island.assistant.listen(hwnd);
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
                island.notification_frame(&mut pet);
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
                crate::commands::TOOL_REQUEST if msg.hwnd == hwnd => island.assistant_ipc(&mut pet),
                crate::commands::AGENT_READY if msg.hwnd == hwnd => {
                    island.assistant_ready(&mut pet)
                }
                crate::commands::TASK_EVENT if msg.hwnd == hwnd => {
                    island.task_event(msg.wParam, msg.lParam as u32, &mut pet)
                }
                ACTION => island.action(msg.wParam, &mut pet),
                MENU => {
                    island.last_tap = None;
                    pet.menu()
                }
                HOME_TAP if msg.hwnd == hwnd => island.home_tap(&mut pet, msg.wParam, msg.lParam),
                PET_POINTER_DOWN => {
                    island.pet_pointer_down(&mut pet, msg.lParam, (msg.wParam >> 1) as u32)
                }
                PET_POINTER_MOVE => {
                    island.pet_pointer_move(&mut pet, msg.lParam, (msg.wParam >> 1) as u32)
                }
                PET_POINTER_UP => island.pet_pointer_up(
                    &mut pet,
                    msg.lParam,
                    (msg.wParam >> 1) as u32,
                    msg.wParam & 1 != 0,
                ),
                crate::shell::tray::MENU => tray.menu(msg.wParam, msg.lParam),
                crate::shell::tray::RECREATE => tray.recreate(),
                THEME_CHANGED => island.refresh_theme(&mut pet),
                crate::commands::SYSTEM_NOTICES_READY if msg.hwnd == hwnd => {
                    island.system_notices.tick();
                    island.poll_notifications(&mut pet);
                    island.sync_sources();
                }
                NOTICES_CHANGED => island.notices_changed(),
                CLIPBOARD_CHANGED => island.clipboard_changed(),
                crate::commands::TIMER_TAP if msg.hwnd == hwnd => island.alarm_tap(
                    &mut pet,
                    alarm::Target::Timer,
                    pointer_point(msg.lParam),
                    msg.wParam as u32,
                ),
                CLOSE_CARDS => {
                    island.last_tap = None;
                    island.close_cards()
                }
                FOLLOW_PANELS => island.follow_panels(),
                RELAYOUT => {
                    island.layout();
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
                        && msg.hwnd == hwnd
                        && island.time_card.as_ref().is_some_and(|w| w.visible()) =>
                {
                    island.close_cards()
                }
                WM_KEYDOWN
                    if msg.wParam == VK_ESCAPE as usize
                        && island.panel.as_ref().is_some_and(|p| {
                            msg.hwnd == p.hwnd || IsChild(p.hwnd, msg.hwnd) != 0
                        }) =>
                {
                    island.action(DRAG_DAMPING, &mut pet);
                    island.panel.as_ref().unwrap().hide();
                }
                WM_KEYDOWN
                    if msg.wParam == VK_ESCAPE as usize
                        && island.clipboard_panel.as_ref().is_some_and(|w| {
                            msg.hwnd == w.hwnd || IsChild(w.hwnd, msg.hwnd) != 0
                        }) =>
                {
                    island.clipboard_panel.as_ref().unwrap().hide();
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
                    if msg.wParam == VK_RETURN as usize
                        && [
                            island.child(DRAG_DAMPING),
                            island.child(CUJU_WIND),
                            island.child(DRAG_RESTITUTION),
                        ]
                        .contains(&msg.hwnd) =>
                {
                    let target = if msg.hwnd == island.child(CUJU_WIND) {
                        CUJU_WIND
                    } else if msg.hwnd == island.child(DRAG_DAMPING) {
                        DRAG_DAMPING
                    } else {
                        DRAG_RESTITUTION
                    };
                    island.action(target, &mut pet)
                }
                _ => {
                    let handled = island.assistant_key(&msg)
                        || island
                            .time_card
                            .as_ref()
                            .is_some_and(|w| w.handle_key(&msg))
                        || island.panel.as_ref().is_some_and(|p| {
                            p.visible()
                                && (msg.hwnd == p.hwnd || IsChild(p.hwnd, msg.hwnd) != 0)
                                && IsDialogMessageW(p.hwnd, &msg) != 0
                        })
                        || island.notices.as_ref().is_some_and(|w| {
                            w.visible()
                                && (msg.hwnd == w.hwnd || IsChild(w.hwnd, msg.hwnd) != 0)
                                && IsDialogMessageW(w.hwnd, &msg) != 0
                        })
                        || island.clipboard_panel.as_ref().is_some_and(|w| {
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
        if let Some(at) = pet.stop_glide().or_else(|| pet.take_landed()) {
            if island.pet_free && pet.is_free() {
                island.persist_pet(true, Some(at));
            }
        }
        crate::island::dock::uninstall();
        drop(tray);
        drop(island.panel.take());
        island.closing.store(true, Ordering::Relaxed);
        island.cancel_request();
        Ok(())
    }
}
