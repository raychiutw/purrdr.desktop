use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Div, Entity, Focusable as _, Role, Subscription, Window, div};
use purrdr_desktop_core::{
    Action, Desktop, NewWorktree, Text, Typed, WorktreeAct, WorktreeStage, WorktreeTrouble,
};

use crate::controls::ButtonLook as _;
use crate::dialogs::OpensDialogs as _;
use crate::parts::{Words, heading, labelled, note, small_note};
use crate::system_panels::Question;
use crate::{app, layout};

pub struct WorktreeView {
    desktop: Entity<Desktop>,
    naming: Option<Naming>,
    is_told: bool,
}

struct Naming {
    dialog: DialogId,
    _typed: Subscription,
}

struct WorktreeForm {
    desktop: Entity<Desktop>,
    branch: Entity<InputState>,
}

impl WorktreeView {
    pub fn new(desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_in(&desktop, window, |this, _, window, cx| {
            this.changed(window, cx);
        })
        .detach();
        Self {
            desktop,
            naming: None,
            is_told: false,
        }
    }

    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let stage = state.new_worktree().map(|shown| shown.stage.clone());
        let may_exist = stage == Some(WorktreeStage::MayExist);
        if stage.is_none() || may_exist {
            if let Some(naming) = self.naming.take() {
                window.close_dialog_by_id(naming.dialog, cx);
            }
        } else if self.naming.is_none() {
            self.name(window, cx);
        }
        if may_exist && !std::mem::replace(&mut self.is_told, may_exist) {
            Question::new(
                words.get(Text::WorktreeMayExist),
                words.get(Text::WorktreeMayExistTold),
                words.get(Text::Ok),
            )
            .ask_either(window, cx, |_, _, cx| act_later(WorktreeAct::Dismiss, cx));
        }
        self.is_told = may_exist;
    }

    fn name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let branch = cx.new(|cx| InputState::new(window, cx));
        let typed = cx.subscribe(&branch, |_, branch, event, cx| match event {
            InputEvent::Change => {
                let branch = branch.read(cx).value();
                act_later(WorktreeAct::Write(Typed::new(branch.as_str())), cx);
            }
            InputEvent::PressEnter { .. } => act_later(WorktreeAct::Create, cx),
            _ => {}
        });
        let desktop = self.desktop.clone();
        let form = cx.new(|cx| {
            cx.observe(&desktop, |_, _, cx| cx.notify()).detach();
            WorktreeForm {
                desktop,
                branch: branch.clone(),
            }
        });
        let shown = self.desktop.clone();
        let dialog = window.show_dialog(cx, move |dialog, _, _| {
            let shown = shown.clone();
            dialog
                .w(layout::DIALOG_WIDTH)
                .centered()
                .close_button(false)
                .overlay_closable(false)
                .on_ok(move |_, _, cx| {
                    let state = shown.read(cx).state();
                    let can_create = state.new_worktree().is_some_and(NewWorktree::can_edit);
                    let act = match can_create {
                        true => WorktreeAct::Create,
                        false => WorktreeAct::Dismiss,
                    };
                    act_later(act, cx);
                    false
                })
                .on_cancel(|_, _, cx| {
                    act_later(WorktreeAct::Dismiss, cx);
                    false
                })
                .child(form.clone())
        });
        let focus = branch.read(cx).focus_handle(cx);
        focus.focus(window, cx);
        self.naming = Some(Naming {
            dialog,
            _typed: typed,
        });
    }
}

impl Render for WorktreeForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let Some(shown) = state.new_worktree() else {
            return v_flex();
        };
        let trouble = match &shown.stage {
            WorktreeStage::NotCreated(trouble) => Some(trouble),
            _ => None,
        };
        let is_not_git = trouble == Some(&WorktreeTrouble::NotGitProject);
        let label = words.get(Text::NewBranchName);
        v_flex()
            .w_full()
            .gap(layout::WIDE_GAP)
            .text_size(layout::BODY_TEXT)
            .child(heading(words.get(Text::NewWorktree), layout::BODY_TEXT))
            .child(note(
                &words.about(Text::NewWorktreeTold, &shown.workspace),
                cx,
            ))
            .child(
                v_flex()
                    .w_full()
                    .gap(layout::GAP)
                    .child(heading(label, layout::BODY_TEXT))
                    .child(
                        Input::new(&self.branch)
                            .id("branch-name")
                            .aria_label(label)
                            .font_family(cx.theme().mono_font_family.clone())
                            .disabled(!shown.can_edit()),
                    )
                    .children(
                        (!is_not_git).then(|| small_note(words.get(Text::BranchMayExist), cx)),
                    ),
            )
            .children(trouble.map(|trouble| not_created(trouble, shown, &words, cx)))
            .child(match is_not_git {
                true => h_flex().w_full().justify_end().child(
                    Button::new("dismiss-worktree")
                        .main(cx)
                        .label(words.get(Text::Ok))
                        .on_click(|_, _, cx| act_later(WorktreeAct::Dismiss, cx)),
                ),
                false => buttons(shown, &words, cx),
            })
    }
}

fn buttons(shown: &NewWorktree, words: &Words, cx: &App) -> Div {
    let is_under_way = shown.stage == WorktreeStage::UnderWay;
    h_flex()
        .w_full()
        .justify_end()
        .gap(layout::GAP)
        .child(
            Button::new("cancel-worktree")
                .plain(cx)
                .label(words.get(Text::Cancel))
                .disabled(is_under_way)
                .on_click(|_, _, cx| act_later(WorktreeAct::Dismiss, cx)),
        )
        .child(
            Button::new("create-worktree")
                .main(cx)
                .label(words.get(match is_under_way {
                    true => Text::CreatingWorktree,
                    false => Text::CreateWorktree,
                }))
                .disabled(!shown.can_create())
                .on_click(|_, _, cx| act_later(WorktreeAct::Create, cx)),
        )
}

fn not_created(trouble: &WorktreeTrouble, shown: &NewWorktree, words: &Words, cx: &App) -> Div {
    let said = match trouble {
        WorktreeTrouble::Refused(said) => said.clone(),
        _ => None,
    };
    let why = match trouble {
        WorktreeTrouble::Refused(Some(_)) => Text::HostGaveReason,
        WorktreeTrouble::Refused(None) => Text::GitRefusedWorktree,
        WorktreeTrouble::NotGitProject => Text::WorktreeNeedsGit,
        WorktreeTrouble::InvalidBranch => Text::BranchNotAllowed,
        WorktreeTrouble::WorkspaceGone => Text::WorktreeWorkspaceGone,
        WorktreeTrouble::Offline => Text::TabOffline,
        WorktreeTrouble::ReadOnly => Text::TabReadOnly,
        WorktreeTrouble::HostTooOld => Text::TabHostTooOld,
        WorktreeTrouble::HostBusy => Text::HostBusyHelp,
        WorktreeTrouble::Herdr => Text::TabHerdr,
        WorktreeTrouble::GitNotInstalled => Text::GitNotOnHost,
        WorktreeTrouble::Unknown => Text::TabUnknown,
    };
    let danger = cx.theme().danger;
    let icon = Icon::new(IconName::TriangleAlert).small().flex_none();
    h_flex()
        .w_full()
        .items_start()
        .gap(layout::GAP)
        .child(icon.text_color(danger))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(layout::TIGHT_GAP)
                .child(div().text_color(danger).child(heading(
                    words.get(Text::WorktreeNotCreated),
                    layout::BODY_TEXT,
                )))
                .child(note(&words.about(why, &shown.workspace), cx))
                .children(said.map(|said| {
                    labelled("host-reason", Role::Label, said.clone().into())
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_size(layout::SMALL_TEXT)
                        .child(said)
                })),
        )
}

fn act_later(act: WorktreeAct, cx: &mut App) {
    app::apply_later(Action::OnWorktree(act), cx);
}
