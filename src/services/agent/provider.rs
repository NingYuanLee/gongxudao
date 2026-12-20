//! 按已知安装位置发现代理，不运行程序、不安装、不读取登录状态。
use super::installed;
use crate::wide;
use std::{
    env,
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    process::Command,
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS},
    Storage::Packaging::Appx::{GetPackagePathByFullName, GetPackagesByPackageFamily},
};

// Explorer may not inherit the PATH that the Codex desktop app adds for its terminal.
fn desktop_cli() -> Option<PathBuf> {
    let family = wide("OpenAI.Codex_2p2nqsd0c76g0");
    let (mut count, mut length) = (0, 0);
    unsafe {
        if GetPackagesByPackageFamily(
            family.as_ptr(),
            &mut count,
            null_mut(),
            &mut length,
            null_mut(),
        ) != ERROR_INSUFFICIENT_BUFFER
        {
            return None;
        }
        let mut names = vec![null_mut(); count as usize];
        let mut buffer = vec![0u16; length as usize];
        if GetPackagesByPackageFamily(
            family.as_ptr(),
            &mut count,
            names.as_mut_ptr(),
            &mut length,
            buffer.as_mut_ptr(),
        ) != ERROR_SUCCESS
        {
            return None;
        }
        for name in names {
            let mut size = 0;
            if GetPackagePathByFullName(name, &mut size, null_mut()) != ERROR_INSUFFICIENT_BUFFER {
                continue;
            }
            let mut path = vec![0u16; size as usize];
            if GetPackagePathByFullName(name, &mut size, path.as_mut_ptr()) == ERROR_SUCCESS {
                let root = OsString::from_wide(&path[..(size as usize).saturating_sub(1)]);
                let program = PathBuf::from(root).join(r"app\resources\codex.exe");
                if program.is_file() {
                    return Some(program);
                }
            }
        }
    }
    None
}

#[derive(Clone, Debug, PartialEq)]
pub struct Provider {
    pub id: &'static str,
    pub name: &'static str,
    pub images: bool,
    pub exe: PathBuf,
    pub script: Option<PathBuf>,
    pub launcher: bool,
}
impl Provider {
    pub fn unavailable(&self) -> &'static str {
        match self.id {
            "mcode" => "只检测到 MiniMax Code 桌面端。请安装 mcode CLI 并登录后重新检测。",
            "workbuddy" => "只检测到 WorkBuddy 桌面端，未找到配套的 CodeBuddy CLI 或 Node.js。",
            "dsh" => "未找到 DeepSeek Harness 的 dsh 命令行组件。",
            _ => "只检测到 Copilot 启动器，请先在终端完成安装和登录。",
        }
    }
    fn uses_harness_runtime(&self) -> bool {
        self.id == "dsh"
            && self
                .exe
                .parent()
                .is_some_and(|base| self.script.as_ref() == Some(&base.join(installed::DSH_JS)))
    }
    pub fn label(&self) -> String {
        if self.launcher {
            return format!(
                "{} · {}",
                self.name,
                match self.id {
                    "mcode" => "仅桌面端，需 mcode",
                    "workbuddy" => "仅桌面端，缺少 CLI 或 Node.js",
                    "dsh" => "仅桌面端，需 dsh",
                    _ => "启动器，需初始化",
                }
            );
        }
        if self.id == "dsh" {
            return "DeepSeek Harness (DSH) · 文字".to_owned();
        }
        if self.id == "custom" {
            return format!(
                "自定义 · {}",
                self.exe.file_name().unwrap_or_default().to_string_lossy()
            );
        }
        format!(
            "{} · {}",
            self.name,
            if self.images {
                "支持图片"
            } else {
                "文字"
            }
        )
    }
    pub(super) fn command(&self, root: &Path, image: bool) -> Result<Command, String> {
        if self.launcher {
            return Err(self.unavailable().into());
        }
        if image && !self.images {
            return Err(format!(
                "{} 当前只接入了文字，请改用对话或切换支持图片的代理。",
                self.name
            ));
        }
        let bundled = self.uses_harness_runtime();
        if !valid(&self.exe)
            || if bundled {
                !self.exe.parent().is_some_and(installed::dsh_bundle)
            } else {
                self.script.as_ref().is_some_and(|s| !s.is_file())
            }
        {
            return Err("所选代理的程序已变动，请重新检测。".into());
        }
        let mut cmd = Command::new(&self.exe);
        // dsh.cmd 的桌面入口位于 app.asar 中。只传固定参数，提示词不经过批处理。
        if bundled {
            cmd.env("ELECTRON_RUN_AS_NODE", "1")
                .arg("--expose-internals");
        } else {
            cmd.env_remove("ELECTRON_RUN_AS_NODE");
        }
        if let Some(js) = &self.script {
            cmd.arg(js);
        }
        cmd.current_dir(root)
            .env("TEMP", root)
            .env("TMP", root)
            .env("NO_COLOR", "1")
            .env_remove("GONGXUDAO_IMAGE");
        let screen = root.join("screen.png");
        match self.id {
            "codex" => {
                cmd.args(["exec", "-c"])
                    .arg(format!(
                        "sqlite_home=\"{}\"",
                        root.to_string_lossy().replace('\\', "/")
                    ))
                    .args([
                        "--ephemeral",
                        "--skip-git-repo-check",
                        "--sandbox",
                        "read-only",
                        "--ignore-user-config",
                        "--disable",
                        "shell_tool",
                        "--disable",
                        "unified_exec",
                        "--disable",
                        "apps",
                        "--disable",
                        "plugins",
                        "--disable",
                        "hooks",
                        "-c",
                        "web_search=\"disabled\"",
                        "-c",
                        "features.computer_use=false",
                        "--color",
                        "never",
                    ]);
                if image {
                    cmd.arg("--image").arg(screen);
                }
                cmd.args(["--", "-"]);
            }
            "claude" => {
                cmd.args([
                    "-p",
                    "--no-session-persistence",
                    "--tools",
                    "",
                    "--disallowedTools",
                    "*",
                    "--strict-mcp-config",
                    "--output-format",
                    "text",
                ]);
            }
            "copilot" => {
                // Fixed arguments avoid Copilot's @path expansion of arbitrary user text.
                cmd.env_remove("COPILOT_ALLOW_ALL")
                    .env_remove("COPILOT_ASSISTED_APPROVAL")
                    .args([
                        "-p",
                        "请严格遵照随附的 request.txt 中的请求作答。",
                        "-s",
                        "--no-color",
                        "--no-ask-user",
                        "--no-custom-instructions",
                        "--disable-builtin-mcps",
                        "--available-tools=ask_user",
                        "--deny-tool=shell,write,read,url",
                        "--attachment",
                        "request.txt",
                    ]);
                if image {
                    cmd.arg("--attachment").arg(screen);
                }
            }
            "gemini" => {
                let policy = root.join("island.toml");
                std::fs::write(
                    &policy,
                    "[[rule]]\ntoolName = \"*\"\ndecision = \"deny\"\npriority = 999\n",
                )
                .map_err(super::io_error)?;
                cmd.args(["--admin-policy"]).arg(policy).args([
                    "--output-format",
                    "json",
                    "-p",
                    "请按标准输入中的请求作答。",
                ]);
            }
            "dsh" => {
                cmd.args([
                    "headless",
                    "--permission-mode",
                    "read-only",
                    "--approval-policy",
                    "never",
                    "-",
                ]);
            }
            "workbuddy" | "codebuddy" => {
                cmd.args([
                    "--print",
                    "--tools",
                    "",
                    "--permission-mode",
                    "dontAsk",
                    "--strict-mcp-config",
                    "--no-session-persistence",
                    "--output-format",
                    "text",
                ]);
            }
            "bailian" => {
                cmd.args([
                    "text",
                    "chat",
                    "--messages-file",
                    "-",
                    "--quiet",
                    "--output",
                    "json",
                ]);
            }
            "mcode" => {
                cmd.args([
                    "exec",
                    "--input",
                    "-",
                    "--permission",
                    "smart",
                    "--no-ptc",
                    "--max-steps",
                    "1",
                    "--output-last-message",
                    "reply.txt",
                ]);
                if image {
                    cmd.arg("--file").arg(screen);
                }
            }
            "kimi" => {
                cmd.arg("--agent-file").arg(root.join("xuzai.md")).args([
                    "--prompt",
                    "请按本次共序岛请求直接给出一个 JSON 对象。",
                    "--output-format",
                    "text",
                ]);
            }
            "qwen" => {
                cmd.args([
                    "--safe-mode",
                    "--max-tool-calls",
                    "0",
                    "--output-format",
                    "text",
                    "-p",
                    "请仅按标准输入中的共序岛请求作答。",
                ]);
            }
            "qoder" => {
                cmd.args([
                    "-p",
                    "--tools",
                    "",
                    "--strict-mcp-config",
                    "--no-session-persistence",
                    "--output-format",
                    "text",
                ]);
            }
            "trae" => {
                cmd.args([
                    "exec",
                    "--sandbox",
                    "read-only",
                    "--ephemeral",
                    "--skip-git-repo-check",
                    "--output-last-message",
                    "reply.txt",
                    "-",
                ]);
            }
            "custom" => {
                if image {
                    cmd.env("GONGXUDAO_IMAGE", screen);
                }
            }
            _ => return Err("未知代理类型".into()),
        }
        Ok(cmd)
    }
}

pub(super) fn valid(p: &Path) -> bool {
    p.is_absolute() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && p.is_file()
}
fn override_path(name: &str) -> Option<PathBuf> {
    let p = PathBuf::from(env::var_os(name)?);
    valid(&p).then_some(p)
}
fn probe(
    dirs: &[PathBuf],
    id: &'static str,
    name: &'static str,
    npm: &str,
    images: bool,
) -> Option<Provider> {
    let base = |exe| Provider {
        id,
        name,
        exe,
        script: None,
        images,
        launcher: false,
    };
    let mut launcher = None;
    for d in dirs {
        let p = d.join(format!("{id}.exe"));
        if valid(&p) {
            let mut found = base(p);
            if id == "copilot"
                && d.file_name()
                    .is_some_and(|n| n.eq_ignore_ascii_case("copilot-shim"))
            {
                found.launcher = true;
                launcher = Some(found);
                continue;
            }
            return Some(found);
        }
        // Resolve known npm launchers to node + its published entry point. Never evaluate a shim.
        if !d.join(format!("{id}.cmd")).is_file() {
            continue;
        }
        let script = d.join("node_modules").join(npm);
        if !script.is_file() {
            continue;
        }
        let node = std::iter::once(d)
            .chain(dirs)
            .map(|p| p.join("node.exe"))
            .find(|p| valid(p));
        if let Some(node) = node {
            return Some(Provider {
                script: Some(script),
                ..base(node)
            });
        }
    }
    launcher
}

pub fn detect() -> Vec<Provider> {
    let mut dirs: Vec<_> = env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .filter(|d| d.is_absolute() && !d.to_string_lossy().starts_with(r"\\"))
        .collect();
    for (key, sub) in [
        ("APPDATA", "npm"),
        ("USERPROFILE", r".local\bin"),
        ("USERPROFILE", r"scoop\shims"),
        ("USERPROFILE", r".bun\bin"),
        ("USERPROFILE", r".kimi\bin"),
        ("USERPROFILE", r".qoder\bin"),
        ("USERPROFILE", r".trae\bin"),
        ("LOCALAPPDATA", r"pnpm"),
        ("LOCALAPPDATA", r"Microsoft\WinGet\Links"),
        ("ProgramFiles", "nodejs"),
    ] {
        if let Some(path) = env::var_os(key) {
            let d = PathBuf::from(path).join(sub);
            if d.is_absolute() && !dirs.contains(&d) {
                dirs.push(d);
            }
        }
    }
    let mut result = Vec::new();
    if let Some(exe) = override_path("GONGXUDAO_AGENT_EXE") {
        result.push(Provider {
            id: "custom",
            name: "自定义代理",
            exe,
            script: None,
            images: true,
            launcher: false,
        })
    }
    let codex = |exe| Provider {
        id: "codex",
        name: "Codex CLI",
        exe,
        script: None,
        images: true,
        launcher: false,
    };
    let cx = if env::var_os("GONGXUDAO_CODEX_EXE").is_some() {
        override_path("GONGXUDAO_CODEX_EXE").map(codex)
    } else {
        probe(
            &dirs,
            "codex",
            "Codex CLI",
            "@openai/codex/bin/codex.js",
            true,
        )
        .or_else(|| desktop_cli().map(codex))
    };
    result.extend(cx);
    result.extend(probe(
        &dirs,
        "claude",
        "Claude Code",
        "@anthropic-ai/claude-code/cli.js",
        false,
    ));
    result.extend(probe(
        &dirs,
        "gemini",
        "Gemini CLI",
        "@google/gemini-cli/dist/index.js",
        false,
    ));
    result.extend(probe(
        &dirs,
        "copilot",
        "GitHub Copilot CLI",
        "@github/copilot/npm-loader.js",
        true,
    ));
    installed::extend(&mut result, &dirs);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inventory_never_runs_shims_and_prefers_complete_cli() {
        let tmp = tempfile::tempdir().unwrap();
        let shim = tmp.path().join("copilot-shim");
        std::fs::create_dir(&shim).unwrap();
        std::fs::write(shim.join("copilot.exe"), []).unwrap();
        let find = |dirs: &[PathBuf]| {
            probe(
                dirs,
                "copilot",
                "Copilot",
                "@github/copilot/npm-loader.js",
                true,
            )
            .unwrap()
        };
        let first = find(std::slice::from_ref(&shim));
        assert!(first.launcher);
        assert!(first.command(tmp.path(), false).is_err());
        std::fs::write(tmp.path().join("copilot.exe"), []).unwrap();
        assert!(!find(&[shim, tmp.path().into()]).launcher);
        std::fs::write(tmp.path().join("codex.cmd"), "exit 1").unwrap();
        assert!(probe(&[tmp.path().into()], "codex", "Codex", "bad.js", true).is_none());
    }
    #[test]
    fn all_providers_are_direct_and_image_is_explicit() {
        let tmp = tempfile::tempdir().unwrap();
        for id in ["codex", "claude", "gemini", "copilot", "custom"] {
            let p = Provider {
                id,
                name: id,
                exe: env::current_exe().unwrap(),
                script: None,
                images: !matches!(id, "claude" | "gemini"),
                launcher: false,
            };
            let cmd = p.command(tmp.path(), false).unwrap();
            assert!(!cmd
                .get_args()
                .any(|a| a.to_string_lossy().contains("screen.png")));
            assert_eq!(p.command(tmp.path(), true).is_ok(), p.images);
        }
    }
}
