use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, Div, ElementId, Entity, FocusHandle, FontWeight, Role,
    ScrollHandle, SharedString, Window, div,
};
use purrdr_desktop_core::{
    Action, AddingProject, Desktop, FolderAct, FolderChoice, FolderName, FolderPicker,
    FolderTrouble, NewChatAct, NewFolderAct, NewInSource, NewItemAct, State, Step, Text, Token,
};

use crate::controls::ButtonLook as _;
use crate::keys::{EnterFolder, FolderDown, FolderUp, LeaveFolder};
use crate::new_item_view::not_created;
use crate::parts::{Words, heading, labelled, note, small_note};
use crate::system::habits;
use crate::{app, layout, theme};

pub const CONTEXT: &str = "Folders";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Picks {
    WhereToStart,
    AProject,
}

impl Picks {
    fn shown(self, state: &State) -> Option<(&str, &FolderPicker)> {
        match self {
            Self::WhereToStart => {
                let new_chat = state.new_chat()?;
                Some((new_chat.host_name(), new_chat.folders.as_ref()?))
            }
            Self::AProject => {
                let new = state.new_in_source()?;
                Some((new.host_name(), new.folders.as_ref()?))
            }
        }
    }

    pub fn tell(self, act: FolderAct, cx: &mut App) {
        let act: Action = match self {
            Self::WhereToStart => NewChatAct::OnFolders(act).into(),
            Self::AProject => NewItemAct::OnFolders(act).into(),
        };
        app::apply_later(act, cx);
    }

    fn title(self) -> Text {
        match self {
            Self::WhereToStart => Text::ChooseFolder,
            Self::AProject => Text::AddProject,
        }
    }
}

pub struct FolderView {
    picks: Picks,
    desktop: Entity<Desktop>,
    list: FocusHandle,
    scroll: ScrollHandle,
    selected: Option<String>,
}

impl FolderView {
    pub fn new(picks: Picks, desktop: Entity<Desktop>, cx: &mut Context<Self>) -> Self {
        cx.observe(&desktop, move |this, desktop, cx| {
            let state = desktop.read(cx).state();
            this.keep_in_view(picks.shown(state).map(|(_, folders)| folders));
            cx.notify();
        })
        .detach();
        Self {
            picks,
            desktop,
            list: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
            selected: None,
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.list.focus(window, cx);
    }

    fn keep_in_view(&mut self, folders: Option<&FolderPicker>) {
        let selected = folders.and_then(|folders| folders.selected.clone());
        if self.selected == selected {
            return;
        }
        self.selected = selected;
        let Some(folders) = folders else { return };
        let mut listed = folders.folders.iter();
        let place = listed.position(|kept| Some(&kept.path) == self.selected.as_ref());
        if let Some(place) = place {
            self.scroll.scroll_to_item(place);
        }
    }

    fn row(&self, folder: &FolderChoice, window: &Window, words: &Words, cx: &App) -> AnyElement {
        let is_selected = self.selected.as_ref() == Some(&folder.path);
        let is_in_front = window.is_window_active() && self.list.is_focused(window);
        let (fill, text, icon, quiet) = match (is_selected, is_in_front) {
            (true, true) => {
                let text = theme::color(Token::OnFill, cx);
                let fill = theme::color(Token::SelectedFill, cx);
                (Some(fill), text, text, text)
            }
            (is_selected, _) => (
                is_selected.then(|| theme::color(Token::SurfaceSelected, cx)),
                cx.theme().foreground,
                theme::color(Token::AccentText, cx),
                cx.theme().muted_foreground,
            ),
        };
        let name = SharedString::from(name(&folder.name, words).to_owned());
        let path = folder.path.clone();
        let picks = self.picks;
        h_flex()
            .id(ElementId::Name(path.clone().into()))
            .role(Role::ListBoxOption)
            .aria_label(name.clone())
            .aria_selected(is_selected)
            .test_support()
            .flex_none()
            .h(layout::FOLDER_ROW_HEIGHT)
            .px(layout::CHAT_ROW_INSET)
            .gap(layout::GAP)
            .rounded(layout::CONTROL_RADIUS)
            .text_color(text)
            .when_some(fill, |row, fill| row.bg(fill))
            .child(
                Icon::new(IconName::Folder)
                    .small()
                    .flex_none()
                    .text_color(icon),
            )
            .child(div().flex_1().min_w_0().truncate().child(name))
            .child(
                Icon::new(IconName::ChevronRight)
                    .xsmall()
                    .flex_none()
                    .text_color(quiet),
            )
            .on_click(move |event: &ClickEvent, _, cx| {
                let path = path.clone();
                if event.click_count() > 1 {
                    picks.tell(FolderAct::Open(path), cx);
                } else {
                    picks.tell(FolderAct::Select(path), cx);
                }
            })
            .into_any_element()
    }

    fn list(
        &self,
        picker: &FolderPicker,
        host: &str,
        words: &Words,
        window: &Window,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let picks = self.picks;
        let instead = if picker.is_loading {
            Some(middle(Spinner::new().small()))
        } else if let Some(trouble) = picker.trouble {
            Some(cannot_open(self.picks, trouble, host, words, cx))
        } else {
            let is_empty = picker.folders.is_empty();
            is_empty.then(|| middle(note(words.get(Text::NoFoldersInside), cx)))
        };
        let above = picker.above.clone();
        let selected = picker.selected.clone();
        div()
            .id("folders")
            .role(Role::ListBox)
            .aria_label(words.get(self.picks.title()))
            .test_support()
            .track_focus(&self.list)
            .key_context(CONTEXT)
            .on_action(move |_: &FolderUp, _, cx| picks.tell(FolderAct::Step(Step::Previous), cx))
            .on_action(move |_: &FolderDown, _, cx| picks.tell(FolderAct::Step(Step::Next), cx))
            .on_action(move |_: &EnterFolder, _, cx| {
                if let Some(folder) = selected.clone() {
                    picks.tell(FolderAct::Open(folder), cx);
                }
            })
            .on_action(move |_: &LeaveFolder, _, cx| {
                if let Some(folder) = above.clone() {
                    picks.tell(FolderAct::Open(folder), cx);
                }
            })
            .track_scroll(&self.scroll)
            .w_full()
            .h(layout::FOLDERS_HEIGHT)
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .p(layout::COMPOSER_INSET)
            .rounded(habits(cx).card_radius)
            .bg(cx.theme().background)
            .border_1()
            .border_color(cx.theme().border)
            .children(instead)
            .children(
                picker
                    .folders
                    .iter()
                    .map(|folder| self.row(folder, window, words, cx)),
            )
    }

    fn picker(
        &self,
        host: &str,
        picker: &FolderPicker,
        project: Option<&NewInSource>,
        words: &Words,
        window: &Window,
        cx: &App,
    ) -> Div {
        let picks = self.picks;
        let above = picker.above.clone();
        let up = Button::new("folder-above")
            .plain(cx)
            .icon(IconName::ArrowUp)
            .label(words.get(Text::FolderAbove))
            .disabled(above.is_none())
            .on_click(move |_, _, cx| {
                if let Some(folder) = above.clone() {
                    picks.tell(FolderAct::Open(folder), cx);
                }
            });
        let told = match project {
            _ if picker.is_shortened => words.get(Text::OnlyFirstFolders).to_owned(),
            Some(new) => words.about(Text::FolderBecomesAProject, &new.tool),
            None => words.get(Text::OpensAWorkspaceThere).to_owned(),
        };
        let is_adding = project.is_some_and(|new| new.adding == Some(AddingProject::UnderWay));
        let can_make_folder = !is_adding && !picker.is_loading && !picker.trail.is_empty();
        let new_folder = project.map(|_| {
            Button::new("new-folder-for-project")
                .plain(cx)
                .icon(MoreIcons::FolderPlus)
                .label(words.asking(Text::NewFolderEllipsis, cx))
                .disabled(!can_make_folder)
                .on_click(|_, _, cx| {
                    let open = NewItemAct::OnNewFolder(NewFolderAct::Open);
                    app::apply_later(open.into(), cx);
                })
        });
        let use_it = match project {
            None => Text::UseThisFolder,
            Some(_) if is_adding => Text::AddingProjectNow,
            Some(_) => Text::AddFolderAsProject,
        };
        v_flex()
            .w_full()
            .gap(layout::WIDE_GAP)
            .child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .gap(layout::GAP)
                    .child(heading(words.get(picks.title()), layout::BODY_TEXT))
                    .child(up),
            )
            .child(trail(host, picker, words, cx))
            .child(self.list(picker, host, words, window, cx))
            .child(small_note(&told, cx))
            .children(project.and_then(|new| not_added(new, words, cx)))
            .child(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap(layout::GAP)
                    .children(new_folder)
                    .child(div().flex_1())
                    .child(
                        Button::new("cancel-folder")
                            .plain(cx)
                            .label(words.get(Text::Cancel))
                            .on_click(move |_, _, cx| picks.tell(FolderAct::Cancel, cx)),
                    )
                    .child(
                        Button::new("use-folder")
                            .main(cx)
                            .label(words.get(use_it))
                            .disabled(is_adding || !picker.can_use())
                            .on_click(move |_, _, cx| picks.tell(FolderAct::Use, cx)),
                    ),
            )
    }
}

impl Render for FolderView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let picker = self.picks.shown(state);
        let project = state.new_in_source();
        let project = project.filter(|_| self.picks == Picks::AProject);
        div().w_full().text_size(layout::BODY_TEXT).children(
            picker.map(|(host, picker)| self.picker(host, picker, project, &words, window, cx)),
        )
    }
}

pub fn name<'a>(folder: &'a FolderName, words: &Words) -> &'a str {
    match folder {
        FolderName::Home => words.get(Text::HomeFolder),
        FolderName::Named(name) => name,
    }
}

fn trail(host: &str, picker: &FolderPicker, words: &Words, cx: &App) -> impl IntoElement + use<> {
    let names = picker.trail.iter().map(|folder| name(&folder.name, words));
    let names: Vec<_> = [host].into_iter().chain(names).collect();
    let last = names.len() - 1;
    let quiet = cx.theme().muted_foreground;
    labelled("folder-trail", Role::Label, names.join(" › ").into()).child(
        h_flex()
            .w_full()
            .flex_wrap()
            .gap(layout::TAG_GAP)
            .text_color(quiet)
            .child(Icon::new(MoreIcons::Monitor).small().flex_none())
            .children(names.iter().enumerate().map(|(place, name)| {
                let name = SharedString::from((*name).to_owned());
                h_flex()
                    .min_w_0()
                    .gap(layout::TAG_GAP)
                    .when(place > 0, |step| {
                        step.child(Icon::new(IconName::ChevronRight).xsmall().flex_none())
                    })
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .when(place == last, |step| {
                                step.font_weight(FontWeight::SEMIBOLD)
                                    .text_color(cx.theme().foreground)
                            })
                            .child(name),
                    )
            })),
    )
}

fn middle(shown: impl IntoElement) -> Div {
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .child(shown)
}

fn cannot_open(picks: Picks, trouble: FolderTrouble, host: &str, words: &Words, cx: &App) -> Div {
    let why = match trouble {
        FolderTrouble::Gone => Text::FolderGone,
        FolderTrouble::NotAllowed => Text::FolderNotAllowed,
        FolderTrouble::Unreadable => Text::FolderUnreadable,
        FolderTrouble::HostTooOld => Text::FolderTooOld,
        FolderTrouble::Offline => Text::FolderOffline,
        FolderTrouble::Unknown => Text::FolderUnknown,
    };
    let why = words.get(why).replace("{host}", host);
    middle(
        v_flex()
            .items_center()
            .text_center()
            .gap(layout::GAP)
            .child(
                Icon::new(IconName::TriangleAlert)
                    .large()
                    .text_color(cx.theme().danger),
            )
            .child(heading(
                words.get(Text::CannotOpenFolder),
                layout::BODY_TEXT,
            ))
            .child(note(&why, cx))
            .child(
                Button::new("look-at-folder-again")
                    .plain(cx)
                    .label(words.get(Text::TryAgain))
                    .on_click(move |_, _, cx| picks.tell(FolderAct::LookAgain, cx)),
            ),
    )
}

fn not_added(new: &NewInSource, words: &Words, cx: &App) -> Option<Div> {
    let (title, told) = match new.adding? {
        AddingProject::UnderWay => return None,
        AddingProject::MayBeAdded => (
            Text::ProjectMayBeAdded,
            words.get(Text::ProjectMayBeAddedTold).to_owned(),
        ),
        AddingProject::NotAdded(why) => (Text::ProjectNotAdded, not_created(why, new, words)),
    };
    let danger = cx.theme().danger;
    Some(
        h_flex()
            .w_full()
            .items_start()
            .gap(layout::GAP)
            .child(
                Icon::new(IconName::TriangleAlert)
                    .small()
                    .flex_none()
                    .text_color(danger),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_color(danger)
                            .child(heading(words.get(title), layout::BODY_TEXT)),
                    )
                    .child(note(&told, cx)),
            ),
    )
}
