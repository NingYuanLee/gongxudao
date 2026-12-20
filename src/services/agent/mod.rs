//! 本机代理执行器。输入、截图和输出各自隔离，取消时一并终止子进程。
mod dialogue;
mod installed;
pub(crate) use installed::short as provider_short;
mod provider;
use crate::services::screen::Frame;
pub use dialogue::{decode, prompt, Response, Scope};
pub use provider::{detect, Provider};
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Seek, Write},
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::JobObjects::*,
};

fn io_error(e: io::Error) -> String {
    format!("本机代理调用失败。{e}")
}

struct Job(HANDLE);
impl Job {
    fn contain(child: &Child) -> Result<Self, String> {
        unsafe {
            let job = Self(CreateJobObjectW(std::ptr::null(), std::ptr::null()));
            if job.0.is_null() {
                return Err(io_error(io::Error::last_os_error()));
            }
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of_val(&info) as u32,
            ) == 0
                || AssignProcessToJobObject(job.0, child.as_raw_handle()) == 0
            {
                return Err(io_error(io::Error::last_os_error()));
            }
            Ok(job)
        }
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

pub fn ask(
    provider: &Provider,
    frame: Option<&Frame>,
    prompt: &str,
    cancel: &AtomicBool,
) -> Result<String, String> {
    if cancel.load(Ordering::Acquire) {
        return Err("本次请求已停止。".into());
    }
    if frame.is_some() && !provider.images {
        return Err("所选代理不支持图片输入。".into());
    }
    let mut roots = vec![env::temp_dir()];
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        roots.push(PathBuf::from(local).join("Gongxudao").join("Cache"));
    }
    if let Ok(program) = env::current_exe() {
        if let Some(parent) = program.parent() {
            roots.push(parent.to_owned());
        }
    }
    let RequestFiles {
        dir,
        mut answer,
        errors,
        mut input,
    } = prepare_request(
        &roots,
        &frame.map(Frame::png).transpose()?.unwrap_or_default(),
    )?;
    let mut command = provider.command(dir.path(), frame.is_some())?;
    if provider.id == "kimi" {
        // 用本次调用的无工具角色文件承载上下文，避免把私人文字放进进程命令行。
        let body = format!(
            "---\nname: xuzai\ndescription: 共序岛对话\ntools: []\nsubagents: []\n---\n{}",
            prompt.replace('$', "\\u0024")
        );
        fs::write(dir.path().join("xuzai.md"), body).map_err(io_error)?;
        command.stdin(Stdio::null());
    } else if provider.id == "copilot" {
        fs::write(dir.path().join("request.txt"), prompt.as_bytes()).map_err(io_error)?;
        command.stdin(Stdio::null());
    } else {
        if provider.id == "bailian" {
            let messages = serde_json::json!([{"role":"user","content":prompt}]);
            serde_json::to_writer(&mut input, &messages).map_err(|_| "无法准备百炼的输入。")?;
        } else {
            input.write_all(prompt.as_bytes()).map_err(io_error)?;
        }
        input.rewind().map_err(io_error)?;
        command.stdin(input);
    }
    if cancel.load(Ordering::Acquire) {
        return Err("本次请求已停止。".into());
    }
    let mut child = command
        .creation_flags(0x08000000)
        .stdout(answer.try_clone().map_err(io_error)?)
        .stderr(errors.try_clone().map_err(io_error)?)
        .spawn()
        .map_err(|e| format!("无法启动 {}。{e}", provider.name))?;
    let job = match Job::contain(&child) {
        Ok(job) => job,
        Err(e) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
    };
    let start = Instant::now();
    let status = loop {
        let reason = match child.try_wait() {
            Ok(Some(status)) => break status,
            Err(e) => io_error(e),
            Ok(None) if cancel.load(Ordering::Acquire) => "本次请求已停止。".into(),
            Ok(None) if start.elapsed() > Duration::from_secs(180) => {
                "代理等待超过 3 分钟，请重试。".into()
            }
            Ok(None)
                if answer.metadata().is_ok_and(|m| m.len() > 1024 * 1024)
                    || errors.metadata().is_ok_and(|m| m.len() > 8 * 1024 * 1024) =>
            {
                "代理输出过长，已停止。".into()
            }
            Ok(None) => {
                thread::sleep(Duration::from_millis(75));
                continue;
            }
        };
        drop(job);
        let _ = child.kill();
        let _ = child.wait();
        return Err(reason);
    };
    drop(job);
    if cancel.load(Ordering::Acquire) {
        return Err("本次请求已停止。".into());
    }
    if !status.success() {
        // Diagnostic output can include the full prompt, private data or credentials. Do not echo it.
        return Err(format!(
            "{} 未完成请求（{}）。请检查登录、网络及命令行版本。",
            provider.name,
            status
                .code()
                .map(|c| c.to_string())
                .unwrap_or_else(|| "已退出".into())
        ));
    }
    if matches!(provider.id, "mcode" | "trae") {
        let path = dir.path().join("reply.txt");
        if !path
            .symlink_metadata()
            .is_ok_and(|m| m.file_type().is_file())
        {
            return Err(format!("{} 没有写入有效回答。", provider.name));
        }
        return read_answer(&mut File::open(path).map_err(io_error)?);
    }
    let output = read_answer(&mut answer)?;
    if provider.id == "kimi" {
        return Ok(output
            .strip_prefix("• ")
            .unwrap_or(&output)
            .trim()
            .to_string());
    }
    if provider.id == "gemini" {
        let v: serde_json::Value =
            serde_json::from_str(&output).map_err(|_| "Gemini CLI 未返回有效 JSON。")?;
        return v["response"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .ok_or_else(|| "Gemini CLI 未返回回答。".into());
    }
    Ok(output)
}

struct RequestFiles {
    input: File,
    answer: File,
    errors: File,
    dir: tempfile::TempDir,
}

impl RequestFiles {
    fn create(root: &Path, png: &[u8]) -> io::Result<Self> {
        fs::create_dir_all(root)?;
        let dir = tempfile::Builder::new()
            .prefix("gongxudao-agent-")
            .tempdir_in(root)?;
        if !png.is_empty() {
            fs::write(dir.path().join("screen.png"), png)?;
        }
        Ok(Self {
            input: tempfile::tempfile_in(dir.path())?,
            answer: tempfile::tempfile_in(dir.path())?,
            errors: tempfile::tempfile_in(dir.path())?,
            dir,
        })
    }
}

fn prepare_request(roots: &[PathBuf], png: &[u8]) -> Result<RequestFiles, String> {
    let mut failures = Vec::new();
    for root in roots.iter().filter(|p| p.is_absolute()) {
        match RequestFiles::create(root, png) {
            Ok(files) => return Ok(files),
            Err(e) => failures.push(format!("{} — {e}", root.display())),
        }
    }
    Err(format!(
        "无法准备本次请求。请将共序岛放在当前用户可写的本机目录后重试。\r\n{}",
        failures.join("\r\n")
    ))
}

fn read_answer(answer: &mut File) -> Result<String, String> {
    answer.rewind().map_err(io_error)?;
    let mut result = String::new();
    if answer.metadata().map_err(io_error)?.len() > 1024 * 1024 {
        return Err("代理输出过长。".into());
    }
    answer
        .take(1024 * 1024)
        .read_to_string(&mut result)
        .map_err(io_error)?;
    if result.trim().is_empty() {
        return Err("代理未返回回答，请重试。".into());
    }
    Ok(result.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "uses the signed-in CLI and sends a synthetic image to the model"]
    fn live_synthetic_image() {
        let frame = Frame {
            width: 128,
            height: 128,
            bgra: [0, 0, 255, 255].repeat(128 * 128),
        };
        let provider = detect().into_iter().find(|p| p.id == "codex").unwrap();
        let reply = ask(
            &provider,
            Some(&frame),
            "这幅纯色图是什么颜色？请只回答中文颜色名称。",
            &AtomicBool::new(false),
        )
        .unwrap();
        assert!(reply.contains('红'), "unexpected reply: {reply}");
    }

    #[test]
    fn unavailable_temp_uses_next_root_and_removes_request_files() {
        let scratch = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
        let unusable = scratch.path().join("not-a-directory");
        fs::write(&unusable, b"existing file").unwrap();
        let writable = scratch.path().join("cache");
        let files = prepare_request(&[unusable.clone(), writable.clone()], b"test image").unwrap();
        assert!(files.dir.path().starts_with(&writable));
        assert_eq!(
            fs::read(files.dir.path().join("screen.png")).unwrap(),
            b"test image"
        );
        drop(files);
        assert_eq!(fs::read_dir(writable).unwrap().count(), 0);
        assert_eq!(fs::read(&unusable).unwrap(), b"existing file");
        assert!(prepare_request(&[unusable], b"image")
            .err()
            .unwrap()
            .contains("无法准备本次请求"));
    }
}
