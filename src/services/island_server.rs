//! 仅接受同一安装目录中的本机 gxd 客户端。主线程拥有界面和业务状态，管道线程只转发数据。
use super::channel;
use crate::{commands::TOOL_REQUEST, wide};
use serde_json::{json, Value};
use std::{
    fs::File,
    os::windows::io::{AsRawHandle, FromRawHandle},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
        Arc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::*,
    Storage::FileSystem::*,
    System::{Pipes::*, IO::CancelSynchronousIo},
    UI::WindowsAndMessaging::PostMessageW,
};

pub struct Request {
    pub body: Value,
    pub reply: SyncSender<Value>,
    pub expires: std::time::Instant,
}
pub struct Server {
    pub rx: Receiver<Request>,
    closing: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

fn endpoint() -> Result<File, String> {
    let path = wide(&channel::name(std::process::id()));
    unsafe {
        let h = CreateNamedPipeW(
            path.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_REJECT_REMOTE_CLIENTS | PIPE_TYPE_BYTE | PIPE_WAIT,
            1,
            65536,
            65536,
            5000,
            std::ptr::null(),
        );
        if h == INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(File::from_raw_handle(h))
    }
}
fn handle(
    pipe: &mut File,
    owner: isize,
    tx: &SyncSender<Request>,
    closing: &AtomicBool,
) -> Result<Value, String> {
    let body = channel::read(pipe, channel::REQUEST)?;
    let (reply, rx) = mpsc::sync_channel(1);
    tx.try_send(Request {
        body,
        reply,
        expires: std::time::Instant::now() + Duration::from_secs(10),
    })
    .map_err(|_| "主岛正忙。")?;
    unsafe {
        if PostMessageW(owner as HWND, TOOL_REQUEST, 0, 0) == 0 {
            return Err("主岛不可用。".into());
        }
    }
    for _ in 0..900 {
        if closing.load(Ordering::Acquire) {
            break;
        }
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(v) => return Ok(v),
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
    Err("已停止等待，请先确认共序岛的状态再决定是否重试。".into())
}
impl Server {
    pub fn start(window: HWND) -> Result<Self, String> {
        let mut pipe = endpoint()?;
        let owner = window as isize;
        let (tx, rx) = mpsc::sync_channel(2);
        let closing = Arc::new(AtomicBool::new(false));
        let stop = closing.clone();
        let handle = thread::Builder::new()
            .name("gxd-local".to_owned())
            .spawn(move || unsafe {
                let h = pipe.as_raw_handle();
                while !stop.load(Ordering::Acquire) {
                    let ok = ConnectNamedPipe(h, std::ptr::null_mut());
                    if ok == 0 && GetLastError() != ERROR_PIPE_CONNECTED {
                        if stop.load(Ordering::Acquire) {
                            break;
                        }
                        DisconnectNamedPipe(h);
                        continue;
                    }
                    let mut pid = 0u32;
                    if GetNamedPipeClientProcessId(h, &mut pid) != 0
                        && channel::peer(pid, "gxd.exe")
                    {
                        let value = handle(&mut pipe, owner, &tx, &stop)
                            .unwrap_or_else(|e| json!({"ok":false,"error":e}));
                        if let Err(e) = channel::write(&mut pipe, &value, channel::RESPONSE) {
                            let _ = channel::write(&mut pipe, &json!({"ok":false,"error":e}), 1024);
                        }
                        FlushFileBuffers(h);
                    }
                    DisconnectNamedPipe(h);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            rx,
            closing,
            handle: Some(handle),
        })
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.closing.store(true, Ordering::Release);
        if let Some(handle) = self.handle.take() {
            // 覆盖工作线程已读退出标志、尚未进入阻塞调用的极短间隔。
            for _ in 0..40 {
                if handle.is_finished() {
                    let _ = handle.join();
                    return;
                }
                unsafe {
                    CancelSynchronousIo(handle.as_raw_handle());
                }
                thread::sleep(Duration::from_millis(6));
            }
        }
    }
}
