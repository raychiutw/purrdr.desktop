#[cfg(target_os = "macos")]
pub fn show(text: &str) {
    use objc2_app_kit::{NSAlert, NSApplication};
    use objc2_foundation::{MainThreadMarker, NSString};

    let Some(main_thread) = MainThreadMarker::new() else {
        return;
    };
    NSApplication::sharedApplication(main_thread).activate();
    let alert = NSAlert::new(main_thread);
    alert.setMessageText(&NSString::from_str("Purrdr"));
    alert.setInformativeText(&NSString::from_str(text));
    alert.runModal();
}

#[cfg(target_os = "windows")]
pub fn show(text: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{
        MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MessageBoxW,
    };
    use windows::core::{HSTRING, w};

    let text = HSTRING::from(text);
    unsafe {
        MessageBoxW(
            None,
            &text,
            w!("Purrdr"),
            MB_OK | MB_ICONWARNING | MB_SETFOREGROUND,
        );
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn show(text: &str) {
    eprintln!("{text}");
}

#[cfg(target_os = "windows")]
pub fn let_the_first_one_come_forward() {
    use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};

    unsafe { AllowSetForegroundWindow(ASFW_ANY) }.ok();
}

#[cfg(not(target_os = "windows"))]
pub fn let_the_first_one_come_forward() {}
