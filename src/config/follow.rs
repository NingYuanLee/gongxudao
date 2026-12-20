//! 跟随偏好按素材键保存，菜单位置、播放顺序和中文标题不参与配置兼容。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Motion {
    LeftEar,
    RightEar,
    Tail,
    Tuft,
    Blink,
    Horizontal,
    Vertical,
    Peek,
    Whiskers,
    Nose,
    Breath,
    Ribbon,
}

impl Motion {
    pub const ITEMS: [(Self, &'static str); 12] = [
        (Self::LeftEar, "ear"),
        (Self::RightEar, "earR"),
        (Self::Tail, "tail"),
        (Self::Tuft, "tuft"),
        (Self::Blink, "blink"),
        (Self::Horizontal, "glance"),
        (Self::Vertical, "vertical"),
        (Self::Peek, "peek"),
        (Self::Whiskers, "whiskers"),
        (Self::Nose, "nose"),
        (Self::Breath, "breath"),
        (Self::Ribbon, "ribbon"),
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Motions(u16);
impl Motions {
    pub fn enabled(self, motion: Motion) -> bool {
        self.0 & (1 << motion as u8) == 0
    }
    pub fn toggle(&mut self, motion: Motion) {
        self.0 ^= 1 << motion as u8;
    }
    pub fn parse(disabled: &str) -> Self {
        let mut result = Self::default();
        for (motion, key) in Motion::ITEMS {
            if disabled.split(',').any(|v| v.trim() == key) {
                result.toggle(motion)
            }
        }
        result
    }
    pub fn disabled(self) -> String {
        Motion::ITEMS
            .into_iter()
            .filter_map(|(motion, key)| (!self.enabled(motion)).then_some(key))
            .collect::<Vec<_>>()
            .join(",")
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Follow {
    pub face: Option<usize>,
    pub motions: Motions,
}
