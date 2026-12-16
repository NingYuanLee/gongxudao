//! A temporary, clearly named sender for the opt-in live notification test.
//! Only its own Start-menu link and own emitted toast are removed at cleanup.
use std::path::PathBuf;
use windows::{
    core::{h, Interface, PCWSTR, PROPVARIANT},
    Data::Xml::Dom::XmlDocument,
    Win32::{
        System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER},
        UI::Shell::{
            IShellLinkW,
            PropertiesSystem::{IPropertyStore, PROPERTYKEY},
            ShellLink,
        },
    },
    UI::Notifications::{ToastNotification, ToastNotificationManager},
};
pub const APP_ID: &str = "Gongxudao.SystemNotificationProbe";
pub const TITLE: &str = "灵栖系统通知验证";
pub struct Probe {
    path: PathBuf,
}
impl Probe {
    pub fn new() -> windows::core::Result<Self> {
        unsafe {
            let path = PathBuf::from(std::env::var_os("APPDATA").unwrap())
                .join("Microsoft/Windows/Start Menu/Programs/Gongxudao Notification Probe.lnk");
            if path.exists() {
                return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                    0x80070050u32 as i32,
                )));
            }
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            let program = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
                .join("Programs/Gongxudao/gongxudao.exe");
            let target: Vec<u16> = program
                .as_os_str()
                .to_string_lossy()
                .encode_utf16()
                .chain(Some(0))
                .collect();
            link.SetPath(PCWSTR(target.as_ptr()))?;
            let store: IPropertyStore = link.cast()?;
            let key = PROPERTYKEY {
                fmtid: windows::core::GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
                pid: 5,
            };
            store.SetValue(&key, &PROPVARIANT::from(APP_ID))?;
            store.Commit()?;
            let persist: IPersistFile = link.cast()?;
            let name: Vec<u16> = path
                .as_os_str()
                .to_string_lossy()
                .encode_utf16()
                .chain(Some(0))
                .collect();
            persist.Save(PCWSTR(name.as_ptr()), true)?;
            Ok(Self { path })
        }
    }
    pub fn show(&self) -> windows::core::Result<()> {
        let xml = XmlDocument::new()?;
        xml.LoadXml(h!("<toast><visual><binding template='ToastGeneric'><text>灵栖系统通知验证</text><text>这是一条由 Windows 通知中心传入的测试消息。</text></binding></visual><audio silent='true'/></toast>"))?;
        let toast = ToastNotification::CreateToastNotification(&xml)?;
        ToastNotificationManager::CreateToastNotifierWithId(&APP_ID.into())?.Show(&toast)
    }
    pub fn remove(&self) -> windows::core::Result<()> {
        use windows::UI::Notifications::{Management::UserNotificationListener, NotificationKinds};
        let listener = UserNotificationListener::Current()?;
        let items = listener
            .GetNotificationsAsync(NotificationKinds::Toast)?
            .get()?;
        for n in &items {
            if n.AppInfo()?.AppUserModelId()? == APP_ID {
                listener.RemoveNotification(n.Id()?)?;
            }
        }
        Ok(())
    }
}
impl Drop for Probe {
    fn drop(&mut self) {
        let _ = self.remove();
        let _ = std::fs::remove_file(&self.path);
    }
}
