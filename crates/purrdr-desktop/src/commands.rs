use std::rc::Rc;

use gpui_kit::component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
use gpui_kit::{
    Action, App, KeyBinding, Menu, MenuItem, NoAction, OsAction, SharedString, SystemMenuType,
    actions,
};
use purrdr_desktop_core::{
    Action as CoreAction, Blocked, Chat, ChatKey, ChatWindow, Content, Language, State, Step, Text,
    TextChange, TextSize, Viewer,
};

use crate::app;
use crate::arrangement::{Arrangement, ArrangementChoice};
use crate::system::{System, habits};

actions!(
    purrdr,
    [
        AddHost,
        BringAllToFront,
        CheckForUpdates,
        CloseTab,
        CloseWindow,
        CloseWorkspace,
        DefaultTextSize,
        Find,
        FindNext,
        FindPrevious,
        FullScreen,
        HideOthers,
        HidePurrdr,
        LargerText,
        MarkUnread,
        Minimize,
        NewChat,
        NewWorktree,
        NextChat,
        NextNeedingYou,
        OpenAbout,
        OpenHelp,
        OpenHosts,
        OpenInNewWindow,
        OpenSettings,
        PreviousChat,
        Quit,
        Reload,
        RenameTab,
        RenameWorkspace,
        ReportProblem,
        SearchChats,
        ShowAll,
        ShowLayout,
        SmallerText,
        ToggleMute,
        TogglePin,
        ToggleSidebar,
        ToggleTerminal,
        Zoom,
    ]
);

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = purrdr, no_json)]
pub struct Arrange(pub CoreAction);

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = purrdr, no_json)]
pub struct ShowWindow(pub Viewer);

#[derive(Clone, Debug, PartialEq)]
pub struct OpenWindow {
    pub viewer: Viewer,
    pub name: SharedString,
    pub is_in_front: bool,
}

impl OpenWindow {
    pub fn all(state: &State, in_front: Option<&Viewer>) -> Vec<Self> {
        let main = (Viewer::Main, SharedString::from("Purrdr"));
        let chats = state.windows().iter().map(|window| {
            let name = window_name(state, window).into();
            (Viewer::Window(window.chat.clone()), name)
        });
        let windows = [main].into_iter().chain(chats);
        let windows = windows.map(|(viewer, name)| Self {
            is_in_front: in_front == Some(&viewer),
            viewer,
            name,
        });
        windows.collect()
    }
}

pub fn window_name(state: &State, window: &ChatWindow) -> String {
    let shown = state.chat_in(&Viewer::Window(window.chat.clone()));
    match shown {
        Some(chat) => format!("{} · {}", chat.name, chat.host),
        None if window.host_name.is_empty() => "Purrdr".to_owned(),
        None => window.host_name.clone(),
    }
}

pub fn open_in_new_window(system: System) -> Text {
    match system {
        System::Mac => Text::OpenInNewWindow,
        System::Windows | System::Linux => Text::OpenInNewWindowOffMac,
    }
}

const HELP: &str = "https://github.com/raychiutw/purrdr.desktop#readme";
const PROBLEMS: &str = "https://github.com/raychiutw/purrdr.desktop/issues";

type KeyList = &'static [&'static str];

struct Keys {
    mac: KeyList,
    windows: KeyList,
    linux: KeyList,
}

impl Keys {
    const NONE: Self = Self::everywhere(&[]);

    const fn everywhere(keys: KeyList) -> Self {
        Self::new(keys, keys)
    }

    const fn new(mac: KeyList, others: KeyList) -> Self {
        Self {
            mac,
            windows: others,
            linux: others,
        }
    }

    fn on(&self, system: System) -> KeyList {
        match system {
            System::Mac => self.mac,
            System::Windows => self.windows,
            System::Linux => self.linux,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TopMenu {
    Purrdr,
    File,
    Edit,
    Find,
    View,
    Chat,
    Window,
    Help,
}

impl TopMenu {
    const ALL: [Self; 7] = [
        Self::Purrdr,
        Self::File,
        Self::Edit,
        Self::View,
        Self::Chat,
        Self::Window,
        Self::Help,
    ];

    fn name(self, language: Language) -> &'static str {
        let name = match self {
            Self::Purrdr => return "Purrdr",
            Self::File => Text::FileMenu,
            Self::Edit => Text::EditMenu,
            Self::Find => Text::Find,
            Self::View => Text::ViewMenu,
            Self::Chat => Text::ChatMenu,
            Self::Window => Text::WindowMenu,
            Self::Help => Text::HelpMenu,
        };
        name.in_language(language)
    }

    fn filled(self, language: Language, now: &Now) -> Menu {
        let mut items = Vec::new();
        let mut group = None;
        let commands = COMMANDS.iter().filter(|command| command.place.menu == self);
        for command in commands.filter(|command| command.is_shown(now)) {
            let last = group.replace(command.place.group);
            if last.is_some_and(|last| last != command.place.group) {
                items.push(MenuItem::separator());
            }
            items.extend(command.menu_items(language, now));
        }
        Menu::new(self.name(language)).items(items)
    }
}

struct Place {
    menu: TopMenu,
    group: u8,
    in_window: Option<(u8, u8)>,
    in_window_chat: Option<(u8, u8)>,
    in_window_help: Option<(u8, u8)>,
    only_on_mac: bool,
}

impl Place {
    const fn new(menu: TopMenu, group: u8) -> Self {
        Self {
            menu,
            group,
            in_window: None,
            in_window_chat: None,
            in_window_help: None,
            only_on_mac: false,
        }
    }

    const fn only_on_mac(self) -> Self {
        Self {
            only_on_mac: true,
            ..self
        }
    }

    const fn in_window(self, group: u8, order: u8) -> Self {
        Self {
            in_window: Some((group, order)),
            ..self
        }
    }

    const fn in_window_chat(self, group: u8, order: u8) -> Self {
        Self {
            in_window_chat: Some((group, order)),
            ..self
        }
    }

    const fn in_window_help(self, group: u8, order: u8) -> Self {
        Self {
            in_window_help: Some((group, order)),
            ..self
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InFront {
    Main,
    Chat,
    Settings,
    Nothing,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Chats {
    pub any: bool,
    pub any_needs_you: bool,
    pub selected: bool,
    pub selected_is_pinned: bool,
    pub selected_is_muted: bool,
    pub can_mark_unread: bool,
    pub in_terminal: Option<bool>,
    pub tabs_blocked: Option<Blocked>,
    pub workspace_blocked: Option<Blocked>,
    pub can_open_window: bool,
    pub can_show_layout: bool,
    pub can_branch: bool,
    pub has_hits: bool,
    pub text_size: TextSize,
}

#[derive(Clone, Copy, PartialEq)]
pub struct View {
    pub has_sidebar: bool,
    pub is_full_screen: bool,
}

impl View {
    pub fn sidebar(self) -> Text {
        if self.has_sidebar {
            Text::HideSidebar
        } else {
            Text::ShowSidebar
        }
    }

    pub fn full_screen(self) -> Text {
        if self.is_full_screen {
            Text::ExitFullScreen
        } else {
            Text::EnterFullScreen
        }
    }
}

impl Chats {
    pub fn of(state: &State) -> Self {
        Self::seen_by(&Viewer::Main, state)
    }

    pub fn seen_by(viewer: &Viewer, state: &State) -> Self {
        let selected = state.chat_in(viewer);
        let tab = tab_seen_by(viewer, state);
        let is_closed = |chat: &Chat| state.tabs_blocked(&chat.key) == Some(Blocked::ChatClosed);
        let chat = match (viewer, state.content()) {
            (Viewer::Main, Content::Chat(chat)) => Some(chat),
            (Viewer::Main, _) => None,
            (Viewer::Window(_), _) => selected,
        };
        let view = state.view(viewer);
        let in_terminal = view.is_some_and(|view| view.terminal.is_some());
        Self {
            any: state.has_chats(),
            any_needs_you: state.next_needing_you().is_some(),
            selected: selected.is_some(),
            selected_is_pinned: selected.is_some_and(|chat| state.is_pinned(&chat.key)),
            selected_is_muted: selected.is_some_and(|chat| state.is_muted(&chat.key)),
            can_mark_unread: selected.is_some_and(|chat| state.can_mark_unread(&chat.key)),
            in_terminal: chat.map(|_| in_terminal),
            tabs_blocked: tab.and_then(|tab| state.tabs_blocked(tab)),
            workspace_blocked: tab.and_then(|tab| state.workspace_blocked(tab)),
            can_open_window: *viewer == Viewer::Main
                && selected.is_some_and(|chat| !is_closed(chat)),
            can_show_layout: match (viewer, state.content()) {
                (Viewer::Main, Content::Terminal(_)) => state.terminal_tab().is_some(),
                _ => chat.is_some_and(|chat| !is_closed(chat)),
            },
            can_branch: tab.is_some_and(|tab| {
                state.tabs_blocked(tab).is_none() && state.workspace_not_in_git(tab).is_none()
            }),
            has_hits: view
                .and_then(|view| view.conversation.finding())
                .is_some_and(|finding| finding.count() > 0),
            text_size: state.text_size,
        }
    }

    pub fn in_conversation(self) -> bool {
        self.in_terminal == Some(false)
    }

    pub fn terminal(self) -> Text {
        if self.in_terminal == Some(true) {
            Text::ShowConversation
        } else {
            Text::ShowTerminal
        }
    }

    fn can_change_tab(self) -> bool {
        self.selected && self.tabs_blocked.is_none()
    }

    fn tabs_told(self) -> Text {
        self.tabs_blocked
            .map_or(Text::CannotChangeTabs, why_tabs_stay)
    }

    fn workspaces_told(self) -> Text {
        self.workspace_blocked
            .map_or(Text::CannotChangeWorkspace, why_workspaces_stay)
    }

    pub fn pin(self) -> Text {
        if self.selected_is_pinned {
            Text::UnpinChat
        } else {
            Text::PinChat
        }
    }

    pub fn mute(self) -> Text {
        if self.selected_is_muted {
            Text::UnmuteChat
        } else {
            Text::MuteChat
        }
    }
}

pub fn why_tabs_stay(blocked: Blocked) -> Text {
    match blocked {
        Blocked::ReadOnly => Text::TabsOnlyWatched,
        Blocked::HostTooOld => Text::UpdateToChangeTabs,
        Blocked::Herdr => Text::HerdrToChangeTabs,
        Blocked::Offline => Text::ReconnectToChangeTabs,
        Blocked::ChatClosed => Text::CannotChangeTabs,
    }
}

pub fn why_workspaces_stay(blocked: Blocked) -> Text {
    match blocked {
        Blocked::ReadOnly => Text::TabsOnlyWatched,
        Blocked::HostTooOld => Text::UpdateToManageWorkspaces,
        Blocked::Herdr => Text::HerdrToManageWorkspaces,
        Blocked::Offline => Text::ReconnectToManageWorkspaces,
        Blocked::ChatClosed => Text::CannotChangeWorkspace,
    }
}

pub fn tab_seen_by<'a>(viewer: &Viewer, state: &'a State) -> Option<&'a ChatKey> {
    match viewer {
        Viewer::Main => state.tab_in_front(),
        Viewer::Window(_) => state.chat_in(viewer).map(|chat| &chat.key),
    }
}

pub fn workspace_seen_by(viewer: &Viewer, state: &State) -> Option<SharedString> {
    let name = state.workspace_name(tab_seen_by(viewer, state)?)?;
    Some(SharedString::from(name.to_owned()))
}

pub fn not_in_git(viewer: &Viewer, state: &State) -> Option<SharedString> {
    let tab = tab_seen_by(viewer, state)?;
    let workspace = state.workspace_not_in_git(tab)?;
    let is_blocked = state.tabs_blocked(tab).is_some();
    (!is_blocked).then(|| SharedString::from(workspace.to_owned()))
}

pub struct Now {
    pub system: System,
    pub chats: Chats,
    pub not_in_git: Option<SharedString>,
    pub workspace: Option<SharedString>,
    pub arrangement: Arrangement,
    pub view: View,
    pub is_checking_version: bool,
    pub in_front: InFront,
    pub windows: Vec<OpenWindow>,
    pub can_reload: bool,
    pub can_copy: bool,
}

impl Now {
    fn settings(&self) -> Text {
        match self.system {
            System::Mac => Text::OpenSettings,
            System::Windows | System::Linux => Text::Settings,
        }
    }

    fn check_for_updates(&self) -> Text {
        match (self.system, self.is_checking_version) {
            (_, true) => Text::CheckingForUpdates,
            (System::Mac, false) => Text::CheckForUpdatesOnMac,
            (System::Windows | System::Linux, false) => Text::CheckForUpdates,
        }
    }

    fn has_hosts(&self) -> bool {
        self.arrangement.has_hosts()
    }

    fn in_main(&self) -> bool {
        self.in_front == InFront::Main
    }

    fn sees_chats(&self) -> bool {
        matches!(self.in_front, InFront::Main | InFront::Chat)
    }

    fn in_conversation(&self) -> bool {
        self.sees_chats() && self.chats.in_conversation()
    }

    fn can_step_between_hits(&self) -> bool {
        self.in_conversation() && self.chats.has_hits
    }

    fn can_resize(&self, change: TextChange) -> bool {
        self.in_conversation() && self.chats.text_size.can(change)
    }

    fn find(&self) -> Text {
        match self.system {
            System::Mac => Text::FindEllipsis,
            System::Windows | System::Linux => Text::FindInChatEllipsis,
        }
    }

    fn can_change_workspace(&self) -> bool {
        self.sees_chats() && self.workspace.is_some() && self.chats.workspace_blocked.is_none()
    }

    fn in_a_window(&self) -> bool {
        self.in_front != InFront::Nothing
    }
}

enum Does {
    Run {
        action: fn() -> Box<dyn Action>,
        bind: fn(&'static str) -> KeyBinding,
        listen: fn(fn(&mut App), &mut App),
        run: fn(&mut App),
    },
    Edit(fn() -> Box<dyn Action>, OsAction),
    Arrange(fn(&Arrangement, Language) -> Vec<ArrangementChoice>),
    Open(TopMenu),
    Services,
    Tell(fn(&Now) -> bool),
    ListWindows,
}

const fn run<A: Action + Default>(run: fn(&mut App)) -> Does {
    Does::Run {
        action: || Box::new(A::default()),
        bind: |keys| KeyBinding::new(keys, A::default(), None),
        listen: |run, cx| {
            cx.on_action(move |_: &A, cx| run(cx));
        },
        run,
    }
}

const fn edit<A: Action + Default>(action: OsAction) -> Does {
    Does::Edit(|| Box::new(A::default()), action)
}

pub struct Command {
    name: fn(&Now) -> Text,
    keys: Keys,
    place: Place,
    can_use: fn(&Now) -> bool,
    does: Does,
}

impl Command {
    pub fn name(&self, now: &Now) -> Text {
        (self.name)(now)
    }

    pub fn action(&self) -> Option<Box<dyn Action>> {
        match self.does {
            Does::Run { action, .. } | Does::Edit(action, _) => Some(action()),
            Does::Arrange(_)
            | Does::Open(_)
            | Does::Services
            | Does::Tell(_)
            | Does::ListWindows => None,
        }
    }

    fn is_shown(&self, now: &Now) -> bool {
        match self.does {
            Does::Tell(is_shown) => is_shown(now),
            Does::Arrange(choices) => !choices(&now.arrangement, Language::English).is_empty(),
            _ => true,
        }
    }

    pub fn key_bindings(&self, system: System) -> Vec<KeyBinding> {
        match self.does {
            Does::Run { bind, .. } => self.keys.on(system).iter().map(|keys| bind(keys)).collect(),
            Does::Edit(..)
            | Does::Arrange(_)
            | Does::Open(_)
            | Does::Services
            | Does::Tell(_)
            | Does::ListWindows => Vec::new(),
        }
    }

    fn written(&self, language: Language, now: &Now) -> SharedString {
        let name = now.system.writes(self.name(now), language);
        let not_in_git = now.not_in_git.as_deref().unwrap_or_default();
        let workspace = now.workspace.as_deref().unwrap_or_default();
        let name = name.replace("{name}", not_in_git);
        name.replace("{workspace}", workspace).into()
    }

    fn opens(&self, language: Language, now: &Now) -> Option<Opens> {
        let choices = match self.does {
            Does::Arrange(choices) => choices,
            Does::Tell(_) => return Some(Opens::Nothing),
            _ => return Some(Opens::Action(self.action()?)),
        };
        let choices = choices(&now.arrangement, language).into_iter();
        let choices = choices.map(|choice| WindowMenuItem {
            name: choice.name,
            opens: Opens::Choice {
                action: Box::new(Arrange(choice.action)),
                is_chosen: choice.is_chosen,
            },
            usable: true,
            starts_group: false,
        });
        Some(Opens::Menu(choices.collect()))
    }

    fn menu_items(&self, language: Language, now: &Now) -> Vec<MenuItem> {
        if !matches!(self.does, Does::ListWindows) {
            return vec![self.menu_item(language, now)];
        }
        let windows = now.windows.iter().map(|window| MenuItem::Action {
            name: window.name.clone(),
            action: Box::new(ShowWindow(window.viewer.clone())),
            os_action: None,
            checked: window.is_in_front,
            disabled: false,
        });
        windows.collect()
    }

    fn window_menu_items(&self, language: Language, now: &Now) -> Vec<WindowMenuItem> {
        if !matches!(self.does, Does::ListWindows) {
            let item = self.opens(language, now).map(|opens| WindowMenuItem {
                name: self.written(language, now),
                opens,
                usable: (self.can_use)(now),
                starts_group: false,
            });
            return item.into_iter().collect();
        }
        let windows = now.windows.iter().map(|window| WindowMenuItem {
            name: window.name.clone(),
            opens: Opens::Choice {
                action: Box::new(ShowWindow(window.viewer.clone())),
                is_chosen: window.is_in_front,
            },
            usable: true,
            starts_group: false,
        });
        windows.collect()
    }

    fn menu_item(&self, language: Language, now: &Now) -> MenuItem {
        let name = self.written(language, now);
        let (action, os_action) = match self.does {
            Does::Run { action, .. } => (action(), None),
            Does::Edit(action, os_action) => (action(), Some(os_action)),
            Does::Arrange(choices) => {
                let choices = choices(&now.arrangement, language).into_iter();
                let choices = choices.map(|choice| MenuItem::Action {
                    name: choice.name,
                    action: Box::new(Arrange(choice.action)),
                    os_action: None,
                    checked: choice.is_chosen,
                    disabled: false,
                });
                let menu = Menu::new(name).items(choices);
                return MenuItem::submenu(menu.disabled(!(self.can_use)(now)));
            }
            Does::Tell(_) | Does::ListWindows => (Box::new(NoAction) as Box<dyn Action>, None),
            Does::Open(menu) => return MenuItem::submenu(menu.filled(language, now)),
            Does::Services => return MenuItem::os_submenu(name, SystemMenuType::Services),
        };
        MenuItem::Action {
            name,
            action,
            os_action,
            checked: false,
            disabled: !(self.can_use)(now),
        }
    }
}

pub static COMMANDS: &[Command] = &[
    Command {
        name: |_| Text::AboutPurrdr,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Purrdr, 0).in_window(4, 2),
        can_use: |_| true,
        does: run::<OpenAbout>(|cx| cx.defer(app::open_about)),
    },
    Command {
        name: Now::check_for_updates,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Purrdr, 0).in_window_help(1, 0),
        can_use: |now| !now.is_checking_version,
        does: run::<CheckForUpdates>(|cx| cx.defer(app::check_for_updates)),
    },
    Command {
        name: Now::settings,
        keys: Keys::new(&["cmd-,"], &["ctrl-,"]),
        place: Place::new(TopMenu::Purrdr, 1).in_window(4, 1),
        can_use: |_| true,
        does: run::<OpenSettings>(|cx| cx.defer(app::open_settings)),
    },
    Command {
        name: |_| Text::Services,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Purrdr, 2),
        can_use: |_| true,
        does: Does::Services,
    },
    Command {
        name: |_| Text::HidePurrdr,
        keys: Keys::new(&["cmd-h"], &[]),
        place: Place::new(TopMenu::Purrdr, 3),
        can_use: |_| true,
        does: run::<HidePurrdr>(|cx| cx.hide()),
    },
    Command {
        name: |_| Text::HideOthers,
        keys: Keys::new(&["alt-cmd-h"], &[]),
        place: Place::new(TopMenu::Purrdr, 3),
        can_use: |_| true,
        does: run::<HideOthers>(|cx| cx.hide_other_apps()),
    },
    Command {
        name: |_| Text::ShowAll,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Purrdr, 3),
        can_use: |_| true,
        does: run::<ShowAll>(|cx| cx.unhide_other_apps()),
    },
    Command {
        name: |_| Text::Quit,
        keys: Keys::new(&["cmd-q"], &["ctrl-shift-q"]),
        place: Place::new(TopMenu::Purrdr, 4).in_window(4, 3),
        can_use: |_| true,
        does: run::<Quit>(app::quit),
    },
    Command {
        name: |_| Text::NewChat,
        keys: Keys::new(&["cmd-n"], &["ctrl-n"]),
        place: Place::new(TopMenu::File, 0).in_window(0, 0),
        can_use: Now::has_hosts,
        does: run::<NewChat>(|cx| cx.defer(app::new_chat)),
    },
    Command {
        name: |_| Text::AddHostEllipsis,
        keys: Keys::new(&["shift-cmd-n"], &["ctrl-shift-n"]),
        place: Place::new(TopMenu::File, 1).in_window(0, 1),
        can_use: |_| true,
        does: run::<AddHost>(|cx| cx.defer(app::add_host)),
    },
    Command {
        name: |_| Text::CloseWindow,
        keys: Keys::new(&["cmd-w"], &["ctrl-shift-w", "alt-f4"]),
        place: Place::new(TopMenu::File, 2),
        can_use: Now::in_a_window,
        does: run::<CloseWindow>(|cx| cx.defer(app::close_in_front)),
    },
    Command {
        name: |_| Text::Undo,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Edit, 0),
        can_use: |_| true,
        does: edit::<Undo>(OsAction::Undo),
    },
    Command {
        name: |_| Text::Redo,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Edit, 0),
        can_use: |_| true,
        does: edit::<Redo>(OsAction::Redo),
    },
    Command {
        name: |_| Text::Cut,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Edit, 1),
        can_use: |_| true,
        does: edit::<Cut>(OsAction::Cut),
    },
    Command {
        name: |_| Text::Copy,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Edit, 1),
        can_use: |now| now.can_copy,
        does: edit::<Copy>(OsAction::Copy),
    },
    Command {
        name: |_| Text::Paste,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Edit, 1),
        can_use: |_| true,
        does: edit::<Paste>(OsAction::Paste),
    },
    Command {
        name: |_| Text::SelectAll,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Edit, 1),
        can_use: |_| true,
        does: edit::<SelectAll>(OsAction::SelectAll),
    },
    Command {
        name: |_| Text::Find,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Edit, 2),
        can_use: |_| true,
        does: Does::Open(TopMenu::Find),
    },
    Command {
        name: Now::find,
        keys: Keys::new(&["cmd-f"], &["ctrl-f"]),
        place: Place::new(TopMenu::Find, 0).in_window_chat(0, 0),
        can_use: Now::in_conversation,
        does: run::<Find>(app::find),
    },
    Command {
        name: |_| Text::FindNext,
        keys: Keys::new(&["cmd-g"], &["f3"]),
        place: Place::new(TopMenu::Find, 0),
        can_use: Now::can_step_between_hits,
        does: run::<FindNext>(|cx| app::step_hit(Step::Next, cx)),
    },
    Command {
        name: |_| Text::FindPrevious,
        keys: Keys::new(&["shift-cmd-g"], &["shift-f3"]),
        place: Place::new(TopMenu::Find, 0),
        can_use: Now::can_step_between_hits,
        does: run::<FindPrevious>(|cx| app::step_hit(Step::Previous, cx)),
    },
    Command {
        name: |_| Text::SearchChats,
        keys: Keys::new(&["alt-cmd-f"], &["ctrl-shift-f"]),
        place: Place::new(TopMenu::Find, 1).in_window_chat(0, 1),
        can_use: |now| now.in_front != InFront::Settings && now.chats.any,
        does: run::<SearchChats>(|cx| cx.defer(app::search_chats)),
    },
    Command {
        name: |now| now.view.sidebar(),
        keys: Keys::new(&["ctrl-cmd-s"], &["ctrl-shift-b"]),
        place: Place::new(TopMenu::View, 0),
        can_use: Now::in_a_window,
        does: run::<ToggleSidebar>(|cx| cx.defer(app::toggle_sidebar)),
    },
    Command {
        name: |_| Text::Reload,
        keys: Keys::new(&["cmd-r"], &["ctrl-r", "f5"]),
        place: Place::new(TopMenu::View, 1).in_window(1, 2),
        can_use: |now| now.can_reload && now.in_a_window(),
        does: run::<Reload>(|cx| cx.defer(app::reload)),
    },
    Command {
        name: |_| Text::LargerText,
        keys: Keys::new(&["cmd-+", "cmd-="], &["ctrl-+", "ctrl-="]),
        place: Place::new(TopMenu::View, 2).in_window(1, 3),
        can_use: |now| now.can_resize(TextChange::Larger),
        does: run::<LargerText>(|cx| app::resize_text(TextChange::Larger, cx)),
    },
    Command {
        name: |_| Text::SmallerText,
        keys: Keys::new(&["cmd--"], &["ctrl--"]),
        place: Place::new(TopMenu::View, 2).in_window(1, 4),
        can_use: |now| now.can_resize(TextChange::Smaller),
        does: run::<SmallerText>(|cx| app::resize_text(TextChange::Smaller, cx)),
    },
    Command {
        name: |_| Text::DefaultTextSize,
        keys: Keys::new(&["cmd-0"], &["ctrl-0"]),
        place: Place::new(TopMenu::View, 2).in_window(1, 5),
        can_use: |now| now.can_resize(TextChange::Default),
        does: run::<DefaultTextSize>(|cx| app::resize_text(TextChange::Default, cx)),
    },
    Command {
        name: |_| Text::ShowHost,
        keys: Keys::NONE,
        place: Place::new(TopMenu::View, 3).in_window(1, 7),
        can_use: Now::has_hosts,
        does: Does::Arrange(Arrangement::hosts),
    },
    Command {
        name: |_| Text::SortBy,
        keys: Keys::NONE,
        place: Place::new(TopMenu::View, 3).in_window(1, 6),
        can_use: Now::has_hosts,
        does: Does::Arrange(Arrangement::sorts),
    },
    Command {
        name: |now| now.view.full_screen(),
        keys: Keys::new(&["ctrl-cmd-f"], &["f11"]),
        place: Place::new(TopMenu::View, 4).in_window(3, 0),
        can_use: Now::sees_chats,
        does: run::<FullScreen>(|cx| app::on_front(cx, |_, window, _| window.toggle_fullscreen())),
    },
    Command {
        name: |_| Text::NextChat,
        keys: Keys::everywhere(&["ctrl-tab"]),
        place: Place::new(TopMenu::Chat, 1),
        can_use: |now| now.in_main() && now.chats.any,
        does: run::<NextChat>(|cx| app::step_chat(Step::Next, cx)),
    },
    Command {
        name: |_| Text::PreviousChat,
        keys: Keys::everywhere(&["ctrl-shift-tab"]),
        place: Place::new(TopMenu::Chat, 1),
        can_use: |now| now.in_main() && now.chats.any,
        does: run::<PreviousChat>(|cx| app::step_chat(Step::Previous, cx)),
    },
    Command {
        name: |_| Text::NextNeedingYou,
        keys: Keys::new(&["shift-cmd-j"], &["ctrl-shift-j"]),
        place: Place::new(TopMenu::Chat, 1),
        can_use: |now| now.in_main() && now.chats.any_needs_you,
        does: run::<NextNeedingYou>(app::open_next_needing_you),
    },
    Command {
        name: |now| open_in_new_window(now.system),
        keys: Keys::NONE,
        place: Place::new(TopMenu::Chat, 2),
        can_use: |now| now.in_main() && now.chats.can_open_window,
        does: run::<OpenInNewWindow>(|cx| {
            app::on_front(cx, |viewer, _, cx| app::open_in_new_window(viewer, cx));
        }),
    },
    Command {
        name: |now| now.chats.terminal(),
        keys: Keys::new(&["ctrl-cmd-t"], &["ctrl-shift-t"]),
        place: Place::new(TopMenu::Chat, 2),
        can_use: |now| now.sees_chats() && now.chats.in_terminal.is_some(),
        does: run::<ToggleTerminal>(|cx| {
            app::on_front(cx, |viewer, _, cx| app::toggle_terminal(viewer, cx))
        }),
    },
    Command {
        name: |_| Text::ShowLayout,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Chat, 2),
        can_use: |now| now.sees_chats() && now.chats.can_show_layout,
        does: run::<ShowLayout>(|cx| {
            app::on_front(cx, |viewer, _, cx| app::show_layout(viewer, cx))
        }),
    },
    Command {
        name: |_| Text::TerminalTabs,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Chat, 2),
        can_use: Now::in_main,
        does: Does::Arrange(Arrangement::terminal_tabs),
    },
    Command {
        name: |now| now.chats.pin(),
        keys: Keys::NONE,
        place: Place::new(TopMenu::Chat, 3),
        can_use: |now| now.sees_chats() && now.chats.selected,
        does: run::<TogglePin>(|cx| app::on_front(cx, |viewer, _, cx| app::toggle_pin(viewer, cx))),
    },
    Command {
        name: |now| now.chats.mute(),
        keys: Keys::NONE,
        place: Place::new(TopMenu::Chat, 3),
        can_use: |now| now.sees_chats() && now.chats.selected,
        does: run::<ToggleMute>(|cx| {
            app::on_front(cx, |viewer, _, cx| app::toggle_mute(viewer, cx))
        }),
    },
    Command {
        name: |_| Text::MarkUnread,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Chat, 3),
        can_use: |now| now.sees_chats() && now.chats.can_mark_unread,
        does: run::<MarkUnread>(|cx| {
            app::on_front(cx, |viewer, _, cx| app::mark_unread(viewer, cx))
        }),
    },
    Command {
        name: |now| now.chats.tabs_told(),
        keys: Keys::NONE,
        place: Place::new(TopMenu::Chat, 4),
        can_use: |_| false,
        does: Does::Tell(|now| now.chats.tabs_blocked.is_some()),
    },
    Command {
        name: |_| Text::RenameTabEllipsis,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Chat, 4),
        can_use: |now| now.sees_chats() && now.chats.can_change_tab(),
        does: run::<RenameTab>(|cx| app::on_front(cx, |viewer, _, cx| app::rename_tab(viewer, cx))),
    },
    Command {
        name: |_| Text::NotInGit,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Chat, 4),
        can_use: |_| false,
        does: Does::Tell(|now| now.not_in_git.is_some()),
    },
    Command {
        name: |_| Text::NewWorktreeEllipsis,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Chat, 4),
        can_use: |now| now.sees_chats() && now.chats.can_branch,
        does: run::<NewWorktree>(|cx| {
            app::on_front(cx, |viewer, _, cx| app::new_worktree(viewer, cx))
        }),
    },
    Command {
        name: |_| Text::CloseTabEllipsis,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Chat, 4),
        can_use: |now| now.sees_chats() && now.chats.can_change_tab(),
        does: run::<CloseTab>(|cx| app::on_front(cx, |viewer, _, cx| app::close_tab(viewer, cx))),
    },
    Command {
        name: |_| Text::WorkspaceNamed,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Chat, 5),
        can_use: |_| false,
        does: Does::Tell(|now| now.workspace.is_some()),
    },
    Command {
        name: |now| now.chats.workspaces_told(),
        keys: Keys::NONE,
        place: Place::new(TopMenu::Chat, 5),
        can_use: |_| false,
        does: Does::Tell(|now| now.workspace.is_some() && now.chats.workspace_blocked.is_some()),
    },
    Command {
        name: |_| Text::RenameWorkspaceEllipsis,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Chat, 5),
        can_use: Now::can_change_workspace,
        does: run::<RenameWorkspace>(|cx| {
            app::on_front(cx, |viewer, _, cx| app::rename_workspace(viewer, cx))
        }),
    },
    Command {
        name: |_| Text::CloseWorkspaceEllipsis,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Chat, 5),
        can_use: Now::can_change_workspace,
        does: run::<CloseWorkspace>(|cx| {
            app::on_front(cx, |viewer, _, cx| app::close_workspace(viewer, cx))
        }),
    },
    Command {
        name: |_| Text::Minimize,
        keys: Keys::new(&["cmd-m"], &[]),
        place: Place::new(TopMenu::Window, 0),
        can_use: Now::sees_chats,
        does: run::<Minimize>(|cx| app::on_front(cx, |_, window, _| window.minimize_window())),
    },
    Command {
        name: |_| Text::Zoom,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Window, 0).only_on_mac(),
        can_use: Now::sees_chats,
        does: run::<Zoom>(|cx| app::on_front(cx, |_, window, _| window.zoom_window())),
    },
    Command {
        name: |_| Text::WindowMenu,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Window, 1),
        can_use: |_| true,
        does: Does::ListWindows,
    },
    Command {
        name: |_| Text::BringAllToFront,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Window, 2).only_on_mac(),
        can_use: |_| true,
        does: run::<BringAllToFront>(|cx| cx.defer(app::bring_all_to_front)),
    },
    Command {
        name: |_| Text::PurrdrHelp,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Help, 0).in_window_help(0, 0),
        can_use: |_| true,
        does: run::<OpenHelp>(|cx| cx.open_url(HELP)),
    },
    Command {
        name: |_| Text::ReportProblem,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Help, 0).in_window_help(0, 1),
        can_use: |_| true,
        does: run::<ReportProblem>(|cx| cx.open_url(PROBLEMS)),
    },
];

pub fn listen(cx: &mut App) {
    for command in COMMANDS {
        if let Does::Run { listen, run, .. } = command.does {
            listen(run, cx);
        }
    }
}

pub fn show_menu_bar(language: Language, now: &Now, cx: &mut App) {
    if !habits(cx).menu_in_window {
        cx.set_menus(menu_bar(language, now));
    }
}

pub fn menu_bar(language: Language, now: &Now) -> Vec<Menu> {
    let menus = TopMenu::ALL.into_iter();
    let menus = menus.map(|menu| menu.filled(language, now));
    menus.collect()
}

const CHAT_IN_WINDOW: (u8, u8) = (1, 1);
const WINDOWS_IN_WINDOW: (u8, u8) = (3, 1);
const HELP_IN_WINDOW: (u8, u8) = (4, 0);

pub enum Opens {
    Action(Box<dyn Action>),
    Choice {
        action: Box<dyn Action>,
        is_chosen: bool,
    },
    Menu(Rc<[WindowMenuItem]>),
    Nothing,
}

pub struct WindowMenuItem {
    pub name: SharedString,
    pub opens: Opens,
    pub usable: bool,
    pub starts_group: bool,
}

pub fn window_menu(language: Language, now: &Now) -> Rc<[WindowMenuItem]> {
    let mut items = placed(language, now, |place| place.in_window);
    let chat = placed(language, now, |place| {
        let usual = (place.menu == TopMenu::Chat).then_some((place.group, 0));
        place.in_window_chat.or(usual)
    });
    let windows = placed(language, now, |place| {
        (place.menu == TopMenu::Window && !place.only_on_mac).then_some((place.group, 0))
    });
    let help = placed(language, now, |place| place.in_window_help);
    let menus = [
        (CHAT_IN_WINDOW, TopMenu::Chat, chat),
        (WINDOWS_IN_WINDOW, TopMenu::Window, windows),
        (HELP_IN_WINDOW, TopMenu::Help, help),
    ];
    items.extend(menus.map(|(place, menu, inside)| {
        let menu = WindowMenuItem {
            name: menu.name(language).into(),
            opens: Opens::Menu(in_order(inside)),
            usable: true,
            starts_group: false,
        };
        (place, menu)
    }));
    in_order(items)
}

type Placed = ((u8, u8), WindowMenuItem);

fn placed(language: Language, now: &Now, find: fn(&Place) -> Option<(u8, u8)>) -> Vec<Placed> {
    let items = COMMANDS.iter().filter(|command| command.is_shown(now));
    let items = items.filter_map(|command| {
        let place = find(&command.place)?;
        let items = command.window_menu_items(language, now);
        Some(items.into_iter().map(move |item| (place, item)))
    });
    let items = items.flatten();
    items.collect()
}

fn in_order(mut items: Vec<Placed>) -> Rc<[WindowMenuItem]> {
    items.sort_by_key(|(place, _)| *place);
    let mut last = None;
    let items = items.into_iter().map(|((group, _), item)| WindowMenuItem {
        starts_group: last.replace(group).is_some_and(|last| last != group),
        ..item
    });
    items.collect()
}
