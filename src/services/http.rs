//! 外部服务的 HTTPS GET：会话、连接、请求与读取都带超时和取消检查。
//!
//! 天气与地名共用同一套 WinHTTP 流程。调用方只提供主机、路径、User-Agent、
//! 取消标志与响应上限，不关心句柄生命周期与超时细节。
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use windows_sys::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);
impl Handle {
    fn checked(handle: *mut c_void) -> Result<Self, String> {
        if handle.is_null() {
            Err(error())
        } else {
            Ok(Self(handle))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}

fn error() -> String {
    format!(
        "网络请求失败，请检查网络后重试（{}）",
        std::io::Error::last_os_error()
    )
}

/// 取回完整响应体。超时、取消、非 200 与超出 `limit` 都返回错误。
pub(crate) fn get(
    host: &str,
    path: &str,
    agent: &str,
    cancel: &AtomicBool,
    limit: usize,
) -> Result<Vec<u8>, String> {
    unsafe {
        let session = Handle::checked(WinHttpOpen(
            crate::wide(agent).as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        if WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 5000) == 0 {
            return Err(error());
        }
        let connection = Handle::checked(WinHttpConnect(
            session.0,
            crate::wide(host).as_ptr(),
            443,
            0,
        ))?;
        let request = Handle::checked(WinHttpOpenRequest(
            connection.0,
            crate::wide("GET").as_ptr(),
            crate::wide(path).as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        if cancel.load(Ordering::Relaxed) {
            return Err("请求已取消".into());
        }
        if WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(request.0, null_mut()) == 0
        {
            return Err(error());
        }
        let mut status = 0u32;
        let mut size = 4u32;
        if WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut status as *mut u32).cast(),
            &mut size,
            null_mut(),
        ) == 0
        {
            return Err(error());
        }
        if status != 200 {
            return Err(format!("服务暂不可用（HTTP {status}），请稍后重试"));
        }
        let mut result = Vec::new();
        let mut chunk = [0u8; 4096];
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if cancel.load(Ordering::Relaxed) || Instant::now() >= deadline {
                return Err("请求超时或已取消".into());
            }
            let mut read = 0;
            if WinHttpReadData(
                request.0,
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                &mut read,
            ) == 0
            {
                return Err(error());
            }
            if read == 0 {
                return Ok(result);
            }
            if result.len() + read as usize > limit {
                return Err("服务返回的数据过大".into());
            }
            result.extend_from_slice(&chunk[..read as usize]);
        }
    }
}
