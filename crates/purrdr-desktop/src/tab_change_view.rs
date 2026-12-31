use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Disableable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, Focusable as _, Subscription, Window};
use purrdr_desktop_core::{
    Action, ClosingTab, ClosingWorkspace, Desktop, Language, Renamed, RenamingTab, TabAct,
    TabChange, TabTrouble, Text, Typed, Viewer,
};

use crate::controls::ButtonLook as _;
use crate::dialogs::OpensDialogs as _;
use crate::parts::{Words, heading, note, warning};
use crate::system_panels::Question;
use crate::{app, layout};

pub struct TabChangeView {
    desktop: Entity<Desktop>,
    viewer: Viewer,
    shown: Option<TabChange>,
    renaming: Option<Renaming>,
}

struct Renaming {
    dialog: DialogId,
    _typed: Subscription,
}

struct RenameForm {
    desktop: Entity<Desktop>,
    name: Entity<InputState>,
}

impl TabChangeView {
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
        cx.defer_in(window, Self::changed);
        Self {
            desktop,
            viewer,
            shown: None,
            renaming: None,
        }
    }

    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let change = state
            .tab_change()
            .filter(|_| app::asks_in(&self.viewer, cx));
        let (change, words) = (change.cloned(), Words(state.language));
        let was = std::mem::replace(&mut self.shown, change.clone());
        if was == change {
            return;
        }
        let Some(change) = change else {
            return self.stop_renaming(window, cx);
        };
        match change {
            TabChange::Renaming(renaming) => {
                if self.renaming.is_none() {
                    self.rename(renaming, window, cx);
                }
            }
            TabChange::Asking(closing) => {
                self.stop_renaming(window, cx);
                ask_to_close(&closing, &words, window, cx);
            }
            TabChange::MayHaveClosed => {
                self.stop_renaming(window, cx);
                let title = words.get(Text::TabMayHaveClosed);
                tell(
                    title,
                    words.get(Text::TabMayHaveClosedTold),
                    &words,
                    window,
                    cx,
                );
            }
            TabChange::NotClosed(trouble) => {
                self.stop_renaming(window, cx);
                let title = words.get(Text::TabNotClosed);
                tell(title, &told(&trouble, &words, why), &words, window, cx);
            }
            TabChange::AskingAboutWorkspace(closing) => {
                self.stop_renaming(window, cx);
                ask_to_close_workspace(&closing, &words, window, cx);
            }
            TabChange::WorkspaceMayHaveClosed => {
                self.stop_renaming(window, cx);
                let title = words.get(Text::WorkspaceMayHaveClosed);
                let told = words.get(Text::WorkspaceMayHaveClosedTold);
                tell(title, told, &words, window, cx);
            }
            TabChange::WorkspaceNotClosed { name, trouble } => {
                self.stop_renaming(window, cx);
                let title = words.about(Text::WorkspaceNotClosed, &name);
                let told = told(&trouble, &words, why_workspace);
                tell(&title, &told, &words, window, cx);
            }
        }
    }

    fn rename(&mut self, renaming: RenamingTab, window: &mut Window, cx: &mut Context<Self>) {
        let name = cx.new(|cx| InputState::new(window, cx).default_value(renaming.name));
        name.update(cx, |name, cx| name.select_all(window, cx));
        let typed = cx.subscribe(&name, |_, name, event, cx| match event {
            InputEvent::Change => {
                let name = name.read(cx).value();
                act_later(TabAct::Write(Typed::new(name.as_str())), cx);
            }
            InputEvent::PressEnter { .. } => act_later(TabAct::Rename, cx),
            _ => {}
        });
        let desktop = self.desktop.clone();
        let form = cx.new(|cx| {
            cx.observe(&desktop, |_, _, cx| cx.notify()).detach();
            RenameForm {
                desktop,
                name: name.clone(),
            }
        });
        let dialog = window.show_dialog(cx, move |dialog, _, _| {
            dialog
                .w(layout::DIALOG_WIDTH)
                .centered()
                .close_button(false)
                .overlay_closable(false)
                .on_ok(|_, _, cx| {
                    act_later(TabAct::Rename, cx);
                    false
                })
                .on_cancel(|_, _, cx| {
                    act_later(TabAct::Dismiss, cx);
                    false
                })
                .child(form.clone())
        });
        let focus = name.read(cx).focus_handle(cx);
        focus.focus(window, cx);
        self.renaming = Some(Renaming {
            dialog,
            _typed: typed,
        });
    }

    fn stop_renaming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(renaming) = self.renaming.take() {
            window.close_dialog_by_id(renaming.dialog, cx);
        }
    }
}

impl Render for RenameForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let Some(TabChange::Renaming(renaming)) = state.tab_change() else {
            return v_flex();
        };
        let (title, label, told) = match &renaming.what {
            Renamed::TabIn(workspace) => (
                Text::RenameTab,
                Text::TabName,
                words
                    .get(Text::RenameTabTold)
                    .replace("{workspace}", workspace),
            ),
            Renamed::Workspace { tabs } => (
                Text::RenameWorkspace,
                Text::WorkspaceName,
                words
                    .get(match tabs {
                        1 => Text::RenameWorkspaceOfOneTab,
                        _ => Text::RenameWorkspaceTold,
                    })
                    .replace("{count}", &tabs.to_string()),
            ),
        };
        let trouble = renaming.trouble.as_ref().map(|trouble| {
            words.get(match (trouble, &renaming.what) {
                (TabTrouble::Unsure, Renamed::TabIn(_)) => Text::TabMayBeRenamed,
                (TabTrouble::Unsure, Renamed::Workspace { .. }) => Text::WorkspaceMayBeRenamed,
                (trouble, Renamed::TabIn(_)) => why(trouble),
                (trouble, Renamed::Workspace { .. }) => why_workspace(trouble),
            })
        });
        v_flex()
            .w_full()
            .gap(layout::WIDE_GAP)
            .text_size(layout::BODY_TEXT)
            .child(heading(words.get(title), layout::BODY_TEXT))
            .child(note(&told, cx))
            .child(
                Input::new(&self.name)
                    .id("tab-name")
                    .aria_label(words.get(label))
                    .disabled(renaming.is_under_way),
            )
            .children(trouble.map(|trouble| warning(trouble, cx)))
            .child(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap(layout::GAP)
                    .child(
                        Button::new("cancel-tab-name")
                            .plain(cx)
                            .label(words.get(Text::Cancel))
                            .disabled(renaming.is_under_way)
                            .on_click(|_, _, cx| act_later(TabAct::Dismiss, cx)),
                    )
                    .child(
                        Button::new("rename-tab")
                            .main(cx)
                            .label(words.get(Text::Rename))
                            .disabled(!renaming.can_rename())
                            .on_click(|_, _, cx| act_later(TabAct::Rename, cx)),
                    ),
            )
    }
}

fn act_later(act: TabAct, cx: &mut App) {
    app::apply_later(Action::OnTab(act), cx);
}

fn tell(title: &str, told: &str, words: &Words, window: &mut Window, cx: &mut App) {
    let question = Question::new(title, told, words.get(Text::Ok));
    question.ask_either(window, cx, |_, _, cx| act_later(TabAct::Dismiss, cx));
}

fn ask_to_close(closing: &ClosingTab, words: &Words, window: &mut Window, cx: &mut App) {
    let question = closing.question;
    let yes = words.get(if closing.closes_workspace {
        Text::CloseTabAndWorkspace
    } else {
        Text::CloseTab
    });
    Question::new(
        words.about(Text::CloseThisTab, &closing.name),
        what_stops(closing, words),
        yes,
    )
    .or(words.get(Text::Cancel))
    .destructive()
    .ask_either(window, cx, move |closes, _, cx| {
        act_later(TabAct::Answer { question, closes }, cx);
    });
}

fn ask_to_close_workspace(
    closing: &ClosingWorkspace,
    words: &Words,
    window: &mut Window,
    cx: &mut App,
) {
    let question = closing.question;
    let told = words.get(match (closing.has_changed, closing.working.is_empty()) {
        (true, _) => Text::ChangedWorkspaceStops,
        (false, true) => Text::QuietWorkspaceStops,
        (false, false) => Text::WorkspaceStops,
    });
    let told = told.replace("{tabs}", &tabs(closing.tabs, words));
    let told = told.replace("{panes}", &panes(closing.panes, words));
    let working = closing.working.iter();
    let working = working.map(|agent| (agent.chat.clone(), agent.agent.clone()));
    Question::new(
        words.about(Text::CloseThisWorkspace, &closing.name),
        told,
        words.get(Text::CloseWorkspace),
    )
    .listing(words.get(Text::AgentsAtWork), working.collect())
    .or(words.get(Text::Cancel))
    .destructive()
    .ask_either(window, cx, move |closes, _, cx| {
        act_later(TabAct::Answer { question, closes }, cx);
    });
}

fn counted(count: usize, one: Text, many: Text, words: &Words) -> String {
    match count {
        1 => words.get(one).to_owned(),
        count => words.get(many).replace("{count}", &count.to_string()),
    }
}

fn tabs(count: usize, words: &Words) -> String {
    counted(count, Text::OneTab, Text::ManyTabs, words)
}

fn panes(count: usize, words: &Words) -> String {
    counted(count, Text::OnePane, Text::ManyPanes, words)
}

fn what_stops(closing: &ClosingTab, words: &Words) -> String {
    let agents = |agents: &[String], one, many| match agents {
        [] => None,
        [agent] => Some(words.get(one).replace("{agent}", agent)),
        agents => Some(
            words
                .get(many)
                .replace("{count}", &agents.len().to_string()),
        ),
    };
    let working = agents(
        &closing.working,
        Text::AgentIsWorking,
        Text::AgentsAreWorking,
    );
    let waiting = agents(
        &closing.waiting,
        Text::AgentIsWaiting,
        Text::AgentsAreWaiting,
    );
    let is_quiet = working.is_none() && waiting.is_none();
    let nobody = is_quiet.then(|| words.get(Text::NoAgentIsWorking).to_owned());
    let panes = panes(closing.panes, words);
    let about = |text| {
        let told = words.get(text).replace("{panes}", &panes);
        told.replace("{workspace}", &closing.workspace)
    };
    let only_the_last = closing.closes_workspace && is_quiet && closing.panes == 1;
    let tab = about(if only_the_last {
        Text::TabIsTheLast
    } else {
        Text::TabStops
    });
    let also_the_last = closing.closes_workspace && !only_the_last;
    let also = also_the_last.then(|| about(Text::TabIsAlsoTheLast));
    let history = words.get(Text::HistoryStays).to_owned();
    let told = [working, waiting, nobody, Some(tab), also, Some(history)];
    let told: Vec<_> = told.into_iter().flatten().collect();
    told.join(match words.0 {
        Language::English => " ",
        Language::TraditionalChinese => "",
    })
}

fn told(trouble: &TabTrouble, words: &Words, why: fn(&TabTrouble) -> Text) -> String {
    match trouble {
        TabTrouble::WorktreesOpen(open) if !open.names().is_empty() => {
            let names = open.names().join(match words.0 {
                Language::English => ", ",
                Language::TraditionalChinese => "、",
            });
            let told = words.get(Text::TheseWorktreesOpen);
            told.replace("{names}", &names)
        }
        trouble => words.get(why(trouble)).to_owned(),
    }
}

fn why_workspace(trouble: &TabTrouble) -> Text {
    match trouble {
        TabTrouble::Gone => Text::WorkspaceGone,
        trouble => why(trouble),
    }
}

fn why(trouble: &TabTrouble) -> Text {
    match trouble {
        TabTrouble::Offline => Text::TabOffline,
        TabTrouble::ReadOnly => Text::TabReadOnly,
        TabTrouble::HostTooOld => Text::TabHostTooOld,
        TabTrouble::HostBusy => Text::HostBusyHelp,
        TabTrouble::Herdr => Text::TabHerdr,
        TabTrouble::Gone => Text::TabGone,
        TabTrouble::InvalidName => Text::TabNameNotAllowed,
        TabTrouble::WorktreesOpen(_) => Text::WorktreesOpen,
        TabTrouble::Unsure | TabTrouble::Unknown => Text::TabUnknown,
    }
}
