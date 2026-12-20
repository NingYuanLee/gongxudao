//! 菜单的几何、鼠标操作与实装绘制检查。
use super::*;
use crate::pet::{
    character::{Frame, Worker},
    scale,
};
use std::{collections::BTreeSet, time::Instant};

fn anchor(x: i32, y: i32, w: i32, h: i32, d: u32) -> Anchor {
    Anchor::new(
        Dot {
            x: scale(x - w, d),
            y: scale(y - 83, d),
        },
        RECT {
            left: scale(-w, d),
            top: scale(-83, d),
            right: 0,
            bottom: scale(h - 83, d),
        },
        d,
    )
}

#[test]
fn both_hotspots_dispatch_the_original_clip_commands() {
    let mut ids = BTreeSet::new();
    for (i, group) in GROUPS.iter().enumerate() {
        let mut layout = Layout::new(anchor(494, 396, 980, 788, 144), false);
        layout.expand(i);
        assert_eq!(layout.buttons.len(), GROUPS.len() + 9);
        let chat = layout.buttons[GROUPS.len()];
        assert_eq!(chat.item, Item::Chat);
        assert_eq!(
            chat.item.main().command(),
            Some(crate::commands::APP_ASSISTANT)
        );
        for b in &layout.buttons[GROUPS.len() + 1..] {
            let Item::Scene(a, c) = b.item else {
                unreachable!()
            };
            assert_eq!(choices()[a].scene_id(), choices()[c].scene_id());
            assert_eq!(choices()[a].group, group.0);
            assert_ne!(choices()[a].name, choices()[c].name);
            for (p, n) in [(b.at, a), (b.at.shift(scale(17, 144), scale(-16, 144)), c)] {
                let target = layout::hit(&layout.buttons, p, 144, None).unwrap();
                assert_eq!(target.command(), Some(PET_CLIP_FIRST + n));
                assert_eq!(b.item.label(Some(target)), choices()[n].name);
                assert!(ids.insert(n));
            }
        }
    }
    assert_eq!(
        ids,
        choices()
            .iter()
            .enumerate()
            .filter(|(_, c)| c.is_scene())
            .map(|(i, _)| i)
            .collect()
    );
    assert_eq!(ids.len(), 80);
}

#[test]
fn menus_fit_edges_and_corners_without_losing_click_targets() {
    for d in [96, 120, 144, 168, 192, 216, 240, 288] {
        for (w, h) in [
            (1280, 720),
            (940, 408),
            (414, 414),
            (500, 345),
            (330, 610),
            (812, 590),
        ] {
            for x in [36, 69, 91, 122, 146, w / 2, w - 128, w - 84, w - 36] {
                for y in [36, 56, 93, 121, h / 2, h - 136, h - 90, h - 36] {
                    let anchor = anchor(x, y, w, h, d);
                    let [l, t, r, b] = anchor.work;
                    let menu_dpi = anchor.dpi;
                    let mut menu = Layout::new(anchor, true);
                    let core = anchor.center;
                    for i in 0..GROUPS.len() {
                        menu.expand(i);
                        assert_eq!(
                            menu.buttons.len(),
                            GROUPS.len() + 10,
                            "missing items for {anchor:?}, group {i}"
                        );
                        assert_eq!(layout::hit(&menu.buttons, core, menu_dpi, None), None);
                        for (n, btn) in menu.buttons.iter().enumerate() {
                            let pad = scale(33, menu_dpi);
                            let ph =
                                scale(if btn.item == Item::Follow { 12 } else { 32 }, menu_dpi);
                            let p = btn.at;
                            assert!(
                                p.x - pad >= l - 1
                                    && p.x + pad <= r + 1
                                    && p.y - ph >= t - 1
                                    && p.y + ph <= b + 1,
                                "clipped {btn:?} for {anchor:?}"
                            );
                            assert_eq!(
                                layout::hit(&menu.buttons, p, menu_dpi, None),
                                Some(btn.item.main()),
                                "overlap {menu:?}"
                            );
                            if let Item::Scene(_, second) = btn.item {
                                let alternate = p.shift(scale(17, menu_dpi), -scale(16, menu_dpi));
                                assert_eq!(
                                    layout::hit(&menu.buttons, alternate, menu_dpi, None),
                                    Some(Target::Play(second))
                                );
                            }
                            for other in &menu.buttons[..n] {
                                if other.item != Item::Follow && btn.item != Item::Follow {
                                    assert!(
                                        p.distance(other.at) > scale(58, menu_dpi) as f32,
                                        "{btn:?} and {other:?} overlap on {anchor:?}"
                                    );
                                }
                            }
                            let src = if n <= GROUPS.len() + 1 {
                                core
                            } else {
                                menu.buttons[i].at
                            };
                            for k in 0..=10 {
                                let pt = src.shift((p.x - src.x) * k / 10, (p.y - src.y) * k / 10);
                                assert!(menu.nearby(pt));
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn short_crossing_keeps_the_branch_and_leaving_dismisses_it() {
    let mut open = Open::new(anchor(510, 390, 1010, 768, 96), None, 0.);
    let g0 = open.layout.buttons[0].at;
    let g2 = open.layout.buttons[2].at;
    assert!(open.update(g0, false, 1.));
    assert!(open.layout.group.is_none());
    assert!(open.update(g0, false, 1.14));
    assert_eq!(open.layout.group, Some(0));
    assert!(open.update(g2, false, 1.2));
    assert!(open.update(g0, false, 1.24));
    assert_eq!(open.layout.group, Some(0));
    assert!(open.update(g2, false, 1.25));
    assert!(open.update(g2, false, 1.46));
    assert_eq!(open.layout.group, Some(2));
    let far = g2.shift(500, 500);
    assert!(open.update(far, false, 1.5));
    assert!(!open.update(far, false, 1.76));
}

#[test]
fn finished_scene_leaves_the_next_selection_in_place() {
    let clip = *choices().iter().find(|c| c.key == "cycleA").unwrap();
    let mut open = Open::new(anchor(600, 450, 1200, 900, 216), Some(clip), 0.);
    open.layout.expand(3);
    assert!(open.layout.buttons.iter().any(|b| b.item == Item::Follow));
    let at = open.layout.buttons.last().unwrap().at;
    assert!(open.update(at, false, 0.5));
    let hot = open.hot.unwrap();
    let mut menu = Menu {
        open: Some(open),
        ..Menu::default()
    };
    menu.finished();
    let open = menu.open.as_mut().unwrap();
    assert!(open.selected.is_none() && open.layout.group == Some(3));
    assert!(open.layout.buttons.iter().all(|b| b.item != Item::Follow));
    assert!(open.update(at, false, 0.6));
    assert!(matches!(hot, Target::Play(_)));
    assert_eq!(open.hot, Some(hot));
}

fn save(path: std::path::PathBuf, mut data: Vec<u8>, width: u32, height: u32) {
    for px in data.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
        let a = px[3] as u32;
        for v in &mut px[..3] {
            *v = ((*v as u32 * 255 + a / 2).checked_div(a).unwrap_or(0)).min(255) as u8;
        }
    }
    let mut png = png::Encoder::new(std::fs::File::create(path).unwrap(), width, height);
    png.set_color(png::ColorType::Rgba);
    png.write_header().unwrap().write_image_data(&data).unwrap();
}

#[test]
#[ignore = "draws the real menu and character into transparent review images"]
fn menu_previews() {
    let folder = std::env::var_os("GONGXUDAO_ART_CHECK").map(std::path::PathBuf::from);
    for dpi in [96, 144, 216, 240] {
        let side = scale(72, dpi) as u32;
        let worker = Worker::start(side, false).unwrap();
        let pet = worker
            .submit(Frame::new(0, 0, 0, "stand"), side)
            .unwrap()
            .unwrap();
        let mut mount = Vec::new();
        let mut expand = Vec::new();
        let mut hover = Vec::new();
        let mut preparation = Vec::new();
        for (label, x, y, group) in [
            ("rest", 510, 390, None),
            ("day", 510, 390, Some(0)),
            ("home", 510, 390, Some(1)),
            ("focus", 510, 390, Some(2)),
            ("sport", 510, 390, Some(3)),
            ("feeling", 510, 390, Some(4)),
            ("feeling-hot", 510, 390, Some(4)),
            ("feeling-corner", 974, 36, Some(4)),
            ("corner", 36, 36, Some(3)),
            ("bottom", 940, 732, Some(2)),
            ("left", 36, 380, Some(0)),
        ] {
            let light = matches!(
                label,
                "home" | "corner" | "focus" | "left" | "feeling" | "feeling-corner"
            );
            let a = anchor(x, y, 1010, 768, dpi);
            let selection = matches!(label, "home" | "sport" | "corner" | "bottom")
                .then_some(choices()[97])
                .or_else(|| (label == "feeling-hot").then_some(choices()[34]));
            let mut open = Open::new(a, selection, 0.);
            let mut cache = render::Canvas::default();
            for _ in 0..=GROUPS.len() + 1 {
                let step = Instant::now();
                unsafe {
                    cache
                        .prepare_group(dpi, light, selection.is_some())
                        .unwrap();
                }
                preparation.push(step.elapsed().as_micros());
            }
            let start = Instant::now();
            unsafe {
                assert!(cache.update(&open, 1., light).unwrap());
            }
            mount.push(start.elapsed().as_micros());
            if let Some(i) = group {
                let at = open.layout.buttons[i].at;
                assert!(open.update(at, false, 1.));
                for k in 0..7 {
                    let now = 1. + k as f32 / 60.;
                    assert!(open.update(at, false, now));
                    let step = Instant::now();
                    unsafe {
                        cache.update(&open, now, light).unwrap();
                    }
                    preparation.push(step.elapsed().as_micros());
                }
                assert!(open.update(at, false, 1.2));
                let start = Instant::now();
                unsafe {
                    assert!(cache.update(&open, 2., light).unwrap());
                }
                expand.push(start.elapsed().as_micros());
                let target = open.layout.buttons.last().unwrap().at;
                if matches!(label, "home" | "sport" | "bottom") {
                    let p = target.shift(scale(17, dpi), -scale(16, dpi));
                    assert!(open.update(p, false, 2.1));
                    let start = Instant::now();
                    unsafe {
                        assert!(cache.update(&open, 2.2, light).unwrap());
                    }
                    hover.push(start.elapsed().as_micros());
                }
            }
            unsafe {
                assert!(!cache.update(&open, 3., light).unwrap());
            }
            let frame = cache.frame.as_ref().unwrap();
            let (w, h) = (frame.size.cx as u32, frame.size.cy as u32);
            let bgra =
                unsafe { std::slice::from_raw_parts(frame.surface.bits, (w * h * 4) as usize) };
            assert!(bgra
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[..3].iter().all(|v| *v <= p[3])));
            if let Some(dir) = &folder {
                let x = a.center.x - frame.pos.x - side as i32 / 2;
                let y = a.center.y - frame.pos.y - side as i32 / 2;
                let mut image = tiny_skia::Pixmap::new(w, h).unwrap();
                image.draw_pixmap(
                    x,
                    y,
                    tiny_skia::PixmapRef::from_bytes(&pet.pixels, side, side).unwrap(),
                    &Default::default(),
                    Default::default(),
                    None,
                );
                image.draw_pixmap(
                    0,
                    0,
                    tiny_skia::PixmapRef::from_bytes(bgra, w, h).unwrap(),
                    &Default::default(),
                    Default::default(),
                    None,
                );
                save(
                    dir.join(format!("menu-{dpi}-{label}.png")),
                    image.take(),
                    w,
                    h,
                );
            }
        }
        mount.sort();
        expand.sort();
        hover.sort();
        preparation.sort();
        eprintln!(
            "dpi {dpi} preparation P95 {} us",
            preparation[preparation.len() * 95 / 100]
        );
        eprintln!(
            "dpi {dpi} icons {} us expand {} us hover {} us",
            mount[mount.len() / 2],
            expand[expand.len() / 2],
            hover[hover.len() / 2]
        );
    }
}

/// Drive real layered windows and normal command dispatch without moving the user's pointer.
#[test]
#[ignore = "interactive Windows desktop with a local test configuration"]
fn menu_window_interaction() {
    use crate::commands::ACTION;
    use crate::pet::Pet;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::HiDpi::*;
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let owner = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            crate::wide("STATIC").as_ptr(),
            crate::wide("菜单测试").as_ptr(),
            WS_POPUP,
            0,
            0,
            50,
            20,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        );
        assert!(!owner.is_null());
        ShowWindow(owner, SW_SHOWNOACTIVATE);
        let d = GetDpiForWindow(owner).max(96);
        let mut pet = Pet::new(owner).unwrap();
        let work = crate::pet::monitor_work(windows_sys::Win32::Graphics::Gdi::MonitorFromWindow(
            owner,
            windows_sys::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST,
        ));
        let half = scale(72, d) / 2;
        let dst = POINT {
            x: (work.left + work.right) / 2 - half,
            y: (work.top + work.bottom) / 2 - half,
        };
        let current = Dot::from(dst).shift(half, half);
        let pt = |p: Dot| POINT { x: p.x, y: p.y };
        pet.set_free(true);
        pet.set_free_position(Some(dst));
        pet.passage = crate::pet::passage::Passage::new(true);
        for _ in 0..120 {
            pet.tick_with_cursor(Some(pt(current)));
            if IsWindowVisible(pet.hwnd) != 0
                && pet.shown.is_some_and(|s| !s.tucked && !s.crossing())
                && pet.surface.side == scale(72, d)
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        let mut bounds = RECT::default();
        assert_ne!(GetWindowRect(pet.hwnd, &mut bounds), 0);
        assert_eq!((bounds.left, bounds.top), (dst.x, dst.y));
        let alpha = *pet
            .surface
            .bits
            .add(((half * pet.surface.side + half) * 4 + 3) as usize);
        assert!(alpha > 200);
        // 隔离桌面或锁屏时，系统命中的是更上层的窗口。
        // 只给当前测试实例注入已核对过的角色像素，命令仍须走真正的窗口过程。
        let visible = WindowFromPoint(pt(current)) == pet.hwnd;
        eprintln!("system hit test available {visible}, sprite alpha {alpha}");
        let check = |hwnd: HWND, p: Dot, inside: bool| {
            let l = (p.x as u16 as isize) | ((p.y as u16 as isize) << 16);
            assert_eq!(
                SendMessageW(hwnd, WM_NCHITTEST, 0, l),
                if inside {
                    HTCLIENT as isize
                } else {
                    HTTRANSPARENT as isize
                }
            );
            if visible {
                assert_eq!(WindowFromPoint(pt(p)) == hwnd, inside)
            }
        };
        // 测试使用注入的鼠标位置和按键状态，避免实际按键打断虚拟的悬停时间线。
        let down = std::cell::Cell::new(0u16);
        let update = |pet: &mut Pet, p, t| {
            let actor = pet.hwnd;
            pet.update_scene_menu(
                Some(pt(p)),
                dst,
                t,
                d,
                |s| {
                    if !visible && p == current {
                        actor
                    } else {
                        WindowFromPoint(s)
                    }
                },
                |key| key == down.get(),
            )
        };
        let away = current.shift(scale(400, d), 0);
        let message = |msg: &mut MSG| PeekMessageW(msg, owner, ACTION, ACTION, PM_REMOVE) != 0;
        for button in [VK_LBUTTON, VK_RBUTTON] {
            down.set(button);
            update(&mut pet, away, 0.);
            update(&mut pet, current, 0.2);
            update(&mut pet, current, 0.5);
            assert!(pet.scene_menu.popup.is_none());
        }
        down.set(0);
        let mut msg = MSG::default();
        let click = |hwnd, x: Dot, y: Dot| {
            let mut bounds = RECT::default();
            assert_ne!(GetWindowRect(hwnd, &mut bounds), 0);
            let lp = |p: Dot| {
                ((p.x - bounds.left) as u16 as isize) | (((p.y - bounds.top) as u16 as isize) << 16)
            };
            SendMessageW(hwnd, WM_LBUTTONDOWN, 1, lp(x));
            SendMessageW(hwnd, WM_LBUTTONUP, 0, lp(y));
        };
        for round in 0..5 {
            let now = 5. * round as f32;
            update(&mut pet, away, now);
            update(&mut pet, current, now + 0.01);
            update(&mut pet, current, now + 0.09);
            assert!(pet.scene_menu.popup.is_none(), "opened during a quick pass");
            update(&mut pet, current, now + 0.22);
            update(&mut pet, current, now + 0.42);
            let hwnd = pet
                .scene_menu
                .popup
                .as_ref()
                .unwrap_or_else(|| {
                    panic!(
                        "hover round {round}, visible={visible}, actor={}",
                        WindowFromPoint(pt(current)) == pet.hwnd
                    )
                })
                .hwnd;
            assert_ne!(
                GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE,
                0
            );
            assert_ne!(IsWindowVisible(hwnd), 0);
            check(hwnd, current, false);
            let menu = pet.scene_menu.open.as_ref().unwrap();
            let group = menu.layout.buttons[if round < 2 { 3 } else { 4 }].at;
            let target = if round == 4 {
                assert_eq!(menu.layout.buttons[GROUPS.len() + 1].item, Item::Follow);
                menu.layout.buttons[GROUPS.len() + 1].at
            } else {
                check(hwnd, group, true);
                update(&mut pet, group, now + 0.6);
                update(&mut pet, group, now + 0.72);
                update(&mut pet, group, now + 0.93);
                let b = *pet
                    .scene_menu
                    .open
                    .as_ref()
                    .unwrap()
                    .layout
                    .buttons
                    .last()
                    .unwrap();
                assert_eq!(b.item.key(), if round < 2 { "cycle" } else { "wipe" });
                if round % 2 == 0 {
                    b.at
                } else {
                    b.at.shift(scale(17, d), -scale(16, d))
                }
            };
            update(&mut pet, target, now + 1.1);
            check(hwnd, target, true);
            click(hwnd, target, current);
            assert!(!message(&mut msg), "release outside must cancel");
            click(hwnd, target, target);
            assert!(message(&mut msg));
            let expect = if round == 4 {
                PET_FOLLOW
            } else {
                choices()
                    .iter()
                    .position(|v| v.key == ["cycleA", "cycleB", "wipe", "sob"][round])
                    .unwrap()
                    + PET_CLIP_FIRST
            };
            assert_eq!(msg.wParam, expect);
            pet.command(msg.wParam);
            assert_eq!(IsWindow(hwnd), 0);
            assert!(pet.scene_menu.popup.is_none());
            if round == 4 {
                assert!(pet.choice.is_none());
            } else {
                assert_eq!(pet.choice, Some(choices()[expect - PET_CLIP_FIRST]));
            }
        }
        update(&mut pet, away, 26.);
        update(&mut pet, current, 26.1);
        update(&mut pet, current, 26.4);
        assert!(pet.scene_menu.popup.is_some());
        let chat_menu = pet.scene_menu.open.as_ref().unwrap();
        let chat = chat_menu.layout.buttons[GROUPS.len()].at;
        let menu_window = pet.scene_menu.popup.as_ref().unwrap().hwnd;
        click(menu_window, chat, chat);
        assert!(message(&mut msg));
        assert_eq!(msg.wParam, crate::commands::APP_ASSISTANT);
        pet.set_dragging(true);
        update(&mut pet, current, 27.);
        assert!(pet.scene_menu.popup.is_none());
        pet.set_dragging(false);
        pet.set_free(false);
        update(&mut pet, away, 27.1);
        update(&mut pet, current, 27.2);
        update(&mut pet, current, 17.6);
        assert!(pet.scene_menu.popup.is_none());
        drop(pet);
        DestroyWindow(owner);
    }
}

/// Isolate transient menu allocations from animations, clipboard and thumbnail loading.
#[test]
#[ignore = "measure repeated menu openings in a separate single-threaded release test"]
fn menu_memory_profile() {
    use windows_sys::Win32::System::{
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX},
        Threading::{GetCurrentProcess, GetGuiResources, GR_GDIOBJECTS, GR_USEROBJECTS},
    };
    fn snapshot() -> (usize, u32, u32) {
        let mut data = PROCESS_MEMORY_COUNTERS_EX {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
            ..Default::default()
        };
        unsafe {
            let p = GetCurrentProcess();
            assert_ne!(
                K32GetProcessMemoryInfo(
                    p,
                    (&mut data as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
                    data.cb
                ),
                0
            );
            (
                data.PrivateUsage,
                GetGuiResources(p, GR_GDIOBJECTS),
                GetGuiResources(p, GR_USEROBJECTS),
            )
        }
    }
    fn cycle(g: usize) -> usize {
        let mut canvas = render::Canvas::default();
        let mut view = Open::new(anchor(500, 400, 1000, 800, 216), Some(choices()[97]), 0.);
        let p = view.layout.buttons[g].at;
        for _ in 0..5 {
            unsafe {
                canvas
                    .prepare_group(216, g.is_multiple_of(2), true)
                    .unwrap()
            }
        }
        let mut peak = 0;
        for t in [
            0., 0.19, 0.3, 0.32, 0.34, 0.36, 0.38, 0.4, 0.42, 0.6, 0.7, 0.9,
        ] {
            if t >= 0.3 {
                let cursor = if t < 0.7 {
                    p
                } else {
                    view.layout.buttons.last().unwrap().at
                };
                assert!(view.update(cursor, false, t));
            }
            unsafe {
                canvas.update(&view, t, g.is_multiple_of(2)).unwrap();
            }
            peak = peak.max(snapshot().0);
        }
        assert_eq!(view.layout.buttons.len(), GROUPS.len() + 10);
        peak
    }
    for i in 0..GROUPS.len() {
        cycle(i);
    }
    let (start, di, ui) = snapshot();
    let mut peak = start;
    let mut rest = vec![];
    for i in 0..32 {
        peak = peak.max(cycle(i % GROUPS.len()));
        let (bytes, gdi, user) = snapshot();
        assert_eq!((gdi, user), (di, ui), "leaked GUI handles in cycle {i}");
        rest.push(bytes as f64 / 1048576.);
    }
    let end = *rest.last().unwrap();
    rest.sort_by(f64::total_cmp);
    eprintln!("32 menu cycles: after warmup {:.2}, max open {:.2}, closed median {:.2}, final {:.2} MiB, GDI {di}, USER {ui}",start as f64/1048576.,peak as f64/1048576.,rest[16],end);
}
