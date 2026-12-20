//! 序仔分层窗口：独立顶层透明窗口的渲染循环、表达式菜单、拖拽状态与姿态合成。
//! 钻入时显示窗台前的序仔。自由活动时按 72 DIP 完整绘制。
mod alarm;
pub(crate) mod animation;
#[cfg(test)]
pub(crate) mod atlas;
pub(crate) mod behavior;
mod caption;
pub(crate) mod character;
mod cuju;
pub(crate) mod glide;
mod hold;
pub(crate) mod overlay;
mod passage;
pub(crate) mod performance;
#[cfg(test)]
pub(crate) mod posture;
mod reaction;
mod scene_menu;
mod wander;

use crate::commands::{
    APP_ASSISTANT, APP_PET_FREE, APP_SETTINGS, EXIT, FIRST_THEME, LAST_THEME, MENU, PET_CALL,
    PET_CLIP_FIRST, PET_CLIP_LAST, PET_CUJU, PET_FOLLOW, PET_POINTER_DOWN, PET_POINTER_MOVE,
    PET_POINTER_UP,
};
use crate::{config::follow::Follow, wide};
use std::{
    cell::Cell,
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

/// 主岛小窗与序仔共用的方形绘图区。头部收在 32 DIP 胶囊内，爪尖可以垂出下沿。
pub(crate) const TUCK_X: i32 = 1;
pub(crate) const TUCK_Y: i32 = -6;
pub(crate) const TUCK_SIDE: i32 = 44;

/// DPI 换算，负数按绝对值对称舍入，避免负偏移向零截断。
fn scale(n: i32, dpi: u32) -> i32 {
    if n >= 0 {
        (n * dpi as i32 + 48) / 96
    } else {
        -((-n * dpi as i32 + 48) / 96)
    }
}
/// 自由活动时的核心边长和拖回时的小窗口命中半径，单位为 DIP。
pub(crate) const FREE_SIDE: i32 = 72;
const DOOR_RADIUS: i32 = 28;

#[derive(Clone, Copy)]
struct PetLink {
    owner: HWND,
    pet: HWND,
    follows_owner: bool,
}
thread_local! {
    static PET_LINK: Cell<Option<PetLink>> = const { Cell::new(None) };
    static PET_PRESSED: Cell<bool> = const { Cell::new(false) };
}

/// 主岛隐藏（截图或最小化）时同步隐藏序仔分层窗口。
pub unsafe fn hide_for_owner(owner: HWND) {
    scene_menu::hide_for_owner(owner);
    cuju::hide_for_owner(owner);
    PET_LINK.with(|slot| {
        let Some(link) = slot.get() else {
            return;
        };
        if link.owner == owner && !link.pet.is_null() && IsWindow(link.pet) != 0 {
            ShowWindow(link.pet, SW_HIDE);
        }
    });
}

/// 主岛拖动时同步平移仍依附主岛的序仔窗口（钻入头部或临时探出的喊话身形）。
pub unsafe fn offset_with_owner(owner: HWND, dx: i32, dy: i32) {
    if dx == 0 && dy == 0 {
        return;
    }
    PET_LINK.with(|slot| {
        let Some(link) = slot.get() else {
            return;
        };
        if link.owner != owner
            || !link.follows_owner
            || link.pet.is_null()
            || IsWindow(link.pet) == 0
        {
            return;
        }
        let mut rect = RECT::default();
        if GetWindowRect(link.pet, &mut rect) == 0 {
            return;
        }
        SetWindowPos(
            link.pet,
            null_mut(),
            rect.left + dx,
            rect.top + dy,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    });
}

fn monitor_work(monitor: HMONITOR) -> RECT {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        GetMonitorInfoW(monitor, &mut info);
    }
    info.rcWork
}

pub fn rect_of(pos: POINT, side: i32) -> RECT {
    RECT {
        left: pos.x,
        top: pos.y,
        right: pos.x + side,
        bottom: pos.y + side,
    }
}

fn clamp_axis(value: i32, start: i32, end: i32) -> i32 {
    if end < start {
        start
    } else {
        value.clamp(start, end)
    }
}

/// 把自由活动窗口约束在显示器工作区内。
pub fn clamp_free_position(pos: POINT, side: i32, work: RECT) -> POINT {
    POINT {
        x: clamp_axis(pos.x, work.left, work.right - side),
        y: clamp_axis(pos.y, work.top, work.bottom - side),
    }
}

/// 首次自由活动默认放在主岛主体右侧；右侧不够时退到左侧，再约束回工作区。
pub fn default_free_position(body: RECT, side: i32, work: RECT) -> POINT {
    let gap = (side / 12).max(1);
    let centered_y = body.top + (body.bottom - body.top - side) / 2;
    let right = clamp_free_position(
        POINT {
            x: body.right + gap,
            y: centered_y,
        },
        side,
        work,
    );
    if right.x >= body.right + gap {
        return right;
    }
    let left = clamp_free_position(
        POINT {
            x: body.left - gap - side,
            y: centered_y,
        },
        side,
        work,
    );
    if left.x + side <= body.left - gap {
        return left;
    }
    right
}

fn overlaps(a: RECT, b: RECT) -> bool {
    a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top
}

/// 钻入状态收到新消息时，临时 72 DIP 完整身形放在主岛旁的工作区空位。
pub fn announcement_position(body: RECT, side: i32, work: RECT) -> POINT {
    let gap = (side / 12).max(1);
    let centered_y = body.top + (body.bottom - body.top - side) / 2;
    let centered_x = body.left + (body.right - body.left - side) / 2;
    let candidates = [
        POINT {
            x: body.right + gap,
            y: centered_y,
        },
        POINT {
            x: body.left - gap - side,
            y: centered_y,
        },
        POINT {
            x: centered_x,
            y: body.bottom + gap,
        },
        POINT {
            x: centered_x,
            y: body.top - gap - side,
        },
    ];
    let mut first = None;
    for candidate in candidates {
        let clamped = clamp_free_position(candidate, side, work);
        if first.is_none() {
            first = Some(clamped);
        }
        if !overlaps(rect_of(clamped, side), body) {
            return clamped;
        }
    }
    first.unwrap()
}

/// 拖回只按两者中心的距离命中。角色的透明留白、尾巴和主岛信息区都不扩大入口。
pub fn near_door(actor: RECT, body: RECT, dpi: u32) -> bool {
    let half = scale(TUCK_SIDE, dpi) / 2;
    let cx = body.left + scale(TUCK_X, dpi) + half;
    let cy = body.top + scale(TUCK_Y, dpi) + half;
    let dx = i64::from(actor.left + (actor.right - actor.left) / 2) - i64::from(cx);
    let dy = i64::from(actor.top + (actor.bottom - actor.top) / 2) - i64::from(cy);
    dx * dx + dy * dy <= i64::from(scale(DOOR_RADIUS, dpi)).pow(2)
}

/// 自动溜达和随机卖萌选点要避让完整主岛。
fn near_island(pet_rect: RECT, island_body: RECT, margin: i32) -> bool {
    let expanded = RECT {
        left: island_body.left - margin,
        top: island_body.top - margin,
        right: island_body.right + margin,
        bottom: island_body.bottom + margin,
    };
    overlaps(pet_rect, expanded)
}

unsafe fn context_menu(
    state: character::menu::State,
    theme: crate::config::theme::Choice,
    free: bool,
) -> HMENU {
    let menu = CreatePopupMenu();
    let themes = CreatePopupMenu();
    if menu.is_null() || themes.is_null() {
        for m in [menu, themes] {
            if !m.is_null() {
                DestroyMenu(m);
            }
        }
        return null_mut();
    }
    AppendMenuW(menu, MF_STRING, APP_SETTINGS, wide("设置").as_ptr());
    AppendMenuW(menu, MF_STRING, APP_ASSISTANT, wide("和序仔对话").as_ptr());
    AppendMenuW(
        menu,
        MF_STRING,
        APP_PET_FREE,
        wide(if free { "钻回主岛" } else { "自由活动" }).as_ptr(),
    );
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    for (i, choice) in crate::config::theme::CHOICES.iter().enumerate() {
        AppendMenuW(
            themes,
            MF_STRING,
            FIRST_THEME + i,
            wide(choice.label()).as_ptr(),
        );
    }
    let selected = crate::config::theme::CHOICES
        .iter()
        .position(|&choice| choice == theme)
        .unwrap_or(1);
    CheckMenuRadioItem(
        themes,
        FIRST_THEME as u32,
        LAST_THEME as u32,
        (FIRST_THEME + selected) as u32,
        MF_BYCOMMAND,
    );
    state.append(menu);
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_POPUP, themes as usize, wide("主题切换").as_ptr());
    AppendMenuW(menu, MF_STRING, EXIT, wide("完全退出").as_ptr());
    menu
}
#[cfg(test)]
pub(super) fn load_pixels(data: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(data))
        .read_info()
        .map_err(|e| e.to_string())?;
    let info = reader.info();
    if (info.width, info.height, info.color_type, info.bit_depth)
        != (width, height, png::ColorType::Rgba, png::BitDepth::Eight)
    {
        return Err("序仔的动画图集格式不正确。".into());
    }
    let mut bytes = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut bytes).map_err(|e| e.to_string())?;
    // Windows layered windows take premultiplied BGRA. Convert once for all frames.
    for p in bytes.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        let alpha = p[3] as u16;
        for c in &mut p[..3] {
            *c = ((*c as u16 * alpha + 127) / 255) as u8;
        }
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests;

struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    original: HGDIOBJ,
    bits: *mut u8,
    side: i32,
}

impl Surface {
    unsafe fn new(side: i32) -> Result<Self, String> {
        Self::rectangle(side, side)
    }
    unsafe fn rectangle(side: i32, height: i32) -> Result<Self, String> {
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = side;
        info.bmiHeader.biHeight = -height;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() {
            let e = std::io::Error::last_os_error();
            DeleteDC(dc);
            return Err(e.to_string());
        }
        let original = SelectObject(dc, bitmap);
        Ok(Self {
            dc,
            bitmap,
            original,
            bits: bits.cast(),
            side,
        })
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.original);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

/// 在原始窗口消息中取坐标和时间。不能用稍后处理队列时的现时光标代替每个样本。
unsafe fn post_pointer(owner: HWND, message: u32, cancel: bool) {
    let stamp = GetMessageTime() as u32 as usize;
    PostMessageW(
        owner,
        message,
        (stamp << 1) | usize::from(cancel),
        GetMessagePos() as LPARAM,
    );
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let owner = GetWindow(hwnd, GW_OWNER);
    match msg {
        WM_ERASEBKGND => 1,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as isize,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            BeginPaint(hwnd, &mut ps);
            EndPaint(hwnd, &ps);
            0
        }
        WM_LBUTTONDOWN => {
            PET_PRESSED.with(|pressed| pressed.set(true));
            SetCapture(hwnd);
            if !owner.is_null() {
                post_pointer(owner, PET_POINTER_DOWN, false);
            }
            0
        }
        WM_MOUSEMOVE => {
            if PET_PRESSED.with(|pressed| pressed.get()) && !owner.is_null() {
                post_pointer(owner, PET_POINTER_MOVE, false);
            }
            0
        }
        WM_LBUTTONUP => {
            let pressed = PET_PRESSED.with(|pressed| pressed.replace(false));
            if pressed {
                if GetCapture() == hwnd {
                    ReleaseCapture();
                }
                if !owner.is_null() {
                    post_pointer(owner, PET_POINTER_UP, false);
                }
            }
            0
        }
        WM_CAPTURECHANGED | WM_CANCELMODE => {
            let pressed = PET_PRESSED.with(|pressed| pressed.replace(false));
            if pressed && !owner.is_null() {
                post_pointer(owner, PET_POINTER_UP, true);
            }
            0
        }
        WM_RBUTTONUP | WM_CONTEXTMENU => {
            if !owner.is_null() {
                PostMessageW(owner, MENU, 0, 0);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

pub struct Pet {
    pub hwnd: HWND,
    owner: HWND,
    surface: Surface,
    scene_menu: scene_menu::Menu,
    behavior: crate::pet::behavior::Controller,
    body: character::Worker,
    playback: character::Playback,
    choice: Option<character::Choice>,
    play: passage::PlayState,
    passage: passage::Passage,
    wander_requested: bool,
    tour: Option<wander::Tour>,
    settle: Option<wander::Settle>,
    shown: Option<character::Frame>,
    inset: i32,
    overlay: Option<crate::pet::overlay::Overlay>,
    last_mouse: POINT,
    started: Instant,
    last_tick: f64,
    rest: performance::RestPaint,
    last_move: f32,
    perch_press: f32,
    reaction: reaction::Reaction,
    follow: Follow,
    expression: character::Expression,
    profile: Option<crate::pet::performance::FrameProfile>,
    alarm: Option<alarm::Alarm>,
    system_call: bool,
    letter: Option<String>,
    announcement: Option<crate::notify::notifications::Announcement>,
    free: bool,
    free_pos: Option<POINT>,
    dragging: bool,
    hold: hold::Hold,
    glide: Option<glide::Glide>,
    game: Option<cuju::Game>,
    score_feedback: Option<cuju::Feedback>,
    journey: Option<cuju::Journey>,
    release_samples: glide::Sampler,
    landed: Option<POINT>,
}

impl Drop for Pet {
    fn drop(&mut self) {
        self.scene_menu.dismiss();
        PET_LINK.with(|slot| {
            if slot.get().is_some_and(|link| link.pet == self.hwnd) {
                slot.set(None);
            }
        });
        unsafe {
            if IsWindow(self.hwnd) != 0 {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

impl Pet {
    pub unsafe fn new(owner: HWND) -> Result<Self, String> {
        let class = wide("GongxudaoAnimatedPet");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_HAND),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let preferences = crate::config::settings::snapshot();
        let free = preferences.pet_free;
        let free_pos = preferences.pet_position.map(|position| POINT {
            x: position.x,
            y: position.y,
        });
        let dpi = GetDpiForWindow(owner).max(96) as i32;
        let tucked = !free && !crate::region_debug_enabled();
        let logical = if !tucked { FREE_SIDE } else { TUCK_SIDE };
        let surface = Surface::new((logical * dpi + 48) / 96)?;
        let body = character::Worker::start(surface.side as u32, tucked)?;
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            class.as_ptr(),
            wide("序仔 · 小狐灵").as_ptr(),
            WS_POPUP,
            0,
            0,
            surface.side,
            surface.side,
            owner,
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        PET_LINK.with(|slot| {
            slot.set(Some(PetLink {
                owner,
                pet: hwnd,
                follows_owner: !free,
            }))
        });
        let mut cursor = POINT::default();
        GetCursorPos(&mut cursor);
        let mut pet = Self {
            hwnd,
            owner,
            surface,
            scene_menu: scene_menu::Menu::default(),
            behavior: Default::default(),
            body,
            playback: Default::default(),
            choice: None,
            play: Default::default(),
            passage: passage::Passage::new(!tucked),
            wander_requested: false,
            tour: None,
            settle: None,
            shown: None,
            inset: 0,
            overlay: if crate::region_debug_enabled() {
                Some(crate::pet::overlay::Overlay::new()?)
            } else {
                None
            },
            last_mouse: cursor,
            started: Instant::now(),
            last_tick: 0.0,
            rest: Default::default(),
            last_move: 0.0,
            perch_press: 1.,
            reaction: Default::default(),
            follow: preferences.follow,
            expression: Default::default(),
            profile: crate::pet::performance::FrameProfile::from_env(),
            alarm: None,
            system_call: false,
            letter: None,
            announcement: None,
            free,
            free_pos,
            dragging: false,
            hold: Default::default(),
            glide: None,
            game: None,
            score_feedback: None,
            journey: None,
            release_samples: glide::Sampler::default(),
            landed: None,
        };
        pet.apply_follow(preferences.follow);
        pet.set_playback_speed(preferences.animation_speed);
        pet.tick();
        SetWindowPos(
            owner,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
        Ok(pet)
    }

    pub fn react(&mut self, mood: usize, seconds: f32) {
        if self.mode() == behavior::Mode::Follow {
            self.reaction.show(
                mood,
                seconds,
                self.started.elapsed().as_secs_f32(),
                self.behavior.playback_speed(),
            );
        }
    }

    pub fn set_playback_speed(&mut self, speed: f32) {
        let old = self.behavior.playback_speed();
        self.behavior.set_playback_speed(speed);
        let now = self.started.elapsed().as_secs_f32();
        self.reaction
            .retime(now, old / self.behavior.playback_speed());
    }

    pub fn mode(&self) -> crate::pet::behavior::Mode {
        self.behavior.mode()
    }

    pub fn set_mode(&mut self, mode: crate::pet::behavior::Mode) {
        self.scene_menu.dismiss();
        self.change_mode(mode);
    }

    fn change_mode(&mut self, mode: behavior::Mode) {
        if self.announcing() {
            return;
        }
        self.stop_play();
        self.interrupt_wander();
        if mode != behavior::Mode::Follow {
            self.hold = Default::default();
            self.score_feedback = None;
        }
        if mode != behavior::Mode::Cuju && self.game.take().is_some() {
            if let Some(point) = self.stop_glide() {
                self.landed = Some(point);
            }
        }
        if mode != behavior::Mode::Scene {
            self.choice = None;
        }
        if self.behavior.set_mode(mode) {
            self.reaction = Default::default();
        }
    }
    pub fn show_letter(&mut self, caption: String) {
        if self.announcing() {
            return;
        }
        self.begin_call();
        if let Some(action) = &mut self.announcement {
            action.set_reading_time(caption.chars().count())
        }
        self.letter = Some(caption);
    }
    pub fn letter_caption(&self) -> Option<&str> {
        self.letter.as_deref()
    }
    pub(crate) fn sampled_pointer(&self) -> (i32, i32) {
        (self.last_mouse.x, self.last_mouse.y)
    }
    pub fn dismiss_menu(&mut self) {
        self.scene_menu.dismiss();
    }
    pub fn announce(&mut self) {
        if self.ringing() {
            return;
        }
        if self.letter.take().is_some() {
            self.announcement = None
        }
        self.begin_call();
    }
    fn begin_call(&mut self) {
        self.scene_menu.dismiss();
        if self.announcement.is_some() {
            return;
        }
        // 接管时保留实际落脚点，丢弃手动选择和随机目的地。只收好手里的物件，不恢复旧节目。
        self.change_mode(behavior::Mode::Notification);
        self.announcement = Some(crate::notify::notifications::Announcement::new(
            self.behavior.playback_speed(),
        ));
    }
    pub fn announcing(&self) -> bool {
        self.announcement.is_some() || self.alarm.is_some()
    }
    pub fn shouting(&self) -> bool {
        self.showing_alarm()
            || self
                .announcement
                .as_ref()
                .is_some_and(|action| action.shouting())
    }

    pub fn is_free(&self) -> bool {
        self.free
    }

    pub fn performing(&self) -> bool {
        self.play.rolling()
            || self.choice.is_some()
            || self.tour.is_some()
            || self.playback.performing()
    }

    /// Explicit docking ends an action. Cancelling a drag keeps the user's selection.
    pub fn finish_for_dock(&mut self) {
        if self.game.is_some() || self.performing() {
            self.set_mode(behavior::Mode::Follow);
        }
    }

    /// 只按屏幕上已经交付的角色帧开合门帘，不能用提前切换的模式猜测进度。
    pub fn curtain_opening(&self) -> Option<f32> {
        self.shown.map(passage::curtain_opening)
    }

    /// Exclude the transparent extra space reserved for motion and props.
    pub unsafe fn contact_rect(&self) -> RECT {
        let mut r = RECT::default();
        GetWindowRect(self.hwnd, &mut r);
        r.left += self.inset;
        r.top += self.inset;
        r.right -= self.inset;
        r.bottom -= self.inset;
        r
    }

    pub fn mode_status(&self) -> String {
        if self.letter.is_some() {
            "当前模式：消息通知 · 序仔来信".into()
        } else if self.ringing() && self.announcement.is_none() {
            "当前模式：消息通知 · 番茄到点提醒".into()
        } else if self.announcing() {
            "当前模式：消息通知 · 举喇叭喊话".into()
        } else if let Some(game) = &self.game {
            format!("当前模式：桌面蹴鞠 · {}", game.status())
        } else if let Some(tour) = &self.tour {
            if let Some(c) = tour.target().1 {
                format!(
                    "当前模式：情景演绎 · 自动 · {} · {} · {}",
                    c.group, c.title, c.name
                )
            } else {
                "当前模式：情景演绎 · 自由溜达".into()
            }
        } else if let Some(c) = self.choice {
            format!(
                "当前模式：情景演绎 · {} · {} · {}",
                c.group, c.title, c.name
            )
        } else {
            "当前模式：跟随鼠标".into()
        }
    }

    fn menu_state(&self) -> character::menu::State {
        character::menu::State {
            mode: self.mode(),
            current: self.choice.or_else(|| self.tour.as_ref()?.target().1),
            follow: self.follow,
            cuju_auto: crate::config::settings::snapshot().cuju_auto,
        }
    }
    pub fn preference(&self, id: usize) -> Option<Follow> {
        character::menu::preference(self.follow, id)
    }
    pub fn apply_follow(&mut self, prefs: Follow) {
        if self.follow.face != prefs.face {
            self.reaction = Default::default();
        }
        self.follow = prefs;
        self.behavior.set_motions(prefs.motions);
    }
    pub unsafe fn choose_action(
        &mut self,
        owner: HWND,
        button: HWND,
        mode: behavior::Mode,
    ) -> usize {
        self.scene_menu.dismiss();
        character::menu::choose(owner, button, mode, self.menu_state())
    }

    pub fn free_position(&self) -> Option<POINT> {
        self.free_pos
    }

    pub fn temporary_position(&self) -> Option<POINT> {
        self.passage.source.filter(|_| !self.passage.perched())
    }

    pub fn set_free_position(&mut self, position: Option<POINT>) {
        self.free_pos = position;
    }

    pub fn set_dragging(&mut self, dragging: bool) {
        if dragging {
            self.stop_play();
            self.hold = Default::default();
            self.scene_menu.dismiss();
            self.interrupt_wander();
            self.settle = None;
        }
        self.dragging = dragging;
    }

    pub fn cancel_temporary_pull(&mut self) {
        if self.announcing() || self.choice.is_some() {
            self.passage.source = None;
        }
    }

    pub fn clear_drag_samples(&mut self) {
        self.release_samples.clear();
    }

    pub fn record_drag_sample(&mut self, pointer: POINT, elapsed: f32) {
        self.release_samples.record(elapsed, pointer.x, pointer.y);
    }

    /// 松手前采样窗内的拖动切线速度（逻辑像素／秒）。
    pub fn release_velocity(&self, pointer: POINT, now: f32) -> (f32, f32) {
        let scale = unsafe { GetDpiForWindow(self.owner).max(96) } as f32 / 96.0;
        self.release_samples
            .velocity(now, pointer.x, pointer.y, scale)
    }

    /// 自由态松手后开始惯性滑行；速度不足、不在自由态或仍在拖动时不启动。
    pub fn start_glide(&mut self, velocity: (f32, f32)) -> bool {
        self.glide = None;
        if !self.free || self.dragging {
            return false;
        }
        let Some(position) = self.free_pos else {
            return false;
        };
        let scale = unsafe { GetDpiForWindow(self.owner).max(96) } as f32 / 96.0;
        let prefs = crate::config::settings::snapshot();
        let tuning = glide::Tuning::from_settings(&prefs);
        self.glide = glide::Glide::launch(position, velocity, scale, tuning);
        self.release_cuju();
        self.glide.is_some()
    }

    /// 立即结束滑行并停在当前位置；返回停下时的位置（原本未在滑行时为 None）。
    pub fn stop_glide(&mut self) -> Option<POINT> {
        let glide = self.glide.take()?;
        let position = glide.position();
        self.free_pos = Some(position);
        Some(position)
    }

    /// 取出本帧停稳的位置，供主岛保存最终停留位置。
    pub fn take_landed(&mut self) -> Option<POINT> {
        self.landed.take()
    }

    pub unsafe fn set_free(&mut self, free: bool) {
        self.stop_play();
        self.play = passage::PlayState::Idle;
        self.hold = Default::default();
        self.scene_menu.dismiss();
        self.interrupt_wander();
        self.stop_glide();
        if self.free && !free {
            self.passage.source = self.free_pos;
        } else if free {
            self.cancel_roll();
            self.passage.source = None;
        }
        self.free = free;
        self.follow_owner(!free);
    }

    fn follow_owner(&self, connected: bool) {
        PET_LINK.with(|slot| {
            if let Some(mut link) = slot.get() {
                link.follows_owner = connected;
                slot.set(Some(link));
            }
        });
    }

    pub fn pat(&mut self) {
        self.scene_menu.dismiss();
        self.interrupt_wander();
        if self.mode() != behavior::Mode::Follow {
            return;
        }
        let now = self.started.elapsed().as_secs_f32();
        self.reaction.pat(now, self.behavior.playback_speed());
        // Rapid taps still change the expression. Let the current dip finish before reloading it.
        if !self.free && self.perch_press >= 0.76 {
            self.perch_press = 0.;
        }
    }

    pub unsafe fn menu(&mut self) {
        self.scene_menu.dismiss();
        let menu = context_menu(
            self.menu_state(),
            crate::config::settings::snapshot().theme,
            self.free,
        );
        if menu.is_null() {
            return;
        }
        let mut point = POINT::default();
        GetCursorPos(&mut point);
        SetForegroundWindow(self.owner);
        TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON,
            point.x,
            point.y,
            0,
            self.owner,
            null(),
        );
        DestroyMenu(menu);
    }

    pub fn command(&mut self, id: usize) {
        if self.announcing() {
            return;
        }
        match id {
            PET_FOLLOW => self.set_mode(behavior::Mode::Follow),
            PET_CALL => self.announce(),
            PET_CUJU if self.game.is_some() => self.cancel_cuju(),
            PET_CUJU => unsafe { self.aim_cuju(true) },
            PET_CLIP_FIRST..=PET_CLIP_LAST => {
                if let Some(&choice) = character::choices()
                    .get(id - PET_CLIP_FIRST)
                    .filter(|c| c.is_scene())
                {
                    self.choice = Some(choice);
                    self.set_mode(behavior::Mode::Scene);
                }
            }
            _ => {}
        }
    }

    pub unsafe fn tick(&mut self) {
        let mut cursor = POINT::default();
        let sample = (GetCursorPos(&mut cursor) != 0).then_some(cursor);
        self.tick_with_cursor(sample);
    }

    unsafe fn tick_with_cursor(&mut self, sample: Option<POINT>) {
        // 飘分寿命独立于球门和回岛动作，失去鼠标采样时也要按时释放。
        if self.score_feedback.as_mut().is_some_and(|fx| !fx.update()) {
            self.score_feedback = None;
        }
        let measured = self.profile.as_ref().map(|_| Instant::now());
        let cursor = sample.unwrap_or(self.last_mouse);
        let cursor_ok = sample.is_some();
        if !cursor_ok {
            self.scene_menu.dismiss();
        }
        if !cursor_ok
            && !self.dragging
            && !self.passage.approaching()
            && self.mode() == behavior::Mode::Follow
            && self.window_settled()
        {
            self.last_move = self.started.elapsed().as_secs_f32();
            return;
        }
        // 先用双精度计算帧间隔。运行数天后，单精度的累计秒数已不能区分相邻的动画帧。
        let elapsed = self.started.elapsed().as_secs_f64();
        let now = elapsed as f32;
        let dt = (elapsed - self.last_tick).clamp(0.001, 0.10) as f32;
        self.last_tick = elapsed;
        self.tick_cuju(dt);
        let dpi = GetDpiForWindow(self.owner).max(96);
        let debug = crate::region_debug_enabled();
        let calling = self.announcing();
        let dist =
            ((cursor.x - self.last_mouse.x) as f32).hypot((cursor.y - self.last_mouse.y) as f32);
        if dist > 0.
            || !cursor_ok
            || debug
            || IsWindowVisible(self.owner) == 0
            || self.dragging
            || self.glide.is_some()
            || PET_PRESSED.with(Cell::get)
        {
            self.interrupt_wander();
        }
        let full_side = scale(FREE_SIDE, dpi);
        let dock_side = scale(TUCK_SIDE, dpi);
        let mut owner_rect = RECT::default();
        GetWindowRect(self.owner, &mut owner_rect);
        let body = crate::shell::silhouette::body_rect(owner_rect, dpi);
        let work = monitor_work(MonitorFromRect(&body, MONITOR_DEFAULTTONEAREST));
        let dock = POINT {
            x: body.left + scale(TUCK_X, dpi),
            y: body.top + scale(TUCK_Y, dpi),
        };
        if self.travelling_below(dock, dpi) {
            self.last_mouse = cursor;
            self.journey = None;
            return;
        }
        let side = full_side;
        let rolling = if self.play.rolling() {
            self.play_frame(dt)
        } else if self.free {
            self.reach_frame(dt, dock, body, dpi)
        } else {
            self.home_frame(dt, dock, dpi, work)
        };
        let goal = if debug {
            let side_f = side as f32;
            POINT {
                x: GetSystemMetrics(SM_CXSCREEN) / 2 - (side_f * 0.46).round() as i32,
                y: GetSystemMetrics(SM_CYSCREEN) / 2 - (side_f * 0.44).round() as i32,
            }
        } else if let Some(tour) = &self.tour {
            tour.position
        } else if self.free {
            let candidate = self
                .free_pos
                .unwrap_or_else(|| default_free_position(body, side, work));
            if self.dragging {
                candidate
            } else if let Some(mut glide) = self.glide.take() {
                let current = glide.position();
                let near = monitor_work(MonitorFromRect(
                    &rect_of(current, side),
                    MONITOR_DEFAULTTONEAREST,
                ));
                let prefs = crate::config::settings::snapshot();
                let tuning = glide::Tuning::from_settings(&prefs);
                let factor = dpi as f32 / 96.;
                let moving = self.advance_glide(&mut glide, dt, factor, side, near, tuning);
                let position = glide.position();
                self.free_pos = Some(position);
                if moving {
                    self.glide = Some(glide);
                } else if !self.goal_pending() {
                    self.landed = Some(position);
                }
                position
            } else {
                let pet_rect = rect_of(candidate, side);
                let near = monitor_work(MonitorFromRect(&pet_rect, MONITOR_DEFAULTTONEAREST));
                let clamped = clamp_free_position(candidate, side, near);
                self.free_pos = Some(clamped);
                clamped
            }
        } else if let Some(origin) = self.passage.source {
            origin
        } else {
            // All temporary actions share one landing, including a change of activity mid-show.
            let pad = character::Frame::stage_margin(side as u32) as i32;
            let stage = announcement_position(body, side + pad * 2, work);
            POINT {
                x: stage.x + pad,
                y: stage.y + pad,
            }
        };
        let start_tour = std::mem::take(&mut self.wander_requested) && self.can_wander();
        let stage = if self.tour.is_some() || start_tour {
            let near = monitor_work(MonitorFromRect(
                &rect_of(goal, full_side),
                MONITOR_DEFAULTTONEAREST,
            ));
            Some(wander::Stage {
                work: near,
                body,
                core: full_side,
            })
        } else {
            None
        };
        if start_tour {
            self.tour = Some(wander::Tour::new(goal, stage.unwrap()));
            self.reaction = Default::default();
            self.behavior.set_mode(behavior::Mode::Scene);
        }
        let outside = debug
            || self.free
            || calling
            || self.choice.is_some()
            || self.tour.is_some()
            || self.passage.finishing_pull();
        let side = if self.passage.perched() {
            dock_side
        } else {
            full_side
        };
        let pos = if self.passage.perched() { dock } else { goal };
        let gx = (cursor.x - pos.x) as f32 - side as f32 * 0.46;
        let gy = (cursor.y - pos.y) as f32 - side as f32 * 0.44;
        let following = self.mode() == behavior::Mode::Follow
            && self.settle.is_none()
            && !self.playback.performing();
        if dist > 0. {
            self.last_move = now;
            if following
                && !self.dragging
                && self.glide.is_none()
                && !PET_PRESSED.with(Cell::get)
                && (self.passage.perched() || self.passage.out())
            {
                let width = side as f32;
                self.reaction.pointer(
                    now,
                    dt,
                    self.behavior.playback_speed(),
                    (gx / width, gy / width),
                    (
                        (cursor.x - self.last_mouse.x) as f32 / width,
                        (cursor.y - self.last_mouse.y) as f32 / width,
                    ),
                );
            }
        }
        self.last_mouse = cursor;
        let mood = if following {
            self.reaction
                .face(now, self.follow.face, now - self.last_move)
        } else if self.shouting() {
            4
        } else {
            0
        };
        let pose = self
            .behavior
            .update(gx / side as f32, gy / side as f32, dt, mood);
        if let Some(overlay) = &mut self.overlay {
            let (zone, direction) = self.behavior.debug_region();
            overlay.update(
                pos.x + (side as f32 * 0.46).round() as i32,
                pos.y + (side as f32 * 0.44).round() as i32,
                side,
                zone,
                direction,
            );
        }
        let speed = self.behavior.playback_speed();
        let centering = self.hold.active() || self.play.rolling() || self.passage.approaching();
        let (region, choice) = if calling || centering {
            (0, None)
        } else if let Some(tour) = &self.tour {
            tour.target()
        } else {
            (self.behavior.region(), self.choice)
        };
        let mut frame = if let Some(rolling) = rolling {
            rolling
        } else if let Some(step) = wander::Settle::advance(&mut self.settle, dt * speed) {
            step
        } else {
            // 新消息接管时立刻收好情景道具，不等剩余动作播完。保留原有转身与落脚路线。
            let rate = if self.passage.approaching() {
                speed * 6.
            } else if centering || calling && self.playback.performing() {
                speed * 2.4
            } else {
                speed
            };
            let mut frame = self.passage.advance(
                &mut self.playback,
                dt * rate,
                passage::Intent {
                    outside,
                    region,
                    choice,
                    peek: !calling && !centering && self.tour.is_none() && self.behavior.peeking(),
                    dragging: self.dragging,
                    offset: passage::offset(dock, goal, dpi),
                },
            );
            if !calling && self.passage.out() && !frame.crossing() {
                if let (Some(tour), Some(stage)) = (&mut self.tour, stage) {
                    tour.advance(&mut frame, &mut self.playback, dt * speed, stage);
                } else if self
                    .choice
                    .is_some_and(|clip| self.playback.finish_scene(&mut frame, clip))
                {
                    // The user may already be browsing the next scene.
                    self.scene_menu.finished();
                    self.finish_selected_scene();
                }
            }
            frame
        };
        let notice_done = self.advance_notice(&mut frame, dt, speed);
        let tucked = self.passage.perched() && !frame.crossing();
        if tucked {
            self.perch_press = (self.perch_press + dt * speed).min(1.);
        } else {
            self.perch_press = 1.;
        }
        if frame.home.is_none() {
            frame.attention(pose, None, tucked, self.perch_press);
        }
        if frame.clip == "timerAlarm" {
            frame.live[0] = self.alarm_lift();
        }
        let prefs = (following && frame.mode == 0 && !frame.crossing() && frame.clip != "walkTo")
            .then_some(self.follow);
        self.expression.apply(&mut frame, dt * speed, prefs, mood);
        if let Some(game) = self.game.as_ref().and_then(cuju::Game::frame) {
            frame = game;
        }
        let core = if frame.tucked { dock_side } else { full_side } as u32;
        if self.hold.active() {
            let bounds = if frame.tucked {
                work
            } else {
                monitor_work(MonitorFromRect(
                    &rect_of(goal, full_side),
                    MONITOR_DEFAULTTONEAREST,
                ))
            };
            self.apply_hold(&mut frame, dt, core, bounds);
        }
        let quiet = following
            && !calling
            && !debug
            && !self.dragging
            && self.glide.is_none()
            && self.game.is_none()
            && !self.hold.active()
            && !PET_PRESSED.with(Cell::get)
            && now - self.last_move > 1.25
            && self.window_settled();
        let requested = self.rest.required(frame, core, elapsed, quiet);
        let sample_ready = if requested {
            self.body.submit(frame, core)
        } else {
            self.body.receive(frame, core)
        };
        let ready = match sample_ready {
            // 打断时丢掉尚未显示的回程帧或放大帧。缩放、位置和像素随同一帧交付。
            Ok(ready) => ready.filter(|image| {
                (image.frame.home.is_none()
                    || (frame.home.is_some()
                        && (frame.clip == "playRoll") == (image.frame.clip == "playRoll")))
                    && self.correct_pull_frame(frame, image.frame)
                    && (self.hold.active() || image.frame.zoom == [1.; 2])
            }),
            Err(error) => {
                eprintln!("{error}");
                self.announcement = None;
                self.letter = None;
                self.system_call = false;
                self.alarm = None;
                self.expression = Default::default();
                self.playback = character::Playback::default();
                self.set_mode(behavior::Mode::Follow);
                return;
            }
        };
        let fresh = ready.is_some();
        if let Some(image) = ready {
            let size = image.frame.surface_side(image.core);
            if size as i32 != self.surface.side {
                match Surface::new(size as i32) {
                    Ok(surface) => self.surface = surface,
                    Err(_) => return,
                }
            }
            let len = size as usize * size as usize * 4;
            std::slice::from_raw_parts_mut(self.surface.bits, len).copy_from_slice(&image.pixels);
            self.shown = Some(image.frame);
            self.inset = image.frame.inset(image.core) as i32;
        }
        if notice_done {
            self.letter = None;
            self.announcement = None;
            self.system_call = false;
            if !self.ringing() {
                self.alarm = None;
                self.behavior.set_mode(behavior::Mode::Follow);
                self.last_move = now;
            }
        }
        let Some(shown) = self.shown else { return };
        // 爬窗和行走的旧帧还可能在绘制队列里。松手后立即按实际滚动位置放置现有图像。
        let at_door = self.free && shown.clip == "pullHome" && self.passage.approaching();
        let flying = frame.clip == "cuju"
            || self.glide.is_some()
            || (self.dragging && shown.home.is_some() && !at_door);
        let mut dst = if at_door {
            passage::reach::origin(goal, dock, dpi, shown.progress)
        } else if flying {
            let offset = (full_side - (self.surface.side - 2 * self.inset)) / 2;
            POINT {
                x: goal.x + offset,
                y: goal.y + offset,
            }
        } else if let Some(stride) = shown.stride.filter(|_| !self.dragging) {
            let [x, y] = stride.origin;
            POINT { x, y }
        } else {
            passage::position(shown, dock, goal, dpi, work)
        };
        if self.inset > 0 && !self.dragging && !flying && !debug {
            let monitor = monitor_work(MonitorFromRect(
                &rect_of(dst, full_side),
                MONITOR_DEFAULTTONEAREST,
            ));
            dst = passage::protect_edges(shown, dst, full_side, monitor);
        }
        dst.x -= self.inset;
        dst.y -= self.inset;
        if shown.zoom != [1.; 2] && !flying {
            let base = if shown.tucked { dock_side } else { full_side };
            let near = if shown.tucked {
                work
            } else {
                monitor_work(MonitorFromRect(
                    &rect_of(dst, base),
                    MONITOR_DEFAULTTONEAREST,
                ))
            };
            dst = hold::place(dst, shown, base, self.surface.side, near);
        }
        if let Some(game) = &mut self.game {
            game.place(&mut dst, &self.surface, shown);
        }
        self.roll_marks(dt, shown, dst, fresh);
        let side = self.surface.side;
        let layer_size = SIZE { cx: side, cy: side };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let reused = !fresh
            && quiet
            && IsWindowVisible(self.hwnd) != 0
            && IsWindowVisible(self.owner) != 0
            && {
                let mut r = RECT::default();
                GetWindowRect(self.hwnd, &mut r) != 0
                    && r.left == dst.x
                    && r.top == dst.y
                    && r.right - r.left == side
                    && r.bottom - r.top == side
            };
        if reused
            || UpdateLayeredWindow(
                self.hwnd,
                null_mut(),
                &dst,
                &layer_size,
                self.surface.dc,
                &src,
                0,
                &blend,
                ULW_ALPHA,
            ) != 0
        {
            self.play_presented();
            if IsWindowVisible(self.owner) != 0 {
                if IsWindowVisible(self.hwnd) == 0 {
                    ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                    SetWindowPos(
                        self.hwnd,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
            } else if IsWindowVisible(self.hwnd) != 0 {
                ShowWindow(self.hwnd, SW_HIDE);
            }
        }
        self.update_scene_menu(
            sample,
            dst,
            now,
            dpi,
            |p| WindowFromPoint(p),
            |key| GetAsyncKeyState(key as i32) < 0,
        );
        if let (Some(profile), Some(started)) = (&mut self.profile, measured) {
            profile.record(started, fresh);
        }
    }
}
