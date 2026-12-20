//! 对话与定时任务的本机集成测试。仅使用隔离数据和测试代理。
use super::*;
#[test]
fn one_idle_trigger_per_period() {
    let mut a = Assistant::new();
    a.prefs = Preferences::starters();
    a.prefs.tasks[0].enabled = true;
    a.idle_sample(Some((10, 10)));
    a.idle_since -= Duration::from_secs(31);
    let mut now = Now::clock();
    let pending = a.due(now);
    assert_eq!(pending.len(), 1);
    a.fired.insert(1);
    now.unix += 5;
    assert!(a.due(now).is_empty());
    a.idle_sample(Some((10, 11)));
    now.unix += 1;
    assert!(a.due(now).is_empty());
    a.idle_since -= Duration::from_secs(30);
    now.unix += 30;
    assert_eq!(a.due(now).len(), 1);
}

#[test]
fn editable_habit_enforces_tool_sets_by_name() {
    let mut pref = Preferences::starters();
    let mut draft = tasks::Draft::from_task(Some(&pref.tasks[0]), "custom");
    draft.tools.push("screen_view".to_owned());
    assert!(draft.apply(&mut pref).is_err());
    let mut ok = tasks::Draft::from_task(None, "custom");
    ok.name = "休息提示".into();
    ok.prompt = "来一段运动".into();
    ok.tools = vec!["pet_play".into(), "pet_play".into()];
    ok.enabled = true;
    let id = ok.apply(&mut pref).unwrap();
    assert_eq!(pref.task_mut(id).unwrap().tools, vec!["pet_play"]);
    assert!(tools::ALL.len() <= 64);
    for g in 0..5 {
        assert!(tools::ALL.iter().any(|t| t.scheduled() && t.group() == g))
    }
}

fn mock_exe(root: &std::path::Path) -> std::path::PathBuf {
    use std::{fs, os::windows::process::CommandExt, process::Command};
    let src = root.join("fixture.rs");
    let exe = root.join("fixture.exe");
    fs::write(&src,r###"
use std::{env,io::Read};
fn main(){
    let mut p=String::new();std::io::stdin().read_to_string(&mut p).unwrap();
    let args:Vec<_>=env::args().skip(1).collect();
    let flag=|s:&str|args.iter().any(|a|a==s);
    if !args.is_empty(){
        assert!(!args.iter().any(|a|a.contains("合成对话")));
        let expected="合成对话 & 100% • #中文";
        let result=r#"{"text":"管道畅通"}"#;
        if flag("--agent-file"){
            assert!(p.is_empty());
            let s=std::fs::read_to_string("xuzai.md").unwrap();
            assert!(s.contains(expected)&&s.contains("tools: []")&&flag("--prompt"));
            println!("• {result}");
        }else if flag("--messages-file"){
            assert!(p.contains(expected)&&p.contains("\"role\":\"user\"")&&flag("--quiet"));
            println!("{result}");
        }else{
            assert_eq!(p,expected);
            if flag("--output-last-message"){
                assert!(flag("-") && (flag("--input")||flag("--sandbox")));
                std::fs::write("reply.txt",result).unwrap();println!("diagnostics");
            }else{
                assert!(flag("headless")&&flag("read-only")||flag("--tools")&&flag("")||flag("--max-tool-calls")&&flag("0"));
                println!("{result}");
            }
        }
        return;
    }
    if p=="test-image"{
        let path=env::var_os("GONGXUDAO_IMAGE").unwrap();
        assert!(std::fs::read(&path).unwrap().starts_with(b"\x89PNG"));
        println!("图像输入成功");return
    }
    assert!(env::var_os("GONGXUDAO_IMAGE").is_none());
    assert!(!std::path::Path::new("screen.png").exists());
    assert!(p.contains("住在共序岛"));
    let last=p.lines().last().unwrap();
    let s=if last.contains("\"request\":\"试试查询\""){
        if last.contains("\"steps\":[]"){r#"{"tool":"calendar_get","args":{}}"#}
        else {assert!(last.contains("\"lunar\"")&&last.contains("\"ok\":true"));r#"{"text":"岛上的日历已翻好，今天也一起加油。"}"#}
    }else if last.contains("\"request\":\"越权测试\""){
        assert!(!p.contains("clipboard_read "));r#"{"tool":"clipboard_read","args":{}}"#
    }else if last.contains("\"request\":\"只做动作\""){
        r#"{"tool":"pet_play","args":{"name":"画画","variant":2}}"#
    }else if last.contains("\"request\":\"停止测试\""){
        std::thread::sleep(std::time::Duration::from_secs(40));"should have stopped"
    }else if last.contains("\"request\":\"静默测试\""){r#"{"silent":true}"#}
    else{r#"{"text":"收到这封测试信。"}"#};
    print!("{}",s)
}
"###).unwrap();
    let status = Command::new("rustc")
        .creation_flags(0x08000000)
        .args(["--edition", "2021"])
        .arg(&src)
        .arg("-o")
        .arg(&exe)
        .status()
        .unwrap();
    assert!(status.success());
    exe
}
unsafe fn finish(island: &mut Island, pet: &mut pet::Pet) {
    let start = Instant::now();
    while island.assistant.active.is_some() {
        island.assistant_ready(pet);
        assert!(
            start.elapsed() < Duration::from_secs(18),
            "等待本地代理超时"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}
unsafe fn image(w: HWND, name: &str) {
    crate::island::tests::capture_theme_preview(w, name);
}
unsafe fn inspect_gxd(island: &mut Island, pet: &mut pet::Pet) {
    use std::io::Write;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let exe = std::env::current_exe().unwrap();
    let cli = exe.with_file_name("gxd.exe");
    if !cli.is_file() {
        eprintln!("同目录未提供 gxd，跳过 CLI 联测");
        return;
    }
    assert_eq!(exe.file_name().unwrap(), "gongxudao.exe");
    island.assistant.listen(island.hwnd);
    assert!(island.assistant.server_error.is_none());
    for args in [
        &["island_status"][..],
        &["calendar_get", "--date", "2026-12-21"],
        &["pet_actions", "--query", "画画"],
        &["provider_list"],
        &["timer_start", "--minutes", "2"],
        &["timer_control", "--action", "reset"],
        &["task_list"],
        &["mcp"],
    ] {
        let mut proc = Command::new(&cli)
            .args(args)
            .env("GXD_TARGET_PID", std::process::id().to_string())
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        if args[0] == "mcp" {
            let mut input = proc.stdin.take().unwrap();
            writeln!(input,"{}",json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}})).unwrap();
            writeln!(input,"{}",json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"timer_get","arguments":{}}})).unwrap();
        }
        let now = Instant::now();
        while proc.try_wait().unwrap().is_none() {
            island.assistant_ipc(pet);
            assert!(now.elapsed() < Duration::from_secs(10), "gxd 请求超时");
            std::thread::sleep(Duration::from_millis(12));
        }
        let output = proc.wait_with_output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success(),
            "gxd 调用失败 {stdout} {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let v: Value = serde_json::from_str(stdout.lines().last().unwrap()).unwrap();
        if args[0] == "mcp" {
            assert_eq!(v["result"]["isError"], false);
            assert!(stdout.contains("ready"))
        } else {
            assert_eq!(v["ok"], true)
        }
        eprintln!("gxd {:?} OK", args);
    }
}
#[test]
#[ignore = "使用隔离 LOCALAPPDATA、合成请求和本地测试进程，不截取系统屏幕，不发送桌面输入"]
fn native_assistant_workflow() {
    use crate::config::theme::{self, Choice};
    use std::path::{Path, PathBuf};
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap());
    assert!(root.starts_with(Path::new(env!("CARGO_MANIFEST_DIR")).join("target")));
    assert!(!root.join("Gongxudao/assistant.json").exists());
    let fake = mock_exe(&root);
    std::env::set_var("GONGXUDAO_AGENT_EXE", &fake);
    let s = settings::snapshot();
    assert!(!s.weather_enabled && !s.clipboard_enabled && !s.system_notifications_enabled);
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if std::env::var_os("GONGXUDAO_PANEL_96").is_some() {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE);
        }
        let _apt = weather::Apartment::ui().unwrap();
        let class = wide("GongxudaoAssistantReview");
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
            5,
            5,
            650,
            100,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        assert!(!hwnd.is_null());
        panel_review::cloak(hwnd);
        let mut island = Island::new(hwnd).unwrap();
        let mut pet = pet::Pet::new(hwnd).unwrap();
        let panel = settings_window::Window::new(hwnd).unwrap();
        let top = panel.hwnd;
        panel_review::cloak(top);
        island.panel = Some(panel);
        island.sync_settings();
        let at = std::time::Instant::now();
        island.probe_providers();
        island.probe_providers();
        assert!(island.assistant.probe.is_some());
        assert_eq!(IsWindowEnabled(island.child(PROBE)), 0);
        while island.assistant.probe.is_some() {
            island.collect_providers();
            assert!(at.elapsed().as_secs() < 12);
            std::thread::sleep(Duration::from_millis(4));
        }
        assert_ne!(IsWindowEnabled(island.child(PROBE)), 0);
        eprintln!("代理枚举合并完成 {:?}", at.elapsed());
        assert_eq!(island.assistant.prefs.provider, "custom");
        let provider = island.assistant.provider(None).unwrap();
        assert_eq!(provider.exe, fake);
        // 复用不联网的本地回显程序，验证不同代理的输入与最终答复通道。
        for id in [
            "dsh",
            "workbuddy",
            "codebuddy",
            "bailian",
            "qwen",
            "kimi",
            "mcode",
            "qoder",
            "trae",
        ] {
            let mock = agent::Provider {
                id,
                images: id == "mcode",
                ..provider.clone()
            };
            let result = agent::ask(
                &mock,
                None,
                "合成对话 & 100% • #中文",
                &AtomicBool::new(false),
            )
            .unwrap();
            assert_eq!(
                agent::decode(&result).unwrap(),
                Response::Text("管道畅通".into()),
                "{id}"
            );
        }
        let synthetic = crate::services::screen::Frame {
            width: 12,
            height: 10,
            bgra: vec![128; 480],
        };
        assert_eq!(
            agent::ask(
                &provider,
                Some(&synthetic),
                "test-image",
                &AtomicBool::new(false)
            )
            .unwrap(),
            "图像输入成功"
        );
        ShowWindow(top, SW_SHOWNOACTIVATE);
        SendMessageW(top, WM_COMMAND, NAV_FIRST + 6, 0);
        let list = island.child(TASK_LIST);
        assert_eq!(SendMessageW(list, LB_GETCOUNT, 0, 0), 5);
        assert_ne!(IsWindowVisible(list), 0);
        // 验证真实行点击落到编辑按钮，不能由列表当前位置猜测任务。
        let mut r = RECT::default();
        GetClientRect(list, &mut r);
        let pt =
            ((r.right - scale(65, dpi(list))) as isize) | ((scale(27, dpi(list)) as isize) << 16);
        SendMessageW(list, WM_LBUTTONDOWN, 1, pt);
        SendMessageW(list, WM_LBUTTONUP, 0, pt);
        let mut queued = MSG::default();
        let msg = crate::commands::TASK_EVENT;
        assert_ne!(PeekMessageW(&mut queued, hwnd, msg, msg, PM_REMOVE), 0);
        assert_eq!((queued.wParam, queued.lParam), (tasks::TASK_EDIT, 1));
        let task = island.assistant.prefs.tasks[0].clone();
        island.edit_task(Some(&task)).unwrap();
        for mode in [Choice::Light, Choice::Dark] {
            theme::apply(mode);
            let suffix = mode.name();
            settings_window::apply_theme(top);
            island.assistant_theme();
            image(top, &format!("tasks-{suffix}"));
            let w = island.assistant.editor.as_ref().unwrap();
            image(w.hwnd, &format!("editor-{suffix}"));
        }
        let w = island.assistant.editor.as_ref().unwrap();
        assert_eq!(w.draft().unwrap().tools.len(), task.tools.len());
        let checklist = w.control(dialog::TOOLBOX);
        let point = (scale(14, dpi(checklist)) << 16) | scale(11, dpi(checklist));
        SendMessageW(checklist, WM_LBUTTONDOWN, 1, point as isize);
        SendMessageW(
            checklist,
            WM_LBUTTONUP,
            0,
            (point + (scale(50, dpi(checklist)) << 16)) as isize,
        );
        assert_eq!(w.draft().unwrap().tools.len(), task.tools.len());
        SendMessageW(checklist, WM_LBUTTONDOWN, 1, point as isize);
        SendMessageW(checklist, WM_LBUTTONUP, 0, point as isize);
        assert_eq!(w.draft().unwrap().tools.len() + 1, task.tools.len());
        for i in 1..5 {
            SendMessageW(w.hwnd, WM_COMMAND, 340 + i, w.control(340 + i) as isize);
            assert!(SendMessageW(checklist, LB_GETCOUNT, 0, 0) > 0);
            image(w.hwnd, &format!("editor-group-{i}"));
        }
        w.set(dialog::NAME, "灯塔测试");
        w.set(dialog::PROMPT, "静默测试");
        let provider = w.draft().unwrap().provider;
        island.refresh_providers();
        let restored = island.assistant.editor.as_ref().unwrap().draft().unwrap();
        assert_eq!(restored.provider, provider);
        assert_eq!(restored.name, "灯塔测试");
        assert_eq!(restored.prompt, "静默测试");
        island.assistant_action(EDIT_SAVE, &mut pet);
        assert_eq!(Preferences::load().tasks[0].name, "灯塔测试");
        assert!(island.assistant.editor.is_none());
        island.assistant_action(ADD_TASK, &mut pet);
        let draft = island.assistant.editor.as_ref().unwrap();
        draft.set(dialog::NAME, "测试习惯");
        draft.set(dialog::PROMPT, "试试查询");
        island.assistant_action(EDIT_RUN, &mut pet);
        finish(&mut island, &mut pet);
        assert_eq!(Preferences::load().tasks.len(), 5);
        assert_eq!(island.assistant.status, "已回复");
        assert_eq!(
            crate::notify::notifications::snapshot().messages[0].source,
            "序仔"
        );
        assert_eq!(crate::notify::notifications::snapshot().alert_revision, 0);
        island.assistant_action(EDIT_SAVE, &mut pet);
        let id = Preferences::load().tasks.last().unwrap().id;
        assert_eq!(Preferences::load().tasks.len(), 6);
        for expected in [true, false] {
            island.task_event(tasks::TASK_TOGGLE, id, &mut pet);
            assert_eq!(Preferences::load().task_mut(id).unwrap().enabled, expected)
        }
        island.task_event(tasks::TASK_DELETE, id, &mut pet);
        assert_eq!(Preferences::load().tasks.len(), 5);
        assert!(window_text(island.child(TASK_STATUS)).contains("撤销删除"));
        island.assistant_action(TASK_STATUS, &mut pet);
        assert_eq!(Preferences::load().tasks.len(), 6);
        assert_eq!(Preferences::load().tasks.last().unwrap().id, id);
        island
            .task_command(
                &mut pet,
                "task_control",
                &json!({"action":"delete","id":id}),
            )
            .unwrap();
        assert_eq!(Preferences::load().tasks.len(), 5);
        let mut limited = task.clone();
        limited.provider = "custom".into();
        limited.prompt = "越权测试".into();
        island
            .start_request(&mut pet, limited.prompt.clone(), Some(limited), true)
            .unwrap();
        finish(&mut island, &mut pet);
        assert!(island.assistant.status.contains("授权"));
        // 任务缺少递信权限时，即使代理返回文字也不写消息。
        let mut muted = task.clone();
        muted.provider = "custom".into();
        muted.tools.clear();
        let before = crate::notify::notifications::snapshot().messages.len();
        island
            .start_request(&mut pet, "不应通知".to_string(), Some(muted), true)
            .unwrap();
        finish(&mut island, &mut pet);
        assert_eq!(
            crate::notify::notifications::snapshot().messages.len(),
            before
        );
        island.assistant.letters.clear();
        // 实际领取一次到点的本地样例。测试数据只保存在隔离目录。
        let today = Now::clock();
        let mut prompt = task.clone();
        prompt.plan = Plan::Once(today.minute);
        prompt.enabled = true;
        prompt.provider = "custom".into();
        prompt.prompt = "试试查询".into();
        island.assistant.prefs.tasks[0] = prompt;
        island.assistant.last_plan = None;
        island.assistant.scan -= Duration::from_secs(1);
        island.schedule(&mut pet);
        assert!(island.assistant.active.is_some());
        assert!(!Preferences::load().tasks[0].enabled);
        finish(&mut island, &mut pet);
        assert!(Preferences::load().tasks[0].status.contains("已回复"));
        assert_eq!(island.assistant.letters.len(), 1);
        island.assistant.scan -= Duration::from_secs(1);
        island.schedule(&mut pet);
        assert!(island.assistant.active.is_none());
        island.assistant.letters.clear();
        // 洞内长按不会开启对话、放大或误触收放。
        let collapsed = settings::snapshot().island_collapsed;
        assert!(!pet.is_free());
        island.pet_pointer_down(&mut pet, 0, 100);
        island.pet_drag.as_mut().unwrap().held -= Duration::from_millis(700);
        island.hold_frame(&mut pet);
        island.assistant_frame(&mut pet);
        assert!(!island.pet_drag.as_ref().unwrap().growing);
        assert!(island.assistant.chat.is_none());
        island.pet_pointer_up(&mut pet, 0, 810, false);
        assert!(!pet.is_free() && island.last_tap.is_none());
        assert_eq!(settings::snapshot().island_collapsed, collapsed);
        // 即使按下与抬起之间没有收到绘制帧，也不会误开对话。
        island.toggle_pet_free(&mut pet);
        island.pet_pointer_down(&mut pet, 0, u32::MAX - 320);
        island.pet_pointer_up(&mut pet, 0, 259, false);
        assert!(island.assistant.chat.is_none());
        assert!(pet.is_free() && island.last_tap.is_none());
        assert_eq!(settings::snapshot().island_collapsed, collapsed);
        island.toggle_pet_free(&mut pet);
        island.action(APP_ASSISTANT, &mut pet);
        assert!(island.assistant.chat.as_ref().unwrap().visible());
        for mode in [Choice::Light, Choice::Dark] {
            theme::apply(mode);
            island.assistant_theme();
            let chat = island.assistant.chat.as_ref().unwrap();
            image(chat.hwnd, &format!("chat-{}", mode.name()));
        }
        let form = island.assistant.chat.as_ref().unwrap();
        let mut client = RECT::default();
        GetClientRect(form.hwnd, &mut client);
        eprintln!(
            "对话窗 DPI {}，实装 {} × {} px",
            dpi(form.hwnd),
            client.right,
            client.bottom
        );
        let hit = |x: i32, y: i32| {
            let mut p = POINT {
                x: x * client.right / chat::W,
                y: y * client.bottom / chat::H,
            };
            ClientToScreen(form.hwnd, &mut p);
            let point = (p.x as u16 as isize) | ((p.y as u16 as isize) << 16);
            SendMessageW(form.hwnd, WM_NCHITTEST, 0, point)
        };
        assert_eq!(hit(126, 39), HTCAPTION as isize);
        assert_eq!(hit(325, 38), HTCLIENT as isize);
        assert_eq!(hit(445, 38), HTCLIENT as isize);
        assert_eq!(hit(121, 305), HTCLIENT as isize);
        SendMessageW(form.control(chat::FIRST), BM_CLICK, 0, 0);
        let edit = form.control(dialog::CHAT_INPUT);
        assert!(window_text(edit).contains("25"));
        SendMessageW(form.control(chat::LAST), BM_CLICK, 0, 0);
        assert!(window_text(edit).contains("节气"));
        let enter = MSG {
            message: WM_KEYDOWN,
            wParam: VK_RETURN as usize,
            hwnd: edit,
            ..Default::default()
        };
        SendMessageW(edit, WM_IME_STARTCOMPOSITION, 0, 0);
        assert!(!island.assistant_key(&enter), "输入法选词不能发送消息");
        SendMessageW(edit, WM_IME_ENDCOMPOSITION, 0, 0);
        assert!(island.assistant.active.is_none());
        form.set(dialog::CHAT_INPUT, "我自己写的草稿");
        SendMessageW(form.control(chat::LAST), BM_CLICK, 0, 0);
        assert_eq!(window_text(edit), "我自己写的草稿");
        form.set(dialog::CHAT_INPUT, "试试查询");
        island.assistant_action(CHAT_SEND, &mut pet);
        assert_eq!(
            window_text(island.assistant.chat.as_ref().unwrap().control(CHAT_SEND)),
            "停止"
        );
        image(island.assistant.chat.as_ref().unwrap().hwnd, "chat-working");
        finish(&mut island, &mut pet);
        let chat = island.assistant.chat.as_ref().unwrap();
        assert!(window_text(chat.control(dialog::CHAT_OUTPUT)).contains("日历已翻好"));
        assert_eq!(window_text(chat.control(CHAT_SEND)), "发送");
        let reply = GetDlgItem(chat.control(dialog::CHAT_OUTPUT), 903);
        assert_eq!(window_text(reply), "岛上的日历已翻好，今天也一起加油。");
        assert_ne!(IsWindowVisible(reply), 0);
        HideCaret(edit);
        image(chat.hwnd, "chat-replied");
        image(chat.hwnd, "chat-same-reply");
        ShowCaret(edit);
        let visual_root = root.join("Gongxudao/Themes");
        let same = std::fs::read(visual_root.join("chat-same-reply.png")).unwrap();
        assert!(
            std::fs::read(visual_root.join("chat-replied.png")).unwrap() == same,
            "回复后的第一帧还有未刷新的控件"
        );
        theme::apply(Choice::Light);
        island.assistant_theme();
        image(chat.hwnd, "chat-replied-light");
        let win = chat.hwnd;
        let out = chat.control(dialog::CHAT_OUTPUT);
        island.assistant.history.push(
            "最近的节气叫什么？",
            "现在是大雪，下一站是冬至。\n给你留了一张小纸条。",
        );
        island.refresh_chat();
        image(win, "chat-multiple");
        island.assistant.history.push(
            "帮我记一段长一点的说明。",
            &format!(
                "第一行\n{}最后一行",
                "手写一封很长的信，原生文本应可选择与复制。\n".repeat(160)
            ),
        );
        island.refresh_chat();
        let long = GetDlgItem(out, 911);
        assert_ne!(IsWindowVisible(long), 0);
        let last = SendMessageW(long, EM_GETFIRSTVISIBLELINE, 0, 0);
        assert!(last > 125, "长消息没滚到底 {last}");
        image(win, "chat-long");
        SendMessageW(out, WM_MOUSEWHEEL, 120 << 16, 0);
        assert!(SendMessageW(long, EM_GETFIRSTVISIBLELINE, 0, 0) < last);
        SendMessageW(out, WM_KEYDOWN, VK_HOME as usize, 0);
        assert_ne!(IsWindowVisible(GetDlgItem(out, 900)), 0);
        SendMessageW(out, WM_KEYDOWN, VK_END as usize, 0);
        assert_ne!(IsWindowVisible(long), 0);
        island.assistant_action(CHAT_CLEAR, &mut pet);
        assert_eq!(IsWindowVisible(out), 0);
        assert!(window_text(out).is_empty());
        assert_ne!(IsWindowVisible(GetDlgItem(win, chat::FIRST as i32)), 0);
        if std::env::var_os("GONGXUDAO_FILM").is_some() {
            island.assistant.history.push(
                "提醒我起来喝杯水吧。",
                "岛主，水杯在等你呢。站起来伸个懒腰吧！",
            );
            island.refresh_chat();
            image(win, "letter-sample");
            island.assistant_action(CHAT_CLEAR, &mut pet);
            let msg = "序仔，去画张画吧！";
            for i in 0..=msg.chars().count() {
                let input = island.assistant.chat.as_ref().unwrap();
                input.set(dialog::CHAT_INPUT, &msg.chars().take(i).collect::<String>());
                image(win, &format!("ask-{i:02}"));
            }
            island
                .assistant
                .chat
                .as_ref()
                .unwrap()
                .set(dialog::CHAT_INPUT, "");
            island
                .assistant
                .history
                .push(msg, "好呀！我想把今天的云画下来。");
            island.refresh_chat();
            image(win, "reply-sample");
            island.assistant_action(CHAT_CLEAR, &mut pet);
        }
        SendMessageW(win, WM_CLOSE, 0, 0);
        assert_eq!(IsWindowVisible(win), 0);
        island.open_chat(&mut pet);
        assert_ne!(IsWindowVisible(win), 0);
        island.assistant_frame(&mut pet);
        assert!(pet.letter_caption().unwrap().contains("日历"));
        pet.system_message();
        assert!(pet.letter_caption().is_none() && pet.announcing());
        island
            .start_request(&mut pet, "停止测试".into(), None, false)
            .unwrap();
        std::thread::sleep(Duration::from_millis(250));
        island.cancel_request();
        finish(&mut island, &mut pet);
        assert_eq!(island.assistant.status, "已停止");
        let mut second = pet::Pet::new(hwnd).unwrap();
        island
            .start_request(&mut second, "只做动作".into(), None, false)
            .unwrap();
        finish(&mut island, &mut second);
        assert!(second.mode_status().contains("画画"));
        assert!(island.assistant.letters.is_empty());
        // 一次性计时要求保留用户原来的时长，不能覆盖已经运行的计时。
        let scope = Scope::Habit {
            allowed: vec!["timer_start".to_owned()],
        };
        let args = json!({"minutes":7,"phase":"focus"});
        let mins = settings::snapshot().pomodoro_minutes;
        assert_eq!(
            island
                .run_tool(&mut second, &scope, "timer_start", &args)
                .unwrap()["state"],
            "running"
        );
        assert!(island
            .run_tool(&mut second, &scope, "timer_start", &args)
            .is_err());
        assert_eq!(settings::snapshot().pomodoro_minutes, mins);
        island
            .time_card
            .as_ref()
            .unwrap()
            .tool(false, &json!({"action":"reset"}))
            .unwrap();
        inspect_gxd(&mut island, &mut second);
        drop(second);
        drop(pet);
        drop(island);
        DestroyWindow(hwnd);
    }
}
