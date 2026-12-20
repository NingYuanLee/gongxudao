//! 主屏查看和单步输入。以刚才的画面、窗口和焦点校验目标，不执行命令或粘贴剪贴板。
use super::*;
use crate::services::{
    screen::{self, Frame},
    tools::{integer, text},
};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;

pub(super) struct Observation {
    pub image: Arc<Frame>,
    size: [i32; 2],
    focus: HWND,
    field: HWND,
}
#[derive(PartialEq, Debug)]
enum Op {
    Click(bool),
    Scroll(i32),
    Type(String),
    Key(u16),
}
struct Proposal {
    op: Op,
    point: Option<[i32; 2]>,
}
fn parse(a: &Value, w: i32, h: i32) -> Result<Proposal, String> {
    let reason = text(a, "reason")?;
    if reason.chars().count() > 128 {
        return Err("请简要说明这一步的目标。".into());
    }
    let op = match a["action"].as_str() {
        Some("click") => Op::Click(false),
        Some("double_click") => Op::Click(true),
        Some("scroll") => {
            let steps = integer(a, "ticks", -8, 8)?;
            if steps == 0 {
                return Err("滚动量不能为零。".into());
            }
            Op::Scroll(steps as i32)
        }
        Some("type") => {
            let s = a["text"].as_str().ok_or("缺少输入内容。")?;
            if s.is_empty()
                || s.encode_utf16().count() > 300
                || s.chars().any(|c| {
                    c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                })
            {
                return Err("一次只输入 1–300 个普通字符，不包含换行或控制符。".into());
            }
            Op::Type(s.to_owned())
        }
        Some("key") => {
            let k = text(a, "key")?;
            let vk = match k.as_str() {
                "enter" => VK_RETURN,
                "escape" => VK_ESCAPE,
                "tab" => VK_TAB,
                "backspace" => VK_BACK,
                "space" => VK_SPACE,
                "up" => VK_UP,
                "down" => VK_DOWN,
                "left" => VK_LEFT,
                "right" => VK_RIGHT,
                "home" => VK_HOME,
                "end" => VK_END,
                _ => return Err("不支持此按键。".into()),
            };
            Op::Key(vk)
        }
        _ => return Err("电脑操作类型无效。".into()),
    };
    let point = if matches!(op, Op::Click(_) | Op::Scroll(_)) {
        Some([
            integer(a, "x", 0, (w - 1) as i64)? as i32,
            integer(a, "y", 0, (h - 1) as i64)? as i32,
        ])
    } else {
        None
    };
    Ok(Proposal { op, point })
}
fn mouse(flags: u32, data: i32, dx: i32, dy: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: data as u32,
                dwFlags: flags,
                ..MOUSEINPUT::default()
            },
        },
    }
}
fn keyboard(key: u16, scan: u16, flags: u32) -> [INPUT; 2] {
    [flags, flags | KEYEVENTF_KEYUP].map(|dw| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: scan,
                dwFlags: dw,
                ..KEYBDINPUT::default()
            },
        },
    })
}
fn inputs(op: &Op, at: POINT, size: [i32; 2]) -> Vec<INPUT> {
    let mut events = Vec::new();
    if matches!(op, Op::Click(_) | Op::Scroll(_)) {
        let pixel = |x: i32, w: i32| {
            ((x as i64 * 65536 + 32768) / i64::from(w.max(1))).clamp(0, 65535) as i32
        };
        events.push(mouse(
            MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE,
            0,
            pixel(at.x, size[0]),
            pixel(at.y, size[1]),
        ));
    }
    match op {
        Op::Click(twice) => {
            for _ in 0..if *twice { 2 } else { 1 } {
                events.push(mouse(MOUSEEVENTF_LEFTDOWN, 0, 0, 0));
                events.push(mouse(MOUSEEVENTF_LEFTUP, 0, 0, 0));
            }
        }
        Op::Scroll(ticks) => events.push(mouse(MOUSEEVENTF_WHEEL, ticks * 120, 0, 0)),
        Op::Type(s) => {
            for u in s.encode_utf16() {
                events.extend(keyboard(0, u, KEYEVENTF_UNICODE))
            }
        }
        Op::Key(vk) => events.extend(keyboard(
            *vk,
            0,
            if matches!(*vk, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_HOME | VK_END) {
                KEYEVENTF_EXTENDEDKEY
            } else {
                0
            },
        )),
    }
    events
}
unsafe fn dimensions() -> [i32; 2] {
    [GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)]
}
unsafe fn focus() -> (HWND, HWND) {
    let top = GetForegroundWindow();
    let mut g = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..GUITHREADINFO::default()
    };
    if !top.is_null() {
        GetGUIThreadInfo(GetWindowThreadProcessId(top, null_mut()), &mut g);
    }
    (top, g.hwndFocus)
}
unsafe fn is_ours(h: HWND) -> bool {
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    pid == GetCurrentProcessId()
}
fn same_target(before: &Frame, after: &Frame, point: [i32; 2]) -> bool {
    if (before.width, before.height) != (after.width, after.height) {
        return false;
    }
    let [x, y] = point;
    let (mut changed, mut n) = (0, 0);
    for j in (y - 14).max(0)..=(y + 14).min(before.height - 1) {
        for i in (x - 20).max(0)..=(x + 20).min(before.width - 1) {
            let p = ((j * before.width + i) * 4) as usize;
            changed += usize::from((p..p + 3).any(|k| before.bgra[k].abs_diff(after.bgra[k]) > 30));
            n += 1;
        }
    }
    n != 0 && changed * 12 < n
}
unsafe fn checked_step(obs: &Observation, p: &Proposal) -> Result<(), String> {
    let [w, h] = obs.size;
    if dimensions() != obs.size {
        return Err("显示器尺寸变了，已停止。".into());
    }
    let coord = |x: i32, to: i32, n: i32| {
        ((i64::from(x) * 2 + 1) * i64::from(to) / (i64::from(n) * 2)) as i32
    };
    let at = p
        .point
        .map(|[x, y]| POINT {
            x: coord(x, w, obs.image.width),
            y: coord(y, h, obs.image.height),
        })
        .unwrap_or_default();
    let current = || {
        if p.point.is_some() {
            WindowFromPoint(at)
        } else {
            let (top, field) = focus();
            if top == obs.focus && field == obs.field {
                field
            } else {
                null_mut()
            }
        }
    };
    let target = current();
    if target.is_null() || is_ours(target) {
        return Err("没有可核对的外部目标，或焦点已改变。请重新选择目标。".into());
    }
    let top = GetAncestor(target, GA_ROOT);
    let mut class = [0; 120];
    let len = GetClassNameW(top, class.as_mut_ptr(), class.len() as i32);
    let kind = String::from_utf16_lossy(&class[..len.max(0) as usize]);
    if matches!(
        kind.as_str(),
        "ConsoleWindowClass"
            | "CASCADIA_HOSTING_WINDOW_CLASS"
            | "Credential Dialog Xaml Host"
            | "Windows.UI.Core.CoreWindow"
    ) || GetWindowLongW(target, GWL_STYLE) as u32 & ES_PASSWORD as u32 != 0 && {
        let mut cls = [0; 12];
        let n = GetClassNameW(target, cls.as_mut_ptr(), 12);
        String::from_utf16_lossy(&cls[..n.max(0) as usize])
            .to_lowercase()
            .contains("edit")
    } {
        return Err("此目标需要用户亲自操作。".into());
    }
    DwmFlush();
    if IsWindow(target) == 0
        || dimensions() != obs.size
        || current() != target
        || GetAncestor(target, GA_ROOT) != top
    {
        return Err("操作目标或焦点变了，已停止。".into());
    }
    if let Some(point) = p.point {
        let frame = screen::capture(1600)?;
        if !same_target(&obs.image, &frame, point) {
            return Err("目标区域的画面已改变，为避免点错已停止。".into());
        }
    }
    if [
        VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN, VK_LBUTTON, VK_RBUTTON,
    ]
    .iter()
    .any(|&k| GetAsyncKeyState(k as i32) < 0)
        || current() != target
    {
        return Err("按键或焦点已改变，没有发送输入。".into());
    }
    let events = inputs(&p.op, at, obs.size);
    if SendInput(
        events.len() as u32,
        events.as_ptr(),
        size_of::<INPUT>() as i32,
    ) != events.len() as u32
    {
        return Err("Windows 未完整接收操作，已停止，请检查目标窗口。".into());
    }
    Ok(())
}
impl Island {
    unsafe fn with_desktop<T>(
        &mut self,
        pet: &mut pet::Pet,
        f: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        let handles = [
            self.assistant.chat.as_ref().map(|w| w.hwnd),
            self.assistant.editor.as_ref().map(|w| w.hwnd),
            self.panel.as_ref().map(|w| w.hwnd),
            self.notices.as_ref().map(|w| w.hwnd),
            self.clipboard_panel.as_ref().map(|w| w.hwnd),
            self.weather_card.as_ref().map(|w| w.hwnd),
            self.time_card.as_ref().map(|w| w.hwnd),
            Some(self.hwnd),
        ];
        let visible: Vec<_> = handles
            .into_iter()
            .flatten()
            .filter(|&h| IsWindowVisible(h) != 0)
            .collect();
        self.bubble.hide();
        pet.dismiss_menu();
        for &h in &visible {
            ShowWindow(h, SW_HIDE);
        }
        DwmFlush();
        let result = f();
        for &h in visible.iter().rev() {
            if IsWindow(h) != 0 {
                ShowWindow(h, SW_SHOWNA);
            }
        }
        self.notification_frame(pet);
        result
    }
    pub(super) unsafe fn capture_island(&mut self, pet: &mut pet::Pet) -> Result<Frame, String> {
        self.with_desktop(pet, || screen::capture(1600))
    }
    pub(super) unsafe fn refresh_screen(
        &mut self,
        pet: &mut pet::Pet,
        a: &mut Active,
    ) -> Result<(), String> {
        let v = self.with_desktop(pet, || {
            let (focus, field) = focus();
            Ok(Observation {
                focus,
                field,
                size: dimensions(),
                image: Arc::new(screen::capture(1600)?),
            })
        })?;
        a.context["image"] = json!({"width":v.image.width,"height":v.image.height,"origin":"主屏左上角为 (0,0)，向右、向下为正，坐标只用图像像素"});
        a.visual = Some(v);
        Ok(())
    }
    pub(super) unsafe fn visual_step(
        &mut self,
        pet: &mut pet::Pet,
        a: &mut Active,
        key: &str,
        args: &Value,
    ) -> Result<Value, String> {
        if a.task.is_some() || !a.provider.images {
            return Err("本次请求没有图像权限。".into());
        }
        if key == "screen_view" {
            self.refresh_screen(pet, a)?;
            return Ok(a.context["image"].clone());
        }
        let obs = a.visual.as_ref().ok_or("请先在本次请求中查看主屏。")?;
        let p = parse(args, obs.image.width, obs.image.height)?;
        self.with_desktop(pet, || checked_step(obs, &p))?;
        a.refresh_after = Some(Instant::now() + Duration::from_millis(290));
        Ok(json!({"sent":true,"next":"根据更新后的主屏核实操作结果，不要重复发送。"}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_input_sent_while_testing_desktop_contract() {
        let parse_action = |v| parse(&v, 800, 450);
        assert!(parse_action(json!({"action":"click","reason":"test","x":800,"y":0})).is_err());
        assert!(parse_action(json!({"action":"type","reason":"test","text":"a\nb"})).is_err());
        assert!(parse_action(json!({"action":"key","reason":"test","key":"ctrl+r"})).is_err());
        let t = parse_action(json!({"action":"type","reason":"test","text":"中文"})).unwrap();
        assert_eq!(inputs(&t.op, POINT::default(), [800, 450]).len(), 4);
        let frame = |b| Frame {
            width: 30,
            height: 30,
            bgra: vec![b; 3600],
        };
        assert!(same_target(&frame(12), &frame(18), [12, 1]));
        assert!(!same_target(&frame(12), &frame(88), [23, 24]));
    }
}
