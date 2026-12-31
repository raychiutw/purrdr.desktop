use gpui_kit::base::TestSupportExt as _;
use std::sync::Arc;

use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::Button;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, FocusHandle, Role, ScrollHandle, Window, div};
use purrdr_desktop_core::{Action, Desktop, SecretFinding, SecretKind, Text, Viewer};

use crate::controls::{ButtonLook as _, outlined};
use crate::dialogs::OpensDialogs as _;
use crate::parts::{Words, heading, labelled, note};
use crate::system::habits;
use crate::{app, layout};

pub struct SecretCheckView {
    desktop: Entity<Desktop>,
    viewer: Viewer,
    shown: Option<(Arc<[SecretFinding]>, DialogId)>,
}

impl SecretCheckView {
    pub fn new(
        desktop: Entity<Desktop>,
        viewer: Viewer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_in(&desktop, window, |this, _, window, cx| {
            this.changed(window, cx);
        })
        .detach();
        Self {
            desktop,
            viewer,
            shown: None,
        }
    }

    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let view = state.view(&self.viewer);
        let found = view.and_then(|view| view.findings.clone());
        let words = Words(state.language);
        if self.shown.as_ref().map(|(shown, _)| shown) == found.as_ref() {
            return;
        }
        if let Some((_, dialog)) = self.shown.take() {
            window.close_dialog_by_id(dialog, cx);
        }
        self.shown = found.map(|found| {
            (
                found.clone(),
                warn(found, self.viewer.clone(), words, window, cx),
            )
        });
    }
}

fn warn(
    found: Arc<[SecretFinding]>,
    viewer: Viewer,
    words: Words,
    window: &mut Window,
    cx: &mut App,
) -> DialogId {
    let (back, scroll) = (cx.focus_handle(), ScrollHandle::new());
    let to_focus = back.clone();
    let dialog = window.show_dialog(cx, move |dialog, _, cx| {
        let (sends, goes_back) = (
            Action::SendAnyway(viewer.clone()),
            Action::BackToEditing(viewer.clone()),
        );
        let (on_ok, on_cancel) = (goes_back.clone(), goes_back.clone());
        dialog
            .w(layout::DIALOG_WIDTH)
            .centered()
            .close_button(false)
            .overlay_closable(false)
            .on_ok(move |_, _, cx| {
                app::apply_later(on_ok.clone(), cx);
                false
            })
            .on_cancel(move |_, _, cx| {
                app::apply_later(on_cancel.clone(), cx);
                false
            })
            .child(told(&found, sends, goes_back, &words, &back, &scroll, cx))
    });
    to_focus.focus(window, cx);
    dialog
}

fn told(
    found: &[SecretFinding],
    sends: Action,
    goes_back: Action,
    words: &Words,
    back: &FocusHandle,
    scroll: &ScrollHandle,
    cx: &App,
) -> impl IntoElement {
    let rows = found.iter().enumerate();
    let rows = rows.map(|(place, finding)| row(place, finding, words, cx));
    v_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .text_size(layout::BODY_TEXT)
        .child(heading(
            words.get(Text::MayContainSecret),
            layout::BODY_TEXT,
        ))
        .child(note(words.get(Text::CheckedOnlyHere), cx))
        .child(
            div()
                .relative()
                .w_full()
                .rounded(habits(cx).card_radius)
                .bg(cx.theme().group_box)
                .child(outlined(
                    v_flex()
                        .id("found-secrets")
                        .role(Role::List)
                        .test_support()
                        .px(layout::WIDE_GAP)
                        .max_h(layout::FINDINGS_HEIGHT)
                        .rounded(habits(cx).card_radius)
                        .overflow_y_scroll()
                        .track_scroll(scroll)
                        .children(rows),
                    cx,
                ))
                .vertical_scrollbar(scroll),
        )
        .child(
            h_flex()
                .w_full()
                .justify_end()
                .gap(layout::GAP)
                .child(
                    Button::new("send-anyway")
                        .plain(cx)
                        .label(words.get(Text::SendAnyway))
                        .on_click(move |_, _, cx| app::apply_later(sends.clone(), cx)),
                )
                .child(
                    Button::new("back-to-editing")
                        .main(cx)
                        .track_focus(back)
                        .label(words.get(Text::BackToEditing))
                        .on_click(move |_, _, cx| app::apply_later(goes_back.clone(), cx)),
                ),
        )
}

fn row(place: usize, finding: &SecretFinding, words: &Words, cx: &App) -> impl IntoElement + use<> {
    let kind = name(finding.kind, words);
    let line = words.get(match finding.is_quoted {
        true => Text::OnQuotedLine,
        false => Text::OnLine,
    });
    let line = line.replace("{line}", &finding.line.to_string());
    let muted = cx.theme().muted_foreground;
    let label = format!("{kind}, {line}");
    labelled(("found-secret", place), Role::ListItem, label.into())
        .flex()
        .flex_none()
        .items_center()
        .gap(layout::WIDE_GAP)
        .py(layout::GAP)
        .when(place > 0, |row| {
            row.border_t_1().border_color(cx.theme().border)
        })
        .child(Icon::new(MoreIcons::Key).small().text_color(muted))
        .child(div().flex_1().min_w_0().child(kind))
        .child(div().flex_none().text_color(muted).child(line))
}

fn name(kind: SecretKind, words: &Words) -> &'static str {
    words.get(match kind {
        SecretKind::PrivateKey => Text::PrivateKeyFound,
        SecretKind::GitHubToken => Text::GitHubTokenFound,
        SecretKind::SkKey => Text::SkKeyFound,
        SecretKind::AwsKey => Text::AwsKeyFound,
        SecretKind::GitLabToken => Text::GitLabTokenFound,
        SecretKind::NpmToken => Text::NpmTokenFound,
        SecretKind::HuggingFaceToken => Text::HuggingFaceTokenFound,
        SecretKind::SlackToken => Text::SlackTokenFound,
        SecretKind::GoogleApiKey => Text::GoogleApiKeyFound,
        SecretKind::Jwt => Text::JwtFound,
        SecretKind::Password => Text::PasswordFound,
    })
}
