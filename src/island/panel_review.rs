//! 独立运行 Windows 面板的实装测试。仅用内存中的合成消息与剪贴板。
use super::*;
mod edges;
mod showcase;
use crate::config::theme::{self, Choice};
use crate::notify::notifications as notes;
use std::time::Instant;
use windows_sys::Win32::System::{
    ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX},
    Threading::{GetCurrentProcess, GetGuiResources, GR_GDIOBJECTS, GR_USEROBJECTS},
};

pub(super) unsafe fn cloak(hwnd: HWND) {
    // 隔离测试时不在用户桌面上显示面板，也不抢走键盘焦点。
    let flag = 1i32;
    windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
        hwnd,
        13,
        (&flag as *const i32).cast(),
        4,
    );
    SetWindowLongW(
        hwnd,
        GWL_EXSTYLE,
        ((GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)
            & !WS_EX_APPWINDOW) as i32,
    );
}

fn memory(label: &str) {
    let mut m = PROCESS_MEMORY_COUNTERS_EX {
        cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    unsafe {
        GdiFlush();
        let p = GetCurrentProcess();
        assert_ne!(
            K32GetProcessMemoryInfo(p, (&mut m as *mut PROCESS_MEMORY_COUNTERS_EX).cast(), m.cb),
            0
        );
        eprintln!(
            "memory {label} private {:.2} peak {:.2} gdi {} user {}",
            m.PrivateUsage as f64 / 1048576.,
            m.PeakPagefileUsage as f64 / 1048576.,
            GetGuiResources(p, GR_GDIOBJECTS),
            GetGuiResources(p, GR_USEROBJECTS)
        );
    }
}
fn measure(label: &str, n: usize, mut task: impl FnMut(usize)) {
    let mut values = Vec::new();
    for i in 0..n {
        let start = Instant::now();
        task(i);
        unsafe {
            GdiFlush();
        }
        values.push(start.elapsed().as_micros());
    }
    let cold = values[0];
    values.sort_unstable();
    eprintln!(
        "sample {label} first {cold} median {} p95 {} max {} us",
        values[n / 2],
        values[n * 95 / 100],
        values[n - 1]
    );
}
unsafe fn repaint(h: HWND) {
    RedrawWindow(
        h,
        null(),
        null_mut(),
        RDW_INVALIDATE | RDW_UPDATENOW | RDW_ALLCHILDREN,
    );
}
unsafe fn select(h: HWND, id: usize) {
    SendMessageW(h, WM_COMMAND, id, 0);
    UpdateWindow(h);
}
/// 从测试窗口自己的客户区读取已实际绘出的像素，再强制重画，逐像素核查整行滚动复用。
unsafe fn list_pixels(list: HWND) -> Vec<u32> {
    let mut r = RECT::default();
    GetClientRect(list, &mut r);
    let (w, h) = (r.right, r.bottom);
    let mut bits = null_mut();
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
    let src = GetDC(list);
    let dc = CreateCompatibleDC(src);
    let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    assert!(!bmp.is_null());
    let old = SelectObject(dc, bmp);
    assert_ne!(BitBlt(dc, 0, 0, w, h, src, 0, 0, SRCCOPY), 0);
    GdiFlush();
    let data = std::slice::from_raw_parts(bits as *const u32, (w * h) as usize)
        .iter()
        .map(|p| p & 0xffffff)
        .collect();
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    ReleaseDC(list, src);
    data
}
unsafe fn check_scroll_pixels(list: HWND, label: &str) {
    repaint(list);
    let initial = list_pixels(list);
    assert!(
        initial.iter().any(|p| *p != initial[0]),
        "{label}: test surface has no pixels"
    );
    for top in [1, 3, 2, 0, 9, 11, 10, 6, 1, 0] {
        SendMessageW(list, LB_SETTOPINDEX, top, 0);
        UpdateWindow(list);
        let after = list_pixels(list);
        repaint(list);
        let clean = list_pixels(list);
        let delta = after.iter().zip(&clean).filter(|(a, b)| a != b).count();
        assert_eq!(delta, 0, "{label}, top={top}: stale pixels after scrolling");
        if top == 1 {
            assert!(
                clean != initial,
                "scroll did not change content for {label}"
            );
        }
    }
    eprintln!("{label}: 10 scrolls pixel-identical to full paints");
}

unsafe fn scroll(list: HWND, label: &str) {
    SendMessageW(list, LB_SETTOPINDEX, 0, 0);
    measure(label, 32, |i| {
        let top = if label == "image_scroll" {
            (i % 8).abs_diff(4)
        } else {
            (i % 32).abs_diff(15)
        };
        SendMessageW(list, LB_SETTOPINDEX, top, 0);
        UpdateWindow(list);
        assert_eq!(SendMessageW(list, LB_GETTOPINDEX, 0, 0) as usize, top);
    });
    SendMessageW(list, LB_SETTOPINDEX, 0, 0);
    if std::env::var_os("GONGXUDAO_PANEL_PIXELS").is_some() {
        check_scroll_pixels(list, label);
    }
    if std::env::var_os("GONGXUDAO_PANEL_NAV").is_some() {
        for (suffix, msg, down, up) in [
            ("line", WM_VSCROLL, SB_LINEDOWN as usize, SB_LINEUP as usize),
            (
                "wheel",
                WM_MOUSEWHEEL,
                ((-120i16 as u16) as usize) << 16,
                120 << 16,
            ),
            ("page", WM_KEYDOWN, VK_NEXT as usize, VK_PRIOR as usize),
        ] {
            let top = || SendMessageW(list, LB_GETTOPINDEX, 0, 0);
            let mut moved = false;
            measure(&format!("{label}_{suffix}"), 14, |i| {
                SendMessageW(list, msg, if i % 6 < 3 { down } else { up }, 0);
                UpdateWindow(list);
                moved |= top() > 0;
            });
            assert!(moved, "{label}: {suffix} did not scroll");
            SendMessageW(list, LB_SETCURSEL, 0, 0);
            SendMessageW(list, LB_SETTOPINDEX, 0, 0);
        }
    }
}
unsafe fn photo(h: HWND, label: &str) {
    if std::env::var_os("GONGXUDAO_PANEL_ART").is_some() {
        tests::capture_theme_preview(h, label);
    }
}
fn test_content() {
    use crate::icons::weather_icon::from_code;
    let forecast = ["今天", "周一", "周二", "周三", "周四", "周五", "周六"]
        .iter()
        .enumerate()
        .map(|(i, &weekday)| weather::Day {
            weekday: weekday.to_string(),
            icon: from_code([2, 0, 61, 95, 45, 3, 71][i], false),
            description: ["多云", "晴", "小雨", "雷雨", "雾", "阴", "小雪"][i].into(),
            high: [19., 23., 14., 10., 13., 11., -1.][i],
            low: [9., 11., 6., 4., 6., 2., -10.][i],
            precipitation: [10, 0, 70, 90, 20, 0, 100][i],
            wind: [2.6, 3.3, 11.2, 6.7, 3.1, 5.0, 9.8][i],
        })
        .collect();
    weather::show_for_test(weather::View {
        current: Some(weather::Current {
            description: "多云",
            temperature: 16.,
            feels: 15.5,
            humidity: 66.,
            wind: 2.6,
        }),
        heading: "当地天气 · 18:48更新".into(),
        compact: "多云 16℃".into(),
        summary: "杭州市 · 多云 16.0℃  体感15.5℃".into(),
        details: "湿度66%  风2.6m/s  当地今日9～19℃".into(),
        icon: from_code(2, false),
        stale: false,
        place: Some("杭州市".into()),
        coordinates: Some((30.27, 120.15)),
        daily: forecast,
    });
    crate::services::clipboard::panel_fixture();
    for i in 0..100 {
        let (src, title, body) = [
            (
                "日历",
                "项目周会还有 15 分钟开始",
                "10:30–11:00  三楼会议室\n带上本周进展和需要大家确认的设计稿。",
            ),
            (
                "文件",
                "已将 8 张图片同步到相册",
                "所有文件已经上传，可以在其他设备查看。",
            ),
            (
                "共序岛",
                "序仔给你带来一条提醒",
                "起来活动一下，记得喝一杯水。",
            ),
            (
                "待办",
                "明天交付插画成稿",
                "请确认海报尺寸、纸张及装订要求。",
            ),
            (
                "日历",
                "周末去西湖写生",
                "明早 8:30 在北门集合。\n随身带上画本和水彩笔，午后可能有小雨。",
            ),
        ][i % 5];
        let id = notes::submit(notes::Request {
            source: src.into(),
            title: title.into(),
            body: body.repeat(if i < 90 { 32 } else { 1 }),
            key: None,
        })
        .unwrap()
        .unwrap();
        if i % 3 == 1 {
            notes::read(id);
        }
    }
}

#[test]
#[ignore = "run alone on Windows for synthetic panel benchmarks and optional previews"]
fn native_panel_review() {
    let scratch = tempfile::tempdir().unwrap();
    if std::env::var_os("GONGXUDAO_PANEL_ART").is_none() {
        std::env::set_var("LOCALAPPDATA", scratch.path());
    } else {
        assert!(
            std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
                .starts_with(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target"))
        );
    }
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if std::env::var_os("GONGXUDAO_PANEL_96").is_some() {
            // 单测仅改变本线程的缩放上下文，不动 Windows 显示设置。
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE);
        }
        let owner = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            wide("STATIC").as_ptr(),
            null(),
            WS_POPUP,
            100,
            100,
            960,
            128,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!owner.is_null());
        let _apartment = weather::Apartment::ui().unwrap();
        test_content();
        theme::apply(Choice::Dark);
        eprintln!("DPI {}", dpi(owner));
        memory("initial");
        measure("notice_snapshots", 20, |_| {
            for _ in 0..100 {
                std::hint::black_box(notes::snapshot());
            }
        });
        if std::env::var_os("GONGXUDAO_PANEL_CLOCK").is_some() {
            let start = Instant::now();
            std::hint::black_box(settings::clock());
            eprintln!("first island clock {} us", start.elapsed().as_micros());
        }
        let start = Instant::now();
        let mut settings = settings_window::Window::new(owner).unwrap();
        let root = settings.hwnd;
        cloak(root);
        let current = settings::snapshot();
        for (n, i) in [
            (SPEED, 2),
            (DRAG_STRENGTH, 3),
            (
                TIME_ZONE,
                settings::time_zones()
                    .iter()
                    .position(|z| z.key == current.time_zone)
                    .unwrap_or(0),
            ),
            (THEME, 1),
        ] {
            SendMessageW(GetDlgItem(root, n as i32), CB_SETCURSEL, i, 0);
        }
        let clipboard_label = clipboard_status();
        for (i, v) in [
            (BT_STATUS, "已连接 2 台设备"),
            (CLIPBOARD_STATUS, clipboard_label.as_str()),
            (WEATHER_REFRESH, "刷新天气"),
        ] {
            SetWindowTextW(GetDlgItem(root, i as i32), wide(v).as_ptr());
        }
        for (name, kind, level) in [
            ("蓝牙耳机", bluetooth::DeviceKind::Headphones, Some(80)),
            ("无线鼠标", bluetooth::DeviceKind::Mouse, Some(65)),
        ] {
            let device = bluetooth::Device {
                key: name.into(),
                name: name.into(),
                connected: Some(true),
                kind,
                level,
            };
            settings_window::add_device(GetDlgItem(root, BT_LIST as i32), &device, false);
        }
        ShowWindow(root, SW_SHOWNOACTIVATE);
        ShowWindow(root, SW_SHOWNOACTIVATE);
        repaint(root);
        eprintln!("settings open {} us", start.elapsed().as_micros());
        memory("settings");
        measure("settings_switch", 36, |i| {
            select(root, NAV_FIRST + (i + 1) % settings_window::PAGE_COUNT)
        });
        measure("settings_same", 20, |_| select(root, NAV_FIRST));
        if std::env::var_os("GONGXUDAO_PANEL_CLOCK").is_some() {
            measure("settings_reopen", 10, |_| {
                settings.hide();
                ShowWindow(root, SW_SHOWNOACTIVATE);
                repaint(root);
            });
        }
        settings.hide();
        memory("settings_closed");
        let mut weather = weather_window::Window::new(owner).unwrap();
        let mut inbox = notification_window::Window::new(owner).unwrap();
        let mut clip = clipboard_window::Window::new(owner).unwrap();
        for h in [weather.hwnd, inbox.hwnd, clip.hwnd] {
            cloak(h)
        }
        measure("weather_open", 12, |_| {
            weather.hide();
            weather.show();
            UpdateWindow(weather.hwnd);
        });
        measure("weather_refresh", 48, |_| {
            weather.animate();
            UpdateWindow(weather.hwnd);
        });
        measure("weather_sync", 20, |_| weather.sync());
        weather.hide();
        let list = GetDlgItem(inbox.hwnd, notification_window::LIST);
        measure("inbox_open", 12, |_| {
            inbox.hide();
            inbox.show(false);
            repaint(inbox.hwnd);
        });
        assert_eq!(SendMessageW(list, LB_GETCOUNT, 0, 0), 100);
        scroll(list, "inbox_scroll");
        measure("inbox_toggle", 20, |_| {
            SendMessageW(list, WM_KEYDOWN, VK_RETURN as usize, 0);
            UpdateWindow(inbox.hwnd);
            UpdateWindow(list);
        });
        inbox.hide();
        let items = GetDlgItem(clip.hwnd, clipboard_window::LIST);
        measure("clip_open", 12, |_| {
            clip.hide();
            clip.show();
            repaint(clip.hwnd);
        });
        assert_eq!(SendMessageW(items, LB_GETCOUNT, 0, 0), 100);
        scroll(items, "text_scroll");
        measure("clip_tab", 24, |i| {
            select(clip.hwnd, 915 - i % 2);
            UpdateWindow(items);
        });
        select(clip.hwnd, 915);
        assert_eq!(SendMessageW(items, LB_GETCOUNT, 0, 0), 8);
        scroll(items, "image_scroll");
        clip.hide();
        memory("all_closed");
        for step in 0..16 {
            inbox.show(false);
            repaint(inbox.hwnd);
            inbox.hide();
            clip.show();
            repaint(clip.hwnd);
            clip.hide();
            weather.show();
            weather.animate();
            UpdateWindow(weather.hwnd);
            weather.hide();
            ShowWindow(root, SW_SHOWNOACTIVATE);
            select(root, NAV_FIRST + step % settings_window::PAGE_COUNT);
            settings.hide();
        }
        memory("repeat_closed");
        if std::env::var_os("GONGXUDAO_PANEL_ART").is_some()
            || std::env::var_os("GONGXUDAO_PANEL_EDGES").is_some()
        {
            use crate::services::cuju;
            // 验收目录须为空。保留上次留下的任何非空数据，防止误删。
            assert_eq!(cuju::snapshot().attempts, 0, "请使用新的独立面板验收目录");
            ShowWindow(root, SW_SHOWNOACTIVATE);
            let scores = NAV_FIRST + settings_window::Page::Cuju as usize;
            select(root, scores);
            settings.refresh();
            let history = GetDlgItem(root, SCORE_LIST as i32);
            let clear = GetDlgItem(root, SCORE_CLEAR as i32);
            assert_eq!(IsWindowVisible(history), 0);
            assert_eq!(IsWindowEnabled(clear), 0);
            for (i, level) in settings::Difficulty::ALL.into_iter().enumerate() {
                let option = GetDlgItem(root, (LEVEL_FIRST + i) as i32);
                assert_ne!(IsWindowVisible(option), 0);
                SendMessageW(option, BM_CLICK, 0, 0);
                assert_eq!(settings::snapshot().cuju_difficulty, level);
                assert_eq!(GetWindowLongPtrW(option, GWLP_USERDATA), 1);
            }
            SendMessageW(GetDlgItem(root, (LEVEL_FIRST + 1) as i32), BM_CLICK, 0, 0);
            photo(root, "cuju-empty");
            cuju::kick();
            settings.refresh();
            assert_ne!(IsWindowEnabled(clear), 0);
            assert_eq!(IsWindowVisible(history), 0);
            cuju::review_samples();
            settings.refresh();
            let count = cuju::snapshot().goals.len();
            assert_eq!(SendMessageW(history, LB_GETCOUNT, 0, 0) as usize, count);
            assert_ne!(IsWindowVisible(history), 0);
            SendMessageW(history, LB_SETTOPINDEX, 7, 0);
            select(root, NAV_FIRST);
            select(root, scores);
            assert_eq!(SendMessageW(history, LB_GETTOPINDEX, 0, 0), 7);
            cuju::goal(cuju::kick(), 97, 1);
            settings.refresh();
            assert_eq!(SendMessageW(history, LB_GETTOPINDEX, 0, 0), 8);
            SendMessageW(history, LB_SETTOPINDEX, 0, 0);
            select(root, NAV_FIRST);
            settings.hide();
        }
        if std::env::var_os("GONGXUDAO_PANEL_ART").is_some() {
            if let Some(dir) = std::env::var_os("GONGXUDAO_SHOT_IMAGES") {
                crate::services::clipboard::showcase(std::path::Path::new(&dir));
            }
            for mode in [Choice::Light, Choice::Dark] {
                theme::apply(mode);
                let name = mode.name();
                SendMessageW(
                    GetDlgItem(root, THEME as i32),
                    CB_SETCURSEL,
                    usize::from(mode == Choice::Dark),
                    0,
                );
                settings_window::apply_theme(root);
                ShowWindow(root, SW_SHOWNOACTIVATE);
                for i in 0..settings_window::PAGE_COUNT {
                    select(root, NAV_FIRST + i);
                    photo(root, &format!("settings-{i}-{name}"));
                }
                settings.hide();
                weather.theme();
                weather.show();
                photo(weather.hwnd, &format!("weather-{name}"));
                weather.hide();
                inbox.theme();
                inbox.show(false);
                photo(inbox.hwnd, &format!("messages-{name}"));
                SendMessageW(list, WM_KEYDOWN, VK_RETURN as usize, 0);
                photo(inbox.hwnd, &format!("expanded-{name}"));
                SendMessageW(list, WM_KEYDOWN, VK_RETURN as usize, 0);
                inbox.hide();
                clip.theme();
                clip.show();
                for (n, what) in [(914, "text"), (915, "images")] {
                    select(clip.hwnd, n);
                    SendMessageW(items, LB_SETTOPINDEX, 0, 0);
                    photo(clip.hwnd, &format!("{what}-{name}"));
                    if n == 915 {
                        clipboard_window::review_grid(clip.hwnd, name, photo);
                    }
                }
                clip.hide();
            }
        }
        if std::env::var_os("GONGXUDAO_PANEL_EDGES").is_some() {
            edges::check(&settings, &mut clip, &mut inbox);
        }
        if std::env::var_os("GONGXUDAO_PANEL_ART").is_some()
            || std::env::var_os("GONGXUDAO_PANEL_EDGES").is_some()
        {
            ShowWindow(root, SW_SHOWNOACTIVATE);
            select(root, NAV_FIRST + settings_window::Page::Cuju as usize);
            settings.refresh();
            settings_window::check_clear(root);
            settings.hide();
        }
        drop((settings, weather, inbox, clip));
        DestroyWindow(owner);
        memory("destroyed");
    }
}

/// 在隔离、不可见的原生窗口上复用实际 WM_PAINT 入口，计入每次提交的 GDI 工作。
#[test]
#[ignore = "单独运行，仅使用合成数据测试主岛绘制"]
fn native_board_paint() {
    let scratch = tempfile::tempdir().unwrap();
    std::env::set_var("LOCALAPPDATA", scratch.path());
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if std::env::var_os("GONGXUDAO_PANEL_96").is_some() {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE);
        }
        let window = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            wide("STATIC").as_ptr(),
            null(),
            WS_POPUP,
            100,
            100,
            960,
            128,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!window.is_null());
        cloak(window);
        test_content();
        theme::apply(Choice::Dark);
        let d = dpi(window);
        let pad = crate::shell::silhouette::padding(d);
        eprintln!("DPI {d}");
        memory("first");
        for (tag, free, closed) in [
            ("board", false, false),
            ("curtain", true, false),
            ("folded", true, true),
        ] {
            let _animation = home::Motion::new(free, closed);
            let cols = information::current(d);
            SetWindowPos(
                window,
                null_mut(),
                0,
                0,
                cols.visible_width(d) + 2 * pad,
                scale(BODY_HEIGHT, d) + 2 * pad,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            let redraw = || {
                InvalidateRect(window, null(), 0);
                paint::paint(window);
            };
            redraw();
            measure(tag, 180, |_| redraw());
            memory(tag);
        }
        DestroyWindow(window);
    }
}
