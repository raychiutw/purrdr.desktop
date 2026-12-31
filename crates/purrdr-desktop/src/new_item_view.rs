use std::sync::Arc;

use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::Button;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex,
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClipboardItem, Context, Div, Entity, Focusable as _, KeyContext, Role,
    SharedString, Subscription, Window, div,
};
use purrdr_desktop_core::{
    Action, Blocked, ChatOpening, Desktop, FolderAct, HostPart, ItemBarrier, NewFolder,
    NewFolderAct, NewFolderTrouble, NewInSource, NewItem, NewItemAct, NewItemStage, NotCreated,
    PermissionMode, Setting, SourceModel, Text, Token, ToolStanding, Typed, WorkPlace,
};

use crate::add_host::page;
use crate::controls::{ButtonLook as _, CheckBox};
use crate::dialogs::OpensDialogs as _;
use crate::folder_view::{self, FolderView, Picks};
use crate::keys::{NextField, PreviousField};
use crate::new_chat_view::{Offer, Picker, choice_card, choice_row, effort_name, mode_told};
use crate::new_chat_view::{setting, why};
use crate::new_items_menu;
use crate::parts::{Words, card, heading, labelled, note, small_note, small_trouble};
use crate::system::habits;
use crate::system_panels::Question;
use crate::{app, layout, theme};

const LEAST_LINES: usize = 3;
const MOST_LINES: usize = 8;

pub struct NewItemView {
    desktop: Entity<Desktop>,
    name: Entity<InputState>,
    message: Entity<TextareaState>,
    kept_name: Arc<str>,
    kept_message: Arc<str>,
    hint: &'static str,
    item: Option<NewItem>,
    folders: Entity<FolderView>,
    folder_dialog: Option<DialogId>,
    naming: Option<Naming>,
}

struct Naming {
    dialog: DialogId,
    _typed: Subscription,
}

struct FolderNameForm {
    desktop: Entity<Desktop>,
    name: Entity<InputState>,
}

impl NewItemView {
    pub fn new(desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe(&name, |_, _, event, cx| {
            if let InputEvent::PressEnter { .. } = event {
                tell(NewItemAct::Start, cx);
            }
        })
        .detach();
        let message =
            cx.new(|cx| TextareaState::new(window, cx).auto_grow(LEAST_LINES, MOST_LINES));
        cx.subscribe(&message, |_, _, event, cx| {
            if let InputEvent::PressEnter {
                secondary: true, ..
            } = event
            {
                tell(NewItemAct::Start, cx);
            }
        })
        .detach();
        cx.observe(&name, Self::name_typed).detach();
        cx.observe(&message, Self::message_typed).detach();
        cx.observe_in(&desktop, window, Self::changed).detach();
        let folders = cx.new(|cx| FolderView::new(Picks::AProject, desktop.clone(), cx));
        let mut this = Self {
            desktop: desktop.clone(),
            name,
            message,
            kept_name: Arc::default(),
            kept_message: Arc::default(),
            hint: "",
            item: None,
            folders,
            folder_dialog: None,
            naming: None,
        };
        this.changed(desktop, window, cx);
        this
    }

    fn name_typed(&mut self, input: Entity<InputState>, cx: &mut Context<Self>) {
        let typed = input.read(cx).value();
        if self.item.is_some() && *typed != *self.kept_name {
            self.kept_name = typed.as_ref().into();
            let name = NewItemAct::Name(Typed::new(typed.to_string()));
            app::apply(name.into(), cx);
        }
    }

    fn message_typed(&mut self, input: Entity<TextareaState>, cx: &mut Context<Self>) {
        let typed = input.read(cx).value();
        if self.item.is_some() && *typed != *self.kept_message {
            self.kept_message = typed.as_ref().into();
            let written = NewItemAct::Write(Typed::new(typed.to_string()));
            app::apply(written.into(), cx);
        }
    }

    fn changed(&mut self, desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) {
        let state = desktop.read(cx).state();
        let hint = Words(state.language).get(Text::FirstMessageHint);
        let new = state.new_in_source();
        let item = new.map(|new| new.item.clone());
        let name = new.map(|new| new.name.clone()).unwrap_or_default();
        let message = new.map(|new| new.message.clone()).unwrap_or_default();
        if std::mem::replace(&mut self.hint, hint) != hint {
            self.message
                .update(cx, |input, cx| input.set_placeholder(hint, window, cx));
        }
        if name != self.kept_name {
            self.kept_name = name.clone();
            self.name.update(cx, |input, cx| {
                input.set_value(SharedString::from(name), window, cx);
            });
        }
        if message != self.kept_message {
            self.kept_message = message.clone();
            self.message.update(cx, |input, cx| {
                input.set_value(SharedString::from(message), window, cx);
            });
        }
        let was = std::mem::replace(&mut self.item, item);
        if was != self.item {
            match self.item {
                Some(NewItem::InProject(_) | NewItem::PlainChat(_)) => {
                    self.message.update(cx, |input, cx| input.focus(window, cx));
                }
                Some(_) => self.name.update(cx, |input, cx| input.focus(window, cx)),
                None => {}
            }
        }
        self.folders_changed(&desktop, window, cx);
        self.new_folder_changed(&desktop, window, cx);
        cx.notify();
    }

    fn folders_changed(
        &mut self,
        desktop: &Entity<Desktop>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let new = desktop.read(cx).state().new_in_source();
        let picks = new.is_some_and(|new| new.folders.is_some());
        match (picks, self.folder_dialog.take()) {
            (true, None) => {
                let folders = self.folders.clone();
                let dialog = window.show_dialog(cx, move |dialog, _, _| {
                    dialog
                        .w(layout::ASK_WIDTH)
                        .centered()
                        .close_button(false)
                        .overlay_closable(false)
                        .on_ok(|_, _, cx| {
                            Picks::AProject.tell(FolderAct::Use, cx);
                            false
                        })
                        .on_cancel(|_, _, cx| {
                            Picks::AProject.tell(FolderAct::Cancel, cx);
                            false
                        })
                        .child(folders.clone())
                });
                self.folder_dialog = Some(dialog);
                self.folders
                    .update(cx, |folders, cx| folders.focus(window, cx));
            }
            (false, Some(dialog)) => window.close_dialog_by_id(dialog, cx),
            (_, dialog) => self.folder_dialog = dialog,
        }
    }

    fn new_folder_changed(
        &mut self,
        desktop: &Entity<Desktop>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let new = desktop.read(cx).state().new_in_source();
        let is_naming = new.is_some_and(|new| new.new_folder.is_some());
        match (is_naming, self.naming.take()) {
            (true, None) => self.naming = Some(self.name_folder(window, cx)),
            (false, Some(naming)) => {
                window.close_dialog_by_id(naming.dialog, cx);
                if self.folder_dialog.is_some() {
                    self.folders
                        .update(cx, |folders, cx| folders.focus(window, cx));
                }
            }
            (_, naming) => self.naming = naming,
        }
    }

    fn name_folder(&self, window: &mut Window, cx: &mut Context<Self>) -> Naming {
        let name = cx.new(|cx| InputState::new(window, cx));
        let typed = cx.subscribe(&name, |_, name, event, cx| match event {
            InputEvent::Change => {
                let name = Typed::new(name.read(cx).value().to_string());
                on_new_folder(NewFolderAct::Name(name), cx);
            }
            InputEvent::PressEnter { .. } => on_new_folder(NewFolderAct::Create, cx),
            _ => {}
        });
        let desktop = self.desktop.clone();
        let form = cx.new(|cx| {
            cx.observe(&desktop, |_, _, cx| cx.notify()).detach();
            FolderNameForm {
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
                    on_new_folder(NewFolderAct::Create, cx);
                    false
                })
                .on_cancel(|_, _, cx| {
                    on_new_folder(NewFolderAct::Cancel, cx);
                    false
                })
                .child(form.clone())
        });
        name.read(cx).focus_handle(cx).focus(window, cx);
        Naming {
            dialog,
            _typed: typed,
        }
    }

    fn name_row(&self, new: &NewInSource, name: &'static str, cx: &App) -> Div {
        h_flex()
            .w_full()
            .min_h(layout::CHOICE_ROW_HEIGHT)
            .py(layout::TIGHT_GAP)
            .justify_between()
            .gap(layout::WIDE_GAP)
            .border_t_1()
            .border_color(cx.theme().border)
            .child(name)
            .child(
                div().w(layout::NEW_NAME_WIDTH).child(
                    Input::new(&self.name)
                        .id("new-item-name")
                        .aria_label(name)
                        .disabled(!new.can_edit()),
                ),
            )
    }

    fn first_card(&self, new: &NewInSource, words: &Words, cx: &App) -> Div {
        let shown = choice_card(cx).child(choice_row(hosts(new, words), true, cx));
        if hides_the_rest(new) {
            return shown;
        }
        match new.item {
            NewItem::Chat => shown,
            NewItem::PlainChat(_) => {
                let rows = [agents(new, words), openings(new, words)];
                shown.children(rows.map(|row| choice_row(row, false, cx)))
            }
            NewItem::InProject(_) => {
                let rows = [
                    projects(new, words, cx),
                    places(new, words),
                    agents(new, words),
                    openings(new, words),
                ];
                shown.children(rows.map(|row| choice_row(row, false, cx)))
            }
            NewItem::Bot(_) => shown
                .child(self.name_row(new, words.get(Text::BotName), cx))
                .child(choice_row(projects(new, words, cx), false, cx)),
            NewItem::BotGroup(_) => shown.child(self.name_row(new, words.get(Text::Name), cx)),
        }
    }

    fn first_message(&self, new: &NewInSource, words: &Words, cx: &App) -> Div {
        let label = words.get(match new.needs_first_message {
            true => Text::FirstMessageNeeded,
            false => Text::FirstMessage,
        });
        v_flex()
            .w_full()
            .gap(layout::GAP)
            .child(heading(label, layout::BODY_TEXT))
            .child(
                Textarea::new(&self.message)
                    .aria_label(label)
                    .disabled(!new.can_edit())
                    .bg(cx.theme().background)
                    .rounded(habits(cx).card_radius),
            )
    }
}

fn hides_the_rest(new: &NewInSource) -> bool {
    let barrier = new.barrier;
    barrier.is_some_and(|barrier| {
        !matches!(
            barrier,
            ItemBarrier::NoAgents | ItemBarrier::Offline | ItemBarrier::Unreadable
        )
    })
}

fn title(item: &NewItem) -> Text {
    match item {
        NewItem::Chat | NewItem::PlainChat(_) => Text::NewChat,
        NewItem::InProject(_) => Text::NewInProject,
        NewItem::Bot(_) => Text::NewBot,
        NewItem::BotGroup(_) => Text::NewBotGroup,
    }
}

fn nothing(new: &NewInSource, words: &Words) -> String {
    let text = match new.is_loading {
        true => Text::Loading,
        false => Text::NoneToChoose,
    };
    words.get(text).to_owned()
}

fn hosts(new: &NewInSource, words: &Words) -> Picker {
    let hosts = new.hosts.iter().map(|host| {
        let act = NewItemAct::ChooseHost(host.id.clone());
        Offer {
            detail: host
                .blocked
                .map(|blocked| words.get(why(blocked)).to_owned()),
            is_away: matches!(host.blocked, Some(Blocked::Offline | Blocked::ChatClosed)),
            ..Offer::new(&host.name, host.id == new.host, act)
        }
    });
    let can_choose = matches!(
        new.stage,
        NewItemStage::Filling | NewItemStage::NotCreated(_) | NewItemStage::AgentNotStarted { .. }
    );
    Picker {
        id: "new-item-host",
        name: words.get(Text::Host),
        told: None,
        shown: new.host_name().to_owned(),
        can_choose,
        groups: vec![hosts.collect()],
        last_group: None,
    }
}

fn projects(new: &NewInSource, words: &Words, cx: &App) -> Picker {
    let is_bot = matches!(new.item, NewItem::Bot(_));
    let none = words.get(Text::NoProjectChosen);
    let no_project = is_bot.then(|| {
        let act = NewItemAct::ChooseProject(None);
        let is_chosen = new.project.is_none() && !new.must_choose_again;
        Offer::new(none, is_chosen, act)
    });
    let projects = new.projects.iter().map(|project| {
        let is_chosen = new.project.as_ref() == Some(&project.id);
        let act = NewItemAct::ChooseProject(Some(project.id.clone()));
        Offer {
            detail: Some(project.folder.clone()),
            ..Offer::new(&project.name, is_chosen, act)
        }
    });
    let add = words.asking(Text::AddAnotherFolder, cx);
    let add = Offer::new(&add, false, NewItemAct::AddProject);
    let shown = new.chosen_project().map(|project| project.name.clone());
    let told = match is_bot {
        true if new.projects_unread => Some(words.get(Text::CannotReadProjects)),
        true => Some(words.get(Text::ProjectOfBotTold)),
        false => None,
    };
    Picker {
        id: "new-item-project",
        name: words.get(match is_bot {
            true => Text::ProjectOptional,
            false => Text::ProjectOfTool,
        }),
        told,
        shown: shown.unwrap_or_else(|| match is_bot {
            _ if new.must_choose_again || new.project.is_some() => {
                words.get(Text::ChooseAProject).to_owned()
            }
            true => none.to_owned(),
            false => nothing(new, words),
        }),
        can_choose: new.can_edit(),
        groups: vec![
            no_project.into_iter().collect(),
            projects.collect(),
            vec![add],
        ],
        last_group: None,
    }
}

fn places(new: &NewInSource, words: &Words) -> Picker {
    let project = new.chosen_project();
    let is_new = new.place == Some(WorkPlace::New);
    let name = words.get(Text::NewWorktreeOfProject);
    let can_add = project.is_some_and(|project| project.can_add_workspace);
    let add = can_add.then(|| Offer::new(name, is_new, NewItemAct::ChoosePlace(WorkPlace::New)));
    let existing = project.into_iter().flat_map(|project| &project.workspaces);
    let existing = existing.map(|workspace| {
        let place = WorkPlace::Existing(workspace.id.clone());
        let is_chosen = new.place.as_ref() == Some(&place);
        Offer {
            detail: Some(workspace.folder.clone()),
            ..Offer::new(&workspace.name, is_chosen, NewItemAct::ChoosePlace(place))
        }
    });
    let existing: Vec<_> = existing.collect();
    let has_any = can_choose_place(new);
    let chooses_again = new.must_choose_again && has_any;
    let shown = match (is_new, new.chosen_workspace()) {
        (true, _) => name.to_owned(),
        (false, Some(workspace)) => workspace.name.clone(),
        (false, None) if chooses_again => words.get(Text::ChooseAWorktree).to_owned(),
        (false, None) => nothing(new, words),
    };
    Picker {
        id: "new-item-worktree",
        name: words.get(Text::WorktreeOfProject),
        told: is_new.then(|| words.get(Text::NewWorktreeIsACopy)),
        shown,
        can_choose: new.can_edit() && has_any,
        last_group: (!existing.is_empty()).then(|| words.get(Text::ExistingWorktrees)),
        groups: vec![add.into_iter().collect(), existing],
    }
}

fn agents(new: &NewInSource, words: &Words) -> Picker {
    let agents = new.agents.iter().map(|agent| {
        let is_chosen = new.agent.as_ref() == Some(&agent.kind);
        let act = NewItemAct::ChooseAgent(agent.kind.clone());
        Offer::new(&agent.name, is_chosen, act)
    });
    Picker {
        id: "new-item-agent",
        name: "Agent",
        told: None,
        shown: match new.agent_name() {
            Some(name) => name.to_owned(),
            None if !new.agents.is_empty() => words.get(Text::ChooseAnAgent).to_owned(),
            None => nothing(new, words),
        },
        can_choose: new.can_edit() && !new.agents.is_empty(),
        groups: vec![agents.collect()],
        last_group: None,
    }
}

fn opening_told(opening: ChatOpening) -> Option<(Text, Text)> {
    Some(match opening {
        ChatOpening::Chat => (Text::OpensInChatView, Text::OpensInChatViewTold),
        ChatOpening::Terminal => (Text::OpensInCommandLine, Text::OpensInCommandLineTold),
        _ => return None,
    })
}

fn openings(new: &NewInSource, words: &Words) -> Picker {
    let openings = new.openings.iter().filter_map(|opening| {
        let (name, told) = opening_told(*opening)?;
        let act = NewItemAct::ChooseOpening(*opening);
        Some(Offer {
            detail: Some(words.get(told).to_owned()),
            ..Offer::new(words.get(name), new.opening == Some(*opening), act)
        })
    });
    let shown = new.opening.and_then(opening_told);
    Picker {
        id: "new-item-opening",
        name: words.get(Text::OpenIn),
        told: None,
        shown: shown.map_or_else(
            || nothing(new, words),
            |(name, _)| words.get(name).to_owned(),
        ),
        can_choose: new.can_edit() && !new.openings.is_empty(),
        groups: vec![openings.collect()],
        last_group: None,
    }
}

fn launch(new: &NewInSource, words: &Words, cx: &App) -> Option<Div> {
    if hides_the_rest(new) {
        return None;
    }
    let is_bot = matches!(new.item, NewItem::Bot(_));
    let agent = is_bot.then(|| agents(new, words));
    let can_choose = new.can_edit();
    let shown = new.launch.as_ref();
    let is_known = shown.is_some_and(|launch| launch.models != Setting::Loading);
    let models = shown.and_then(|launch| {
        let name = ("new-item-model", words.get(Text::Model));
        let told = |model: &SourceModel| Some((model.name.clone(), None));
        setting(
            &launch.models,
            name,
            can_choose,
            words,
            told,
            NewItemAct::ChooseModel,
        )
    });
    let efforts = shown.filter(|_| is_known).and_then(|launch| {
        let name = ("new-item-effort", words.get(Text::ReasoningEffort));
        let told = |effort: &String| Some((effort_name(effort, effort, words), None));
        setting(
            &launch.efforts,
            name,
            can_choose,
            words,
            told,
            NewItemAct::ChooseEffort,
        )
    });
    let modes = shown.filter(|_| is_known).and_then(|launch| {
        let name = ("new-item-mode", words.get(Text::PermissionMode));
        let told = |mode: &PermissionMode| {
            let (name, told) = mode_told(*mode)?;
            Some((words.get(name).to_owned(), Some(words.get(told).to_owned())))
        };
        if matches!(launch.modes, Setting::Unreadable { .. }) {
            return Some(Picker {
                id: name.0,
                name: name.1,
                told: Some(words.get(Text::ToolDecidesPermissions)),
                shown: words.get(Text::HostChooses).to_owned(),
                can_choose: false,
                groups: Vec::new(),
                last_group: None,
            });
        }
        let picker = setting(
            &launch.modes,
            name,
            can_choose,
            words,
            told,
            NewItemAct::ChooseMode,
        );
        let has_usual = matches!(&launch.modes, Setting::Known { choices, .. }
            if choices.contains(&PermissionMode::Manual));
        picker.map(|mut picker| {
            if has_usual {
                picker.groups.remove(0);
            }
            picker
        })
    });
    let rows = [agent, models, efforts, modes].into_iter().flatten();
    let rows: Vec<_> = rows.collect();
    if rows.is_empty() {
        return None;
    }
    let rows = rows.into_iter().enumerate();
    Some(choice_card(cx).children(rows.map(|(place, picker)| choice_row(picker, place == 0, cx))))
}

fn members(new: &NewInSource, words: &Words, cx: &App) -> Option<Div> {
    if !matches!(new.item, NewItem::BotGroup(_)) || hides_the_rest(new) {
        return None;
    }
    let count = new.members();
    let rows = new.bots.iter().enumerate().map(|(place, bot)| {
        let id = bot.id.clone();
        let can_turn = new.can_edit() && (bot.is_chosen || new.may_have_more_members());
        let row = CheckBox::new(
            ("new-item-member", place),
            bot.name.clone(),
            bot.is_chosen,
            move |is_in, _, cx| tell(NewItemAct::ChooseMember(id.clone(), is_in), cx),
        )
        .icon(MoreIcons::CircleUserRound)
        .disabled(!can_turn);
        let told = [&bot.project, &bot.agent].into_iter().flatten();
        let told = told.map(String::as_str).collect::<Vec<_>>().join(" · ");
        let row = match told.is_empty() {
            true => row,
            false => row.told(small_note(&told, cx)),
        };
        div()
            .w_full()
            .py(layout::GAP)
            .when(place > 0, |row| {
                row.border_t_1().border_color(cx.theme().border)
            })
            .child(row)
    });
    let list = match new.is_loading && new.bots.is_empty() {
        true => card(cx).child(h_flex().justify_center().child(Spinner::new().small())),
        false => choice_card(cx).children(rows),
    };
    Some(
        v_flex()
            .w_full()
            .gap(layout::GAP)
            .child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .child(heading(words.get(Text::Members), layout::BODY_TEXT))
                    .child(note(&words.counted(Text::MembersSelected, count), cx)),
            )
            .child(
                labelled(
                    "new-item-members",
                    Role::Group,
                    words.get(Text::Members).into(),
                )
                .w_full()
                .child(list),
            )
            .when(count == 0 && !new.is_loading, |shown| {
                shown.child(small_note(words.get(Text::NoMembersYet), cx))
            })
            .child(small_note(words.get(Text::ChooseMembers), cx)),
    )
}

enum Mark {
    Info,
    Locked,
    Caution,
    Failed,
    Working,
}

struct Notice {
    mark: Mark,
    title: String,
    told: String,
    next: Vec<Button>,
}

impl Notice {
    fn shown(self, cx: &App) -> AnyElement {
        let quiet = cx.theme().muted_foreground;
        let danger = cx.theme().danger;
        let icon = |icon: Icon, color| {
            let icon = icon.small().flex_none().mt(layout::TIGHT_GAP);
            icon.text_color(color).into_any_element()
        };
        let is_failure = matches!(self.mark, Mark::Failed);
        let mark = match self.mark {
            Mark::Info => icon(Icon::new(IconName::Info), quiet),
            Mark::Locked => icon(Icon::new(MoreIcons::Lock), quiet),
            Mark::Caution => {
                let caution = theme::color(Token::StatusNeedsYou, cx);
                icon(Icon::new(IconName::TriangleAlert), caution)
            }
            Mark::Failed => icon(Icon::new(IconName::TriangleAlert), danger),
            Mark::Working => Spinner::new().small().into_any_element(),
        };
        let label = format!("{} {}", self.title, self.told);
        let shown = card(cx).child(
            h_flex()
                .w_full()
                .gap(layout::WIDE_GAP)
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .items_start()
                        .gap(layout::GAP)
                        .child(mark)
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(layout::TIGHT_GAP)
                                .child(
                                    div()
                                        .when(is_failure, |title| title.text_color(danger))
                                        .child(heading(&self.title, layout::BODY_TEXT)),
                                )
                                .child(note(&self.told, cx)),
                        ),
                )
                .child(h_flex().flex_none().gap(layout::GAP).children(self.next)),
        );
        labelled("new-item-status", Role::Status, label.into())
            .w_full()
            .child(shown)
            .into_any_element()
    }
}

fn agent_told(new: &NewInSource) -> &str {
    let tried = new.tried_agent.as_deref();
    tried.or(new.agent_name()).unwrap_or("Agent")
}

fn filled(text: Text, new: &NewInSource, words: &Words) -> String {
    let told = words.get(text).replace("{host}", new.host_name());
    let told = told.replace("{agent}", agent_told(new));
    told.replace("{name}", &new.tool)
}

fn try_again(words: &Words, cx: &App) -> Button {
    Button::new("look-at-item-again")
        .plain(cx)
        .label(words.get(Text::TryAgain))
        .on_click(|_, _, cx| tell(NewItemAct::LookAgain, cx))
}

fn host_page(label: String, part: HostPart, new: &NewInSource, cx: &App) -> Button {
    let host = new.host.clone();
    Button::new("open-host-page")
        .plain(cx)
        .label(label)
        .on_click(move |_, _, cx| app::show_host_part(host.clone(), part.clone(), cx))
}

fn tool_page(label: Text, new: &NewInSource, words: &Words, cx: &App) -> Option<Button> {
    let label = words.asking(label, cx).replace("{name}", &new.tool);
    let part = HostPart::Tool(new.item.tool()?.clone());
    Some(host_page(label, part, new, cx))
}

fn stopped(barrier: ItemBarrier, new: &NewInSource, words: &Words, cx: &App) -> Notice {
    let is_bot = matches!(new.item, NewItem::Bot(_) | NewItem::BotGroup(_));
    let again = || Some(try_again(words, cx));
    let (mark, title, told, next) = match barrier {
        ItemBarrier::ReadOnly => (
            Mark::Locked,
            Text::ItemOnlyWatching,
            Text::PairAgainToAdd,
            None,
        ),
        ItemBarrier::HostTooOld => {
            let update = words.asking(Text::UpdateHostServiceEllipsis, cx);
            (
                Mark::Info,
                Text::UpdateToAddHere,
                Text::UntilThenAddThere,
                Some(host_page(update, HostPart::HostService, new, cx)),
            )
        }
        ItemBarrier::Offline => {
            return Notice {
                mark: Mark::Info,
                title: words.about(Text::NamedHostIsOffline, new.host_name()),
                told: filled(Text::AddWhenHostIsBack, new, words),
                next: again().into_iter().collect(),
            };
        }
        ItemBarrier::Tool(ToolStanding::NotRunning) => (
            Mark::Caution,
            Text::ToolStoppedCannotAdd,
            Text::OpenToolThenTryAgain,
            again(),
        ),
        ItemBarrier::Tool(ToolStanding::NotPaired | ToolStanding::NeedsPairingAgain) => (
            Mark::Info,
            Text::ToolNotPairedCannotAdd,
            Text::PairToolToAdd,
            tool_page(Text::PairToolEllipsis, new, words, cx),
        ),
        ItemBarrier::Tool(ToolStanding::TooOld) => (
            Mark::Info,
            Text::ToolTooOldCannotAdd,
            Text::UpdateToolOnTheHost,
            tool_page(Text::UpdateToolEllipsis, new, words, cx),
        ),
        ItemBarrier::Tool(ToolStanding::NotInstalled) => (
            Mark::Info,
            Text::ToolMissingCannotAdd,
            Text::ToolMissingTold,
            again(),
        ),
        ItemBarrier::Tool(_) => (
            Mark::Caution,
            Text::ToolUnknownCannotAdd,
            Text::ToolUnknownTold,
            again(),
        ),
        ItemBarrier::TurnedOff if is_bot => (
            Mark::Info,
            Text::BotsAreTurnedOff,
            Text::TurnOnInTool,
            again(),
        ),
        ItemBarrier::TurnedOff => (
            Mark::Info,
            Text::FeatureIsTurnedOff,
            Text::TurnFeatureOnInTool,
            again(),
        ),
        ItemBarrier::PurrdrTooOld => (
            Mark::Info,
            Text::UpdatePurrdrToAddHere,
            Text::HostAsksForMore,
            None,
        ),
        ItemBarrier::NotOffered => (
            Mark::Info,
            Text::ItemNotOffered,
            Text::ItemNotOfferedTold,
            again(),
        ),
        ItemBarrier::Unreadable => (
            Mark::Caution,
            Text::ItemUnreadable,
            Text::ItemUnreadableTold,
            again(),
        ),
        ItemBarrier::NoAgents => (
            Mark::Info,
            Text::NoAgentsInTool,
            Text::NoAgentsInToolTold,
            again(),
        ),
        ItemBarrier::NoBots => {
            let add = Button::new("add-a-bot-first")
                .plain(cx)
                .label(words.asking(Text::NewBotEllipsis, cx))
                .on_click(|_, _, cx| {
                    app::apply_later(Action::OnNewItem(NewItemAct::AddABot), cx);
                });
            (
                Mark::Info,
                Text::AddABotFirst,
                Text::GroupNeedsABot,
                Some(add),
            )
        }
    };
    Notice {
        mark,
        title: filled(title, new, words),
        told: filled(told, new, words),
        next: next.into_iter().collect(),
    }
}

pub fn not_created(why: NotCreated, new: &NewInSource, words: &Words) -> String {
    let text = match why {
        NotCreated::NameTaken => Text::ChooseAnotherName,
        NotCreated::InvalidName => Text::NameNotAcceptedTold,
        NotCreated::TurnedOff => Text::TurnFeatureOnInTool,
        NotCreated::AgentNotInstalled => Text::AgentIsNotInstalledTold,
        NotCreated::OpeningNotOffered => Text::OpeningNoLongerOffered,
        NotCreated::ChoiceNotOffered => Text::NotStartedChoice,
        NotCreated::ProjectGone => Text::ChosenProjectGone,
        NotCreated::WorkspaceGone => Text::ChosenWorktreeGone,
        NotCreated::BotGone => Text::ChosenBotGone,
        NotCreated::SetupAsks => Text::ProjectAsksAboutSetup,
        NotCreated::FolderNotAllowed => Text::FolderNotAllowed,
        NotCreated::FolderGone => Text::FolderGone,
        NotCreated::ToolUnavailable => Text::ToolUnknownTold,
        NotCreated::ReadOnly => Text::PairAgainToAdd,
        NotCreated::HostTooOld => Text::NotStartedTooOld,
        NotCreated::HostBusy => Text::HostBusyHelp,
        NotCreated::Offline => Text::NotStartedOffline,
        NotCreated::Refused => Text::ToolDidNotCreate,
        NotCreated::Unknown => Text::NotStartedUnknown,
    };
    filled(text, new, words)
}

fn failed(why: NotCreated, new: &NewInSource, words: &Words) -> Notice {
    let title = match (why, &new.item) {
        (NotCreated::NameTaken, NewItem::Bot(_)) => words.about(Text::BotNameTaken, &new.name),
        (NotCreated::NameTaken, NewItem::BotGroup(_)) => {
            words.about(Text::GroupNameTaken, &new.name)
        }
        (NotCreated::InvalidName, NewItem::Bot(_) | NewItem::BotGroup(_)) => {
            words.get(Text::NameNotAccepted).to_owned()
        }
        (NotCreated::AgentNotInstalled, _) => filled(Text::AgentIsNotInstalled, new, words),
        (NotCreated::TurnedOff, NewItem::Bot(_) | NewItem::BotGroup(_)) => {
            filled(Text::BotsAreTurnedOff, new, words)
        }
        _ => words.get(Text::NothingWasCreated).to_owned(),
    };
    let told = match (why, &new.item) {
        (
            NotCreated::NameTaken | NotCreated::InvalidName,
            NewItem::InProject(_) | NewItem::PlainChat(_),
        ) => filled(Text::ToolDidNotCreate, new, words),
        (NotCreated::TurnedOff, NewItem::Bot(_) | NewItem::BotGroup(_)) => {
            filled(Text::TurnOnInTool, new, words)
        }
        _ => not_created(why, new, words),
    };
    Notice {
        mark: Mark::Failed,
        title,
        told,
        next: Vec::new(),
    }
}

fn show_list(words: &Words, cx: &App) -> Option<Button> {
    let button = Button::new("show-list")
        .plain(cx)
        .label(words.get(Text::ShowList))
        .on_click(|_, _, cx| tell(NewItemAct::LookAtList, cx));
    Some(button)
}

fn status(new: &NewInSource, words: &Words, cx: &App) -> Option<Notice> {
    let notice = |mark, title, told, next: Option<Button>| {
        Some(Notice {
            mark,
            title: filled(title, new, words),
            told: filled(told, new, words),
            next: next.into_iter().collect(),
        })
    };
    match &new.stage {
        NewItemStage::Creating => notice(
            Mark::Working,
            Text::CreatingOnHost,
            Text::OpensByItself,
            None,
        ),
        NewItemStage::Unsure => {
            let again = new.can_try_again.then(|| {
                Button::new("create-item-again")
                    .plain(cx)
                    .label(words.get(Text::TryAgain))
                    .on_click(|_, _, cx| tell(NewItemAct::TryAgain, cx))
            });
            let told = match new.can_try_again {
                true => Text::LookOrTryAgain,
                false => Text::CheckTheListFirst,
            };
            Some(Notice {
                mark: Mark::Caution,
                title: filled(Text::NotSureItWasCreated, new, words),
                told: filled(told, new, words),
                next: show_list(words, cx).into_iter().chain(again).collect(),
            })
        }
        NewItemStage::NotListed => notice(
            Mark::Info,
            Text::CreatedNotListed,
            Text::CreatedNotListedTold,
            show_list(words, cx),
        ),
        NewItemStage::MessageLeftUnlisted { may_have_arrived } => {
            let message = new.message.to_string();
            let copy = Button::new("copy-first-message")
                .plain(cx)
                .label(words.copying(Text::CopyMessage, cx))
                .on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(message.clone()));
                });
            let (mark, title) = match may_have_arrived {
                true => (Mark::Caution, Text::FirstMessageMayHaveArrived),
                false => (Mark::Failed, Text::FirstMessageNotDelivered),
            };
            Some(Notice {
                mark,
                title: filled(title, new, words),
                told: words.copying(Text::MessageLeftUnlistedTold, cx),
                next: vec![copy],
            })
        }
        NewItemStage::BotNotOpened => notice(
            Mark::Info,
            Text::BotReadyChatNotOpened,
            Text::OpenBotInTool,
            show_list(words, cx),
        ),
        NewItemStage::MessageLeft { may_have_arrived } => {
            let open = Button::new("open-new-chat")
                .main(cx)
                .label(words.get(Text::OpenChat))
                .on_click(|_, _, cx| app::open_to_write(NewItemAct::OpenChat.into(), cx));
            let (mark, title, told) = match may_have_arrived {
                true => (
                    Mark::Caution,
                    Text::FirstMessageMayHaveArrived,
                    Text::FirstMessageCheckFirst,
                ),
                false => (
                    Mark::Failed,
                    Text::FirstMessageNotDelivered,
                    Text::FirstMessageInTheBox,
                ),
            };
            notice(mark, title, told, Some(open))
        }
        _ if new.barrier.is_some() => {
            let barrier = new.barrier?;
            Some(stopped(barrier, new, words, cx))
        }
        NewItemStage::AgentNotStarted { workspace, why } => {
            let again = Button::new("start-agent-again")
                .plain(cx)
                .label(words.get(Text::TryAgain))
                .disabled(!new.can_start())
                .on_click(|_, _, cx| tell(NewItemAct::Start, cx));
            let stays = workspace.as_ref().map(|name| {
                let stays = words.about(Text::WorktreeStays, name);
                words.one_after_another(&not_created(*why, new, words), &stays)
            });
            Some(Notice {
                mark: Mark::Failed,
                title: filled(Text::WorktreeReadyAgentNotStarted, new, words),
                told: stays.unwrap_or_else(|| not_created(*why, new, words)),
                next: vec![again],
            })
        }
        NewItemStage::NotCreated(why) => Some(failed(*why, new, words)),
        NewItemStage::Filling => None,
    }
}

fn can_choose_place(new: &NewInSource) -> bool {
    let project = new.chosen_project();
    project.is_some_and(|project| project.can_add_workspace || !project.workspaces.is_empty())
}

fn hint(new: &NewInSource, words: &Words, cx: &App) -> Option<AnyElement> {
    if new.is_loading || new.barrier.is_some() || !matches!(new.item, NewItem::InProject(_)) {
        return None;
    }
    let told = match (&new.project, &new.place) {
        (None, _) if new.projects.is_empty() => filled(Text::NoProjectsYet, new, words),
        (Some(_), None) if !can_choose_place(new) => words.get(Text::NoWorktreesToUse).to_owned(),
        _ => return None,
    };
    Some(note(&told, cx).into_any_element())
}

fn buttons(new: &NewInSource, words: &Words, cx: &App) -> Div {
    let label = words.get(match new.item {
        NewItem::InProject(_) | NewItem::Chat | NewItem::PlainChat(_) => Text::StartChat,
        NewItem::Bot(_) | NewItem::BotGroup(_) => Text::CreateItem,
    });
    let starts = matches!(
        new.stage,
        NewItemStage::Filling | NewItemStage::NotCreated(_) | NewItemStage::Creating
    );
    let start = starts.then(|| {
        Button::new("start-new-item")
            .main(cx)
            .label(label)
            .disabled(!new.can_start())
            .on_click(|_, _, cx| tell(NewItemAct::Start, cx))
    });
    h_flex()
        .w_full()
        .justify_end()
        .gap(layout::GAP)
        .child(
            Button::new("leave-new-item")
                .plain(cx)
                .label(words.get(Text::Cancel))
                .on_click(|_, _, cx| tell(NewItemAct::Leave, cx)),
        )
        .children(start)
}

impl Render for NewItemView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let mut context = KeyContext::default();
        context.add("NewChat");
        let page = state.new_in_source().map(|new| {
            let title = words.get(title(&new.item));
            let has_message = new.takes_first_message && !hides_the_rest(new);
            page()
                .my_auto()
                .child(
                    v_flex()
                        .items_center()
                        .gap(layout::WIDE_GAP)
                        .child(
                            new_items_menu::icon(&new.item)
                                .large()
                                .text_color(theme::color(Token::AccentText, cx)),
                        )
                        .child(heading(title, layout::WELCOME_TEXT)),
                )
                .child(self.first_card(new, &words, cx))
                .children(hint(new, &words, cx))
                .children(launch(new, &words, cx))
                .children(members(new, &words, cx))
                .children(has_message.then(|| self.first_message(new, &words, cx)))
                .children(status(new, &words, cx).map(|status| status.shown(cx)))
                .child(buttons(new, &words, cx))
        });
        v_flex()
            .id("new-item")
            .key_context(context)
            .on_action(|_: &NextField, window, cx| window.focus_next(cx))
            .on_action(|_: &PreviousField, window, cx| window.focus_prev(cx))
            .size_full()
            .overflow_y_scroll()
            .bg(cx.theme().background)
            .px(layout::PAGE_INSET)
            .pt(habits(cx).title_bar_height)
            .pb(layout::PAGE_INSET)
            .items_center()
            .children(page)
    }
}

impl Render for FolderNameForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let new = state.new_in_source();
        let Some((new, folder)) = new.and_then(|new| Some((new, new.new_folder.as_ref()?))) else {
            return v_flex();
        };
        let told = words.get(Text::NewFolderInside);
        let told = told.replace("{folder}", folder_view::name(&folder.inside, &words));
        let told = told.replace("{host}", new.host_name());
        v_flex()
            .w_full()
            .gap(layout::WIDE_GAP)
            .text_size(layout::BODY_TEXT)
            .child(heading(words.get(Text::NewFolder), layout::BODY_TEXT))
            .child(note(&told, cx))
            .child(
                Input::new(&self.name)
                    .id("new-folder-name")
                    .aria_label(words.get(Text::FolderNameLabel))
                    .disabled(folder.is_creating),
            )
            .children(folder.trouble.map(|trouble| {
                let told = words.get(folder_trouble(trouble));
                let told = told.replace("{host}", new.host_name());
                small_trouble(&told, cx)
            }))
            .child(folder_buttons(folder, &words, cx))
    }
}

fn folder_buttons(folder: &NewFolder, words: &Words, cx: &App) -> Div {
    let can_create = !folder.is_creating && !folder.name.trim().is_empty();
    h_flex()
        .w_full()
        .justify_end()
        .gap(layout::GAP)
        .child(
            Button::new("cancel-new-folder")
                .plain(cx)
                .label(words.get(Text::Cancel))
                .disabled(folder.is_creating)
                .on_click(|_, _, cx| on_new_folder(NewFolderAct::Cancel, cx)),
        )
        .child(
            Button::new("create-folder")
                .main(cx)
                .label(words.get(match folder.is_creating {
                    true => Text::CreatingFolder,
                    false => Text::CreateFolder,
                }))
                .disabled(!can_create)
                .on_click(|_, _, cx| on_new_folder(NewFolderAct::Create, cx)),
        )
}

fn folder_trouble(trouble: NewFolderTrouble) -> Text {
    match trouble {
        NewFolderTrouble::NameTaken => Text::NameTaken,
        NewFolderTrouble::InvalidName => Text::FolderNameNotAllowed,
        NewFolderTrouble::NotAllowed => Text::FolderNotAllowed,
        NewFolderTrouble::ReadOnly => Text::PairAgainToAdd,
        NewFolderTrouble::HostTooOld => Text::NotStartedTooOld,
        NewFolderTrouble::Offline => Text::NotStartedOffline,
        NewFolderTrouble::MayBeCreated => Text::FolderMayBeCreated,
        NewFolderTrouble::Unknown => Text::FolderNotCreated,
    }
}

pub fn ask_before_leaving_item(is_creating: bool, words: Words, window: &mut Window, cx: &mut App) {
    let told = match is_creating {
        true => Text::DiscardWhileCreating,
        false => Text::DiscardNewChatTold,
    };
    Question::new(
        words.get(Text::DiscardNewItem),
        words.get(told),
        words.get(Text::Discard),
    )
    .or(words.get(Text::KeepEditing))
    .destructive()
    .ask_either(window, cx, |is_yes, _, cx| match is_yes {
        true => app::open_to_write(NewItemAct::Abandon.into(), cx),
        false => tell(NewItemAct::Stay, cx),
    });
}

fn tell(act: NewItemAct, cx: &mut App) {
    app::apply_later(act.into(), cx);
}

fn on_new_folder(act: NewFolderAct, cx: &mut App) {
    tell(NewItemAct::OnNewFolder(act), cx);
}
