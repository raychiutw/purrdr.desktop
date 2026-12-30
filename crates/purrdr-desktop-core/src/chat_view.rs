use std::sync::Arc;
use std::time::Duration;

use crate::{
    AgentSettings, Chat, ChatKey, ChatNote, ChatTerminal, Composer, Conversation, HostId,
    LookElsewhere, Place, QuotaToUse, RequestCard, RequestNotice, RowId, SecretFinding,
    TerminalSize, TerminalStatus, WindowPlacement,
};

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum Viewer {
    #[default]
    Main,
    Window(ChatKey),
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
    DismissRequestNotices,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChatView {
    pub conversation: Conversation,
    pub composer: Composer,
    pub terminal: Option<TerminalStatus>,
    pub terminal_is_read_only: bool,
    pub request: Option<RequestCard>,
    pub request_notices: Vec<RequestNotice>,
    pub look_elsewhere: Option<LookElsewhere>,
    pub note: Option<ChatNote>,
    pub findings: Option<Arc<[SecretFinding]>>,
    pub quota_to_use: Option<QuotaToUse>,
    pub agent_settings: AgentSettings,
    pub host_command_runs_for: Option<Duration>,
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
}
