//! 跨模块共享的命令 ID 与窗口消息常量。
//!
//! 主岛、宠物窗口、托盘与停靠交互都要往同一条消息链上投递动作。把这些
//! 常量集中在一处，模块之间就不必再互相引用对方的窗口代码。
use crate::config::theme::CHOICES;
use windows_sys::Win32::UI::WindowsAndMessaging::WM_APP;

/// 菜单命令 ID，对应 WM_COMMAND 的 wParam。
pub(crate) const EXIT: usize = 11;
pub(crate) const APP_SETTINGS: usize = 200;
pub(crate) const APP_ASSISTANT: usize = 201;
pub(crate) const OPEN_NOTIFICATIONS: usize = 203;
pub(crate) const OPEN_WEATHER: usize = 204;
pub(crate) const APP_PET_FREE: usize = 205;
pub(crate) const FIRST_THEME: usize = 210;
pub(crate) const LAST_THEME: usize = FIRST_THEME + CHOICES.len() - 1;

/// 主岛窗口的自定义消息。
pub(crate) const ACTION: u32 = WM_APP + 1;
pub(crate) const RELAYOUT: u32 = WM_APP + 2;
pub(crate) const PAT: u32 = WM_APP + 3;
pub(crate) const MENU: u32 = WM_APP + 4;
// 托盘占用 WM_APP + 5..=7，主岛占用 +9 与 +11；天气卡片的消息避开这些编号，
// 否则消息循环会在窗口过程之前把托盘回调吞掉。
pub(crate) const CLOSE_WEATHER: u32 = WM_APP + 12;
pub(crate) const FOLLOW_WEATHER: u32 = WM_APP + 13;
/// 序仔分层窗口把鼠标按下、移动、抬起投递给主岛窗口；wParam 非零表示取消。
pub(crate) const PET_POINTER_DOWN: u32 = WM_APP + 14;
pub(crate) const PET_POINTER_MOVE: u32 = WM_APP + 15;
pub(crate) const PET_POINTER_UP: u32 = WM_APP + 16;

/// 应用图标资源：可执行文件里嵌入的组图标，资源 ID 为 1，等价于 `MAKEINTRESOURCE(1)`。
///
/// 不要用 `std::ptr::dangling::<u16>()` 代替：它的值是 `u16` 的对齐（2），
/// 会把资源 ID 变成 2，`LoadIconW` / `LoadImageW` 找不到组图标而返回空。
pub(crate) const APP_ICON: *const u16 = std::ptr::without_provenance(1);

#[cfg(test)]
mod tests {
    #[test]
    fn app_icon_stays_at_resource_id_one() {
        assert_eq!(super::APP_ICON as usize, 1);
    }
}
