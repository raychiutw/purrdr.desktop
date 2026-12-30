use std::rc::Rc;
use std::thread;

use async_channel::{Receiver, bounded};
use gpui_kit::{App, ClipboardItem, Global};
use purrdr_desktop_core::Text;

use crate::app;
use crate::parts::Words;
use crate::system_panels::Question;

pub const PRIVACY_POLICY: &str = "https://raychiutw.github.io/purrdr/privacy/";
pub const SUPPORT: &str = "https://raychiutw.github.io/purrdr/support/";

pub trait Browser {
    fn open(&self, page: &'static str) -> Receiver<bool>;
}

struct Chosen(Rc<dyn Browser>);

struct SystemBrowser;

impl Global for Chosen {}

impl Browser for SystemBrowser {
    fn open(&self, page: &'static str) -> Receiver<bool> {
        let (opened, answer) = bounded(1);
        thread::spawn(move || opened.try_send(open::that(page).is_ok()));
        answer
    }
}

pub fn use_browser(browser: Rc<dyn Browser>, cx: &mut App) {
    cx.set_global(Chosen(browser));
}

pub fn open(page: &'static str, cx: &mut App) {
    let opened = match cx.try_global::<Chosen>() {
        Some(browser) => browser.0.open(page),
        None => SystemBrowser.open(page),
    };
    cx.spawn(async move |cx| {
        if opened.recv().await != Ok(true) {
            cx.update(|cx| tell_the_address(page, cx));
        }
    })
    .detach();
}

pub fn tell_the_address(page: &'static str, cx: &mut App) {
    let words = Words(app::desktop(cx).read(cx).state().language);
    let Some(window) = app::window_in_front(cx) else {
        return app::tell_address_later(page, cx);
    };
    let question = Question::new(
        words.get(Text::CannotOpenWebPage),
        words.about(Text::OpenItYourself, page),
        words.copying(Text::CopyLink, cx),
    );
    let question = question.or(words.get(Text::Ok));
    window
        .update(cx, |_, window, cx| {
            question.ask(window, cx, move |_, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(page.to_owned()));
            });
        })
        .ok();
}
