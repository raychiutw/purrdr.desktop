use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Div, Entity, Subscription, Window};
use purrdr_desktop_core::{Action, AddingHost, AddingWay, Desktop, Text, Token, Typed};

use crate::add_host::page;
use crate::add_ssh;
use crate::fingerprint::Comparison;
use crate::parts::{Command, HTTPS_STATUS, Words, heading, note, paragraph, warning};
use crate::{app, layout, theme};

const ADDRESS_EXAMPLE: &str = "https://192.0.2.10:47821";
const CODE_EXAMPLE: &str = "XXXX-XXXX";

pub struct EnterAddress {
    desktop: Entity<Desktop>,
    address: Entity<InputState>,
    code: Entity<InputState>,
    is_shown: bool,
    _typing: [Subscription; 2],
}

impl EnterAddress {
    pub fn new(desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = |example, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(example))
        };
        let address = field(ADDRESS_EXAMPLE, window, cx);
        let code = field(CODE_EXAMPLE, window, cx);
        let typing = [&address, &code].map(|input| {
            cx.subscribe_in(input, window, |this, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => this.go_on(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            })
        });
        Self {
            desktop,
            address,
            code,
            is_shown: false,
            _typing: typing,
        }
    }

    pub fn follow(
        &mut self,
        step: Option<&AddingHost>,
        came_back: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shows = matches!(step, Some(AddingHost::EnterAddress { .. }));
        let appears = shows && !self.is_shown;
        self.is_shown = shows;
        if appears || (shows && came_back) {
            self.focus_what_is_missing(window, cx);
        }
        if !shows && !self.code.read(cx).value().is_empty() {
            self.code
                .update(cx, |code, cx| code.set_value("", window, cx));
        }
    }

    pub fn is_needed(step: Option<&AddingHost>) -> bool {
        use AddingHost::*;
        match step {
            Some(EnterAddress { .. } | ConfirmFingerprint { .. } | WaitingForApproval(_)) => true,
            Some(Connecting(way) | Saving(way) | Failed { way, .. }) => *way == AddingWay::Address,
            _ => false,
        }
    }

    fn is_empty(input: &Entity<InputState>, cx: &App) -> bool {
        input.read(cx).value().trim().is_empty()
    }

    fn focus_what_is_missing(&self, window: &mut Window, cx: &mut Context<Self>) {
        let field = match Self::is_empty(&self.address, cx) {
            true => &self.address,
            false => &self.code,
        };
        field.update(cx, |field, cx| field.focus(window, cx));
    }

    fn go_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if Self::is_empty(&self.address, cx) || Self::is_empty(&self.code, cx) {
            return self.focus_what_is_missing(window, cx);
        }
        let address = Typed::new(self.address.read(cx).value());
        let code = Typed::new(self.code.read(cx).value());
        app::apply_later(Action::PairAt { address, code }, cx);
    }
}

impl Render for EnterAddress {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let not_an_address = matches!(
            state.adding_host,
            Some(AddingHost::EnterAddress {
                not_an_address: true
            })
        );
        let incomplete = Self::is_empty(&self.address, cx) || Self::is_empty(&self.code, cx);
        page()
            .items_start()
            .child(heading(words.get(Text::EnterAddress), layout::WELCOME_TEXT))
            .child(note(words.get(Text::WhereToFindAddress), cx))
            .child(
                field(Text::HostAddress, "host-address", &self.address, &words)
                    .child(note(words.get(Text::WholeAddress), cx))
                    .when(not_an_address, |field| {
                        field.child(warning(words.get(Text::NotAnAddress), cx))
                    }),
            )
            .child(field(Text::PairingCode, "pairing-code", &self.code, &words))
            .child(note(words.get(Text::KeepHostScreenOpen), cx))
            .child(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap(layout::GAP)
                    .child(
                        Button::new("back-to-link")
                            .secondary()
                            .label(words.get(Text::Back))
                            .on_click(|_, _, cx| app::apply_later(Action::PasteAnotherLink, cx)),
                    )
                    .child(
                        Button::new("pair-at-address")
                            .primary()
                            .label(words.get(Text::Continue))
                            .when(incomplete, |button| {
                                button
                                    .bg(theme::color(Token::DisabledFill, cx))
                                    .text_color(cx.theme().muted_foreground)
                            })
                            .disabled(incomplete)
                            .on_click(cx.listener(|this, _, window, cx| this.go_on(window, cx))),
                    ),
            )
    }
}

fn field(label: Text, id: &'static str, input: &Entity<InputState>, words: &Words) -> Div {
    let label = words.get(label);
    v_flex()
        .w_full()
        .gap(layout::GAP)
        .child(paragraph(label))
        .child(Input::new(input).id(id).aria_label(label))
}

pub fn other_ways(words: &Words, cx: &App) -> Div {
    v_flex()
        .w_full()
        .items_start()
        .gap(layout::GAP)
        .child(note(words.get(Text::OtherWays), cx))
        .child(
            h_flex()
                .flex_wrap()
                .gap(layout::GAP)
                .child(
                    Button::new("enter-address")
                        .secondary()
                        .label(words.get(Text::EnterAddress))
                        .on_click(|_, _, cx| app::apply_later(Action::EnterAddress, cx)),
                )
                .child(add_ssh::choice(words)),
        )
}

pub fn confirm_fingerprint(address: &str, fingerprint: &str, words: &Words, cx: &App) -> Div {
    Comparison {
        why: words.about(Text::CannotTellByItself, address),
        where_to_look: Text::RunInAnotherTerminal,
        look: Command::new("https-status-command", HTTPS_STATUS, words).into_any_element(),
        what_to_compare: Text::CompareFingerprint,
        label: words.get(Text::TlsFingerprint).to_owned(),
        fingerprint,
        if_it_differs: Text::IfItDiffers,
        confirm: Action::ConfirmFingerprint,
    }
    .page(words, cx)
}
