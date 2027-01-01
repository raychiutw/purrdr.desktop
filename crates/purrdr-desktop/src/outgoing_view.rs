use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, ClipboardItem, Role, SharedString, Window, div};
use purrdr_desktop_core::{
    Action, ChatKey, NotSent, Outgoing, OutgoingId, OutgoingStatus, State, Text, TextSize, Token,
    UserSaid, Viewer,
};

use crate::attachments_view::{is_picture, picture};
use crate::conversation_view::{failure, mine};
use crate::menu::{Choice, Menu, has_context_menu};
use crate::parts::{Words, labelled, text_button};
use crate::quote_view::shown_when_reached;
use crate::{app, layout, theme};

const GROUP: &str = "outgoing";

#[derive(Clone, Copy)]
struct Line {
    can_put_back: bool,
    is_offline: bool,
    is_only_in_memory: bool,
}

pub fn outgoing(
    chat: &ChatKey,
    waiting: &[Outgoing],
    state: &State,
    viewer: &Viewer,
    words: &Words,
    cx: &App,
) -> impl IntoElement + use<> {
    let composer = state.view(viewer).map(|view| &view.composer);
    let line = Line {
        can_put_back: composer.is_some_and(|composer| !composer.attaching.is_uploading),
        is_offline: composer.is_some_and(|composer| composer.queues()),
        is_only_in_memory: state.unsent.last_until_quit,
    };
    let shown: Vec<_> = waiting
        .iter()
        .map(|message| one(chat, message, line, words, state.text_size, cx))
        .collect();
    v_flex()
        .w_full()
        .max_w(layout::CONVERSATION_WIDTH)
        .gap(layout::MESSAGE_GAP)
        .children(shown)
}

fn one(
    chat: &ChatKey,
    message: &Outgoing,
    line: Line,
    words: &Words,
    size: TextSize,
    cx: &App,
) -> AnyElement {
    let id = SharedString::from(format!("outgoing-{}", u64::from(message.id)));
    let said = UserSaid {
        text: message.text.to_string(),
        images: 0,
        pictures: Vec::new(),
        undrawable_pictures: Vec::new(),
        files: message
            .files
            .iter()
            .filter(|file| !is_picture(file))
            .map(|file| &file.name)
            .chain(&message.lost_files)
            .map(ToString::to_string)
            .collect(),
    };
    let has_bubble = !said.text.is_empty() || !said.files.is_empty();
    let pictures = message.files.iter().filter(|file| is_picture(file));
    let pictures: Vec<_> = pictures.map(|file| picture(file, &id, cx)).collect();
    let text = words.get(describe(message.status, line));
    let text: SharedString = match message.can_send_again {
        true => text.into(),
        false => words
            .one_after_another(text, words.get(Text::FilesAreGone))
            .into(),
    };
    let failed = matches!(
        message.status,
        OutgoingStatus::NotSent(_) | OutgoingStatus::Unknown | OutgoingStatus::CannotTell
    );
    let color = if failed {
        cx.theme().danger
    } else {
        cx.theme().muted_foreground
    };
    let button = |name: &str, label: Text, icon: Icon, action: Action| -> Button {
        let color = match label {
            Text::DeleteMessage => cx.theme().danger,
            _ => theme::color(Token::AccentText, cx),
        };
        text_button(SharedString::from(format!("{id}-{name}")), color, cx)
            .flex_none()
            .icon(icon)
            .label(words.get(label))
            .accessibility_label(words.get(label))
            .on_click(move |_, _, cx| app::open_to_write(action.clone(), cx))
    };
    let key = || (chat.clone(), message.id);
    let dismiss = |name: &str, label: Text, icon: Icon| {
        let (chat, id) = key();
        button(name, label, icon, Action::DismissOutgoing(chat, id))
    };
    let again = |label: Text| {
        let (chat, id) = key();
        let icon = Icon::new(IconName::ArrowUp);
        let again = button("again", label, icon, Action::SendAgain(chat, id));
        message.can_send_again.then_some(again)
    };
    let close = || Icon::new(IconName::Close);
    let actions = match message.status {
        OutgoingStatus::Sending | OutgoingStatus::Delivered => Vec::new(),
        OutgoingStatus::Queued => vec![dismiss("cancel", Text::Cancel, close())],
        OutgoingStatus::NotSent(_) => {
            let trash = Icon::new(MoreIcons::Trash);
            let delete = dismiss("delete", Text::DeleteMessage, trash);
            again(Text::SendAgain).into_iter().chain([delete]).collect()
        }
        OutgoingStatus::Unknown => {
            let hide = dismiss("hide", Text::Hide, close());
            [hide].into_iter().chain(again(Text::SendAgain)).collect()
        }
        OutgoingStatus::CannotTell => {
            let hide = dismiss("hide", Text::Hide, close());
            let back = (!message.can_send_again && line.can_put_back).then(|| {
                let (chat, id) = key();
                let icon = Icon::new(IconName::Undo2);
                let back = Action::EditOutgoing(chat, id);
                button("back", Text::PutBackInMessageBox, icon, back)
            });
            [hide]
                .into_iter()
                .chain(again(Text::SendAsNew))
                .chain(back)
                .collect()
        }
    };
    let is_queued = message.status == OutgoingStatus::Queued;
    let put_back = matches!(message.status, OutgoingStatus::NotSent(_)).then(|| PutBack {
        id: SharedString::from(format!("{id}-put-back")),
        name: words.get(Text::PutBackInMessageBox),
        chat: chat.clone(),
        message: message.id,
    });
    let status = labelled(
        SharedString::from(format!("{id}-status")),
        Role::Status,
        text.clone(),
    )
    .flex()
    .min_w_0()
    .items_center()
    .gap(layout::TIGHT_GAP)
    .text_size(layout::SMALL_TEXT)
    .text_color(color)
    .when(failed, |status| status.child(failure(cx).xsmall()))
    .when(is_queued, |status| {
        status.child(Icon::new(MoreIcons::Clock).xsmall().flex_none())
    })
    .child(div().min_w_0().child(text));
    let bubble =
        has_bubble.then(|| framed(mine(&said, &id, words, size, &[], cx), message.status, cx));
    let sent = v_flex()
        .id(SharedString::from(format!("{id}-line")))
        .group(GROUP)
        .w_full()
        .items_end()
        .gap(layout::TIGHT_GAP)
        .when(!pictures.is_empty(), |sent| {
            sent.child(
                h_flex()
                    .max_w_full()
                    .flex_wrap()
                    .justify_end()
                    .gap(layout::GAP)
                    .children(pictures),
            )
        })
        .children(bubble)
        .child(
            h_flex()
                .max_w_full()
                .flex_wrap()
                .justify_end()
                .gap(layout::TIGHT_GAP)
                .children(put_back.clone().filter(|_| line.can_put_back))
                .child(status)
                .children(actions),
        );
    let Some(put_back) = put_back else {
        return sent.into_any_element();
    };
    let (text, words) = (message.text.clone(), *words);
    let can_send_again = message.can_send_again;
    let copy = SharedString::from(words.copying(Text::Copy, cx));
    let menu = move |_: &mut Window, _: &mut App| {
        let (again, back, delete) = (put_back.clone(), put_back.clone(), put_back.clone());
        let text = text.clone();
        Menu::new()
            .choice(
                Choice::new(words.get(Text::SendAgain))
                    .disabled(!can_send_again)
                    .on_choose(move |_, cx| again.act(Action::SendAgain, cx)),
            )
            .choice(
                Choice::new(words.get(Text::PutBackInMessageBox))
                    .disabled(!line.can_put_back)
                    .on_choose(move |_, cx| back.act(Action::EditOutgoing, cx)),
            )
            .choice(Choice::new(copy.clone()).on_choose(move |_, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
            }))
            .separator()
            .choice(
                Choice::new(words.get(Text::DeleteMessage))
                    .on_choose(move |_, cx| delete.act(Action::DismissOutgoing, cx)),
            )
    };
    has_context_menu(sent, menu, cx)
}

fn framed(bubble: AnyElement, status: OutgoingStatus, cx: &App) -> AnyElement {
    let frame = div().min_w_0().max_w(layout::SAID_WIDTH);
    match status {
        OutgoingStatus::Queued => frame
            .rounded(layout::BUBBLE_RADIUS)
            .border_1()
            .border_dashed()
            .border_color(cx.theme().foreground)
            .child(bubble)
            .into_any_element(),
        OutgoingStatus::NotSent(_) => frame
            .p(layout::TIGHT_GAP)
            .rounded(layout::BUBBLE_RADIUS + layout::TIGHT_GAP * 2.)
            .border_2()
            .border_color(cx.theme().danger)
            .child(bubble)
            .into_any_element(),
        _ => frame.child(bubble).into_any_element(),
    }
}

#[derive(Clone, IntoElement)]
struct PutBack {
    id: SharedString,
    name: &'static str,
    chat: ChatKey,
    message: OutgoingId,
}

impl PutBack {
    fn act(&self, action: impl FnOnce(ChatKey, OutgoingId) -> Action, cx: &mut App) {
        app::open_to_write(action(self.chat.clone(), self.message), cx);
    }
}

impl RenderOnce for PutBack {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        shown_when_reached(self.id.clone().into(), GROUP, self.name, window, cx)
            .icon(IconName::Undo2)
            .on_click(move |_, _, cx| self.act(Action::EditOutgoing, cx))
    }
}

fn describe(status: OutgoingStatus, line: Line) -> Text {
    match status {
        OutgoingStatus::Queued if !line.is_offline => Text::QueuedNext,
        OutgoingStatus::Queued if line.is_only_in_memory => Text::QueuedInMemory,
        OutgoingStatus::Queued => Text::QueuedForReconnect,
        OutgoingStatus::Sending => Text::Sending,
        OutgoingStatus::Delivered => Text::Delivered,
        OutgoingStatus::Unknown => Text::MayHaveArrived,
        OutgoingStatus::CannotTell => Text::CannotTellIfArrived,
        OutgoingStatus::NotSent(why) => why_not_sent(why, false),
    }
}

pub fn why_not_sent(why: NotSent, is_elsewhere: bool) -> Text {
    match why {
        NotSent::NeedsAnswer | NotSent::AgentAsks if is_elsewhere => {
            Text::NotSentNeedsAnswerInSource
        }
        NotSent::WaitedTooLong => Text::WaitedTooLong,
        NotSent::AgentAsks => Text::AgentAsksYou,
        NotSent::ConversationChanged => Text::ConversationChanged,
        NotSent::MayHaveChanged => Text::ChatMayHaveChanged,
        NotSent::Refused => Text::AppDidNotAccept,
        NotSent::EarlierNotSent => Text::EarlierNotSent,
        NotSent::Offline => Text::NotSentOffline,
        NotSent::ReadOnly => Text::NotSentReadOnly,
        NotSent::ChatChanged => Text::NotSentChatChanged,
        NotSent::NeedsAnswer => Text::NotSentNeedsAnswer,
        NotSent::HostBusy => Text::NotSentBusy,
        NotSent::HostTooOld => Text::NotSentTooOld,
        NotSent::HerdrTrouble => Text::NotSentHerdr,
        NotSent::SourceTrouble => Text::NotSentSource,
        NotSent::Unknown => Text::NotSentUnknown,
    }
}
