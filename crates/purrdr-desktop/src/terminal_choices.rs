use gpui_kit::base::{Radio, RadioGroup, TestSupportExt as _};
use gpui_kit::component::button::Button;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{App, Axis, Div, FontWeight, Role, SharedString, div, px, relative, rgb};
use purrdr_desktop_core::{Action, State, Step, TerminalColors, Text, Token};

use crate::controls::{ButtonLook as _, Switch, round_button};
use crate::parts::{Words, card, heading, labelled, small_note};
use crate::system::habits;
use crate::upkeep_parts::divider;
use crate::{app, layout, theme};

const DOTS: std::ops::Range<usize> = 1..6;
const GREEN: usize = 2;
const BLUE: usize = 4;
const CYAN: usize = 6;

pub fn section(state: &State, words: &Words, cx: &App) -> Div {
    v_flex()
        .w_full()
        .gap(layout::GAP)
        .pt(layout::GUIDE_GAP)
        .child(heading(words.get(Text::TerminalHeading), layout::BODY_TEXT))
        .child(
            card(cx)
                .p_0()
                .child(text_size(state, words, cx))
                .child(divider(cx))
                .child(status_bar(state, words, cx))
                .child(divider(cx))
                .child(colors(state, words, cx)),
        )
        .child(div().pt(layout::GAP).child(preview(state, words, cx)))
}

fn row(told: Div) -> Div {
    h_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .px(layout::CARD_INSET)
        .py(layout::GAP)
        .child(told.flex_1().min_w_0())
}

fn text_size(state: &State, words: &Words, cx: &App) -> Div {
    let chosen = state.terminal_text;
    let points = words.counted(Text::TerminalPoints, chosen.points());
    let step = |id, icon, name, step| {
        round_button(
            Button::new(id)
                .icon(Icon::new(icon))
                .accessibility_label(words.get(name)),
            false,
            cx,
        )
        .disabled(!chosen.can_step(step))
        .on_click(move |_, _, cx| app::apply_later(Action::StepTerminalText(step), cx))
    };
    let told = v_flex()
        .child(words.get(Text::TerminalTextSize))
        .child(small_note(words.get(Text::TerminalTextSizeTold), cx));
    row(told).child(
        h_flex()
            .flex_none()
            .gap(layout::GAP)
            .child(step(
                "smaller-terminal-text",
                IconName::Minus,
                Text::SmallerTerminalText,
                Step::Previous,
            ))
            .child(
                labelled("terminal-text-size", Role::Status, points.clone().into())
                    .min_w(layout::TERMINAL_POINTS_WIDTH)
                    .text_center()
                    .child(points),
            )
            .child(step(
                "bigger-terminal-text",
                IconName::Plus,
                Text::BiggerTerminalText,
                Step::Next,
            ))
            .child(
                Button::new("default-terminal-text")
                    .plain(cx)
                    .label(words.get(Text::DefaultSize))
                    .accessibility_label(words.get(Text::DefaultTerminalSize))
                    .disabled(chosen == Default::default())
                    .on_click(|_, _, cx| app::apply_later(Action::ResetTerminalText, cx)),
            ),
    )
}

fn status_bar(state: &State, words: &Words, cx: &App) -> Div {
    let name = words.get(Text::ShowStatusBar);
    let hosts = &state.hosts_showing_status_bar;
    let told = if hosts.is_empty() {
        words.get(Text::ShowStatusBarTold).to_owned()
    } else {
        let hosts: Vec<_> = hosts.iter().map(String::as_str).collect();
        words.about(
            Text::StatusBarHostTooOld,
            &purrdr_desktop_core::listed(&hosts, words.0),
        )
    };
    let is_shown = !state.status_bar_hidden;
    let switch = Switch::new("show-status-bar", name, is_shown, |is_shown, _, cx| {
        app::apply_later(Action::ShowStatusBar(is_shown), cx);
    });
    row(v_flex().child(name).child(small_note(&told, cx)))
        .child(div().flex_none().child(switch.small()))
}

pub fn colors_name(colors: TerminalColors, words: &Words) -> &'static str {
    match colors {
        TerminalColors::Default => words.get(Text::DefaultSize),
        TerminalColors::Dracula => "Dracula",
        TerminalColors::SolarizedDark => "Solarized Dark",
        TerminalColors::SolarizedLight => "Solarized Light",
        TerminalColors::Light => words.get(Text::LightTerminal),
    }
}

fn id(colors: TerminalColors) -> &'static str {
    match colors {
        TerminalColors::Default => "colors-default",
        TerminalColors::Dracula => "colors-dracula",
        TerminalColors::SolarizedDark => "colors-solarized-dark",
        TerminalColors::SolarizedLight => "colors-solarized-light",
        TerminalColors::Light => "colors-light",
    }
}

fn swatch(colors: TerminalColors, is_chosen: bool, cx: &App) -> Div {
    let dots = DOTS.map(|index| {
        div()
            .size(layout::STATUS_DOT)
            .rounded_full()
            .bg(rgb(colors.ansi(index)))
    });
    v_flex()
        .w_full()
        .h(layout::SWATCH_HEIGHT)
        .justify_between()
        .p(layout::GAP)
        .rounded(layout::CONTROL_RADIUS)
        .bg(rgb(colors.background()))
        .border_2()
        .border_color(if is_chosen {
            theme::color(Token::Accent, cx)
        } else {
            cx.theme().border
        })
        .child(
            div()
                .w(relative(0.6))
                .h(layout::PREVIEW_LINE_HEIGHT)
                .rounded_full()
                .bg(rgb(colors.foreground())),
        )
        .child(h_flex().gap(layout::TAG_RADIUS).children(dots))
}

fn colors(state: &State, words: &Words, cx: &App) -> Div {
    let choices = TerminalColors::ALL.map(|colors| {
        let is_chosen = colors == state.terminal_colors;
        let name = colors_name(colors, words);
        Radio::new(id(colors))
            .checked(is_chosen)
            .accessibility_label(name)
            .on_change(move |_, _, _, cx| {
                app::apply_later(Action::ChooseTerminalColors(colors), cx);
            })
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(layout::TAG_GAP)
            .text_size(layout::SMALL_TEXT)
            .child(swatch(colors, is_chosen, cx))
            .child(
                h_flex()
                    .gap(layout::TAG_RADIUS)
                    .when(is_chosen, |name| {
                        name.font_weight(FontWeight::SEMIBOLD)
                            .child(Icon::new(IconName::Check).xsmall())
                    })
                    .child(name),
            )
    });
    let name = words.get(Text::TerminalColorsHeading);
    v_flex()
        .w_full()
        .gap(layout::GAP)
        .px(layout::CARD_INSET)
        .py(layout::GAP)
        .child(name)
        .child(
            RadioGroup::new("terminal-colors")
                .axis(Axis::Horizontal)
                .aria_label(name)
                .flex()
                .w_full()
                .gap(layout::GAP)
                .children(choices),
        )
}

fn preview(state: &State, words: &Words, cx: &App) -> impl IntoElement + use<> {
    let colors = state.terminal_colors;
    let part =
        |text: &'static str, color: u32| div().flex_none().text_color(rgb(color)).child(text);
    let ansi = |text, index| part(text, colors.ansi(index));
    let plain = |text| part(text, colors.foreground());
    let line = || h_flex().w_full().gap(layout::GAP).whitespace_nowrap();
    let prompt = || {
        line()
            .child(ansi("demo@studio", GREEN))
            .child(ansi("~/code/ledger", BLUE))
            .child(plain("$"))
    };
    let passed = |name| {
        line()
            .child(plain(words.get(name)))
            .child(ansi(words.get(Text::PreviewPassed), GREEN))
    };
    let size = px(f32::from(state.terminal_text.points()));
    let cursor = div()
        .w(size * 0.6)
        .h(size * layout::TERMINAL_LINE)
        .bg(rgb(colors.foreground()));
    let name = SharedString::from(words.get(Text::TerminalPreview));
    v_flex()
        .id("terminal-preview")
        .role(Role::Image)
        .aria_label(name)
        .test_support()
        .w_full()
        .overflow_hidden()
        .p(layout::CARD_INSET)
        .rounded(habits(cx).card_radius)
        .border_1()
        .border_color(cx.theme().border)
        .bg(rgb(colors.background()))
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(size)
        .line_height(size * layout::TERMINAL_LINE)
        .child(prompt().child(plain("swift test --filter CSVExport")))
        .child(passed(Text::PreviewDates))
        .child(passed(Text::PreviewNotes))
        .child(line().child(ansi(words.get(Text::PreviewAllPassed), CYAN)))
        .child(prompt().child(cursor))
}
