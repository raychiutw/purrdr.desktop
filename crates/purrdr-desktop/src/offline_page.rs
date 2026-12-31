use gpui_kit::component::button::Button;
use gpui_kit::component::{Disableable as _, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Role, div};
use purrdr_desktop_core::{Action, OfflineContent, OfflineNews, State, Text, Token, told_size};

use crate::controls::{ButtonLook as _, Switch};
use crate::parts::{
    Words, card, choice, explained, heading, labelled, note, paragraph, small_note,
};
use crate::system_panels::Question;
use crate::upkeep_parts::Mark;
use crate::{app, layout, theme};

pub fn section(state: &State, words: &Words, cx: &App) -> Div {
    let kept = &state.offline_content;
    v_flex()
        .w_full()
        .gap(layout::GAP)
        .pt(layout::GAP)
        .child(
            div()
                .px(layout::WIDE_GAP)
                .child(heading(words.get(Text::OfflineContent), layout::BODY_TEXT)),
        )
        .child(
            card(cx)
                .p_0()
                .child(keep(state, words, cx))
                .when(kept.is_on || kept.chats > 0, |card| {
                    card.child(space(state, words, cx))
                }),
        )
        .children(kept.news.and_then(|news| told(news, words, cx)))
        .when(!kept.is_on, |section| {
            let told = small_note(words.get(Text::QueuedOnlyInMemory), cx);
            section.child(div().px(layout::WIDE_GAP).child(told))
        })
        .child(
            div()
                .px(layout::WIDE_GAP)
                .child(small_note(words.get(Text::WhatOfflineContentHolds), cx)),
        )
}

fn keep(state: &State, words: &Words, cx: &App) -> Div {
    let kept = &state.offline_content;
    let loses_nothing = kept.chats == 0 && state.unsent.count == 0;
    let asked_in = *words;
    let name = words.get(Text::KeepOfflineContent);
    let switch = Switch::new(
        "keep-offline",
        name,
        kept.is_on,
        move |is_on, window, cx| {
            if is_on || loses_nothing {
                app::apply_later(Action::KeepOfflineContent(is_on), cx);
                return;
            }
            let words = asked_in;
            Question::new(
                words.get(Text::AskToTurnOffOffline),
                words.get(Text::WhatTurningOffOfflineDoes),
                words.get(Text::TurnOffAndDelete),
            )
            .or(words.get(Text::Cancel))
            .destructive()
            .ask(window, cx, |_, cx| {
                app::apply_later(Action::KeepOfflineContent(false), cx);
            });
        },
    );
    choice(
        Text::KeepOfflineContent,
        Text::WhatOfflineContentDoes,
        switch.small(),
        words,
        cx,
    )
}

fn space(state: &State, words: &Words, cx: &App) -> Div {
    let kept = &state.offline_content;
    let used = match kept.chats {
        0 => words.get(Text::NothingKeptYet).to_owned(),
        chats => words
            .get(Text::OfflineSpaceUsed)
            .replace("{used}", &told_size(kept.bytes))
            .replace("{most}", &told_size(OfflineContent::MOST_BYTES))
            .replace("{chats}", &counted_chats(chats, words)),
    };
    let is_clearing = kept.news == Some(OfflineNews::Clearing);
    h_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .px(layout::WIDE_GAP)
        .py(layout::GAP)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(paragraph(words.get(Text::SpaceUsed)))
                .child(small_note(&used, cx)),
        )
        .child(
            clear(state, Text::ClearEllipsis, words, cx).disabled(kept.chats == 0 || is_clearing),
        )
}

fn clear(state: &State, label: Text, words: &Words, cx: &App) -> Button {
    let told = words.get(Text::WhatClearingOfflineDoes).replace(
        "{chats}",
        &counted_chats(state.offline_content.chats, words),
    );
    let told = match state.unsent.count {
        0 => told,
        1 => words.one_after_another(&told, words.get(Text::OneUnsentIsKept)),
        count => words.one_after_another(&told, &words.counted(Text::SomeUnsentAreKept, count)),
    };
    let question = Question::new(
        words.get(Text::AskToClearOffline),
        told,
        words.get(Text::Clear),
    )
    .or(words.get(Text::Cancel))
    .destructive();
    Button::new("clear-offline")
        .plain(cx)
        .small()
        .flex_none()
        .label(words.asking(label, cx))
        .accessibility_label(words.asking(Text::ClearOfflineContentButton, cx))
        .on_click(move |_, window, cx| {
            question.clone().ask(window, cx, |_, cx| {
                app::apply_later(Action::ClearOfflineContent, cx);
            });
        })
}

fn mark(news: OfflineNews) -> Mark {
    match news {
        OfflineNews::Clearing | OfflineNews::Cleared { .. } => Mark::Info,
        OfflineNews::NotCleared { .. } | OfflineNews::DiskFull => Mark::Caution,
    }
}

fn told(news: OfflineNews, words: &Words, cx: &App) -> Option<Div> {
    let status = |text: String| {
        let shown = labelled("offline-news", Role::Status, text.clone().into());
        div()
            .px(layout::WIDE_GAP)
            .child(shown.child(note(&text, cx)))
    };
    let trouble = |title: &str, told, button| {
        let color = theme::color(Token::StatusNeedsYou, cx);
        let icon = IconName::TriangleAlert;
        explained(icon, color, title, words.get(told), button, cx)
    };
    Some(match news {
        OfflineNews::Clearing => status(words.get(Text::ClearingOffline).to_owned()),
        OfflineNews::Cleared { freed } => {
            let told = words.get(Text::OfflineCleared);
            status(told.replace("{size}", &told_size(freed)))
        }
        OfflineNews::NotCleared { left } => {
            let title = words.get(Text::OfflineNotCleared);
            let title = title.replace("{chats}", &counted_chats(left, words));
            let again = Button::new("clear-offline-again")
                .plain(cx)
                .label(words.get(Text::TryAgain))
                .on_click(|_, _, cx| app::apply_later(Action::ClearOfflineContent, cx));
            trouble(&title, Text::OfflineFilesInUse, Some(again))
        }
        OfflineNews::DiskFull => trouble(
            words.get(Text::NoSpaceForOffline),
            Text::ResumesWithSpace,
            None,
        ),
    })
}

fn counted_chats(count: usize, words: &Words) -> String {
    match count {
        1 => words.get(Text::OneChat).to_owned(),
        count => words.counted(Text::SomeChats, count),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_happened_to_offline_content_is_marked_as_it_went() {
        assert_eq!(mark(OfflineNews::Clearing), Mark::Busy);
        assert_eq!(mark(OfflineNews::Cleared { freed: 1 }), Mark::Good);
        assert_eq!(mark(OfflineNews::NotCleared { left: 3 }), Mark::Trouble);
        assert_eq!(mark(OfflineNews::DiskFull), Mark::Caution);
    }
}
