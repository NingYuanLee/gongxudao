//! 以主岛显示的公历日为基准。只在打开、跨日或翻页时装配资料，不遍历每一天。
mod stories;
use stories::{FESTIVALS, TERMS};
use tyme4rs::tyme::{
    festival::LunarFestival,
    solar::{SolarDay, SolarTerm},
    Culture,
};

pub(crate) type Date = (u16, u16, u16);

#[derive(Debug)]
pub(crate) struct Story {
    pub name: &'static str,
    pub lines: [&'static str; 2],
    pub tip: &'static str,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Group {
    Terms,
    Festivals,
}
impl Group {
    pub fn stories(self) -> &'static [Story] {
        match self {
            Self::Terms => &TERMS,
            Self::Festivals => &FESTIVALS,
        }
    }
    // 编号对应原始资料，公历节气从小寒排到冬至。
    fn day(self, year: isize, index: usize) -> SolarDay {
        match self {
            Self::Terms => SolarTerm::from_index(year, index as isize + 1).get_solar_day(),
            Self::Festivals => LunarFestival::from_index(year, index)
                .expect("festival index")
                .get_day()
                .get_solar_day(),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct Position {
    year: isize,
    index: usize,
}
impl Position {
    fn shifting(self, group: Group, delta: isize) -> Self {
        let size = group.stories().len() as isize;
        let n = self.index as isize + delta;
        Self {
            year: self.year + n.div_euclid(size),
            index: n.rem_euclid(size) as usize,
        }
    }
}

pub(crate) struct Highlight {
    pub group: Group,
    pos: Position,
    pub date: String,
    pub distance: isize,
}
impl Highlight {
    fn new(group: Group, pos: Position, today: SolarDay) -> Self {
        let day = group.day(pos.year, pos.index);
        let date = format!("{}月{}日", day.get_month(), day.get_day());
        Self {
            group,
            pos,
            date,
            distance: day.subtract(today),
        }
    }
    pub fn story(&self) -> &'static Story {
        &self.group.stories()[self.pos.index]
    }
}

pub(crate) struct Guide {
    pub highlights: Vec<Highlight>,
    today: SolarDay,
    lunar_year: isize,
    pub group: Group,
    defaults: [Position; 2],
    festivals: Vec<(usize, SolarDay)>,
    pos: [Position; 2],
    pub date: String,
    pub distance: isize,
}
impl Guide {
    pub fn new(key: Date) -> Option<Self> {
        let (y, m, d) = key;
        if !(1901..=2100).contains(&y) {
            return None;
        }
        let today = SolarDay::new(y as isize, m as usize, d as usize).ok()?;
        let term = today.get_term_day().get_solar_term();
        let term = Position {
            year: term.get_solar_day().get_year(),
            index: (term.get_index() + 23) % 24,
        };
        let lunar_year = today.get_lunar_day().get_year();
        let festivals = festival_order(lunar_year);
        let index = festivals.iter().find(|(_, day)| !day.is_before(today))?.0;
        let festival = Position {
            year: lunar_year,
            index,
        };
        let defaults = [term, festival];
        // 首页第一张永远是所处的节气。另有节日时保留今天的卡片，再单独寻找严格晚于今天的最近一项。
        let mut highlights = vec![Highlight::new(Group::Terms, term, today)];
        let holiday = Highlight::new(Group::Festivals, festival, today);
        if holiday.distance == 0 {
            if highlights[0].distance == 0
                && holiday.story().name.trim_end_matches('节') == highlights[0].story().name
            {
                // 同日同名只留一张，沿用主岛节日图案。交节次日恢复节气条目。
                highlights[0] = holiday;
            } else {
                highlights.push(holiday);
            }
        }
        let next_term = Highlight::new(Group::Terms, term.shifting(Group::Terms, 1), today);
        let next_festival = festivals
            .iter()
            .find(|(_, d)| d.subtract(today) > 0)
            .map(|&(index, _)| Position {
                year: lunar_year,
                index,
            })
            .unwrap_or(Position {
                year: lunar_year + 1,
                index: 0,
            });
        let next_festival = Highlight::new(Group::Festivals, next_festival, today);
        // 清明、冬至同名时以节气介绍为主，不另占一张卡。
        highlights.push(
            if next_festival.distance < next_term.distance
                || (next_festival.distance == next_term.distance
                    && next_festival.story().name.trim_end_matches('节') != next_term.story().name)
            {
                next_festival
            } else {
                next_term
            },
        );
        let mut book = Self {
            highlights,
            today,
            lunar_year,
            festivals,
            group: Group::Terms,
            defaults,
            pos: defaults,
            date: String::new(),
            distance: 0,
        };
        book.home();
        Some(book)
    }
    pub fn open_highlight(&mut self, index: usize) {
        let Some(h) = self.highlights.get(index) else {
            return;
        };
        let (group, pos) = (h.group, h.pos);
        if group == Group::Festivals && self.pos[1].year != pos.year {
            self.festivals = festival_order(pos.year);
        }
        self.group = group;
        self.pos[group as usize] = pos;
        self.refresh();
    }
    pub fn home(&mut self) {
        if self.pos[1].year != self.lunar_year {
            self.festivals = festival_order(self.lunar_year);
        }
        self.pos = self.defaults;
        self.group = if self.today.get_lunar_day().get_festival().is_some() {
            Group::Festivals
        } else {
            Group::Terms
        };
        self.refresh();
    }
    pub fn switch(&mut self, group: Group) {
        self.group = group;
        self.refresh();
    }
    pub fn index(&self) -> usize {
        self.pos[self.group as usize].index
    }
    pub fn story(&self) -> &'static Story {
        &self.group.stories()[self.index()]
    }
    pub fn browse(&mut self, delta: isize) {
        let mut pos = self.pos[self.group as usize];
        if self.group == Group::Festivals {
            pos.index = self
                .festivals
                .iter()
                .position(|(id, _)| *id == pos.index)
                .unwrap();
        }
        let mut next = pos.shifting(self.group, delta);
        let changed = if self.group == Group::Festivals {
            let order = (next.year != pos.year).then(|| festival_order(next.year));
            next.index = order.as_ref().unwrap_or(&self.festivals)[next.index].0;
            order
        } else {
            None
        };
        let day = self.group.day(next.year, next.index);
        if (1901..=2100).contains(&day.get_year()) {
            if let Some(order) = changed {
                self.festivals = order;
            }
            self.pos[self.group as usize] = next;
            self.refresh();
        }
    }
    /// 目录优先显示下一次出现的日期。前后翻页继续沿用所选日期，跨年时同步翻年。
    pub fn pick(&mut self, index: usize) {
        if index >= self.group.stories().len() {
            return;
        }
        let mut year = if self.group == Group::Terms {
            self.today.get_year()
        } else {
            self.lunar_year
        };
        if self.defaults[self.group as usize].index == index {
            year = self.defaults[self.group as usize].year;
        } else if self.group.day(year, index).is_before(self.today) {
            year += 1;
        }
        if self.group.day(year, index).get_year() > 2100 {
            year -= 1;
        }
        if self.group == Group::Festivals && self.pos[1].year != year {
            self.festivals = festival_order(year);
        }
        self.pos[self.group as usize] = Position { year, index };
        self.refresh();
    }
    fn refresh(&mut self) {
        let pos = self.pos[self.group as usize];
        let day = self.group.day(pos.year, pos.index);
        let lunar = day.get_lunar_day();
        self.distance = day.subtract(self.today);
        self.date = format!(
            "{}年{}月{}日  ·  {}{}",
            day.get_year(),
            day.get_month(),
            day.get_day(),
            lunar.get_lunar_month().get_name(),
            lunar.get_name()
        );
    }
}

// 上巳按农历，清明按节气，两者在不同年份会互换先后，甚至落在同一天。
fn festival_order(year: isize) -> Vec<(usize, SolarDay)> {
    let mut order: Vec<_> = (0..FESTIVALS.len())
        .map(|i| (i, Group::Festivals.day(year, i)))
        .collect();
    order.sort_by_key(|(_, d)| (d.get_year(), d.get_month(), d.get_day()));
    order
}

#[cfg(test)]
mod tests {
    use super::*;
    use tyme4rs::tyme::festival::LUNAR_FESTIVAL_NAMES;
    #[test]
    fn items_and_real_dates_match_the_calendar() {
        for (i, term) in TERMS.iter().enumerate() {
            assert_eq!(
                SolarTerm::from_index(2026, i as isize + 1).get_name(),
                term.name
            );
        }
        for (i, name) in LUNAR_FESTIVAL_NAMES.iter().enumerate() {
            assert_eq!(
                super::super::festival_name(name.to_string()),
                FESTIVALS[i].name
            );
        }
        for item in TERMS.iter().chain(&FESTIVALS) {
            for text in [item.lines[0], item.lines[1], item.tip] {
                assert!((5..=22).contains(&text.chars().count()), "{text}");
            }
        }
        let mut book = Guide::new((2026, 12, 19)).unwrap();
        assert_eq!((book.story().name, book.distance), ("大雪", -12));
        book.open_highlight(1);
        assert_eq!((book.story().name, book.distance), ("冬至", 3));
        book.browse(1);
        assert_eq!(book.story().name, "小寒");
        assert!(book.date.starts_with("2027年1月"));
        book.browse(-1);
        assert_eq!(book.distance, 3);
        book.switch(Group::Festivals);
        assert_eq!((book.story().name, book.distance), ("冬至节", 3));
        assert!(Guide::new((2101, 1, 1)).is_none());
        assert!(Guide::new((2026, 2, 30)).is_none());
    }
    #[test]
    fn now_and_next_do_not_skip_current_term_or_tomorrows_festival() {
        for (date, expected) in [
            ((2026, 12, 19), vec!["大雪", "冬至"]),
            ((2026, 12, 22), vec!["冬至节", "小寒"]),
            ((2026, 12, 23), vec!["冬至", "小寒"]),
            ((2026, 4, 5), vec!["清明节", "上巳节"]),
            ((2026, 4, 6), vec!["清明", "上巳节"]),
            ((2026, 2, 15), vec!["立春", "除夕"]),
            ((2026, 2, 16), vec!["立春", "除夕", "春节"]),
            ((2026, 2, 17), vec!["立春", "春节", "雨水"]),
            ((2026, 1, 1), vec!["冬至", "小寒"]),
        ] {
            let mut b = Guide::new(date).unwrap();
            assert_eq!(
                b.highlights
                    .iter()
                    .map(|h| h.story().name)
                    .collect::<Vec<_>>(),
                expected
            );
            assert!(b.highlights[0].distance <= 0 && b.highlights.last().unwrap().distance > 0);
            for (i, name) in expected.into_iter().enumerate() {
                b.open_highlight(i);
                assert_eq!(b.story().name, name);
                assert_eq!(b.distance, b.highlights[i].distance);
            }
        }
    }
    #[test]
    fn lunar_year_end_leap_month_and_term_holiday_overlap() {
        let mut b = Guide::new((2025, 1, 28)).unwrap();
        assert_eq!((b.story().name, b.distance), ("除夕", 0));
        b.browse(1);
        assert_eq!((b.story().name, b.distance), ("春节", 1));
        b.browse(-1);
        assert_eq!((b.story().name, b.distance), ("除夕", 0));
        let mut b = Guide::new((2026, 4, 5)).unwrap();
        assert_eq!((b.story().name, b.distance), ("清明节", 0));
        b.browse(1);
        assert_eq!(b.story().name, "上巳节");
        b.switch(Group::Terms);
        assert_eq!((b.story().name, b.distance), ("清明", 0));
        let mut b = Guide::new((2023, 3, 23)).unwrap();
        assert_eq!(b.group, Group::Terms);
        b.switch(Group::Festivals);
        b.pick(2);
        assert!(b.date.starts_with("2024年"));
        for key in [(1901, 1, 1), (2026, 1, 1), (2026, 12, 30), (2100, 12, 31)] {
            let mut b = Guide::new(key).unwrap();
            for group in [Group::Terms, Group::Festivals] {
                b.switch(group);
                for index in 0..group.stories().len() {
                    b.pick(index);
                    assert_eq!(b.index(), index);
                    assert!(!b.date.is_empty());
                }
            }
        }
    }
}
