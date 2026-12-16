//! Read-only capability probe. It never asks for access or prints message text.
use windows::{
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_SINGLETHREADED},
    UI::Notifications::{Management::UserNotificationListener, NotificationKinds},
};
fn main() -> windows::core::Result<()> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
    }
    let result = (|| {
        let listener = UserNotificationListener::Current()?;
        let access = listener.GetAccessStatus()?;
        println!("access={}", access.0);
        if access.0 == 1 {
            match listener
                .GetNotificationsAsync(NotificationKinds::Toast)?
                .get()
            {
                Ok(items) => println!("count={}", items.Size()?),
                Err(error) => println!("read_hresult={:?}", error.code()),
            }
        }
        Ok(())
    })();
    unsafe {
        RoUninitialize();
    }
    result
}
