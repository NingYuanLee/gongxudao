//! 蹴鞠积分。列表保留原生滚动和键盘导航，只对可见行查时间与质量，不复制整份记录。
use super::*;
use crate::{
    icons::panels::{draw, Glyph},
    services::cuju,
};
use panel::{accent, label, primary, secondary, separator, solid, surface, tone};

pub(super) const ROW: i32 = 42;
pub(super) const TOP: i32 = 263;
const BAR: i32 = 187;

unsafe fn highlight(hwnd: HWND, value: settings::Difficulty) {
    for (i, d) in settings::Difficulty::ALL.into_iter().enumerate() {
        panel::mark_mode(GetDlgItem(hwnd, (LEVEL_FIRST + i) as i32), value == d);
    }
}
pub(super) unsafe fn set_difficulty(hwnd: HWND, level: settings::Difficulty) {
    let mut values = settings::snapshot();
    if values.cuju_difficulty == level {
        return;
    }
    values.cuju_difficulty = level;
    if let Err(err) = settings::save(values) {
        MessageBoxW(
            hwnd,
            wide(&format!("难度保存失败，已保留原设置。{err}")).as_ptr(),
            wide("蹴鞠积分").as_ptr(),
            MB_OK | MB_ICONERROR,
        );
        return;
    }
    highlight(hwnd, level);
}

pub(super) unsafe fn sync(hwnd: HWND, layout: bool) {
    if layout {
        highlight(hwnd, settings::snapshot().cuju_difficulty);
    }
    let s = cuju::snapshot();
    let list = GetDlgItem(hwnd, SCORE_LIST as i32);
    let changed = !panel::current(list, s.revision);
    if !changed && !layout {
        return;
    }
    let count = s.goals.len().min(i32::MAX as usize);
    if changed {
        let old = SendMessageW(list, LB_GETCOUNT, 0, 0).max(0) as usize;
        if old != count {
            let top = SendMessageW(list, LB_GETTOPINDEX, 0, 0).max(0) as usize;
            SendMessageW(list, LB_SETCOUNT, count, 0);
            if count > 0 {
                // 浏览旧记录时新增一行不挤走正在阅读的内容。停在顶部则跟进最新进球。
                let wanted = if top == 0 {
                    0
                } else {
                    top.saturating_add(count.saturating_sub(old)).min(count - 1)
                };
                SendMessageW(list, LB_SETTOPINDEX, wanted, 0);
            }
            InvalidateRect(list, null(), 0);
        }
        let button = GetDlgItem(hwnd, SCORE_CLEAR as i32);
        let undo = cuju::can_undo();
        SetWindowTextW(
            button,
            wide(if undo { "撤销清空" } else { "清空记录" }).as_ptr(),
        );
        EnableWindow(button, i32::from(undo || s.attempts > 0 || s.unsaved));
        panel::remember(list, s.revision);
        InvalidateRect(hwnd, null(), 0);
    }
    ShowWindow(
        list,
        if count == 0 {
            SW_HIDE
        } else {
            SW_SHOWNOACTIVATE
        },
    );
    scrollbar::sync(list);
}

pub(super) unsafe fn clear_or_undo(hwnd: HWND) {
    let undo = cuju::can_undo();
    let s = cuju::snapshot();
    if !undo && s.attempts == 0 && !s.unsaved {
        return;
    }
    let result = if undo {
        cuju::undo_clear()
    } else {
        cuju::clear()
    };
    if let Err(e) = result {
        let op = if undo { "恢复" } else { "清空" };
        MessageBoxW(
            hwnd,
            wide(&format!("未能{op}记录，{e}")).as_ptr(),
            wide("蹴鞠积分").as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
    sync(hwnd, false);
}

#[cfg(test)]
pub(in crate::island) unsafe fn check_clear(hwnd: HWND) {
    let s = cuju::snapshot();
    assert_eq!(s.attempts, 130);
    let list = GetDlgItem(hwnd, SCORE_LIST as i32);
    let clear = GetDlgItem(hwnd, SCORE_CLEAR as i32);
    SendMessageW(clear, BM_CLICK, 0, 0);
    assert_eq!(cuju::snapshot().metrics(), ["0 / 0", "—", "0", "—"]);
    assert_eq!(SendMessageW(list, LB_GETCOUNT, 0, 0), 0);
    assert_eq!(IsWindowVisible(list), 0);
    assert_eq!(window_text(clear), "撤销清空");
    SendMessageW(clear, BM_CLICK, 0, 0);
    assert_eq!(cuju::snapshot().metrics(), s.metrics());
    assert_eq!(cuju::snapshot().goals, s.goals);
    assert_eq!(window_text(clear), "清空记录");
    SendMessageW(clear, BM_CLICK, 0, 0);
}

// 表头、数据行以无滚动条时的内容区为基准，预留最右侧系统滚动条。
fn columns(w: i32) -> [i32; 5] {
    let width = w - 22;
    [
        0,
        width * 38 / 100,
        width * 65 / 100,
        width * 80 / 100,
        width,
    ]
}

pub(super) unsafe fn paint(dc: HDC, d: u32, m: &content::Layout) {
    let (x, w, h) = (m.x, m.w, m.h);
    let s = cuju::snapshot();
    let text = |left, top, width, height, value: &str, style, align| {
        label(
            dc,
            d,
            rect(d, left, top, width, height),
            value,
            style,
            align,
        )
    };
    let card = |y, height| {
        rounded(
            dc,
            rect(d, x, y, w, height),
            scale(20, d),
            surface(),
            separator(),
        )
    };
    text(
        x + w - 270,
        m.bounds(LEVEL_FIRST).1,
        70,
        30,
        "进球难度",
        (13, 500, secondary()),
        DT_CENTER,
    );
    card(82, 88);
    let values = s.metrics();
    let labels = [
        "总进球数 / 总蹴鞠次数",
        "总进球率",
        "近 100 次进球数",
        "近 100 次进球率",
    ];
    let splits = [0, w * 29 / 100, w * 49 / 100, w * 74 / 100, w];
    for i in 0..4 {
        let width = splits[i + 1] - splits[i];
        let left = x + splits[i];
        if i != 0 {
            let mut line = rect(d, left, 101, 1, 50);
            line.right = line.left + 1;
            solid(dc, line, separator());
        }
        let color = if i % 2 == 1 && s.attempts > 0 {
            accent()
        } else {
            primary()
        };
        text(
            left + 2,
            94,
            width - 4,
            20,
            labels[i],
            (12, 400, secondary()),
            DT_CENTER,
        );
        let size = if values[i].len() <= 9 {
            23
        } else if values[i].len() <= 11 {
            18
        } else {
            13
        };
        text(
            left + 3,
            115,
            width - 6,
            39,
            &values[i],
            (size, 600, color),
            DT_CENTER,
        );
    }
    card(BAR, h - BAR - 50);
    let l = x + 16;
    let inner = w - 32;
    text(
        l,
        BAR + 8,
        88,
        32,
        "进球记录",
        (16, 600, primary()),
        DT_LEFT,
    );
    if !s.goals.is_empty() {
        text(
            l + 83,
            BAR + 10,
            inner - 190,
            30,
            &format!("{} 球  ·  最近进球在前", s.goals.len()),
            (12, 400, secondary()),
            DT_LEFT,
        );
        let c = columns(inner);
        for (i, name) in ["进球时间", "进球质量", "准度", "碰撞次数"]
            .into_iter()
            .enumerate()
        {
            text(
                l + c[i],
                TOP - 30,
                c[i + 1] - c[i],
                26,
                name,
                (12, 500, secondary()),
                if i == 0 { DT_LEFT } else { DT_CENTER },
            );
        }
        panel::divider(dc, d, l, TOP - 1, inner);
    } else {
        let mid = (BAR + 36 + h - 50) / 2;
        let side = scale(36, d);
        draw(
            dc,
            scale(x + w / 2, d) - side / 2,
            scale(mid - 49, d),
            side,
            Glyph::Cuju,
            surface(),
            Some(accent()),
        );
        text(
            l,
            mid - 5,
            inner,
            26,
            "还没有进球",
            (15, 600, primary()),
            DT_CENTER,
        );
        text(
            l,
            mid + 23,
            inner,
            23,
            "试试让序仔沿着屏幕边缘反弹入洞。",
            (13, 400, secondary()),
            DT_CENTER,
        );
    }
    let (msg, color) = if s.unsaved {
        ("记录写入失败，本次新增数据可能无法保留。", panel::danger())
    } else {
        (
            "越靠近洞口中心，准度越高。每次反弹加 5 分，最多加 10 分，满分 100 分。",
            secondary(),
        )
    };
    text(x + 4, h - 43, w - 8, 27, msg, (12, 400, color), DT_LEFT);
}

pub(super) unsafe fn row(item: &DRAWITEMSTRUCT) {
    let index = item.itemID as usize;
    let s = cuju::snapshot();
    let Some(goal) = s.goals.iter().rev().nth(index) else {
        return;
    };
    let d = dpi(item.hwndItem);
    let m = content::metrics(GetParent(item.hwndItem));
    let c = columns(m.w - 32);
    let r = item.rcItem;
    let dc = item.hDC;
    solid(dc, r, surface());
    let cell = |i: usize| RECT {
        left: r.left + scale(c[i], d),
        right: r.left + scale(c[i + 1], d),
        ..r
    };
    label(dc, d, cell(0), &goal.time, (13, 400, primary()), DT_LEFT);
    let (wash, ink) = match goal.points() {
        90..=100 => (tone(0xffefcf, 0x53391f), tone(0x8a4b04, 0xffce83)),
        65..=89 => (tone(0xe0f6ef, 0x153f35), tone(0x076351, 0x81dfc8)),
        35..=64 => (tone(0xe6f1ff, 0x203b5a), tone(0x1c5c9d, 0x9bc5ff)),
        _ => (panel::well(), secondary()),
    };
    let area = cell(1);
    let center = (area.left + area.right) / 2;
    let half = scale(45, d).min((area.right - area.left) / 2 - 2);
    let middle = (area.top + area.bottom) / 2;
    let badge = RECT {
        left: center - half,
        right: center + half,
        top: middle - scale(13, d),
        bottom: middle + scale(13, d),
    };
    rounded(dc, badge, scale(12, d), wash, wash);
    label(
        dc,
        d,
        badge,
        &format!("{}  {} 分", goal.grade(), goal.points()),
        (12, 600, ink),
        DT_CENTER,
    );
    label(
        dc,
        d,
        cell(2),
        &format!("{}%", goal.accuracy),
        (13, 500, primary()),
        DT_CENTER,
    );
    label(
        dc,
        d,
        cell(3),
        &format!("{} 次", goal.bounces),
        (13, 400, secondary()),
        DT_CENTER,
    );
    if index + 1 < s.goals.len() {
        solid(
            dc,
            RECT {
                top: r.bottom - 1,
                ..r
            },
            separator(),
        );
    }
}
