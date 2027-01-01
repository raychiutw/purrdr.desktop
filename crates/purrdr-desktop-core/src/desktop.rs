use std::collections::{HashMap, HashSet};
use std::fmt;
use std::mem::replace;
use std::ops::{Range, RangeInclusive};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};
use purrdr_relay_client::{self as relay, PaneId, PermissionMode, SshDestination, TaskId, Todo};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::adding::{Adding, Attempt, Keeping, KnownMethod, Outcome, Paired, Reached, ToAdd, Way};
use crate::agent_settings::SettingsBook;
use crate::attachments::UploadTrouble;
use crate::away::AWAY;
use crate::background::{self, Background, Reach, WorkClock, handed_off};
use crate::built_in_commands::changes_conversation;
use crate::cause::{Cause, Refusal};
use crate::changes::{ChangesBook, Following};
use crate::chat_panel::{DEFAULT_PANEL_WIDTH, panel_width};
use crate::chat_usage::{self, ContextBook};
use crate::chat_view::{Reloads, Sight};
use crate::chats::{beside, found, merged};
use crate::clean::clean;
use crate::connection_test::{Testing, Then};
use crate::connections::{
    ConnectionId, ConnectionKind, ConnectionMethod, Connections, SignInKey, whole_address,
};
use crate::conversation::{Change, Conversation};
use crate::counterpart::{AgentKind, Counterpart};
use crate::diagnostic_log::DiagnosticLog;
use crate::editing::{Edited, Editing};
use crate::elsewhere::{OtherChats, Said};
use crate::files_windows::FilesWindows;
use crate::force_quit::Now;
use crate::hidden_relays::HiddenRelays;
use crate::host_book::{Heard, Hosts, Line, NotKept};
use crate::host_files::HostFiles;
use crate::host_setup::ToRemoveService;
use crate::host_versions::{NeedsUpdate, VersionGap};
use crate::hosts::host_name;
use crate::mode_check::BETWEEN_READS;
use crate::new_chat::{Arrived, Barrier, Leaving, NewChats};
use crate::new_devices::NewDevices;
use crate::new_in_source::{ArrivedInSource, NewInSources, ToMake};
use crate::notes::{self, Notes};
use crate::notifications::{Notifications, Subject};
use crate::offline::{Offline, Shelved};
use crate::opened_links::{Destination, OpenedLinks, host_called};
use crate::outbox::{InLine, Outbox, Turn};
use crate::pages::{PageRead, ToReadPage};
use crate::pane_layout::terminal_tabs;
use crate::plan_usage::PlanUsages;
use crate::relay_access::{PairingMark, RelayChanged, RelayJoined, ToChangeRelay, ToJoinRelay};
use crate::relay_quota::RelayQuotas;
use crate::relay_upkeep::RelayTended;
use crate::relays::{Joined, KeptRelay, Relays};
use crate::requests::{ChatPlace, Requests};
use crate::review::Reviews;
use crate::runner::{Done, Errand, Hold, Runner, Work};
use crate::secret_check::{Held, ToCheck, secrets_in};
use crate::secrets::SecretStoreFailed;
use crate::service_upkeep::Interrupted;
use crate::services::{Event, Removing, Reporter, StillOnHost};
use crate::settings::{SavedHost, SavedWindow, Settings};
use crate::settings_file::{self, Keeper, Opened};
use crate::shells::Shells;
use crate::slash_menu::{SlashBook, tells_what_a_shell_printed};
use crate::ssh::destination_in;
use crate::tab_changes::{Closed, TabChanges, ToChangeTab};
use crate::tailscale::TailscaleSignIns;
use crate::terminal::{Seat, Target, TerminalLine, TerminalPlace};
use crate::terminal_session::TerminalNews;
use crate::text_editor::TextEditors;
use crate::tools_here::{FirstStep, HostTools, ToolsHere};
use crate::traffic::{TrafficLog, Traffics};
use crate::unread::Unread;
use crate::unsent::{UnsentFile, UnsentTo};
use crate::upkeep::{Tended, Upkeep};
use crate::usage_news::ToldUsage;
use crate::watch::{News, Reader};
use crate::worktrees::Worktrees;
use crate::{
    AddingHost, AgentSettings, AllowedFolders, AppearanceChoice, AttachmentId, BackgroundWork,
    Blocked, Caret, Changes, ChangesTrouble, Chat, ChatKey, ChatSort, ChatStatus, ChatTerminal,
    ChatUsage, ChatView, ChatWindow, CheckFailure, Columns, Composer, ConnectionDraft,
    ConnectionTest, ConversationPhase, Diagnostics, EditingConnection, EditorAct, EditorId,
    FileAct, FileToOpen, FilesAct, FilesWindow, FolderAct, FolderName, Host, HostFile, HostIcon,
    HostId, HostPart, HostPath, HostShells, HostStatus, HostTrouble, HostUpkeep, Language,
    LanguageChoice, LeftOnHost, LinkNotice, LogExport, LoginItemStatus, LookElsewhere,
    NetworkTraffic, NewChat, NewChatAct, NewDevice, NewDeviceKey, NewFolderAct, NewInSource,
    NewItem, NewItemAct, NewItems, NewVersion, NewWorktree, NotOnRelay, NotSent, NoteAct,
    NoteNumber, Notification, NotificationKind, NotificationPermission, NotificationTag,
    OfflineContent, OpenDiff, Outgoing, OutgoingId, OutgoingStatus, Page, PageAct, PairingFailure,
    PairingLink, PanelPlace, PanelSection, Panes, QuotaToUse, ReadyFile, RelayAct, RelayFarewell,
    RelayPage, RelayQuota, RelayService, Reloading, RequestAct, RequestCard, RequestKey,
    RequestNotice, Review, ReviewAct, ReviewBlocked, SecretFinding, Services, SettingsPage,
    SettingsTrouble, ShellAct, ShellKey, ShellQuestion, ShellWindow, SlashAct, SourceTrouble, Step,
    TabAct, TabChange, TabLayout, TailscaleSignIn, TailscaleSignInKey, TerminalColors,
    TerminalStatus, TerminalTab, TerminalTextSize, Text, TextChange, TextEditor, TextSize,
    ThisComputer, ToAttach, ToolOnHost, ToolStanding, TrafficAct, Typed, Update, Updates,
    UpkeepAct, UsageAgent, UsageCard, VersionCheck, ViewAct, Viewer, Wanted, WhyNotChanged,
    WindowEnd, WindowPlacement, WorkToStop, WorkflowId, WorktreeAct,
};

const DIAGNOSTICS_FOLDER: &str = "diagnostics";
const OFFLINE_FOLDER: &str = "offline";
const UNSENT_FOLDER: &str = "unsent";
const MOST_IN_LINE: usize = 30;
pub const SIDEBAR_WIDTHS: RangeInclusive<f32> = 240. ..=400.;

const OPENED_FILES: &str = "opened-files";
const DEFAULT_SIDEBAR_WIDTH: f32 = 290.;
const TRAFFIC_WAITS: Duration = Duration::from_mins(5);

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    ChooseLanguage(LanguageChoice),
    ChooseAppearance(AppearanceChoice),
    ResizeText(TextChange),
    PlaceWindow(WindowPlacement),
    ResizeSidebar(f32),
    ResizeChatPanel(f32),
    ToggleChatPanel,
    HideChatPanel,
    PutChatPanelAway,
    BringChatPanelBack,
    ReloadChanges,
    ReloadChatUsage,
    OpenDiff(String),
    StepFile(Step),
    StepChange(Step),
    PointAtRow(usize),
    OnReview(ReviewAct),
    LeavePage,
    StopAgent(ChatKey, TaskId),
    StopWorkflow(ChatKey, WorkflowId),
    StopAgents(ChatKey),
    DismissAgentStop(ChatKey),
    ShowSettingsPage(SettingsPage),
    TurnNotifications(bool),
    ShowMessageInNotifications(bool),
    TurnUsageNotifications(bool),
    TurnTokenNotifications(bool),
    LearnNotificationPermission(NotificationPermission),
    LearnDockNumberIsBlocked(bool),
    LearnLoginItem(LoginItemStatus),
    TurnNotificationSound(bool),
    LearnNotificationSound(bool),
    TurnHostNotifications(HostId, bool),
    TurnNotificationKind(HostId, NotificationKind, bool),
    ShowInMenuBar(bool),
    ShowDockNumber(bool),
    LearnAboutTray,
    CheckEveryDay(bool),
    KeepOfflineContent(bool),
    ClearOfflineContent,
    DismissUnexpectedClose,
    ExportDiagnosticLog(PathBuf),
    CloseLogExport,
    CheckForNewVersion,
    PutOffNewVersion,
    DismissVersionCheck,
    LookAtMainWindow(Option<Columns>),
    LookAtSettings(bool),
    OpenChatWindow(ChatKey),
    CloseChatWindow(ChatKey),
    PlaceChatWindow(ChatKey, WindowPlacement),
    LookAtChatWindow(Option<ChatKey>),
    InView(Viewer, ViewAct),
    OpenNotification(NotificationTag),
    SendTestNotification,
    OpenLink(Typed),
    AnswerLinkNotice(LinkNotice, bool),
    JoinByLink,
    ToggleSidebar(Columns),
    ShowSidebar(Columns),
    NewChat,
    NewOn(HostId),
    New(NewItem),
    OnNewChat(NewChatAct),
    OnNewItem(NewItemAct),
    AddHost,
    PairHost(Typed),
    UseRelay,
    EnterAddress,
    PairAt { address: Typed, code: Typed },
    ConfirmFingerprint,
    EnterSshDestination,
    JoinOverSsh(Typed),
    ConfirmHostKey,
    PasteAnotherLink,
    LookForThisComputer,
    JoinThisComputer,
    AddAsConnectionMethod,
    CancelAddingHost,
    FinishAddingHost { name: String },
    RenameHost(HostId, String),
    ChooseHostIcon(HostId, HostIcon),
    RemoveHost(HostId),
    RemoveConnection(HostId, ConnectionId),
    ShowHostPage(HostId),
    LeaveHostPage,
    OnHost(HostId, UpkeepAct),
    OnRelay(RelayAct),
    AllowNewDevice(NewDeviceKey, Typed),
    RefuseNewDevice(NewDeviceKey),
    NewDeviceAppears(NewDeviceKey),
    PutNewDeviceAway(NewDeviceKey),
    ShowNewDevice(NewDeviceKey),
    DismissNewDevice(NewDeviceKey),
    TailscaleSignInOpened(TailscaleSignInKey),
    CancelTailscaleSignIn(TailscaleSignInKey),
    DismissUnfinishedSignIn,
    AddConnectionTo(HostId),
    ReinstallHostService(HostId),
    GoOnSettingUp,
    StopWaitingForInstall,
    EditConnection(HostId, ConnectionId),
    SaveConnection(ConnectionDraft),
    SaveConnectionAnyway,
    ConfirmWhileEditing,
    CancelEditing,
    TestConnection(HostId),
    CloseConnectionTest,
    UseConnection(HostId, ConnectionId),
    MoveConnection(HostId, ConnectionId, usize),
    TryOtherConnections(HostId, bool),
    DeclineBackup(HostId),
    TryRelayToo(HostId, bool),
    SwitchBack(HostId),
    ResumeConnection(HostId, ConnectionId),
    TryHostAgain(HostId),
    ReloadHost(HostId),
    SeeUsage(bool),
    ReadUsageAgain(UsageAgent, HostId),
    ReadRelayQuotaAgain(String),
    OnTraffic(TrafficAct),
    ReloadUsage,
    ShowUsageLeft(bool),
    ShowAccountEmail(bool),
    ReloadHosts,
    Reload(Viewer),
    SearchChats(Typed),
    SortChats(ChatSort),
    ShowHost(Option<HostId>),
    TogglePin(ChatKey),
    ToggleMute(ChatKey),
    MarkUnread(ChatKey),
    RenameTab(ChatKey),
    CloseTab(ChatKey),
    RenameWorkspace(ChatKey),
    CloseWorkspace(ChatKey),
    OnTab(TabAct),
    NewWorktree(ChatKey),
    OnWorktree(WorktreeAct),
    OpenChat(ChatKey),
    OpenSelectedChat,
    MoveSelection(Step),
    StepChat(Step),
    OpenNextNeedingYou,
    DismissLeftOnHost,
    DismissHostKeysLeft,
    DismissSettingsTrouble,
    ShowLayout(ChatKey),
    ShowLayoutOfTerminal,
    LeaveLayout,
    ReadLayoutAgain,
    OpenPane(PaneId),
    OpenTerminalTab(ChatKey),
    OnRequest(RequestKey, RequestAct),
    Write(ChatKey, Typed),
    WriteAt(ChatKey, Typed, Caret),
    OnSlashMenu(ChatKey, SlashAct),
    TakeSuggestion(ChatKey),
    Quote(ChatKey, Typed),
    RemoveQuote(ChatKey),
    Send(ChatKey),
    Attach(ChatKey, ToAttach),
    RemoveAttachment(ChatKey, AttachmentId),
    DismissNotAttached(ChatKey),
    UseQuota(Viewer, ChatKey, bool),
    SendAnyway(Viewer),
    BackToEditing(Viewer),
    SendAgain(ChatKey, OutgoingId),
    EditOutgoing(ChatKey, OutgoingId),
    DismissOutgoing(ChatKey, OutgoingId),
    Stop(ChatKey),
    Switch(ChatKey, Wanted),
    ForceQuit(ChatKey),
    DismissForceQuit(ChatKey),
    OnNote(ChatKey, NoteNumber, NoteAct),
    OnFile(HostPath, FileAct),
    AllowNotes(HostId),
    UndoNotes(HostId),
    OpenFiles(HostId),
    ShowInFiles(HostId, String),
    CloseFiles(HostId),
    PlaceFiles(HostId, WindowPlacement),
    AllowFiles(HostId, bool),
    OnFiles(HostId, FilesAct),
    OnEditor(EditorId, EditorAct),
    OnShell(HostId, ShellAct),
    StepTerminalText(Step),
    ResetTerminalText,
    ChooseTerminalColors(TerminalColors),
    ShowStatusBar(bool),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnsentMessages {
    pub count: usize,
    pub last_until_quit: bool,
}

impl UnsentMessages {
    pub fn are_lost_by_quitting(self) -> bool {
        self.last_until_quit && self.count > 0
    }
}

impl From<NewChatAct> for Action {
    fn from(act: NewChatAct) -> Self {
        Self::OnNewChat(act)
    }
}

impl From<NewItemAct> for Action {
    fn from(act: NewItemAct) -> Self {
        Self::OnNewItem(act)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub language_choice: LanguageChoice,
    pub language: Language,
    pub appearance: AppearanceChoice,
    pub notifies: bool,
    pub notifies_with_message: bool,
    pub notifies_about_usage: bool,
    pub notifies_about_tokens: bool,
    told_usage: Vec<ToldUsage>,
    pub notification_permission: NotificationPermission,
    pub login_item: LoginItemStatus,
    pub notifies_silently: bool,
    pub system_has_sound: bool,
    pub menu_bar_icon_hidden: bool,
    pub dock_number_hidden: bool,
    pub dock_number_is_blocked: bool,
    pub knows_about_tray: bool,
    pub version: String,
    pub checks_every_day: bool,
    pub offline_content: OfflineContent,
    pub diagnostics: Diagnostics,
    pub unsent: UnsentMessages,
    pub version_check: VersionCheck,
    pub new_version: Option<NewVersion>,
    put_off_version: Option<String>,
    pub window: Option<WindowPlacement>,
    pub sidebar_width: f32,
    pub panel_width: f32,
    pub settings_page: SettingsPage,
    pub settings_saved: bool,
    pub settings_trouble: Option<SettingsTrouble>,
    pub hosts: Vec<Host>,
    pub host_page: Option<HostId>,
    pub host_upkeep: Option<HostUpkeep>,
    pub relays: Vec<RelayService>,
    pub relay_page: Option<RelayPage>,
    pub relay_farewell: Option<RelayFarewell>,
    kept_relays: Vec<KeptRelay>,
    hidden_relays: HiddenRelays,
    relay_is_unsettled: bool,
    pub plan_usage: Vec<UsageCard>,
    chat_usage: Option<ChatUsage>,
    pub relay_quotas: Vec<RelayQuota>,
    pub traffic: NetworkTraffic,
    kept_traffic: TrafficLog,
    pub shows_usage_left: bool,
    pub shows_account_email: bool,
    new_devices: Vec<NewDevice>,
    pub tailscale_sign_in: Option<TailscaleSignIn>,
    pub unfinished_sign_in: Option<HostId>,
    pub link_notice: Option<LinkNotice>,
    pub connections_not_saved: Option<HostId>,
    pub editing_connection: Option<EditingConnection>,
    pub connection_test: Option<ConnectionTest>,
    pub adding_host: Option<AddingHost>,
    pub adding_connection_to: Option<HostId>,
    pub this_computer: ThisComputer,
    pub looking_for_this_computer: bool,
    pub left_on_host: Option<LeftOnHost>,
    pub host_keys_left: Vec<String>,
    pub chat_sort: ChatSort,
    pub shown_host: Option<HostId>,
    tools_here: Vec<(HostId, ToolsHere)>,
    new_items: NewItems,
    new_chat: Option<NewChat>,
    new_in_source: Option<NewInSource>,
    tab_terminal: Option<TabTerminal>,
    tab_change: Option<TabChange>,
    is_changing_tab: bool,
    new_worktree: Option<NewWorktree>,
    tabs_not_in_git: Vec<(ChatKey, String)>,
    terminal_tab: Option<ChatKey>,
    mode_not_applied: Option<PermissionMode>,
    layout: Option<TabLayout>,
    terminal_tabs: Vec<TerminalTab>,
    chats: Vec<Chat>,
    beside: Vec<Chat>,
    search: Typed,
    pinned: Vec<ChatKey>,
    muted: Vec<ChatKey>,
    unread: Unread,
    replied_while_away: Vec<ChatKey>,
    main: ChatView,
    windows: Vec<ChatWindow>,
    window_in_front: Option<ChatKey>,
    guide_behind: bool,
    pub text_size: TextSize,
    sidebar_hidden: bool,
    panel_open: bool,
    panel_put_away: bool,
    changes: Changes,
    open_diff: Option<OpenDiff>,
    review: Review,
    sidebar_in_front: bool,
    closed_workspace: Option<String>,
    is_chat_gone: bool,
    asked_about_notifications: bool,
    notifications: Vec<Notification>,
    looked_at: Option<Columns>,
    pub terminal_text: TerminalTextSize,
    pub terminal_colors: TerminalColors,
    pub status_bar_hidden: bool,
    pub hosts_showing_status_bar: Vec<String>,
    knows_shells_go_on: bool,
    pub files_windows: Vec<FilesWindow>,
    files_allowed: Vec<HostId>,
    pub allowed_folders: AllowedFolders,
    pub transfers_under_way: usize,
    pub folder_uploads_under_way: usize,
    pub editors: Vec<TextEditor>,
    pub shell_windows: Vec<ShellWindow>,
    pub shell_question: Option<ShellQuestion>,
    pub host_shells: HostShells,
    files: Arc<HashMap<HostPath, HostFile>>,
}

impl State {
    pub fn version_gap(&self, host: &HostId, what: NeedsUpdate) -> Option<&VersionGap> {
        let host = self.hosts.iter().find(|kept| kept.id == *host);
        host.and_then(|host| host.version_gap(what))
    }

    pub fn files_window(&self, host: &HostId) -> Option<&FilesWindow> {
        self.files_windows
            .iter()
            .find(|window| window.host == *host)
    }

    pub fn may_manage_files(&self, host: &HostId) -> bool {
        self.files_allowed.contains(host)
    }

    pub fn editor(&self, id: EditorId) -> Option<&TextEditor> {
        self.editors.iter().find(|editor| editor.id == id)
    }

    pub fn unsaved_editors(&self) -> usize {
        let editors = self.editors.iter();
        editors.filter(|editor| editor.is_changed).count()
    }

    pub fn shell_window(&self, key: &ShellKey) -> Option<&ShellWindow> {
        self.shell_windows.iter().find(|window| window.key == *key)
    }

    pub fn file(&self, file: &HostPath) -> Option<&HostFile> {
        self.files.get(file)
    }

    pub fn is_searching(&self) -> bool {
        !self.search().trim().is_empty()
    }

    pub fn search(&self) -> &str {
        self.search.text()
    }

    pub fn found_in(&self, name: &str) -> Vec<Range<usize>> {
        found(self.search(), name)
    }

    pub fn listed_chats(&self) -> Vec<&Chat> {
        let is_searching = self.is_searching();
        let is_listed = |chat: &&Chat| {
            let is_pinned = self.is_pinned(&chat.key);
            let is_shown = self.shows_host(chat.key.host()) || chat.status == ChatStatus::NeedsYou;
            if is_searching {
                (is_pinned || is_shown) && chat.matches(self.search())
            } else {
                !is_pinned && is_shown
            }
        };
        self.chats.iter().filter(is_listed).collect()
    }

    pub fn shows_host(&self, host: &HostId) -> bool {
        self.shown_host.as_ref().is_none_or(|shown| shown == host)
    }

    pub fn pinned_chats(&self) -> Vec<&Chat> {
        if self.is_searching() {
            return Vec::new();
        }
        self.pins().collect()
    }

    fn pins(&self) -> impl Iterator<Item = &Chat> {
        self.pinned.iter().filter_map(|key| self.chat(key))
    }

    pub fn chats_working_on(&self, host: &HostId) -> Vec<&Chat> {
        let chats = self.chats.iter();
        let is_working =
            |chat: &&Chat| chat.key.host() == host && chat.status == ChatStatus::Working;
        chats.filter(is_working).collect()
    }

    pub fn interrupted_by_updating(&self, host: &HostId) -> Interrupted<'_> {
        let working = self.chats_working_on(host);
        let upkeep = self.host_upkeep.as_ref();
        let known = upkeep.and_then(|upkeep| upkeep.service.status.known.as_ref());
        let are_working = known.and_then(|known| known.agents_working);
        match are_working {
            _ if !working.is_empty() => Interrupted::Chats(working),
            Some(false) => Interrupted::NoOne,
            _ => Interrupted::MaybeSomeone,
        }
    }

    pub(crate) fn chats(&self) -> &[Chat] {
        &self.chats
    }

    pub fn linked_host(&self, link: &Typed) -> Option<&HostId> {
        match Destination::of(link)? {
            Destination::Host(host) => host_called(&host, &self.hosts),
            Destination::Pairing(_) | Destination::Chat { .. } => None,
        }
    }

    pub fn chats_needing_you(&self) -> Vec<&Chat> {
        let chats = self.chats.iter();
        chats
            .filter(|chat| chat.status == ChatStatus::NeedsYou)
            .collect()
    }

    pub fn next_needing_you(&self) -> Option<&Chat> {
        let others = self.chats.iter().filter(|chat| !self.is_pinned(&chat.key));
        let all: Vec<_> = self.pins().chain(others).collect();
        let here = all.iter().position(|chat| self.is_selected(&chat.key));
        let (before, after) = all.split_at(here.map_or(0, |here| here + 1));
        let mut from_here = after.iter().chain(before).copied();
        from_here.find(|chat| chat.status == ChatStatus::NeedsYou)
    }

    pub fn dock_number(&self) -> usize {
        if self.dock_number_hidden {
            return 0;
        }
        let counts = |chat: &&Chat| {
            chat.status == ChatStatus::NeedsYou
                || (self.is_unread(&chat.key) && !self.is_muted(&chat.key))
        };
        self.chats.iter().filter(counts).count()
    }

    pub fn has_chats(&self) -> bool {
        !self.chats.is_empty()
    }

    pub fn has_chats_shown(&self) -> bool {
        if self.is_searching() {
            return self.has_chats();
        }
        let mut chats = self.chats.iter();
        !self.listed_chats().is_empty() || chats.any(|chat| self.shows_host(chat.key.host()))
    }

    pub fn tools_here(&self, host: &HostId) -> Option<&ToolsHere> {
        let mut known = self.tools_here.iter();
        known.find(|(id, _)| id == host).map(|(_, tools)| tools)
    }

    pub fn start_here(&self) -> Option<StartHere<'_>> {
        if self.has_chats_shown() {
            return None;
        }
        let shown = self.hosts.iter().filter(|host| self.shows_host(&host.id));
        let reached = shown.filter(|host| host.is_reached);
        let mut steps = reached.filter_map(|host| self.first_step_on(host));
        let first = steps.next()?;
        let is_ready = |here: &StartHere| here.step == FirstStep::Start;
        if is_ready(&first) {
            return Some(first);
        }
        Some(steps.find(is_ready).unwrap_or(first))
    }

    pub fn what_needs_you(&self) -> Option<StartHere<'_>> {
        if !self.has_chats_shown() {
            return None;
        }
        let shown = self.hosts.iter().filter(|host| self.shows_host(&host.id));
        let steps = shown.map(|host| {
            let here = self.first_step_on(host).filter(|_| host.is_reached)?;
            let uses_others = here.tools.is_some_and(ToolsHere::has_others_installed);
            let needs_you = here.step != FirstStep::Start || here.only_herdr_stopped();
            (uses_others && needs_you).then_some(here)
        });
        let steps: Option<Vec<_>> = steps.collect();
        steps?.into_iter().next()
    }

    pub fn first_step(&self, host: &HostId) -> Option<StartHere<'_>> {
        let mut hosts = self.hosts.iter();
        let host = hosts.find(|kept| kept.id == *host && kept.is_reached)?;
        self.first_step_on(host)
    }

    fn first_step_on<'a>(&'a self, host: &'a Host) -> Option<StartHere<'a>> {
        let tools = self.tools_here(&host.id);
        let step = match tools {
            Some(tools) => tools.first_step(),
            None if host.status == HostStatus::Connected => FirstStep::Start,
            None => return None,
        };
        Some(StartHere { host, step, tools })
    }

    pub fn is_pinned(&self, chat: &ChatKey) -> bool {
        self.pinned.contains(&chat.whole_tab())
    }

    pub fn is_muted(&self, chat: &ChatKey) -> bool {
        self.muted.contains(&chat.whole_tab())
    }

    pub fn is_unread(&self, chat: &ChatKey) -> bool {
        self.chat(&chat.whole_tab())
            .is_some_and(|chat| self.unread.is_unread(chat))
    }

    pub fn can_mark_unread(&self, chat: &ChatKey) -> bool {
        self.chat(&chat.whole_tab()).is_some() && !self.is_unread(chat)
    }

    pub fn replied_while_away(&self, chat: &ChatKey) -> bool {
        self.replied_while_away.contains(chat)
    }

    pub fn is_selected(&self, chat: &ChatKey) -> bool {
        let selected = self.main.selected.as_ref();
        !self.is_making_something() && selected.is_some_and(|shown| shown.is_same_tab(chat))
    }

    pub fn terminal_tab(&self) -> Option<&ChatKey> {
        self.terminal_tab.as_ref()
    }

    pub fn layout(&self) -> Option<&TabLayout> {
        self.layout.as_ref()
    }

    pub fn terminal_tabs(&self) -> &[TerminalTab] {
        &self.terminal_tabs
    }

    pub fn selected_chat(&self) -> Option<&Chat> {
        self.chat_behind().filter(|_| !self.is_making_something())
    }

    fn is_making_something(&self) -> bool {
        self.new_chat.is_some() || self.new_in_source.is_some()
    }

    pub fn chat_behind(&self) -> Option<&Chat> {
        self.chat_of(&self.main)
    }

    fn chat_of<'a>(&'a self, view: &'a ChatView) -> Option<&'a Chat> {
        let selected = view.selected.as_ref()?;
        self.known_as(selected, view)
    }

    pub fn content(&self) -> Content<'_> {
        match (&self.adding_host, &self.new_chat, self.selected_chat()) {
            (Some(adding), ..) if !self.guide_behind => Content::Guide(adding),
            _ if self.hosts.is_empty() => Content::NoHost,
            _ if self.asks_about_notifications() => Content::AskAboutNotifications,
            (_, Some(new_chat), _) => Content::NewChat(new_chat),
            _ if let Some(new) = &self.new_in_source => Content::NewInSource(new),
            (.., chat) => match (&self.layout, chat) {
                (Some(layout), _) => Content::Layout(layout),
                (None, Some(chat)) => Content::Chat(chat),
                (None, None) => self.content_without_chat(),
            },
        }
    }

    fn content_without_chat(&self) -> Content<'_> {
        match (&self.tab_terminal, self.waited_host()) {
            (Some(terminal), _) => Content::Terminal(terminal),
            (None, Some(host)) => Content::Waiting(host),
            (None, None) => Content::NothingSelected,
        }
    }

    pub fn mode_not_applied(&self) -> Option<PermissionMode> {
        self.mode_not_applied
    }

    pub fn is_changing_tab(&self) -> bool {
        self.is_changing_tab
    }

    pub fn tab_change(&self) -> Option<&TabChange> {
        self.tab_change.as_ref()
    }

    pub fn is_open(&self, chat: &ChatKey) -> bool {
        self.chat(chat).is_some()
    }

    pub fn names_sources(&self) -> bool {
        let shown = self.chats.iter();
        let mut shown = shown.filter(|chat| self.shows_host(chat.key.host()));
        let first = shown.next().map(|chat| chat.key.source());
        first.is_some_and(|first| shown.any(|chat| chat.key.source() != first))
    }

    pub fn tabs_blocked(&self, chat: &ChatKey) -> Option<Blocked> {
        if chat.source().is_some() {
            return Some(Blocked::NotOffered);
        }
        if self.chat(chat).is_none() && self.terminal_tab.as_ref() != Some(chat) {
            return Some(Blocked::ChatClosed);
        }
        let mut hosts = self.hosts.iter();
        hosts.find(|host| host.id == *chat.host())?.tabs_blocked
    }

    pub fn workspace_name(&self, tab: &ChatKey) -> Option<&str> {
        if let Some(chat) = self.chat(tab) {
            return chat.abilities.has_tab.then_some(&*chat.workspace);
        }
        let shown = self.tab_terminal.as_ref();
        match &shown
            .filter(|_| self.terminal_tab.as_ref() == Some(tab))?
            .workspace
        {
            FolderName::Named(name) => Some(name),
            FolderName::Home => None,
        }
    }

    pub fn workspace_blocked(&self, tab: &ChatKey) -> Option<Blocked> {
        if self.workspace_name(tab).is_none() {
            return Some(match tab.source() {
                Some(_) => Blocked::NotOffered,
                None => Blocked::ChatClosed,
            });
        }
        let mut hosts = self.hosts.iter();
        hosts
            .find(|host| host.id == *tab.host())?
            .workspaces_blocked
    }

    pub fn is_chat_gone(&self) -> bool {
        self.is_chat_gone
    }

    pub fn closed_workspace(&self) -> Option<&str> {
        self.closed_workspace.as_deref()
    }

    pub fn new_worktree(&self) -> Option<&NewWorktree> {
        self.new_worktree.as_ref()
    }

    pub fn tab_in_front(&self) -> Option<&ChatKey> {
        match self.content() {
            Content::Terminal(_) => self.terminal_tab.as_ref(),
            _ => self.selected_chat().map(|chat| &chat.key),
        }
    }

    pub fn workspace_not_in_git(&self, tab: &ChatKey) -> Option<&str> {
        let mut known = self.tabs_not_in_git.iter();
        let (_, workspace) = known.find(|(kept, _)| kept.is_same_tab(tab))?;
        Some(workspace)
    }

    pub fn new_chat(&self) -> Option<&NewChat> {
        self.new_chat.as_ref()
    }

    pub fn new_in_source(&self) -> Option<&NewInSource> {
        self.new_in_source.as_ref()
    }

    pub fn new_items(&self) -> &NewItems {
        &self.new_items
    }

    pub fn conversation(&self) -> &Conversation {
        &self.main.conversation
    }

    pub fn found_secrets(&self) -> Option<&Arc<[SecretFinding]>> {
        self.main.findings.as_ref()
    }

    pub fn quota_to_use(&self) -> Option<&QuotaToUse> {
        self.main.quota_to_use.as_ref()
    }

    pub fn composer(&self) -> &Composer {
        &self.main.composer
    }

    pub fn host_command_runs_for(&self) -> Option<Duration> {
        self.main.host_command_runs_for
    }

    pub fn agent_settings(&self) -> &AgentSettings {
        &self.main.agent_settings
    }

    pub fn terminal(&self) -> Option<TerminalStatus> {
        self.main.terminal
    }

    pub fn terminal_is_read_only(&self) -> bool {
        self.main.terminal_is_read_only
    }

    pub fn request(&self) -> Option<&RequestCard> {
        self.main.request.as_ref()
    }

    pub fn request_notices(&self) -> &[RequestNotice] {
        &self.main.request_notices
    }

    pub fn look_elsewhere(&self) -> Option<LookElsewhere> {
        self.main.look_elsewhere
    }

    pub fn notifications(&self) -> &[Notification] {
        &self.notifications
    }

    pub fn new_device(&self) -> Option<&NewDevice> {
        self.new_devices.iter().find(|device| !device.is_put_away)
    }

    pub fn new_devices_in_line(&self) -> usize {
        let in_line = self.new_devices.iter();
        in_line
            .filter(|device| !device.is_put_away && !device.is_over())
            .count()
    }

    pub fn new_devices_for(&self, host: &HostId) -> impl Iterator<Item = &NewDevice> {
        let waiting = self.new_devices.iter();
        waiting.filter(move |device| device.host == *host && !device.is_over())
    }

    pub fn opens_settings(&self, tag: &NotificationTag) -> bool {
        matches!(tag.subject(), Subject::Usage | Subject::Token(_)) || self.host_of(tag).is_some()
    }

    pub fn host_of(&self, tag: &NotificationTag) -> Option<&HostId> {
        let (Subject::Host(about) | Subject::Service(about)) = tag.subject() else {
            return None;
        };
        let host = self.hosts.iter().find(|host| host.id == about)?;
        Some(&host.id)
    }

    pub fn view(&self, viewer: &Viewer) -> Option<&ChatView> {
        match viewer {
            Viewer::Main => Some(&self.main),
            Viewer::Window(chat) => self.window(chat).map(|window| &window.view),
            Viewer::Shell(shell) => self.shell_window(shell).map(|window| &window.view),
        }
    }

    fn view_mut(&mut self, viewer: &Viewer) -> Option<&mut ChatView> {
        match viewer {
            Viewer::Main => Some(&mut self.main),
            Viewer::Window(chat) => {
                let window = self.windows.iter_mut().find(|window| window.chat == *chat);
                window.map(|window| &mut window.view)
            }
            Viewer::Shell(shell) => {
                let mut windows = self.shell_windows.iter_mut();
                let window = windows.find(|window| window.key == *shell);
                window.map(|window| &mut window.view)
            }
        }
    }

    pub fn chat_in(&self, viewer: &Viewer) -> Option<&Chat> {
        match viewer {
            Viewer::Main => self.selected_chat(),
            Viewer::Window(_) => self.chat_of(self.view(viewer)?),
            Viewer::Shell(_) => None,
        }
    }

    pub fn can_reload(&self, viewer: &Viewer) -> bool {
        match viewer {
            Viewer::Main => !self.hosts.is_empty(),
            Viewer::Shell(_) => false,
            Viewer::Window(chat) => {
                let window = self.window(chat);
                window.is_some_and(|window| window.ended.is_none() && !window.view.in_terminal)
                    && self.chat_in(viewer).is_some()
            }
        }
    }

    pub fn is_reloading(&self) -> bool {
        let mut hosts = self.hosts.iter();
        hosts.any(|host| host.reloading == Some(Reloading::TakesLong))
    }

    pub fn chats_not_reloaded(&self) -> Vec<&Host> {
        let is_shown = |host: &&Host| {
            host.not_reloaded.is_some()
                && host.status == HostStatus::Connected
                && self.shows_host(&host.id)
        };
        self.hosts.iter().filter(is_shown).collect()
    }

    pub fn hosts_not_reloaded(&self) -> Vec<&Host> {
        let hosts = self.hosts.iter();
        hosts.filter(|host| host.not_reloaded.is_some()).collect()
    }

    pub fn windows(&self) -> &[ChatWindow] {
        &self.windows
    }

    pub fn window(&self, chat: &ChatKey) -> Option<&ChatWindow> {
        self.windows.iter().find(|window| window.chat == *chat)
    }

    pub fn window_showing(&self, chat: &ChatKey) -> Option<&ChatWindow> {
        self.windows.iter().find(|window| window.view.shows(chat))
    }

    pub fn window_told_of(&self, tag: &NotificationTag) -> Option<&ChatWindow> {
        let Subject::Chat(chat) = tag.subject() else {
            return None;
        };
        self.window_showing(&chat)
    }

    pub fn viewers(&self) -> Vec<Viewer> {
        let windows = self.windows.iter();
        let windows = windows.map(|window| Viewer::Window(window.chat.clone()));
        [Viewer::Main].into_iter().chain(windows).collect()
    }

    fn saved_windows(&self, hosts: &Hosts) -> Vec<SavedWindow> {
        let windows = self.windows.iter();
        let windows =
            windows.filter(|window| window.ended.is_none() && hosts.has(window.chat.host()));
        windows.map(SavedWindow::from).collect()
    }

    fn viewer_looking(&self) -> Option<Viewer> {
        if let Some(chat) = &self.window_in_front {
            let window = self.window(chat)?;
            let is_there =
                window.ended.is_none() && window.view.pages.is_empty() && self.chat(chat).is_some();
            return is_there.then(|| Viewer::Window(chat.clone()));
        }
        let in_view = |columns| self.panes(columns).content;
        let has_page = self.open_diff.is_some() || !self.main.pages.is_empty();
        let is_there = matches!(self.content(), Content::Chat(_)) && !has_page;
        (is_there && self.looked_at.is_some_and(in_view)).then_some(Viewer::Main)
    }

    pub fn viewer_in_front(&self) -> Viewer {
        let front = self.window_in_front.as_ref();
        let front = front.filter(|chat| self.window(chat).is_some());
        front.map_or(Viewer::Main, |chat| Viewer::Window(chat.clone()))
    }

    fn is_shown_in(&self, viewer: &Viewer, chat: &ChatKey) -> bool {
        let view = self.view(viewer);
        view.is_some_and(|view| view.selected.as_ref() == Some(chat))
    }

    pub(crate) fn is_looked_at(&self, chat: &ChatKey) -> bool {
        let looking = self.viewer_looking();
        let view = looking.and_then(|viewer| self.view(&viewer));
        view.is_some_and(|view| view.shows(chat))
    }

    fn settings(&self, hosts: &Hosts, files: &FilesWindows) -> Settings {
        Settings {
            language: self.language_choice,
            appearance: self.appearance,
            window: self.window.clone(),
            sidebar_width: Some(self.sidebar_width),
            sidebar_hidden: self.sidebar_hidden,
            conversation_text_size: self.text_size,
            panel_width: Some(self.panel_width),
            panel_open: self.panel_open,
            settings_page: self.settings_page,
            shows_usage_left: self.shows_usage_left,
            shows_account_email: self.shows_account_email,
            notifies: self.notifies,
            notifies_silently: self.notifies_silently,
            notifies_with_message: self.notifies_with_message,
            notifies_about_usage: self.notifies_about_usage,
            token_notifications_off: !self.notifies_about_tokens,
            relays: self.kept_relays.clone(),
            relays_hidden: self.hidden_relays.clone(),
            relay_unsettled: self.relay_is_unsettled,
            traffic: self.kept_traffic.clone(),
            told_usage: self.told_usage.clone(),
            asked_about_notifications: self.asked_about_notifications,
            menu_bar_icon_hidden: self.menu_bar_icon_hidden,
            dock_number_hidden: self.dock_number_hidden,
            knows_about_tray: self.knows_about_tray,
            daily_check_off: !self.checks_every_day,
            offline_content_off: !self.offline_content.is_on,
            put_off_version: self.put_off_version.clone(),
            hosts: hosts.shown().iter().map(SavedHost::from).collect(),
            pinned_chats: self.pinned.clone(),
            muted_chats: self.muted.clone(),
            unread: self.unread.clone(),
            chat_sort: self.chat_sort,
            shown_host: self.shown_host.clone(),
            open_chat: self.main.selected.clone(),
            place: self.main.conversation.place.clone(),
            chat_windows: self.saved_windows(hosts),
            files: files.saved(),
            terminal_text: self.terminal_text,
            terminal_colors: self.terminal_colors,
            status_bar_hidden: self.status_bar_hidden,
            knows_shells_go_on: self.knows_shells_go_on,
        }
    }

    fn waited_host(&self) -> Option<&Host> {
        let chat = self.main.selected.as_ref()?;
        let is_known =
            |host: &Host| host.chats_known || chat.source().is_some() && host.other_chats_known;
        let mut hosts = self.hosts.iter();
        hosts.find(|kept| kept.id == chat.host && !is_known(kept))
    }

    pub fn can_test_notifications(&self) -> bool {
        self.notifies && self.notification_permission != NotificationPermission::Blocked
    }

    fn asks_about_notifications(&self) -> bool {
        !self.hosts.is_empty() && !self.notifies && !self.asked_about_notifications
    }

    fn starts_with_list(&self) -> bool {
        !self.hosts.is_empty()
            && self.main.selected.is_none()
            && self.tab_terminal.is_none()
            && self.layout.is_none()
            && !self.is_making_something()
            && !self.asks_about_notifications()
    }

    fn chat(&self, key: &ChatKey) -> Option<&Chat> {
        let mut chats = self.chats.iter().chain(&self.beside);
        chats.find(|chat| chat.key == *key)
    }

    fn known_as<'a>(&'a self, key: &ChatKey, view: &'a ChatView) -> Option<&'a Chat> {
        let closed = view.closed.as_ref().filter(|chat| chat.key == *key);
        self.chat(key).or(closed)
    }

    fn shown_keys(&self) -> Vec<ChatKey> {
        let shown = self.pinned_chats().into_iter().chain(self.listed_chats());
        shown.map(|chat| chat.key.clone()).collect()
    }

    pub fn panel_is_open(&self) -> bool {
        self.panel_open && !self.panel_put_away
    }

    pub fn panel_is_put_away(&self) -> bool {
        self.panel_open && self.panel_put_away
    }

    pub fn has_panel(&self) -> bool {
        match self.content() {
            Content::Chat(_) => !self.panel_sections().is_empty(),
            Content::Terminal(_) => true,
            _ => false,
        }
    }

    pub fn panel(&self, window_width: f32) -> Option<PanelPlace> {
        let panes = self.panes(Columns::for_width(window_width));
        let sidebar = panes.sidebar.then_some(self.sidebar_width);
        let is_shown = self.panel_open && panes.content && self.has_panel();
        let place = is_shown.then(|| PanelPlace::of(window_width, sidebar, self.panel_width));
        place.filter(|place| *place == PanelPlace::Beside || !self.panel_put_away)
    }

    pub fn background(&self) -> &BackgroundWork {
        &self.main.background
    }

    pub fn chat_usage(&self) -> Option<&ChatUsage> {
        self.chat_usage.as_ref()
    }

    pub fn todos(&self) -> &[Todo] {
        &self.main.conversation.todos
    }

    pub fn working_since(&self) -> Option<Timestamp> {
        self.main.working_since
    }

    pub fn changes(&self) -> &Changes {
        &self.changes
    }

    pub fn open_diff(&self) -> Option<&OpenDiff> {
        let is_shown = matches!(self.content(), Content::Chat(_));
        self.open_diff.as_ref().filter(|_| is_shown)
    }

    pub fn review(&self) -> &Review {
        &self.review
    }

    pub fn can_reload_changes(&self) -> bool {
        let is_shown = self.panel_is_open() || self.open_diff.is_some();
        self.panel_sections().contains(&PanelSection::Changes)
            && is_shown
            && !self.changes.is_reading
            && self.changes.trouble != Some(ChangesTrouble::HostTooOld)
    }

    fn tells_of_usage(&self) -> bool {
        self.notifies && self.notifies_about_usage
    }

    fn chat_with_usage(&self) -> Option<&Chat> {
        let is_shown = self.panel_is_open() && self.panel_sections().contains(&PanelSection::Usage);
        self.chat_behind().filter(|_| is_shown)
    }

    fn tells_usage_of(&self, chat: &Chat) -> bool {
        let mut hosts = self.hosts.iter();
        let host = hosts.find(|host| host.id == *chat.key.host());
        chat.abilities.reads && host.is_some_and(|host| host.reads_usage_elsewhere)
    }

    pub fn panel_sections(&self) -> &'static [PanelSection] {
        match self.content() {
            Content::Chat(chat) if !chat.abilities.has_tab => {
                if self.terminal().is_some() {
                    &[]
                } else if self.tells_usage_of(chat) {
                    PanelSection::ELSEWHERE
                } else if self.todos().is_empty() {
                    &[]
                } else {
                    PanelSection::ONLY_TODOS
                }
            }
            Content::Chat(_) if self.open_diff.is_some() => PanelSection::BESIDE_A_DIFF,
            Content::Chat(_) if self.terminal().is_some() => PanelSection::BESIDE_A_TERMINAL,
            Content::Chat(_) => PanelSection::OF_A_CHAT,
            _ => &[],
        }
    }

    pub fn panes(&self, columns: Columns) -> Panes {
        match columns {
            Columns::One => Panes {
                sidebar: self.sidebar_in_front,
                content: !self.sidebar_in_front,
            },
            Columns::Two => Panes {
                sidebar: !self.sidebar_hidden,
                content: true,
            },
        }
    }
}

pub enum Content<'a> {
    NoHost,
    AskAboutNotifications,
    Guide(&'a AddingHost),
    NewChat(&'a NewChat),
    NewInSource(&'a NewInSource),
    NothingSelected,
    Waiting(&'a Host),
    Chat(&'a Chat),
    Terminal(&'a TabTerminal),
    Layout(&'a TabLayout),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartHere<'a> {
    pub host: &'a Host,
    pub step: FirstStep<'a>,
    tools: Option<&'a ToolsHere>,
}

impl StartHere<'_> {
    pub fn working(&self) -> Option<&ToolOnHost> {
        let mut tools = self.tools?.all().iter().map(|known| &known.tool);
        tools.find(|tool| !tool.is_herdr() && tool.standing == ToolStanding::Ready)
    }

    pub fn only_herdr_stopped(&self) -> bool {
        self.host.herdr_status() == HostStatus::Troubled(HostTrouble::HerdrStopped)
            && self.working().is_some()
    }
}

#[derive(Clone, PartialEq)]
pub struct TabTerminal {
    pub host: HostId,
    pub host_name: String,
    pub workspace: FolderName,
    pub pane: PaneId,
}

impl fmt::Debug for TabTerminal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TabTerminal")
            .finish_non_exhaustive()
    }
}

struct AskedAboutQuota {
    viewer: Viewer,
    chat: ChatKey,
    quota: QuotaToUse,
    texts: Vec<ToCheck>,
    files: Vec<AttachmentId>,
    to: Counterpart,
}

pub struct Desktop {
    keeper: Keeper,
    system_languages: Vec<String>,
    state: State,
    runner: Runner,
    updates: Option<Updates>,
    hosts: Hosts,
    main: Sight,
    windows: HashMap<ChatKey, Sight>,
    last_terminal: u64,
    last_page: u64,
    tab_changes: TabChanges,
    worktrees: Worktrees,
    layout: Option<ChatKey>,
    requests: Requests,
    notifications: Notifications,
    outboxes: HashMap<ChatKey, Outbox>,
    timed_lines: HashSet<HostId>,
    unsent: UnsentFile,
    offline: Offline,
    log: DiagnosticLog,
    agent_settings: SettingsBook,
    slash: SlashBook,
    counts_a_second: bool,
    held: Vec<Held>,
    asks_about_quota: Vec<AskedAboutQuota>,
    notes: Notes,
    changes: ChangesBook,
    reviews: Reviews,
    background: Background,
    work_clock: WorkClock,
    adding: Adding,
    editing: Editing,
    testing: Testing,
    host_tools: HostTools,
    new_chats: NewChats,
    new_in_sources: NewInSources,
    new_devices: NewDevices,
    sign_ins: TailscaleSignIns,
    opened_links: OpenedLinks,
    looks_at_settings: bool,
    upkeep: Upkeep,
    plan_usages: PlanUsages,
    contexts: ContextBook,
    relay_quotas: RelayQuotas,
    traffics: Traffics,
    relays: Relays,
    checking: Option<Hold>,
    until_next_check: Option<Hold>,
    looking_at: Option<ChatKey>,
    looks_again_at: Option<Timestamp>,
    files_windows: FilesWindows,
    editors: TextEditors,
    shells: Shells,
    shell_terminals: HashMap<ShellKey, ChatTerminal>,
    files: HostFiles,
}

impl Desktop {
    pub fn open(
        settings_file: Option<PathBuf>,
        system_languages: Vec<String>,
        mut services: Services,
    ) -> Self {
        let opened = settings_file.as_deref().map(settings_file::open);
        let files_folder = settings_file.as_deref().and_then(Path::parent);
        let files_folder =
            files_folder.map_or_else(unshared_folder, |folder| folder.join(OPENED_FILES));
        let Opened {
            settings,
            trouble,
            may_write,
        } = opened.unwrap_or_default();
        let version = services.build.version.to_string();
        let local = services.local_folder.take();
        let log = local
            .as_deref()
            .map(|folder| folder.join(DIAGNOSTICS_FOLDER));
        let (log, diagnostics) = DiagnosticLog::open(log, services.clock.clone(), &version);
        let mut state = State {
            language_choice: settings.language,
            language: settings.language.language(&system_languages),
            appearance: settings.appearance,
            notifies: settings.notifies,
            notifies_with_message: settings.notifies_with_message,
            notifies_about_usage: settings.notifies_about_usage,
            notifies_about_tokens: !settings.token_notifications_off,
            told_usage: settings.told_usage,
            notification_permission: NotificationPermission::default(),
            login_item: LoginItemStatus::default(),
            notifies_silently: settings.notifies_silently,
            system_has_sound: true,
            menu_bar_icon_hidden: settings.menu_bar_icon_hidden,
            dock_number_hidden: settings.dock_number_hidden,
            dock_number_is_blocked: false,
            knows_about_tray: settings.knows_about_tray,
            version,
            checks_every_day: !settings.daily_check_off,
            offline_content: OfflineContent {
                is_on: !settings.offline_content_off,
                ..OfflineContent::default()
            },
            diagnostics,
            unsent: UnsentMessages::default(),
            version_check: VersionCheck::default(),
            new_version: None,
            put_off_version: settings.put_off_version,
            window: settings.window,
            sidebar_width: sidebar_width(settings.sidebar_width.unwrap_or(DEFAULT_SIDEBAR_WIDTH)),
            panel_width: panel_width(settings.panel_width.unwrap_or(DEFAULT_PANEL_WIDTH)),
            settings_page: settings.settings_page,
            settings_saved: true,
            settings_trouble: trouble,
            hosts: settings.hosts.into_iter().map(Host::from).collect(),
            host_page: None,
            host_upkeep: None,
            relays: Vec::new(),
            relay_page: None,
            relay_farewell: None,
            kept_relays: settings.relays,
            hidden_relays: settings.relays_hidden,
            relay_is_unsettled: settings.relay_unsettled,
            plan_usage: Vec::new(),
            chat_usage: None,
            relay_quotas: Vec::new(),
            traffic: NetworkTraffic::default(),
            kept_traffic: settings.traffic,
            shows_usage_left: settings.shows_usage_left,
            shows_account_email: settings.shows_account_email,
            new_devices: Vec::new(),
            tailscale_sign_in: None,
            unfinished_sign_in: None,
            link_notice: None,
            connections_not_saved: None,
            editing_connection: None,
            connection_test: None,
            adding_host: None,
            adding_connection_to: None,
            this_computer: ThisComputer::default(),
            looking_for_this_computer: false,
            left_on_host: None,
            host_keys_left: Vec::new(),
            chat_sort: settings.chat_sort,
            shown_host: settings.shown_host,
            tools_here: Vec::new(),
            new_items: NewItems::default(),
            new_chat: None,
            new_in_source: None,
            tab_terminal: None,
            tab_change: None,
            is_changing_tab: false,
            new_worktree: None,
            tabs_not_in_git: Vec::new(),
            terminal_tab: None,
            mode_not_applied: None,
            layout: None,
            terminal_tabs: Vec::new(),
            chats: Vec::new(),
            beside: Vec::new(),
            search: Typed::default(),
            pinned: settings.pinned_chats,
            muted: settings.muted_chats,
            unread: settings.unread,
            replied_while_away: Vec::new(),
            main: ChatView::of(settings.open_chat.clone(), settings.place),
            windows: settings
                .chat_windows
                .into_iter()
                .map(ChatWindow::from)
                .collect(),
            window_in_front: None,
            guide_behind: false,
            sidebar_hidden: settings.sidebar_hidden,
            text_size: settings.conversation_text_size,
            panel_open: settings.panel_open,
            panel_put_away: false,
            changes: Changes::default(),
            open_diff: None,
            review: Review::default(),
            sidebar_in_front: false,
            closed_workspace: None,
            is_chat_gone: false,
            asked_about_notifications: settings.asked_about_notifications,
            notifications: Vec::new(),
            looked_at: None,
            terminal_text: settings.terminal_text,
            terminal_colors: settings.terminal_colors,
            status_bar_hidden: settings.status_bar_hidden,
            hosts_showing_status_bar: Vec::new(),
            knows_shells_go_on: settings.knows_shells_go_on,
            files_windows: Vec::new(),
            files_allowed: Vec::new(),
            allowed_folders: AllowedFolders::default(),
            transfers_under_way: 0,
            folder_uploads_under_way: 0,
            editors: Vec::new(),
            shell_windows: Vec::new(),
            shell_question: None,
            host_shells: HostShells::default(),
            files: Arc::default(),
        };
        let files_windows = FilesWindows::restored(settings.files, services.temporary.clone());
        state.sidebar_in_front = state.starts_with_list();
        let (reporter, updates) = mpsc::unbounded_channel();
        let reporter = Reporter(reporter);
        let mut hosts = Hosts::default();
        let watching = state.hosts.iter();
        let watching: Vec<_> = watching.map(|host| hosts.add(host.clone())).collect();
        state.shown_host = state.shown_host.take().filter(|host| hosts.has(host));
        let folder = local.as_deref().filter(|_| may_write);
        let offline = Offline::new(
            folder.map(|folder| folder.join(OFFLINE_FOLDER)),
            state.offline_content.is_on,
            services.handle.clone(),
            reporter.clone(),
        );
        if state.settings_trouble.is_none() {
            let hosts = state.hosts.iter().map(|host| host.id.clone());
            offline.keep_hosts(hosts.collect());
        }
        let folder = folder.filter(|_| state.settings_trouble.is_none());
        let unsent = UnsentFile::open(folder.map(|folder| folder.join(UNSENT_FOLDER)));
        let mut outboxes = HashMap::<ChatKey, Outbox>::new();
        for left in unsent.read() {
            if hosts.has(left.chat.host()) {
                let outbox = outboxes.entry(left.chat.clone());
                let outbox = outbox.or_insert_with(|| Outbox::of(&left.chat));
                outbox.restore(left.message.clone());
            }
        }
        outboxes.values_mut().for_each(Outbox::all_restored);
        let keeper = Keeper::new(
            settings_file.filter(|_| may_write),
            state.settings(&hosts, &files_windows),
            matches!(
                state.settings_trouble,
                Some(SettingsTrouble::Damaged { .. })
            ),
            services.handle.clone(),
            reporter.clone(),
        );
        let listening = services.sign_ins.take().map(Work::ListenForSignIns);
        let runner = Runner::new(services, reporter);
        runner.start(listening);
        for work in watching {
            runner.start(work);
        }
        let windows = state.windows.iter();
        let windows = windows.map(|window| (window.chat.clone(), Sight::default()));
        let windows = windows.collect();
        let relays = Relays::new(
            state.kept_relays.clone(),
            state.hidden_relays.clone(),
            state.relay_is_unsettled,
        );
        let traffics = Traffics::new(state.kept_traffic.clone());
        let mut desktop = Self {
            keeper,
            system_languages,
            state,
            runner,
            updates: Some(Updates(updates)),
            hosts,
            main: Sight {
                terminal: ChatTerminal::default(),
                reading: settings.open_chat,
                ..Sight::default()
            },
            windows,
            last_terminal: 0,
            last_page: 0,
            tab_changes: TabChanges::default(),
            worktrees: Worktrees::default(),
            layout: None,
            requests: Requests::default(),
            notifications: Notifications::default(),
            outboxes,
            unsent,
            offline,
            log,
            agent_settings: SettingsBook::default(),
            slash: SlashBook::default(),
            held: Vec::new(),
            asks_about_quota: Vec::new(),
            timed_lines: HashSet::new(),
            counts_a_second: false,
            notes: Notes::default(),
            changes: ChangesBook::default(),
            reviews: Reviews::default(),
            background: Background::default(),
            work_clock: WorkClock::default(),
            adding: Adding::default(),
            editing: Editing::default(),
            testing: Testing::default(),
            host_tools: HostTools::default(),
            new_chats: NewChats::default(),
            looks_at_settings: false,
            new_in_sources: NewInSources::default(),
            upkeep: Upkeep::default(),
            plan_usages: PlanUsages::default(),
            contexts: ContextBook::default(),
            relay_quotas: RelayQuotas::default(),
            traffics,
            relays,
            new_devices: NewDevices::default(),
            sign_ins: TailscaleSignIns::default(),
            opened_links: OpenedLinks::default(),
            checking: None,
            until_next_check: None,
            looking_at: None,
            looks_again_at: None,
            files_windows,
            editors: TextEditors::default(),
            shells: Shells::default(),
            shell_terminals: HashMap::new(),
            files: HostFiles::new(files_folder),
        };
        desktop.keep_files_windows();
        desktop.restart_daily_check();
        desktop.keep_relays();
        desktop.keep_host_keys();
        if let Some(chat) = desktop.main.reading.clone()
            && let Some(outbox) = desktop.outbox(&chat)
        {
            outbox.open();
        }
        desktop.keep_offline();
        desktop.keep_unsent();
        for viewer in desktop.state.viewers() {
            desktop.show_composer(&viewer);
        }
        desktop.log.note_hosts(&desktop.state.hosts);
        if desktop.state.offline_content.chats > 0 {
            desktop.show_chats();
        }
        desktop
    }

    pub fn take_updates(&mut self) -> Option<Updates> {
        self.updates.take()
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn finish_saving(&mut self) {
        if let Ok(now) = Timestamp::try_from(self.runner.now()) {
            self.hosts.note_closing(now);
            self.show_hosts();
        }
        self.keep_traffic();
        let settings = self.state.settings(&self.hosts, &self.files_windows);
        self.state.settings_saved = self.keeper.close(settings);
        self.files.clear();

        self.finish_keeping_offline();
    }

    pub fn note_panics(&self, says_what: bool) {
        self.log.note_panics(says_what);
    }

    pub fn ends(&self) {
        self.log.end();
    }

    pub fn withdraw(&mut self) -> impl Future<Output = ()> + use<> {
        self.adding.close();
        self.editing.close();
        self.new_chats.close();
        self.new_in_sources.close();
        self.new_chats.closes_without_waiting();
        self.files_windows.cancel_everything();
        self.show();
        self.runner.changes_end()
    }

    pub fn terminal(&self, viewer: &Viewer) -> Option<&ChatTerminal> {
        match viewer {
            Viewer::Main => Some(&self.main.terminal),
            Viewer::Window(chat) => self.windows.get(chat).map(|sight| &sight.terminal),
            Viewer::Shell(shell) => self.shell_terminals.get(shell),
        }
    }

    pub fn terminal_mut(&mut self, viewer: &Viewer) -> Option<&mut ChatTerminal> {
        match viewer {
            Viewer::Shell(shell) => self.shell_terminals.get_mut(shell),
            _ => self.sight_mut(viewer).map(|sight| &mut sight.terminal),
        }
    }

    fn sight(&self, viewer: &Viewer) -> Option<&Sight> {
        match viewer {
            Viewer::Main => Some(&self.main),
            Viewer::Window(chat) => self.windows.get(chat),
            Viewer::Shell(_) => None,
        }
    }

    fn sight_mut(&mut self, viewer: &Viewer) -> Option<&mut Sight> {
        match viewer {
            Viewer::Main => Some(&mut self.main),
            Viewer::Window(chat) => self.windows.get_mut(chat),
            Viewer::Shell(_) => None,
        }
    }

    fn reading(&self, viewer: &Viewer) -> Option<&ChatKey> {
        match viewer {
            Viewer::Main => self.main.reading.as_ref(),
            Viewer::Window(chat) => self.windows.get(chat)?.reading.as_ref(),
            Viewer::Shell(_) => None,
        }
    }

    fn first_reading(&self, chat: &ChatKey) -> Option<Viewer> {
        let mut viewers = self.state.viewers().into_iter();
        viewers.find(|viewer| self.reading(viewer) == Some(chat))
    }

    pub fn apply(&mut self, action: Action) {
        if let Action::OnReview(ReviewAct::Send | ReviewAct::SendAsIs) = action {
            self.on_review(ReviewAct::Save);
        }
        match self.hold_back(&self.state.viewer_in_front(), &action) {
            Some(held) => self.hold(held),
            None => self.act(action),
        }
        self.show();
        self.keeper
            .after_action(self.state.settings(&self.hosts, &self.files_windows));
        self.state.settings_saved = self.keeper.is_saved();
    }

    fn act(&mut self, action: Action) {
        match action {
            Action::ChooseLanguage(choice) => {
                self.state.language_choice = choice;
                self.state.language = choice.language(&self.system_languages);
                self.show_chats();
            }
            Action::ChooseAppearance(choice) => self.state.appearance = choice,
            Action::ResizeText(change) => self.state.text_size.change(change),
            Action::PlaceWindow(placement) => self.state.window = Some(placement),
            Action::ResizeSidebar(width) => self.state.sidebar_width = sidebar_width(width),
            Action::ResizeChatPanel(width) => self.state.panel_width = panel_width(width),
            Action::ToggleChatPanel => {
                self.state.panel_open = !self.state.panel_is_open();
                self.state.panel_put_away = false;
            }
            Action::HideChatPanel => self.state.panel_open = false,
            Action::PutChatPanelAway => self.state.panel_put_away = self.state.panel_open,
            Action::BringChatPanelBack => self.state.panel_put_away = false,
            Action::ReloadChanges => self.changes.reload(),
            Action::OpenDiff(path) => {
                self.state.main.pages.clear();
                self.changes.open(&path);
            }
            Action::StepFile(step) => self.changes.step_file(step),
            Action::PointAtRow(row) => self.changes.point_at(row),
            Action::StepChange(step) => self.changes.step_change(step),
            Action::OnReview(act) => self.on_review(act),
            Action::LeavePage if self.state.main.pages.is_empty() => self.changes.close(),
            Action::LeavePage => self.state.main.pages.leave(),
            Action::StopAgent(chat, task) => {
                self.stop_agents(&chat, Some(WorkToStop::Agent(task)));
            }
            Action::StopAgents(chat) => self.stop_agents(&chat, None),
            Action::StopWorkflow(chat, run) => {
                self.stop_agents(&chat, Some(WorkToStop::Workflow(run)));
            }
            Action::DismissAgentStop(chat) => self.background.dismiss(&chat),
            Action::ShowSettingsPage(page) => {
                self.state.settings_page = page;
                self.show_host_page(None);
            }
            Action::TurnNotifications(on) => {
                self.answered_about_notifications();
                self.state.notifies = on;
            }
            Action::ShowMessageInNotifications(on) => self.state.notifies_with_message = on,
            Action::TurnTokenNotifications(on) => self.state.notifies_about_tokens = on,
            Action::TurnUsageNotifications(on) => self.state.notifies_about_usage = on,
            Action::LearnNotificationPermission(permission) => {
                self.state.notification_permission = permission;
            }
            Action::LearnLoginItem(status) => self.state.login_item.learn(status),
            Action::TurnNotificationSound(on) => self.state.notifies_silently = !on,
            Action::LearnNotificationSound(has_sound) => {
                self.state.system_has_sound = has_sound;
            }
            Action::TurnHostNotifications(host, is_on) => {
                self.hosts
                    .change_notifications(&host, |notifications| notifications.turn(is_on));
            }
            Action::TurnNotificationKind(host, kind, is_chosen) => {
                self.hosts.change_notifications(&host, |notifications| {
                    notifications.choose(kind, is_chosen);
                });
            }
            Action::ShowInMenuBar(on) => self.state.menu_bar_icon_hidden = !on,
            Action::ShowDockNumber(on) => self.state.dock_number_hidden = !on,
            Action::LearnDockNumberIsBlocked(is_blocked) => {
                self.state.dock_number_is_blocked = is_blocked;
            }
            Action::LearnAboutTray => self.state.knows_about_tray = true,
            Action::KeepOfflineContent(on) => {
                self.offline.turn(on);
                if on {
                    for viewer in self.state.viewers() {
                        self.conversation_changed(&viewer);
                    }
                }
            }
            Action::ClearOfflineContent => self.offline.clear(),
            Action::DismissUnexpectedClose => {
                self.state.diagnostics.closed_unexpectedly = false;
            }
            Action::ExportDiagnosticLog(file) => {
                if self.state.diagnostics.export != Some(LogExport::Saving) {
                    self.state.diagnostics.export = Some(LogExport::Saving);
                    self.runner.start(Work::ExportLog(self.log.clone(), file));
                }
            }
            Action::CloseLogExport => self.state.diagnostics.export = None,
            Action::CheckEveryDay(on) => {
                if self.state.checks_every_day != on {
                    self.state.checks_every_day = on;
                    self.restart_daily_check();
                }
            }
            Action::CheckForNewVersion => {
                self.state.version_check = VersionCheck::Checking;
                self.check_version();
            }
            Action::PutOffNewVersion => {
                if let Some(offered) = self.state.new_version.take() {
                    self.state.put_off_version = Some(offered.version);
                }
                self.dismiss_version_check();
            }
            Action::DismissVersionCheck => self.dismiss_version_check(),
            Action::LookAtMainWindow(columns) => self.state.looked_at = columns,
            Action::OpenChatWindow(chat) => self.open_window(chat),
            Action::CloseChatWindow(chat) => self.close_window(&chat),
            Action::PlaceChatWindow(chat, placement) => {
                let mut windows = self.state.windows.iter_mut();
                if let Some(window) = windows.find(|window| window.chat == chat) {
                    window.placement = Some(placement);
                }
            }
            Action::LookAtChatWindow(chat) => self.state.window_in_front = chat,
            Action::InView(viewer, act) => self.act_in_view(&viewer, act),
            Action::LookAtSettings(looks) => self.looks_at_settings = looks,
            Action::OpenNotification(tag) => match tag.subject() {
                Subject::Chat(chat) if self.state.window_showing(&chat).is_some() => {
                    self.notifications.take_back(&tag);
                    self.state.unread.unmark(&chat);
                }
                Subject::Chat(chat) if chat.source().is_some() && self.hosts.is_closed(&chat) => {
                    self.notifications.take_back(&tag);
                    if !self.stays_with_new_chat(&chat) {
                        self.layout = None;
                        self.leave_content();
                        self.state.is_chat_gone = true;
                        self.read_selected(&Viewer::Main);
                    }
                }
                Subject::Chat(chat) => self.act(Action::OpenChat(chat)),
                Subject::Host(_) => {
                    if self.state.host_of(&tag).is_some() {
                        self.notifications.take_back(&tag);
                        self.act(Action::ShowSettingsPage(SettingsPage::Hosts));
                    }
                }
                Subject::Service(host) => {
                    if self.hosts.has(&host) {
                        self.notifications.take_back(&tag);
                        self.act(Action::ShowHostPage(host.clone()));
                        let show = UpkeepAct::Show(HostPart::HostService);
                        self.act(Action::OnHost(host, show));
                    }
                }
                Subject::NewDevice => {
                    if let Some(device) = self.new_devices.tagged(&tag) {
                        self.notifications.take_back(&tag);
                        self.new_devices.show(device);
                    }
                }
                Subject::Token(account) => {
                    self.notifications.take_back(&tag);
                    self.act(Action::ShowSettingsPage(SettingsPage::Hosts));
                    if let Some(address) = self.relays.address_of(&account) {
                        self.act(Action::OnRelay(RelayAct::Show(address.to_owned())));
                    }
                }
                Subject::Usage => {
                    self.notifications.take_back(&tag);
                    self.act(Action::ShowSettingsPage(SettingsPage::Usage));
                }
                Subject::Test => self.notifications.take_back(&tag),
            },
            Action::SendTestNotification => {
                if self.state.can_test_notifications() {
                    self.notifications.test(self.state.language);
                }
            }
            Action::OpenLink(link) => self.open_link(&link),
            Action::AnswerLinkNotice(notice, agrees) => self.answer_link_notice(notice, agrees),
            Action::JoinByLink => {
                let to_add = self.adding.join_by_link();
                self.add(to_add);
            }
            Action::ToggleSidebar(Columns::One) => {
                self.state.sidebar_in_front = !self.state.sidebar_in_front;
            }
            Action::ToggleSidebar(Columns::Two) => {
                self.state.sidebar_hidden = !self.state.sidebar_hidden;
            }
            Action::ShowSidebar(Columns::One) => self.state.sidebar_in_front = true,
            Action::ShowSidebar(Columns::Two) => self.state.sidebar_hidden = false,
            Action::NewChat => self.open_new(self.state.new_items.first.clone()),
            Action::NewOn(host) => {
                let first = self.new_items_on(Some(&host)).first;
                self.open_new_on(host, first);
            }
            Action::New(item) => self.open_new(item),
            Action::OnNewChat(act) => self.act_on_new_chat(act),
            Action::OnNewItem(act) => self.act_on_new_item(act),
            Action::AddHost => self.open_guide(None),
            Action::AddConnectionTo(host) => {
                if self.hosts.connections(&host).is_some() {
                    self.open_guide(Some(host));
                }
            }
            Action::ReinstallHostService(host) => self.reinstall(&host),
            Action::GoOnSettingUp => self.adding.go_on_setting_up(),
            Action::StopWaitingForInstall => self.adding.stop_waiting_for_install(),
            Action::PairHost(pasted) => match PairingLink::found_in(pasted.text()) {
                Ok(link) => self.start_adding(Way::Link(link)),
                Err(problem) => self.adding.cannot_use(problem),
            },
            Action::UseRelay => self.adding.use_relay(),
            Action::EnterAddress => self.adding.enter_address(),
            Action::PairAt { address, code } => match whole_address(address.text()) {
                Some(address) => self.start_adding(Way::Address(address, code)),
                None => self.adding.not_an_address(),
            },
            Action::ConfirmFingerprint => self.adding.confirm_fingerprint(),
            Action::EnterSshDestination => self.adding.enter_ssh_destination(),
            Action::JoinOverSsh(typed) => match destination_in(typed.text()) {
                Some(destination) => self.start_adding(Way::Ssh(destination)),
                None => self.adding.not_a_destination(),
            },
            Action::ConfirmHostKey => self.adding.confirm_host_key(),
            Action::PasteAnotherLink => {
                self.adding.paste_another();
                self.look_for_this_computer();
            }
            Action::LookForThisComputer => self.look_for_this_computer(),
            Action::JoinThisComputer => self.start_adding(Way::ThisComputer),
            Action::AddAsConnectionMethod => self.adding.agree(),
            Action::CancelAddingHost => {
                self.adding.close();
                self.state.sidebar_in_front = self.state.starts_with_list();
            }
            Action::FinishAddingHost { name } => {
                self.state.sidebar_in_front = !self.state.asks_about_notifications();
                if let Some(host) = self.adding.close() {
                    self.rename(&host, &name);
                }
            }
            Action::RenameHost(host, name) => self.rename(&host, &name),
            Action::ChooseHostIcon(host, icon) => self.hosts.choose_icon(&host, icon),
            Action::RemoveHost(host) => self.remove_host(host),
            Action::RemoveConnection(host, connection) => {
                self.remove_connection(SignInKey { host, connection });
            }
            Action::ShowHostPage(host) => {
                if self.hosts.has(&host) {
                    self.state.settings_page = SettingsPage::Hosts;
                    self.show_host_page(Some(host));
                }
            }
            Action::LeaveHostPage => self.show_host_page(None),
            Action::AllowNewDevice(device, code) => self.answer_new_device(device, Some(code)),
            Action::RefuseNewDevice(device) => self.answer_new_device(device, None),
            Action::NewDeviceAppears(device) => self.new_devices.appears(device),
            Action::PutNewDeviceAway(device) => self.new_devices.put_away(device),
            Action::ShowNewDevice(device) => self.new_devices.show(device),
            Action::DismissNewDevice(device) => self.new_devices.dismiss(device),
            Action::TailscaleSignInOpened(sign_in) => self.sign_ins.opened(sign_in),
            Action::CancelTailscaleSignIn(sign_in) => self.sign_ins.over(sign_in),
            Action::DismissUnfinishedSignIn => self.sign_ins.dismiss(),
            Action::OnHost(host, act) => self.tend(&host, act),
            Action::OnRelay(act) => self.act_on_relay(act),
            Action::EditConnection(host, connection) => {
                let connections = self.hosts.connections(&host);
                if let Some(method) = connections.and_then(|known| known.get(&connection)) {
                    self.editing.open(&host, method);
                }
            }
            Action::SaveConnection(draft) => self.save_connection(draft),
            Action::SaveConnectionAnyway => {
                if let Some((key, address)) = self.editing.to_save_anyway() {
                    let left = self.ssh_destination(&key);
                    if self.change_address(&key, address) {
                        self.editing.close();
                        if let Some(left) = left {
                            self.runner.start(Work::ForgetHostKey(key, left));
                        }
                    } else {
                        let left_on_host = false;
                        let why = PairingFailure::NotSaved { left_on_host };
                        self.editing.is_not_changed(WhyNotChanged::Failed(why));
                    }
                }
            }
            Action::ConfirmWhileEditing => self.editing.confirm(),
            Action::CancelEditing => self.editing.cancel(),
            Action::TestConnection(host) => self.test_connection(&host),
            Action::CloseConnectionTest => {
                let then = self.testing.close();
                self.after_test(then);
            }
            Action::UseConnection(host, connection) => {
                self.change_connections(&host, |connections| connections.choose(&connection));
            }
            Action::MoveConnection(host, connection, place) => {
                self.change_connections(&host, |connections| connections.put(&connection, place));
            }
            Action::TryOtherConnections(host, tries) => {
                self.change_connections(&host, |connections| connections.try_others(tries));
            }
            Action::DeclineBackup(host) => self.hosts.decline_backup(&host),
            Action::TryRelayToo(host, tries) => {
                self.change_connections(&host, |connections| connections.try_relay(tries));
            }
            Action::SwitchBack(host) => {
                let work = self.hosts.switch_back(&host);
                self.runner.start(work);
                self.show_chats();
            }
            Action::ResumeConnection(host, connection) => {
                let work = self.hosts.resume(&SignInKey { host, connection });
                self.runner.start(work);
            }
            Action::TryHostAgain(host) => {
                let work = self.hosts.try_again(&host);
                self.runner.start(work);
            }
            Action::ReloadHost(host) => self.reload_host(&host),
            Action::ReloadHosts => self.reload_hosts(),
            Action::Reload(viewer) => self.reload(&viewer),
            Action::SeeUsage(is_seen) => {
                self.plan_usages.see(is_seen);
                self.relay_quotas.see(is_seen);
            }
            Action::ReadUsageAgain(agent, host) => {
                self.plan_usages.read_again(agent, &host, &self.state.hosts);
            }
            Action::ReloadChatUsage => self.contexts.reload(),
            Action::ReadRelayQuotaAgain(address) => {
                self.relay_quotas.read_again(&address, &self.state.hosts);
            }
            Action::OnTraffic(act) => {
                if let Some(today) = self.today() {
                    let is_reset = act == TrafficAct::Reset;
                    self.traffics.act(act, today);
                    if is_reset {
                        self.keep_traffic();
                        self.keeper
                            .now(self.state.settings(&self.hosts, &self.files_windows));
                    }
                }
            }
            Action::ReloadUsage => {
                self.plan_usages.read_all_again(&self.state.hosts);
                self.relay_quotas.read_all_again();
            }
            Action::ShowUsageLeft(shows_left) => self.state.shows_usage_left = shows_left,
            Action::ShowAccountEmail(shows_email) => {
                self.state.shows_account_email = shows_email;
            }
            Action::SearchChats(typed) => self.state.search = typed,
            Action::SortChats(sort) => {
                self.state.chat_sort = sort;
                self.show_chats();
            }
            Action::ShowHost(host) => {
                self.state.shown_host = host.filter(|host| self.hosts.has(host));
            }
            Action::TogglePin(chat) => {
                let chat = chat.whole_tab();
                let is_known = self.hosts.has(chat.host());
                toggle(&mut self.state.pinned, chat, is_known);
            }
            Action::ToggleMute(chat) => {
                let chat = chat.whole_tab();
                let is_known = self.hosts.has(chat.host());
                if self.state.is_muted(&chat) {
                    let (hosts, requests) = (&self.hosts, &self.requests);
                    self.notifications.unmuted(&chat, hosts, requests);
                }
                toggle(&mut self.state.muted, chat, is_known);
            }
            Action::MarkUnread(chat) => {
                let chat = chat.whole_tab();
                if self.state.chat(&chat).is_some() {
                    self.state.unread.mark(chat);
                }
            }
            Action::RenameTab(chat) => {
                if self.state.tabs_blocked(&chat).is_none()
                    && let Some(known) = self.hosts.chat(&chat)
                {
                    self.tab_changes.rename(chat, known);
                }
            }
            Action::CloseTab(chat) => {
                if self.state.tabs_blocked(&chat).is_none()
                    && let Some(known) = self.hosts.chat(&chat)
                {
                    let look = self.tab_changes.close(chat, known);
                    self.change_tab(look);
                }
            }
            Action::RenameWorkspace(tab) => {
                if self.state.workspace_blocked(&tab).is_none()
                    && let Some((workspace, _)) = self.hosts.tab(&tab)
                {
                    self.tab_changes.rename_workspace(tab, workspace);
                }
            }
            Action::CloseWorkspace(tab) => {
                if self.state.workspace_blocked(&tab).is_none()
                    && let Some((workspace, _)) = self.hosts.tab(&tab)
                {
                    let look = self.tab_changes.close_workspace(tab, workspace);
                    self.change_tab(look);
                }
            }
            Action::OnTab(act) => match act {
                TabAct::Write(name) => self.tab_changes.write(name),
                TabAct::Dismiss => self.tab_changes.dismiss(),
                TabAct::WindowClosed => self.tab_changes.window_closed(),
                TabAct::Rename => {
                    let rename = self.tab_changes.send_name();
                    self.change_tab(rename);
                }
                TabAct::Answer { question, closes } => {
                    let close = self.tab_changes.answer(question, closes);
                    self.change_tab(close);
                }
            },
            Action::NewWorktree(tab) => {
                let is_making = self.new_chats.is_starting() || self.state.new_in_source.is_some();
                let waits = is_making && self.stays_with_new_chat(&tab);
                if !waits
                    && self.state.tabs_blocked(&tab).is_none()
                    && self.state.workspace_not_in_git(&tab).is_none()
                    && let Some((workspace, _)) = self.hosts.tab(&tab)
                {
                    self.worktrees.open(tab.host().clone(), workspace);
                }
            }
            Action::OnWorktree(act) => match act {
                WorktreeAct::Write(branch) => self.worktrees.write(branch),
                WorktreeAct::Dismiss => self.worktrees.dismiss(),
                WorktreeAct::Create => self.create_worktree(),
            },
            Action::OpenChat(chat) => {
                if !self.hosts.is_closed(&chat) {
                    self.open_chat(chat);
                }
            }
            Action::OpenSelectedChat => {
                let shown = self.state.shown_keys();
                let selected = shown.iter().find(|chat| self.state.is_selected(chat));
                if let Some(chat) = selected.or(shown.first()) {
                    self.open_chat(chat.clone());
                }
            }
            Action::MoveSelection(step) => {
                if let Some(chat) = self.next_chat(step, false)
                    && !self.stays_with_new_chat(&chat)
                {
                    let is_another = !self.state.is_selected(&chat);
                    self.select(chat.clone());
                    if is_another && self.state.is_looked_at(&chat) {
                        self.state.unread.unmark(&chat);
                    }
                }
            }
            Action::StepChat(step) => {
                if let Some(chat) = self.next_chat(step, true) {
                    self.open_chat(chat);
                }
            }
            Action::OpenNextNeedingYou => {
                if let Some(chat) = self.state.next_needing_you() {
                    self.open_chat(chat.key.clone());
                }
            }
            Action::DismissLeftOnHost => self.state.left_on_host = None,
            Action::DismissHostKeysLeft => self.state.host_keys_left.clear(),
            Action::DismissSettingsTrouble => {
                let trouble = self.state.settings_trouble.take();
                if matches!(trouble, Some(SettingsTrouble::Damaged { .. })) {
                    self.keeper.replace_damaged();
                }
            }
            Action::ShowLayout(chat) => self.show_layout(&chat),
            Action::ShowLayoutOfTerminal => {
                if let Some(tab) = self.terminal_tab() {
                    self.state.main.selected = None;
                    self.layout = Some(tab);
                }
            }
            Action::LeaveLayout => self.layout = None,
            Action::ReadLayoutAgain => self.read_layout_again(),
            Action::OpenPane(pane) => self.open_pane(&pane),
            Action::OpenTerminalTab(tab) => self.open_terminal_tab(tab),
            Action::OnRequest(key, act) => self.act_on_request(key, act),
            Action::Write(chat, text) => {
                let end = Caret::At(text.text().len());
                self.write(&chat, text, end);
            }
            Action::WriteAt(chat, text, caret) => self.write(&chat, text, caret),
            Action::OnSlashMenu(chat, act) => self.act_on_slash_menu(&chat, act),
            Action::TakeSuggestion(chat) => self.take_suggestion(&chat),
            Action::Quote(chat, text) => {
                if matches!(self.hosts.may_act(&chat), Ok(_) | Err(Blocked::Offline))
                    && let Some(outbox) = self.outbox(&chat)
                {
                    outbox.quote(text.text());
                }
            }
            Action::RemoveQuote(chat) => {
                if let Some(outbox) = self.outbox(&chat) {
                    outbox.remove_quote();
                }
            }
            Action::EditOutgoing(chat, id) => {
                if let Some(outbox) = self.outbox(&chat) {
                    outbox.edit(id);
                }
                self.taken_back(&chat, id);
            }
            Action::DismissOutgoing(chat, id) => {
                if let Some(outbox) = self.outbox(&chat) {
                    outbox.dismiss(id);
                    self.has_room_in_line(&chat.host);
                    self.send_next(&chat);
                }
                self.taken_back(&chat, id);
            }
            Action::Stop(chat) => self.stop(&chat),
            Action::Switch(chat, wanted) => self.switch(&chat, wanted),
            Action::SendAnyway(viewer) => {
                let held = self.held.iter().position(|held| held.viewer == viewer);
                if let Some(place) = held {
                    match self.held.remove(place).action {
                        Action::Send(chat) => self.send_from(&viewer, chat),
                        action => self.act(action),
                    }
                }
            }
            Action::BackToEditing(viewer) => self.held.retain(|held| held.viewer != viewer),
            Action::Send(chat) => self.send_from(&self.state.viewer_in_front(), chat),
            Action::UseQuota(viewer, chat, may_use) => self.use_quota(&viewer, chat, may_use),
            Action::Attach(chat, what) => self.attach(&chat, what),
            Action::RemoveAttachment(chat, id) => {
                if let Some(outbox) = self.outbox(&chat) {
                    outbox.remove_attachment(id);
                    self.read_attached(&chat);
                    self.go_on(&chat);
                }
            }
            Action::DismissNotAttached(chat) => {
                if let Some(outbox) = self.outbox(&chat) {
                    outbox.tray_mut().dismiss();
                }
            }
            Action::ForceQuit(chat) => self.force_quit(&chat),
            Action::OnNote(chat, note, act) => self.on_note(&chat, note, act),
            Action::AllowNotes(host) => self.hosts.allow_notes(&host),
            Action::UndoNotes(host) => self.undo_notes(&host),
            Action::DismissForceQuit(chat) => {
                if let Some(outbox) = self.outboxes.get_mut(&chat) {
                    outbox.dismiss_force_quit();
                }
            }
            Action::OnFile(file, act) => {
                let is_connected = self.hosts.is_reached(&file.host);
                self.files.act(&file, act, is_connected);
            }
            Action::SendAgain(chat, id) if self.is_offline(&chat) => {
                self.queue(&chat, |outbox, in_line, is_full| {
                    outbox.queue_again(id, in_line, is_full);
                });
            }
            Action::SendAgain(chat, id) => {
                let in_line = self.in_line(&chat);
                let to = self.now_with(&chat).unwrap_or_default();
                self.send(&chat, |outbox| outbox.send_again(id, in_line, to));
            }
            Action::OpenFiles(host) => self.open_files(&host, None),
            Action::ShowInFiles(host, path) => self.open_files(&host, Some(path)),
            Action::CloseFiles(host) => self.files_windows.close(&host),
            Action::PlaceFiles(host, placement) => {
                self.files_windows.place_window(&host, placement)
            }
            Action::AllowFiles(host, is_allowed) => {
                if self.hosts.has(&host) {
                    self.files_windows.allow(&host, is_allowed);
                    if !is_allowed {
                        self.editors.forget(&host);
                    }
                }
            }
            Action::OnFiles(host, act) => {
                if self.hosts.has(&host) {
                    let language = self.state.language;
                    self.files_windows.act(&host, act, &self.hosts, language);
                }
            }
            Action::OnEditor(editor, act) => {
                self.editors
                    .act(editor, act, &self.hosts, &self.files_windows)
            }
            Action::OnShell(host, act) => {
                if let ShellAct::OpenAnotherIn(shell) = &act
                    && let Some(terminal) = self.shell_terminals.get_mut(shell)
                {
                    terminal.leave();
                }
                let knows = &mut self.state.knows_shells_go_on;
                self.shells.act(&host, act, &self.hosts, knows);
            }
            Action::StepTerminalText(step) => {
                self.state.terminal_text = self.state.terminal_text.stepped(step);
            }
            Action::ResetTerminalText => self.state.terminal_text = TerminalTextSize::default(),
            Action::ChooseTerminalColors(colors) => self.state.terminal_colors = colors,
            Action::ShowStatusBar(is_shown) => {
                self.state.status_bar_hidden = !is_shown;
                let windows = self.windows.values_mut();
                for sight in [&mut self.main].into_iter().chain(windows) {
                    sight.terminal.shows_status_bar();
                }
            }
        }
    }

    fn act_in_view(&mut self, viewer: &Viewer, act: ViewAct) {
        let Some(view) = self.state.view_mut(viewer) else {
            return;
        };
        match act {
            ViewAct::LeaveAt(chat, place) => {
                if view.selected.as_ref() == Some(&chat) {
                    view.conversation.leave_at(place);
                }
            }
            ViewAct::LoadOlderMessages => {
                if view.conversation.wants_older() {
                    self.read_older(viewer);
                }
            }
            ViewAct::ToggleSteps(steps) => view.conversation.toggle_steps(&steps),
            ViewAct::Find
            | ViewAct::FindText(_)
            | ViewAct::FindNext
            | ViewAct::FindPrevious
            | ViewAct::StopFinding
            | ViewAct::GoOnFinding
            | ViewAct::LeaveFinding => {
                if view.conversation.find(act) {
                    self.read_older(viewer);
                }
            }
            ViewAct::ReloadConversation => self.reload_conversation(viewer),
            ViewAct::OpenWork(call) => {
                view.pages.clear();
                self.open_page(viewer, PageAct::OpenWork(call));
            }
            ViewAct::OpenOutput(step) => {
                view.pages.clear();
                self.open_page(viewer, PageAct::OpenOutput(step));
            }
            ViewAct::InPage(act) => self.act_in_page(viewer, act),
            ViewAct::ToggleAway => view.conversation.toggle_away(),
            ViewAct::ShowTerminal => self.switch_to_terminal(viewer, true),
            ViewAct::ShowConversation => self.switch_to_terminal(viewer, false),
            ViewAct::DismissRequestNotices => {
                if let Some(place) = self.chat_place(viewer) {
                    self.requests.dismiss(&place);
                }
            }
            ViewAct::SeeTerminal(_)
            | ViewAct::FitTerminal(_)
            | ViewAct::OpenTerminalAgain
            | ViewAct::TakeOverTerminal
            | ViewAct::FitTerminalHere => {
                if let Some(terminal) = self.terminal_mut(viewer) {
                    match act {
                        ViewAct::SeeTerminal(in_sight) => terminal.see(in_sight),
                        ViewAct::FitTerminal(size) => terminal.fit(size),
                        ViewAct::FitTerminalHere => terminal.fit_here(),
                        act => terminal.open_again(act == ViewAct::TakeOverTerminal),
                    }
                }
            }
        }
    }

    fn act_in_page(&mut self, viewer: &Viewer, act: PageAct) {
        let Some(view) = self.state.view_mut(viewer) else {
            return;
        };
        let pages = &mut view.pages;
        match act {
            PageAct::Leave => pages.leave(),
            PageAct::ReadAgain => self.read_page_again(viewer),
            PageAct::ToggleSteps(steps) => {
                if let Some(conversation) = pages.conversation_mut() {
                    conversation.toggle_steps(&steps);
                }
            }
            PageAct::LoadOlderMessages => {
                let conversation = pages.conversation_mut();
                if conversation.is_some_and(Conversation::wants_older) {
                    self.read_older_in_page(viewer);
                }
            }
            PageAct::OpenWork(_) | PageAct::OpenOutput(_) => self.open_page(viewer, act),
        }
    }

    fn open_page(&mut self, viewer: &Viewer, act: PageAct) {
        self.last_page += 1;
        let (number, language) = (self.last_page, self.state.language);
        let Some(view) = self.state.view_mut(viewer) else {
            return;
        };
        let (pages, chat) = (&mut view.pages, &view.conversation);
        match act {
            PageAct::OpenWork(call) => pages.open_work(&call, chat, number),
            PageAct::OpenOutput(step) => pages.open_output(&step, chat, number, language),
            _ => {}
        }
        if *viewer == Viewer::Main && !pages.is_empty() {
            self.changes.close();
        }
    }

    fn read_page_again(&mut self, viewer: &Viewer) {
        if let Some(sight) = self.sight_mut(viewer) {
            sight.page = None;
        }
        let view = self.state.view_mut(viewer);
        match view.and_then(|view| view.pages.front_mut()) {
            Some(Page::Agent(_)) => {
                if let Some((host, _)) = self.sight(viewer).and_then(|sight| sight.agent.as_ref()) {
                    self.hosts.read_again(&Reader::Page(viewer.clone()), host);
                }
            }
            Some(Page::Output(output)) => output.read_again(),
            Some(Page::Workflow(_)) | None => {}
        }
    }

    fn read_older_in_page(&self, viewer: &Viewer) {
        if let Some((host, _)) = self.sight(viewer).and_then(|sight| sight.agent.as_ref()) {
            self.hosts.read_older(&Reader::Page(viewer.clone()), host);
        }
    }

    fn agent_went_on(
        &mut self,
        viewer: &Viewer,
        id: &relay::ConversationId,
        change: Result<Change, Cause>,
    ) {
        let now = self.now();
        let view = self.state.view_mut(viewer);
        let conversation = view.and_then(|view| view.pages.conversation_mut());
        let Some(conversation) = conversation.filter(|conversation| conversation.id() == Some(id))
        else {
            return;
        };
        match change {
            Ok(change) => {
                let wants_older = conversation.change(change);
                conversation.was_read(now);
                if wants_older {
                    self.read_older_in_page(viewer);
                }
            }
            Err(error) => conversation.failed(error),
        }
    }

    fn keep_page(&mut self, viewer: &Viewer) {
        let chat = self.reading(viewer);
        let connection = chat.and_then(|chat| self.hosts.reads(chat));
        let host = chat.map(|chat| chat.host().clone());
        let abilities = host.as_ref().and_then(|host| self.hosts.abilities(host));
        let mut last_page = self.last_page;
        let Some(view) = self.state.view_mut(viewer) else {
            return;
        };
        view.host_reads_outputs = abilities.is_none_or(|abilities| abilities.outputs);
        view.host_tells_running_output =
            abilities.is_some_and(|abilities| abilities.running_output);
        view.pages.follow(&view.conversation, &mut last_page);
        if let Some((page, abilities)) = view.pages.front_mut().zip(abilities) {
            page.learn_ability(abilities);
        }
        let agent = host.zip(view.pages.followed().cloned());
        self.last_page = last_page;
        let page = view.pages.front();
        let wanted = page.and_then(|page| Some((page.number()?, page.wanted()?)));
        self.follow_agent(viewer, agent);
        let Some(sight) = self.sight_mut(viewer) else {
            return;
        };
        let Some((number, wanted)) = wanted else {
            sight.page = None;
            return;
        };
        let reads = sight.page.as_ref().filter(|read| read.number == number);
        let reads = reads.map(|read| read.connection.clone());
        let Some(connection) = connection else {
            let view = self.state.view_mut(viewer);
            if let Some(page) = view.and_then(|view| view.pages.front_mut()) {
                page.lost_the_line();
            }
            return;
        };
        let line = Arc::downgrade(&connection);
        if reads.is_some_and(|read| read.ptr_eq(&line)) {
            return;
        }
        let hold = Hold::new();
        let held = hold.held();
        sight.page = Some(PageRead {
            number,
            connection: line,
            _hold: hold,
        });
        let to_read = ToReadPage {
            number,
            connection,
            wanted,
        };
        self.runner.start(Work::ReadPage(to_read, held));
    }

    fn follow_agent(&mut self, viewer: &Viewer, wanted: Option<(HostId, relay::ConversationId)>) {
        let Some(sight) = self.sight_mut(viewer) else {
            return;
        };
        if sight.agent == wanted {
            return;
        }
        let left = replace(&mut sight.agent, wanted.clone());
        let reader = Reader::Page(viewer.clone());
        let is_elsewhere =
            |(host, _): &(HostId, _)| wanted.as_ref().is_none_or(|(wanted, _)| wanted != host);
        if let Some((host, _)) = left.filter(is_elsewhere) {
            self.hosts.read(&reader, &host, None);
        }
        if let Some((host, id)) = wanted {
            self.hosts.read(&reader, &host, Some(id));
        }
    }

    fn open_window(&mut self, chat: ChatKey) {
        let may_open = self.hosts.has(chat.host()) && !self.hosts.is_closed(&chat);
        if !may_open {
            return;
        }
        self.notifications.take_back(&NotificationTag::of(&chat));
        self.state.unread.unmark(&chat);
        if self.state.window_showing(&chat).is_some() {
            return;
        }
        self.windows.insert(chat.clone(), Sight::default());
        self.state.windows.push(ChatWindow::new(chat.clone(), None));
        self.show_beside();
        self.read_selected(&Viewer::Window(chat));
    }

    fn close_window(&mut self, chat: &ChatKey) {
        self.follow_agent(&Viewer::Window(chat.clone()), None);
        self.stop_reading(&Viewer::Window(chat.clone()));
        self.requests.stop_looking(&Viewer::Window(chat.clone()));
        self.windows.remove(chat);
        self.state.windows.retain(|window| window.chat != *chat);
        self.state.window_in_front.take_if(|front| front == chat);
    }

    pub fn receive(&mut self, update: Update) {
        self.take_in(update.0);
        self.show();
        self.keeper
            .after_update(self.state.settings(&self.hosts, &self.files_windows));
        self.state.settings_saved = self.keeper.is_saved();
    }

    fn show(&mut self) {
        if let Ok(now) = Timestamp::try_from(self.runner.now()) {
            self.hosts.note_lost(now);
        }
        self.show_hosts();
        self.keep_windows();
        self.keep_editing();
        self.state.editing_connection = self.editing.shown();
        if let Some(host) = self.testing.host()
            && self.hosts.connections(host).is_none()
        {
            let _ = self.testing.close();
        }
        self.state.connection_test = self.testing.shown();
        self.state.adding_host = self.adding.shown();
        self.state.adding_connection_to = self.adding.to().cloned();
        self.state.this_computer = self.adding.this_computer();
        self.state.looking_for_this_computer = self.adding.is_looking();
        self.keep_host_tools();
        self.keep_new_in_source();
        self.keep_new_chat();
        self.keep_tab_changes();
        self.keep_layout();
        self.keep_worktrees();
        if !matches!(self.state.content(), Content::NothingSelected) {
            self.state.closed_workspace = None;
            self.state.is_chat_gone = false;
        }
        for viewer in self.state.viewers() {
            self.keep_reloading(&viewer);
            self.keep_page(&viewer);
            self.keep_terminal(&viewer);
            self.keep_requests(&viewer);
        }
        self.keep_shells();
        self.keep_status_bars();
        self.keep_files_windows();
        self.keep_held();
        self.keep_asking_about_quota();
        self.keep_mode_check();
        for viewer in self.state.viewers() {
            self.read_commands(&viewer);
            self.show_composer(&viewer);
            self.keep_agent_settings(&viewer);
        }
        self.count_host_commands();
        self.keep_notes();
        self.keep_files();
        self.keep_changes();
        self.keep_review();
        self.keep_background();
        self.keep_read();
        self.keep_new_devices();
        self.keep_sign_ins();
        self.keep_opened_links();
        self.keep_relays();
        self.keep_host_keys();
        self.keep_service_news();
        self.keep_notifications();
        self.keep_upkeep();
        self.keep_plan_usage();
        self.keep_offline();
        self.keep_unsent();
        self.log.note_hosts(&self.state.hosts);
        self.keep_relay_quotas();
        self.keep_traffic();
    }

    fn take_in(&mut self, event: Event) {
        match event {
            Event::SettingsWritten => {}
            Event::DayPassed => self.restart_daily_check(),
            Event::VersionChecked(checked) => self.version_checked(checked),
            Event::LookAgain => self.looks_again_at = None,
            Event::NewChatWaited(ticket) => {
                self.new_chats.waited(ticket);
                self.new_in_sources.waited(ticket);
            }
            Event::SettingsWaited(ticket) => self.agent_settings.waited(ticket),
            Event::CommandsWaited(ticket) => self.slash.waited(ticket),
            Event::SecondPassed => self.counts_a_second = false,
            Event::ToolsWaited(ticket) => self.host_tools.waited(ticket),
            Event::Terminal(number, news) => {
                let windows = self.windows.values_mut();
                let mut sights = [&mut self.main].into_iter().chain(windows);
                if let Some(sight) = sights.find(|sight| sight.terminal.has_session(number)) {
                    sight.terminal.heard(news);
                    return;
                }
                let mut shells = self.shell_terminals.iter_mut();
                if let Some((key, terminal)) =
                    shells.find(|(_, terminal)| terminal.has_session(number))
                {
                    if let TerminalNews::ShellOpened(shell) = &news {
                        self.shells.was_opened(key, shell.clone());
                    }
                    terminal.heard(news);
                }
            }
            Event::Transfer(id, news) => self.files_windows.heard(id, news),
            Event::StatusBarIsDue(number) => {
                if let Some(terminal) = self.terminal_numbered(number) {
                    terminal.may_read_status_bar_again();
                }
            }
            Event::Request(news) => {
                self.requests.heard(news);
                self.show_chats();
            }
            Event::AbsenceCounted(counted) => {
                self.notifications
                    .counted(&counted, &self.hosts, &self.state);
            }
            Event::WaitCounted(counted) => self.notifications.wait_counted(&counted),
            Event::Offline(shelved) => self.shelved(shelved),
            Event::LogExported(file, is_saved) => {
                let diagnostics = &mut self.state.diagnostics;
                diagnostics.closed_unexpectedly &= !is_saved;
                diagnostics.export = Some(match is_saved {
                    true => LogExport::Saved(file),
                    false => LogExport::NotSaved,
                });
            }
            Event::KeepsOfflineNow => self.keep_changed_offline(),
            Event::CaughtUpWasTold(viewer, ticket) => {
                if let Some(view) = self.state.view_mut(&viewer) {
                    view.conversation.told_caught_up(ticket);
                }
            }
            Event::MessageIsLate(number) => self.notifications.message_is_late(number),
            Event::FileWentOn(file, number, progress) => {
                self.files.went_on(&file, number, &progress);
            }
            Event::FileWasRead(chat, id, read) => {
                if let Some(outbox) = self.outbox(&chat) {
                    outbox.file_was_read(id, read);
                    self.read_attached(&chat);
                }
            }
            Event::UploadWentOn(chat, ticket, sent) => {
                if let Some(outbox) = self.outboxes.get_mut(&chat) {
                    outbox.tray_mut().went_on(ticket, sent);
                }
            }
            Event::Page(number, news) => {
                let reads = |viewer: &Viewer| {
                    let page = self.sight(viewer).and_then(|sight| sight.page.as_ref());
                    page.is_some_and(|page| page.number == number)
                };
                let viewer = self.state.viewers().into_iter().find(reads);
                if let Some(view) = viewer.and_then(|viewer| self.state.view_mut(&viewer)) {
                    view.pages.heard(number, news);
                }
            }
            Event::Workflow(number, news) => self.background.heard(number, news),
            Event::Finished(host, batch, done) => {
                if self.hosts.awaits(&host, batch) {
                    self.finished(done);
                }
            }
            Event::ThisComputer(found) => self.adding.found(found),
            Event::Adding(attempt, progress) => {
                if let Some(outcome) = self.adding.heard(attempt, progress) {
                    self.paired(outcome);
                }
            }
            Event::Editing(attempt, news) => match self.editing.heard(attempt, news) {
                Some(Edited::Changed(key, address, kept)) => {
                    if self.change_address(&key, address) {
                        let _ = kept.send(());
                        self.editing.close();
                    }
                }
                Some(Edited::LeftBehind(host)) => self.left_behind(host.as_ref()),
                None => {}
            },
            Event::RelayChanged(changed) => self.relay_changed(changed),
            Event::Tested(number, news) => {
                let then = self.testing.heard(number, news);
                self.after_test(then);
            }
            Event::LeftBehind(host) => self.left_behind(Some(&host)),
            Event::HostKeyStays(destination) => {
                let left = &mut self.state.host_keys_left;
                if !left.contains(&destination) {
                    left.push(destination);
                }
            }
            Event::Watched(host, _, _, News::TakesLong)
                if self.sign_ins.is_signing_in_to(&host) => {}
            Event::Watched(host, generation, now, news) => {
                let was = self.statuses_here();
                let now = (now, self.now());
                if let Some(heard) = self.hosts.heard(&host, generation, now, news) {
                    self.heard(&host, heard, was);
                }
            }
            Event::NotesAreDue => {
                self.notes.waited();
                self.background.waited();
            }
            Event::WaitedInLine(host) => self.waited_in_line(&host),
            Event::WaitedToStop(chat, wait) => {
                let is_connected = self.hosts.is_connected(chat.host());
                if let Some(outbox) = self.outboxes.get_mut(&chat) {
                    let waits_on = outbox.waited(wait, is_connected);
                    self.wait_to_stop(&chat, waits_on);
                }
            }
            Event::ReloadTakesLong(what, number) => match what {
                Reloads::Host(host) => self.hosts.reload_takes_long(&host, number),
                Reloads::Conversation(viewer) => {
                    if let Some(view) = self.state.view_mut(&viewer) {
                        view.conversation.reload_takes_long(number);
                    }
                }
            },
            Event::Removed(key, result) => self.removed(&key, result),
            Event::AskedToSignIn(asked) => {
                let wait = self.sign_ins.asked(asked, &self.state.hosts);
                self.runner.start(wait);
            }
            Event::SignInOver(sign_in) => self.sign_ins.over(sign_in),
            Event::RelaySetup(number, news) => {
                let work = self.relays.heard(number, news);
                self.runner.start(work);
            }
            Event::RelayTokenKept(number, ready, kept) => {
                if let Some(now) = self.moment() {
                    self.relays.token_kept(number, &ready, kept, &now);
                }
            }
            Event::RelayTokenDeleted(address, deleted) => {
                self.relays.token_deleted(&address, deleted);
            }
            Event::RelayTokenChecked(account, checked) => {
                if let Some(now) = self.moment() {
                    self.relays.token_checked(&account, checked, &now);
                }
            }
            Event::RelayTended(number, address, tended) => {
                if matches!(tended, RelayTended::Deleted) {
                    self.go_around(&address);
                }
                for work in self.relays.was_tended(number, address, tended) {
                    self.runner.start(work);
                }
            }
            Event::RelayTokenGone(account) => self.relays.token_is_gone(&account),
            Event::RelayLookedAt(address, version) => self.relays.looked_at(&address, version),
            Event::RelayFound(key, relay) => self.hosts.note_relay(&key, relay),
            Event::RelayNotRead(key) => self.relays.look_for_again(&key),
            Event::RelaysAreDue => self.relays.is_due(),
            Event::Metered(host, meter) => {
                if let Some(today) = self.today() {
                    self.traffics.follow(host, meter, today);
                }
            }
            Event::TrafficIsDue => {
                self.traffics.is_due();
                self.keep_traffic();
                self.keeper
                    .catch_up(self.state.settings(&self.hosts, &self.files_windows));
            }
            Event::UsageIsDue => self.plan_usages.is_due(),
            Event::RelayJoined(number, host, joined) => self.relay_joined(number, &host, joined),
            Event::WaitedForRelayOnHost(number) => {
                if let Some(now) = self.now() {
                    self.relays.waited_for_host(number, now);
                }
            }
            Event::NewDeviceWaited(wait) => self.new_devices.waited(wait, &self.hosts),
            Event::UpkeepWaited(host, ticket) => self.upkeep.waited(&host, ticket),
            Event::HostServiceRemoved(host, removed) => {
                self.upkeep.service_removed(&host, removed);
            }
        }
    }

    fn finished(&mut self, done: Done) {
        match done {
            Done::LookedForNewChat(looked) => self.new_chats.looked(looked),
            Done::FoldersListed(listed) => {
                if let Some(listed) = self.new_in_sources.listed(listed) {
                    self.new_chats.listed(listed);
                }
            }
            Done::ToolsSeen(seen) => {
                self.host_tools.seen(seen);
                self.new_in_sources.tools_changed();
            }
            Done::SourceTold(told) => self.new_in_sources.told(*told),
            Done::MadeInSource(made) => self.new_in_sources.made(made),
            Done::ChoicesRead(read) => self.new_chats.read_choices(read),
            Done::SessionsRead(read) => self.new_chats.read_sessions(read),
            Done::SettingsRead(read) => {
                self.new_chats.mode_read(&read.key, read.mode());
                self.agent_settings.read(*read);
            }
            Done::ModelsRead(host, read) => self.agent_settings.models_read(&host, read),
            Done::CommandsRead(read) => self.slash.read(read, self.runner.now()),
            Done::Switched(switched) => self.agent_settings.switched(*switched),
            Done::ChatStarted(host, started) => self.new_chats.started(&host, *started),
            Done::NotDiscarded(host, tab) => self.new_chats.close_later(host, tab),
            Done::Discarded => {}
            Done::Files(host, done) => self.files_windows.finished(&host, done, &self.hosts),
            Done::TextEdited(editor, done) => {
                if let Some((host, folder)) = self.editors.finished(editor, done) {
                    self.files_windows.reload_folder(&host, &folder);
                }
            }
            Done::Shell(host, done) => self.shells.finished(&host, done),
            Done::StatusBarRead(number, read) => {
                if let Some(terminal) = self.terminal_numbered(number) {
                    terminal.status_bar_read(read);
                    self.runner.start(Work::WaitForStatusBar(number));
                }
            }
            Done::NewDeviceAnswered(answered) => self.new_devices.answered(answered),
            Done::Tended(host, tended) => self.tended(&host, tended),
            Done::UsageRead(host, agent, read) => {
                self.plan_usages.heard(&host, agent, read);
                self.tell_of_usage(&host, agent);
            }
            Done::HostRelayRead(number, answer) => {
                let work = self.relays.host_answered(number, answer, &self.state.hosts);
                self.runner.start(work);
            }
            Done::RelayQuotaRead(host, read) => {
                if let Some(now) = self.now() {
                    self.relay_quotas.heard(&host, read, now);
                }
            }
            Done::ProjectSeen(seen) => self.worktrees.seen(seen),
            Done::WorktreeCreated(created) => {
                if let Some((host, tab)) = self.worktrees.created(created) {
                    self.new_chats.open_in(host, tab);
                    self.show_new_chat();
                }
            }
            Done::TabChanged(changed) => {
                if let Some(closed) = self.tab_changes.changed(changed) {
                    self.leave_closed(closed);
                }
            }
            Done::Answered(answered) => {
                self.requests.answered(answered);
                self.show_chats();
            }
            Done::Stopped(chat, result) => {
                let outbox = self.outboxes.get_mut(&chat);
                let wait = outbox.and_then(|outbox| outbox.stopped(result));
                self.wait_to_stop(&chat, wait);
                self.follow_force_quit();
            }
            Done::FileRead(read) => self.files.read(read),
            Done::StoppedElsewhere(chat, result) => {
                let outbox = self.outboxes.get_mut(&chat);
                let wait = outbox.and_then(|outbox| outbox.stopped_elsewhere(result));
                self.wait_to_stop(&chat, wait);
            }
            Done::NoteRead(read) => self.notes.read(read),
            Done::AgentsRead(read) => self.background.read(read),
            Done::OtherUsageRead(chat, read) => self.plan_usages.heard_elsewhere(&chat, read),
            Done::ContextRead(read) => self.contexts.read(read, self.now()),
            Done::AgentsStopped(stopped) => {
                let now = self.now();
                self.background.stopped(stopped, now);
            }
            Done::ChangesRead(read) => self.changes.read(read, self.now()),
            Done::ReviewChecked(checked) => {
                if self.reviews.checked(&checked) {
                    self.send_review(&checked.chat);
                }
            }
            Done::NoteHandled(handled) => self.notes.handled(handled),
            Done::NotesUndone(host, result) => {
                self.hosts.notes_undone(&host, result);
                self.notes.are_due(&host);
            }
            Done::Forced(chat, result) => {
                let outbox = self.outboxes.get_mut(&chat);
                let wait = outbox.and_then(|outbox| outbox.forced(result));
                self.wait_to_stop(&chat, wait);
                self.follow_force_quit();
            }
            Done::Uploaded(chat, ticket, result) => {
                let is_offline = self.is_offline(&chat) && !self.hosts.is_reached(chat.host());
                let result = result.map_err(|trouble| match trouble {
                    UploadTrouble::Unknown if is_offline => UploadTrouble::Disconnected,
                    trouble => trouble,
                });
                if let Some(outbox) = self.outboxes.get_mut(&chat) {
                    outbox.tray_mut().ended(ticket, result);
                    self.go_on(&chat);
                }
            }
            Done::Sent(chat, id, result) => {
                let delivered = result.is_ok();
                if let Some(outbox) = self.outboxes.get_mut(&chat) {
                    let has_another_line = match self.hosts.line(chat.host()) {
                        Line::Up(connection) => !outbox.was_sent_by(&connection),
                        Line::Down(_) | Line::Unsettled => false,
                    };
                    let is_given_back = matches!(result, Err(Cause::Line(_)));
                    outbox.finished(id, result);
                    if is_given_back && has_another_line {
                        self.line_moves_again(&chat);
                    }
                    self.send_next(&chat);
                }
                for viewer in self.state.viewers() {
                    if delivered && self.reading(&viewer) == Some(&chat) {
                        if let Some(view) = self.state.view_mut(&viewer) {
                            view.conversation.suggestion = None;
                        }
                        self.look_for_first_words(&viewer);
                    }
                }
            }
        }
    }

    fn removed(&mut self, key: &SignInKey, result: Result<StillOnHost, SecretStoreFailed>) {
        if result == Ok(true) {
            self.left_behind(Some(&key.host));
        }
        match self.hosts.removed(key, result.is_ok()) {
            Some(host) => self.forget(&host),
            None => self.show_chats(),
        }
        if result.is_ok() {
            self.show_hosts();
            self.keep_traffic();
            self.keeper
                .now(self.state.settings(&self.hosts, &self.files_windows));
        }
    }

    fn left_behind(&mut self, host: Option<&HostId>) {
        let mut hosts = self.state.hosts.iter();
        let host = hosts.find(|kept| Some(&kept.id) == host);
        let name = host.map(|host| host.name.clone());
        self.state.left_on_host = Some(LeftOnHost { name });
    }

    fn forget(&mut self, host: &Host) {
        self.requests.forget(&host.id);
        self.agent_settings.forget(&host.id);
        self.slash.forget(&host.id);
        self.outboxes.retain(|chat, _| chat.host != host.id);
        self.offline.forget(&host.id);
        self.reviews.forget(&host.id);
        self.state.pinned.retain(|chat| chat.host != host.id);
        self.state.muted.retain(|chat| chat.host != host.id);
        self.state.unread.forget(&host.id);
        let shown_host = self.state.shown_host.take();
        self.state.shown_host = shown_host.filter(|shown| *shown != host.id);
        let selected = self.state.main.selected.take();
        self.state.main.selected = selected.filter(|chat| chat.host != host.id);
        self.state
            .tab_terminal
            .take_if(|shown| shown.host == host.id);
        self.files_windows.forget(&host.id);
        self.editors.forget(&host.id);
        self.editors.host_is_gone(&host.id);
        self.show_chats();
        self.adding.forget(&host.id);
        if self.state.host_page.as_ref() == Some(&host.id) {
            self.show_host_page(None);
        }
    }

    fn change_tab(&mut self, change: Option<ToChangeTab>) {
        let Some(change) = change else { return };
        let Some(host) = self.tab_changes.host().cloned() else {
            return;
        };
        match self.hosts.may_change(&host) {
            Ok(connection) => {
                let errand = Errand::ChangeTab(change);
                self.runner.start(self.hosts.run(&host, connection, errand));
            }
            Err(blocked) => self.tab_changes.cannot_reach(blocked.into()),
        }
    }

    fn create_worktree(&mut self) {
        let Some((host, create)) = self.worktrees.create() else {
            return;
        };
        match self.hosts.may_change(&host) {
            Ok(connection) => {
                let errand = Errand::CreateWorktree(create);
                self.runner.start(self.hosts.run(&host, connection, errand));
            }
            Err(blocked) => self.worktrees.cannot_reach(blocked),
        }
    }

    fn keep_worktrees(&mut self) {
        self.worktrees.forget(&self.hosts);
        let tab = self.state.tab_in_front();
        if let Some(look) = self.worktrees.wants_a_look(tab, &self.hosts)
            && let Some(host) = tab.map(|tab| tab.host().clone())
            && let Ok(connection) = self.hosts.may_ask(&host)
        {
            let errand = Errand::LookAtProject(look);
            self.runner.start(self.hosts.run(&host, connection, errand));
        }
        self.state.new_worktree = self.worktrees.shown().cloned();
        self.state.tabs_not_in_git = self.worktrees.tabs_not_in_git(&self.hosts);
    }

    fn keep_tab_changes(&mut self) {
        self.tab_changes.forget(&self.hosts);
        if let Some(closed) = self.tab_changes.has_closed(&self.hosts) {
            self.leave_closed(closed);
        }
        self.state.tab_change = self.tab_changes.shown();
        self.state.is_changing_tab = self.tab_changes.is_open();
    }

    fn leave_closed(&mut self, closed: Closed) {
        let is_closed = |tab: &ChatKey| closed.tabs.iter().any(|kept| kept.is_same_tab(tab));
        let selected = &mut self.state.main.selected;
        let selected = selected.take_if(|selected| is_closed(selected));
        let has_left_terminal =
            closed.workspace.is_some() && self.state.terminal_tab.as_ref().is_some_and(is_closed);
        if has_left_terminal {
            self.state.tab_terminal = None;
        }
        if selected.is_some() || has_left_terminal {
            self.state.closed_workspace = closed.workspace;
            self.state.main.closed = None;
            self.state.main.in_terminal = false;
            self.state.sidebar_in_front = self.state.starts_with_list();
            self.read_selected(&Viewer::Main);
        }
    }

    fn selected_here(&self) -> Option<&ChatKey> {
        let selected = self.state.main.selected.as_ref();
        selected.filter(|chat| self.hosts.connections(chat.host()).is_some())
    }

    fn current_host(&self) -> Option<&HostId> {
        let runs_herdr = |host: &&Host| self.hosts.may_change(&host.id).is_ok();
        let writable = |host: &&Host| self.hosts.may_tend(&host.id).is_ok();
        let mut hosts = self.state.hosts.iter();
        let first = hosts.clone().find(runs_herdr);
        let first = first.or(hosts.clone().find(writable)).or(hosts.next());
        let shown = self.state.shown_host.as_ref();
        let shown = shown.or(self.selected_here().map(ChatKey::host));
        shown.or(first.map(|host| &host.id))
    }

    fn open_new(&mut self, item: NewItem) {
        if let Some(host) = self.current_host().cloned() {
            self.open_new_on(host, item);
        }
    }

    fn open_new_on(&mut self, host: HostId, item: NewItem) {
        let is_open = match item {
            NewItem::Chat => self.new_chats.host().is_some(),
            _ => self.new_in_sources.makes(&host, &item),
        };
        if !is_open && self.stays_with(Leaving::ForItem(host.clone(), item.clone())) {
            return;
        }
        match item {
            NewItem::Chat => {
                let selected = self.selected_here().cloned();
                self.new_chats.open(host, selected);
            }
            item => {
                self.host_tools.look_again(&host);
                self.new_in_sources.open(host, item);
            }
        }
        self.show_new_chat();
    }

    fn act_on_new_item(&mut self, act: NewItemAct) {
        match act {
            NewItemAct::Leave => {
                if !self.new_in_sources.holds_back(Leaving::Back) {
                    self.leave_new_item();
                }
            }
            NewItemAct::Abandon => self.leave_new_item(),
            NewItemAct::AddABot => {
                let form = self.state.new_in_source.as_ref();
                let source = form.and_then(|form| form.item.tool().cloned());
                if let Some((host, source)) = self.new_in_sources.host().cloned().zip(source) {
                    self.open_new_on(host, NewItem::Bot(source));
                }
            }
            NewItemAct::LookAtList => {
                if self.new_in_sources.leaves_for_the_list() {
                    self.leave_new_item();
                }
                self.state.sidebar_in_front = true;
                self.state.sidebar_hidden = false;
            }
            NewItemAct::Start => {
                let can_start = self.state.new_in_source.as_ref();
                if can_start.is_some_and(NewInSource::can_start)
                    && let Ok(now) = Timestamp::try_from(self.runner.now())
                {
                    self.make_in_source(|new, pairing| new.start(now, pairing));
                }
            }
            NewItemAct::TryAgain => {
                if let Ok(now) = Timestamp::try_from(self.runner.now()) {
                    self.make_in_source(|new, pairing| new.try_again(now, pairing));
                }
            }
            NewItemAct::OnFolders(FolderAct::Use) => {
                self.make_in_source(|new, _| new.adds_project());
            }
            NewItemAct::OnNewFolder(NewFolderAct::Create) => {
                self.make_in_source(|new, _| new.creates_folder());
            }
            NewItemAct::ChooseHost(host) if self.hosts.connections(&host).is_none() => {}
            act => {
                let looks_again = matches!(act, NewItemAct::LookAgain | NewItemAct::ChooseHost(_));
                self.new_in_sources.act(act);
                if let Some(host) = self.new_in_sources.host().filter(|_| looks_again).cloned() {
                    self.host_tools.look_again(&host);
                    if self.hosts.reached(&host).is_none() {
                        self.runner.start(self.hosts.try_again(&host));
                    }
                }
            }
        }
    }

    fn make_in_source(
        &mut self,
        make: impl FnOnce(&mut NewInSources, Option<&PairingMark>) -> Option<ToMake>,
    ) {
        let Some(host) = self.new_in_sources.host().cloned() else {
            return;
        };
        if let Ok(connection) = self.hosts.may_tend(&host)
            && let Some(make) = make(&mut self.new_in_sources, self.hosts.pairing(&host))
        {
            let errand = Errand::MakeInSource(Box::new(make));
            self.runner.start(self.hosts.run(&host, connection, errand));
        }
    }

    fn show_new_chat(&mut self) {
        if self.state.asks_about_notifications() {
            self.answered_about_notifications();
        }
        self.state.guide_behind = true;
        self.state.sidebar_in_front = false;
    }

    fn act_on_new_chat(&mut self, act: NewChatAct) {
        match act {
            NewChatAct::ChooseHost(host) => {
                if self.hosts.connections(&host).is_some() {
                    self.new_chats.choose_host(host);
                }
            }
            NewChatAct::ChooseAgent(agent) => self.new_chats.choose_agent(agent),
            NewChatAct::ChooseOnlyATerminal => self.new_chats.choose_only_a_terminal(),
            NewChatAct::ChooseModel(model) => {
                self.new_chats
                    .choose_launch(|launch| launch.choose_model(model));
            }
            NewChatAct::ChooseEffort(effort) => {
                self.new_chats
                    .choose_launch(|launch| launch.choose_effort(effort));
            }
            NewChatAct::ChooseMode(mode) => {
                self.new_chats
                    .choose_launch(|launch| launch.choose_mode(mode));
            }
            NewChatAct::PickAFolder => self.new_chats.pick_a_folder(),
            NewChatAct::OnFolders(act) => self.new_chats.act_on_folders(act),
            NewChatAct::ChooseWorkspace(workspace) => self.new_chats.choose_workspace(workspace),
            NewChatAct::Write(text) => self.new_chats.write(text.into_text()),
            NewChatAct::ShowSessions(shows) => self.new_chats.show_sessions(shows),
            NewChatAct::OnSessions(act) => self.new_chats.act_on_sessions(act),
            NewChatAct::LookAgain => {
                self.new_chats.look_again();
                let host = self.new_chats.host().cloned();
                let host = host.filter(|host| !self.hosts.is_connected(host));
                if let Some(work) = host.and_then(|host| self.hosts.try_again(&host)) {
                    self.runner.start(work);
                }
            }
            NewChatAct::Stay => self.new_chats.stay(),
            NewChatAct::Leave => {
                if !self.new_chats.holds_back(Leaving::Back) {
                    self.leave_new_chat();
                }
            }
            NewChatAct::Abandon => self.leave_new_chat(),
            NewChatAct::Start => self.start_chat(),
        }
    }

    fn start_chat(&mut self) {
        if !self.state.new_chat.as_ref().is_some_and(NewChat::can_start) {
            return;
        }
        let host = self.new_chats.host().cloned();
        let Some(Ok(connection)) = host.map(|host| self.hosts.may_change(&host)) else {
            return;
        };
        if let Some((host, start)) = self.new_chats.start() {
            let errand = Errand::StartChat(host.clone(), Box::new(start));
            self.runner.start(self.hosts.run(&host, connection, errand));
        }
    }

    fn leave_new_chat(&mut self) {
        let leaving = self.new_chats.close();
        self.state.new_chat = None;
        self.go_to(leaving);
    }

    fn leave_new_item(&mut self) {
        let leaving = self.new_in_sources.close();
        self.state.new_in_source = None;
        self.go_to(leaving);
    }

    fn go_to(&mut self, leaving: Option<Leaving>) {
        match leaving {
            Some(Leaving::ForChat(chat)) => self.open_tab(chat),
            Some(Leaving::ForItem(host, item)) => self.open_new_on(host, item),
            Some(Leaving::Back) | None => {
                self.state.sidebar_in_front = self.state.starts_with_list();
            }
        }
    }

    fn stays_with_new_chat(&mut self, chat: &ChatKey) -> bool {
        self.stays_with(Leaving::ForChat(chat.clone()))
    }

    fn stays_with(&mut self, leaving: Leaving) -> bool {
        if self.new_chats.holds_back(leaving.clone()) || self.new_in_sources.holds_back(leaving) {
            self.state.guide_behind = true;
            self.state.sidebar_in_front = false;
            return true;
        }
        self.new_chats.close();
        self.new_in_sources.close();
        self.state.new_chat = None;
        self.state.new_in_source = None;
        false
    }

    fn show_hosts(&mut self) {
        self.state.hosts = self.hosts.shown();
        let known = &self.state.tools_here;
        for host in &mut self.state.hosts {
            let mut known = known.iter();
            let tools = known.find(|(id, _)| *id == host.id);
            host.knows_other_tools = tools.is_some_and(|(_, tools)| tools.has_others_installed());
        }
    }

    fn keep_host_tools(&mut self) {
        self.host_tools.follow(&self.hosts);
        for (host, look) in self.host_tools.due() {
            if let Some(connection) = self.hosts.reached(&host) {
                let errand = Errand::LookAtTools(look);
                self.runner.start(self.hosts.run(&host, connection, errand));
            }
        }
        for (ticket, time) in self.host_tools.take_waits() {
            self.runner.start(Work::WaitForTools(ticket, time));
        }
        self.state.tools_here = self.host_tools.shown();
        self.show_hosts();
        self.state.new_items = self.new_items_on(self.current_host());
    }

    fn new_items_on(&self, host: Option<&HostId>) -> NewItems {
        let mut hosts = self.state.hosts.iter();
        let Some(host) = hosts.find(|kept| Some(&kept.id) == host) else {
            return NewItems::default();
        };
        let others = self.hosts.others(&host.id).map(|others| others.named());
        NewItems::on(
            host,
            self.host_tools.tools(&host.id),
            self.host_tools.cannot_tell(&host.id),
            &others.unwrap_or_default(),
        )
    }

    fn keep_new_in_source(&mut self) {
        self.new_in_sources.forget(&self.hosts, &self.host_tools);
        if let Some(host) = self.new_in_sources.host().cloned()
            && let Ok(connection) = self.hosts.may_tend(&host)
        {
            let asked = self.new_in_sources.wants(&self.host_tools).into_iter();
            let asked = asked.map(Errand::AskSource);
            let folders = self.new_in_sources.wants_folders();
            for errand in asked.chain(folders.map(Errand::ListFolders)) {
                self.runner
                    .start(self.hosts.run(&host, connection.clone(), errand));
            }
        }
        if let Some(ArrivedInSource { chat, draft }) = self.new_in_sources.arrived(&self.hosts) {
            let guide_behind = self.state.guide_behind;
            self.state.new_in_source = None;
            self.open_chat(chat.clone());
            self.state.guide_behind = guide_behind;
            if let Some(draft) = draft
                && let Some(outbox) = self.outbox(&chat)
            {
                outbox.add_to_draft(&draft);
            }
        }
        for (ticket, time) in self.new_in_sources.take_waits() {
            self.runner.start(Work::WaitForNewChat(ticket, time));
        }
        let now = Timestamp::try_from(self.runner.now()).ok();
        let new = &self.new_in_sources;
        self.state.new_in_source = new.shown(&self.hosts, &self.host_tools, now);
    }

    fn keep_new_chat(&mut self) {
        self.new_chats.forget(&self.hosts);
        if let Some(host) = self.new_chats.host().cloned()
            && let Ok(connection) = self.hosts.may_ask(&host)
        {
            let look = self.new_chats.wants_a_look();
            let look = look.map(|(host, look)| (host, Errand::LookForNewChat(look)));
            let folders = self.new_chats.wants_folders();
            let folders = folders.map(|(host, list)| (host, Errand::ListFolders(list)));
            let choices = self.new_chats.wants_choices();
            let choices = choices.map(|(host, read)| (host, Errand::ReadChoices(read)));
            let sessions = self.new_chats.wants_sessions();
            let sessions = sessions.map(|(host, read)| (host, Errand::ReadSessions(read)));
            for (host, errand) in [look, folders, sessions, choices].into_iter().flatten() {
                self.runner
                    .start(self.hosts.run(&host, connection.clone(), errand));
            }
        }
        let may_change = |host: &HostId| self.hosts.may_change(host).is_ok();
        for (host, tab) in self.new_chats.take_unused(may_change) {
            match self.hosts.may_change(&host) {
                Ok(connection) => {
                    let errand = Errand::Discard(host.clone(), tab);
                    self.runner.start(self.hosts.run(&host, connection, errand));
                }
                Err(_) => self.new_chats.close_later(host, tab),
            }
        }
        for (ticket, time) in self.new_chats.take_waits() {
            self.runner.start(Work::WaitForNewChat(ticket, time));
        }
        match self.new_chats.arrived(&self.hosts) {
            Some(Arrived::Chat { chat, text, first }) => {
                let guide_behind = self.state.guide_behind;
                self.state.new_chat = None;
                self.open_chat(chat.clone());
                self.state.guide_behind = guide_behind;
                if let Some(outbox) = self.outbox(&chat) {
                    match first {
                        Some(message) => {
                            outbox.put_in(text, message);
                        }
                        None => outbox.add_to_draft(&text),
                    }
                    self.send_next(&chat);
                }
            }
            Some(Arrived::Terminal(terminal)) => {
                self.state.new_chat = None;
                self.show_tab_terminal(terminal);
            }
            None => {}
        }
        let mut shown = self.new_chats.shown(&self.hosts);
        if let Some(new) = &mut shown
            && new.barrier == Some(Barrier::Herdr)
            && self.hosts.lacks_herdr(&new.host)
            && self.new_items_on(Some(&new.host)).has_no_tool()
        {
            new.barrier = Some(Barrier::NoTool);
        }
        self.state.new_chat = shown;
    }

    fn keep_mode_check(&mut self) {
        let shown = self.state.main.selected.as_ref();
        let shown = shown.filter(|_| !self.state.main.in_terminal);
        self.state.mode_not_applied = self.new_chats.looking_at(shown);
    }

    fn keep_agent_settings(&mut self, viewer: &Viewer) {
        let Some(view) = self.state.view(viewer) else {
            return;
        };
        if let Some(chat) = view.selected.clone().filter(|_| !view.in_terminal) {
            self.read_agent_settings(&chat);
        }
        let chat = self.state.view(viewer);
        let chat = chat.and_then(|view| self.state.chat_of(view));
        let settings = chat.map(|chat| {
            let blocked = self.hosts.may_act(&chat.key).err();
            let abilities = self.hosts.abilities(chat.key.host()).unwrap_or_default();
            self.agent_settings
                .shown(&chat.key, chat.status, blocked, abilities)
        });
        if let Some(view) = self.state.view_mut(viewer) {
            view.agent_settings = settings.unwrap_or_default();
        }
    }

    fn read_agent_settings(&mut self, chat: &ChatKey) {
        let checks_the_mode = self.new_chats.checks_the_mode_of(chat);
        let Ok(access) = self.hosts.may_look(chat) else {
            return;
        };
        let (connection, known) = (access.connection, access.chat);
        let other = access.other.map(|other| &other.known);
        let read = self.agent_settings.wants_a_read(chat, known, other);
        let read = read.map(|read| Errand::ReadSettings(Box::new(read)));
        let host = chat.host();
        let models = self.agent_settings.wants_models(chat);
        let models = models.map(|read| Errand::ReadModels(host.clone(), read));
        for errand in [read, models].into_iter().flatten() {
            self.runner
                .start(self.hosts.run(host, connection.clone(), errand));
        }
        if checks_the_mode || self.state.is_looked_at(chat) {
            let sooner = checks_the_mode.then_some(BETWEEN_READS);
            let wait = self.agent_settings.wait(chat, sooner);
            self.runner
                .start(wait.map(|(ticket, time)| Work::WaitForSettings(ticket, time)));
        }
    }

    fn switch(&mut self, chat: &ChatKey, wanted: Wanted) {
        let status = self.state.chat(chat).map(|chat| chat.status);
        let Ok(access) = self.hosts.may_act(chat) else {
            return;
        };
        if status == Some(ChatStatus::NeedsYou) {
            return;
        }
        let (connection, known) = (access.connection, access.chat.clone());
        let other = access.other.map(|other| other.known.clone());
        if matches!(wanted, Wanted::Mode(_)) {
            self.new_chats.mode_is_switched(chat);
        }
        if let Some(switch) = self.agent_settings.switch(chat, known, other, wanted) {
            let errand = Errand::Switch(Box::new(switch));
            self.runner
                .start(self.hosts.run(chat.host(), connection, errand));
        }
    }

    fn open_link(&mut self, link: &Typed) {
        self.opened_links.starts_over();
        match Destination::of(link) {
            Some(Destination::Pairing(link)) if self.adding.is_joining(&link) => {}
            Some(Destination::Pairing(link)) if self.adding.is_replaced_by_a_link() => {
                self.opened_links.offer(link);
            }
            Some(Destination::Pairing(link)) => self.show_link(link),
            Some(Destination::Host(host)) => match host_called(&host, &self.state.hosts).cloned() {
                Some(host) => self.act(Action::ShowHostPage(host)),
                None => self.opened_links.tell(LinkNotice::HostNotAdded),
            },
            Some(Destination::Chat { host, tab }) => {
                let host = host_called(&host, &self.state.hosts);
                match host.map(|host| ChatKey::in_tab(host, tab)) {
                    Some(chat) if !self.hosts.is_closed(&chat) => {
                        self.opened_links.awaits(chat.clone());
                        self.act(Action::OpenChat(chat));
                    }
                    _ => self.opened_links.tell(LinkNotice::ChatNotFound),
                }
            }
            None => self.opened_links.tell(LinkNotice::NotUnderstood),
        }
    }

    fn show_link(&mut self, link: PairingLink) {
        self.adding.show_link(link);
        self.state.sidebar_in_front = false;
        self.state.guide_behind = false;
    }

    fn answer_link_notice(&mut self, notice: LinkNotice, agrees: bool) {
        let offered = self.opened_links.answered(notice);
        if !agrees {
            return;
        }
        if let Some(link) = offered {
            self.show_link(link);
        } else if notice == LinkNotice::HostNotAdded {
            self.open_guide(None);
        }
    }

    fn open_guide(&mut self, to: Option<HostId>) {
        self.adding.open(to);
        self.state.sidebar_in_front = false;
        self.state.guide_behind = false;
        self.look_for_this_computer();
    }

    fn restart_daily_check(&mut self) {
        if !self.state.checks_every_day {
            self.until_next_check = None;
            if self.state.version_check != VersionCheck::Checking {
                self.checking = None;
            }
            return;
        }
        let hold = Hold::new();
        self.runner.start(Work::WaitADay(hold.held()));
        self.until_next_check = Some(hold);
        self.check_version();
    }

    fn check_version(&mut self) {
        if self.checking.is_none() {
            let hold = Hold::new();
            self.runner.start(Work::CheckVersion(hold.held()));
            self.checking = Some(hold);
        }
    }

    fn version_checked(&mut self, checked: Result<Option<NewVersion>, CheckFailure>) {
        if self.checking.take().is_none() {
            return;
        }
        let was_asked = self.state.version_check == VersionCheck::Checking;
        if was_asked {
            self.state.version_check = match &checked {
                Ok(Some(_)) => VersionCheck::Found,
                Ok(None) => VersionCheck::UpToDate,
                Err(failure) => VersionCheck::Failed(*failure),
            };
        }
        if let Ok(found) = checked {
            let shown = self.state.new_version.take();
            let put_off = self.state.put_off_version.as_ref();
            self.state.new_version = found.filter(|found| {
                was_asked || put_off != Some(&found.version) || shown.as_ref() == Some(found)
            });
        }
    }

    fn dismiss_version_check(&mut self) {
        if self.state.version_check != VersionCheck::Checking {
            self.state.version_check = VersionCheck::NotAsked;
        }
    }

    fn answered_about_notifications(&mut self) {
        let was_asking = matches!(self.state.content(), Content::AskAboutNotifications);
        self.state.asked_about_notifications = true;
        self.state.sidebar_in_front |= was_asking && self.state.starts_with_list();
    }

    fn show_host_page(&mut self, host: Option<HostId>) {
        self.upkeep.show(host.as_ref());
        self.relays.leave();
        self.state.host_page = host;
        self.state.connections_not_saved = None;
    }

    fn remove_host_service(&mut self, host: &HostId) {
        let connections = self.hosts.connections(host);
        let method = connections.and_then(Connections::over_ssh).cloned();
        if let Some(method) = method
            && let Some(destination) = method.ssh_destination()
            && self.hosts.may_tend(host).is_ok()
            && self.upkeep.remove_service(host)
        {
            let to_remove = ToRemoveService {
                key: SignInKey::of(host, &method),
                service: self.hosts.service(host),
                method,
                destination,
            };
            self.runner.start(Work::RemoveHostService(to_remove));
        }
    }

    fn tend(&mut self, host: &HostId, act: UpkeepAct) {
        if act == UpkeepAct::RemoveService {
            return self.remove_host_service(host);
        }
        let Some(duty) = self.upkeep.act(host, act) else {
            return;
        };
        match self.hosts.may_tend(host) {
            Ok(connection) => {
                let errand = Errand::Tend(host.clone(), duty);
                self.runner.start(self.hosts.run(host, connection, errand));
            }
            Err(blocked) => self.upkeep.tended(host, duty.blocked(blocked.into())),
        }
    }

    fn tended(&mut self, host: &HostId, tended: Tended) {
        self.upkeep.tended(host, tended);
        if self.upkeep.found_herdr(host) {
            self.hosts.list_if_refused(host);
        }
    }

    fn tell_of_usage(&mut self, host: &HostId, agent: UsageAgent) {
        let state = &mut self.state;
        let Ok(now) = Timestamp::try_from(self.runner.now()) else {
            return;
        };
        if !state.tells_of_usage() {
            return;
        }
        for news in self.plan_usages.news(host, agent, &state.hosts, now) {
            if news.is_first_told(&mut state.told_usage, now) {
                let now = now.to_zoned_datetime(TimeZone::system());
                self.notifications
                    .tell_of_usage(&news, &now, state.language);
            }
        }
    }

    fn follow_chat_usage(&mut self) {
        let shown = self.state.chat_with_usage();
        let chat = self.state.chat_behind();
        let access = chat.and_then(|chat| self.hosts.may_look(&chat.key).ok());
        let other = access.as_ref().and_then(|access| access.other);
        let connection = chat.and_then(|chat| match chat.key.source() {
            Some(_) => access.as_ref().map(|access| access.connection.clone()),
            None => self.hosts.may_ask(chat.key.host()).ok(),
        });
        let following = chat.map(|chat| chat_usage::Following {
            chat: &chat.key,
            known: self.hosts.chat(&chat.key),
            other: other.map(|other| &other.known),
            status: chat.status,
            is_shown: shown.is_some(),
            is_connected: connection.is_some(),
        });
        let wants = self.contexts.follow(following);
        let shown = shown.and_then(|chat| {
            let agent = UsageAgent::called(chat.agent.as_deref()?)?;
            Some((chat.key.clone(), agent))
        });
        let (shown_elsewhere, shown) = match shown {
            Some((chat, _)) if chat.source().is_some() => (Some(chat), None),
            shown => (
                None,
                shown.map(|(chat, agent)| (chat.host().clone(), agent)),
            ),
        };
        self.plan_usages.show_beside_chat(shown, wants.plan);
        self.plan_usages
            .show_beside_other(shown_elsewhere, wants.plan);
        let host = chat.map(|chat| chat.key.host().clone());
        if let Some(((read, host), connection)) = wants.context.zip(host).zip(connection) {
            let errand = Errand::ReadContext(Box::new(read));
            self.runner.start(self.hosts.run(&host, connection, errand));
        }
    }

    fn read_usage_elsewhere(&mut self) {
        let Some((chat, anew)) = self.plan_usages.due_elsewhere() else {
            return;
        };
        let access = self.hosts.may_look(&chat).ok();
        let read = access.and_then(|access| Some((access.connection, access.other?)));
        let Some((connection, other)) = read else {
            let away = Err(relay::Error::SourceUnavailable);
            self.plan_usages.heard_elsewhere(&chat, away);
            return;
        };
        let host = chat.host().clone();
        let errand = Errand::ReadOtherUsage(chat, Box::new(other.known.clone()), anew);
        self.runner.start(self.hosts.run(&host, connection, errand));
    }

    fn chat_usage(&self, now: Timestamp) -> Option<ChatUsage> {
        let chat = self.state.chat_with_usage()?;
        let hosts = &self.state.hosts;
        let host = hosts.iter().find(|host| host.id == *chat.key.host())?;
        let agent = chat.agent.as_deref().and_then(UsageAgent::called);
        let is_elsewhere = chat.key.source().is_some();
        let usages = &self.plan_usages;
        let (reads_plan, plan) = match is_elsewhere {
            true => (
                usages.is_reading_elsewhere(&chat.key),
                usages.of_other_chat(host, &chat.key, agent, now),
            ),
            false => (
                agent.is_some_and(|agent| usages.is_reading(&host.id, agent)),
                usages.of_chat(host, agent, hosts, now),
            ),
        };
        let usage = ChatUsage {
            host: host.id.clone(),
            host_name: host.name.clone(),
            agent,
            context: self.contexts.shown(),
            plan,
            read_only: host.read_only,
            is_offline: !host.is_reached,
            is_reading: host.is_reached && (reads_plan || self.contexts.is_reading()),
        };
        match is_elsewhere {
            true => usage.only_what_is_given(),
            false => Some(usage),
        }
    }

    fn moment(&self) -> Option<ZonedDateTime> {
        Some(self.now()?.to_zoned_datetime(TimeZone::system()))
    }

    fn act_on_relay(&mut self, act: RelayAct) {
        if let Some(now) = self.now() {
            for work in self.relays.act(act, &self.state.hosts, now) {
                self.runner.start(work);
            }
        }
    }

    fn relay_joined(&mut self, number: u64, host: &HostId, joined: RelayJoined) {
        let outcome = match joined {
            RelayJoined::Added(key, method, kept) => {
                if self.relays.is_on_host(number) && self.add_method(&key, method) {
                    let _ = kept.send(());
                }
                return;
            }
            RelayJoined::Ready { key, relay, is_new } => {
                let is_there = self.relays.lets_use(number, &relay);
                match self.leads_through(key, relay) {
                    Ok(()) if is_there => Joined::OnRelay { is_new },
                    Ok(()) => Joined::OnAnother,
                    Err(NotKept) => Joined::Failed(NotOnRelay::Unsettled),
                }
            }
            RelayJoined::OnAnother => Joined::OnAnother,
            RelayJoined::NotYet => Joined::NotYet,
            RelayJoined::HostTooOld => Joined::HostTooOld,
            RelayJoined::Failed(why) => Joined::Failed(why),
        };
        let work = self.relays.joined(number, host, outcome);
        self.runner.start(work);
    }

    fn leads_through(&mut self, key: SignInKey, relay: String) -> Result<(), NotKept> {
        match self.hosts.sign_in_again(&key) {
            Ok(work) => {
                self.runner.start(work);
                self.hosts.note_relay(&key, relay);
                Ok(())
            }
            Err(NotKept) => {
                self.runner.start(Work::Forget(key));
                Err(NotKept)
            }
        }
    }

    fn change_relay(&mut self, host: &Host, was: &ConnectionMethod, address: &Typed) {
        let relay = address.text().trim_end_matches('/').to_owned();
        if relay.is_empty() {
            return self.editing.is_not_changed(WhyNotChanged::NotAnAddress);
        }
        let leads_there = |way: &ConnectionMethod| way.relay.as_deref() == Some(&relay);
        let mut others = host.connections.all().iter();
        if others.any(|other| other.id != was.id && leads_there(other)) {
            return self.editing.is_not_changed(WhyNotChanged::AlreadyUsed);
        }
        if leads_there(was) && !host.was_removed_through(&was.id) {
            return self.editing.close();
        }
        if host.read_only {
            let why = WhyNotChanged::RelayNotReady(NotOnRelay::ReadOnly);
            return self.editing.is_not_changed(why);
        }
        let Some(connection) = self.hosts.reached(&host.id) else {
            let why = WhyNotChanged::Failed(PairingFailure::HostOffline);
            return self.editing.is_not_changed(why);
        };
        if !self.relays.starts_joining(&host.id) {
            let why = WhyNotChanged::Failed(PairingFailure::HostBusy);
            return self.editing.is_not_changed(why);
        }
        let Some((attempt, cancelled)) = self.editing.begin(None) else {
            return self.relays.has_joined(&host.id);
        };
        let ways = host.connections.all().iter();
        let kept = ways.filter(|way| way.kind == ConnectionKind::Relay && way.removal.is_none());
        self.runner.start(Work::ChangeRelay(Box::new(ToChangeRelay {
            key: SignInKey::of(&host.id, was),
            relay,
            connection,
            kept: kept.cloned().collect(),
            attempt,
            cancelled,
        })));
    }

    fn relay_changed(&mut self, changed: RelayChanged) {
        let RelayChanged {
            attempt,
            key,
            relay,
            outcome,
        } = changed;
        self.relays.has_joined(&key.host);
        let outcome = outcome.and_then(|(renewed, given)| {
            let is_there = renewed == key && given == relay;
            let has_moved = self.moves_elsewhere(&renewed, &given);
            match self.leads_through(renewed, given) {
                Ok(()) if is_there => Ok(()),
                Ok(()) if has_moved => Err(WhyNotChanged::NowOnAnotherRelay),
                Ok(()) => Err(WhyNotChanged::NotOnThatRelay),
                Err(NotKept) => Err(WhyNotChanged::RelayNotReady(NotOnRelay::Unsettled)),
            }
        });
        self.editing.relay_changed(attempt, outcome);
    }

    fn moves_elsewhere(&self, key: &SignInKey, relay: &str) -> bool {
        let ways = self.hosts.connections(&key.host);
        let was = ways.and_then(|ways| ways.get(&key.connection));
        let was = was.and_then(|way| way.relay.as_deref());
        was.is_some_and(|was| was != relay)
    }

    fn go_around(&mut self, relay: &str) {
        for host in self.state.hosts.clone() {
            let around = host.connections.way_around(relay);
            let around = around.map(|method| method.id.clone());
            if host.connections.current().relay.as_deref() == Some(relay)
                && let Some(around) = around
            {
                self.change_connections(&host.id, |connections| connections.choose(&around));
            }
        }
    }

    fn keep_relays(&mut self) {
        let Some(now) = self.moment() else {
            return;
        };
        self.show_hosts();
        for work in self.relays.follow(&self.state.hosts, &now) {
            self.runner.start(work);
        }
        if let Some((host, number)) = self.relays.host_to_ask() {
            let work = match self.hosts.reached(&host) {
                Some(connection) => {
                    let errand = Errand::ReadHostRelay(number);
                    self.hosts.run(&host, connection, errand)
                }
                None => self.relays.host_is_away(number),
            };
            self.runner.start(work);
        }
        if let Some((host, number, relay)) = self.relays.host_to_join() {
            let work = match self.hosts.reached(&host) {
                Some(connection) => {
                    self.relays.starts_joining(&host);
                    let kept = self.hosts.connections(&host);
                    let kept = kept.into_iter().flat_map(Connections::all);
                    let kept = kept.filter(|kept| {
                        kept.kind == ConnectionKind::Relay && kept.removal.is_none()
                    });
                    Some(Work::JoinRelay(Box::new(ToJoinRelay {
                        kept: kept.cloned().collect(),
                        number,
                        host,
                        relay,
                        connection,
                    })))
                }
                None => self.relays.joined(number, &host, Joined::NotYet),
            };
            self.runner.start(work);
        }
        let sharing = self.state.hosts.iter().flat_map(|host| {
            let methods = host.connections.sharing_a_device().iter();
            methods.map(|method| SignInKey::of(&host.id, method))
        });
        self.runner.may_share(sharing.collect());
        for news in self.relays.take_news(&now) {
            if self.state.notifies && self.state.notifies_about_tokens {
                let language = self.state.language;
                self.notifications.tell_of_token(&news, language);
            }
        }
        let noticed = self.relays.with_notices(&now);
        self.notifications.keep_of_tokens(&noticed);
        self.state.relays = self.relays.services(&self.state.hosts, &now);
        self.state.relay_page = self.relays.page();
        self.state.relay_farewell = self.relays.farewell(&self.state.hosts);
        self.state.hidden_relays = self.relays.hidden().clone();
        self.state.kept_relays = self.relays.kept().to_vec();
        self.state.relay_is_unsettled = self.relays.is_unsettled();
    }

    fn keep_plan_usage(&mut self) {
        self.follow_chat_usage();
        let Some(now) = self.now() else {
            return;
        };
        let state = &self.state;
        let tells = state.tells_of_usage();
        let quotas = &state.relay_quotas;
        let due = self.plan_usages.due(&state.hosts, quotas, tells, now);
        for to_read in due {
            let host = to_read.host.clone();
            if let Some(connection) = self.hosts.reached(&host) {
                let errand = Errand::ReadUsage(to_read);
                self.runner.start(self.hosts.run(&host, connection, errand));
            }
        }
        if let Some(wait) = self.plan_usages.wait_until_due() {
            self.runner.start(wait);
        }
        self.read_usage_elsewhere();
        self.state.plan_usage = self.plan_usages.cards(&self.state.hosts, now);
        self.state.chat_usage = self.chat_usage(now);
    }

    fn today(&self) -> Option<Date> {
        Some(self.moment()?.date())
    }

    fn keep_traffic(&mut self) {
        let Some(today) = self.today() else {
            return;
        };
        if self.traffics.keep(&self.state.hosts, today) {
            self.runner.start(Work::WaitForTraffic(TRAFFIC_WAITS));
        }
        self.state.traffic = self.traffics.shown(&self.state.hosts, today);
        self.state.kept_traffic = self.traffics.log().clone();
    }

    fn keep_relay_quotas(&mut self) {
        let Some(now) = self.now() else {
            return;
        };
        for host in self.relay_quotas.due(&self.state.hosts, now) {
            if let Some(connection) = self.hosts.reached(&host) {
                let errand = Errand::ReadRelayQuota(host.clone());
                self.runner.start(self.hosts.run(&host, connection, errand));
            }
        }
        let state = &mut self.state;
        state.relay_quotas = self.relay_quotas.shown(&state.relays, &state.hosts, now);
    }

    fn keep_upkeep(&mut self) {
        for (host, duty) in self.upkeep.due(&self.hosts) {
            if let Some(connection) = self.hosts.reached(&host) {
                let errand = Errand::Tend(host.clone(), duty);
                self.runner.start(self.hosts.run(&host, connection, errand));
            }
        }
        for to_wait in self.upkeep.take_waits() {
            self.runner.start(Work::WaitForUpkeep(to_wait));
        }
        self.state.host_upkeep = self.upkeep.shown();
    }

    fn change_connections(
        &mut self,
        host: &HostId,
        change: impl FnOnce(&mut Connections) -> bool,
    ) -> bool {
        self.state.connections_not_saved = None;
        let Some(mut changed) = self.hosts.connections(host).cloned() else {
            return false;
        };
        if !change(&mut changed) {
            return false;
        }
        let settings = self.state.settings(&self.hosts, &self.files_windows);
        let settings = settings.with_connections(host, &changed);
        let is_saved = self.keeper.only_if_saved(settings);
        if is_saved {
            self.runner
                .start(self.hosts.change_connections(host, changed));
            self.show_chats();
        } else {
            self.state.connections_not_saved = Some(host.clone());
        }
        is_saved
    }

    fn keep_editing(&mut self) {
        let Some(key) = self.editing.key() else {
            return;
        };
        let connections = self.hosts.connections(&key.host);
        let method = connections.and_then(|known| known.get(&key.connection));
        if method.is_none_or(|method| method.removal.is_some()) {
            self.editing.close();
        }
    }

    fn test_connection(&mut self, id: &HostId) {
        let then = self.testing.close();
        self.after_test(then);
        let Some(connections) = self.hosts.connections(id) else {
            return;
        };
        let Ok(now) = Timestamp::try_from(self.runner.now()) else {
            return;
        };
        let hosts = self.state.hosts.iter();
        let service = hosts
            .filter(|host| host.id == *id)
            .find_map(|host| host.service.clone());
        let method = connections.current().clone();
        let room = self.hosts.make_room(&SignInKey::of(id, &method));
        let (to_test, held) = self.testing.start(id, &method, service, room, now);
        self.runner.start(Work::Test(to_test, held));
    }

    fn after_test(&mut self, then: Option<Then>) {
        let work = match then {
            Some(Then::TakeUp(host)) => self.hosts.take_up(&host),
            Some(Then::TryAgain(host)) if !self.hosts.is_connected(&host) => {
                self.hosts.try_again(&host)
            }
            _ => None,
        };
        self.runner.start(work);
    }

    fn save_connection(&mut self, draft: ConnectionDraft) {
        let Some(key) = self.editing.may_start() else {
            return;
        };
        let mut hosts = self.state.hosts.iter();
        let Some(host) = hosts.find(|host| host.id == key.host) else {
            return;
        };
        let Some(was) = host.connections.get(&key.connection).cloned() else {
            return;
        };
        if let (ConnectionKind::Relay, ConnectionDraft::Relay { address }) = (was.kind, &draft) {
            let host = host.clone();
            return self.change_relay(&host, &was, address);
        }
        let Some(place) = draft.place().filter(|place| place.kind() == was.kind) else {
            return self.editing.is_not_changed(WhyNotChanged::NotAnAddress);
        };
        let mut others = host.connections.all().iter();
        let shown = place.shown();
        if others.any(|other| other.id != was.id && other.leads_to(place.kind(), Some(&shown))) {
            return self.editing.is_not_changed(WhyNotChanged::AlreadyUsed);
        }
        let was_removed = host.was_removed_through(&was.id);
        let to_edit = self
            .editing
            .start(was, was_removed, host.service.clone(), place);
        self.runner.start(to_edit.map(Work::Edit));
    }

    fn ssh_destination(&self, key: &SignInKey) -> Option<SshDestination> {
        let connections = self.hosts.connections(&key.host)?;
        connections.get(&key.connection)?.ssh_destination()
    }

    fn keep_host_keys(&mut self) {
        self.show_hosts();
        let methods = self.state.hosts.iter().flat_map(|host| {
            let methods = host.connections.all().iter();
            methods.map(|method| (SignInKey::of(&host.id, method), method.ssh_destination()))
        });
        let saved = methods.filter_map(|(key, destination)| Some((key, destination?)));
        self.runner.saves_ssh(saved.collect());
    }

    fn change_address(&mut self, key: &SignInKey, address: String) -> bool {
        let moved = self.change_connections(&key.host, |connections| {
            connections.change_address(&key.connection, address)
        });
        self.keep_host_keys();
        self.state.connections_not_saved = None;
        if moved && let Ok(work) = self.hosts.sign_in_again(key) {
            self.runner.start(work);
        }
        moved
    }

    fn look_for_this_computer(&mut self) {
        if self.adding.starts_looking() {
            self.runner.start(Work::LookForThisComputer);
        }
    }

    fn start_adding(&mut self, way: Way) {
        let to_add = self.adding.start(way);
        self.add(to_add);
    }

    fn reinstall(&mut self, host: &HostId) {
        let connections = self.hosts.connections(host);
        let Some(method) = connections.and_then(Connections::over_ssh) else {
            return;
        };
        let Some(destination) = method.ssh_destination() else {
            return;
        };
        let key = SignInKey::of(host, method);
        self.open_guide(Some(host.clone()));
        let to_add = self.adding.start_again(Way::Ssh(destination), key);
        self.add(to_add);
    }

    fn add(&mut self, to_add: Option<ToAdd>) {
        let Some(to_add) = to_add else {
            return;
        };
        let hosts = self.state.hosts.iter();
        let known = hosts
            .filter(|host| host.status != HostStatus::Removing)
            .flat_map(known_methods)
            .collect();
        self.runner.start(Work::Add(to_add, known));
    }

    fn reached(&mut self, attempt: Attempt, reached: Reached) {
        if let Some(key) = self.adding.key_to_replace(attempt)
            && self.hosts.has(&key.host)
        {
            return reached.keep(Keeping::InPlaceOf(key.clone()));
        }
        let known = reached.service.as_ref();
        let known = known.and_then(|service| self.hosts.known_as(service));
        let same_key_as = reached.same_key_as.as_ref();
        let known = known.or(same_key_as.filter(|host| self.hosts.has(host)));
        let Some(host) = known.cloned() else {
            return self.adding.joins_as_new(attempt, reached);
        };
        match self.key_of_the_same_way(&host, &reached) {
            Some(key) => reached.keep(Keeping::InPlaceOf(key)),
            None => self.adding.ask(attempt, host, reached),
        }
    }

    fn key_of_the_same_way(&self, host: &HostId, reached: &Reached) -> Option<SignInKey> {
        let mut hosts = self.state.hosts.iter();
        let host = hosts.find(|kept| kept.id == *host)?;
        let mut keys = host
            .connections
            .all()
            .iter()
            .filter(|method| method.leads_to(reached.kind, reached.address.as_deref()))
            .map(|method| SignInKey::of(&host.id, method));
        if reached.kind != ConnectionKind::Relay {
            return keys.next();
        }
        keys.find(|key| {
            reached.not_signed_in.contains(key) || host.was_removed_through(&key.connection)
        })
    }

    fn paired(&mut self, outcome: Outcome) {
        self.relays.paired_again();
        match outcome {
            Outcome::Reached(attempt, reached) => self.reached(attempt, reached),
            Outcome::Add(paired, method, kept) => {
                let host = paired.key().host.clone();
                if self.hosts.has(&host) {
                    if self.add_method(paired.key(), method) {
                        let _ = kept.send(());
                        self.adding.method_added(paired);
                    }
                } else if self.join(&host, method) {
                    let _ = kept.send(());
                    self.adding.added(paired);
                }
            }
            Outcome::Refresh(paired) => match self.sign_in_again(&paired) {
                Ok(work) => {
                    self.runner.start(work);
                    self.adding.refreshed(paired);
                }
                Err(NotKept) => self.adding.host_gone(&paired),
            },
            Outcome::LinkExpired => self.opened_links.tell(LinkNotice::PairingLinkExpired),
            Outcome::LeftBehind(host) => self.left_behind(host.as_ref()),
        }
    }

    fn sign_in_again(&mut self, paired: &Paired) -> Result<Option<Work>, NotKept> {
        if self.adding.key_to_replace(paired.attempt()) == Some(paired.key()) {
            self.hosts.starts_over(&paired.key().host);
        }
        self.hosts.sign_in_again(paired.key())
    }

    fn join(&mut self, host: &HostId, method: ConnectionMethod) -> bool {
        let name = self.unused_name(match method.kind {
            ConnectionKind::ThisComputer => Text::ThisComputer,
            ConnectionKind::Https | ConnectionKind::Ssh | ConnectionKind::Relay => Text::Host,
        });
        let mut settings = self.state.settings(&self.hosts, &self.files_windows);
        let added = Host::new(host.clone(), name, Connections::only(method));
        settings.hosts.push(SavedHost::from(&added));
        let is_saved = self.keeper.now(settings);
        if is_saved {
            self.runner.start(self.hosts.add(added));
            self.keep_host_keys();
        }
        is_saved
    }

    fn add_method(&mut self, key: &SignInKey, method: ConnectionMethod) -> bool {
        if self.hosts.add_method(&key.host, method).is_err() {
            return false;
        }
        let is_saved = self
            .keeper
            .now(self.state.settings(&self.hosts, &self.files_windows));
        if !is_saved {
            self.hosts.removed(key, true);
        } else {
            self.runner.start(self.hosts.look_again(&key.host));
            self.keep_host_keys();
        }
        is_saved
    }

    fn unused_name(&self, name: Text) -> String {
        let name = name.in_language(self.state.language);
        let taken = |name: &str| self.state.hosts.iter().any(|host| host.name == name);
        if !taken(name) {
            return name.to_owned();
        }
        (2..)
            .map(|number| format!("{name} {number}"))
            .find(|name| !taken(name))
            .unwrap_or_default()
    }

    fn rename(&mut self, host: &HostId, name: &str) {
        if let Some(name) = host_name(name) {
            self.hosts.rename(host, name);
            self.show_chats();
        }
    }

    fn remove_connection(&mut self, key: SignInKey) {
        if self.hosts.is_last_connection(&key) {
            return self.remove_host(key.host);
        }
        if self.change_connections(&key.host, |connections| connections.remove(&key.connection)) {
            self.runner.start(Work::Remove(key, Removing::Connection));
        }
    }

    fn remove_host(&mut self, host: HostId) {
        let Some(work) = self.hosts.remove(&host) else {
            return;
        };
        for work in work {
            self.runner.start(work);
        }
        let selected = self.state.main.selected.as_ref();
        let terminal = self.state.tab_terminal.as_ref();
        if selected.is_some_and(|chat| chat.host == host)
            || terminal.is_some_and(|shown| shown.host == host)
        {
            self.main.terminal.leave();
        }
        for (chat, sight) in &mut self.windows {
            if chat.host == host {
                sight.terminal.leave();
            }
        }
        for (chat, outbox) in &mut self.outboxes {
            if chat.host == host {
                outbox.give_up();
            }
        }
        self.requests.give_up(&host);
        self.agent_settings.give_up(&host);
        self.notes.give_up(&host);
        self.files.forget(&host);
        self.hosts.stop_undoing(&host);
        self.tab_changes.give_up(&host);
        self.new_devices.give_up(&host);
        self.worktrees.give_up(&host);
        self.show_chats();
    }

    fn heard(&mut self, host: &HostId, heard: Heard, was: Vec<StatusHere>) {
        match heard {
            Heard::Status(work) => {
                self.new_chats.host_changed(host);
                self.new_in_sources.host_changed(host);
                let is_connected = self.hosts.is_connected(host);
                self.requests.follow_line(host, is_connected);
                if is_connected {
                    self.agent_settings.host_changed(host);
                    self.slash.host_changed(host);
                } else {
                    self.notifications.chats_lost(host);
                    if !self.hosts.is_only_refused(host) {
                        self.notifications.line_broke(host);
                    }
                    self.files.line_lost(host);
                }
                if !is_connected {
                    self.line_stops(host);
                }
                self.line_moves_elsewhere(host);
                self.runner.start(work);
                self.show_chats();
                self.send_waiting(host);
                self.time_line(host);
            }
            Heard::Chats => {
                if let Ok(now) = Timestamp::try_from(self.runner.now()) {
                    self.state.unread.see_host(host, now);
                }
                self.offline.listed(host, self.hosts.chats_of(host));
                self.forget_closed_tabs(host);
                self.requests.follow(host, &self.hosts.every_chat(host));
                self.notifications.starts_with_chats(host, &self.requests);
                if self.hosts.abilities(host).is_some_and(|it| !it.requests) {
                    self.notifications.is_up_to_date(host);
                }
                self.show_chats_after(&was);
                self.follow_conversations(host);
                self.line_moves(host, |chat| chat.source().is_none());
                self.line_moves_elsewhere(host);
                self.send_waiting(host);
            }
            Heard::OtherChats => {
                if let Ok(now) = Timestamp::try_from(self.runner.now())
                    && let Some(others) = self.hosts.others(host)
                {
                    for source in others.working() {
                        self.state.unread.see_source(host, source, now);
                    }
                }
                self.offline.listed_elsewhere(host, &self.hosts);
                self.forget_closed_tabs(host);
                self.follow_sources(host, false);
                self.requests.follow(host, &self.hosts.every_chat(host));
                self.follow_sources(host, true);
                let is_connected = self.hosts.is_connected(host);
                self.requests.follow_line(host, is_connected);
                self.show_chats_after(&was);
                self.line_moves_elsewhere(host);
                self.send_waiting(host);
                self.time_line(host);
            }
            Heard::Workspaces => {
                self.forget_closed_tabs(host);
                self.requests.follow(host, &self.hosts.every_chat(host));
                self.show_chats_after(&was);
            }
            Heard::Conversation(Reader::Chat(viewer), id, change) => {
                self.conversation_went_on(&viewer, &id, change);
            }
            Heard::Suggestion(viewer, id, text) => {
                let view = self.state.view_mut(&viewer);
                let conversation = view.map(|view| &mut view.conversation);
                if let Some(conversation) = conversation.filter(|it| it.id() == Some(&id)) {
                    let text = text.map(|text| clean(&text).trim().to_owned());
                    let text = text.filter(|text| !text.is_empty());
                    conversation.suggestion = text.map(Into::into);
                }
            }
            Heard::Todos(Reader::Chat(viewer), todos) => {
                if let Some(view) = self.state.view_mut(&viewer) {
                    view.conversation.lists(todos);
                }
            }
            Heard::Todos(Reader::Page(_), _) => {}
            Heard::Conversation(Reader::Page(viewer), id, change) => {
                self.agent_went_on(&viewer, &id, change);
            }
            Heard::NewDevices(change) => {
                if let relay::NewDeviceChange::Ended { reason, .. } = &change
                    && *reason == relay::NewDeviceEnd::Approved
                {
                    self.upkeep.read_devices_again(host);
                }
                self.new_devices.change(host, change);
            }
            Heard::Request(change) => {
                let abilities = self.hosts.abilities(host).unwrap_or_default();
                let is_whole = matches!(change, relay::RequestChange::All(_));
                self.requests.change(host, abilities, change);
                if is_whole {
                    self.notifications
                        .starts_with_requests(host, &self.requests);
                    self.notifications.is_up_to_date(host);
                }
                self.show_chats();
            }
        }
    }

    fn follow_sources(&mut self, host: &HostId, that_work: bool) {
        let Some(others) = self.hosts.others(host) else {
            return;
        };
        let sources = others.sources();
        for source in sources.filter(|source| others.trouble(source).is_none() == that_work) {
            let chats = others.all().iter();
            let chats = chats.filter(|other| other.known.source.as_str() == source);
            let chats = chats.map(|other| ChatPlace {
                host: host.clone(),
                chat: other.chat.id.clone(),
            });
            let chats = chats.collect();
            let notifications = &mut self.notifications;
            match that_work {
                true => notifications.source_works(host, source, &chats, &self.requests),
                false => notifications.source_left(host, source, &chats, &self.requests),
            }
        }
    }

    fn conversation_went_on(
        &mut self,
        viewer: &Viewer,
        id: &relay::ConversationId,
        change: Result<Change, Cause>,
    ) {
        let Some(chat) = self.reading(viewer).cloned() else {
            return;
        };
        let tells_outbox = self.first_reading(&chat).as_ref() == Some(viewer);
        let now = self.now();
        let Some(view) = self.state.view_mut(viewer) else {
            return;
        };
        let conversation = &mut view.conversation;
        match change {
            Ok(change) if !conversation.takes(&change) => {}
            Ok(change) => {
                let was_offline = conversation.is_offline();
                let wants_older = conversation.change(change);
                conversation.was_read(now);
                if was_offline {
                    let ticket = self.offline.next_ticket();
                    conversation.catches_up(ticket);
                    let work = Work::TellCaughtUp(viewer.clone(), ticket);
                    self.runner.start(work);
                }
                if tells_outbox && let Some(outbox) = self.outboxes.get_mut(&chat) {
                    outbox.read(id, conversation.messages());
                }
                if wants_older {
                    self.read_older(viewer);
                }
                self.conversation_changed(viewer);
            }
            Err(error) => {
                conversation.failed(error);
                if conversation.phase == ConversationPhase::NothingYet
                    && tells_outbox
                    && let Some(outbox) = self.outbox(&chat)
                {
                    outbox.nothing_said_yet();
                }
            }
        }
    }

    fn read_selected(&mut self, viewer: &Viewer) {
        let Some(view) = self.state.view(viewer) else {
            return;
        };
        let selected = view.selected.clone();
        let chat = selected.as_ref().and_then(|chat| self.hosts.chat(chat));
        let id = chat.and_then(|chat| chat.conversation.clone());
        let cannot_read = selected.as_ref().and_then(|chat| self.cannot_read(chat));
        let same_chat = self.reading(viewer) == selected.as_ref();
        let is_elsewhere = selected
            .as_ref()
            .is_some_and(|chat| chat.source().is_some());
        let has_left = same_chat && chat.is_some() && id.is_none() && !is_elsewhere;
        if let Some(view) = self.state.view_mut(viewer)
            && view.conversation.is_copy()
        {
            let conversation = &mut view.conversation;
            if has_left {
                *conversation = Conversation::of(None, None);
            } else if let Some(id) = id.as_ref().filter(|_| same_chat)
                && conversation.continues_as(id)
            {
                if let Some(chat) = &selected {
                    let reader = Reader::Chat(viewer.clone());
                    self.hosts.read(&reader, chat.host(), Some(id.clone()));
                }
                return;
            }
        }
        let Some(view) = self.state.view(viewer) else {
            return;
        };
        let phase = view.conversation.phase;
        let changes = is_elsewhere
            && phase != ConversationPhase::Open
            && phase != cannot_read.unwrap_or(ConversationPhase::NothingYet);
        let is_same = match id.is_none() {
            true => !changes,
            false => view.conversation.id() == id.as_ref(),
        };
        if same_chat && is_same {
            return;
        }
        if !same_chat {
            self.stop_reading(viewer);
        }
        if let Some(sight) = self.sight_mut(viewer) {
            sight.reading.clone_from(&selected);
        }
        if let Some(chat) = &selected
            && self.first_reading(chat).as_ref() == Some(viewer)
            && let Some(outbox) = self.outbox(chat)
        {
            outbox.open();
            if let Some(id) = id.as_ref().filter(|_| is_elsewhere && same_chat) {
                outbox.moved_to(id);
            }
            if id.is_none() {
                outbox.nothing_said_yet();
            }
            self.slash.opened(chat, self.runner.now());
        }
        let Some(view) = self.state.view_mut(viewer) else {
            return;
        };
        let conversation = &mut view.conversation;
        let is_first = same_chat && conversation.id().is_none();
        let place = conversation.place.take().filter(|_| is_first);
        let time_away = conversation.take_time_away().filter(|_| same_chat);
        let goes_on = is_elsewhere && same_chat && conversation.phase == ConversationPhase::Open;
        *conversation = match (&id, cannot_read) {
            (Some(id), _) if goes_on => std::mem::take(conversation).moved_to(id.clone()),
            (None, Some(why)) => Conversation::not_open(why, place),
            _ => Conversation::of(id.clone(), place),
        }
        .with_time_away(time_away);
        view.pages.clear();
        if let Some(chat) = &selected {
            self.hosts
                .read(&Reader::Chat(viewer.clone()), chat.host(), id);
        }
    }

    fn cannot_read(&self, chat: &ChatKey) -> Option<ConversationPhase> {
        let others = self.hosts.others(chat.host())?;
        if others.trouble(chat.source()?).is_some() {
            return Some(ConversationPhase::Unreadable);
        }
        let is_offered = others.chat(chat)?.abilities.reads;
        (!is_offered).then_some(ConversationPhase::NotOffered)
    }

    fn stop_reading(&mut self, viewer: &Viewer) {
        let sight = self.sight_mut(viewer);
        let Some(left) = sight.and_then(|sight| sight.reading.take()) else {
            return;
        };
        let now = self.runner.now();
        if let Some(view) = self.state.view(viewer)
            && !self.hosts.is_closed(&left)
            && let Some(chat) = self.state.known_as(&left, view)
        {
            self.offline.keep_if_changed(chat, &view.conversation, now);
        }
        self.hosts
            .read(&Reader::Chat(viewer.clone()), left.host(), None);
        let still = self.first_reading(&left);
        let still = still.and_then(|viewer| self.state.view(&viewer));
        let conversation = still.map(|view| view.conversation.clone());
        let Some(outbox) = self.outbox(&left) else {
            return;
        };
        match &conversation {
            Some(conversation) if conversation.phase == ConversationPhase::Open => {
                if let Some(id) = conversation.id() {
                    outbox.read(id, conversation.messages());
                }
            }
            Some(_) => {}
            None => outbox.leave(),
        }
    }

    fn show_chats_after(&mut self, was: &[StatusHere]) {
        self.show_chats();
        for (viewer, chat, status) in self.statuses_here() {
            let was = was.iter().find(|(before, ..)| *before == viewer);
            if was.is_some_and(|(_, was, before)| (was, before) != (&chat, &status)) {
                self.look_for_first_words(&viewer);
            }
        }
    }

    fn statuses_here(&self) -> Vec<StatusHere> {
        let viewers = self.state.viewers().into_iter();
        let statuses = viewers.filter_map(|viewer| {
            let chat = self.reading(&viewer)?.clone();
            let status = self.hosts.chat(&chat)?.status;
            Some((viewer, chat, status))
        });
        statuses.collect()
    }

    fn look_for_first_words(&self, viewer: &Viewer) {
        let conversation = self.state.view(viewer).map(|view| &view.conversation);
        let waits = conversation.is_some_and(|conversation| {
            conversation.phase == ConversationPhase::NothingYet && conversation.id().is_some()
        });
        if let Some(chat) = self.reading(viewer).filter(|_| waits) {
            self.hosts
                .read_again(&Reader::Chat(viewer.clone()), chat.host());
        }
    }

    fn now(&self) -> Option<Timestamp> {
        Timestamp::try_from(self.runner.now()).ok()
    }

    fn reload(&mut self, viewer: &Viewer) {
        self.read_page_again(viewer);
        match viewer {
            Viewer::Main => {
                self.reload_hosts();
                self.changes.reload();
                self.contexts.reload();
                if matches!(self.state.content(), Content::Chat(_)) && !self.state.main.in_terminal
                {
                    self.reload_conversation(viewer);
                }
            }
            Viewer::Window(_) if self.state.can_reload(viewer) => self.reload_conversation(viewer),
            Viewer::Window(_) | Viewer::Shell(_) => {}
        }
    }

    fn reload_hosts(&mut self) {
        let hosts: Vec<_> = self
            .state
            .hosts
            .iter()
            .map(|host| host.id.clone())
            .collect();
        for host in hosts {
            self.reload_host(&host);
        }
    }

    fn reload_host(&mut self, host: &HostId) {
        self.upkeep.read_again(host);
        self.files_windows.reload(host);
        self.shells.reload(host);
        for work in self.hosts.reload(host) {
            self.runner.start(work);
        }
    }

    fn reload_conversation(&mut self, viewer: &Viewer) {
        let Some(host) = self.reading(viewer).map(|chat| chat.host().clone()) else {
            return;
        };
        if !self.hosts.is_reached(&host) {
            return self.reload_host(&host);
        }
        let number = self.hosts.next_reload();
        let view = self.state.view_mut(viewer);
        if view.is_some_and(|view| view.conversation.begin_reload(number)) {
            self.hosts.read_again(&Reader::Chat(viewer.clone()), &host);
            let what = Reloads::Conversation(viewer.clone());
            self.runner.start(Work::ReloadTakesLong(what, number));
        }
    }

    fn keep_reloading(&mut self, viewer: &Viewer) {
        let host = self.reading(viewer).map(|chat| chat.host().clone());
        let is_reached = host.is_some_and(|host| self.hosts.is_reached(&host));
        if let Some(view) = self.state.view_mut(viewer).filter(|_| !is_reached) {
            view.conversation.stop_reload();
        }
    }

    fn conversation_changed(&mut self, viewer: &Viewer) {
        let chat = self.reading(viewer).cloned();
        if chat.is_some_and(|chat| self.offline.has_changed(&chat)) {
            self.runner.start(Work::WaitToKeepOffline);
        }
    }

    fn keep_changed_offline(&mut self) {
        let now = self.runner.now();
        for chat in self.offline.take_changed() {
            if self.hosts.is_closed(&chat) {
                continue;
            }
            let viewer = self.first_reading(&chat);
            if let Some(view) = viewer.and_then(|viewer| self.state.view(&viewer))
                && let Some(chat) = self.state.known_as(&chat, view)
            {
                self.offline.keep(chat, &view.conversation, now);
            }
        }
    }

    fn forget_closed_tabs(&mut self, host: &HostId) {
        let hosts = &self.hosts;
        let is_kept = |tab: &ChatKey| tab.host() != host || !hosts.has_lost(tab);
        self.state.pinned.retain(is_kept);
        self.state.muted.retain(is_kept);
    }

    fn finish_keeping_offline(&mut self) {
        self.keep_changed_offline();
        self.offline.finish();
    }

    fn shelved(&mut self, shelved: Shelved) {
        let before = self.state.offline_content.chats;
        if let Some((chat, copy)) = self.offline.heard(shelved) {
            for viewer in self.state.viewers() {
                let is_reading = self.reading(&viewer) == Some(&chat);
                let is_listed = self.hosts.chat(&chat).is_some();
                let is_answering = self.is_answering(chat.host());
                if let Some(copy) = &copy
                    && let Some(view) = self.state.view_mut(&viewer).filter(|_| is_reading)
                    && view.conversation.has_nothing_from(is_listed, is_answering)
                {
                    view.conversation.show_copy(copy);
                }
            }
        }
        if self.offline.shown().chats != before {
            self.show_chats();
        }
    }

    fn is_answering(&self, host: &HostId) -> bool {
        let status = self.hosts.status_of(host);
        self.hosts.is_reached(host) && !status.is_some_and(HostStatus::is_trouble)
    }

    fn keep_offline(&mut self) {
        let now = self.runner.now();
        for viewer in self.state.viewers() {
            let Some(chat) = self.reading(&viewer).cloned() else {
                continue;
            };
            let Some(status) = self.hosts.status_of(chat.host()) else {
                continue;
            };
            let listed = self.hosts.chat(&chat);
            let is_listed = listed.is_some();
            let session = self.counterpart(&chat).session.filter(|_| is_listed);
            let is_closed = self.hosts.is_closed(&chat);
            let is_answering = self.is_answering(chat.host());
            let Some(view) = self.state.view_mut(&viewer) else {
                continue;
            };
            let conversation = &mut view.conversation;
            conversation.no_offline_copy = None;
            if status == HostStatus::Connected {
                if is_closed {
                    conversation.was_closed();
                } else if conversation.asks_for_latest() {
                    let reader = Reader::Chat(viewer.clone());
                    self.hosts.read_again(&reader, chat.host());
                }
                continue;
            }
            if status.is_trouble() {
                conversation.goes_offline();
            }
            if conversation.has_nothing_from(is_listed, is_answering) {
                let opened = self.offline.open(&chat, session, now);
                conversation.no_offline_copy = opened.err().filter(|_| status.is_trouble());
            }
        }
        self.state.offline_content = self.offline.shown();
    }

    fn read_older(&self, viewer: &Viewer) {
        if let Some(chat) = self.reading(viewer) {
            self.hosts
                .read_older(&Reader::Chat(viewer.clone()), chat.host());
        }
    }

    fn open_chat(&mut self, chat: ChatKey) {
        if self.hosts.has(chat.host()) && !self.stays_with_new_chat(&chat) {
            self.notifications.take_back(&NotificationTag::of(&chat));
            self.state.unread.unmark(&chat);
            self.select(chat);
            self.state.sidebar_in_front = false;
        }
    }

    fn select(&mut self, chat: ChatKey) {
        if self.state.main.selected.as_ref() != Some(&chat) {
            self.state.main.in_terminal = false;
        }
        if matches!(self.state.content(), Content::AskAboutNotifications) {
            self.answered_about_notifications();
        }
        self.state.tab_terminal = None;
        self.layout = None;
        self.changes.close();
        self.state.main.pages.clear();
        self.state.main.selected = Some(chat);
        self.show_beside();
        self.state.guide_behind = true;
        self.read_selected(&Viewer::Main);
    }

    fn show_tab_terminal(&mut self, terminal: TabTerminal) {
        let shown = self.state.tab_terminal.as_ref();
        let is_shown = shown
            .is_some_and(|shown| (&shown.host, &shown.pane) == (&terminal.host, &terminal.pane));
        if !is_shown {
            self.main.terminal.leave();
        }
        self.leave_content();
        self.state.tab_terminal = Some(terminal);
    }

    fn leave_content(&mut self) {
        if matches!(self.state.content(), Content::AskAboutNotifications) {
            self.answered_about_notifications();
        }
        self.state.main.selected = None;
        self.state.main.in_terminal = false;
        self.state.tab_terminal = None;
        self.state.sidebar_in_front = false;
        self.state.guide_behind = true;
        self.layout = None;
        self.show_beside();
        self.read_selected(&Viewer::Main);
    }

    fn open_tab(&mut self, tab: ChatKey) {
        if self.hosts.chat(&tab).is_none() && self.hosts.tab(&tab).is_some() {
            self.open_terminal_tab(tab);
        } else {
            self.open_chat(tab);
        }
    }

    fn show_layout(&mut self, chat: &ChatKey) {
        let is_shown = self.state.main.selected.as_ref();
        let is_shown = is_shown.is_some_and(|shown| shown.is_same_tab(chat));
        let has_tab = self.hosts.abilities_of(chat).has_tab;
        if !has_tab || self.hosts.chat(chat).is_none() || self.stays_with_new_chat(chat) {
            return;
        }
        if !is_shown {
            self.select(chat.clone());
        }
        self.state.guide_behind = true;
        self.state.sidebar_in_front = false;
        self.layout = Some(chat.whole_tab());
    }

    fn terminal_tab(&self) -> Option<ChatKey> {
        let Content::Terminal(shown) = self.state.content() else {
            return None;
        };
        let workspaces = self.hosts.workspaces(&shown.host)?.iter();
        let mut tabs = workspaces.flat_map(|workspace| &workspace.tabs);
        let tab = tabs.find(|tab| tab.panes.iter().any(|pane| pane.id == shown.pane))?;
        Some(ChatKey::of_tab(&shown.host, &tab.id))
    }

    fn open_terminal_tab(&mut self, tab: ChatKey) {
        let Some((_, found)) = self.hosts.tab(&tab) else {
            return;
        };
        let panes: Vec<_> = found.panes.iter().map(|pane| pane.id.clone()).collect();
        if self.stays_with_new_chat(&tab) {
            return;
        }
        if let [pane] = &panes[..] {
            self.open_pane_terminal(&tab, pane);
        } else {
            self.leave_content();
            self.layout = Some(tab);
        }
    }

    fn open_pane(&mut self, pane: &PaneId) {
        let Some(tab) = self.layout.clone() else {
            return;
        };
        let host = tab.host();
        let agent = self.hosts.agent_in(host, pane);
        match agent.filter(|chat| chat.is_same_tab(&tab)) {
            Some(chat) => {
                self.open_chat(chat);
                self.state.main.in_terminal = false;
            }
            None => self.open_pane_terminal(&tab, pane),
        }
    }

    fn open_pane_terminal(&mut self, tab: &ChatKey, pane: &PaneId) {
        let Some((workspace, found)) = self.hosts.tab(tab) else {
            return;
        };
        let is_here = found.panes.iter().any(|kept| kept.id == *pane);
        let host = self.hosts.shown_as(tab.host()).filter(|_| is_here);
        if let Some(host) = host {
            let terminal = TabTerminal {
                host: host.id,
                host_name: host.name,
                workspace: FolderName::Named(workspace.name.clone()),
                pane: pane.clone(),
            };
            self.show_tab_terminal(terminal);
        }
    }

    fn read_layout_again(&mut self) {
        let Some(host) = self.layout.as_ref().map(|tab| tab.host().clone()) else {
            return;
        };
        if self.hosts.is_connected(&host) {
            self.hosts.read_workspaces_again(&host);
        } else if let Some(work) = self.hosts.try_again(&host) {
            self.runner.start(work);
        }
    }

    fn keep_layout(&mut self) {
        let selected = self.state.main.selected.as_ref();
        self.state.layout = self.layout.as_ref().and_then(|tab| {
            let (hosts, requests) = (&self.hosts, &self.requests);
            TabLayout::of(tab, selected, &self.state.chats, hosts, requests)
        });
        if self.state.layout.is_none() {
            self.layout = None;
        }
        self.state.terminal_tabs = terminal_tabs(&self.hosts);
        self.state.terminal_tab = self.terminal_tab();
    }

    fn switch_to_terminal(&mut self, viewer: &Viewer, in_terminal: bool) {
        match viewer {
            Viewer::Main => {
                if let Content::Chat(chat) = self.state.content() {
                    let opens = chat.abilities.opens_terminal;
                    self.state.main.pages.clear();
                    self.changes.close();
                    self.state.main.in_terminal = in_terminal && opens;
                    self.state.sidebar_in_front = false;
                }
            }
            Viewer::Shell(_) => {}
            Viewer::Window(chat) => {
                let is_there = self.state.chat(chat);
                let is_there = is_there.is_some_and(|chat| chat.abilities.opens_terminal);
                if let Some(view) = self.state.view_mut(viewer) {
                    view.pages.clear();
                    view.in_terminal = in_terminal && is_there;
                }
            }
        }
    }

    fn keep_windows(&mut self) {
        let State { windows, hosts, .. } = &mut self.state;
        for window in windows {
            let host = hosts.iter().find(|host| host.id == *window.chat.host());
            if let Some(host) = host {
                window.host_name.clone_from(&host.name);
            }
            window.ended = if host.is_none() {
                Some(WindowEnd::HostRemoved)
            } else if self.hosts.is_tab_closed(&window.chat) {
                Some(WindowEnd::TabClosed)
            } else {
                None
            };
        }
    }

    fn seat(&self, viewer: &Viewer) -> Option<Seat> {
        let in_terminal = self.state.view(viewer)?.in_terminal;
        match (viewer, self.state.content()) {
            (Viewer::Shell(shell), _) => Some(Seat::Shell(shell.clone())),
            (Viewer::Window(chat), _) => {
                let is_there = in_terminal && self.state.chat(chat).is_some();
                is_there.then(|| Seat::Chat(chat.clone()))
            }
            (Viewer::Main, Content::Chat(chat)) if in_terminal => {
                Some(Seat::Chat(chat.key.clone()))
            }
            (Viewer::Main, Content::Terminal(shown)) => {
                Some(Seat::Pane(shown.host.clone(), shown.pane.clone()))
            }
            _ => None,
        }
    }

    fn keep_terminal(&mut self, viewer: &Viewer) {
        let seat = self.seat(viewer);
        let is_read_only = seat
            .as_ref()
            .is_some_and(|seat| self.hosts.is_read_only(seat.host()));
        let place = seat.as_ref().and_then(|seat| self.terminal_place(seat));
        let line = seat
            .as_ref()
            .map_or(TerminalLine::Fine, |seat| self.line_to(seat));
        self.last_terminal += 1;
        let number = self.last_terminal;
        let Some(terminal) = self.terminal_mut(viewer) else {
            return;
        };
        let work = match seat {
            Some(seat) => terminal.keep(number, seat, place, line),
            None => {
                terminal.leave();
                None
            }
        };
        let status = terminal.status();
        let fit = terminal.fit_shown();
        self.runner.start(work);
        if let Some(view) = self.state.view_mut(viewer) {
            view.terminal = status;
            view.terminal_is_read_only = is_read_only;
            view.terminal_fit = fit;
        }
    }

    fn line_to(&self, seat: &Seat) -> TerminalLine {
        let other = match seat {
            Seat::Chat(chat) if !self.hosts.is_reached(chat.host()) => None,
            Seat::Chat(chat) => self.hosts.other(chat),
            Seat::Pane(..) | Seat::Shell(_) => None,
        };
        let is_shell = matches!(seat, Seat::Shell(_));
        let is_unreached_shell = is_shell && !self.hosts.is_reached(seat.host());
        match other {
            _ if is_unreached_shell || self.hosts.has_lost_line(seat.host()) => TerminalLine::Lost,
            Some(other) if other.trouble.is_some() => TerminalLine::SourceAway,
            Some(other) if !other.abilities.opens_terminal => TerminalLine::Gone,
            _ => TerminalLine::Fine,
        }
    }

    fn terminal_place(&self, seat: &Seat) -> Option<TerminalPlace> {
        let (target, connection) = match seat {
            Seat::Chat(chat) => {
                let access = self.hosts.may_look(chat).ok()?;
                let target = match access.other {
                    Some(other) => Target::Other(Box::new(other.known.clone())),
                    None => Target::Chat(access.chat.id.clone()),
                };
                (target, access.connection)
            }
            Seat::Pane(host, pane) => {
                let connection = self.hosts.may_ask(host).ok()?;
                (Target::Pane(pane.clone()), connection)
            }
            Seat::Shell(key) => {
                let window = self.state.shell_window(key)?;
                if window.barrier.is_some() {
                    return None;
                }
                let connection = self.hosts.reached(key.host())?;
                (Target::Shell(window.shell.clone()), connection)
            }
        };
        Some(TerminalPlace {
            target,
            connection: Arc::downgrade(&connection),
        })
    }

    fn terminal_numbered(&mut self, number: u64) -> Option<&mut ChatTerminal> {
        let windows = self.windows.values_mut();
        let sights = [&mut self.main].into_iter().chain(windows);
        let mut terminals = sights.map(|sight| &mut sight.terminal);
        terminals.find(|terminal| terminal.has_session(number))
    }

    fn keep_status_bars(&mut self) {
        let hosts = self.state.hosts.iter();
        let hosts = hosts.filter(|host| {
            let connection = self.hosts.reached(&host.id);
            connection.is_some_and(|known| !known.supports(relay::Capability::StatusBar))
        });
        self.state.hosts_showing_status_bar = hosts.map(|host| host.name.clone()).collect();
        if !self.state.status_bar_hidden {
            return;
        }
        for viewer in self.state.viewers() {
            let Some(Seat::Chat(chat)) = self.seat(&viewer) else {
                continue;
            };
            let Ok(access) = self.hosts.may_look(&chat) else {
                continue;
            };
            let agent = access.chat.agent.as_deref().and_then(UsageAgent::called);
            let is_drawn_by_claude = agent == Some(UsageAgent::Claude);
            let connection = access.connection;
            let can_tell = connection.supports(relay::Capability::StatusBar);
            let pane = access.chat.id.pane();
            if !is_drawn_by_claude || !can_tell {
                continue;
            }
            let terminal = self.terminal_mut(&viewer);
            if let Some(number) = terminal.and_then(ChatTerminal::wants_status_bar) {
                let errand = Errand::ReadStatusBar(number, pane);
                self.runner
                    .start(self.hosts.run(chat.host(), connection, errand));
            }
        }
    }

    fn keep_shells(&mut self) {
        for work in self.shells.due(&self.hosts) {
            self.runner.start(work);
        }
        self.state.shell_windows = self.shells.windows(&self.hosts);
        let windows = self.state.shell_windows.iter();
        let keys: Vec<_> = windows.map(|window| window.key.clone()).collect();
        self.shell_terminals.retain(|key, _| keys.contains(key));
        for key in keys {
            self.shell_terminals.entry(key.clone()).or_default();
            let viewer = Viewer::Shell(key.clone());
            self.keep_terminal(&viewer);
            if let Some(view) = self.state.view(&viewer) {
                self.shells.keep_view(&key, view);
            }
        }
        self.shells.show_on_page(self.state.host_page.clone());
        self.state.shell_question = self.shells.question();
        self.state.host_shells = self.shells.shown_on_page(&self.hosts);
    }

    fn open_files(&mut self, host: &HostId, path: Option<String>) {
        if self.hosts.has(host) {
            self.files_windows.open(host, path);
        }
    }

    pub fn take_files_to_open(&mut self) -> Vec<FileToOpen> {
        self.files_windows.take_to_open()
    }

    fn keep_files_windows(&mut self) {
        self.files_windows
            .show_on_page(self.state.host_page.clone());
        for (host, path) in self.files_windows.take_to_edit() {
            self.editors.open(&host, &path);
        }
        let works = self.files_windows.due(&self.hosts);
        for work in works.into_iter().chain(self.editors.due(&self.hosts)) {
            self.runner.start(work);
        }
        let hosts = self.state.hosts.iter();
        let allowed = hosts.filter(|host| self.files_windows.is_allowed(&host.id));
        self.state.files_allowed = allowed.map(|host| host.id.clone()).collect();
        self.state.allowed_folders = self.files_windows.allowed_on_page();
        self.state.transfers_under_way = self.files_windows.transfers_under_way();
        self.state.folder_uploads_under_way = self.files_windows.folder_uploads_under_way();
        let language = self.state.language;
        self.state.files_windows = self.files_windows.shown(&self.hosts, language);
        self.state.editors = self.editors.shown(&self.hosts);
        for editor in &mut self.state.editors {
            editor.folder = self
                .files_windows
                .told_from_home(&editor.host, &editor.folder);
        }
    }

    fn act_on_request(&mut self, key: RequestKey, act: RequestAct) {
        if act.is_writing() {
            self.requests.act(key, act);
            return;
        }
        let viewers = self.state.viewers().into_iter();
        let mut viewers = viewers.filter(|viewer| {
            let place = self.chat_place(viewer);
            place.is_some_and(|place| self.requests.is_from(&place, key))
        });
        let view = viewers.next().and_then(|viewer| self.state.view(&viewer));
        let chat = view.and_then(|view| view.selected.as_ref());
        let Some(Ok(access)) = chat.map(|chat| self.hosts.may_act(chat)) else {
            return;
        };
        if access.other.is_some_and(|other| !other.abilities.answers) {
            return;
        }
        let connection = access.connection;
        let Some(answer) = self.requests.act(key, act) else {
            return;
        };
        let host = answer.host().clone();
        self.runner
            .start(self.hosts.run(&host, connection, Errand::Answer(answer)));
    }

    fn chat_place(&self, viewer: &Viewer) -> Option<ChatPlace> {
        let chat = self.state.view(viewer)?.selected.as_ref()?;
        Some(ChatPlace {
            host: chat.host.clone(),
            chat: self.hosts.chat(chat)?.id.clone(),
        })
    }

    fn keep_requests(&mut self, viewer: &Viewer) {
        let place = self.chat_place(viewer);
        let Some(view) = self.state.view(viewer) else {
            return;
        };
        let (shows_chat, in_front) = match viewer {
            Viewer::Main => (
                matches!(self.state.content(), Content::Chat(_)),
                !self.state.sidebar_in_front,
            ),
            Viewer::Window(_) | Viewer::Shell(_) => (true, true),
        };
        let in_view = shows_chat && !view.in_terminal;
        let looked_at = place.as_ref().filter(|_| in_view);
        self.requests.look(viewer, looked_at, in_front);
        let place = place.as_ref();
        let selected = view.selected.as_ref();
        let blocked = selected.and_then(|chat| self.hosts.may_act(chat).err());
        let request = place.and_then(|place| self.requests.card(viewer, place, blocked));
        let notices = place.map(|place| self.requests.notices(place));
        let look_elsewhere = place.and_then(|place| {
            let abilities = self.hosts.abilities(&place.host)?;
            self.requests.look_elsewhere(place, abilities)
        });
        let other = selected.filter(|chat| chat.source().is_some());
        let other = other.and_then(|chat| Some((chat.host(), self.hosts.other(chat)?)));
        let (request, look_elsewhere) = match other {
            None => (request, look_elsewhere),
            Some((_, other)) if other.abilities.answers => {
                let look = look_elsewhere.map(|look| match look {
                    LookElsewhere::Terminal => LookElsewhere::Source,
                    look => look,
                });
                (request, look)
            }
            Some((host, other)) => {
                let status = self.requests.status(host, &other.chat);
                let waits = status == relay::ChatStatus::NeedsYou && other.trouble.is_none();
                (None, waits.then_some(LookElsewhere::Source))
            }
        };
        if let Some(view) = self.state.view_mut(viewer) {
            view.request = request;
            view.request_notices = notices.unwrap_or_default();
            view.look_elsewhere = look_elsewhere;
        }
        for (after, news) in self.requests.timers() {
            self.runner.start(Work::Later(after, news));
        }
    }

    fn keep_read(&mut self) {
        let viewer = self.state.viewer_looking();
        let seen = viewer.as_ref().and_then(|viewer| {
            let (view, chat) = (self.state.view(viewer)?, self.state.chat_in(viewer)?);
            Some((view, chat))
        });
        let looking_at = seen.and_then(|(view, chat)| match chat.key.is_beside() {
            true => view.listed_as.clone(),
            false => Some(chat.key.clone()),
        });
        if let Some((view, chat)) = seen {
            let messages = view.conversation.messages().iter();
            let latest = messages.rev().find_map(|message| message.at);
            let until = latest.max(chat.last_active);
            if let Some((key, until)) = looking_at.clone().zip(until) {
                self.state.unread.read(&key, until);
            }
        }
        if let Ok(now) = Timestamp::try_from(self.runner.now()) {
            if looking_at != self.looking_at {
                self.looks_at(viewer.zip(looking_at), now);
            }
            self.keep_replied_while_away(now);
        }
    }

    fn looks_at(&mut self, seen: Option<(Viewer, ChatKey)>, now: Timestamp) {
        let chat = seen.as_ref().map(|(_, chat)| chat.clone());
        if let Some(left) = replace(&mut self.looking_at, chat) {
            self.state.unread.was_open(&left, now);
        }
        let Some((viewer, chat)) = seen else { return };
        if let Some(left) = self.state.unread.away_from(&chat)
            && let Some(view) = self.state.view_mut(&viewer)
            && view.conversation.was_away(left, now)
        {
            self.read_older(&viewer);
        }
        self.state.unread.was_open(&chat, now);
    }

    fn keep_replied_while_away(&mut self, now: Timestamp) {
        self.state.replied_while_away.clear();
        let mut next: Option<Timestamp> = None;
        for chat in &self.state.chats {
            let left = self.state.unread.away_from(&chat.key);
            let Some(left) = left.filter(|_| self.state.unread.has_new_reply(chat)) else {
                continue;
            };
            let is_away_at = left + AWAY;
            if is_away_at <= now {
                self.state.replied_while_away.push(chat.key.clone());
            } else {
                next = Some(next.map_or(is_away_at, |next| next.min(is_away_at)));
            }
        }
        let is_sooner = |at: &Timestamp| self.looks_again_at.is_none_or(|waits| *at < waits);
        if let Some(at) = next.filter(is_sooner) {
            self.looks_again_at = Some(at);
            let after = at.duration_since(now).unsigned_abs();
            self.runner.start(Work::LookAgain(after));
        }
    }

    fn answer_new_device(&mut self, device: NewDeviceKey, code: Option<Typed>) {
        let Some((host, answer)) = self.new_devices.answer(device, code) else {
            return;
        };
        match self.hosts.may_tend(&host) {
            Ok(connection) => {
                let errand = Errand::AnswerNewDevice(answer);
                self.runner.start(self.hosts.run(&host, connection, errand));
            }
            Err(blocked) => self.new_devices.answered(answer.blocked(blocked.into())),
        }
    }

    fn keep_sign_ins(&mut self) {
        self.sign_ins.follow(&self.state.hosts);
        self.state.tailscale_sign_in = self.sign_ins.shown();
        self.state.unfinished_sign_in = self.sign_ins.unfinished();
    }

    fn keep_opened_links(&mut self) {
        let selected = self.state.main.selected.as_ref();
        self.opened_links.follow(selected, &self.hosts);
        self.state.link_notice = self.opened_links.notice();
    }

    fn keep_new_devices(&mut self) {
        for (wait, time) in self.new_devices.take_waits() {
            self.runner.start(Work::WaitForNewDevice(wait, time));
        }
        self.state.new_devices = self.new_devices.shown();
    }

    fn keep_service_news(&mut self) {
        let kind = NotificationKind::HostServiceUpdate;
        let ids = self.state.hosts.iter().map(|host| host.id.clone());
        let ids: Vec<_> = ids.collect();
        let wants = |host: &HostId| self.state.notifies && self.hosts.is_kept_and_wants(host, kind);
        let (wanted, unwanted): (Vec<_>, Vec<_>) = ids.into_iter().partition(wants);
        self.upkeep.watch_services(&wanted);
        for host in unwanted {
            self.notifications.keep_of_service(&host, &[]);
        }
        let is_on_hosts = self.state.settings_page == SettingsPage::Hosts;
        for host in wanted {
            let Some(news) = self.upkeep.service_news(&host) else {
                continue;
            };
            if self.upkeep.service_has_gone_well(&host) {
                self.hosts
                    .forget_told(&host, crate::service_news::ServiceNews::is_about_a_failure);
            }
            let is_seen = self.looks_at_settings && is_on_hosts && self.upkeep.shows_service(&host);
            let current = if is_seen { &[] } else { news.as_slice() };
            self.notifications.keep_of_service(&host, current);
            for news in news {
                if self.hosts.is_first_told(&host, news.key()) && !is_seen {
                    self.notifications
                        .tell_of_service(&host, &news, &self.state);
                }
            }
        }
        self.show_hosts();
    }

    fn keep_notifications(&mut self) {
        for work in self.notifications.follow(&self.hosts, &self.state) {
            self.runner.start(work);
        }
        let state = &mut self.state;
        let now = self.runner.now();
        let works =
            self.notifications
                .keep(&self.hosts, &self.requests, &self.new_devices, state, now);
        for work in works {
            self.runner.start(work);
        }
        state.notifications = self.notifications.told().to_vec();
    }

    fn outbox(&mut self, chat: &ChatKey) -> Option<&mut Outbox> {
        let is_known = self.hosts.has(chat.host());
        is_known.then(|| {
            let outbox = self.outboxes.entry(chat.clone());
            outbox.or_insert_with(|| Outbox::of(chat))
        })
    }

    fn send(&mut self, chat: &ChatKey, put_in: impl FnOnce(&mut Outbox)) {
        if self.hosts.abilities_of(chat).writes()
            && self.hosts.may_act(chat).is_ok()
            && let Some(outbox) = self.outbox(chat)
        {
            put_in(outbox);
            self.go_on(chat);
        }
    }

    fn is_offline(&self, chat: &ChatKey) -> bool {
        self.hosts.may_act(chat).err() == Some(Blocked::Offline)
    }

    fn in_line(&self, chat: &ChatKey) -> Option<InLine> {
        let shown = self.state.chat(chat);
        Some(InLine {
            since: Timestamp::try_from(self.runner.now()).ok()?,
            counterpart: self.counterpart(chat),
            last_said: shown.and_then(|shown| shown.last_said),
            to_group: shown.is_some_and(|shown| shown.posts_to().is_some()),
        })
    }

    fn queue(&mut self, chat: &ChatKey, put_in: impl FnOnce(&mut Outbox, InLine, bool)) {
        let Some(in_line) = self.in_line(chat) else {
            return;
        };
        let outboxes = self.outboxes.iter();
        let of_host = outboxes.filter(|(other, _)| other.host == chat.host);
        let queued: usize = of_host.map(|(_, outbox)| outbox.queued()).sum();
        if let Some(outbox) = self.outbox(chat) {
            put_in(outbox, in_line, queued >= MOST_IN_LINE);
        }
        self.time_line(chat.host());
    }

    fn has_room_in_line(&mut self, host: &HostId) {
        let outboxes = self.outboxes.iter_mut();
        let of_host = outboxes.filter(|(chat, _)| chat.host == *host);
        let outboxes: Vec<_> = of_host.map(|(_, outbox)| outbox).collect();
        let queued: usize = outboxes.iter().map(|outbox| outbox.queued()).sum();
        if queued < MOST_IN_LINE {
            for outbox in outboxes {
                outbox.has_room_in_line();
            }
        }
    }

    fn counterpart(&self, chat: &ChatKey) -> Counterpart {
        if chat.source().is_some() {
            return Counterpart::default();
        }
        if let Some(chat) = self.hosts.chat(chat) {
            return Counterpart::of(chat);
        }
        let agent = self.state.chat(chat).and_then(|chat| chat.agent.as_deref());
        Counterpart {
            session: self.offline.session_of(chat),
            agent: agent.map(AgentKind::of),
        }
    }

    fn now_with(&self, chat: &ChatKey) -> Option<Counterpart> {
        let known = self.hosts.chat(chat).map(Counterpart::of);
        known.or_else(|| chat.source().is_none().then(|| self.counterpart(chat)))
    }

    fn follow_conversations(&mut self, host: &HostId) {
        for (chat, outbox) in &mut self.outboxes {
            if chat.host == *host
                && let Some(now) = self.hosts.chat(chat)
            {
                let now = Counterpart::of(now);
                if chat.source().is_none() {
                    outbox.tray_mut().stop_if_changed(now);
                }
                outbox.sees(now);
            }
        }
    }

    fn line_moves(&mut self, host: &HostId, is_listed: impl Fn(&ChatKey) -> bool) {
        for (chat, outbox) in &mut self.outboxes {
            if chat.host == *host && is_listed(chat) {
                outbox.line_moves(true);
            }
        }
    }

    fn line_moves_again(&mut self, chat: &ChatKey) {
        if chat.source().is_some() {
            self.line_moves_elsewhere(chat.host());
        } else if self.hosts.may_ask(chat.host()).is_ok() {
            self.line_moves(chat.host(), |chat| chat.source().is_none());
        }
    }

    fn line_moves_elsewhere(&mut self, host: &HostId) {
        let others = self.hosts.others(host);
        let is_settled = |others: &OtherChats| others.are_listed() || others.host_is_too_old();
        if self.hosts.is_reached(host) && others.is_some_and(is_settled) {
            self.line_moves(host, |chat| chat.source().is_some());
            let mut outboxes = self.outboxes.iter();
            let waits = outboxes.any(|(chat, outbox)| {
                chat.host == *host
                    && outbox.queued() > 0
                    && self.hosts.said_elsewhere(chat) == Some(Said::NotReadYet)
            });
            if waits {
                self.hosts.read_last_messages(host);
            }
        }
    }

    fn line_stops(&mut self, host: &HostId) {
        let others = self.hosts.others(host);
        let goes_on = self.hosts.is_reached(host) && others.is_some_and(OtherChats::are_listed);
        for (chat, outbox) in &mut self.outboxes {
            if chat.host == *host && !(goes_on && chat.source().is_some()) {
                outbox.line_moves(false);
            }
        }
    }

    fn time_line(&mut self, host: &HostId) {
        let mut outboxes = self.outboxes.iter();
        let waits = outboxes.any(|(chat, outbox)| chat.host == *host && outbox.queued() > 0);
        if waits && self.hosts.is_reached(host) && self.timed_lines.insert(host.clone()) {
            self.runner.start(Work::WaitInLine(host.clone()));
        }
    }

    fn waited_in_line(&mut self, host: &HostId) {
        self.timed_lines.remove(host);
        if self.hosts.is_reached(host)
            && let Ok(now) = Timestamp::try_from(self.runner.now())
        {
            for (chat, outbox) in &mut self.outboxes {
                if chat.host == *host {
                    outbox.end_overdue(now);
                }
            }
            self.send_waiting(host);
        }
        self.time_line(host);
    }

    fn send_waiting(&mut self, host: &HostId) {
        let chats = self.outboxes.keys().filter(|chat| chat.host == *host);
        for chat in chats.cloned().collect::<Vec<_>>() {
            let outbox = self.outboxes.get(&chat);
            if outbox.is_some_and(|outbox| outbox.tray().is_sending()) {
                self.go_on(&chat);
            } else {
                self.send_next(&chat);
            }
        }
    }

    fn keep_unsent(&mut self) {
        let mut unsent = Vec::new();
        for (chat, outbox) in &self.outboxes {
            unsent.extend(outbox.unsent().map(|message| UnsentTo {
                chat: chat.clone(),
                message,
            }));
        }
        unsent.sort_by_key(|unsent| unsent.message.since);
        let keeps = self.state.offline_content.is_on;
        let is_kept = self.unsent.keep(if keeps { &unsent } else { &[] });
        self.state.unsent = UnsentMessages {
            count: unsent.iter().filter(|it| it.message.is_in_line).count(),
            last_until_quit: !(keeps && is_kept),
        };
    }

    fn go_on(&mut self, chat: &ChatKey) {
        let has_to_ask = self.quota_for(chat).is_some();
        self.follow_conversations(chat.host());
        if self.hosts.waits_for_the_list(chat) {
            return;
        }
        if let Some(outbox) = self.outboxes.get_mut(chat) {
            outbox.say_once_uploaded();
            if let Some(upload) = outbox.tray_mut().next() {
                match self.hosts.may_act(chat) {
                    Ok(_) if has_to_ask => {
                        outbox.tray_mut().give_up(UploadTrouble::Disconnected);
                    }
                    Ok(access) => {
                        let errand = Errand::Upload(chat.clone(), upload);
                        let work = self.hosts.run(chat.host(), access.connection, errand);
                        self.runner.start(work);
                    }
                    Err(blocked) => outbox.tray_mut().give_up(blocked.into()),
                }
            }
        }
        self.send_next(chat);
    }

    fn may_attach(&self, chat: &ChatKey) -> bool {
        let abilities = self.hosts.abilities(chat.host());
        self.hosts.abilities_of(chat).has_tab
            && self.hosts.may_act(chat).is_ok()
            && abilities.is_some_and(|abilities| abilities.takes_files)
    }

    fn attach(&mut self, chat: &ChatKey, what: ToAttach) {
        if !self.may_attach(chat) {
            return;
        }
        self.asks_about_quota.retain(|asked| asked.chat != *chat);
        let Some(tray) = self.outbox(chat).map(Outbox::tray_mut) else {
            return;
        };
        if tray.is_sending() {
            return;
        }
        match what {
            ToAttach::Files(paths) => {
                tray.choose(paths);
                self.read_attached(chat);
            }
            ToAttach::Pasted { name, content } => {
                tray.paste(name, content);
            }
        }
    }

    fn read_attached(&mut self, chat: &ChatKey) {
        while let Some(to_read) = self
            .outbox(chat)
            .and_then(|outbox| outbox.tray_mut().next_to_read())
        {
            self.runner.start(Work::ReadFile(chat.clone(), to_read));
        }
    }

    fn quota_for(&self, chat: &ChatKey) -> Option<QuotaToUse> {
        self.hosts.may_act(chat).ok()?;
        let mut hosts = self.state.hosts.iter();
        let host = hosts.find(|host| host.id == *chat.host())?;
        if host.method_in_use().kind != ConnectionKind::Relay {
            return None;
        }
        self.outboxes.get(chat)?.tray().quota_to_use()
    }

    fn keep_asking_about_quota(&mut self) {
        let mut asks = std::mem::take(&mut self.asks_about_quota);
        asks.retain_mut(|asked| {
            let now = self.counterpart(&asked.chat);
            let is_another = asked.to.is_another(now);
            asked.to.follow(now);
            self.state.is_shown_in(&asked.viewer, &asked.chat)
                && self.quota_for(&asked.chat).as_ref() == Some(&asked.quota)
                && !is_another
                && self.files_to_send(&Action::Send(asked.chat.clone())) == asked.files
        });
        for viewer in self.state.viewers() {
            let asked = asks.iter().find(|asked| asked.viewer == viewer);
            if let Some(view) = self.state.view_mut(&viewer) {
                view.quota_to_use = asked.map(|asked| asked.quota.clone());
            }
        }
        self.asks_about_quota = asks;
    }

    fn send_from(&mut self, viewer: &Viewer, chat: ChatKey) {
        if self.is_offline(&chat) {
            return self.queue(&chat, Outbox::queue);
        }
        let outbox = self.outboxes.get(&chat);
        if outbox.is_some_and(|outbox| !outbox.tray().can_send()) {
            return;
        }
        if let Some(quota) = self.quota_for(&chat) {
            self.asks_about_quota
                .retain(|asked| asked.viewer != *viewer);
            let send = Action::Send(chat.clone());
            self.asks_about_quota.push(AskedAboutQuota {
                viewer: viewer.clone(),
                texts: self.texts_to_send(&send),
                files: self.files_to_send(&send),
                to: self.counterpart(&chat),
                chat,
                quota,
            });
            return;
        }
        self.agent_settings.said_something(&chat);
        let to = self.now_with(&chat).unwrap_or_default();
        self.send(&chat, |outbox| outbox.send(to));
    }

    fn use_quota(&mut self, viewer: &Viewer, chat: ChatKey, may_use: bool) {
        let is_it = |asked: &AskedAboutQuota| asked.viewer == *viewer && asked.chat == chat;
        let asked = self.asks_about_quota.iter().position(is_it);
        let asked = asked.map(|place| self.asks_about_quota.remove(place));
        if !may_use || self.quota_for(&chat).is_none() {
            return;
        }
        let send = Action::Send(chat.clone());
        let was_checked = asked
            .as_ref()
            .is_some_and(|asked| asked.texts == self.texts_to_send(&send));
        if !was_checked && let Some(held) = self.hold_back(viewer, &send) {
            return self.hold(held);
        }
        if asked.is_some()
            && let Some(outbox) = self.outbox(&chat)
        {
            outbox.tray_mut().use_quota();
        }
        self.send_from(viewer, chat);
    }

    fn send_next(&mut self, chat: &ChatKey) {
        let Some(outbox) = self.outboxes.get_mut(chat) else {
            return;
        };
        let line = match self.hosts.line(chat.host()) {
            Line::Up(connection) => Ok(connection),
            Line::Down(why) => Err(why),
            Line::Unsettled => return,
        };
        let known = self.hosts.chat(chat);
        let other = self.hosts.other(chat);
        let now_with = known.map(Counterpart::of).unwrap_or_default();
        let counterpart = match other {
            Some(_) => Counterpart::default(),
            None => now_with,
        };
        let may_act = self.hosts.may_act(chat).map(drop);
        if self.hosts.waits_for_the_list(chat) {
            return;
        }
        let shown = self.state.chat(chat);
        let agent = shown.and_then(|chat| chat.agent.as_deref());
        let changes = |text: &str| agent.is_some_and(|agent| changes_conversation(agent, text));
        let asks = shown.is_some_and(|chat| chat.status == ChatStatus::NeedsYou)
            || other.is_some_and(|other| other.known.status == relay::ChatStatus::NeedsYou);
        let now = Timestamp::try_from(self.runner.now()).unwrap_or_default();
        let to_group = other.is_some_and(|other| {
            let abilities = other.abilities;
            abilities.posts_to_group && !abilities.sends
        });
        let others = self.hosts.others(chat.host());
        let is_too_old = chat.source().is_some() && others.is_some_and(OtherChats::host_is_too_old);
        let said = self.hosts.said_elsewhere(chat);
        let conversation = other.and_then(|other| other.known.conversation.as_ref());
        let goes_on = outbox.goes_on_in(conversation);
        outbox.sees(now_with);
        let began = line.as_ref().ok().and_then(|it| outbox.began_on(it));
        let its_turn = |in_line: InLine| {
            let turn = in_line.turn(now, counterpart, to_group);
            match &began {
                Some(began) => began.turn(in_line, counterpart, turn),
                None => turn,
            }
        };
        let turn = |in_line: InLine| match (may_act, its_turn(in_line)) {
            (Err(Blocked::Offline), _) => Turn::Waits,
            _ if is_too_old => Turn::Ends(NotSent::HostTooOld),
            (_, Turn::Ends(NotSent::WaitedTooLong)) => Turn::Ends(NotSent::WaitedTooLong),
            (Err(Blocked::Source(SourceTrouble::Unknown)), _) => Turn::Waits,
            (_, Turn::Ends(why)) => Turn::Ends(why),
            (Err(blocked), _) => Turn::Ends(blocked.into()),
            (Ok(()), _) if asks => Turn::Ends(NotSent::AgentAsks),
            (Ok(()), Turn::Goes) => match said.filter(|_| !goes_on) {
                None => Turn::Goes,
                Some(Said::NotReadYet) => Turn::Waits,
                Some(Said::Last(last)) if in_line.last_said == Some(last) => Turn::Goes,
                Some(_) => Turn::Ends(NotSent::MayHaveChanged),
            },
            (Ok(()), Turn::Waits) => Turn::Waits,
        };
        let compose = |text: &str, files: &[relay::Attachment]| {
            let message = match other {
                Some(other) if other.abilities.sends => {
                    relay::OutgoingMessage::to_other(&other.known, text)
                }
                Some(other) => relay::OutgoingMessage::to_group_of(&other.known, text),
                None => {
                    let known = known.ok_or(Cause::Refused(Refusal::ChatChanged))?;
                    relay::OutgoingMessage::to(known, text)
                }
            };
            let message = message.and_then(|message| match files {
                [] => Ok(message),
                files => message.with(files),
            });
            message.map_err(Cause::from)
        };
        let pairing = self.hosts.pairing(chat.host());
        let is_same_pairing = |sent_by: Option<&PairingMark>| line.is_err() || sent_by == pairing;
        let next = outbox.start_next(now_with, is_same_pairing, turn, changes, compose);
        let Some((id, message)) = next else {
            return;
        };
        outbox.went_in(conversation);
        let connection = match line {
            Ok(connection) => connection,
            Err(why) => return outbox.not_sent(id, why.into()),
        };
        outbox.is_sent_by(&connection, counterpart, pairing, now);
        self.keep_unsent();
        let errand = Errand::Send(chat.clone(), id, message);
        self.runner
            .start(self.hosts.run(chat.host(), connection, errand));
    }

    fn stop(&mut self, chat: &ChatKey) {
        let shown = self.state.chat(chat);
        let is_working = shown.is_some_and(|chat| chat.status == ChatStatus::Working);
        let background = shown.and_then(|chat| chat.background);
        let abilities = self.hosts.abilities_of(chat);
        let Ok(access) = self.hosts.may_act(chat) else {
            return;
        };
        let (connection, known) = (access.connection, access.chat.clone());
        let other = access.other.map(|other| Box::new(other.known.clone()));
        let Some(outbox) = self.outbox(chat) else {
            return;
        };
        if !is_working || !abilities.stops || !outbox.may_stop() {
            return;
        }
        outbox.stops(known.clone(), background);
        let errand = match other {
            Some(other) => Errand::StopElsewhere(chat.clone(), other),
            None => Errand::Stop(chat.clone(), known),
        };
        self.runner
            .start(self.hosts.run(chat.host(), connection, errand));
    }

    fn force_quit(&mut self, chat: &ChatKey) {
        if chat.source().is_some() || self.hosts.cannot_force(chat.host()).is_some() {
            return;
        }
        let Ok(access) = self.hosts.may_act(chat) else {
            return;
        };
        let connection = access.connection;
        let outbox = self.outboxes.get_mut(chat);
        if let Some(known) = outbox.and_then(|outbox| outbox.force_quit(access.chat)) {
            let errand = Errand::ForceQuit(chat.clone(), known);
            self.runner
                .start(self.hosts.run(chat.host(), connection, errand));
        }
    }

    fn on_note(&mut self, chat: &ChatKey, note: NoteNumber, act: NoteAct) {
        let Some(rights) = self.hosts.note_rights(chat.host()) else {
            return;
        };
        if act == NoteAct::Discuss {
            let text = self.notes.text(chat, note).filter(|_| rights.can_act);
            let text = text.map(|text| {
                let about = Text::AboutThisNote.in_language(self.state.language);
                about.replace("{note}", text)
            });
            if let Some(text) = text
                && let Some(outbox) = self.outbox(chat)
                && !outbox.tray().is_sending()
            {
                outbox.add_to_draft(&text);
            }
            return;
        }
        let Ok(connection) = self.hosts.may_change(chat.host()) else {
            return;
        };
        if let Some(handle) = self.notes.handle(chat, note, act, rights) {
            let errand = Errand::HandleNote(handle);
            self.runner
                .start(self.hosts.run(chat.host(), connection, errand));
        }
    }

    fn undo_notes(&mut self, host: &HostId) {
        let Ok(connection) = self.hosts.may_change(host) else {
            return;
        };
        if self.hosts.undo_notes(host) {
            let errand = Errand::UndoNotes(host.clone());
            self.runner.start(self.hosts.run(host, connection, errand));
        }
    }

    fn keep_notes(&mut self) {
        let viewers = self.state.viewers();
        let mut wanted: Vec<notes::Wanted> = Vec::new();
        for viewer in &viewers {
            let Some(chat) = self.reading(viewer) else {
                continue;
            };
            let rights = self.hosts.note_rights(chat.host());
            let is_elsewhere = chat.source().is_some();
            let known = self.hosts.chat(chat);
            let known = known.filter(|_| rights.is_some() && !is_elsewhere);
            let Some(known) = known else {
                continue;
            };
            let view = self.state.view(viewer);
            let can_read = view.is_some_and(|view| !view.in_terminal)
                && self.hosts.may_ask(chat.host()).is_ok();
            match wanted.iter_mut().find(|kept| kept.chat == *chat) {
                Some(kept) => kept.can_read |= can_read,
                None => wanted.push(notes::Wanted {
                    chat: chat.clone(),
                    known: known.clone(),
                    can_read,
                }),
            }
        }
        for read in self.notes.follow(&wanted) {
            let host = read.host().clone();
            if let Ok(connection) = self.hosts.may_ask(&host) {
                let errand = Errand::ReadNote(read);
                self.runner.start(self.hosts.run(&host, connection, errand));
            }
        }
        if self.notes.starts_to_wait() {
            self.runner.start(Work::WaitForNotes);
        }
        for viewer in &viewers {
            let note = self.reading(viewer).and_then(|chat| {
                self.hosts.chat(chat)?;
                self.notes.shown(chat, self.hosts.note_rights(chat.host())?)
            });
            if let Some(view) = self.state.view_mut(viewer) {
                view.note = note;
            }
        }
    }

    fn keep_files(&mut self) {
        let hosts = &self.hosts;
        let may_read = |host: &HostId| hosts.reached(host).is_some();
        for read in self
            .files
            .follow(may_read, |host| hosts.is_over_relay(host))
        {
            let host = read.host().clone();
            if let Some(connection) = self.hosts.reached(&host) {
                let errand = Errand::ReadFile(read);
                self.runner.start(self.hosts.run(&host, connection, errand));
            }
        }
        self.state.files = self.files.shown();
    }

    pub fn take_ready_files(&mut self) -> Vec<ReadyFile> {
        self.files.take_ready()
    }

    fn stop_agents(&mut self, chat: &ChatKey, which: Option<WorkToStop>) {
        if !self.hosts.abilities_of(chat).has_tab {
            return;
        }
        let access = match self.hosts.may_act(chat) {
            Ok(access) => access,
            Err(blocked) => return self.background.cannot_stop(chat, which, blocked),
        };
        let connection = access.connection;
        if let Some(stop) = self.background.stop(chat, access.chat, which) {
            let errand = Errand::StopAgents(stop);
            self.runner
                .start(self.hosts.run(chat.host(), connection, errand));
        }
    }

    fn keep_background(&mut self) {
        let viewers = self.state.viewers();
        let now = self.now();
        let mut wanted: Vec<background::Wanted> = Vec::new();
        let mut chats: Vec<ChatKey> = Vec::new();
        for viewer in &viewers {
            let Some(chat) = self.reading(viewer).cloned() else {
                continue;
            };
            let Some(known) = self.hosts.chat(&chat).cloned() else {
                continue;
            };
            let status = self.state.chat_in(viewer).map(|chat| chat.status);
            let status = status.unwrap_or(ChatStatus::Unknown);
            let Some(view) = self.state.view_mut(viewer) else {
                continue;
            };
            let messages = view.conversation.messages();
            view.working_since = self.work_clock.follow(&chat, status, messages, now);
            if chats.contains(&chat) {
                continue;
            }
            chats.push(chat.clone());
            if chat.source().is_some() {
                continue;
            }
            let abilities = self.hosts.abilities(chat.host());
            wanted.push(background::Wanted {
                status,
                handed_off: handed_off(messages),
                reach: abilities.map(|abilities| match abilities {
                    abilities if abilities.stops_one => Reach::One,
                    abilities if abilities.stops => Reach::All,
                    _ => Reach::Nothing,
                }),
                can_read: self.hosts.may_ask(chat.host()).is_ok(),
                chat,
                known,
            });
        }
        self.work_clock.keep(&chats);
        for read in self.background.follow(wanted) {
            let host = read.host().clone();
            if let Ok(connection) = self.hosts.may_ask(&host) {
                let errand = Errand::ReadAgents(read);
                self.runner.start(self.hosts.run(&host, connection, errand));
            }
        }
        for chat in &chats {
            let abilities = self.hosts.abilities(chat.host());
            if abilities.is_some_and(|abilities| !abilities.stops_workflow) {
                self.background.forget_workflows(chat);
                continue;
            }
            let connection = abilities.and_then(|_| self.hosts.may_ask(chat.host()).ok());
            for (follow, held) in self.background.follow_workflows(chat, connection.as_ref()) {
                self.runner.start(Work::FollowWorkflow(follow, held));
            }
        }
        if self.background.has_more_to_read() && self.notes.also_waits() {
            self.runner.start(Work::WaitForNotes);
        }
        for viewer in &viewers {
            let shown = self.reading(viewer).map(|chat| {
                let blocked = self.hosts.may_act(chat).err();
                self.background.shown(chat, blocked)
            });
            if let Some(view) = self.state.view_mut(viewer) {
                view.background = shown.unwrap_or_default();
            }
        }
    }

    fn keep_changes(&mut self) {
        let is_shown = self.state.panel_is_open() || self.state.open_diff.is_some();
        let chat = self.state.chat_behind();
        let chat = chat.filter(|chat| chat.abilities.has_tab);
        let following = chat.map(|chat| {
            let host = chat.key.host();
            let abilities = self.hosts.abilities(host);
            Following {
                chat: &chat.key,
                known: self.hosts.chat(&chat.key),
                status: chat.status,
                is_shown,
                is_able: abilities.is_none_or(|abilities| abilities.changes),
                is_connected: self.hosts.may_ask(host).is_ok(),
            }
        });
        for read in self.changes.follow(following) {
            let host = read.host().clone();
            if let Ok(connection) = self.hosts.may_ask(&host) {
                let errand = Errand::ReadChanges(read);
                self.runner.start(self.hosts.run(&host, connection, errand));
            }
        }
        self.state.changes = self.changes.shown();
        self.state.open_diff = self.changes.opened();
    }

    fn on_review(&mut self, act: ReviewAct) {
        let Some(chat) = self.state.chat_behind().map(|chat| chat.key.clone()) else {
            return;
        };
        let may_write = !self.hosts.is_read_only(chat.host());
        let review = self.reviews.of(&chat);
        match act {
            ReviewAct::StartAt(row) if may_write => {
                if let Some(open) = self.changes.opened() {
                    review.start_at(&open, row);
                }
            }
            ReviewAct::Edit(id) if may_write => review.edit(id),
            ReviewAct::Write(text) if may_write => review.write(text.into_text()),
            ReviewAct::StartAt(_) | ReviewAct::Edit(_) | ReviewAct::Write(_) => {}
            ReviewAct::Save => review.save(),
            ReviewAct::Cancel => review.cancel(),
            ReviewAct::Delete(id) => review.delete(id),
            ReviewAct::List => review.list(),
            ReviewAct::Close => review.close(),
            ReviewAct::Send => self.check_review(&chat, false),
            ReviewAct::SendAsIs => self.check_review(&chat, true),
        }
    }

    fn review_blocked(&self, chat: &ChatKey) -> Option<ReviewBlocked> {
        let blocked = self.hosts.may_act(chat).err();
        let conversation = self.hosts.conversation(chat);
        match self.reviews.known(chat) {
            Some(review) => review.blocked(blocked, conversation),
            None => blocked.map(ReviewBlocked::Chat),
        }
    }

    fn check_review(&mut self, chat: &ChatKey, as_is: bool) {
        if self.review_blocked(chat).is_some() {
            return;
        }
        let Ok(access) = self.hosts.may_act(chat) else {
            return;
        };
        if let Some(check) = self.reviews.of(chat).check(chat, access.chat, as_is) {
            let errand = Errand::CheckReview(check);
            self.runner
                .start(self.hosts.run(chat.host(), access.connection, errand));
        }
    }

    fn send_review(&mut self, chat: &ChatKey) {
        if self.review_blocked(chat).is_some() {
            return;
        }
        let review = self.reviews.of(chat);
        let Some(message) = review.message(self.state.language) else {
            return;
        };
        let earlier = review.earlier();
        let to = self.now_with(chat).unwrap_or_default();
        let Some(outbox) = self.outbox(chat) else {
            return;
        };
        if let Some(earlier) = earlier {
            outbox.dismiss(earlier);
        }
        let outgoing = outbox.put_in_for(to, message.into());
        self.reviews.of(chat).is_sent_as(outgoing);
        self.send_next(chat);
    }

    fn taken_back(&mut self, chat: &ChatKey, id: OutgoingId) {
        let outbox = self.outboxes.get(chat);
        if outbox.is_some_and(|outbox| outbox.status(id).is_none()) {
            self.reviews.taken_back(chat, id);
        }
    }

    fn keep_review(&mut self) {
        for (chat, review) in self.reviews.each() {
            let conversation = self.hosts.conversation(chat);
            let is_connected = self.hosts.may_ask(chat.host()).is_ok();
            let outbox = self.outboxes.get(chat);
            review.follow(conversation, is_connected, |id| outbox?.status(id));
        }
        let Some(chat) = self.state.chat_behind().map(|chat| chat.key.clone()) else {
            self.state.review = Review::default();
            return;
        };
        let files = self.state.changes.files.iter();
        let paths = files.map(|file| file.path.clone());
        self.reviews.files_are(&chat, paths);
        let blocked = self.review_blocked(&chat);
        let open = self.state.open_diff.as_ref();
        self.state.review = match self.reviews.known(&chat) {
            Some(review) => review.shown(blocked, open),
            None => Review {
                blocked,
                ..Review::default()
            },
        };
    }

    fn wait_to_stop(&self, chat: &ChatKey, wait: Option<u64>) {
        self.runner
            .start(wait.map(|wait| Work::WaitToStop(chat.clone(), wait)));
    }

    fn follow_force_quit(&mut self) {
        for (chat, outbox) in &mut self.outboxes {
            let now = if !self.hosts.is_connected(chat.host()) {
                Now::Unknown
            } else if self.hosts.is_closed(chat) {
                Now::Gone
            } else {
                self.hosts.chat(chat).map_or(Now::Unknown, Now::Here)
            };
            outbox.follow(&now);
        }
    }

    fn show_composer(&mut self, viewer: &Viewer) {
        let selected = self
            .state
            .view(viewer)
            .and_then(|view| view.selected.as_ref());
        let composer = selected.map(|chat| {
            let blocked = self.hosts.may_act(chat).err();
            let cannot_force = self.hosts.cannot_force(chat.host());
            let tab_is_open = self.hosts.tab(chat).is_some();
            let none = Outbox::default();
            let outbox = self.outboxes.get(chat).unwrap_or(&none);
            let mut composer = outbox.composer(blocked, cannot_force, tab_is_open);
            let abilities = self.hosts.abilities(chat.host());
            let can = self.hosts.abilities_of(chat);
            let has_tab = can.has_tab;
            composer.attaching.is_not_offered = !has_tab;
            composer.attaching.needs_newer_host = has_tab
                && blocked.is_none()
                && abilities.is_some_and(|abilities| !abilities.takes_files);
            if composer.attaching.trouble == Some(UploadTrouble::Disconnected)
                && self.quota_for(chat).is_some()
            {
                composer.attaching.trouble = Some(UploadTrouble::UsesQuota);
            }
            let agent = self.state.chat(chat).and_then(|chat| chat.agent.as_deref());
            if can.sends {
                self.slash
                    .show(chat, agent, self.state.language, &mut composer);
            }
            if *viewer != self.state.viewer_in_front() {
                composer.slash_menu = None;
                composer.caret = None;
            }
            composer.runs_on_host &= composer.quote.is_none();
            let reads_codex = abilities.is_some_and(|abilities| abilities.reads_codex_shell);
            composer.result_in_terminal = composer.runs_on_host
                && !agent.is_some_and(|agent| tells_what_a_shell_printed(agent, reads_codex));
            let suggestion = self.suggestion_beside(viewer, chat, &composer);
            composer.suggestion = suggestion.filter(|_| can.sends);
            composer
        });
        if let Some(view) = self.state.view_mut(viewer) {
            view.composer = composer.unwrap_or_default();
        }
    }

    fn hold(&mut self, held: Held) {
        self.held.retain(|other| other.viewer != held.viewer);
        self.held.push(held);
    }

    fn suggestion_beside(
        &self,
        viewer: &Viewer,
        chat: &ChatKey,
        composer: &Composer,
    ) -> Option<Arc<str>> {
        let is_sending = |sent: &Outgoing| {
            use OutgoingStatus::{Queued, Sending};
            matches!(sent.status, Queued | Sending)
        };
        let has_room = composer.draft.is_empty()
            && composer.quote.is_none()
            && composer.blocked.is_none()
            && !composer.attaching.is_uploading
            && !composer.outgoing.iter().any(is_sending);
        let status = self.state.chat(chat).map(|chat| chat.status);
        let awaits_you = matches!(status, Some(ChatStatus::Done | ChatStatus::Idle));
        let view = self.state.view(viewer)?;
        let suggestion = view.conversation.suggestion.clone();
        suggestion.filter(|_| has_room && awaits_you && view.request.is_none())
    }

    fn take_suggestion(&mut self, chat: &ChatKey) {
        let viewer = self.state.viewer_in_front();
        let view = self.state.view(&viewer);
        let view = view.filter(|view| view.selected.as_ref() == Some(chat));
        if let Some(text) = view.and_then(|view| view.composer.suggestion.clone()) {
            let end = Caret::At(text.len());
            self.write(chat, Typed::new(&*text), end);
        }
    }

    fn hold_back(&self, viewer: &Viewer, action: &Action) -> Option<Held> {
        let texts = self.texts_to_send(action);
        let findings: Vec<_> = texts.iter().flat_map(secrets_in).collect();
        (!findings.is_empty()).then(|| Held {
            viewer: viewer.clone(),
            action: action.clone(),
            files: self.files_to_send(action),
            to: match action {
                Action::Send(chat) => self.now_with(chat),
                _ => None,
            },
            texts,
            findings,
        })
    }

    fn files_to_send(&self, action: &Action) -> Vec<AttachmentId> {
        let Action::Send(chat) = action else {
            return Vec::new();
        };
        let outbox = self.outboxes.get(chat);
        outbox.map_or_else(Vec::new, |outbox| outbox.tray().ids())
    }

    fn texts_to_send(&self, action: &Action) -> Vec<ToCheck> {
        match action {
            Action::Send(chat) if self.hosts.may_act(chat).is_ok() || self.is_offline(chat) => {
                let outbox = self.outboxes.get(chat).into_iter();
                let outbox = outbox.filter(|outbox| outbox.tray().can_send());
                let texts = outbox.flat_map(|outbox| {
                    let quoted = outbox.quoted().map(|quote| ToCheck {
                        text: quote.text().to_owned(),
                        is_quoted: true,
                    });
                    [Some(outbox.draft().to_string().into()), quoted]
                });
                texts.flatten().collect()
            }
            Action::OnReview(ReviewAct::Send | ReviewAct::SendAsIs) => {
                let chat = self.state.chat_behind().map(|chat| &chat.key);
                let chat = chat.filter(|chat| self.review_blocked(chat).is_none());
                let review = chat.and_then(|chat| self.reviews.known(chat));
                let message = review.and_then(|review| review.message(self.state.language));
                message.into_iter().map(ToCheck::from).collect()
            }
            Action::OnRequest(key, act) => {
                let texts = self.requests.texts_to_send(*key, act).into_iter();
                texts.map(ToCheck::from).collect()
            }
            Action::OnNewChat(NewChatAct::Start) => {
                let new_chat = self.state.new_chat.iter();
                let sends = new_chat.filter(|it| it.can_start() && !it.is_only_a_terminal());
                sends.map(|it| it.message.to_string().into()).collect()
            }
            Action::OnNewItem(NewItemAct::Start) => {
                let new = self.state.new_in_source.iter();
                let sends = new.filter(|new| new.can_start());
                sends.map(|new| new.message.to_string().into()).collect()
            }
            _ => Vec::new(),
        }
    }

    fn is_for_another_conversation(&mut self, held: &mut Held) -> bool {
        let (Action::Send(chat), Some(to)) = (&held.action, &mut held.to) else {
            return false;
        };
        let Some(now) = self.now_with(chat) else {
            return false;
        };
        let is_another = to.is_another(now);
        to.follow(now);
        if is_another && let Some(outbox) = self.outboxes.get_mut(chat) {
            outbox.refuse(match chat.source() {
                Some(_) => NotSent::MayHaveChanged,
                None => NotSent::ChatChanged,
            });
        }
        is_another
    }

    fn keep_held(&mut self) {
        let mut kept = std::mem::take(&mut self.held);
        kept.retain_mut(|held| {
            if self.is_for_another_conversation(held) {
                return false;
            }
            let is_open = match &held.action {
                Action::Send(chat) => self.state.is_shown_in(&held.viewer, chat),
                _ => self.state.view(&held.viewer).is_some(),
            };
            is_open
                && self.texts_to_send(&held.action) == held.texts
                && self.files_to_send(&held.action) == held.files
        });
        self.held = kept;
        for viewer in self.state.viewers() {
            let held = self.held.iter().find(|held| held.viewer == viewer);
            let findings = held.map(|held| held.findings.clone().into());
            if let Some(view) = self.state.view_mut(&viewer) {
                view.findings = findings;
            }
        }
    }

    fn write(&mut self, chat: &ChatKey, text: Typed, caret: Caret) {
        let now = self.runner.now();
        let outbox = self.outbox(chat);
        if let Some(outbox) = outbox.filter(|outbox| !outbox.tray().is_sending()) {
            outbox.write(text.into_text());
            let draft = outbox.draft().clone();
            self.slash.write(chat, &draft, caret, now);
        }
    }

    fn act_on_slash_menu(&mut self, chat: &ChatKey, act: SlashAct) {
        let viewer = self.state.viewer_in_front();
        let view = self.state.view(&viewer);
        let view = view.filter(|view| view.selected.as_ref() == Some(chat));
        let Some(composer) = view.map(|view| &view.composer) else {
            return;
        };
        let Some(menu) = &composer.slash_menu else {
            return;
        };
        let filled = self.slash.act(chat, act, &composer.draft, menu);
        if let Some(filled) = filled
            && let Some(outbox) = self.outbox(chat)
        {
            outbox.write(filled);
        }
    }

    fn read_commands(&mut self, viewer: &Viewer) {
        let view = self.state.view(viewer);
        let view = view.filter(|view| !view.in_terminal);
        let Some(chat) = view.and_then(|view| view.selected.clone()) else {
            return;
        };
        if !self.hosts.abilities_of(&chat).sends || self.hosts.may_act(&chat).is_err() {
            return;
        }
        let Ok(access) = self.hosts.may_look(&chat) else {
            return;
        };
        let connection = access.connection;
        let other = access.other.map(|other| &other.known);
        if let Some(read) = self.slash.wants_a_read(&chat, access.chat, other) {
            let errand = Errand::ReadCommands(Box::new(read));
            self.runner
                .start(self.hosts.run(chat.host(), connection, errand));
        }
        let wait = self.slash.wait(&chat);
        self.runner
            .start(wait.map(|(ticket, time)| Work::WaitForCommands(ticket, time)));
    }

    fn count_host_commands(&mut self) {
        let now = Timestamp::try_from(self.runner.now()).ok();
        let mut counts = false;
        for viewer in self.state.viewers() {
            let Some(view) = self.state.view(&viewer) else {
                continue;
            };
            let chat = self.state.chat_in(&viewer);
            let is_working = chat.is_some_and(|chat| chat.status == ChatStatus::Working);
            let started = view.conversation.runs_on_host_since();
            let runs_for = started.filter(|_| is_working).map(|started| {
                let time = started.zip(now);
                let time = time.map(|(started, now)| now.duration_since(started));
                let time = time.and_then(|time| Duration::try_from(time).ok());
                time.unwrap_or_default()
            });
            counts |= runs_for.is_some();
            if let Some(view) = self.state.view_mut(&viewer) {
                view.host_command_runs_for = runs_for;
            }
        }
        if counts && !replace(&mut self.counts_a_second, true) {
            self.runner.start(Work::WaitASecond);
        }
    }

    fn next_chat(&self, step: Step, around: bool) -> Option<ChatKey> {
        let shown = self.state.shown_keys();
        let last = shown.len().checked_sub(1)?;
        let now = shown.iter().position(|chat| self.state.is_selected(chat));
        let next = match (step, now) {
            (Step::Next, None) => 0,
            (Step::Previous, None) => last,
            (Step::Next, Some(now)) if now < last => now + 1,
            (Step::Previous, Some(now)) if now > 0 => now - 1,
            (Step::Next, Some(_)) if around => 0,
            (Step::Previous, Some(_)) if around => last,
            (_, Some(now)) => now,
        };
        shown.into_iter().nth(next)
    }

    fn show_chats(&mut self) {
        let viewers = self.state.viewers();
        let shown = viewers.iter().map(|viewer| {
            let view = self.state.view(viewer)?;
            self.state.chat_of(view).cloned()
        });
        let shown: Vec<_> = shown.collect();
        self.state.chats = merged(
            &self.hosts,
            &self.requests,
            &self.offline,
            self.state.chat_sort,
            self.state.language,
        );
        self.show_beside();
        for chat in self.state.chats.iter().chain(&self.state.beside) {
            if let Some(outbox) = self.outboxes.get_mut(&chat.key)
                && self.hosts.is_connected(chat.key.host())
            {
                let host_says = self.hosts.chat(&chat.key).map(|chat| chat.status);
                outbox.works(
                    chat.status == ChatStatus::Working
                        && host_says == Some(relay::ChatStatus::Working),
                );
            }
        }
        self.follow_force_quit();
        for (viewer, shown) in viewers.iter().zip(shown) {
            self.keep_closed(viewer, shown);
            self.read_selected(viewer);
        }
    }

    fn show_beside(&mut self) {
        let viewers = self.state.viewers();
        for viewer in &viewers {
            let view = self.state.view(viewer);
            let selected = view.and_then(|view| view.selected.as_ref());
            let selected = selected.filter(|chat| chat.is_beside());
            let listed_as = selected.and_then(|chat| {
                let tab = chat.whole_tab();
                let (shown, listed) = (self.hosts.chat(chat)?, self.hosts.chat(&tab)?);
                (shown.id.pane() == listed.id.pane()).then_some(tab)
            });
            if let Some(view) = self.state.view_mut(viewer) {
                view.listed_as = listed_as;
            }
        }
        let views = viewers.iter().filter_map(|viewer| self.state.view(viewer));
        let selected = views.filter_map(|view| view.selected.as_ref());
        let mut shown: Vec<_> = selected.filter(|chat| chat.is_beside()).collect();
        for chat in self.outboxes.keys().filter(|chat| chat.is_beside()) {
            if !shown.contains(&chat) {
                shown.push(chat);
            }
        }
        let shown = shown.into_iter();
        let shown =
            shown.filter_map(|chat| beside(&self.hosts, &self.requests, &self.offline, chat));
        self.state.beside = shown.collect();
    }

    fn keep_closed(&mut self, viewer: &Viewer, shown: Option<Chat>) {
        let selected = self
            .state
            .view(viewer)
            .and_then(|view| view.selected.as_ref());
        let is_closed =
            |chat: &Chat| selected == Some(&chat.key) && self.state.chat(&chat.key).is_none();
        let closed = shown.filter(is_closed).map(|mut chat| {
            chat.status = ChatStatus::Unknown;
            chat
        });
        if let Some(view) = self.state.view_mut(viewer) {
            view.in_terminal &= closed.is_none();
            view.closed = closed;
        }
    }
}

type StatusHere = (Viewer, ChatKey, relay::ChatStatus);

impl Drop for Desktop {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.log.end();
        }
        self.keeper.finish();
        self.files.clear();
        self.finish_keeping_offline();
    }
}

fn unshared_folder() -> PathBuf {
    std::env::temp_dir().join(format!("purrdr-{}", Uuid::new_v4()))
}

fn sidebar_width(width: f32) -> f32 {
    width.clamp(*SIDEBAR_WIDTHS.start(), *SIDEBAR_WIDTHS.end())
}

fn known_methods(host: &Host) -> impl Iterator<Item = KnownMethod> {
    let methods = host.connections.all().iter();
    methods.map(|method| KnownMethod {
        key: SignInKey::of(&host.id, method),
        method: method.clone(),
        service: host.service.clone(),
    })
}

fn toggle(chats: &mut Vec<ChatKey>, chat: ChatKey, may_add: bool) {
    match chats.iter().position(|kept| *kept == chat) {
        Some(index) => drop(chats.remove(index)),
        None if may_add => chats.push(chat),
        None => {}
    }
}
