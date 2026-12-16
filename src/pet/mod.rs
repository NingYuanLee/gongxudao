//! 序仔分层窗口：独立顶层透明窗口的渲染循环、表达式菜单、拖拽状态与姿态合成。
//! 钻入时只绘制头部缩进主岛胶囊的所选插槽；自由活动时按 72 DIP 完整绘制。
pub(crate) mod animation;
pub(crate) mod atlas;
pub(crate) mod behavior;
pub(crate) mod overlay;
pub(crate) mod performance;
pub(crate) mod posture;

use crate::commands::{
    APP_ASSISTANT, APP_PET_FREE, APP_SETTINGS, EXIT, FIRST_THEME, LAST_THEME, MENU,
    PET_POINTER_DOWN, PET_POINTER_MOVE, PET_POINTER_UP,
};
use crate::wide;
use std::{
    cell::Cell,
    io::Cursor,
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub const AUTOMATIC: usize = 102;
pub const FIRST_MOOD: usize = 110;
pub const LAST_MOOD: usize = FIRST_MOOD + LABELS.len() - 1;
const LABELS: [&str; 8] = [
    "平静",
    "喜 · 欣喜",
    "怒 · 生气",
    "哀 · 低落",
    "乐 · 欢跳",
    "惊 · 吃惊",
    "恐 · 害怕",
    "悲 · 哭泣",
];
/// 钻入状态方形头部窗口的位置与边长（逻辑像素）；可见头部收在 32 DIP 胶囊内，
/// 窗口上下各 6 DIP 为透明余量。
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
/// 自由活动时完整身形的窗口边长与钻回主岛的外扩吸附范围（逻辑像素）。
pub(crate) const FREE_SIDE: i32 = 72;
pub(crate) const TUCK_BACK_MARGIN: i32 = 12;

#[derive(Clone, Copy)]
struct PetLink {
    owner: HWND,
    pet: HWND,
    follows_owner: bool,
}
thread_local! {
    static PET_LINK: Cell<Option<PetLink>> = const { Cell::new(None) };
    static PET_PRESSED: Cell<bool> = const { Cell::new(false) };
    static TUCK_OFFSET_X: Cell<i32> = const { Cell::new(TUCK_X) };
}

/// 主岛布局算出的钻入头部横向位置（逻辑像素，相对主岛主体左缘）。
pub(crate) fn set_tuck_x(x: i32) {
    TUCK_OFFSET_X.with(|offset| offset.set(x));
}

/// 主岛隐藏（截图或最小化）时同步隐藏序仔分层窗口。
pub unsafe fn hide_for_owner(owner: HWND) {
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

/// 自由活动窗口与主岛主体（外扩吸附范围）相交时钻回主岛。
pub fn tuck_back(pet_rect: RECT, island_body: RECT, margin: i32) -> bool {
    let expanded = RECT {
        left: island_body.left - margin,
        top: island_body.top - margin,
        right: island_body.right + margin,
        bottom: island_body.bottom + margin,
    };
    overlaps(pet_rect, expanded)
}

unsafe fn context_menu(
    manual: Option<usize>,
    theme: crate::config::theme::Choice,
    free: bool,
) -> HMENU {
    let menu = CreatePopupMenu();
    let moods = CreatePopupMenu();
    let themes = CreatePopupMenu();
    if menu.is_null() || moods.is_null() || themes.is_null() {
        for m in [menu, moods, themes] {
            if !m.is_null() {
                DestroyMenu(m);
            }
        }
        return null_mut();
    }
    AppendMenuW(menu, MF_STRING, APP_SETTINGS, wide("设置").as_ptr());
    AppendMenuW(menu, MF_STRING, APP_ASSISTANT, wide("屏幕助手").as_ptr());
    AppendMenuW(
        menu,
        MF_STRING,
        APP_PET_FREE,
        wide(if free { "钻回主岛" } else { "自由活动" }).as_ptr(),
    );
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(moods, MF_STRING, AUTOMATIC, wide("自动表情").as_ptr());
    for (i, label) in LABELS.iter().enumerate() {
        AppendMenuW(moods, MF_STRING, FIRST_MOOD + i, wide(label).as_ptr());
    }
    CheckMenuRadioItem(
        moods,
        AUTOMATIC as u32,
        LAST_MOOD as u32,
        manual.map_or(AUTOMATIC, |i| FIRST_MOOD + i) as u32,
        MF_BYCOMMAND,
    );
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
    AppendMenuW(menu, MF_POPUP, moods as usize, wide("表情").as_ptr());
    AppendMenuW(menu, MF_POPUP, themes as usize, wide("主题切换").as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, EXIT, wide("完全退出").as_ptr());
    menu
}
pub(super) fn load_pixels(data: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    let mut reader = png::Decoder::new(Cursor::new(data))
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
mod placement_tests {
    use super::*;

    fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
        RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        }
    }

    #[test]
    fn free_position_is_clamped_to_work_area_including_negative_monitors() {
        let work = rect(-1920, 0, 1920, 1040);
        let pos = clamp_free_position(POINT { x: -2200, y: 980 }, 144, work);
        assert_eq!((pos.x, pos.y), (-1920, 896));
        let tiny = rect(0, 0, 40, 40);
        let clamped = clamp_free_position(POINT { x: 20, y: -5 }, 144, tiny);
        assert_eq!((clamped.x, clamped.y), (0, 0));
    }

    #[test]
    fn default_free_position_prefers_the_right_side_and_falls_back_left() {
        let work = rect(0, 0, 1920, 1040);
        let body = rect(700, 12, 500, 32);
        let right = default_free_position(body, 144, work);
        assert_eq!(right.x, body.right + 12);
        assert!(right.y >= work.top && right.y + 144 <= work.bottom);
        let edge_body = rect(1500, 12, 400, 32);
        let left = default_free_position(edge_body, 144, work);
        assert!(left.x < edge_body.left);
        assert!(left.x >= work.left);
    }

    #[test]
    fn announcement_head_fits_beside_island_on_all_edges() {
        let work = rect(0, 0, 1920, 1040);
        let side = 144;
        for body in [
            rect(800, 0, 320, 32),
            rect(800, 1008, 320, 32),
            rect(0, 500, 320, 32),
            rect(1600, 500, 320, 32),
        ] {
            let pos = announcement_position(body, side, work);
            let pet = rect_of(pos, side);
            assert!(
                pet.left >= work.left
                    && pet.top >= work.top
                    && pet.right <= work.right
                    && pet.bottom <= work.bottom,
                "({}, {})",
                pos.x,
                pos.y
            );
            assert!(!overlaps(pet, body));
        }
    }

    #[test]
    fn tuck_back_requires_overlap_with_the_expanded_island_body() {
        let body = rect(800, 12, 320, 32);
        let margin = 12;
        assert!(tuck_back(rect(1110, 20, 144, 144), body, margin));
        assert!(tuck_back(rect(1131, 0, 144, 144), body, margin));
        assert!(!tuck_back(rect(1132, 0, 144, 144), body, margin));
        assert!(!tuck_back(rect(500, 200, 144, 144), body, margin));
    }

    #[test]
    fn negative_dpi_offsets_round_symmetrically() {
        for dpi in [96, 120, 144, 168, 192, 216, 240, 288] {
            for n in [1, 2, 4, 12, 16] {
                assert_eq!(scale(-n, dpi), -scale(n, dpi), "{dpi} DPI, -{n}");
            }
        }
        assert_eq!(scale(-4, 144), -6);
        assert_eq!(scale(-4, 216), -9);
    }
}

#[test]
fn context_submenus_keep_commands_and_exclusive_selection() {
    unsafe {
        for free in [false, true] {
            for manual in std::iter::once(None).chain((0..LABELS.len()).map(Some)) {
                for (selected, theme) in crate::config::theme::CHOICES.into_iter().enumerate() {
                    let menu = context_menu(manual, theme, free);
                    assert!(!menu.is_null());
                    assert_eq!(GetMenuItemCount(menu), 8);
                    assert_eq!(GetMenuItemID(menu, 0), APP_SETTINGS as u32);
                    assert_eq!(GetMenuItemID(menu, 1), APP_ASSISTANT as u32);
                    assert_eq!(GetMenuItemID(menu, 2), APP_PET_FREE as u32);
                    assert_eq!(GetMenuItemID(menu, 7), EXIT as u32);
                    let mut text = [0u16; 32];
                    let len = GetMenuStringW(
                        menu,
                        2,
                        text.as_mut_ptr(),
                        text.len() as i32,
                        MF_BYPOSITION,
                    );
                    let label = String::from_utf16_lossy(&text[..len as usize]);
                    assert_eq!(label, if free { "钻回主岛" } else { "自由活动" });
                    let moods = GetSubMenu(menu, 4);
                    let themes = GetSubMenu(menu, 5);
                    assert_eq!(GetMenuItemCount(moods), 1 + LABELS.len() as i32);
                    assert_eq!(GetMenuItemCount(themes), 3);
                    assert_eq!(GetMenuItemID(moods, 0), AUTOMATIC as u32);
                    assert_eq!(
                        GetMenuState(moods, AUTOMATIC as u32, MF_BYCOMMAND) & MF_CHECKED != 0,
                        manual.is_none()
                    );
                    for i in 0..LABELS.len() {
                        assert_eq!(GetMenuItemID(moods, i as i32 + 1), (FIRST_MOOD + i) as u32);
                        assert_eq!(
                            GetMenuState(moods, (FIRST_MOOD + i) as u32, MF_BYCOMMAND) & MF_CHECKED
                                != 0,
                            manual == Some(i)
                        );
                    }
                    for i in 0..crate::config::theme::CHOICES.len() {
                        assert_eq!(GetMenuItemID(themes, i as i32), (FIRST_THEME + i) as u32);
                        assert_eq!(
                            GetMenuState(themes, (FIRST_THEME + i) as u32, MF_BYCOMMAND)
                                & MF_CHECKED
                                != 0,
                            i == selected
                        );
                    }
                    DestroyMenu(menu);
                    assert_eq!(IsMenu(moods), 0);
                    assert_eq!(IsMenu(themes), 0);
                }
            }
        }
    }
}

struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    original: HGDIOBJ,
    bits: *mut u8,
    side: i32,
}

impl Surface {
    unsafe fn new(side: i32) -> Result<Self, String> {
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = side;
        info.bmiHeader.biHeight = -side;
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

unsafe fn cursor_lparam() -> LPARAM {
    let mut point = POINT::default();
    GetCursorPos(&mut point);
    (((point.x as u16) as u32) | (((point.y as u16) as u32) << 16)) as isize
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
                PostMessageW(owner, PET_POINTER_DOWN, 0, cursor_lparam());
            }
            0
        }
        WM_MOUSEMOVE => {
            if PET_PRESSED.with(|pressed| pressed.get()) && !owner.is_null() {
                PostMessageW(owner, PET_POINTER_MOVE, 0, cursor_lparam());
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
                    PostMessageW(owner, PET_POINTER_UP, 0, cursor_lparam());
                }
            }
            0
        }
        WM_CAPTURECHANGED | WM_CANCELMODE => {
            let pressed = PET_PRESSED.with(|pressed| pressed.replace(false));
            if pressed && !owner.is_null() {
                PostMessageW(owner, PET_POINTER_UP, 1, cursor_lparam());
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
    behavior: crate::pet::behavior::Controller,
    body: crate::pet::posture::BodyArt,
    overlay: Option<crate::pet::overlay::Overlay>,
    last_mouse: POINT,
    started: Instant,
    last_tick: f32,
    last_move: f32,
    last_pat: Option<f32>,
    reaction: (usize, f32),
    manual: Option<usize>,
    profile: Option<crate::pet::performance::FrameProfile>,
    announcement: Option<(
        crate::notify::notifications::Announcement,
        crate::pet::behavior::Mode,
    )>,
    free: bool,
    free_pos: Option<POINT>,
    dragging: bool,
}

impl Drop for Pet {
    fn drop(&mut self) {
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
        let body = crate::pet::posture::BodyArt::load()?;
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
        let logical = if free { FREE_SIDE } else { TUCK_SIDE };
        let surface = Surface::new((logical * dpi + 48) / 96)?;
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
            behavior: Default::default(),
            body,
            overlay: if crate::region_debug_enabled() {
                Some(crate::pet::overlay::Overlay::new()?)
            } else {
                None
            },
            last_mouse: cursor,
            started: Instant::now(),
            last_tick: 0.0,
            last_move: 0.0,
            last_pat: None,
            reaction: (0, 0.0),
            manual: None,
            profile: crate::pet::performance::FrameProfile::from_env(),
            announcement: None,
            free,
            free_pos,
            dragging: false,
        };
        pet.set_playback_speed(crate::config::settings::snapshot().animation_speed);
        pet.layout(false);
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
        self.reaction = (
            mood,
            self.started.elapsed().as_secs_f32() + seconds / self.behavior.playback_speed(),
        );
    }

    pub fn set_playback_speed(&mut self, speed: f32) {
        let old = self.behavior.playback_speed();
        self.behavior.set_playback_speed(speed);
        let now = self.started.elapsed().as_secs_f32();
        if self.reaction.1 > now {
            self.reaction.1 = now + (self.reaction.1 - now) * old / self.behavior.playback_speed();
        }
    }

    pub fn mode(&self) -> crate::pet::behavior::Mode {
        self.behavior.mode()
    }

    pub fn set_mode(&mut self, mode: crate::pet::behavior::Mode) {
        if let Some((action, restore)) = &mut self.announcement {
            action.cancel();
            *restore = mode;
            return;
        }
        if self.behavior.set_mode(mode) {
            self.last_move = self.started.elapsed().as_secs_f32();
        }
    }
    pub fn announce(&mut self) {
        if self.announcement.is_some() {
            return;
        }
        let restore = self.mode();
        self.behavior.face_front_for_notification();
        self.announcement = Some((
            crate::notify::notifications::Announcement::new(self.behavior.playback_speed()),
            restore,
        ));
    }
    pub fn shouting(&self) -> bool {
        self.announcement
            .as_ref()
            .is_some_and(|(action, _)| action.shouting())
    }

    pub fn is_free(&self) -> bool {
        self.free
    }

    pub fn free_position(&self) -> Option<POINT> {
        self.free_pos
    }

    pub fn set_free_position(&mut self, position: Option<POINT>) {
        self.free_pos = position;
    }

    pub fn set_dragging(&mut self, dragging: bool) {
        self.dragging = dragging;
    }

    pub unsafe fn set_free(&mut self, free: bool) {
        self.free = free;
        PET_LINK.with(|slot| {
            if let Some(mut link) = slot.get() {
                link.follows_owner = !free;
                slot.set(Some(link));
            }
        });
    }

    pub fn pat(&mut self) {
        let now = self.started.elapsed().as_secs_f32();
        let playful_scowl = self.last_pat.is_some_and(|last| now - last < 0.65);
        self.last_pat = Some(now);
        self.react(if playful_scowl { 2 } else { 1 }, 2.0);
    }

    pub unsafe fn menu(&mut self) {
        let menu = context_menu(
            self.manual,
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
        match id {
            AUTOMATIC => {
                self.manual = None;
                self.react(0, 0.0);
            }
            FIRST_MOOD..=LAST_MOOD => self.manual = Some(id - FIRST_MOOD),
            _ => {}
        }
    }

    pub unsafe fn layout(&mut self, _expanded: bool) {
        let dpi = GetDpiForWindow(self.owner).max(96) as i32;
        let logical = if crate::region_debug_enabled() || self.free || self.announcement.is_some() {
            FREE_SIDE
        } else {
            TUCK_SIDE
        };
        let side = (logical * dpi + 48) / 96;
        if side != self.surface.side {
            if let Ok(surface) = Surface::new(side) {
                self.surface = surface;
            }
        }
    }

    pub unsafe fn tick(&mut self) {
        let measured = self.profile.as_ref().map(|_| Instant::now());
        let mut cursor = self.last_mouse;
        if GetCursorPos(&mut cursor) == 0 && self.mode() == crate::pet::behavior::Mode::Follow {
            return;
        }
        let now = self.started.elapsed().as_secs_f32();
        let dt = (now - self.last_tick).clamp(0.001, 0.10);
        self.last_tick = now;
        let dpi = GetDpiForWindow(self.owner).max(96);
        let debug = crate::region_debug_enabled();
        let full = debug || self.free || self.announcement.is_some();
        let logical_side = if full { FREE_SIDE } else { TUCK_SIDE };
        let target_side = scale(logical_side, dpi);
        if target_side != self.surface.side {
            match Surface::new(target_side) {
                Ok(surface) => self.surface = surface,
                Err(_) => return,
            }
        }
        let side = self.surface.side;
        let mut owner_rect = RECT::default();
        GetWindowRect(self.owner, &mut owner_rect);
        let body = crate::shell::silhouette::body_rect(owner_rect, dpi);
        let work = monitor_work(MonitorFromRect(&body, MONITOR_DEFAULTTONEAREST));
        let pos = if debug {
            let side_f = side as f32;
            POINT {
                x: GetSystemMetrics(SM_CXSCREEN) / 2 - (side_f * 0.46).round() as i32,
                y: GetSystemMetrics(SM_CYSCREEN) / 2 - (side_f * 0.44).round() as i32,
            }
        } else if self.free {
            let candidate = self
                .free_pos
                .unwrap_or_else(|| default_free_position(body, side, work));
            if self.dragging {
                candidate
            } else {
                let pet_rect = rect_of(candidate, side);
                let near = monitor_work(MonitorFromRect(&pet_rect, MONITOR_DEFAULTTONEAREST));
                let clamped = clamp_free_position(candidate, side, near);
                self.free_pos = Some(clamped);
                clamped
            }
        } else if self.announcement.is_some() {
            announcement_position(body, side, work)
        } else {
            let tuck_x = TUCK_OFFSET_X.with(|offset| offset.get());
            POINT {
                x: body.left + scale(tuck_x, dpi),
                y: body.top + scale(TUCK_Y, dpi),
            }
        };
        let gx = (cursor.x - pos.x) as f32 - side as f32 * 0.46;
        let gy = (cursor.y - pos.y) as f32 - side as f32 * 0.44;
        let dist =
            ((cursor.x - self.last_mouse.x) as f32).hypot((cursor.y - self.last_mouse.y) as f32);
        if dist > 0.0 {
            self.last_move = now;
            if self.mode() == crate::pet::behavior::Mode::Follow
                && dist > side as f32
                && gx.hypot(gy) < side as f32 * 2.0
                && now > self.reaction.1
            {
                self.react(
                    if gx.hypot(gy) < side as f32 * 0.5 {
                        6
                    } else {
                        5
                    },
                    1.1,
                );
            }
        }
        self.last_mouse = cursor;
        let mood = self.manual.unwrap_or(if self.shouting() {
            4 // Reuse the original open-mouth joyful cel for the announcement.
        } else if now < self.reaction.1 {
            self.reaction.0
        } else if self.mode() == crate::pet::behavior::Mode::Follow && now - self.last_move > 40.0 {
            3
        } else {
            0
        });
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
        let size = side as usize;
        let pixels = std::slice::from_raw_parts_mut(self.surface.bits, size * size * 4);
        let mut restore = None;
        if full {
            self.body.paint(pixels, size, mood, pose);
            if let Some((action, mode)) = &mut self.announcement {
                let ready = pose.body.direction.is_none()
                    && pose.head.direction.is_none()
                    && pose.body_transition.is_none()
                    && pose.center_head_transition.is_none()
                    && pose.ground_pose.is_none()
                    && pose.side_pose.is_none();
                if action.advance(dt, self.behavior.playback_speed(), ready) {
                    restore = Some(*mode);
                }
                self.body
                    .paint_megaphone(pixels, size, action.prop(), action.sway());
            }
        } else {
            self.body.paint_head(pixels, size, mood, pose);
        }
        if let Some(mode) = restore {
            self.announcement = None;
            self.set_mode(mode);
        }
        let dst = pos;
        let layer_size = SIZE { cx: side, cy: side };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        if UpdateLayeredWindow(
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
        if let (Some(profile), Some(started)) = (&mut self.profile, measured) {
            profile.record(started);
        }
    }
}
