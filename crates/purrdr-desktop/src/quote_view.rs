use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::TextSelection;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, ClipboardItem, ElementId, Entity, FontWeight, Role, SharedString,
    Window, div,
};
use purrdr_desktop_core::{
    Action, Chat, ChatKey, Composer, Desktop, RowId, State, Text, Token, Typed, Viewer, cut_to,
};

use crate::controls::edged;
use crate::conversation_view::ConversationView;
use crate::menu::{Choice, Menu};
use crate::parts::{Words, labelled};
use crate::quote_part_view::choose_part;
use crate::system::habits;
use crate::{app, layout, theme};

const QUOTE_COLUMNS: usize = 240;

pub fn suggestion(
    text: Option<&str>,
    take: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    words: &Words,
    cx: &App,
) -> Option<AnyElement> {
    let text = text?;
    let accent = theme::color(Token::AccentText, cx);
    let button = Button::new("suggestion")
        .ghost()
        .w_full()
        .h(layout::SUGGESTION_HEIGHT)
        .pl(layout::CARD_INSET)
        .pr(layout::GAP)
        .rounded(habits(cx).card_radius)
        .border_1()
        .border_color(cx.theme().border)
        .bg(theme::color(Token::SurfaceRaised, cx))
        .accessibility_label(words.about(Text::Suggestion, text))
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .gap(layout::WIDE_GAP)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_left()
                        .child(cut_to(QUOTE_COLUMNS, text)),
                )
                .child(
                    h_flex()
                        .flex_none()
                        .h(layout::FILL_IN_HEIGHT)
                        .px(layout::WIDE_GAP)
                        .rounded_full()
                        .bg(theme::color(Token::AccentWash, cx))
                        .text_color(accent)
                        .font_weight(FontWeight::MEDIUM)
                        .child(words.get(Text::FillIn)),
                ),
        )
        .on_click(take);
    Some(edged(button, cx).into_any_element())
}

pub fn quote(state: &State, viewer: &Viewer, words: &Words, cx: &App) -> Option<AnyElement> {
    let composer = &state.view(viewer)?.composer;
    let quote = composer.quote.as_ref()?;
    let chat = state.chat_in(viewer)?;
    let key = chat.key.clone();
    let title = words.about(Text::ReplyTo, chat.agent.as_deref().unwrap_or("Agent"));
    let text = cut_to(QUOTE_COLUMNS, quote.text());
    let label = SharedString::from(format!("{title}: {text}"));
    let quiet = cx.theme().muted_foreground;
    let remove = words.get(Text::RemoveQuote);
    let shown = labelled("quote", Role::Group, label)
        .flex()
        .w_full()
        .min_w_0()
        .items_start()
        .gap(layout::GAP)
        .pr(layout::GAP)
        .rounded(habits(cx).card_radius)
        .overflow_hidden()
        .bg(theme::color(Token::SurfaceRaised, cx))
        .text_size(layout::SMALL_TEXT)
        .child(
            div()
                .flex_none()
                .self_stretch()
                .w(layout::QUOTE_BAR)
                .bg(theme::color(Token::AccentText, cx)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .py(layout::GAP)
                .text_color(quiet)
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(cx.theme().foreground)
                        .child(title),
                )
                .child(div().line_clamp(2).child(text)),
        )
        .children((!composer.attaching.is_uploading).then(|| {
            Button::new("remove-quote")
                .ghost()
                .xsmall()
                .flex_none()
                .mt(layout::GAP)
                .icon(IconName::Close)
                .text_color(quiet)
                .accessibility_label(remove)
                .tooltip(remove)
                .on_click(move |_, _, cx| app::apply_later(Action::RemoveQuote(key.clone()), cx))
        }));
    Some(shown.into_any_element())
}

#[derive(Clone)]
pub struct Replying {
    chat: ChatKey,
    row: RowId,
    viewer: Viewer,
    desktop: Entity<Desktop>,
    conversation: Entity<ConversationView>,
    pub can_reply: bool,
}

fn takes_a_quote(chat: &Chat, composer: &Composer) -> bool {
    chat.abilities.writes() && composer.can_write() && !composer.attaching.is_uploading
}

impl Replying {
    pub fn to(
        row: &RowId,
        viewer: &Viewer,
        desktop: &Entity<Desktop>,
        conversation: Entity<ConversationView>,
        cx: &App,
    ) -> Option<Self> {
        let state = desktop.read(cx).state();
        let composer = &state.view(viewer)?.composer;
        let chat = state.chat_in(viewer)?;
        Some(Self {
            chat: chat.key.clone(),
            row: row.clone(),
            viewer: viewer.clone(),
            desktop: desktop.clone(),
            conversation,
            can_reply: takes_a_quote(chat, composer),
        })
    }

    pub fn desktop(&self) -> &Entity<Desktop> {
        &self.desktop
    }

    pub fn may_reply(&self, cx: &App) -> bool {
        let state = self.desktop.read(cx).state();
        let (view, chat) = (state.view(&self.viewer), state.chat_in(&self.viewer));
        view.zip(chat).is_some_and(|(view, chat)| {
            chat.key == self.chat
                && view.conversation.message(&self.row).is_some()
                && takes_a_quote(chat, &view.composer)
        })
    }

    pub fn message(&self, cx: &App) -> Option<String> {
        let view = self.desktop.read(cx).state().view(&self.viewer)?;
        view.conversation.message(&self.row).map(str::to_owned)
    }

    pub fn quote(&self, text: String, window: &mut Window, cx: &mut App) {
        let quote = Action::Quote(self.chat.clone(), Typed::new(text));
        app::apply_later(quote, cx);
        let conversation = self.conversation.clone();
        window.defer(cx, move |window, cx| {
            conversation.update(cx, |conversation, cx| conversation.focus(window, cx));
        });
    }

    fn quote_whole(&self, window: &mut Window, cx: &mut App) {
        if let Some(text) = self.message(cx) {
            self.quote(text, window, cx);
        }
    }

    pub fn menu(&self, words: &Words, window: &mut Window, cx: &mut App) -> Menu {
        let selected = TextSelection::selected_text(window, cx);
        let selected = Some(selected).filter(|text| !text.trim().is_empty());
        let copied = selected.clone();
        let (part, whole, copy_whole) = (self.clone(), self.clone(), self.clone());
        let menu = Menu::new();
        let menu = match selected {
            Some(text) => menu.choice(
                Choice::new(words.get(Text::ReplyToSelectedText))
                    .disabled(!self.can_reply)
                    .on_choose(move |window, cx| part.quote(text.clone(), window, cx)),
            ),
            None => menu,
        };
        let menu = menu
            .choice(
                Choice::new(words.get(Text::ReplyToWholeMessage))
                    .disabled(!self.can_reply)
                    .on_choose(move |window, cx| whole.quote_whole(window, cx)),
            )
            .separator();
        let menu = match copied {
            Some(text) => menu.choice(Choice::new(words.copying(Text::Copy, cx)).on_choose(
                move |_, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                },
            )),
            None => menu,
        };
        menu.choice(
            Choice::new(words.copying(Text::CopyWholeMessage, cx)).on_choose(move |_, cx| {
                if let Some(text) = copy_whole.message(cx) {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                }
            }),
        )
    }
}

pub fn shown_when_reached(
    id: ElementId,
    group: &'static str,
    name: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut App,
) -> Button {
    let name = name.into();
    let focus = window.use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle());
    let focus = focus.read(cx).clone();
    let is_reached = focus.is_focused(window) && window.last_input_was_keyboard();
    Button::new(id)
        .track_focus(&focus)
        .flex_none()
        .ghost()
        .small()
        .text_color(cx.theme().muted_foreground)
        .accessibility_label(name.clone())
        .tooltip(name)
        .when(!is_reached, |button| {
            button
                .opacity(0.)
                .group_hover(group, |button| button.opacity(1.))
        })
}

#[derive(IntoElement)]
pub struct ReplyButtons {
    id: SharedString,
    words: Words,
    replying: Replying,
}

impl ReplyButtons {
    pub fn new(id: &SharedString, replying: Replying, words: &Words) -> Self {
        Self {
            id: id.clone(),
            words: *words,
            replying,
        }
    }
}

impl RenderOnce for ReplyButtons {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (words, whole, chosen) = (self.words, self.replying.clone(), self.replying);
        let part_name = SharedString::from(words.asking(Text::ReplyToPartEllipsis, cx));
        let mut button = |name: &str, label: SharedString| {
            let id = SharedString::from(format!("{}-{name}", self.id));
            shown_when_reached(id.into(), "message", label, window, cx)
        };
        let whole_button = button("reply", words.get(Text::ReplyToWholeMessage).into());
        let part_button = button("reply-to-part", part_name);
        h_flex()
            .flex_none()
            .child(
                whole_button
                    .icon(MoreIcons::Reply)
                    .on_click(move |_, window, cx| whole.quote_whole(window, cx)),
            )
            .child(
                part_button
                    .icon(MoreIcons::TextQuote)
                    .on_click(move |_, window, cx| choose_part(chosen.clone(), words, window, cx)),
            )
    }
}
