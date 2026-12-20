//! 主岛农历和时间共用一扇按需创建的原生卡片。收起、换页和截图均保留当前计时。
use super::*;
use crate::services::{
    calendar::guide::{Date, Group, Guide},
    pomodoro::{Phase, Timer},
};
use std::{
    cell::{Cell, RefCell},
    time::Instant,
};

// 窗口过程、命中测试和岛体绘制都在 UI 线程。只传递卡片已采样的显示值，
// 避免窗口同步重入时借用 State，也不会建立第二个倒计时。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Countdown {
    pub phase: Phase,
    pub seconds: u64,
    pub running: bool,
    pub ringing: bool,
}
thread_local! {
    static READOUT: Cell<Option<Countdown>> = const {Cell::new(None)};
}
pub(super) fn countdown() -> Option<Countdown> {
    READOUT.get()
}
pub(super) fn ringing() -> bool {
    countdown().is_some_and(|c| c.ringing)
}
pub(super) fn digits(seconds: u64) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}
#[cfg(test)]
pub(super) fn preview_countdown(value: Option<Countdown>) {
    READOUT.set(value);
}

mod content;
#[cfg(test)]
mod tests;

const WIDTH: i32 = 360;
const HEIGHT: i32 = 424;
const CLOSE: i32 = 100;
const TODAY: i32 = 101;
const TERMS: i32 = 102;
const FESTS: i32 = 103;
const PREV: i32 = 104;
const LIST: i32 = 105;
const NEXT: i32 = 106;
const STORY: i32 = 107;
const LAST_STORY: i32 = STORY + 2;
const PICK: i32 = 110;
const LAST_PICK: i32 = PICK + 23;
const ADJUST: i32 = 140;
const PHASE: i32 = 141;
const LAST_PHASE: i32 = PHASE + 2;
const PLAY: i32 = 144;
const RESET: i32 = 145;
const DEFAULTS: i32 = 146;
const CANCEL: i32 = 147;
const SAVE: i32 = 148;
const MINUS: i32 = 150;
const LAST_MINUS: i32 = MINUS + 2;
const PLUS: i32 = 153;
const LAST_PLUS: i32 = PLUS + 2;
const EDIT: i32 = 156;
const DISMISS: i32 = 159;
const EDIT_FONT: &str = "GongxudaoPomodoroFont";

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
enum View {
    Overview,
    Guide,
    Directory,
    Timer,
    Adjust,
}
impl View {
    fn origin(self) -> usize {
        match self {
            Self::Overview | Self::Guide | Self::Directory => OPEN_ALMANAC,
            Self::Timer | Self::Adjust => OPEN_POMODORO,
        }
    }
}
struct State {
    dpi: u32,
    view: View,
    day: Date,
    today_label: String,
    guide: Option<Guide>,
    timer: Timer,
    seconds: u64,
    buttons: Vec<content::Button>,
    error: Option<&'static str>,
}
fn today() -> Date {
    let t = settings::clock();
    (t.wYear, t.wMonth, t.wDay)
}
impl State {
    fn new(dpi: u32) -> Self {
        let timer = Timer::new(settings::snapshot().pomodoro_minutes);
        Self {
            dpi,
            view: View::Timer,
            day: (0, 0, 0),
            today_label: String::new(),
            guide: None,
            seconds: timer.seconds(),
            timer,
            buttons: vec![],
            error: None,
        }
    }
    unsafe fn sample(&mut self, hwnd: HWND, now: Instant) -> bool {
        let seconds = self.timer.display_seconds(now);
        let changed = self.seconds != seconds;
        self.seconds = seconds;
        let display = (!self.timer.ready()).then_some(Countdown {
            phase: self.timer.phase,
            seconds,
            running: self.timer.running(),
            ringing: self.timer.ringing(),
        });
        let previous = READOUT.replace(display);
        if previous != display {
            let owner = GetWindow(hwnd, GW_OWNER);
            if !owner.is_null() {
                if previous.is_some() != display.is_some() {
                    // 只在整组出现或消失时移动插槽，暂停和秒数变化只刷新显示。
                    PostMessageW(owner, RELAYOUT, 0, 0);
                } else if IsWindowVisible(owner) != 0 {
                    InvalidateRect(owner, null(), 0);
                }
            }
        }
        changed
    }
    fn set_day(&mut self, day: Date) {
        self.day = day;
        let info = calendar::for_date(day.0, day.1, day.2);
        self.guide = Guide::new(day);
        self.today_label = if self.guide.is_some() {
            format!("{}  {}  ·  农历{}", info.date, info.weekday, info.lunar)
        } else {
            info.date.clone()
        };
        self.view = View::Overview;
    }
    fn open(&mut self, id: usize, day: Date) {
        self.error = None;
        if id == OPEN_ALMANAC {
            if self.day != day {
                self.set_day(day);
            } else {
                self.view = View::Overview;
                if let Some(g) = &mut self.guide {
                    g.home();
                }
            }
        } else {
            self.view = View::Timer;
        }
    }
    fn advance(&mut self, now: Instant) -> bool {
        let Some(done) = self.timer.update(now) else {
            return false;
        };
        let (title, body) = done.message();
        crate::notify::notifications::record_timer(title, body);
        true
    }
    fn navigate(&mut self, id: i32) {
        let Some(g) = self.guide.as_mut() else { return };
        match id {
            TERMS | FESTS => {
                g.switch(if id == TERMS {
                    Group::Terms
                } else {
                    Group::Festivals
                });
                if self.view == View::Overview {
                    self.view = View::Directory;
                }
            }
            STORY..=LAST_STORY => {
                g.open_highlight((id - STORY) as usize);
                self.view = View::Guide;
            }
            PREV => g.browse(-1),
            NEXT => g.browse(1),
            TODAY => {
                g.home();
                self.view = View::Overview;
            }
            LIST => {
                self.view = if self.view == View::Directory {
                    View::Guide
                } else {
                    View::Directory
                }
            }
            PICK..=LAST_PICK => {
                g.pick((id - PICK) as usize);
                self.view = View::Guide;
            }
            _ => {}
        }
    }
}

pub(super) struct Window {
    pub(super) hwnd: HWND,
    owner: HWND,
    // 在窗口销毁前地址保持不变。窗口过程只在 UI 线程同步访问此对象。
    state: Box<RefCell<State>>,
}

fn placement(body: RECT, work: RECT, center: i32, d: u32) -> (POINT, i32, i32, u32) {
    let max_w = (work.right - work.left - 2).max(1);
    let max_h = (work.bottom - work.top - 2).max(1);
    let fit = d
        .min((max_w * 96 / WIDTH) as u32)
        .min((max_h * 96 / HEIGHT) as u32)
        .max(1);
    let w = (scale(WIDTH, fit) + 2).min(work.right - work.left);
    let h = (scale(HEIGHT, fit) + 2).min(work.bottom - work.top);
    let gap = scale(8, d);
    let below = body.bottom + gap;
    let above = body.top - gap - h;
    let y = if below + h <= work.bottom {
        below
    } else if above >= work.top || body.top - work.top > work.bottom - body.bottom {
        above
    } else {
        below
    };
    let mut x = center - w / 2;
    // 侧边停靠且上下空间都不够时，优先让出主岛自身的再次点击区域。
    if below + h > work.bottom && above < work.top {
        if body.right + gap + w <= work.right {
            x = body.right + gap;
        } else if body.left - gap - w >= work.left {
            x = body.left - gap - w;
        }
    }
    (
        POINT {
            x: x.clamp(work.left, work.right - w),
            y: y.clamp(work.top, work.bottom - h),
        },
        w,
        h,
        fit,
    )
}

impl Window {
    pub(super) unsafe fn new(owner: HWND) -> Result<Self, String> {
        let class = wide("GongxudaoTimeCard");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class.as_ptr(),
            wide("共序岛").as_ptr(),
            WS_POPUP | WS_BORDER | WS_CLIPCHILDREN,
            0,
            0,
            WIDTH,
            HEIGHT,
            owner,
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let state = Box::new(RefCell::new(State::new(dpi(owner))));
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, std::ptr::from_ref(&*state) as isize);
        panel::style(hwnd);
        Ok(Self { hwnd, owner, state })
    }
    pub(super) fn report(&self) -> serde_json::Value {
        let s = self.state.borrow();
        let t = &s.timer;
        serde_json::json!({"phase":t.phase.name(),"state":if t.ringing(){"ringing"}else if t.running(){"running"}else if t.ready(){"ready"}else{"paused"},
             "remaining":t.display_seconds(Instant::now()),"completed":t.completed,"minutes":t.minutes})
    }
    pub(super) unsafe fn tool(
        &self,
        start: bool,
        args: &serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        use crate::services::tools::integer;
        let now = Instant::now();
        self.tick(now);
        if !start && args["action"] == "dismiss" {
            if !self.state.borrow().timer.ringing() {
                return Err("没有需要关闭的到点提醒。".into());
            }
            self.dismiss_alarm();
            return Ok(self.report());
        }
        if self.state.borrow().view == View::Adjust && self.visible() {
            return Err("请先保存或关闭番茄时钟的时长编辑。".into());
        }
        let mut s = self.state.borrow_mut();
        let t = &mut s.timer;
        if t.ringing() {
            return Err("番茄钟已到点，请先关闭提醒。".into());
        }
        let mut prefs = settings::snapshot();
        if start {
            if !t.ready() {
                return Err("已有番茄钟在运行或暂停，未覆盖现有进度。".into());
            }
            let phase = match args["phase"].as_str() {
                Some("short") => Phase::Short,
                Some("long") => Phase::Long,
                _ => Phase::Focus,
            };
            let mut minutes = prefs.pomodoro_minutes;
            if args.get("minutes").is_some() {
                minutes[phase as usize] = integer(args, "minutes", 1, 99)? as u8
            }
            t.minutes = minutes;
            t.select(phase);
            t.toggle(now);
        } else {
            match args["action"].as_str() {
                Some("pause") if t.running() => t.toggle(now),
                Some("resume") if !t.ready() && !t.running() => t.toggle(now),
                Some("reset") => {
                    t.reset();
                    t.minutes = prefs.pomodoro_minutes;
                }
                Some("configure") if t.ready() => {
                    let mut changed = false;
                    for (i, k) in ["focus", "short", "long"].into_iter().enumerate() {
                        if args.get(k).is_some() {
                            prefs.pomodoro_minutes[i] = integer(args, k, 1, 99)? as u8;
                            changed = true;
                        }
                    }
                    if !changed {
                        return Err("需要至少一项时长。".into());
                    }
                    let durations = prefs.pomodoro_minutes;
                    settings::save(prefs).map_err(|e| e.to_string())?;
                    t.minutes = durations;
                }
                _ => return Err("当前计时状态不适用此操作。".into()),
            }
        }
        s.sample(self.hwnd, now);
        let visible_timer = s.view == View::Timer && self.visible();
        drop(s);
        if visible_timer {
            if start {
                self.hide()
            } else {
                refresh(self.hwnd, &self.state)
            }
        }
        Ok(self.report())
    }
    pub(super) unsafe fn dismiss_alarm(&self) {
        acknowledge(self.hwnd, &self.state);
    }
    pub(super) unsafe fn visible(&self) -> bool {
        IsWindowVisible(self.hwnd) != 0
    }
    pub(super) unsafe fn visible_for(&self, id: usize) -> bool {
        self.visible() && self.state.borrow().view.origin() == id
    }
    pub(super) unsafe fn hide(&self) {
        ShowWindow(self.hwnd, SW_HIDE);
    }
    pub(super) unsafe fn theme(&self) {
        panel::style(self.hwnd);
    }
    unsafe fn position(&self) -> bool {
        let d = dpi(self.owner);
        let work = dock::work_area(self.owner);
        let mut r = RECT::default();
        GetWindowRect(self.owner, &mut r);
        let body = crate::shell::silhouette::body_rect(r, d);
        let id = self.state.borrow().view.origin();
        let (_, x, w) = information::current(d)
            .spans()
            .into_iter()
            .find(|(action, _, _)| *action == id)
            .unwrap();
        let center = body.left + scale(x + w / 2, d);
        let (p, width, height, fit) = placement(body, work, center, d);
        let changed = self.state.borrow().dpi != fit;
        self.state.borrow_mut().dpi = fit;
        panel::place(self.hwnd, p, width, height);
        changed
    }
    pub(super) unsafe fn show(&self, id: usize) {
        self.state.borrow_mut().open(id, today());
        SetWindowTextW(
            self.hwnd,
            wide(if id == OPEN_ALMANAC {
                "共序岛 · 岁时小贴士"
            } else {
                "共序岛 · 番茄时钟"
            })
            .as_ptr(),
        );
        self.position();
        refresh(self.hwnd, &self.state);
        self.reveal();
    }
    pub(super) unsafe fn reveal(&self) {
        ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        if !self.visible() {
            ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
    }
    pub(super) unsafe fn sync(&self) {
        if !self.visible() {
            return;
        }
        let resize = self.position();
        let date_changed = if self.state.borrow().view.origin() == OPEN_ALMANAC {
            let day = today();
            let mut s = self.state.borrow_mut();
            if s.day != day {
                s.set_day(day);
                true
            } else {
                false
            }
        } else {
            false
        };
        if resize || date_changed {
            refresh(self.hwnd, &self.state);
        }
    }
    pub(super) unsafe fn tick(&self, now: Instant) {
        let mut s = self.state.borrow_mut();
        if !s.timer.running() {
            return;
        }
        let done = s.advance(now);
        let changed = s.sample(self.hwnd, now);
        if !(done || changed) || s.view != View::Timer || !self.visible() {
            return;
        }
        let dial = content::dial_box(s.dpi);
        drop(s);
        if done {
            SendMessageW(GetDlgItem(self.hwnd, PLAY), WM_CANCELMODE, 0, 0);
            refresh(self.hwnd, &self.state);
        } else {
            InvalidateRect(self.hwnd, &dial, 0);
        }
    }
    pub(super) unsafe fn handle_key(&self, msg: &MSG) -> bool {
        if !self.visible() || (msg.hwnd != self.hwnd && IsChild(self.hwnd, msg.hwnd) == 0) {
            return false;
        }
        if msg.message == WM_KEYDOWN {
            let view = self.state.borrow().view;
            let key = msg.wParam as u16;
            let action = match key {
                VK_ESCAPE => match view {
                    View::Directory => LIST,
                    View::Adjust => CANCEL,
                    _ => CLOSE,
                },
                VK_LEFT if view == View::Guide => PREV,
                VK_RIGHT if view == View::Guide => NEXT,
                VK_RETURN if (EDIT..EDIT + 3).contains(&GetDlgCtrlID(msg.hwnd)) => SAVE,
                VK_RETURN if msg.hwnd != self.hwnd => {
                    SendMessageW(msg.hwnd, BM_CLICK, 0, 0);
                    return true;
                }
                _ => 0,
            };
            if action != 0 {
                SendMessageW(self.hwnd, WM_COMMAND, action as usize, 0);
                return true;
            }
        }
        IsDialogMessageW(self.hwnd, msg) != 0
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        READOUT.set(None);
        unsafe {
            if IsWindow(self.hwnd) != 0 {
                DestroyWindow(self.hwnd);
            }
        }
    }
}

unsafe fn child(hwnd: HWND, id: i32, title: &str, edit: bool) -> HWND {
    let existing = GetDlgItem(hwnd, id);
    if !existing.is_null() {
        return existing;
    }
    let (category, style) = if edit {
        ("EDIT", (ES_CENTER | ES_NUMBER | ES_AUTOHSCROLL) as u32)
    } else {
        ("BUTTON", BS_OWNERDRAW as u32)
    };
    let h = CreateWindowExW(
        0,
        wide(category).as_ptr(),
        wide(title).as_ptr(),
        WS_CHILD | WS_TABSTOP | style,
        0,
        0,
        1,
        1,
        hwnd,
        id as HMENU,
        GetModuleHandleW(null()),
        null(),
    );
    if !h.is_null() {
        if edit {
            SendMessageW(h, EM_SETLIMITTEXT, 2, 0);
        } else {
            panel::track(h, false);
        }
    }
    h
}
unsafe fn place_child(h: HWND, r: RECT) {
    SetWindowPos(
        h,
        null_mut(),
        r.left,
        r.top,
        r.right - r.left,
        r.bottom - r.top,
        SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOREDRAW,
    );
}

unsafe fn refresh(hwnd: HWND, cell: &RefCell<State>) {
    // 先释放可变借用，再向原生控件发消息。显隐或失焦可能同步回调本窗口。
    let (previous, buttons, view, d) = {
        let mut s = cell.borrow_mut();
        s.sample(hwnd, Instant::now());
        let next = content::buttons(&s);
        let old = std::mem::replace(&mut s.buttons, next.clone());
        (old, next, s.view, s.dpi)
    };
    for b in previous {
        if !buttons.iter().any(|other| other.id == b.id) {
            let h = GetDlgItem(hwnd, b.id);
            panel::update_hot(h, 0);
            ShowWindow(h, SW_HIDE);
        }
    }
    for b in buttons {
        let h = child(hwnd, b.id, b.label, false);
        if h.is_null() {
            continue;
        }
        if window_text(h) != b.label {
            SetWindowTextW(h, wide(b.label).as_ptr());
        }
        EnableWindow(h, b.enabled as i32);
        place_child(h, b.r);
    }
    if view == View::Adjust {
        let f = font(d, 16, 600, "Segoe UI");
        let old = GetPropW(hwnd, wide(EDIT_FONT).as_ptr()) as HFONT;
        SetPropW(hwnd, wide(EDIT_FONT).as_ptr(), f);
        for i in 0..3 {
            let h = child(hwnd, EDIT + i, "", true);
            SendMessageW(h, WM_SETFONT, f as usize, 0);
            place_child(h, content::edit_bounds(d, i));
        }
        if !old.is_null() {
            DeleteObject(old);
        }
    } else {
        for i in 0..3 {
            let h = GetDlgItem(hwnd, EDIT + i);
            if !h.is_null() {
                ShowWindow(h, SW_HIDE);
            }
        }
    }
    RedrawWindow(hwnd, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
}
unsafe fn set_minutes(hwnd: HWND, minutes: [u8; 3]) {
    for (i, v) in minutes.into_iter().enumerate() {
        SetWindowTextW(
            GetDlgItem(hwnd, EDIT + i as i32),
            wide(&v.to_string()).as_ptr(),
        );
    }
}
unsafe fn configure(hwnd: HWND, cell: &RefCell<State>) {
    let mut minutes = [0u8; 3];
    for (i, slot) in minutes.iter_mut().enumerate() {
        let edit = GetDlgItem(hwnd, EDIT + i as i32);
        let Some(v) = window_text(edit)
            .parse::<u8>()
            .ok()
            .filter(|n| (1..=99).contains(n))
        else {
            cell.borrow_mut().error = Some("请为每一段填写 1 至 99 的整数。");
            SetFocus(edit);
            SendMessageW(edit, EM_SETSEL, 0, -1);
            InvalidateRect(hwnd, null(), 0);
            return;
        };
        *slot = v;
    }
    let mut prefs = settings::snapshot();
    if prefs.pomodoro_minutes != minutes {
        prefs.pomodoro_minutes = minutes;
        if settings::save(prefs).is_err() {
            cell.borrow_mut().error = Some("保存失败，请检查设置目录是否可写。");
            InvalidateRect(hwnd, null(), 0);
            return;
        }
    }
    let mut s = cell.borrow_mut();
    s.timer.minutes = minutes;
    s.error = None;
    s.view = View::Timer;
}
unsafe fn acknowledge(hwnd: HWND, cell: &RefCell<State>) {
    if !cell.borrow_mut().timer.acknowledge() {
        return;
    }
    cell.borrow_mut().timer.minutes = settings::snapshot().pomodoro_minutes;
    if cell.borrow().view == View::Timer {
        ShowWindow(hwnd, SW_HIDE);
        refresh(hwnd, cell);
    } else {
        // 提醒期间用户可能正在翻阅节气，不要收起或改变该页。
        cell.borrow_mut().sample(hwnd, Instant::now());
    }
}

unsafe fn execute(hwnd: HWND, cell: &RefCell<State>, id: i32) {
    if id == CLOSE {
        ShowWindow(hwnd, SW_HIDE);
        return;
    }
    if !cell
        .borrow()
        .buttons
        .iter()
        .any(|b| b.id == id && b.enabled)
    {
        return;
    }
    if id == DISMISS {
        acknowledge(hwnd, cell);
        return;
    }
    let now = Instant::now();
    if cell.borrow_mut().advance(now) && matches!(id, PLAY | RESET) {
        refresh(hwnd, cell);
        return;
    }
    let view = cell.borrow().view;
    let started = view == View::Timer && id == PLAY && cell.borrow().timer.ready();
    match view {
        View::Overview | View::Guide | View::Directory => cell.borrow_mut().navigate(id),
        View::Timer => {
            let mut s = cell.borrow_mut();
            match id {
                ADJUST if s.timer.ready() => {
                    s.error = None;
                    s.view = View::Adjust;
                }
                PLAY => s.timer.toggle(now),
                RESET => {
                    s.timer.reset();
                    s.timer.minutes = settings::snapshot().pomodoro_minutes;
                }
                PHASE..=LAST_PHASE => s.timer.select(Phase::ALL[(id - PHASE) as usize]),
                _ => return,
            }
        }
        View::Adjust => match id {
            SAVE => configure(hwnd, cell),
            CANCEL => cell.borrow_mut().view = View::Timer,
            DEFAULTS => {
                set_minutes(hwnd, settings::POMODORO_MINUTES);
                cell.borrow_mut().error = None;
                InvalidateRect(hwnd, null(), 0);
                return;
            }
            MINUS..=LAST_MINUS | PLUS..=LAST_PLUS => {
                let (slot, step) = if id >= PLUS {
                    (id - PLUS, 1)
                } else {
                    (id - MINUS, -1)
                };
                let h = GetDlgItem(hwnd, EDIT + slot);
                let value = window_text(h).parse::<i32>().unwrap_or_default();
                SetWindowTextW(h, wide(&(value + step).clamp(1, 99).to_string()).as_ptr());
                cell.borrow_mut().error = None;
                InvalidateRect(hwnd, null(), 0);
                return;
            }
            _ => return,
        },
    }
    refresh(hwnd, cell);
    if started {
        ShowWindow(hwnd, SW_HIDE);
    } else if id == ADJUST {
        let minutes = cell.borrow().timer.minutes;
        set_minutes(hwnd, minutes);
        let first = GetDlgItem(hwnd, EDIT);
        SetFocus(first);
        SendMessageW(first, EM_SETSEL, 0, -1);
    } else if view == View::Adjust && cell.borrow().view == View::Timer {
        SetFocus(GetDlgItem(hwnd, ADJUST));
    } else if (STORY..=LAST_PICK).contains(&id) {
        SetFocus(GetDlgItem(hwnd, LIST));
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_NCDESTROY {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        let f = RemovePropW(hwnd, wide(EDIT_FONT).as_ptr()) as HFONT;
        if !f.is_null() {
            DeleteObject(f);
        }
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let Some(cell) = (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<State>).as_ref()
    else {
        return DefWindowProcW(hwnd, msg, wp, lp);
    };
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            if let Ok(state) = cell.try_borrow() {
                content::paint(dc, &state, ps.rcPaint);
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_DRAWITEM if lp != 0 => {
            if let Ok(state) = cell.try_borrow() {
                content::paint_button(&state, &*(lp as *const DRAWITEMSTRUCT));
            }
            1
        }
        WM_COMMAND if (wp >> 16) == BN_CLICKED as usize => {
            execute(hwnd, cell, (wp & 0xffff) as i32);
            0
        }
        WM_CTLCOLOREDIT => {
            let dc = wp as HDC;
            SetBkColor(dc, panel::well());
            SetTextColor(dc, panel::primary());
            SetDCBrushColor(dc, panel::well());
            GetStockObject(DC_BRUSH) as LRESULT
        }
        WM_CLOSE => {
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

impl Island {
    pub(super) unsafe fn toggle_time_card(&mut self, id: usize) {
        if let Some(w) = self.time_card.as_ref().filter(|w| w.visible_for(id)) {
            w.hide();
            return;
        }
        if self.time_card.is_none() {
            match Window::new(self.hwnd) {
                Ok(w) => self.time_card = Some(w),
                Err(err) => {
                    MessageBoxW(
                        self.hwnd,
                        wide(&err).as_ptr(),
                        wide("无法打开时间卡片").as_ptr(),
                        MB_OK | MB_ICONERROR,
                    );
                    return;
                }
            }
        }
        if let Some(window) = &self.notices {
            window.hide();
        }
        if let Some(window) = &self.clipboard_panel {
            window.hide();
        }
        if let Some(window) = &self.weather_card {
            window.hide();
        }
        if let Some(w) = &self.time_card {
            w.show(id);
        }
    }
}
