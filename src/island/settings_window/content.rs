//! 设置页内容的逻辑坐标和绘制。控件与分组按同一几何布局，窄窗时缩短间距。
use super::*;
use crate::icons::panels::{draw, Glyph};
use panel::{
    accent, canvas, divider, label, primary, secondary, separator, sidebar, solid, surface, tone,
    well,
};

pub(super) const RAIL: i32 = 196;
pub(super) struct Layout {
    pub x: i32,
    pub w: i32,
    pub h: i32,
    compact: bool,
    a: i32,
    step: i32,
    b: i32,
    c: i32,
    col: i32,
}
impl Layout {
    pub fn new(width: i32, h: i32) -> Self {
        let w = (width - RAIL - 48).clamp(400, 752);
        let x = RAIL + (width - RAIL - w) / 2;
        let compact = h < 550;
        let (a, step, gap, b_height) = if compact {
            (76, 42, 12, 94)
        } else {
            (88, 52, 20, 120)
        };
        let b = a + 2 * step + gap;
        let c = b + b_height + gap;
        let col = (w - 60) / 3;
        Self {
            x,
            w,
            h,
            compact,
            a,
            step,
            b,
            c,
            col,
        }
    }
    pub fn nav(&self, index: usize) -> (i32, i32, i32, i32) {
        let step = ((self.h - 100) / PAGE_COUNT as i32).clamp(31, 46);
        let i = index as i32;
        (10, 73 + i * step + (i / 3) * 7, RAIL - 20, step - 4)
    }
    pub fn weather_box(&self, d: u32) -> RECT {
        rect(d, self.x + 18, 116, 32, 32)
    }
    pub fn clock_box(&self, d: u32) -> RECT {
        rect(d, self.x + 16, 103, 194, 56)
    }
    pub fn bounds(&self, id: usize) -> (i32, i32, i32, i32) {
        let (x, w, h) = (self.x, self.w, self.h);
        let r = x + w - 16;
        let left = x + 16;
        let field = self.col;
        let kinetic = |i: i32| left + i * (field + 14);
        let row = self.c + if self.compact { 38 } else { 48 };
        let input = self.b + if self.compact { 30 } else { 40 };
        match source_control(id) {
            Some((index, true)) => (r - 44, source_row(index), 44, 26),
            Some((index, false)) => (left, source_row(index) + 28, w - 42, 22),
            None => match id {
                RESET_HOME => (r - 156, 111, 156, 32),
                THEME => (r - 174, 103, 174, 152),
                PREVIEW_LIGHT | PREVIEW_DARK => {
                    let width = (w - 16) / 2;
                    (
                        x + if id == PREVIEW_LIGHT { 0 } else { width + 16 },
                        207,
                        width,
                        135,
                    )
                }
                SPEED => (r - 182, self.a + (self.step - 28) / 2, 182, 264),
                DRAG_STRENGTH => (r - 182, self.a + self.step + (self.step - 28) / 2, 182, 256),
                DRAG_DAMPING => (kinetic(0) + 9, input + 4, field - 18, 20),
                CUJU_WIND => (kinetic(1) + 9, input + 4, field - 18, 20),
                DRAG_RESTITUTION => (kinetic(2) + 9, input + 4, field - 18, 20),
                MODE_STATUS => (
                    left,
                    self.c + if self.compact { 10 } else { 15 },
                    w - 32,
                    22,
                ),
                FOLLOW_MODE | NOTIFICATION_MODE | PET_ACTIONS | CUJU_MODE => {
                    let index = match id {
                        FOLLOW_MODE => 0,
                        NOTIFICATION_MODE => 1,
                        PET_ACTIONS => 2,
                        _ => 3,
                    };
                    let block = (w - 32 + 8) / 4;
                    (left + block * index, row, block - 8, 30)
                }
                SCORE_LIST => (
                    left,
                    scores::TOP,
                    w - 32,
                    (h - scores::TOP - 66).max(scores::ROW * 2),
                ),
                LEVEL_FIRST..=LEVEL_LAST => (
                    x + w - 192 + (id - LEVEL_FIRST) as i32 * 66,
                    if self.compact { 13 } else { 19 },
                    60,
                    30,
                ),
                SCORE_CLEAR => (r - 92, 195, 92, 32),
                TEST_NOTIFICATION => (left, row + if self.compact { 42 } else { 54 }, self.col, 30),
                TIME_ZONE => (left, 286, w - 32, 320),
                WEATHER_REFRESH => (left, 190, 108, 32),
                LOCATION_SETTINGS => (left + 120, 190, 108, 32),
                WEATHER_OFF => (r - 98, 190, 98, 32),
                WEATHER_SOURCE => (r - 122, 268, 122, 32),
                BT_REFRESH => (r - 190, 101, 72, 32),
                BT_SETTINGS => (r - 108, 101, 108, 32),
                BT_STATUS => (left, 107, w - 240, 24),
                BT_LIST => (left, 160, w - 32, (h - 242).max(120)),
                PROVIDERS => (left + 78, 94, w - 214, 264),
                PROBE => (r - 88, 92, 88, 32),
                ADD_TASK => (r - 110, 158, 110, 32),
                TASK_LIST => (left, 202, w - 32, (h - 254).max(116)),
                TASK_STATUS => (x, h - 35, w, 22),
                SYSTEM_NOTICE_SETTINGS => (left, source_row(sources::SOURCES.len()) + 12, 160, 32),
                CLIPBOARD_TOGGLE => (r - 44, 105, 44, 26),
                CLIPBOARD_CLEAR => (r - 96, 215, 96, 32),
                CLIPBOARD_STATUS => (left, 237, w - 150, 24),
                SETTINGS_STATUS => (x, h - 34, w, 24),
                _ => (left, 96, w - 32, 32),
            },
        }
    }
}
pub(super) unsafe fn theme_tile(item: &DRAWITEMSTRUCT) {
    let d = dpi(item.hwndItem);
    let dc = item.hDC;
    let light = item.CtlID as usize == PREVIEW_LIGHT;
    let active = light == crate::config::theme::is_light();
    let focus = item.itemState & (ODS_FOCUS | ODS_NOFOCUSRECT) == ODS_FOCUS;
    let hovered = panel::hot(item.hwndItem) != 0;
    let pressed = item.itemState & ODS_SELECTED != 0;
    let r = item.rcItem;
    let width = (r.right - r.left) * 96 / d as i32;
    let border = if focus || active || hovered {
        accent()
    } else {
        separator()
    };
    let fill = if pressed {
        well()
    } else if hovered {
        panel::hover()
    } else {
        surface()
    };
    solid(dc, r, canvas());
    rounded(dc, r, scale(23, d), fill, border);
    if active || focus {
        let gap = scale(2, d);
        let inside = RECT {
            top: gap,
            left: gap,
            right: r.right - gap,
            bottom: r.bottom - gap,
        };
        rounded(
            dc,
            inside,
            scale(19, d),
            fill,
            if focus { accent() } else { fill },
        );
    }
    preview::paint(dc, d, width, light, fill);
    label(
        dc,
        d,
        rect(d, 15, 93, width - 70, 36),
        &window_text(item.hwndItem),
        (14, 500, primary()),
        DT_LEFT,
    );
    if active {
        draw(
            dc,
            scale(width - 35, d),
            scale(101, d),
            scale(18, d),
            Glyph::Check,
            fill,
            Some(accent()),
        );
    }
}
pub(super) unsafe fn metrics(hwnd: HWND) -> Layout {
    let mut area = RECT::default();
    GetClientRect(hwnd, &mut area);
    let d = dpi(hwnd) as i32;
    Layout::new(area.right * 96 / d, area.bottom * 96 / d)
}
pub(super) unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dest = BeginPaint(hwnd, &mut ps);
    let d = dpi(hwnd);
    let m = metrics(hwnd);
    let selected = page(hwnd);
    let area = ps.rcPaint;
    let inside = |r: RECT| {
        area.left >= r.left && area.right <= r.right && area.top >= r.top && area.bottom <= r.bottom
    };
    if selected == Page::Weather && inside(m.weather_box(d)) {
        m.weather_icon(dest, d, &weather::view());
    } else {
        panel::buffer(dest, area, |dc| {
            if selected == Page::Clock && inside(m.clock_box(d)) {
                solid(dc, area, surface());
                time(dc, d, &m, &settings::clock());
                return;
            }
            solid(dc, area, canvas());
            if area.left < scale(RAIL, d) {
                m.rail(hwnd, dc, d);
            }
            if area.right > scale(RAIL, d) {
                m.page(dc, d, selected);
            }
        });
    }
    EndPaint(hwnd, &ps);
}

unsafe fn time(dc: HDC, d: u32, m: &Layout, t: &SYSTEMTIME) {
    label(
        dc,
        d,
        m.clock_box(d),
        &format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond),
        (36, 500, primary()),
        DT_LEFT,
    );
}

impl Layout {
    unsafe fn rail(&self, hwnd: HWND, dc: HDC, d: u32) {
        let mut rail = rect(d, 0, 0, RAIL, self.h + 1);
        solid(dc, rail, sidebar());
        rail.left = rail.right - 1;
        solid(dc, rail, tone(0xd7d7de, 0x141416));
        let s = scale(36, d);
        let logo = SendMessageW(hwnd, WM_GETICON, ICON_BIG as usize, 0) as HICON;
        if logo.is_null() {
            draw(
                dc,
                scale(19, d),
                scale(17, d),
                s,
                Glyph::Paw,
                sidebar(),
                None,
            );
        } else {
            DrawIconEx(
                dc,
                scale(19, d),
                scale(17, d),
                logo,
                s,
                s,
                0,
                null_mut(),
                DI_NORMAL,
            );
        }
        label(
            dc,
            d,
            rect(d, 66, 13, 116, 25),
            "共序岛",
            (16, 600, primary()),
            DT_LEFT,
        );
        label(
            dc,
            d,
            rect(d, 66, 37, 116, 19),
            "桌面伙伴",
            (12, 400, secondary()),
            DT_LEFT,
        );
        for i in [3, 6, 9] {
            let (_, y, _, _) = self.nav(i);
            divider(dc, d, 19, y - 6, RAIL - 38);
        }
    }
    unsafe fn weather_icon(&self, dc: HDC, d: u32, view: &weather::View) {
        if let Some(icon) = view.icon {
            crate::icons::weather_icon::draw_on(
                dc,
                d,
                self.x + 18,
                116,
                32,
                icon,
                view.stale,
                crate::icons::seconds_now(),
                surface(),
            );
        } else {
            solid(dc, self.weather_box(d), surface());
        }
    }
    unsafe fn page(&self, dc: HDC, d: u32, page: Page) {
        let (x, w, h) = (self.x, self.w, self.h);
        let header = if self.compact { 13 } else { 19 };
        label(
            dc,
            d,
            rect(d, x, header, w, 32),
            TITLES[page as usize],
            (23, 600, primary()),
            DT_LEFT,
        );
        label(
            dc,
            d,
            rect(d, x, header + 33, w, 22),
            NOTES[page as usize],
            (13, 400, secondary()),
            DT_LEFT,
        );
        let l = x + 16;
        let span = w - 32;
        let card = |top, height| {
            rounded(
                dc,
                rect(d, x, top, w, height),
                scale(23, d),
                surface(),
                separator(),
            )
        };
        let row = |y: i32, title: &str, sub: &str, width: i32| {
            label(
                dc,
                d,
                rect(d, l, y, width, 23),
                title,
                (14, 600, primary()),
                DT_LEFT,
            );
            label(
                dc,
                d,
                rect(d, l, y + 24, width, 21),
                sub,
                (12, 400, secondary()),
                DT_LEFT,
            );
        };
        let title = |y, value: &str| {
            label(
                dc,
                d,
                rect(d, l, y, span, 24),
                value,
                (14, 600, primary()),
                DT_LEFT,
            )
        };
        let note = |y, value: &str| {
            label(
                dc,
                d,
                rect(d, l, y, span, 20),
                value,
                (12, 400, secondary()),
                DT_LEFT,
            )
        };
        let rule = |y| divider(dc, d, l, y, span);
        match page {
            Page::General => {
                card(88, 78);
                row(
                    104,
                    "主岛位置",
                    "拖动主岛，松手后自动贴近屏幕边缘。",
                    span - 164,
                );
                label(
                    dc,
                    d,
                    rect(d, x, 186, w, 24),
                    "使用提示",
                    (15, 600, primary()),
                    DT_LEFT,
                );
                let tips = [
                    (
                        Glyph::Paw,
                        "双击洞口或洞里的序仔收放主岛",
                        "洞外双击滚去卖萌，途中或演完后 6 秒内再双击回家。",
                    ),
                    (
                        Glyph::Mouse,
                        "洞外长按序仔放大，松开后回弹",
                        "悬停选动作或对话。拖到洞口松手，序仔会拉帘回家。",
                    ),
                    (
                        Glyph::Pin,
                        "重新打开设置",
                        "关闭设置后仍会运行。点任务栏托盘里的序仔即可回来。",
                    ),
                ];
                let height = if self.compact { 62 } else { 72 };
                card(218, height * 3);
                for (i, (glyph, title, sub)) in tips.into_iter().enumerate() {
                    let y = 218 + height * i as i32;
                    if i > 0 {
                        divider(dc, d, l + 38, y, span - 38);
                    }
                    draw(
                        dc,
                        scale(l, d),
                        scale(y + (height - 23) / 2, d),
                        scale(23, d),
                        glyph,
                        surface(),
                        Some(accent()),
                    );
                    label(
                        dc,
                        d,
                        rect(d, l + 38, y + height / 2 - 23, span - 38, 23),
                        title,
                        (14, 600, primary()),
                        DT_LEFT,
                    );
                    label(
                        dc,
                        d,
                        rect(d, l + 38, y + height / 2 + 1, span - 38, 20),
                        sub,
                        (13, 400, secondary()),
                        DT_LEFT,
                    );
                }
            }
            Page::Theme => {
                card(88, 60);
                title(106, "主题模式");
                label(
                    dc,
                    d,
                    rect(d, x, 174, w, 24),
                    "主岛外观",
                    (15, 600, primary()),
                    DT_LEFT,
                );
                note(
                    360,
                    "选择「跟随系统」后，外观会随 Windows 应用模式自动切换。",
                );
            }
            Page::Animation => {
                let (a, b, c, step) = (self.a, self.b, self.c, self.step);
                card(a, step * 2);
                rule(a + step);
                for (i, (title, sub)) in [
                    ("动画倍速", "只改变序仔的动作速度，计时不变"),
                    ("拖拽力度", "设为 0 时松手即停，数值越大甩得越远"),
                ]
                .into_iter()
                .enumerate()
                {
                    let top = a + i as i32 * step;
                    if self.compact {
                        label(
                            dc,
                            d,
                            rect(d, l, top, span - 190, step),
                            title,
                            (14, 500, primary()),
                            DT_LEFT,
                        );
                    } else {
                        row(top + 4, title, sub, span - 190);
                    }
                }
                let input = b + if self.compact { 30 } else { 40 };
                card(b, if self.compact { 94 } else { 120 });
                let field = self.col;
                for (i, s) in ["阻尼系数", "挑战风力", "恢复系数 (%)"].iter().enumerate()
                {
                    let left = l + i as i32 * (field + 14);
                    label(
                        dc,
                        d,
                        rect(d, left, input - 26, field, 24),
                        s,
                        (13, 500, primary()),
                        DT_LEFT,
                    );
                    rounded(
                        dc,
                        rect(d, left, input, field, 28),
                        scale(13, d),
                        well(),
                        well(),
                    );
                }
                note(
                    input + if self.compact { 32 } else { 37 },
                    "阻尼与风力单位均为 DIP/s²。风力 0–4000，仅挑战档生效。",
                );
                card(c, if self.compact { 122 } else { 148 });
                let row = c + if self.compact { 38 } else { 48 };
                rule(row + if self.compact { 36 } else { 42 });
                label(
                    dc,
                    d,
                    rect(
                        d,
                        l + self.col + 14,
                        row + if self.compact { 42 } else { 54 },
                        span - self.col - 14,
                        30,
                    ),
                    "序仔会举起喇叭，消息列表会收到一条测试通知。",
                    (12, 400, secondary()),
                    DT_LEFT,
                );
            }
            Page::Clock => {
                let now = settings::clock();
                let info = calendar::for_date(now.wYear, now.wMonth, now.wDay);
                card(88, 142);
                time(dc, d, self, &now);
                label(
                    dc,
                    d,
                    rect(d, l + 194, 104, span - 194, 25),
                    &format!("{}  {}", info.date, info.weekday),
                    (15, 600, primary()),
                    DT_RIGHT,
                );
                label(
                    dc,
                    d,
                    rect(d, l + 194, 132, span - 194, 20),
                    &info.lunar,
                    (13, 400, accent()),
                    DT_RIGHT,
                );
                rule(166);
                note(175, &info.term_hint);
                note(197, &info.festival_hint);
                card(249, 82);
                title(257, "时钟时区");
                note(346, "只调整共序岛的时间。农历、节气和节日均在本机计算。");
            }

            Page::Weather => {
                let view = weather::view();
                card(88, 150);
                label(
                    dc,
                    d,
                    rect(d, l, 96, span, 21),
                    &view.heading,
                    (
                        12,
                        500,
                        if view.stale {
                            panel::danger()
                        } else {
                            secondary()
                        },
                    ),
                    DT_LEFT,
                );
                self.weather_icon(dc, d, &view);
                let offset = if view.icon.is_some() { 44 } else { 0 };
                label(
                    dc,
                    d,
                    rect(d, l + offset, 117, span - offset, 31),
                    &view.summary,
                    (16, 600, primary()),
                    DT_LEFT,
                );
                note(149, &view.details);
                rule(177);
                card(256, 56);
                title(272, "天气数据来源");
                note(327, "每 15 分钟自动更新。设备定位需获得 Windows 授权。");
                note(351, "位置用于查询天气和地名，共序岛不保存定位历史。");
            }
            Page::Bluetooth => {
                card(88, (h - 144).max(202));
                rule(147);
            }
            Page::Notifications => {
                let bottom = source_row(sources::SOURCES.len());
                card(88, bottom + 56 - 88);
                for (index, source) in sources::SOURCES.iter().enumerate() {
                    let y = source_row(index);
                    title(y + 1, source.name);
                    rule(y + 62);
                }
                let y = bottom + 76;
                note(y, "已有消息只同步到列表。序仔收到新消息时才会提醒你。");
                note(
                    y + 24,
                    "同一条消息更新时不重复提醒。来源移除消息时，列表同步移除。",
                );
                note(
                    y + 48,
                    "在共序岛中标记已读会更新未读数，不会清除来源中的消息。",
                );
            }
            Page::Cuju => scores::paint(dc, d, self),
            Page::Clipboard => {
                card(88, 76);
                row(
                    104,
                    "记录剪贴板历史",
                    "关闭后停止记录，已保存的历史仍然保留。",
                    span - 56,
                );
                card(190, 82);
                title(205, "本地历史");
                note(288, "最多保留 100 条文字和 30 张图片，合计不超过 50 MB。");
                note(312, "历史只保存在本机。请仅允许信任的工具读取剪贴板。");
            }
            Page::Tasks => {
                card(80, 56);
                title(96, "本机代理");
                card(146, h - 190);
                title(162, &assistant::task_summary());
                rule(197);
            }
        }
    }
}
