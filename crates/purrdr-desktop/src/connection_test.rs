use gpui_kit::component::button::Button;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Div, Entity, FocusHandle, Role, Window, div};
use purrdr_desktop_core::{
    Action, ConnectionTest, Desktop, Finding, HostId, LinkPart, PartStatus, Text, Token,
};

use crate::controls::ButtonLook as _;
use crate::dialogs::OpensDialogs as _;
use crate::host_status::{method, trouble_mark};
use crate::parts::{Command, CopyButton, CopyLook, Words, bordered_card, labelled, note};
use crate::{app, layout, theme};

struct TestingConnection {
    desktop: Entity<Desktop>,
    focus: FocusHandle,
    was_over: bool,
    dialog: Option<DialogId>,
}

pub fn open(host: HostId, window: &mut Window, cx: &mut App) {
    app::apply_later(Action::TestConnection(host), cx);
    window.defer(cx, |window, cx| {
        let desktop = app::desktop(cx);
        if desktop.read(cx).state().connection_test.is_none() {
            return;
        }
        let view = cx.new(|cx| TestingConnection::new(desktop.clone(), window, cx));
        let shown = view.clone();
        let dialog = window.show_dialog(cx, move |dialog, _, cx| {
            let state = desktop.read(cx).state();
            let words = Words(state.language);
            let title = state.connection_test.as_ref();
            let title = title.map_or_else(String::new, |test| title_of(test, &words));
            let testing = shown.clone();
            dialog
                .title(title)
                .width(layout::TEST_WIDTH)
                .centered()
                .overlay_closable(false)
                .close_button(false)
                .on_ok(move |_, _, cx| {
                    testing.update(cx, |testing, cx| testing.test_again(cx));
                    false
                })
                .on_cancel(|_, _, cx| {
                    app::apply_later(Action::CloseConnectionTest, cx);
                    false
                })
                .child(shown.clone())
        });
        view.update(cx, |view, cx| {
            view.dialog = Some(dialog);
            window.focus(&view.focus, cx);
        });
    });
}

fn title_of(test: &ConnectionTest, words: &Words) -> String {
    match &test.finding {
        Some(finding) => words.get(finding.headline).to_owned(),
        None if test.is_over => words.get(Text::EverythingWorks).to_owned(),
        None => words
            .get(Text::TestingMethod)
            .replace("{method}", method(test.kind, words)),
    }
}

impl TestingConnection {
    fn new(desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_in(&desktop, window, |this, _, window, cx| {
            this.follow(window, cx);
        })
        .detach();
        cx.on_release(|this, cx| {
            if this.dialog.is_some() {
                app::apply_later(Action::CloseConnectionTest, cx);
            }
        })
        .detach();
        Self {
            desktop,
            focus: cx.focus_handle(),
            was_over: false,
            dialog: None,
        }
    }

    fn test<'a>(&self, cx: &'a App) -> Option<&'a ConnectionTest> {
        self.desktop.read(cx).state().connection_test.as_ref()
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(is_over) = self.test(cx).map(|test| test.is_over) else {
            if let Some(dialog) = self.dialog.take() {
                window.close_dialog_by_id(dialog, cx);
            }
            return;
        };
        if is_over != self.was_over {
            self.was_over = is_over;
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    fn test_again(&self, cx: &mut Context<Self>) {
        let over = self.test(cx).filter(|test| test.is_over);
        if let Some(host) = over.map(|test| test.host.clone()) {
            app::apply_later(Action::TestConnection(host), cx);
        }
    }

    fn buttons(&self, is_over: bool, words: &Words, cx: &Context<Self>) -> Div {
        let row = h_flex().w_full().gap(layout::GAP);
        let close = |id: &'static str, name: Text| {
            Button::new(id)
                .plain(cx)
                .label(words.get(name))
                .on_click(|_, _, cx| app::apply_later(Action::CloseConnectionTest, cx))
        };
        if !is_over {
            return row.justify_end().child(close("cancel-test", Text::Cancel));
        }
        let desktop = self.desktop.clone();
        let result = move |cx: &App| {
            let state = desktop.read(cx).state();
            let test = state.connection_test.as_ref()?;
            Some(test.report(&state.version, state.language))
        };
        let look = CopyLook::Plain;
        row.child(CopyButton::new(
            "copy-result",
            Text::CopyResult,
            look,
            words,
            result,
        ))
        .child(div().flex_1())
        .child(close("finish-test", Text::Done))
        .child(
            Button::new("test-again")
                .main(cx)
                .label(words.get(Text::TestAgainButton))
                .on_click(cx.listener(|this, _, _, cx| this.test_again(cx))),
        )
    }
}

fn mark(status: PartStatus, cx: &App) -> AnyElement {
    let accent = theme::color(Token::AccentText, cx);
    match status {
        PartStatus::Working => Icon::new(IconName::Check)
            .small()
            .text_color(accent)
            .into_any_element(),
        PartStatus::Problem => trouble_mark(cx).into_any_element(),
        PartStatus::Testing => Spinner::new().small().color(accent).into_any_element(),
        PartStatus::NotTested => div()
            .w(layout::NOT_TESTED.width)
            .h(layout::NOT_TESTED.height)
            .rounded_full()
            .bg(cx.theme().muted_foreground)
            .into_any_element(),
    }
}

fn what_to_do(finding: &Finding, words: &Words, cx: &App) -> Vec<Div> {
    let steps = finding.steps.iter().map(|step| {
        let command = step.command;
        v_flex()
            .w_full()
            .gap(layout::GAP)
            .child(note(words.get(step.text), cx))
            .children(command.map(|line| Command::new("command-to-fix", line, words)))
    });
    steps.collect()
}

fn part(
    place: usize,
    shown: (LinkPart, PartStatus),
    test: &ConnectionTest,
    words: &Words,
    cx: &App,
) -> impl IntoElement + use<> {
    let (part, status) = shown;
    let is_broken = status == PartStatus::Problem;
    let (name, result) = (words.get(part.name()), words.get(status.name()));
    let label = format!("{name}, {result}");
    let color = if is_broken {
        cx.theme().danger
    } else {
        cx.theme().muted_foreground
    };
    let finding = test.finding.as_ref().filter(|_| is_broken);
    let steps = finding.map(|finding| what_to_do(finding, words, cx));
    labelled(("link-part", place), Role::ListItem, label.into())
        .flex()
        .items_start()
        .w_full()
        .gap(layout::WIDE_GAP)
        .py(layout::TAG_GAP)
        .child(
            h_flex()
                .flex_none()
                .justify_center()
                .size(layout::PART_MARK)
                .child(mark(status, cx)),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(layout::GAP)
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .gap(layout::GAP)
                        .child(name)
                        .child(
                            div()
                                .flex_none()
                                .text_size(layout::LAST_MESSAGE_TEXT)
                                .text_color(color)
                                .child(result),
                        ),
                )
                .children(steps.into_iter().flatten()),
        )
}

fn progress(test: &ConnectionTest, words: &Words, cx: &App) -> impl IntoElement + use<> {
    let kind = method(test.kind, words);
    let name = match &test.address {
        Some(address) => format!("{kind} · {address}"),
        None => kind.to_owned(),
    };
    let elsewhere = test.finding.as_ref();
    let elsewhere = elsewhere.filter(|_| test.broken_part().is_none());
    let parts = test.parts.iter().enumerate();
    labelled("test-progress", Role::Status, title_of(test, words).into())
        .flex()
        .flex_col()
        .w_full()
        .gap(layout::WIDE_GAP)
        .when(test.is_over, |shown| shown.child(note(&name, cx)))
        .child(
            bordered_card(cx)
                .py(layout::TAG_GAP)
                .bg(cx.theme().background)
                .child(
                    labelled(
                        "link-parts",
                        Role::List,
                        words.get(Text::TestConnection).into(),
                    )
                    .flex()
                    .flex_col()
                    .children(parts.map(|(place, shown)| part(place, *shown, test, words, cx))),
                ),
        )
        .children(
            elsewhere
                .into_iter()
                .flat_map(|it| what_to_do(it, words, cx)),
        )
}

impl Render for TestingConnection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let words = Words(self.desktop.read(cx).state().language);
        let shown = self.test(cx).map(|test| {
            v_flex()
                .w_full()
                .gap(layout::WIDE_GAP)
                .child(progress(test, &words, cx))
                .child(self.buttons(test.is_over, &words, cx))
        });
        div()
            .id("connection-test")
            .track_focus(&self.focus)
            .w_full()
            .pt(layout::TAG_GAP)
            .text_size(layout::BODY_TEXT)
            .children(shown)
    }
}
