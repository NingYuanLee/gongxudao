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
const BEIJING: &str = "China Standard Time";

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub animation_speed: f32,
    pub time_zone: String,
    pub weather_enabled: bool,
    pub system_notifications_enabled: bool,
    pub dock: Option<crate::config::dock::Position>,
    pub pet_free: bool,
    pub pet_slot: crate::config::dock::PetSlot,
    pub pet_position: Option<crate::config::dock::PetPosition>,
    pub theme: crate::config::theme::Choice,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            animation_speed: PLAYBACK_SPEED,
            time_zone: BEIJING.into(),
            weather_enabled: false,
            system_notifications_enabled: true,
            dock: None,
            pet_free: false,
            pet_slot: crate::config::dock::PetSlot::Left,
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

fn parse(text: &str) -> Settings {
    let mut result = Settings::default();
    let (mut edge, mut fraction, mut monitor_x, mut monitor_y) = (None, None, None, None);
    let (mut pet_x, mut pet_y) = (None, None);
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim().trim_start_matches('\u{feff}') {
            "animation_speed" => {
                if let Ok(speed) = value.trim().parse::<f32>() {
                    if SPEEDS.contains(&speed) {
                        result.animation_speed = speed;
                    }
                }
            }
            "time_zone" if time_zones().iter().any(|z| z.key == value.trim()) => {
                result.time_zone = value.trim().into()
            }
            "weather_enabled" => result.weather_enabled = value.trim() == "true",
            "system_notifications_enabled" => {
                result.system_notifications_enabled = value.trim() == "true"
            }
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
            "pet_slot" => {
                if let Some(slot) = crate::config::dock::PetSlot::parse(value.trim()) {
                    result.pet_slot = slot;
                }
            }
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
    writeln!(file, "theme={}", settings.theme.name())?;
    writeln!(
        file,
        "system_notifications_enabled={}",
        settings.system_notifications_enabled
    )?;
    writeln!(file, "pet_free={}", settings.pet_free)?;
    writeln!(file, "pet_slot={}", settings.pet_slot.name())?;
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
    fn pet_slot_round_trips_and_falls_back_independently() {
        use crate::config::dock::PetSlot;
        for slot in [
            PetSlot::Left,
            PetSlot::AfterGregorian,
            PetSlot::AfterCalendar,
            PetSlot::AfterClock,
            PetSlot::AfterWeather,
            PetSlot::Right,
        ] {
            assert_eq!(PetSlot::parse(slot.name()), Some(slot));
            assert_eq!(parse(&format!("pet_slot={}", slot.name())).pet_slot, slot);
        }
        let invalid = parse("pet_slot=inside\npet_free=true\nanimation_speed=2.5");
        assert_eq!(invalid.pet_slot, PetSlot::Left);
        assert!(invalid.pet_free);
        assert_eq!(invalid.animation_speed, 2.5);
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
            animation_speed: 2.0,
            time_zone: "Pacific Standard Time".into(),
            weather_enabled: true,
            system_notifications_enabled: false,
            dock: Some(crate::config::dock::Position {
                edge: crate::config::dock::Edge::Right,
                fraction: 0.4,
                monitor_x: -1000,
                monitor_y: 500,
            }),
            pet_free: true,
            pet_slot: crate::config::dock::PetSlot::AfterWeather,
            pet_position: Some(crate::config::dock::PetPosition { x: -240, y: 180 }),
            theme: crate::config::theme::Choice::System,
        };
        save_to(&settings, &path).unwrap();
        assert_eq!(parse(&fs::read_to_string(path).unwrap()), settings);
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
