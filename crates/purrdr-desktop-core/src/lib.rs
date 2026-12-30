mod absences;
mod adding;
mod agents_upkeep;
mod allowance;
mod away;
mod background;
mod backup;
mod cause;
mod changes;
mod chat_panel;
mod chat_usage;
mod chat_view;
mod chats;
mod clean;
mod connection_reach;
mod connection_test;
mod connections;
mod conversation;
mod desktop;
mod devices_upkeep;
mod editing;
mod folder_picker;
mod force_quit;
mod github;
mod herdr_update;
mod herdr_upkeep;
mod highlight;
mod host_book;
mod host_icon;
mod host_setup;
mod hosts;
mod language;
mod launch_choices;
mod login_item;
mod markdown;
mod message;
mod message_start;
mod mode_check;
mod new_chat;
mod new_devices;
mod new_version;
mod notes;
mod notifications;
mod only_one;
mod opened_links;
mod outbox;
mod pages;
mod pairing_link;
mod palette;
mod pane_layout;
mod past_sessions;
mod plan_usage;
mod recheck;
mod reminders;
mod request_card;
mod requests;
mod review;
mod runner;
mod secrets;
mod service_news;
mod service_upkeep;
mod services;
mod settings;
mod settings_file;
mod ssh;
mod tab_changes;
mod tailscale;
mod terminal;
mod terminal_colors;
mod terminal_glyphs;
mod terminal_keys;
mod terminal_preedit;
mod terminal_screen;
mod terminal_session;
mod text;
mod this_computer;
mod typed;
mod unread;
mod upkeep;
mod usage_news;
mod watch;
mod window;
mod worktrees;

pub use purrdr_relay_client::{
    ActivationItem, ActivationItemKind, ActivationItemState, ActivationProblem, AgentKind,
    DeviceTransport, HerdrByCommand, HerdrSetupFailure, HerdrSetupPhase, HerdrUpdateFailure,
    HerdrUpdateProgress, HerdrVersions, HostChange, HostServiceStatus, LastConnected, LastUpdate,
    LaunchEffort, LaunchModel, ModelGroup, NewestHerdr, PairedDevice, PaneId, PermissionMode,
    TaskId, TerminalSize, Todo, TodoStatus, UpdateChannel, UsagePeriod, Workflow, WorkflowAgent,
    WorkflowAgentState, WorkflowPhase, WorkspaceId,
};

pub use agents_upkeep::{AgentNote, AgentOnHost, AgentsUpkeep};
pub use away::Away;
pub use background::{AgentRun, AgentStop, AgentStopTold, BackgroundAgent, BackgroundWork};
pub use backup::{MethodTrouble, Pause};
pub use changes::{
    ChangeKind, ChangedFile, Changes, ChangesTrouble, Diff, DiffRow, LineCount, LineKind, OpenDiff,
    ShownLine,
};
pub use chat_panel::{PANEL_WIDTHS, PanelPlace, PanelSection};
pub use chat_usage::{ChatContext, ChatPlan, ChatUsage, ContextShare, told_tokens};
pub use chat_view::{ChatView, ChatWindow, ViewAct, Viewer, WindowEnd};
pub use chats::{Chat, ChatKey, ChatSort, ChatStatus, Step, told_moment, told_time};
pub use clean::{cut_to, one_line, opens_outside};
pub use connection_test::{ConnectionTest, Finding, LinkPart, NextStep, PartStatus};
pub use connections::{ConnectionId, ConnectionKind, ConnectionMethod, Connections, Removal};
pub use conversation::{Conversation, ConversationPhase, Place};
pub use desktop::{Action, Content, Desktop, SIDEBAR_WIDTHS, State, TabTerminal};
pub use devices_upkeep::{ClearedDevices, DevicesUpkeep, is_connected};
pub use editing::{
    ConnectionDraft, ConnectionFields, EditingConnection, EditingStep, WhyNotChanged,
};
pub use folder_picker::{FolderChoice, FolderName, FolderPicker, FolderTrouble};
pub use force_quit::{ForceQuit, NotForced};
pub use github::{GitHub, GitHubAnswer, GitHubUnreachable};
pub use herdr_update::{HerdrUpdate, HerdrUpdateNews};
pub use herdr_upkeep::{HerdrNeed, HerdrOnHost, HerdrStanding, HerdrUpkeep};
pub use host_icon::HostIcon;
pub use host_setup::{
    HostSetup, InstallStep, ServiceRemoval, SetupNext, SetupStopped, SetupTrouble,
};
pub use hosts::{
    AddingHost, AddingWay, Host, HostId, HostNotes, HostServiceId, HostStatus, HostTrouble,
    LeftOnHost, NotReloaded, PairingFailure, Reloading, VerificationCode, is_host_name,
};
pub use language::{Language, LanguageChoice};
pub use launch_choices::{LaunchChoices, Setting};
pub use login_item::LoginItemStatus;
pub use message::{
    Code, Notice, Row, RowContent, RowId, StepResult, Steps, ToolStep, UserSaid, images,
};
pub use new_chat::{
    AgentChoice, Barrier, FolderAct, HostChoice, NewChat, NewChatAct, NewChatStage, NotStarted,
    Runs, SessionAct, TabPlace, WorkspaceChoice,
};
pub use new_devices::{
    AnswerTrouble, CODE_LENGTH, NewDevice, NewDeviceKey, NewDeviceOver, NewDeviceStep,
};
pub use new_version::{CheckFailure, NewVersion, VersionCheck};
pub use notes::{ChatNote, NoteAct, NoteNumber, NoteTrouble};
pub use notifications::{
    HostNotifications, Notification, NotificationKind, NotificationPermission, NotificationTag,
};
pub use only_one::{AlreadyOpen, AskedTo, OnlyOne, OpenedAgain};
pub use opened_links::{LinkNotice, LinkedHost};
pub use outbox::{
    Blocked, Composer, NotSent, Outgoing, OutgoingId, OutgoingStatus, StopTold, Stopping,
};
pub use pages::{
    AgentPage, OutputPage, OutputShown, Page, PageAct, Work, WorkState, WorkflowPage, WorkflowShown,
};
pub use pairing_link::{LinkProblem, PairingLink};
pub use palette::{Color, Palette, PaletteMode, Token};
pub use pane_layout::{
    LayoutStage, PaneCard, PanePosition, PaneRuns, PaneShare, TabLayout, TerminalTab, Toward,
};
pub use past_sessions::{SessionChoice, SessionPicker, SessionsStage};
pub use plan_usage::{
    NoUsage, OldUsage, Plan, PlanLimit, UsageAgent, UsageCard, UsageLevel, told_reset,
};
pub use request_card::{
    ActionKind, AnswerDraft, AnswerOption, ApprovalAsked, Asked, Choice, Draft, Hindrance,
    LookElsewhere, Note, Problem, QuestionAsked, QuestionsAsked, RequestAct, RequestCard,
    RequestKey, RequestNotice, Verdict, Withheld, is_too_long,
};
pub use review::{
    Comment, CommentId, EditingComment, LineIssue, Review, ReviewAct, ReviewBlocked, ReviewTold,
};
pub use secrets::{SecretStore, SecretStoreFailed};
pub use service_upkeep::{Interrupted, ServiceUpdate, ServiceUpkeep, UpdateStep};
pub use services::{Services, Update, Updates};
pub use settings::{AppearanceChoice, SettingsPage, SettingsTrouble};
pub use ssh::{PresentedHostKey, SshTrouble};
pub use tab_changes::{
    ClosingTab, ClosingWorkspace, Renamed, RenamingTab, TabAct, TabChange, TabTrouble, WorkingAgent,
};
pub use tailscale::{AskedToSignIn, SignInsAsked, TailscaleSignIn, TailscaleSignInKey};
pub use terminal::{ChatTerminal, Pasted, TerminalEnd, TerminalStatus};
pub use terminal_colors::{TERMINAL_BACKGROUND, TERMINAL_FOREGROUND};
pub use terminal_glyphs::{Arms, Block, Glyph, LineWeight, glyph};
pub use terminal_keys::{KeyModifiers, TerminalKey};
pub use terminal_preedit::{Preedit, PreeditCell, PreeditLayout};
pub use terminal_screen::{
    Cursor, CursorShape, ScreenPoint, ScreenRun, SelectionUnit, TerminalScreen,
};
pub use text::{Text, listed, what_works_without_the_host};
pub use this_computer::ThisComputer;
pub use typed::Typed;
pub use upkeep::{HostPart, HostUpkeep, Reading, SettingChange, UpkeepAct, UpkeepTrouble};
pub use window::{Area, Columns, Display, Panes, WindowPlacement};
pub use worktrees::{NewWorktree, WorktreeAct, WorktreeStage, WorktreeTrouble};
