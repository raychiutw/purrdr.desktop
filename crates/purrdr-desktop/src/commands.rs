use std::rc::Rc;

use gpui_kit::component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
use gpui_kit::{
    Action, App, Context, KeyBinding, Menu, MenuItem, NoAction, OsAction, SharedString,
    SystemMenuType, Window, actions,
};
use purrdr_desktop_core::{
    Action as CoreAction, AgentRun, Blocked, ChatKey, ChatWindow, Content, FilesWindow, HostId,
    HostPart, Language, NewItem, NewItems, ReviewAct, ShellAct, State, Step, TaskId,
    TerminalTextSize, Text, TextChange, TextSize, Viewer,
};

use crate::agents_view::name;
use crate::app;
use crate::arrangement::{Arrangement, ArrangementChoice};
use crate::files_window::FilesWindowView;
use crate::new_items_menu;
use crate::parts::Words;
use crate::system::{System, habits};
use crate::text_editor_view::TextEditorView;
use crate::web_pages::{self, SUPPORT};
use crate::work_windows::{self, WorkWindow};

actions!(
    purrdr,
    [
        AddHost,
        BiggerTerminalText,
        AttachFiles,
        BringAllToFront,
        CheckForUpdates,
        ChooseTerminalColors,
        CloseTab,
        CloseWindow,
        CloseWorkspace,
        CopyFilePath,
        CopyFiles,
        DefaultTerminalText,
        DeleteFiles,
        DownloadFiles,
        DefaultTextSize,
        Find,
        FindNext,
        FindPrevious,
        CommentOnLine,
        ContactSupport,
        ExportLog,
        FullScreen,
        GoBack,
        GoForward,
        GoUp,
        HideOthers,
        HidePurrdr,
        LargerText,
        ListComments,
        MarkUnread,
        Minimize,
        MoveFiles,
        NewChat,
        NewFolder,
        NewWorktree,
        NextChange,
        NextChat,
        NextFile,
        NextNeedingYou,
        OpenAbout,
        OpenFile,
        OpenFirstFiles,
        OpenHelp,
        OpenHosts,
        OpenInNewWindow,
        OpenSettings,
        PreviousChange,
        PreviousChat,
        QuickLookSelected,
        PreviousFile,
        Quit,
        Reload,
        RenameFile,
        ReloadChanges,
        RenameTab,
        RenameWorkspace,
        ReportProblem,
        SaveText,
        SaveTextAs,
        SearchChats,
        SearchFiles,
        SeeAllowedFolders,
        ShowAll,
        ShowLayout,
        SmallerTerminalText,
        SmallerText,
        ToggleChatPanel,
        ToggleMute,
        TogglePin,
        ToggleSidebar,
        ToggleTerminal,
        UploadFiles,
        Zoom,
    ]
);

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = purrdr, no_json)]
pub struct Arrange(pub CoreAction);

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = purrdr, no_json)]
pub struct AskToStop(pub Option<TaskId>);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AgentsToStop {
    pub agents: Vec<(TaskId, String)>,
    pub can_stop_all: bool,
}

impl AgentsToStop {
    pub fn seen_by(viewer: &Viewer, state: &State) -> Self {
        let work = state.view(viewer).map(|view| &view.background);
        let Some(work) = work.filter(|work| work.may_stop()) else {
            return Self::default();
        };
        let words = Words(state.language);
        let agents = work.agents.iter().filter(|_| work.can_stop_one);
        let agents = agents.filter(|agent| agent.run == AgentRun::Running);
        let agents = agents.filter_map(|agent| Some((agent.task.clone()?, name(agent, &words))));
        Self {
            agents: agents.collect(),
            can_stop_all: work.can_stop_all,
        }
    }

    fn choices(&self, language: Language, system: System) -> Vec<(SharedString, AskToStop)> {
        let written = |text| system.writes(text, language);
        let one = self.agents.iter().map(|(task, name)| {
            let text = written(Text::StopNamedEllipsis).replace("{name}", name);
            (text.into(), AskToStop(Some(task.clone())))
        });
        let all = self
            .can_stop_all
            .then(|| (written(Text::StopAllAgents).into(), AskToStop(None)));
        one.chain(all).collect()
    }
}

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = purrdr, no_json)]
pub struct NewOf(pub NewItem);

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = purrdr, no_json)]
pub struct OpenHostPage {
    pub host: HostId,
    pub part: Option<HostPart>,
}

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = purrdr, no_json)]
pub struct ShowWindow(pub Viewer);

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = purrdr, no_json)]
pub struct ShowWork(pub WorkWindow);

#[derive(Clone, Debug, PartialEq)]
pub struct WorkHost {
    pub id: HostId,
    pub name: SharedString,
    pub is_reached: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OpenWork {
    pub which: WorkWindow,
    pub name: SharedString,
    pub is_in_front: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FilesNow {
    pub is_allowed: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub can_go_up: bool,
    pub selected: usize,
    pub can_quick_look: bool,
    pub can_download: bool,
    pub can_change: bool,
    pub can_upload: bool,
    pub is_read_only: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Work {
    pub hosts: Vec<WorkHost>,
    pub windows: Vec<OpenWork>,
    pub files: Option<FilesNow>,
    pub can_save: Option<bool>,
    pub terminal_text: Option<TerminalTextSize>,
}

impl FilesNow {
    fn of(shown: &FilesWindow) -> Self {
        Self {
            is_allowed: shown.is_allowed,
            can_go_back: shown.is_allowed && shown.can_go_back,
            can_go_forward: shown.is_allowed && shown.can_go_forward,
            can_go_up: shown.is_allowed && shown.can_go_up,
            selected: shown.selected_items().len(),
            can_quick_look: shown.can_quick_look(),
            can_download: shown.can_download(),
            can_change: shown.can_change(),
            can_upload: shown.can_upload(),
            is_read_only: shown.is_allowed && shown.is_read_only,
        }
    }
}

impl Work {
    pub fn of(state: &State, viewer: Option<&Viewer>, in_front: Option<&WorkWindow>) -> Self {
        let hosts = state.hosts.iter().map(|host| WorkHost {
            id: host.id.clone(),
            name: host.name.clone().into(),
            is_reached: host.is_reached,
        });
        let windows = WorkWindow::all(state).into_iter().filter_map(|which| {
            Some(OpenWork {
                name: which.name(state)?.into(),
                is_in_front: in_front == Some(&which),
                which,
            })
        });
        let files = match in_front {
            Some(WorkWindow::Files(host)) => state.files_window(host).map(FilesNow::of),
            _ => None,
        };
        let can_save = match in_front {
            Some(WorkWindow::Editor(id)) => state.editor(*id).map(|editor| editor.can_save()),
            _ => None,
        };
        let shell = match in_front {
            Some(WorkWindow::Shell(key)) => Some(Viewer::Shell(key.clone())),
            _ => None,
        };
        let view = viewer.or(shell.as_ref()).and_then(|seen| state.view(seen));
        let sees_terminal = view.is_some_and(|view| view.terminal.is_some());
        Self {
            hosts: hosts.collect(),
            windows: windows.collect(),
            files,
            can_save,
            terminal_text: sees_terminal.then_some(state.terminal_text),
        }
    }
}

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
    Go,
    Chat,
    Window,
    Help,
}

impl TopMenu {
    const ALL: [Self; 8] = [
        Self::Purrdr,
        Self::File,
        Self::Edit,
        Self::View,
        Self::Go,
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
            Self::Go => Text::GoMenu,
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
        let commands: Vec<_> = commands.filter(|command| command.is_shown(now)).collect();
        for together in commands.chunk_by(|one, other| one.is_beside_in_submenu(other)) {
            let last = group.replace(together[0].place.group);
            if last.is_some_and(|last| last != together[0].place.group) {
                items.push(MenuItem::separator());
            }
            match together[0].place.inside {
                Some((name, _)) => items.push(submenu(name, together, language, now)),
                None => items.extend(together.iter().flat_map(|it| it.menu_items(language, now))),
            }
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
    shown_if: Option<fn(&Now) -> bool>,
    inside: Option<(Text, u8)>,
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
            shown_if: None,
            inside: None,
        }
    }

    const fn inside(self, submenu: Text, group: u8) -> Self {
        Self {
            inside: Some((submenu, group)),
            ..self
        }
    }

    const fn only_on_mac(self) -> Self {
        Self {
            only_on_mac: true,
            ..self
        }
    }

    const fn shown_if(self, is_shown: fn(&Now) -> bool) -> Self {
        Self {
            shown_if: Some(is_shown),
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
    Files,
    Editor,
    Shell,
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
    pub shows_conversation: bool,
    pub tabs_blocked: Option<Blocked>,
    pub is_only_a_terminal: bool,
    pub workspace_blocked: Option<Blocked>,
    pub can_open_window: bool,
    pub can_show_layout: bool,
    pub can_branch: bool,
    pub has_hits: bool,
    pub is_covered: bool,
    pub text_size: TextSize,
    pub can_attach: bool,
    pub panel: Option<bool>,
    pub can_reload_changes: bool,
    pub can_step_file: (bool, bool),
    pub can_step_change: bool,
    pub can_comment: bool,
    pub can_list_comments: bool,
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
        let chat = match (viewer, state.content()) {
            (Viewer::Main, Content::Chat(chat)) => Some(chat),
            (Viewer::Main, _) => None,
            (Viewer::Window(_) | Viewer::Shell(_), _) => selected,
        };
        let view = state.view(viewer);
        let in_terminal = view.is_some_and(|view| view.terminal.is_some());
        let diff = state.open_diff().filter(|_| *viewer == Viewer::Main);
        Self {
            any: state.has_chats(),
            any_needs_you: state.next_needing_you().is_some(),
            selected: selected.is_some(),
            selected_is_pinned: selected.is_some_and(|chat| state.is_pinned(&chat.key)),
            selected_is_muted: selected.is_some_and(|chat| state.is_muted(&chat.key)),
            can_mark_unread: selected.is_some_and(|chat| state.can_mark_unread(&chat.key)),
            in_terminal: chat
                .filter(|chat| in_terminal || chat.abilities.opens_terminal)
                .map(|_| in_terminal),
            shows_conversation: chat.is_some() && !in_terminal,
            tabs_blocked: tab.and_then(|tab| state.tabs_blocked(tab)),
            is_only_a_terminal: *viewer == Viewer::Main
                && matches!(state.content(), Content::Terminal(_)),
            workspace_blocked: tab.and_then(|tab| state.workspace_blocked(tab)),
            can_open_window: *viewer == Viewer::Main
                && selected.is_some_and(|chat| state.is_open(&chat.key)),
            can_show_layout: match (viewer, state.content()) {
                (Viewer::Main, Content::Terminal(_)) => state.terminal_tab().is_some(),
                _ => chat.is_some_and(|chat| chat.abilities.has_tab && state.is_open(&chat.key)),
            },
            can_attach: selected.is_some()
                && state
                    .view(viewer)
                    .is_some_and(|view| view.terminal.is_none() && view.composer.can_attach()),
            can_branch: tab.is_some_and(|tab| {
                state.tabs_blocked(tab).is_none() && state.workspace_not_in_git(tab).is_none()
            }),
            has_hits: view
                .and_then(|view| view.conversation.finding())
                .is_some_and(|finding| finding.count() > 0),
            is_covered: diff.is_some() || view.is_some_and(|view| view.page().is_some()),
            text_size: state.text_size,
            panel: (*viewer == Viewer::Main && state.has_panel()).then(|| state.panel_is_open()),
            can_reload_changes: *viewer == Viewer::Main && state.can_reload_changes(),
            can_step_file: diff.map_or((false, false), |it| (it.has_previous, it.has_next)),
            can_step_change: diff.is_some_and(|diff| diff.at.is_some()),
            can_comment: diff.is_some_and(|diff| !diff.diff.rows().is_empty())
                && state.review().may_write(),
            can_list_comments: *viewer == Viewer::Main && state.review().may_list(),
        }
    }

    pub fn in_conversation(self) -> bool {
        self.shows_conversation
    }

    pub fn can_find(self) -> bool {
        self.in_conversation() && !self.is_covered
    }

    pub fn terminal(self) -> Text {
        if self.in_terminal == Some(true) {
            Text::ShowConversation
        } else {
            Text::ShowTerminal
        }
    }

    pub fn panel(self) -> Text {
        if self.panel == Some(true) {
            Text::HideChatPanel
        } else {
            Text::ShowChatPanel
        }
    }

    fn can_change_tab(self) -> bool {
        self.selected && self.tabs_blocked.is_none()
    }

    fn tells_about_tabs(self) -> bool {
        self.tabs_blocked.is_some() || self.is_only_a_terminal
    }

    fn tabs_told(self) -> Text {
        self.tabs_blocked
            .map_or(Text::TerminalTabsStay, why_tabs_stay)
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
        Blocked::ChatClosed | Blocked::NotOffered | Blocked::Source(_) => Text::CannotChangeTabs,
    }
}

pub fn why_workspaces_stay(blocked: Blocked) -> Text {
    match blocked {
        Blocked::ReadOnly => Text::TabsOnlyWatched,
        Blocked::HostTooOld => Text::UpdateToManageWorkspaces,
        Blocked::Herdr => Text::HerdrToManageWorkspaces,
        Blocked::Offline => Text::ReconnectToManageWorkspaces,
        Blocked::ChatClosed | Blocked::NotOffered | Blocked::Source(_) => {
            Text::CannotChangeWorkspace
        }
    }
}

pub fn tab_seen_by<'a>(viewer: &Viewer, state: &'a State) -> Option<&'a ChatKey> {
    match viewer {
        Viewer::Main => state.tab_in_front(),
        Viewer::Window(_) | Viewer::Shell(_) => state.chat_in(viewer).map(|chat| &chat.key),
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
    pub work: Work,
    pub agents: AgentsToStop,
    pub new_items: NewItems,
}

impl Now {
    fn new_chat(&self) -> Text {
        new_items_menu::name(&self.new_items.first)
    }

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

    fn can_fill_screen(&self) -> bool {
        !matches!(self.in_front, InFront::Settings | InFront::Nothing)
    }

    fn files(&self) -> FilesNow {
        self.work.files.unwrap_or_default()
    }

    fn in_files(&self) -> bool {
        self.work.files.is_some_and(|files| files.is_allowed)
    }

    fn in_editor(&self) -> bool {
        self.work.can_save.is_some()
    }

    fn sees_terminal(&self) -> bool {
        self.work.terminal_text.is_some()
    }

    fn can_step_text(&self, step: Step) -> bool {
        let size = self.work.terminal_text;
        size.is_some_and(|size| size.can_step(step))
    }

    fn on_system(&self, on_mac: Text, off_mac: Text) -> Text {
        match self.system {
            System::Mac => on_mac,
            System::Windows | System::Linux => off_mac,
        }
    }

    fn in_conversation(&self) -> bool {
        self.sees_chats() && self.chats.in_conversation()
    }

    fn can_find(&self) -> bool {
        self.sees_chats() && self.chats.can_find()
    }

    fn can_step_between_hits(&self) -> bool {
        self.can_find() && self.chats.has_hits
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
    OnHost(fn(&WorkHost, bool) -> Box<dyn Action>),
    Open(TopMenu),
    Services,
    Tell(fn(&Now) -> bool),
    ListWindows,
    ListNew,
    StopAgents,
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

fn files_of(host: &WorkHost, is_first: bool) -> Box<dyn Action> {
    if is_first {
        Box::new(OpenFirstFiles)
    } else {
        Box::new(Arrange(CoreAction::OpenFiles(host.id.clone())))
    }
}

fn shell_on(host: &WorkHost, _: bool) -> Box<dyn Action> {
    let open = CoreAction::OnShell(host.id.clone(), ShellAct::Open);
    Box::new(Arrange(open))
}

type FilesDo = fn(&mut FilesWindowView, &mut Window, &mut Context<FilesWindowView>);
type EditorDo = fn(&mut TextEditorView, &mut Window, &mut Context<TextEditorView>);

fn in_files(cx: &mut App, action: FilesDo) {
    work_windows::on_files(cx, action);
}

fn in_editor(cx: &mut App, action: EditorDo) {
    work_windows::on_editor(cx, action);
}

fn on_hosts(
    now: &Now,
    language: Language,
    action: fn(&WorkHost, bool) -> Box<dyn Action>,
) -> impl Iterator<Item = (SharedString, Box<dyn Action>, bool)> {
    let first = now.work.hosts.iter().position(|host| host.is_reached);
    let hosts = now.work.hosts.iter().enumerate();
    hosts.map(move |(place, host)| {
        let name = if host.is_reached {
            host.name.clone()
        } else {
            Words(language)
                .about(Text::HostOfflineInMenu, &host.name)
                .into()
        };
        (name, action(host, first == Some(place)), host.is_reached)
    })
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
    fn is_beside_in_submenu(&self, other: &Self) -> bool {
        let name = |command: &Self| command.place.inside.map(|(name, _)| name);
        name(self).is_some() && name(self) == name(other)
    }

    pub fn name(&self, now: &Now) -> Text {
        (self.name)(now)
    }

    pub fn action(&self) -> Option<Box<dyn Action>> {
        match self.does {
            Does::Run { action, .. } | Does::Edit(action, _) => Some(action()),
            Does::Arrange(_)
            | Does::OnHost(_)
            | Does::Open(_)
            | Does::Services
            | Does::Tell(_)
            | Does::ListWindows
            | Does::ListNew
            | Does::StopAgents => None,
        }
    }

    fn is_shown(&self, now: &Now) -> bool {
        if self.place.shown_if.is_some_and(|is_shown| !is_shown(now)) {
            return false;
        }
        match self.does {
            Does::Tell(is_shown) => is_shown(now),
            Does::Arrange(choices) => !choices(&now.arrangement, Language::English).is_empty(),
            Does::StopAgents => now.agents != AgentsToStop::default(),
            Does::ListNew => !now.new_items.opens_at_once(),
            _ => true,
        }
    }

    pub fn key_bindings(&self, system: System) -> Vec<KeyBinding> {
        match self.does {
            Does::Run { bind, .. } => self.keys.on(system).iter().map(|keys| bind(keys)).collect(),
            Does::Edit(..)
            | Does::Arrange(_)
            | Does::OnHost(_)
            | Does::Open(_)
            | Does::Services
            | Does::Tell(_)
            | Does::ListWindows
            | Does::ListNew
            | Does::StopAgents => Vec::new(),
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
            Does::OnHost(action) => {
                let hosts = on_hosts(now, language, action);
                let hosts = hosts.map(|(name, action, usable)| WindowMenuItem {
                    name,
                    opens: Opens::Action(action),
                    usable,
                    starts_group: false,
                });
                return Some(Opens::Menu(hosts.collect()));
            }
            Does::Tell(_) => return Some(Opens::Nothing),
            Does::StopAgents => {
                let choices = now.agents.choices(language, now.system).into_iter();
                let choices = choices.map(|(name, action)| WindowMenuItem {
                    name,
                    opens: Opens::Action(Box::new(action)),
                    usable: true,
                    starts_group: false,
                });
                return Some(Opens::Menu(choices.collect()));
            }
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
        if matches!(self.does, Does::ListNew) {
            return new_items_menu::after_first(&now.new_items, now.system, language);
        }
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
        let work = now.work.windows.iter().map(|window| MenuItem::Action {
            name: window.name.clone(),
            action: Box::new(ShowWork(window.which.clone())),
            os_action: None,
            checked: window.is_in_front,
            disabled: false,
        });
        windows.chain(work).collect()
    }

    fn window_menu_items(&self, language: Language, now: &Now) -> Vec<WindowMenuItem> {
        if matches!(self.does, Does::ListNew) {
            return new_items_menu::in_window(&now.new_items, now.system, language);
        }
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
        let work = now.work.windows.iter().map(|window| WindowMenuItem {
            name: window.name.clone(),
            opens: Opens::Choice {
                action: Box::new(ShowWork(window.which.clone())),
                is_chosen: window.is_in_front,
            },
            usable: true,
            starts_group: false,
        });
        windows.chain(work).collect()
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
            Does::OnHost(action) => {
                let hosts = on_hosts(now, language, action);
                let hosts = hosts.map(|(name, action, usable)| MenuItem::Action {
                    name,
                    action,
                    os_action: None,
                    checked: false,
                    disabled: !usable,
                });
                let menu = Menu::new(name).items(hosts);
                return MenuItem::submenu(menu.disabled(!(self.can_use)(now)));
            }
            Does::StopAgents => {
                let choices = now.agents.choices(language, now.system).into_iter();
                let choices = choices.map(|(name, action)| MenuItem::Action {
                    name,
                    action: Box::new(action),
                    os_action: None,
                    checked: false,
                    disabled: false,
                });
                return MenuItem::submenu(Menu::new(name).items(choices));
            }
            Does::Tell(_) | Does::ListWindows | Does::ListNew => {
                (Box::new(NoAction) as Box<dyn Action>, None)
            }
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
        place: Place::new(TopMenu::Purrdr, 0).in_window_help(2, 0),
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
        name: Now::new_chat,
        keys: Keys::new(&["cmd-n"], &["ctrl-n"]),
        place: Place::new(TopMenu::File, 0).in_window(0, 0),
        can_use: Now::has_hosts,
        does: run::<NewChat>(|cx| cx.defer(app::new_chat)),
    },
    Command {
        name: |_| Text::NewMenu,
        keys: Keys::NONE,
        place: Place::new(TopMenu::File, 0)
            .in_window(0, 0)
            .shown_if(Now::has_hosts),
        can_use: Now::has_hosts,
        does: Does::ListNew,
    },
    Command {
        name: |_| Text::AddHostEllipsis,
        keys: Keys::new(&["shift-cmd-n"], &["ctrl-shift-n"]),
        place: Place::new(TopMenu::File, 1).in_window(0, 1),
        can_use: |_| true,
        does: run::<AddHost>(|cx| cx.defer(app::add_host)),
    },
    Command {
        name: |now| now.on_system(Text::OpenFilesWindow, Text::OpenFilesWindowOffMac),
        keys: Keys::NONE,
        place: Place::new(TopMenu::File, 2).in_window(0, 2),
        can_use: Now::has_hosts,
        does: Does::OnHost(files_of),
    },
    Command {
        name: |now| now.on_system(Text::OpenLoginShell, Text::OpenLoginShellOffMac),
        keys: Keys::NONE,
        place: Place::new(TopMenu::File, 2).in_window(0, 3),
        can_use: Now::has_hosts,
        does: Does::OnHost(shell_on),
    },
    Command {
        name: |now| now.on_system(Text::OpenFile, Text::OpenFileOffMac),
        keys: Keys::NONE,
        place: Place::new(TopMenu::File, 3).shown_if(Now::in_files),
        can_use: |now| now.files().selected > 0,
        does: run::<OpenFile>(|cx| in_files(cx, FilesWindowView::open)),
    },
    Command {
        name: |_| Text::QuickLook,
        keys: Keys::NONE,
        place: Place::new(TopMenu::File, 3).shown_if(Now::in_files),
        can_use: |now| now.files().can_quick_look,
        does: run::<QuickLookSelected>(|cx| in_files(cx, FilesWindowView::look)),
    },
    Command {
        name: |_| Text::DownloadEllipsis,
        keys: Keys::NONE,
        place: Place::new(TopMenu::File, 3).shown_if(Now::in_files),
        can_use: |now| now.files().can_download,
        does: run::<DownloadFiles>(|cx| in_files(cx, FilesWindowView::download)),
    },
    Command {
        name: |_| Text::ReadOnlyInFilesMenu,
        keys: Keys::NONE,
        place: Place::new(TopMenu::File, 4).shown_if(Now::in_files),
        can_use: |_| false,
        does: Does::Tell(|now| now.files().is_read_only),
    },
    Command {
        name: |_| Text::NewFolder,
        keys: Keys::NONE,
        place: Place::new(TopMenu::File, 4).shown_if(Now::in_files),
        can_use: |now| now.files().can_change,
        does: run::<NewFolder>(|cx| in_files(cx, FilesWindowView::new_folder)),
    },
    Command {
        name: |_| Text::UploadEllipsis,
        keys: Keys::NONE,
        place: Place::new(TopMenu::File, 4).shown_if(Now::in_files),
        can_use: |now| now.files().can_upload,
        does: run::<UploadFiles>(|cx| in_files(cx, FilesWindowView::upload)),
    },
    Command {
        name: |_| Text::MoveToEllipsis,
        keys: Keys::NONE,
        place: Place::new(TopMenu::File, 4).shown_if(Now::in_files),
        can_use: |now| now.files().can_change && now.files().selected > 0,
        does: run::<MoveFiles>(|cx| in_files(cx, FilesWindowView::move_to)),
    },
    Command {
        name: |_| Text::CopyToEllipsis,
        keys: Keys::NONE,
        place: Place::new(TopMenu::File, 4).shown_if(Now::in_files),
        can_use: |now| now.files().can_change && now.files().selected > 0,
        does: run::<CopyFiles>(|cx| in_files(cx, FilesWindowView::copy_to)),
    },
    Command {
        name: |_| Text::Rename,
        keys: Keys::NONE,
        place: Place::new(TopMenu::File, 4).shown_if(Now::in_files),
        can_use: |now| now.files().can_change && now.files().selected == 1,
        does: run::<RenameFile>(|cx| in_files(cx, FilesWindowView::rename)),
    },
    Command {
        name: |_| Text::DeleteEllipsis,
        keys: Keys::NONE,
        place: Place::new(TopMenu::File, 4).shown_if(Now::in_files),
        can_use: |now| now.files().can_change && now.files().selected > 0,
        does: run::<DeleteFiles>(|cx| in_files(cx, FilesWindowView::delete)),
    },
    Command {
        name: |_| Text::Save,
        keys: Keys::NONE,
        place: Place::new(TopMenu::File, 3).shown_if(Now::in_editor),
        can_use: |now| now.work.can_save == Some(true),
        does: run::<SaveText>(|cx| in_editor(cx, TextEditorView::save)),
    },
    Command {
        name: |_| Text::SaveTextAsEllipsis,
        keys: Keys::NONE,
        place: Place::new(TopMenu::File, 3).shown_if(Now::in_editor),
        can_use: Now::in_editor,
        does: run::<SaveTextAs>(|cx| in_editor(cx, TextEditorView::save_as)),
    },
    Command {
        name: |_| Text::CloseWindow,
        keys: Keys::new(&["cmd-w"], &["ctrl-shift-w", "alt-f4"]),
        place: Place::new(TopMenu::File, 6),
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
        name: |_| Text::CopyPath,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Edit, 1).shown_if(Now::in_files),
        can_use: |now| now.files().selected > 0,
        does: run::<CopyFilePath>(|cx| in_files(cx, FilesWindowView::copy_path)),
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
        can_use: Now::can_find,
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
        name: |now| now.chats.panel(),
        keys: Keys::new(&["alt-cmd-i"], &["ctrl-shift-i"]),
        place: Place::new(TopMenu::View, 0).in_window(1, 2),
        can_use: |now| now.in_main() && now.chats.panel.is_some(),
        does: run::<ToggleChatPanel>(|cx| cx.defer(app::toggle_chat_panel)),
    },
    Command {
        name: |_| Text::Reload,
        keys: Keys::new(&["cmd-r"], &["ctrl-r", "f5"]),
        place: Place::new(TopMenu::View, 1).in_window(1, 3),
        can_use: |now| now.can_reload && now.in_a_window(),
        does: run::<Reload>(|cx| cx.defer(app::reload)),
    },
    Command {
        name: |_| Text::LargerText,
        keys: Keys::new(&["cmd-+", "cmd-="], &["ctrl-+", "ctrl-="]),
        place: Place::new(TopMenu::View, 2).in_window(1, 4),
        can_use: |now| now.can_resize(TextChange::Larger),
        does: run::<LargerText>(|cx| app::resize_text(TextChange::Larger, cx)),
    },
    Command {
        name: |_| Text::SmallerText,
        keys: Keys::new(&["cmd--"], &["ctrl--"]),
        place: Place::new(TopMenu::View, 2).in_window(1, 5),
        can_use: |now| now.can_resize(TextChange::Smaller),
        does: run::<SmallerText>(|cx| app::resize_text(TextChange::Smaller, cx)),
    },
    Command {
        name: |_| Text::DefaultTextSize,
        keys: Keys::new(&["cmd-0"], &["ctrl-0"]),
        place: Place::new(TopMenu::View, 2).in_window(1, 6),
        can_use: |now| now.can_resize(TextChange::Default),
        does: run::<DefaultTextSize>(|cx| app::resize_text(TextChange::Default, cx)),
    },
    Command {
        name: |_| Text::ShowHost,
        keys: Keys::NONE,
        place: Place::new(TopMenu::View, 3).in_window(1, 8),
        can_use: Now::has_hosts,
        does: Does::Arrange(Arrangement::hosts),
    },
    Command {
        name: |_| Text::SortBy,
        keys: Keys::NONE,
        place: Place::new(TopMenu::View, 3).in_window(1, 7),
        can_use: Now::has_hosts,
        does: Does::Arrange(Arrangement::sorts),
    },
    Command {
        name: |_| Text::BiggerTerminalText,
        keys: Keys::NONE,
        place: Place::new(TopMenu::View, 4)
            .shown_if(Now::sees_terminal)
            .in_window(2, 0),
        can_use: |now| now.can_step_text(Step::Next),
        does: run::<BiggerTerminalText>(|cx| {
            app::apply_later(CoreAction::StepTerminalText(Step::Next), cx);
        }),
    },
    Command {
        name: |_| Text::SmallerTerminalText,
        keys: Keys::NONE,
        place: Place::new(TopMenu::View, 4)
            .shown_if(Now::sees_terminal)
            .in_window(2, 1),
        can_use: |now| now.can_step_text(Step::Previous),
        does: run::<SmallerTerminalText>(|cx| {
            app::apply_later(CoreAction::StepTerminalText(Step::Previous), cx);
        }),
    },
    Command {
        name: |_| Text::DefaultTerminalSize,
        keys: Keys::NONE,
        place: Place::new(TopMenu::View, 4)
            .shown_if(Now::sees_terminal)
            .in_window(2, 2),
        can_use: |now| {
            now.work
                .terminal_text
                .is_some_and(|size| size != TerminalTextSize::default())
        },
        does: run::<DefaultTerminalText>(|cx| {
            app::apply_later(CoreAction::ResetTerminalText, cx);
        }),
    },
    Command {
        name: |_| Text::TerminalColorsEllipsis,
        keys: Keys::NONE,
        place: Place::new(TopMenu::View, 5)
            .shown_if(Now::sees_terminal)
            .in_window(2, 3),
        can_use: Now::sees_terminal,
        does: run::<ChooseTerminalColors>(|cx| cx.defer(app::choose_terminal_colors)),
    },
    Command {
        name: |now| now.view.full_screen(),
        keys: Keys::new(&["ctrl-cmd-f"], &["f11"]),
        place: Place::new(TopMenu::View, 6).in_window(3, 0),
        can_use: Now::can_fill_screen,
        does: run::<FullScreen>(|cx| app::on_front_window(cx, |window| window.toggle_fullscreen())),
    },
    Command {
        name: |_| Text::Back,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Go, 0),
        can_use: |now| now.files().can_go_back,
        does: run::<GoBack>(|cx| in_files(cx, FilesWindowView::back)),
    },
    Command {
        name: |_| Text::GoForward,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Go, 0),
        can_use: |now| now.files().can_go_forward,
        does: run::<GoForward>(|cx| in_files(cx, FilesWindowView::forward)),
    },
    Command {
        name: |_| Text::UpFolder,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Go, 0),
        can_use: |now| now.files().can_go_up,
        does: run::<GoUp>(|cx| in_files(cx, FilesWindowView::up)),
    },
    Command {
        name: |_| Text::AllowedFoldersEllipsis,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Go, 1),
        can_use: Now::in_files,
        does: run::<SeeAllowedFolders>(|cx| in_files(cx, FilesWindowView::see_allowed_folders)),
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
        name: |_| Text::AttachFiles,
        keys: Keys::new(&["shift-cmd-a"], &["ctrl-shift-a"]),
        place: Place::new(TopMenu::Chat, 2),
        can_use: |now| now.sees_chats() && now.chats.can_attach,
        does: run::<AttachFiles>(|cx| {
            app::on_front(cx, |viewer, _, cx| app::attach_files(viewer, cx));
        }),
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
        name: |_| Text::ReloadChanges,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Chat, 2).inside(Text::Changes, 0),
        can_use: |now| now.in_main() && now.chats.can_reload_changes,
        does: run::<ReloadChanges>(|cx| app::apply_later(CoreAction::ReloadChanges, cx)),
    },
    Command {
        name: |_| Text::NextFile,
        keys: Keys::new(&["alt-cmd-down"], &["ctrl-pagedown"]),
        place: Place::new(TopMenu::Chat, 2).inside(Text::Changes, 1),
        can_use: |now| now.in_main() && now.chats.can_step_file.1,
        does: run::<NextFile>(|cx| app::apply_later(CoreAction::StepFile(Step::Next), cx)),
    },
    Command {
        name: |_| Text::PreviousFile,
        keys: Keys::new(&["alt-cmd-up"], &["ctrl-pageup"]),
        place: Place::new(TopMenu::Chat, 2).inside(Text::Changes, 1),
        can_use: |now| now.in_main() && now.chats.can_step_file.0,
        does: run::<PreviousFile>(|cx| app::apply_later(CoreAction::StepFile(Step::Previous), cx)),
    },
    Command {
        name: |_| Text::NextChange,
        keys: Keys::new(&["ctrl-alt-down"], &["f7"]),
        place: Place::new(TopMenu::Chat, 2).inside(Text::Changes, 1),
        can_use: |now| now.in_main() && now.chats.can_step_change,
        does: run::<NextChange>(|cx| app::apply_later(CoreAction::StepChange(Step::Next), cx)),
    },
    Command {
        name: |_| Text::PreviousChange,
        keys: Keys::new(&["ctrl-alt-up"], &["shift-f7"]),
        place: Place::new(TopMenu::Chat, 2).inside(Text::Changes, 1),
        can_use: |now| now.in_main() && now.chats.can_step_change,
        does: run::<PreviousChange>(|cx| {
            app::apply_later(CoreAction::StepChange(Step::Previous), cx);
        }),
    },
    Command {
        name: |_| Text::CommentOnLineAsk,
        keys: Keys::new(&["shift-cmd-k"], &["ctrl-shift-k"]),
        place: Place::new(TopMenu::Chat, 2).inside(Text::Changes, 2),
        can_use: |now| now.in_main() && now.chats.can_comment,
        does: run::<CommentOnLine>(app::comment_on_line),
    },
    Command {
        name: |_| Text::SendCommentsAsk,
        keys: Keys::new(&["shift-cmd-enter"], &[]),
        place: Place::new(TopMenu::Chat, 2).inside(Text::Changes, 2),
        can_use: |now| now.in_main() && now.chats.can_list_comments,
        does: run::<ListComments>(|cx| {
            app::apply_later(CoreAction::OnReview(ReviewAct::List), cx);
        }),
    },
    Command {
        name: |_| Text::StopBackgroundAgents,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Chat, 2),
        can_use: Now::sees_chats,
        does: Does::StopAgents,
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
        does: Does::Tell(|now| now.chats.tells_about_tabs()),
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
        can_use: Now::can_fill_screen,
        does: run::<Minimize>(|cx| app::on_front_window(cx, |window| window.minimize_window())),
    },
    Command {
        name: |_| Text::Zoom,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Window, 0).only_on_mac(),
        can_use: Now::can_fill_screen,
        does: run::<Zoom>(|cx| app::on_front_window(cx, |window| window.zoom_window())),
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
        name: |now| now.on_system(Text::PurrdrHelpOnMac, Text::PurrdrHelp),
        keys: Keys::new(&["cmd-?"], &[]),
        place: Place::new(TopMenu::Help, 0).in_window_help(0, 0),
        can_use: |_| true,
        does: run::<OpenHelp>(|cx| cx.open_url(HELP)),
    },
    Command {
        name: |_| Text::ContactSupport,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Help, 1).in_window_help(1, 0),
        can_use: |_| true,
        does: run::<ContactSupport>(|cx| web_pages::open(SUPPORT, cx)),
    },
    Command {
        name: |_| Text::ReportProblem,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Help, 1).in_window_help(1, 1),
        can_use: |_| true,
        does: run::<ReportProblem>(|cx| cx.open_url(PROBLEMS)),
    },
    Command {
        name: |_| Text::ExportLogEllipsis,
        keys: Keys::NONE,
        place: Place::new(TopMenu::Help, 1).in_window_help(1, 2),
        can_use: |_| true,
        does: run::<ExportLog>(app::export_diagnostic_log),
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

fn submenu(name: Text, commands: &[&Command], language: Language, now: &Now) -> MenuItem {
    let mut items = Vec::new();
    let mut group = None;
    for command in commands {
        let own = command.place.inside.map(|(_, group)| group);
        if group.replace(own).is_some_and(|last| last != own) {
            items.push(MenuItem::separator());
        }
        items.extend(command.menu_items(language, now));
    }
    MenuItem::submenu(Menu::new(name.in_language(language)).items(items))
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
    let commands = COMMANDS.iter().filter(|command| command.is_shown(now));
    let commands = commands.filter_map(|command| Some((find(&command.place)?, command)));
    let commands: Vec<_> = commands.collect();
    let mut items = Vec::new();
    for together in commands.chunk_by(|(_, one), (_, other)| one.is_beside_in_submenu(other)) {
        let (place, first) = together[0];
        let made = |(place, command): &((u8, u8), &Command)| {
            let items = command.window_menu_items(language, now).into_iter();
            let place = command.place.inside.map_or(*place, |(_, group)| (group, 0));
            items.map(|item| (place, item)).collect::<Vec<_>>()
        };
        let made: Vec<_> = together.iter().flat_map(made).collect();
        match first.place.inside {
            Some((name, _)) => {
                let menu = WindowMenuItem {
                    name: name.in_language(language).into(),
                    opens: Opens::Menu(in_order(made)),
                    usable: true,
                    starts_group: false,
                };
                items.push((place, menu));
            }
            None => items.extend(made),
        }
    }
    items
}

fn in_order(mut items: Vec<Placed>) -> Rc<[WindowMenuItem]> {
    items.sort_by_key(|(place, _)| *place);
    let mut last = None;
    let items = items.into_iter().map(|((group, _), item)| WindowMenuItem {
        starts_group: last.replace(group).is_some_and(|last| last != group) || item.starts_group,
        ..item
    });
    items.collect()
}
