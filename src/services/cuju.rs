//! 桌面蹴鞠的本地计分簿。有效甩出和进球各追加一行，不记录指针轨迹或桌面信息。
use crate::config::settings;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Write},
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Goal {
    pub shot: u64,
    pub time: String,
    pub accuracy: u8,
    pub bounces: u32,
}
impl Goal {
    pub fn points(&self) -> u8 {
        (self.accuracy + self.bounces.min(2) as u8 * 5).min(100)
    }
    pub fn grade(&self) -> &'static str {
        match self.points() {
            90.. => "绝佳",
            65.. => "漂亮",
            35.. => "稳进",
            _ => "擦边",
        }
    }
}
#[derive(Clone, Default)]
pub(crate) struct Scores {
    pub attempts: u64,
    pub goals: Arc<Vec<Goal>>,
    pub revision: u64,
    pub unsaved: bool,
}
impl Scores {
    pub fn recent(&self) -> usize {
        let cutoff = self.attempts.saturating_sub(100);
        self.goals.len() - self.goals.partition_point(|g| g.shot <= cutoff)
    }
    pub fn metrics(&self) -> [String; 4] {
        let percent = |n: usize, d: u64| {
            if d == 0 {
                "—".to_string()
            } else {
                format!("{:.1}%", n as f64 * 100. / d as f64)
            }
        };
        let recent = self.recent();
        [
            format!("{} / {}", self.goals.len(), self.attempts),
            percent(self.goals.len(), self.attempts),
            recent.to_string(),
            percent(recent, self.attempts.min(100)),
        ]
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) struct Ticket {
    epoch: u64,
    shot: u64,
}
struct Book {
    path: Option<PathBuf>,
    undo: Option<Scores>,
    scores: Scores,
    epoch: u64,
}
impl Book {
    fn load(path: Option<PathBuf>) -> Self {
        let mut book = Self {
            path,
            undo: None,
            scores: Scores::default(),
            epoch: 0,
        };
        if book.read().is_err() {
            book.scores.unsaved = true;
        }
        book
    }
    fn read(&mut self) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Err(io::ErrorKind::NotFound.into());
        };
        let file = match File::open(path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
        };
        for line in BufReader::new(file).lines() {
            let line = line?;
            let mut fields = line.split_ascii_whitespace();
            let kind = fields.next();
            let Some(shot) = fields.next().and_then(|n| n.parse::<u64>().ok()) else {
                continue;
            };
            match kind {
                Some("K") if shot > self.scores.attempts => self.scores.attempts = shot,
                Some("G") if self.can_score(shot) => {
                    let (Some(date), Some(time), Some(acc), Some(bounces)) = (
                        fields.next(),
                        fields.next(),
                        fields.next().and_then(|v| v.parse::<u8>().ok()),
                        fields.next().and_then(|v| v.parse().ok()),
                    ) else {
                        continue;
                    };
                    if acc > 100 || !valid_date(date, time) {
                        continue;
                    }
                    Arc::make_mut(&mut self.scores.goals).push(Goal {
                        shot,
                        time: format!("{date} {time}"),
                        accuracy: acc,
                        bounces,
                    });
                }
                _ => {}
            }
        }
        Ok(())
    }
    fn append(&mut self, line: String) {
        self.scores.revision += 1;
        let save = || -> io::Result<()> {
            let path = self.path.as_ref().ok_or(io::ErrorKind::NotFound)?;
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut file = OpenOptions::new().append(true).create(true).open(path)?;
            file.write_all(line.as_bytes())
        };
        if let Err(e) = save() {
            self.scores.unsaved = true;
            eprintln!("蹴鞠积分保存失败 {e}");
        }
    }
    fn kick(&mut self) -> Ticket {
        self.undo = None;
        self.scores.attempts = self.scores.attempts.saturating_add(1);
        let shot = self.scores.attempts;
        self.append(format!("K {shot}\n"));
        Ticket {
            epoch: self.epoch,
            shot,
        }
    }
    fn can_score(&self, shot: u64) -> bool {
        shot > 0
            && shot == self.scores.attempts
            && self.scores.goals.last().is_none_or(|g| g.shot < shot)
    }
    fn goal(&mut self, ticket: Ticket, accuracy: u8, bounces: u32, time: String) -> Option<&Goal> {
        let shot = ticket.shot;
        if ticket.epoch != self.epoch || !self.can_score(shot) {
            return None;
        }
        let accuracy = accuracy.min(100);
        self.append(format!("G {shot} {time} {accuracy} {bounces}\n"));
        Arc::make_mut(&mut self.scores.goals).push(Goal {
            shot,
            time,
            accuracy,
            bounces,
        });
        self.scores.goals.last()
    }
    fn clear(&mut self) -> io::Result<()> {
        if let Some(file) = &self.path {
            if let Err(error) = fs::remove_file(file) {
                if error.kind() != io::ErrorKind::NotFound {
                    return Err(error);
                }
            }
        }
        self.epoch = self.epoch.wrapping_add(1);
        self.undo = (self.scores.attempts > 0).then(|| self.scores.clone());
        self.scores = Scores {
            revision: self.scores.revision + 1,
            ..Default::default()
        };
        Ok(())
    }
    fn undo_clear(&mut self) -> io::Result<()> {
        let Some(saved) = self.undo.as_ref() else {
            return Ok(());
        };
        // 只保留一份内存快照。新一球已开出或其他进程已创建计分簿时绝不覆盖它。
        let path = self.path.as_ref().ok_or(io::ErrorKind::NotFound)?;
        let dir = path.parent().ok_or(io::ErrorKind::NotFound)?;
        fs::create_dir_all(dir)?;
        let mut copy = tempfile::NamedTempFile::new_in(dir)?;
        let mut last = 0;
        for goal in saved.goals.iter() {
            last = goal.shot;
            writeln!(
                copy,
                "K {last}\nG {last} {} {} {}",
                goal.time, goal.accuracy, goal.bounces
            )?;
        }
        // K 保存累计出手数，末尾的未进球只需记最后一球。
        if last < saved.attempts {
            writeln!(copy, "K {}", saved.attempts)?;
        }
        copy.as_file().sync_all()?;
        copy.persist_noclobber(path).map_err(|e| e.error)?;
        let mut restored = self.undo.take().unwrap();
        restored.revision = self.scores.revision.wrapping_add(1);
        restored.unsaved = false;
        self.scores = restored;
        Ok(())
    }
}
fn valid_date(date: &str, time: &str) -> bool {
    let test = |s: &str, layout: &str| {
        s.len() == layout.len()
            && s.bytes().zip(layout.bytes()).all(|(v, c)| {
                if c == b'0' {
                    v.is_ascii_digit()
                } else {
                    c == v
                }
            })
    };
    test(date, "0000-00-00") && test(time, "00:00:00")
}

fn store() -> &'static Mutex<Book> {
    static BOOK: OnceLock<Mutex<Book>> = OnceLock::new();
    BOOK.get_or_init(|| {
        let path = std::env::var_os("LOCALAPPDATA")
            .map(|root| PathBuf::from(root).join("Gongxudao").join("cuju.log"));
        Mutex::new(Book::load(path))
    })
}
pub(crate) fn snapshot() -> Scores {
    store().lock().unwrap().scores.clone()
}
pub(crate) fn kick() -> Ticket {
    store().lock().unwrap().kick()
}
/// 返回刚被计分簿接受的这一球，不在渲染时二次查找最后一条记录。
pub(crate) fn goal(ticket: Ticket, accuracy: u8, bounces: u32) -> Option<Goal> {
    let t = settings::clock();
    let stamp = format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    );
    store()
        .lock()
        .unwrap()
        .goal(ticket, accuracy, bounces, stamp)
        .cloned()
}
pub(crate) fn clear() -> io::Result<()> {
    store().lock().unwrap().clear()
}
pub(crate) fn can_undo() -> bool {
    store().lock().unwrap().undo.is_some()
}
pub(crate) fn undo_clear() -> io::Result<()> {
    store().lock().unwrap().undo_clear()
}

#[cfg(test)]
pub(crate) fn review_samples() {
    let mut book = store().lock().unwrap();
    for i in 1..=128 {
        let t = book.kick();
        if i % 3 == 0 {
            continue;
        }
        let stamp = format!(
            "2026-12-{:02} {:02}:{:02}:{:02}",
            11 + i / 16,
            7 + i % 16,
            i * 7 % 60,
            i * 11 % 60
        );
        book.goal(t, (i * 37 % 101) as u8, i % 3 - 1, stamp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn undo_recovers_goals_and_misses_without_reviving_old_tickets() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("cuju.log");
        let load = || Book::load(Some(file.clone()));
        let mut book = load();
        let stamp = "2026-12-20 04:02:15".to_owned();
        book.kick();
        let shot = book.kick();
        book.goal(shot, 90, 3, stamp.clone()).unwrap();
        let old = book.kick();
        let before = book.scores.clone();
        book.clear().unwrap();
        assert!(!file.exists());
        fs::write(&file, b"K 11\n").unwrap();
        assert!(book.undo_clear().is_err());
        assert_eq!(load().scores.attempts, 11);
        fs::remove_file(&file).unwrap();
        book.undo_clear().unwrap();
        assert_eq!(load().scores.metrics(), before.metrics());
        assert_eq!(load().scores.goals, before.goals);
        assert!(book.goal(old, 70, 1, stamp).is_none());
        book.clear().unwrap();
        book.kick();
        book.undo_clear().unwrap();
        assert_eq!(load().scores.attempts, 1);
        assert!(book.undo.is_none());
    }
    #[test]
    fn last_hundred_counts_misses_and_clear_invalidates_in_flight_tickets() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cuju.log");
        let make = || Book::load(Some(path.clone()));
        let mut b = make();
        assert_eq!(b.scores.metrics(), ["0 / 0", "—", "0", "—"]);
        let stamp = "2026-12-20 02:06:33".to_string();
        let first = b.kick();
        let accepted = b.goal(first, 97, 2, stamp.clone()).unwrap().clone();
        assert_eq!(accepted, b.scores.goals[0]);
        assert_eq!((accepted.grade(), accepted.points()), ("绝佳", 100));
        assert!(b.goal(first, 99, 0, stamp.clone()).is_none());
        b.kick();
        assert_eq!(b.scores.metrics(), ["1 / 2", "50.0%", "1", "50.0%"]);
        for i in 3..=120 {
            let t = b.kick();
            if i % 5 == 0 {
                assert!(b.goal(t, 70, 1, stamp.clone()).is_some());
            }
        }
        let mut b = make();
        assert_eq!(b.scores.metrics(), ["25 / 120", "20.8%", "20", "20.0%"]);
        assert_eq!(b.scores.goals[0].points(), 100);
        assert_eq!(b.scores.goals.last().unwrap().points(), 75);
        assert_eq!(b.scores.goals.last().unwrap().time, stamp);
        let old = b.kick();
        b.clear().unwrap();
        assert_eq!(make().scores.attempts, 0);
        assert!(b.scores.goals.is_empty());
        b.kick();
        assert!(b.goal(old, 100, 0, stamp).is_none());
        assert!(b.goal(first, 100, 0, String::new()).is_none());
        assert_eq!(make().scores.metrics(), ["0 / 1", "0.0%", "0", "0.0%"]);
    }
}
