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
pub(crate) const OPEN_CLIPBOARD: usize = 206;
pub(crate) const PET_ACTIONS: usize = 207;
pub(crate) const OPEN_ALMANAC: usize = 208;
pub(crate) const OPEN_POMODORO: usize = 209;
pub(crate) const PET_FOLLOW: usize = 220;
pub(crate) const PET_CALL: usize = 222;
pub(crate) const PET_FACE_AUTO: usize = 223;
pub(crate) const PET_FACE_CALM: usize = 224;
pub(crate) const PET_CUJU: usize = 225;
pub(crate) const CUJU_AUTO: usize = 226;
pub(crate) const CUJU_SCORES: usize = 227;
pub(crate) const TOGGLE_ISLAND: usize = 228;
pub(crate) const PET_CLIP_FIRST: usize = 500;
pub(crate) const PET_CLIP_LAST: usize = 999;
pub(crate) const FIRST_THEME: usize = 210;
pub(crate) const LAST_THEME: usize = FIRST_THEME + CHOICES.len() - 1;

/// 主岛窗口的自定义消息。
pub(crate) const ACTION: u32 = WM_APP + 1;
pub(crate) const RELAYOUT: u32 = WM_APP + 2;
/// 门洞的单次点击。屏幕点与原始时间供主岛和角色窗口跨层识别双击，最低位标记取消。
pub(crate) const HOME_TAP: u32 = WM_APP + 3;
pub(crate) const MENU: u32 = WM_APP + 4;
// 托盘占用 WM_APP + 5..=7，主岛占用 +9 与 +11。浮窗消息避开这些编号，
// 否则消息循环会在窗口过程之前把托盘回调吞掉。
pub(crate) const CLOSE_CARDS: u32 = WM_APP + 12;
// 主岛到点提醒的点击。与普通时间入口分开，单击等待系统双击时间。
pub(crate) const TIMER_TAP: u32 = WM_APP + 19;
pub(crate) const FOLLOW_PANELS: u32 = WM_APP + 13;
/// 序仔分层窗口将指针消息投递给主岛。wParam 保留消息时间，最低一位标记取消。lParam 保留原始屏幕坐标。
pub(crate) const PET_POINTER_DOWN: u32 = WM_APP + 14;
pub(crate) const PET_POINTER_MOVE: u32 = WM_APP + 15;
pub(crate) const PET_POINTER_UP: u32 = WM_APP + 16;
/// 剪贴板历史发生变化（监听线程、清空或删除）时通知主岛刷新。
pub(crate) const CLIPBOARD_CHANGED: u32 = WM_APP + 17;
/// Windows 消息快照已就绪，立即唤醒主线程，不等下一次状态栏定时刷新。
pub(crate) const SYSTEM_NOTICES_READY: u32 = WM_APP + 18;
/// 本机工具请求只传唤醒信号，不接受外部提供的内存地址。
pub(crate) const TOOL_REQUEST: u32 = WM_APP + 20;
pub(crate) const AGENT_READY: u32 = WM_APP + 21;
pub(crate) const TASK_EVENT: u32 = WM_APP + 22;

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
