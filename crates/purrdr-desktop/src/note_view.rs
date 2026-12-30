use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Div, FontWeight, Role, SharedString, Window, div};
use purrdr_desktop_core::{
    Action, ChatKey, ChatNote, NoteAct, NoteNumber, NoteTrouble, Text, Token,
};

use crate::composer::Composer;
use crate::controls::edged;
use crate::parts::{Words, labelled, text_button};
use crate::system::habits;
use crate::system_panels::Question;
use crate::{app, layout, theme};
use gpui_kit::assets::IconName as MoreIcons;

pub fn short(note: &ChatNote, words: &Words, cx: &Context<Composer>) -> AnyElement {
    let label = words.get(Text::ShowWholeNote).replace("{note}", &note.text);
    Button::new("note")
        .ghost()
        .w_full()
        .h(layout::NOTE_LINE)
        .px(layout::CARD_INSET)
        .rounded(habits(cx).card_radius)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
        .accessibility_label(label)
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .gap(layout::GAP)
                .text_color(cx.theme().muted_foreground)
                .child(sparkle(cx))
                .child(div().flex_1().min_w_0().truncate().child(note.text.clone())),
        )
        .on_click(cx.listener(|this, _, _, cx| this.show_whole_note(cx)))
        .into_any_element()
}

pub fn whole(
    note: &ChatNote,
    chat: &ChatKey,
    may_discuss: bool,
    words: &Words,
    cx: &Context<Composer>,
) -> AnyElement {
    let quiet = cx.theme().muted_foreground;
    let title = SharedString::from(words.get(Text::YouShouldKnow));
    let head = h_flex()
        .w_full()
        .gap(layout::GAP)
        .child(sparkle(cx))
        .child(
            labelled("note-title", Role::Heading, title.clone())
                .flex_1()
                .min_w_0()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(quiet)
                .child(title),
        )
        .children((!note.is_read_only && note.can_dismiss).then(|| {
            let label = words.get(Text::DismissNote);
            handles(
                Button::new("dismiss-note")
                    .ghost()
                    .small()
                    .icon(gpui_kit::component::IconName::Close)
                    .text_color(quiet)
                    .accessibility_label(label)
                    .tooltip(label),
                NoteAct::Dismiss,
                note,
                chat,
                *words,
            )
        }));
    let text = SharedString::from(note.text.clone());
    let trouble = note.trouble.map(|trouble| {
        let told = SharedString::from(words.get(told(trouble)));
        labelled("note-trouble", Role::Status, told.clone())
            .text_size(layout::LAST_MESSAGE_TEXT)
            .text_color(quiet)
            .child(told)
    });
    let explanation = note.explanation.clone().map(|told| {
        let told = SharedString::from(told);
        labelled("note-explanation", Role::Label, told.clone())
            .text_color(quiet)
            .child(told)
    });
    let shown = v_flex()
        .id("note")
        .role(Role::Group)
        .aria_label(words.get(Text::YouShouldKnow))
        .w_full()
        .max_h(layout::NOTE_HEIGHT)
        .overflow_y_scroll()
        .gap(layout::TAG_GAP)
        .px(layout::CARD_INSET)
        .py(layout::WIDE_GAP)
        .rounded(habits(cx).card_radius)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
        .child(head)
        .child(labelled("note-text", Role::Label, text.clone()).child(text))
        .children(explanation)
        .children(trouble)
        .children((!note.is_read_only).then(|| acts(note, chat, may_discuss, words, cx)));
    edged(shown, cx).into_any_element()
}

fn acts(
    note: &ChatNote,
    chat: &ChatKey,
    may_discuss: bool,
    words: &Words,
    cx: &Context<Composer>,
) -> Div {
    let color = theme::color(Token::AccentText, cx);
    let button = |id: &'static str, name: Text| text_button(id, color, cx).label(words.get(name));
    let learn_more = note.can_learn_more.then(|| {
        let button = button("learn-more", Text::LearnMore);
        handles(button, NoteAct::LearnMore, note, chat, *words)
    });
    let name = match note.explanation {
        Some(_) => Text::NoteGotIt,
        None => Text::KnewThat,
    };
    let knew_it = handles(button("knew-it", name), NoteAct::KnewIt, note, chat, *words);
    let (of_chat, number) = (chat.clone(), note.number);
    let discuss = button("discuss-note", Text::DiscussInChat)
        .disabled(!note.can_act || !may_discuss)
        .on_click(cx.listener(move |this, _, window, cx| {
            app::apply_later(
                Action::OnNote(of_chat.clone(), number, NoteAct::Discuss),
                cx,
            );
            this.focus(window, cx);
        }));
    h_flex()
        .flex_wrap()
        .gap(layout::TAG_GAP)
        .ml(-layout::GAP)
        .children(learn_more)
        .child(knew_it)
        .child(discuss)
}

fn handles(button: Button, act: NoteAct, note: &ChatNote, chat: &ChatKey, words: Words) -> Button {
    let (chat, number, needs_consent) = (chat.clone(), note.number, note.needs_consent);
    button
        .disabled(!note.can_act)
        .on_click(move |_, window, cx| {
            if needs_consent {
                ask(chat.clone(), number, act, &words, window, cx);
            } else {
                app::apply_later(Action::OnNote(chat.clone(), number, act), cx);
            }
        })
}

fn ask(
    chat: ChatKey,
    number: NoteNumber,
    act: NoteAct,
    words: &Words,
    window: &mut Window,
    cx: &mut App,
) {
    Question::new(
        words.get(Text::UpdateNotesHere),
        words.get(Text::UpdateNotesHereTold),
        words.get(Text::AllowNotes),
    )
    .or(words.get(Text::Cancel))
    .ask(window, cx, move |_, cx| {
        app::apply_later(Action::AllowNotes(chat.host().clone()), cx);
        app::apply_later(Action::OnNote(chat.clone(), number, act), cx);
    });
}

fn sparkle(cx: &App) -> Icon {
    Icon::new(MoreIcons::Sparkle)
        .small()
        .flex_none()
        .text_color(cx.theme().muted_foreground)
}

fn told(trouble: NoteTrouble) -> Text {
    match trouble {
        NoteTrouble::Changed => Text::NoteChanged,
        NoteTrouble::UpdatedMeanwhile => Text::NoteUpdatedMeanwhile,
        NoteTrouble::Unsure => Text::NoteMayBeUpdated,
        NoteTrouble::NotUpdated => Text::NoteNotUpdated,
    }
}
