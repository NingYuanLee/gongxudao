//! gxd 控制台。与正在运行的同目录共序岛交换 JSON，也可作为 MCP 标准输入输出服务。
#[path = "../services/channel.rs"]
mod channel;
mod mcp;
#[path = "../services/tools.rs"]
#[allow(dead_code)]
mod tools;
use serde_json::{json, Value};
use std::{
    fs::OpenOptions, io::Read, os::windows::fs::OpenOptionsExt, os::windows::io::AsRawHandle,
    process::ExitCode,
};
use windows_sys::Win32::{
    Storage::FileSystem::SECURITY_IDENTIFICATION,
    System::Pipes::{GetNamedPipeServerProcessId, WaitNamedPipeW},
    UI::WindowsAndMessaging::*,
};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn desktop_pid() -> Result<u32, String> {
    if let Ok(p) = std::env::var("GXD_TARGET_PID") {
        return p
            .parse()
            .map_err(|_| "GXD_TARGET_PID 必须是共序岛的进程号。".into());
    }
    unsafe {
        let w = FindWindowW(wide("GongxudaoDesktopIsland").as_ptr(), std::ptr::null());
        if w.is_null() {
            return Err("请先运行同目录的 gongxudao.exe。".into());
        }
        let mut pid = 0;
        GetWindowThreadProcessId(w, &mut pid);
        Ok(pid)
    }
}
fn invoke(name: &str, args: Value) -> Result<Value, String> {
    let tool = tools::find(name)?;
    if tool.access == tools::Access::Eyes {
        return Err("逐步操作请从序仔对话或 agent_ask 发起。".into());
    }
    tool.validate(&args)?;
    let pid = desktop_pid()?;
    if !channel::peer(pid, "gongxudao.exe") {
        return Err("请使用当前运行的共序岛安装目录中的 gxd.exe。".into());
    }
    let path = channel::name(pid);
    let open = || {
        OpenOptions::new()
            .read(true)
            .write(true)
            .security_qos_flags(SECURITY_IDENTIFICATION)
            .open(&path)
    };
    let mut pipe = open()
        .or_else(|e| {
            if e.raw_os_error() == Some(231) {
                unsafe {
                    WaitNamedPipeW(wide(&path).as_ptr(), 5000);
                }
                open()
            } else {
                Err(e)
            }
        })
        .map_err(|e| format!("连接主岛失败，请检查应用版本或等待上一项操作完成。{e}"))?;
    let mut actual = 0;
    if unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut actual) } == 0
        || pid != actual
    {
        return Err("无法确认主岛身份。".into());
    }
    channel::write(
        &mut pipe,
        &json!({"tool":name,"args":args}),
        channel::REQUEST,
    )?;
    let result = channel::read(&mut pipe, channel::RESPONSE)?;
    if result["ok"] != true {
        return Err(result["error"].as_str().unwrap_or("调用未成功。").into());
    }
    Ok(result["result"].clone())
}
fn exposed() -> impl Iterator<Item = &'static tools::Tool> {
    tools::ALL
        .iter()
        .filter(|t| t.access != tools::Access::Eyes)
}
fn catalog() -> Value {
    Value::Array(exposed().map(tools::Tool::schema).collect())
}
fn parse(input: &[String]) -> Result<(String, Value), String> {
    let input = if input.first().is_some_and(|s| s == "call") {
        &input[1..]
    } else {
        input
    };
    let (name, params) = input.split_first().ok_or("缺少工具名。")?;
    let tool = tools::find(name)?;
    let mut args = json!({});
    if params.len() == 1 {
        let mut value = params[0].clone();
        if value == "-" {
            value.clear();
            std::io::stdin()
                .take(channel::REQUEST as u64 + 1)
                .read_to_string(&mut value)
                .map_err(|e| e.to_string())?;
            if value.len() > channel::REQUEST {
                return Err("输入过长。".into());
            }
        }
        args = serde_json::from_str(&value)
            .map_err(|_| "请传一个 JSON 对象，或使用 --参数 值。".to_owned())?;
    } else {
        let (pairs, odd) = params.as_chunks::<2>();
        for pair in pairs {
            let k = pair[0].strip_prefix("--").ok_or("参数应以 -- 开头。")?;
            if args.get(k).is_some() {
                return Err(format!("重复参数 {k}"));
            }
            args[k] = tool.parse_flag(k, &pair[1])?;
        }
        if !odd.is_empty() {
            return Err("请为每个参数提供一个值。".into());
        }
    }
    tool.validate(&args)?;
    Ok((name.clone(), args))
}
fn guide() {
    let intro = r#"# 共序岛与序仔工具说明

将 gxd.exe 与 gongxudao.exe 放在一起。先启动主岛。PowerShell 请在该目录用 .\gxd.exe 调用，或使用完整路径。无需改 PATH。

## 常用命令

```powershell
.\gxd.exe island_status
.\gxd.exe provider_list
.\gxd.exe calendar_get
.\gxd.exe pet_actions --query 画画
.\gxd.exe pet_play --name 画画 --variant 2
.\gxd.exe pet_wander
.\gxd.exe pet_follow
.\gxd.exe pet_say --text '窗外有点凉，出门记得带件外套。'
.\gxd.exe timer_start --phase focus --minutes 25
.\gxd.exe task_save --name '闲时溜达' --kind idle --value 30 --prompt '安静一会儿了，出门溜达吧。' --tools 'island_status,pet_wander' --enabled false
.\gxd.exe agent_ask --prompt '看看今天的节气，给我一句适合今天的问候。'
.\gxd.exe call pet_play '{"name":"喝水","variant":1}'
.\gxd.exe tools
```

命令行可用 --键 值 或一个 JSON 对象传参。传一个减号从标准输入读取 UTF-8 JSON。返回 JSON 中 ok 为 true 才表示成功。参数 ? 表示可选，竖线表示择一。工具数量和参数以 tools 为准。返回已提交时，后续回复由序仔递信，不能当作任务已经完成。

## 接入其他代理

将同目录 gxd.exe 的完整路径设为 MCP 服务器命令，参数为 ["mcp"]，传输方式 stdio。代理可调用 tools/list 和 tools/call。服务只转发本机共序岛工具，不提供通用命令执行，也不开放网络端口。共序岛不逐次弹窗，工具会直接执行或返回错误。只将入口提供给可信客户端，调用方可按工具范围查看屏幕、剪贴板和消息或修改设置。

## 选择本机代理

运行 gxd provider_list 查看当前列表。available 表示找到可调用的入口，不验证登录、网络或账号余额。使用 provider_set --id 加上返回的 id 切换代理。仅显示桌面端或启动器的项目无法直接执行对话。

除 Codex、Claude Code、Gemini、Copilot 外，也会查找 DeepSeek Harness（dsh）、WorkBuddy 自带 CLI、CodeBuddy（codebuddy 或 cbc）、MiniMax Code（mcode）、百炼（bailian）、Kimi Code（kimi）、Qwen Code（qwen）、Qoder（qoder 或 qodercli）和 TRAE CLI（traecli）。mcode-tools 是连接器工具，单独安装它不会提供 mcode 对话。检测不自动安装任何软件。只有标明支持图片的入口可查看主屏。

## 让序仔活起来

在设置的「代理与任务」页选择本机代理并创建任务。每条任务保存自己的提示词、代理、勾选的工具和执行计划。切换默认代理不改变已有任务。鼠标静止任务每段空闲仅触发一次。每日、仅一次使用主岛时区，间隔按分钟计算。不会自动启用示例。例行任务不能控制电脑、读取私人内容或继续创建任务。

选择自定义代理时，在启动主岛之前设置 GONGXUDAO_AGENT_EXE 为可信 .exe 完整路径。该程序从标准输入接收 UTF-8 请求，标准输出返回纯文本、单个 {"text":"回复"} 或 {"tool":"calendar_get","args":{}}。图像请求会设置 GONGXUDAO_IMAGE，普通对话没有这个变量。每次调用在独立临时目录执行，退出码 0 为成功。自定义程序具有当前用户权限，请只使用可信程序。

## 工具目录
"#;
    println!("{intro}");
    for (index, group) in tools::GROUPS.iter().enumerate() {
        println!("## {group}类\n");
        for t in exposed().filter(|t| t.group() == index) {
            println!(
                "### {} · `{}`\n\n{}\n\n权限为{}。{}\n",
                t.title,
                t.name,
                t.detail,
                t.label(),
                if t.spec.is_empty() {
                    "无需参数。".to_owned()
                } else {
                    format!("参数为 `{}`。", t.spec)
                }
            );
        }
    }
    println!("## 对话中的电脑操作\n\n可在对话输入框用自然语言提出，或通过 agent_ask 委托。需要支持图片的代理。查看和操作主屏时会直接把截图交给所选代理。序仔会逐步核对目标，点对话窗的「停止」可中断后续步骤。");
    for t in tools::ALL
        .iter()
        .filter(|t| t.access == tools::Access::Eyes)
    {
        println!("- `{}` {}", t.name, t.detail)
    }
}
fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str).unwrap_or("help"){
        "mcp"=>mcp::run(),
        "tools"=>println!("{}",catalog()),
        "guide"=>guide(),
        "--version"|"-V"=>println!("gxd {}",env!("CARGO_PKG_VERSION")),
        "help"|"-h"|"--help"=>println!("共序岛 gxd · 本机工具\n  gxd tools\n  gxd guide\n  gxd mcp\n  gxd [call] <工具名> [JSON | --参数 值 …]\n  gxd pet_play --name 观星"),
        _=>match parse(&args).and_then(|(name,a)|invoke(&name,a)){
            Ok(v)=>println!("{}",json!({"ok":true,"result":v})),
            Err(e)=>{println!("{}",json!({"ok":false,"error":e}));return ExitCode::FAILURE}
        }
    }
    ExitCode::SUCCESS
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn powershell_and_json_commands_agree() {
        let parse_case = |s: &[&str]| parse(&s.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(
            parse_case(&["call", "timer_start", r#"{"minutes":25}"#]),
            parse_case(&["timer_start", "--minutes", "25"])
        );
        assert!(parse_case(&["timer_start", "--minutes", "25", "--minutes", "9"]).is_err());
        assert!(parse_case(&["island_status", "--evil", "true"]).is_err());
        assert!(parse_case(&["pet_play", r#"{"name":"喝水","variant":1}"#]).is_ok());
    }
}
