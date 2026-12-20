//! 持久化配置：用户偏好、主题与停靠位置。
//! 这一层只提供数据与读写，不依赖任何窗口代码。
pub(crate) mod assistant;
pub(crate) mod dock;
pub(crate) mod follow;
pub(crate) mod settings;
pub(crate) mod theme;
