use gpui_kit::{App, Window};

#[cfg(target_os = "windows")]
pub fn cancel_composition(window: &Window, cx: &App) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Input::Ime::{
        CPS_CANCEL, ImmGetContext, ImmNotifyIME, ImmReleaseContext, NI_COMPOSITIONSTR,
    };

    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    let window = handle.hwnd.get();
    cx.spawn(async move |_| {
        let window = HWND(window as *mut _);
        unsafe {
            let context = ImmGetContext(window);
            if context.is_invalid() {
                return;
            }
            let _ = ImmNotifyIME(context, NI_COMPOSITIONSTR, CPS_CANCEL, 0);
            let _ = ImmReleaseContext(window, context);
        }
    })
    .detach();
}

#[cfg(not(target_os = "windows"))]
pub fn cancel_composition(_: &Window, _: &App) {}
