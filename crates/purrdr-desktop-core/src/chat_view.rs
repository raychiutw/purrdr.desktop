use crate::pages::{PageRead, Pages};
use crate::{
    AgentPage, AgentSettings, BackgroundWork, Chat, ChatKey, ChatNote, ChatTerminal, Composer,
    Conversation, HostId, LookElsewhere, Page, PageAct, Place, QuotaToUse, RequestCard,
    RequestNotice, RowId, SecretFinding, ShellKey, TerminalFit, TerminalSize, TerminalStatus,
    Typed, WindowPlacement,
};
use jiff::Timestamp;
use purrdr_relay_client::ConversationId;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum Viewer {
    #[default]
    Main,
    Window(ChatKey),
    Shell(ShellKey),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Reloads {
    Host(HostId),
    Conversation(Viewer),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ViewAct {
    ReloadConversation,
    LoadOlderMessages,
    ToggleSteps(RowId),
    ToggleAway,
    LeaveAt(ChatKey, Option<Place>),
    ShowTerminal,
    ShowConversation,
    SeeTerminal(bool),
    FitTerminal(TerminalSize),
    OpenTerminalAgain,
    TakeOverTerminal,
    FitTerminalHere,
    DismissRequestNotices,
    Find,
    FindText(Typed),
    FindNext,
    FindPrevious,
    StopFinding,
    GoOnFinding,
    LeaveFinding,
    OpenWork(String),
    OpenOutput(RowId),
    InPage(PageAct),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChatView {
    pub conversation: Conversation,
    pub composer: Composer,
    pub terminal: Option<TerminalStatus>,
    pub terminal_is_read_only: bool,
    pub terminal_fit: Option<TerminalFit>,
    pub request: Option<RequestCard>,
    pub request_notices: Vec<RequestNotice>,
    pub look_elsewhere: Option<LookElsewhere>,
    pub note: Option<ChatNote>,
    pub findings: Option<Arc<[SecretFinding]>>,
    pub quota_to_use: Option<QuotaToUse>,
    pub agent_settings: AgentSettings,
    pub host_command_runs_for: Option<Duration>,
    pub background: BackgroundWork,
    pub working_since: Option<Timestamp>,
    pub host_reads_outputs: bool,
    pub host_tells_running_output: bool,
    pub(crate) pages: Pages,
    pub(crate) selected: Option<ChatKey>,
    pub(crate) listed_as: Option<ChatKey>,
    pub(crate) closed: Option<Chat>,
    pub(crate) in_terminal: bool,
}

impl ChatView {
    pub(crate) fn of(chat: Option<ChatKey>, place: Option<Place>) -> Self {
        Self {
            selected: chat,
            conversation: Conversation::of(None, place),
            ..Self::default()
        }
    }

    pub fn page(&self) -> Option<&Page> {
        self.pages.front()
    }

    pub fn agent_page(&self) -> Option<&AgentPage> {
        self.pages.agent()
    }

    pub(crate) fn shows(&self, chat: &ChatKey) -> bool {
        self.selected.as_ref() == Some(chat) || self.listed_as.as_ref() == Some(chat)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowEnd {
    TabClosed,
    HostRemoved,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChatWindow {
    pub chat: ChatKey,
    pub host_name: String,
    pub placement: Option<WindowPlacement>,
    pub ended: Option<WindowEnd>,
    pub(crate) view: ChatView,
}

impl ChatWindow {
    pub(crate) fn new(chat: ChatKey, placement: Option<WindowPlacement>) -> Self {
        Self {
            view: ChatView::of(Some(chat.clone()), None),
            chat,
            host_name: String::new(),
            placement,
            ended: None,
        }
    }
}

#[derive(Default)]
pub(crate) struct Sight {
    pub terminal: ChatTerminal,
    pub reading: Option<ChatKey>,
    pub agent: Option<(HostId, ConversationId)>,
    pub page: Option<PageRead>,
}
