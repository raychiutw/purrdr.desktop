use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Role, div};
use purrdr_desktop_core::{Action, Host, HostPart, State, Text, Token};

use crate::controls::{ButtonLook as _, Switch};
use crate::files_parts::{on_this_system, said, why};
use crate::parts::{Command, Words, card, heading, note, small_note, small_trouble};
use crate::upkeep_parts::{Door, door, group, offline, reading};
use crate::{app, layout, theme};

pub fn entrance(state: &State, host: &Host, words: &Words, cx: &App) -> Button {
    let folders = &state.allowed_folders;
    let value = match (state.may_manage_files(&host.id), folders.folders.len()) {
        _ if host.read_only => words.get(Text::OnlyToLook).to_owned(),
        (false, _) => words.get(Text::FilesOff).to_owned(),
        (true, 1) if folders.is_known => words.get(Text::OneAllowedFolder).to_owned(),
        (true, count) if folders.is_known => words.counted(Text::AllowedFoldersCount, count),
        (true, _) => words.get(Text::FilesOn).to_owned(),
    };
    let shown = Door {
        id: "open-files-page".into(),
        part: HostPart::Files,
        name: words.get(Text::FileManagement).to_owned(),
        value: Some(value),
        told: None,
        opens_offline: true,
    };
    door(shown, host, words, cx)
}

pub fn page(state: &State, host: &Host, words: &Words, cx: &App) -> Div {
    let (to_turn, to_open) = (host.id.clone(), host.id.clone());
    let is_on = state.may_manage_files(&host.id);
    let name = words.get(Text::FileManagement);
    let switch = Switch::new("manage-files", name, is_on, move |is_on, _, cx| {
        app::apply_later(Action::AllowFiles(to_turn.clone(), is_on), cx);
    });
    let turn = h_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .child(v_flex().flex_1().min_w_0().child(name).child(small_note(
            &words.about(Text::FilesSwitchTold, &host.name),
            cx,
        )))
        .child(div().flex_none().child(switch.small()));
    let open = on_this_system(Text::OpenFilesWindow, Text::OpenFilesWindowOffMac, cx);
    let open = h_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .child(div().flex_1().child(words.get(Text::FilesHeading)))
        .child(
            Button::new("open-files-window")
                .plain(cx)
                .label(words.get(open))
                .on_click(move |_, _, cx| {
                    app::apply_later(Action::OpenFiles(to_open.clone()), cx);
                }),
        );
    let choices = group([turn.into_any_element(), open.into_any_element()], cx);
    v_flex()
        .w_full()
        .gap(layout::GUIDE_GAP)
        .children(offline(host, words, cx))
        .child(choices)
        .child(allowed(state, host, words, cx))
        .child(note(words.get(Text::PrivateFilesNeverShown), cx))
}

fn allowed(state: &State, host: &Host, words: &Words, cx: &App) -> Div {
    let allowed = &state.allowed_folders;
    let shown = v_flex().w_full().gap(layout::GAP).child(heading(
        words.get(Text::AllowedFoldersHeading),
        layout::BODY_TEXT,
    ));
    if !allowed.is_known {
        let trouble = allowed.trouble;
        return shown
            .when(trouble.is_none() && host.is_reached, |shown| {
                shown.child(reading(words, cx))
            })
            .children(trouble.map(|trouble| small_trouble(&why(trouble, words), cx)));
    }
    let mono = cx.theme().mono_font_family.clone();
    let folders = allowed.folders.iter().map(|folder| {
        h_flex()
            .w_full()
            .gap(layout::GAP)
            .child(
                Icon::new(IconName::Folder)
                    .small()
                    .flex_none()
                    .text_color(theme::color(Token::AccentText, cx)),
            )
            .child(
                div()
                    .min_w_0()
                    .font_family(mono.clone())
                    .child(said(folder.shown.clone(), Role::ListItem)),
            )
            .into_any_element()
    });
    let listed = if allowed.folders.is_empty() {
        card(cx).child(note(words.get(Text::NoAllowedFolders), cx))
    } else {
        group(folders, cx)
    };
    shown
        .child(listed)
        .child(note(
            &words.about(Text::AllowedFoldersOnHost, &host.name),
            cx,
        ))
        .child(Command::new(
            "add-folder-command",
            allowed.add_command.clone(),
            words,
        ))
}
