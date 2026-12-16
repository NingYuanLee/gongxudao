//! 进程入口：声明模块、暴露两个全局小工具，并启动主岛的消息循环。
#![windows_subsystem = "windows"]

mod commands;
mod config;
mod icons;
mod island;
mod notify;
mod pet;
mod services;
mod shell;

pub(crate) fn region_debug_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| {
        std::env::args_os()
            .skip(1)
            .any(|arg| arg == "--debug-regions")
    })
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

fn main() {
    if let Err(error) = island::run() {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
                std::ptr::null_mut(),
                wide(&error).as_ptr(),
                wide("共序岛").as_ptr(),
                0x10,
            );
        }
    }
}
