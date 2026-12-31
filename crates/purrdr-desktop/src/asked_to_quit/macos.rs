use std::cell::OnceCell;

use gpui_kit::App;
use objc2::ffi::class_addMethod;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{MainThreadMarker, msg_send, sel};
use objc2_app_kit::{NSApplication, NSApplicationTerminateReply};
use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager};

use crate::quit_requests::{QuitAskedBy, QuitRequests};

const REASON: u32 = u32::from_be_bytes(*b"why?");

thread_local! {
    static REQUESTS: OnceCell<QuitRequests> = const { OnceCell::new() };
}

type ShouldTerminate =
    extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject) -> NSApplicationTerminateReply;

pub fn quit_when_asked(cx: &mut App) {
    let Some(on_main) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(on_main);
    let delegate: Option<&AnyObject> = unsafe { msg_send![&app, delegate] };
    let answers = delegate.is_some_and(|delegate| answer_in(delegate.class()));
    if !answers {
        eprintln!(
            "Purrdr can’t ask before quitting from the Dock / 從 Dock 結束 Purrdr 時不會先詢問"
        );
        return;
    }
    let requests = QuitRequests::new(cx);
    REQUESTS.with(|kept| kept.set(requests).ok());
}

fn answer_in(delegate: &AnyClass) -> bool {
    let answer: ShouldTerminate = should_terminate;
    unsafe {
        let answer = std::mem::transmute::<ShouldTerminate, Imp>(answer);
        class_addMethod(
            std::ptr::from_ref(delegate).cast_mut(),
            sel!(applicationShouldTerminate:),
            answer,
            c"Q@:@".as_ptr(),
        )
        .as_bool()
    }
}

extern "C-unwind" fn should_terminate(
    _: &AnyObject,
    _: Sel,
    _: *mut AnyObject,
) -> NSApplicationTerminateReply {
    let event = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent();
    let by = asked_by(event.as_deref());
    let may_quit = REQUESTS.with(|kept| kept.get().is_none_or(|requests| requests.may_quit(by)));
    match may_quit {
        true => NSApplicationTerminateReply::TerminateNow,
        false => NSApplicationTerminateReply::TerminateCancel,
    }
}

fn asked_by(event: Option<&NSAppleEventDescriptor>) -> QuitAskedBy {
    let has_reason = event.is_some_and(|event| {
        let reason = event.attributeDescriptorForKeyword(REASON);
        reason
            .or_else(|| event.paramDescriptorForKeyword(REASON))
            .is_some()
    });
    match has_reason {
        true => QuitAskedBy::System,
        false => QuitAskedBy::Person,
    }
}

#[cfg(test)]
mod tests {
    use objc2::rc::Retained;
    use objc2::runtime::{ClassBuilder, NSObject};
    use objc2::{ClassType as _, class};

    use super::*;

    fn asked_for(reason: Option<&[u8; 4]>) -> Retained<NSAppleEventDescriptor> {
        const CORE: u32 = u32::from_be_bytes(*b"aevt");
        const QUIT: u32 = u32::from_be_bytes(*b"quit");
        let event = NSAppleEventDescriptor::appleEventWithEventClass_eventID_targetDescriptor_returnID_transactionID(
            CORE, QUIT, None, -1, 0,
        );
        if let Some(reason) = reason {
            let reason = u32::from_be_bytes(*reason);
            let reason = NSAppleEventDescriptor::descriptorWithEnumCode(reason);
            event.setAttributeDescriptor_forKeyword(&reason, REASON);
        }
        event
    }

    #[test]
    fn signing_out_and_shutting_down_are_the_system_asking() {
        for reason in [b"rlgo", b"shut", b"rest", b"quia"] {
            assert_eq!(
                asked_by(Some(&asked_for(Some(reason)))),
                QuitAskedBy::System
            );
        }
    }

    #[test]
    fn the_reason_may_come_as_a_parameter() {
        let event = asked_for(None);
        let reason = u32::from_be_bytes(*b"rlgo");
        let reason = NSAppleEventDescriptor::descriptorWithEnumCode(reason);
        event.setParamDescriptor_forKeyword(&reason, REASON);
        assert_eq!(asked_by(Some(&event)), QuitAskedBy::System);
    }

    #[test]
    fn the_dock_and_the_menu_are_a_person_asking() {
        assert_eq!(asked_by(Some(&asked_for(None))), QuitAskedBy::Person);
        assert_eq!(asked_by(None), QuitAskedBy::Person);
    }

    #[test]
    fn the_application_answers_whether_it_may_quit() {
        let delegate = ClassBuilder::new(c"PurrdrTestDelegate", NSObject::class());
        let delegate = delegate.expect("還沒有這個類別").register();
        assert!(answer_in(delegate));
        assert!(delegate.responds_to(sel!(applicationShouldTerminate:)));
        assert!(!class!(NSObject).responds_to(sel!(applicationShouldTerminate:)));
    }
}
