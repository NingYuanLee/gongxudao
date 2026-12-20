//! 单次自然语言请求。每步只允许一个结构化工具，工作线程不接触窗口或业务状态。
use super::*;
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    thread::JoinHandle,
};
struct Worker {
    result: Receiver<Result<String, String>>,
    handle: JoinHandle<()>,
}
pub(super) struct Active {
    pub provider: agent::Provider,
    pub scope: Scope,
    pub task: Option<Task>,
    pub test: bool,
    pub idle: Option<Instant>,
    pub prompt: String,
    pub context: Value,
    pub steps: Vec<Value>,
    pub visual: Option<desktop::Observation>,
    pub refresh_after: Option<Instant>,
    pub started: Instant,
    pub cancel: Arc<AtomicBool>,
    pub acted: bool,
    pub sent: bool,
    worker: Option<Worker>,
}
impl Active {
    pub fn new(provider: agent::Provider, prompt: String, task: Option<Task>, test: bool) -> Self {
        let scope = match &task {
            Some(t) => Scope::Habit {
                allowed: t.tools.clone(),
            },
            None => Scope::Chat {
                images: provider.images,
            },
        };
        Self {
            provider,
            scope,
            prompt,
            task,
            test,
            idle: None,
            context: Value::Null,
            steps: Vec::new(),
            visual: None,
            refresh_after: None,
            started: Instant::now(),
            cancel: Arc::new(AtomicBool::new(false)),
            worker: None,
            acted: false,
            sent: false,
        }
    }
    pub fn ask(&mut self, hwnd: HWND) -> Result<(), String> {
        if self.cancelled() {
            return Err("已停止。".into());
        }
        if self.steps.len() >= 14 || self.started.elapsed() > Duration::from_secs(360) {
            return Err("已达到单次委托的操作或时间上限，请核对结果后再继续。".into());
        }
        let prompt = agent::prompt(&self.scope, &self.prompt, &self.context, &self.steps);
        if prompt.len() > 180000 {
            return Err("当前结果过长，请缩小查询范围。".into());
        }
        let provider = self.provider.clone();
        let image = self.visual.as_ref().map(|v| v.image.clone());
        let cancel = self.cancel.clone();
        let (tx, result) = mpsc::sync_channel(1);
        let owner = hwnd as isize;
        let handle = std::thread::Builder::new()
            .name("xuzai".into())
            .spawn(move || {
                let reply = agent::ask(&provider, image.as_deref(), &prompt, &cancel);
                if tx.send(reply).is_ok() {
                    unsafe {
                        PostMessageW(owner as HWND, crate::commands::AGENT_READY, 0, 0);
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        self.worker = Some(Worker { handle, result });
        Ok(())
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Acquire)
    }
    pub fn stop(&self) {
        self.cancel.store(true, Ordering::Release)
    }
    pub fn poll(&mut self) -> Option<Result<agent::Response, String>> {
        let result = match self.worker.as_ref()?.result.try_recv() {
            Err(TryRecvError::Empty) => return None,
            Err(_) => Err("代理运行中断。".to_owned()),
            Ok(r) => r,
        };
        let _ = self.worker.take().unwrap().handle.join();
        Some(if self.cancelled() {
            Err("已停止。".into())
        } else {
            result.and_then(|s| agent::decode(&s))
        })
    }
    pub fn check(&self, key: &str, args: &Value) -> Result<(), String> {
        self.scope.check(key, args)?;
        if self
            .steps
            .last()
            .is_some_and(|p| p["tool"] == key && p["args"] == *args)
            && !(key == "desktop_step" && self.visual.is_some())
        {
            return Err("已停止本次请求，避免重复执行相同操作。".into());
        }
        if self.sent {
            return Err("序仔已经送出本次回信。".into());
        }
        Ok(())
    }
    pub fn record(&mut self, key: &str, args: Value, output: Result<Value, String>) {
        let result = match output {
            Ok(out) => {
                self.acted |= matches!(
                    key,
                    "pet_play" | "pet_wander" | "pet_react" | "pet_home" | "pet_follow"
                );
                self.sent |= key == "pet_say";
                if out.to_string().len() > 32000 {
                    json!({"ok":true,"summary":summary(&out.to_string(),5000),"truncated":true})
                } else {
                    json!({"ok":true,"value":out})
                }
            }
            Err(e) => json!({"ok":false,"error":e}),
        };
        self.steps
            .push(json!({"tool":key,"args":args,"result":result}));
    }
}
impl Drop for Active {
    fn drop(&mut self) {
        self.stop();
        if let Some(w) = self.worker.take() {
            let _ = w.handle.join();
        }
    }
}
