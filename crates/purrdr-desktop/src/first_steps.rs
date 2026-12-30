use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, ClickEvent, Div, Window};
use purrdr_desktop_core::{
    Action, AdeSetup, FirstStep, Host, HostPart, StartHere, Text, ToolHere, ToolStanding,
};

use crate::add_host::page;
use crate::controls::ButtonLook as _;
use crate::parts::{Words, heading, note, small_note};
use crate::tools_page::pairing_steps;
use crate::upkeep_parts::doors;
use crate::{app, layout};

fn needs_pairing(known: &ToolHere) -> bool {
    matches!(
        known.tool.standing,
        ToolStanding::NotPaired | ToolStanding::NeedsPairingAgain
    )
}

fn part_of(known: &ToolHere) -> HostPart {
    match known.tool.is_herdr() {
        true => HostPart::Herdr,
        false => HostPart::Tool(known.tool.id.clone()),
    }
}

fn opens(host: &Host, part: HostPart) -> impl Fn(&mut App) + 'static {
    let host = host.id.clone();
    move |cx| app::show_host_part(host.clone(), part.clone(), cx)
}

fn next_for(known: &ToolHere) -> Text {
    match known.tool.standing {
        ToolStanding::NotPaired | ToolStanding::NeedsPairingAgain => Text::PairToolEllipsis,
        ToolStanding::NotRunning => Text::StartToolEllipsis,
        ToolStanding::TooOld => Text::UpdateToolEllipsis,
        _ => Text::ShowTool,
    }
}

fn next_button(
    place: usize,
    host: &Host,
    known: &ToolHere,
    is_main: bool,
    words: &Words,
    cx: &App,
) -> Button {
    let open = opens(host, part_of(known));
    let button = Button::new(("set-up-tool", place));
    let button = match is_main {
        true => button.main(cx),
        false => button.plain(cx),
    };
    button
        .label(
            words
                .asking(next_for(known), cx)
                .replace("{name}", &known.tool.name),
        )
        .on_click(move |_, _, cx| open(cx))
}

fn why_not(known: &ToolHere, words: &Words) -> String {
    let told = match known.tool.standing {
        ToolStanding::NotPaired => Text::ToolIsNotPairedYet,
        ToolStanding::NeedsPairingAgain => Text::ToolHasToBePairedAgain,
        ToolStanding::TooOld => Text::ToolHasToBeUpdated,
        _ => Text::ToolIsNotStarted,
    };
    words.about(told, &known.tool.name)
}

pub fn choose_tool(
    host: &Host,
    tools: &[&ToolHere],
    back: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    words: &Words,
    cx: &App,
) -> Div {
    page()
        .child(heading(words.get(Text::ChooseTool), layout::TITLE_TEXT))
        .child(note(words.get(Text::NoToolOnThisHost), cx))
        .child(tool_cards(host, tools, words, cx))
        .child(small_note(
            &words.about(Text::NewDeviceHost, &host.name),
            cx,
        ))
        .child(
            Button::new("leave-tools")
                .plain(cx)
                .label(words.get(Text::Back))
                .on_click(back),
        )
}

pub fn empty_list(
    here: &StartHere,
    choose: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    words: &Words,
    cx: &App,
) -> Div {
    let shown = page().max_w(layout::EMPTY_PAGE_WIDTH).text_center();
    let titled = |title: &str, told: &str| {
        page()
            .max_w(layout::EMPTY_PAGE_WIDTH)
            .text_center()
            .child(heading(title, layout::TITLE_TEXT))
            .child(note(told, cx))
    };
    let host = here.host;
    match &here.step {
        FirstStep::Start => ready(host, here, words, cx),
        FirstStep::Choose(_) => titled(
            words.get(Text::NoToolYet),
            &words.about(Text::InstallOneToStart, &host.name),
        )
        .child(
            Button::new("choose-tool")
                .main(cx)
                .label(words.asking(Text::ChooseToolEllipsis, cx))
                .on_click(choose),
        ),
        FirstStep::SetUp(tools) => {
            let (title, told) = match tools[..] {
                [known] if needs_pairing(known) => (
                    words.about(Text::ToolIsNotPairedTitle, &known.tool.name),
                    words
                        .about(Text::PairToSeeChats, &known.tool.name)
                        .replace("{host}", &host.name),
                ),
                [known] if known.tool.standing == ToolStanding::NotRunning => (
                    words.about(Text::ToolIsStopped, &known.tool.name),
                    words
                        .about(Text::StartToSeeChats, &known.tool.name)
                        .replace("{host}", &host.name),
                ),
                _ => {
                    let why = tools.iter().map(|known| why_not(known, words));
                    (
                        words.get(Text::MakeOneToolWork).to_owned(),
                        words.sentences(why),
                    )
                }
            };
            let count = tools.len();
            let buttons = tools.iter().enumerate();
            let buttons = buttons
                .map(|(place, known)| next_button(place, host, known, count == 1, words, cx));
            shown
                .child(heading(&title, layout::TITLE_TEXT))
                .child(note(&told, cx))
                .child(
                    h_flex()
                        .flex_wrap()
                        .justify_center()
                        .gap(layout::GAP)
                        .children(buttons),
                )
        }
    }
}

fn ready(host: &Host, here: &StartHere, words: &Words, cx: &App) -> Div {
    let shown = page().max_w(layout::EMPTY_PAGE_WIDTH).text_center();
    if here.only_herdr_stopped()
        && let Some(tool) = here.working()
    {
        let open = opens(host, HostPart::Herdr);
        let told = words.about(Text::HerdrStoppedOthersWork, &tool.name);
        return shown
            .child(heading(
                &words.about(Text::HostIsReady, &host.name),
                layout::TITLE_TEXT,
            ))
            .child(note(&told, cx))
            .child(
                Button::new("start-herdr")
                    .plain(cx)
                    .label(words.asking(Text::StartHerdrEllipsis, cx))
                    .on_click(move |_, _, cx| open(cx)),
            );
    }
    let told = match host.read_only {
        true => Text::StartChatsOnTheHost,
        false => Text::StartFromHereOrThere,
    };
    shown
        .child(heading(words.get(Text::NoChatsTitle), layout::TITLE_TEXT))
        .child(note(words.get(told), cx))
        .when(!host.read_only, |shown| {
            shown.child(
                Button::new("start-first-chat")
                    .main(cx)
                    .label(words.get(Text::NewChat))
                    .on_click({
                        let host = host.id.clone();
                        move |_, _, cx| app::apply_later(Action::NewOn(host.clone()), cx)
                    }),
            )
        })
}

fn how(known: &ToolHere) -> Text {
    match known.setup {
        AdeSetup::ByPurrdr => Text::PurrdrInstallsTool,
        _ => Text::InstallToolYourself,
    }
}

pub fn tool_cards(host: &Host, tools: &[&ToolHere], words: &Words, cx: &App) -> Div {
    let rows = tools.iter().enumerate().map(|(place, known)| {
        let name = known.tool.name.clone();
        let told = words.about(how(known), &name);
        let open = opens(host, part_of(known));
        Button::new(("choose-tool", place))
            .ghost()
            .w_full()
            .h_auto()
            .px(layout::CARD_INSET)
            .py(layout::GAP)
            .accessibility_label(format!("{name}, {told}"))
            .child(
                h_flex()
                    .w_full()
                    .gap(layout::WIDE_GAP)
                    .child(Icon::new(MoreIcons::SquareTerminal))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .items_start()
                            .child(name)
                            .child(small_note(&told, cx)),
                    )
                    .child(Icon::new(IconName::ChevronRight).small()),
            )
            .on_click(move |_, _, cx| open(cx))
    });
    doors(rows.collect::<Vec<_>>(), cx)
}

pub fn to_pair<'a>(here: &StartHere<'a>) -> Option<&'a ToolHere> {
    match &here.step {
        FirstStep::SetUp(tools) => match tools[..] {
            [known] => needs_pairing(known).then_some(known),
            _ => None,
        },
        _ => None,
    }
}

pub fn after_adding(here: &StartHere, words: &Words, cx: &App) -> Vec<AnyElement> {
    match &here.step {
        FirstStep::Start => Vec::new(),
        FirstStep::Choose(tools) => vec![
            note(words.get(Text::NoToolOnThisHost), cx).into_any_element(),
            tool_cards(here.host, tools, words, cx).into_any_element(),
        ],
        FirstStep::SetUp(tools) => match tools[..] {
            [known] if needs_pairing(known) => vec![
                pairing_steps(&known.tool, words, cx).into_any_element(),
                note(words.get(Text::ChatsOpenAfterPairing), cx).into_any_element(),
            ],
            _ => {
                let buttons = tools.iter().enumerate();
                let buttons = buttons
                    .map(|(place, known)| next_button(place, here.host, known, false, words, cx));
                let why = tools.iter().map(|known| why_not(known, words));
                vec![
                    note(&words.sentences(why), cx).into_any_element(),
                    h_flex()
                        .flex_wrap()
                        .justify_center()
                        .gap(layout::GAP)
                        .children(buttons)
                        .into_any_element(),
                ]
            }
        },
    }
}

pub fn sidebar_note(here: &StartHere, words: &Words) -> Option<String> {
    match &here.step {
        FirstStep::Start => None,
        FirstStep::SetUp(tools) => match tools[..] {
            [known] if needs_pairing(known) => {
                Some(words.about(Text::ChatsComeAfterPairing, &known.tool.name))
            }
            _ => Some(words.get(Text::NoChatsTitle).to_owned()),
        },
        FirstStep::Choose(_) => Some(words.get(Text::ChatsComeAfterSetup).to_owned()),
    }
}
