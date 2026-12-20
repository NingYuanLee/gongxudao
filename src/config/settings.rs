//! 用户设置的读写与默认值：动画速度、时区、天气、Windows 通知开关、停靠位置、序仔状态与主题。
//! 落盘时先写同目录临时文件再原子替换，避免把配置文件写坏。
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};
use windows_sys::Win32::{
    Foundation::SYSTEMTIME,
    System::{SystemInformation::GetSystemTime, Time::*},
};

pub const SPEEDS: &[f32] = &[0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];
/// 动画播放速度的默认值，同时是动画通道在未设置时的兜底速度。
pub const PLAYBACK_SPEED: f32 = 1.25;
/// 专注、短休息、长休息，单位为分钟。
pub const POMODORO_MINUTES: [u8; 3] = [25, 5, 15];
/// 自由态松手惯性的默认值与可调范围：拖拽力度为倍率档位（0 表示松手即停），
/// 阻尼为反向加速度（DIP/s²，非负整数，0 表示不减速），
/// 恢复系数为碰撞后保留的速度百分比（0–100 的整数，100 为完全弹性碰撞）。
pub const DRAG_STRENGTHS: &[f32] = &[0.0, 0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
pub const DEFAULT_DRAG_STRENGTH: f32 = 1.0;
pub const DEFAULT_DRAG_DAMPING: u32 = 2000;
pub const DEFAULT_WIND: u32 = 720;
pub const MAX_WIND: u32 = 4000;
pub const DEFAULT_DRAG_RESTITUTION: u8 = 75;
const BEIJING: &str = "China Standard Time";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Difficulty {
    Assist,
    #[default]
    Standard,
    Challenge,
}
impl Difficulty {
    pub const ALL: [Self; 3] = [Self::Assist, Self::Standard, Self::Challenge];
    pub fn key(self) -> &'static str {
        match self {
            Self::Assist => "assist",
            Self::Standard => "standard",
            Self::Challenge => "challenge",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Assist => "开挂",
            Self::Standard => "标准",
            Self::Challenge => "挑战",
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub animation_speed: f32,
    pub follow: super::follow::Follow,
    pub pomodoro_minutes: [u8; 3],
    pub cuju_auto: bool,
    pub cuju_difficulty: Difficulty,
    pub drag_strength: f32,
    pub drag_damping: u32,
    pub cuju_wind: u32,
    pub drag_restitution: u8,
    pub time_zone: String,
    pub weather_enabled: bool,
    pub system_notifications_enabled: bool,
    pub clipboard_enabled: bool,
    pub dock: Option<crate::config::dock::Position>,
    pub pet_free: bool,
    pub island_collapsed: bool,
    pub pet_position: Option<crate::config::dock::PetPosition>,
    pub theme: crate::config::theme::Choice,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            animation_speed: PLAYBACK_SPEED,
            follow: Default::default(),
            pomodoro_minutes: POMODORO_MINUTES,
            cuju_auto: true,
            cuju_difficulty: Difficulty::default(),
            drag_strength: DEFAULT_DRAG_STRENGTH,
            drag_damping: DEFAULT_DRAG_DAMPING,
            cuju_wind: DEFAULT_WIND,
            drag_restitution: DEFAULT_DRAG_RESTITUTION,
            time_zone: BEIJING.into(),
            weather_enabled: false,
            system_notifications_enabled: true,
            clipboard_enabled: true,
            dock: None,
            pet_free: false,
            island_collapsed: false,
            pet_position: None,
            theme: crate::config::theme::Choice::Dark,
        }
    }
}

pub struct TimeZone {
    pub key: String,
    pub label: String,
    info: DYNAMIC_TIME_ZONE_INFORMATION,
}

fn utf16(value: &[u16]) -> String {
    String::from_utf16_lossy(&value[..value.iter().position(|&c| c == 0).unwrap_or(value.len())])
}

pub fn time_zones() -> &'static [TimeZone] {
    static ZONES: OnceLock<Vec<TimeZone>> = OnceLock::new();
    ZONES.get_or_init(|| {
        let mut zones = Vec::new();
        for i in 0..1024 {
            let mut info = DYNAMIC_TIME_ZONE_INFORMATION::default();
            if unsafe { EnumDynamicTimeZoneInformation(i, &mut info) } != 0 {
                break;
            }
            let key = utf16(&info.TimeZoneKeyName);
            let offset = -(info.Bias + info.StandardBias);
            let name = if key == BEIJING {
                "北京时间".into()
            } else {
                utf16(&info.StandardName)
            };
            let label = format!(
                "(UTC{}{:02}:{:02}) {}",
                if offset >= 0 { "+" } else { "−" },
                offset.abs() / 60,
                offset.abs() % 60,
                name
            );
            zones.push(TimeZone { key, label, info });
        }
        if !zones.iter().any(|z| z.key == BEIJING) {
            zones.push(TimeZone {
                key: BEIJING.into(),
                label: "(UTC+08:00) 北京时间".into(),
                info: DYNAMIC_TIME_ZONE_INFORMATION {
                    Bias: -480,
                    ..Default::default()
                },
            });
        }
        zones.sort_by_key(|z| (z.info.Bias, z.key.clone()));
        zones
    })
}

fn parse_choice(raw: &str, choices: &[f32]) -> Option<f32> {
    let value = raw.trim().parse::<f32>().ok()?;
    choices.contains(&value).then_some(value)
}

/// 阻尼系数只接受不小于 0 的整数（DIP/s²，0 表示不减速）。
pub fn parse_drag_damping(raw: &str) -> Option<u32> {
    raw.trim().parse::<u32>().ok()
}

pub fn parse_wind(raw: &str) -> Option<u32> {
    parse_drag_damping(raw).filter(|v| *v <= MAX_WIND)
}

/// 恢复系数只接受 0–100 的整数（百分比）。
pub fn parse_drag_restitution(raw: &str) -> Option<u8> {
    raw.trim()
        .parse::<u32>()
        .ok()
        .filter(|value| *value <= 100)
        .map(|value| value as u8)
}

fn parse(text: &str) -> Settings {
    let mut result = Settings::default();
    let (mut edge, mut fraction, mut monitor_x, mut monitor_y) = (None, None, None, None);
    let (mut pet_x, mut pet_y) = (None, None);
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim().trim_start_matches('\u{feff}') {
            "follow_face" => result.follow.face = value.trim().parse().ok().filter(|&n| n < 8),
            "follow_micro_off" => result.follow.motions = super::follow::Motions::parse(value),
            "cuju_difficulty" => {
                let value = if value.trim() == "easy" {
                    "assist"
                } else {
                    value.trim()
                };
                if let Some(level) = Difficulty::ALL
                    .into_iter()
                    .find(|s| s.key() == value.trim())
                {
                    result.cuju_difficulty = level;
                }
            }
            "cuju_auto" => {
                if let Ok(v) = value.trim().parse::<bool>() {
                    result.cuju_auto = v;
                }
            }
            "pomodoro_minutes" => {
                let mut parts = value.split(',');
                for minutes in &mut result.pomodoro_minutes {
                    if let Some(v) = parts
                        .next()
                        .and_then(|v| v.trim().parse::<u8>().ok())
                        .filter(|v| (1..=99).contains(v))
                    {
                        *minutes = v;
                    }
                }
            }
            "animation_speed" => {
                if let Ok(speed) = value.trim().parse::<f32>() {
                    if SPEEDS.contains(&speed) {
                        result.animation_speed = speed;
                    }
                }
            }
            "drag_strength" => {
                if let Some(value) = parse_choice(value, DRAG_STRENGTHS) {
                    result.drag_strength = value;
                }
            }
            "cuju_wind" => {
                if let Some(value) = parse_wind(value) {
                    result.cuju_wind = value;
                }
            }
            "drag_damping" => {
                if let Some(value) = parse_drag_damping(value) {
                    result.drag_damping = value;
                }
            }
            "drag_restitution" => {
                if let Some(value) = parse_drag_restitution(value) {
                    result.drag_restitution = value;
                }
            }
            "time_zone" if time_zones().iter().any(|z| z.key == value.trim()) => {
                result.time_zone = value.trim().into()
            }
            "weather_enabled" => result.weather_enabled = value.trim() == "true",
            "system_notifications_enabled" => {
                result.system_notifications_enabled = value.trim() == "true"
            }
            "clipboard_enabled" => result.clipboard_enabled = value.trim() == "true",
            "theme" => {
                if let Some(choice) = crate::config::theme::Choice::parse(value.trim()) {
                    result.theme = choice;
                }
            }
            "dock_edge" => edge = crate::config::dock::Edge::parse(value.trim()),
            "dock_fraction" => {
                fraction = value
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite() && (0.0..=1.0).contains(v))
            }
            "dock_monitor_x" => {
                monitor_x = value
                    .trim()
                    .parse::<i32>()
                    .ok()
                    .filter(|v| (-1_000_000..=1_000_000).contains(v))
            }
            "dock_monitor_y" => {
                monitor_y = value
                    .trim()
                    .parse::<i32>()
                    .ok()
                    .filter(|v| (-1_000_000..=1_000_000).contains(v))
            }
            "pet_free" => result.pet_free = value.trim() == "true",
            "island_collapsed" => result.island_collapsed = value.trim() == "true",
            "pet_x" => {
                pet_x = value
                    .trim()
                    .parse::<i32>()
                    .ok()
                    .filter(|v| (-1_000_000..=1_000_000).contains(v))
            }
            "pet_y" => {
                pet_y = value
                    .trim()
                    .parse::<i32>()
                    .ok()
                    .filter(|v| (-1_000_000..=1_000_000).contains(v))
            }
            _ => {}
        }
    }
    if let (Some(edge), Some(fraction), Some(monitor_x), Some(monitor_y)) =
        (edge, fraction, monitor_x, monitor_y)
    {
        result.dock = Some(crate::config::dock::Position {
            edge,
            fraction,
            monitor_x,
            monitor_y,
        });
    }
    if let (Some(x), Some(y)) = (pet_x, pet_y) {
        result.pet_position = Some(crate::config::dock::PetPosition { x, y });
    }
    result
}

fn path() -> io::Result<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").ok_or_else(|| {
        io::Error::new(io::ErrorKind::NotFound, "找不到用户配置目录 LOCALAPPDATA")
    })?;
    Ok(PathBuf::from(base).join("Gongxudao").join("settings.ini"))
}

fn store() -> &'static Mutex<Settings> {
    static SETTINGS: OnceLock<Mutex<Settings>> = OnceLock::new();
    SETTINGS.get_or_init(|| {
        Mutex::new(
            path()
                .ok()
                .and_then(|p| fs::read_to_string(p).ok())
                .map(|s| parse(&s))
                .unwrap_or_default(),
        )
    })
}

pub fn snapshot() -> Settings {
    store().lock().unwrap().clone()
}

fn save_to(settings: &Settings, path: &Path) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "配置路径无效"))?;
    fs::create_dir_all(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    write!(
        file,
        "animation_speed={}\ntime_zone={}\nweather_enabled={}\n",
        settings.animation_speed, settings.time_zone, settings.weather_enabled
    )?;
    writeln!(
        file,
        "drag_strength={}\ndrag_damping={}\ndrag_restitution={}",
        settings.drag_strength, settings.drag_damping, settings.drag_restitution
    )?;
    writeln!(file, "cuju_auto={}", settings.cuju_auto)?;
    writeln!(file, "cuju_difficulty={}", settings.cuju_difficulty.key())?;
    writeln!(file, "cuju_wind={}", settings.cuju_wind)?;
    let [focus, short, long] = settings.pomodoro_minutes;
    writeln!(file, "pomodoro_minutes={focus},{short},{long}")?;
    if let Some(face) = settings.follow.face {
        writeln!(file, "follow_face={face}")?;
    }
    if settings.follow.motions != Default::default() {
        writeln!(
            file,
            "follow_micro_off={}",
            settings.follow.motions.disabled()
        )?;
    }
    writeln!(file, "theme={}", settings.theme.name())?;
    writeln!(
        file,
        "system_notifications_enabled={}",
        settings.system_notifications_enabled
    )?;
    writeln!(file, "clipboard_enabled={}", settings.clipboard_enabled)?;
    writeln!(file, "pet_free={}", settings.pet_free)?;
    writeln!(file, "island_collapsed={}", settings.island_collapsed)?;
    if let Some(position) = settings.pet_position {
        writeln!(file, "pet_x={}\npet_y={}", position.x, position.y)?;
    }
    if let Some(dock) = settings.dock {
        write!(
            file,
            "dock_edge={}\ndock_fraction={}\ndock_monitor_x={}\ndock_monitor_y={}\n",
            dock.edge.name(),
            dock.fraction,
            dock.monitor_x,
            dock.monitor_y
        )?;
    }
    file.as_file().sync_all()?;
    file.persist(path).map_err(|e| e.error)?;
    Ok(())
}

pub fn save(settings: Settings) -> io::Result<()> {
    save_to(&settings, &path()?)?;
    *store().lock().unwrap() = settings;
    Ok(())
}

pub(crate) fn convert(utc: &SYSTEMTIME, key: &str) -> io::Result<SYSTEMTIME> {
    let zone = time_zones()
        .iter()
        .find(|z| z.key == key)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "未知时区"))?;
    let mut local = SYSTEMTIME::default();
    if unsafe { SystemTimeToTzSpecificLocalTimeEx(&zone.info, utc, &mut local) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(local)
}

pub fn clock() -> SYSTEMTIME {
    let mut utc = SYSTEMTIME::default();
    unsafe {
        GetSystemTime(&mut utc);
    }
    convert(&utc, &snapshot().time_zone).unwrap_or_else(|_| convert(&utc, BEIJING).unwrap_or(utc))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_fields_fall_back_independently() {
        assert_eq!(
            parse("animation_speed=NaN\ntime_zone=bad"),
            Settings::default()
        );
        assert_eq!(
            parse("animation_speed=-1\ntime_zone=UTC").animation_speed,
            1.25
        );
        assert_eq!(
            parse("animation_speed=2.5\ntime_zone=bad").animation_speed,
            2.5
        );
        assert_eq!(parse("animation_speed=999").animation_speed, 1.25);
        assert_eq!(
            parse("theme=invalid\nanimation_speed=1.75").theme,
            crate::config::theme::Choice::Dark
        );
        for choice in crate::config::theme::CHOICES {
            assert_eq!(parse(&format!("theme={}", choice.name())).theme, choice);
        }
    }

    #[test]
    fn clipboard_listening_defaults_on_and_parses_off() {
        assert!(Settings::default().clipboard_enabled);
        assert!(!parse("clipboard_enabled=false").clipboard_enabled);
        assert!(parse("clipboard_enabled=true").clipboard_enabled);
        assert!(!parse("clipboard_enabled=yes").clipboard_enabled);
    }

    #[test]
    fn drag_inertia_settings_fall_back_independently() {
        let valid = parse("drag_strength=1.5\ndrag_damping=500\ndrag_restitution=95");
        assert_eq!(valid.drag_strength, 1.5);
        assert_eq!(
            parse("cuju_difficulty=easy").cuju_difficulty,
            Difficulty::Assist
        );
        assert_eq!(parse("cuju_wind=0").cuju_wind, 0);
        assert_eq!(parse("cuju_wind=4001").cuju_wind, DEFAULT_WIND);
        assert_eq!(parse("cuju_wind=-1").cuju_wind, DEFAULT_WIND);
        assert_eq!(valid.drag_damping, 500);
        assert_eq!(valid.drag_restitution, 95);
        let extremes = parse("drag_strength=0\ndrag_damping=0\ndrag_restitution=100");
        assert_eq!(extremes.drag_strength, 0.0);
        assert_eq!(extremes.drag_damping, 0);
        assert_eq!(extremes.drag_restitution, 100);
        for bad in [
            "drag_strength=NaN",
            "drag_strength=9",
            "drag_damping=-5",
            "drag_damping=0.25",
            "drag_damping=inf",
            "drag_restitution=101",
            "drag_restitution=-1",
            "drag_restitution=0.95",
        ] {
            let parsed = parse(&format!("animation_speed=2.5\n{bad}"));
            assert_eq!(
                parsed,
                Settings {
                    animation_speed: 2.5,
                    ..Settings::default()
                },
                "{bad}"
            );
        }
        let mixed = parse("drag_strength=0.5\ndrag_damping=bad\ndrag_restitution=100");
        assert_eq!(mixed.drag_strength, 0.5);
        assert_eq!(mixed.drag_damping, DEFAULT_DRAG_DAMPING);
        assert_eq!(mixed.drag_restitution, 100);
        assert_eq!(parse("drag_restitution=0").drag_restitution, 0);
    }

    #[test]
    fn drag_input_parsers_accept_only_integer_ranges() {
        assert_eq!(parse_drag_damping("500"), Some(500));
        assert_eq!(parse_drag_damping(" 1 "), Some(1));
        assert_eq!(parse_drag_damping("0"), Some(0));
        assert_eq!(parse_drag_damping(" 0 "), Some(0));
        assert_eq!(parse_drag_damping("-5"), None);
        assert_eq!(parse_drag_damping("0.25"), None);
        assert_eq!(parse_drag_damping(""), None);
        assert_eq!(parse_drag_damping("99999999999999999999"), None);
        assert_eq!(parse_drag_restitution("0"), Some(0));
        assert_eq!(parse_drag_restitution("75"), Some(75));
        assert_eq!(parse_drag_restitution(" 100 "), Some(100));
        assert_eq!(parse_drag_restitution("101"), None);
        assert_eq!(parse_drag_restitution("-1"), None);
        assert_eq!(parse_drag_restitution("0.95"), None);
        assert_eq!(parse_drag_restitution(""), None);
    }

    #[test]
    fn incomplete_or_invalid_docking_does_not_override_other_preferences() {
        let prefix =
            "animation_speed=1.75\ndock_edge=left\ndock_monitor_x=-1000\ndock_monitor_y=500\n";
        for fraction in [
            "",
            "dock_fraction=NaN",
            "dock_fraction=-0.1",
            "dock_fraction=1.1",
        ] {
            let current = parse(&format!("{prefix}{fraction}"));
            assert_eq!(current.dock, None);
            assert_eq!(current.animation_speed, 1.75);
        }
        assert!(parse(&format!("{prefix}dock_fraction=0.25")).dock.is_some());
    }

    #[test]
    fn previous_idle_preference_does_not_start_an_agent() {
        assert_eq!(parse("wander_delay=30"), Settings::default());
    }

    #[test]
    fn pet_state_and_position_fall_back_independently() {
        assert!(parse("pet_free=true").pet_free);
        assert_eq!(parse("pet_free=true").pet_position, None);
        assert!(!parse("pet_free=yes").pet_free);
        for bad in [
            "pet_x=10",
            "pet_y=20",
            "pet_x=10\npet_y=NaN",
            "pet_x=10\npet_y=1000001",
            "pet_x=-1000001\npet_y=20",
        ] {
            let current = parse(&format!("pet_free=true\nanimation_speed=2.5\n{bad}"));
            assert_eq!(current.pet_position, None, "{bad}");
            assert!(current.pet_free);
            assert_eq!(current.animation_speed, 2.5);
        }
        let position = parse("pet_x=-1920\npet_y=360").pet_position.unwrap();
        assert_eq!((position.x, position.y), (-1920, 360));
        assert!(!parse("pet_x=-1920\npet_y=360").pet_free);
    }

    #[test]
    fn collapsed_island_is_independent_of_pet_position_and_legacy_slots() {
        for legacy in ["right", "after_clock", "after_weather", "invalid"] {
            let p = parse(&format!(
                "pet_slot={legacy}\npet_free=true\npet_x=71\npet_y=32\nanimation_speed=2.5"
            ));
            assert!(!p.island_collapsed);
            assert!(p.pet_free);
            assert_eq!(p.pet_position.unwrap().x, 71);
            assert_eq!(p.animation_speed, 2.5);
        }
        assert!(parse("island_collapsed=true").island_collapsed);
        assert!(!parse("island_collapsed=error").island_collapsed);
    }

    #[test]
    fn pomodoro_lengths_fall_back_independently() {
        assert_eq!(parse("").pomodoro_minutes, [25, 5, 15]);
        assert_eq!(
            parse("pomodoro_minutes=0, 3,100").pomodoro_minutes,
            [25, 3, 15]
        );
        assert_eq!(
            parse("pomodoro_minutes=55,,bad").pomodoro_minutes,
            [55, 5, 15]
        );
    }

    #[test]
    fn saves_and_replaces_existing_settings() {
        // 用项目内的 target/ 而不是系统临时目录：工作目录带低完整性标签时，
        // 进程无法写系统临时目录，测试会因此假失败。
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target");
        fs::create_dir_all(&base).unwrap();
        let dir = tempfile::Builder::new()
            .prefix("gongxudao-settings-")
            .tempdir_in(&base)
            .unwrap();
        let path = dir.path().join("nested/settings.ini");
        save_to(&Settings::default(), &path).unwrap();
        let settings = Settings {
            follow: parse("follow_face=7\nfollow_micro_off=earR,peek,nose").follow,
            animation_speed: 2.0,
            pomodoro_minutes: [40, 8, 20],
            cuju_auto: false,
            cuju_difficulty: Difficulty::Challenge,
            drag_strength: 1.5,
            drag_damping: 500,
            cuju_wind: 1250,
            drag_restitution: 95,
            time_zone: "Pacific Standard Time".into(),
            weather_enabled: true,
            system_notifications_enabled: false,
            clipboard_enabled: false,
            dock: Some(crate::config::dock::Position {
                edge: crate::config::dock::Edge::Right,
                fraction: 0.4,
                monitor_x: -1000,
                monitor_y: 500,
            }),
            pet_free: true,
            island_collapsed: true,
            pet_position: Some(crate::config::dock::PetPosition { x: -240, y: 180 }),
            theme: crate::config::theme::Choice::System,
        };
        save_to(&settings, &path).unwrap();
        assert_eq!(parse(&fs::read_to_string(path).unwrap()), settings);
    }

    #[test]
    fn follow_defaults_and_switches_persist_independently() {
        use crate::config::follow::{Follow, Motion};
        assert_eq!(parse("animation_speed=1.25").follow, Follow::default());
        let a = parse("follow_face=99\nfollow_micro_off=foo,earR, blink,blink").follow;
        assert_eq!(a.face, None);
        assert_eq!(a.motions.disabled(), "earR,blink");
        assert!(a.motions.enabled(Motion::LeftEar));
        assert_eq!(parse("follow_face=0").follow.face, Some(0));
        for (m, key) in Motion::ITEMS {
            let mut follow = parse(&format!("follow_face=4\nfollow_micro_off={key}")).follow;
            assert_eq!(follow.face, Some(4));
            assert_eq!(follow.motions.disabled(), key);
            follow.motions.toggle(m);
            assert_eq!(follow.motions, Default::default());
        }
    }

    #[test]
    fn beijing_date_rollover_and_weekday() {
        let utc = SYSTEMTIME {
            wYear: 2024,
            wMonth: 1,
            wDay: 1,
            wHour: 20,
            wMinute: 30,
            ..Default::default()
        };
        let local = convert(&utc, BEIJING).unwrap();
        assert_eq!(
            (
                local.wYear,
                local.wMonth,
                local.wDay,
                local.wDayOfWeek,
                local.wHour,
                local.wMinute
            ),
            (2024, 1, 2, 2, 4, 30)
        );
    }

    #[test]
    fn selected_zone_observes_daylight_saving() {
        let mut utc = SYSTEMTIME {
            wYear: 2024,
            wMonth: 1,
            wDay: 10,
            wHour: 12,
            ..Default::default()
        };
        assert_eq!(convert(&utc, "Pacific Standard Time").unwrap().wHour, 4);
        utc.wMonth = 7;
        assert_eq!(convert(&utc, "Pacific Standard Time").unwrap().wHour, 5);
    }
}
