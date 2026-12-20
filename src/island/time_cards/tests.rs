//! 岁时与计时卡片的边界、窗口和交互检查。原生窗口测试单独在隔离目录运行。
use super::*;

#[test]
fn card_anchors_never_leave_the_work_area() {
    for d in [96, 120, 144, 192, 216, 240, 288] {
        for work in [
            RECT {
                left: -1920,
                top: -72,
                right: 0,
                bottom: 1010,
            },
            RECT {
                left: 100,
                top: 20,
                right: 790,
                bottom: 600,
            },
        ] {
            for y in [
                work.top,
                (work.top + work.bottom) / 2,
                work.bottom - scale(32, d),
            ] {
                let body = RECT {
                    left: work.left + 8,
                    top: y,
                    right: work.left + 502,
                    bottom: y + scale(32, d),
                };
                for x in [work.left, work.left + 120, work.right] {
                    let (p, w, h, fit) = placement(body, work, x, d);
                    assert!(
                        p.x >= work.left
                            && p.y >= work.top
                            && p.x + w <= work.right
                            && p.y + h <= work.bottom
                    );
                    assert!(scale(WIDTH, fit) <= w && scale(HEIGHT, fit) <= h);
                }
            }
        }
    }
}

#[test]
#[ignore = "run alone with synthetic dates and a private LOCALAPPDATA below target"]
fn native_time_cards() {
    use crate::config::theme::{self, Choice};
    use crate::island::tests::capture_theme_preview;
    use crate::notify::notifications;
    use std::time::Duration;
    let root = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap());
    assert!(root.starts_with(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target")));
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if std::env::var_os("GONGXUDAO_PANEL_96").is_some() {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE);
        }
        let owner = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            wide("STATIC").as_ptr(),
            null(),
            WS_POPUP,
            90,
            32,
            800,
            90,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!owner.is_null());
        let w = Window::new(owner).unwrap();
        panel_review::cloak(w.hwnd);
        let win = w.hwnd;
        let h = |id| GetDlgItem(win, id);
        let click = |id| {
            assert!(
                IsWindowVisible(h(id)) != 0 && IsWindowEnabled(h(id)) != 0,
                "hidden button {id}"
            );
            SendMessageW(h(id), BM_CLICK, 0, 0);
        };
        let shot = |name: &str| {
            let mut area = RECT::default();
            GetClientRect(win, &mut area);
            for b in &w.state.borrow().buttons {
                assert_ne!(IsWindowVisible(h(b.id)), 0, "missing {name} {}", b.id);
                assert!(
                    b.r.left >= 0
                        && b.r.top >= 0
                        && b.r.bottom <= area.bottom + 1
                        && b.r.right <= area.right + 1,
                    "{name} out of bounds {}",
                    b.id
                );
            }
            if std::env::var_os("GONGXUDAO_ART_CHECK").is_some() {
                capture_theme_preview(win, name);
            }
        };
        let at = |date| {
            w.state.borrow_mut().set_day(date);
            refresh(win, &w.state);
        };
        w.show(OPEN_ALMANAC);
        eprintln!(
            "display DPI {}, content {}",
            dpi(owner),
            w.state.borrow().dpi
        );
        for (name, choice) in [("light", Choice::Light), ("dark", Choice::Dark)] {
            theme::apply(choice);
            w.theme();
            w.show(OPEN_ALMANAC);
            at((2026, 12, 19));
            shot(&format!("overview-{name}"));
            click(STORY);
            assert_eq!(
                w.state.borrow().guide.as_ref().unwrap().story().name,
                "大雪"
            );
            click(TODAY);
            click(STORY + 1);
            shot(&format!("winter-{name}"));
            click(NEXT);
            assert_eq!(
                w.state.borrow().guide.as_ref().unwrap().story().name,
                "小寒"
            );
            click(PREV);
            click(LIST);
            shot(&format!("terms-{name}"));
            for (index, scene) in [(2, "spring"), (10, "summer"), (17, "autumn")] {
                click(PICK + index);
                shot(&format!("{scene}-{name}"));
                click(LIST);
            }
            click(FESTS);
            shot(&format!("holidays-{name}"));
            click(PICK + 8);
            shot(&format!("midautumn-{name}"));
            for (day, primary, file) in [
                ((2026, 4, 5), "清明节", "qingming"),
                ((2026, 12, 22), "冬至节", "solstice"),
            ] {
                at(day);
                assert_eq!(
                    w.state.borrow().guide.as_ref().unwrap().highlights[0]
                        .story()
                        .name,
                    primary
                );
                assert_eq!(
                    calendar::for_date(day.0, day.1, day.2).emblem(),
                    Some(primary)
                );
                shot(&format!("{file}-{name}"));
                click(STORY);
                assert_eq!(
                    w.state.borrow().guide.as_ref().unwrap().story().name,
                    primary
                );
                click(TODAY);
            }
            at((2026, 2, 17));
            shot(&format!("holiday-{name}"));
            click(STORY + 1);
            shot(&format!("newyear-{name}"));
            click(TODAY);
            w.sync();
            assert_eq!(w.state.borrow().day, today());
            click(CLOSE);
            assert!(!w.visible());
            w.show(OPEN_POMODORO);
            click(PHASE);
            assert!(countdown().is_none());
            shot(&format!("timer-{name}"));
            click(PLAY);
            assert!(!w.visible());
            assert!(w.state.borrow().timer.running());
            w.show(OPEN_POMODORO);
            w.tick(Instant::now() + Duration::from_secs(496));
            let active = countdown().unwrap();
            assert_eq!(active.phase, Phase::Focus);
            assert!(active.running);
            assert_eq!(active.seconds, w.state.borrow().seconds);
            assert!((1002..=1004).contains(&active.seconds));
            shot(&format!("active-{name}"));
            click(PLAY);
            shot(&format!("paused-{name}"));
            assert!(!w.state.borrow().timer.running() && !w.state.borrow().timer.ready());
            let paused = countdown().unwrap();
            assert!(!paused.running);
            w.tick(Instant::now() + Duration::from_secs(2100));
            assert_eq!(countdown(), Some(paused));
            click(PLAY);
            assert!(countdown().unwrap().running);
            click(RESET);
            assert!(countdown().is_none());
            click(PHASE + 1);
            shot(&format!("break-{name}"));
            click(PHASE + 2);
            shot(&format!("long-{name}"));
            click(PLAY);
            assert_eq!(countdown().unwrap().phase, Phase::Long);
            assert!(!w.visible());
            w.show(OPEN_POMODORO);
            click(RESET);
            click(PHASE);
            click(ADJUST);
            shot(&format!("adjust-{name}"));
            click(PLUS);
            assert_eq!(window_text(h(EDIT)), "26");
            click(MINUS);
            assert_eq!(window_text(h(EDIT)), "25");
            click(CANCEL);
        }
        click(ADJUST);
        set_minutes(win, [0, 5, 15]);
        click(SAVE);
        assert!(w.state.borrow().error.is_some());
        assert_eq!(settings::snapshot().pomodoro_minutes, [25, 5, 15]);
        click(DEFAULTS);
        set_minutes(win, [1, 2, 3]);
        click(SAVE);
        assert_eq!(settings::snapshot().pomodoro_minutes, [1, 2, 3]);
        assert_eq!(w.state.borrow().seconds, 60);
        let unread = notifications::snapshot().unread;
        click(PLAY);
        assert_eq!(IsWindowEnabled(h(ADJUST)), 0);
        assert!(!w.visible());
        assert!(countdown().unwrap().running);
        w.tick(Instant::now() + Duration::from_secs(15));
        assert_eq!(countdown().unwrap().seconds, w.state.borrow().seconds);
        let late = Instant::now() + Duration::from_secs(65);
        w.tick(late);
        w.tick(late + Duration::from_secs(500));
        assert!(ringing());
        assert_eq!(countdown().unwrap().seconds, 0);
        assert!(!w.visible());
        assert_eq!(w.state.borrow().timer.completed, 1);
        let note = notifications::snapshot();
        assert_eq!(note.unread, unread + 1);
        assert_eq!(note.messages[0].source, "番茄时钟");
        assert_eq!(countdown().unwrap().phase, Phase::Focus);
        w.show(OPEN_POMODORO);
        shot("completed");
        click(CLOSE);
        assert!(ringing());
        notifications::read_all();
        assert!(ringing());
        w.show(OPEN_POMODORO);
        click(DISMISS);
        assert!(!ringing() && !w.visible());
        assert_eq!(w.state.borrow().timer.phase, Phase::Short);
        w.show(OPEN_POMODORO);
        click(PLAY);
        assert!(!w.visible());
        w.show(OPEN_ALMANAC);
        assert_eq!(countdown().unwrap().phase, Phase::Short);
        w.tick(Instant::now() + Duration::from_secs(123));
        assert!(ringing());
        assert_eq!(w.state.borrow().timer.phase, Phase::Short);
        assert!(w.visible_for(OPEN_ALMANAC));
        assert_eq!(notifications::snapshot().unread, 1);
        w.dismiss_alarm();
        assert_eq!(w.state.borrow().timer.phase, Phase::Focus);
        assert!(w.visible_for(OPEN_ALMANAC));
        w.show(OPEN_POMODORO);
        click(ADJUST);
        click(DEFAULTS);
        click(SAVE);
        drop(w);
        DestroyWindow(owner);
        assert_eq!(IsWindow(win), 0);
    }
}

// 真实主岛窗口、按钮与消息，不移动系统光标，不接触用户计时或通知。
#[test]
#[ignore = "独立运行，检查番茄计时开始、暂停与结束时主岛的布局及点击"]
fn native_island_countdown() {
    let root = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap());
    assert!(root.starts_with(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target")));
    let prefs = settings::snapshot();
    assert!(
        !prefs.clipboard_enabled && !prefs.weather_enabled && !prefs.system_notifications_enabled
    );
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if std::env::var_os("GONGXUDAO_PANEL_96").is_some() {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE);
        }
        let _apartment = weather::Apartment::ui().unwrap();
        let name = wide("GongxudaoTimerIslandTest");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(crate::island::procedure),
            hInstance: GetModuleHandleW(null()),
            lpszClassName: name.as_ptr(),
            ..Default::default()
        };
        assert_ne!(RegisterClassW(&wc), 0);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            name.as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            180,
            44,
            null_mut(),
            null_mut(),
            wc.hInstance,
            null(),
        );
        assert!(!hwnd.is_null());
        panel_review::cloak(hwnd);
        dock::install(hwnd);
        let mut island = Island::new(hwnd).unwrap();
        let mut pet = pet::Pet::new(hwnd).unwrap();
        panel_review::cloak(pet.hwnd);
        let w = Window::new(hwnd).unwrap();
        let card = w.hwnd;
        panel_review::cloak(card);
        island.time_card = Some(w);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let d = dpi(hwnd);
        let padding = crate::shell::silhouette::padding(d);
        let width = || {
            let mut r = RECT::default();
            GetClientRect(hwnd, &mut r);
            r.right - r.left - 2 * padding
        };
        let relayout = |island: &mut Island| {
            let mut msg = MSG::default();
            let mut count = 0;
            while PeekMessageW(&mut msg, hwnd, RELAYOUT, RELAYOUT, PM_REMOVE) != 0 {
                island.layout();
                count += 1;
            }
            count
        };
        let tap = |island: &mut Island, pet: &mut pet::Pet, x| {
            let x = padding + scale(x, d);
            let y = padding + scale(BODY_HEIGHT / 2, d);
            let point = (x | (y << 16)) as LPARAM;
            SendMessageW(hwnd, WM_LBUTTONDOWN, 1, point);
            SendMessageW(hwnd, WM_LBUTTONUP, 0, point);
            let mut cmd = MSG::default();
            assert_ne!(PeekMessageW(&mut cmd, hwnd, ACTION, ACTION, PM_REMOVE), 0);
            assert_eq!(cmd.wParam, OPEN_POMODORO);
            island.action(cmd.wParam, pet);
        };
        let click = |id| {
            SendMessageW(GetDlgItem(card, id), BM_CLICK, 0, 0);
        };
        let span = || information::current(d).spans()[1];
        relayout(&mut island);
        let idle = width();
        let (_, x, old) = span();
        tap(&mut island, &mut pet, x + old - 2);
        assert_ne!(IsWindowVisible(card), 0);
        click(PLAY);
        assert_eq!(relayout(&mut island), 1);
        let full = width();
        assert!(full > idle);
        assert_eq!(full, scale(information::current(d).base_width, d));
        let (_, _, new) = span();
        assert!(countdown().unwrap().running);
        assert_eq!(IsWindowVisible(card), 0, "开始计时自动收起卡片");
        for (target, label) in [
            (x + old + 18, "番茄"),
            (x + old / 2, "当前时间"),
            (x + new - 4, "剩余分秒"),
        ] {
            tap(&mut island, &mut pet, target);
            assert_ne!(IsWindowVisible(card), 0, "点{label}打开番茄时钟");
            assert!(countdown().unwrap().running);
            if target != x + new - 4 {
                click(CLOSE);
            }
        }
        click(PLAY);
        assert!(!countdown().unwrap().running);
        click(PLAY);
        assert!(countdown().unwrap().running);
        assert_eq!(relayout(&mut island), 0);
        assert_eq!(width(), full);
        click(RESET);
        assert!(countdown().is_none());
        assert_eq!(relayout(&mut island), 1);
        assert_eq!(width(), idle);
        click(PLAY);
        relayout(&mut island);
        assert_eq!(IsWindowVisible(card), 0);
        let window = island.time_card.as_ref().unwrap();
        window.tick(Instant::now() + std::time::Duration::from_secs(6000));
        assert!(ringing());
        assert_eq!(relayout(&mut island), 0);
        verify_alarm(
            &mut island,
            &mut pet,
            padding + scale(x + old + 18, d),
            padding + scale(16, d),
        );
        assert!(countdown().is_none());
        assert_eq!(relayout(&mut island), 3);
        assert_eq!(span().2, old);
        assert_eq!(width(), scale(information::current(d).base_width, d));
        eprintln!(
            "{d} DPI 主岛 {idle}px，计时 {full}px，倒计时和番茄均可开关，暂停、继续未重复布局"
        );
        drop(pet);
        drop(island);
        DestroyWindow(hwnd);
        dock::uninstall();
    }
}

/// 在合成时间下经历多轮到点、真实按钮、系统消息快照和两种双击。
unsafe fn verify_alarm(island: &mut Island, pet: &mut pet::Pet, tx: i32, ty: i32) {
    use crate::{
        notify::notifications::{self, SystemMessage, SystemSnapshot},
        pet::behavior::Mode,
    };
    use std::time::{Duration, Instant, SystemTime};
    let hwnd = island.hwnd;
    let card = island.time_card.as_ref().unwrap().hwnd;
    let progress = |pet: &mut pet::Pet, want: &str| {
        let start = Instant::now();
        loop {
            let f = pet.test_game_frame();
            if let Some(frame) =
                f.filter(|f| f.clip == want && (want != "timerAlarm" || f.live[0] > 0.9))
            {
                return frame;
            }
            assert!(start.elapsed().as_secs() < 35, "没有收到 {want} {:?}", f);
            std::thread::sleep(Duration::from_millis(9));
        }
    };
    island.sync_alarm(pet);
    assert!(pet.ringing() && pet.announcing());
    assert_eq!(pet.mode(), Mode::Notification);
    let started = progress(pet, "timerAlarm");
    let original = pet.is_free();
    for action in [PET_CUJU, PET_FOLLOW, PET_CALL, PET_CLIP_FIRST] {
        pet.command(action);
        assert!(pet.ringing() && pet.test_gate().is_none() && pet.showing_alarm());
    }
    let p = pet.contact_rect();
    let x = (p.left + p.right) / 2;
    let y = (p.top + p.bottom) / 2;
    let point = |a: i32, b: i32| ((a as u16 as u32) | ((b as u16 as u32) << 16)) as LPARAM;
    let tap = point(x, y);
    island.pet_pointer_down(pet, tap, 20);
    island.pet_pointer_move(pet, point(x + 121, y + 70), 70);
    island.pet_pointer_up(pet, point(x + 121, y + 70), 85, false);
    assert!(pet.test_gate().is_none() && island.pet_drag.is_none());
    assert_eq!(original, pet.is_free());
    let before = notifications::snapshot();
    island.action(TEST_NOTIFICATION, pet);
    assert!(pet.showing_alarm(), "本地消息错误抢占番茄提醒");
    for _ in 0..320 {
        pet.test_game_frame();
        assert!(pet.showing_alarm() && pet.mode() == Mode::Notification);
    }
    let after = progress(pet, "timerAlarm");
    eprintln!(
        "持续提醒经过多个周期 {:?} -> {:?}",
        started.progress, after.progress
    );
    assert_eq!(notifications::snapshot().unread, before.unread + 1);
    let key = "synthetic-test-window".to_string();
    notifications::sync_system(
        SystemSnapshot {
            present: std::collections::HashSet::from([key.clone()]),
            messages: vec![SystemMessage {
                key,
                source: "系统测试".into(),
                title: "提醒插播".into(),
                body: "仅限隔离验证".into(),
                created: SystemTime::now(),
            }],
            skipped: 0,
            complete: true,
        },
        false,
    );
    island.poll_notifications(pet);
    assert!(pet.ringing() && !pet.showing_alarm());
    progress(pet, "announce");
    progress(pet, "timerAlarm");
    assert!(pet.ringing() && pet.showing_alarm() && ringing());
    let user_tap = |island: &mut Island, pet: &mut pet::Pet, stamp: u32| {
        island.pet_pointer_down(pet, tap, stamp);
        island.pet_pointer_up(pet, tap, stamp.wrapping_add(10), false);
    };
    user_tap(island, pet, u32::MAX - 60);
    assert!(ringing());
    user_tap(island, pet, 30);
    assert!(!ringing() && !pet.ringing());
    for _ in 0..50 {
        pet.test_game_frame();
    }
    assert_eq!(pet.mode(), Mode::Follow);
    assert_eq!(pet.is_free(), original);
    island.toggle_time_card(OPEN_POMODORO);
    SendMessageW(GetDlgItem(card, PLAY), BM_CLICK, 0, 0);
    assert!(!island.time_card.as_ref().unwrap().visible());
    island
        .time_card
        .as_ref()
        .unwrap()
        .tick(Instant::now() + Duration::from_secs(6000));
    island.sync_alarm(pet);
    assert!(ringing() && pet.ringing());
    // 直接发送原生按下和抬起，取回真正经过命中测试的到点点击。
    let click_tomato = |island: &mut Island, pet: &mut pet::Pet, at: u32| {
        let lp = point(tx, ty);
        SendMessageW(hwnd, WM_LBUTTONDOWN, 1, lp);
        SendMessageW(hwnd, WM_LBUTTONUP, 0, lp);
        let mut msg = MSG::default();
        let kind = crate::commands::TIMER_TAP;
        assert_ne!(PeekMessageW(&mut msg, hwnd, kind, kind, PM_REMOVE), 0);
        island.alarm_tap(pet, alarm::Target::Timer, pointer_point(msg.lParam), at);
    };
    click_tomato(island, pet, 1200);
    assert!(ringing() && IsWindowVisible(card) == 0);
    click_tomato(island, pet, 1280);
    assert_eq!(IsWindowVisible(card), 0);
    assert!(!ringing() && !pet.ringing());
    for _ in 0..50 {
        pet.test_game_frame();
    }
    assert_eq!(pet.mode(), Mode::Follow);
    eprintln!("到点不中断，拖拽和本地通知不抢占，系统通知播完接回，番茄和序仔双击分别解除");
}
