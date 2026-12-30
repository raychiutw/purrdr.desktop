use gpui_kit::component::button::Button;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{App, Role, SharedString, div};
use purrdr_desktop_core::{
    Action, ChatKey, NotSent, Outgoing, OutgoingStatus, Text, Token, UserSaid,
};

use crate::attachments_view::{is_picture, picture};
use crate::conversation_view::{failure, mine};
use crate::parts::{Words, labelled, text_button};
use crate::{app, layout, theme};

pub fn outgoing(
    chat: &ChatKey,
    waiting: &[Outgoing],
    can_edit: bool,
    words: &Words,
    cx: &App,
) -> impl IntoElement + use<> {
    let shown: Vec<_> = waiting
        .iter()
        .map(|message| one(chat, message, can_edit, words, cx).into_any_element())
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
    can_edit: bool,
    words: &Words,
    cx: &App,
) -> impl IntoElement + use<> {
    let id = SharedString::from(format!("outgoing-{}", u64::from(message.id)));
    let said = UserSaid {
        text: message.text.to_string(),
        images: 0,
        files: message
            .files
            .iter()
            .filter(|file| !is_picture(file))
            .map(|file| file.name.to_string())
            .collect(),
    };
    let has_bubble = !said.text.is_empty() || !said.files.is_empty();
    let pictures = message.files.iter().filter(|file| is_picture(file));
    let pictures: Vec<_> = pictures.map(|file| picture(file, &id, cx)).collect();
    let text = words.get(describe(message.status));
    let failed = matches!(
        message.status,
        OutgoingStatus::NotSent(_) | OutgoingStatus::Unknown
    );
    let color = if failed {
        cx.theme().danger
    } else {
        cx.theme().muted_foreground
    };
    let button = |name: &str, label: Text, icon: IconName, action: Action| -> Button {
        text_button(
            SharedString::from(format!("{id}-{name}")),
            theme::color(Token::AccentText, cx),
            cx,
        )
        .flex_none()
        .icon(icon)
        .label(words.get(label))
        .accessibility_label(words.get(label))
        .on_click(move |_, _, cx| app::open_to_write(action.clone(), cx))
    };
    let key = || (chat.clone(), message.id);
    let actions = match message.status {
        OutgoingStatus::Sending | OutgoingStatus::Delivered => Vec::new(),
        OutgoingStatus::NotSent(_) => {
            let ((chat, id), (same, one)) = (key(), key());
            vec![
                button(
                    "edit",
                    Text::Edit,
                    IconName::Undo2,
                    Action::EditOutgoing(chat, id),
                )
                .disabled(!can_edit),
                button(
                    "again",
                    Text::SendAgain,
                    IconName::ArrowUp,
                    Action::SendAgain(same, one),
                ),
            ]
        }
        OutgoingStatus::Unknown => {
            let ((chat, id), (same, one)) = (key(), key());
            vec![
                button(
                    "hide",
                    Text::Hide,
                    IconName::Close,
                    Action::DismissOutgoing(chat, id),
                ),
                button(
                    "again",
                    Text::SendAgain,
                    IconName::ArrowUp,
                    Action::SendAgain(same, one),
                ),
            ]
        }
    };
    let status = labelled(
        SharedString::from(format!("{id}-status")),
        Role::Status,
        text.into(),
    )
    .flex()
    .min_w_0()
    .items_center()
    .gap(layout::TIGHT_GAP)
    .text_size(layout::SMALL_TEXT)
    .text_color(color)
    .when(failed, |status| status.child(failure(cx).xsmall()))
    .child(div().min_w_0().child(text));
    v_flex()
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
        .when(has_bubble, |sent| sent.child(mine(&said, &id, words, cx)))
        .child(
            h_flex()
                .max_w_full()
                .flex_wrap()
                .justify_end()
                .gap(layout::TIGHT_GAP)
                .child(status)
                .children(actions),
        )
}

fn describe(status: OutgoingStatus) -> Text {
    match status {
        OutgoingStatus::Sending => Text::Sending,
        OutgoingStatus::Delivered => Text::Delivered,
        OutgoingStatus::Unknown => Text::MayHaveArrived,
        OutgoingStatus::NotSent(why) => match why {
            NotSent::EarlierNotSent => Text::EarlierNotSent,
            NotSent::Offline => Text::NotSentOffline,
            NotSent::ReadOnly => Text::NotSentReadOnly,
            NotSent::ChatChanged => Text::NotSentChatChanged,
            NotSent::NeedsAnswer => Text::NotSentNeedsAnswer,
            NotSent::HostBusy => Text::NotSentBusy,
            NotSent::HostTooOld => Text::NotSentTooOld,
            NotSent::HerdrTrouble => Text::NotSentHerdr,
            NotSent::Unknown => Text::NotSentUnknown,
        },
    }
}
