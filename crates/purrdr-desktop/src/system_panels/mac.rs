use std::cell::Cell;

use async_channel::{Receiver, Sender, bounded};
use block2::RcBlock;
use gpui_kit::Window;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol as _};
use objc2::{AnyThread as _, DefinedClass as _, MainThreadMarker, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility as _, NSAlert, NSAlertFirstButtonReturn, NSButton, NSColor,
    NSControlStateValueOn, NSFont, NSFontAttributeName, NSForegroundColorAttributeName, NSMenu,
    NSMenuItem, NSView,
};
use objc2_foundation::{
    NSMutableAttributedString, NSPoint, NSRange, NSRunLoop, NSSize, NSString, ns_string,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use super::{MenuLine, MenuPlace, Question, SystemPanels};

pub struct AppKit;

struct Picked {
    line: Cell<Option<usize>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "PurrdrMenuTarget"]
    #[ivars = Picked]
    struct MenuTarget;

    impl MenuTarget {
        #[unsafe(method(pick:))]
        fn pick(&self, item: &NSMenuItem) {
            self.ivars().line.set(usize::try_from(item.tag()).ok());
        }
    }
);

impl MenuTarget {
    fn new() -> Retained<Self> {
        let this = Self::alloc().set_ivars(Picked {
            line: Cell::new(None),
        });
        unsafe { msg_send![super(this), init] }
    }
}

impl SystemPanels for AppKit {
    fn menu(&self, lines: &[MenuLine], place: MenuPlace, window: &Window) -> Receiver<usize> {
        let (picked, answer) = bounded(1);
        if let Some(view) = view_of(window) {
            let lines = lines.to_vec();
            on_the_run_loop(move |main_thread| {
                if let Some(line) = track(&lines, place, &view, main_thread) {
                    picked.try_send(line).ok();
                }
            });
        }
        answer
    }

    fn ask(&self, question: &Question, window: &Window) -> Receiver<bool> {
        let (told, answer) = bounded(1);
        if let Some(view) = view_of(window) {
            let question = question.clone();
            on_the_run_loop(move |main_thread| {
                show_alert(&question, &view, told.clone(), main_thread);
            });
        }
        answer
    }
}

fn view_of(window: &Window) -> Option<Retained<NSView>> {
    MainThreadMarker::new()?;
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return None;
    };
    unsafe { Retained::retain(handle.ns_view.as_ptr().cast()) }
}

fn on_the_run_loop(run: impl FnOnce(MainThreadMarker) + 'static) {
    let run = Cell::new(Some(run));
    let block = RcBlock::new(move || {
        if let (Some(run), Some(main_thread)) = (run.take(), MainThreadMarker::new()) {
            run(main_thread);
        }
    });
    unsafe { NSRunLoop::mainRunLoop().performBlock(&block) };
}

fn track(
    lines: &[MenuLine],
    place: MenuPlace,
    view: &NSView,
    main_thread: MainThreadMarker,
) -> Option<usize> {
    let target = MenuTarget::new();
    let menu = NSMenu::new(main_thread);
    menu.setAutoenablesItems(false);
    menu.setMinimumWidth(f64::from(place.least_width.as_f32()));
    let mut checked = None;
    for (index, line) in lines.iter().enumerate() {
        let item = item(index, line, &target, main_thread);
        if matches!(line, MenuLine::Choice { is_checked, .. } if *is_checked) {
            checked = Some(item.clone());
        }
        menu.addItem(&item);
    }
    let there = checked.filter(|_| place.puts_checked_there);
    let (x, y) = (place.at.x.as_f32(), place.at.y.as_f32());
    let y = view.bounds().size.height - f64::from(y);
    let at = NSPoint::new(f64::from(x), y);
    menu.popUpMenuPositioningItem_atLocation_inView(there.as_deref(), at, Some(view));
    target.ivars().line.get()
}

fn item(
    index: usize,
    line: &MenuLine,
    target: &MenuTarget,
    main_thread: MainThreadMarker,
) -> Retained<NSMenuItem> {
    let (name, detail, is_checked, is_disabled) = match line {
        MenuLine::Separator => return NSMenuItem::separatorItem(main_thread),
        MenuLine::Heading(name) => {
            return NSMenuItem::sectionHeaderWithTitle(&NSString::from_str(name), main_thread);
        }
        MenuLine::Choice {
            name,
            detail,
            is_checked,
            is_disabled,
        } => (name, detail, *is_checked, *is_disabled),
    };
    let item = NSMenuItem::new(main_thread);
    item.setTitle(&NSString::from_str(name));
    if let Some(detail) = detail {
        if item.respondsToSelector(sel!(setSubtitle:)) {
            item.setSubtitle(Some(&NSString::from_str(detail)));
        } else {
            item.setAttributedTitle(Some(&in_two_lines(name, detail)));
        }
    }
    item.setEnabled(!is_disabled);
    if is_checked {
        item.setState(NSControlStateValueOn);
    }
    if !is_disabled {
        item.setTag(isize::try_from(index).unwrap_or(-1));
        let target: &AnyObject = target;
        unsafe {
            item.setTarget(Some(target));
            item.setAction(Some(sel!(pick:)));
        }
    }
    item
}

fn in_two_lines(name: &str, detail: &str) -> Retained<NSMutableAttributedString> {
    let (name, detail) = (NSString::from_str(name), NSString::from_str(detail));
    let written = NSString::from_str(&format!("{name}\n{detail}"));
    let shown =
        NSMutableAttributedString::initWithString(NSMutableAttributedString::alloc(), &written);
    let first = NSRange::new(0, name.length());
    let second = NSRange::new(name.length() + 1, detail.length());
    unsafe {
        shown.addAttribute_value_range(NSFontAttributeName, &NSFont::menuFontOfSize(0.), first);
        let small = NSFont::menuFontOfSize(NSFont::smallSystemFontSize());
        shown.addAttribute_value_range(NSFontAttributeName, &small, second);
        let quiet = NSColor::secondaryLabelColor();
        shown.addAttribute_value_range(NSForegroundColorAttributeName, &quiet, second);
    }
    shown
}

fn show_alert(
    question: &Question,
    view: &NSView,
    told: Sender<bool>,
    main_thread: MainThreadMarker,
) {
    let Some(window) = view.window() else {
        return;
    };
    let alert = NSAlert::new(main_thread);
    alert.setMessageText(&NSString::from_str(&question.title));
    alert.setInformativeText(&NSString::from_str(&question.told));
    match &question.no {
        Some(no) => {
            let yes = alert.addButtonWithTitle(&NSString::from_str(&question.yes));
            if question.is_destructive {
                yes.setHasDestructiveAction(true);
                yes.setKeyEquivalent(ns_string!(""));
            }
            let no = alert.addButtonWithTitle(&NSString::from_str(no));
            no.setKeyEquivalent(ns_string!("\u{1b}"));
        }
        None => only_button(&alert, &question.yes, main_thread),
    }
    let answered = RcBlock::new(move |button| {
        told.try_send(button == NSAlertFirstButtonReturn).ok();
    });
    alert.beginSheetModalForWindow_completionHandler(&window, Some(&answered));
}

pub fn only_button(alert: &NSAlert, name: &str, main_thread: MainThreadMarker) {
    let button = alert.addButtonWithTitle(&NSString::from_str(name));
    let escape = unsafe {
        NSButton::buttonWithTitle_target_action(
            ns_string!(""),
            Some(&button),
            Some(sel!(performClick:)),
            main_thread,
        )
    };
    escape.setKeyEquivalent(ns_string!("\u{1b}"));
    escape.setTransparent(true);
    escape.setRefusesFirstResponder(true);
    escape.setAccessibilityElement(false);
    escape.setFrameSize(NSSize::ZERO);
    if let Some(content) = alert.window().contentView() {
        content.addSubview(&escape);
    }
}
