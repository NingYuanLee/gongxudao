//! 主岛与整机的集成测试：窗口生命周期、通知链路、主题切换与材质合成。
//! 这些测试会真正创建窗口，因此全部标记为需要人工触发或显式忽略。
use super::*;
mod cuju;
#[cfg(test)]
#[path = "../../build/system_toast_probe.rs"]
mod system_toast_probe;

#[test]
#[ignore = "opens an interactive window for desktop integration checks"]
fn isolated_desktop_window() {
    run().unwrap();
}

#[cfg(test)]
pub(super) unsafe fn capture_theme_preview(hwnd: HWND, name: &str) {
    #[link(name = "user32")]
    unsafe extern "system" {
        #[link_name = "PrintWindow"]
        fn print_window(hwnd: HWND, dc: HDC, flags: u32) -> i32;
    }
    let mut bounds = RECT::default();
    GetWindowRect(hwnd, &mut bounds);
    let (w, h) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
    let dc = CreateCompatibleDC(null_mut());
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = null_mut();
    let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    assert!(!bitmap.is_null());
    let old = SelectObject(dc, bitmap);
    RedrawWindow(
        hwnd,
        null(),
        null_mut(),
        RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW | RDW_FRAME,
    );
    DwmFlush();
    assert_ne!(print_window(hwnd, dc, 2), 0);
    GdiFlush();
    let mut pixels = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).to_vec();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }
    SelectObject(dc, old);
    DeleteObject(bitmap);
    DeleteDC(dc);
    let folder = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
        .join("Gongxudao/Themes");
    std::fs::create_dir_all(&folder).unwrap();
    let mut encoder = png::Encoder::new(
        std::fs::File::create(folder.join(format!("{name}.png"))).unwrap(),
        w as u32,
        h as u32,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&pixels)
        .unwrap();
}

#[test]
#[ignore = "sends and removes only its own real Windows toast; reads live notification counts without logging content"]
fn system_notification_live_sync() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _apartment = weather::Apartment::ui().unwrap();
        crate::config::theme::apply(settings::snapshot().theme);
        let class = wide("GongxudaoSystemNotificationTest");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        assert_ne!(RegisterClassW(&wc), 0);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.as_ptr(),
            wide("共序岛系统通知验证").as_ptr(),
            WS_POPUP,
            0,
            0,
            152,
            44,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        assert!(!hwnd.is_null());
        crate::island::dock::install(hwnd);
        let mut island = Island::new(hwnd).unwrap();
        let mut pet = pet::Pet::new(hwnd).unwrap();
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        island.system_notices.check_existing();
        let frame = |island: &mut Island, pet: &mut pet::Pet| {
            let mut message = MSG::default();
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            island.tick(pet);
            pet.tick();
            island.notification_frame(pet);
            std::thread::sleep(std::time::Duration::from_millis(16));
        };
        let start = std::time::Instant::now();
        while !island.system_notices.status.starts_with("系统通知同步中")
            && start.elapsed().as_secs() < 15
        {
            frame(&mut island, &mut pet);
        }
        assert!(
            island.system_notices.status.starts_with("系统通知同步中"),
            "{}",
            island.system_notices.status
        );
        let baseline = crate::notify::notifications::snapshot();
        assert_eq!(baseline.alert_revision, 0);
        assert_eq!(pet.mode(), crate::pet::behavior::Mode::Follow);
        println!(
            "live baseline: {} mirrored rows; silent",
            baseline.messages.len()
        );
        let probe = system_toast_probe::Probe::new().unwrap();
        probe.show().unwrap();
        let start = std::time::Instant::now();
        while !crate::notify::notifications::snapshot()
            .messages
            .iter()
            .any(|m| m.title == system_toast_probe::TITLE)
            && start.elapsed().as_secs() < 20
        {
            frame(&mut island, &mut pet);
        }
        let received = crate::notify::notifications::snapshot();
        let own = received
            .messages
            .iter()
            .find(|m| m.title == system_toast_probe::TITLE)
            .expect("real Windows test toast was not mirrored");
        let id = own.id;
        assert!(own.unread);
        assert!(received.alert_revision > baseline.alert_revision);
        assert_eq!(pet.mode(), crate::pet::behavior::Mode::Notification);
        assert_eq!(received.unread, baseline.unread + 1);
        let start = std::time::Instant::now();
        while !pet.shouting() && start.elapsed().as_secs() < 12 {
            frame(&mut island, &mut pet);
        }
        assert!(pet.shouting());
        assert_ne!(IsWindowVisible(island.bubble.hwnd), 0);
        island.toggle_notifications();
        let list = GetDlgItem(
            island.notices.as_ref().unwrap().hwnd,
            notification_window::LIST,
        );
        assert_eq!(
            SendMessageW(list, LB_GETCOUNT, 0, 0) as usize,
            received.messages.len()
        );
        assert!(crate::notify::notifications::read(id));
        let alert = crate::notify::notifications::snapshot().alert_revision;
        let start = std::time::Instant::now();
        while start.elapsed().as_millis() < 2400 {
            frame(&mut island, &mut pet);
        }
        let read = crate::notify::notifications::snapshot();
        assert!(!read.messages.iter().find(|m| m.id == id).unwrap().unread);
        assert_eq!(read.alert_revision, alert);
        assert_eq!(read.unread, baseline.unread);
        island.open_settings(Some(settings_window::Page::Notifications));
        island.tick(&mut pet);
        capture_theme_preview(island.panel_hwnd(), "message-notifications-sources");
        probe.remove().unwrap();
        let start = std::time::Instant::now();
        while crate::notify::notifications::snapshot()
            .messages
            .iter()
            .any(|m| m.id == id)
            && start.elapsed().as_secs() < 15
        {
            frame(&mut island, &mut pet);
        }
        assert!(!crate::notify::notifications::snapshot()
            .messages
            .iter()
            .any(|m| m.id == id));
        assert_eq!(
            SendMessageW(list, LB_GETCOUNT, 0, 0) as usize,
            crate::notify::notifications::snapshot().messages.len()
        );
        println!("real toast: announcement, unread, read preservation and system removal passed");
        drop(probe);
        drop(island);
        drop(pet);
        DestroyWindow(hwnd);
        crate::island::dock::uninstall();
    }
}

#[test]
#[ignore = "renders the weather card with a synthetic forecast for visual inspection"]
fn weather_card_preview() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let preferences = settings::snapshot();
        let _apartment = weather::Apartment::ui().unwrap();
        crate::config::theme::apply(crate::config::theme::Choice::Light);
        let class = wide("GongxudaoWeatherCardPreview");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(DefWindowProcW),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let owner = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("共序岛 · 预览").as_ptr(),
            WS_POPUP,
            300,
            300,
            800,
            144,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        assert!(!owner.is_null());
        let d = dpi(owner);
        let weekdays = ["今天", "周六", "周日", "周一", "周二", "周三", "周四"];
        let codes = [71, 3, 2, 0, 61, 95, 45];
        let names = ["小雪", "阴", "多云", "晴", "小雨", "雷雨", "雾"];
        let highs = [1.2, 0.5, -2.5, -2.7, -0.4, 3.1, -1.5];
        let lows = [-8.4, -7.1, -10.4, -12.5, -8.0, -8.1, -7.9];
        let rain = [30, 0, 0, 0, 60, 80, 100];
        let gusts = [4.1, 2.4, 2.2, 1.6, 12.3, 5.2, 3.4];
        let daily = (0..7)
            .map(|index| weather::Day {
                weekday: weekdays[index].into(),
                icon: crate::icons::weather_icon::from_code(codes[index], false),
                description: names[index].into(),
                high: highs[index],
                low: lows[index],
                precipitation: rain[index],
                wind: gusts[index],
            })
            .collect::<Vec<_>>();
        weather::show_for_test(weather::View {
            current: Some(weather::Current {
                description: "小雪",
                temperature: -2.5,
                feels: -5.0,
                humidity: 80.,
                wind: 3.2,
            }),
            heading: "当地天气 · 18:48更新".into(),
            compact: "小雪 -3℃".into(),
            summary: "北京市 · 小雪 -2.5℃  体感-5.0℃".into(),
            details: "湿度80%  风3.2m/s  当地今日-8～1℃".into(),
            icon: crate::icons::weather_icon::from_code(71, false),
            stale: false,
            place: Some("北京市".into()),
            coordinates: Some((39.90, 116.41)),
            daily,
        });
        let mut card = weather_window::Window::new(owner).unwrap();
        card.show();
        let mut bounds = RECT::default();
        GetWindowRect(card.hwnd, &mut bounds);
        assert_eq!(bounds.right - bounds.left, scale(340, d));
        assert_eq!(bounds.bottom - bounds.top, scale(398, d));
        capture_theme_preview(card.hwnd, "weather-card-light");
        drop(card);
        DestroyWindow(owner);
        weather::show_for_test(weather::View::default());
        crate::config::theme::apply(preferences.theme);
    }
}

#[test]
#[ignore = "renders animated weather and megaphone icons in the island, weather card and settings weather page"]
fn icon_animation_preview() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let preferences = settings::snapshot();
        let _apartment = weather::Apartment::ui().unwrap();
        crate::notify::notifications::read_all();
        let weekdays = ["今天", "周六", "周日", "周一", "周二", "周三", "周四"];
        let codes = [95, 63, 45, 71, 3, 2, 0];
        let names = ["雷雨", "细雨", "雾", "小雪", "阴", "多云", "晴"];
        let daily = (0..7)
            .map(|index| weather::Day {
                weekday: weekdays[index].into(),
                icon: crate::icons::weather_icon::from_code(codes[index], false),
                description: names[index].into(),
                high: 8.0 - index as f64,
                low: -2.0 - index as f64,
                precipitation: 20 * index as u32,
                wind: 2.0 + index as f64,
            })
            .collect::<Vec<_>>();
        weather::show_for_test(weather::View {
            current: Some(weather::Current {
                description: "雷雨",
                temperature: 18.,
                feels: 19.,
                humidity: 76.,
                wind: 4.2,
            }),
            heading: "当地天气 · 18:48更新".into(),
            compact: "雷雨 18℃".into(),
            summary: "上海市 · 雷雨 18.0℃  体感19.0℃".into(),
            details: "湿度76%  风4.2m/s  当地今日-2～8℃".into(),
            icon: crate::icons::weather_icon::from_code(95, false),
            stale: false,
            place: Some("上海市".into()),
            coordinates: Some((31.23, 121.47)),
            daily,
        });
        crate::config::theme::apply(crate::config::theme::Choice::Dark);
        let class = wide("GongxudaoIconAnimationPreview");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        assert_ne!(RegisterClassW(&wc), 0);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.as_ptr(),
            wide("共序岛 · 图标预览").as_ptr(),
            WS_POPUP,
            40,
            40,
            800,
            144,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        assert!(!hwnd.is_null());
        crate::island::dock::install(hwnd);
        let mut island = Island::new(hwnd).unwrap();
        let mut pet = pet::Pet::new(hwnd).unwrap();
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        if IsWindowVisible(hwnd) == 0 {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        island.layout();
        pet.tick();
        let pump = || {
            for _ in 0..6 {
                let mut message = MSG::default();
                while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
                UpdateWindow(hwnd);
                DwmFlush();
                std::thread::sleep(std::time::Duration::from_millis(16));
            }
        };
        pump();
        capture_theme_preview(hwnd, "icons-island-dark-storm-idle");
        for index in 0..3 {
            let _ = crate::notify::notifications::submit(crate::notify::notifications::Request {
                source: "预览来源".into(),
                title: format!("预览消息 {index}"),
                body: "仅用于检查动画喇叭与未读文字。".into(),
                key: None,
            });
        }
        island.notices_changed();
        island.layout();
        pump();
        capture_theme_preview(hwnd, "icons-island-dark-storm-unread");
        island.toggle_weather();
        pump();
        if let Some(card) = island.weather_card.as_ref() {
            UpdateWindow(card.hwnd);
            capture_theme_preview(card.hwnd, "icons-weather-card-dark");
        }
        island.open_settings(Some(settings_window::Page::Weather));
        pump();
        let panel = island.panel_hwnd();
        UpdateWindow(panel);
        capture_theme_preview(panel, "icons-settings-weather-dark");
        crate::config::theme::apply(crate::config::theme::Choice::Light);
        island.repaint_theme(&mut pet);
        if let Some(card) = island.weather_card.as_mut() {
            card.theme();
        }
        pump();
        if let Some(card) = island.weather_card.as_ref() {
            UpdateWindow(card.hwnd);
            capture_theme_preview(card.hwnd, "icons-weather-card-light");
        }
        UpdateWindow(panel);
        capture_theme_preview(panel, "icons-settings-weather-light");
        capture_theme_preview(hwnd, "icons-island-light-storm-unread");
        crate::notify::notifications::read_all();
        weather::show_for_test(weather::View {
            heading: "当地天气 · 22:10更新".into(),
            compact: "晴 6℃".into(),
            summary: "夜间晴 6.0℃".into(),
            icon: crate::icons::weather_icon::from_code(0, true),
            ..Default::default()
        });
        island.notices_changed();
        island.layout();
        pump();
        crate::config::theme::apply(crate::config::theme::Choice::Dark);
        island.repaint_theme(&mut pet);
        pump();
        capture_theme_preview(hwnd, "icons-island-dark-clear-night-idle");
        island.close_cards();
        if let Some(panel) = island.panel.as_ref() {
            panel.hide();
        }
        ShowWindow(hwnd, SW_HIDE);
        drop(island);
        drop(pet);
        DestroyWindow(hwnd);
        crate::notify::notifications::read_all();
        weather::show_for_test(weather::View::default());
        crate::config::theme::apply(preferences.theme);
    }
}

#[test]
#[ignore = "creates native settings/tray windows; requires an Explorer notification area"]
fn settings_tray_lifecycle() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let preferences = settings::snapshot();
        let _apartment = weather::Apartment::ui().unwrap();
        crate::config::theme::apply(preferences.theme);
        let class = wide("GongxudaoTrayLifecycleTest");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        assert_ne!(RegisterClassW(&wc), 0);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.as_ptr(),
            wide("共序岛托盘验证").as_ptr(),
            WS_POPUP,
            0,
            0,
            152,
            44,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        assert!(!hwnd.is_null());
        crate::island::dock::install(hwnd);
        let mut island = Island::new(hwnd).unwrap();
        let mut pet = pet::Pet::new(hwnd).unwrap();
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        if IsWindowVisible(hwnd) == 0 {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        let fringe = crate::shell::silhouette::fringe_window(hwnd);
        assert!(!fringe.is_null());
        assert_ne!(IsWindowVisible(fringe), 0);
        let p = crate::shell::silhouette::padding(dpi(hwnd));
        let middle_y = p + scale(BODY_HEIGHT, dpi(hwnd)) / 2;
        let clip = CreateRectRgn(0, 0, 0, 0);
        assert_ne!(GetWindowRgn(hwnd, clip), 0);
        assert_eq!(
            PtInRegion(clip, 0, 0),
            0,
            "transparent padding must not intercept desktop clicks"
        );
        assert_ne!(PtInRegion(clip, p + scale(200, dpi(hwnd)), middle_y), 0);
        DeleteObject(clip);
        let mut before = RECT::default();
        GetWindowRect(hwnd, &mut before);
        let content_hit = WindowFromPoint(POINT {
            x: before.left + p + scale(200, dpi(hwnd)),
            y: before.top + middle_y,
        });
        assert_ne!(
            content_hit, fringe,
            "transparent fringe interior must pass mouse input to the content"
        );
        let padding_hit = WindowFromPoint(POINT {
            x: before.right - p / 2,
            y: before.top + middle_y,
        });
        assert_ne!(
            padding_hit, fringe,
            "transparent fringe padding must pass mouse input through"
        );
        assert_ne!(padding_hit, hwnd);
        let point = |x: i32, y: i32| ((x as u16 as u32) | ((y as u16 as u32) << 16)) as isize;
        // 按实际显示宽度从主岛窗口发送按下与松开。农历两行、时分和秒均可开关。
        let card_click = |island: &mut Island, pet: &mut pet::Pet, id, px: i32, py: i32| {
            let (_, x, width) = island
                .columns(dpi(hwnd))
                .spans()
                .into_iter()
                .find(|(action, _, _)| *action == id)
                .unwrap();
            let hit = point(
                p + scale(x + width * px / 100, dpi(hwnd)),
                p + scale(py, dpi(hwnd)),
            );
            SendMessageW(hwnd, WM_LBUTTONDOWN, 1, hit);
            SendMessageW(hwnd, WM_LBUTTONUP, 0, hit);
            let mut open = MSG::default();
            assert_ne!(PeekMessageW(&mut open, hwnd, ACTION, ACTION, PM_REMOVE), 0);
            assert_eq!(open.wParam, id);
            island.action(open.wParam, pet);
        };
        assert!(island.time_card.is_none());
        for (id, px, py, visible) in [
            (OPEN_ALMANAC, 50, 8, true),
            (OPEN_ALMANAC, 50, 24, false),
            (OPEN_POMODORO, 30, 15, true),
            (OPEN_POMODORO, 94, 21, false),
            (OPEN_ALMANAC, 50, 20, true),
            (OPEN_POMODORO, 40, 13, true),
            (OPEN_POMODORO, 40, 13, false),
        ] {
            card_click(&mut island, &mut pet, id, px, py);
            let cards = island.time_card.as_ref().unwrap();
            assert_eq!(cards.visible(), visible);
            assert_eq!(cards.visible_for(id), visible);
        }
        SendMessageW(
            hwnd,
            WM_LBUTTONDOWN,
            1,
            point(p + scale(100, dpi(hwnd)), p + scale(24, dpi(hwnd))),
        );
        let delta = scale(20, dpi(hwnd));
        SendMessageW(
            hwnd,
            WM_MOUSEMOVE,
            1,
            point(p + scale(100, dpi(hwnd)) + delta, p + scale(24, dpi(hwnd))),
        );
        assert_eq!(crate::island::dock::shape_edge(), None);
        island.layout();
        pet.tick();
        let mut moved = RECT::default();
        GetWindowRect(hwnd, &mut moved);
        assert_eq!(
            (moved.left, moved.top),
            (before.left + delta, before.top),
            "switching to four rounded corners must not move the content"
        );
        SendMessageW(hwnd, WM_CANCELMODE, 0, 0);
        let mut accidental = MSG::default();
        assert_eq!(
            PeekMessageW(&mut accidental, hwnd, ACTION, ACTION, PM_REMOVE),
            0
        );
        assert!(!island.time_card.as_ref().unwrap().visible());
        island.layout();
        pet.tick();
        GetWindowRect(hwnd, &mut moved);
        assert_eq!((moved.left, moved.top), (before.left, before.top));
        ShowWindow(hwnd, SW_HIDE);
        assert_eq!(
            IsWindowVisible(fringe),
            0,
            "screenshot hiding must include the antialias fringe"
        );
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        assert_ne!(IsWindowVisible(fringe), 0);
        let mut tray = crate::shell::tray::Tray::new(hwnd).unwrap();
        assert!(tray.registered(), "Explorer did not register the tray icon");
        crate::shell::tray::tests::check_menu();
        island.action(APP_SETTINGS, &mut pet);
        let panel = island.panel_hwnd();
        assert_ne!(IsWindowVisible(panel), 0);
        assert_eq!(IsIconic(panel), 0);
        assert_ne!(
            GetWindowLongPtrW(panel, GWL_EXSTYLE) as u32 & WS_EX_APPWINDOW,
            0
        );
        assert_eq!(SendMessageW(island.child(THEME), CB_GETCOUNT, 0, 0), 3);
        island.open_settings(Some(settings_window::Page::Animation));
        island.sync_mode(&pet);
        let wind = island.child(CUJU_WIND);
        assert_ne!(IsWindowVisible(wind), 0);
        assert_eq!(window_text(wind), preferences.cuju_wind.to_string());
        assert_ne!(IsWindowVisible(island.child(CUJU_MODE)), 0);
        island.action(CUJU_SCORES, &mut pet);
        assert_eq!(settings_window::page(panel), settings_window::Page::Cuju);
        island.open_settings(Some(settings_window::Page::Animation));
        assert_ne!(IsWindowVisible(island.child(NOTIFICATION_MODE)), 0);
        assert_eq!(pet.mode(), crate::pet::behavior::Mode::Follow);
        assert_ne!(IsWindowEnabled(island.child(FOLLOW_MODE)), 0);
        assert_eq!(
            GetWindowLongPtrW(island.child(FOLLOW_MODE), GWLP_USERDATA),
            1
        );
        let unread_before = crate::notify::notifications::snapshot().unread;
        island.action(PET_CALL, &mut pet);
        assert!(pet.announcing());
        assert_eq!(
            crate::notify::notifications::snapshot().unread,
            unread_before
        );
        assert_eq!(pet.mode(), crate::pet::behavior::Mode::Notification);
        assert_eq!(
            window_text(island.child(MODE_STATUS)),
            "当前模式：消息通知 · 举喇叭喊话"
        );
        assert_eq!(
            GetWindowLongPtrW(island.child(NOTIFICATION_MODE), GWLP_USERDATA),
            1
        );
        assert_eq!(
            GetWindowLongPtrW(island.child(FOLLOW_MODE), GWLP_USERDATA),
            0
        );
        assert_ne!(IsWindowEnabled(island.child(FOLLOW_MODE)), 0);
        pet.tick();
        assert_eq!(pet.mode(), crate::pet::behavior::Mode::Notification);
        capture_theme_preview(panel, "behavior-notification");
        SendMessageW(panel, WM_CLOSE, 0, 0);
        island.action(APP_SETTINGS, &mut pet);
        assert_eq!(
            pet.mode(),
            crate::pet::behavior::Mode::Notification,
            "closing settings must not silently change the behavior mode"
        );
        island.action(PET_FOLLOW, &mut pet);
        assert!(
            pet.announcing(),
            "an active announcement cannot be interrupted"
        );
        assert_eq!(IsWindowEnabled(island.child(NOTIFICATION_MODE)), 0);
        assert_eq!(IsWindowEnabled(island.child(PET_ACTIONS)), 0);
        assert_eq!(IsWindowEnabled(island.child(CUJU_MODE)), 0);
        island.action(PET_CUJU, &mut pet);
        assert!(pet.announcing());
        island.action(TEST_NOTIFICATION, &mut pet);
        island.action(TEST_NOTIFICATION, &mut pet);
        assert_eq!(
            crate::notify::notifications::snapshot().unread,
            unread_before + 2
        );
        assert_eq!(pet.mode(), crate::pet::behavior::Mode::Notification);
        let entered = std::time::Instant::now();
        while !pet.shouting() && entered.elapsed().as_secs_f32() < 12. {
            std::thread::sleep(std::time::Duration::from_millis(16));
            pet.tick();
            island.notification_frame(&mut pet);
        }
        assert!(
            pet.shouting(),
            "announcement must reach its shout after returning to the front stance"
        );
        assert_ne!(IsWindowVisible(island.bubble.hwnd), 0);
        for _ in 0..10 {
            let mut paint_message = MSG::default();
            while PeekMessageW(&mut paint_message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&paint_message);
                DispatchMessageW(&paint_message);
            }
            UpdateWindow(hwnd);
            UpdateWindow(pet.hwnd);
            UpdateWindow(island.bubble.hwnd);
            DwmFlush();
            std::thread::sleep(std::time::Duration::from_millis(16));
        }
        capture_theme_preview(island.bubble.hwnd, "announcement-bubble");
        capture_theme_preview(hwnd, "announcement-island");
        let today = settings::clock();
        let cal = calendar::for_date(today.wYear, today.wMonth, today.wDay);
        let unread = crate::notify::notifications::snapshot().unread;
        let columns = information::layout(dpi(hwnd), &cal, &weather::view(), unread);
        let badge_x = columns.unread_x + columns.unread_width / 2;
        let hit = point(p + scale(badge_x, dpi(hwnd)), p + scale(16, dpi(hwnd)));
        SendMessageW(hwnd, WM_LBUTTONDOWN, 1, hit);
        SendMessageW(hwnd, WM_LBUTTONUP, 0, hit);
        let mut open = MSG::default();
        assert_ne!(PeekMessageW(&mut open, hwnd, ACTION, ACTION, PM_REMOVE), 0);
        assert_eq!(open.wParam, OPEN_NOTIFICATIONS);
        island.action(open.wParam, &mut pet);
        let notices = island.notices.as_ref().unwrap().hwnd;
        assert_ne!(IsWindowVisible(notices), 0);
        for expected_visible in [false, true] {
            SendMessageW(hwnd, WM_LBUTTONDOWN, 1, hit);
            SendMessageW(hwnd, WM_LBUTTONUP, 0, hit);
            assert_ne!(PeekMessageW(&mut open, hwnd, ACTION, ACTION, PM_REMOVE), 0);
            assert_eq!(open.wParam, OPEN_NOTIFICATIONS);
            island.action(open.wParam, &mut pet);
            assert_eq!(IsWindowVisible(notices) != 0, expected_visible);
        }
        assert_eq!(
            IsWindowVisible(island.bubble.hwnd),
            0,
            "the bubble must not cover the opened message list"
        );
        assert_eq!(
            GetWindowLongPtrW(notices, GWL_EXSTYLE) as u32 & WS_EX_APPWINDOW,
            0
        );
        let mut notice_bounds = RECT::default();
        GetWindowRect(notices, &mut notice_bounds);
        let work = crate::island::dock::work_area(hwnd);
        assert!(
            notice_bounds.left >= work.left
                && notice_bounds.right <= work.right
                && notice_bounds.top >= work.top
                && notice_bounds.bottom <= work.bottom
        );
        capture_theme_preview(notices, "notifications-dark");
        let list = GetDlgItem(notices, notification_window::LIST);
        let height = SendMessageW(list, LB_GETITEMHEIGHT, 0, 0);
        let click = |x, y| {
            SendMessageW(list, WM_LBUTTONDOWN, 1, point(x, y));
            SendMessageW(list, WM_LBUTTONUP, 0, point(x, y));
        };
        click(scale(25, dpi(list)), scale(12, dpi(list)));
        assert!(SendMessageW(list, LB_GETITEMHEIGHT, 0, 0) > height);
        click(scale(25, dpi(list)), scale(12, dpi(list)));
        assert_eq!(SendMessageW(list, LB_GETITEMHEIGHT, 0, 0), height);
        let mut list_bounds = RECT::default();
        GetClientRect(list, &mut list_bounds);
        click(
            list_bounds.right - scale(17, dpi(list)),
            scale(12, dpi(list)),
        );
        island.notices_changed();
        assert_eq!(
            crate::notify::notifications::snapshot().unread,
            unread_before + 1
        );
        SendMessageW(notices, WM_COMMAND, notification_window::ALL as usize, 0);
        island.notices_changed();
        assert_eq!(crate::notify::notifications::snapshot().unread, 0);
        assert_eq!(
            crate::notify::notifications::snapshot().messages.len(),
            unread_before + 2
        );
        crate::config::theme::apply(crate::config::theme::Choice::Light);
        island.repaint_theme(&mut pet);
        capture_theme_preview(notices, "notifications-light");
        for index in 1..=20 {
            crate::notify::notifications::submit(crate::notify::notifications::Request {
                source: "滚动条预览".into(),
                title: format!("第 {index} 条测试消息"),
                body: "正文段落，用来检查展开内容的滚动。\n".repeat(36),
                key: None,
            })
            .unwrap();
        }
        island.notices_changed();
        // The first rows are short test messages; scroll into the long bodies.
        // A listbox clamps the top index to its last full page, so read it back.
        let count = SendMessageW(list, LB_GETCOUNT, 0, 0) as usize;
        SendMessageW(list, LB_SETTOPINDEX, count - 3, 0);
        let long_row = SendMessageW(list, LB_GETTOPINDEX, 0, 0) as usize;
        click(scale(25, dpi(list)), scale(12, dpi(list)));
        let details = GetDlgItem(list, notification_window::DETAILS);
        let mut bar = SCROLLBARINFO {
            cbSize: size_of::<SCROLLBARINFO>() as u32,
            ..Default::default()
        };
        assert_ne!(GetScrollBarInfo(list, OBJID_VSCROLL, &mut bar), 0);
        assert_eq!(bar.rgstate[0] & STATE_SYSTEM_INVISIBLE, 0);
        // The themed sibling must cover native paint, including direct USER32 drawing.
        let cover = GetPropW(list, wide(scrollbar::COVER).as_ptr());
        let mut cover_rect = RECT::default();
        assert_ne!(IsWindowVisible(cover), 0);
        assert_ne!(GetWindowRect(cover, &mut cover_rect), 0);
        assert_eq!(
            (
                cover_rect.left,
                cover_rect.top,
                cover_rect.right,
                cover_rect.bottom
            ),
            (
                bar.rcScrollBar.left,
                bar.rcScrollBar.top,
                bar.rcScrollBar.right,
                bar.rcScrollBar.bottom
            )
        );
        let mut list_rect = RECT::default();
        GetWindowRect(list, &mut list_rect);
        let dc = GetDCEx(list, null_mut(), DCX_WINDOW | DCX_CLIPSIBLINGS | DCX_CACHE);
        assert!(!dc.is_null());
        let visible = PtVisible(
            dc,
            cover_rect.left - list_rect.left + 1,
            cover_rect.top - list_rect.top + 1,
        );
        ReleaseDC(list, dc);
        assert_eq!(visible, 0, "native scrollbar pixels must be clipped");
        // The expanded card follows the body height and owns no scrollbar.
        assert_eq!(
            GetWindowLongPtrW(details, GWL_STYLE) as u32 & WS_VSCROLL,
            0,
            "the expanded body must not own a scrollbar"
        );
        // USER32 keeps item heights in a byte, so a tall card becomes consecutive
        // rows that share the message id and still follow the body height.
        let expanded_id = GetPropW(list, wide("GongxudaoExpandedNotice").as_ptr()) as isize;
        let rows = (0..SendMessageW(list, LB_GETCOUNT, 0, 0))
            .filter(|&i| SendMessageW(list, LB_GETITEMDATA, i as usize, 0) == expanded_id)
            .collect::<Vec<_>>();
        assert!(rows.len() > 1, "a long body must expand into several rows");
        assert_eq!(
            rows[0], long_row as isize,
            "the click must expand the top visible row"
        );
        let heights = rows
            .iter()
            .map(|&i| SendMessageW(list, LB_GETITEMHEIGHT, i as usize, 0))
            .collect::<Vec<_>>();
        assert!(
            heights.iter().all(|&h| (1..=255isize).contains(&h)),
            "every row must stay inside the USER32 item height ceiling: {heights:?}"
        );
        assert!(
            heights.iter().sum::<isize>() > 255,
            "the card must follow the body height instead of a fixed cap: {heights:?}"
        );
        // The details box must be tall enough for the wrapping it performs itself.
        let mut client = RECT::default();
        GetClientRect(details, &mut client);
        let lines = SendMessageW(details, EM_GETLINECOUNT, 0, 0);
        let dc = GetDC(details);
        let previous = SelectObject(dc, SendMessageW(details, WM_GETFONT, 0, 0) as HGDIOBJ);
        let mut metrics = TEXTMETRICW::default();
        GetTextMetricsW(dc, &mut metrics);
        SelectObject(dc, previous);
        ReleaseDC(details, dc);
        let needed = lines * (metrics.tmHeight + metrics.tmExternalLeading) as isize;
        assert!(
            needed <= client.bottom as isize + scale(4, dpi(list)) as isize,
            "the expanded body must fit without clipping: lines={lines} needed={needed} client={}",
            client.bottom
        );
        capture_theme_preview(notices, "notification-scrollbars-light");
        SendMessageW(list, WM_VSCROLL, SB_LINEDOWN as usize, 0);
        assert!(SendMessageW(list, LB_GETTOPINDEX, 0, 0) > 0);
        SendMessageW(list, LB_SETTOPINDEX, 0, 0);
        crate::config::theme::apply(crate::config::theme::Choice::Dark);
        island.repaint_theme(&mut pet);
        capture_theme_preview(notices, "notification-scrollbars-dark");
        SendMessageW(notices, WM_CLOSE, 0, 0);
        assert_eq!(IsWindowVisible(notices), 0);
        assert_ne!(IsWindow(hwnd), 0);
        let wait = std::time::Instant::now();
        while pet.mode() != crate::pet::behavior::Mode::Follow && wait.elapsed().as_secs_f32() < 10.
        {
            std::thread::sleep(std::time::Duration::from_millis(16));
            pet.tick();
            island.notification_frame(&mut pet);
        }
        assert_eq!(pet.mode(), crate::pet::behavior::Mode::Follow);
        assert_eq!(
            IsWindowVisible(island.bubble.hwnd),
            0,
            "completed announcements must hide the bubble"
        );
        crate::config::theme::apply(preferences.theme);
        island.repaint_theme(&mut pet);
        island.open_settings(Some(settings_window::Page::Theme));
        // The twenty test messages above widened the unread badge. Compare the same
        // content and fixed left opening across themes, including the right and bottom edges.
        let mut before_theme = RECT::default();
        assert_ne!(GetWindowRect(hwnd, &mut before_theme), 0);
        for (index, choice) in crate::config::theme::CHOICES.into_iter().enumerate() {
            crate::config::theme::apply(choice);
            island.repaint_theme(&mut pet);
            SendMessageW(island.child(THEME), CB_SETCURSEL, index, 0);
            assert!(
                crate::shell::silhouette::fringe_matches_background(hwnd),
                "theme changes must update the antialias fringe"
            );
            assert_ne!(
                GetWindowLongPtrW(pet.hwnd, GWL_EXSTYLE) as u32 & WS_EX_LAYERED,
                0,
                "pet must remain a layered window after theme repaint"
            );
            GetWindowRect(hwnd, &mut moved);
            assert_eq!(
                (moved.left, moved.top, moved.right, moved.bottom),
                (
                    before_theme.left,
                    before_theme.top,
                    before_theme.right,
                    before_theme.bottom
                ),
                "theme changes must not move or resize the island"
            );
            UpdateWindow(panel);
            capture_theme_preview(panel, &format!("settings-{}", choice.name()));
            capture_theme_preview(hwnd, &format!("island-{}", choice.name()));
            if crate::shell::material::active() {
                let mut backdrop = 0i32;
                assert_eq!(
                    windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute(
                        hwnd,
                        38,
                        (&mut backdrop as *mut i32).cast(),
                        4
                    ),
                    0
                );
                assert_eq!(
                    backdrop, 1,
                    "the rectangular system backdrop must be disabled"
                );
            }
        }
        crate::config::theme::apply(preferences.theme);
        island.repaint_theme(&mut pet);
        island.sync_settings();
        ShowWindow(panel, SW_MINIMIZE);
        assert_ne!(
            IsWindowVisible(panel),
            0,
            "minimized window must retain its taskbar entry"
        );
        assert_ne!(IsIconic(panel), 0);
        island.open_settings(None);
        assert_eq!(island.panel_hwnd(), panel);
        assert_eq!(IsIconic(panel), 0);
        SendMessageW(panel, WM_CLOSE, 0, 0);
        assert_eq!(
            IsWindowVisible(panel),
            0,
            "closed settings must hide their taskbar window"
        );
        assert_ne!(IsWindow(hwnd), 0);
        assert!(tray.registered());
        // Changing pages can post the inertia editors' EN_KILLFOCUS saves. Deliver them
        // through the usual handler before checking the next, independent tray command.
        let mut message = MSG::default();
        while PeekMessageW(&mut message, hwnd, ACTION, ACTION, PM_REMOVE) != 0 {
            assert!(matches!(message.wParam, DRAG_DAMPING | DRAG_RESTITUTION));
            island.action(message.wParam, &mut pet);
        }
        SendMessageW(
            hwnd,
            crate::shell::tray::CALLBACK,
            0,
            ((1u32 << 16) | windows_sys::Win32::UI::Shell::NIN_SELECT) as isize,
        );
        assert_ne!(
            PeekMessageW(&mut message, hwnd, ACTION, ACTION, PM_REMOVE),
            0
        );
        assert_eq!(message.wParam, APP_SETTINGS);
        island.action(message.wParam, &mut pet);
        assert_eq!(island.panel_hwnd(), panel);
        assert_ne!(IsWindowVisible(panel), 0);
        tray.recreate();
        assert!(
            tray.registered(),
            "repeated tray registration must not duplicate or lose the icon"
        );
        let id = windows_sys::Win32::UI::Shell::NOTIFYICONIDENTIFIER {
            cbSize: size_of::<windows_sys::Win32::UI::Shell::NOTIFYICONIDENTIFIER>() as u32,
            hWnd: hwnd,
            uID: 1,
            guidItem: windows_sys::core::GUID::from_u128(0x07a2c321_5de8_49ae_942b_1ae1d5dcd402),
        };
        // Simulate Explorer losing only this test icon, without restarting
        // the user's Explorer process or disturbing other notification icons.
        let lost = windows_sys::Win32::UI::Shell::NOTIFYICONDATAW {
            cbSize: size_of::<windows_sys::Win32::UI::Shell::NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            guidItem: id.guidItem,
            uFlags: windows_sys::Win32::UI::Shell::NIF_GUID,
            ..Default::default()
        };
        windows_sys::Win32::UI::Shell::Shell_NotifyIconW(
            windows_sys::Win32::UI::Shell::NIM_DELETE,
            &lost,
        );
        assert!(!tray.registered());
        SendMessageW(hwnd, crate::shell::tray::taskbar_created(), 0, 0);
        assert_ne!(
            PeekMessageW(
                &mut message,
                hwnd,
                crate::shell::tray::RECREATE,
                crate::shell::tray::RECREATE,
                PM_REMOVE
            ),
            0
        );
        tray.recreate();
        assert!(
            tray.registered(),
            "Explorer recreation must restore the icon"
        );
        island.action(EXIT, &mut pet);
        assert_eq!(IsWindow(hwnd), 0);
        assert!(island.closing.load(Ordering::Relaxed));
        drop(tray);
        drop(island.panel.take());
        crate::island::dock::uninstall();
        let mut bounds = RECT::default();
        assert_ne!(
            windows_sys::Win32::UI::Shell::Shell_NotifyIconGetRect(&id, &mut bounds),
            0,
            "fully exiting must remove the tray icon"
        );
        assert_eq!(IsWindow(panel), 0);
        assert_eq!(settings::snapshot(), preferences);
        assert_eq!(
            IsWindow(fringe),
            0,
            "fully exiting must remove the contour window"
        );
    }
}

#[test]
#[ignore = "opens a short-lived taskbar-visible material preview for visual inspection"]
fn native_material_preview() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _apartment = weather::Apartment::ui().unwrap();
        crate::config::theme::apply(settings::snapshot().theme);
        let class = wide("GongxudaoMaterialPreview");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        assert_ne!(RegisterClassW(&wc), 0);
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW | WS_EX_TOPMOST,
            class.as_ptr(),
            wide("共序岛 · 材质预览").as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            0,
            0,
            152,
            44,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        assert!(!hwnd.is_null());
        crate::island::dock::install(hwnd);
        let mut island = Island::new(hwnd).unwrap();
        let mut pet = pet::Pet::new(hwnd).unwrap();
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let mut bounds = RECT::default();
        GetWindowRect(hwnd, &mut bounds);
        let work = crate::island::dock::work_area(hwnd);
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            (work.left + work.right - bounds.right + bounds.left) / 2,
            (work.top + work.bottom - bounds.bottom + bounds.top) / 2,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE,
        );
        let started = std::time::Instant::now();
        let mut tick = std::time::Instant::now();
        while started.elapsed().as_secs() < 40 {
            let mut message = MSG::default();
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if message.message == RELAYOUT {
                    continue;
                }
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            pet.tick();
            UpdateWindow(pet.hwnd);
            if tick.elapsed().as_millis() > 500 {
                island.tick(&mut pet);
                tick = std::time::Instant::now();
            }
            std::thread::sleep(std::time::Duration::from_millis(16));
        }
        DestroyWindow(hwnd);
        crate::island::dock::uninstall();
    }
}

#[test]
#[ignore = "checks actual compositor output against a controlled native background"]
fn composed_contour_has_no_rectangular_backing() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _apartment = weather::Apartment::ui().unwrap();
        let preferences = settings::snapshot();
        crate::config::theme::apply(preferences.theme);
        unsafe extern "system" fn backdrop(
            hwnd: HWND,
            msg: u32,
            wp: WPARAM,
            lp: LPARAM,
        ) -> LRESULT {
            if msg == WM_PAINT {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                let brush = CreateSolidBrush(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as u32);
                FillRect(dc, &ps.rcPaint, brush);
                DeleteObject(brush);
                EndPaint(hwnd, &ps);
                return 0;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        let instance = GetModuleHandleW(null());
        let plate_class = wide("GongxudaoClipTestPlate");
        let island_class = wide("GongxudaoClipTestIsland");
        let plate_wc = WNDCLASSW {
            lpfnWndProc: Some(backdrop),
            hInstance: instance,
            lpszClassName: plate_class.as_ptr(),
            ..Default::default()
        };
        assert_ne!(RegisterClassW(&plate_wc), 0);
        let island_wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: island_class.as_ptr(),
            ..Default::default()
        };
        assert_ne!(RegisterClassW(&island_wc), 0);
        let plate = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            plate_class.as_ptr(),
            wide("共序岛裁切测试底板").as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        assert!(!plate.is_null());
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            island_class.as_ptr(),
            wide("共序岛裁切测试").as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            0,
            0,
            152,
            44,
            plate,
            null_mut(),
            instance,
            null(),
        );
        assert!(!hwnd.is_null());
        crate::island::dock::install(hwnd);
        let mut island = Island::new(hwnd).unwrap();
        let mut pet = pet::Pet::new(hwnd).unwrap();
        assert!(
            crate::shell::material::active(),
            "native clipped compositor did not initialize"
        );
        let mut original = RECT::default();
        GetWindowRect(hwnd, &mut original);
        let (w, h) = (
            original.right - original.left,
            original.bottom - original.top,
        );
        let work = crate::island::dock::work_area(hwnd);
        let (x, y) = (
            (work.left + work.right - w) / 2,
            (work.top + work.bottom - h) / 2,
        );
        SetWindowPos(
            plate,
            HWND_TOPMOST,
            x - 40,
            y - 40,
            w + 80,
            h + 80,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        for choice in [
            crate::config::theme::Choice::Light,
            crate::config::theme::Choice::Dark,
        ] {
            crate::config::theme::apply(choice);
            island.repaint_theme(&mut pet);
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let d = dpi(hwnd);
            let p = crate::shell::silhouette::padding(d);
            for edge in [
                None,
                Some(crate::config::dock::Edge::Top),
                Some(crate::config::dock::Edge::Bottom),
                Some(crate::config::dock::Edge::Left),
                Some(crate::config::dock::Edge::Right),
            ] {
                crate::shell::silhouette::configure(hwnd, w - 2 * p, h - 2 * p, d, edge).unwrap();
                let mask = crate::shell::silhouette::mask(w - 2 * p, h - 2 * p, d, edge);
                let mut body_colors = Vec::new();
                for color in [rgb(0, 0, 0), rgb(255, 255, 255)] {
                    SetWindowLongPtrW(plate, GWLP_USERDATA, color as isize);
                    InvalidateRect(plate, null(), 0);
                    UpdateWindow(plate);
                    RedrawWindow(
                        hwnd,
                        null(),
                        null_mut(),
                        RDW_INVALIDATE | RDW_UPDATENOW | RDW_ALLCHILDREN,
                    );
                    pet.tick();
                    UpdateWindow(pet.hwnd);
                    for _ in 0..36 {
                        let mut message = MSG::default();
                        while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                            TranslateMessage(&message);
                            DispatchMessageW(&message);
                        }
                        DwmFlush();
                        std::thread::sleep(std::time::Duration::from_millis(12));
                    }
                    let screen = GetDC(null_mut());
                    let dc = CreateCompatibleDC(screen);
                    let info = BITMAPINFO {
                        bmiHeader: BITMAPINFOHEADER {
                            biSize: size_of::<BITMAPINFOHEADER>() as u32,
                            biWidth: w,
                            biHeight: -h,
                            biPlanes: 1,
                            biBitCount: 32,
                            ..Default::default()
                        },
                        ..Default::default()
                    };
                    let mut bits = null_mut();
                    let bitmap =
                        CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
                    assert!(!bitmap.is_null());
                    let old = SelectObject(dc, bitmap);
                    assert_ne!(
                        BitBlt(dc, 0, 0, w, h, screen, x, y, SRCCOPY | CAPTUREBLT),
                        0
                    );
                    GdiFlush();
                    let raw = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
                    let at = |xx: i32, yy: i32| {
                        let i = (yy * w + xx) as usize * 4;
                        [raw[i + 2], raw[i + 1], raw[i]]
                    };
                    let expected = crate::config::theme::channels(color);
                    for yy in (0..h).step_by((h / 18).max(1) as usize) {
                        for xx in (0..w).step_by((w / 72).max(1) as usize) {
                            if mask.alpha[(yy * w + xx) as usize] != 0 {
                                continue;
                            }
                            let observed = at(xx, yy);
                            assert!(observed.iter().zip(expected).all(|(&a,b)|a.abs_diff(b)<=14),"rectangular fill outside contour in {} {edge:?}: ({xx},{yy})={observed:?}, expected={expected:?}",choice.name());
                        }
                    }
                    let now = settings::clock();
                    let today_calendar = calendar::for_date(now.wYear, now.wMonth, now.wDay);
                    let unread = crate::notify::notifications::snapshot().unread;
                    let columns = information::layout(d, &today_calendar, &weather::view(), unread);
                    let sample_x = columns.weather_x - super::information::BOARD_GAP / 2;
                    let body = at(p + scale(sample_x, d), p + scale(super::BODY_HEIGHT / 2, d));
                    let tint = crate::config::theme::channels(crate::config::theme::bg());
                    assert!(
                        body.iter().zip(tint).all(|(&a, b)| a.abs_diff(b) < 30),
                        "body must remain visible with its theme tint: {body:?} vs {tint:?}"
                    );
                    body_colors.push(body);
                    SelectObject(dc, old);
                    DeleteObject(bitmap);
                    DeleteDC(dc);
                    ReleaseDC(null_mut(), screen);
                }
                eprintln!(
                    "{} {edge:?} body over black/white: {body_colors:?}",
                    choice.name()
                );
                assert_ne!(
                    body_colors[0], body_colors[1],
                    "the slight native transparency must remain visible"
                );
                assert!(
                    body_colors[0]
                        .iter()
                        .zip(body_colors[1])
                        .all(|(&a, b)| a.abs_diff(b) <= 30),
                    "transparency must stay subtle"
                );
            }
        }
        DestroyWindow(hwnd);
        DestroyWindow(plate);
        crate::island::dock::uninstall();
        crate::config::theme::apply(preferences.theme);
        assert_eq!(settings::snapshot(), preferences);
    }
}
