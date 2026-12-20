//! 隔离面板的交互与边界条件。只处理 panel_fixture 的合成数据，不调用系统剪贴板写回。
use super::*;

pub(super) unsafe fn check(
    settings: &settings_window::Window,
    clip: &mut clipboard_window::Window,
    inbox: &mut notification_window::Window,
) {
    settings_layout(settings.hwnd);
    history(clip);
    messages(inbox);
}

unsafe fn settings_layout(hwnd: HWND) {
    let d = dpi(hwnd);
    let child = |id: usize| GetDlgItem(hwnd, id as i32);
    let mut size = RECT::default();
    GetWindowRect(hwnd, &mut size);
    SetWindowPos(
        hwnd,
        null_mut(),
        0,
        0,
        scale(760, d),
        scale(500, d),
        SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
    let mut client = RECT::default();
    GetClientRect(hwnd, &mut client);
    let bt = child(BT_LIST);
    for i in 0..18 {
        let device = bluetooth::Device {
            key: i.to_string(),
            name: format!("旅行键盘和鼠标组合超长设备名称 {i}"),
            connected: Some(true),
            kind: bluetooth::DeviceKind::Keyboard,
            level: if i % 3 == 0 { None } else { Some(i * 5) },
        };
        settings_window::add_device(bt, &device, i == 7);
    }
    let list = child(TASK_LIST);
    for _ in 0..18 {
        SendMessageW(list, LB_ADDSTRING, 0, wide("布局测试").as_ptr() as isize);
    }
    for i in 0..settings_window::PAGE_COUNT {
        select(hwnd, NAV_FIRST + i);
        repaint(hwnd);
        for id in (14..=LEVEL_LAST)
            .chain([
                RESET_HOME,
                PET_ACTIONS,
                PROVIDERS,
                PROBE,
                ADD_TASK,
                TASK_LIST,
                TASK_STATUS,
                CUJU_WIND,
            ])
            .chain(NAV_FIRST..NAV_FIRST + settings_window::PAGE_COUNT)
        {
            let c = child(id);
            if c.is_null() || IsWindowVisible(c) == 0 {
                continue;
            }
            let mut r = RECT::default();
            GetWindowRect(c, &mut r);
            MapWindowPoints(null_mut(), hwnd, (&mut r as *mut RECT).cast(), 2);
            assert!(
                r.left >= 0 && r.top >= 0 && r.right <= client.right && r.bottom <= client.bottom,
                "page {i}, id={id}: ({} {} {} {}) outside ({} {})",
                r.left,
                r.top,
                r.right,
                r.bottom,
                client.right,
                client.bottom
            );
            if matches!(id, SPEED | THEME | DRAG_STRENGTH | TIME_ZONE) {
                let h = r.bottom - r.top;
                assert!(
                    (h - scale(28, d)).abs() <= 1,
                    "combo {id} height {h} at {d}"
                );
                eprintln!(
                    "combo {id}: {h}px at dpi={d}, selection={}, list={}",
                    SendMessageW(c, CB_GETITEMHEIGHT, usize::MAX, 0),
                    SendMessageW(c, CB_GETITEMHEIGHT, 0, 0)
                );
            }
        }
        for (c, page) in [
            (bt, 5),
            (child(TASK_LIST), 6),
            (child(SCORE_LIST), settings_window::Page::Cuju as usize),
        ] {
            let cover = GetPropW(c, wide(scrollbar::COVER).as_ptr());
            assert!(!cover.is_null());
            assert_eq!(
                IsWindowVisible(cover) != 0,
                page == i,
                "scrollbar mismatch on page {i} for {page}"
            );
        }
        photo(hwnd, &format!("compact-{i}"));
    }
    SetWindowPos(
        hwnd,
        null_mut(),
        0,
        0,
        size.right - size.left,
        size.bottom - size.top,
        SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_HIDEWINDOW,
    );
    eprintln!("ten compact pages: visible controls inside client, hidden scrollbars clean");
}

unsafe fn history(clip: &mut clipboard_window::Window) {
    use crate::services::clipboard;
    let hwnd = clip.hwnd;
    let list = GetDlgItem(hwnd, clipboard_window::LIST);
    let location = || {
        (
            SendMessageW(list, LB_GETCURSEL, 0, 0),
            SendMessageW(list, LB_GETTOPINDEX, 0, 0),
        )
    };
    let position = |selected, top| {
        SendMessageW(list, LB_SETCURSEL, selected, 0);
        SendMessageW(list, LB_SETTOPINDEX, top, 0);
    };
    clip.show();
    select(hwnd, 914);
    position(49, 47);
    photo(hwnd, "text-long");
    select(hwnd, 915);
    // 翻页测试可能停在末行的第二列。重置列后明确选中第 15 张，跨页验证它的编号。
    SendMessageW(list, WM_KEYDOWN, VK_HOME as usize, 0);
    position(3, 2);
    SendMessageW(list, WM_KEYDOWN, VK_RIGHT as usize, 0);
    SendMessageW(list, WM_KEYDOWN, VK_RIGHT as usize, 0);
    select(hwnd, 914);
    assert_eq!(location(), (49, 47));
    select(hwnd, 915);
    assert_eq!(location(), (3, 2));
    let id = clipboard::snapshot()
        .entries
        .iter()
        .filter(|e| matches!(e.content.as_ref(), clipboard::Content::Image { .. }))
        .nth(14)
        .unwrap()
        .id;
    SendMessageW(list, WM_KEYDOWN, VK_DELETE as usize, 0);
    assert!(clipboard::snapshot().entries.iter().all(|e| e.id != id));
    assert_eq!(location(), (3, 2));
    assert_eq!(SendMessageW(list, LB_GETCOUNT, 0, 0), 8);
    assert_eq!(clipboard::snapshot().entries.len(), 129);
    clipboard_window::verify_last_row(list);
    select(hwnd, 914);
    assert_eq!(location(), (49, 47));
    clip.hide();
    clipboard::clear();
    clip.sync();
    assert_eq!(
        SendMessageW(list, LB_GETCOUNT, 0, 0),
        100,
        "hidden history should not rebuild"
    );
    clip.show();
    assert_eq!(SendMessageW(list, LB_GETCOUNT, 0, 0), 0);
    assert_eq!(IsWindowVisible(list), 0);
    assert_eq!(
        IsWindowEnabled(GetDlgItem(hwnd, clipboard_window::CLEAR)),
        0
    );
    photo(hwnd, "empty-text");
    select(hwnd, 915);
    assert_eq!(IsWindowVisible(list), 0);
    photo(hwnd, "empty-image");
    clipboard::panel_fixture();
    clip.sync();
    assert_eq!(SendMessageW(list, LB_GETCOUNT, 0, 0), 8);
    assert_eq!(location(), (0, 0));
    select(hwnd, 914);
    assert_eq!(location(), (0, 0));
    assert_ne!(IsWindowVisible(list), 0);
    clip.hide();
    eprintln!(
        "clipboard: independent selection/top, delete, hidden sync, empty and repopulation OK"
    );
}

unsafe fn messages(inbox: &mut notification_window::Window) {
    let opening_count = notes::snapshot().unread;
    inbox.show(false);
    assert_eq!(notes::snapshot().unread, opening_count);
    let list = GetDlgItem(inbox.hwnd, notification_window::LIST);
    let details = GetDlgItem(list, notification_window::DETAILS);
    let key = |k: u16| {
        SendMessageW(list, WM_KEYDOWN, k as usize, 0);
        UpdateWindow(list);
    };
    SendMessageW(list, LB_SETTOPINDEX, 0, 0);
    let compact = SendMessageW(list, LB_GETITEMHEIGHT, 0, 0);
    let point = |i: isize| ((i * compact + compact / 2) << 16) | scale(34, dpi(list)) as isize;
    SendMessageW(list, WM_LBUTTONDOWN, 1, point(0));
    SendMessageW(list, WM_LBUTTONUP, 0, point(1));
    assert_eq!(notification_window::expanded(list), 0);
    assert_eq!(notes::snapshot().unread, opening_count);
    let mut client = RECT::default();
    GetClientRect(list, &mut client);
    let last = client.bottom as isize / compact - 1;
    SendMessageW(list, LB_SETCURSEL, last as usize, 0);
    key(VK_RETURN);
    let mut visible = RECT::default();
    GetWindowRect(details, &mut visible);
    MapWindowPoints(null_mut(), list, (&mut visible as *mut RECT).cast(), 2);
    assert!(
        visible.top >= 0 && visible.bottom <= client.bottom,
        "最后一条消息的正文应可见，底部 {} / {}",
        visible.bottom,
        client.bottom
    );
    assert!(SendMessageW(list, LB_GETTOPINDEX, 0, 0) > 0);
    key(VK_RETURN);
    SendMessageW(list, LB_SETCURSEL, 13, 0);
    SendMessageW(list, LB_SETTOPINDEX, 12, 0);
    let selected = SendMessageW(list, LB_GETITEMDATA, 13, 0);
    let previous = notes::snapshot();
    let unread = previous.unread;
    assert!(previous
        .messages
        .iter()
        .any(|m| m.id == selected as u64 && m.unread));
    drop(previous);
    // 原来的叉号热区和标题区一样，必须同时展开并已读。
    let mut hit = RECT::default();
    assert_ne!(
        SendMessageW(list, LB_GETITEMRECT, 13, (&mut hit as *mut RECT) as isize),
        LB_ERR as isize
    );
    let pos = ((hit.right - scale(16, dpi(list))) as u16 as u32
        | (((hit.bottom + hit.top) / 2) as u16 as u32) << 16) as LPARAM;
    SendMessageW(list, WM_LBUTTONDOWN, 1, pos);
    SendMessageW(list, WM_LBUTTONUP, 0, pos);
    assert_eq!(notes::snapshot().unread, unread - 1);
    assert!(notes::snapshot()
        .messages
        .iter()
        .any(|m| m.id == selected as u64 && !m.unread));
    assert_eq!(notification_window::expanded(list), selected as usize);
    assert_eq!(
        SendMessageW(list, LB_GETTOPINDEX, 0, 0),
        13,
        "长消息应从标题开始显示"
    );
    let parts = SendMessageW(list, LB_GETCOUNT, 0, 0) - 100;
    assert!(parts > 1);
    key(VK_RETURN);
    assert_eq!(notification_window::expanded(list), 0);
    key(VK_RETURN);
    assert_eq!(notes::snapshot().unread, unread - 1);
    assert_eq!(notification_window::expanded(list), selected as usize);
    SendMessageW(list, LB_SETTOPINDEX, 16, 0);
    let old = SendMessageW(list, LB_GETTOPINDEX, 0, 0);
    assert_eq!(old, 16);
    notes::submit(notes::Request {
        source: "日历".into(),
        title: "新的合成提醒".into(),
        body: "测试本地重排".into(),
        key: None,
    })
    .unwrap();
    inbox.sync();
    assert_eq!(notification_window::expanded(list), selected as usize);
    let after = SendMessageW(list, LB_GETTOPINDEX, 0, 0);
    assert_eq!(
        after,
        old + 1,
        "preserve the offset inside an expanded body when a new arrival moves its row"
    );
    key(VK_RETURN);
    assert_eq!(notification_window::expanded(list), 0);
    assert_eq!(notes::snapshot().unread, unread);
    assert_eq!(GetWindowTextLengthW(details), 0);
    assert_eq!(SendMessageW(list, LB_GETCOUNT, 0, 0), 100);
    inbox.hide();
    eprintln!("messages: read, removal of stale details and long expansion OK");
}
