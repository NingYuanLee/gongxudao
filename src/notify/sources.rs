//! 消息来源登记：设置页按来源逐行显示，Windows 系统通知只是其中一种。
//! 这里只登记来源的名称与接收状态，不负责界面呈现，也不负责具体来源的采集。
use std::sync::atomic::{AtomicBool, Ordering};

/// 一个消息来源。
pub struct Source {
    /// 来源标识，动作分发时用它区分来源。
    pub id: &'static str,
    /// 设置页左侧显示的名称。
    pub name: &'static str,
}

/// Windows 系统通知的来源标识。
pub const WINDOWS_ID: &str = "windows";
/// Windows 系统通知在来源登记表中的序号。
pub const WINDOWS_INDEX: usize = 0;

/// 已登记的消息来源；设置页按这个顺序逐行显示，左侧是名称，右侧是授权开关。
pub const SOURCES: &[Source] = &[Source {
    id: WINDOWS_ID,
    name: "Windows 系统通知",
}];

/// 可登记的来源数量上限，超出时不再记录接收状态。
const CAPACITY: usize = 8;
static ACTIVE: [AtomicBool; CAPACITY] = [const { AtomicBool::new(false) }; CAPACITY];

/// 该来源当前是否正在接收消息。
pub fn active(index: usize) -> bool {
    ACTIVE
        .get(index)
        .is_some_and(|flag| flag.load(Ordering::Relaxed))
}

/// 记录该来源是否正在接收消息。
pub fn set_active(index: usize, value: bool) {
    if let Some(flag) = ACTIVE.get(index) {
        flag.store(value, Ordering::Relaxed);
    }
}

/// 全部来源的接收状态位，供界面判断是否需要重绘开关。
pub fn active_mask() -> u32 {
    let mut mask = 0u32;
    for index in 0..SOURCES.len() {
        if active(index) {
            mask |= 1 << index;
        }
    }
    mask
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_index_matches_the_registry() {
        assert_eq!(SOURCES[WINDOWS_INDEX].id, WINDOWS_ID);
        assert!(SOURCES.len() <= CAPACITY);
    }
    #[test]
    fn active_state_is_tracked_per_source() {
        set_active(WINDOWS_INDEX, true);
        assert!(active(WINDOWS_INDEX));
        assert_eq!(active_mask() & 1, 1);
        set_active(WINDOWS_INDEX, false);
        assert!(!active(WINDOWS_INDEX));
        assert!(!active(CAPACITY));
    }
}
