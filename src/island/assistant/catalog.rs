//! 工具的实际读取与操作。复用现有控制器、角色动作目录、时钟和本地消息中心。
use super::*;
use crate::{
    config::{follow::Motion, theme},
    notify::notifications as notes,
    pet::{behavior::Mode, character::choices},
    services::{
        calendar::guide::{Group, Guide},
        clipboard, cuju,
        tools::{integer, text, Access},
    },
};
use base64::Engine;
const FACES: [&str; 8] = ["平静", "喜", "怒", "哀", "乐", "惊", "恐", "悲"];
fn optional_int(a: &Value, k: &str, lo: i64, hi: i64, default: i64) -> Result<i64, String> {
    if a.get(k).is_some() {
        integer(a, k, lo, hi)
    } else {
        Ok(default)
    }
}
fn date(args: &Value) -> Result<Value, String> {
    let now = settings::clock();
    let mut date = [now.wYear, now.wMonth, now.wDay];
    if let Some(query) = args["date"].as_str() {
        let fields = query
            .split('-')
            .map(|s| s.parse::<u16>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "日期应为 YYYY-MM-DD")?;
        date = fields.try_into().map_err(|_| "日期应为 YYYY-MM-DD")?;
        if !(1901..=2100).contains(&date[0]) {
            return Err("农历查询支持 1901 至 2100 年。".into());
        }
    }
    let c = calendar::for_date(date[0], date[1], date[2]);
    if c.weekday.is_empty() {
        return Err("日期无效。".into());
    }
    Ok(
        json!({"local_time":Now::from(&now).label(),"date":c.date,"weekday":c.weekday,"lunar":c.lunar,"term":c.current_term,"festival":c.festival,"next_term":c.term_hint,"next_festival":c.festival_hint,"summary":c.compact_hint}),
    )
}
fn tips(args: &Value) -> Result<Value, String> {
    let as_json = |v: &calendar::guide::Story| json!({"name":v.name,"intro":v.lines,"tip":v.tip});
    if let Some(name) = args["name"].as_str() {
        return [Group::Terms, Group::Festivals]
            .into_iter()
            .flat_map(Group::stories)
            .find(|v| v.name == name)
            .map(as_json)
            .ok_or_else(|| "未收录此节气或节日。".into());
    }
    let t = settings::clock();
    let g = Guide::new((t.wYear, t.wMonth, t.wDay)).ok_or("今天暂无小贴士。")?;
    Ok(Value::Array(
        g.highlights
            .iter()
            .map(|h| json!({"date":h.date,"distance":h.distance,"story":as_json(h.story())}))
            .collect(),
    ))
}
fn scene(name: &str, variant: usize) -> Result<usize, String> {
    let items = choices();
    let first = items
        .iter()
        .position(|c| c.is_scene() && (c.name == name || c.title == name || c.key == name))
        .ok_or("找不到对应动作，请先查 pet_actions。")?;
    if variant == 0 {
        return Ok(first);
    }
    items
        .iter()
        .enumerate()
        .filter(|(_, c)| c.scene_id() == items[first].scene_id())
        .nth(variant - 1)
        .map(|(i, _)| i)
        .ok_or_else(|| "动作段号无效。".to_owned())
}
fn pref() -> Value {
    let p = settings::snapshot();
    json!({"theme":p.theme.name(),"speed":p.animation_speed,"zone":p.time_zone,"strength":p.drag_strength,"damping":p.drag_damping,"restitution":p.drag_restitution,
           "difficulty":p.cuju_difficulty.key(),"wind":p.cuju_wind,"auto":p.cuju_auto,"weather":p.weather_enabled,"clipboard":p.clipboard_enabled,
           "system_notifications":p.system_notifications_enabled,"face":p.follow.face.map_or("自动",|n|FACES[n]),"motions_off":p.follow.motions.disabled()})
}
fn save(p: settings::Settings) -> Result<(), String> {
    settings::save(p).map_err(|e| e.to_string())
}
fn face(s: &str) -> Result<usize, String> {
    FACES
        .iter()
        .position(|v| *v == s)
        .ok_or_else(|| "表情不存在。".into())
}
fn follow(p: &mut settings::Settings, a: &Value) -> Result<(), String> {
    if let Some(f) = a["face"].as_str() {
        p.follow.face = if f == "自动" { None } else { Some(face(f)?) }
    }
    if let Some(key) = a["motion"].as_str() {
        let (m, _) = Motion::ITEMS
            .iter()
            .copied()
            .find(|(_, name)| *name == key)
            .ok_or("没有这项微动作。")?;
        let enabled = a["enabled"].as_bool().ok_or("需要同时指定 enabled。")?;
        if p.follow.motions.enabled(m) != enabled {
            p.follow.motions.toggle(m)
        }
    } else if a.get("enabled").is_some() || a.get("face").is_none() {
        return Err("请指定表情或微动作。".into());
    }
    Ok(())
}
fn configure(a: &Value) -> Result<settings::Settings, String> {
    let mut p = settings::snapshot();
    if a.as_object().is_none_or(|m| m.is_empty()) {
        return Err("请指定要修改的选项。".into());
    }
    if let Some(t) = a["theme"].as_str() {
        p.theme = theme::Choice::parse(t).ok_or("未知主题。")?
    }
    if let Some(z) = a["zone"].as_str() {
        if !settings::time_zones().iter().any(|t| t.key == z) {
            return Err("系统时区不存在。".into());
        }
        p.time_zone = z.to_owned()
    }
    if let Some(v) = a["speed"].as_f64() {
        if !settings::SPEEDS.contains(&(v as f32)) {
            return Err(format!("可用倍速 {:?}", settings::SPEEDS));
        }
        p.animation_speed = v as f32;
    }
    if let Some(v) = a["strength"].as_f64() {
        if !settings::DRAG_STRENGTHS.contains(&(v as f32)) {
            return Err(format!("可用力度 {:?}", settings::DRAG_STRENGTHS));
        }
        p.drag_strength = v as f32
    }
    p.drag_damping = optional_int(a, "damping", 0, u32::MAX as i64, p.drag_damping as i64)? as u32;
    p.drag_restitution = optional_int(a, "restitution", 0, 100, p.drag_restitution as i64)? as u8;
    p.cuju_wind = optional_int(a, "wind", 0, settings::MAX_WIND as i64, p.cuju_wind as i64)? as u32;
    Ok(p)
}
impl Island {
    fn timer_report(&self) -> Value {
        self.time_card.as_ref().map_or_else(||json!({"state":"ready","completed":0,"minutes":settings::snapshot().pomodoro_minutes}),|w|w.report())
    }
    fn overview(&self, pet: &pet::Pet) -> Value {
        json!({"where":if pet.is_free()||pet.is_wandering()||pet.performing()||pet.announcing(){"岛外"}else{"小窗"},"mode":pet.mode_status(),"wandering":pet.is_wandering(),
        "collapsed":home::view().collapsed,"idle_seconds":self.assistant.idle_since.elapsed().as_secs(),"agent_busy":self.assistant.active.is_some()})
    }
    pub(super) fn context(&self, pet: &pet::Pet, scope: &Scope) -> Value {
        let mut v = json!({});
        for key in ["island_status", "calendar_get", "timer_get"] {
            if tools::find(key).is_ok_and(|t| scope.allows(t)) {
                v[key] = match key {
                    "island_status" => self.overview(pet),
                    "calendar_get" => date(&Value::Null).unwrap_or_default(),
                    _ => self.timer_report(),
                };
            }
        }
        v
    }
    unsafe fn window_tool(&mut self, page: &str, pet: &mut pet::Pet) -> Result<Value, String> {
        use settings_window::Page;
        match page {
            "chat" => self.open_chat(pet),
            "weather" | "calendar" | "timer" | "messages" | "clipboard" => {
                if home::view().collapsed {
                    self.toggle_home()
                }
                let (id, open) = match page {
                    "weather" => (
                        OPEN_WEATHER,
                        self.weather_card.as_ref().is_some_and(|w| w.visible()),
                    ),
                    "calendar" => (
                        OPEN_ALMANAC,
                        self.time_card
                            .as_ref()
                            .is_some_and(|w| w.visible_for(OPEN_ALMANAC)),
                    ),
                    "timer" => (
                        OPEN_POMODORO,
                        self.time_card
                            .as_ref()
                            .is_some_and(|w| w.visible_for(OPEN_POMODORO)),
                    ),
                    "messages" => (
                        OPEN_NOTIFICATIONS,
                        self.notices.as_ref().is_some_and(|w| w.visible()),
                    ),
                    _ => (
                        OPEN_CLIPBOARD,
                        self.clipboard_panel.as_ref().is_some_and(|w| w.visible()),
                    ),
                };
                if !open {
                    self.action(id, pet);
                }
            }
            _ => {
                let target = match page {
                    "general" => Page::General,
                    "theme" => Page::Theme,
                    "animation" => Page::Animation,
                    "clock" => Page::Clock,
                    "location" => Page::Weather,
                    "bluetooth" => Page::Bluetooth,
                    "tasks" => Page::Tasks,
                    "notices" => Page::Notifications,
                    "history" => Page::Clipboard,
                    "scores" => Page::Cuju,
                    _ => Page::General,
                };
                self.open_settings(Some(target));
                self.sync_mode(pet);
            }
        }
        Ok(json!({"page":page}))
    }

    pub(super) unsafe fn run_tool(
        &mut self,
        pet: &mut pet::Pet,
        scope: &Scope,
        key: &str,
        a: &Value,
    ) -> Result<Value, String> {
        let t = scope.check(key, a)?;
        let scheduled = matches!(scope, Scope::Habit { .. });
        if matches!(t.access, Access::Eyes) {
            return Err("请在对话中逐步处理屏幕。".into());
        }
        if matches!(
            key,
            "pet_follow" | "pet_play" | "pet_react" | "pet_home" | "pet_move" | "pet_wander"
        ) || key == "cuju_control" && matches!(a["action"].as_str(), Some("start" | "stop"))
        {
            if pet.announcing() || self.pet_drag.is_some() || pet.goal_pending() {
                return Err("正在通知、拖动或进球，动作暂时不可用。".into());
            }
            if scheduled && (pet.mode() != Mode::Follow || !pet.can_wander()) {
                return Err("序仔正在忙，跳过本次动作。".into());
            }
        }
        let act = a["action"].as_str().unwrap_or_default();
        match key {
            "island_status" => Ok(self.overview(pet)),
            "calendar_get" => date(a),
            "almanac_tips" => tips(a),
            "weather_get" => {
                let v = weather::view();
                Ok(json!({"available":v.current.is_some(),"stale":v.stale,
                "weather":v.current.as_ref().map(|c|json!({"sky":c.description,"celsius":c.temperature,"feels":c.feels,"humidity":c.humidity,"wind":c.wind})),
                "days":v.daily.iter().take(7).map(|d|json!({"weekday":d.weekday,"sky":d.description,"high":d.high,"low":d.low,"precipitation":d.precipitation})).collect::<Vec<_>>()}))
            }
            "devices_get" => Ok(
                json!({"devices":self.bluetooth_devices.iter().filter(|d|d.connected!=Some(false)).map(|d|json!({"type":format!("{:?}",d.kind),"percent":d.level,"connected":d.connected})).collect::<Vec<_>>()}),
            ),
            "messages_count" => {
                let s = notes::snapshot();
                Ok(json!({"total":s.messages.len(),"unread":s.unread}))
            }
            "clipboard_status" => {
                let s = clipboard::snapshot();
                Ok(json!({"enabled":clipboard::enabled(),"count":s.entries.len(),"bytes":s.bytes}))
            }
            "timer_get" => Ok(self.timer_report()),
            "timer_start" | "timer_control" => {
                if self.time_card.is_none() {
                    self.time_card = Some(time_cards::Window::new(self.hwnd)?)
                }
                let result = self
                    .time_card
                    .as_ref()
                    .unwrap()
                    .tool(key == "timer_start", a)?;
                self.sync_alarm(pet);
                Ok(result)
            }
            "cuju_scores" => {
                let s = cuju::snapshot();
                let limit = optional_int(a, "limit", 0, 100, 10)? as usize;
                Ok(
                    json!({"attempts":s.attempts,"goals":s.goals.len(),"last_100_goals":s.recent(),"metrics":s.metrics(),
                "records":s.goals.iter().rev().take(limit).map(|g|json!({"shot":g.shot,"time":g.time,"quality":g.grade(),"score":g.points(),"accuracy":g.accuracy,"bounces":g.bounces})).collect::<Vec<_>>()}),
                )
            }
            "pet_actions" => {
                let q = a["query"].as_str().unwrap_or_default();
                Ok(
                    json!({"actions":choices().iter().filter(|c|c.is_scene()&&[c.group,c.name,c.title,c.key].iter().any(|s|s.contains(q)))
                        .map(|c|json!({"group":c.group,"name":c.title,"clip":c.name,"key":c.key})).collect::<Vec<_>>()}),
                )
            }
            "pet_play" => {
                let idx = scene(
                    &text(a, "name")?,
                    optional_int(a, "variant", 1, 2, 0)? as usize,
                )?;
                pet.command(PET_CLIP_FIRST + idx);
                pet.tick();
                self.sync_mode(pet);
                Ok(json!({"playing":choices()[idx].name,"key":choices()[idx].key}))
            }
            "pet_follow" => {
                pet.command(PET_FOLLOW);
                pet.tick();
                self.sync_mode(pet);
                Ok(self.overview(pet))
            }
            "pet_wander" => {
                pet.tick();
                if !pet.request_wander() {
                    return Err("请在序仔站稳并跟随时再试。".into());
                }
                pet.tick();
                self.sync_mode(pet);
                if !pet.is_wandering() {
                    return Err("鼠标移动或模式已变，溜达已取消。".into());
                }
                Ok(self.overview(pet))
            }
            "pet_react" => {
                if pet.mode() != Mode::Follow {
                    return Err("仅在跟随模式中可以做表情。".into());
                }
                pet.react(face(&text(a, "face")?)?, 2.4);
                Ok(json!({"face":a["face"]}))
            }
            "pet_home" | "pet_move" => {
                let free = key == "pet_move" || a["where"] == "free";
                let at = if key == "pet_move" {
                    let xy = POINT {
                        x: integer(a, "x", -1000000, 1000000)? as i32,
                        y: integer(a, "y", -1000000, 1000000)? as i32,
                    };
                    let side = scale(pet::FREE_SIDE, dpi(self.hwnd));
                    Some(pet::clamp_free_position(
                        xy,
                        side,
                        monitor_work_for(pet::rect_of(xy, side)),
                    ))
                } else {
                    None
                };
                if pet.performing() || pet.mode() == Mode::Cuju {
                    pet.command(PET_FOLLOW)
                }
                if self.pet_free != free {
                    self.toggle_pet_free(pet)
                }
                if let Some(p) = at {
                    pet.stop_glide();
                    pet.set_free_position(Some(p));
                    pet.tick();
                    self.persist_pet(true, Some(p));
                }
                Ok(self.overview(pet))
            }
            "cuju_control" => {
                match act {
                    "start" => {
                        if pet.mode() != Mode::Cuju {
                            pet.command(PET_CUJU)
                        }
                        if pet.mode() != Mode::Cuju {
                            return Err("开局失败。".into());
                        }
                    }
                    "stop" => pet.cancel_cuju(),
                    "clear" => cuju::clear().map_err(|e| e.to_string())?,
                    _ => {
                        let mut p = settings::snapshot();
                        if let Some(l) = a["level"].as_str() {
                            p.cuju_difficulty = settings::Difficulty::ALL
                                .into_iter()
                                .find(|v| v.key() == l)
                                .ok_or("档位无效")?
                        }
                        if let Some(b) = a["auto"].as_bool() {
                            p.cuju_auto = b
                        }
                        p.cuju_wind = optional_int(
                            a,
                            "wind",
                            0,
                            settings::MAX_WIND as i64,
                            p.cuju_wind as i64,
                        )? as u32;
                        save(p)?;
                        self.sync_settings();
                    }
                }
                self.sync_mode(pet);
                Ok(
                    json!({"mode":pet.mode_status(),"difficulty":settings::snapshot().cuju_difficulty.key(),"wind":settings::snapshot().cuju_wind,"auto":settings::snapshot().cuju_auto}),
                )
            }
            "island_fold" => {
                if a["collapsed"] != home::view().collapsed {
                    self.toggle_home()
                }
                Ok(json!({"collapsed":home::view().collapsed}))
            }
            "window_hide" => {
                let page = text(a, "page")?;
                match page.as_str() {
                    "weather" => {
                        if let Some(w) = &self.weather_card {
                            w.hide()
                        }
                    }
                    "calendar" | "timer" => {
                        if let Some(w) = &self.time_card {
                            if w.visible_for(if page == "calendar" {
                                OPEN_ALMANAC
                            } else {
                                OPEN_POMODORO
                            }) {
                                w.hide()
                            }
                        }
                    }
                    "messages" => {
                        if let Some(w) = &self.notices {
                            w.hide()
                        }
                    }
                    "clipboard" => {
                        if let Some(w) = &self.clipboard_panel {
                            w.hide()
                        }
                    }
                    "chat" => {
                        if let Some(w) = &self.assistant.chat {
                            ShowWindow(w.hwnd, SW_HIDE);
                        }
                    }
                    "settings" => {
                        if let Some(w) = &self.panel {
                            w.hide()
                        }
                    }
                    _ => return Err("不支持的窗口。".into()),
                }
                Ok(json!({"hidden":page}))
            }
            "island_dock" => {
                use crate::config::dock::{Edge, Position};
                let edge = Edge::parse(&text(a, "edge")?).ok_or("未知停靠边。")?;
                let fraction = a["fraction"].as_f64().unwrap_or(0.5);
                if !(0.0..=1.0).contains(&fraction) {
                    return Err("位置比例应为 0 至 1。".into());
                }
                let r = dock::work_area(self.hwnd);
                let mut p = settings::snapshot();
                p.dock = Some(Position {
                    edge,
                    fraction,
                    monitor_x: r.left + (r.right - r.left) / 2,
                    monitor_y: r.top + (r.bottom - r.top) / 2,
                });
                save(p)?;
                self.layout();
                self.follow_panels();
                pet.tick();
                Ok(json!({"edge":edge.name(),"fraction":fraction}))
            }
            "window_show" => self.window_tool(&text(a, "page")?, pet),
            "settings_get" => Ok(pref()),
            "settings_options" => {
                let query = a["zone_query"].as_str().unwrap_or_default().to_lowercase();
                let zones: Vec<_> = settings::time_zones()
                    .iter()
                    .filter(|z| {
                        z.key.to_lowercase().contains(&query)
                            || z.label.to_lowercase().contains(&query)
                    })
                    .map(|z| json!({"name":z.key,"label":z.label}))
                    .collect();
                Ok(
                    json!({"speeds":settings::SPEEDS,"strengths":settings::DRAG_STRENGTHS,"maximum_wind":settings::MAX_WIND,"zones":zones}),
                )
            }
            "settings_set" | "pet_preferences" => {
                let p = if key == "settings_set" {
                    configure(a)?
                } else {
                    let mut p = settings::snapshot();
                    follow(&mut p, a)?;
                    p
                };
                save(p.clone())?;
                pet.apply_follow(p.follow);
                pet.set_playback_speed(p.animation_speed);
                self.refresh_theme(pet);
                self.sync_settings();
                self.layout();
                if key == "settings_set" {
                    Ok(pref())
                } else {
                    Ok(json!({"updated":true}))
                }
            }
            "island_reset" => {
                self.action(RESET_HOME, pet);
                Ok(json!({"reset":settings::snapshot().dock.is_none()}))
            }
            "weather_control" => {
                if act == "refresh" {
                    self.weather.request()
                } else {
                    self.weather.disable()?
                }
                Ok(json!({"requested":act}))
            }
            "devices_refresh" => Ok(json!({"requested":self.bluetooth.refresh()})),
            "notification_source" => {
                match act {
                    "open" => self.open_settings(Some(settings_window::Page::Notifications)),
                    "disable" => {
                        self.system_notices.disable();
                        self.sync_sources();
                    }
                    _ => {}
                }
                Ok(
                    json!({"enabled":settings::snapshot().system_notifications_enabled,"status":self.system_notices.status}),
                )
            }
            "messages_read" => {
                let s = notes::snapshot();
                let limit = optional_int(a, "limit", 1, 20, 5)? as usize;
                let id = optional_int(a, "id", 1, i64::MAX, 0)? as u64;
                Ok(
                    json!({"messages":s.messages.iter().filter(|m|id==0||m.id==id).take(limit)
                .map(|m|json!({"id":m.id,"source":m.source,"title":m.title,"body":summary(&m.body,if id==0{460}else{6000}),"unread":m.unread})).collect::<Vec<_>>()}),
                )
            }
            "messages_mark" => {
                if a["all"] == true {
                    notes::read_all()
                } else {
                    notes::read(integer(a, "id", 1, i64::MAX)? as u64);
                }
                self.notices_changed();
                Ok(json!({"unread":notes::snapshot().unread}))
            }
            "clipboard_read" => {
                let s = clipboard::snapshot();
                let limit = optional_int(a, "limit", 1, 10, 3)? as usize;
                let id = optional_int(a, "id", 1, i64::MAX, 0)? as u64;
                Ok(
                    json!({"items":s.entries.iter().filter(|e|id==0||e.id==id).take(limit).map(|e|match &*e.content{
                    clipboard::Content::Text(t)=>json!({"id":e.id,"text":summary(t,if id==0{500}else{6000})}),
                    clipboard::Content::Image{width,height,..}=>json!({"id":e.id,"type":"image","width":width,"height":height})
                }).collect::<Vec<_>>()}),
                )
            }
            "clipboard_control" => {
                match act {
                    "clear" => clipboard::clear(),
                    "copy" => clipboard::copy_entry(integer(a, "id", 1, i64::MAX)? as u64)?,
                    "remove" => {
                        let id = integer(a, "id", 1, i64::MAX)? as u64;
                        if !clipboard::snapshot().entries.iter().any(|e| e.id == id) {
                            return Err("该记录不存在。".into());
                        }
                        clipboard::remove(id)
                    }
                    _ => {
                        let enabled = act == "enable";
                        let mut p = settings::snapshot();
                        p.clipboard_enabled = enabled;
                        save(p)?;
                        clipboard::set_enabled(enabled)
                    }
                }
                self.clipboard_changed();
                if matches!(act, "clear" | "remove") {
                    if let Some(warning) = clipboard::snapshot().warning {
                        return Err(warning.into());
                    }
                } else if matches!(act, "enable" | "disable") {
                    if let Some(w) = self.clipboard_panel.as_ref().filter(|w| w.visible()) {
                        InvalidateRect(w.hwnd, null(), 0);
                    }
                    let toggle = self.child(CLIPBOARD_TOGGLE);
                    if !toggle.is_null() {
                        InvalidateRect(toggle, null(), 0);
                    }
                }
                Ok(
                    json!({"count":clipboard::snapshot().entries.len(),"enabled":clipboard::enabled()}),
                )
            }
            "pet_say" => {
                let id = self.send_letter(
                    a["title"].as_str().unwrap_or("序仔的来信"),
                    &text(a, "text")?,
                )?;
                Ok(json!({"message_id":id}))
            }
            "system_notice" => {
                let id = notes::submit(notes::Request {
                    source: "共序岛工具".into(),
                    title: text(a, "title")?,
                    body: text(a, "text")?,
                    key: None,
                })
                .map_err(String::from)?;
                self.poll_notifications(pet);
                Ok(json!({"id":id}))
            }
            "screen_capture" => {
                let image = self.capture_island(pet)?;
                Ok(
                    json!({"width":image.width,"height":image.height,"base64":base64::engine::general_purpose::STANDARD.encode(image.png()?)}),
                )
            }
            "agent_ask" => {
                self.start_request(pet, text(a, "prompt")?, None, false)?;
                Ok(json!({"submitted":true}))
            }
            "agent_stop" => {
                self.cancel_request();
                Ok(json!({"stopping":self.assistant.active.is_some()}))
            }
            "task_list" | "task_save" | "task_control" | "task_run" | "provider_set"
            | "provider_list" => self.task_command(pet, key, a),
            _ => Err("此工具没有可用的处理器。".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tools_resolve_all_scene_variants_without_mixing_face_tracks() {
        let list = choices();
        let mut count = 0;
        for (idx, c) in list.iter().enumerate().filter(|(_, c)| c.is_scene()) {
            assert_eq!(scene(c.key, 0), Ok(idx));
            let a = scene(c.title, 1).unwrap();
            let b = scene(c.title, 2).unwrap();
            assert_ne!(a, b);
            assert_eq!(list[a].scene_id(), c.scene_id());
            assert_eq!(list[b].scene_id(), c.scene_id());
            count += 1;
        }
        assert_eq!(count, 80);
    }
    #[test]
    fn query_dates_and_micro_settings() {
        assert!(date(&json!({"date":"2025-02-29"})).is_err());
        assert!(tips(&json!({"name":"冬至"})).is_ok());
        let mut p = settings::Settings::default();
        for (m, key) in Motion::ITEMS {
            for val in [false, false, true] {
                follow(&mut p, &json!({"motion":key,"enabled":val})).unwrap();
                assert_eq!(p.follow.motions.enabled(m), val);
            }
        }
    }
}
