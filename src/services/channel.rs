//! 同目录 gxd 与共序岛之间的本机请求。长度前缀限制分配，管道两端各自核对另一进程。
use serde_json::Value;
use std::{
    fs::File,
    io::{Read, Write},
    os::windows::ffi::OsStringExt,
    path::PathBuf,
};
use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::*};

pub const REQUEST: usize = 64 * 1024;
pub const RESPONSE: usize = 12 * 1024 * 1024;
pub fn name(pid: u32) -> String {
    format!(r"\\.\pipe\gongxudao.1.{pid}")
}
pub fn peer(pid: u32, file: &str) -> bool {
    let Ok(own) = std::env::current_exe() else {
        return false;
    };
    let mut buf = vec![0u16; 32768];
    let mut n = buf.len() as u32;
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut n);
        CloseHandle(handle);
        if ok == 0 {
            return false;
        }
    }
    let path = PathBuf::from(std::ffi::OsString::from_wide(&buf[..n as usize]));
    path.to_string_lossy()
        .eq_ignore_ascii_case(&own.with_file_name(file).to_string_lossy())
}
pub fn read(pipe: &mut File, limit: usize) -> Result<Value, String> {
    let mut size = [0u8; 4];
    pipe.read_exact(&mut size)
        .map_err(|_| "共序岛连接已断开。")?;
    let n = u32::from_le_bytes(size) as usize;
    if n == 0 || n > limit {
        return Err("共序岛数据长度超限。".to_owned());
    }
    let mut data = vec![0u8; n];
    pipe.read_exact(&mut data)
        .map_err(|_| "未能读完共序岛数据。")?;
    serde_json::from_slice(&data).map_err(|_| "共序岛数据格式不正确。".into())
}
pub fn write(pipe: &mut File, value: &Value, limit: usize) -> Result<(), String> {
    let data = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    if data.len() > limit {
        return Err("共序岛数据过长，请缩小范围。".into());
    }
    pipe.write_all(&(data.len() as u32).to_le_bytes())
        .and_then(|_| pipe.write_all(&data))
        .map_err(|e| e.to_string())
}
