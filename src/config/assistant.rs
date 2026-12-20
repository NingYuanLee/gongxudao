//! 序仔助手偏好和任务计划。每天随主岛时区走，间隔任务使用绝对时间。
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::Foundation::SYSTEMTIME;

pub const MAX_PROMPT: usize = 3000;
pub const MAX_TASKS: usize = 64;
pub const LIFE:&str="你是住在共序岛的序仔。现在是你自己的空闲时间。先看看岛上的时间、节气和我的专注状态，想想你现在愿意做什么。\n我在专注、刚回来或你已有事情做时，就安静待着。否则可以从小窗钻出来溜达，自选一段合时宜的动作，或偶尔用一句具体的小发现跟我打招呼。不要每次都做同一件事。\n一次只做一件事。溜达或表演后不必说话。没有值得提醒的事就静静陪着我。";

#[derive(Clone, Copy, Debug)]
pub struct Now {
    pub unix: u64,
    pub day: u32,
    pub minute: u16,
}
impl Now {
    pub fn clock() -> Self {
        Self::from(&super::settings::clock())
    }
    pub fn from(t: &SYSTEMTIME) -> Self {
        Self {
            unix: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            day: t.wYear as u32 * 10000 + t.wMonth as u32 * 100 + t.wDay as u32,
            minute: t.wHour * 60 + t.wMinute,
        }
    }
    pub fn label(self) -> String {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            self.day / 10000,
            self.day / 100 % 100,
            self.day % 100,
            self.minute / 60,
            self.minute % 60
        )
    }
}

#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Plan {
    Daily(u16),
    Interval(u32),
    Once(u16),
    Idle(u32),
}
impl Plan {
    pub fn parse(kind: &str, value: &str) -> Result<Self, String> {
        let v = value.trim().replace('：', ":");
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        match kind {
            "daily" | "once" => {
                if let Some((h, m)) = v.split_once(':') {
                    if h.len() <= 2 && m.len() == 2 && digits(h) && digits(m) {
                        let (h, m) = (
                            h.parse::<u16>().unwrap_or(24),
                            m.parse::<u16>().unwrap_or(60),
                        );
                        if h < 24 && m < 60 {
                            return Ok(if kind == "daily" {
                                Self::Daily(h * 60 + m)
                            } else {
                                Self::Once(h * 60 + m)
                            });
                        }
                    }
                }
                Err("请按 24 小时制填写时间，例如 09:30。".into())
            }
            "interval" => {
                if let Ok(n @ 1..=43200) = v.parse::<u32>() {
                    Ok(Self::Interval(n))
                } else {
                    Err("间隔为 1 至 43200 分钟的整数。".into())
                }
            }
            "idle" => v
                .parse::<u32>()
                .ok()
                .filter(|n| (1..=86400).contains(n))
                .map(Self::Idle)
                .ok_or_else(|| "静止时间为 1 至 86400 秒的整数。".to_owned()),
            _ => Err("请选择每天、间隔、仅一次或鼠标静止。".into()),
        }
    }
    pub fn fields(self) -> (&'static str, String) {
        match self {
            Self::Daily(m) | Self::Once(m) => (
                if matches!(self, Self::Once(_)) {
                    "once"
                } else {
                    "daily"
                },
                format!("{:02}:{:02}", m / 60, m % 60),
            ),
            Self::Interval(n) => ("interval", n.to_string()),
            Self::Idle(n) => ("idle", n.to_string()),
        }
    }
    pub fn label(self) -> String {
        let (k, t) = self.fields();
        match k {
            "daily" => format!("每天 {t}"),
            "once" => format!("下次 {t}"),
            "idle" => format!("静止 {t} 秒"),
            _ => format!("每 {t} 分钟"),
        }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Task {
    pub id: u32,
    #[serde(default)]
    pub name: String,
    pub prompt: String,
    #[serde(default)]
    pub tools: Vec<String>,
    pub plan: Plan,
    pub provider: String,
    pub enabled: bool,
    #[serde(default)]
    last_day: u32,
    #[serde(default)]
    next: u64,
    #[serde(default)]
    pub status: String,
}
impl Task {
    pub fn arm(&mut self, on: bool, now: Now) {
        self.enabled = on;
        self.next = match self.plan {
            Plan::Interval(n) => now.unix.saturating_add(u64::from(n) * 60),
            _ => 0,
        };
        self.last_day = match self.plan {
            Plan::Daily(m) | Plan::Once(m) if m <= now.minute => now.day,
            _ => 0,
        };
    }
    pub fn due(&self, now: Now) -> bool {
        self.enabled
            && match self.plan {
                Plan::Daily(m) | Plan::Once(m) => self.last_day != now.day && now.minute == m,
                Plan::Interval(_) => self.next > 0 && self.next <= now.unix,
                Plan::Idle(_) => false,
            }
    }
    pub fn claim(&mut self, now: Now) {
        match self.plan {
            Plan::Daily(_) => self.last_day = now.day,
            Plan::Idle(_) => {}
            Plan::Once(_) => {
                self.enabled = false;
                self.last_day = now.day;
            }
            Plan::Interval(n) => {
                let every = u64::from(n) * 60;
                self.next = now
                    .unix
                    .saturating_add(every - now.unix.saturating_sub(self.next) % every);
            }
        }
        self.status = format!("{} · 已提交", now.label());
    }
    pub fn label(&self) -> String {
        if self.name.trim().is_empty() {
            self.prompt.chars().take(18).collect()
        } else {
            self.name.clone()
        }
    }
}
#[derive(Clone, Serialize, Deserialize, Default, Debug)]
#[serde(default)]
pub struct Preferences {
    pub provider: String,
    pub tasks: Vec<Task>,
    serial: u32,
}
impl Preferences {
    fn path() -> Result<PathBuf, String> {
        std::env::var_os("LOCALAPPDATA")
            .map(|p| PathBuf::from(p).join("Gongxudao").join("assistant.json"))
            .ok_or_else(|| "找不到本地用户目录".to_string())
    }
    pub fn load() -> Self {
        let Ok(path) = Self::path() else {
            return Self::default();
        };
        if !path.exists() {
            return Self::starters();
        }
        Self::read(&path).unwrap_or_default()
    }
    pub fn starters() -> Self {
        let mut p = Self::default();
        let defaults:&[(&str,Plan,&str,&[&str])]=&[
            ("让序仔活起来",Plan::Idle(30),LIFE,&["island_status","calendar_get","weather_get","timer_get","pet_actions","pet_play","pet_react","pet_wander","pet_say"]),
            ("早安，岛主",Plan::Daily(8*60+30),"早晨好。看看今天的农历、节气和已有天气，以你自己的口吻和我打个招呼。只说一句有用的出门提醒，天气不可用时就说节气趣事，不编天气。",&["calendar_get","almanac_tips","weather_get","pet_say"]),
            ("陪我松松肩",Plan::Interval(50),"先确认我没有在用番茄钟专注，也没有正在和你互动。如果合适，就自己做一段轻松的伸展或运动，提醒我休息。只用动作，不用说话。不合适就安静跳过。",&["island_status","timer_get","pet_actions","pet_play"]),
            ("小伙伴的电量",Plan::Interval(60),"看看已连接设备的电量。只有明确低于 20% 时才简短提醒一次。如果取不到电量或电量充足，就安静跳过。",&["devices_get","pet_say"]),
            ("晚安，回窝啦",Plan::Daily(22*60+30),"看看我是否仍在专注或和你互动。如果没有，就回到自己的小窝，留一句轻松的晚安。有事忙时安静跳过。",&["timer_get","island_status","pet_home","pet_say"]),
        ];
        for &(name, plan, prompt, tools) in defaults {
            p.serial += 1;
            p.tasks.push(Task {
                id: p.serial,
                name: name.into(),
                plan,
                prompt: prompt.into(),
                tools: tools.iter().map(|&k| k.into()).collect(),
                provider: String::new(),
                enabled: false,
                last_day: 0,
                next: 0,
                status: String::new(),
            });
        }
        p
    }
    fn read(p: &Path) -> Option<Self> {
        if fs::metadata(p).ok()?.len() > 2 * 1024 * 1024 {
            return None;
        }
        let mut prefs: Self = serde_json::from_slice(&fs::read(p).ok()?).ok()?;
        let mut seen = std::collections::HashSet::new();
        prefs.tasks.retain(|t| {
            let (k, v) = t.plan.fields();
            t.id != 0
                && (!t.enabled || !t.provider.is_empty())
                && t.name.chars().count() <= 40
                && !t.name.contains('\0')
                && t.provider.len() < 64
                && !t.prompt.trim().is_empty()
                && !t.prompt.contains('\0')
                && t.prompt.chars().count() <= MAX_PROMPT
                && Plan::parse(k, &v) == Ok(t.plan)
                && seen.insert(t.id)
        });
        prefs.tasks.truncate(MAX_TASKS);
        Some(prefs)
    }
    fn write(&self, p: &Path) -> Result<(), String> {
        let root = p.parent().ok_or("设置路径无效")?;
        let io = |e: std::io::Error| format!("未能保存助手设置。{e}");
        fs::create_dir_all(root).map_err(io)?;
        let mut tmp = tempfile::NamedTempFile::new_in(root).map_err(io)?;
        tmp.write_all(&serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?)
            .map_err(io)?;
        tmp.as_file().sync_all().map_err(io)?;
        tmp.persist(p).map_err(|e| io(e.error))?;
        Ok(())
    }
    pub fn change<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut next = self.clone();
        let result = f(&mut next)?;
        next.write(&Self::path()?)?;
        *self = next;
        Ok(result)
    }
    pub fn task_mut(&mut self, id: u32) -> Result<&mut Task, String> {
        self.tasks
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or_else(|| "找不到该任务，请重新选择。".into())
    }
    pub fn edit(
        &mut self,
        id: u32,
        prompt: &str,
        plan: Plan,
        provider: &str,
        enabled: bool,
        now: Now,
    ) -> Result<u32, String> {
        let prompt = prompt.trim();
        if prompt.is_empty() || prompt.contains('\0') || prompt.chars().count() > MAX_PROMPT {
            return Err(format!("任务要求请填写 1 至 {MAX_PROMPT} 字。"));
        }
        if provider.is_empty() && enabled {
            return Err("请先选择可用的代理。".into());
        }
        let task = if id == 0 {
            if self.tasks.len() >= MAX_TASKS {
                return Err(format!("最多保存 {MAX_TASKS} 个任务。"));
            }
            loop {
                self.serial = self.serial.wrapping_add(1).max(1);
                if !self.tasks.iter().any(|t| t.id == self.serial) {
                    break;
                }
            }
            self.tasks.push(Task {
                id: self.serial,
                name: String::new(),
                prompt: String::new(),
                tools: Vec::new(),
                plan,
                provider: String::new(),
                enabled,
                last_day: 0,
                next: 0,
                status: String::new(),
            });
            self.tasks.last_mut().unwrap()
        } else {
            self.task_mut(id)?
        };
        let arm = task.provider.is_empty() || task.enabled != enabled || task.plan != plan;
        task.prompt = prompt.to_owned();
        task.plan = plan;
        task.provider = provider.to_owned();
        if arm {
            task.arm(enabled, now)
        }
        Ok(task.id)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn now(unix: u64, minute: u16) -> Now {
        Now {
            day: 20261220,
            unix,
            minute,
        }
    }
    #[test]
    fn daily_once_resume_and_interval_do_not_replay() {
        let mut p = Preferences::default();
        for plan in [Plan::Daily(540), Plan::Once(540), Plan::Interval(5)] {
            p.edit(0, "morning", plan, "offline", true, now(10, 538))
                .unwrap();
        }
        let mut n = now(2020, 540);
        for t in &mut p.tasks {
            assert!(t.due(n));
            t.claim(n);
            assert!(!t.due(n))
        }
        assert_eq!(p.tasks[2].next, 2110);
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("assistant.json");
        p.write(&path).unwrap();
        p.write(&path).unwrap();
        let q = Preferences::read(&path).unwrap();
        assert!(!q.tasks.iter().any(|t| t.due(n)));
        n.day += 1;
        assert!(q.tasks[0].due(n));
        assert!(!q.tasks[1].due(n));
        p.tasks[0].arm(false, n);
        assert!(!p.tasks[0].due(n));
        p.tasks[0].arm(true, n);
        assert!(!p.tasks[0].due(n));
    }
    #[test]
    fn starters_are_editable_opt_in_and_deleted_templates_stay_deleted() {
        let mut p = Preferences::starters();
        assert_eq!(p.tasks.len(), 5);
        assert!(p.tasks.iter().all(|t| !t.enabled));
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("assistant.json");
        p.write(&path).unwrap();
        let q = Preferences::read(&path).unwrap();
        assert_eq!(q.tasks.len(), 5);
        p.tasks.clear();
        p.write(&path).unwrap();
        assert!(Preferences::read(&path).unwrap().tasks.is_empty())
    }
    #[test]
    fn schedules_reject_invalid_numbers_and_damaged_plans() {
        for v in ["00:60", "１:34", "24:00", "10:3", "12:00:00"] {
            assert!(Plan::parse("daily", v).is_err())
        }
        for v in ["0", "43201", "-90"] {
            assert!(Plan::parse("interval", v).is_err())
        }
        assert_eq!(Plan::parse("daily", "9：05"), Ok(Plan::Daily(545)));
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("assistant.json");
        fs::write(&path,r#"{"tasks":[{"id":1,"prompt":"x","plan":{"interval":0},"provider":"a","enabled":true}]}"#).unwrap();
        assert!(Preferences::read(&path).unwrap().tasks.is_empty())
    }
}
