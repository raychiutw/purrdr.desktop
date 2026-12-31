use std::path::{Path, PathBuf};
use std::time::SystemTime;

use gpui_kit::component::button::Button;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::live_region::LiveRegion;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex,
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Div, Entity, FocusHandle, FontWeight, Role, Window, div};
use jiff::Timestamp;
use purrdr_desktop_core::{Action, Desktop, LogExport, State, Text, Token, diagnostic_log_name};

use crate::controls::ButtonLook as _;
use crate::new_version::new_version;
use crate::parts::{Words, card, explained, heading, labelled, note, paragraph};
use crate::system::{System, running};
use crate::upkeep_parts::Mark;
use crate::{app, layout, theme};

const INCLUDED: [Text; 4] = [
    Text::LogHasVersions,
    Text::LogHasUnexpectedCloses,
    Text::LogHasConnections,
    Text::LogHasHostCount,
];
const NOT_INCLUDED: [Text; 4] = [
    Text::LogLacksChats,
    Text::LogLacksHosts,
    Text::LogLacksLinks,
    Text::LogLacksKeys,
];

const CLOSED_UNEXPECTEDLY: Mark = Mark::Trouble;

pub fn offer(state: &State, words: &Words, cx: &App) -> Option<Div> {
    if state.diagnostics.closed_unexpectedly {
        return Some(closed_unexpectedly(words, cx));
    }
    new_version(state, words, cx)
}

fn closed_unexpectedly(words: &Words, cx: &App) -> Div {
    let title = h_flex()
        .gap(layout::GAP)
        .child(
            Icon::new(IconName::TriangleAlert)
                .flex_none()
                .text_color(cx.theme().danger),
        )
        .child(
            LiveRegion::new("closed-unexpectedly", words.get(Text::ClosedUnexpectedly))
                .flex_1()
                .min_w_0()
                .font_weight(FontWeight::SEMIBOLD),
        );
    let choices = h_flex()
        .justify_end()
        .gap(layout::GAP)
        .child(
            Button::new("dismiss-unexpected-close")
                .plain(cx)
                .h(layout::CONTROL_SIZE)
                .label(words.get(Text::CloseNotice))
                .on_click(|_, _, cx| app::apply_later(Action::DismissUnexpectedClose, cx)),
        )
        .child(
            Button::new("save-log")
                .main(cx)
                .h(layout::CONTROL_SIZE)
                .label(words.asking(Text::SaveLogEllipsis, cx))
                .on_click(|_, _, cx| app::export_diagnostic_log(cx)),
        );
    let shown = v_flex()
        .gap(layout::TIGHT_GAP)
        .child(title)
        .child(note(words.get(Text::CanSaveLog), cx))
        .child(choices);
    card(cx).p(layout::WIDE_GAP).child(shown)
}

struct ExportingLog {
    desktop: Entity<Desktop>,
    focus: FocusHandle,
    seen: Option<LogExport>,
    dialog: Option<DialogId>,
}

pub fn open(window: &mut Window, cx: &mut App) {
    let desktop = app::desktop(cx);
    let words = Words(desktop.read(cx).state().language);
    let view = cx.new(|cx| ExportingLog::new(desktop, window, cx));
    let shown = view.clone();
    let dialog = window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title(words.get(Text::ExportLogTitle))
            .width(layout::TEST_WIDTH)
            .centered()
            .overlay_closable(false)
            .close_button(false)
            .child(shown.clone())
    });
    view.update(cx, |view, cx| {
        view.dialog = Some(dialog);
        window.focus(&view.focus, cx);
    });
}

impl ExportingLog {
    fn new(desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_in(&desktop, window, |this, desktop, window, cx| {
            let now = desktop.read(cx).state().diagnostics.export.clone();
            if now != this.seen {
                this.seen = now;
                window.focus(&this.focus, cx);
                cx.notify();
            }
        })
        .detach();
        cx.on_release(|_, cx| app::apply_later(Action::CloseLogExport, cx))
            .detach();
        Self {
            desktop,
            focus: cx.focus_handle(),
            seen: None,
            dialog: None,
        }
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(dialog) = self.dialog.take() {
            window.close_dialog_by_id(dialog, cx);
        }
    }

    fn close_button(&self, name: Text, words: &Words, cx: &Context<Self>) -> Button {
        Button::new("close-log-export")
            .plain(cx)
            .label(words.get(name))
            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)))
    }

    fn asking(&self, words: &Words, cx: &Context<Self>) -> Div {
        let is_saving = self.seen == Some(LogExport::Saving);
        let save = words.asking(save_name(cx), cx);
        v_flex()
            .w_full()
            .gap(layout::WIDE_GAP)
            .child(note(words.get(Text::LogStaysHere), cx))
            .child(
                card(cx).child(
                    h_flex()
                        .w_full()
                        .items_start()
                        .gap(layout::WIDE_GAP)
                        .child(listed(Text::Included, INCLUDED, true, words, cx))
                        .child(listed(Text::NotIncluded, NOT_INCLUDED, false, words, cx)),
                ),
            )
            .child(
                buttons()
                    .child(self.close_button(Text::Cancel, words, cx))
                    .child(
                        Button::new("choose-log-place")
                            .main(cx)
                            .label(save)
                            .disabled(is_saving)
                            .on_click(|_, _, cx| choose_place(cx)),
                    ),
            )
    }

    fn saved(&self, file: &Path, words: &Words, cx: &Context<Self>) -> Div {
        let color = theme::color(Token::StatusWorking, cx);
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let title = words.get(Text::LogSaved);
        let to_show = file.to_owned();
        let reveal = Button::new("reveal-log")
            .plain(cx)
            .label(words.get(reveal_name(cx)))
            .on_click(move |_, _, cx| cx.reveal_path(&to_show));
        let told = explained(IconName::Check, color, title, &name, Some(reveal), cx);
        self.outcome(format!("{title} {name}"), told, words, cx)
    }

    fn not_saved(&self, words: &Words, cx: &Context<Self>) -> Div {
        let (title, told) = (Text::LogNotSaved, Text::CannotWriteLogThere);
        let (title, told) = (words.get(title), words.get(told));
        let color = cx.theme().danger;
        let again = Button::new("choose-log-place")
            .plain(cx)
            .label(words.asking(Text::ChooseLogPlace, cx))
            .on_click(|_, _, cx| choose_place(cx));
        let shown = explained(IconName::TriangleAlert, color, title, told, Some(again), cx);
        self.outcome(format!("{title}. {told}"), shown, words, cx)
    }

    fn nothing_yet(&self, words: &Words, cx: &Context<Self>) -> Div {
        let (title, told) = (words.get(Text::NoLogYet), words.get(Text::LogFillsInLater));
        let color = cx.theme().muted_foreground;
        let shown = explained(IconName::Info, color, title, told, None, cx);
        self.outcome(format!("{title}. {told}"), shown, words, cx)
    }

    fn outcome(&self, label: String, shown: Div, words: &Words, cx: &Context<Self>) -> Div {
        v_flex()
            .w_full()
            .gap(layout::WIDE_GAP)
            .child(
                labelled("log-export", Role::Status, label.into())
                    .w_full()
                    .child(shown),
            )
            .child(buttons().child(self.close_button(Text::CloseNotice, words, cx)))
    }
}

impl Render for ExportingLog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let has_log = state.diagnostics.has_log;
        let shown = match &self.seen {
            _ if !has_log => self.nothing_yet(&words, cx),
            Some(LogExport::Saved(file)) => self.saved(file, &words, cx),
            Some(LogExport::NotSaved) => self.not_saved(&words, cx),
            Some(LogExport::Saving) | None => self.asking(&words, cx),
        };
        div().w_full().track_focus(&self.focus).child(shown)
    }
}

fn buttons() -> Div {
    h_flex().w_full().justify_end().gap(layout::GAP)
}

fn listed(title: Text, items: [Text; 4], is_in: bool, words: &Words, cx: &App) -> Div {
    let (icon, color) = if is_in {
        (IconName::Check, theme::color(Token::AccentText, cx))
    } else {
        (IconName::Close, cx.theme().muted_foreground)
    };
    let items = items.into_iter().map(move |item| {
        h_flex()
            .items_start()
            .gap(layout::GAP)
            .child(
                Icon::new(icon.clone())
                    .small()
                    .flex_none()
                    .text_color(color),
            )
            .child(div().min_w_0().child(paragraph(words.get(item))))
    });
    v_flex()
        .flex_1()
        .min_w_0()
        .gap(layout::TIGHT_GAP)
        .child(heading(words.get(title), layout::BODY_TEXT))
        .children(items)
}

fn save_name(cx: &App) -> Text {
    match running(cx) {
        System::Mac => Text::SaveEllipsis,
        System::Windows | System::Linux => Text::SaveAsEllipsis,
    }
}

fn reveal_name(cx: &App) -> Text {
    match running(cx) {
        System::Mac => Text::ShowInFinder,
        System::Windows => Text::ShowInExplorer,
        System::Linux => Text::ShowInFiles,
    }
}

fn choose_place(cx: &mut App) {
    let folder = dirs::download_dir().or_else(dirs::home_dir);
    let folder = folder.unwrap_or_else(|| PathBuf::from("."));
    let now = Timestamp::try_from(SystemTime::now()).unwrap_or_default();
    let chosen = cx.prompt_for_new_path(&folder, Some(&diagnostic_log_name(now)));
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(file))) = chosen.await {
            cx.update(|cx| app::apply(Action::ExportDiagnosticLog(file), cx));
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unexpected_close_is_a_caution_rather_than_a_failure() {
        assert_eq!(CLOSED_UNEXPECTEDLY, Mark::Caution);
    }
}
