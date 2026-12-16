//! Source-independent notification storage and the shared announcement timing.
use std::{
    collections::{HashSet, VecDeque},
    sync::{Arc, Mutex, OnceLock},
    time::SystemTime,
};
pub const ANNOUNCEMENT: &str = "主人，有新消息！";
const CAPACITY: usize = 100;

pub struct Request {
    pub source: String,
    pub title: String,
    pub body: String,
    pub key: Option<String>,
}
#[derive(Clone)]
pub struct Message {
    pub id: u64,
    pub source: String,
    pub title: String,
    pub body: String,
    pub created: SystemTime,
    pub unread: bool,
    key: Option<String>,
    system_key: Option<String>,
}
#[derive(Clone, Debug)]
pub struct SystemMessage {
    pub key: String,
    pub source: String,
    pub title: String,
    pub body: String,
    pub created: SystemTime,
}
pub struct SystemSnapshot {
    pub messages: Vec<SystemMessage>,
    pub present: HashSet<String>,
    pub skipped: usize,
    pub complete: bool,
}
#[derive(Clone, Default)]
pub struct Snapshot {
    pub messages: Arc<[Message]>,
    pub unread: usize,
    pub revision: u64,
    pub alert_revision: u64,
}
#[derive(Default)]
pub struct Center {
    messages: VecDeque<Message>,
    next_id: u64,
    revision: u64,
    alert_revision: u64,
    known_system: HashSet<String>,
    system_read: HashSet<String>,
}
impl Center {
    pub fn submit(&mut self, request: Request) -> Result<Option<u64>, &'static str> {
        let source = request.source.trim();
        let title = request.title.trim();
        if source.is_empty() || title.is_empty() {
            return Err("消息来源和标题不能为空");
        }
        if request.key.as_ref().is_some_and(|key| {
            self.messages
                .iter()
                .any(|m| m.source == source && m.key.as_ref() == Some(key))
        }) {
            return Ok(None);
        }
        if self.messages.len() == CAPACITY {
            let index = self.messages.iter().position(|m| !m.unread).unwrap_or(0);
            self.messages.remove(index);
        }
        self.next_id += 1;
        self.revision += 1;
        self.alert_revision += 1;
        self.messages.push_back(Message {
            id: self.next_id,
            source: source.into(),
            title: title.into(),
            body: request.body.replace("\r\n", "\n").replace('\r', "\n"),
            created: SystemTime::now(),
            unread: true,
            key: request.key,
            system_key: None,
        });
        Ok(Some(self.next_id))
    }
    pub fn read(&mut self, id: u64) -> bool {
        let Some(message) = self.messages.iter_mut().find(|m| m.id == id && m.unread) else {
            return false;
        };
        message.unread = false;
        if let Some(key) = &message.system_key {
            self.system_read.insert(key.clone());
        }
        self.revision += 1;
        true
    }
    pub fn read_all(&mut self) {
        if self.messages.iter().any(|m| m.unread) {
            for m in &mut self.messages {
                m.unread = false;
                if let Some(key) = &m.system_key {
                    self.system_read.insert(key.clone());
                }
            }
            self.revision += 1;
        }
    }
    pub fn sync_system(&mut self, mut snapshot: SystemSnapshot, baseline: bool) {
        if !snapshot.complete {
            snapshot.present.extend(self.known_system.iter().cloned());
        }
        let parsed: HashSet<String> = snapshot.messages.iter().map(|m| m.key.clone()).collect();
        self.system_read
            .retain(|key| snapshot.present.contains(key));
        // Choose the latest 100 across local and system records before adding
        // anything, so an over-capacity snapshot cannot churn IDs every poll.
        let mut candidates: Vec<(SystemTime, String)> = snapshot
            .messages
            .iter()
            .map(|m| (m.created, m.key.clone()))
            .collect();
        for m in &self.messages {
            match &m.system_key {
                None => candidates.push((m.created, format!("local:{}", m.id))),
                Some(key) => {
                    if snapshot.present.contains(key)
                        && !snapshot.messages.iter().any(|s| &s.key == key)
                    {
                        candidates.push((m.created, key.clone()));
                    }
                }
            }
        }
        candidates.sort_by(|a, b| b.cmp(a));
        let keep: HashSet<String> = candidates
            .into_iter()
            .take(CAPACITY)
            .map(|(_, key)| key)
            .collect();
        let before = self.messages.len();
        self.messages.retain(|m| {
            keep.contains(
                &m.system_key
                    .clone()
                    .unwrap_or_else(|| format!("local:{}", m.id)),
            )
        });
        if before != self.messages.len() {
            self.revision += 1;
        }
        for s in snapshot.messages {
            if !keep.contains(&s.key) {
                continue;
            }
            if let Some(m) = self
                .messages
                .iter_mut()
                .find(|m| m.system_key.as_ref() == Some(&s.key))
            {
                if m.source != s.source || m.title != s.title || m.body != s.body {
                    m.source = s.source;
                    m.title = s.title;
                    m.body = s.body;
                    self.revision += 1;
                }
            } else {
                self.next_id += 1;
                self.revision += 1;
                if !baseline && !self.known_system.contains(&s.key) {
                    self.alert_revision += 1;
                }
                self.messages.push_back(Message {
                    id: self.next_id,
                    source: s.source,
                    title: s.title,
                    body: s.body,
                    created: s.created,
                    unread: !self.system_read.contains(&s.key),
                    key: None,
                    system_key: Some(s.key),
                });
            }
        }
        // Preserve even unrenderable live keys: malformed rows cannot remove
        // existing content, and the next good snapshot can repair them.
        self.known_system
            .retain(|key| snapshot.present.contains(key));
        if baseline {
            self.known_system.extend(snapshot.present);
        } else {
            self.known_system.extend(parsed);
        }
        self.messages
            .make_contiguous()
            .sort_by_key(|m| (m.created, m.id));
    }
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            messages: self.messages.iter().rev().cloned().collect(),
            unread: self.messages.iter().filter(|m| m.unread).count(),
            revision: self.revision,
            alert_revision: self.alert_revision,
        }
    }
}
fn store() -> &'static Mutex<Center> {
    static STORE: OnceLock<Mutex<Center>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(Center::default()))
}
pub fn snapshot() -> Snapshot {
    store().lock().unwrap().snapshot()
}
pub fn submit(request: Request) -> Result<Option<u64>, &'static str> {
    store().lock().unwrap().submit(request)
}
pub fn read(id: u64) -> bool {
    store().lock().unwrap().read(id)
}
pub fn read_all() {
    store().lock().unwrap().read_all();
}
pub fn sync_system(snapshot: SystemSnapshot, baseline: bool) {
    store().lock().unwrap().sync_system(snapshot, baseline);
}

/// The body first reaches its authored front stance. Only then may the prop
/// appear. Text and prop progress are shared by the renderer and bubble window.
///
/// `elapsed` counts real seconds: raising and lowering the prop keep following
/// the unified animation speed, while the bubble dwell is a fixed amount of
/// real time.
pub struct Announcement {
    elapsed: f32,
    speed: f32,
    lowering: Option<(f32, f32)>,
}
/// Animation seconds for the prop to rise and to be put away again.
const RAISE: f32 = 0.5;
const LOWER: f32 = 0.5;
/// Animation seconds a cancelled prop takes to go down.
const CANCEL: f32 = 0.45;
/// Real seconds the bubble stays up, independent of the animation speed.
const DWELL: f32 = 3.2;
impl Announcement {
    pub fn new(speed: f32) -> Self {
        Self {
            elapsed: 0.,
            speed: speed.max(f32::MIN_POSITIVE),
            lowering: None,
        }
    }
    fn raise_span(&self) -> f32 {
        RAISE / self.speed
    }
    fn lower_span(&self) -> f32 {
        LOWER / self.speed
    }
    fn hold_end(&self) -> f32 {
        self.raise_span() + DWELL
    }
    fn end(&self) -> f32 {
        self.hold_end() + self.lower_span()
    }
    pub fn cancel(&mut self) {
        if self.lowering.is_none() {
            self.lowering = Some((0., self.prop()));
        }
    }
    pub fn advance(&mut self, dt: f32, speed: f32, ready: bool) -> bool {
        let speed = speed.max(f32::MIN_POSITIVE);
        self.speed = speed;
        if let Some((time, start)) = &mut self.lowering {
            *time += dt * speed;
            return *time >= CANCEL || *start <= 0.;
        }
        if ready || self.elapsed > 0. {
            self.elapsed += dt;
        }
        self.elapsed >= self.end()
    }
    pub fn prop(&self) -> f32 {
        let smooth = |t: f32| {
            let t = t.clamp(0., 1.);
            t * t * (3. - 2. * t)
        };
        if let Some((t, start)) = self.lowering {
            return start * (1. - smooth(t / CANCEL));
        }
        let raise = self.raise_span();
        let hold_end = self.hold_end();
        if self.elapsed < raise {
            smooth(self.elapsed / raise)
        } else if self.elapsed < hold_end {
            1.
        } else {
            1. - smooth((self.elapsed - hold_end) / self.lower_span())
        }
    }
    pub fn shouting(&self) -> bool {
        self.lowering.is_none() && (self.raise_span()..self.hold_end()).contains(&self.elapsed)
    }
    pub fn sway(&self) -> f32 {
        if self.shouting() {
            (self.elapsed * 14.).sin() * 0.035
        } else {
            0.
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request(key: Option<&str>) -> Request {
        Request {
            source: "测试来源".into(),
            title: "测试消息".into(),
            body: "仅用于测试".into(),
            key: key.map(str::to_string),
        }
    }
    #[test]
    fn unread_and_dedup_are_independent_of_presentation() {
        let mut c = Center::default();
        let first = c.submit(request(Some("one"))).unwrap().unwrap();
        assert_eq!(c.submit(request(Some("one"))), Ok(None));
        c.submit(request(Some("two"))).unwrap();
        assert_eq!(c.snapshot().unread, 2);
        assert!(c.read(first));
        assert!(!c.read(first));
        assert_eq!(c.snapshot().unread, 1);
        c.read_all();
        assert_eq!(c.snapshot().unread, 0);
        assert_eq!(c.snapshot().messages.len(), 2);
    }
    #[test]
    fn storage_is_bounded_and_prefers_evicting_read_messages() {
        let mut c = Center::default();
        for _ in 0..100 {
            c.submit(request(None)).unwrap();
        }
        c.read(30);
        c.submit(request(None)).unwrap();
        let s = c.snapshot();
        assert_eq!(s.messages.len(), 100);
        assert_eq!(s.unread, 100);
        assert!(!s.messages.iter().any(|m| m.id == 30));
        assert_eq!(s.messages[0].id, 101);
        assert!(s.messages.iter().any(|m| m.id == 1));
    }
    #[test]
    fn action_waits_for_stance_and_cancel_lowers_without_a_jump() {
        let mut a = Announcement::new(1.25);
        for _ in 0..300 {
            assert!(!a.advance(1. / 60., 1.25, false));
            assert_eq!(a.prop(), 0.);
        }
        assert!(!a.advance(0.3, 1.25, true));
        let before = a.prop();
        a.cancel();
        assert_eq!(a.prop(), before);
        assert!(!a.shouting());
        assert!(!a.advance(0.1, 1.25, true));
        assert!(a.prop() < before);
        assert!(a.advance(0.4, 1.25, true));
        let mut a = Announcement::new(1.25);
        assert!(!a.advance(0.8, 1.25, true));
        assert!(a.shouting());
        assert!(!a.advance(2.7, 1.25, true));
        assert!(a.shouting());
        assert!(a.advance(0.5, 1.25, true));
        assert_eq!(a.prop(), 0.);
    }
    #[test]
    fn dwell_is_fixed_in_real_time_regardless_of_speed() {
        for speed in [1.0, 1.25, 1.75, 2.5] {
            let mut a = Announcement::new(speed);
            a.advance(0.5 / speed + 0.001, speed, true);
            assert!(a.shouting());
            let mut visible = 0f32;
            while a.shouting() {
                assert!(!a.advance(0.01, speed, true));
                visible += 0.01;
            }
            assert!(
                (visible - 3.2).abs() < 0.05,
                "speed {speed} kept the bubble for {visible}s"
            );
        }
    }
    fn system(id: u32, time: u64, body: &str) -> SystemMessage {
        SystemMessage {
            key: format!("win:{id}:{time}"),
            source: "系统测试应用".into(),
            title: "系统测试标题".into(),
            body: body.into(),
            created: std::time::UNIX_EPOCH + std::time::Duration::from_secs(time),
        }
    }
    fn frame(messages: Vec<SystemMessage>) -> SystemSnapshot {
        SystemSnapshot {
            present: messages.iter().map(|m| m.key.clone()).collect(),
            messages,
            skipped: 0,
            complete: true,
        }
    }
    #[test]
    fn system_baseline_is_silent_new_entries_alert_updates_preserve_read_state() {
        let mut c = Center::default();
        c.sync_system(frame(vec![system(7, 10, "最初正文")]), true);
        let first = c.snapshot();
        assert_eq!(first.unread, 1);
        assert_eq!(first.alert_revision, 0);
        let id = first.messages[0].id;
        c.read(id);
        c.sync_system(
            frame(vec![system(7, 10, "更新后的正文"), system(8, 11, "第二条")]),
            false,
        );
        let s = c.snapshot();
        assert_eq!(s.alert_revision, 1);
        assert_eq!(s.unread, 1);
        let old = s.messages.iter().find(|m| m.id == id).unwrap();
        assert!(!old.unread);
        assert_eq!(old.body, "更新后的正文");
        let revision = s.revision;
        c.sync_system(
            frame(vec![system(8, 11, "第二条"), system(7, 10, "更新后的正文")]),
            false,
        );
        assert_eq!(c.snapshot().revision, revision);
        assert_eq!(c.snapshot().alert_revision, 1);
    }
    #[test]
    fn system_removal_never_deletes_local_test_messages_and_reused_id_is_new() {
        let mut c = Center::default();
        c.submit(request(None)).unwrap();
        c.sync_system(frame(vec![system(7, 10, "旧")]), true);
        c.sync_system(frame(vec![system(7, 11, "新")]), false);
        assert_eq!(c.snapshot().messages.len(), 2);
        assert_eq!(c.snapshot().alert_revision, 2);
        c.sync_system(frame(vec![]), false);
        assert_eq!(c.snapshot().messages.len(), 1);
        assert_eq!(c.snapshot().unread, 1);
    }
    #[test]
    fn overflowing_system_snapshots_do_not_churn_or_realert() {
        let mut c = Center::default();
        let messages: Vec<_> = (1..=150)
            .map(|id| system(id, u64::from(id), "正文"))
            .collect();
        c.sync_system(frame(messages.clone()), true);
        assert_eq!(c.snapshot().messages.len(), 100);
        assert_eq!(c.snapshot().alert_revision, 0);
        let before = c.snapshot();
        c.read(before.messages[0].id);
        let revision = c.snapshot().revision;
        c.sync_system(frame(messages.clone()), false);
        assert_eq!(c.snapshot().revision, revision);
        assert_eq!(c.snapshot().alert_revision, 0);
        assert_eq!(c.snapshot().messages[0].id, before.messages[0].id);
        assert_eq!(c.snapshot().unread, 99);
        let mut reduced = messages;
        reduced.retain(|m| m.key != "win:150:150");
        c.sync_system(frame(reduced), false);
        assert_eq!(c.snapshot().messages.len(), 100);
        assert_eq!(c.snapshot().alert_revision, 0);
    }
    #[test]
    fn temporarily_unreadable_system_rows_do_not_clear_the_list() {
        let mut c = Center::default();
        c.sync_system(frame(vec![system(7, 10, "正文")]), true);
        c.sync_system(
            SystemSnapshot {
                messages: vec![],
                present: HashSet::new(),
                skipped: 1,
                complete: false,
            },
            false,
        );
        assert_eq!(c.snapshot().messages.len(), 1);
        assert_eq!(c.snapshot().alert_revision, 0);
    }
}
