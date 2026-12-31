use std::rc::Rc;

use async_channel::Receiver;
use gpui_kit::{App, Global, Pixels, Point, Window};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuLine {
    Choice {
        name: String,
        detail: Option<String>,
        mark: Option<String>,
        is_checked: bool,
        is_disabled: bool,
    },
    Pictured {
        name: String,
        symbol: &'static str,
        shows_new_keys: bool,
        is_disabled: bool,
    },
    Heading(String),
    Separator,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuPlace {
    pub at: Point<Pixels>,
    pub puts_checked_there: bool,
    pub opens_above: bool,
    pub least_width: Pixels,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub title: String,
    pub told: String,
    pub list: Option<QuestionList>,
    pub yes: String,
    pub no: Option<String>,
    pub is_destructive: bool,
    pub is_other_destructive: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestionList {
    pub heading: String,
    pub rows: Vec<(String, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Yes,
    Other,
    No,
}

pub trait SystemPanels {
    fn menu(&self, lines: &[MenuLine], place: MenuPlace, window: &Window) -> Receiver<usize>;
    fn ask(&self, question: &Question, window: &Window) -> Receiver<bool>;
    fn ask_among_three(
        &self,
        question: &Question,
        other: &str,
        window: &Window,
    ) -> Receiver<Answer>;
}

struct Panels(Rc<dyn SystemPanels>);

impl Global for Panels {}

pub fn use_system_panels(panels: Rc<dyn SystemPanels>, cx: &mut App) {
    cx.set_global(Panels(panels));
}

#[cfg(target_os = "macos")]
pub fn panels(cx: &App) -> Rc<dyn SystemPanels> {
    match cx.try_global::<Panels>() {
        Some(panels) => panels.0.clone(),
        None => Rc::new(mac::AppKit),
    }
}

#[cfg(not(target_os = "macos"))]
pub fn panels(cx: &App) -> Rc<dyn SystemPanels> {
    cx.global::<Panels>().0.clone()
}

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
pub use mac::{leave_out_of_window_menu, only_button, view_of};
#[cfg(not(target_os = "macos"))]
pub const fn leave_out_of_window_menu(_: &Window) {}
