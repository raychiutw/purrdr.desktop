use std::cell::Cell;

use async_channel::{Receiver, bounded};
use block2::RcBlock;
use gpui_kit::Window;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol as _};
use objc2::{
    AnyThread as _, DefinedClass as _, MainThreadMarker, MainThreadOnly as _, define_class,
    msg_send, sel,
};
use objc2_app_kit::{
    NSAccessibility as _, NSAlert, NSAlertFirstButtonReturn, NSAlertSecondButtonReturn, NSButton,
    NSColor, NSControlStateValueOn, NSFont, NSFontAttributeName, NSForegroundColorAttributeName,
    NSImage, NSLineBreakMode, NSMenu, NSMenuItem, NSMenuItemBadge, NSTextField, NSView,
};
use objc2_foundation::{
    NSMutableAttributedString, NSPoint, NSRange, NSRect, NSRunLoop, NSSize, NSString, ns_string,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::layout::question_list::{BETWEEN, LINE_HEIGHT, LIST_WIDTH};

use super::{Answer, MenuLine, MenuPlace, Question, QuestionList, SystemPanels};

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
                show_alert(&question, None, &view, main_thread, move |answer| {
                    told.try_send(answer == Answer::Yes).ok();
                });
            });
        }
        answer
    }

    fn ask_among_three(
        &self,
        question: &Question,
        other: &str,
        window: &Window,
    ) -> Receiver<Answer> {
        let (told, answer) = bounded(1);
        if let Some(view) = view_of(window) {
            let (question, other) = (question.clone(), other.to_owned());
            on_the_run_loop(move |main_thread| {
                show_alert(&question, Some(&other), &view, main_thread, move |answer| {
                    told.try_send(answer).ok();
                });
            });
        }
        answer
    }
}

pub fn view_of(window: &Window) -> Option<Retained<NSView>> {
    MainThreadMarker::new()?;
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return None;
    };
    unsafe { Retained::retain(handle.ns_view.as_ptr().cast()) }
}

pub fn leave_out_of_window_menu(window: &Window) {
    if let Some(window) = view_of(window).and_then(|view| view.window()) {
        window.setExcludedFromWindowsMenu(true);
    }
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
    let mut y = view.bounds().size.height - f64::from(y);
    if place.opens_above {
        y += menu.size().height;
    }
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
    let (name, detail, mark, is_checked, is_disabled) = match line {
        MenuLine::Separator => return NSMenuItem::separatorItem(main_thread),
        MenuLine::Heading(name) => {
            return NSMenuItem::sectionHeaderWithTitle(&NSString::from_str(name), main_thread);
        }
        MenuLine::Pictured {
            name,
            symbol,
            shows_new_keys,
            is_disabled,
        } => {
            let item = NSMenuItem::new(main_thread);
            item.setTitle(&NSString::from_str(name));
            let symbol = NSString::from_str(symbol);
            let picture =
                NSImage::imageWithSystemSymbolName_accessibilityDescription(&symbol, None);
            item.setImage(picture.as_deref());
            if *shows_new_keys {
                item.setKeyEquivalent(ns_string!("n"));
            }
            can_pick(&item, index, *is_disabled, target);
            return item;
        }
        MenuLine::Choice {
            name,
            detail,
            mark,
            is_checked,
            is_disabled,
        } => (name, detail, mark, *is_checked, *is_disabled),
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
    if let Some(mark) = mark {
        let mark = NSString::from_str(mark);
        if item.respondsToSelector(sel!(setBadge:)) {
            let mark = NSMenuItemBadge::initWithString(NSMenuItemBadge::alloc(), &mark);
            item.setBadge(Some(&mark));
        } else {
            item.setAttributedTitle(Some(&in_two_lines(name, &mark.to_string())));
        }
    }
    if is_checked {
        item.setState(NSControlStateValueOn);
    }
    can_pick(&item, index, is_disabled, target);
    item
}

fn can_pick(item: &NSMenuItem, index: usize, is_disabled: bool, target: &MenuTarget) {
    item.setEnabled(!is_disabled);
    if !is_disabled {
        item.setTag(isize::try_from(index).unwrap_or(-1));
        let target: &AnyObject = target;
        unsafe {
            item.setTarget(Some(target));
            item.setAction(Some(sel!(pick:)));
        }
    }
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
    other: Option<&str>,
    view: &NSView,
    main_thread: MainThreadMarker,
    told: impl Fn(Answer) + 'static,
) {
    let Some(window) = view.window() else {
        return;
    };
    let alert = NSAlert::new(main_thread);
    alert.setMessageText(&NSString::from_str(&question.title));
    alert.setInformativeText(&NSString::from_str(&question.told));
    if let Some(list) = &question.list {
        alert.setAccessoryView(Some(&listed(list, main_thread)));
    }
    match &question.no {
        Some(no) => {
            let yes = alert.addButtonWithTitle(&NSString::from_str(&question.yes));
            if question.is_destructive {
                yes.setHasDestructiveAction(true);
                yes.setKeyEquivalent(ns_string!(""));
            }
            if let Some(other) = other {
                let other = alert.addButtonWithTitle(&NSString::from_str(other));
                other.setHasDestructiveAction(question.is_other_destructive);
            }
            let no = alert.addButtonWithTitle(&NSString::from_str(no));
            no.setKeyEquivalent(ns_string!("\u{1b}"));
        }
        None => only_button(&alert, &question.yes, main_thread),
    }
    let shown = alert.window();
    shown.setPreventsApplicationTerminationWhenModal(false);
    let has_other = other.is_some();
    let answered = RcBlock::new(move |button| {
        told(if button == NSAlertFirstButtonReturn {
            Answer::Yes
        } else if has_other && button == NSAlertSecondButtonReturn {
            Answer::Other
        } else {
            Answer::No
        });
    });
    alert.beginSheetModalForWindow_completionHandler(&window, Some(&answered));
}

fn listed(list: &QuestionList, main_thread: MainThreadMarker) -> Retained<NSView> {
    let lines = u32::try_from(list.rows.len() + 1).unwrap_or(u32::MAX);
    let height = f64::from(lines) * LINE_HEIGHT;
    let shown = NSView::initWithFrame(
        NSView::alloc(main_thread),
        NSRect::new(NSPoint::ZERO, NSSize::new(LIST_WIDTH, height)),
    );
    let mut bottom = height - LINE_HEIGHT;
    let heading = line(&list.heading, main_thread);
    heading.setFont(Some(
        &NSFont::boldSystemFontOfSize(NSFont::systemFontSize()),
    ));
    put(&heading, 0., LIST_WIDTH, bottom, &shown);
    for (name, aside) in &list.rows {
        bottom -= LINE_HEIGHT;
        let aside = line(aside, main_thread);
        aside.setTextColor(Some(&NSColor::secondaryLabelColor()));
        let width = aside.intrinsicContentSize().width.min(LIST_WIDTH / 2.);
        let left = LIST_WIDTH - width;
        put(&line(name, main_thread), 0., left - BETWEEN, bottom, &shown);
        put(&aside, left, width, bottom, &shown);
    }
    shown
}

fn line(text: &str, main_thread: MainThreadMarker) -> Retained<NSTextField> {
    let line = NSTextField::labelWithString(&NSString::from_str(text), main_thread);
    line.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    line
}

fn put(line: &NSTextField, left: f64, width: f64, bottom: f64, view: &NSView) {
    line.setFrame(NSRect::new(
        NSPoint::new(left, bottom),
        NSSize::new(width, LINE_HEIGHT),
    ));
    view.addSubview(line);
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
