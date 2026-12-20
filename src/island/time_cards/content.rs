//! 岁时小贴士和番茄时钟的版式。排版、焦点反馈和实际可点击区域共用同一份按钮定义。
use super::*;
use crate::icons::time_cards::{self as art, almanac};
use panel::{accent, canvas, primary, secondary, solid, surface, tone, well};

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Close,
    Link,
    Segment(bool),
    Tile(bool),
    Secondary,
    Primary,
    Step,
    Story(usize),
}

#[derive(Clone, Copy)]
pub(super) struct Button {
    pub id: i32,
    pub label: &'static str,
    pub r: RECT,
    pub enabled: bool,
    style: Style,
}
impl Button {
    fn new(
        d: u32,
        id: i32,
        label: &'static str,
        style: Style,
        (x, y, w, h): (i32, i32, i32, i32),
    ) -> Self {
        Self {
            id,
            label,
            r: rect(d, x, y, w, h),
            enabled: true,
            style,
        }
    }
    fn available(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}
const PORTIONS: [&str; 3] = ["专注", "短休息", "长休息"];

pub(super) fn buttons(state: &State) -> Vec<Button> {
    use Style::*;
    let d = state.dpi;
    let b = |id, label, kind, r| Button::new(d, id, label, kind, r);
    let mut all = vec![b(CLOSE, "关闭", Close, (311, 11, 34, 32))];
    match state.view {
        View::Overview => {
            let Some(book) = &state.guide else { return all };
            let count = book.highlights.len() as i32;
            let spacing = 306 / count;
            for (i, h) in book.highlights.iter().enumerate() {
                all.push(b(
                    STORY + i as i32,
                    h.story().name,
                    Story(i),
                    (16, 70 + i as i32 * spacing, 328, spacing - 9),
                ));
            }
            all.push(b(TERMS, "二十四节气", Secondary, (16, 377, 160, 34)));
            all.push(b(FESTS, "传统节日", Secondary, (184, 377, 160, 34)));
        }
        View::Guide | View::Directory => {
            let Some(book) = &state.guide else { return all };
            let terms = book.group == Group::Terms;
            all.push(b(TODAY, "今日", Link, (251, 11, 52, 32)));
            all.push(b(TERMS, "二十四节气", Segment(terms), (19, 75, 161, 30)));
            all.push(b(FESTS, "传统节日", Segment(!terms), (180, 75, 161, 30)));
            if state.view == View::Directory {
                let cols = if terms { 4 } else { 3 };
                let width = 336 / cols;
                for (i, story) in book.group.stories().iter().enumerate() {
                    let n = i as i32;
                    all.push(b(
                        PICK + n,
                        story.name,
                        Tile(i == book.index()),
                        (16 + (n % cols) * width, 124 + n / cols * 41, width - 8, 34),
                    ));
                }
                all.push(b(LIST, "返回介绍", Secondary, (16, 379, 328, 32)));
            } else {
                all.push(b(PREV, "上一项", Secondary, (16, 377, 92, 34)));
                all.push(b(
                    LIST,
                    if terms {
                        "全部节气"
                    } else {
                        "全部节日"
                    },
                    Secondary,
                    (117, 377, 126, 34),
                ));
                all.push(b(NEXT, "下一项", Secondary, (252, 377, 92, 34)));
            }
        }
        View::Timer => {
            let t = &state.timer;
            all.push(b(ADJUST, "时长", Link, (251, 11, 52, 32)).available(t.ready()));
            for (i, name) in PORTIONS.into_iter().enumerate() {
                let selected = i == t.phase as usize;
                all.push(
                    b(
                        PHASE + i as i32,
                        name,
                        Segment(selected),
                        (19 + i as i32 * 107, 75, if i == 2 { 108 } else { 107 }, 30),
                    )
                    .available(!t.ringing() && (t.ready() || selected)),
                );
            }
            if t.ringing() {
                all.push(b(DISMISS, "关闭提醒", Primary, (16, 368, 328, 42)));
                return all;
            }
            let start = if t.running() {
                "暂停"
            } else if !t.ready() {
                "继续"
            } else {
                match t.phase {
                    Phase::Focus => "开始专注",
                    Phase::Short => "开始短休息",
                    Phase::Long => "开始长休息",
                }
            };
            all.push(b(PLAY, start, Primary, (16, 368, 218, 42)));
            all.push(b(RESET, "重置", Secondary, (244, 368, 100, 42)).available(!t.ready()));
        }
        View::Adjust => {
            for i in 0..3 {
                let y = 96 + 68 * i;
                all.push(b(MINUS + i, "−", Step, (136, y, 32, 32)));
                all.push(b(PLUS + i, "+", Step, (244, y, 32, 32)));
            }
            all.push(b(DEFAULTS, "恢复默认", Link, (18, 292, 88, 32)));
            all.push(b(CANCEL, "取消", Secondary, (16, 368, 110, 42)));
            all.push(b(SAVE, "保存时长", Primary, (136, 368, 208, 42)));
        }
    }
    all
}
pub(super) fn edit_bounds(d: u32, i: i32) -> RECT {
    rect(d, 181, 100 + 68 * i, 50, 24)
}
fn focus_color(t: &Timer) -> u32 {
    match t.phase {
        Phase::Focus => tone(0xd73f34, 0xe94f40),
        Phase::Short => tone(0x11805d, 0x098660),
        Phase::Long => tone(0x3669ce, 0x366cdc),
    }
}
pub(super) unsafe fn paint_button(s: &State, item: &DRAWITEMSTRUCT) {
    use Style::*;
    let Some(btn) = s.buttons.iter().find(|b| b.id == item.CtlID as i32) else {
        return;
    };
    let d = s.dpi;
    let hot = btn.enabled && panel::hot(item.hwndItem) != 0;
    let pressed = item.itemState & ODS_SELECTED != 0;
    let focus = item.itemState & ODS_FOCUS != 0 && item.itemState & ODS_NOFOCUSRECT == 0;
    let r = item.rcItem;
    panel::buffer(item.hDC, r, |dc| {
        if btn.style == Close {
            panel::close(dc, d, r, canvas(), hot || pressed, focus);
            return;
        }
        if let Story(i) = btn.style {
            if let Some(book) = &s.guide {
                let h = &book.highlights[i];
                let entry = h.story();
                let (wash, ink) = story_colors(entry.name);
                let fill = if pressed {
                    panel::selection()
                } else if i == 0 || hot {
                    wash
                } else {
                    surface()
                };
                solid(dc, r, canvas());
                rounded(
                    dc,
                    r,
                    scale(15, d),
                    fill,
                    if focus || hot { ink } else { fill },
                );
                let small = book.highlights.len() > 2;
                let text = |x, y, w, ht, txt: &str, style| {
                    panel::label(dc, d, rect(d, x, y, w, ht), txt, style, DT_LEFT)
                };
                let status = if i == 0 {
                    if h.group == Group::Festivals {
                        "今日节气与节日".into()
                    } else if h.distance == 0 {
                        "今日交节".into()
                    } else {
                        "当前节气".into()
                    }
                } else if h.distance == 0 {
                    "今日节日".into()
                } else {
                    format!(
                        "{}天后 · {}",
                        h.distance,
                        if h.group == Group::Terms {
                            "节气"
                        } else {
                            "节日"
                        }
                    )
                };
                let caption = format!("{status}   ·   {}", h.date);
                text(
                    15,
                    if small { 6 } else { 11 },
                    230,
                    19,
                    &caption,
                    (12, 500, ink),
                );
                text(
                    14,
                    if small { 24 } else { 30 },
                    213,
                    if small { 30 } else { 34 },
                    entry.name,
                    (if small { 21 } else { 24 }, 700, ink),
                );
                let side = if small { 48 } else { 66 };
                almanac::card(
                    dc,
                    scale(316 - side, d),
                    scale(if small { 6 } else { 4 }, d),
                    scale(side, d),
                    entry.name,
                    fill,
                    true,
                );
                if !small {
                    for (n, line) in entry.lines.iter().enumerate() {
                        text(15, 66 + n as i32 * 20, 298, 21, line, (13, 400, primary()));
                    }
                }
                let top = if small { 56 } else { 110 };
                text(15, top, 298, 23, entry.tip, (13, 600, ink));
            }
            return;
        }
        let outer = match btn.style {
            Segment(_) => well(),
            Step => surface(),
            _ => canvas(),
        };
        let (mut fill, mut fg) = match btn.style {
            Segment(true) => (surface(), primary()),
            Segment(false) => (if hot { panel::hover() } else { well() }, secondary()),
            Tile(true) => (panel::selection(), accent()),
            Tile(false) | Secondary => (if hot { panel::hover() } else { surface() }, primary()),
            Link => (if hot { well() } else { canvas() }, accent()),
            Step => (if hot { panel::selection() } else { well() }, accent()),
            Primary => (
                if s.view == View::Timer {
                    focus_color(&s.timer)
                } else {
                    panel::blue()
                },
                panel::WHITE,
            ),
            Close | Story(_) => unreachable!(),
        };
        if !btn.enabled {
            fg = tone(0x96969f, 0x777780);
        }
        if btn.style == Primary && (hot || pressed) {
            let factor = if pressed { 0.8 } else { 0.92 };
            fill = rgb(
                ((fill & 255) as f32 * factor) as u32,
                (((fill >> 8) & 255) as f32 * factor) as u32,
                (((fill >> 16) & 255) as f32 * factor) as u32,
            );
        } else if pressed {
            fill = panel::selection();
        }
        solid(dc, r, outer);
        let radius = if matches!(btn.style, Segment(_)) {
            8
        } else {
            11
        };
        rounded(
            dc,
            r,
            scale(radius, d),
            fill,
            if focus { accent() } else { fill },
        );
        if let Tile(active) = btn.style {
            let side = scale(22, d);
            let gap = scale(5, d);
            let width = scale(13, d) * btn.label.chars().count() as i32;
            let left = (r.left + r.right - side - gap - width) / 2;
            almanac::card(
                dc,
                left,
                (r.top + r.bottom - side) / 2,
                side,
                btn.label,
                fill,
                false,
            );
            let label = RECT {
                left: left + side + gap,
                ..r
            };
            panel::label(
                dc,
                d,
                label,
                btn.label,
                (13, if active { 600 } else { 500 }, fg),
                DT_LEFT,
            );
            return;
        }
        let size = match btn.style {
            Step => 20,
            Primary => 15,
            _ => 13,
        };
        panel::label(
            dc,
            d,
            r,
            btn.label,
            (
                size,
                if matches!(btn.style, Primary | Segment(true)) {
                    600
                } else {
                    500
                },
                fg,
            ),
            DT_CENTER,
        );
    });
}

fn story_colors(name: &str) -> (u32, u32) {
    almanac::card_colors(name, crate::config::theme::is_light())
        .unwrap_or_else(|| (surface(), primary()))
}

unsafe fn guide(dc: HDC, s: &State) {
    let d = s.dpi;
    let text = |x, y, w, h, value: &str, style| {
        panel::label(dc, d, rect(d, x, y, w, h), value, style, DT_LEFT)
    };
    text(18, 9, 220, 34, "岁时小贴士", (21, 700, primary()));
    text(20, 42, 320, 22, &s.today_label, (12, 400, secondary()));
    let Some(book) = &s.guide else {
        text(
            20,
            131,
            320,
            36,
            "当前日期的农历暂不可用",
            (17, 600, primary()),
        );
        text(
            20,
            174,
            320,
            30,
            "可查询 1901 至 2100 年的日期。",
            (13, 400, secondary()),
        );
        return;
    };
    if s.view == View::Overview {
        return;
    }
    rounded(dc, rect(d, 16, 72, 328, 36), scale(11, d), well(), well());
    if s.view == View::Directory {
        return;
    }
    let entry = book.story();
    let (wash, ink) = story_colors(entry.name);
    rounded(dc, rect(d, 16, 120, 328, 124), scale(16, d), wash, wash);
    almanac::card(
        dc,
        scale(225, d),
        scale(127, d),
        scale(110, d),
        entry.name,
        wash,
        true,
    );
    let relative = match book.distance {
        0 => "今天".to_string(),
        1 => "明天".to_string(),
        -1 => "昨天".to_string(),
        n if n > 0 => format!("{n} 天后"),
        n => format!("{} 天前", -n),
    };
    text(32, 133, 190, 22, &relative, (13, 600, ink));
    text(30, 155, 191, 45, entry.name, (31, 700, ink));
    text(32, 202, 202, 24, &book.date, (12, 500, ink));
    for (i, line) in entry.lines.iter().enumerate() {
        text(21, 255 + i as i32 * 23, 319, 23, line, (14, 400, primary()));
    }
    rounded(
        dc,
        rect(d, 16, 312, 328, 54),
        scale(12, d),
        surface(),
        surface(),
    );
    text(29, 316, 288, 20, "小贴士", (11, 600, ink));
    text(29, 335, 300, 23, entry.tip, (13, 500, primary()));
}

pub(super) fn dial_box(d: u32) -> RECT {
    rect(d, 78, 115, 204, 204)
}
unsafe fn timer(dc: HDC, s: &State, dirty: RECT) {
    let d = s.dpi;
    let t = &s.timer;
    let text = |x, y, w, h, value: &str, style, align| {
        panel::label(dc, d, rect(d, x, y, w, h), value, style, align)
    };
    if dirty.top < scale(112, d) {
        art::tomato(dc, scale(15, d), scale(12, d), scale(27, d), canvas());
        text(
            49,
            9,
            191,
            34,
            if s.view == View::Adjust {
                "计时时长"
            } else {
                "番茄时钟"
            },
            (21, 700, primary()),
            DT_LEFT,
        );
        let info = if s.view == View::Adjust {
            "每一段可设置 1–99 分钟".into()
        } else {
            format!("本次已完成 {} 次专注", t.completed)
        };
        text(20, 42, 320, 22, &info, (12, 400, secondary()), DT_LEFT);
    }
    if s.view == View::Adjust {
        rounded(
            dc,
            rect(d, 16, 78, 328, 204),
            scale(14, d),
            surface(),
            surface(),
        );
        for i in 0..3 {
            let y = 78 + i * 68;
            if i > 0 {
                panel::divider(dc, d, 32, y, 296);
            }
            text(
                32,
                y,
                99,
                68,
                PORTIONS[i as usize],
                (14, 600, primary()),
                DT_LEFT,
            );
            text(286, y, 48, 68, "分钟", (13, 400, secondary()), DT_LEFT);
            rounded(
                dc,
                rect(d, 175, y + 16, 62, 36),
                scale(9, d),
                well(),
                well(),
            );
        }
        text(
            20,
            327,
            324,
            24,
            s.error.unwrap_or("每完成 4 次专注，下一段为长休息。"),
            (
                13,
                400,
                if s.error.is_some() {
                    panel::danger()
                } else {
                    secondary()
                },
            ),
            DT_LEFT,
        );
        return;
    }
    if dirty.top < scale(112, d) {
        rounded(dc, rect(d, 16, 72, 328, 36), scale(11, d), well(), well());
    }
    let bounds = dial_box(d);
    let side = scale(204, d);
    let color = match t.phase {
        Phase::Focus => tone(0xf15c45, 0xff745e),
        Phase::Short => tone(0x2aaa80, 0x54d5a6),
        Phase::Long => tone(0x5184e4, 0x7baeff),
    };
    art::dial(
        dc,
        bounds.left,
        bounds.top,
        side,
        canvas(),
        color,
        if t.ringing() {
            1.
        } else {
            s.seconds as f32 / t.seconds() as f32
        },
    );
    let mode = if t.running() {
        match t.phase {
            Phase::Focus => "专注中",
            Phase::Short | Phase::Long => "休息中",
        }
    } else if t.ringing() {
        if t.phase == Phase::Focus {
            "专注完成"
        } else {
            "休息结束"
        }
    } else if t.ready() {
        t.phase.name()
    } else {
        "已暂停"
    };
    text(108, 157, 144, 24, mode, (14, 500, secondary()), DT_CENTER);
    let digits = digits(s.seconds);
    text(104, 181, 152, 64, &digits, (47, 600, primary()), DT_CENTER);
    let done = if (t.phase != Phase::Focus || t.ringing())
        && t.completed > 0
        && t.completed.is_multiple_of(4)
    {
        4
    } else {
        t.completed % 4
    };
    for i in 0..4 {
        let dot = rect(d, 148 + i * 19, 260, 8, 8);
        let fill = if i < done as i32 {
            color
        } else {
            tone(0xd9dade, 0x535358)
        };
        rounded(dc, dot, scale(8, d), fill, fill);
    }
    if dirty.bottom <= scale(321, d) {
        return;
    }
    let hint = if t.ringing() {
        "双击主岛的番茄或序仔，也能关闭提醒".to_string()
    } else if t.running() {
        "收起窗口后继续计时，到点由序仔提醒".to_string()
    } else if !t.ready() {
        "已保留剩余时间，点继续接着计时".to_string()
    } else if t.phase == Phase::Focus {
        format!(
            "专注后休息 {} 分钟，每 4 轮长休息 {} 分钟",
            t.minutes[1], t.minutes[2]
        )
    } else {
        format!("休息结束后，下一轮专注 {} 分钟", t.minutes[0])
    };
    text(12, 326, 336, 27, &hint, (13, 400, secondary()), DT_CENTER);
}

pub(super) unsafe fn paint(dc: HDC, s: &State, dirty: RECT) {
    panel::buffer(dc, dirty, |dc| {
        solid(dc, dirty, canvas());
        match s.view {
            View::Overview | View::Guide | View::Directory => guide(dc, s),
            View::Timer | View::Adjust => timer(dc, s, dirty),
        }
    });
}
