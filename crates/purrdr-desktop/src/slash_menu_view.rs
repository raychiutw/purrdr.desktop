use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, FontWeight, HighlightStyle, Role, ScrollHandle, SharedString, StyledText, div,
    relative,
};
use purrdr_desktop_core::{
    Action, ChatKey, CommandSource, MissingCommands, SlashAct, SlashCommand, SlashList, SlashMenu,
    State, Text, Token, Viewer, tells_what_a_shell_printed,
};

use crate::parts::{Command, UPDATE, Words, heading, labelled, note, small_note};
use crate::system::{System, habits, running};
use crate::{app, layout, theme};

pub fn slash_menu(
    state: &State,
    viewer: &Viewer,
    words: &Words,
    scroll: &ScrollHandle,
    cx: &App,
) -> Option<AnyElement> {
    let menu = state.view(viewer)?.composer.slash_menu.as_ref()?;
    let chat = &state.chat_in(viewer)?.key;
    let content = match &menu.list {
        SlashList::Loading => labelled(
            "slash-told",
            Role::Status,
            words.get(Text::LoadingCommands).into(),
        )
        .flex()
        .items_center()
        .p(layout::WIDE_GAP)
        .gap(layout::GAP)
        .child(Spinner::new().small())
        .child(note(words.get(Text::LoadingCommands), cx))
        .into_any_element(),
        SlashList::NoMatches => v_flex()
            .id("slash-told")
            .role(Role::Status)
            .p(layout::WIDE_GAP)
            .child(heading(
                words.get(Text::NoMatchingCommands),
                layout::BODY_TEXT,
            ))
            .child(small_note(&with_key(Text::SentAsItIs, words, cx), cx))
            .into_any_element(),
        SlashList::NotListed => {
            let told = menu
                .missing
                .map_or("", |missing| not_listed(missing, words));
            labelled("slash-told", Role::Status, told.into())
                .p(layout::WIDE_GAP)
                .child(small_note(told, cx))
                .into_any_element()
        }
        SlashList::HostTooOld => too_old(menu, state, chat, words, cx),
        SlashList::Commands {
            commands,
            highlighted,
            may_be_incomplete,
        } => {
            let rows = commands.iter().enumerate();
            let rows = rows
                .map(|(place, command)| row(chat, menu, command, place, *highlighted, words, cx));
            v_flex()
                .child(
                    v_flex()
                        .id("slash-commands")
                        .role(Role::ListBox)
                        .aria_label(words.get(Text::Commands))
                        .test_support()
                        .max_h(layout::SLASH_MENU_HEIGHT)
                        .overflow_y_scroll()
                        .track_scroll(scroll)
                        .children(rows),
                )
                .child(below(menu, *may_be_incomplete, words, cx))
                .into_any_element()
        }
    };
    let shown = v_flex()
        .id("slash-menu")
        .test_support()
        .absolute()
        .bottom(relative(1.))
        .mb(layout::GAP)
        .w_full()
        .p(layout::COMPOSER_INSET)
        .rounded(habits(cx).card_radius)
        .border_1()
        .border_color(cx.theme().border)
        .bg(theme::color(Token::Page, cx))
        .shadow_lg()
        .occlude()
        .child(content);
    Some(shown.into_any_element())
}

fn row(
    chat: &ChatKey,
    menu: &SlashMenu,
    command: &SlashCommand,
    place: usize,
    highlighted: usize,
    words: &Words,
    cx: &App,
) -> AnyElement {
    let is_highlighted = place == highlighted;
    let source = source(&command.source, words);
    let called = called(command);
    let label = [&called, &command.summary, &source];
    let label = label.into_iter().filter(|part| !part.is_empty());
    let label = label.cloned().collect::<Vec<_>>().join(", ");
    let (ink, quiet) = if is_highlighted {
        let on_fill = theme::color(Token::OnFill, cx);
        (on_fill, on_fill)
    } else {
        (cx.theme().foreground, cx.theme().muted_foreground)
    };
    let chat = chat.clone();
    h_flex()
        .id(("slash-command", place))
        .role(Role::ListBoxOption)
        .aria_label(label)
        .aria_selected(is_highlighted)
        .test_support()
        .flex_none()
        .w_full()
        .min_w_0()
        .h(layout::CONTROL_SIZE)
        .px(layout::CHAT_ROW_INSET)
        .gap(layout::GAP)
        .rounded(layout::CONTROL_RADIUS)
        .text_color(ink)
        .when(is_highlighted, |row| {
            row.bg(theme::color(Token::SelectedFill, cx))
                .font_weight(FontWeight::SEMIBOLD)
        })
        .child(
            div()
                .w(layout::SLASH_NAME_WIDTH)
                .flex_none()
                .truncate()
                .font_family(cx.theme().mono_font_family.clone())
                .text_size(layout::LAST_MESSAGE_TEXT)
                .child(with_match(command, &called, &menu.query)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(layout::LAST_MESSAGE_TEXT)
                .text_color(quiet)
                .child(command.summary.clone()),
        )
        .child(
            div()
                .flex_none()
                .text_size(layout::SMALL_TEXT)
                .text_color(quiet)
                .child(source),
        )
        .on_mouse_down(gpui_kit::MouseButton::Left, |_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .on_click(move |_, _, cx| {
            let choose = SlashAct::ChooseAt(place);
            app::apply_later(Action::OnSlashMenu(chat.clone(), choose), cx);
        })
        .into_any_element()
}

fn called(command: &SlashCommand) -> String {
    let hint = command.argument_hint.as_ref();
    let hint = hint.map(|hint| format!(" {hint}")).unwrap_or_default();
    format!("{}{}{hint}", command.prefix, command.name)
}

fn with_match(command: &SlashCommand, called: &str, query: &str) -> StyledText {
    let start = command.prefix.len_utf8();
    let found = start..start + query.len();
    let is_match = called
        .get(found.clone())
        .is_some_and(|it| !it.is_empty() && it.to_lowercase() == query.to_lowercase());
    let bold = HighlightStyle {
        font_weight: Some(FontWeight::BOLD),
        ..HighlightStyle::default()
    };
    let bold = is_match.then_some((0..found.end, bold));
    StyledText::new(called.to_owned()).with_highlights(bold)
}

fn source(source: &CommandSource, words: &Words) -> String {
    match source {
        CommandSource::BuiltIn => words.get(Text::BuiltInCommand).to_owned(),
        CommandSource::Project => words.get(Text::ProjectCommand).to_owned(),
        CommandSource::Personal => words.get(Text::PersonalCommand).to_owned(),
        CommandSource::Plugin(name) => name.clone().unwrap_or_else(|| "Plugin".to_owned()),
        CommandSource::Other => words.get(Text::OtherCommand).to_owned(),
    }
}

fn not_listed(missing: MissingCommands, words: &Words) -> &'static str {
    words.get(match missing {
        MissingCommands::NotKnown => Text::CommandsNotKnownHere,
        MissingCommands::NotRead => Text::CommandsNotRead,
    })
}

fn below(menu: &SlashMenu, may_be_incomplete: bool, words: &Words, cx: &App) -> impl IntoElement {
    let keys = with_key(Text::SlashMenuKeys, words, cx);
    let told = if let Some(missing) = menu.missing {
        not_listed(missing, words).to_owned()
    } else if may_be_incomplete {
        words.get(Text::CommandsMayBeIncomplete).to_owned()
    } else if menu.is_inline && menu.lists_slashes() {
        format!("{} · {keys}", words.get(Text::OnlyMidSentence))
    } else {
        keys
    };
    let chosen = menu.highlighted().map(called).unwrap_or_default();
    labelled(
        "slash-chosen",
        Role::Status,
        format!("{chosen}. {told}").into(),
    )
    .px(layout::CHAT_ROW_INSET)
    .py(layout::TIGHT_GAP)
    .text_size(layout::SMALL_TEXT)
    .text_color(cx.theme().muted_foreground)
    .child(told)
}

fn too_old(menu: &SlashMenu, state: &State, chat: &ChatKey, words: &Words, cx: &App) -> AnyElement {
    let icon = Icon::new(IconName::Info).flex_none().mt(layout::TIGHT_GAP);
    let line = h_flex()
        .w_full()
        .min_w_0()
        .items_start()
        .gap(layout::GAP)
        .p(layout::GAP)
        .child(icon);
    if menu.is_inline {
        let title = words.get(Text::UpdateToSeeCommands);
        return line
            .child(heading(title, layout::BODY_TEXT))
            .into_any_element();
    }
    let mut hosts = state.hosts.iter();
    let host = hosts.find(|host| host.id == *chat.host());
    let host = host.map(|host| words.about(Text::RunOnNamedHost, &host.name));
    v_flex()
        .w_full()
        .child(
            line.child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(heading(
                        words.get(Text::UpdateToListCommands),
                        layout::BODY_TEXT,
                    ))
                    .children(host.map(|host| small_note(&host, cx))),
            ),
        )
        .child(Command::new("update-to-list-commands", UPDATE, words))
        .into_any_element()
}

pub fn runs_on_host(
    state: &State,
    viewer: &Viewer,
    words: &Words,
    cx: &App,
) -> Option<impl IntoElement + use<>> {
    let agent = state.chat_in(viewer)?.agent.as_deref()?;
    let told = words.get(Text::RunsOnTheHost).replace("{agent}", agent);
    let told = match tells_what_a_shell_printed(agent) {
        true => told,
        false => words.one_after_another(&told, words.get(Text::ResultInTheTerminal)),
    };
    state.view(viewer)?.composer.runs_on_host.then(|| {
        labelled("runs-on-host", Role::Status, told.clone().into())
            .flex()
            .items_center()
            .w_full()
            .min_w_0()
            .gap(layout::GAP)
            .px(layout::GAP)
            .text_color(cx.theme().muted_foreground)
            .child(Icon::new(MoreIcons::SquareTerminal).small().flex_none())
            .child(SharedString::from(told))
    })
}

fn with_key(text: Text, words: &Words, cx: &App) -> String {
    let key = match running(cx) {
        System::Mac => "Return",
        System::Windows | System::Linux => "Enter",
    };
    words.get(text).replace("{key}", key)
}
