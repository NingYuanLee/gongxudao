//! 门洞与角色跨层双击、单击、拖拽、紧凑提醒及左右停靠的独立验证。
use super::*;
use crate::services::pomodoro::Phase;
use crate::shell::silhouette;
use std::time::Duration;

#[test]
fn fold_and_curtain_reverse_in_place() {
    let mut m = Motion::new(false, false);
    m.collapsed = true;
    m.step(0.11, Some(0.), false);
    let cut = view();
    assert!(cut.moving() && cut.reveal > 0. && cut.reveal < 1.);
    m.collapsed = false;
    m.step(0., None, false);
    assert_eq!(cut.reveal, view().reveal);
    m.step(0.10, Some(PERCHED), false);
    assert!(view().reveal > cut.reveal && view().curtain > cut.curtain);
    m.step(0.1, Some(PERCHED), false);
    assert!(view().expanded());
    let _ = Motion::new(true, true);
    assert!(view().closed() && view().curtain == 0.);
    let _ = Motion::new(false, false);
}

fn point(d: u32, x: i32, y: i32) -> LPARAM {
    let pad = silhouette::padding(d);
    ((pad + scale(x, d)) as u16 as u32 | ((pad + scale(y, d)) as u16 as u32) << 16) as LPARAM
}
unsafe fn body(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    GetWindowRect(hwnd, &mut r);
    silhouette::body_rect(r, dpi(hwnd))
}
unsafe fn click_door(hwnd: HWND, x: i32) -> MSG {
    let hit = point(dpi(hwnd), x, 16);
    // 用消息队列提交，确保 GetMessageTime 对应本次按下/松手，尤其是在耗时的爬窗动画之后。
    for (kind, buttons) in [(WM_LBUTTONDOWN, 1), (WM_LBUTTONUP, 0)] {
        assert_ne!(PostMessageW(hwnd, kind, buttons, hit), 0);
        let mut msg = MSG::default();
        assert_ne!(PeekMessageW(&mut msg, hwnd, kind, kind, PM_REMOVE), 0);
        DispatchMessageW(&msg);
    }
    let mut cmd = MSG::default();
    assert_ne!(
        PeekMessageW(&mut cmd, hwnd, HOME_TAP, HOME_TAP, PM_REMOVE),
        0
    );
    assert_eq!(cmd.wParam & 1, 0, "意外取消点击");
    cmd
}
unsafe fn tap_pet(island: &mut Island, pet: &mut pet::Pet, lp: LPARAM, at: u32) {
    island.pet_pointer_down(pet, lp, at.wrapping_sub(24));
    island.pet_pointer_up(pet, lp, at, false);
}
unsafe fn press(island: &mut Island, pet: &mut pet::Pet, x: i32) {
    let before = island.home.collapsed;
    for expected in [before, !before] {
        let tap = click_door(island.hwnd, x);
        island.home_tap(pet, tap.wParam, tap.lParam);
        assert_eq!(
            island.home.collapsed,
            expected,
            "x={x} 时刻={} 位置={} 之前={before}",
            tap.wParam >> 1,
            tap.lParam
        );
        assert_eq!(settings::snapshot().island_collapsed, expected);
    }
}

unsafe fn interrupt_return(island: &mut Island, pet: &mut pet::Pet, work: RECT, d: u32) {
    // 从已显示的位置响应通知，解除后继续滚。抓住再拖开则以新位置为准。
    let before = pet.contact_rect();
    pet.ring_timer();
    let mut raised = false;
    for _ in 0..250 {
        let shown = pet.test_game_frame();
        if shown.is_some_and(|f| f.clip == "timerAlarm" && f.live[0] > 0.75) {
            raised = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    assert!(raised);
    let at = pet.contact_rect();
    assert!(
        (at.left - before.left).abs() <= scale(5, d) && (at.top - before.top).abs() <= scale(5, d),
        "打断点 {:?}，举钟位置 {:?}",
        (before.left, before.top),
        (at.left, at.top)
    );
    pet.dismiss_timer();
    let mut resumed = false;
    for _ in 0..250 {
        if pet
            .test_game_frame()
            .is_some_and(|f| f.home.is_some_and(|r| r.phase > 0.08))
        {
            resumed = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    assert!(resumed);
    let mut config = settings::snapshot();
    let auto = config.cuju_auto;
    config.cuju_auto = false;
    settings::save(config).unwrap();
    let r = pet.contact_rect();
    let pack = |x: i32, y: i32| (x as u16 as u32 | (y as u16 as u32) << 16) as LPARAM;
    let start = pack((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    let stop = pack(
        (work.left + work.right) / 2,
        (work.top + work.bottom) / 2 + scale(83, d),
    );
    island.pet_pointer_down(pet, start, 1100);
    island.pet_pointer_move(pet, stop, 1240);
    island.pet_pointer_up(pet, stop, 1450, false);
    assert!(pet.is_free() && !pet.announcing() && pet.test_gate().is_none());
    let at = pet.free_position().unwrap();
    for _ in 0..30 {
        pet.test_game_frame();
        std::thread::sleep(Duration::from_millis(8));
    }
    let rect = pet.contact_rect();
    assert_eq!((rect.left, rect.top), (at.x, at.y));
    let mut config = settings::snapshot();
    config.cuju_auto = auto;
    settings::save(config).unwrap();
    eprintln!("通知在途中接手，解除后接续，重新抓住可拖离");
}

unsafe fn check_play(island: &mut Island, pet: &mut pet::Pet) {
    assert!(pet.can_recall_play() && pet.is_free() && island.pet_free);
    let start = pet.free_position().unwrap();
    let clicks = |r: RECT| {
        (((r.left + r.right) / 2) as u16 as u32 | (((r.top + r.bottom) / 2) as u16 as u32) << 16)
            as LPARAM
    };
    let mut changed = false;
    let mut tracks = (false, false);
    let mut landed = None;
    let mut begun = 0;
    let mut action = "";
    let mut last = 0.;
    let until = Instant::now() + Duration::from_secs(12);
    while Instant::now() < until {
        let Some(frame) = pet.test_game_frame() else {
            continue;
        };
        assert!(pet.test_gate().is_none() && pet.is_free());
        assert!(pet.can_recall_play(), "滚动、卖萌和收势期间应始终能叫回");
        if let Some(p) = pet.take_landed() {
            assert_ne!((p.x, p.y), (start.x, start.y));
            assert!(landed.is_none());
            island.persist_pet(true, Some(p));
            landed = Some((p.x, p.y));
        }
        if frame.clip == "playRoll" {
            let loc = frame.home.unwrap();
            assert_eq!(loc.opening, 0.);
            let (grass, echo) = pet.rolling_marks();
            tracks.0 |= grass > 0;
            tracks.1 |= echo;
            changed |= loc.origin != [start.x, start.y] && frame.progress < 0.8 && loc.phase < 0.35;
        } else if matches!(frame.clip, "cuteA" | "cuteB") {
            if action.is_empty() || frame.progress < last {
                begun += 1;
            }
            assert!(landed.is_some() && begun == 1);
            action = frame.clip;
            last = frame.progress;
            let r = pet.contact_rect();
            assert_eq!(landed, Some((r.left, r.top)));
        } else if !action.is_empty()
            && pet.mode() == crate::pet::behavior::Mode::Follow
            && !pet.performing()
            && frame.mode == 0
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    assert!(
        changed && last > 0.9 && begun == 1 && !pet.performing(),
        "卖萌轨道 {action} {last}，移动={changed}"
    );
    assert_eq!(pet.mode(), crate::pet::behavior::Mode::Follow);
    assert_eq!(tracks, (true, true), "滚去卖萌时应有草簇和残影");
    assert_eq!(pet.rolling_marks(), (0, false), "卖萌演完应收回轨迹");
    // 真实窗口收势完毕后才开始计时。即使没有新的绘制帧，过期也必须按首次双击处理。
    let finished = Instant::now();
    while finished.elapsed() < Duration::from_millis(5350) {
        assert!(pet.can_recall_play());
        pet.test_game_frame();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(pet.can_recall_play(), "卖萌结束后没有完整保留叫回时间");
    std::thread::sleep(Duration::from_millis(740));
    assert!(!pet.can_recall_play());
    let click = clicks(pet.contact_rect());
    tap_pet(island, pet, click, 9000);
    tap_pet(island, pet, click, 9060);
    assert!(pet.is_free() && pet.can_recall_play());
    let wait = Instant::now();
    loop {
        if pet
            .test_game_frame()
            .is_some_and(|f| f.clip == "playRoll" && f.progress > 0.10)
        {
            break;
        }
        assert!(wait.elapsed() < Duration::from_secs(4));
        std::thread::sleep(Duration::from_millis(9));
    }
    let click = clicks(pet.contact_rect());
    tap_pet(island, pet, click, 9800);
    tap_pet(island, pet, click, 9860);
    assert!(!pet.can_recall_play() && !pet.is_free());
    eprintln!("滚动及 {action} 期间可叫回，收势后 5.35 秒仍可叫回，6.09 秒后重新滚动，途中再次双击回岛通过");
}

unsafe fn check_hold(island: &mut Island, pet: &mut pet::Pet, out: Option<&std::path::Path>) {
    let free = pet.is_free();
    let original = pet.free_position().map(|p| (p.x, p.y));
    let r = pet.contact_rect();
    let work = monitor_work_for(r);
    let x = (r.left + r.right) / 2;
    let y = (r.top + r.bottom) / 2;
    let pack = |x: i32| (x as u16 as u32 | ((y as u16 as u32) << 16)) as LPARAM;
    let mark = |pet: &pet::Pet, index: i32| {
        if let Some(dir) = out {
            pet.save_home_frame(dir.join(format!("hold-{free}-{index}.png")));
        }
    };
    mark(pet, 0);
    island.pet_pointer_down(pet, pack(x), 2000);
    island.hold_frame(pet);
    assert!(!island.pet_drag.as_ref().unwrap().growing);
    if !free {
        island.pet_drag.as_mut().unwrap().held = Instant::now() - Duration::from_secs(5);
        island.hold_frame(pet);
        assert!(!island.pet_drag.as_ref().unwrap().growing);
        for _ in 0..12 {
            assert_eq!(pet.test_game_frame().unwrap().zoom, [1.; 2]);
            std::thread::sleep(Duration::from_millis(8));
        }
        island.pet_pointer_up(pet, pack(x), 7050, false);
        assert!(island.last_tap.is_none() && !island.home.collapsed && !pet.is_free());
        eprintln!("洞内长按 5 秒，保持趴窗与原尺寸");
        return;
    }
    let mut last = r.right - r.left;
    for (i, ms) in [910, 2150, 4250].into_iter().enumerate() {
        island.pet_drag.as_mut().unwrap().held = Instant::now() - Duration::from_millis(ms);
        island.hold_frame(pet);
        assert!(island.pet_drag.as_ref().unwrap().growing);
        let start = Instant::now();
        loop {
            let f = pet.test_game_frame().unwrap();
            let now = pet.contact_rect();
            if now.right - now.left > last && f.zoom[0] > 1. && f.clip == "puffUp" {
                assert_eq!(f.zoom[0], f.zoom[1]);
                assert!(now.left >= work.left.min(r.left) && now.right <= work.right.max(r.right));
                assert!(now.top >= work.top.min(r.top) && now.bottom <= work.bottom.max(r.bottom));
                last = now.right - now.left;
                mark(pet, i as i32 + 1);
                break;
            }
            assert!(
                start.elapsed() < Duration::from_secs(3),
                "未放大 free={free} t={ms} {f:?}"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    // 长按成立后，即使指针滑出原始角色区域，也不转成拖动或抛球。
    island.pet_pointer_move(pet, pack(x + 88), 6270);
    assert!(!island.pet_drag.as_ref().unwrap().moved);
    island.pet_pointer_up(pet, pack(x + 88), 6290, false);
    assert!(island.last_tap.is_none() && island.pet_drag.is_none());
    let mut stage = 0;
    let mut blew = false;
    let mut reached = [None; 3];
    let mut last_phase = -1.;
    let released = Instant::now();
    for _ in 0..130 {
        let f = pet.test_game_frame().unwrap();
        if f.clip == "puffUp" {
            assert!(f.live[1] >= last_phase, "放气时收到了较早的吸气相位");
            last_phase = f.live[1];
        }
        if f.clip == "puffUp" && f.live[1] > 0.045 && f.live[1] < 0.174 {
            if !blew {
                mark(pet, 7);
            }
            blew = true;
        }
        let [sx, sy] = f.zoom;
        if match stage {
            0 => sy < 0.92 && sx > 1.,
            1 => sy > 1.06 && sx < 1.,
            2 => [sx, sy] == [1.; 2],
            _ => false,
        } {
            reached[stage] = Some(released.elapsed());
            stage += 1;
            mark(pet, stage as i32 + 3);
            if stage == 3 {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(12));
    }
    eprintln!("松手后压扁、上弹、归位 {reached:?}，末次放气相位 {last_phase:.3}");
    assert!(blew, "缩小时缺少放气动作");
    assert_eq!(stage, 3, "回弹不完整");
    let end = pet.contact_rect();
    assert_eq!(
        [end.left, end.top, end.right, end.bottom],
        [r.left, r.top, r.right, r.bottom]
    );
    assert_eq!(pet.free_position().map(|p| (p.x, p.y)), original);
    assert_eq!(pet.is_free(), free);
    assert!(pet.test_gate().is_none() && !island.home.collapsed);
    eprintln!(
        "长按 free={free}，窗口 {} → {last} → {} px，压缩、回弹和原位恢复通过",
        r.right - r.left,
        end.right - end.left
    );
}

unsafe fn step(island: &mut Island, pet: &pet::Pet, samples: &mut Vec<Duration>) {
    island.home.last = Instant::now() - Duration::from_secs_f32(1. / 60.);
    let t = Instant::now();
    island.sync_home(pet);
    UpdateWindow(island.hwnd);
    samples.push(t.elapsed());
}

#[test]
#[ignore = "只在隔离设置下用合成消息检查门洞收放，使用不可见的主岛和序仔窗口"]
fn native_home_toggle() {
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
        let name = wide("GongxudaoHomeProbe");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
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
        panel_review::cloak(silhouette::fringe_window(hwnd));
        let mut pet = pet::Pet::new(hwnd).unwrap();
        panel_review::cloak(pet.hwnd);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        pet.tick();
        let d = dpi(hwnd);
        let width = || {
            let r = body(hwnd);
            r.right - r.left
        };
        let full = width();
        let small = scale(WIDTH, d);
        assert_eq!(full, scale(information::current(d).base_width, d));
        // 点洞里的序仔，或一击落在门框、一击落在上层角色，均只切换一次。
        for (i, (a, b)) in [(true, true), (false, true), (true, false), (true, true)]
            .into_iter()
            .enumerate()
        {
            let msg = click_door(hwnd, 23);
            let stamp = (msg.wParam >> 1) as u32;
            for (j, actor) in [a, b].into_iter().enumerate() {
                let at = stamp.wrapping_add(55 * j as u32);
                if actor {
                    tap_pet(&mut island, &mut pet, msg.lParam, at);
                } else {
                    island.home_tap(&mut pet, (at as usize) << 1, msg.lParam);
                }
                let expected = (i + j) % 2 == 1;
                assert_eq!(island.home.collapsed, expected);
                assert_eq!(settings::snapshot().island_collapsed, expected);
                assert!(!pet.is_free());
            }
        }
        let mut costs = Vec::new();
        let work = dock::work_area(hwnd);
        for anchor in [
            None,
            Some(Edge::Top),
            Some(Edge::Bottom),
            Some(Edge::Left),
            Some(Edge::Right),
        ] {
            let mut saved = settings::snapshot();
            saved.dock = anchor.map(|edge| crate::config::dock::Position {
                edge,
                fraction: 0.64,
                monitor_x: (work.right + work.left) / 2,
                monitor_y: (work.top + work.bottom) / 2,
            });
            settings::save(saved).unwrap();
            island.layout();
            let origin = body(hwnd);
            for collapse in [true, false] {
                press(&mut island, &mut pet, 5);
                let mut before = width();
                for _ in 0..20 {
                    step(&mut island, &pet, &mut costs);
                    let r = body(hwnd);
                    let after = width();
                    assert!(if collapse {
                        after <= before
                    } else {
                        after >= before
                    });
                    assert_eq!(r.bottom - r.top, scale(BODY_HEIGHT, d));
                    if anchor == Some(Edge::Right) {
                        assert_eq!(r.right, work.right);
                    } else {
                        assert!(
                            (r.left - origin.left).abs() <= 1,
                            "{anchor:?} 门洞位移 {}",
                            r.left - origin.left
                        );
                    }
                    before = after;
                    if !view().moving() {
                        break;
                    }
                }
                assert_eq!(width(), if collapse { small } else { full });
                assert!(!pet.is_free());
                assert_eq!(view().closed(), collapse);
                let r = CreateRectRgn(0, 0, 0, 0);
                assert!(GetWindowRgn(hwnd, r) > 0);
                let pad = silhouette::padding(d);
                assert_ne!(PtInRegion(r, pad + scale(23, d), pad + scale(16, d)), 0);
                assert_eq!(
                    PtInRegion(r, pad + scale(85, d), pad + scale(16, d)) == 0,
                    collapse
                );
                DeleteObject(r);
            }
        }
        // 未完成的收起途中反向；拖动主岛不能误触收放。
        press(&mut island, &mut pet, 41);
        for _ in 0..6 {
            step(&mut island, &pet, &mut costs);
        }
        let halfway = width();
        assert!(halfway > small && halfway < full);
        press(&mut island, &mut pet, 42);
        for _ in 0..10 {
            step(&mut island, &pet, &mut costs);
        }
        assert_eq!(width(), full);
        SendMessageW(hwnd, WM_LBUTTONDOWN, 1, point(d, 5, 16));
        SendMessageW(hwnd, WM_MOUSEMOVE, 1, point(d, -18, 18));
        SendMessageW(hwnd, WM_LBUTTONUP, 0, point(d, 5, 16));
        let mut cmd = MSG::default();
        assert_eq!(PeekMessageW(&mut cmd, hwnd, ACTION, ACTION, PM_REMOVE), 0);
        assert_ne!(
            PeekMessageW(&mut cmd, hwnd, HOME_TAP, HOME_TAP, PM_REMOVE),
            0
        );
        assert_eq!(cmd.wParam & 1, 1);
        island.home_tap(&mut pet, cmd.wParam, cmd.lParam);
        assert!(island.last_tap.is_none());
        island.layout();
        assert!(view().expanded());
        // 双击、菜单、通知打断和两侧拖回。所有方式都要确认有完整的合帘与再开。
        let initial_scores = crate::services::cuju::snapshot().attempts;
        let out = std::env::var_os("GONGXUDAO_ROLL_ART").map(|_| root.join("home"));
        if let Some(path) = &out {
            std::fs::create_dir_all(path).unwrap();
        }
        for (trip, free) in [
            (0, true),
            (0, false),
            (1, true),
            (1, false),
            (2, true),
            (2, false),
            (3, true),
            (3, false),
            (4, true),
            (4, false),
        ] {
            if free {
                island.action(APP_PET_FREE, &mut pet);
                if trip >= 1 {
                    let r = body(hwnd);
                    let x = if r.left < (work.left + work.right) / 2 {
                        work.right - scale(118, d)
                    } else {
                        work.left + scale(64, d)
                    };
                    pet.set_free_position(Some(POINT {
                        x,
                        y: (work.top + work.bottom) / 2,
                    }));
                }
            } else if trip >= 3 {
                let pos = pet.contact_rect();
                let pack = |x: i32, y: i32| (x as u16 as u32 | ((y as u16 as u32) << 16)) as LPARAM;
                let center =
                    |pos: RECT| pack((pos.left + pos.right) / 2, (pos.top + pos.bottom) / 2);
                let r = body(hwnd);
                let info = pack(
                    r.left + scale(if trip == 3 { 110 } else { 310 }, d),
                    r.top + scale(16, d),
                );
                island.pet_pointer_down(&mut pet, center(pos), 1050);
                island.pet_pointer_move(&mut pet, info, 1240);
                island.pet_pointer_up(&mut pet, info, 1720, false);
                assert!(
                    pet.is_free() && settings::snapshot().pet_free,
                    "信息区不能吸回"
                );
                for _ in 0..6 {
                    pet.test_game_frame();
                    std::thread::sleep(Duration::from_millis(9));
                }
                let from = center(pet.contact_rect());
                let to = pack(
                    r.left + scale(if trip == 3 { 41 } else { 12 }, d),
                    r.top + scale(26, d),
                );
                island.pet_pointer_down(&mut pet, from, 1800);
                island.pet_pointer_move(&mut pet, to, 2100);
                if trip == 3 {
                    // 左键按住不松，先完整拉开；离开反向恢复，再折返一次。第二条拖入路线验证快速松手。
                    for retry in 0..2 {
                        let at = Instant::now();
                        let mut reached = false;
                        let mut waiting = 0;
                        while at.elapsed() < Duration::from_secs(5) {
                            let f = pet.test_game_frame();
                            island.sync_home(&pet);
                            assert!(
                                pet.is_free() && island.pet_free && settings::snapshot().pet_free
                            );
                            assert_eq!(crate::services::cuju::snapshot().attempts, initial_scores);
                            if let Some(f) = f {
                                assert!(!matches!(f.clip, "homeVeil" | "homeRise" | "climbIn"));
                                if f.clip == "pullHome" {
                                    assert!(f.progress < 0.58);
                                    let step = f.home.unwrap();
                                    assert!((view().curtain - step.opening).abs() < 0.001);
                                    if step.opening > 0.999 && f.progress > 0.573 {
                                        reached = true;
                                        waiting += 1;
                                        if waiting == 1 {
                                            eprintln!("按住到开帘 {:?}", at.elapsed());
                                        }
                                        if waiting >= 30 {
                                            break;
                                        }
                                    }
                                }
                            }
                            std::thread::sleep(Duration::from_millis(11));
                        }
                        assert!(reached && waiting >= 30, "靠近时没有停在开帘姿态");
                        if retry == 1 {
                            break;
                        }
                        island.pet_pointer_move(&mut pet, info, 2550);
                        let end = Instant::now() + Duration::from_secs(4);
                        let mut reverse = false;
                        loop {
                            let f = pet.test_game_frame();
                            island.sync_home(&pet);
                            assert!(Instant::now() < end, "未能反向撤回");
                            if let Some(f) = f {
                                if f.clip == "pullHome" {
                                    reverse |= f.progress > 0.03 && f.progress < 0.49;
                                } else if f.home.is_none() && view().curtain < 0.02 {
                                    break;
                                }
                            }
                            std::thread::sleep(Duration::from_millis(11));
                        }
                        assert!(reverse && pet.is_free() && island.pet_drag.is_some());
                        island.pet_pointer_move(&mut pet, to, 2860);
                    }
                }
                island.pet_pointer_up(&mut pet, to, 3150, false);
                assert!(!pet.is_free() && !settings::snapshot().pet_free);
            } else if trip >= 1 {
                island.action(APP_PET_FREE, &mut pet);
            } else {
                let r = pet.contact_rect();
                let lp = (((r.left + r.right) / 2) as u16 as u32
                    | (((r.top + r.bottom) / 2) as u16 as u32) << 16)
                    as LPARAM;
                tap_pet(&mut island, &mut pet, lp, 30);
                assert!(pet.is_free() && island.pet_free);
                island.pet_pointer_down(&mut pet, lp, 46);
                island.pet_pointer_up(&mut pet, lp, 62, true);
                assert!(island.last_tap.is_none());
                tap_pet(&mut island, &mut pet, lp, u32::MAX - 36);
                assert!(pet.is_free() && settings::snapshot().pet_free);
                tap_pet(&mut island, &mut pet, lp, 30);
                check_play(&mut island, &mut pet);
                assert!(!pet.is_free() && !settings::snapshot().pet_free);
                assert!(!island.home.collapsed);
            }
            let mut rotations = Vec::new();
            let mut tracks = (false, false);
            let mut entered = false;
            let mut closed = false;
            let mut opened = false;
            let mut climbed = false;
            let mut lift = None;
            let mut pull_time = None;
            let mut rubbed = None;
            let mut smallest = 1f32;
            let mut peak = 0f32;
            let mut interrupted = false;
            let mut initial_fold = None;
            let mut last_art = None;
            let original = pet.free_position().map(|p| (p.x, p.y));
            let start = Instant::now();
            let mut partial = false;
            while start.elapsed() < Duration::from_secs(14) {
                let frame = pet.test_game_frame();
                island.sync_home(&pet);
                assert_eq!(width(), full);
                partial |= (0.08..0.83).contains(&view().curtain);
                if !free {
                    assert!(pet.test_gate().is_none());
                    assert_eq!(crate::services::cuju::snapshot().attempts, initial_scores);
                    if let Some(f) = frame {
                        let mut index = None;
                        if let Some(h) = f.home {
                            // 交接时绘制器可保留最后一张换位画面，直到第一张回家画面送达。
                            // 此间不得再按旧方向推进，也不能在开始回家后退回上一段动画。
                            if f.clip == "playRoll" {
                                assert_eq!(trip, 0);
                                assert!(initial_fold.is_none());
                                assert_eq!(original, Some((h.origin[0], h.origin[1])));
                                std::thread::sleep(Duration::from_millis(5));
                                continue;
                            }
                            if trip == 2 && !interrupted && (0.24..0.65).contains(&h.phase) {
                                interrupt_return(&mut island, &mut pet, work, d);
                                interrupted = true;
                                island.action(APP_PET_FREE, &mut pet);
                                rotations.clear();
                                continue;
                            }
                            if matches!(f.clip, "uncurlHome" | "shyHome") {
                                assert_eq!(trip, 0, "菜单及拖回不应搓爪");
                                assert!(initial_fold.is_none());
                                assert_eq!(original, Some((h.origin[0], h.origin[1])));
                                if f.clip == "shyHome" {
                                    assert!(rubbed.is_none_or(|last| f.progress >= last));
                                    rubbed = Some(f.progress);
                                    if let Some(path) = &out {
                                        let k = (f.progress * 32.).round() as i32;
                                        if last_art != Some(200 + k) {
                                            pet.save_home_frame(
                                                path.join(format!("shy-{k:02}.png")),
                                            );
                                            last_art = Some(200 + k);
                                        }
                                    }
                                }
                                std::thread::sleep(Duration::from_millis(9));
                                continue;
                            }
                            if trip == 0 {
                                assert!(rubbed.is_some_and(|p| p > 0.99), "搓爪完整播放一次再回家");
                            }
                            initial_fold.get_or_insert(f.progress);
                            let current = pet.contact_rect();
                            assert_eq!([current.left, current.top], h.origin);
                            if f.clip == "homeVeil" {
                                assert!(smallest < 0.10 || climbed);
                                closed |= view().curtain < 0.025;
                                opened |= closed && view().curtain > 0.96;
                                index = Some(65 + (f.progress * 19.).round() as i32);
                            } else if f.clip == "pullHome" {
                                assert!(trip >= 3 && !entered);
                                if h.opening > 0.05 {
                                    lift.get_or_insert(start.elapsed());
                                }
                                if f.progress > 0.985 {
                                    pull_time.get_or_insert(start.elapsed());
                                }
                                climbed |= f.progress > 0.985;
                                assert!((f.live[0] - h.opening).abs() < 1e-5);
                                index = Some((f.progress * 64.).round() as i32);
                            } else if f.tucked {
                                assert!(opened, "合帘、开帘必须先于探头，路线 {trip}");
                                assert!(smallest < 0.10 || climbed);
                                assert_eq!(f.clip, "homeRise");
                                peak = peak.max(f.live[1]);
                                entered = true;
                                index = Some(85 + (f.progress * 20.).round() as i32);
                            } else {
                                assert!(!entered);
                                assert_eq!(f.clip, "rollHome");
                                let (grass, echo) = pet.rolling_marks();
                                tracks.0 |= grass > 0;
                                tracks.1 |= echo;
                                if f.progress == 1. {
                                    rotations.push(f.live[0]);
                                }
                                if !rotations.is_empty() {
                                    assert_eq!(f.progress, 1., "收身后不能站起");
                                }
                                smallest = smallest.min(f.live[1]);
                                index = Some((h.phase * 64.).round() as i32);
                            }
                        } else if f.clip == "climbIn" {
                            panic!("主动回家不应在窗外再次站起");
                        }
                        if let (Some(path), Some(n)) = (&out, index) {
                            if last_art != index {
                                pet.save_home_frame(path.join(format!("home-{trip}-{n:02}.png")));
                                last_art = index;
                            }
                        }
                    }
                }
                if frame.is_some_and(|f| !f.crossing() && f.home.is_none() && f.tucked != free)
                    && (view().curtain - if free { 0. } else { PERCHED }).abs() < 0.001
                {
                    break;
                }
                std::thread::sleep(Duration::from_millis(9));
            }
            if !free {
                if trip < 2 {
                    assert_eq!(tracks, (true, true), "回家路线 {trip} 缺少滚动效果");
                } else if trip >= 3 {
                    assert_eq!(tracks, (false, false));
                }
                let swept =
                    (rotations.last().unwrap_or(&0.) - rotations.first().unwrap_or(&0.)).abs();
                assert!(
                    entered
                        && peak > 1.04
                        && if trip >= 3 {
                            climbed && rotations.is_empty()
                        } else {
                            swept > 30.
                        },
                    "未完整回家，路线 {trip} 爬入 {climbed} 弹出 {peak} 滚动 {rotations:?}"
                );
                assert!(
                    initial_fold.is_some_and(|f| if trip == 3 { f >= 0.57 } else { f < 0.4 }),
                    "缺少收身前段 {initial_fold:?}"
                );
                if trip < 2 {
                    assert_eq!(pet.free_position().map(|p| (p.x, p.y)), original);
                } else if trip == 2 {
                    assert!(interrupted);
                }
                if trip >= 3 {
                    eprintln!(
                        "拖回合成步进，开帘 {:?} 入洞 {:?} 趴稳 {:?}",
                        lift,
                        pull_time,
                        start.elapsed()
                    );
                }
                eprintln!("回家路线 {trip}，滚动 {swept:.0}°，爬入 {climbed}，搓爪 {}，合帘再开后弹到 {peak:.2}，无蹴鞠计分",rubbed.is_some());
            }
            assert!(partial, "出入过程中应有中间开度");
            assert!((view().curtain - if free { 0. } else { PERCHED }).abs() < 0.001);
            if trip == 0 {
                check_hold(&mut island, &mut pet, out.as_deref());
            }
        }
        press(&mut island, &mut pet, 5);
        for _ in 0..18 {
            step(&mut island, &pet, &mut costs);
        }
        for ringing in [false, true] {
            time_cards::preview_countdown(Some(time_cards::Countdown {
                phase: Phase::Focus,
                seconds: if ringing { 0 } else { 52 },
                running: !ringing,
                ringing,
            }));
            island.sync_home(&pet);
            assert_eq!(width() > small, ringing);
            assert!(width() < full);
            if ringing {
                let cursor = point(d, 58, 16);
                let hit = POINT {
                    x: cursor as u16 as i32,
                    y: (cursor >> 16) as i32,
                };
                assert!(information::current(d).alarm_target(d, hit));
            }
        }
        time_cards::preview_countdown(None);
        island.sync_home(&pet);
        assert_eq!(width(), small);
        assert!(settings::snapshot().island_collapsed);
        costs.sort();
        eprintln!("{d} DPI 门洞 {small} px，展开 {full} px，门框与序仔跨层双击、洞外回岛、五种停靠、折返、拖动、提醒通过，收放 {} 个采样，布局与提交 P50 {:?} / P95 {:?} / 最大 {:?}",costs.len(),costs[costs.len()/2],costs[costs.len()*95/100],costs.last().unwrap());
        drop(pet);
        DestroyWindow(hwnd);
        dock::uninstall();
    }
}
