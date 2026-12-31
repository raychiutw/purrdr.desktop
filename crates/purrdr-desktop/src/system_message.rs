use purrdr_desktop_core::{Language, Text};

#[cfg(target_os = "macos")]
pub fn show(text: Text, language: Language) {
    use objc2_app_kit::{NSAlert, NSApplication};
    use objc2_foundation::{MainThreadMarker, NSString};

    use crate::system_panels::only_button;

    let Some(main_thread) = MainThreadMarker::new() else {
        return;
    };
    NSApplication::sharedApplication(main_thread).activate();
    let alert = NSAlert::new(main_thread);
    alert.setMessageText(&NSString::from_str("Purrdr"));
    alert.setInformativeText(&NSString::from_str(text.in_language(language)));
    only_button(&alert, Text::Ok.in_language(language), main_thread);
    alert.runModal();
}

#[cfg(target_os = "windows")]
pub fn show(text: Text, language: Language) {
    use windows::Win32::UI::WindowsAndMessaging::{
        MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MessageBoxW,
    };
    use windows::core::{HSTRING, w};

    let text = HSTRING::from(text.in_language(language));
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
pub fn show(text: Text, language: Language) {
    eprintln!("{}", text.in_language(language));
}

#[cfg(target_os = "windows")]
pub fn let_the_first_one_come_forward() {
    use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};

    unsafe { AllowSetForegroundWindow(ASFW_ANY) }.ok();
}

#[cfg(not(target_os = "windows"))]
pub fn let_the_first_one_come_forward() {}
