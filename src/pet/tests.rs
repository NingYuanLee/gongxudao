//! 窗口工作区、吸附范围和模式菜单的原生验收。
use super::*;

mod placement_tests {
    use super::*;

    fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
        RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        }
    }

    #[test]
    fn free_position_is_clamped_to_work_area_including_negative_monitors() {
        let work = rect(-1920, 0, 1920, 1040);
        let pos = clamp_free_position(POINT { x: -2200, y: 980 }, 144, work);
        assert_eq!((pos.x, pos.y), (-1920, 896));
        let tiny = rect(0, 0, 40, 40);
        let clamped = clamp_free_position(POINT { x: 20, y: -5 }, 144, tiny);
        assert_eq!((clamped.x, clamped.y), (0, 0));
    }

    #[test]
    fn default_free_position_prefers_the_right_side_and_falls_back_left() {
        let work = rect(0, 0, 1920, 1040);
        let body = rect(700, 12, 500, 32);
        let right = default_free_position(body, 144, work);
        assert_eq!(right.x, body.right + 12);
        assert!(right.y >= work.top && right.y + 144 <= work.bottom);
        let edge_body = rect(1500, 12, 400, 32);
        let left = default_free_position(edge_body, 144, work);
        assert!(left.x < edge_body.left);
        assert!(left.x >= work.left);
    }

    #[test]
    fn announcement_head_fits_beside_island_on_all_edges() {
        let work = rect(0, 0, 1920, 1040);
        let side = 144;
        for body in [
            rect(800, 0, 320, 32),
            rect(800, 1008, 320, 32),
            rect(0, 500, 320, 32),
            rect(1600, 500, 320, 32),
        ] {
            let pos = announcement_position(body, side, work);
            let pet = rect_of(pos, side);
            assert!(
                pet.left >= work.left
                    && pet.top >= work.top
                    && pet.right <= work.right
                    && pet.bottom <= work.bottom,
                "({}, {})",
                pos.x,
                pos.y
            );
            assert!(!overlaps(pet, body));
        }
    }

    #[test]
    fn dragging_home_only_targets_the_fixed_door() {
        for dpi in [96, 120, 144, 168, 192, 216, 240, 288] {
            let s = |v| scale(v, dpi);
            let side = s(FREE_SIDE);
            for width in [46, 428] {
                let body = rect(-1700, -70, s(width), s(32));
                let actor = |x: i32, y: i32| {
                    rect(
                        body.left + s(TUCK_X) + s(TUCK_SIDE) / 2 + x - side / 2,
                        body.top + s(TUCK_Y) + s(TUCK_SIDE) / 2 + y - side / 2,
                        side,
                        side,
                    )
                };
                let radius = s(DOOR_RADIUS);
                assert!(near_door(actor(0, 0), body, dpi));
                assert!(near_door(actor(radius, 0), body, dpi));
                assert!(!near_door(actor(radius + 1, 0), body, dpi));
                assert!(!near_door(actor(radius - 1, radius - 1), body, dpi));
                for x in [54, 119, 194, 278, 364] {
                    assert!(!near_door(actor(s(x - 23), 0), body, dpi));
                }
            }
        }
    }

    #[test]
    fn negative_dpi_offsets_round_symmetrically() {
        for dpi in [96, 120, 144, 168, 192, 216, 240, 288] {
            for n in [1, 2, 4, 12, 16] {
                assert_eq!(scale(-n, dpi), -scale(n, dpi), "{dpi} DPI, -{n}");
            }
        }
        assert_eq!(scale(-4, 144), -6);
        assert_eq!(scale(-4, 216), -9);
    }
}

#[test]
fn context_submenus_keep_commands_and_exclusive_selection() {
    unsafe {
        for free in [false, true] {
            for face in std::iter::once(None).chain((0..8).map(Some)) {
                for (selected, theme) in crate::config::theme::CHOICES.into_iter().enumerate() {
                    for mode in behavior::Mode::ALL {
                        let state = character::menu::State {
                            follow: Follow {
                                face,
                                ..Default::default()
                            },
                            cuju_auto: free,
                            mode,
                            ..Default::default()
                        };
                        let menu = context_menu(state, theme, free);
                        assert!(!menu.is_null());
                        assert_eq!(GetMenuItemCount(menu), 11);
                        assert_eq!(GetMenuItemID(menu, 0), APP_SETTINGS as u32);
                        assert_eq!(GetMenuItemID(menu, 1), APP_ASSISTANT as u32);
                        assert_eq!(GetMenuItemID(menu, 2), APP_PET_FREE as u32);
                        assert_eq!(GetMenuItemID(menu, 10), EXIT as u32);
                        for i in [3, 8] {
                            assert_ne!(GetMenuState(menu, i, MF_BYPOSITION) & MF_SEPARATOR, 0);
                        }
                        for (i, target) in behavior::Mode::ALL.into_iter().enumerate() {
                            let mut label = [0u16; 32];
                            let index = 4 + i as u32;
                            let len =
                                GetMenuStringW(menu, index, label.as_mut_ptr(), 32, MF_BYPOSITION);
                            assert_eq!(
                                String::from_utf16_lossy(&label[..len as usize]),
                                target.label()
                            );
                            let flags = GetMenuState(menu, index, MF_BYPOSITION);
                            assert_eq!(flags & MF_CHECKED != 0, mode == target);
                            assert_eq!(
                                flags & MF_GRAYED != 0,
                                mode == behavior::Mode::Notification
                                    && matches!(
                                        target,
                                        behavior::Mode::Scene | behavior::Mode::Cuju
                                    )
                            );
                        }
                        let mut text = [0u16; 32];
                        let len = GetMenuStringW(
                            menu,
                            2,
                            text.as_mut_ptr(),
                            text.len() as i32,
                            MF_BYPOSITION,
                        );
                        let label = String::from_utf16_lossy(&text[..len as usize]);
                        assert_eq!(label, if free { "钻回主岛" } else { "自由活动" });
                        let follow = GetSubMenu(menu, 4);
                        let notices = GetSubMenu(menu, 5);
                        let game = GetSubMenu(menu, 7);
                        let themes = GetSubMenu(menu, 9);
                        assert_eq!(GetMenuItemCount(game), 4);
                        assert_eq!(GetMenuItemID(game, 0), crate::commands::PET_CUJU as u32);
                        assert_eq!(GetMenuItemID(game, 3), crate::commands::CUJU_SCORES as u32);
                        assert_eq!(GetMenuState(game, 1, MF_BYPOSITION) & MF_CHECKED != 0, free);
                        assert_eq!(GetMenuItemCount(notices), 1);
                        assert_eq!(GetMenuItemID(notices, 0), PET_CALL as u32);
                        assert_eq!(
                            GetMenuState(notices, 0, MF_BYPOSITION) & MF_GRAYED != 0,
                            mode == behavior::Mode::Notification
                        );
                        assert_eq!(GetMenuItemCount(GetSubMenu(menu, 6)), 5);
                        assert_eq!(GetMenuItemCount(themes), 3);
                        let playing = matches!(mode, behavior::Mode::Scene | behavior::Mode::Cuju);
                        assert_eq!(GetMenuItemCount(follow), if playing { 4 } else { 2 });
                        if playing {
                            assert_ne!(GetMenuState(follow, 2, MF_BYPOSITION) & MF_SEPARATOR, 0);
                            assert_eq!(GetMenuItemID(follow, 3), PET_FOLLOW as u32);
                        }
                        for (parent, index, expected) in [
                            (follow, 0, "表情"),
                            (follow, 1, "微动作"),
                            (notices, 0, "举喇叭喊话"),
                            (
                                game,
                                0,
                                if mode == behavior::Mode::Cuju {
                                    "结束本局"
                                } else {
                                    "开始一局"
                                },
                            ),
                        ] {
                            let mut text = [0u16; 32];
                            let len =
                                GetMenuStringW(parent, index, text.as_mut_ptr(), 32, MF_BYPOSITION);
                            assert_eq!(String::from_utf16_lossy(&text[..len as usize]), expected);
                        }
                        let faces = GetSubMenu(follow, 0);
                        assert_eq!(GetMenuItemCount(faces), 9);
                        assert_eq!(GetMenuItemCount(GetSubMenu(follow, 1)), 12);
                        for i in 0..9 {
                            let id = GetMenuItemID(faces, i) as usize;
                            let selected =
                                GetMenuState(faces, i as u32, MF_BYPOSITION) & MF_CHECKED != 0;
                            assert_eq!(
                                selected,
                                character::menu::preference(Follow::default(), id)
                                    .unwrap()
                                    .face
                                    == face
                            );
                        }
                        for i in 0..crate::config::theme::CHOICES.len() {
                            assert_eq!(GetMenuItemID(themes, i as i32), (FIRST_THEME + i) as u32);
                            assert_eq!(
                                GetMenuState(themes, (FIRST_THEME + i) as u32, MF_BYCOMMAND)
                                    & MF_CHECKED
                                    != 0,
                                i == selected
                            );
                        }
                        DestroyMenu(menu);
                        assert_eq!(IsMenu(follow), 0);
                        assert_eq!(IsMenu(themes), 0);
                    }
                }
            }
        }
    }
}

/// 独立进程内给实际窗口送入可复现的指针样本，分别测静置和连续跟随。不会移动系统指针。
#[test]
#[ignore = "单独运行，测量角色线程的 CPU 时间与动作交付"]
fn native_pet_cost() {
    use std::time::Duration;
    use windows_sys::Win32::{System::Threading::*, UI::HiDpi::*};
    unsafe fn cpu() -> f64 {
        let (mut create, mut exit, mut kernel, mut user) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        let ticks = |v: FILETIME| ((v.dwHighDateTime as u64) << 32) + v.dwLowDateTime as u64;
        assert_ne!(
            GetProcessTimes(
                GetCurrentProcess(),
                &mut create,
                &mut exit,
                &mut kernel,
                &mut user
            ),
            0
        );
        (ticks(kernel) + ticks(user)) as f64 * 1e-7
    }
    unsafe fn hide(hwnd: HWND) {
        let flag = 1i32;
        windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            hwnd,
            13,
            (&flag as *const i32).cast(),
            4,
        );
    }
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
            360,
            140,
            720,
            100,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!owner.is_null());
        hide(owner);
        let mut pet = Pet::new(owner).unwrap();
        hide(pet.hwnd);
        ShowWindow(owner, SW_SHOWNOACTIVATE);
        let mut clock = performance::FrameClock::new().unwrap();
        let mut step = |cursor| {
            while !clock.due() {
                let mut msg = MSG::default();
                if PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&msg);
                } else if clock.wait().unwrap() {
                    break;
                }
            }
            pet.tick_with_cursor(Some(cursor));
            clock.advance().unwrap();
            pet.shown
        };
        let idle = POINT { x: 740, y: 845 };
        let warm = Instant::now();
        while warm.elapsed().as_secs_f32() < 2.1 {
            step(idle);
        }
        for (name, moving) in [("still", false), ("follow", true)] {
            let before = cpu();
            let start = Instant::now();
            let mut draws = 0;
            let mut ticks = 0;
            let mut last = None;
            let mut changed = Instant::now();
            let mut spans = Vec::new();
            let mut worst = 0.0f32;
            let mut biggest = [0f32; 12];
            while start.elapsed() < Duration::from_secs(if moving { 4 } else { 7 }) {
                let t = start.elapsed().as_secs_f32() * 2.6;
                let cursor = if moving {
                    POINT {
                        x: 550 + (t.sin() * 470.) as i32,
                        y: 535 + (t.cos() * 389.) as i32,
                    }
                } else {
                    idle
                };
                if let Some(f) = step(cursor) {
                    let key = (f.live, f.face, f.from, f.to, f.progress);
                    if last != Some(key) {
                        if let Some((previous, _, _, _, _)) = last {
                            spans.push(changed.elapsed().as_secs_f32() * 1000.);
                            worst = worst.max((previous[2] - f.live[2]).abs());
                            for (k, value) in biggest.iter_mut().enumerate() {
                                *value = value.max((previous[k] - f.live[k]).abs());
                            }
                        }
                        changed = Instant::now();
                        draws += 1;
                        last = Some(key);
                    }
                }
                ticks += 1;
            }
            let cpu = cpu() - before;
            let wall = start.elapsed().as_secs_f64();
            assert!(draws > 10);
            spans.sort_by(|a, b| a.total_cmp(b));
            eprintln!("{name} cpu_ms_s={:.2} ticks_s={:.2} changes_s={:.2} p95_ms={:.2} blink={:.2} peak={biggest:.3?}",cpu/wall*1000.,ticks as f64/wall,draws as f64/wall,spans[spans.len()*95/100],worst);
        }
        drop(pet);
        DestroyWindow(owner);
    }
}
