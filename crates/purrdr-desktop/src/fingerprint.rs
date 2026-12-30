use gpui_kit::component::button::Button;
use gpui_kit::component::text::{TextView, TextViewStyle};
use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Div, HighlightStyle, Role, div, transparent_black};
use purrdr_desktop_core::{Action, Text, Token};

use crate::add_host::{cancel, page, step};
use crate::controls::ButtonLook as _;
use crate::parts::{Words, heading, labelled, note};
use crate::system::habits;
use crate::{app, layout, theme};

const GROUP: usize = 4;
const GROUPS_IN_A_LINE: usize = 6;

pub struct Comparison<'a> {
    pub why: String,
    pub where_to_look: Text,
    pub look: AnyElement,
    pub what_to_compare: Text,
    pub label: String,
    pub fingerprint: &'a str,
    pub if_it_differs: Text,
    pub answers: Answers,
}

pub struct Answers {
    pub confirm: Action,
    pub cancel: Button,
}

impl Answers {
    pub fn while_adding(confirm: Action, words: &Words, cx: &App) -> Self {
        Self {
            confirm,
            cancel: cancel(words, cx),
        }
    }
}

impl Comparison<'_> {
    pub fn page(self, words: &Words, cx: &App) -> Div {
        let Self { label, answers, .. } = self;
        let Answers { confirm, cancel } = answers;
        let label = format!("{label}: {}", self.fingerprint);
        let shown = TextView::markdown("fingerprint-text", in_groups(self.fingerprint))
            .selectable(true)
            .style(TextViewStyle {
                inline_code: HighlightStyle {
                    background_color: Some(transparent_black()),
                    ..HighlightStyle::default()
                },
                ..TextViewStyle::default()
            });
        page()
            .items_start()
            .child(heading(
                words.get(Text::IsThisYourHost),
                layout::WELCOME_TEXT,
            ))
            .child(note(&self.why, cx))
            .child(step("1", words.get(self.where_to_look), self.look, cx))
            .child(step(
                "2",
                words.get(self.what_to_compare),
                labelled("fingerprint", Role::Label, label.into())
                    .w_full()
                    .p(layout::WIDE_GAP)
                    .rounded(habits(cx).card_radius)
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(theme::color(Token::Page, cx))
                    .text_size(layout::BASE_TEXT)
                    .font_family(cx.theme().mono_font_family.clone())
                    .child(div().child(shown)),
                cx,
            ))
            .child(note(words.get(self.if_it_differs), cx))
            .child(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap(layout::GAP)
                    .child(cancel)
                    .child(
                        Button::new("confirm-fingerprint")
                            .plain(cx)
                            .label(words.get(Text::FingerprintMatches))
                            .on_click(move |_, _, cx| app::apply_later(confirm.clone(), cx)),
                    ),
            )
    }
}

fn in_groups(fingerprint: &str) -> String {
    let (kind, letters) = match fingerprint.split_once(':') {
        Some((kind, letters)) => (Some(format!("`{kind}:`")), letters),
        None => (None, fingerprint),
    };
    let letters: Vec<char> = letters.chars().collect();
    let lines = letters.chunks(GROUP * GROUPS_IN_A_LINE).map(|line| {
        let groups: Vec<String> = line.chunks(GROUP).map(String::from_iter).collect();
        format!("`{}`", groups.join(" "))
    });
    let lines: Vec<String> = kind.into_iter().chain(lines).collect();
    lines.join("  \n")
}
