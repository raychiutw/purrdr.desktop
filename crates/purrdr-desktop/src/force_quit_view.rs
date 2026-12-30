use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, FontWeight, Hsla, Role, SharedString, div};
use purrdr_desktop_core::{Action, ChatKey, ForceQuit, NotForced, State, Text, Token, Viewer};

use crate::controls::ButtonLook as _;
use crate::parts::{Words, card, labelled};
use crate::request_frame::terminal_button;
use crate::system_panels::Question;
use crate::{app, layout, theme};
use gpui_kit::assets::IconName as MoreIcons;

struct Told {
    icon: AnyElement,
    title: String,
    color: Hsla,
    told: Option<String>,
}

pub fn force_quit(state: &State, viewer: &Viewer, words: &Words, cx: &App) -> Option<AnyElement> {
    let shown = state.view(viewer)?.composer.force_quit?;
    let chat = state.chat_in(viewer)?;
    let agent = chat.agent.as_deref().unwrap_or("Agent");
    let Told {
        icon,
        title,
        color,
        told,
    } = tells(shown, agent, &chat.host, words, cx);
    let buttons = buttons(shown, &chat.key, agent, viewer, words, cx);
    let label = match &told {
        Some(told) => format!("{title}. {told}"),
        None => title.clone(),
    };
    let told = told.map(|told| {
        h_flex()
            .text_color(cx.theme().muted_foreground)
            .child(div().min_w_0().child(told))
    });
    let words = labelled("force-quit", Role::Status, label.into())
        .flex()
        .flex_1()
        .min_w(layout::FORCE_QUIT_WORDS)
        .items_start()
        .gap(layout::GAP)
        .child(icon)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(color)
                        .child(title),
                )
                .children(told),
        );
    let card = card(cx)
        .flex()
        .flex_wrap()
        .items_center()
        .gap(layout::WIDE_GAP)
        .child(words)
        .when(!buttons.is_empty(), |card| {
            card.child(h_flex().flex_none().gap(layout::GAP).children(buttons))
        });
    Some(card.into_any_element())
}

fn tells(shown: ForceQuit, agent: &str, host: &str, words: &Words, cx: &App) -> Told {
    let ink = cx.theme().foreground;
    let quiet = cx.theme().muted_foreground;
    let warning = theme::color(Token::StatusNeedsYou, cx);
    let (icon, icon_color, title, told) = match shown {
        ForceQuit::Offered { .. } => (
            Icon::new(IconName::TriangleAlert),
            warning,
            Text::AgentDidNotStop,
            Text::StopWasSent,
        ),
        ForceQuit::ReadOnly => (
            Icon::new(MoreIcons::Lock),
            quiet,
            Text::AgentDidNotStop,
            Text::CannotForceQuitReadOnly,
        ),
        ForceQuit::HostTooOld => (
            Icon::new(IconName::TriangleAlert),
            warning,
            Text::AgentDidNotStop,
            Text::UpdateToForceQuit,
        ),
        ForceQuit::UnderWay => {
            return Told {
                icon: Spinner::new()
                    .small()
                    .color(theme::color(Token::StatusWorking, cx))
                    .into_any_element(),
                title: words.about(Text::ForceQuitting, agent),
                color: ink,
                told: None,
            };
        }
        ForceQuit::Quit { tab_is_open } => (
            Icon::new(IconName::Check),
            theme::color(Token::StatusWorking, cx),
            Text::AgentHasQuit,
            match tab_is_open {
                true => Text::StartAgainInTerminal,
                false => Text::ItsTabClosedToo,
            },
        ),
        ForceQuit::StillRunning => (
            Icon::new(IconName::TriangleAlert),
            cx.theme().danger,
            Text::CouldNotForceQuit,
            Text::StillRunningUseTerminal,
        ),
        ForceQuit::Unsure => (
            Icon::new(IconName::TriangleAlert),
            warning,
            Text::MayHaveQuit,
            Text::MayHaveQuitTold,
        ),
        ForceQuit::NotSent(why) => (
            Icon::new(IconName::Info),
            quiet,
            Text::ForceQuitNotSent,
            match why {
                NotForced::NeedsAnswer => Text::StoppedForYourAnswer,
                NotForced::AlreadyStopped => Text::HadAlreadyStopped,
                NotForced::ChatChanged => Text::AnotherConversationNow,
            },
        ),
    };
    let told = words.about(told, agent).replace("{host}", host);
    Told {
        icon: icon
            .small()
            .flex_none()
            .mt(layout::TIGHT_GAP)
            .text_color(icon_color)
            .into_any_element(),
        title: words.about(title, agent),
        color: match shown {
            ForceQuit::StillRunning => cx.theme().danger,
            _ => ink,
        },
        told: Some(told),
    }
}

fn buttons(
    shown: ForceQuit,
    chat: &ChatKey,
    agent: &str,
    viewer: &Viewer,
    words: &Words,
    cx: &App,
) -> Vec<Button> {
    match shown {
        ForceQuit::Offered { can_ask } => {
            vec![
                ask(can_ask, chat, agent, *words, cx),
                dismiss(chat, words, cx),
            ]
        }
        ForceQuit::NotSent(_) => vec![dismiss(chat, words, cx)],
        ForceQuit::HostTooOld => {
            let host = chat.host().clone();
            vec![
                Button::new("update-host-service")
                    .plain(cx)
                    .label(words.asking(Text::UpdateHostService, cx))
                    .on_click(move |_, _, cx| app::show_host_service(host.clone(), cx)),
            ]
        }
        ForceQuit::Quit { tab_is_open: true } => {
            let (chat, viewer) = (chat.clone(), viewer.clone());
            vec![
                Button::new("open-terminal-tab")
                    .plain(cx)
                    .label(words.get(Text::OpenTerminal))
                    .on_click(move |_, _, cx| app::open_terminal_tab(&viewer, chat.clone(), cx)),
            ]
        }
        ForceQuit::StillRunning => vec![terminal_button(viewer, words).plain(cx)],
        ForceQuit::ReadOnly
        | ForceQuit::UnderWay
        | ForceQuit::Quit { tab_is_open: false }
        | ForceQuit::Unsure => Vec::new(),
    }
}

fn ask(can_ask: bool, chat: &ChatKey, agent: &str, words: Words, cx: &App) -> Button {
    let title = words.about(Text::ForceQuitAgent, agent);
    let chat = chat.clone();
    Button::new("force-quit-agent")
        .plain(cx)
        .text_color(cx.theme().danger)
        .label(words.asking(Text::ForceQuitEllipsis, cx))
        .disabled(!can_ask)
        .on_click(move |_, window, cx| {
            let chat = chat.clone();
            Question::new(
                title.clone(),
                words.get(Text::ForceQuitAgentTold),
                words.get(Text::ForceQuit),
            )
            .or(words.get(Text::Cancel))
            .destructive()
            .ask(window, cx, move |_, cx| {
                app::apply_later(Action::ForceQuit(chat.clone()), cx);
            });
        })
}

fn dismiss(chat: &ChatKey, words: &Words, cx: &App) -> Button {
    let chat = chat.clone();
    let name: SharedString = words.get(Text::CloseNotice).into();
    Button::new("dismiss-force-quit")
        .ghost()
        .small()
        .icon(IconName::Close)
        .text_color(cx.theme().muted_foreground)
        .accessibility_label(name.clone())
        .tooltip(name)
        .on_click(move |_, _, cx| {
            app::apply_later(Action::DismissForceQuit(chat.clone()), cx);
        })
}
