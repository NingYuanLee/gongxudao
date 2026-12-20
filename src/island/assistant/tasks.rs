//! 设置中的任务清单。每一行按持久化 ID 分发，避免排序和后台更新时操作到另一条。
use super::*;
use crate::commands::TASK_EVENT;
use std::cell::Cell;
use windows_sys::Win32::UI::Shell::DefSubclassProc;

pub(in crate::island) const PROVIDERS: usize = 270;
pub(in crate::island) const PROBE: usize = 271;
pub(in crate::island) const ADD_TASK: usize = 272;
pub(in crate::island) const TASK_LIST: usize = 273;
pub(in crate::island) const TASK_STATUS: usize = 274;
pub(in crate::island) const TASK_TOGGLE: usize = 275;
pub(in crate::island) const TASK_EDIT: usize = 276;
pub(in crate::island) const TASK_DELETE: usize = 277;
pub(in crate::island) const TASK_TEST: usize = 278;

thread_local! {
    static TOTAL:Cell<(usize,usize)>=const{Cell::new((0,0))};
    static PRESSED:Cell<(usize,u32)>=const{Cell::new((0,0))};
}
pub(in crate::island) fn task_summary() -> String {
    let (n, enabled) = TOTAL.get();
    if n == 0 {
        "还没有定时任务".to_owned()
    } else {
        format!("定时任务   {enabled} / {n} 已开启")
    }
}
unsafe fn target(list: HWND, point: LPARAM) -> (usize, u32) {
    let hit = SendMessageW(list, LB_ITEMFROMPOINT, 0, point);
    if (hit >> 16) != 0 {
        return (0, 0);
    }
    let i = (hit & 65535) as usize;
    let mut r = RECT::default();
    if SendMessageW(list, LB_GETITEMRECT, i, (&mut r as *mut RECT) as isize) < 0 {
        return (0, 0);
    }
    let x = point as i16 as i32;
    if (point >> 16) as i16 as i32 >= r.bottom || x < 0 || x >= r.right {
        return (0, 0);
    }
    let distance = (r.right - x) * 96 / dpi(list) as i32;
    let kind = match distance {
        1..=44 => TASK_DELETE,
        45..=88 => TASK_EDIT,
        89..=136 => TASK_TEST,
        137..=192 => TASK_TOGGLE,
        _ => 0,
    };
    let id = (SendMessageW(list, LB_GETITEMDATA, i, 0) as usize >> 1) as u32;
    (kind, id)
}
pub(in crate::island) unsafe extern "system" fn task_list_proc(
    list: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    owner: usize,
) -> LRESULT {
    let post = |act: usize, id: u32| {
        if id != 0 && act != 0 {
            PostMessageW(owner as HWND, TASK_EVENT, act, id as isize);
        }
    };
    match msg {
        WM_LBUTTONDOWN => PRESSED.set(target(list, lp)),
        WM_LBUTTONUP => {
            let at = target(list, lp);
            if PRESSED.replace((0, 0)) == at {
                post(at.0, at.1)
            }
        }
        WM_LBUTTONDBLCLK => {
            let (act, id) = target(list, lp);
            if act == 0 {
                post(TASK_EDIT, id)
            }
        }
        WM_KEYDOWN if matches!(wp as u16, VK_RETURN | VK_SPACE | VK_DELETE) => {
            if lp & (1 << 30) != 0 {
                return 0;
            } // 长按 Delete 或空格不连删、不反复切换。
            let n = SendMessageW(list, LB_GETCURSEL, 0, 0);
            if n >= 0 {
                let id = SendMessageW(list, LB_GETITEMDATA, n as usize, 0) as usize >> 1;
                post(
                    if wp == VK_RETURN as usize {
                        TASK_EDIT
                    } else if wp == VK_DELETE as usize {
                        TASK_DELETE
                    } else {
                        TASK_TOGGLE
                    },
                    id as u32,
                );
            }
            return 0;
        }
        WM_CANCELMODE | WM_CAPTURECHANGED => PRESSED.set((0, 0)),
        _ => {}
    }
    DefSubclassProc(list, msg, wp, lp)
}
pub(in crate::island) unsafe fn task_row(item: &DRAWITEMSTRUCT) {
    if item.itemID == u32::MAX {
        return;
    }
    let list = item.hwndItem;
    let d = dpi(list);
    let r = item.rcItem;
    let dc = item.hDC;
    let (fill, _) = panel::row_color(item);
    panel::solid(dc, r, fill);
    let id = item.itemID as usize;
    let len = SendMessageW(list, LB_GETTEXTLEN, id, 0);
    if !(1..=1024).contains(&len) {
        return;
    }
    let mut buf = vec![0u16; len as usize + 1];
    SendMessageW(list, LB_GETTEXT, id, buf.as_mut_ptr() as isize);
    let raw = String::from_utf16_lossy(&buf[..len as usize]);
    let (name, description) = raw.split_once('\t').unwrap_or((&raw, ""));
    let w = (r.right - r.left) * 96 / d as i32;
    let col = |x, y, width, height| {
        let mut p = rect(d, x, y, width, height);
        p.left += r.left;
        p.right += r.left;
        p.top += r.top;
        p.bottom += r.top;
        p
    };
    let enabled = item.itemData & 1 != 0;
    panel::label(
        dc,
        d,
        col(3, 5, w - 203, 23),
        name,
        (14, 600, panel::primary()),
        DT_LEFT,
    );
    panel::label(
        dc,
        d,
        col(3, 28, w - 203, 22),
        description,
        (12, 400, panel::secondary()),
        DT_LEFT,
    );
    let bg = if enabled {
        panel::tone(0x24ac5d, 0x31bc6b)
    } else {
        panel::tone(0xc6c7cc, 0x54555c)
    };
    rounded(dc, col(w - 184, 16, 41, 24), scale(24, d), bg, bg);
    rounded(
        dc,
        col(if enabled { w - 165 } else { w - 182 }, 18, 20, 20),
        scale(20, d),
        0xffffff,
        0xffffff,
    );
    for (offset, s, color) in [
        (134, "试跑", panel::secondary()),
        (88, "编辑", panel::accent()),
        (44, "删除", panel::danger()),
    ] {
        panel::label(
            dc,
            d,
            col(w - offset, 12, 44, 32),
            s,
            (13, 500, color),
            DT_CENTER,
        )
    }
    let y = r.bottom - scale(1, d).max(1);
    panel::solid(dc, RECT { top: y, ..r }, panel::separator());
}
pub(super) struct Draft {
    pub id: u32,
    pub name: String,
    pub plan: Plan,
    pub prompt: String,
    pub tools: Vec<String>,
    pub provider: String,
    pub enabled: bool,
}
impl Draft {
    pub fn from_task(t: Option<&Task>, default: &str) -> Self {
        if let Some(t) = t {
            Self {
                id: t.id,
                name: t.label(),
                plan: t.plan,
                prompt: t.prompt.clone(),
                tools: t.tools.clone(),
                provider: if t.provider.is_empty() {
                    default.into()
                } else {
                    t.provider.clone()
                },
                enabled: t.enabled,
            }
        } else {
            Self {
                id: 0,
                name: String::new(),
                plan: Plan::Idle(30),
                prompt: plan::LIFE.into(),
                tools: tools::ALL
                    .iter()
                    .filter(|t| t.access == tools::Access::Daily)
                    .map(|t| t.name.to_owned())
                    .collect(),
                provider: default.into(),
                enabled: false,
            }
        }
    }
    pub fn apply(self, p: &mut Preferences) -> Result<u32, String> {
        let title = self.name.trim();
        if title.is_empty() || title.chars().count() > 40 || title.chars().any(char::is_control) {
            return Err("请填写 1 至 40 字的任务名称。".into());
        }
        let mut allowed = Vec::new();
        for key in self.tools {
            let t = tools::find(&key)?;
            if !t.scheduled() {
                return Err(format!("{} 只能当面确认，不能加入定时任务。", t.title));
            }
            if !allowed.contains(&key) {
                allowed.push(key);
            }
        }
        let id = p.edit(
            self.id,
            &self.prompt,
            self.plan,
            &self.provider,
            self.enabled,
            Now::clock(),
        )?;
        let task = p.task_mut(id)?;
        task.name = title.into();
        task.tools = allowed;
        task.status.clear();
        Ok(id)
    }
}
pub(super) unsafe fn combo(hwnd: HWND, text: &str) {
    SendMessageW(hwnd, CB_ADDSTRING, 0, wide(text).as_ptr() as isize);
}
pub(super) unsafe fn fill_providers(hwnd: HWND, choices: &[agent::Provider], current: &str) {
    SendMessageW(hwnd, CB_RESETCONTENT, 0, 0);
    for p in choices {
        combo(hwnd, &p.label());
    }
    let index = choices
        .iter()
        .position(|p| p.id == current)
        .unwrap_or_else(|| {
            let fallback = if !current.is_empty() {
                format!("{current} · 未找到")
            } else if choices.is_empty() {
                "没有检测到本机代理".into()
            } else {
                "请选择代理".into()
            };
            combo(hwnd, &fallback);
            choices.len()
        });
    SendMessageW(hwnd, CB_SETCURSEL, index, 0);
}
fn selected_label(id: &str) -> &str {
    match id {
        "codex" => "Codex",
        "copilot" => "Copilot",
        "claude" => "Claude",
        "gemini" => "Gemini",
        "custom" => "自定义",
        _ => agent::provider_short(id).unwrap_or("待选代理"),
    }
}
impl Island {
    /// 发起一次后台枚举。任务表与对话窗共用结果，避免 UI 线程遍历整个 PATH。
    pub(in crate::island) unsafe fn probe_providers(&mut self) {
        if self.assistant.probe.is_none() {
            let (tx, rx) = std::sync::mpsc::sync_channel(1);
            let owner = self.hwnd as usize;
            if std::thread::Builder::new()
                .name("agent-lookup".into())
                .spawn(move || {
                    let found = agent::detect();
                    if tx.send(found).is_ok() {
                        PostMessageW(owner as HWND, crate::commands::AGENT_READY, 0, 0);
                    }
                })
                .is_err()
            {
                self.set(TASK_STATUS, "未能启动代理检测，请稍后重试");
                return;
            }
            self.assistant.probe = Some(rx);
        }
        self.sync_providers();
    }
    pub(super) unsafe fn collect_providers(&mut self) {
        let Some(receiver) = &self.assistant.probe else {
            return;
        };
        match receiver.try_recv() {
            Ok(items) => self.assistant.apply_inventory(items),
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(_) => {
                self.assistant.probe = None;
                self.sync_providers();
                self.set(TASK_STATUS, "代理检测未完成，请重新检测");
                return;
            }
        }
        self.inventory_changed();
    }
    unsafe fn inventory_changed(&mut self) {
        let a = &mut self.assistant;
        if let Some(form) = &mut a.editor {
            form.sync_choices(&a.providers, &a.prefs.provider);
        }
        self.sync_providers();
        self.refresh_chat();
    }
    pub(in crate::island) unsafe fn refresh_providers(&mut self) {
        self.assistant.detect();
        self.inventory_changed();
    }
    unsafe fn sync_providers(&self) {
        let combo = self.child(PROVIDERS);
        if combo.is_null() {
            return;
        }
        let a = &self.assistant;
        let scanning = a.probe.is_some();
        let button = self.child(PROBE);
        self.set(
            PROBE,
            if scanning {
                "检测中…"
            } else {
                "重新检测"
            },
        );
        if !button.is_null() {
            EnableWindow(button, i32::from(!scanning));
        }
        if scanning && a.providers.is_empty() {
            SendMessageW(combo, CB_RESETCONTENT, 0, 0);
            self::combo(combo, "正在查找本机代理…");
            SendMessageW(combo, CB_SETCURSEL, 0, 0);
        } else {
            fill_providers(combo, &a.providers, &a.prefs.provider);
        }
        EnableWindow(combo, i32::from(!scanning || !a.providers.is_empty()));
        self.refresh_tasks();
    }
    pub(super) unsafe fn refresh_tasks(&self) {
        let list = self.child(TASK_LIST);
        if list.is_null() {
            return;
        }
        let a = &self.assistant;
        let prefs = &a.prefs;
        let active = prefs.tasks.iter().filter(|t| t.enabled).count();
        TOTAL.set((prefs.tasks.len(), active));
        let top = SendMessageW(list, LB_GETTOPINDEX, 0, 0).max(0) as usize;
        let selected = SendMessageW(list, LB_GETCURSEL, 0, 0);
        let visible = IsWindowVisible(list) != 0;
        if visible {
            SendMessageW(list, WM_SETREDRAW, 0, 0);
        }
        SendMessageW(list, LB_RESETCONTENT, 0, 0);
        for t in &prefs.tasks {
            let provider = selected_label(if t.provider.is_empty() {
                &prefs.provider
            } else {
                &t.provider
            });
            let mut line = format!(
                "{}\t{}  ·  {}  ·  {} 项工具",
                t.label(),
                t.plan.label(),
                provider,
                t.tools.len()
            );
            if !t.status.is_empty() {
                line.push_str("  ·  ");
                line.push_str(&summary(&t.status, 76));
            }
            let row = SendMessageW(list, LB_ADDSTRING, 0, wide(&line).as_ptr() as isize);
            if row >= 0 {
                SendMessageW(
                    list,
                    LB_SETITEMDATA,
                    row as usize,
                    ((t.id as isize) << 1) | isize::from(t.enabled),
                );
            }
        }
        if selected >= 0 {
            SendMessageW(list, LB_SETCURSEL, selected as usize, 0);
        }
        SendMessageW(
            list,
            LB_SETTOPINDEX,
            top.min(prefs.tasks.len().saturating_sub(1)),
            0,
        );
        if visible {
            SendMessageW(list, WM_SETREDRAW, 1, 0);
        }
        scrollbar::sync(list);
        InvalidateRect(list, null(), 0);
        InvalidateRect(self.panel_hwnd(), null(), 0);
        let status = if let Some(e) = &a.server_error {
            format!("本机 CLI 暂不可用 · {e}")
        } else if a.probe.is_some() {
            "正在查找本机代理，可以继续编辑任务。".into()
        } else if a.providers.iter().all(|p| p.launcher) {
            "未发现可直接运行的代理。安装并登录后点「重新检测」。".into()
        } else if !a
            .providers
            .iter()
            .any(|p| p.id == prefs.provider && !p.launcher)
        {
            "所选代理不可用，请重新选择。".into()
        } else if active > 0 {
            "仅在共序岛运行时执行，时间跟随主岛时区。".into()
        } else {
            "打开开关即可启用任务。试跑只执行一次。".into()
        };
        self.set(TASK_STATUS, &status)
    }
    unsafe fn choose_provider(&mut self, id: &str) -> Result<(), String> {
        let p = self
            .assistant
            .providers
            .iter()
            .find(|p| p.id == id)
            .ok_or("这个代理已不可用，请重新检测。")?;
        if p.launcher {
            return Err(p.unavailable().into());
        }
        self.assistant.prefs.change(|prefs| {
            prefs.provider = id.into();
            Ok(())
        })?;
        if self.assistant.history.provider != id {
            self.assistant.history = Transcript::default();
        }
        self.sync_providers();
        self.refresh_chat();
        Ok(())
    }
    pub(super) unsafe fn select_provider(&mut self) -> Result<(), String> {
        let i = SendMessageW(self.child(PROVIDERS), CB_GETCURSEL, 0, 0) as usize;
        let id = self
            .assistant
            .providers
            .get(i)
            .map(|p| p.id)
            .unwrap_or_default();
        let r = self.choose_provider(id);
        if r.is_err() {
            self.sync_providers()
        }
        r
    }
    pub(super) unsafe fn save_draft(&mut self, d: Draft) -> Result<u32, String> {
        if d.enabled
            && !self
                .assistant
                .providers
                .iter()
                .any(|p| p.id == d.provider && !p.launcher)
        {
            return Err("开启前请选一个可运行的代理。".into());
        }
        let id = self.assistant.prefs.change(|prefs| d.apply(prefs))?;
        self.assistant.forget_task(id);
        self.refresh_tasks();
        Ok(id)
    }
    unsafe fn modify(&mut self, id: u32, action: &str) -> Result<(), String> {
        let task = self
            .assistant
            .prefs
            .tasks
            .iter()
            .find(|t| t.id == id)
            .cloned()
            .ok_or("任务已不存在。")?;
        let provider = if action == "enable" {
            Some(self.assistant.provider(Some(&task))?.id)
        } else {
            None
        };
        self.assistant.prefs.change(|prefs| {
            if action == "delete" {
                prefs.tasks.retain(|t| t.id != id)
            } else {
                let t = prefs.task_mut(id)?;
                if let Some(p) = provider {
                    t.provider = p.into()
                }
                t.arm(action == "enable", Now::clock());
            }
            Ok(())
        })?;
        self.assistant.forget_task(id);
        self.refresh_tasks();
        Ok(())
    }

    pub(super) unsafe fn restore_task(&mut self) -> Result<(), String> {
        let Some((at, task)) = self.assistant.deleted_task.as_ref().cloned() else {
            return Ok(());
        };
        if !window_text(self.child(TASK_STATUS)).contains("撤销删除") {
            return Ok(());
        }
        self.assistant.prefs.change(|p| {
            if p.tasks.len() >= plan::MAX_TASKS || p.tasks.iter().any(|t| t.id == task.id) {
                return Err("列表已变化，无法撤销删除。".into());
            }
            p.tasks.insert(at.min(p.tasks.len()), task);
            Ok(())
        })?;
        self.assistant.deleted_task = None;
        self.refresh_tasks();
        self.set(TASK_STATUS, "已恢复任务。");
        Ok(())
    }
    pub(in crate::island) unsafe fn task_event(&mut self, cmd: usize, id: u32, pet: &mut pet::Pet) {
        let Some(task) = self
            .assistant
            .prefs
            .tasks
            .iter()
            .find(|t| t.id == id)
            .cloned()
        else {
            return;
        };
        let result = match cmd {
            TASK_EDIT => self.edit_task(Some(&task)),
            TASK_TEST => self.start_request(pet, task.prompt.clone(), Some(task), true),
            TASK_TOGGLE => self.modify(id, if task.enabled { "disable" } else { "enable" }),
            TASK_DELETE => {
                let at = self
                    .assistant
                    .prefs
                    .tasks
                    .iter()
                    .position(|t| t.id == id)
                    .unwrap();
                self.modify(id, "delete").map(|_| {
                    self.set(
                        TASK_STATUS,
                        &format!(
                            "已删除「{}」　·　点击此处撤销删除",
                            summary(&task.label(), 18)
                        ),
                    );
                    self.assistant.deleted_task = Some((at, task));
                })
            }
            _ => return,
        };
        if let Err(e) = result {
            self.set(TASK_STATUS, &e)
        } else if cmd == TASK_TEST {
            self.set(TASK_STATUS, "正在试跑，任务开关与执行时间不变。")
        }
    }
    pub(super) unsafe fn task_command(
        &mut self,
        pet: &mut pet::Pet,
        key: &str,
        a: &Value,
    ) -> Result<Value, String> {
        use tools::{integer, text};
        match key {
            "provider_list" => {
                self.refresh_providers();
                Ok(
                    json!({"selected":self.assistant.prefs.provider,"providers":self.assistant.providers.iter().map(|p|json!({"id":p.id,"name":p.name,"image_support":p.images,"launcher":p.launcher,"label":p.label(),"available":!p.launcher})).collect::<Vec<_>>()}),
                )
            }
            "provider_set" => {
                self.refresh_providers();
                let id = text(a, "id")?;
                self.choose_provider(&id)?;
                Ok(json!({"selected":id}))
            }
            "task_list" => Ok(
                json!({"tasks":self.assistant.prefs.tasks,"available_tools":tools::ALL.iter().filter(|t|t.scheduled()).map(|t|t.name).collect::<Vec<_>>()}),
            ),
            "task_save" => {
                if self.assistant.providers.is_empty() {
                    self.refresh_providers();
                }
                let id = if a.get("id").is_some() {
                    integer(a, "id", 1, u32::MAX as i64)? as u32
                } else {
                    0
                };
                let prompt = text(a, "prompt")?;
                let name = a["name"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| prompt.chars().take(18).collect());
                let draft = Draft {
                    id,
                    name,
                    prompt,
                    plan: Plan::parse(&text(a, "kind")?, &text(a, "value")?)?,
                    enabled: a["enabled"].as_bool().unwrap_or(false),
                    provider: a["provider"]
                        .as_str()
                        .unwrap_or(&self.assistant.prefs.provider)
                        .to_owned(),
                    tools: a["tools"]
                        .as_str()
                        .unwrap_or_default()
                        .split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .collect(),
                };
                Ok(json!({"id":self.save_draft(draft)?}))
            }
            "task_run" => {
                let id = integer(a, "id", 1, u32::MAX as i64)? as u32;
                let t = self.assistant.prefs.task_mut(id)?.clone();
                self.start_request(pet, t.prompt.clone(), Some(t), true)?;
                Ok(json!({"id":id,"submitted":true}))
            }
            _ => {
                let id = integer(a, "id", 1, u32::MAX as i64)? as u32;
                self.modify(id, &text(a, "action")?)?;
                Ok(json!({"updated":id}))
            }
        }
    }
}
