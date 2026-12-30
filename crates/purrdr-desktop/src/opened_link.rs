use std::env;

use async_channel::{Receiver, Sender, unbounded};
use gpui_kit::component::dialog::DialogId;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, Window};
use purrdr_desktop_core::{Action, Desktop, LinkNotice, Text, Typed};

use crate::app;
use crate::parts::Words;
use crate::question::Shown;
use crate::system_panels::Question;

const BEGINNING: &str = "purrdr:";

pub struct Links(Sender<Typed>);

impl Links {
    pub fn new() -> (Self, Receiver<Typed>) {
        let (links, opened) = unbounded();
        (Self(links), opened)
    }

    pub fn open(&self, link: Typed) {
        self.0.try_send(link).ok();
    }
}

pub fn link_of_this_run() -> Option<Typed> {
    let mut arguments = env::args().skip(1);
    arguments
        .find(|argument| argument.starts_with(BEGINNING))
        .map(Typed::new)
}

pub fn listen_for_links(opened: Receiver<Typed>, cx: &mut App) {
    cx.spawn(async move |cx| {
        while let Ok(link) = opened.recv().await {
            cx.update(|cx| app::open_link(link, cx));
        }
    })
    .detach();
}

pub struct LinkNotices {
    desktop: Entity<Desktop>,
    shown: Option<Shown<LinkNotice>>,
}

impl LinkNotices {
    pub fn new(desktop: Entity<Desktop>, cx: &mut Context<Self>) -> Self {
        cx.observe(&desktop, |_, _, cx| Self::follow_later(cx))
            .detach();
        Self {
            desktop,
            shown: None,
        }
    }

    pub fn follow_later(cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        cx.defer(move |cx| {
            this.update(cx, Self::follow).ok();
        });
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let notice = state.link_notice;
        Shown::take_back_old(&mut self.shown, notice.as_ref(), cx);
        if self.shown.is_some() {
            return;
        }
        if let Some(about) = notice
            && let Some(window) = app::window_to_ask_in(cx)
        {
            let dialog = window.update(cx, |_, window, cx| tell(about, &words, window, cx));
            self.shown = dialog.ok().map(|dialog| Shown {
                about,
                window,
                dialog,
            });
        }
    }
}

fn tell(notice: LinkNotice, words: &Words, window: &mut Window, cx: &mut App) -> Option<DialogId> {
    use LinkNotice::*;
    let ok = words.get(Text::Ok);
    let (title, told, yes, no) = match notice {
        NotUnderstood => (
            Text::LinkNotUnderstood,
            Text::LinkNotUnderstoodNext,
            ok.into(),
            None,
        ),
        ChatNotFound => (
            Text::LinkedChatNotFound,
            Text::LinkedChatNotFoundNext,
            ok.into(),
            None,
        ),
        PairingLinkExpired => (
            Text::PairingLinkExpired,
            Text::PairingLinkExpiredNext,
            ok.into(),
            None,
        ),
        HostNotAdded => (
            Text::LinkedHostNotAdded,
            Text::LinkedHostNotAddedNext,
            words.asking(Text::AddHostEllipsis, cx),
            Some(Text::Cancel),
        ),
        AlreadyAddingAnother => (
            Text::AskToUseNewLink,
            Text::AskToUseNewLinkNext,
            words.get(Text::UseNewLink).into(),
            Some(Text::KeepCurrentLink),
        ),
    };
    let question = Question::new(words.get(title), words.get(told), yes);
    let question = match no {
        Some(no) => question.or(words.get(no)),
        None => question,
    };
    question.ask_either(window, cx, move |agrees, _, cx| {
        app::apply_later(Action::AnswerLinkNotice(notice, agrees), cx);
    })
}
