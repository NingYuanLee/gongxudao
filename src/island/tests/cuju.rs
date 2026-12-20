//! 从鼠标拖动消息到计分和主岛插槽的完整验证。只在独立配置、合成指针输入下运行。
use super::*;
use crate::{pet::behavior::Mode, services::cuju as scores};

fn lp(p: POINT) -> LPARAM {
    ((p.x as u16 as u32) | ((p.y as u16 as u32) << 16)) as isize
}
unsafe fn drag(island: &mut Island, pet: &mut pet::Pet) -> (POINT, POINT, HWND) {
    let r = pet.contact_rect();
    let first = POINT {
        x: (r.left + r.right) / 2,
        y: (r.top + r.bottom) / 2,
    };
    let work = monitor_work_for(r);
    // 刻意跨过 Windows 消息时钟的 u32 回绕点。处理耗时不应改变这条轨迹。
    island.pet_pointer_down(pet, lp(first), u32::MAX - 90);
    island.pet_pointer_move(
        pet,
        lp(POINT {
            x: first.x + 1,
            y: first.y,
        }),
        u32::MAX - 70,
    );
    assert!(pet.test_gate().is_none());
    let middle = POINT {
        x: (work.left + work.right) / 2,
        y: (work.top + work.bottom) / 2,
    };
    island.pet_pointer_move(pet, lp(middle), 20);
    let (target, normal, gate) = pet.test_gate().unwrap();
    panel_review::cloak(gate);
    assert_eq!(pet.mode(), Mode::Cuju);
    assert_ne!(IsWindowVisible(gate), 0);
    assert_eq!(
        (GetWindowLongW(gate, GWL_EXSTYLE) as u32) & (WS_EX_NOACTIVATE | WS_EX_TRANSPARENT),
        WS_EX_NOACTIVATE | WS_EX_TRANSPARENT
    );
    let grab = island.pet_drag.as_ref().unwrap().grab;
    let distance = scale(135, dpi(island.hwnd));
    let p = POINT {
        x: target.x + grab.x - distance * normal.x,
        y: target.y + grab.y - distance * normal.y,
    };
    island.pet_pointer_move(pet, lp(p), 180);
    assert_eq!(pet.test_gate().unwrap().2, gate);
    (p, normal, gate)
}

unsafe fn flick(island: &mut Island, p: &mut pet::Pet, pointer: POINT, dir: POINT) {
    // 最后一个移动事件距松手 55 毫秒，抬起坐标包含最后 100 DIP 位移。
    let span = scale(100, dpi(island.hwnd));
    let start = POINT {
        x: pointer.x - span * dir.x,
        y: pointer.y - span * dir.y,
    };
    island.pet_pointer_move(p, lp(start), 320);
    island.pet_pointer_up(p, lp(pointer), 375, false);
}

// 在真实分层窗口上回放一条向右的普通甩动。统计消息处理耗时、首帧位移和首个可见位移。
unsafe fn check_release(island: &mut Island, p: &mut pet::Pet) {
    use std::time::{Duration, Instant};
    let d = dpi(island.hwnd);
    for level in settings::Difficulty::ALL {
        let mut cfg = settings::snapshot();
        cfg.cuju_difficulty = level;
        cfg.cuju_wind = 0;
        settings::save(cfg).unwrap();
        drag(island, p);
        let area = monitor_work_for(p.contact_rect());
        let lift = POINT {
            x: (area.left + area.right) / 2,
            y: (area.top + area.bottom) / 2,
        };
        let mut start = lift;
        start.x -= scale(84, d);
        island.pet_pointer_move(p, lp(start), 320);
        let wait = Instant::now();
        while wait.elapsed().as_secs_f32() < 6. {
            if p.test_game_frame().is_some_and(|f| {
                !f.tucked && !f.crossing() && f.clip != "cuju" && f.stride.is_none()
            }) && p.contact_rect().left == p.free_position().unwrap().x
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let grab = island.pet_drag.as_ref().unwrap().grab;
        let x = lift.x - grab.x;
        let begin = Instant::now();
        island.pet_pointer_up(p, lp(lift), 380, false);
        let release_ms = begin.elapsed().as_secs_f64() * 1000.;
        let mut count = 0;
        let mut first = (0, 0);
        loop {
            std::thread::sleep(Duration::from_millis(16));
            p.test_game_frame();
            count += 1;
            let dx = (p.free_position().unwrap().x - x, p.contact_rect().left - x);
            if count == 1 {
                first = dx;
            }
            if dx.0 > 0 && dx.1 > 0 || count >= 180 {
                break;
            }
        }
        eprintln!("DPI {d} {level:?} release={release_ms:.2}ms first_dx={first:?} first_moving_frame={count} elapsed={:.2}ms",begin.elapsed().as_secs_f64()*1000.);
        assert_eq!(count, 1, "甩出首帧要同时移动逻辑位置和分层窗口");
        p.stop_glide();
        p.cancel_cuju();

        // 同样的中心落点，末段只移 12 DIP/60 ms。三档应沿真实弧长走约 10 DIP 后停住。
        drag(island, p);
        let attempts = scores::snapshot().attempts;
        let mut soft = lift;
        soft.x -= scale(12, d);
        island.pet_pointer_move(p, lp(soft), 320);
        let grab = island.pet_drag.as_ref().unwrap().grab;
        let origin = POINT {
            x: lift.x - grab.x,
            y: lift.y - grab.y,
        };
        island.pet_pointer_up(p, lp(lift), 380, false);
        assert_eq!(scores::snapshot().attempts, attempts + 1);
        for _ in 0..20 {
            p.test_game_frame();
            island.notification_frame(p);
            if p.test_gate().is_none() {
                break;
            }
        }
        assert!(p.test_gate().is_none() && p.stop_glide().is_none());
        let end = p.free_position().unwrap();
        let dist = ((end.x - origin.x) as f32).hypot((end.y - origin.y) as f32) * 96. / d as f32;
        eprintln!("DPI {d} {level:?} 轻甩 {dist:.2} DIP，未进球");
        assert!((dist - 10.).abs() <= 0.6 && scores::snapshot().goals.is_empty());
        let saved = settings::snapshot().pet_position.unwrap();
        assert_eq!((saved.x, saved.y), (end.x, end.y));
        p.cancel_cuju();
    }
}

#[test]
#[ignore = "独立运行。创建隔离的原生窗口，验证出手、反弹、进球入岛和消息打断"]
fn cuju_desktop_rounds() {
    let path = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap());
    assert!(path.starts_with(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target")));
    assert!(!settings::snapshot().clipboard_enabled);
    assert!(settings::snapshot().cuju_auto);
    assert_eq!(scores::snapshot().attempts, 0);
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if std::env::var_os("GONGXUDAO_RELEASE_96").is_some() {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE);
        }
        let _apartment = weather::Apartment::ui().unwrap();
        let class = wide("GongxudaoCujuTest");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        assert_ne!(RegisterClassW(&wc), 0);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            160,
            44,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        assert!(!hwnd.is_null());
        panel_review::cloak(hwnd);
        crate::island::dock::install(hwnd);
        let mut island = Island::new(hwnd).unwrap();
        let mut p = pet::Pet::new(hwnd).unwrap();
        panel_review::cloak(p.hwnd);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        p.tick();
        if std::env::var_os("GONGXUDAO_RELEASE_PROFILE").is_some() {
            check_release(&mut island, &mut p);
            drop(p);
            DestroyWindow(hwnd);
            crate::island::dock::uninstall();
            return;
        }
        let origin = information::current(dpi(hwnd)).calendar_x;
        assert!(!p.is_free());
        // 在窗台开始拖动，取消不计次，保留原插槽。
        let (pointer, _, gate) = drag(&mut island, &mut p);
        island.pet_pointer_up(&mut p, lp(pointer), 300, true);
        assert_eq!(IsWindow(gate), 0);
        assert!(!island.pet_free);
        assert_eq!(p.mode(), Mode::Follow);
        let (pointer, dir, gate) = drag(&mut island, &mut p);
        flick(&mut island, &mut p, pointer, dir);
        assert!(island.pet_free && p.is_free());
        assert_eq!(scores::snapshot().attempts, 1);
        let mut ball = false;
        let mut peek = false;
        let mut sank = false;
        let mut buried: HWND = null_mut();
        let mut underground = Vec::new();
        let mut result: HWND = null_mut();
        let mut visible_after_return = false;
        let started = std::time::Instant::now();
        while started.elapsed().as_secs_f32() < 22. {
            if let Some(f) = p.test_game_frame() {
                ball |= f.clip == "cuju" && !f.tucked && f.progress >= 0.85;
                sank |= f.clip == "cuju" && f.live[1] < 0.2;
                peek |= f.clip == "cujuRise" && f.tucked && f.progress > 0.65;
            }
            island.notification_frame(&mut p);
            if let Some((at, layer)) = p.test_burrow() {
                assert!(!peek && sank, "土包只出现在进洞与探头之间");
                assert_eq!(IsWindowVisible(p.hwnd), 0, "土包移动时不可同时露出角色");
                assert!(p.goal_pending() && !p.is_free());
                let flags = GetWindowLongW(layer, GWL_EXSTYLE) as u32;
                assert_eq!(
                    flags & (WS_EX_NOACTIVATE | WS_EX_TRANSPARENT),
                    WS_EX_NOACTIVATE | WS_EX_TRANSPARENT
                );
                if buried.is_null() {
                    buried = layer;
                    panel_review::cloak(layer);
                }
                assert_eq!(buried, layer);
                if underground.last() != Some(&(at.x, at.y)) {
                    underground.push((at.x, at.y));
                }
            }
            if let Some(h) = p.test_result() {
                if result.is_null() {
                    result = h;
                    panel_review::cloak(h);
                    let flags = GetWindowLongW(h, GWL_EXSTYLE) as u32;
                    assert_eq!(
                        flags & (WS_EX_NOACTIVATE | WS_EX_TRANSPARENT),
                        WS_EX_NOACTIVATE | WS_EX_TRANSPARENT
                    );
                    assert_ne!(IsWindowVisible(h), 0);
                    assert_ne!(h, gate);
                } else {
                    assert_eq!(result, h, "一球只能生成一个计分签");
                }
                visible_after_return |= IsWindow(gate) == 0 && !p.is_free();
            }
            if p.mode() == Mode::Follow {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
        assert!(!buried.is_null() && !underground.is_empty());
        assert_eq!(IsWindow(buried), 0);
        eprintln!(
            "进球到浮出用时 {:?}，含冷启动，土包移动 {} 个位置",
            started.elapsed(),
            underground.len()
        );
        assert!(
            ball && sank && peek,
            "未收到实际滚动/入洞/探头图层 {ball} {sank} {peek}"
        );
        assert!(
            !result.is_null() && visible_after_return,
            "没有在原洞口保持本球得分"
        );
        p.test_expire_result();
        assert_eq!(IsWindow(result), 0);
        assert_eq!(IsWindow(gate), 0);
        assert!(!p.is_free() && !island.pet_free);
        assert_eq!(p.mode(), Mode::Follow);
        assert_eq!(information::current(dpi(hwnd)).calendar_x, origin);
        assert_eq!(p.contact_rect().left, {
            let mut window = RECT::default();
            GetWindowRect(hwnd, &mut window);
            crate::shell::silhouette::body_rect(window, dpi(hwnd)).left
                + scale(pet::TUCK_X, dpi(hwnd))
        });
        assert!(!settings::snapshot().pet_free);
        let s = scores::snapshot();
        assert_eq!(s.metrics(), ["1 / 1", "100.0%", "1", "100.0%"]);
        assert_eq!(s.goals[0].points(), 100);
        // 朝相反方向出手，距离不足以折返到洞口。停止时留在桌面。
        let (pointer, dir, gate) = drag(&mut island, &mut p);
        flick(
            &mut island,
            &mut p,
            pointer,
            POINT {
                x: -dir.x,
                y: -dir.y,
            },
        );
        let started = std::time::Instant::now();
        while started.elapsed().as_secs_f32() < 22. {
            std::thread::sleep(std::time::Duration::from_millis(8));
            p.test_game_frame();
            assert!(p.test_result().is_none(), "未进球不得弹出计分签");
            island.notification_frame(&mut p);
            if p.mode() == Mode::Follow {
                break;
            }
        }
        assert_eq!(IsWindow(gate), 0);
        assert!(p.is_free() && island.pet_free);
        assert_eq!(p.mode(), Mode::Follow);
        assert_eq!(
            scores::snapshot().metrics(),
            ["1 / 2", "50.0%", "1", "50.0%"]
        );
        let (pointer, _, gate) = drag(&mut island, &mut p);
        island.pet_pointer_up(&mut p, lp(pointer), 420, false);
        assert_eq!(IsWindow(gate), 0);
        assert_eq!(scores::snapshot().attempts, 2);
        // 实际速度未达到 80 DIP/s 时放在原位。三档使用相同的起滑下限。
        for level in settings::Difficulty::ALL {
            let mut cfg = settings::snapshot();
            cfg.cuju_difficulty = level;
            settings::save(cfg).unwrap();
            for (s1, s2) in [(2, 3), (4, 4), (0, 0), (-4, -4)] {
                let (pointer, _, gate) = drag(&mut island, &mut p);
                let pos = |delta| {
                    lp(POINT {
                        x: pointer.x + scale(delta, dpi(hwnd)),
                        y: pointer.y,
                    })
                };
                island.pet_pointer_move(&mut p, pos(0), 320);
                island.pet_pointer_move(&mut p, pos(s1), 355);
                island.pet_pointer_up(&mut p, pos(s2), 386, false);
                assert_eq!(IsWindow(gate), 0);
                assert_eq!(scores::snapshot().attempts, 2);
                assert_eq!(p.mode(), Mode::Follow);
                assert!(p.stop_glide().is_none());
            }
        }
        let mut cfg = settings::snapshot();
        cfg.cuju_difficulty = settings::Difficulty::Standard;
        settings::save(cfg).unwrap();
        let index = pet::character::choices()
            .iter()
            .position(|c| c.key == "eatA")
            .unwrap();
        p.command(PET_CLIP_FIRST + index);
        let (pointer, _, gate) = drag(&mut island, &mut p);
        island.pet_pointer_up(&mut p, lp(pointer), 400, true);
        assert_eq!(IsWindow(gate), 0);
        assert_eq!(p.mode(), Mode::Scene);
        assert!(p.mode_status().contains("干饭"));
        p.command(PET_FOLLOW);
        // 关闭自动后仍可手动开局。消息到达应立即收走球门且只计真实出手。
        island.action(CUJU_AUTO, &mut p);
        assert!(!settings::snapshot().cuju_auto);
        p.aim_cuju(false);
        assert!(p.test_gate().is_none());
        p.command(PET_CUJU);
        let (_, _, gate) = p.test_gate().unwrap();
        panel_review::cloak(gate);
        p.start_glide((1100., 0.));
        p.announce();
        assert_eq!(p.mode(), Mode::Notification);
        assert_eq!(IsWindow(gate), 0);
        p.command(PET_CUJU);
        assert!(p.test_gate().is_none());
        assert_eq!(scores::snapshot().attempts, 3);
        scores::clear().unwrap();
        assert!(!path.join("Gongxudao/cuju.log").exists());
        drop(p);
        DestroyWindow(hwnd);
        crate::island::dock::uninstall();
    }
}
