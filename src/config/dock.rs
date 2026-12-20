//! 停靠位置的数据模型。纯数据，不含窗口句柄，也不含窗口过程。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}
impl Edge {
    pub fn name(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Bottom => "bottom",
            Self::Left => "left",
            Self::Right => "right",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "top" => Some(Self::Top),
            "bottom" => Some(Self::Bottom),
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            _ => None,
        }
    }
}

/// 窗口吸附到某条边之后的位置：边、沿边的比例，以及所属显示器中心。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    pub edge: Edge,
    pub fraction: f64,
    pub monitor_x: i32,
    pub monitor_y: i32,
}

/// 自由活动序仔窗口左上角的屏幕坐标（物理像素）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PetPosition {
    pub x: i32,
    pub y: i32,
}
