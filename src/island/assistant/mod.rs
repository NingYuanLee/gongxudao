//! 序仔的自然语言入口、请求生命周期、任务授权和本机 CLI 分发。业务只在 UI 线程执行。
use super::*;
use crate::{
    config::assistant::{self as plan, Now, Plan, Preferences, Task},
    services::{
        agent::{self, Response, Scope},
        island_server::Server,
        tools,
    },
};
use serde_json::{json, Value};
use std::{
    collections::{HashSet, VecDeque},
    time::{Duration, Instant},
};
mod catalog;
mod chat;
mod desktop;
mod dialog;
mod session;
mod tasks;
#[cfg(test)]
mod tests;
pub(super) use dialog::PROMPT as TASK_PROMPT;
pub(super) use dialog::{
    CHAT_CLEAR, CHAT_SEND, CHAT_STOP, CHAT_TASKS, EDIT_CANCEL, EDIT_RUN, EDIT_SAVE,
};
use session::Active;
pub(super) use tasks::{task_list_proc, task_row, task_summary};
pub(super) use tasks::{ADD_TASK, PROBE, PROVIDERS, TASK_LIST, TASK_STATUS};

fn summary(s: &str, limit: usize) -> String {
    let mut chars = s.chars();
    let mut out: String = chars.by_ref().take(limit).collect();
    if chars.next().is_some() {
        out.push('…')
    }
    out
}
fn excerpt(s: &str) -> String {
    let plain = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let v = plain.trim_matches(['*', '#', ' ']);
    if v.chars().count() <= 44 {
        return v.to_owned();
    }
    if let Some(first) = v
        .split_inclusive(['。', '！', '？'])
        .next()
        .filter(|s| (6..=44).contains(&s.chars().count()))
    {
        return first.to_owned();
    }
    summary(v, 42)
}
#[derive(Default)]
struct Transcript {
    messages: VecDeque<(String, String)>,
    provider: String,
}
impl Transcript {
    fn push(&mut self, prompt: &str, reply: &str) {
        self.messages
            .push_back((prompt.to_owned(), reply.to_owned()));
        while self.messages.len() > 6 {
            self.messages.pop_front();
        }
    }
}
pub(super) struct Assistant {
    prefs: Preferences,
    deleted_task: Option<(usize, Task)>,
    providers: Vec<agent::Provider>,
    probe: Option<std::sync::mpsc::Receiver<Vec<agent::Provider>>>,
    server: Option<Server>,
    server_error: Option<String>,
    chat: Option<dialog::Form>,
    editor: Option<dialog::Form>,
    active: Option<Active>,
    history: Transcript,
    status: String,
    letters: VecDeque<String>,
    queued: VecDeque<(u32, Option<Instant>)>,
    idle_since: Instant,
    last: Option<(i32, i32)>,
    fired: HashSet<u32>,
    scan: Instant,
    last_plan: Option<u64>,
    recent: VecDeque<(String, String)>,
}
impl Assistant {
    pub fn new() -> Self {
        Self {
            prefs: Preferences::load(),
            deleted_task: None,
            providers: Vec::new(),
            probe: None,
            server: None,
            server_error: None,
            chat: None,
            editor: None,
            active: None,
            history: Transcript::default(),
            status: String::new(),
            letters: VecDeque::new(),
            queued: VecDeque::new(),
            idle_since: Instant::now(),
            last: None,
            fired: HashSet::new(),
            scan: Instant::now(),
            last_plan: None,
            recent: VecDeque::new(),
        }
    }
    pub fn listen(&mut self, hwnd: HWND) {
        match Server::start(hwnd) {
            Ok(server) => self.server = Some(server),
            Err(e) => self.server_error = Some(e),
        }
    }
    fn detect(&mut self) {
        self.apply_inventory(agent::detect());
    }
    fn apply_inventory(&mut self, items: Vec<agent::Provider>) {
        self.probe = None;
        self.providers = items;
        if self.prefs.provider.is_empty() {
            if let Some(p) = self.providers.iter().find(|p| !p.launcher) {
                self.prefs.provider = p.id.to_owned()
            }
        }
    }
    fn provider(&mut self, task: Option<&Task>) -> Result<agent::Provider, String> {
        if self.providers.is_empty() {
            self.detect()
        }
        let id = task
            .map(|t| &t.provider)
            .filter(|id| !id.is_empty())
            .unwrap_or(&self.prefs.provider);
        let p = self.providers.iter().find(|p| p.id == id).ok_or_else(|| {
            if id.is_empty() {
                "没有找到可用的代理，请在设置中检测本机命令行。".to_owned()
            } else {
                format!("找不到已选的代理 {id}，请刷新或重新选择。")
            }
        })?;
        if p.launcher {
            return Err(p.unavailable().into());
        }
        Ok(p.clone())
    }
    fn idle_sample(&mut self, position: Option<(i32, i32)>) {
        if position.is_none() || self.last != position {
            self.idle_since = Instant::now();
            self.last = position;
            self.fired.clear();
            self.queued.retain(|(_, epoch)| epoch.is_none());
            if let Some(active) = self.active.as_ref().filter(|a| a.idle.is_some()) {
                active.stop();
            }
        }
    }
    fn due(&mut self, now: Now) -> Vec<(u32, Option<Instant>)> {
        let mut list = Vec::new();
        if self.last_plan == Some(now.unix) {
            return list;
        }
        self.last_plan = Some(now.unix);
        for t in &self.prefs.tasks {
            if !t.enabled {
                continue;
            }
            if let Plan::Idle(seconds) = t.plan {
                if self.last.is_some()
                    && self.idle_since.elapsed().as_secs() >= u64::from(seconds)
                    && !self.fired.contains(&t.id)
                {
                    list.push((t.id, Some(self.idle_since)));
                }
            } else if t.due(now) {
                list.push((t.id, None))
            }
        }
        list
    }
    fn forget_task(&mut self, id: u32) {
        self.queued.retain(|&(k, _)| k != id);
        self.fired.remove(&id);
        if let Some(a) = &self.active {
            if a.task.as_ref().is_some_and(|t| t.id == id) {
                a.stop()
            }
        }
    }
}

impl Island {
    pub(super) unsafe fn assistant_ipc(&mut self, pet: &mut pet::Pet) {
        let Some(req) = self
            .assistant
            .server
            .as_ref()
            .and_then(|s| s.rx.try_recv().ok())
        else {
            return;
        };
        let result = if req.expires < Instant::now() {
            Err("主岛正忙，本次请求已过期。".into())
        } else {
            let key = req.body["tool"].as_str().unwrap_or_default();
            self.run_tool(pet, &Scope::Local, key, &req.body["args"])
        };
        let reply = match result {
            Ok(v) => json!({"ok":true,"result":v}),
            Err(e) => json!({"ok":false,"error":e}),
        };
        let _ = req.reply.send(reply);
    }
    unsafe fn send_letter(&mut self, title: &str, body: &str) -> Result<u64, String> {
        let id =
            crate::notify::notifications::record_letter(summary(title, 64), summary(body, 16000))?;
        let pending = &mut self.assistant.letters;
        if pending.len() >= 8 {
            pending.pop_front();
        }
        pending.push_back(excerpt(body));
        self.notices_changed();
        Ok(id)
    }
    pub(super) unsafe fn assistant_frame(&mut self, pet: &mut pet::Pet) {
        // 复用角色本帧取得的指针采样，短暂移动后又回到原点也算重新开始等待。
        if self.assistant.last.is_some() && self.assistant.last != Some(pet.sampled_pointer()) {
            self.assistant.idle_sample(Some(pet.sampled_pointer()));
        }
        if !self.assistant.letters.is_empty()
            && !pet.announcing()
            && self.pet_drag.is_none()
            && !pet.goal_pending()
            && pet.mode() == pet::behavior::Mode::Follow
            && !pet.performing()
        {
            let caption = self.assistant.letters.pop_front().unwrap();
            pet.show_letter(caption);
            self.sync_mode(pet);
        }
    }
    unsafe fn start_request(
        &mut self,
        pet: &mut pet::Pet,
        prompt: String,
        task: Option<Task>,
        test: bool,
    ) -> Result<(), String> {
        if self.assistant.active.is_some() {
            return Err("序仔正忙，请等它回复或先点停止。".into());
        }
        if prompt.trim().is_empty()
            || prompt.chars().count() > plan::MAX_PROMPT
            || prompt.contains('\0')
        {
            return Err("请输入 1 至 3000 字的要求。".into());
        }
        let provider = self.assistant.provider(task.as_ref())?;
        let mut active = Active::new(provider, prompt, task, test);
        active.context = self.context(pet, &active.scope);
        if active.task.is_none() {
            let h = &mut self.assistant.history;
            if h.provider == active.provider.id {
                active.context["recent"] = json!(h
                    .messages
                    .iter()
                    .rev()
                    .take(3)
                    .map(|(q, a)| json!({"user":summary(q,480),"reply":summary(a,800)}))
                    .collect::<Vec<_>>());
            } else {
                *h = Transcript {
                    provider: active.provider.id.to_owned(),
                    ..Default::default()
                }
            }
        } else {
            if !test && matches!(active.task.as_ref().map(|t| t.plan), Some(Plan::Idle(_))) {
                active.idle = Some(self.assistant.idle_since)
            }
            active.context["last_choices"] = json!(self
                .assistant
                .recent
                .iter()
                .filter(|(k, _)| tools::find(k).is_ok_and(|t| active.scope.allows(t)))
                .collect::<Vec<_>>());
        }
        active.ask(self.hwnd)?;
        self.assistant.status = format!("正在思考 · {}", active.provider.name);
        self.assistant.active = Some(active);
        self.refresh_chat();
        Ok(())
    }
    pub(super) unsafe fn cancel_request(&mut self) {
        if let Some(a) = &self.assistant.active {
            a.stop();
            self.assistant.status = "正在停止…".to_owned();
            self.refresh_chat()
        }
    }
    unsafe fn finish_request(&mut self, active: Active, result: Result<Option<String>, String>) {
        let result = match result {
            Ok(Some(_))
                if active
                    .task
                    .as_ref()
                    .is_some_and(|t| !t.tools.iter().any(|k| k == "pet_say")) =>
            {
                Ok(None)
            }
            other => other,
        };
        let cancelled = active.cancelled();
        let mut status = if cancelled {
            "已停止".into()
        } else {
            match &result {
                Ok(None) if active.sent => "已递信".into(),
                Ok(None) if active.acted => "已行动".into(),
                Ok(None) => "静静陪伴".into(),
                Ok(Some(_)) => "已回复".into(),
                Err(e) => summary(e, 72),
            }
        };
        if let Some(task) = &active.task {
            if !active.test {
                let label = format!("{} · {}", Now::clock().label(), status);
                let saved = self.assistant.prefs.change(|p| {
                    p.task_mut(task.id)?.status = label;
                    Ok(())
                });
                if saved.is_err() {
                    status = "记录已变更，未写入状态".into()
                }
                self.refresh_tasks();
            } else if let Some(form) = &self.assistant.editor {
                form.set_run_result(&status)
            } else {
                self.set(
                    TASK_STATUS,
                    &format!("{} · 试跑结果  {status}", task.label()),
                );
            }
        }
        if !cancelled {
            match &result {
                Ok(Some(reply)) if !active.sent => {
                    let title = active
                        .task
                        .as_ref()
                        .map_or_else(|| "序仔的来信".to_owned(), Task::label);
                    let _ = self.send_letter(&title, reply);
                }
                _ => {}
            }
        }
        if active.task.is_none() {
            let reply = if cancelled {
                "已停止，没有继续操作。".to_owned()
            } else {
                match result {
                    Ok(Some(s)) => s,
                    Ok(None) if active.acted => "动作已开始。".to_owned(),
                    Ok(None) if active.sent => active
                        .steps
                        .last()
                        .and_then(|s| s["args"]["text"].as_str())
                        .unwrap_or("回信已放在消息里。")
                        .to_owned(),
                    Ok(None) => "我在这儿。".to_owned(),
                    Err(e) => e,
                }
            };
            self.assistant.history.push(&active.prompt, &reply);
        }
        self.assistant.status = status;
        self.refresh_chat();
    }
    pub(super) unsafe fn assistant_ready(&mut self, pet: &mut pet::Pet) {
        self.collect_providers();
        if let Some(at) = self.assistant.active.as_ref().and_then(|a| a.refresh_after) {
            if Instant::now() < at {
                return;
            }
            let mut a = self.assistant.active.take().unwrap();
            a.refresh_after = None;
            if a.cancelled() {
                self.finish_request(a, Err("已停止。".into()));
                return;
            }
            match self
                .refresh_screen(pet, &mut a)
                .and_then(|_| a.ask(self.hwnd))
            {
                Ok(()) => self.assistant.active = Some(a),
                Err(e) => self.finish_request(a, Err(e)),
            }
            return;
        }
        let Some(result) = self.assistant.active.as_mut().and_then(Active::poll) else {
            return;
        };
        let mut a = self.assistant.active.take().unwrap();
        if a.idle.is_some() {
            self.observe_pointer();
        }
        let done = if a.cancelled()
            || a.idle
                .is_some_and(|start| start != self.assistant.idle_since)
        {
            a.stop();
            Err("静止已结束。".into())
        } else {
            match result {
                Ok(Response::Text(s)) => Ok(Some(s)),
                Ok(Response::Silent) => Ok(None),
                Err(e) => Err(e),
                Ok(Response::Call(key, args)) => {
                    let step = (|| -> Result<bool, String> {
                        a.check(&key, &args)?;
                        let output = if matches!(key.as_str(), "screen_view" | "desktop_step") {
                            self.visual_step(pet, &mut a, &key, &args)?
                        } else {
                            match self.run_tool(pet, &a.scope, &key, &args) {
                                Ok(out) => out,
                                Err(e) => {
                                    a.record(&key, args.clone(), Err(e));
                                    a.ask(self.hwnd)?;
                                    return Ok(true);
                                }
                            }
                        };
                        if matches!(key.as_str(), "pet_play" | "pet_react" | "pet_wander") {
                            let r = &mut self.assistant.recent;
                            r.push_back((key.clone(), args.to_string()));
                            if r.len() > 5 {
                                r.pop_front();
                            }
                        }
                        a.record(&key, args.clone(), Ok(output));
                        if a.sent
                            || (a.acted
                                && matches!(key.as_str(), "pet_wander" | "pet_play" | "pet_react"))
                        {
                            return Ok(false);
                        }
                        if a.refresh_after.is_none() {
                            a.ask(self.hwnd)?;
                        }
                        Ok(true)
                    })();
                    match step {
                        Ok(true) => {
                            let label = tools::find(&key).map_or("处理请求", |t| t.title);
                            self.assistant.status = format!("{} · 第 {} 步", label, a.steps.len());
                            self.assistant.active = Some(a);
                            self.refresh_chat();
                            return;
                        }
                        Ok(false) => Ok(None),
                        Err(e) => Err(e),
                    }
                }
            }
        };
        self.finish_request(a, done)
    }
    unsafe fn observe_pointer(&mut self) {
        let mut p = POINT::default();
        let at = (GetCursorPos(&mut p) != 0).then_some((p.x, p.y));
        self.assistant.idle_sample(at);
    }
    pub(super) unsafe fn poll_tasks(&mut self, pet: &mut pet::Pet) {
        self.assistant_ipc(pet);
        self.observe_pointer();
        self.assistant_ready(pet);
        self.schedule(pet);
    }
    unsafe fn schedule(&mut self, pet: &mut pet::Pet) {
        if self.assistant.scan.elapsed() < Duration::from_millis(400) {
            return;
        }
        self.assistant.scan = Instant::now();
        if self.assistant.prefs.tasks.iter().any(|t| t.enabled) {
            let now = Now::clock();
            let due = self.assistant.due(now);
            if !due.is_empty() {
                // 先持久化“已领取”，再启动外部进程，避免崩溃或重启重复提交。
                let saved = self.assistant.prefs.change(|p| {
                    for &(id, _) in &due {
                        p.task_mut(id)?.claim(now)
                    }
                    Ok(())
                });
                if let Err(e) = saved {
                    self.set(TASK_STATUS, &e);
                    return;
                }
                for (id, epoch) in due {
                    if epoch.is_some() {
                        self.assistant.fired.insert(id);
                    }
                    if !self.assistant.queued.iter().any(|(k, _)| *k == id)
                        && !self
                            .assistant
                            .active
                            .as_ref()
                            .and_then(|a| a.task.as_ref())
                            .is_some_and(|t| t.id == id)
                    {
                        self.assistant.queued.push_back((id, epoch))
                    }
                }
                self.refresh_tasks();
            }
        }
        if self.assistant.active.is_some()
            || self.assistant.probe.is_some() && self.assistant.providers.is_empty()
            || self.pet_drag.is_some()
            || pet.announcing()
            || self.assistant.editor.as_ref().is_some_and(|f| f.visible())
            || self.assistant.chat.as_ref().is_some_and(|f| {
                f.visible()
                    && (GetForegroundWindow() == f.hwnd
                        || GetWindowTextLengthW(f.control(dialog::CHAT_INPUT)) > 0)
            })
        {
            return;
        }
        let Some((id, epoch)) = self.assistant.queued.pop_front() else {
            return;
        };
        if epoch.is_some_and(|s| s != self.assistant.idle_since) {
            return;
        }
        let Some(t) = self
            .assistant
            .prefs
            .tasks
            .iter()
            .find(|t| t.id == id)
            .cloned()
        else {
            return;
        };
        if let Err(e) = self.start_request(pet, t.prompt.clone(), Some(t), false) {
            let _ = self.assistant.prefs.change(|p| {
                p.task_mut(id)?.status = format!("{} · {}", Now::clock().label(), summary(&e, 72));
                Ok(())
            });
            self.refresh_tasks();
        }
    }
}
