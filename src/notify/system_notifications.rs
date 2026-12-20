//! Official Windows notification-center snapshots. All blocking WinRT work
//! runs on a cancellable worker; authorization is requested only on the UI.
use crate::{
    config::settings,
    notify::{
        notifications::{self, SystemMessage, SystemSnapshot},
        sources,
    },
    services::weather,
};
use std::{
    collections::HashSet,
    sync::mpsc::{self, Receiver, Sender, SyncSender, TryRecvError},
    thread::JoinHandle,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::{
    Foundation::{AsyncStatus, IAsyncOperation},
    UI::Notifications::{
        KnownNotificationBindings,
        Management::{UserNotificationListener, UserNotificationListenerAccessStatus},
        NotificationKinds, UserNotification,
    },
};

#[derive(Debug)]
enum Failure {
    Denied,
    Other(String),
}
fn failure(error: windows::core::Error) -> Failure {
    Failure::Other(format!(
        "无法同步系统通知（{}），保留上次列表",
        error.code()
    ))
}
fn source_error(error: Failure) -> String {
    match error {
        Failure::Denied => "Windows 未允许通知访问，请在系统授权设置中检查权限".into(),
        Failure::Other(text) => text,
    }
}
fn key(id: u32, ticks: i64) -> String {
    format!("win:{id}:{ticks}")
}
fn created(ticks: i64) -> SystemTime {
    let unix = ticks.saturating_sub(116_444_736_000_000_000).max(0) as u64;
    UNIX_EPOCH + Duration::from_nanos(unix.saturating_mul(100))
}
fn decode(
    notification: &UserNotification,
    identity: String,
    ticks: i64,
) -> windows::core::Result<Option<SystemMessage>> {
    let app = notification.AppInfo()?;
    let app_id = app.AppUserModelId()?.to_string();
    if app_id == "Gongxudao.Desktop" || app_id.starts_with("Gongxudao.Desktop_") {
        return Ok(None);
    }
    let source = app.DisplayInfo()?.DisplayName()?.to_string();
    let source = if source.trim().is_empty() {
        app_id
    } else {
        source
    };
    let binding = notification
        .Notification()?
        .Visual()?
        .GetBinding(&KnownNotificationBindings::ToastGeneric()?)?;
    let texts = binding.GetTextElements()?;
    let mut parts = Vec::new();
    for i in 0..texts.Size()? {
        parts.push(texts.GetAt(i)?.Text()?.to_string());
    }
    let title = parts
        .first()
        .filter(|s| !s.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| "系统通知".into());
    let body = parts
        .into_iter()
        .skip(1)
        .collect::<Vec<_>>()
        .join("\n")
        .replace("\r\n", "\n");
    Ok(Some(SystemMessage {
        key: identity,
        source,
        title,
        body,
        created: created(ticks),
    }))
}

fn read(
    listener: &UserNotificationListener,
    stop: &Receiver<()>,
) -> Result<Option<SystemSnapshot>, Failure> {
    if listener.GetAccessStatus().map_err(failure)? != UserNotificationListenerAccessStatus::Allowed
    {
        return Err(Failure::Denied);
    }
    let operation = listener
        .GetNotificationsAsync(NotificationKinds::Toast)
        .map_err(failure)?;
    let started = Instant::now();
    while operation.Status().map_err(failure)? == AsyncStatus::Started {
        if stop.recv_timeout(Duration::from_millis(50)) != Err(mpsc::RecvTimeoutError::Timeout) {
            let _ = operation.Cancel();
            return Ok(None);
        }
        if started.elapsed() > Duration::from_secs(10) {
            let _ = operation.Cancel();
            return Err(Failure::Other("系统通知查询超时，保留上次列表".into()));
        }
    }
    if listener.GetAccessStatus().map_err(failure)? != UserNotificationListenerAccessStatus::Allowed
    {
        return Err(Failure::Denied);
    }
    let items = operation.GetResults().map_err(failure)?;
    let mut frame = SystemSnapshot {
        messages: Vec::new(),
        present: HashSet::new(),
        skipped: 0,
        complete: true,
    };
    for i in 0..items.Size().map_err(failure)? {
        let notification = match items.GetAt(i) {
            Ok(n) => n,
            Err(_) => {
                frame.skipped += 1;
                frame.complete = false;
                continue;
            }
        };
        let (id, ticks) = match (notification.Id(), notification.CreationTime()) {
            (Ok(id), Ok(time)) => (id, time.UniversalTime),
            _ => {
                frame.skipped += 1;
                frame.complete = false;
                continue;
            }
        };
        let identity = key(id, ticks);
        frame.present.insert(identity.clone());
        match decode(&notification, identity.clone(), ticks) {
            Ok(Some(message)) => frame.messages.push(message),
            Ok(None) => {
                frame.present.remove(&identity);
            }
            Err(_) => frame.skipped += 1,
        }
    }
    Ok(Some(frame))
}
fn worker(sender: SyncSender<Result<SystemSnapshot, Failure>>, stop: Receiver<()>, owner: usize) {
    let _apartment = match weather::Apartment::worker() {
        Ok(a) => a,
        Err(e) => {
            let _ = sender.try_send(Err(Failure::Other(e)));
            return;
        }
    };
    let listener = match UserNotificationListener::Current() {
        Ok(l) => l,
        Err(e) => {
            let _ = sender.try_send(Err(failure(e)));
            return;
        }
    };
    loop {
        match stop.try_recv() {
            Ok(()) | Err(TryRecvError::Disconnected) => break,
            Err(TryRecvError::Empty) => {}
        }
        let result = match read(&listener, &stop) {
            Ok(None) => break,
            Ok(Some(frame)) => Ok(frame),
            Err(error) => Err(error),
        };
        let denied = matches!(result, Err(Failure::Denied));
        match sender.try_send(result) {
            Ok(()) => unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                    owner as _,
                    crate::commands::SYSTEM_NOTICES_READY,
                    0,
                    0,
                );
            },
            Err(mpsc::TrySendError::Disconnected(_)) => break,
            Err(mpsc::TrySendError::Full(_)) => {}
        }
        if denied {
            break;
        }
        if stop.recv_timeout(Duration::from_secs(1)) != Err(mpsc::RecvTimeoutError::Timeout) {
            break;
        }
    }
}

pub struct Controller {
    owner: usize,
    permission: Option<IAsyncOperation<UserNotificationListenerAccessStatus>>,
    permission_started: Instant,
    receiver: Option<Receiver<Result<SystemSnapshot, Failure>>>,
    stop: Option<Sender<()>>,
    worker: Option<JoinHandle<()>>,
    baseline: bool,
    pub status: String,
    pub enabled: bool,
}
impl Controller {
    pub fn new(owner: windows_sys::Win32::Foundation::HWND) -> Self {
        let enabled = settings::snapshot().system_notifications_enabled;
        let mut this = Self {
            owner: owner as usize,
            permission: None,
            permission_started: Instant::now(),
            receiver: None,
            stop: None,
            worker: None,
            baseline: true,
            status: if enabled {
                "正在检查系统通知访问权限"
            } else {
                "系统通知同步已停用"
            }
            .into(),
            enabled,
        };
        if enabled && !cfg!(test) {
            this.check_existing();
        }
        this
    }
    pub(crate) fn check_existing(&mut self) {
        match UserNotificationListener::Current().and_then(|l| l.GetAccessStatus()) {
            Ok(UserNotificationListenerAccessStatus::Allowed) => self.start(),
            Ok(_) => self.status = "尚未获得 Windows 通知访问权限，打开开关即可申请授权".into(),
            Err(e) => self.status = source_error(failure(e)),
        }
    }
    fn start(&mut self) {
        self.stop_worker();
        let (tx, rx) = mpsc::sync_channel(1);
        let (stop, control) = mpsc::channel();
        self.receiver = Some(rx);
        self.stop = Some(stop);
        self.baseline = true;
        self.status = "已授权，正在同步现有系统通知".into();
        sources::set_active(sources::WINDOWS_INDEX, true);
        let owner = self.owner;
        self.worker = Some(std::thread::spawn(move || worker(tx, control, owner)));
    }
    fn stop_worker(&mut self) {
        sources::set_active(sources::WINDOWS_INDEX, false);
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        self.receiver = None;
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
    fn save_enabled(&mut self, enabled: bool) -> bool {
        let mut value = settings::snapshot();
        value.system_notifications_enabled = enabled;
        match settings::save(value) {
            Ok(()) => {
                self.enabled = enabled;
                true
            }
            Err(e) => {
                self.status = format!("无法保存通知设置：{e}");
                false
            }
        }
    }
    pub fn enable(&mut self) {
        if self.permission.is_some() {
            return;
        }
        match UserNotificationListener::Current().and_then(|l| {
            if l.GetAccessStatus()? == UserNotificationListenerAccessStatus::Allowed {
                Ok(None)
            } else {
                l.RequestAccessAsync().map(Some)
            }
        }) {
            Ok(None) => {
                if self.save_enabled(true) {
                    self.start();
                }
            }
            Ok(Some(operation)) => {
                self.permission = Some(operation);
                self.permission_started = Instant::now();
                self.status = "等待 Windows 通知访问授权…".into();
            }
            Err(e) => self.status = source_error(failure(e)),
        }
    }
    pub fn disable(&mut self) {
        if !self.save_enabled(false) {
            return;
        }
        if let Some(permission) = self.permission.take() {
            let _ = permission.Cancel();
        }
        self.stop_worker();
        self.status = "系统通知同步已停用，已有消息保留".into();
    }
    pub fn tick(&mut self) {
        if let Some(operation) = &self.permission {
            match operation.Status() {
                Ok(AsyncStatus::Started)
                    if self.permission_started.elapsed() < Duration::from_secs(120) =>
                {
                    return
                }
                Ok(AsyncStatus::Started) => {
                    if let Some(op) = self.permission.take() {
                        let _ = op.Cancel();
                    }
                    self.status = "授权尚未完成，可再次打开开关重试".into();
                    return;
                }
                _ => {}
            }
            match self.permission.take().unwrap().GetResults() {
                Ok(UserNotificationListenerAccessStatus::Allowed) => {
                    if self.save_enabled(true) {
                        self.start();
                    }
                }
                Ok(_) => self.status = source_error(Failure::Denied),
                Err(e) => self.status = source_error(failure(e)),
            }
        }
        let update = self.receiver.as_ref().map(|r| r.try_recv());
        match update {
            Some(Ok(Ok(frame))) => {
                let count = frame.messages.len();
                let skipped = frame.skipped;
                notifications::sync_system(frame, self.baseline);
                self.baseline = false;
                self.status = format!(
                    "系统通知同步中 · 当前 {count} 条{}",
                    if skipped > 0 {
                        format!("，{skipped} 条暂无法解析")
                    } else {
                        String::new()
                    }
                );
            }
            Some(Ok(Err(error))) => {
                let denied = matches!(error, Failure::Denied);
                self.status = source_error(error);
                if denied {
                    self.stop_worker();
                }
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.receiver = None;
                if self.status.starts_with("系统通知同步中") {
                    self.status = "系统通知同步已中断，请重新启用".into();
                }
            }
            _ => {}
        }
    }
}
impl Drop for Controller {
    fn drop(&mut self) {
        if let Some(permission) = self.permission.take() {
            let _ = permission.Cancel();
        }
        self.stop_worker();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn system_identity_and_time_are_stable() {
        assert_ne!(key(7, 1), key(7, 2));
        assert_eq!(created(116_444_736_000_000_000), UNIX_EPOCH);
    }
}
